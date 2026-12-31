// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A local name selects one job. The ledger and the original handoff supply the evidence.
use crate::{fsutil, work};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{ErrorKind, Read},
    path::Path,
};

mod context;
pub(crate) use context::iso;
pub mod assisted;
mod pickup;
mod recall;

#[derive(clap::Subcommand)]
pub enum Command {
    #[command(flatten)]
    Selection(Selection),
    /// Read the sole selected handoff for an exact active claim, e.g. Projects/studio
    Pickup(Pickup),
}

#[derive(clap::Args)]
#[group(skip)]
pub struct Pickup {
    scope: String,
    /// Also verify this approved exact scope. Repeat for up to four related jobs.
    #[arg(long, value_name = "SCOPE")]
    with: Vec<String>,
    /// Point to one passage worth checking within these handoffs.
    #[arg(long, value_name = "WORDS")]
    topic: Option<String>,
    /// Also look for a second wording of that subject within the same originals.
    #[arg(long, requires = "topic", value_name = "WORDS")]
    alternate: Option<String>,
}

#[derive(clap::Subcommand)]
pub enum Selection {
    /// Give an active job a local name and record its restrictions
    Enable {
        name: String,
        job: String,
        #[arg(long, value_name = "TEXT")]
        limits: String,
    },
    /// Verify the selected job's checkpoint and read its original handoff
    Read { name: String },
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

fn evidence(db: &Connection, root: &Path, item: &Reference) -> Result<recall::Evidence> {
    ensure!(item.enabled, "memory is paused");
    recall::read(db, root, &item.job)
}

fn describe(output: &mut Value, item: Reference, stamp: String) {
    output["receipt"] = stamp.into();
    output["name"] = item.name.into();
    output["limits"] = item.limits.into();
    output["enabled"] = item.enabled.into();
    output["action_authorized"] = false.into();
    if item.enabled {
        output["job"] = item.job.into();
    }
}

fn require_solo(root: &Path) -> Result<()> {
    ensure!(
        matches!(crate::setup::load(root)?.work, work::Backend::Local { .. }),
        "Memory requires a local Solo workspace"
    );
    Ok(())
}

pub fn run(db: &mut Connection, root: &Path, cmd: Command) -> Result<()> {
    require_solo(root)?;
    match cmd {
        Command::Selection(cmd) => select(db, root, cmd),
        Command::Pickup(request) => {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let output = request.read(&tx, root)?;
            tx.commit()?;
            println!("{output}");
            Ok(())
        }
    }
}

fn workspace(db: &Connection) -> Result<String> {
    Ok(
        db.query_row("SELECT id FROM workspace WHERE singleton=1", [], |row| {
            row.get(0)
        })?,
    )
}

impl Pickup {
    fn read(&self, db: &Connection, root: &Path) -> Result<Value> {
        let state = root.join(".okhema");
        check_dir(root)?;
        check_dir(&state)?;
        pickup::read(
            db,
            root,
            &state.join("memory"),
            &workspace(db)?,
            &self.scope,
            &self.with,
            self.topic
                .as_deref()
                .map(|q| (q, self.alternate.as_deref())),
        )
    }
}

/// Never fall back to an unselected job when an active selection has changed.
/// The caller must separately check the original claim and approved job.
pub(crate) fn selected_pickup(
    db: &Connection,
    root: &Path,
    scope: &str,
    topic: Option<&str>,
    alternate: Option<&str>,
) -> Result<Value> {
    require_solo(root)?;
    Pickup {
        scope: scope.to_owned(),
        with: vec![],
        topic: topic.map(str::to_owned),
        alternate: alternate.map(str::to_owned),
    }
    .read(db, root)
}

/// A job grant can show a finished checkpoint independently of active pickup.
/// Never bypass a paused or ambiguous selection by asking for a job instead.
pub(crate) fn selected_job(db: &Connection, root: &Path, job: &str, done: bool) -> Result<Value> {
    require_solo(root)?;
    let dir = root.join(".okhema/memory");
    let selected = || -> Result<_> {
        let mut found = None;
        match dir.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        pickup::visit_references(&dir, &workspace(db)?, |item, bytes| {
            if item.job == job {
                ensure!(item.enabled && found.is_none(), "selection unavailable");
                found = Some((item.limits, bytes));
            }
            Ok(())
        })?;
        Ok(found)
    };
    let before = selected()?;
    let mut result = recall::verified(db, root, job, done)?.finish();
    ensure!(before == selected()?, "selection changed during read");
    if let Some((limits, bytes)) = before {
        result["limits"] = limits.into();
        result["receipt"] = receipt(db, job, &bytes)?.into();
    }
    result["job"] = job.into();
    Ok(result)
}

fn select(db: &mut Connection, root: &Path, cmd: Selection) -> Result<()> {
    use Selection::*;
    // Keep the reference and its checkpoint read under the same lock as work checkpoint.
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let workspace = workspace(&tx)?;
    let state = root.join(".okhema");
    check_dir(root)?;
    check_dir(&state)?;
    let dir = state.join("memory");
    let name = match &cmd {
        Enable { name, .. }
        | Read { name }
        | Status { name }
        | Select { name, .. }
        | Off { name }
        | Resume { name, .. } => name.clone(),
    };
    check_name(&name)?;
    let path = dir.join(format!("{name}.json"));
    let (mut item, mut bytes) = if let Enable { job, limits, .. } = &cmd {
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
        Read { .. } => {
            output = evidence(&tx, root, &item)?.finish();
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
    let stamp = receipt(&tx, &item.job, &bytes)?;
    if changed {
        fsutil::write_atomic(&path, &bytes)?;
    }
    ensure!(
        bytes == read_file(&path, MAX_REFERENCE)?,
        "memory reference changed"
    );
    tx.commit()?;

    describe(&mut output, item, stamp);
    println!("{output}");
    Ok(())
}
