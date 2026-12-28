// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use std::{fs, path::Path, process::Command};

fn call(dir: &Path, args: &[&str], expected: bool) -> String {
    let r = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        r.status.success(),
        expected,
        "{:?} {:?} {:?}",
        args,
        String::from_utf8_lossy(&r.stdout),
        String::from_utf8_lossy(&r.stderr)
    );
    String::from_utf8(r.stdout).unwrap()
}

#[test]
fn open_twice_keeps_one_identity_and_refuses_partial_or_unowned_folders() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    call(p, &["open", "Studio"], true);
    assert!(!p.join("Studio").exists());
    let result = call(p, &["open", "Studio", "--apply"], true);
    assert!(result.contains("Read-only MCP") && result.contains("brief"));
    let root = p.join("Studio");
    let first = call(&root, &["workspace"], true);
    fs::write(root.join("SOUL.md"), "Custom owner instructions").unwrap();
    call(p, &["open", "Studio", "--apply"], true);
    assert_eq!(first, call(&root, &["workspace"], true));
    assert_eq!(
        fs::read_to_string(root.join("SOUL.md")).unwrap(),
        "Custom owner instructions"
    );
    call(&root, &["open", "Projects/Extra", "--apply"], false);
    assert!(!root.join("Projects/Extra").exists());
    fs::create_dir(p.join("Notes")).unwrap();
    fs::write(p.join("Notes/chapter.md"), "Contents stay put").unwrap();
    call(p, &["open", "Notes", "--apply"], false);
    assert!(!p.join("Notes/.okhema").exists());
    fs::create_dir(p.join("Notes/.okhema")).unwrap();
    call(p, &["open", "Notes", "--apply"], false);
    assert!(!p.join("Notes/.okhema/state.sqlite").exists());
}
