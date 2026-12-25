// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Shared ownership over the existing job graph. The host verifies identity,
//! evidence, live writer generation and delivery receipts. Transport stays outside.
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};

pub const SCHEMA: &str = include_str!("shared.sql");
const TTL: i64 = 1800;
pub mod coordination;

/// All callbacks execute locally. Never make a network call while a transaction is held.
pub trait Host {
    fn fence(db: &Connection) -> Result<()>;
    fn owner_label(id: &str) -> Result<()>;
    fn normalize(keys: &[String]) -> Result<Vec<String>>;
    fn protected(key: &str) -> bool;
    fn event_state(db: &Connection, event: &str) -> Result<(String, bool)>;
    fn verify_manual_checks(db: &Connection, ticket: &str) -> Result<()>;
    fn id() -> String;
}
pub fn label(s: &str) -> Result<()> {
    ensure!(
        !s.is_empty()
            && s.len() <= 240
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:/@-".contains(&b)),
        "Use a short identifier or evidence reference without spaces, secrets or query parameters"
    );
    Ok(())
}
fn audit(db: &Connection, ticket: &str, action: &str, detail: &str) -> Result<()> {
    db.execute(
        "INSERT INTO work_log(ticket,action,detail) VALUES(?1,?2,?3)",
        params![ticket, action, detail],
    )?;
    Ok(())
}
pub fn conflicts(db: &Connection, keys: &[String], exclude: &str) -> Result<Vec<Value>> {
    let mut query = db.prepare(
        "SELECT s.ticket,j.owner,coalesce(p.phase,j.state),s.scope,j.deadline<=unixepoch(),k.value,coalesce(j.request_id,j.id)
         FROM work_scope s JOIN jobs j ON j.id=s.ticket LEFT JOIN shared_phase p ON j.id=p.ticket CROSS JOIN json_each(?1) k
         WHERE j.state='active' AND s.ticket<>?2 AND
         (s.scope=k.value OR instr(s.scope,k.value||'/')=1 OR instr(k.value,s.scope||'/')=1)
         ORDER BY s.ticket,k.value,s.scope",
    )?;
    let rows = query.query_map(params![serde_json::to_string(keys)?, exclude], |r| {
        Ok(
            json!({"ticket":r.get::<_,String>(0)?, "owner":r.get::<_,String>(1)?,
            "phase":r.get::<_,String>(2)?, "scope":r.get::<_,String>(3)?,
            "expired":r.get::<_,bool>(4)?, "requested":r.get::<_,String>(5)?,
            "workOrder":r.get::<_,String>(6)?}),
        )
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub struct Request<'a> {
    pub request: &'a str,
    pub owner: &'a str,
    pub scopes: &'a [String],
    pub event: Option<&'a str>,
    pub dispatch: Option<&'a str>,
}
pub enum Decision {
    Granted(String),
    Existing(Value),
}
pub fn reserve<P: Host>(db: &mut Connection, a: Request<'_>) -> Result<Decision> {
    label(a.request)?;
    P::owner_label(a.owner)?;
    let keys = P::normalize(a.scopes)?;
    ensure!(!keys.is_empty(), "No resources");
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    P::fence(&tx)?;
    let fingerprint = serde_json::to_string(&(a.owner, &keys, a.event, a.dispatch))?;
    if let Some((ticket, prior)) = tx
        .query_row(
            "SELECT ticket,fingerprint FROM work_owner WHERE request_id=?1",
            [a.request],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?
    {
        ensure!(
            prior == fingerprint,
            "Request ID already used for different work"
        );
        let mut summary = status(&tx, Some(&ticket), false)?;
        summary["decision"] = json!("replay");
        tx.commit()?;
        return Ok(Decision::Existing(summary));
    }
    let hits = conflicts(&tx, &keys, "")?;
    if !hits.is_empty() {
        for ticket in hits
            .iter()
            .filter_map(|h| h["ticket"].as_str())
            .collect::<std::collections::BTreeSet<_>>()
        {
            audit(&tx, ticket, "conflict", a.request)?;
        }
        tx.commit()?;
        bail!(
            "Already owned. No action sent. For distinct work use work request. {}",
            json!(hits)
        )
    }
    if let Some(event) = a.event {
        let (key, active) = P::event_state(&tx, event)?;
        ensure!(
            keys.iter().filter(|s| s.starts_with("check/")).count() == 1,
            "One check per incident dispatch"
        );
        ensure!(
            keys.contains(&key),
            "Include --scope {key} for this incident"
        );
        ensure!(active, "Already recovered. No action sent.");
    } else if a.dispatch.is_some() {
        ensure!(
            !keys.iter().any(|k| k.starts_with("check/")),
            "A check dispatch requires --incident with a current opening ID"
        );
    }
    let ticket = P::id();
    let phase = if a.dispatch.is_some() {
        "dispatching"
    } else {
        "investigating"
    };
    tx.execute(
        "INSERT INTO jobs(id,owner,brief,state,deadline,request_id,incident)
 VALUES(?1,?2,?3,'active',unixepoch()+?4,?3,?5)",
        params![ticket, a.owner, a.request, TTL, a.event],
    )?;
    tx.execute(
        "INSERT INTO shared_phase(ticket,phase,fingerprint,message_id) VALUES(?,?,?,?)",
        params![ticket, phase, fingerprint, P::id()],
    )?;
    add_keys(&tx, &ticket, &keys)?;
    ensure!(
        !tx.prepare("SELECT 1 FROM blockers WHERE job=?")?
            .exists([&ticket])?,
        "Job has a blocker"
    );
    audit(&tx, &ticket, phase, a.owner)?;
    tx.commit()?;
    Ok(Decision::Granted(ticket))
}

fn add_keys(db: &Connection, ticket: &str, keys: &[String]) -> Result<()> {
    for k in keys {
        db.execute(
            "INSERT OR IGNORE INTO scopes(job,path) VALUES(?1,?2)",
            params![ticket, k],
        )?;
    }
    Ok(())
}

pub fn status(db: &Connection, ticket: Option<&str>, history: bool) -> Result<Value> {
    let mut q=db.prepare("SELECT json_object('ticket',ticket,'requestId',request_id,'owner',owner,'phase',phase,
       'opened',opened,'deadline',deadline,'expired',deadline<=unixepoch() AND closed IS NULL,'closed',closed,'incident',event_id,
       'messageId',message_id,'scopes',json((SELECT json_group_array(scope) FROM work_scope s WHERE s.ticket=o.ticket)),
       'last',(SELECT detail FROM work_log l WHERE l.ticket=o.ticket ORDER BY seq DESC LIMIT 1))
       FROM work_owner o WHERE (?1 IS NULL AND closed IS NULL OR ticket=?1) ORDER BY opened DESC")?;
    let parse = |r: &rusqlite::Row<'_>| r.get::<_, String>(0);
    let rows = q
        .query_map([ticket], parse)?
        .map(|r| Ok(serde_json::from_str::<Value>(&r?)?))
        .collect::<Result<Vec<_>>>()?;
    ensure!(ticket.is_none() || !rows.is_empty(), "Unknown ticket");
    let mut out = json!({"work":rows});
    if history {
        let mut log = db.prepare(
            "SELECT json_object('ticket',ticket,'at',at,'action',action,'detail',detail)
              FROM work_log WHERE ?1 IS NULL OR ticket=?1 ORDER BY seq DESC LIMIT 100",
        )?;
        out["history"] = Value::Array(
            log.query_map([ticket], parse)?
                .map(|r| Ok(serde_json::from_str(&r?)?))
                .collect::<Result<Vec<_>>>()?,
        );
    }
    Ok(out)
}
pub fn bind<P: Host>(db: &mut Connection, ticket: &str, thread: &str, receipt: &str) -> Result<()> {
    ensure!(!receipt.trim().is_empty(), "Missing native receipt");
    P::owner_label(thread)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    P::fence(&tx)?;
    ensure!(
        tx.execute(
            "UPDATE shared_phase SET phase='investigating' WHERE ticket=? AND phase='dispatching'",
            [ticket]
        )? == 1,
        "Dispatch already resolved"
    );
    tx.execute(
        "UPDATE jobs SET owner=?2,deadline=unixepoch()+?3 WHERE id=?1",
        params![ticket, thread, TTL],
    )?;
    audit(&tx, ticket, "native-bound", receipt)?;
    audit(&tx, ticket, "bound", thread)?;
    tx.commit()?;
    Ok(())
}

pub enum Change<'a> {
    Renew,
    Check,
    Add(&'a [String]),
    Release(&'a [String], &'a [String]),
    CheckScopes(&'a [String]),
    Work,
    Begin(&'a [String]),
    End(bool),
    Verify,
    Close,
    Abandon,
    Note,
}
pub fn change<P: Host>(
    db: &mut Connection,
    ticket: &str,
    owner: &str,
    change: Change<'_>,
    detail: &str,
) -> Result<Value> {
    use Change::*;
    label(detail)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    P::fence(&tx)?;
    let (actual,phase,expired,event):(String,String,bool,Option<String>)=tx.query_row(
        "SELECT owner,phase,deadline<=unixepoch(),event_id FROM work_owner WHERE ticket=?1 AND closed IS NULL",
        [ticket],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).context("Closed or unknown ticket. Stop work.")?;
    if matches!(change, Note) {
        if !tx
            .prepare("SELECT 1 FROM work_log WHERE ticket=?1 AND action='note' AND detail=?2")?
            .exists(params![ticket, detail])?
        {
            audit(&tx, ticket, "note", detail)?;
        }
        tx.commit()?;
        return Ok(json!({"owner":actual,"ticket":ticket,"decision":"recorded"}));
    }
    ensure!(actual == owner, "Owner mismatch. No change.");
    if matches!(change, Abandon) {
        ensure!(expired, "Cannot abandon an unexpired claim");
    } else {
        ensure!(
            phase != "dispatching",
            "Uncertain dispatch. Reconcile by message ID first."
        );
        ensure!(
            phase != "executing" || matches!(change, End(_)),
            "Command in flight. Verify its outcome."
        );
        ensure!(
            !expired || matches!(change, Renew | End(_)),
            "Lease expired. Recheck source and renew before work."
        );
        if matches!(
            change,
            Check | CheckScopes(_) | Begin(_) | Work | Close | Release(..)
        ) {
            if matches!(change, Close) && event.is_none() {
                P::verify_manual_checks(&tx, ticket)?;
            }
            if let Some(event) = event.as_deref() {
                let (_, active) = P::event_state(&tx, event)?;
                ensure!(
                    active != matches!(change, Close),
                    "Incident state does not permit this operation"
                );
            }
        }
    }
    if matches!(change, Check | Begin([])) {
        ensure!(
            !tx.prepare("SELECT 1 FROM work_log WHERE ticket=?1 AND action='released-scope'")?
                .exists([ticket])?,
            "After narrowing ownership supply --scope for each target"
        );
    }
    // Capture current blockers before modifying the ledger, even if ownership changed
    // since the original request. Send notices only after the transaction commits.
    let affected = if matches!(change, Release(..) | Close | Abandon) {
        coordination::inbox(&tx, Some(owner))?
            .into_iter()
            .filter(|r| {
                r["blockers"]
                    .as_array()
                    .is_some_and(|hits| hits.iter().any(|h| h["ticket"] == ticket))
            })
            .map(|r| r["requestId"].clone())
            .collect::<Vec<_>>()
    } else {
        vec![]
    };
    let next = match change {
        Renew => phase.as_str(),
        Check | CheckScopes(_) => {
            ensure!(
                matches!(phase.as_str(), "investigating" | "working"),
                "Reopen the work phase before writing"
            );
            if let CheckScopes(keys) = change {
                coordination::require_scopes(&tx, ticket, &P::normalize(keys)?)?;
            }
            let inbox = coordination::inbox(&tx, Some(owner))?;
            tx.commit()?;
            return Ok(json!({"decision":"allowed","ticket":ticket,"coordination":inbox}));
        }
        Release(drop, keep) => {
            ensure!(event.is_none(), "Keep incident scopes through recovery");
            coordination::release::<P>(&tx, ticket, drop, keep)?;
            phase.as_str()
        }
        Add(keys) => {
            let keys = P::normalize(keys)?;
            let hits = conflicts(&tx, &keys, ticket)?;
            ensure!(
                hits.is_empty(),
                "Conflicting owners. For distinct work use work request. {}",
                json!(hits)
            );
            add_keys(&tx, ticket, &keys)?;
            phase.as_str()
        }
        Work => "working",
        Begin(keys) => {
            ensure!(phase == "working", "Set working phase first");
            if !keys.is_empty() {
                coordination::require_scopes(&tx, ticket, &P::normalize(keys)?)?;
            }
            "executing"
        }
        End(success) => {
            ensure!(phase == "executing", "No command in flight");
            if success {
                "verifying"
            } else {
                "investigating"
            }
        }
        Verify => "verifying",
        Close => {
            ensure!(phase == "verifying", "Verify before closing");
            "done"
        }
        Abandon => "abandoned",
        Note => unreachable!(),
    };
    let close = matches!(change, Close | Abandon);
    tx.execute(
        "UPDATE shared_phase SET phase=?2,closed=CASE WHEN ?3 THEN unixepoch() END WHERE ticket=?1",
        params![ticket, next, close],
    )?;
    let state = match next {
        "done" => "done",
        "abandoned" => "cancelled",
        _ => "active",
    };
    tx.execute(
        "UPDATE jobs SET state=?2,deadline=unixepoch()+?3 WHERE id=?1",
        params![ticket, state, TTL],
    )?;
    audit(
        &tx,
        ticket,
        match change {
            Renew => "renewed",
            Add(_) => "expanded",
            Release(..) => "released",
            _ => next,
        },
        detail,
    )?;
    let mut result = status(&tx, Some(ticket), false)?;
    if !affected.is_empty() {
        result["affectedRequests"] = json!(affected);
    }
    tx.commit()?;
    Ok(result)
}
