// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::{TempDir, tempdir};

const CLI: &str = env!("CARGO_BIN_EXE_okhema");
fn invoke(dir: &Path, args: &[&str]) -> Output {
    Command::new(CLI)
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}
fn ok(dir: &Path, args: &[&str]) -> String {
    let out = invoke(dir, args);
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
fn fixture() -> (TempDir, PathBuf) {
    let t = tempdir().unwrap();
    let w = t.path().join("W");
    ok(t.path(), &["setup", "W", "--apply"]);
    for name in ["api", "second", "web"] {
        let dir = t.path().join(name);
        fs::create_dir(&dir).unwrap();
        ok(&w, &["adopt", dir.to_str().unwrap(), "operator", "--apply"]);
    }
    (t, w)
}

#[test]
fn proposed_relationships_require_consent_and_preserve_existing_graph() {
    let (t, w) = fixture();
    let manifest = r#"{
        "dependencies":{"api":"file:../api","remote":"1.0.0","other":"file:../outside"},
        "devDependencies":{"second":"link:../second"},
        "scripts":{"postinstall":"never-run"}
    }"#;
    fs::write(t.path().join("web/package.json"), manifest).unwrap();
    let original = ok(&w, &["export"]);
    let found: Value = serde_json::from_str(&ok(&w, &["contract", "discover"])).unwrap();
    assert_eq!(found.as_array().unwrap().len(), 2);
    assert_eq!(found[0]["provider"], "api");
    assert_eq!(found[0]["consumer"], "web");
    assert!(ok(&w, &["contract", "link", "api", "web"]).contains("--apply"));
    assert_eq!(ok(&w, &["export"]), original);
    for provider in ["api", "second", "api"] {
        ok(&w, &["contract", "link", provider, "web", "--apply"]);
        assert!(ok(&w, &["impact", provider]).contains("web"));
    }
    let after = ok(&w, &["export"]);
    assert!(
        !invoke(&w, &["contract", "link", "web", "api", "--apply"])
            .status
            .success()
    );
    assert_eq!(ok(&w, &["export"]), after);
    assert!(
        fs::read_to_string(w.join("Systems/map.md"))
            .unwrap()
            .contains("second")
    );
    assert_eq!(ok(&w, &["contract", "discover"]).trim(), "[]");
}

#[test]
fn downstream_reader_rejects_invalid_payload_and_does_not_change_health() {
    let (t, w) = fixture();
    // A separate copy acts as the downstream registry consumer. Import previews
    // parse and validate a real candidate without committing graph changes.
    let parser = t.path().join("web").join(if cfg!(windows) {
        "reader.exe"
    } else {
        "reader"
    });
    fs::copy(CLI, &parser).unwrap();
    let candidate = t.path().join("api/source data.json");
    let good = r#"{"components":[{"id":"service","owner":"owner","recovery":"restore"}],"connections":[]}"#;
    fs::write(&candidate, good).unwrap();
    let mut args = [
        "contract",
        "check",
        "api",
        "web",
        "source data.json",
        "--",
        parser.to_str().unwrap(),
        "-C",
        w.to_str().unwrap(),
        "import",
    ];
    assert!(!invoke(&w, &args).status.success());
    ok(&w, &["contract", "link", "api", "web", "--apply"]);
    let prior = ok(&w, &["report"]);
    let receipt: Value = serde_json::from_str(&ok(&w, &args)).unwrap();
    assert_eq!(receipt["passed"], true);
    assert_eq!(receipt["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(fs::read_to_string(&candidate).unwrap(), good);
    fs::write(&candidate, "{").unwrap();
    let rejected = invoke(&w, &args);
    assert!(!rejected.status.success());
    let failed: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(failed["passed"], false);
    assert_ne!(receipt["sha256"], failed["sha256"]);
    assert_eq!(ok(&w, &["report"]), prior);
    fs::write(t.path().join("outside.json"), good).unwrap();
    args[4] = "../outside.json";
    assert!(!invoke(&w, &args).status.success());
    args[4] = "source data.json";
    args[6] = CLI;
    let out = invoke(&w, &args);
    assert!(!out.status.success() && out.stdout.is_empty());
}

#[test]
fn typescript_references_stay_advisory_and_inside_adopted_roots() {
    let (t, w) = fixture();
    fs::write(t.path().join("web/tsconfig.json"),r#"{"references":[{"path":"../api/tsconfig.json"},{"path":"../second"},{"path":"../../outside"}]}"#).unwrap();
    let before = ok(&w, &["export"]);
    let proposals: Value = serde_json::from_str(&ok(&w, &["contract", "discover"])).unwrap();
    assert_eq!(proposals.as_array().unwrap().len(), 2);
    assert_eq!(proposals[0]["source"], "tsconfig.json");
    assert_eq!(proposals[0]["provider"], "api");
    assert_eq!(ok(&w, &["export"]), before);
}

const EXAMPLE: &str = r#"{
  "version":1,
  "checks":[{
    "id":"feed",
    "provider":"api",
    "consumer":"web",
    "candidate":"feed.json",
    "reader":"reader.exe",
    "inputs":["schema.json"],
    "provider_inputs":["export.txt"]
  }]
}"#;
const PAYLOAD: &str =
    r#"{"components":[{"id":"svc","owner":"ops","recovery":"restore"}],"connections":[]}"#;

fn suite_fixture() -> (TempDir, PathBuf) {
    let (t, w) = fixture();
    ok(&w, &["contract", "link", "api", "web", "--apply"]);
    fs::copy(CLI, t.path().join("web/reader.exe")).unwrap();
    fs::write(t.path().join("web/schema.json"), "{}").unwrap();
    fs::write(t.path().join("api/export.txt"), "source").unwrap();
    fs::write(t.path().join("api/feed.json"), PAYLOAD).unwrap();
    let mut manifest: Value = serde_json::from_str(EXAMPLE).unwrap();
    manifest["checks"][0]["args"] = serde_json::json!(["-C", w, "import"]);
    fs::write(w.join("suite.json"), manifest.to_string()).unwrap();
    (t, w)
}

fn preview(w: &Path) -> String {
    let review: Value = serde_json::from_str(&ok(w, &["contract", "suite", "suite.json"])).unwrap();
    assert_eq!(
        review["plan"]["checks"][0]["reader_sha256"]
            .as_str()
            .unwrap()
            .len(),
        64
    );
    review["plan_sha256"].as_str().unwrap().to_owned()
}

fn execute(w: &Path, id: &str) -> Output {
    invoke(
        w,
        &[
            "contract",
            "suite",
            "suite.json",
            "--apply",
            id,
            "--receipt",
            "run.json",
        ],
    )
}

fn attest(w: &Path, pin: &str) -> bool {
    invoke(
        w,
        &[
            "contract",
            "attest",
            "suite.json",
            "run.json",
            "--sha256",
            pin,
        ],
    )
    .status
    .success()
}

#[test]
fn suite_requires_a_current_plan_and_a_separately_pinned_receipt() {
    let (t, w) = suite_fixture();
    let review = preview(&w);
    let receipt = w.join("run.json");
    for (name, bytes) in [
        ("api/export.txt", "source"),
        ("api/feed.json", PAYLOAD),
        ("web/schema.json", "{}"),
    ] {
        let path = t.path().join(name);
        fs::write(&path, "changed").unwrap();
        assert!(!execute(&w, &review).status.success());
        assert!(!receipt.exists());
        fs::write(&path, bytes).unwrap();
    }
    let reader = t.path().join("web/reader.exe");
    fs::write(&reader, "changed reader").unwrap();
    assert!(!execute(&w, &review).status.success());
    assert!(!receipt.exists());
    fs::copy(CLI, &reader).unwrap();

    let out = execute(&w, &review);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let summary: Value = serde_json::from_slice(&out.stdout).unwrap();
    let pin = summary["receipt_sha256"].as_str().unwrap();
    assert!(attest(&w, pin));
    assert!(!execute(&w, &review).status.success());
    assert!(attest(&w, pin));
    fs::write(t.path().join("api/feed.json"), "changed").unwrap();
    assert!(!attest(&w, pin));
    fs::write(t.path().join("api/feed.json"), PAYLOAD).unwrap();
    fs::write(receipt, "{}").unwrap();
    assert!(!attest(&w, pin));
}

#[test]
fn suite_fails_closed_before_launch_and_records_reader_failure() {
    let (t, w) = suite_fixture();
    let path = w.join("suite.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let review = preview(&w);
    let mut check = manifest["checks"][0].clone();
    manifest["checks"][0]["args"] = serde_json::json!(["--invalid"]);
    fs::write(&path, manifest.to_string()).unwrap();
    assert!(!execute(&w, &review).status.success());
    assert!(!w.join("run.json").exists());

    manifest["checks"] = serde_json::json!([check, check]);
    fs::write(&path, manifest.to_string()).unwrap();
    assert!(
        !invoke(&w, &["contract", "suite", "suite.json"])
            .status
            .success()
    );
    check["id"] = "second".into();
    check["candidate"] = "missing.json".into();
    manifest["checks"][1] = check;
    fs::write(&path, manifest.to_string()).unwrap();
    assert!(
        !invoke(&w, &["contract", "suite", "suite.json"])
            .status
            .success()
    );

    fs::write(t.path().join("api/missing.json"), "{").unwrap();
    let pin = preview(&w);
    let out = execute(&w, &pin);
    assert!(!out.status.success());
    let summary: Value = serde_json::from_slice(&out.stdout).unwrap();
    let saved: Value = serde_json::from_slice(&fs::read(w.join("run.json")).unwrap()).unwrap();
    assert_eq!(saved["results"][0]["passed"], true);
    assert_eq!(saved["results"][1]["passed"], false);
    assert!(!attest(&w, summary["receipt_sha256"].as_str().unwrap()));
}

#[test]
fn review_is_inert_and_a_zero_exit_does_not_cover_changed_edges() {
    let (t, w) = suite_fixture();
    let path = w.join("suite.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    // The test reader is deliberately stateful in this disposable workspace.
    // It edits the very relationship the suite was approved to check.
    manifest["checks"][0]["args"] = serde_json::json!(["-C", w, "import", "--apply"]);
    fs::write(&path, manifest.to_string()).unwrap();
    fs::write(
        t.path().join("api/feed.json"),
        r#"{"components":[],"connections":[{"from":"web","to":"api","relationship":"mutated"}]}"#,
    )
    .unwrap();
    let plan = preview(&w);
    assert!(!ok(&w, &["impact", "api"]).contains("mutated"));
    let out = execute(&w, &plan);
    assert!(!out.status.success());
    assert!(ok(&w, &["impact", "api"]).contains("mutated"));
    let saved: Value = serde_json::from_slice(&fs::read(w.join("run.json")).unwrap()).unwrap();
    assert_eq!(saved["results"][0]["error"], "plan changed during replay");
}

#[test]
fn oversized_suite_receipt_is_rejected_before_reserving_a_path() {
    let (_t, w) = suite_fixture();
    let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    // The manifest is tiny, but pinning the relationship would exceed the readback budget.
    let metadata = serde_json::json!({"extra":"x".repeat(16*1024*1024)}).to_string();
    assert!(
        db.execute(
            "UPDATE edges SET metadata=?1 WHERE provider='api' AND consumer='web'",
            [&metadata]
        )
        .unwrap()
            > 0
    );
    drop(db);
    let preview = invoke(&w, &["contract", "suite", "suite.json"]);
    assert!(!preview.status.success());
    assert!(String::from_utf8_lossy(&preview.stderr).contains("receipt exceeds"));
    assert!(!execute(&w, "unapproved").status.success());
    assert!(!w.join("run.json").exists());
}
