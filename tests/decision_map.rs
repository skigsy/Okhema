// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn okhema(dir: &Path, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn map_follows_written_changes_and_keeps_possible_patterns_tentative() {
    let tmp = tempfile::tempdir().unwrap();
    okhema(tmp.path(), &["init", "Workspace", "--apply"]);
    let root = tmp.path().join("Workspace");
    let choice = "Decision: Use linen over canvas because it drapes.";
    for project in ["Press", "Gallery", "Archive"] {
        let dir = root.join("Projects").join(project);
        fs::create_dir_all(&dir).unwrap();
        let body = match project {
            "Press" => format!(
                "## 2025-05-07 — Binding\nDecision: Use cloth covers.\nReason: Cloth holds the fold.\n\
                 Correction: replaces L2 with linen covers.\nOutcome: The fold held.\n{choice}\n\
                 ```md\nDecision: Example only.\n```"
            ),
            "Gallery" => "Preference: Prefer linen over canvas because it lasts.\nIdea: Print </script><script>probe()</script> literally.".to_owned(),
            _ => format!("{choice}\nDecision: Unselected."),
        };
        fs::write(dir.join("STATUS.md"), body).unwrap();
    }
    let args = [
        "reader",
        "view",
        "Projects/Press",
        "--notes-only",
        "--note",
        "STATUS.md",
        "--map",
    ];
    let single: Value =
        serde_json::from_str(&okhema(&root, &[&args[..], &["--json"]].concat())).unwrap();
    assert!(
        !single["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["kind"] == "pattern")
    );
    let combined = [&args[..], &["--also", "Projects/Gallery"]].concat();
    let json = okhema(&root, &[&combined[..], &["--json"]].concat());
    assert!(!json.contains("Unselected.") && !json.contains("Example only."));
    let map: Value = serde_json::from_str(&json).unwrap();
    let nodes = map["nodes"].as_array().unwrap();
    let at = |line: u64| {
        nodes
            .iter()
            .find(|n| n["entry"] == 0 && n["line"] == line)
            .unwrap()
    };
    assert_eq!(at(2)["insight"]["active"], false);
    assert_eq!(at(2)["insight"]["date"], "2025-05-07");
    assert_eq!(at(4)["insight"]["prior"], 2);
    for (from, to, kind) in [(2, 3, "reason"), (4, 2, "corrects"), (4, 5, "outcome")] {
        assert!(
            map["edges"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["from"] == at(from)["id"]
                    && e["to"] == at(to)["id"]
                    && e["kind"] == kind)
        );
    }
    fs::write(root.join("Projects/Press/STATUS.md"), choice).unwrap();
    let json = okhema(&root, &[&combined[..], &["--json"]].concat());
    let map: Value = serde_json::from_str(&json).unwrap();
    let nodes = map["nodes"].as_array().unwrap();
    let pattern = nodes.iter().find(|n| n["kind"] == "pattern").unwrap();
    assert_eq!(pattern["action_authorized"], false);
    assert_eq!(pattern["confirmed"], false);
    let evidence = pattern["evidence"].as_array().unwrap();
    assert_eq!(evidence.len(), 2);
    for item in evidence {
        assert!(nodes.iter().any(|n| n["source"] == item["source"]
            && n["line"] == item["line"]
            && n["revision"].as_str().unwrap().len() == 64));
    }
    let html = okhema(&root, &combined);
    assert!(!html.contains("Unselected.") && !html.contains("<script>probe()"));
    assert!(html.contains("Decisions") && html.contains("Reported outcome"));
}
