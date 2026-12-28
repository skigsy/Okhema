// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Offline operations. No workspace discovery, migration, plugin dispatch, or restored writer.
use crate::{VERSION, evidence, fsutil, local, work};
use anyhow::{Context, Result, ensure};
use clap::{Subcommand, ValueEnum};
use rusqlite::{Connection, OpenFlags, params};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[path = "cold.rs"]
mod cold;

#[derive(Subcommand)]
pub enum Recovery {
    /// Review a stopped Solo layout transition. Supply the reviewed digest to apply it
    Layout {
        workspace: PathBuf,
        #[arg(long,value_parser=clap::value_parser!(u8).range(1..=2))]
        to: u8,
        #[arg(long, value_name = "SHA256")]
        plan: Option<String>,
    },
    /// Preview a private, unencrypted set of Solo records and selected files.
    Capture {
        workspace: PathBuf,
        destination: PathBuf,
        /// Additional regular file inside the workspace. Repeat for each selected file.
        #[arg(long = "input")]
        inputs: Vec<String>,
        #[arg(long)]
        apply: bool,
    },
    /// Report the exact contents and gaps of a pinned Solo set as private JSON
    Coverage {
        set: PathBuf,
        #[arg(long)]
        sha256: String,
        /// Independently recheck an existing inactive restore against the same pin
        #[arg(long)]
        restored: Option<PathBuf>,
        /// Required workspace file, repeatable. Missing items fail after reporting
        #[arg(long)]
        expect: Vec<String>,
    },
    /// Verify or extract a pinned set into inert storage. Never activate a second writer.
    Restore {
        set: PathBuf,
        destination: PathBuf,
        #[arg(long)]
        sha256: String,
        #[arg(long)]
        apply: bool,
    },
    /// Check a saved Solo database and recover a job sample into a new folder.
    Drill {
        snapshot: PathBuf,
        job: String,
        revision: i64,
        destination: PathBuf,
        /// SHA-256 recorded separately when the snapshot was made.
        #[arg(long)]
        sha256: String,
    },
    /// A file-delivery adapter for work run --once and work reconcile.
    Receipt {
        #[arg(value_enum)]
        mode: Mode,
        /// Existing private delivery folder. Its contents must survive job retries.
        directory: PathBuf,
        /// Short, non-secret delivery label.
        label: String,
        /// Rehearse a lost reply after writing the marker. Apply only.
        #[arg(long)]
        lose_reply: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Mode {
    Apply,
    Lookup,
}

pub fn run(command: Recovery) -> Result<()> {
    match command {
        Recovery::Layout {
            workspace,
            to,
            plan,
        } => cold::layout::run(&workspace, to, plan.as_deref()),
        Recovery::Capture {
            workspace,
            destination,
            inputs,
            apply,
        } => cold::capture(&workspace, &destination, &inputs, apply),
        Recovery::Coverage {
            set,
            sha256,
            restored,
            expect,
        } => cold::coverage(&set, &sha256, restored.as_deref(), &expect),
        Recovery::Restore {
            set,
            destination,
            sha256,
            apply,
        } => cold::restore(&set, &destination, &sha256, apply),
        Recovery::Drill {
            snapshot,
            job,
            revision,
            destination,
            sha256,
        } => drill(&snapshot, &job, revision, &destination, &sha256),
        Recovery::Receipt {
            mode,
            directory,
            label,
            lose_reply,
        } => receipt(mode, &directory, &label, lose_reply),
    }
}

fn directory(dir: &Path) -> Result<PathBuf> {
    ensure!(
        dir.is_dir() && !fsutil::is_link(dir)?,
        "choose an existing local folder without a link"
    );
    local(dir)?;
    Ok(dir.canonicalize()?)
}

fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn appended(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];

// The scratch file has a non-workspace name. Drop it even on failed validation.
struct Scratch(PathBuf);
impl Scratch {
    fn clear(&self) -> Result<()> {
        for suffix in SIDECARS.into_iter().chain([""]) {
            if let Err(e) = fs::remove_file(appended(&self.0, suffix))
                && e.kind() != io::ErrorKind::NotFound
            {
                return Err(e.into());
            }
        }
        Ok(())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = self.clear();
    }
}

fn drill(
    source: &Path,
    job: &str,
    revision: i64,
    destination: &Path,
    expected: &str,
) -> Result<()> {
    ensure!(
        work::valid(job) && work::file_safe(job) && revision > 0,
        "invalid job or revision"
    );
    ensure!(
        expected.len() == 64 && expected.bytes().all(|c| c.is_ascii_hexdigit()),
        "supply the original snapshot SHA-256"
    );
    ensure!(
        source.is_file() && !fsutil::is_link(source)?,
        "expected a regular snapshot file"
    );
    let source = source.canonicalize()?;
    ensure!(
        !source.ends_with(crate::DB),
        "use a standalone snapshot, never a workspace database"
    );
    for suffix in SIDECARS {
        ensure!(
            !appended(&source, suffix).try_exists()?,
            "snapshot has a SQLite sidecar; use a standalone snapshot"
        );
    }
    let output = std::path::absolute(destination)?;
    let parent = directory(
        output
            .parent()
            .context("expected an existing parent folder")?,
    )?;
    let name = output
        .file_name()
        .and_then(|s| s.to_str())
        .context("choose a new folder")?;
    ensure!(
        fsutil::safe_filename_part(name),
        "choose a simple new folder name"
    );
    let output = parent.join(name);
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        let mut builder = builder;
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    builder
        .create(&output)
        .context("choose a new recovery folder")?;
    let scratch = Scratch(output.join("drill.sqlite"));
    let mut copy = fs::File::create_new(&scratch.0)?;
    io::copy(&mut fs::File::open(source)?, &mut copy)?;
    copy.sync_all()?;
    drop(copy);
    let actual = digest(&scratch.0)?;
    ensure!(
        actual.eq_ignore_ascii_case(expected),
        "snapshot SHA-256 mismatch"
    );

    let db = Connection::open_with_flags(&scratch.0, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
    ensure!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == VERSION,
        "expected a matching Solo schema"
    );
    ensure!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok"
            && !db.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "snapshot integrity check failed"
    );
    let text: String = db
        .query_row(
            "SELECT manifest FROM job_snapshots WHERE job=? AND revision=?",
            params![job, revision],
            |r| r.get(0),
        )
        .context("missing saved job revision")?;
    let files: BTreeMap<String, String> = serde_json::from_str(&text)?;
    ensure!(
        files.keys().any(|p| p.starts_with("inputs/")),
        "save at least one project input with work snapshot --input"
    );
    evidence::recover(&db, &output, job, revision, "sample")?;
    drop(db);
    scratch.clear()?;
    for (path, expected) in &files {
        ensure!(
            digest(&output.join("sample").join(path))? == *expected,
            "sample readback failed"
        );
    }
    let inputs = files.len() - 1;
    let notes = format!(
        "# Solo recovery rehearsal\n\nVerified job `{job}`, revision {revision}, one handoff and {inputs} selected input(s). The supplied snapshot matched SHA-256 `{actual}`. SQLite integrity, foreign keys, saved content hashes and file readback passed.\n\nOn a replacement machine\n\n1. Obtain the matching trusted Okhema build and the separately recorded snapshot digest. Use a new private directory on a local drive.\n2. Repeat `okhema recovery drill SNAPSHOT {job} {revision} NEW_FOLDER --sha256 {actual}` with the independently verified backup.\n3. Review `sample/handoff.md` and `sample/inputs/` as historical data. Confirm pending operations with their destinations before any retry.\n4. Recover the complete project, configuration, instructions, skills and external files from their separate backups. Compare against this sample. Keep the original writer stopped and reconcile ownership before any activation.\n\nThis sample does not verify a complete machine, current permissions, an off-device backup or an enrolled host. No workspace was activated. Keep this folder private.\n"
    );
    fs::File::create_new(output.join("RECOVERY.md"))?.write_all(notes.as_bytes())?;
    println!(
        "Verified revision {revision} of {job}: handoff and {inputs} input(s). See RECOVERY.md. No workspace activated."
    );
    Ok(())
}

// The local marker *is* the effect. A missing marker cannot prove that an
// earlier process stopped or that the folder has not been rolled back.
fn receipt(mode: Mode, dir: &Path, label: &str, lose_reply: bool) -> Result<()> {
    let key = env::var("OKHEMA_OPERATION_KEY")
        .context("run through work run --once or work reconcile")?;
    let actual = env::var("OKHEMA_OPERATION_MODE")?;
    let apply = matches!(mode, Mode::Apply);
    ensure!(
        actual == if apply { "apply" } else { "lookup" },
        "operation mode mismatch"
    );
    ensure!(apply || !lose_reply, "lookup cannot simulate delivery");
    ensure!(
        work::valid(&key)
            && key.starts_with(|c: char| c.is_ascii_alphanumeric())
            && work::valid(label),
        "expected non-secret identifiers"
    );
    let dir = directory(dir)?;
    let name = format!("delivery-{:x}.json", Sha256::digest(key.as_bytes()));
    let path = dir.join(&name);
    let body = serde_json::to_vec(&json!({"key":key,"label":label}))?;
    if apply {
        match fs::File::create_new(&path) {
            Ok(mut f) => {
                f.write_all(&body)?;
                f.sync_all()?;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    ensure!(
        path.is_file() && !fsutil::is_link(&path)?,
        "delivery unknown; no regular receipt"
    );
    let mut got = Vec::new();
    fs::File::open(path)?
        .take(body.len() as u64 + 1)
        .read_to_end(&mut got)?;
    ensure!(got == body, "delivery unknown; receipt content mismatch");
    ensure!(!lose_reply, "simulated lost delivery reply");
    println!("{}", json!({"key":key,"state":"applied","receipt":name}));
    Ok(())
}
