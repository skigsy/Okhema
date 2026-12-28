// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::{fs, path::Path, process::Command};
fn cli(root: &Path, args: &[&str], success: bool) -> String {
    let p = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        p.status.success(),
        success,
        "{args:?} {}",
        String::from_utf8_lossy(&p.stderr)
    );
    String::from_utf8(p.stdout).unwrap()
}
#[test]
fn mixed_or_unsupported_state_never_creates_a_second_ledger() {
    let t = tempfile::tempdir().unwrap();
    let w = t.path();
    fs::create_dir(w.join(".previewframe")).unwrap();
    fs::write(w.join(".previewframe/state.sqlite"), b"private").unwrap();
    cli(w, &["attach", ".", "--apply"], false);
    assert!(!w.join(".okhema").exists());
    assert_eq!(
        fs::read(w.join(".previewframe/state.sqlite")).unwrap(),
        b"private"
    );
}
#[test]
fn identity_survives_an_app_switch_and_a_relabel() {
    let t = tempfile::tempdir().unwrap();
    cli(t.path(), &["setup", "Lab", "--apply"], true);
    let w = &t.path().join("Lab");
    let identity =
        || serde_json::from_str::<Value>(&cli(&w.join("Projects"), &["workspace"], true)).unwrap();
    let original = identity();
    fs::create_dir(w.join(".wireframe")).unwrap();
    fs::write(w.join(".wireframe/mockup.svg"), b"art").unwrap();
    fs::write(w.join(".keyframe"), b"notes").unwrap();
    assert_eq!(identity()["id"], original["id"]);
    assert_eq!(original["id"].as_str().unwrap().len(), 32);
    let cfg = w.join(".okhema/config.json");
    let mut plan: Value = serde_json::from_slice(&fs::read(&cfg).unwrap()).unwrap();
    plan["name"] = "Okhema".into();
    fs::write(&cfg, plan.to_string()).unwrap();
    cli(w, &["app", "prefer", "t3"], true);
    let new = identity();
    assert_eq!(new["id"], original["id"]);
    assert_eq!(new["name"], "Okhema");
    assert_eq!(new["preferred_app"], "t3");
    fs::create_dir(w.join(".previewframe")).unwrap();
    cli(
        w,
        &[
            "work", "claim", "blocked", "alex", "docs", "--brief", "sample",
        ],
        false,
    );
    assert!(!w.join("Ikhnos/Handoffs/blocked.md").exists());
}

#[test]
fn explicit_attach_preview_is_read_only_and_excludes_apply() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    let before = cli(root, &["attach", "."], true);
    assert_eq!(before, cli(root, &["attach", ".", "--preview"], true));
    cli(root, &["attach", ".", "--preview", "--apply"], false);
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
}

#[test]
fn attach_registers_the_owner_graph_without_importing_or_indexing_projects() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    fs::create_dir(root.join("Systems")).unwrap();
    let file = root.join("Systems/registry.json");
    let data = r#"{"components":[{"id":"one","owner":"ops"}],"connections":[]}"#;
    fs::write(&file, data).unwrap();
    assert!(cli(root, &["attach", ".", "--preview"], true).contains("Read-only source"));
    assert!(!root.join(".okhema").exists());
    cli(root, &["attach", ".", "--apply"], true);
    let source: Value = serde_json::from_str(&cli(root, &["plugin", "sources"], true)).unwrap();
    assert_eq!(source["components"], 1);
    assert_eq!(source["changed"], false);
    let export: Value = serde_json::from_str(&cli(root, &["export"], true)).unwrap();
    assert!(export["components"].as_array().unwrap().is_empty());
    assert_eq!(fs::read_to_string(file).unwrap(), data);
    assert!(root.join("Systems/map.md").is_file());
    assert!(!root.join("Mainframe").exists());
}

#[test]
fn standalone_creation_never_ignores_an_explicit_workspace() {
    let cwd = tempfile::tempdir().unwrap();
    let requested = tempfile::tempdir().unwrap();
    for (operation, destination) in [("attach", "."), ("init", "new"), ("setup", "new")] {
        cli(
            cwd.path(),
            &[
                "-C",
                requested.path().to_str().unwrap(),
                operation,
                destination,
                "--apply",
            ],
            false,
        );
        assert_eq!(fs::read_dir(cwd.path()).unwrap().count(), 0);
        assert_eq!(fs::read_dir(requested.path()).unwrap().count(), 0);
    }
}
