// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use super::*;

const FILE: &str = ".okhema/connectors.sqlite";
const SCHEMA:&str="
CREATE TABLE installation(location TEXT NOT NULL,epoch TEXT NOT NULL);
CREATE TABLE clients(id TEXT PRIMARY KEY, generation INTEGER NOT NULL, policy TEXT NOT NULL,
 verifier TEXT NOT NULL, revoked INTEGER NOT NULL CHECK(revoked IN (0,1)));
CREATE TABLE changes(client TEXT NOT NULL,generation INTEGER NOT NULL,action TEXT NOT NULL,at INTEGER NOT NULL);
PRAGMA user_version=1;";

fn location(root: &Path) -> Result<String> {
    let file = root.join(FILE);
    #[cfg(unix)]
    let identity = {
        use std::os::unix::fs::MetadataExt;
        let meta = file.metadata()?;
        (meta.dev(), meta.ino())
    };
    #[cfg(windows)]
    let identity = {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
        };
        let handle = fs::File::open(file)?;
        let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        // Windows initializes the fixed-size record on success. The file
        // handle remains alive throughout this call.
        let info = unsafe {
            if GetFileInformationByHandle(handle.as_raw_handle(), info.as_mut_ptr()) == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            info.assume_init()
        };
        (
            info.dwVolumeSerialNumber,
            info.nFileIndexHigh,
            info.nFileIndexLow,
        )
    };
    Ok(digest(serde_json::to_vec(&(
        root,
        authority(root)?,
        identity,
    ))?))
}

fn connect_store(root: &Path, create: bool, reset: bool) -> Result<Connection> {
    let path = root.join(FILE);
    local(&root.join(".okhema"))?;
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let p = root.join(format!("{FILE}{suffix}"));
        if fs::symlink_metadata(&p).is_ok() {
            ensure!(
                p.is_file() && !fsutil::is_link(&p)? && !fsutil::has_hard_links(&p)?,
                "unsafe connector storage"
            );
        }
    }
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let mut db = Connection::open_with_flags(path, flags).context("no active connector store")?;
    db.busy_timeout(Duration::from_secs(4))?;
    db.execute_batch("PRAGMA foreign_keys=ON;PRAGMA trusted_schema=OFF;")?;
    let current = location(root)?;
    if create && version(&db)? == 0 {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if version(&tx)? == 0 {
            tx.execute_batch(SCHEMA)?;
            tx.execute(
                "INSERT INTO installation VALUES(?1,?2)",
                params![current, random()?],
            )?;
            suggestions::init(&tx)?;
            events::init(&tx)?;
        }
        tx.commit()?;
    }
    ensure!(version(&db)? == 1, "unsupported connector schema");
    let saved: String = db.query_row("SELECT location FROM installation", [], |r| r.get(0))?;
    ensure!(
        reset || saved == current,
        "disconnected store, review client reset"
    );
    Ok(db)
}
pub fn store(root: &Path) -> Result<Connection> {
    connect_store(root, false, false)
}

fn row(db: &Connection, id: &str) -> Result<Option<(Grant, bool)>> {
    let entry = db
        .query_row(
            "SELECT policy,revoked,generation FROM clients WHERE id=?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, bool>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?;
    entry
        .map(|(policy, revoked, generation)| {
            let g: Grant = serde_json::from_str(&policy)?;
            ensure!(
                g.id == id && g.generation == generation,
                "connection identity changed"
            );
            Ok((g, revoked))
        })
        .transpose()
}
fn marker(g: &Grant) -> PathBuf {
    let mut name = g.secret_file.as_os_str().to_owned();
    name.push(".activation");
    name.into()
}
fn receipt(db: &Connection, g: &Grant) -> Result<String> {
    let epoch: String = db.query_row("SELECT epoch FROM installation", [], |r| r.get(0))?;
    Ok(digest(serde_json::to_vec(&(epoch, g))?))
}
fn read_small(path: &Path) -> Result<String> {
    let m = fs::symlink_metadata(path)?;
    ensure!(
        m.is_file() && m.len() == 64 && !fsutil::is_link(path)? && !fsutil::has_hard_links(path)?,
        "invalid activation"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            m.permissions().mode() & 0o077 == 0,
            "credential must be owner only"
        );
    }
    Ok(fs::read_to_string(path)?)
}
pub fn active(root: &Path, db: &Connection, id: &str) -> Result<Grant> {
    let (g, revoked) = row(db, id)?.context("unavailable")?;
    ensure!(
        !revoked && read_small(&marker(&g))? == receipt(db, &g)?,
        "unavailable"
    );
    g.check(root)?;
    Ok(g)
}
pub(super) fn credential(db: &Connection, g: &Grant, path: &Path) -> Result<String> {
    let expected: String = db.query_row(
        "SELECT verifier FROM clients WHERE id=?1 AND generation=?2 AND revoked=0",
        params![g.id, g.generation],
        |r| r.get(0),
    )?;
    ensure!(
        path.is_absolute() && digest(read_small(path)?) == expected,
        "unavailable"
    );
    Ok(expected)
}

fn private_file(path: &Path, text: &str) -> Result<()> {
    let mut opts = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.create_new(true).write(true).open(path)?;
    #[cfg(windows)]
    {
        use std::process::{Command, Stdio};
        let sys = PathBuf::from(env::var_os("SystemRoot").context("missing system root")?)
            .join("System32");
        let who = Command::new(sys.join("whoami.exe"))
            .args(["/user", "/fo", "csv", "/nh"])
            .output()?;
        let csv = String::from_utf8_lossy(&who.stdout);
        let sid = csv
            .trim()
            .rsplit(',')
            .next()
            .unwrap_or("")
            .trim_matches('"');
        ensure!(
            who.status.success()
                && sid.starts_with("S-1-")
                && sid[2..].bytes().all(|b| b.is_ascii_digit() || b == b'-'),
            "unknown credential owner"
        );
        ensure!(
            Command::new(sys.join("icacls.exe"))
                .arg(path)
                .args(["/inheritance:r", "/grant:r", &format!("*{sid}:F")])
                .stdout(Stdio::null())
                .status()?
                .success(),
            "could not restrict credential"
        );
    }
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    Ok(())
}
fn check_key(root: &Path, g: &Grant) -> Result<()> {
    let key = &g.secret_file;
    let parent = key.parent().context("missing credential directory")?;
    let name = key
        .file_name()
        .and_then(|n| n.to_str())
        .context("missing credential name")?;
    ensure!(
        key.is_absolute()
            && fsutil::safe_filename_part(name)
            && parent.is_dir()
            && !fsutil::path_starts_with(&fsutil::normalized_path(parent)?, root),
        "choose an absolute credential location outside this workspace"
    );
    local(parent)?;
    for path in [key, &marker(g)] {
        ensure!(
            fs::symlink_metadata(path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
            "choose a fresh credential file"
        );
    }
    if let Some(webhook) = &g.webhook_key {
        ensure!(
            webhook != key
                && webhook.is_absolute()
                && !fsutil::path_starts_with(&fsutil::normalized_path(webhook)?, root),
            "use separate signing credentials outside the workspace"
        );
        local(webhook)?;
    }
    Ok(())
}

fn retire(tx: &Connection, g: &Grant) -> Result<()> {
    if g.allows("events_since") {
        events::cancel(tx, g)?;
    }
    suggestions::expire(tx, g)?;
    tx.execute("UPDATE clients SET revoked=1 WHERE id=?1", [&g.id])?;
    tx.execute(
        "INSERT INTO changes VALUES(?1,?2,'revoke',?3)",
        params![g.id, g.generation, now()?],
    )?;
    // Invalidate the independent marker even if an older database is later
    // restored. Never remove unrelated or unrecognized files.
    let path = marker(g);
    if read_small(&path).is_ok_and(|s| receipt(tx, g).is_ok_and(|r| s == r)) {
        fs::remove_file(path)?;
    }
    Ok(())
}
pub(super) fn revoke(root: &Path, id: &str) -> Result<Value> {
    let mut db = store(root)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (g, revoked) = row(&tx, id)?.context("unknown connection")?;
    if !revoked {
        retire(&tx, &g)?;
    }
    tx.commit()?;
    Ok(
        json!({"revoked":id,"generation":g.generation,"limits":["In-flight requests may already have reached their destination"]}),
    )
}

pub(super) fn authorize(
    root: &Path,
    mut g: Grant,
    rotate: bool,
    reuse_profile: bool,
    apply: Option<String>,
) -> Result<Value> {
    check_key(root, &g)?;
    let old = if root.join(FILE).try_exists()? {
        row(&store(root)?, &g.id)?
    } else {
        None
    };
    if rotate {
        ensure!(
            old.as_ref()
                .is_some_and(|(old, rev)| !*rev && old.generation == g.generation),
            "preview rotation again"
        );
    } else {
        ensure!(
            old.as_ref().is_none_or(|(_, rev)| *rev),
            "revoke or rotate the current grant"
        );
    }
    g.generation = old.as_ref().map_or(1, |(g, _)| g.generation + 1);
    g.validate(root)?;
    let policy = serde_json::to_string(&g)?;
    let before = old.as_ref().map(|(o, _)| o);
    let reissuing = !rotate && before.is_some() && g.allows("profile_preview");
    ensure!(
        reissuing == reuse_profile,
        "Use a new app ID or explicitly approve --reuse-profile only for the same returning profile reader"
    );
    let approval = digest(serde_json::to_vec(&(before, &g, rotate, reuse_profile))?);
    if apply.is_none() {
        let text = g
            .role
            .as_deref()
            .map(|id| role_text(root, id))
            .transpose()?;
        let mut limits =
            vec!["Only this connection is restricted. No native approval or ownership transfers."];
        if g.allows("profile_preview") {
            limits.push("Preferences follow the app ID and topic across grants. Use a fresh ID for a different recipient.");
        }
        return Ok(
            json!({"preview_digest":approval,"policy":g,"prior":before,"role_preview":text,"limits":limits}),
        );
    }
    ensure!(apply.as_deref() == Some(&approval), "preview changed");
    let mut db = connect_store(root, true, false)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current = row(&tx, &g.id)?;
    ensure!(
        serde_json::to_vec(&old)? == serde_json::to_vec(&current)?,
        "review again"
    );
    g.validate(root)?;
    let key = random()?;
    tx.execute(
        "INSERT OR REPLACE INTO clients VALUES(?1,?2,?3,?4,0)",
        params![g.id, g.generation, policy, digest(&key)],
    )?;
    if g.allows("events_since") {
        events::subscribe(&tx, &g)?;
    }
    private_file(&g.secret_file, &key)?;
    private_file(&marker(&g), &receipt(&tx, &g)?)?;
    if rotate && let Some(prior) = before {
        if prior.allows("events_since") {
            events::cancel(&tx, prior)?;
        }
        suggestions::expire(&tx, prior)?;
        let p = marker(prior);
        ensure!(
            read_small(&p)? == receipt(&tx, prior)?,
            "inactive previous connection"
        );
        fs::remove_file(p)?;
    }
    tx.execute(
        "INSERT INTO changes VALUES(?1,?2,?3,?4)",
        params![
            g.id,
            g.generation,
            if rotate { "rotate" } else { "authorize" },
            now()?
        ],
    )?;
    tx.commit()?;
    Ok(json!({"id":g.id,"generation":g.generation,"authorized":true,"next":"client test"}))
}
fn ids(db: &Connection) -> Result<Vec<String>> {
    Ok(db
        .prepare("SELECT id FROM clients ORDER BY id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}
pub(super) fn list(root: &Path) -> Result<Value> {
    if !root.join(FILE).try_exists()? {
        return Ok(json!({"clients":[]}));
    }
    let db = store(root)?;
    let mut clients = Vec::new();
    for id in ids(&db)? {
        let (g, revoked) = row(&db, &id)?.context("changed during read")?;
        clients.push(json!({"id":id,"scope":g.scope,"generation":g.generation,"capabilities":g.capabilities,"revoked":revoked,"active":active(root,&db,&id).is_ok()}));
    }
    Ok(json!({"clients":clients}))
}
pub(super) fn reset(root: &Path, apply: Option<String>) -> Result<Value> {
    let mut db = connect_store(root, false, true)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let clients = ids(&tx)?;
    let from: String = tx.query_row("SELECT epoch FROM installation", [], |r| r.get(0))?;
    let to = location(root)?;
    let review = digest(serde_json::to_vec(&(
        &from,
        &to,
        clients
            .iter()
            .map(|id| row(&tx, id))
            .collect::<Result<Vec<_>>>()?,
    ))?);
    if apply.is_none() {
        return Ok(json!({"preview_digest":review,"disconnect":clients}));
    }
    ensure!(apply.as_deref() == Some(&review), "reset preview changed");
    for id in clients {
        if let Some((g, false)) = row(&tx, &id)? {
            // A moved copy must not remove the original's activation files.
            if g.allows("events_since") {
                events::cancel(&tx, &g)?;
            }
            suggestions::expire(&tx, &g)?;
        }
    }
    tx.execute("UPDATE clients SET revoked=1", [])?;
    tx.execute(
        "UPDATE installation SET location=?1,epoch=?2",
        params![to, random()?],
    )?;
    tx.commit()?;
    Ok(json!({"disconnected":true}))
}
