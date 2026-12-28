// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Optional, local checks of one provider artifact against one consumer.
//! A successful check does not mark the consumer or provider healthy.
use crate::{fsutil, graph, setup};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, TransactionBehavior};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    process::Command,
    time::Duration,
};

#[path = "contracts/suite.rs"]
mod suite;
pub(crate) use suite::{before_close, check_closure, retain_required};

#[derive(clap::Subcommand)]
pub enum Contract {
    /// Propose local npm dependencies and TypeScript references between adopted projects
    Discover,
    /// Review a compatibility plan, or run its exact approved inputs
    Suite {
        file: PathBuf,
        /// SHA-256 printed by the dry run
        #[arg(long, requires = "receipt")]
        apply: Option<String>,
        /// New JSON file, never overwritten
        #[arg(long, requires = "apply")]
        receipt: Option<PathBuf>,
    },
    /// Require a downstream suite before a local job can close. Paths relative to the workspace
    Gate {
        job: String,
        owner: String,
        file: String,
        /// Bind the reviewed gate without starting a reader
        #[arg(long, conflicts_with = "apply")]
        arm: Option<String>,
        /// Bind and run the exact local plan
        #[arg(long, requires = "receipt")]
        apply: Option<String>,
        /// New receipt under the workspace
        #[arg(long, requires = "apply")]
        receipt: Option<String>,
    },
    /// Validate a pinned passing receipt against current inputs without running tools
    Attest {
        file: PathBuf,
        receipt: PathBuf,
        #[arg(long)]
        sha256: String,
    },
    /// Preview one additive dependency. The consumer needs the provider.
    Link {
        provider: String,
        consumer: String,
        #[arg(long)]
        apply: bool,
    },
    /// Run a trusted reader in scratch. A staged copy is its final argument.
    Check {
        provider: String,
        consumer: String,
        /// Relative to provider, up to 64 MiB
        candidate: PathBuf,
        /// Absolute consumer executable, or interpreter and absolute consumer script
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
}

type Projects = BTreeMap<String, PathBuf>;

fn projects(root: &Path, db: &Connection) -> Result<Projects> {
    // A registered watch path alone is not permission to inspect project files.
    let sources = setup::load(root)?.sources;
    let mut stmt = db.prepare("SELECT id,watch FROM systems WHERE watch IS NOT NULL")?;
    let mut dirs = Projects::new();
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (id, path) = row?;
        let dir = PathBuf::from(path);
        if dir.is_absolute()
            && sources.contains(&dir)
            && dir.is_dir()
            && fsutil::strip_verbatim(dir.canonicalize()?) == dir
        {
            dirs.insert(id, dir);
        }
    }
    Ok(dirs)
}

fn linked(db: &Connection, provider: &str, consumer: &str) -> Result<bool> {
    Ok(db
        .prepare("SELECT 1 FROM edges WHERE provider=? AND consumer=?")?
        .exists([provider, consumer])?)
}

fn read_regular(path: &Path, limit: u64) -> Result<Vec<u8>> {
    ensure!(
        path.symlink_metadata()?.is_file() && !fsutil::is_link(path)?,
        "expected a regular file"
    );
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "{} exceeds {limit} bytes",
        path.display()
    );
    Ok(bytes)
}

fn manifest(dir: &Path, name: &str) -> Result<Value> {
    let path = dir.join(name);
    if matches!(path.symlink_metadata(), Err(ref e) if e.kind()==io::ErrorKind::NotFound) {
        return Ok(Value::Null);
    }
    let bytes = read_regular(&path, 1024 * 1024)?;
    // tsconfig accepts JSONC. Restrict discovery to strict JSON rather than
    // guessing how comments or inheritance should be resolved.
    match serde_json::from_slice(&bytes) {
        Ok(value) => Ok(value),
        Err(_) if name == "tsconfig.json" => {
            eprintln!("Skipping {} (not strict JSON)", path.display());
            Ok(Value::Null)
        }
        Err(e) => Err(e).with_context(|| format!("read {}", path.display())),
    }
}

fn discover(db: &Connection, dirs: &Projects) -> Result<()> {
    let mut proposals = BTreeMap::new();
    for (consumer, dir) in dirs {
        // Compare only path strings. Never traverse targets named in a manifest.
        let mut propose = |reference: &str, source: &'static str| -> Result<()> {
            let mut target = fsutil::normalize_lexical(&dir.join(reference));
            if source == "tsconfig.json" && target.ends_with("tsconfig.json") {
                target.pop();
            }
            for (provider, project) in dirs {
                if project == &target && consumer != provider && !linked(db, provider, consumer)? {
                    proposals.entry((provider, consumer)).or_insert(source);
                }
            }
            Ok(())
        };
        let package = manifest(dir, "package.json")?;
        for field in [
            "dependencies",
            "devDependencies",
            "optionalDependencies",
            "peerDependencies",
        ] {
            if let Some(deps) = package[field].as_object() {
                for spec in deps.values().filter_map(Value::as_str) {
                    if let Some(path) = spec
                        .strip_prefix("file:")
                        .or_else(|| spec.strip_prefix("link:"))
                    {
                        propose(path, "package.json")?;
                    }
                }
            }
        }
        let config = manifest(dir, "tsconfig.json")?;
        if let Some(refs) = config["references"].as_array() {
            for path in refs.iter().filter_map(|r| r["path"].as_str()) {
                propose(path, "tsconfig.json")?;
            }
        }
    }
    let rows: Vec<_> = proposals.into_iter().map(|((provider,consumer),source)| {
        json!({"provider":provider,"consumer":consumer,"source":source})
    }).collect();
    println!("{}", json!(rows));
    Ok(())
}

fn project_file(root: &Path, rel: &Path) -> Result<PathBuf> {
    let path = root.join(rel);
    let confined = rel.components().all(
        |c| matches!(c, Component::Normal(x) if x.to_str().is_some_and(fsutil::safe_filename_part)),
    );
    ensure!(
        confined && path.is_file() && fsutil::strip_verbatim(path.canonicalize()?) == path,
        "select a regular file inside the adopted project: {}",
        rel.display()
    );
    Ok(path)
}

fn endpoints<'a>(
    dirs: &'a Projects,
    provider: &str,
    consumer: &str,
) -> Result<(&'a Path, &'a Path)> {
    let src = dirs.get(provider).context("adopt the provider first")?;
    let dst = dirs.get(consumer).context("adopt the consumer first")?;
    ensure!(src != dst, "choose two distinct projects");
    Ok((src, dst))
}

pub fn run(root: &Path, db: &mut Connection, cmd: Contract) -> Result<()> {
    match cmd {
        Contract::Discover => discover(db, &projects(root, db)?),
        Contract::Suite {
            file,
            apply,
            receipt,
        } => suite::run(root, db, &file, apply.as_deref(), receipt.as_deref()),
        Contract::Gate {
            job,
            owner,
            file,
            arm,
            apply,
            receipt,
        } => suite::gate(
            root,
            db,
            &job,
            &owner,
            &file,
            arm.or(apply).as_deref(),
            receipt.as_deref(),
        ),
        Contract::Attest {
            file,
            receipt,
            sha256,
        } => suite::attest(root, db, &file, &receipt, &sha256),
        Contract::Link {
            provider,
            consumer,
            apply,
        } => {
            let tx = db.transaction_with_behavior(if apply {
                TransactionBehavior::Immediate
            } else {
                TransactionBehavior::Deferred
            })?;
            endpoints(&projects(root, &tx)?, &provider, &consumer)?;
            if linked(&tx, &provider, &consumer)? {
                println!("Already linked");
                return Ok(());
            }
            let cycle = tx
                .prepare(
                    "WITH RECURSIVE affected(id) AS (
                    SELECT ?1 UNION SELECT consumer FROM edges JOIN affected ON provider=affected.id
                ) SELECT 1 FROM affected WHERE id=?2",
                )?
                .exists([&consumer, &provider])?;
            ensure!(!cycle, "dependency cycle");
            if !apply {
                println!("{consumer} needs {provider}. Add --apply to record this dependency.");
                return Ok(());
            }
            tx.execute(
                "INSERT INTO edges(consumer,provider) VALUES (?,?)",
                [&consumer, &provider],
            )?;
            tx.commit()?;
            graph::refresh(root, db, Ok(()))?;
            println!("Linked {consumer} to {provider}");
            Ok(())
        }
        Contract::Check {
            provider,
            consumer,
            candidate,
            command,
        } => {
            let dirs = projects(root, db)?;
            let (src, dst) = endpoints(&dirs, &provider, &consumer)?;
            ensure!(
                linked(db, &provider, &consumer)?,
                "declare this direct dependency with contract link first"
            );
            let artifact = project_file(src, &candidate)?;
            let receipt = replay(db, &artifact, dst, &command, None)?;
            let argv_hash = format!("{:x}", Sha256::digest(serde_json::to_vec(&command)?));
            println!(
                "{}",
                json!({"provider":provider,"consumer":consumer,"candidate":candidate,
                "sha256":receipt.digest,"reader_sha256":receipt.reader_digest,"argv_sha256":argv_hash,"exit":receipt.exit,"passed":receipt.passed})
            );
            ensure!(
                receipt.passed,
                "consumer rejected the candidate or an input changed"
            );
            Ok(())
        }
    }
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn hash(path: &Path) -> Result<String> {
    ensure!(path.is_file(), "expected a regular file");
    let mut digest = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}

struct Receipt {
    digest: String,
    reader_digest: String,
    exit: Option<i32>,
    passed: bool,
}

const LIMIT: u64 = 64 * 1024 * 1024;

fn reader_paths(consumer: &Path, argv: &[String]) -> Result<(PathBuf, PathBuf)> {
    let exe = Path::new(&argv[0]);
    ensure!(
        exe.is_absolute() && exe.is_file(),
        "supply an absolute executable"
    );
    let binary = fsutil::strip_verbatim(exe.canonicalize()?);
    ensure!(
        !matches!(
            binary
                .extension()
                .and_then(|s| s.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("cmd" | "bat")
        ),
        "use a native executable"
    );
    // The packaged trial is the sole built-in reader. Otherwise either the
    // executable or the explicit script must belong to the selected consumer.
    let trial = argv[1..] == ["trial", "read"]
        && binary == fsutil::strip_verbatim(env::current_exe()?.canonicalize()?);
    let reader = if trial || fsutil::path_starts_with(&binary, consumer) {
        binary.clone()
    } else {
        let script = Path::new(argv.get(1).context("supply an absolute consumer script")?);
        ensure!(
            script.is_absolute()
                && script.is_file()
                && fsutil::path_starts_with(
                    &fsutil::strip_verbatim(script.canonicalize()?),
                    consumer
                ),
            "reader must belong to the consumer"
        );
        script.to_owned()
    };
    Ok((binary, reader))
}

fn replay(
    db: &Connection,
    artifact: &Path,
    consumer: &Path,
    argv: &[String],
    pins: Option<&suite::Pins>,
) -> Result<Receipt> {
    let (binary, inferred) = reader_paths(consumer, argv)?;
    // An interpreter inside the consumer checkout (e.g. a venv) and the
    // consumer script are distinct inputs, even if both are under one root.
    let reader = match pins {
        Some(p) => {
            ensure!(
                binary == p.executable,
                "interpreter path changed before launch"
            );
            &p.reader
        }
        None => &inferred,
    };
    let reader_hash = hash(reader)?;
    let id: String = db.query_row("SELECT hex(randomblob(16))", [], |r| r.get(0))?;
    let dir = std::path::absolute(env::temp_dir())?.join(format!("okhema-contract-{id}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(&dir)?;
    let scratch = Scratch(dir);
    let stage = scratch
        .0
        .join(artifact.file_name().context("missing filename")?);
    let file = fs::File::open(artifact)?;
    let mut dest = fs::File::create_new(&stage)?;
    let bytes = io::copy(&mut file.take(LIMIT + 1), &mut dest)?;
    ensure!(bytes <= LIMIT, "candidate exceeds 64 MiB");
    drop(dest);
    let digest = hash(&stage)?;
    if let Some(pins) = pins {
        ensure!(
            digest == pins.artifact_sha256
                && reader_hash == pins.reader_sha256
                && hash(&binary)? == pins.executable_sha256,
            "approved input changed before launch"
        );
    }
    let mut command = Command::new(binary);
    crate::process::minimal_env(&mut command);
    command.current_dir(&scratch.0).args(&argv[1..]).arg(&stage);
    let result = fsutil::output_with_timeout(&mut command, Duration::from_secs(60))?;
    let passed = result.status.success()
        && hash(&stage)? == digest
        && hash(artifact)? == digest
        && hash(reader)? == reader_hash;
    Ok(Receipt {
        digest,
        reader_digest: reader_hash,
        exit: result.status.code(),
        passed,
    })
}
