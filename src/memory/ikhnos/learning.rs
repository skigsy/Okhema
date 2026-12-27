// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A project may reuse one deterministic check after three independent
//! completed jobs support it. No archive search and no generated code.
use super::{state_dir, workspace};
use crate::{fsutil, memory, work};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{io::ErrorKind, path::Path};

mod evidence;
use evidence::Batch;

const REQUIRED: usize = 3;
const MAX_BYTES: u64 = 8192;

#[derive(clap::Subcommand)]
pub enum Command {
    /// Start or resume admitting completed batches for this exact scope
    Enable { scope: String },
    /// Admit one approved, verified archive by job ID
    Observe { scope: String, job: String },
    /// Inspect evidence, eligibility and pauses
    Status { scope: String },
    /// Stop collection and guidance without discarding references
    Off { scope: String },
    /// Remove one archive from consideration without reading it
    Withdraw { scope: String, job: String },
    /// Retire the check for this scope after an observed regression
    Regress { scope: String },
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Source {
    job: String,
    sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: u8,
    workspace: String,
    scope: String,
    paused: bool,
    retired: bool,
    sources: Vec<Source>,
}

impl Policy {
    fn load(db: &Connection, path: &Path, scope: &str) -> Result<Option<Self>> {
        if matches!(path.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound) {
            return Ok(None);
        }
        let bytes = memory::read_file(path, MAX_BYTES)?;
        ensure!(
            bytes.trim_ascii_start().starts_with(b"{"),
            "invalid learning record"
        );
        let policy: Self = serde_json::from_slice(&bytes)?;
        ensure!(
            policy.version == 1
                && policy.workspace == workspace(db)?
                && policy.scope == scope
                && policy.sources.len() <= REQUIRED,
            "learning record does not match this workspace or scope"
        );
        Ok(Some(policy))
    }

    // Reopen and verify the original sources instead of persisting a verdict.
    fn support(&self, db: &Connection, root: &Path, new_job: Option<&str>) -> Result<Vec<Batch>> {
        ensure!(
            work::checked_aliases(db, root)?.digest().is_empty(),
            "learning needs unaliased claims"
        );
        let jobs: Vec<_> = self
            .sources
            .iter()
            .map(|s| s.job.as_str())
            .chain(new_job)
            .collect();
        evidence::unselected(root, &self.workspace, &jobs)?;
        let mut batches: Vec<Batch> = Vec::new();
        for source in &self.sources {
            let (current, batch) = evidence::verify(db, root, &self.scope, &source.job)?;
            ensure!(&current == source, "observation changed");
            ensure!(
                batches.iter().all(|old| old.independent(&batch)),
                "use separate batches with different expected IDs"
            );
            batches.push(batch);
        }
        Ok(batches)
    }

    fn status(&self, db: &Connection, root: &Path) -> Value {
        let mut comparison = None;
        let state = if self.retired {
            "retired"
        } else if self.paused {
            "paused"
        } else {
            match self.support(db, root, None) {
                Err(_) => "withheld",
                Ok(batches) if batches.len() == REQUIRED => {
                    let results = evidence::compare(&batches);
                    let qualified = results.qualifies();
                    comparison = Some(results);
                    if qualified { "active" } else { "withheld" }
                }
                Ok(_) => "collecting",
            }
        };
        json!({
            "state": state, "scope": self.scope, "sources": self.sources,
            "required": REQUIRED, "comparison": comparison, "action_authorized": false,
        })
    }
}

fn filename(scope: &str) -> String {
    format!("learning-{:x}.json", Sha256::digest(scope.as_bytes()))
}

pub(super) fn run(db: &mut Connection, root: &Path, cmd: Command) -> Result<()> {
    use Command::*;
    let scope = work::scope(match &cmd {
        Enable { scope }
        | Observe { scope, .. }
        | Status { scope }
        | Off { scope }
        | Withdraw { scope, .. }
        | Regress { scope } => scope,
    })?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let path = state_dir(root, matches!(cmd, Enable { .. }))?.join(filename(&scope));
    let saved = Policy::load(&tx, &path, &scope)?;
    if matches!(cmd, Status { .. }) {
        let output = saved.map_or_else(
            || json!({"state":"disabled", "scope":scope, "action_authorized":false}),
            |p| p.status(&tx, root),
        );
        tx.commit()?;
        println!("{output}");
        return Ok(());
    }
    let mut policy = match saved {
        Some(p) => p,
        None => {
            ensure!(
                matches!(cmd, Enable { .. }),
                "enable learning for this scope first"
            );
            Policy {
                version: 1,
                workspace: workspace(&tx)?,
                scope,
                paused: false,
                retired: false,
                sources: Vec::new(),
            }
        }
    };
    match cmd {
        Status { .. } => unreachable!(),
        Enable { .. } => {
            ensure!(!policy.retired, "the method was retired after a regression");
            policy.paused = false;
        }
        Observe { job, .. } => {
            ensure!(!policy.retired && !policy.paused, "learning is inactive");
            ensure!(
                policy.sources.len() < REQUIRED,
                "three sources already recorded"
            );
            let prior = policy.support(&tx, root, Some(&job))?;
            let (source, batch) = evidence::verify(&tx, root, &policy.scope, &job)?;
            ensure!(
                prior.iter().all(|old| old.independent(&batch)),
                "need a new batch with different expected IDs"
            );
            policy.sources.push(source);
        }
        Withdraw { job, .. } => {
            let index = policy
                .sources
                .iter()
                .position(|s| s.job == job)
                .context("job is not a recorded source")?;
            policy.sources.remove(index);
        }
        Off { .. } => policy.paused = true,
        Regress { .. } => policy.retired = true,
    }
    let bytes = serde_json::to_vec(&policy)?;
    ensure!(bytes.len() as u64 <= MAX_BYTES, "learning record too large");
    fsutil::write_atomic(&path, &bytes)?;
    ensure!(
        memory::read_file(&path, MAX_BYTES)? == bytes,
        "learning record changed"
    );
    let output = policy.status(&tx, root);
    tx.commit()?;
    println!("{output}");
    Ok(())
}

pub(super) fn guidance(
    db: &Connection,
    root: &Path,
    scope: &str,
    primary: &Value,
) -> Result<Option<Value>> {
    let scope = work::scope(scope)?;
    let path = state_dir(root, false)?.join(filename(&scope));
    let Some(policy) = Policy::load(db, &path, &scope)? else {
        return Ok(None);
    };
    if policy.paused || policy.retired || policy.sources.len() != REQUIRED {
        return Ok(None);
    }
    let Some(draft) = primary["handoff"]
        .as_str()
        .and_then(|s| Batch::parse(s, "draft"))
    else {
        return Ok(None);
    };
    let Some(job) = primary["job"].as_str() else {
        return Ok(None);
    };
    let single: bool = db.query_row(
        "SELECT count(*)=1 AND min(path)=?2 FROM scopes WHERE job=?1",
        [job, &scope],
        |r| r.get(0),
    )?;
    if !single || evidence::draft_held(db, job, primary["limits"].as_str().unwrap_or_default())? {
        return Ok(None);
    }
    let Ok(support) = policy.support(db, root, None) else {
        return Ok(None);
    };
    if support.iter().any(|old| old.name == draft.name) || !evidence::compare(&support).qualifies()
    {
        return Ok(None);
    }
    let mut check = draft.check().report();
    check["sources"] = json!(policy.sources);
    check["action_authorized"] = json!(false);
    check["use"] = json!(
        "Each expected ID should appear once. Verify the lists against the original and keep all holds."
    );
    Ok(Some(check))
}
