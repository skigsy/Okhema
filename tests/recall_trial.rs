// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn run(dir: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(dir)
        .args(arguments)
        .output()
        .unwrap()
}

fn ok(dir: &Path, arguments: &[&str]) -> String {
    let out = run(dir, arguments);
    assert!(
        out.status.success(),
        "{arguments:?}: {} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn preview_and_refusals_leave_the_destination_untouched() {
    let parent = tempfile::tempdir().unwrap();
    let d = parent.path();
    let preview = ok(d, &["trial", "badges", "proof desk"]);
    assert!(preview.contains("Preview") && preview.contains("--apply"));
    assert!(preview.contains("Memory.html") && preview.contains("offline"));
    let destination = d.join("proof desk");
    assert!(
        !run(d, &["-C", ".", "trial", "badges", "proof desk", "--apply"])
            .status
            .success()
    );
    assert_eq!(fs::read_dir(d).unwrap().count(), 0);
    fs::create_dir(&destination).unwrap();
    assert!(
        !run(d, &["trial", "badges", "proof desk", "--apply"])
            .status
            .success()
    );
    assert_eq!(fs::read_dir(destination).unwrap().count(), 0);
}

#[test]
fn a_new_process_finds_the_duplicate_and_keeps_the_hold_after_withdrawal() {
    let parent = tempfile::tempdir().unwrap();
    let d = parent.path();
    let args = ["trial", "badges", "proof desk", "--apply"];
    let log = ok(d, &args);
    for hint in [
        "Memory.html",
        "recall pickup Projects/studio",
        "Handoffs/proof.md",
        "Printing stays on hold",
    ] {
        assert!(log.contains(hint), "{log}");
    }
    let desk = d.join("proof desk");
    let story = fs::read_to_string(desk.join("Memory.html")).unwrap();
    let proof = fs::read_to_string(desk.join("Handoffs/proof.md")).unwrap();
    assert!(proof.contains("Eight badges confirmed") && proof.contains("Wax pencil"));
    assert!(proof.contains("Hold printing until the proof is signed."));
    assert!(story.contains(proof.trim_end()));
    assert!(story.contains("Advanced Memory"));
    assert!(story.contains("<title>Okhema Memory</title>") && story.contains("id=\"graph\""));
    assert!(!story.contains("Orbit") && !story.contains("Handoffs/label.md"));
    assert!(!run(d, &args).status.success());

    let pickup = || -> Value {
        serde_json::from_str(&ok(&desk, &["recall", "pickup", "Projects/studio"])).unwrap()
    };
    let basic = ok(&desk, &["memory", "pickup", "Projects/studio"]);
    assert_eq!(
        ok(&desk, &["recall", "pickup", "Projects/studio", "--basic"]),
        basic
    );
    let before = pickup();
    assert_eq!(before["handoff"], proof);
    assert_eq!(before["action_authorized"], false);
    assert_eq!(before["learning"]["outcome"], "mismatch");
    assert_eq!(before["learning"]["duplicate"], json!(["7"]));
    assert_eq!(before["learning"]["missing"], json!(["8"]));
    let archive = desk.join("Handoffs/done");
    for job in ["dawn", "noon", "dusk"] {
        let prior = fs::read_to_string(archive.join(format!("{job}.md"))).unwrap();
        assert!(story.contains(prior.trim_end()));
    }
    fs::write(archive.join("noon.md"), "Evidence withdrawn.").unwrap();
    let after = pickup();
    assert!(after.get("learning").is_none());
    assert_eq!(after["handoff"], proof);
    assert_eq!(after["limits"], before["limits"]);
    assert_eq!(after["action_authorized"], false);
    assert_eq!(fs::read_to_string(desk.join("Memory.html")).unwrap(), story);
}

#[test]
fn standalone_graphs_match_the_shared_viewer_and_their_own_notes() {
    let shell = include_str!("../assets/memory/graph.html")
        .replace(
            "<!-- WORDMARK -->",
            include_str!("../assets/memory/map/wordmark.svg").trim_end(),
        )
        .replace(
            "<!-- STYLE -->",
            include_str!("../assets/memory/graph.css").trim_end(),
        )
        .replace(
            "<!-- SCRIPT -->",
            include_str!("../assets/memory/graph.js").trim_end(),
        );
    for (notes, graph) in [
        (
            include_str!("../assets/memory/order.html"),
            include_str!("../examples/recall.html"),
        ),
        (
            include_str!("../assets/memory/memory.html"),
            include_str!("../examples/orbit.html"),
        ),
    ] {
        assert!(
            shell.replace("<!-- NOTES -->", notes.trim_end()) == graph,
            "Graph is out of date. Run scripts/recall-graph.ps1"
        );
    }
}
