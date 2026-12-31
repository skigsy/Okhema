// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::fs;
use std::process::Command;

#[test]
fn explicit_grant_drift_and_revocation() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("project space");
    let key = tmp.path().join("client.key");
    let run = |args: &[&str], ok: bool| {
        let result = Command::new(env!("CARGO_BIN_EXE_okhema"))
            .arg("-C")
            .arg(&root)
            .args(args)
            .env("OKHEMA_CLIENT_SECRET_FILE", &key)
            .output()
            .unwrap();
        assert_eq!(
            result.status.success(),
            ok,
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice::<Value>(&result.stdout).unwrap_or(Value::Null)
    };
    assert!(
        Command::new(env!("CARGO_BIN_EXE_okhema"))
            .args(["init", root.to_str().unwrap(), "--apply"])
            .output()
            .unwrap()
            .status
            .success()
    );
    fs::create_dir_all(root.join("Projects/one")).unwrap();
    fs::create_dir_all(root.join("Roles")).unwrap();
    let role = root.join("Roles/auditor.md");
    fs::write(&role, "Only read verified claims.").unwrap();
    let mut add = vec![
        "client",
        "add",
        "one",
        "--scope",
        "Projects/one",
        "--role",
        "auditor",
        "--secret-file",
        key.to_str().unwrap(),
    ];
    let preview = run(&add, true);
    let file = root.join(".okhema/connectors.sqlite");
    assert!(!file.exists() && !key.exists());
    add.extend(["--apply", preview["preview_digest"].as_str().unwrap()]);
    fs::write(&role, "Changed").unwrap();
    run(&add, false);
    assert!(!key.exists());
    fs::write(&role, "Only read verified claims.").unwrap();
    let grant = run(&add, true);
    assert!(
        !grant
            .to_string()
            .contains(fs::read_to_string(&key).unwrap().trim())
    );
    let read = ["client", "call", "one", "role_read"];
    assert_eq!(run(&read, true)["action_authorized"], false);
    run(
        &[
            "client",
            "call",
            "one",
            "find",
            "--json",
            r#"{"phrase":"secret"}"#,
        ],
        false,
    );
    run(
        &[
            "client",
            "call",
            "one",
            "role_read",
            "--json",
            r#"{"path":"../"}"#,
        ],
        false,
    );
    fs::write(&role, "unreviewed").unwrap();
    run(&read, false);
    fs::write(&role, "Only read verified claims.").unwrap();
    let snapshot = fs::read(&file).unwrap();
    run(&["client", "revoke", "one"], true);
    run(&read, false);
    fs::write(file, snapshot).unwrap();
    run(&read, false);
}
