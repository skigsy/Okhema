// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Re-reading an authoritative source is safe. Its cursor and deliveries share one transaction.
use super::*;
use rusqlite::OpenFlags;
use serde::{Deserialize, Serialize};
use std::io::Read;

#[derive(ValueEnum, Clone, Copy)]
enum Source {
    Local,
    Session,
    T3,
    Jobs,
    Signals,
}
impl Source {
    fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Session => "session",
            Self::T3 => "t3",
            Self::Jobs => "jobs",
            Self::Signals => "signals",
        }
    }
}
#[derive(clap::Args)]
pub struct Enrollment {
    producer: String,
    #[arg(long)]
    scope: String,
    #[arg(long, value_enum)]
    source: Source,
    #[arg(long, required = true)]
    kind: Vec<String>,
    /// Exact native identity as a JSON object (session or t3)
    #[arg(long)]
    binding: Option<String>,
    /// Exact system mapped to this project for health events
    #[arg(long)]
    system: Option<String>,
    /// Explicit numeric starting watermark for signals or jobs
    #[arg(long)]
    after: Option<i64>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    subject: String,
    revision: i64,
    #[serde(default)]
    observation: Option<Value>,
}
#[derive(Debug)]
struct Producer {
    id: String,
    scope: String,
    mode: String,
    kinds: Vec<String>,
    binding: String,
    system: Option<String>,
    watermark: i64,
    fingerprint: String,
    authority: String,
}
fn producer(db: &Connection, id: &str) -> Result<Producer> {
    let mut p=db.query_row("SELECT scope,mode,kinds,binding,system,watermark,fingerprint,authority FROM publishers WHERE id=?",[id],
    |r|Ok(Producer{id:id.into(),scope:r.get(0)?,mode:r.get(1)?,kinds:vec![r.get(2)?],binding:r.get(3)?,system:r.get(4)?,watermark:r.get(5)?,fingerprint:r.get(6)?,authority:r.get(7)?})).context("unknown publisher")?;
    p.kinds = serde_json::from_str(&p.kinds[0])?;
    Ok(p)
}
fn ledger(root: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(root.join(crate::DB), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::from_secs(3))?;
    db.execute_batch("BEGIN")?;
    ensure!(crate::version(&db)? == crate::VERSION, "unsupported ledger");
    Ok(db)
}
fn authority(db: &Connection, root: &Path, mode: &str) -> Result<String> {
    let id: String = db.query_row("SELECT id FROM workspace WHERE singleton=1", [], |r| {
        r.get(0)
    })?;
    let policy = crate::work::checked_aliases(db, root)?.digest();
    let automation = if mode == "signals" {
        db.query_row(
            "SELECT policy||':'||first_event FROM automation WHERE id=1",
            [],
            |r| r.get::<_, String>(0),
        )
        .context("signals require existing automation enrollment")?
    } else {
        String::new()
    };
    Ok(digest(serde_json::to_vec(&(id, policy, automation))?))
}
fn tail(db: &Connection, mode: &str) -> Result<i64> {
    let sql = match mode {
        "jobs" => "SELECT coalesce(max(rowid),0) FROM events",
        "signals" => "SELECT coalesce(max(id),0) FROM signals",
        _ => return Ok(0),
    };
    Ok(db.query_row(sql, [], |r| r.get(0))?)
}
fn fingerprint(db: &Connection, mode: &str, n: i64) -> Result<String> {
    if n == 0 {
        return Ok(String::new());
    }
    let sql = if mode == "signals" {
        "SELECT json_array(id,kind,source,at) FROM signals WHERE id=?"
    } else {
        "SELECT json_array(rowid,job,action,at,digest,note) FROM events WHERE rowid=?"
    };
    Ok(digest(
        db.query_row(sql, [n], |r| r.get::<_, String>(0))
            .context("source watermark missing, reconcile first")?,
    ))
}
pub(super) fn enroll(root: &Path, db: &mut Connection, e: Enrollment) -> Result<Value> {
    let ledger = ledger(root)?;
    let mode = e.source.name();
    ensure!(crate::work::valid(&e.producer), "invalid producer");
    let scope = e.scope;
    crate::context::project(root, &scope)?;
    let mapped = matches!(mode, "session" | "t3");
    ensure!(
        mapped == e.binding.is_some(),
        "native observations require an exact identity"
    );
    ensure!(
        e.after.is_none() || matches!(mode, "signals" | "jobs"),
        "only ledger sources accept an initial watermark"
    );
    let binding = e.binding.unwrap_or_else(|| "null".into());
    if mapped {
        let data: Value = serde_json::from_str(&binding)?;
        let keys: &[&str] = if mode == "session" {
            &["session", "run"]
        } else {
            &["environmentId", "projectId", "threadId", "runId"]
        };
        ensure!(
            binding.len() <= 2500
                && data.as_object().is_some_and(|o| o.len() == keys.len())
                && keys
                    .iter()
                    .all(|k| data[k].as_str().is_some_and(|s| !s.is_empty())),
            "invalid binding"
        )
    }
    ensure!(
        e.kind.iter().all(|kind| KINDS.contains(&kind.as_str())
            && match mode {
                "signals" => kind == "job.completed" || kind.starts_with("health."),
                "jobs" => kind == "job.completed",
                "session" => kind.starts_with("run.") && kind != "run.failed",
                _ => kind.starts_with("run."),
            }),
        "kind unavailable from this source"
    );
    ensure!(
        e.kind.iter().any(|k| k.starts_with("health.")) == e.system.is_some(),
        "select one system for health"
    );
    if let Some(system) = &e.system {
        ensure!(
            ledger
                .prepare("SELECT 1 FROM systems WHERE id=?")?
                .exists([system])?,
            "unknown system"
        )
    }
    let authority = authority(&ledger, root, mode)?;
    let last = tail(&ledger, mode)?;
    let n = e.after.unwrap_or(last);
    ensure!((0..=last).contains(&n), "invalid watermark");
    if mode == "signals" {
        let floor: i64 =
            ledger.query_row("SELECT first_event FROM automation", [], |r| r.get(0))?;
        ensure!(
            n >= floor - 1,
            "cannot backfill before automation enrollment"
        );
    }
    let mark = fingerprint(&ledger, mode, n)?;
    db.execute("INSERT INTO publishers(id,scope,mode,kinds,binding,system,watermark,fingerprint,authority) VALUES(?,?,?,?,?,?,?,?,?)",params![e.producer,scope,mode,serde_json::to_string(&e.kind)?,digest(serde_json::to_vec(&serde_json::from_str::<Value>(&binding)?)?),e.system,n,mark,authority])?;
    Ok(json!({"producer":e.producer,"scope":scope,"source":mode,"watermark":n}))
}
pub(super) fn sources(root: &Path, db: &Connection) -> Result<Value> {
    let core = ledger(root)?;
    let signals = core
        .prepare("SELECT 1 FROM automation WHERE id=1")?
        .exists([])?;
    let mut stmt =
        db.prepare("SELECT id,scope,mode,watermark,polled FROM publishers ORDER BY id")?;
    let rows=stmt.query_map([],|r| Ok(json!({"producer":r.get::<_,String>(0)?,"scope":r.get::<_,String>(1)?,"source":r.get::<_,String>(2)?,"watermark":r.get::<_,i64>(3)?,"last_poll":r.get::<_,Option<i64>>(4)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"signals":signals,"jobs":true,"local":true,"session":true,"t3":true,"enrolled":rows}))
}
fn check_native(p: &Producer, e: &Input) -> Result<()> {
    if p.mode == "local" {
        ensure!(e.observation.is_none(), "unexpected observation");
        return Ok(());
    }
    let native = e.observation.as_ref().context("missing observation")?;
    let identity = crate::app::event_identity(&p.mode, native, &e.kind, e.revision)?;
    ensure!(
        digest(serde_json::to_vec(&identity)?) == p.binding,
        "unverified identity"
    );
    Ok(())
}
fn subscribers(root: &Path, db: &Connection, scope: &str) -> Result<Vec<Grant>> {
    let mut stmt=db.prepare("SELECT client FROM subscriptions s JOIN clients c ON c.id=s.client AND c.generation=s.generation WHERE c.revoked=0 AND json_extract(c.policy,'$.scope')=?")?;
    let mut grants = vec![];
    for id in stmt.query_map([scope], |r| r.get::<_, String>(0))? {
        if let Ok(g) = clients::active(root, db, &id?)
            && g.scope == scope
        {
            grants.push(g)
        }
    }
    Ok(grants)
}
fn compact(db: &Connection) -> Result<()> {
    // Only prune a contiguous terminal prefix. A retained cursor never skips a pruned gap.
    let excess: i64 = db.query_row("SELECT max(0,count(*)-?) FROM feed", [CAPACITY], |r| {
        r.get(0)
    })?;
    let cutoff:Option<i64>=db.query_row(
        "SELECT max(seq) FROM (SELECT seq FROM feed WHERE (created<=unixepoch()-2592000 OR seq IN (SELECT seq FROM feed ORDER BY seq LIMIT ?))
        AND seq < coalesce((SELECT min(seq) FROM deliveries WHERE state IN ('queued','sending','held')),9223372036854775807) ORDER BY seq)",[excess],|r|r.get(0))?;
    if let Some(n) = cutoff {
        db.execute("DELETE FROM deliveries WHERE seq<=?", [n])?;
        db.execute("DELETE FROM feed WHERE seq<=?", [n])?;
    }
    db.execute("DELETE FROM consumed WHERE created<unixepoch()-2592000 AND NOT EXISTS (SELECT 1 FROM feed f WHERE f.producer=consumed.producer AND f.event_key=consumed.event_key)",[])?;
    db.execute("DELETE FROM delivery_audit WHERE at<unixepoch()-2592000 AND NOT EXISTS (SELECT 1 FROM deliveries d WHERE d.id=delivery_audit.delivery)",[])?;
    Ok(())
}
fn record(db: &Connection, p: &Producer, e: &Input, grants: &[Grant]) -> Result<bool> {
    ensure!(
        p.kinds.contains(&e.kind)
            && e.revision > 0
            && crate::work::valid(&e.id)
            && crate::work::valid(&e.subject),
        "invalid or unapproved event"
    );
    let key = digest(&e.id);
    let hash = digest(serde_json::to_vec(e)?);
    let fresh = db
        .prepare_cached("INSERT OR IGNORE INTO consumed(producer,event_key,digest) VALUES(?,?,?)")?
        .execute(params![p.id, key, hash])?;
    if fresh == 0 {
        let previous: String = db.query_row(
            "SELECT digest FROM consumed WHERE producer=? AND event_key=?",
            params![p.id, key],
            |r| r.get(0),
        )?;
        ensure!(hash == previous, "conflicting event id");
        return Ok(false);
    }
    let subject = if matches!(p.mode.as_str(), "t3" | "session") {
        p.binding.clone()
    } else {
        digest([e.kind.split('.').next().unwrap_or(""), &e.subject].join(":"))
    };
    let n=db.prepare_cached("INSERT INTO subject_heads(producer,subject,revision,kind) VALUES(?,?,?,?) ON CONFLICT(producer,subject) DO UPDATE SET revision=excluded.revision,kind=excluded.kind WHERE subject_heads.revision<excluded.revision AND (excluded.kind<>'run.input_resolved' OR subject_heads.kind='run.needs_input')")?.execute(params![p.id,subject,e.revision,e.kind])?;
    ensure!(n == 1, "nonadvancing or inconsistent revision");
    let (seq,stamp):(i64,String)=db.prepare_cached("INSERT INTO feed(producer,event_key,digest,kind,subject,revision) VALUES(?,?,?,?,?,?) RETURNING seq,stamp")?.query_row(params![p.id,key,hash,e.kind,subject,e.revision],|r|Ok((r.get(0)?,r.get(1)?)))?;
    for g in grants {
        if !g.event_types.contains(&e.kind)
            || e.kind == "job.completed" && !g.jobs.contains(&e.subject)
        {
            continue;
        }
        let id = format!("evt_{}", clients::random()?);
        let token = digest(serde_json::to_vec(&(
            &g.id,
            g.generation,
            &p.id,
            &subject,
            &p.authority,
        ))?);
        let state = if allows(g, "delivery") {
            "queued"
        } else {
            "local"
        };
        if state == "queued" && e.kind != "job.completed" {
            db.prepare_cached("UPDATE deliveries SET state='superseded' WHERE client=? AND generation=? AND subject=? AND state='queued' AND attempts=0")?.execute(params![g.id,g.generation,token])?;
        }
        let body_hash = digest(body(&id, &token, &e.kind, e.revision, &stamp).to_string());
        db.prepare_cached("INSERT INTO deliveries(client,generation,seq,id,subject,body_digest,state,expiry) VALUES(?,?,?,?,?,?,?,unixepoch()+1800)")?.execute(params![g.id,g.generation,seq,id,token,body_hash,state])?;
    }
    Ok(true)
}
fn finish(db: &Connection) -> Result<()> {
    compact(db)?;
    let count: i64 = db.query_row("SELECT count(*) FROM feed", [], |r| r.get(0))?;
    ensure!(
        count <= CAPACITY,
        "feed full, resolve outstanding deliveries before publishing"
    );
    Ok(())
}

pub(super) fn publish(root: &Path, db: &mut Connection, id: &str) -> Result<Value> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    let mut bytes = vec![];
    std::io::stdin().take(LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= LIMIT, "event input too large");
    let records: Vec<Input> = if bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'[') {
        serde_json::from_slice(&bytes)?
    } else {
        vec![serde_json::from_slice(&bytes)?]
    };
    ensure!(
        (1..=CAPACITY as usize).contains(&records.len()),
        "bounded batch required"
    );
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let p = producer(&tx, id)?;
    ensure!(
        matches!(p.mode.as_str(), "local" | "session" | "t3"),
        "publisher requires ledger poll"
    );
    ensure!(
        authority(&ledger(root)?, root, &p.mode)? == p.authority,
        "authority changed, reconcile first"
    );
    let grants = subscribers(root, &tx, &p.scope)?;
    let mut inserted = 0;
    for e in records {
        check_native(&p, &e)?;
        inserted += usize::from(record(&tx, &p, &e, &grants)?);
    }
    finish(&tx)?;
    tx.execute("UPDATE publishers SET polled=unixepoch() WHERE id=?", [id])?;
    tx.commit()?;
    Ok(json!({"published":inserted}))
}

fn poll_source(root: &Path, db: &Connection, source: &Connection, p: &Producer) -> Result<usize> {
    ensure!(
        authority(source, root, &p.mode)? == p.authority
            && fingerprint(source, &p.mode, p.watermark)? == p.fingerprint,
        "source changed, reconcile first"
    );
    let sql = if p.mode == "jobs" {
        "SELECT rowid,action,job FROM events WHERE rowid>? ORDER BY rowid LIMIT 500"
    } else {
        "SELECT id,kind,source FROM signals WHERE id>? ORDER BY id LIMIT 500"
    };
    let mut stmt = source.prepare(sql)?;
    let mut rows = stmt.query([p.watermark])?;
    let mut n = p.watermark;
    let mut inserted = 0;
    let grants = subscribers(root, db, &p.scope)?;
    let key = crate::context::project(root, &p.scope)?;
    while let Some(row) = rows.next()? {
        let number: i64 = row.get(0)?;
        ensure!(
            n.checked_add(1) == Some(number),
            "source gap, reconcile first"
        );
        n = number;
        let action: String = row.get(1)?;
        let subject: String = row.get(2)?;
        let kind = match action.as_str() {
            "done" | "completed" => "job.completed",
            "failure" => "health.failed",
            "recovered" => "health.recovered",
            _ => continue,
        };
        if !p.kinds.iter().any(|k| k == kind) {
            continue;
        }
        if kind == "job.completed" {
            if crate::context::job_state(source, root, &subject, &key)
                .as_deref()
                .ok()
                != Some("done")
            {
                continue;
            }
            ensure!(source.prepare_cached("SELECT 1 FROM jobs j JOIN events e ON e.job=j.id WHERE j.id=? AND j.state='done' AND e.action='done' AND e.digest IS NOT NULL")?.exists([&subject])?,"missing terminal job evidence");
        } else if p.system.as_deref() != Some(subject.as_str()) {
            continue;
        }
        // Never expose a global ledger row number to a scoped reader.
        let revision = if kind == "job.completed" {
            1
        } else {
            source.query_row("SELECT count(*) FROM signals WHERE source=? AND kind IN ('failure','recovered') AND id<=?",params![subject,n],|r|r.get(0))?
        };
        let input = Input {
            id: n.to_string(),
            kind: kind.into(),
            subject,
            revision,
            observation: None,
        };
        inserted += usize::from(record(db, p, &input, &grants)?);
    }
    db.execute(
        "UPDATE publishers SET watermark=?,fingerprint=?,polled=unixepoch() WHERE id=?",
        params![n, fingerprint(source, &p.mode, n)?, p.id],
    )?;
    Ok(inserted)
}
pub(super) fn poll(root: &Path, db: &mut Connection) -> Result<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let source = ledger(root)?;
    let ids = tx
        .prepare("SELECT id FROM publishers WHERE mode IN ('signals','jobs')")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut imported = 0;
    for id in ids {
        imported += poll_source(root, &tx, &source, &producer(&tx, &id)?)?;
    }
    finish(&tx)?;
    tx.commit()?;
    Ok(json!({"published":imported}))
}
