// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use super::*;
use anyhow::bail;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use std::collections::BTreeMap;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "backend", rename_all = "lowercase", deny_unknown_fields)]
pub enum Backend {
    Local {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        require_verify: bool,
    },
    Host {
        workspace: String,
        command: Vec<String>,
    },
    Command {
        command: Vec<String>,
    },
}
impl Default for Backend {
    fn default() -> Self {
        Self::Local {
            require_verify: false,
        }
    }
}
#[derive(Subcommand, serde::Serialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum Work {
    /// Execute a foreground command under a live claim (host only)
    Run {
        id: String,
        owner: String,
        /// Guard an external effect by stable key. Requires a JSON receipt from the adapter
        #[arg(long)]
        #[serde(skip_serializing_if = "Option::is_none")]
        once: Option<String>,
        /// Confirm that a previous unkeyed failure was checked and is safe to repeat
        #[arg(long, conflicts_with = "once")]
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        retry_safe: bool,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Resolve a pending effect via a trusted, read-only destination lookup (host only)
    Reconcile {
        id: String,
        owner: String,
        key: String,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Reserve all paths atomically or record a waiting request. Prints the handoff path
    Claim {
        id: String,
        owner: String,
        #[arg(required = true)]
        paths: Vec<String>,
        #[arg(long)]
        brief: String,
        #[arg(long)]
        after: Vec<String>,
        #[arg(long)]
        request_id: Option<String>,
        #[arg(long)]
        incident: Option<String>,
        #[arg(long)]
        external_ref: Option<String>,
    },
    /// Acquire a waiting request after blockers clear
    Start { id: String, owner: String },
    /// Check ownership immediately before writing
    Check {
        id: String,
        owner: String,
        path: String,
    },
    /// Record the handoff file with a short note and renew for 30 minutes
    Checkpoint {
        id: String,
        owner: String,
        note: String,
    },
    /// Save the active handoff and named workspace files as a new revision (local only)
    Snapshot {
        id: String,
        owner: String,
        #[arg(long = "input", value_name = "PATH")]
        inputs: Vec<String>,
    },
    /// List saved revisions with recovery paths and byte sizes (local only)
    Snapshots { id: String },
    /// Verify a saved revision and recover copies in a new workspace directory (local only)
    Recover {
        id: String,
        revision: i64,
        destination: String,
    },
    /// Release a verified scope while retaining other claims
    Release {
        id: String,
        owner: String,
        path: String,
        evidence: String,
        #[arg(long)]
        keep: Vec<String>,
    },
    /// Transfer a stopped writer's claim and handoff to another thread
    Transfer {
        id: String,
        owner: String,
        next: String,
        note: String,
        /// Confirm independent stop verification for expired or interrupted jobs
        #[arg(long)]
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        writer_stopped: bool,
    },
    /// Close with verification evidence once the job handoff says what finished
    Done {
        id: String,
        owner: String,
        evidence: String,
        /// Registered or adopted system whose current passing verify satisfies hard proof;
        /// adds to any systems matched from the claimed paths
        #[arg(long, value_name = "SYSTEM")]
        #[serde(skip_serializing_if = "Option::is_none")]
        verify: Option<String>,
    },
    /// Retire a stopped or waiting request without satisfying dependencies
    Cancel {
        id: String,
        owner: String,
        reason: String,
        /// Independently verified the dispatched writer and descendants have stopped
        #[arg(long)]
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        writer_stopped: bool,
    },
    /// Ask every blocker of your waiting claim for what you need. Grants nothing
    Request {
        id: String,
        owner: String,
        message: String,
    },
    /// Answer a request addressed to your job
    Reply {
        id: String,
        owner: String,
        requester: String,
        message: String,
    },
    /// Attach a note to any job without taking ownership
    Note {
        id: String,
        author: String,
        text: String,
    },
    /// Read requests, replies, ready notices and new notes for an owner
    Inbox { owner: String },
    /// Read a task, its handoff summary, changed files, requests and history
    Show { id: String },
    /// List live owners, waiting requests and expired holds
    Status,
}
mod aliases;
pub use aliases::scope;
pub(super) use aliases::{ScopeAliases, covers};

/// Existing open claims without an alias event were acquired under the empty policy.
/// The policy and original paths travel with the ledger, including after a restore.
pub(super) fn checked_aliases(db: &Connection, root: &Path) -> Result<ScopeAliases> {
    let aliases = ScopeAliases::load(root)?;
    ensure!(
        !db.prepare(
            "SELECT 1 FROM jobs j WHERE state IN ('active','waiting')
             AND coalesce((SELECT json_extract(note,'$.policy') FROM events
                 WHERE job=j.id AND action='scope-aliases' ORDER BY rowid DESC LIMIT 1),'') <> ?"
        )?
        .exists([aliases.digest()])?,
        "scope-aliases.json changed during open work. Restore the original aliases and close all work before changing them"
    );
    Ok(aliases)
}

struct Reservations {
    inputs: Vec<String>,
    expanded: Vec<String>,
}

impl Reservations {
    fn new(aliases: &ScopeAliases, raw: &[String]) -> Result<Self> {
        let mut inputs = Vec::new();
        let mut expanded = std::collections::BTreeSet::new();
        for path in raw {
            let path = scope(path)?;
            ensure!(!inputs.contains(&path), "duplicate scope");
            inputs.push(path.clone());
            expanded.extend(aliases.expand(&path)?);
        }
        ensure!(!inputs.is_empty(), "use done for the final path");
        Ok(Self {
            inputs,
            expanded: expanded.into_iter().collect(),
        })
    }

    fn retained(
        db: &Connection,
        aliases: &ScopeAliases,
        id: &str,
        path: &str,
        keep: &[String],
    ) -> Result<Self> {
        let inputs: Vec<String> = if aliases.digest().is_empty() {
            paths(db, id)?
        } else {
            let previous: String = db.query_row(
                "SELECT json_extract(note,'$.inputs') FROM events WHERE job=? AND action='scope-aliases' ORDER BY rowid DESC LIMIT 1",
                [id], |r| r.get(0),
            )?;
            serde_json::from_str(&previous)?
        };
        let released = aliases.expand(path)?;
        let original = inputs.len();
        // Remove only equivalent explicit reservations. An ancestor can cover
        // several aliases while reserving an independent subtree of its own.
        let mut retained = Vec::new();
        for input in inputs {
            if aliases.expand(&input)? != released {
                retained.push(input);
            }
        }
        ensure!(retained.len() < original, "scope not held");
        for raw in keep {
            let child = scope(raw)?;
            ensure!(
                released.iter().any(|p| covers(p, &child)) && aliases.expand(raw)? != released,
                "retain a strict child only"
            );
            retained.push(child);
        }
        Self::new(aliases, &retained)
    }

    fn save(&self, db: &Connection, aliases: &ScopeAliases, id: &str, owner: &str) -> Result<()> {
        db.execute("DELETE FROM scopes WHERE job=?", [id])?;
        for path in &self.expanded {
            db.execute("INSERT INTO scopes VALUES(?,?)", [id, path])?;
        }
        let policy = aliases.digest();
        if !policy.is_empty() {
            let note = serde_json::json!({"policy":policy,"inputs":self.inputs});
            event(db, id, owner, "scope-aliases", &note.to_string(), None)?;
        }
        Ok(())
    }
}
pub(super) fn paths(db: &Connection, id: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare("SELECT path FROM scopes WHERE job=? ORDER BY path")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}
pub fn adopted_dirs(db: &Connection) -> Result<BTreeMap<String, PathBuf>> {
    let mut map = BTreeMap::new();
    let mut stmt = db.prepare("SELECT id,watch FROM systems WHERE watch IS NOT NULL")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (id, watch) = row?;
        let dir = PathBuf::from(watch);
        if dir.is_dir() {
            map.insert(id.to_lowercase(), dir);
        }
    }
    Ok(map)
}
fn details(db: &Connection, id: &str) -> Result<String> {
    job_text(db, id, true)
}

// Mutating commands and scope checks keep their single-line receipt.
fn job_text(db: &Connection, id: &str, receipt: bool) -> Result<String> {
    let (mut text, deadline, queued): (String, String, bool) = db.query_row(
        "SELECT id||' · '||owner||' · '||
            CASE WHEN state='active' AND deadline<=unixepoch() THEN 'expired (held)' ELSE state END||
            ' · '||brief||coalesce(' · request '||request_id,'')||coalesce(' · incident '||incident,'')||coalesce(' · ref '||external_ref,''),
            CASE WHEN state='active' THEN ' · expires '||datetime(deadline,'unixepoch')||' UTC' ELSE '' END,
            state='waiting' FROM jobs WHERE id=?",
        [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let waiting:String=db.query_row("SELECT coalesce(group_concat(j.id||'/'||j.owner,', '),'') FROM blockers b JOIN jobs j ON j.id=b.blocker WHERE b.job=? AND EXISTS(SELECT 1 FROM jobs q WHERE q.id=b.job AND q.state='waiting')",[id],|r|r.get(0))?;
    let inbox:String=db.query_row("SELECT coalesce(group_concat(j.id||'/'||j.owner,', '),'') FROM blockers b JOIN jobs j ON j.id=b.job WHERE b.blocker=? AND j.state='waiting'",[id],|r|r.get(0))?;
    let scope = paths(db, id)?.join(", ");
    let separator = if receipt { " · " } else { "\n  " };
    if receipt {
        text.push_str(&format!("{deadline} · {scope}"));
    } else {
        if !scope.is_empty() {
            text.push_str(&format!("\n  Scope  {scope}"));
        }
        text.push_str(&deadline);
    }
    if receipt || !waiting.is_empty() {
        text.push_str(&format!("{separator}blocked by [{waiting}]"));
    } else if queued {
        text.push_str("\n  Blockers cleared · ready to start");
    }
    if receipt || !inbox.is_empty() {
        text.push_str(&format!("{separator}waiting on you [{inbox}]"));
    }
    if let Some(status) = effect::summary(db, id)? {
        text.push_str(separator);
        text.push_str(&status);
    }
    Ok(text)
}

pub(super) fn event(
    db: &Connection,
    id: &str,
    owner: &str,
    action: &str,
    note: &str,
    digest: Option<&str>,
) -> Result<()> {
    ensure!(
        !note.trim().is_empty(),
        "provide a handoff or verification reference"
    );
    db.execute(
        "INSERT INTO events(job,owner,action,note,digest) VALUES(?,?,?,?,?)",
        params![id, owner, action, note, digest],
    )?;
    Ok(())
}
/// An event that also records the handoff file's current SHA-256.
fn record(
    db: &Connection,
    root: &Path,
    id: &str,
    owner: &str,
    action: &str,
    note: &str,
) -> Result<()> {
    event(
        db,
        id,
        owner,
        action,
        note,
        handoff::digest(&root.join(handoff::active(root, id)?))?.as_deref(),
    )
}
pub fn valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
/// Work IDs name a handoff file, so they must also be safe file names on Windows.
pub fn file_safe(id: &str) -> bool {
    let base = id
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !id.eq_ignore_ascii_case("README")
        && !matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.ends_with(|c: char| c.is_ascii_digit()))
}
fn activate(
    db: &Connection,
    root: &Path,
    adopted: &BTreeMap<String, PathBuf>,
    id: &str,
    precomputed: Option<handoff::FileState>,
) -> Result<bool> {
    let acquired = db.execute("UPDATE jobs SET state='active',deadline=unixepoch()+1800 WHERE id=?1 AND state='waiting' AND NOT EXISTS(SELECT 1 FROM blockers WHERE job=?1)",[id])? == 1;
    if acquired {
        let files = match precomputed {
            Some(files) => files,
            None => handoff::FileState::start(root, adopted, &paths(db, id)?),
        };
        save_files(db, id, &files)?;
    }
    Ok(acquired)
}
fn exists(db: &Connection, id: &str) -> Result<bool> {
    Ok(db.prepare("SELECT 1 FROM jobs WHERE id=?")?.exists([id])?)
}
fn lines(db: &Connection, sql: &str, args: impl rusqlite::Params) -> Result<Vec<String>> {
    Ok(db
        .prepare(sql)?
        .query_map(args, |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Whether the handoff file still matches the digest recorded at the last transition.
fn handoff_state(db: &Connection, file: &Path, id: &str) -> Result<String> {
    let recorded: Option<(String, String, String)> = db
        .query_row(
            "SELECT digest,action,datetime(at,'unixepoch') FROM events WHERE job=? AND digest IS NOT NULL ORDER BY rowid DESC LIMIT 1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    Ok(match (handoff::digest(file)?, recorded) {
        (None, _) => "handoff missing".into(),
        (Some(_), None) => "handoff not yet recorded".into(),
        (Some(live), Some((saved, _, _))) if live == saved => "handoff current".into(),
        (Some(_), Some((_, action, at))) => format!("handoff edited since {action} {at} UTC"),
    })
}
fn save_files(db: &Connection, id: &str, files: &handoff::FileState) -> Result<()> {
    db.execute(
        "UPDATE jobs SET file_state=? WHERE id=?",
        params![serde_json::to_string(files)?, id],
    )?;
    Ok(())
}

fn changes(
    db: &Connection,
    root: &Path,
    adopted: &BTreeMap<String, PathBuf>,
    id: &str,
    keep: &[String],
) -> Result<Option<handoff::FileState>> {
    let (state, saved): (String, Option<String>) =
        db.query_row("SELECT state,file_state FROM jobs WHERE id=?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    if state == "waiting" {
        return Ok(Some(handoff::FileState::default()));
    }
    let Some(saved) = saved else {
        return Ok(None);
    };
    let mut files: handoff::FileState = serde_json::from_str(&saved)?;
    if state == "active" {
        files.finish(root, adopted, &paths(db, id)?, keep);
    }
    Ok(Some(files))
}

// Keep the source handoff intact. Only the current worker can inherit its
// instructions, even when a restored or cancelled job has a valid receipt.
fn display_handoff(db: &Connection, file: &Path, id: &str) -> Result<Option<handoff::Summary>> {
    let Some(mut note) = handoff::read(file)? else {
        return Ok(None);
    };
    if !db
        .prepare("SELECT 1 FROM jobs WHERE id=? AND state='active' AND deadline>unixepoch()")?
        .exists([id])?
    {
        note.next = None;
        note.blocked = None;
    }
    Ok(Some(note))
}

fn show(db: &Connection, root: &Path, id: &str) -> Result<()> {
    ensure!(exists(db, id)?, "unknown work {id}");
    let adopted = adopted_dirs(db)?;
    println!("{}", job_text(db, id, false)?);
    let relative = handoff::relative(db, root, id)?;
    let file = root.join(&relative);
    println!("\n{relative} · {}", handoff_state(db, &file, id)?);
    if let Some(s) = display_handoff(db, &file, id)? {
        println!(
            "  Finished: {}",
            s.finished.as_deref().unwrap_or("not written yet")
        );
        if let Some(next) = &s.next
            && effect::next_allowed(db, id, next)?
        {
            println!("  Next: {next}");
        }
        if let Some(blocked) = s.blocked.filter(|b| Some(b) != s.next.as_ref()) {
            println!("  Blocked: {blocked}");
        }
    }
    match changes(db, root, &adopted, id, &[])? {
        Some(files) => println!("  {}", files.describe()),
        None => println!("  Changed files unavailable (no recorded baseline)"),
    }
    for line in lines(
        db,
        "SELECT 'Asked '||r.recipient||'/'||j.owner||': '||r.body||coalesce(' · reply: '||r.reply,' · no reply yet') FROM requests r JOIN jobs j ON j.id=r.recipient WHERE r.sender=?1
         UNION ALL SELECT 'Request from '||r.sender||'/'||j.owner||': '||r.body||coalesce(' · replied: '||r.reply,' · unanswered') FROM requests r JOIN jobs j ON j.id=r.sender WHERE r.recipient=?1",
        [id],
    )? {
        println!("{line}");
    }
    let history = lines(
        db,
        "SELECT datetime(at,'unixepoch')||' UTC · '||owner||' · '||action||' · '||note FROM events WHERE job=? ORDER BY rowid",
        [id],
    )?;
    if !history.is_empty() {
        println!("\nHistory");
        for line in history {
            println!("  {line}");
        }
    }
    Ok(())
}

fn open_jobs(db: &Connection) -> Result<Vec<String>> {
    lines(
        db,
        "SELECT id FROM jobs WHERE state IN ('active','waiting') ORDER BY rowid",
        [],
    )
}

pub fn handoffs(db: &Connection, root: &Path) -> Result<()> {
    let adopted = adopted_dirs(db)?;
    let open = open_jobs(db)?;
    let closed = lines(
        db,
        "SELECT j.id FROM jobs j WHERE j.state IN ('done','cancelled') ORDER BY (SELECT max(rowid) FROM events WHERE job=j.id) DESC LIMIT 5",
        [],
    )?;
    if open.is_empty() {
        println!("\nNo open work");
    }
    for (title, ids) in [("Open work", open), ("Recent handoffs", closed)] {
        if ids.is_empty() {
            continue;
        }
        println!("\n{title} · {}", ids.len());
        for id in ids {
            let relative = handoff::relative(db, root, &id)?;
            let file = root.join(&relative);
            println!("{}", job_text(db, &id, false)?);
            let state = handoff_state(db, &file, &id)?;
            let changed = changes(db, root, &adopted, &id, &[])?
                .map(|files| files.brief())
                .unwrap_or_default();
            println!("  {relative} · {state}{changed}");
            if let Some(s) = display_handoff(db, &file, &id)? {
                if let Some(finished) = s.finished {
                    println!("  finished: {finished}");
                }
                match (s.blocked, s.next) {
                    (Some(blocked), _) => println!("  {blocked}"),
                    (None, Some(next)) if effect::next_allowed(db, &id, &next)? => {
                        println!("  next: {next}")
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

fn inbox(db: &Connection, owner: &str) -> Result<()> {
    let mut found = lines(
        db,
        "SELECT 'request · '||r.sender||'/'||s.owner||' asks '||r.recipient||' · '||r.body||' · '||datetime(r.asked,'unixepoch')||' UTC · wants '||(SELECT group_concat(path,', ') FROM scopes WHERE job=r.sender)
         FROM requests r JOIN jobs me ON me.id=r.recipient JOIN jobs s ON s.id=r.sender
         WHERE me.owner=?1 AND me.state IN ('active','waiting') AND s.state='waiting' AND r.reply IS NULL ORDER BY r.asked",
        [owner],
    )?;
    found.extend(lines(
        db,
        "SELECT 'reply · '||r.recipient||'/'||o.owner||' to '||r.sender||' · '||r.reply
         FROM requests r JOIN jobs me ON me.id=r.sender JOIN jobs o ON o.id=r.recipient
         WHERE me.owner=?1 AND me.state='waiting' AND r.reply IS NOT NULL ORDER BY r.answered",
        [owner],
    )?);
    found.extend(lines(
        db,
        "SELECT 'ready · '||id||' · blockers cleared. Run work start '||id||' '||owner||', then check and reread the target'
         FROM jobs j WHERE owner=?1 AND state='waiting' AND NOT EXISTS(SELECT 1 FROM blockers WHERE job=j.id) ORDER BY rowid",
        [owner],
    )?);
    found.extend(lines(
        db,
        "SELECT 'note · '||e.owner||' on '||e.job||' · '||e.note FROM events e JOIN jobs j ON j.id=e.job
         WHERE j.owner=?1 AND j.state IN ('active','waiting') AND e.action='note' AND e.owner<>?1
         AND e.rowid>coalesce((SELECT max(rowid) FROM events WHERE job=e.job AND owner=?1 AND action<>'ready-alert'),0) ORDER BY e.rowid",
        [owner],
    )?);
    if found.is_empty() {
        println!("Inbox empty for {owner}");
    }
    for line in found {
        println!("{line}");
    }
    Ok(())
}

fn external(root: &Path, command: &[String], cmd: &Work) -> Result<()> {
    let mut input = serde_json::to_vec(cmd)?;
    input.push(b'\n');
    let stdout = process::exchange(
        root,
        command,
        &[],
        input,
        std::time::Instant::now() + Duration::from_secs(120),
        1024 * 1024,
        || Ok(()),
    )?;
    let result: serde_json::Value = serde_json::from_slice(&stdout)?;
    ensure!(
        result["ok"] == true,
        "{}",
        result["error"]
            .as_str()
            .unwrap_or("adapter declined request")
    );
    println!(
        "{}",
        result["output"]
            .as_str()
            .context("adapter response requires output")?
    );
    Ok(())
}

pub(super) fn check_active_job(
    db: &Connection,
    id: &str,
    owner: &str,
    cmd: &Work,
) -> Result<String> {
    use Work::*;
    let (state, live): (String, bool) = db
        .query_row(
            "SELECT state, deadline>unixepoch() FROM jobs WHERE id=? AND owner=?",
            [id, owner],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .context("unknown work or wrong owner")?;
    ensure!(
        matches!(state.as_str(), "waiting" | "active"),
        "ticket closed"
    );
    if !matches!(
        cmd,
        Start { .. } | Cancel { .. } | Request { .. } | Reply { .. }
    ) {
        ensure!(
            state == "active",
            "waiting for ownership. Run work start when ready"
        )
    }
    if !live
        && !matches!(
            cmd,
            Checkpoint { .. }
                | Start { .. }
                | Cancel { .. }
                | Request { .. }
                | Reply { .. }
                | Transfer {
                    writer_stopped: true,
                    ..
                }
        )
    {
        bail!("expired hold. Confirm the writer and checkpoint, or transfer with --writer-stopped")
    }
    if matches!(cmd, Checkpoint { .. } | Done { .. }) {
        ensure!(
            !db.prepare("SELECT 1 FROM active_attempts WHERE job=? AND kind='runner'")?
                .exists([id])?,
            "assessment must finish through its runner"
        );
    }
    if matches!(cmd, Check { .. } | Run { .. } | Release { .. }) {
        app::check_writer(db, id)?;
    }
    if let Some(key) = effect::pending(db, id)?
        && !matches!(
            cmd,
            Reconcile { .. }
                | Transfer {
                    writer_stopped: true,
                    ..
                }
                | Checkpoint { .. }
                | Snapshot { .. }
                | Request { .. }
                | Reply { .. }
        )
    {
        bail!("{key} unconfirmed: reconcile on the host or transfer with --writer-stopped")
    }
    if matches!(
        cmd,
        Transfer {
            writer_stopped: false,
            ..
        }
    ) && effect::unconfirmed_run(db, id)?
    {
        bail!(
            "unconfirmed command: verify the writer stopped before transfer with --writer-stopped"
        );
    }
    Ok(state)
}

fn verify_hint(system: &str) -> Option<String> {
    if system
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    {
        Some(format!("okhema verify {system} -- COMMAND"))
    } else if system
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_. ".contains(c))
    {
        Some(format!("okhema verify \"{system}\" -- COMMAND"))
    } else {
        None
    }
}

/// Hard-proof closure: every registered or adopted system matching a claimed
/// scope, plus any system named with `--verify`, needs a current passing verify
/// observation recorded during this job's ownership. Health observations from
/// probes or manual observes never satisfy or replace the latest verify.
fn require_verified_closure(
    db: &Connection,
    id: &str,
    explicit: Option<&str>,
    workspace_requires: bool,
) -> Result<()> {
    let scopes = paths(db, id)?;
    let systems: Vec<String> = lines(db, "SELECT id FROM systems ORDER BY id", [])?;
    let mut matched = std::collections::BTreeSet::new();
    for scope in &scopes {
        for system in &systems {
            let lower = system.to_lowercase();
            if *scope == lower
                || scope
                    .strip_prefix(&lower)
                    .is_some_and(|rest| rest.starts_with('/'))
            {
                matched.insert(system.clone());
            }
        }
    }
    if let Some(name) = explicit {
        let name = name.trim();
        ensure!(
            !name.is_empty(),
            "provide a verify system name for --verify"
        );
        ensure!(
            systems.iter().any(|system| system == name),
            "unknown verify system {name}. Register or adopt it first, or check the exact name with okhema report"
        );
        matched.insert(name.to_owned());
    }
    ensure!(
        !matched.is_empty(),
        "hard proof is on (work.require_verify), but no registered or adopted system covers the claimed paths: {}. Adopt or register the project, pass --verify NAME to work done with a registered or adopted system, or remove work.require_verify from .okhema/config.json",
        scopes.join(", ")
    );
    let (start, started): (Option<i64>, Option<String>) = db.query_row(
        "SELECT max(at), datetime(max(at),'unixepoch') FROM events WHERE job=? AND action IN ('claimed','start')",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let start = start.context("missing ownership start for hard proof")?;
    let started = started.unwrap_or_default();
    let mut problems = Vec::new();
    let mut fixes = Vec::new();
    let mut manual_fixes = Vec::new();
    for system in &matched {
        let Some(evidence::Verification {
            state,
            evidence,
            at,
            minutes,
            current,
            when,
        }) = evidence::verification(db, system)?
        else {
            match verify_hint(system) {
                Some(hint) => fixes.push(hint),
                None => manual_fixes.push(system.clone()),
            }
            problems.push(format!("{system}: no verify recorded"));
            continue;
        };
        let reason = if state != "ok" {
            format!("latest verify is {state} at {when} UTC ({evidence})")
        } else if at < start {
            format!("latest ok verify predates this job's ownership start at {started} UTC")
        } else if !current {
            format!("latest ok verify is stale for its {minutes}-minute check window")
        } else {
            continue;
        };
        match verify_hint(system) {
            Some(hint) => fixes.push(hint),
            None => manual_fixes.push(system.clone()),
        }
        problems.push(format!("{system}: {reason}"));
    }
    let reason = if workspace_requires {
        "hard proof is on (work.require_verify)"
    } else {
        "hard proof is on for this job via --verify"
    };
    let disable = if workspace_requires {
        " Remove work.require_verify from .okhema/config.json only if this workspace no longer wants hard proof."
    } else {
        ""
    };
    let mut advice = String::new();
    if !fixes.is_empty() {
        advice.push_str(&format!("Run {}, then retry.", fixes.join(" and ")));
    }
    if !manual_fixes.is_empty() {
        if !advice.is_empty() {
            advice.push(' ');
        }
        advice.push_str(&format!(
            "For {}, pass the exact system ID from `okhema report` to `okhema verify` with COMMAND; the ID contains shell-special characters.",
            manual_fixes.join(", ")
        ));
    }
    ensure!(
        problems.is_empty(),
        "{reason}, so work done stays blocked:\n  {}\n{advice}{disable}",
        problems.join("\n  ")
    );
    Ok(())
}

pub fn run(db: &mut Connection, root: &Path, cmd: Work) -> Result<()> {
    execute(db, root, cmd, true)
}

/// A foreground runner cannot queue a claim or write a blocked handoff.
pub fn finish_assessment(
    tx: &Connection,
    root: &Path,
    id: &str,
    owner: &str,
    digest: &str,
) -> Result<()> {
    ensure!(
        paths(tx, id)? == checked_aliases(tx, root)?.expand(&handoff::active(root, id)?)?,
        "assessment can only own its handoff"
    );
    ensure!(
        handoff::digest(&root.join(handoff::active(root, id)?))?.as_deref() == Some(digest),
        "assessment changed"
    );
    ensure!(
        effect::pending(tx, id)?.is_none() && !effect::unconfirmed_run(tx, id)?,
        "reconcile outstanding effects"
    );
    handoff::archive_check(root, id)?;
    ensure!(tx.execute("UPDATE jobs SET state='done' WHERE id=? AND state='active' AND owner=? AND deadline>unixepoch()",[id,owner])?==1,"lost assessment claim");
    event(
        tx,
        id,
        owner,
        "done",
        "read-only receipt assessment",
        Some(digest),
    )?;
    Ok(())
}

pub fn claim_now(db: &mut Connection, root: &Path, cmd: Work) -> Result<()> {
    ensure!(
        matches!(cmd, Work::Claim { .. }),
        "expected an immediate claim"
    );
    execute(db, root, cmd, false)
}

fn execute(db: &mut Connection, root: &Path, cmd: Work, allow_wait: bool) -> Result<()> {
    use Work::*;
    let _dispatch_guard = if matches!(
        cmd,
        Cancel {
            writer_stopped: true,
            ..
        }
    ) {
        Some(pulse::lock(root)?)
    } else {
        None
    };
    let explicit_verify = match &cmd {
        Done { verify, .. } => verify.clone(),
        _ => None,
    };
    if let Some(name) = &explicit_verify {
        ensure!(
            !name.trim().is_empty(),
            "provide a verify system name for --verify"
        );
    }
    let plan = setup::load(root)?;
    plugins::guard(db, &plan)?;
    let work = &plan.work;
    ensure!(
        !matches!(work, Backend::Host { .. }),
        "use the coordinator host"
    );
    let require_verify = matches!(
        work,
        Backend::Local {
            require_verify: true
        }
    );
    if let Backend::Command { command } = work {
        ensure!(
            !matches!(
                cmd,
                Run { once: Some(_), .. }
                    | Run {
                        retry_safe: true,
                        ..
                    }
                    | Reconcile { .. }
                    | Transfer {
                        writer_stopped: true,
                        ..
                    }
            ),
            "guarded actions and interrupted transfers require the local work ledger"
        );
        ensure!(
            !matches!(cmd, Snapshot { .. } | Snapshots { .. } | Recover { .. }),
            "job snapshots require a local work ledger"
        );
        ensure!(
            !db.prepare("SELECT 1 FROM jobs WHERE state IN ('active','waiting')")?
                .exists([])?,
            "resolve local claims before switching backends"
        );
        ensure!(
            !db.prepare(
                "SELECT 1 FROM dispatches WHERE state IN ('queued','running','waiting','uncertain','settling','archiving','held')"
            )?
            .exists([])?,
            "resolve pending dispatches before switching backends"
        );
        plugins::approved(db, root, &plan)?;
        return external(root, command, &cmd);
    }

    // Read-only commands use deferred reads (never BEGIN IMMEDIATE) and keep disk I/O lock-free.
    match &cmd {
        Status => {
            use std::io::IsTerminal;
            let jobs = open_jobs(db)?;
            if !jobs.is_empty() {
                println!("Open work · {}", jobs.len());
                for job in jobs {
                    println!("{}", job_text(db, &job, false)?);
                }
            } else if std::io::stdout().is_terminal() {
                println!("No open work. Run okhema brief to catch up.");
            }
            return Ok(());
        }

        Show { id } => return show(db, root, id),
        Snapshots { id } => {
            ensure!(exists(db, id)?, "unknown work {id}");
            return evidence::list(db, id);
        }
        Recover {
            id,
            revision,
            destination,
        } => {
            return evidence::recover(db, root, id, *revision, destination);
        }
        Inbox { owner } => return inbox(db, owner),
        Check { id, owner, path } => {
            let tx = db.transaction()?;
            checked_aliases(&tx, root)?;
            check_active_job(&tx, id, owner, &cmd)?;
            let requested = scope(path)?;
            ensure!(
                paths(&tx, id)?.iter().any(|p| covers(p, &requested)),
                "path outside claim"
            );
            println!("{}", details(&tx, id)?);
            return Ok(());
        }
        _ => {}
    }

    let lock_path = match &cmd {
        Run { id, .. }
        | Reconcile { id, .. }
        | Snapshot { id, .. }
        | Transfer { id, .. }
        | Release { id, .. }
        | Cancel { id, .. }
        | Done { id, .. } => {
            ensure!(valid(id) && file_safe(id), "invalid work id");
            Some(root.join(format!(".okhema/run-{id}.lock")))
        }
        _ => None,
    };
    let mut lock_guard = if let Some(ref p) = lock_path {
        let lock = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(p)?;
        lock.try_lock().context("foreground job still running")?;
        Some(lock)
    } else {
        None
    };

    if matches!(cmd, Run { .. } | Reconcile { .. }) {
        return effect::run(root, db, &cmd);
    }

    let adopted = adopted_dirs(db)?;

    let aliases = checked_aliases(db, root)?;

    // Perform potentially large disk reads/hashing *before* opening BEGIN IMMEDIATE.
    let pre_staged_snapshot = if let Snapshot { id, owner, inputs } = &cmd {
        check_active_job(db, id, owner, &cmd)?;
        Some(evidence::stage(root, &adopted, id, inputs)?)
    } else {
        None
    };
    let pre_claim_baseline = if let Claim {
        paths: raw_paths, ..
    } = &cmd
    {
        let reservations = Reservations::new(&aliases, raw_paths)?;
        let files = handoff::FileState::start(root, &adopted, &reservations.expanded);
        Some((reservations, files))
    } else {
        None
    };
    let pre_start_baseline = if let Start { id, owner } = &cmd {
        check_active_job(db, id, owner, &cmd)?;
        Some(handoff::FileState::start(root, &adopted, &paths(db, id)?))
    } else {
        None
    };
    let pre_finished_files = match &cmd {
        Release {
            id,
            owner,
            path,
            keep,
            ..
        } => {
            check_active_job(db, id, owner, &cmd)?;
            let retained = Reservations::retained(db, &aliases, id, path, keep)?;
            changes(db, root, &adopted, id, &retained.expanded)?
        }
        Done { id, owner, .. } | Cancel { id, owner, .. } => {
            check_active_job(db, id, owner, &cmd)?;
            changes(db, root, &adopted, id, &[])?
        }
        _ => None,
    };

    let contract_version = if let Done { id, .. } = &cmd {
        contracts::before_close(root, db, id)?
    } else {
        None
    };
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure!(
        checked_aliases(&tx, root)? == aliases,
        "scope-aliases.json changed during work"
    );
    let mut scaffold_after_commit: Option<(String, String)> = None;
    let mut archive_after_commit: Option<String> = None;

    let id = match &cmd {
        Note { id, author, text } => {
            ensure!(valid(author), "use a short author ID");
            ensure!(exists(&tx, id)?, "unknown work {id}");
            // Coalesce an immediate retry. After another event the same words can
            // reverse a decision or renew a hold that the owner already reviewed.
            let seen = tx
                .prepare(
                    "SELECT 1 FROM events WHERE job=?1 AND owner=?2 AND action='note' AND note=?3
                     AND rowid=(SELECT max(rowid) FROM events WHERE job=?1)",
                )?
                .exists(params![id, author, text])?;
            if !seen {
                event(&tx, id, author, "note", text, None)?;
            }
            id
        }
        Claim {
            id,
            owner,
            paths: raw_paths,
            brief,
            after,
            request_id,
            incident,
            external_ref,
        } => {
            ensure!(!brief.trim().is_empty(), "provide a brief");
            ensure!(
                valid(id) && valid(owner),
                "use short unique thread and work IDs"
            );
            ensure!(
                file_safe(id),
                "start the work ID with a letter or digit and avoid README and device names such as con or nul"
            );
            ensure!(
                !tx.prepare("SELECT 1 FROM jobs WHERE lower(id)=lower(?)")?
                    .exists([id])?,
                "ID already registered. Work IDs ignore case. Read work show before resuming"
            );
            ensure!(
                [request_id, incident, external_ref]
                    .into_iter()
                    .flatten()
                    .all(|v| !v.trim().is_empty()),
                "empty work metadata"
            );
            setup::check_dir(&root.join(handoff::dir(root)?))?;
            tx.execute(
                "INSERT INTO jobs(id,owner,brief,state,request_id,incident,external_ref) VALUES(?,?,?,'waiting',?,?,?)",
                params![id, owner, brief, request_id, incident, external_ref],
            )
            .context("ID already registered. Read work show before resuming")?;
            let (reservations, files) = pre_claim_baseline.context("missing claim baseline")?;
            reservations.save(&tx, &aliases, id, owner)?;
            for dependency in after {
                ensure!(id != dependency, "self dependency");
                tx.execute("INSERT INTO needs VALUES(?,?)", [id, dependency])
                    .context("prerequisites must already exist")?;
            }
            let state = if activate(&tx, root, &adopted, id, Some(files))? {
                "claimed"
            } else {
                "requested"
            };
            ensure!(
                allow_wait || state == "claimed",
                "handoff path already claimed"
            );
            let initial_digest = handoff::initial_digest(root, id, brief)?;
            event(
                &tx,
                id,
                owner,
                state,
                &format!("{brief} · paths {raw_paths:?} · after {after:?}"),
                Some(&initial_digest),
            )?;
            scaffold_after_commit = Some((id.clone(), brief.clone()));
            id
        }
        Start { id, owner }
        | Checkpoint { id, owner, .. }
        | Snapshot { id, owner, .. }
        | Release { id, owner, .. }
        | Transfer { id, owner, .. }
        | Done { id, owner, .. }
        | Cancel { id, owner, .. }
        | Request { id, owner, .. }
        | Reply { id, owner, .. } => {
            let state = check_active_job(&tx, id, owner, &cmd)?;
            app::retire(&tx, root, id, &cmd)?;
            match &cmd {
                Start { .. } => {
                    ensure!(
                        activate(&tx, root, &adopted, id, pre_start_baseline)?,
                        "cannot start · {}",
                        details(&tx, id)?
                    );
                    event(&tx, id, owner, "start", "acquired", None)?;
                }
                Checkpoint { note, .. } => {
                    if app::check_writer(&tx, id).is_ok() {
                        tx.execute(
                            "UPDATE jobs SET deadline=unixepoch()+1800 WHERE id=?1
                             AND NOT EXISTS(SELECT 1 FROM app_attempts WHERE job=?1 AND retired=0 AND (terminal=1 OR jobs.deadline<=unixepoch()))
                             AND NOT EXISTS(SELECT 1 FROM active_attempts WHERE job=?1 AND (can_write=0 OR jobs.deadline<=unixepoch()))",
                            [id],
                        )?;
                    }
                    record(&tx, root, id, owner, "checkpoint", note)?;
                }
                Snapshot { inputs, .. } => {
                    let staged = pre_staged_snapshot.context("missing staged snapshot")?;
                    let (revision, digest) = evidence::store(&tx, id, staged)?;
                    let note = format!(
                        "revision {revision} · handoff and {} input(s)",
                        inputs.len()
                    );
                    event(&tx, id, owner, "snapshot", &note, Some(&digest))?;
                    tx.commit()?;
                    println!(
                        "Saved {note}. Recover with: okhema work recover {id} {revision} NEW_FOLDER"
                    );
                    return Ok(());
                }
                Transfer {
                    next,
                    note,
                    writer_stopped,
                    ..
                } => {
                    ensure!(!note.trim().is_empty(), "provide a handoff");
                    ensure!(valid(next) && owner != next, "supply a different thread ID");
                    tx.execute(
                        "UPDATE jobs SET owner=?,deadline=unixepoch()+1800 WHERE id=?",
                        [next, id],
                    )?;
                    if *writer_stopped {
                        // A takeover is not a checkpoint of the interrupted writer's draft.
                        event(
                            &tx,
                            id,
                            owner,
                            "transfer",
                            &format!("{next} · writer stopped · {note}"),
                            None,
                        )?;
                    } else {
                        record(
                            &tx,
                            root,
                            id,
                            owner,
                            "transfer",
                            &format!("{next} · {note}"),
                        )?;
                    }
                }
                Release {
                    path,
                    evidence,
                    keep,
                    ..
                } => {
                    let p = scope(path)?;
                    if let Some(files) = pre_finished_files {
                        save_files(&tx, id, &files)?;
                    }
                    let retained = Reservations::retained(&tx, &aliases, id, path, keep)?;
                    contracts::retain_required(&tx, id, &retained.expanded)?;
                    retained.save(&tx, &aliases, id, owner)?;
                    ensure!(!evidence.trim().is_empty(), "provide evidence");
                    event(
                        &tx,
                        id,
                        owner,
                        "release",
                        &format!("{p} · retained {keep:?} · {evidence}"),
                        None,
                    )?;
                }
                Done { evidence, .. }
                | Cancel {
                    reason: evidence, ..
                } => {
                    let done = matches!(cmd, Done { .. });
                    if done {
                        ensure!(
                            handoff::read(&root.join(handoff::active(root, id)?))?
                                .is_some_and(|s| s.finished.is_some()),
                            "write what finished at the top of {} before closing. Put checks under ## Verification and the next action under ## Next",
                            handoff::active(root, id)?
                        );
                        contracts::check_closure(&tx, id, owner, contract_version)?;
                        if require_verify || explicit_verify.is_some() {
                            require_verified_closure(
                                &tx,
                                id,
                                explicit_verify.as_deref(),
                                require_verify,
                            )?;
                        }
                    }
                    handoff::archive_check(root, id)?;
                    let state = if done { "done" } else { "cancelled" };
                    if let Some(files) = pre_finished_files {
                        save_files(&tx, id, &files)?;
                    }
                    tx.execute("UPDATE jobs SET state=? WHERE id=?", [state, id])?;
                    record(&tx, root, id, owner, state, evidence)?;
                    archive_after_commit = Some(id.clone());
                }
                Request { message, .. } => {
                    ensure!(
                        state == "waiting",
                        "send requests from a waiting claim. Your claim already holds its paths"
                    );
                    ensure!(!message.trim().is_empty(), "say what you need");
                    let blockers: Vec<String> = lines(
                        &tx,
                        "SELECT DISTINCT b.blocker||'/'||j.owner FROM blockers b JOIN jobs j ON j.id=b.blocker WHERE b.job=? ORDER BY 1",
                        [id],
                    )?;
                    ensure!(
                        !blockers.is_empty(),
                        "nothing blocks this claim. Run work start"
                    );
                    tx.execute(
                        "INSERT INTO requests(sender,recipient,body) SELECT DISTINCT ?1,blocker,?2 FROM blockers WHERE job=?1
                         ON CONFLICT(sender,recipient) DO UPDATE SET
                         reply=CASE WHEN body=excluded.body THEN reply END,
                         answered=CASE WHEN body=excluded.body THEN answered END,
                         body=excluded.body, asked=unixepoch()",
                        params![id, message],
                    )?;
                    event(
                        &tx,
                        id,
                        owner,
                        "request",
                        &format!("asked {}: {message}", blockers.join(", ")),
                        None,
                    )?;
                }
                Reply {
                    requester, message, ..
                } => {
                    ensure!(!message.trim().is_empty(), "write a reply");
                    ensure!(
                        tx.execute(
                            "UPDATE requests SET reply=?1, answered=unixepoch() WHERE sender=?2 AND recipient=?3",
                            params![message, requester, id],
                        )? == 1,
                        "no request from {requester} to {id}. Read work inbox {owner}"
                    );
                    event(
                        &tx,
                        id,
                        owner,
                        "reply",
                        &format!("to {requester}: {message}"),
                        None,
                    )?;
                }
                _ => unreachable!(),
            }
            id
        }
        _ => unreachable!(),
    };
    let receipt = details(&tx, id)?;
    let pre_archive_state = matches!(
        cmd,
        Checkpoint { .. } | Transfer { .. } | Done { .. } | Cancel { .. }
    )
    .then(|| handoff_state(&tx, &root.join(handoff::active(root, id)?), id))
    .transpose()?;
    tx.commit()?;

    if let Some((job_id, brief)) = scaffold_after_commit {
        handoff::scaffold(root, &job_id, &brief)?;
    }
    if let Some(job_id) = archive_after_commit {
        handoff::archive(root, &job_id)?;
        drop(lock_guard.take());
        if let Some(p) = lock_path {
            let _ = fs::remove_file(p);
        }
    }

    println!("{receipt}");
    let final_state = if matches!(cmd, Claim { .. }) {
        Some(handoff_state(
            db,
            &root.join(handoff::active(root, id)?),
            id,
        )?)
    } else {
        pre_archive_state
    };
    if let Some(state) = final_state {
        println!("Handoff {} · {state}", handoff::relative(db, root, id)?);
    }
    Ok(())
}
pub fn import_completed(
    tx: &rusqlite::Transaction<'_>,
    id: &str,
    brief: &str,
    digest: &str,
) -> Result<()> {
    tx.execute(
        "INSERT INTO jobs(id,owner,brief,state) VALUES(?,'import',?,'done')",
        params![id, brief],
    )?;
    tx.execute(
        "INSERT INTO events(job,owner,action,note,digest) VALUES(?,'import','done',?,?)",
        params![id, brief, digest],
    )?;
    Ok(())
}
