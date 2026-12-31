// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use std::{fs, path::Path, process::Command};
fn run(root: &Path, args: &[&str], ok: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        out.status.success(),
        ok,
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn five_folders_and_verified_lifecycle() {
    let tmp = tempfile::tempdir().unwrap();
    let parent = tmp.path();
    run(
        parent,
        &[
            "init",
            "desk",
            "--storage",
            "cache,archive,staging",
            "--apply",
        ],
        true,
    );
    let root = &parent.join("desk");
    for name in [
        "Memory/Handoffs",
        "Systems/Skills",
        "Projects",
        "Storage/Cache",
        "Storage/Staging",
        "Storage/Archive",
        "Deliverables",
    ] {
        assert!(root.join(name).is_dir(), "{name}");
    }
    assert!(!root.join("Handoffs").exists() && !parent.join("desk Storage").exists());
    assert!(
        fs::read_to_string(root.join("START_HERE.md"))
            .unwrap()
            .contains("Memory/Handoffs")
    );
    run(
        root,
        &[
            "start",
            "order",
            "editor",
            "Projects/art",
            "--brief",
            "New proof",
        ],
        true,
    );
    let note = root.join("Memory/Handoffs/order.md");
    fs::write(
        &note,
        "Proof exported.\n\n## Verification\nChecked by reader.\n",
    )
    .unwrap();
    run(root, &["checkpoint", "order", "other", "exported"], false);
    run(root, &["checkpoint", "order", "editor", "exported"], true);
    run(root, &["finish", "order", "editor", "checked"], true);
    assert!(!note.exists());
    assert!(run(root, &["handoff-read", "order"], true).contains("Proof exported"));
    assert!(root.join("Memory/Handoffs/done/order.md").is_file());
    fs::write(root.join("Storage/Archive/hidden.md"), "secretarchivevalue").unwrap();
    fs::create_dir_all(root.join("Projects/Example/Storage")).unwrap();
    fs::write(
        root.join("Projects/Example/Storage/normal.md"),
        "normalprojectvalue",
    )
    .unwrap();
    run(root, &["index", "."], true);
    assert!(run(root, &["find", "normalprojectvalue"], true).contains("normal.md"));
    assert!(!run(root, &["find", "secretarchivevalue"], true).contains("hidden.md"));
    let set = run(
        parent,
        &["recovery", "capture", "desk", "set", "--apply"],
        true,
    );
    assert!(set.contains("Memory/Handoffs/done/order.md") && !set.contains("hidden.md"));
    assert!(
        parent
            .join("set/files/Memory/Handoffs/done/order.md")
            .is_file()
    );
}

#[test]
fn legacy_transition_rejects_drift_and_reverses_with_current_notes() {
    let temp = tempfile::tempdir().unwrap();
    let parent = temp.path();
    let root = &parent.join("desk");
    run(
        parent,
        &[
            "setup",
            "desk",
            "--answers",
            r#"{"layout":1,"storage":["archive"]}"#,
            "--apply",
        ],
        true,
    );
    let archive = parent.join("desk Storage/Archive/item.txt");
    fs::write(&archive, "original").unwrap();
    let finish = |name: &str, folder: &str| {
        run(
            root,
            &[
                "start",
                name,
                "owner",
                "Projects/example",
                "--brief",
                "Export",
            ],
            true,
        );
        fs::write(
            root.join(folder).join(format!("{name}.md")),
            "Verified export.\n",
        )
        .unwrap();
        run(root, &["finish", name, "owner", "readback"], true);
    };
    let plan = |to: &str| {
        let text = run(parent, &["recovery", "layout", "desk", "--to", to], true);
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["sha256"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let apply = |to: &str, pin: &str, pass: bool| {
        run(
            parent,
            &["recovery", "layout", "desk", "--to", to, "--plan", pin],
            pass,
        );
    };
    finish("old", "Handoffs");
    let note = root.join("Handoffs/done/old.md");
    let original = fs::read(&note).unwrap();
    fs::write(&note, "unrecorded change").unwrap();
    run(parent, &["recovery", "layout", "desk", "--to", "2"], false);
    fs::write(&note, original).unwrap();
    let stale = plan("2");
    fs::write(&archive, "updated").unwrap();
    apply("2", &stale, false);
    assert!(root.join("Handoffs/done/old.md").exists());
    apply("2", &plan("2"), true);
    run(root, &["doctor"], true);
    assert!(run(root, &["handoff-read", "old"], true).contains("Verified export"));
    fs::create_dir(root.join("Handoffs")).unwrap();
    run(root, &["brief"], false);
    fs::remove_dir(root.join("Handoffs")).unwrap();
    finish("new", "Memory/Handoffs");
    apply("1", &plan("1"), true);
    run(root, &["doctor"], true);
    assert!(root.join("Handoffs/done/old.md").is_file());
    assert!(root.join("Handoffs/done/new.md").is_file());
    assert_eq!(fs::read_to_string(archive).unwrap(), "updated");
}

#[test]
fn a_missing_memory_folder_cannot_split_the_handoff_history() {
    let parent = tempfile::tempdir().unwrap();
    run(parent.path(), &["init", "desk", "--apply"], true);
    let root = parent.path().join("desk");
    fs::rename(root.join("Memory"), root.join("Older notes")).unwrap();
    run(
        &root,
        &[
            "start",
            "proof",
            "editor",
            "Projects/art",
            "--brief",
            "Proof",
        ],
        false,
    );
    assert!(!root.join("Memory").exists());
    assert!(root.join("Older notes/Handoffs").is_dir());
}
