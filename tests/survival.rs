// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

const BIN: &str = env!("CARGO_BIN_EXE_okhema");
fn invoke(cwd: &Path, args: &[&str], success: bool) -> String {
    let r = Command::new(BIN)
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&r.stdout),
        String::from_utf8_lossy(&r.stderr)
    );
    assert_eq!(r.status.success(), success, "{args:?}: {out}");
    out
}
fn setup(dir: &Path) -> std::path::PathBuf {
    invoke(dir, &["setup", "Lab", "--apply"], true);
    let w = dir.join("Lab");
    invoke(
        &w,
        &[
            "work", "claim", "sample", "a", "Projects", "--brief", "exercise",
        ],
        true,
    );
    fs::write(
        w.join("Memory/Handoffs/sample.md"),
        "Saved a private decision.\n",
    )
    .unwrap();
    w
}
fn sha(file: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(file).unwrap()))
}

#[test]
fn offline_drill_requires_a_pinned_snapshot_and_checks_readback() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let w = setup(root);
    let sample = "Projects/sample.txt";
    fs::write(w.join(sample), "original").unwrap();
    invoke(
        &w,
        &["work", "snapshot", "sample", "a", "--input", sample],
        true,
    );
    invoke(&w, &["work", "snapshot", "sample", "a"], true);
    let copy = root.join("backup.db");
    invoke(&w, &["snapshot", copy.to_str().unwrap()], true);
    let digest = sha(&copy);
    fs::write(w.join(sample), "changed").unwrap();
    let drill = |revision: &str, dest: &str, hash: &str, ok: bool| {
        invoke(
            root,
            &[
                "recovery",
                "drill",
                "backup.db",
                "sample",
                revision,
                dest,
                "--sha256",
                hash,
            ],
            ok,
        )
    };
    assert!(drill("1", "bad", &"f".repeat(64), false).contains("SHA-256 mismatch"));
    assert!(!root.join("bad/drill.sqlite").exists());
    assert!(drill("2", "missing", &digest, false).contains("project input"));
    fs::write(root.join("backup.db-wal"), "unexpected").unwrap();
    assert!(drill("1", "blocked", &digest, false).contains("sidecar"));
    fs::remove_file(root.join("backup.db-wal")).unwrap();
    drill("1", "saved", &digest, true);
    let saved = root.join("saved");
    let notes = fs::read_to_string(saved.join("RECOVERY.md")).unwrap();
    assert!(notes.contains(&digest) && !notes.contains("private decision"));
    assert_eq!(
        fs::read_to_string(saved.join("sample/inputs").join(sample)).unwrap(),
        "original"
    );
    assert!(
        fs::read_to_string(saved.join("sample/handoff.md"))
            .unwrap()
            .contains("private decision")
    );
    assert_eq!(fs::read_dir(&saved).unwrap().count(), 2);
    assert_eq!(sha(&copy), digest);
    assert_eq!(fs::read_to_string(w.join(sample)).unwrap(), "changed");
    assert!(drill("1", "saved", &digest, false).contains("new recovery folder"));

    {
        let db = rusqlite::Connection::open(&copy).unwrap();
        db.execute("UPDATE job_blobs SET content=x'fe'", [])
            .unwrap();
    }
    assert!(drill("1", "corrupt", &sha(&copy), false).contains("hash mismatch"));
    assert!(!root.join("corrupt/RECOVERY.md").exists());
    {
        let db = rusqlite::Connection::open(&copy).unwrap();
        db.pragma_update(None, "user_version", 1_000_013).unwrap();
    }
    assert!(drill("1", "enrolled", &sha(&copy), false).contains("Solo schema"));
}

#[test]
fn lost_reply_requires_matching_read_only_lookup() {
    let tmp = tempdir().unwrap();
    let w = setup(tmp.path());
    fs::create_dir(w.join("out")).unwrap();
    let apply = [
        "work",
        "run",
        "sample",
        "a",
        "--once",
        "demo",
        "--",
        BIN,
        "recovery",
        "receipt",
        "apply",
        "out",
        "package",
        "--lose-reply",
    ];
    let reconcile = |label: &str, ok: bool| {
        invoke(
            &w,
            &[
                "work",
                "reconcile",
                "sample",
                "a",
                "demo",
                "--",
                BIN,
                "recovery",
                "receipt",
                "lookup",
                "out",
                label,
            ],
            ok,
        )
    };
    assert!(invoke(&w, &apply, false).contains("reconcile"));
    let marker = fs::read_dir(w.join("out"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let original = fs::read(&marker).unwrap();
    invoke(&w, &apply, false);
    reconcile("different", false);
    fs::remove_file(&marker).unwrap();
    reconcile("package", false);
    assert!(!marker.exists());
    fs::write(&marker, "truncated").unwrap();
    reconcile("package", false);
    assert_eq!(fs::read(&marker).unwrap(), b"truncated");
    fs::write(&marker, &original).unwrap();
    assert!(reconcile("package", true).contains("applied"));
    assert!(invoke(&w, &apply, true).contains("already applied"));
    assert_eq!(fs::read_dir(w.join("out")).unwrap().count(), 1);
    assert_eq!(fs::read(&marker).unwrap(), original);
}

#[test]
fn cold_restore_uses_an_independent_set_without_starting_another_writer() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let w = setup(root);
    let capture = [
        "recovery",
        "capture",
        "Lab",
        "set",
        "--input",
        "Projects/chosen.txt",
        "--apply",
    ];
    fs::create_dir(w.join("Projects/docs.md")).unwrap();
    fs::write(w.join("Projects/docs.md/private.md"), "unselected").unwrap();
    fs::write(w.join("Projects/chosen.txt"), "first edition").unwrap();
    fs::write(w.join("Projects/other.txt"), "unselected").unwrap();
    fs::write(w.join("Projects/.env"), "unselected").unwrap();
    assert!(invoke(root, &capture, false).contains("open work"));
    invoke(&w, &["work", "done", "sample", "a", "checked"], true);
    let preview = invoke(root, &capture[..6], true);
    assert!(preview.contains("Projects/chosen.txt") && !root.join("set").exists());
    invoke(
        root,
        &["recovery", "capture", "Lab", "Lab/my-copy", "--apply"],
        false,
    );
    invoke(
        root,
        &[
            "recovery",
            "capture",
            "Lab",
            "private",
            "--input",
            "Projects/.env",
            "--apply",
        ],
        false,
    );
    let result = invoke(root, &capture, true);
    let set = root.join("set");
    let pin = sha(&set.join("manifest.json"));
    assert!(result.contains(&pin));
    assert!(!set.join(".okhema").exists());
    assert!(!set.join("files/Projects/other.txt").exists());
    assert!(!set.join("files/Projects/docs.md").exists());
    assert!(!set.join("files/Projects/.env").exists());
    assert!(!set.join("files/.okhema/bin").exists());
    assert!(set.join("files/Memory/Handoffs/done/sample.md").is_file());
    // Move the original out of reach. Restore uses only the pinned set.
    fs::rename(&w, root.join("retired")).unwrap();
    let restore = [
        "recovery", "restore", "set", "restore", "--sha256", &pin, "--apply",
    ];
    fs::create_dir(set.join("unexpected")).unwrap();
    assert!(invoke(root, &restore, false).contains("unexpected"));
    assert!(!root.join("restore").exists());
    fs::remove_dir(set.join("unexpected")).unwrap();
    invoke(root, &restore[..6], true);
    assert!(!root.join("restore").exists());
    invoke(
        root,
        &[
            "recovery",
            "restore",
            "set",
            "wrong",
            "--sha256",
            &"a".repeat(64),
            "--apply",
        ],
        false,
    );
    assert!(!root.join("wrong").exists());
    let extra = set.join("extra");
    fs::write(&extra, "unlisted").unwrap();
    assert!(invoke(root, &restore, false).contains("membership"));
    fs::remove_file(extra).unwrap();
    invoke(root, &restore, true);
    let restored = root.join("restore");
    assert_eq!(
        fs::read_to_string(restored.join("files/Projects/chosen.txt")).unwrap(),
        "first edition"
    );
    assert!(restored.join("RECOVERY.md").is_file());
    assert!(!restored.join(".okhema").exists());
    assert_eq!(
        sha(&restored.join("ledger.sqlite")),
        sha(&set.join("ledger.sqlite"))
    );
    invoke(&restored, &["brief"], false);
    assert!(invoke(root, &restore, false).contains("new destination"));
    fs::write(set.join("files/Projects/chosen.txt"), "untrusted").unwrap();
    assert!(
        invoke(
            root,
            &[
                "recovery", "restore", "set", "corrupt", "--sha256", &pin, "--apply"
            ],
            false
        )
        .contains("hash mismatch")
    );
    assert!(!root.join("corrupt").exists());
}

#[test]
fn cold_capture_rejects_unclean_or_preapproved_authorities() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    invoke(root, &["setup", "Lab", "--apply"], true);
    let state = root.join("Lab/.okhema");
    let capture = ["recovery", "capture", "Lab", "set", "--apply"];
    let wal = state.join("state.sqlite-wal");
    fs::write(&wal, "unfinished").unwrap();
    assert!(invoke(root, &capture, false).contains("sidecar"));
    assert_eq!(fs::read(&wal).unwrap(), b"unfinished");
    fs::remove_file(wal).unwrap();
    let db = state.join("state.sqlite");
    {
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute("INSERT INTO plugin_approval VALUES(1,'fixture')", [])
            .unwrap();
    }
    assert!(invoke(root, &capture, false).contains("approval"));
    {
        let c = rusqlite::Connection::open(&db).unwrap();
        c.pragma_update(None, "user_version", 1_000_013).unwrap();
    }
    assert!(invoke(root, &capture, false).contains("Solo schema"));
    assert!(!root.join("set").exists());
}

#[cfg(unix)]
#[test]
fn cold_capture_never_follows_a_linked_project_file() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    invoke(root, &["setup", "Lab", "--apply"], true);
    fs::write(root.join("outside"), "outside").unwrap();
    std::os::unix::fs::symlink(root.join("outside"), root.join("Lab/Projects/link.txt")).unwrap();
    invoke(
        root,
        &[
            "recovery",
            "capture",
            "Lab",
            "set",
            "--input",
            "Projects/link.txt",
            "--apply",
        ],
        false,
    );
    assert!(!root.join("set").exists());
}
