// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A local name selects one job. The ledger and the original handoff supply the evidence.
use crate::{fsutil, work};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{ErrorKind, Read},
    path::Path,
};

mod recall;

#[derive(clap::Subcommand)]
pub enum Command {
    /// Give an active job a local name and record its restrictions
    Enable {
        name: String,
        job: String,
        #[arg(long, value_name = "TEXT")]
        limits: String,
    },
    /// Verify the selected job's checkpoint and read its original handoff
    Read { name: String },
    /// Read the sole selected handoff for an exact active claim, e.g. Projects/studio
    Pickup { scope: String },
    /// Show the restrictions and current receipt without reading the handoff
    Status { name: String },
    /// Select an active job using the current receipt
    Select {
        name: String,
        job: String,
        #[arg(long, value_name = "RECEIPT")]
        previous: String,
    },
    /// Pause recall and keep the restrictions
    Off { name: String },
    /// Resume with the exact saved restrictions
    Resume {
        name: String,
        #[arg(long, value_name = "TEXT")]
        limits: String,
    },
}

const MAX_REFERENCE: u64 = 8192;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    version: u8,
    workspace: String,
    name: String,
    job: String,
    limits: String,
    enabled: bool,
    revision: String,
}

fn metadata(path: &Path) -> Result<fs::Metadata> {
    let meta = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            meta.file_attributes() & 0x0400 == 0,
            "unexpected reparse point"
        );
    }
    Ok(meta)
}

fn check_dir(path: &Path) -> Result<()> {
    ensure!(metadata(path)?.is_dir(), "expected an unlinked directory");
    Ok(())
}

fn read_file(path: &Path, max: u64) -> Result<Vec<u8>> {
    let meta = metadata(path)?;
    ensure!(
        meta.is_file() && !fsutil::has_hard_links(path)?,
        "expected an unlinked regular file"
    );
    ensure!(meta.len() <= max, "memory file too large");
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(max + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= max, "memory file too large");
    Ok(bytes)
}

fn check_name(name: &str) -> Result<()> {
    ensure!(
        name.len() <= 64
            && name.starts_with(|c: char| c.is_ascii_alphanumeric())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b))
            && fsutil::safe_filename_part(name)
            && !matches!(name, "com0" | "lpt0"),
        "use a lowercase memory name starting with a letter or digit"
    );
    Ok(())
}

fn check_limits(limits: &str) -> Result<()> {
    ensure!(
        !limits.trim().is_empty()
            && limits.chars().count() <= 480
            && !limits.chars().any(char::is_control),
        "supply restrictions in one line of up to 480 characters"
    );
    Ok(())
}

fn active(db: &Connection, job: &str) -> Result<()> {
    ensure!(
        work::valid(job)
            && work::file_safe(job)
            && db
                .prepare("SELECT 1 FROM jobs WHERE id=? AND state='active'")?
                .exists([job])?,
        "select an active job"
    );
    Ok(())
}

fn load(path: &Path, name: &str) -> Result<(Reference, Vec<u8>)> {
    let bytes = read_file(path, MAX_REFERENCE)?;
    ensure!(
        bytes.trim_ascii_start().starts_with(b"{"),
        "invalid memory reference"
    );
    let item: Reference =
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("invalid memory reference"))?;
    ensure!(
        item.version == 1
            && item.name == name
            && work::valid(&item.job)
            && work::file_safe(&item.job)
            && item.revision.len() == 32
            && item.revision.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid memory reference"
    );
    check_limits(&item.limits)?;
    Ok((item, bytes))
}

fn receipt(db: &Connection, job: &str, bytes: &[u8]) -> Result<String> {
    let latest: i64 = db.query_row(
        "SELECT coalesce(max(rowid), 0) FROM events WHERE job=?",
        [job],
        |row| row.get(0),
    )?;
    let hash = Sha256::new()
        .chain_update(bytes)
        .chain_update(latest.to_be_bytes());
    Ok(format!("{:x}", hash.finalize()))
}

// Only the exact reservation supplied by the writer can select a private handoff.
// Scope aliases can reserve extra paths for coordination, including other projects.
fn pickup(
    db: &Connection,
    root: &Path,
    dir: &Path,
    workspace: &str,
    scope: &str,
) -> Result<(Reference, Vec<u8>)> {
    let key = work::scope(scope)?;
    let aliases = work::checked_aliases(db, root)?;
    let job: String = db
        .prepare("SELECT job FROM scopes JOIN jobs ON id=job WHERE path=? AND state='active'")?
        .query_one([&key], |row| row.get(0))
        .context("pickup needs one active job with this exact scope")?;
    if !aliases.digest().is_empty() {
        let inputs: String = db.query_row(
            "SELECT json_extract(note,'$.inputs') FROM events WHERE job=? AND action='scope-aliases' ORDER BY rowid DESC LIMIT 1",
            [&job], |row| row.get(0),
        )?;
        ensure!(
            serde_json::from_str::<Vec<String>>(&inputs)?.contains(&key),
            "use the original claimed scope"
        );
    }

    // A second name can carry different limits, even when paused. Never pick a winner.
    check_dir(dir)?;
    let mut selected = None;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .context("invalid memory name")?;
        check_name(name)?;
        let (item, bytes) = load(&path, name)?;
        ensure!(
            item.workspace == workspace,
            "reference belongs to another workspace"
        );
        if item.job == job {
            ensure!(
                selected.is_none(),
                "multiple selections for this job. Review their limits"
            );
            selected = Some((item, bytes));
        }
    }
    selected.context("no selection for this job. Keep current holds in force")
}

pub fn run(db: &mut Connection, root: &Path, cmd: Command) -> Result<()> {
    use Command::*;
    // Keep the reference and its checkpoint read under the same lock as work checkpoint.
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let workspace: String =
        tx.query_row("SELECT id FROM workspace WHERE singleton=1", [], |row| {
            row.get(0)
        })?;
    let state = root.join(".okhema");
    check_dir(root)?;
    check_dir(&state)?;
    let dir = state.join("memory");
    let (name, resolved) = match &cmd {
        Pickup { scope } => {
            let found = pickup(&tx, root, &dir, &workspace, scope)?;
            (found.0.name.clone(), Some(found))
        }
        Enable { name, .. }
        | Read { name }
        | Status { name }
        | Select { name, .. }
        | Off { name }
        | Resume { name, .. } => (name.clone(), None),
    };
    check_name(&name)?;
    let path = dir.join(format!("{name}.json"));
    let (mut item, mut bytes) = if let Some(selected) = resolved {
        selected
    } else if let Enable { job, limits, .. } = &cmd {
        active(&tx, job)?;
        check_limits(limits)?;
        if let Err(e) = fs::create_dir(&dir)
            && e.kind() != ErrorKind::AlreadyExists
        {
            return Err(e.into());
        }
        check_dir(&dir)?;
        ensure!(
            matches!(path.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound),
            "memory reference already exists or is inaccessible"
        );
        (
            Reference {
                version: 1,
                workspace: workspace.clone(),
                name,
                job: job.clone(),
                limits: limits.clone(),
                enabled: true,
                revision: String::new(),
            },
            Vec::new(),
        )
    } else {
        check_dir(&dir)?;
        load(&path, &name)?
    };

    ensure!(
        item.workspace == workspace,
        "reference belongs to another workspace"
    );
    let mut output = json!({});
    let changed = match cmd {
        Enable { .. } => true,
        Status { .. } => false,
        Read { .. } | Pickup { .. } => {
            ensure!(item.enabled, "memory is paused");
            output = recall::read(&tx, root, &item.job)?;
            ensure!(output.is_object(), "invalid memory evidence");
            if let Pickup { scope } = &cmd {
                ensure!(
                    pickup(&tx, root, &dir, &workspace, scope)?.1 == bytes,
                    "selection changed during pickup"
                );
            }
            false
        }
        Select { job, previous, .. } => {
            ensure!(item.enabled, "memory is paused");
            ensure!(
                previous == receipt(&tx, &item.job, &bytes)?,
                "stale receipt. Review memory status"
            );
            active(&tx, &job)?;
            let changed = item.job != job;
            item.job = job;
            changed
        }
        Off { .. } => std::mem::replace(&mut item.enabled, false),
        Resume { limits, .. } => {
            ensure!(item.limits == limits, "supply the exact saved restrictions");
            !std::mem::replace(&mut item.enabled, true)
        }
    };

    if changed {
        item.revision = tx.query_row("SELECT hex(randomblob(16))", [], |r| r.get(0))?;
        bytes = serde_json::to_vec(&item)?;
        ensure!(
            bytes.len() as u64 <= MAX_REFERENCE,
            "memory reference too large"
        );
    }
    output["receipt"] = receipt(&tx, &item.job, &bytes)?.into();
    if changed {
        fsutil::write_atomic(&path, &bytes)?;
    }
    ensure!(
        bytes == read_file(&path, MAX_REFERENCE)?,
        "memory reference changed"
    );
    tx.commit()?;

    output["name"] = item.name.into();
    output["limits"] = item.limits.into();
    output["enabled"] = item.enabled.into();
    output["action_authorized"] = false.into();
    if item.enabled {
        output["job"] = item.job.into();
    }
    println!("{output}");
    Ok(())
}
