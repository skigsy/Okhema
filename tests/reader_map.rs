// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn run(dir: &Path, args: &[&str], ok: bool) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        ok,
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    if !ok {
        assert!(output.stdout.is_empty(), "partial export for {args:?}");
    }
    String::from_utf8(output.stdout).unwrap()
}

fn workspace() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    run(tmp.path(), &["init", "Workspace", "--apply"], true);
    for (project, body) in [
        (
            "Book",
            "Decision: Use linen covers.\nGoal: Print twelve copies.\nSource: [Draft](Draft.md)",
        ),
        ("Studio", "Preference: Use natural light."),
        (
            "Press",
            "Idea: Print </script><script>mapProbe()</script> literally.",
        ),
        ("Bookcase", "Decision: Unselected sibling."),
        ("private", "Decision: Restricted notes."),
    ] {
        let dir = tmp.path().join("Workspace/Projects").join(project);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("STATUS.md"), body).unwrap();
    }
    fs::write(
        tmp.path().join("Workspace/Projects/Book/Draft.md"),
        "Idea: Unselected draft.",
    )
    .unwrap();
    tmp
}

#[test]
fn map_keeps_typed_notes_and_sources_within_the_selection() {
    let tmp = workspace();
    let w = &tmp.path().join("Workspace");
    let args = &[
        "reader",
        "view",
        "Projects/Book",
        "--notes-only",
        "--note",
        "STATUS.md",
        "--also",
        "Projects/Studio",
        "--also",
        "Projects/Press",
        "--map",
    ];
    let json = run(w, &[&args[..], &["--json"]].concat(), true);
    let html = run(w, args, true);
    for export in [&json, &html] {
        assert!(!export.contains("Unselected"));
        assert!(!export.contains("Restricted notes"));
    }

    let map: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(map["action_authorized"], false);
    let nodes = map["nodes"].as_array().unwrap();
    for (kind, project, phrase) in [
        ("decision", "Book", "linen covers"),
        ("goal", "Book", "twelve copies"),
        ("preference", "Studio", "natural light"),
        ("idea", "Press", "</script><script>mapProbe()</script>"),
    ] {
        let source = format!("Projects/{project}/STATUS.md");
        assert!(
            nodes.iter().any(|n| n["kind"] == kind
                && n["source"] == source
                && n["text"].as_str().unwrap().contains(phrase)),
            "missing {kind} from {source}"
        );
        assert!(html.contains(&source));
        let node = nodes.iter().find(|n| n["kind"] == kind).unwrap();
        assert!(node["line"].as_u64().is_some_and(|line| line > 0));
        assert_eq!(node["revision"].as_str().unwrap().len(), 64);
    }
    let edges = map["edges"].as_array().unwrap();
    assert!(!edges.is_empty());
    for edge in edges {
        for end in ["from", "to"] {
            assert!(!edge[end].is_null() && nodes.iter().any(|n| n["id"] == edge[end]));
        }
        assert!(!edge["why"].as_str().unwrap().trim().is_empty());
    }

    assert!(html.contains("Content-Security-Policy"));
    assert!(html.contains("default-src 'none'"));
    assert!(html.contains("mapProbe()"));
    assert!(!html.contains("<script>mapProbe()"));
}

#[test]
fn additional_projects_require_an_explicit_notes_map_and_safe_paths() {
    let tmp = workspace();
    let w = &tmp.path().join("Workspace");
    let args = &[
        "reader",
        "view",
        "Projects/Book",
        "--note",
        "STATUS.md",
        "--also",
    ];
    for extra in [
        &["Projects/Studio", "--notes-only"][..],
        &["Projects/Studio", "--map"],
        &["Projects/private", "--map", "--notes-only"],
        &["Projects/Book", "--map", "--notes-only"],
        &["Projects/Book/../Studio", "--map", "--notes-only"],
    ] {
        run(w, &[&args[..], extra].concat(), false);
    }
}
