// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Optional read-only agent. Claims, transfer fences and closure remain in the work ledger.
use super::*;
use rusqlite::params;
use serde_json::{Value, json};
use std::time::Instant;
use work::Work;
#[path = "../../Adapters/model.rs"]
mod provider;
use provider::{Provider, Reply};

const OWNER: &str = "okhema-runner";

#[derive(clap::Args)]
pub struct Options {
    /// Offline receipt reader or an approved model plugin ID
    #[arg(long)]
    provider: String,
    /// Total budget across all turns in seconds
    #[arg(long,default_value_t=30,value_parser=clap::value_parser!(u64).range(1..=120))]
    timeout: u64,
}
#[derive(clap::Args)]
pub struct Start {
    id: String,
    task: String,
    /// Only this registered system's most recent observation is available
    #[arg(long)]
    system: String,
    #[command(flatten)]
    options: Options,
}
#[derive(clap::Args)]
pub struct Resume {
    id: String,
    /// Explicitly allow a new model attempt after a failed or cancelled one
    #[arg(long)]
    retry: bool,
    /// Independently confirmed a crashed writer and its provider have stopped
    #[arg(long)]
    writer_stopped: bool,
    /// Reconfirm an expired assessment after reconciling its previous writer
    #[arg(long)]
    renew: bool,
    #[command(flatten)]
    options: Options,
}

fn local_only(root: &Path) -> Result<()> {
    ensure!(
        matches!(setup::load(root)?.work, work::Backend::Local { .. }),
        "standalone runner requires the local work ledger"
    );
    Ok(())
}
fn fence(root: &Path, id: &str) -> Result<fs::File> {
    ensure!(work::valid(id) && work::file_safe(id), "invalid job id");
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(format!(".okhema/run-{id}.lock")))?;
    lock.try_lock()
        .context("another foreground attempt is active")?;
    Ok(lock)
}
fn live(root: &Path, db: &Connection, id: &str) -> Result<()> {
    ensure!(
        db.prepare(
            "SELECT 1 FROM jobs WHERE id=? AND owner=? AND state='active' AND deadline>unixepoch()"
        )?
        .exists([id, OWNER])?,
        "inactive assessment"
    );
    ensure!(
        effect::pending(db, id)?.is_none() && !effect::unconfirmed_run(db, id)?,
        "unresolved action"
    );
    ensure!(
        db.prepare("SELECT 1 FROM scopes WHERE job=? AND path=?")?
            .exists([id, &work::scope(&handoff::active(root, id)?)?])?,
        "missing handoff claim"
    );
    ensure!(
        !db.prepare("SELECT 1 FROM app_attempts WHERE job=? AND retired=0")?
            .exists([id])?,
        "job already bound to an app"
    );
    Ok(())
}
fn digest(root: &Path, id: &str) -> Result<String> {
    setup::check_dir(&root.join(handoff::dir(root)?))?;
    let path = root.join(handoff::active(root, id)?);
    ensure!(!fsutil::is_link(&path)? && path.is_file(), "unsafe handoff");
    handoff::digest(&path)?.context("missing handoff")
}

pub fn start(db: &mut Connection, root: &Path, s: Start) -> Result<()> {
    local_only(root)?;
    let provider = Provider::parse(db, root, &s.options.provider)?;
    let lock = fence(root, &s.id)?;
    ensure!(
        !s.task.trim().is_empty() && s.task.len() <= 4096 && s.system.len() <= 256,
        "invalid task or scope"
    );
    ensure!(
        db.prepare("SELECT 1 FROM systems WHERE id=?")?
            .exists([&s.system])?,
        "unknown system"
    );
    ensure!(
        !root.join(handoff::active(root, &s.id)?).try_exists()?,
        "existing handoff; inspect work show"
    );
    work::claim_now(
        db,
        root,
        Work::Claim {
            id: s.id.clone(),
            owner: OWNER.into(),
            paths: vec![handoff::active(root, &s.id)?],
            brief: s.task.clone(),
            after: vec![],
            request_id: None,
            incident: None,
            external_ref: None,
        },
    )?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    work::checked_aliases(&tx, root)?;
    live(root, &tx, &s.id)?;
    let hash = digest(root, &s.id)?;
    ensure!(
        fs::read_to_string(root.join(handoff::active(root, &s.id)?))?
            == handoff::template_body(&s.id, &s.task),
        "unexpected owner edits"
    );
    tx.execute(
        "INSERT INTO agent_runs(job,system,generation,phase,digest) VALUES(?,?,1,'running',?)",
        params![s.id, s.system, hash],
    )?;
    work::event(
        &tx,
        &s.id,
        OWNER,
        "agent-start",
        "read-only attempt 1",
        Some(&hash),
    )?;
    tx.commit()?;
    Attempt {
        id: s.id,
        system: s.system,
        task: s.task,
        generation: 1,
        lock,
    }
    .execute(db, root, provider, s.options.timeout)
}

pub fn resume(db: &mut Connection, root: &Path, r: Resume) -> Result<()> {
    local_only(root)?;
    ensure!(r.retry, "review the handoff and explicitly confirm --retry");
    let lock = fence(root, &r.id)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;

    let (system,task,phase,generation,hash):(String,String,String,i64,String)=tx.query_row(
        "SELECT a.system,j.brief,a.phase,a.generation,a.digest FROM agent_runs a JOIN jobs j ON a.job=j.id WHERE a.job=? AND a.retired=0",
        [&r.id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?)))?;
    if r.renew {
        ensure!(
            matches!(phase.as_str(), "paused" | "cancelled")
                || (r.writer_stopped && matches!(phase.as_str(), "running" | "stopping")),
            "confirm the previous writer stopped before renewing an interrupted assessment"
        );
        let current = digest(root, &r.id)?;
        if current != hash {
            use sha2::{Digest, Sha256};
            let body: String = tx
                .query_row(
                    "SELECT body FROM pending_assessments WHERE job=? AND generation=?",
                    params![r.id, generation],
                    |row| row.get(0),
                )
                .context("handoff changed; reconcile before renewal")?;
            ensure!(
                current == format!("{:x}", Sha256::digest(body.as_bytes())),
                "handoff changed; reconcile before renewal"
            );
        }
        ensure!(tx.execute("UPDATE jobs SET deadline=unixepoch()+1800 WHERE id=? AND owner=? AND state='active' AND deadline<=unixepoch()",[&r.id,OWNER])?==1,"expected an expired assessment");
        work::event(
            &tx,
            &r.id,
            OWNER,
            "renew",
            "explicit assessment recovery",
            Some(&current),
        )?;
    }
    work::checked_aliases(&tx, root)?;
    live(root, &tx, &r.id)?;
    if tx
        .prepare("SELECT 1 FROM pending_assessments WHERE job=?")?
        .exists([&r.id])?
    {
        tx.commit()?;
        return Attempt {
            id: r.id,
            system,
            task,
            generation,
            lock,
        }
        .publish(db, root);
    }
    let provider = Provider::parse(&tx, root, &r.options.provider)?;
    ensure!(
        phase != "complete",
        "receipt already stored; inspect work show"
    );
    ensure!(
        matches!(phase.as_str(), "paused" | "cancelled") || r.writer_stopped,
        "unknown provider outcome; confirm --writer-stopped before retry"
    );
    ensure!(
        digest(root, &r.id)? == hash,
        "handoff changed; reconcile before retry"
    );
    tx.execute(
        "UPDATE agent_runs SET generation=generation+1,phase='running' WHERE job=?",
        [&r.id],
    )?;
    work::event(
        &tx,
        &r.id,
        OWNER,
        "agent-resume",
        &format!("read-only attempt {}", generation + 1),
        Some(&hash),
    )?;
    tx.commit()?;
    Attempt {
        id: r.id,
        system,
        task,
        generation: generation + 1,
        lock,
    }
    .execute(db, root, provider, r.options.timeout)
}
pub fn cancel(db: &Connection, root: &Path, id: &str) -> Result<()> {
    local_only(root)?;
    ensure!(
        db.execute(
            "UPDATE agent_runs SET phase='stopping' WHERE job=? AND phase='running'
        AND EXISTS(SELECT 1 FROM jobs WHERE id=? AND state='active' AND owner=?)",
            params![id, id, OWNER]
        )? == 1,
        "no running standalone attempt"
    );
    println!("Stop requested. Inspect work show {id} for the checkpoint.");
    Ok(())
}
struct Attempt {
    id: String,
    system: String,
    task: String,
    generation: i64,
    lock: fs::File,
}

impl Attempt {
    fn solve(
        &self,
        root: &Path,
        db: &Connection,
        provider: Provider,
        until: Instant,
    ) -> Result<(String, Value)> {
        let mut receipt = None;
        let mut history: Option<Vec<Value>> = None;
        let check = || {
            ensure!(Instant::now() < until, "provider timed out");
            ensure!(
                db.prepare(
                    "SELECT 1 FROM agent_runs WHERE job=? AND generation=? AND phase='running'"
                )?
                .exists(params![self.id, self.generation])?,
                "attempt stopped"
            );
            Ok(())
        };
        for _ in 0..3 {
            live(root, db, &self.id)?;
            let mut request = provider::request(&self.task, &self.system, receipt.as_ref());
            if let Some(ref rows) = history {
                request["history"] = json!(rows);
            } else if receipt.is_some() {
                request["tools"] = json!(["history"]);
            }
            match provider.reply(request, check, until)? {
                Reply::Read { tool, system } => {
                    ensure!(system == self.system, "tool or scope denied");
                    check()?;
                    live(root, db, &self.id)?;
                    match tool.as_str() {
                        "latest_observation" if receipt.is_none() => {
                            receipt = Some(evidence::observation(db, &self.system)?)
                        }
                        "history" if receipt.is_some() && history.is_none() => {
                            history = Some(evidence::history(db, &self.system)?);
                        }
                        _ => anyhow::bail!("tool or scope denied"),
                    }
                }
                Reply::Finish { answer } => {
                    let proof = receipt.context("no cited observation")?;
                    let Some(n) = proof["id"].as_i64() else {
                        return Ok((
                            "Status unconfirmed. No observation recorded. Obtain a fresh receipt."
                                .into(),
                            proof,
                        ));
                    };
                    let state = proof["state"].as_str().context("state")?;
                    let freshness = if proof["stale"] == true || state == "unknown" {
                        "Current status unconfirmed. Last recorded state"
                    } else {
                        "Recorded state"
                    };
                    let mut report = format!(
                        "{freshness} {state} · observation #{n} · {} UTC · {}\n\n> {}",
                        proof["utc"].as_str().context("time")?,
                        proof["kind"].as_str().context("kind")?,
                        line(proof["evidence"].as_str().context("evidence")?)
                    );
                    if !answer.trim().is_empty() && proof["stale"] == false && state != "unknown" {
                        report.push_str(&format!(
                            "\n\nProvider suggestion (unverified)\n\n> {}",
                            line(&answer)
                        ));
                    }
                    if let Some(rows) = history {
                        let refs = rows
                            .iter()
                            .map(|r| format!("#{}", r["id"]))
                            .collect::<Vec<_>>()
                            .join(", ");
                        report.push_str(&format!("\n\nHistory reviewed · {refs}"));
                    }
                    return Ok((report, proof));
                }
            }
        }
        anyhow::bail!("turn limit reached")
    }
    fn execute(
        self,
        db: &mut Connection,
        root: &Path,
        provider: Provider,
        seconds: u64,
    ) -> Result<()> {
        let until = Instant::now() + Duration::from_secs(seconds);
        let mut result = self.solve(root, db, provider, until);
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let active = work::checked_aliases(&tx, root).and_then(|_| live(root, &tx, &self.id));
        let (phase, hash): (String, String) = tx.query_row(
            "SELECT phase,digest FROM agent_runs WHERE job=? AND generation=?",
            params![self.id, self.generation],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if let Err(e) = active.and_then(|_| {
            ensure!(
                digest(root, &self.id)? == hash,
                "handoff edited; result withheld"
            );
            Ok(())
        }) {
            tx.execute(
                "UPDATE agent_runs SET phase='paused' WHERE job=? AND generation=?",
                params![self.id, self.generation],
            )?;
            tx.commit()?;
            return Err(e);
        }
        if let Ok((_, proof)) = &result
            && evidence::observation(&tx, &self.system)? != *proof
        {
            result = Err(anyhow::anyhow!(
                "observation superseded; retry for current evidence"
            ));
        }
        let (state, report) = if phase == "stopping" {
            (
                "cancelled",
                "Cancelled. No completion confirmed.".to_owned(),
            )
        } else if let Ok((text, _)) = &result {
            ("complete", text.clone())
        } else {
            (
                "paused",
                "Provider stopped without a verified result. Review before retry.".to_owned(),
            )
        };
        let content = format!(
            "# {}\n\n{}\n\n## Verification\n\nSystem {} · read-only attempt {} · {}\n",
            line(&self.task),
            report,
            line(&self.system),
            self.generation,
            state
        );
        if state == "complete" {
            let (_, proof) = result?;
            tx.execute(
                "INSERT INTO pending_assessments VALUES(?,?,?,?,?)",
                params![self.id, self.generation, content, proof.to_string(), hash],
            )?;
            tx.execute(
                "UPDATE agent_runs SET phase='paused' WHERE job=?",
                [&self.id],
            )?;
            tx.commit()?;
            return self.publish(db, root);
        }
        fsutil::write_atomic(
            &root.join(handoff::active(root, &self.id)?),
            content.as_bytes(),
        )?;
        let new_hash = digest(root, &self.id)?;
        tx.execute(
            "UPDATE agent_runs SET phase=?1,digest=?2,retired=(?1='complete') WHERE job=?3 AND retired=0",
            params![state, new_hash, self.id],
        )?;
        work::event(
            &tx,
            &self.id,
            OWNER,
            "checkpoint",
            &format!("attempt {} {state}", self.generation),
            Some(&new_hash),
        )?;
        tx.commit()?;
        if state == "cancelled" {
            anyhow::bail!("attempt cancelled")
        }
        Err(result.unwrap_err())
    }

    fn publish(self, db: &mut Connection, root: &Path) -> Result<()> {
        use sha2::{Digest, Sha256};
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        work::checked_aliases(&tx, root)?;
        live(root, &tx, &self.id)?;
        let (body,proof,previous):(String,String,String)=tx.query_row(
            "SELECT p.body,p.proof,p.previous FROM pending_assessments p JOIN agent_runs a ON a.job=p.job AND a.generation=p.generation WHERE p.job=? AND p.generation=? AND a.retired=0 AND a.phase='paused'",
            params![self.id,self.generation],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        let current = digest(root, &self.id)?;
        let expected = format!("{:x}", Sha256::digest(body.as_bytes()));
        ensure!(
            current == previous || current == expected,
            "handoff edited; pending assessment preserved"
        );
        if evidence::observation(&tx, &self.system)? != serde_json::from_str::<Value>(&proof)? {
            tx.execute("DELETE FROM pending_assessments WHERE job=?", [&self.id])?;
            tx.execute(
                "UPDATE agent_runs SET digest=? WHERE job=?",
                params![current, self.id],
            )?;
            work::event(
                &tx,
                &self.id,
                OWNER,
                "superseded",
                "source changed before publication",
                Some(&current),
            )?;
            tx.commit()?;
            anyhow::bail!("superseded receipt; inspect before a fresh retry");
        }
        handoff::archive_check(root, &self.id)?;
        if current != expected {
            fsutil::write_atomic(
                &root.join(handoff::active(root, &self.id)?),
                body.as_bytes(),
            )?;
        }
        tx.execute(
            "UPDATE agent_runs SET phase='complete',retired=1,digest=? WHERE job=?",
            params![expected, self.id],
        )?;
        work::event(
            &tx,
            &self.id,
            OWNER,
            "checkpoint",
            "verified assessment",
            Some(&expected),
        )?;
        work::finish_assessment(&tx, root, &self.id, OWNER, &expected)?;
        tx.execute("DELETE FROM pending_assessments WHERE job=?", [&self.id])?;
        tx.commit()?;
        handoff::archive(root, &self.id)?;
        drop(self.lock);
        println!("{body}");
        Ok(())
    }
}
fn line(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(2048)
        .collect()
}
