// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! One opt-in store per user and workspace. No profile content enters the work ledger.
use super::*;
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::{env, fs, path::PathBuf, time::Duration};

const LIMIT: usize = 4 * 1024 * 1024;

pub(super) struct Store {
    db: Connection,
    receipt: PathBuf,
    binding: String,
}

fn home() -> Result<PathBuf> {
    if let Some(p) = env::var_os("OKHEMA_PROFILE_HOME") {
        return Ok(PathBuf::from(p));
    }
    #[cfg(windows)]
    let path = PathBuf::from(env::var_os("LOCALAPPDATA").context("set OKHEMA_PROFILE_HOME")?)
        .join("Okhema/Profiles");
    #[cfg(unix)]
    let path = PathBuf::from(env::var_os("HOME").context("set OKHEMA_PROFILE_HOME")?)
        .join(".local/state/okhema/profiles");
    Ok(path)
}

fn unlinked(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
        Ok(m) => {
            ensure!(
                !fsutil::is_link(path)?
                    && (m.is_dir() || (m.is_file() && !fsutil::has_hard_links(path)?)),
                "profile requires ordinary unlinked paths"
            );
            Ok(true)
        }
    }
}

fn private_folder(dir: &Path, create: bool) -> Result<()> {
    ensure!(
        dir.is_absolute()
            && !dir
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir)),
        "use an absolute private directory"
    );
    for part in dir.ancestors() {
        if unlinked(part)? {
            ensure!(
                part.is_dir()
                    && !part.join(".git").try_exists()?
                    && !part.join(".okhema").try_exists()?,
                "keep profiles outside repositories and workspaces"
            );
        }
    }
    if create {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.recursive(true).create(dir)?;
    }
    if dir.exists() {
        crate::local(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let meta = dir.metadata()?;
            // SAFETY: geteuid has no preconditions and does not modify memory.
            ensure!(
                meta.uid() == unsafe { libc::geteuid() } && meta.mode() & 0o077 == 0,
                "use an owner-only profile directory (0700)"
            );
        }
    }
    Ok(())
}

impl Store {
    pub(super) fn open(root: &Path, create: bool) -> Result<Option<Self>> {
        ensure!(
            matches!(
                crate::setup::load(root)?.work,
                crate::work::Backend::Local { .. }
            ),
            "use an owner session on the authoritative host"
        );
        let ledger =
            Connection::open_with_flags(root.join(crate::DB), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let id: String =
            ledger.query_row("SELECT id FROM workspace WHERE singleton=1", [], |r| {
                r.get(0)
            })?;
        let dir = home()?;
        let base = fsutil::normalized_path(root)?;
        let binding = digest(&serde_json::to_vec(&(id, &base))?);
        let receipt = base.join(".okhema/profile-receipt");
        let path = dir.join(format!("{binding}.sqlite"));
        let mark = unlinked(&receipt)?;
        private_folder(&dir, create)?;
        for suffix in ["sqlite-wal", "sqlite-shm", "sqlite-journal"] {
            unlinked(&path.with_extension(suffix))?;
        }
        let existing = unlinked(&path)?;
        ensure!(
            mark == existing,
            "private profile or receipt missing. Stop and reconcile with the latest protected copy"
        );
        if !existing && !create {
            return Ok(None);
        }
        ensure!(!create || !existing, "profile already initialized");
        if create {
            fs::File::create_new(&path)?;
        }
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.pragma_update(None, "secure_delete", true)?;
        if create {
            db.pragma_update(None, "journal_mode", "WAL")?;
            db.execute_batch(
                "CREATE TABLE profile (id INTEGER PRIMARY KEY CHECK(id=1), body BLOB NOT NULL);",
            )?;
        }
        Ok(Some(Self {
            db,
            receipt,
            binding,
        }))
    }

    // Hold a short lock for state transitions only. Model calls always run outside it.
    pub(super) fn change<T>(
        &mut self,
        init: bool,
        apply: impl FnOnce(&mut State) -> Result<T>,
    ) -> Result<T> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut state = if init {
            ensure!(!unlinked(&self.receipt)?, "unexpected profile receipt");
            State {
                nonce: tx.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?,
                ..State::default()
            }
        } else {
            ensure!(
                unlinked(&self.receipt)? && self.receipt.metadata()?.len() == 64,
                "missing profile receipt"
            );
            let bytes: Vec<u8> = tx.query_row(
                "SELECT body FROM profile WHERE id=1 AND length(body)<=?",
                [LIMIT as i64],
                |r| r.get(0),
            )?;
            ensure!(
                fs::read_to_string(&self.receipt)? == seal(&self.binding, &bytes),
                "stale profile copy. Reconcile the latest permissions and withdrawals before use"
            );
            serde_json::from_slice::<State>(&bytes).context("invalid private profile")?
        };
        let previous = serde_json::to_vec(&state)?;
        let result = apply(&mut state)?;
        let bytes = serde_json::to_vec(&state)?;
        if init || previous != bytes {
            ensure!(
                bytes.len() <= LIMIT,
                "profile is full. Withdraw older observations before adding new ones"
            );
            tx.execute("INSERT OR REPLACE INTO profile VALUES(1,?)", [&bytes])?;
            // On interrupted replacement the unmatched pair fails closed.
            fsutil::write_atomic(&self.receipt, seal(&self.binding, &bytes).as_bytes())?;
        }
        tx.commit()?;
        Ok(result)
    }
}

fn seal(binding: &str, bytes: &[u8]) -> String {
    format!(
        "{:x}",
        Sha256::new()
            .chain_update(binding)
            .chain_update(bytes)
            .finalize()
    )
}
