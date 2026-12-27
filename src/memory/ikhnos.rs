// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! The approved active selection is the only source for pickup. Optional
//! reading aids cannot widen it, replace its limits or authorize a next step.

use super::*;
use std::path::PathBuf;

mod advanced;
mod learning;

#[derive(clap::Subcommand)]
pub enum Command {
    /// Resume the verified handoff and apply any eligible local check
    Pickup {
        #[command(flatten)]
        request: Pickup,
        /// Ask the configured offline encoder for one lead in this handoff only
        #[arg(long, requires = "topic", conflicts_with = "with")]
        advanced: bool,
    },
    /// Manage reuse of verified checks for an exact project scope
    #[command(subcommand)]
    Learning(learning::Command),
    #[command(flatten)]
    Selection(Selection),
}

fn state_dir(root: &Path, create: bool) -> Result<PathBuf> {
    let state = root.join(".okhema");
    check_dir(root)?;
    check_dir(&state)?;
    let dir = state.join("ikhnos");
    if create
        && let Err(e) = fs::create_dir(&dir)
        && e.kind() != ErrorKind::AlreadyExists
    {
        return Err(e.into());
    }
    if create || !matches!(dir.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound) {
        check_dir(&dir)?;
    }
    Ok(dir)
}

pub fn run(db: &mut Connection, root: &Path, cmd: Command) -> Result<()> {
    require_solo(root)?;
    match cmd {
        Command::Selection(cmd) => select(db, root, cmd),
        Command::Learning(cmd) => learning::run(db, root, cmd),
        Command::Pickup { request, advanced } => {
            let output = resume(db, root, request, advanced, advanced::rank)?;
            println!("{output}");
            Ok(())
        }
    }
}

fn resume(
    db: &mut Connection,
    root: &Path,
    request: Pickup,
    advanced: bool,
    rank: impl FnOnce(&Path, &str, &str) -> Result<Option<Value>>,
) -> Result<Value> {
    let mut tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut record = request.read(&tx, root)?;
    if advanced {
        let topic = request.topic.as_deref().context("supply a topic")?;
        ensure!(
            request.with.is_empty(),
            "advanced lookup needs one selection"
        );
        // Never run an encoder on a withheld or truncated original. Do not
        // hold the ledger lock while waiting for an optional process.
        let detail = if let Some(body) = record["handoff"].as_str() {
            tx.commit()?;
            let suggestion = rank(root, topic, body);
            tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            require_solo(root)?;
            // Even a failed worker must not fall back to stale evidence.
            ensure!(
                request.read(&tx, root)? == record,
                "pickup changed during ranking"
            );
            match suggestion {
                Ok(Some(mut lead)) => {
                    lead["source"] = record["source"].clone();
                    lead["sha256"] = record["sha256"].clone();
                    json!({"state": "candidate", "lead": lead})
                }
                Ok(None) => json!({"state": "no_match"}),
                Err(_) => json!({"state": "unavailable"}),
            }
        } else {
            json!({"state": "review_required"})
        };
        record["advanced"] = detail;
    }
    match learning::guidance(&tx, root, &request.scope, &record) {
        Ok(Some(check)) => record["learning"] = check,
        Ok(None) => {}
        Err(_) => record["learning"] = json!({"state": "withheld", "action_authorized": false}),
    }
    tx.commit()?;
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cli, DB, connect, execute, setup};
    use clap::Parser;

    #[test]
    fn concurrent_pauses_and_replacements_cancel_even_failed_ranking() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let root = folder.path().join("studio");
        setup::install(&root, setup::Plan::default(), true, setup::Preview::Quiet)?;
        let action = |args: &[&str]| -> Result<()> {
            let args = std::iter::once("okhema").chain(args.iter().copied());
            execute(
                &root,
                connect(&root.join(DB), false)?,
                Cli::try_parse_from(args)?.command,
            )
        };
        action(&[
            "work", "claim", "proof", "sam", "badges", "--brief", "Proof",
        ])?;
        action(&[
            "ikhnos",
            "enable",
            "desk",
            "proof",
            "--limits",
            "Draft only",
        ])?;
        let file = root.join("Handoffs/proof.md");
        fs::write(&file, "Wax pencil passed. Printing stays on hold.")?;
        action(&["work", "checkpoint", "proof", "sam", "checked"])?;
        let mut db = connect(&root.join(DB), false)?;
        for pause in [false, true] {
            let request = Pickup {
                scope: "badges".into(),
                topic: Some("water test".into()),
                with: vec![],
                alternate: None,
            };
            let mut called = false;
            let result = resume(&mut db, &root, request, true, |_, _, body| {
                called = true;
                assert!(body.contains("Wax pencil"));
                if pause {
                    // A second connection must be able to take the write lock.
                    action(&["memory", "off", "desk"]).unwrap();
                    anyhow::bail!("encoder failed");
                }
                fs::write(&file, "Superseded by a different proof.").unwrap();
                action(&["work", "checkpoint", "proof", "sam", "correction"]).unwrap();
                Ok(Some(json!({"line":1})))
            });
            assert!(called && result.is_err());
            if !pause {
                fs::write(&file, "Wax pencil passed. Revised proof remains on hold.")?;
                action(&["work", "checkpoint", "proof", "sam", "revised"])?;
            }
        }
        Ok(())
    }
}
