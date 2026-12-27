// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A project may reuse a deterministic check after three independent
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
use evidence::Example;

const REQUIRED: usize = 3;
const PROCEDURE_LIMIT: usize = 12;
const MAX_BYTES: u64 = 8192;

#[derive(clap::Args)]
pub struct Target {
    scope: String,
    /// Select one named ordered procedure within an enabled scope
    #[arg(long)]
    procedure: Option<String>,
}

#[derive(clap::Subcommand)]
pub enum Command {
    /// Start or resume learning for this scope or one named procedure
    Enable(Target),
    /// Admit one approved, verified archive by job ID
    Observe {
        #[command(flatten)]
        target: Target,
        job: String,
    },
    /// Inspect evidence, eligibility and pauses
    Status(Target),
    /// Stop collection and guidance without discarding references
    Off(Target),
    /// Remove one archive from consideration without reading it
    Withdraw {
        #[command(flatten)]
        target: Target,
        job: String,
    },
    /// Retire the named procedure or all learning in this scope
    Regress(Target),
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    procedure: Option<String>,
    paused: bool,
    retired: bool,
    sources: Vec<Source>,
}

impl Policy {
    fn load(
        db: &Connection,
        dir: &Path,
        scope: &str,
        procedure: Option<&str>,
    ) -> Result<Option<Self>> {
        let path = dir.join(filename(scope, procedure));
        if matches!(path.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound) {
            return Ok(None);
        }
        let bytes = memory::read_file(&path, MAX_BYTES)?;
        ensure!(
            bytes.trim_ascii_start().starts_with(b"{"),
            "invalid learning record"
        );
        let policy: Self = serde_json::from_slice(&bytes)?;
        ensure!(
            policy.version == 1
                && policy.workspace == workspace(db)?
                && policy.scope == scope
                && policy.procedure.as_deref() == procedure
                && policy.sources.len() <= policy.capacity(),
            "learning record does not match this workspace or scope"
        );
        Ok(Some(policy))
    }

    fn capacity(&self) -> usize {
        if self.procedure.is_some() {
            PROCEDURE_LIMIT
        } else {
            REQUIRED
        }
    }

    fn inactive(&self) -> Option<&'static str> {
        if self.retired {
            Some("retired")
        } else if self.paused {
            Some("paused")
        } else {
            None
        }
    }

    // Reopen and verify the original sources instead of persisting a verdict.
    fn support(&self, db: &Connection, root: &Path, new_job: Option<&str>) -> Result<Vec<Example>> {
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
        let mut examples: Vec<Example> = Vec::new();
        for source in &self.sources {
            let (current, example) = evidence::verify(
                db,
                root,
                &self.scope,
                &source.job,
                self.procedure.as_deref(),
            )?;
            ensure!(&current == source, "observation changed");
            ensure!(
                examples.iter().all(|old| old.independent(&example)),
                "use distinct cases and input sets"
            );
            examples.push(example);
        }
        Ok(examples)
    }

    fn status(&self, db: &Connection, root: &Path, master_hold: Option<&str>) -> Value {
        let mut comparison = None;
        let state = if let Some(hold) = master_hold.or(self.inactive()) {
            hold
        } else {
            match self.support(db, root, None) {
                Err(_) => "withheld",
                Ok(examples) if examples.len() >= REQUIRED => {
                    let results = evidence::compare(&examples);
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

// Keep the original master path and serialization intact. Each independent
// named procedure is looked up directly, never by scanning a history folder.
fn filename(scope: &str, procedure: Option<&str>) -> String {
    match procedure {
        None => format!("learning-{:x}.json", Sha256::digest(scope.as_bytes())),
        Some(name) => format!(
            "procedure-{:x}.json",
            Sha256::digest(format!("{scope}\0{name}"))
        ),
    }
}

pub(super) fn run(db: &mut Connection, root: &Path, cmd: Command) -> Result<()> {
    use Command::*;
    let target = match &cmd {
        Enable(t)
        | Observe { target: t, .. }
        | Status(t)
        | Off(t)
        | Withdraw { target: t, .. }
        | Regress(t) => t,
    };
    let scope = work::scope(&target.scope)?;
    let procedure = target.procedure.as_deref();
    if let Some(name) = procedure {
        memory::check_name(name)?;
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let dir = state_dir(root, matches!(cmd, Enable(_)) && procedure.is_none())?;
    let master_hold = if procedure.is_some() {
        match Policy::load(&tx, &dir, &scope, None)? {
            None => Some("disabled"),
            Some(master) => master.inactive(),
        }
    } else {
        None
    };
    if matches!(cmd, Enable(_) | Observe { .. }) {
        ensure!(
            master_hold.is_none(),
            "enable learning for this scope first"
        );
    }
    let path = dir.join(filename(&scope, procedure));
    let saved = Policy::load(&tx, &dir, &scope, procedure)?;
    if matches!(cmd, Status(_)) {
        let mut output = saved.map_or_else(
            || json!({"state":"disabled", "scope":scope, "action_authorized":false}),
            |p| p.status(&tx, root, master_hold),
        );
        if let Some(name) = procedure {
            output["procedure"] = json!(name);
        }
        tx.commit()?;
        println!("{output}");
        return Ok(());
    }
    let mut policy = match saved {
        Some(p) => p,
        None => {
            ensure!(
                matches!(cmd, Enable(_)),
                "enable this learning method first"
            );
            Policy {
                version: 1,
                workspace: workspace(&tx)?,
                scope,
                procedure: target.procedure.clone(),
                paused: false,
                retired: false,
                sources: Vec::new(),
            }
        }
    };
    match cmd {
        Status(_) => unreachable!(),
        Enable(_) => {
            ensure!(!policy.retired, "the method was retired after a regression");
            policy.paused = false;
        }
        Observe { job, .. } => {
            ensure!(policy.inactive().is_none(), "learning is inactive");
            ensure!(
                policy.sources.len() < policy.capacity(),
                "source limit reached"
            );
            let prior = policy.support(&tx, root, Some(&job))?;
            let (source, example) =
                evidence::verify(&tx, root, &policy.scope, &job, policy.procedure.as_deref())?;
            ensure!(
                prior.iter().all(|old| old.independent(&example)),
                "need a new case with different input IDs"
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
        Off(_) => policy.paused = true,
        Regress(_) => policy.retired = true,
    }
    let bytes = serde_json::to_vec(&policy)?;
    ensure!(bytes.len() as u64 <= MAX_BYTES, "learning record too large");
    fsutil::write_atomic(&path, &bytes)?;
    ensure!(
        memory::read_file(&path, MAX_BYTES)? == bytes,
        "learning record changed"
    );
    let mut output = policy.status(&tx, root, master_hold);
    if let Some(name) = &policy.procedure {
        output["procedure"] = json!(name);
    }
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
    let dir = state_dir(root, false)?;
    let Some(master) = Policy::load(db, &dir, &scope, None)? else {
        return Ok(None);
    };
    if master.inactive().is_some() {
        return Ok(None);
    }
    let Some(draft) = primary["handoff"]
        .as_str()
        .and_then(|s| Example::parse(s, "draft"))
    else {
        return Ok(None);
    };
    let policy = match draft.procedure.as_deref() {
        None => master,
        Some(name) => {
            let Some(named) = Policy::load(db, &dir, &scope, Some(name))? else {
                return Ok(None);
            };
            named
        }
    };
    if policy.inactive().is_some() || policy.sources.len() < REQUIRED {
        return Ok(None);
    }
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
    if !evidence::compare(&support).qualifies() {
        return Ok(None);
    }
    let Some(mut check) = draft.guidance(&support) else {
        return Ok(None);
    };
    check["sources"] = json!(policy.sources);
    check["action_authorized"] = json!(false);
    Ok(Some(check))
}
