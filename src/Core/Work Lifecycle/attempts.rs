// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Local observations of app-owned runs. The ledger alone changes ownership.
use super::*;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::io::Read;

#[derive(Subcommand)]
pub enum Command {
    /// Select the default for future bindings only
    Prefer { app: String },
    /// Attach a native readback from stdin to an active local claim
    Bind {
        id: String,
        owner: String,
        #[arg(long)]
        app: Option<String>,
    },
    /// Accept a readback only for the named attempt at its current revision
    Refresh {
        id: String,
        owner: String,
        generation: i64,
        revision: i64,
    },
    /// Continue the same native session after the previous run is fully stopped
    Next {
        id: String,
        owner: String,
        generation: i64,
        revision: i64,
    },
    /// Read the current binding or one archived generation
    Show {
        id: String,
        #[arg(long)]
        generation: Option<i64>,
    },
    /// Locate the native owner of a capability without invoking it
    Route { id: String, capability: String },
}
#[path = "../../Adapters/apps.rs"]
mod adapters;

/// Check a producer observation without binding a writer or changing a job.
pub(crate) fn event_identity(
    app: &str,
    native: &Value,
    kind: &str,
    revision: i64,
) -> Result<Value> {
    let obs = adapters::readback(app, &serde_json::to_vec(native)?)?;
    ensure!(obs.sequence == Some(revision), "unverified revision");
    let status = &native["thread"]["status"];
    let terminal = obs.stopped && obs.terminal && obs.pending == 0;
    ensure!(
        match kind {
            "run.settled" => terminal && (app == "session" || status == "completed"),
            "run.failed" => terminal && status == "failed",
            "run.needs_input" => obs.pending > 0,
            "run.input_resolved" => obs.pending == 0 && (obs.running || terminal),
            _ => false,
        },
        "native outcome unavailable"
    );
    Ok(obs.identity)
}

fn show(db: &Connection, id: &str, generation: Option<i64>) -> Result<Value> {
    let row=db.query_row(
        "SELECT app,owner,generation,revision,identity,pending,stopped,retired,running FROM app_attempts
         WHERE job=?1 AND ((?2 IS NULL AND retired=0) OR generation=?2)",params![id,generation],
        |r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,i64>(3)?,
            r.get::<_,String>(4)?,r.get::<_,u32>(5)?,r.get::<_,bool>(6)?,r.get::<_,bool>(7)?,r.get::<_,bool>(8)?)))
        .context("no matching app attempt")?;
    Ok(
        json!({"app":row.0,"owner":row.1,"generation":row.2,"revision":row.3,
        "identity":serde_json::from_str::<Value>(&row.4)?,"pending":row.5,"stopped":row.6,"retired":row.7,"running":row.8}),
    )
}

fn adapter(db: &Connection, root: &Path, app: &str) -> Result<Option<plugins::Plugin>> {
    if app == "t3" && !setup::load(root)?.plugins.iter().any(|p| p.id == app) {
        return Ok(None);
    }
    plugins::selected(db, root, app, plugins::Kind::App).map(Some)
}

pub fn run(db: &mut Connection, root: &Path, cmd: Command) -> Result<()> {
    use Command::*;
    let (id, owner, expected, next, requested) = match &cmd {
        Show { id, generation } => {
            println!("{}", show(db, id, *generation)?);
            return Ok(());
        }
        Route { id, capability } => {
            let current = show(db, id, None)?;
            let app = current["app"].as_str().context("missing app")?;
            println!(
                "{}",
                adapters::route(app, &current["identity"], capability)?
            );
            return Ok(());
        }
        Prefer { app } => {
            adapter(db, root, app)?;
            db.execute("UPDATE workspace SET app=? WHERE singleton=1", [app])?;
            return Ok(());
        }
        Bind { id, owner, app } => (id, owner, None, false, app.clone()),
        Refresh {
            id,
            owner,
            generation,
            revision,
        }
        | Next {
            id,
            owner,
            generation,
            revision,
        } => (
            id,
            owner,
            Some((*generation, *revision)),
            matches!(cmd, Next { .. }),
            None,
        ),
    };
    ensure!(
        matches!(setup::load(root)?.work, work::Backend::Local { .. }),
        "app binding needs the coordinator's attempt protocol"
    );
    let app: String = if let Some((g, r)) = expected {
        db.query_row("SELECT app FROM app_attempts WHERE job=? AND owner=? AND generation=? AND revision=? AND retired=0",
            params![id,owner,g,r],|row|row.get(0)).context("stale app attempt")?
    } else if let Some(name) = requested {
        name
    } else {
        db.query_row(
            "SELECT app FROM workspace WHERE app IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .context("choose an app explicitly")?
    };
    ensure!(
        db.prepare("SELECT 1 FROM jobs WHERE id=? AND owner=? AND state='active'")?
            .exists([id, owner])?,
        "active ownership required"
    );
    let plugin = adapter(db, root, &app)?;
    let pin = plugin
        .as_ref()
        .map(plugins::pin)
        .transpose()?
        .unwrap_or_default();
    let mut bytes = Vec::new();
    std::io::stdin().take(65537).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 65536, "readback exceeds 64 KiB");
    if let Some(p) = plugin {
        let locator = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)?
        };
        let result = plugins::call(
            root,
            &p,
            "app.observe",
            json!({"job":id,"owner":owner,"expected":expected,"next":next,"locator":locator}),
        )?;
        bytes = serde_json::to_vec(&result)?;
    }
    let obs = adapters::readback(&app, &bytes)?;
    ensure!(
        pin.is_empty() || obs.sequence.is_some(),
        "pinned app observer must supply a monotonic sequence"
    );
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !obs.stopped || next || expected.is_none() {
        work::checked_aliases(&tx, root)?;
    }
    let live: bool = tx
        .query_row(
            "SELECT deadline>unixepoch() FROM jobs WHERE id=? AND owner=? AND state='active'",
            [id, owner],
            |r| r.get(0),
        )
        .context("active ownership required")?;
    ensure!(
        live || (expected.is_some() && !next && obs.stopped),
        "expired claim accepts only a terminal receipt"
    );
    if let Some((g, r)) = expected {
        let (identity, stopped, terminal, delegated, pending, sequence): (
            String,
            bool,
            bool,
            bool,
            bool,
            Option<i64>,
        ) = tx
            .query_row(
                "SELECT identity,stopped,terminal,delegated,pending>0,native_seq FROM app_attempts WHERE job=? AND owner=? AND generation=? AND revision=? AND retired=0 AND pin=?",
                params![id, owner, g, r, pin],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .context("stale or changed binding")?;
        let old: Value = serde_json::from_str(&identity)?;
        ensure!(!delegated || obs.delegated, "missing delegation");
        let later = matches!((sequence, obs.sequence), (Some(a), Some(b)) if b > a);
        ensure!(sequence.is_none() || later, "stale native sequence");
        if !next {
            ensure!(
                !pending || obs.pending > 0 || (later && !pin.is_empty()),
                "pending decision requires verified newer evidence"
            );
            ensure!(
                !stopped && (!terminal || obs.terminal) && old == obs.identity,
                "terminal or changed native identity"
            );
            tx.execute("UPDATE app_attempts SET pending=?,stopped=?,running=?,delegated=?,terminal=?,native_seq=?,revision=revision+1 WHERE job=? AND generation=?",
                params![obs.pending,obs.stopped,obs.running,obs.delegated,obs.terminal,obs.sequence,id,g])?;
            tx.commit()?;
            return Ok(());
        }
        ensure!(
            stopped && effect::pending(&tx, id)?.is_none() && !effect::unconfirmed_run(&tx, id)?,
            "previous writer or effect unsettled"
        );

        ensure!(
            ["environmentId", "projectId", "threadId", "session"]
                .iter()
                .all(|k| old[*k] == obs.identity[*k])
                && old != obs.identity,
            "expected a distinct run in the same session"
        );
        tx.execute(
            "UPDATE app_attempts SET retired=1 WHERE job=? AND generation=?",
            params![id, g],
        )?;
    }
    ensure!(
        !tx.prepare("SELECT 1 FROM active_attempts WHERE job=?")?
            .exists([id])?,
        "job already has an active attempt"
    );
    work::event(&tx, id, owner, "bind", &app, None)?;
    tx.execute("INSERT INTO app_attempts(job,generation,owner,app,identity,revision,pending,stopped,running,since_event,delegated,terminal,pin,native_seq)
        SELECT ?1,coalesce(max(generation),0)+1,?2,?3,?4,1,?5,?6,?7,?8,?9,?10,?11,?12 FROM app_attempts WHERE job=?1",
        params![id,owner,app,obs.identity.to_string(),obs.pending,obs.stopped,obs.running,tx.last_insert_rowid(),obs.delegated,obs.terminal,pin,obs.sequence])
        .context("job or native run already bound")?;
    tx.commit()?;
    Ok(())
}

/// An observation can narrow a local claim. It never grants one.
pub fn check_writer(db: &Connection, id: &str) -> Result<()> {
    let bound: Option<(String, String)> = db
        .query_row(
            "SELECT app,pin FROM app_attempts WHERE job=? AND retired=0 AND pin<>''",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((name, pin)) = bound {
        let root = db
            .path()
            .and_then(|p| Path::new(p).parent()?.parent())
            .context("missing workspace")?;
        let p = plugins::selected(db, root, &name, plugins::Kind::App)?;
        ensure!(plugins::pin(&p)? == pin, "app registration changed");
    }
    let blocked = db
        .prepare(
            "SELECT 1 FROM active_attempts WHERE job=? GROUP BY job HAVING count(*)>1 OR min(can_write)=0",
        )?
        .exists([id])?;
    if blocked && work::valid(id) && work::file_safe(id)
        && db.prepare("SELECT 1 FROM dispatches WHERE job=?1 AND state='uncertain' AND (SELECT count(*) FROM active_attempts WHERE job=?1)=1")?.exists([id])?
        && let Some(dir)=db.path().and_then(|p| Path::new(p).parent())
        && let Ok(f)=fs::File::open(dir.join(format!("launch-{id}.lock")))
        && matches!(f.try_lock_shared(),Err(std::fs::TryLockError::WouldBlock))
    {return Ok(())}
    ensure!(!blocked, "pending native decision or inactive writer");
    Ok(())
}

/// Runs inside the same IMMEDIATE transaction as transfer, completion or cancellation.
pub fn retire(db: &Connection, root: &Path, id: &str, cmd: &work::Work) -> Result<()> {
    use work::Work::*;
    if !matches!(cmd, Transfer { .. } | Done { .. } | Cancel { .. }) {
        return Ok(());
    }
    if db
        .prepare("SELECT 1 FROM active_attempts WHERE job=? AND kind='dispatch'")?
        .exists([id])?
    {
        if matches!(cmd, Done { .. }) {
            // A handoff alone cannot settle a lost launch. The synchronous
            // worker may finish only while its launch is still in flight.
            check_writer(db, id)?;
        } else {
            ensure!(
                matches!(
                    cmd,
                    Cancel {
                        writer_stopped: true,
                        ..
                    }
                ) && effect::pending(db, id)?.is_none()
                    && !effect::unconfirmed_run(db, id)?,
                "settle native dispatch first; cancellation requires confirmed --writer-stopped"
            );
        }
    }
    let phase: Option<String> = db
        .query_row(
            "SELECT phase FROM agent_runs WHERE job=? AND retired=0",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    if matches!(phase.as_deref(), Some("running" | "stopping")) {
        ensure!(
            matches!(
                cmd,
                Transfer {
                    writer_stopped: true,
                    ..
                }
            ),
            "standalone writer unconfirmed; verify stop before transfer"
        );
        ensure!(
            effect::pending(db, id)?.is_none() && !effect::unconfirmed_run(db, id)?,
            "reconcile outstanding effects"
        );
    }
    if phase.is_some() && matches!(cmd, Transfer { .. } | Cancel { .. }) {
        db.execute(
            "UPDATE agent_runs SET phase='cancelled',retired=1 WHERE job=?",
            [id],
        )?;
        db.execute("DELETE FROM pending_assessments WHERE job=?", [id])?;
    }
    let current = db
        .query_row(
            "SELECT pending,stopped,since_event FROM app_attempts WHERE job=? AND retired=0",
            [id],
            |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, bool>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((pending, stopped, since)) = current else {
        return Ok(());
    };
    ensure!(pending == 0, "pending native decisions remain");
    ensure!(
        stopped,
        "native writer or background work not confirmed stopped"
    );
    if let Transfer {
        owner,
        writer_stopped,
        ..
    } = cmd
    {
        ensure!(*writer_stopped, "confirm --writer-stopped");
        ensure!(
            effect::pending(db, id)?.is_none() && !effect::unconfirmed_run(db, id)?,
            "reconcile outstanding effects"
        );
        let digest =
            handoff::digest(&root.join(handoff::active(root, id)?))?.context("missing handoff")?;
        let last: Option<String> = db
            .query_row(
                "SELECT digest FROM events WHERE job=? AND owner=? AND action='checkpoint'
            AND rowid>? ORDER BY rowid DESC LIMIT 1",
                params![id, owner, since],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        ensure!(
            last.as_deref() == Some(digest.as_str()),
            "checkpoint the current handoff before transfer"
        );
    }
    db.execute(
        "UPDATE app_attempts SET retired=1 WHERE job=? AND retired=0",
        [id],
    )?;
    Ok(())
}
