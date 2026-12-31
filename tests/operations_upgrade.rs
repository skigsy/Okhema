// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

const BIN: &str = env!("CARGO_BIN_EXE_okhema");
fn run(root: &Path, args: &[&str], success: bool) -> String {
    let r = Command::new(BIN)
        .current_dir(root)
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
fn output(root: &Path, args: &[&str]) -> Value {
    serde_json::from_str(&run(root, args, true)).unwrap()
}

#[test]
fn ready_alert_is_once_per_waiting_job_and_never_grants_ownership() {
    let tmp = tempdir().unwrap();
    run(tmp.path(), &["setup", "Desk", "--apply"], true);
    let w = tmp.path().join("Desk");
    let claim = |id: &str, owner: &str| {
        run(
            &w,
            &[
                "work",
                "claim",
                id,
                owner,
                "Projects/item",
                "--brief",
                "join",
            ],
            true,
        );
    };
    let ready = || output(&w, &["automation", "ready", "next"]);
    let cancel = |id: &str| run(&w, &["work", "cancel", id, "first", "stopped"], true);
    claim("writing", "first");
    claim("reading", "next");
    assert_eq!(ready(), json!([]));
    cancel("writing");
    claim("intervening", "first");
    assert_eq!(ready(), json!([]));
    cancel("intervening");
    assert_eq!(output(&w, &["automation", "ready", "other"]), json!([]));
    run(
        &w,
        &["work", "note", "reading", "first", "important update"],
        true,
    );
    assert_eq!(ready()[0]["job"], "reading");
    assert_eq!(ready(), json!([]));
    let inbox = run(&w, &["work", "inbox", "next"], true);
    assert!(inbox.contains("ready") && inbox.contains("important update"));
    run(
        &w,
        &["work", "check", "reading", "next", "Projects/item"],
        false,
    );
    run(&w, &["work", "start", "reading", "next"], true);
    run(
        &w,
        &["work", "check", "reading", "next", "Projects/item"],
        true,
    );
    assert_eq!(ready(), json!([]));
}

#[test]
fn coverage_only_credits_a_checked_readback_and_flags_separate_sources() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    run(p, &["setup", "Desk", "--apply"], true);
    let w = p.join("Desk");
    let external = p.join("external");
    fs::create_dir(&external).unwrap();
    fs::write(external.join("note.md"), "not in this capture").unwrap();
    run(
        &w,
        &["adopt", external.to_str().unwrap(), "writer", "--apply"],
        true,
    );
    run(p, &["recovery", "capture", "Desk", "set", "--apply"], true);
    let pin = format!(
        "{:x}",
        Sha256::digest(fs::read(p.join("set/manifest.json")).unwrap())
    );
    let args = [
        "recovery",
        "coverage",
        "set",
        "--sha256",
        &pin,
        "--restored",
        "readback",
    ];
    let summary = output(p, &args[..5]);
    assert_eq!(summary["restore_verified_at_utc"], Value::Null);
    assert!(summary["verified_at_utc"].as_str().unwrap().len() >= 19);
    assert!(
        summary["separate_sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s.as_str().unwrap().ends_with("external"))
    );
    assert_eq!(summary["full_project_backup"], false);
    assert_eq!(summary["recall_enabled"], false);
    let gap = run(
        p,
        &[&args[..5], &["--expect", "Projects/omitted.md"]].concat(),
        false,
    );
    assert!(gap.contains("Projects/omitted.md") && gap.contains("required files missing"));
    run(p, &[&args[..5], &["--expect", "AGENTS.md"]].concat(), true);
    run(
        p,
        &[&args[..5], &["--expect", "../external/note.md"]].concat(),
        false,
    );
    run(
        p,
        &[
            "recovery", "restore", "set", "readback", "--sha256", &pin, "--apply",
        ],
        true,
    );
    let verified = output(p, &args);
    assert!(verified["restore_verified_at_utc"].is_string());
    assert!(
        verified["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "ledger.sqlite")
    );
    fs::write(p.join("readback/settings.json"), "{}").unwrap();
    run(p, &args, false);
    run(
        p,
        &["recovery", "coverage", "set", "--sha256", &"0".repeat(64)],
        false,
    );
}

#[test]
fn job_gate_rejects_unrelated_stale_and_failed_results() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    run(p, &["setup", "Desk", "--apply"], true);
    let w = p.join("Desk");
    for name in ["api", "viewer"] {
        let dir = p.join(name);
        fs::create_dir(&dir).unwrap();
        run(
            &w,
            &["adopt", dir.to_str().unwrap(), "owner", "--apply"],
            true,
        );
    }
    run(&w, &["contract", "link", "api", "viewer", "--apply"], true);
    let file = p.join("api/feed.json");
    let reader = p.join("viewer/reader.exe");
    // Keep the repeatedly hashed fixture small on debug builds. Use the
    // platform's native text reader and a payload with a required field.
    #[cfg(windows)]
    let binary = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
        .join("System32/findstr.exe");
    #[cfg(not(windows))]
    let binary = std::path::PathBuf::from(if Path::new("/usr/bin/grep").exists() {
        "/usr/bin/grep"
    } else {
        "/bin/grep"
    });
    fs::copy(&binary, &reader).unwrap();
    let payload =
        r#"{"components":[{"id":"svc","owner":"ops","recovery":"restore"}],"connections":[]}"#;
    fs::write(&file, payload).unwrap();
    let manifest = json!({"version":1,"checks":[{"id":"feed","provider":"api","consumer":"viewer","candidate":"feed.json","reader":"reader.exe","args":["components"]}]});
    fs::write(w.join("suite.json"), manifest.to_string()).unwrap();
    run(
        &w,
        &[
            "work",
            "claim",
            "other",
            "a",
            "api/unrelated",
            "--brief",
            "unrelated",
        ],
        true,
    );
    run(&w, &["contract", "gate", "other", "a", "suite.json"], false);
    run(
        &w,
        &[
            "work",
            "claim",
            "publish",
            "a",
            "api/feed.json",
            "api/other.json",
            "--brief",
            "publish",
        ],
        true,
    );
    fs::write(w.join("Memory/Handoffs/publish.md"), "Prepared feed.\n").unwrap();
    let gate = ["contract", "gate", "publish", "a", "suite.json"];
    let preview = || {
        output(&w, &gate)["gate_sha256"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let check = |pin: &str, receipt: &str, ok: bool| {
        run(
            &w,
            &[&gate[..], &["--apply", pin, "--receipt", receipt]].concat(),
            ok,
        )
    };
    let finish = |success| run(&w, &["work", "done", "publish", "a", "done"], success);
    let before = preview();
    run(&w, &[&gate[..], &["--arm", &before]].concat(), true);
    assert!(finish(false).contains("contract"));
    let release = run(
        &w,
        &[
            "work",
            "release",
            "publish",
            "a",
            "api/feed.json",
            "checked",
        ],
        false,
    );
    assert!(release.contains("contract"));
    run(
        &w,
        &["contract", "gate", "publish", "a", "../suite.json"],
        false,
    );
    let ledger = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    ledger
        .execute(
            "UPDATE jobs SET deadline=unixepoch()-60 WHERE id='publish'",
            [],
        )
        .unwrap();
    assert!(run(&w, &gate, false).contains("expired"));
    ledger
        .execute(
            "UPDATE jobs SET deadline=unixepoch()+1800 WHERE id='publish'",
            [],
        )
        .unwrap();
    drop(ledger);
    fs::write(&file, "invalid").unwrap();
    check(&before, "unapproved.json", false);
    assert!(!w.join("unapproved.json").exists());
    check(&preview(), "failed.json", false);
    assert!(finish(false).contains("contract"));
    fs::write(&file, payload).unwrap();
    check(&preview(), "ok.json", true);
    fs::write(&file, format!("{payload} ")).unwrap();
    assert!(finish(false).contains("contract"));
    fs::write(&file, payload).unwrap();
    fs::write(&reader, "changed reader").unwrap();
    assert!(finish(false).contains("contract"));
    fs::copy(&binary, &reader).unwrap();
    fs::write(w.join("ok.json"), "{}").unwrap();
    assert!(finish(false).contains("contract"));
    check(&preview(), "retry.json", true);
    let ledger = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    ledger.execute("UPDATE events SET at=unixepoch()-1801 WHERE job='publish' AND action='contract-passed'",[]).unwrap();
    assert!(finish(false).contains("stale"));
    ledger
        .execute(
            "UPDATE events SET at=unixepoch() WHERE job='publish' AND action='contract-passed'",
            [],
        )
        .unwrap();
    drop(ledger);
    run(
        &w,
        &["work", "transfer", "publish", "a", "b", "stopped"],
        true,
    );
    run(&w, &["work", "done", "publish", "b", "done"], false);
    let pin = output(&w, &["contract", "gate", "publish", "b", "suite.json"]);
    run(
        &w,
        &[
            "contract",
            "gate",
            "publish",
            "b",
            "suite.json",
            "--apply",
            pin["gate_sha256"].as_str().unwrap(),
            "--receipt",
            "second.json",
        ],
        true,
    );
    run(&w, &["work", "done", "publish", "b", "done"], true);
}

#[test]
fn work_help_is_layout_neutral() {
    let text = run(&std::env::temp_dir(), &["work", "--help"], true);
    assert!(!text.contains("Handoffs/ID.md"), "{text}");
}
