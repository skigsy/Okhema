// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Explicit selections retain their limits. The separate private startup path
//! also supports an exact single-project job created while automatic pickup is on.

use super::*;
use std::path::PathBuf;

mod advanced;
pub(crate) mod automatic;
mod learning;

#[derive(clap::Subcommand)]
pub enum Command {
    /// Start private work with the current project's evidence and confirmed app preferences
    Start(automatic::Start),
    /// Check or change automatic local pickup and rules-based reflection
    #[command(subcommand)]
    Automatic(automatic::Command),
    /// Resume the verified handoff and apply any eligible local check
    Pickup {
        #[command(flatten)]
        request: Pickup,
        /// Ask the configured offline encoder for one lead in this handoff only
        #[arg(long, requires = "topic", conflicts_with = "with")]
        advanced: bool,
        /// Return just the original Memory result, even when learning is enabled
        #[arg(long, conflicts_with = "advanced")]
        basic: bool,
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
    let dir = state.join("recall");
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
        Command::Start(args) => automatic::start(db, root, args),
        Command::Automatic(cmd) => automatic::run(db, root, cmd),
        Command::Selection(cmd) => select(db, root, cmd),
        Command::Learning(cmd) => learning::run(db, root, cmd),
        Command::Pickup {
            request,
            basic: true,
            ..
        } => super::run(db, root, super::Command::Pickup(request)),
        Command::Pickup {
            request, advanced, ..
        } => {
            let output = resume(db, root, request, advanced, advanced::rank)?;
            println!("{output}");
            Ok(())
        }
    }
}

fn basic_only(limits: &str) -> bool {
    limits
        .to_ascii_lowercase()
        .split(['.', '!', '?', ';'])
        .any(|clause| {
            let mut words = clause.split(|c: char| !c.is_alphanumeric());
            words.clone().any(|word| word == "only")
                && words.any(|word| matches!(word, "basic" | "literal" | "text"))
        })
}

fn resume(
    db: &mut Connection,
    root: &Path,
    request: Pickup,
    advanced: bool,
    rank: impl FnOnce(&Path, &str, &[(usize, String)]) -> Result<Option<Value>>,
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
        let today: String = tx.query_row("SELECT date('now')", [], |row| row.get(0))?;
        let body = record["handoff"].as_str();
        let withheld = record["limits"].as_str().is_none_or(advanced::withheld);
        let passages = body
            .filter(|_| !withheld)
            .map(|text| context::for_ranking(text, topic, &today))
            .unwrap_or_default();
        let mut detail = if withheld {
            json!({"state":"withheld", "model_calls":0})
        } else if body.is_none() {
            json!({"state": "review_required", "model_calls":0})
        } else if passages.is_empty() {
            json!({"state": "no_match", "model_calls":0})
        } else {
            tx.commit()?;
            let start = std::time::Instant::now();
            let suggestion = rank(root, topic, &passages);
            let elapsed = start.elapsed().as_millis();
            tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            require_solo(root)?;
            // A failed worker must not fall back to a stale authorization.
            let current: String = tx.query_row("SELECT date('now')", [], |row| row.get(0))?;
            ensure!(
                current == today && request.read(&tx, root)? == record,
                "pickup changed during ranking"
            );
            // The embedded worker encodes the topic plus lines in groups of eight.
            let calls = (passages.len() + 1).div_ceil(8);
            let mut result = match suggestion {
                Ok(Some(mut lead)) => {
                    lead["source"] = record["source"].clone();
                    lead["sha256"] = record["sha256"].clone();
                    lead["review_required"] = true.into();
                    json!({"state": "candidate", "lead": lead, "model_calls":calls})
                }
                Ok(None) => json!({"state": "no_match", "model_calls":calls}),
                // On timeout the caller cannot know how far the worker got.
                Err(_) => json!({"state": "unavailable", "model_calls":null}),
            };
            result["elapsed_ms"] = json!(elapsed);
            result
        };
        detail["eligible_lines"] = json!(passages.len());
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
            "recall",
            "enable",
            "desk",
            "proof",
            "--limits",
            "Draft only",
        ])?;
        let file = root.join("Handoffs/proof.md");
        fs::write(&file, "Wax pencil passed.\nPrinting stays on hold.")?;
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
                assert_eq!(body, &[(1, "Wax pencil passed.".to_owned())]);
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
                fs::write(&file, "Wax pencil passed.\nRevised proof remains on hold.")?;
                action(&["work", "checkpoint", "proof", "sam", "revised"])?;
            }
        }
        Ok(())
    }
}
