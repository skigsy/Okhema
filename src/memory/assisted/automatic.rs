// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Private agent startup. Enabling never imports prior work or starts a service.
use super::*;
use crate::{profile, reader, setup};
use rusqlite::OptionalExtension;

#[derive(clap::Subcommand)]
pub enum Command {
    /// Check automatic startup without opening a private profile
    Status,
    /// Enable private startup for new work, preserving existing pauses
    On,
    /// Stop automatic pickup and reflection, preserving originals and settings
    Off,
}

#[derive(clap::Args)]
pub struct Start {
    /// Exact project path under this workspace's projects folder
    scope: String,
    /// Current private app. Only confirmed preferences for this app are returned.
    #[arg(long)]
    app: String,
    /// Exact activity identifier for confirmed contextual preferences
    #[arg(long)]
    context: Option<String>,
    /// Actual condition. Omit when unknown to withhold advice with exceptions.
    #[arg(long, requires = "context")]
    condition: Option<String>,
    /// Withhold today's profile and observed patterns, for example when reviewing older work
    #[arg(long)]
    skip_preferences: bool,
    /// Look for this subject within the same project
    #[arg(long)]
    topic: Option<String>,
    /// Include a specific project decision journal in topic navigation
    #[arg(long, requires="topic", value_parser=["DECISIONS.md","docs/DECISIONS.md"])]
    journal: Option<String>,
    /// Another wording of the same subject in the same handoff
    #[arg(long, requires = "topic")]
    alternate: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Setting {
    workspace: String,
    enabled: bool,
    // A job begun before activation or during a pause is never enrolled retroactively.
    after_event: i64,
}

const FILE: &str = "automatic.json";

fn load_setting(db: &Connection, root: &Path) -> Result<Option<Setting>> {
    let path = state_dir(root, false)?.join(FILE);
    if matches!(path.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound) {
        return Ok(None);
    }
    let bytes = read_file(&path, MAX_REFERENCE)?;
    let saved: Setting =
        serde_json::from_slice(&bytes).context("invalid automatic pickup setting")?;
    ensure!(
        saved.workspace == workspace(db)? && saved.after_event >= 0,
        "automatic pickup setting belongs to another workspace or is invalid"
    );
    Ok(Some(saved))
}

pub(crate) fn enabled(db: &Connection, root: &Path) -> Result<bool> {
    Ok(setup::load(root)?.private_solo() && load_setting(db, root)?.is_some_and(|s| s.enabled))
}

fn save(db: &Connection, root: &Path, enabled: bool) -> Result<()> {
    let path = state_dir(root, true)?.join(FILE);
    let setting = Setting {
        workspace: workspace(db)?,
        enabled,
        after_event: db.query_row("SELECT coalesce(max(rowid),0) FROM events", [], |row| {
            row.get(0)
        })?,
    };
    let bytes = serde_json::to_vec(&setting)?;
    fsutil::write_atomic(&path, &bytes)?;
    ensure!(
        bytes == read_file(&path, MAX_REFERENCE)?,
        "automatic pickup setting changed"
    );
    Ok(())
}

pub(crate) fn enable_new(db: &Connection, root: &Path) -> Result<()> {
    ensure!(
        load_setting(db, root)?.is_none(),
        "unexpected automatic pickup setting"
    );
    save(db, root, true)
}

pub(super) fn run(db: &mut Connection, root: &Path, cmd: Command) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let eligible = setup::load(root)?.private_solo();
    let current = load_setting(&tx, root)?.is_some_and(|s| s.enabled);
    match cmd {
        Command::Status => {}
        Command::On => {
            ensure!(
                eligible,
                "automatic pickup requires a private Solo installation"
            );
            if !current {
                save(&tx, root, true)?;
            }
        }
        Command::Off if current => save(&tx, root, false)?,
        Command::Off => {}
    }
    let enabled = enabled(&tx, root)?;
    tx.commit()?;
    println!(
        "{}",
        json!({"enabled":enabled, "eligible":eligible, "action_authorized":false})
    );
    Ok(())
}

// A paused or ambiguous selection must never turn into implicit permission.
// Keep these checks under the same write lock as checkpoint and selection changes.
fn selection(
    db: &Connection,
    root: &Path,
    key: &str,
    job: &str,
) -> Result<Option<(Reference, Vec<u8>)>> {
    let dir = root.join(".okhema/memory");
    if matches!(dir.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound) {
        return Ok(None);
    }
    let mut selected = None;
    let mut same_scope = db.prepare("SELECT 1 FROM scopes WHERE job=? AND path=?")?;
    pickup::visit_references(&dir, &workspace(db)?, |reference, bytes| {
        if reference.job == job {
            ensure!(
                selected.is_none(),
                "multiple selections for this job. Review their limits"
            );
            ensure!(reference.enabled, "memory is paused");
            selected = Some((reference, bytes));
        } else if !reference.enabled && same_scope.exists([&reference.job, key])? {
            anyhow::bail!("memory is paused for a job in this scope");
        }
        Ok(())
    })?;
    Ok(selected)
}

fn handoff(db: &Connection, root: &Path, key: &str, args: &Start, after: i64) -> Result<Value> {
    let query = args
        .topic
        .as_deref()
        .map(|t| (t, args.alternate.as_deref()));
    pickup::validate(query)?;
    work::checked_aliases(db, root)?;
    // A newer job, including a cancellation, prevents fallback to older instructions.
    let candidate: Option<(String, String, i64)> = db
        .query_row(
            "SELECT j.id,j.state,(SELECT min(rowid) FROM events WHERE job=j.id)
         FROM jobs j JOIN scopes s ON s.job=j.id
         WHERE s.path=? AND j.state <> 'waiting'
         ORDER BY j.state='active' DESC, j.rowid DESC LIMIT 1",
            [key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((job, state, first)) = candidate else {
        return Ok(Value::Null);
    };
    if first <= after || state == "cancelled" {
        return Ok(Value::Null);
    }
    ensure!(work::valid(&job) && work::file_safe(&job), "invalid job");
    ensure!(
        work::paths(db, &job)? == [key]
            && !db
                .prepare(
                    "SELECT 1 FROM events WHERE job=? AND action IN ('release','scope-aliases')"
                )?
                .exists([&job])?,
        "automatic pickup requires a single original scope without releases or aliases"
    );
    let reference = selection(db, root, key, &job)?;
    let done = state == "done";
    if !done
        && !db
            .prepare("SELECT 1 FROM events WHERE job=? AND action='checkpoint'")?
            .exists([&job])?
    {
        return Ok(json!({"state":"awaiting_checkpoint", "action_authorized":false}));
    }
    let mut record = recall::verified(db, root, &job, done)?;
    if let Some((item, bytes)) = reference {
        let stamp = receipt(db, &job, &bytes)?;
        describe(&mut record.meta, item, stamp);
    } else {
        let binding = serde_json::to_vec(&(workspace(db)?, key, &job, after))?;
        record.meta["receipt"] = receipt(db, &job, &binding)?.into();
        record.meta["limits"] = "Private project context. Verify original decisions, ownership and holds before acting.".into();
        record.meta["job"] = json!(job);
        record.meta["action_authorized"] = false.into();
    }
    record.meta["state"] = state.into();
    pickup::annotate(db, std::slice::from_mut(&mut record), query)?;
    let mut output = record.finish();
    if let Some(topic) = &args.topic
        && let Some(body) = output["handoff"].as_str()
        && output["limits"]
            .as_str()
            .is_some_and(|s| !advanced::withheld(s))
    {
        output["decision_trails"] = reader::handoff_trails(body, topic);
    }
    if !done && let Some(check) = learning::guidance(db, root, key, &output)? {
        output["learning"] = check;
    }
    Ok(output)
}

pub(super) fn start(db: &mut Connection, root: &Path, args: Start) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let plan = setup::load(root)?;
    let Some(setting) = load_setting(&tx, root)?.filter(|s| s.enabled && plan.private_solo())
    else {
        tx.commit()?;
        println!("{}", json!({"enabled":false,"action_authorized":false}));
        return Ok(());
    };
    let scope = args.scope.replace('\\', "/");
    let key = reader::scope_key(&scope)?;
    ensure!(
        scope.starts_with(&format!("{}/", plan.projects)),
        "use an exact path under the configured projects directory"
    );
    let evidence = handoff(&tx, root, &key, &args, setting.after_event)?;
    let (preferences, suggest) = profile::preferences(
        root,
        &key,
        &args.app,
        args.context.as_deref(),
        args.condition.as_deref(),
        args.skip_preferences,
    )?;
    let matched_topics =
        reader::matched_topics(&preferences, args.topic.as_deref().unwrap_or_default());
    let today: String = tx.query_row("SELECT date('now')", [], |row| row.get(0))?;
    let (guides, observed) = reader::project_guides(
        root,
        &scope,
        args.topic.as_deref(),
        args.journal.as_deref(),
        &today,
        suggest,
    )?;
    tx.commit()?;
    println!(
        "{}",
        json!({"enabled":true, "scope":scope, "project_guides":guides, "evidence":evidence,
        "observed_patterns":observed,
        "matched_topics":matched_topics,"preferences":preferences, "action_authorized":false})
    );
    Ok(())
}
