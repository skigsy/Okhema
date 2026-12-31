// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::{fs, path::Path, process::Command};

const START: &[&str] = &["recall", "start", "Projects/shop", "--app", "editor"];
const STATUS: &[&str] = &["recall", "automatic", "status"];

fn run(root: &Path, args: &[&str], success: bool) -> String {
    let base = if root.join(".okhema").is_dir() {
        root.parent().unwrap()
    } else {
        root
    };
    let output = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(root)
        .env(
            "OKHEMA_PROFILE_HOME",
            base.canonicalize().unwrap().join("isolated-profile"),
        )
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        success,
        "{args:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    if !success {
        assert!(output.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&output.stderr).contains("Wax pencil"));
    }
    String::from_utf8(output.stdout).unwrap()
}

fn json(root: &Path, args: &[&str]) -> Value {
    serde_json::from_str(&run(root, args, true)).unwrap()
}

fn checkpoint(w: &Path, job: &str, scope: &str) {
    run(
        w,
        &[
            "work",
            "claim",
            job,
            "writer",
            scope,
            "--brief",
            "Badge materials",
        ],
        true,
    );
    fs::write(
        w.join(format!("Memory/Handoffs/{job}.md")),
        "Paper labels smeared. Wax pencil passed the water test.\n\n## Next\nHold printing.",
    )
    .unwrap();
    run(w, &["work", "checkpoint", job, "writer", "checked"], true);
}

#[test]
fn current_plan_and_reviewed_guidance_are_scoped_pointers() {
    let temp = tempfile::tempdir().unwrap();
    run(temp.path(), &["init", "desk", "--apply"], true);
    let root = temp.path().join("desk");
    let project = root.join("Projects/shop");
    fs::create_dir(&project).unwrap();
    let file = project.join("AGENTS.md");
    let directive = "Local guidance [Projects/shop / 6f4a9b37f07eb69338cabe07e5570b00dc569ba33e4b5c8aa8fe76779d1ed3f2]: Check batch size.";
    fs::write(
        &file,
        format!("{directive}\r\n# Tea\r\nRead the packing holds.\r\n"),
    )
    .unwrap();
    fs::write(project.join("STATUS.md"), "Goal: Pack chamomile.\nCorrection: replaces L1 with pack peppermint.\nFollow-up: Inspect the cartons.\n").unwrap();
    let result = json(&root, START);
    let guides = &result["project_guides"];
    assert_eq!(guides[0]["local_guidance"]["line"], 1);
    let plan = &guides[1]["direction"];
    assert_eq!(plan["current"][0]["prior"], 1);
    assert_eq!(plan["earlier"][0]["changed_by"], 2);
    assert_eq!(plan["follow_ups"][0]["line"], 3);
    for word in [
        "peppermint",
        "chamomile",
        "cartons",
        "batch size",
        "packing holds",
    ] {
        assert!(!result.to_string().contains(word));
    }
    fs::write(file, format!("{directive}\n# Tea\nChanged.\n")).unwrap();
    assert!(
        json(&root, START)["project_guides"][0]
            .get("local_guidance")
            .is_none()
    );
    let view = [
        "reader",
        "view",
        "Projects/shop",
        "--notes-only",
        "--note",
        "STATUS.md",
    ];
    let html = run(&root, &[&view[..], &["--html"]].concat(), true);
    assert!(
        html.contains("Priorities and follow-ups")
            && html.contains("href=\"#p-0-2\"")
            && html.contains("id=\"p-0-2\"")
    );
    let map = json(&root, &[&view[..], &["--map", "--json"]].concat());
    let nodes = map["nodes"].as_array().unwrap();
    assert!(
        nodes
            .iter()
            .any(|n| n["status"] == "Current in this source" && n["direction"]["prior"] == 1)
    );
    assert!(
        nodes
            .iter()
            .any(|n| n["status"] == "Possible follow-up" && n["line"] == 3)
    );
    assert!(
        map["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["from"] == "note-0-2" && e["to"] == "note-0-1")
    );
}

#[test]
fn automatic_topic_can_point_to_a_later_amendment_without_copying_the_guide() {
    let temp = tempfile::tempdir().unwrap();
    run(temp.path(), &["init", "desk", "--apply"], true);
    let root = temp.path().join("desk");
    let project = root.join("Projects/shop");
    fs::create_dir(&project).unwrap();
    let status = project.join("STATUS.md");
    fs::write(
        &status,
        "# Delivery\nPackaging for a satellite delivery needs approval.\nThe forklift needs oil.\nCorrection: put satellite packaging on hold pending review. [Proof](check.md)\nAsk about packaging for birthday gifts.",
    )
    .unwrap();
    let args = [
        START,
        &["--topic", "What changed about satellite packaging?"],
    ]
    .concat();
    let pickup = json(&root, &args);
    let guide = &pickup["project_guides"][0];
    assert!(guide["match_line"].is_null());
    assert_eq!(guide["review_lines"], serde_json::json!([4, 2]));
    assert!(!pickup.to_string().contains("pending review"));
    assert_eq!(pickup["action_authorized"], false);

    fs::write(status, "The new inventory list is ready.").unwrap();
    let updated = json(&root, &args);
    let current = &updated["project_guides"][0];
    assert_ne!(current["sha256"], guide["sha256"]);
    assert!(current["review_lines"].as_array().unwrap().is_empty());
    run(&root, &["recall", "automatic", "off"], true);
    assert!(json(&root, &args).get("project_guides").is_none());
}

#[test]
fn a_private_topic_links_the_explanation_and_later_correction_without_exporting_text() {
    let temp = tempfile::tempdir().unwrap();
    run(temp.path(), &["init", "desk", "--apply"], true);
    let root = temp.path().join("desk");
    let dir = root.join("Projects/shop");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("DECISIONS.md");
    fs::write(&path,"## 2026-01-04 — Options\nDecision: Use a cedar frame.\nReason: The joinery stays visible.\nCorrection: replaces L2 with birch so that I can inspect the grain.").unwrap();
    let args = [START, &["--topic", "cedar frame"]].concat();
    assert!(
        json(&root, &args)["project_guides"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let with = [&args[..], &["--journal", "DECISIONS.md"]].concat();
    let result = json(&root, &with);
    let guide = &result["project_guides"][0];
    let trails = &guide["decision_trails"];
    assert_eq!(trails[0]["prior"], 2);
    assert_eq!(trails[0]["links"][0]["relation"], "intended");
    assert_eq!(trails[1]["links"][0]["line"], 3);
    assert!(!result.to_string().contains("joinery") && !result.to_string().contains("birch"));
    fs::write(&path, "Decision: Use a cedar frame.\nWithdrawn: L1").unwrap();
    let updated = json(&root, &with);
    let current = &updated["project_guides"][0];
    assert_ne!(guide["sha256"], current["sha256"]);
    assert_eq!(current["decision_trails"].as_array().unwrap().len(), 1);
    assert_eq!(current["decision_trails"][0]["kind"], "withdrawn");
    run(
        &root,
        &[&args[..], &["--journal", "../DECISIONS.md"]].concat(),
        false,
    );
    run(&root, &["recall", "automatic", "off"], true);
    assert!(json(&root, &with).get("project_guides").is_none());
}

#[test]
fn local_patterns_need_independent_evidence_and_respect_profile_pause() {
    let temp = tempfile::tempdir().unwrap();
    run(temp.path(), &["init", "desk", "--apply"], true);
    let root = temp.path().join("desk");
    let dir = root.join("Projects/shop");
    fs::create_dir(&dir).unwrap();
    let a = "Decision: Use linen over canvas because it drapes.";
    fs::write(dir.join("STATUS.md"), a).unwrap();
    let b = dir.join("README.md");
    fs::write(&b, a).unwrap();
    let args = [START, &["--topic", "linen over canvas"]].concat();
    assert_eq!(
        json(&root, &args)["observed_patterns"],
        serde_json::json!([])
    );
    fs::write(
        &b,
        "Preference: I chose linen over canvas because it lasts.",
    )
    .unwrap();
    let result = json(&root, &args);
    assert_eq!(result["observed_patterns"][0]["confirmed"], false);
    assert_eq!(
        result["observed_patterns"][0]["evidence"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(!result.to_string().contains("linen"));
    assert_eq!(result["preferences"], serde_json::json!([]));
    run(&root, &["profile", "pause"], true);
    assert_eq!(
        json(&root, &args)["observed_patterns"],
        serde_json::json!([])
    );
}

#[test]
fn automatic_topic_separates_literal_history_from_live_review_lines() {
    let temp = tempfile::tempdir().unwrap();
    run(temp.path(), &["init", "desk", "--apply"], true);
    let root = temp.path().join("desk");
    let project = root.join("Projects/shop");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join("STATUS.md"),
        "## Superseded\nBadge printing approved.\n### Examples\nHold: badge printing archived.\n## Badge printing\nBadge printing needs review.\nHold: this requires a signature.\nCorrection: badge printing moved to Thursday.\nHold: server upgrades are blocked.",
    )
    .unwrap();
    let pickup = json(&root, &[START, &["--topic", "badge printing"]].concat());
    let guide = &pickup["project_guides"][0];
    assert_eq!(guide["match_line"], 2);
    assert_eq!(guide["review_lines"], serde_json::json!([7, 8, 6, 5]));
    assert!(!pickup.to_string().contains("signature"));
    assert_eq!(pickup["action_authorized"], false);
}

#[test]
fn automatic_start_reuses_exact_evidence_and_never_falls_back_on_conflict() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let preview = run(dir, &["init", "desk", "--preview"], true);
    assert!(preview.contains("Automatic Memory on") && preview.contains("--no-automatic-memory"));
    assert!(!dir.join("desk").exists());
    run(dir, &["init", "desk", "--apply"], true);
    let root = dir.join("desk");
    let w = root.as_path();
    let instructions = fs::read_to_string(w.join("SOUL.md")).unwrap();
    assert!(instructions.contains("recall start SCOPE --app APP"));
    assert!(instructions.contains("recall automatic off"));
    assert!(instructions.contains("profile note SCOPE ID TOPIC --app APP"));
    fs::create_dir(w.join("Projects/shop")).unwrap();
    fs::write(
        w.join("Projects/shop/STATUS.md"),
        "# Materials\nWater test results\nKeep on hold.",
    )
    .unwrap();
    fs::write(w.join("Projects/shop/extra.md"), "Not a guide").unwrap();
    checkpoint(w, "proof", "Projects/shop");
    let result = json(w, &[START, &["--topic", "water test"]].concat());
    assert_eq!(result["evidence"]["job"], "proof");
    assert_eq!(result["evidence"]["state"], "active");
    assert_eq!(result["evidence"]["action_authorized"], false);
    assert_eq!(result["evidence"]["sha256"].as_str().unwrap().len(), 64);
    assert!(
        result["evidence"]["handoff"]
            .as_str()
            .unwrap()
            .contains("Hold printing")
    );
    assert_eq!(result["project_guides"][0]["match_line"], 2);
    assert_eq!(
        result["project_guides"][0]["source"],
        "Projects/shop/STATUS.md"
    );
    assert!(!result.to_string().contains("extra.md"));
    assert!(!w.join(".okhema/memory").exists());
    assert!(!w.join(".okhema/profile-receipt").exists());
    let elsewhere = json(w, &["recall", "start", "Projects/other", "--app", "editor"]);
    assert!(elsewhere["evidence"].is_null());
    assert_eq!(elsewhere["project_guides"], serde_json::json!([]));
    let alias = w.join("Projects/shop/README.md");
    fs::hard_link(w.join("Projects/shop/extra.md"), &alias).unwrap();
    run(w, START, false);
    fs::remove_file(alias).unwrap();
    for scope in [
        "Projects",
        "Projects/shop/Private",
        "Projects/../outside",
        "Systems/private",
    ] {
        run(w, &["recall", "start", scope, "--app", "editor"], false);
    }
    run(w, &["work", "note", "proof", "other", "Hold"], true);
    run(w, START, false);
    run(
        w,
        &["work", "checkpoint", "proof", "writer", "reconciled"],
        true,
    );
    run(w, &["work", "done", "proof", "writer", "tested"], true);
    let done = json(w, START);
    assert_eq!(done["evidence"]["state"], "done");
    assert_eq!(done["evidence"]["source"], "Memory/Handoffs/done/proof.md");
    fs::write(w.join("Memory/Handoffs/done/proof.md"), "Changed").unwrap();
    run(w, START, false);
    checkpoint(w, "next", "Projects/shop");
    run(
        w,
        &["memory", "enable", "shop", "next", "--limits", "Draft only"],
        true,
    );
    assert_eq!(json(w, START)["evidence"]["limits"], "Draft only");
    run(w, &["memory", "off", "shop"], true);
    run(w, START, false);
    run(w, &["work", "done", "next", "writer", "checked"], true);
    run(w, START, false);
    checkpoint(w, "third", "Projects/shop");
    run(w, START, false);
}

#[test]
fn old_work_and_mixed_jobs_never_gain_automatic_visibility() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    run(dir, &["setup", "desk", "--apply"], true);
    let root = dir.join("desk");
    let w = root.as_path();
    assert_eq!(json(w, STATUS)["enabled"], true);
    run(w, &["recall", "automatic", "off"], true);
    checkpoint(w, "prior", "Projects/shop");
    assert_eq!(json(w, START)["enabled"], false);
    run(w, &["recall", "automatic", "on"], true);
    assert!(json(w, START)["evidence"].is_null());
    run(w, &["work", "done", "prior", "writer", "checked"], true);
    run(
        w,
        &[
            "work",
            "claim",
            "mixed",
            "writer",
            "Projects/shop",
            "Projects/other",
            "--brief",
            "joint draft",
        ],
        true,
    );
    run(w, START, false);
    run(
        w,
        &[
            "work",
            "release",
            "mixed",
            "writer",
            "Projects/other",
            "verified",
        ],
        true,
    );
    run(w, START, false);
}

#[test]
fn opt_out_survives_instruction_refresh_and_shared_installations_stay_disconnected() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    assert!(
        run(dir, &["setup", "plain", "--no-automatic-memory"], true)
            .contains("\"no_automatic_memory\": true")
    );
    for args in [
        &["open", "quiet", "--no-automatic-memory", "--apply"][..],
        &["setup", "plain", "--no-automatic-memory", "--apply"],
        &[
            "setup",
            "team",
            "--answers",
            r#"{"level":"team"}"#,
            "--apply",
        ],
        &[
            "setup",
            "operations",
            "--answers",
            r#"{"level":"operations"}"#,
            "--apply",
        ],
    ] {
        run(dir, args, true);
        let w = dir.join(args[1]);
        assert_eq!(json(&w, STATUS)["enabled"], false);
        if args[1] == "quiet" {
            run(dir, args, true);
            assert_eq!(json(&w, STATUS)["enabled"], false);
        }
        if args[1] == "plain" {
            let review = json(&w, &["update-plan", "--instructions"]);
            run(
                &w,
                &[
                    "upgrade",
                    "--instructions",
                    "--plan",
                    review["sha256"].as_str().unwrap(),
                ],
                true,
            );
            assert_eq!(json(&w, STATUS)["enabled"], false);
        }
        assert!(!w.join(".okhema/recall/automatic.json").exists());
        assert!(!w.join(".okhema/profile-receipt").exists());
    }
    let adopted = dir.join("adopted");
    fs::create_dir(&adopted).unwrap();
    run(dir, &["attach", "adopted", "--apply"], true);
    assert_eq!(json(&adopted, STATUS)["enabled"], false);
    run(&adopted, &["recall", "automatic", "on"], false);
}

#[test]
fn only_one_checked_guide_has_a_review_pointer() {
    let tmp = tempfile::tempdir().unwrap();
    run(tmp.path(), &["init", "desk", "--apply"], true);
    let root = tmp.path().join("desk");
    let project = root.join("Projects/shop");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join("AGENTS.md"),
        "Next: Private order · review 2020-01-01",
    )
    .unwrap();
    let file = project.join("STATUS.md");
    fs::write(&file, "Goal: Private binding\nGoal: Private printing").unwrap();
    let start = json(&root, START);
    assert!(!start.to_string().contains("Private "));
    let guides = start["project_guides"].as_array().unwrap();
    assert_eq!(
        guides
            .iter()
            .filter(|g| g.get("attention").is_some())
            .count(),
        1
    );
    assert_eq!(
        guides[1]["attention"],
        serde_json::json!({"reason":"review_first","line":1,"action_authorized":false})
    );
    fs::write(&file, "Goal: Bind").unwrap();
    assert_eq!(
        json(&root, START)["project_guides"][0]["attention"]["reason"],
        "review_due"
    );
}

#[test]
fn dependency_links_require_a_selected_project() {
    let tmp = tempfile::tempdir().unwrap();
    run(tmp.path(), &["init", "desk", "--apply"], true);
    let root = tmp.path().join("desk");
    for name in ["shop", "press", "other"] {
        let project = root.join("Projects").join(name);
        fs::create_dir(&project).unwrap();
        fs::write(project.join("STATUS.md"), match name {
            "shop" => "Depends on: Projects/press\nDepends on: Projects/other\nRole: Designer\nNext: Print · review 2020-01-01",
            "press" => "Person: Designer",
            _ => "Person: Withheld",
        }).unwrap();
    }
    let result = json(
        &root,
        &[
            "reader",
            "view",
            "Projects/shop",
            "--notes-only",
            "--note",
            "STATUS.md",
            "--also",
            "Projects/press",
            "--map",
            "--json",
        ],
    );
    assert!(!result.to_string().contains("Withheld"));
    let links: Vec<_> = result["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "depends on")
        .collect();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["to"], "project-p1");
    assert!(
        result["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["direction"]["attention"] == "review_due")
    );
}
