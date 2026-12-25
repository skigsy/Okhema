// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use std::{fs, path::Path, process::Command};

const CONFIG: &str = ".okhema/scope-aliases.json";
const GROUPS: &str =
    r#"{"groups":[["repo/shop","Projects/Shop","Shop"],["check/main","infra/main"]]}"#;

fn cli(root: &Path, args: &[&str], success: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.success(), success, "{args:?}: {text}");
    text
}

fn workspace() -> tempfile::TempDir {
    let w = tempfile::tempdir().unwrap();
    cli(w.path(), &["attach", ".", "--apply"], true);
    fs::write(w.path().join(CONFIG), GROUPS).unwrap();
    w
}

fn claim(w: &Path, job: &str, scope: &str) -> String {
    cli(
        w,
        &["work", "claim", job, job, scope, "--brief", "edit"],
        true,
    )
}

#[test]
fn conflicts_and_guarded_checks_use_the_same_equivalent_paths() {
    let dir = workspace();
    let w = dir.path();
    assert!(claim(w, "a", r"REPO\Shop\src").contains("· active ·"));
    assert!(claim(w, "b", "Projects/Shop/src/file").contains("blocked by [a/a]"));
    assert!(claim(w, "c", "Shop/src2").contains("· active ·"));
    cli(w, &["work", "check", "a", "a", "Shop/src/file"], true);
    cli(w, &["work", "check", "a", "a", "Projects/Shop/src2"], false);
    cli(w, &["work", "start", "b", "b"], false);
    cli(w, &["work", "request", "b", "b", "please release"], true);
    assert!(cli(w, &["work", "inbox", "a"], true).contains("please release"));
    cli(
        w,
        &[
            "work",
            "release",
            "a",
            "a",
            "Shop/src",
            "verified",
            "--keep",
            "Projects/Shop/src/lib",
        ],
        true,
    );
    cli(
        w,
        &["work", "check", "a", "a", "repo/shop/src/lib/mod.rs"],
        true,
    );
    cli(w, &["work", "check", "a", "a", "repo/shop/src/file"], false);
    cli(w, &["work", "start", "b", "b"], true);
    cli(w, &["work", "check", "b", "b", "shop/src/file"], true);
}

#[test]
fn ancestor_expansion_respects_retained_scopes_and_siblings() {
    let dir = workspace();
    let w = dir.path();
    cli(
        w,
        &[
            "work",
            "claim",
            "a",
            "a",
            "projects",
            "check/main",
            "--brief",
            "edit",
        ],
        true,
    );
    assert!(claim(w, "b", "repo/shop/src").contains("blocked by [a/a]"));
    assert!(claim(w, "c", "repo/other").contains("· active ·"));
    cli(w, &["work", "check", "a", "a", "shop/src"], true);
    cli(
        w,
        &["work", "release", "a", "a", "projects", "verified"],
        true,
    );
    cli(w, &["work", "check", "a", "a", "shop/src"], false);
    cli(w, &["work", "check", "a", "a", "infra/main"], true);
    cli(w, &["work", "start", "b", "b"], true);
    assert!(claim(w, "d", "projects").contains("blocked by [b/b]"));
}

#[test]
fn invalid_or_changed_aliases_cannot_grant_or_reopen_work() {
    let dir = workspace();
    let w = dir.path();
    let config = w.join(CONFIG);
    for bad in [
        "{",
        r#"[[["a","b"]]]"#,
        r#"{"groups":[]}"#,
        r#"{"groups":[["only"]]} "#,
        r#"{"groups":[["a","A"]]} "#,
        r#"{"groups":[["a","b"],["a/src","c"]]}"#,
        r#"{"groups":[["a","../other"]]}"#,
        r#"{"groups":[["a","b"]],"unknown":1}"#,
    ] {
        fs::write(&config, bad).unwrap();
        cli(
            w,
            &["work", "claim", "bad", "bad", "src", "--brief", "edit"],
            false,
        );
        assert!(!w.join("Handoffs/bad.md").exists());
    }
    fs::write(&config, GROUPS).unwrap();
    claim(w, "a", "shop");
    claim(w, "b", "shop/src");
    fs::write(&config, r#"{"groups":[["shop","other"]]}"#).unwrap();
    cli(
        w,
        &["work", "claim", "c", "c", "other", "--brief", "edit"],
        false,
    );
    cli(w, &["work", "check", "a", "a", "shop"], false);
    cli(
        w,
        &[
            "work",
            "run",
            "a",
            "a",
            "--",
            env!("CARGO_BIN_EXE_okhema"),
            "--version",
        ],
        false,
    );
    assert!(cli(w, &["work", "status"], true).contains("blocked by [a/a]"));
    fs::remove_file(&config).unwrap();
    cli(w, &["work", "check", "a", "a", "shop"], false);
    fs::write(&config, GROUPS).unwrap();
    cli(w, &["work", "cancel", "a", "a", "stopped"], true);
    fs::remove_file(&config).unwrap();
    cli(w, &["work", "start", "b", "b"], false);
    fs::write(&config, GROUPS).unwrap();
    cli(w, &["work", "cancel", "b", "b", "stopped"], true);
    fs::remove_file(&config).unwrap();
    claim(w, "c", "shop");
    fs::write(&config, GROUPS).unwrap();
    cli(
        w,
        &["work", "claim", "d", "d", "repo/shop", "--brief", "edit"],
        false,
    );
}

#[test]
fn simultaneous_alias_claims_acquire_one_owner_and_expiry_keeps_the_hold() {
    let dir = workspace();
    let w = dir.path();
    let (first, second) = std::thread::scope(|s| {
        let a = s.spawn(|| claim(w, "a", "projects/shop"));
        let b = s.spawn(|| claim(w, "b", "repo/shop"));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_ne!(first.contains("· active ·"), second.contains("· active ·"));
    let (owner, waiter) = if first.contains("· active ·") {
        ("a", "b")
    } else {
        ("b", "a")
    };
    fs::write(
        w.join(CONFIG),
        r#"{"groups":[["infra/main","CHECK/MAIN"],["shop","repo/shop","projects/shop"]]}"#,
    )
    .unwrap();
    cli(w, &["work", "check", owner, owner, "shop"], true);
    cli(
        w,
        &[
            "work",
            "release",
            owner,
            owner,
            "shop",
            "done",
            "--keep",
            "repo/shop",
        ],
        false,
    );
    cli(
        w,
        &[
            "work",
            "release",
            owner,
            owner,
            "shop",
            "done",
            "--keep",
            "repo/shopper",
        ],
        false,
    );
    let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    db.execute("UPDATE jobs SET deadline=0", []).unwrap();
    cli(w, &["work", "check", owner, owner, "shop"], false);
    cli(w, &["work", "start", waiter, waiter], false);
    assert!(claim(w, "third", "shop").contains("· waiting ·"));
}
