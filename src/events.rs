// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! The feed is local and opt-in. It never grants authority over a job.
use crate::clients::{self, Grant};
use anyhow::{Context, Result, ensure};
use clap::{Subcommand, ValueEnum};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{path::Path, time::Duration};

mod delivery;
mod ingest;
mod webhook;

const KINDS: &[&str] = &[
    "job.completed",
    "health.failed",
    "health.recovered",
    "run.settled",
    "run.failed",
    "run.needs_input",
    "run.input_resolved",
];
const PAGE: i64 = 100;
const CAPACITY: i64 = 10_000;
fn digest(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn allows(g: &Grant, name: &str) -> bool {
    g.capabilities.iter().any(|s| s == name)
}

#[derive(Subcommand)]
pub enum Events {
    /// Bind a trusted publisher. For ledger sources omit --after to start at the current tail.
    Enroll(ingest::Enrollment),
    /// Show available ledger sources, enrolled producers and watermarks
    Sources,
    /// Accept a JSON event or atomic array on stdin from an enrolled local producer
    Publish { producer: String },
    /// Import authorized ledger records without sending anything
    Poll,
    /// Read one page. An opaque cursor is valid only for this grant.
    List {
        #[arg(long)]
        client: String,
        #[arg(long)]
        after: Option<String>,
    },
    /// Read newline-delimited JSON pages from a local feed until interrupted
    Watch {
        #[arg(long)]
        client: String,
        #[arg(long)]
        after: Option<String>,
    },
    /// Poll and deliver a bounded batch in the foreground
    Pump {
        #[arg(long, required_unless_present = "watch", conflicts_with = "watch")]
        once: bool,
        #[arg(long)]
        watch: bool,
    },
    /// List held and in-flight requests for reconciliation, including revoked grants
    Pending,
    /// Resolve a held delivery after checking its destination. Never sends.
    Reconcile {
        id: String,
        #[arg(long)]
        result: Resolution,
    },
}
#[derive(Clone, Copy, ValueEnum)]
pub enum Resolution {
    Accepted,
    Discarded,
}

pub fn init(db: &Connection) -> Result<()> {
    db.execute_batch("
    CREATE TABLE IF NOT EXISTS publishers(
      id TEXT PRIMARY KEY,scope TEXT NOT NULL,mode TEXT NOT NULL,kinds TEXT NOT NULL,binding TEXT NOT NULL,
      system TEXT,watermark INTEGER NOT NULL,fingerprint TEXT NOT NULL,authority TEXT NOT NULL,
      polled INTEGER);
    CREATE TABLE IF NOT EXISTS subscriptions(
      client TEXT NOT NULL,generation INTEGER NOT NULL,addresses TEXT NOT NULL,key_digest TEXT NOT NULL,
      PRIMARY KEY(client,generation));
    CREATE TABLE IF NOT EXISTS feed(
      seq INTEGER PRIMARY KEY AUTOINCREMENT,producer TEXT NOT NULL,event_key TEXT NOT NULL,
      digest TEXT NOT NULL,kind TEXT NOT NULL,subject TEXT NOT NULL,revision INTEGER NOT NULL,
      created INTEGER NOT NULL DEFAULT(unixepoch()),stamp TEXT NOT NULL DEFAULT(strftime('%Y-%m-%dT%H:%M:%SZ','now')),
      UNIQUE(producer,event_key));
    CREATE TABLE IF NOT EXISTS subject_heads(
      producer TEXT NOT NULL,subject TEXT NOT NULL,revision INTEGER NOT NULL,kind TEXT NOT NULL,
      PRIMARY KEY(producer,subject));
    CREATE TABLE IF NOT EXISTS consumed(
      producer TEXT NOT NULL,event_key TEXT NOT NULL,digest TEXT NOT NULL,
      created INTEGER NOT NULL DEFAULT(unixepoch()),PRIMARY KEY(producer,event_key));
    CREATE TABLE IF NOT EXISTS deliveries(
      client TEXT NOT NULL,generation INTEGER NOT NULL,seq INTEGER NOT NULL,
      id TEXT PRIMARY KEY,subject TEXT NOT NULL,body_digest TEXT NOT NULL,
      state TEXT NOT NULL,attempts INTEGER NOT NULL DEFAULT 0,lease INTEGER,next_try INTEGER NOT NULL DEFAULT 0,
      expiry INTEGER NOT NULL,ack INTEGER,error TEXT, UNIQUE(client,generation,seq));
    CREATE INDEX IF NOT EXISTS delivery_event ON deliveries(seq);
    CREATE INDEX IF NOT EXISTS delivery_queue ON deliveries(state,next_try);
    CREATE INDEX IF NOT EXISTS delivery_subject ON deliveries(client,generation,subject,state);
    CREATE TABLE IF NOT EXISTS delivery_audit(
      delivery TEXT NOT NULL,at INTEGER NOT NULL DEFAULT(unixepoch()),result TEXT NOT NULL);
    CREATE TRIGGER IF NOT EXISTS audit_delivery AFTER UPDATE OF state ON deliveries
      WHEN new.state <> old.state BEGIN
        INSERT INTO delivery_audit(delivery,result) VALUES(new.id,new.state);
      END;")?;
    Ok(())
}
pub fn validate(g: &Grant) -> Result<()> {
    let delivery = allows(g, "delivery");
    let subscribed = delivery || allows(g, "events_since");
    ensure!(
        subscribed != g.event_types.is_empty()
            && g.event_types.iter().all(|s| KINDS.contains(&s.as_str())),
        "select supported event types for a feed or delivery"
    );
    ensure!(
        !g.event_types.iter().any(|s| s == "job.completed") || !g.jobs.is_empty(),
        "job events require explicit job grants"
    );
    ensure!(
        delivery == g.destination.is_some()
            && delivery == g.webhook_key.is_some()
            && (0..=1800).contains(&g.retry_seconds),
        "delivery requires an exact destination, key and valid retry limit"
    );
    if delivery {
        webhook::validate(g)?
    } else {
        ensure!(
            !g.loopback && g.retry_seconds == 0,
            "delivery options require a destination"
        )
    }
    Ok(())
}
pub fn subscribe(db: &Connection, g: &Grant) -> Result<()> {
    validate(g)?;
    if !allows(g, "events_since") && !allows(g, "delivery") {
        return Ok(());
    }
    let (ips, hash) = if allows(g, "delivery") {
        webhook::pin(g)?
    } else {
        Default::default()
    };
    db.execute(
        "INSERT INTO subscriptions VALUES(?,?,?,?)",
        params![g.id, g.generation, ips, hash],
    )?;
    Ok(())
}
pub fn cancel(db: &Connection, g: &Grant) -> Result<()> {
    db.execute("UPDATE deliveries SET state=CASE WHEN state='sending' THEN 'held' ELSE 'cancelled' END,error='grant ended' WHERE client=? AND generation=? AND state IN ('queued','sending')",params![g.id,g.generation])?;
    Ok(())
}

pub fn status(db: &Connection, g: &Grant) -> Result<Value> {
    Ok(db.query_row(
        "SELECT (SELECT max(polled) FROM publishers WHERE scope=?3),
         min(CASE WHEN state IN ('queued','sending','held') THEN f.created END),
         (SELECT error FROM deliveries WHERE client=?1 AND generation=?2 AND error IS NOT NULL ORDER BY seq DESC LIMIT 1),
         count(*) FILTER(WHERE state='held'),count(*) FILTER(WHERE state='sending'),
         count(*) FILTER(WHERE state='accepted'),count(*) FILTER(WHERE state='queued')
         FROM deliveries d JOIN feed f USING(seq) WHERE client=?1 AND generation=?2",
         params![g.id,g.generation,g.scope],
         |r|Ok(json!({"last_poll":r.get::<_,Option<i64>>(0)?,"oldest_pending":r.get::<_,Option<i64>>(1)?,
              "last_error":r.get::<_,Option<String>>(2)?,"held":r.get::<_,i64>(3)?,"in_flight":r.get::<_,i64>(4)?,
              "accepted":r.get::<_,i64>(5)?,"queued":r.get::<_,i64>(6)?,
              "delivery_enabled":allows(g,"delivery")})))?)
}
fn body(id: &str, subject: &str, kind: &str, revision: i64, stamp: &str) -> Value {
    json!({"v":1,"type":kind,"timestamp":stamp,"id":id,"data":{"subject":subject,"revision":revision}})
}

pub fn since(db: &Connection, g: &Grant, after: Option<&str>) -> Result<Value> {
    ensure!(allows(g, "events_since"), "unavailable");
    let mut start = 0;
    if let Some(c) = after {
        let found = db
            .query_row(
                "SELECT seq FROM deliveries WHERE id=? AND client=? AND generation=?",
                params![c, g.id, g.generation],
                |r| r.get(0),
            )
            .optional()?;
        let Some(seq) = found else {
            return Ok(
                json!({"v":1,"status":"resync_required","events":[],"action_authorized":false}),
            );
        };
        start = seq;
    }
    let mut stmt = db.prepare_cached(
        "SELECT d.id,d.subject,f.kind,f.revision,f.stamp,d.body_digest
         FROM deliveries d JOIN feed f USING(seq)
         WHERE d.client=? AND d.generation=? AND d.seq>? ORDER BY d.seq LIMIT ?",
    )?;
    let mut rows = stmt.query(params![g.id, g.generation, start, PAGE + 1])?;
    let mut events = vec![];
    let mut more = false;
    while let Some(row) = rows.next()? {
        if events.len() >= PAGE as usize {
            more = true;
            break;
        }
        let event = body(
            &row.get::<_, String>(0)?,
            &row.get::<_, String>(1)?,
            &row.get::<_, String>(2)?,
            row.get(3)?,
            &row.get::<_, String>(4)?,
        );
        ensure!(
            digest(event.to_string()) == row.get::<_, String>(5)?,
            "unavailable"
        );
        events.push(event);
    }
    let cursor = events.last().and_then(|v| v["id"].as_str()).or(after);
    Ok(
        json!({"v":1,"status":"ok","events":events,"cursor":cursor,"more":more,"action_authorized":false}),
    )
}
pub fn run(root: &Path, cmd: Events) -> Result<()> {
    let mut db = clients::store(root)?;
    let watch = matches!(cmd, Events::Watch { .. });
    let result = match cmd {
        Events::Enroll(e) => ingest::enroll(root, &mut db, e)?,
        Events::Sources => ingest::sources(root, &db)?,
        Events::Publish { producer } => ingest::publish(root, &mut db, &producer)?,
        Events::Poll => ingest::poll(root, &mut db)?,
        Events::List { client, mut after } | Events::Watch { client, mut after } => {
            let generation = clients::active(root, &db, &client)?.generation;
            loop {
                let db = clients::store(root)?;
                let g = clients::active(root, &db, &client)?;
                ensure!(g.generation == generation, "unavailable");
                let page = since(&db, &g, after.as_deref())?;
                ensure!(
                    clients::active(root, &db, &client)?.generation == generation,
                    "unavailable"
                );
                if !watch || page["status"] != "ok" {
                    break page;
                }
                if page["events"] != json!([]) {
                    println!("{page}")
                }
                after = page["cursor"].as_str().map(str::to_owned);
                if page["more"] != true {
                    std::thread::sleep(Duration::from_secs(2))
                }
            }
        }
        Events::Pump { watch, .. } => loop {
            let mut db = clients::store(root)?;
            let polled = ingest::poll(root, &mut db)?;
            let count = delivery::pump(root, &mut db)?;
            let report = json!({"poll":polled,"attempts":count});
            if !watch {
                break report;
            }
            println!("{report}");
            std::thread::sleep(Duration::from_secs(2));
        },
        Events::Pending => {
            let mut stmt=db.prepare("SELECT id,client,generation,state,attempts,error,lease FROM deliveries WHERE state IN ('sending','held') ORDER BY seq LIMIT 100")?;
            let items=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"client":r.get::<_,String>(1)?,"generation":r.get::<_,i64>(2)?,
                "state":r.get::<_,String>(3)?,"attempts":r.get::<_,i64>(4)?,"error":r.get::<_,Option<String>>(5)?,"lease":r.get::<_,Option<i64>>(6)?})))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            json!({"deliveries":items})
        }
        Events::Reconcile { id, result } => {
            let state = match result {
                Resolution::Accepted => "confirmed",
                Resolution::Discarded => "discarded",
            };
            ensure!(db.execute("UPDATE deliveries SET state=?,ack=unixepoch(),lease=NULL WHERE id=? AND state='held' AND coalesce(lease,0)<=unixepoch()",[state,&id])?==1,"no matching held delivery or lease still active");
            json!({"id":id,"state":state})
        }
    };
    println!("{result}");
    Ok(())
}
