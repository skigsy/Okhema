// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Suggestions never become reader input. Only return a draft to the owner.
use super::*;
#[derive(Subcommand)]
pub enum Decision {
    List,
    Inspect {
        number: i64,
    },
    Reject {
        number: i64,
    },
    AcceptForReview {
        number: i64,
        #[arg(long)]
        revision: String,
    },
}
pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE suggestions(number INTEGER PRIMARY KEY,client TEXT,generation INTEGER,request TEXT,revision TEXT,body TEXT,state TEXT,created INTEGER,reviewed INTEGER,UNIQUE(client,generation,request));")?;
    Ok(())
}
pub(super) fn expire(db: &Connection, g: &Grant) -> Result<()> {
    db.execute("UPDATE suggestions SET state='expired' WHERE client=? AND generation=? AND state='pending'",params![g.id,g.generation])?;
    Ok(())
}
pub(super) fn submit(root: &Path, db: &mut Connection, g: &Grant, args: &Value) -> Result<Value> {
    let request = args["request_id"].as_str().context("request id")?;
    ensure!(
        request.len() <= 96
            && request
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            && matches!(
                args["kind"].as_str(),
                Some("correction" | "lesson" | "preference")
            ),
        "invalid suggestion"
    );
    let (source, _) = context::source(root, g, args["source_ref"].as_str().context("source")?)?;
    ensure!(args["source_revision"] == source, "source changed");
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure!(
        active(root, &tx, &g.id)?.generation == g.generation,
        "expired"
    );
    let body = serde_json::to_string(args)?;
    let revision = digest(serde_json::to_vec(&(&g.id, g.generation, &body))?);
    let prior: Option<String> = tx
        .query_row(
            "SELECT revision FROM suggestions WHERE client=? AND generation=? AND request=?",
            params![g.id, g.generation, request],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(prev) = prior {
        ensure!(prev == revision, "request conflict");
    } else {
        let count:i64=tx.query_row("SELECT count(*) FROM suggestions WHERE client=? AND (state='pending' OR created>unixepoch()-86400)",[&g.id],|r|r.get(0))?;
        ensure!(count < 32, "review quota reached");
        tx.execute("INSERT INTO suggestions(client,generation,request,revision,body,state,created) VALUES(?,?,?,?,?,'pending',unixepoch())",params![g.id,g.generation,request,revision,body])?;
    }
    tx.commit()?;
    Ok(
        json!({"v":1,"scope":g.scope,"revision":revision,"status":"submitted","action_authorized":false}),
    )
}
pub(super) fn review(root: &Path, cmd: Decision) -> Result<Value> {
    let mut db = store(root)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let number = match &cmd {
        Decision::List => {
            let mut stmt=tx.prepare("SELECT number,client,state,revision,created,reviewed FROM suggestions ORDER BY number DESC LIMIT 256")?;
            let rows=stmt.query_map([],|r|Ok(json!({"number":r.get::<_,i64>(0)?,"client":r.get::<_,String>(1)?,"state":r.get::<_,String>(2)?,"revision":r.get::<_,String>(3)?,"created":r.get::<_,i64>(4)?,"reviewed":r.get::<_,Option<i64>>(5)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
            return Ok(json!({"suggestions":rows}));
        }
        Decision::Inspect { number }
        | Decision::Reject { number }
        | Decision::AcceptForReview { number, .. } => *number,
    };
    let (client,generation,body,hash):(String,i64,String,String)=tx.query_row("SELECT client,generation,body,revision FROM suggestions WHERE number=? AND state='pending'",[number],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    let (state, result) = if matches!(cmd, Decision::Reject { .. }) {
        ("rejected", json!({"number":number,"state":"rejected"}))
    } else {
        let g = active(root, &tx, &client)?;
        ensure!(
            g.generation == generation
                && g.allows("memory_propose")
                && hash == digest(serde_json::to_vec(&(&client, generation, &body))?),
            "connection changed"
        );
        let args: Value = serde_json::from_str(&body)?;
        let (revision, original) =
            context::source(root, &g, args["source_ref"].as_str().context("source")?)?;
        ensure!(args["source_revision"] == revision, "source changed");
        let result = json!({"author":client,"number":number,"before":original,"draft":args,"revision":hash,"published":false,"action_authorized":false});
        let Decision::AcceptForReview { revision, .. } = cmd else {
            return Ok(result);
        };
        ensure!(hash == revision, "review changed");
        ("accepted_for_review", result)
    };
    tx.execute(
        "UPDATE suggestions SET state=?,reviewed=unixepoch() WHERE number=?",
        params![state, number],
    )?;
    tx.commit()?;
    Ok(result)
}
