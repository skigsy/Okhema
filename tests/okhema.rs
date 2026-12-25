// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
fn cli(root: &Path, args: &[&str]) -> String {
    let result = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}
#[test]
fn headless_setup_keeps_agent_interfaces() {
    let temp = tempfile::tempdir().unwrap();
    let help = cli(temp.path(), &["--help"]);
    let commands: Vec<_> = help
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    assert!(!commands.contains(&"ui"));
    for name in ["mcp", "serve", "app", "work", "init"] {
        assert!(commands.contains(&name));
    }
    let ui = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(temp.path())
        .args(["ui", "--help"])
        .output()
        .unwrap();
    assert!(!ui.status.success());
    cli(temp.path(), &["init", "Lab", "--apply"]);
    assert!(cli(&temp.path().join("Lab"), &["--help"]).contains("Okhema"));
}
#[test]
fn opaque_registry_data_is_inert_and_survives_partial_updates() {
    let temp = tempfile::tempdir().unwrap();
    cli(temp.path(), &["setup", "Lab", "--apply"]);
    let w = &temp.path().join("Lab");
    let graph = json!({"format":{"rev":11},"components":[
      {"id":"db","owner_record":"ops","detail":"Description only","verification":{"cmd":["never.exe"],"allowed":false},"labels":[null,7]},
      {"id":"site","owner":"dev","recovery":"restart"}],
      "connections":[{"from":"site","to":"db","id":"a","relationship":"reads","meta":{"enabled":false}},
                     {"from":"site","to":"db","id":"b","relationship":"writes","weight":0.2}]});
    let raw = graph.to_string();
    fs::write(w.join("fixture.json"), &raw).unwrap();
    let export = || serde_json::from_str::<Value>(&cli(w, &["export"])).unwrap();
    let before = export();
    cli(w, &["import", "fixture.json"]);
    assert_eq!(export(), before);
    cli(w, &["import", "fixture.json", "--apply"]);
    assert_eq!(fs::read_to_string(w.join("fixture.json")).unwrap(), raw);
    let saved = export();
    assert_ne!(saved["components"][0]["recovery"], "Description only");
    assert!(!cli(w, &["report"]).contains("Description only"));
    assert_eq!(saved["format"], graph["format"]);
    assert_eq!(saved["connections"], graph["connections"]);
    for k in ["detail", "verification", "labels"] {
        assert_eq!(saved["components"][0][k], graph["components"][0][k]);
    }
    assert!(cli(w, &["import", "fixture.json"]).contains("2 unchanged"));
    let patch = json!({"components":[{"id":"site","owner":"ops","detail":"New description"},{"id":"db","owner":"ops","summary":"New summary"}],
                     "connections":[{"id":"a","from":"site","to":"db","relationship":"records"}]});
    fs::write(w.join("partial.json"), patch.to_string()).unwrap();
    cli(w, &["import", "partial.json", "--apply"]);
    let after = export();
    assert_eq!(after["format"], graph["format"]);
    assert_eq!(
        after["components"][0]["verification"],
        graph["components"][0]["verification"]
    );
    assert_eq!(after["components"][1]["recovery"], "restart");
    assert_eq!(after["components"][1]["detail"], "New description");
    assert_eq!(
        after["connections"][0]["meta"],
        graph["connections"][0]["meta"]
    );
    assert_eq!(after["connections"][1], graph["connections"][1]);
    fs::write(w.join("again.json"), after.to_string()).unwrap();
    cli(w, &["import", "again.json", "--prune", "--apply"]);
    assert_eq!(export(), after);
}
#[test]
fn watch_and_merge_preserve_typed_data() {
    let tmp = tempfile::tempdir().unwrap();
    cli(tmp.path(), &["setup", "Lab", "--apply"]);
    let w = &tmp.path().join("Lab");
    let g = json!({"components":[{"id":"a","owner":"me","summary":"here","group":"g","type":"k","status":"active"},{"id":"b","owner":"me"}],"connections":[{"from":"a","to":"b","id":"1","relationship":"reads"},{"from":"a","to":"b","id":"2","relationship":"writes"},{"from":"b","to":"a","id":"3","relationship":"callback"}]});
    for data in [
        g.clone(),
        json!({"components":[{"id":"a","owner":"me"}],"connections":[{"from":"a","to":"b","id":"1"}]}),
    ] {
        fs::write(w.join("g.json"), data.to_string()).unwrap();
        cli(w, &["import", "g.json", "--apply"]);
    }
    cli(w, &["register", "a", "me", "inspect", "--watch", "g.json"]);
    let out: Value = serde_json::from_str(&cli(w, &["export"])).unwrap();
    assert_eq!(out["connections"], g["connections"]);
    for k in ["group", "type", "status", "summary"] {
        assert_eq!(out["components"][0][k], g["components"][0][k]);
    }
}
#[test]
fn unrelated_setup_preview() {
    let tmp = tempfile::tempdir().unwrap();
    let w = tmp.path().join("mixed");
    fs::create_dir_all(w.join(".previewframe")).unwrap();
    cli(&w, &["setup", tmp.path().join("other").to_str().unwrap()]);
}
