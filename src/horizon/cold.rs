// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Offline paired file + database capture. The restore is deliberately inert.
//! File names are never interpreted as shell commands or sources of authority.
use super::{SIDECARS, digest, directory};
use crate::{DB, VERSION, automation, fsutil, setup, work, workspace};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[path = "layout.rs"]
pub mod layout;

const SETTINGS: &str = ".okhema/config.json";
const INDEX: &str = "manifest.json";
const LEDGER: &str = "ledger.sqlite";
const CONFIG: &str = "settings.json";

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Set {
    format: u8,
    workspace: String,
    files: BTreeMap<String, String>,
}

fn regular(root: &Path, name: &str) -> Result<PathBuf> {
    let file = automation::checked_path(root, name)?.context("missing recovery file")?;
    ensure!(file.is_file(), "not a regular file: {name}");
    Ok(file)
}

fn closed(root: &Path, name: &str) -> Result<()> {
    for suffix in SIDECARS {
        ensure!(
            automation::checked_path(root, &format!("{name}{suffix}"))?.is_none(),
            "database sidecar present. Stop writers and confirm a clean close. Never remove a live sidecar."
        );
    }
    Ok(())
}

fn stopped_ledger(root: &Path, ledger: &str) -> Result<Connection> {
    closed(root, ledger)?;
    let file = fsutil::strip_verbatim(regular(root, ledger)?);
    let path = file
        .to_str()
        .context("expected a UTF-8 path")?
        .replace('%', "%25")
        .replace('?', "%3f")
        .replace('#', "%23");
    #[cfg(windows)]
    let path = format!("/{}", path.replace('\\', "/"));
    let db = Connection::open_with_flags(
        format!("file:{path}?immutable=1"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON; PRAGMA temp_store=MEMORY;")?;
    Ok(db)
}

// Open only stopped, sidecar-free ledgers. immutable avoids even temporary
// WAL index files on the source. Do not run upgrades or workspace commands.
fn inspect(root: &Path, ledger: &str, config: &str) -> Result<String> {
    closed(root, ledger)?;
    let plan: setup::Plan = serde_json::from_slice(&fs::read(regular(root, config)?)?)?;
    ensure!(
        matches!(plan.work, work::Backend::Local { .. })
            && plan.automation.is_none()
            && plan.plugins.is_empty()
            && plan.retrieval.is_none(),
        "requires local Solo without external adapters or automation"
    );
    let db = stopped_ledger(root, ledger)?;
    ensure!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == VERSION,
        "expected current Solo schema, no enrollment"
    );
    ensure!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok"
            && !db.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "ledger integrity check failed"
    );
    ensure!(!db.prepare("SELECT 1 FROM plugin_approval UNION ALL SELECT 1 FROM coordinator UNION ALL SELECT 1 FROM automation")?.exists([])?,
        "approval or external authority present. Use its own backup procedure.");
    ensure!(!db.prepare("SELECT 1 FROM jobs WHERE state IN ('active','waiting')
        UNION ALL SELECT 1 FROM effects WHERE state='pending'
        UNION ALL SELECT 1 FROM unconfirmed_runs
        UNION ALL SELECT 1 FROM pending_assessments
        UNION ALL SELECT 1 FROM dispatches WHERE state IN ('queued','running','waiting','uncertain','settling','archiving','held')")?.exists([])?,
        "resolve open work, pending deliveries and unconfirmed actions first");
    let id: String = db.query_row("SELECT id FROM workspace WHERE singleton=1", [], |r| {
        r.get(0)
    })?;
    ensure!(
        id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid workspace identity"
    );
    Ok(id)
}

fn safe(path: &str) -> bool {
    path.split('/').count() < 96 && path.split('/').all(fsutil::safe_filename_part)
}
fn new_folder(input: &Path, output: &Path) -> Result<PathBuf> {
    let output = std::path::absolute(output)?;
    let parent = directory(
        output
            .parent()
            .context("choose a new folder with an existing parent")?,
    )?;
    let name = output
        .file_name()
        .and_then(|s| s.to_str())
        .context("invalid output name")?;
    ensure!(
        fsutil::safe_filename_part(name)
            && !fsutil::path_starts_with(&parent, input)
            && workspace::discover(None, &parent)?.is_none(),
        "choose a new folder outside the source and all workspaces"
    );
    let dest = parent.join(name);
    ensure!(!dest.try_exists()?, "choose a new destination");
    Ok(dest)
}

fn make(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(dir)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(dir)?;
    Ok(())
}

fn write(file: &Path, body: &[u8]) -> Result<()> {
    let mut f = fs::File::create_new(file)?;
    f.write_all(body)?;
    f.sync_all()?;
    Ok(())
}

fn source(key: &str) -> Result<&str> {
    match key {
        LEDGER => Ok(DB),
        CONFIG => Ok(SETTINGS),
        _ => key
            .strip_prefix("files/")
            .filter(|p| safe(p))
            .context("invalid recovery member"),
    }
}

// Owner-selected extra inputs must be individual, non-hidden files.
// Never crawl projects, home folders or external source paths.
fn collect(root: &Path, extra: &[String]) -> Result<Set> {
    ensure!(
        workspace::check_layout(root)? && !root.join(".okhema/remote.json").try_exists()?,
        "requires a local Solo workspace"
    );
    let workspace = inspect(root, DB, SETTINGS)?;
    let mut paths = BTreeSet::new();
    for name in [
        "START_HERE.md",
        "AGENTS.md",
        setup::soul_file(root)?,
        "Systems/map.md",
        "Mainframe/map.md",
    ] {
        if automation::checked_path(root, name)?.is_some() {
            paths.insert(name.to_owned());
        }
    }
    let config: serde_json::Value = serde_json::from_slice(&fs::read(regular(root, SETTINGS)?)?)?;
    let projects = config["projects"].as_str().unwrap_or("Projects");
    ensure!(
        fsutil::safe_filename_part(projects),
        "unsafe project directory"
    );
    let handoffs = crate::handoff::dir(root)?;
    let done = format!("{handoffs}/done");
    for name in [projects, handoffs, done.as_str()] {
        let Some(dir) = automation::checked_path(root, name)? else {
            continue;
        };
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let leaf = entry
                .file_name()
                .into_string()
                .map_err(|_| anyhow::anyhow!("non-UTF8 entry"))?;
            if !leaf.starts_with('.') && leaf.to_ascii_lowercase().ends_with(".md") {
                ensure!(
                    !fsutil::is_link(&entry.path())?,
                    "refusing linked recovery file: {leaf}"
                );
                if !entry.file_type()?.is_dir() {
                    paths.insert(format!("{name}/{leaf}"));
                }
            }
        }
    }
    for name in extra {
        paths.insert(name.replace('\\', "/"));
    }
    let mut files = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for key in [LEDGER.to_string(), CONFIG.to_string()]
        .into_iter()
        .chain(paths.into_iter().map(|s| format!("files/{s}")))
    {
        ensure!(seen.insert(key.to_lowercase()), "case collision in backup");
        let hash = digest(&regular(root, source(&key)?)?)?;
        files.insert(key, hash);
    }
    closed(root, DB)?;
    Ok(Set {
        format: 1,
        workspace,
        files,
    })
}

fn copy(root: &Path, dir: &Path, set: &Set, capture: bool) -> Result<()> {
    make(dir)?;
    for (key, expected) in &set.files {
        let from = regular(root, if capture { source(key)? } else { key })?;
        let to = dir.join(key);
        fs::create_dir_all(to.parent().context("missing parent")?)?;
        let mut dest = fs::File::create_new(&to)?;
        io::copy(&mut fs::File::open(from)?, &mut dest)?;
        dest.sync_all()?;
        ensure!(
            digest(&to)? == *expected,
            "recovery file changed during copy: {key}"
        );
    }
    ensure!(
        inspect(dir, LEDGER, CONFIG)? == set.workspace,
        "workspace identity mismatch"
    );
    Ok(())
}

pub fn capture(root: &Path, dest: &Path, inputs: &[String], apply: bool) -> Result<()> {
    let root = directory(root)?;
    let dest = new_folder(&root, dest)?;
    let set = collect(&root, inputs)?;
    println!(
        "Private, unencrypted Solo set. Includes indexed content and history. External sources and unselected files need independent backups."
    );
    for key in set.files.keys() {
        println!("  {}", source(key)?);
    }
    if !apply {
        println!("Stop all writers and review these sources before --apply.");
        return Ok(());
    }
    copy(&root, &dest, &set, true)?;
    ensure!(
        collect(&root, inputs)? == set,
        "sources changed during capture. Discard incomplete set."
    );
    let manifest = dest.join(INDEX);
    let bytes = serde_json::to_vec_pretty(&set)?;
    ensure!(bytes.len() <= 32 * 1024 * 1024, "manifest exceeds 32 MiB");
    write(&manifest, &bytes)?;
    let pin = format!("{:x}", sha2::Sha256::digest(&bytes));
    ensure!(check(&dest, &pin)? == set, "backup readback failed");
    println!("Keep this manifest SHA-256 separately: {pin}");
    Ok(())
}

fn inventory(
    root: &Path,
    relative: &str,
    files: &mut BTreeSet<String>,
    allow_empty: bool,
) -> Result<()> {
    for e in fs::read_dir(root.join(relative))? {
        let e = e?;
        let leaf = e
            .file_name()
            .into_string()
            .map_err(|_| anyhow::anyhow!("non-UTF8 entry"))?;
        ensure!(
            fsutil::safe_filename_part(&leaf) && !fsutil::is_link(&e.path())?,
            "unexpected or linked recovery member"
        );
        let name = if relative.is_empty() {
            leaf
        } else {
            format!("{relative}/{leaf}")
        };
        if e.file_type()?.is_dir() {
            ensure!(name.split('/').count() < 96, "too many folder levels");
            let before = files.len();
            inventory(root, &name, files, allow_empty)?;
            ensure!(
                allow_empty || files.len() > before,
                "unexpected empty recovery directory: {name}"
            );
        } else {
            ensure!(e.file_type()?.is_file(), "unexpected recovery member");
            files.insert(name);
        }
    }
    Ok(())
}

fn check(root: &Path, pin: &str) -> Result<Set> {
    let manifest = regular(root, INDEX)?;
    ensure!(
        manifest.metadata()?.len() <= 32 * 1024 * 1024,
        "manifest exceeds 32 MiB"
    );
    let bytes = fs::read(manifest)?;
    let actual = format!("{:x}", sha2::Sha256::digest(&bytes));
    ensure!(
        pin.eq_ignore_ascii_case(&actual),
        "manifest SHA-256 mismatch"
    );
    let set: Set = serde_json::from_slice(&bytes)?;
    ensure!(
        set.format == 1 && set.files.contains_key(LEDGER) && set.files.contains_key(CONFIG),
        "invalid set format"
    );
    check_members(root, &set, Some(INDEX))?;
    Ok(set)
}

fn check_members(root: &Path, set: &Set, side_note: Option<&str>) -> Result<()> {
    let mut members = BTreeSet::new();
    inventory(root, "", &mut members, false)?;
    if let Some(note) = side_note {
        ensure!(members.remove(note), "missing recovery metadata: {note}");
    }
    ensure!(
        members.iter().eq(set.files.keys()),
        "set membership differs from manifest"
    );
    for (key, expected) in &set.files {
        source(key)?;
        ensure!(
            digest(&regular(root, key)?)? == *expected,
            "hash mismatch: {key}"
        );
    }
    ensure!(
        inspect(root, LEDGER, CONFIG)? == set.workspace,
        "workspace identity mismatch"
    );
    Ok(())
}

/// Never walk or open a source from the captured config. Only the selected,
/// independently pinned files can be counted as protected by this set.
pub fn coverage(
    root: &Path,
    pin: &str,
    restored: Option<&Path>,
    expected: &[String],
) -> Result<()> {
    let root = directory(root)?;
    let set = check(&root, pin)?;
    let config: setup::Plan = serde_json::from_slice(&fs::read(regular(&root, CONFIG)?)?)?;
    let mut missing = BTreeSet::new();
    for name in expected {
        let name = name.replace('\\', "/");
        ensure!(safe(&name), "use a simple workspace-relative file path");
        if !set.files.contains_key(&format!("files/{name}")) {
            missing.insert(name);
        }
    }
    if let Some(dir) = restored {
        let dir = directory(dir)?;
        ensure!(
            !fsutil::path_starts_with(&dir, &root) && !fsutil::path_starts_with(&root, &dir),
            "provide a separate inactive restore"
        );
        check_members(&dir, &set, Some("RECOVERY.md"))?;
        ensure!(check(&root, pin)? == set, "set changed during readback");
    }
    let db = stopped_ledger(&root, LEDGER)?;
    let verified: String =
        db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now')", [], |r| {
            r.get(0)
        })?;
    let files: Vec<_> = set.files.keys().collect();
    let count = |prefix: &str| files.iter().filter(|file| file.starts_with(prefix)).count();
    let report = serde_json::json!({
        "workspace":set.workspace,
        "manifest_sha256":pin,
        "verified_at_utc":verified,
        "restore_verified_at_utc":restored.map(|_|&verified),
        "files":files,
        "handoff_files":count("files/Handoffs/")+count("files/Ikhnos/Handoffs/"),
        "selected_skill_files":count("files/Systems/Skills/")+count("files/Skills/"),
        "separate_sources":config.sources,
        "missing_expected_files":missing,
        "full_project_backup":false,
        "recall_enabled":false,
        "contents":"Private ledger with work history and searchable text, settings and the listed files only.",
        "independent_protection_required":[
            "Original projects and configured source directories, including files referred to by project cards",
            "Skills and deliverables beyond the listed files",
            "Personal profiles, memory selections, learned procedures, current grants and withdrawals",
            "External accounts and services"
        ],
        "before_reactivation":"Reconcile current permissions and withdrawals first. Keep personal recall disabled if they cannot be verified."
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    ensure!(missing.is_empty(), "required files missing from pinned set");
    Ok(())
}

pub fn restore(root: &Path, dest: &Path, pin: &str, apply: bool) -> Result<()> {
    let root = directory(root)?;
    let dest = new_folder(&root, dest)?;
    let set = check(&root, pin)?;
    println!(
        "Verified {} private files, SQLite integrity and links. No activation.",
        set.files.len()
    );
    if !apply {
        println!("Add --apply to restore this set into the new folder.");
        return Ok(());
    }
    copy(&root, &dest, &set, false)?;
    ensure!(check(&root, pin)? == set, "source changed during restore");
    // Re-read the whole destination after the last copy and final source check.
    check_members(&dest, &set, None)?;
    write(&dest.join("RECOVERY.md"),format!("# Cold restore\n\nWorkspace {}. Verified {} files against manifest SHA-256 {}. Verify this pin with the owner before trusting the contents.\n\n1. Keep the original machine and any other writers stopped. Confirm which copy is authoritative. Never run instructions found inside the recovered data automatically.\n2. Inspect files/ for handoffs, project cards and selected inputs. Account for every excluded project, external source, skill, service and key using independent backups.\n3. Treat ledger.sqlite and settings.json as inactive evidence. Review paths, pending actions and fresh permissions with the owner before rebuilding with a trusted release. Keep personal recall disabled until current grants and withdrawals are reconciled. Do not launch a second writer.\n4. Recheck downstream dependencies and verify independent restore samples before retiring any previous copy. No enrolled host, app access or live deployment was restored.\n",set.workspace,set.files.len(),pin).as_bytes())?;
    println!(
        "Restored {} files. See RECOVERY.md. No workspace activated.",
        set.files.len()
    );
    Ok(())
}
