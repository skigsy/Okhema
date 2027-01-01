// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    process::{Command, Output},
    time::{Duration, SystemTime},
};
use tempfile::tempdir;

fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
fn run(dir: &std::path::Path, plan: &Value, flags: &[&str]) -> Output {
    fs::write(dir.join("plan.json"), plan.to_string()).unwrap();
    Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(dir)
        .args(["checkup", "plan.json"])
        .args(flags)
        .output()
        .unwrap()
}
fn report(out: Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
}
fn fixture() -> Value {
    json!({"version":1,"checks":[
        {"kind":"pin","id":"tool","owner":"ops","path":"tool","sha256":hash("binary")},
        {"kind":"delivery","id":"result","owner":"ops","source":"result","destination":"copy","max_age_seconds":60}
    ]})
}
#[test]
fn catch_drift_even_after_a_good_run() {
    let t = tempdir().unwrap();
    let d = t.path();
    let p = fixture();
    fs::write(d.join("tool"), "binary").unwrap();
    fs::write(d.join("result"), "current").unwrap();
    fs::write(d.join("copy"), "current").unwrap();
    assert!(run(d, &p, &["--strict"]).status.success());
    assert!(!d.join(".okhema").exists());
    fs::write(d.join("tool"), "changed").unwrap();
    fs::write(d.join("copy"), "private-data").unwrap();
    let out = run(d, &p, &["--strict"]);
    assert!(!out.status.success());
    let v = report(out);
    assert_eq!(v["attention_by_owner"], json!({"ops":["tool","result"]}));
    assert_eq!(v["checks"][0]["state"], "pin_changed");
    assert_eq!(v["checks"][1]["state"], "mismatch");
    assert!(!v.to_string().contains("private-data"));
    fs::remove_file(d.join("copy")).unwrap();
    assert_eq!(report(run(d, &p, &[]))["checks"][1]["state"], "missing");
    fs::hard_link(d.join("result"), d.join("copy")).unwrap();
    assert_ne!(report(run(d, &p, &[]))["checks"][1]["state"], "ok");
    fs::remove_file(d.join("copy")).unwrap();
    fs::write(d.join("copy"), "current").unwrap();
    for (when, expected) in [
        (SystemTime::now() - Duration::from_secs(300), "stale"),
        (SystemTime::now() + Duration::from_secs(300), "future"),
    ] {
        fs::File::options()
            .write(true)
            .open(d.join("copy"))
            .unwrap()
            .set_modified(when)
            .unwrap();
        assert_eq!(report(run(d, &p, &[]))["checks"][1]["state"], expected);
    }
}
#[test]
fn refuses_ambiguous_configuration() {
    let t = tempdir().unwrap();
    let d = t.path();
    for (key, bad) in [
        ("path", "../file"),
        ("path", "/etc/file"),
        ("path", "C:/hidden"),
        ("path", "f:alt"),
        ("sha256", "xyz"),
        ("extra", "ignored"),
    ] {
        let mut p = fixture();
        p["checks"][0][key] = json!(bad);
        assert!(!run(d, &p, &[]).status.success());
    }
    let mut p = fixture();
    assert!(!run(d, &p, &["-C", "."]).status.success());
    p["checks"][1]["id"] = json!("tool");
    assert!(!run(d, &p, &[]).status.success());
}
#[test]
fn proof_never_overrides_holds_or_closes_requests() {
    let t = tempdir().unwrap();
    let d = t.path();
    let mut p = json!({"version":1,"checks":[],"inbox":{"path":"inbox.json","max_age_seconds":60,"reviews":[]}});
    let mut rows = json!({"requests":[{"requestId":"r","requester":"reader","ticket":"task","evidence":"ref","opened":1,"scopes":["project/note"],"state":"ready","blockers":[],"ownScopes":[]}]});
    let save = |v: &Value| fs::write(d.join("inbox.json"), v.to_string()).unwrap();
    save(&rows);
    let first = report(run(d, &p, &[]));
    assert_eq!(first["requests"][0]["state"], "needs_review");
    fs::write(d.join("proof"), "verified").unwrap();
    p["inbox"]["reviews"] = json!([{"request_id":"r","identity_sha256":first["requests"][0]["identity_sha256"],"proof":[{"path":"proof","sha256":hash("verified")}]}]);
    let state = |rows: &Value| {
        save(rows);
        let out = report(run(d, &p, &[]));
        assert_eq!(out["requests"][0]["closure_authorized"], false);
        assert_eq!(
            fs::read_to_string(d.join("inbox.json")).unwrap(),
            rows.to_string()
        );
        out["requests"][0]["state"].clone()
    };
    assert_eq!(state(&rows), "evidence_matches");
    for key in ["ticket", "evidence", "requester"] {
        let mut other = rows.clone();
        other["requests"][0][key] = json!("other");
        assert_eq!(state(&other), "identity_changed");
    }
    rows["requests"][0]["blockers"] = json!(["another"]);
    assert_eq!(state(&rows), "held_or_unknown");
    rows["requests"][0]["blockers"] = json!([]);
    fs::write(d.join("proof"), "changed").unwrap();
    assert_eq!(state(&rows), "proof_changed");
    fs::remove_file(d.join("proof")).unwrap();
    assert_eq!(state(&rows), "proof_changed");
    let mut changed = rows.clone();
    changed["requests"][0]["scopes"] = json!(["other"]);
    assert_eq!(state(&changed), "identity_changed");
    fs::File::options()
        .write(true)
        .open(d.join("inbox.json"))
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(600))
        .unwrap();
    assert!(!run(d, &p, &[]).status.success());
    assert_eq!(state(&json!({"requests":[]})), "absent_from_snapshot");
    for bad in [
        json!({"requests":[rows["requests"][0],rows["requests"][0]]}),
        json!({"partial":true,"requests":[]}),
        json!({}),
    ] {
        save(&bad);
        assert!(!run(d, &p, &[]).status.success());
    }
}
