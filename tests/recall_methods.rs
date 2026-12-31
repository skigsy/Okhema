// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::{fs, path::Path, process::Command};

const SCOPE: &str = "Projects/shop";
const LIMITS: &str = "Hold dispatch until the owner signs.";

fn cli(w: &Path, args: &[&str], success: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(w)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        out.status.success(),
        success,
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    if !success {
        assert!(out.stdout.is_empty());
    }
    String::from_utf8(out.stdout).unwrap()
}

fn json(w: &Path, args: &[&str]) -> Value {
    serde_json::from_str(&cli(w, args, true)).unwrap()
}

fn policy(w: &Path, action: &str, name: &str) -> Value {
    json(
        w,
        &["recall", "learning", action, SCOPE, "--procedure", name],
    )
}

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    cli(w, &["recall", "learning", "enable", SCOPE], true);
    dir
}

fn record(name: &str, case: &str, inputs: &str, steps: &str, result: &str) -> String {
    format!(
        "Compared source material for {case}.\n\n## Verification\nProcedure: {name}\nCase: {case}\nInputs: {inputs}\nCompleted: {steps}\nResult: {result}\n"
    )
}

fn checkpoint(w: &Path, id: &str, text: &str) {
    fs::write(w.join(format!("Handoffs/{id}.md")), text).unwrap();
    cli(
        w,
        &["work", "checkpoint", id, "sam", "Checked the material"],
        true,
    );
}

fn job(w: &Path, id: &str, text: &str, done: bool) {
    cli(
        w,
        &["work", "claim", id, "sam", SCOPE, "--brief", "Proof"],
        true,
    );
    checkpoint(w, id, text);
    if done {
        cli(w, &["work", "done", id, "sam", "Compared originals"], true);
    } else {
        cli(
            w,
            &["memory", "enable", "current", id, "--limits", LIMITS],
            true,
        );
    }
}

fn observe(w: &Path, name: &str, job: &str, success: bool) {
    cli(
        w,
        &[
            "recall",
            "learning",
            "observe",
            SCOPE,
            job,
            "--procedure",
            name,
        ],
        success,
    );
}

fn pickup(w: &Path) -> Value {
    let value = json(w, &["recall", "pickup", SCOPE]);
    assert_eq!(value["limits"], LIMITS);
    assert_eq!(value["action_authorized"], false);
    value
}

#[test]
fn learned_order_requires_independent_confirmation_and_a_matching_stage() {
    let root = workspace();
    let w = root.path();
    let name = "press-proof";
    for (case, inputs) in [
        ("spring", "spring.pdf stock-a"),
        ("summer", "summer.pdf stock-b"),
        ("autumn", "autumn.pdf stock-a"),
    ] {
        job(
            w,
            case,
            &record(name, case, inputs, "inspect proof sign", "verified"),
            true,
        );
    }
    let draft = record(name, "winter", "winter.pdf stock-c", "inspect", "draft");
    job(w, "current", &draft, false);
    let basic = json(w, &["memory", "pickup", SCOPE]);
    observe(w, name, "spring", false);
    assert_eq!(policy(w, "enable", name)["state"], "collecting");
    observe(w, name, "spring", true);
    observe(w, name, "summer", true);
    assert_eq!(policy(w, "status", name)["state"], "collecting");
    assert_eq!(pickup(w), basic);
    observe(w, name, "autumn", true);
    let status = policy(w, "status", name);
    assert_eq!(status["state"], "active");
    assert_eq!(status["comparison"]["orders"], 2);
    assert_eq!(status["comparison"]["controls"], 1);
    assert_eq!(status["comparison"]["wins"], 2);
    let result = pickup(w);
    let hint = &result["learning"];
    assert_eq!(hint["method"], "ordered_steps");
    assert_eq!(hint["procedure"], name);
    assert_eq!(hint["next"], "proof");
    assert_eq!(hint["prerequisites"], serde_json::json!(["inspect"]));
    assert_eq!(hint["action_authorized"], false);
    assert_eq!(hint["sources"].as_array().unwrap().len(), 3);
    assert_eq!(json(w, &["memory", "pickup", SCOPE]), basic);
    for (steps, next) in [
        ("inspect proof", Some("sign")),
        ("proof", None),
        ("inspect sign", None),
        ("inspect inspect", None),
        ("inspect proof sign", None),
    ] {
        checkpoint(
            w,
            "current",
            &record(name, "winter", "winter.pdf stock-c", steps, "draft"),
        );
        assert_eq!(pickup(w)["learning"]["next"].as_str(), next);
    }
}

fn histories(w: &Path, name: &str, steps: &str) {
    policy(w, "enable", name);
    for case in ["cove", "hills", "lake"] {
        let key = format!("{name}-{case}");
        job(w, &key, &record(name, case, &key, steps, "verified"), true);
        observe(w, name, &key, true);
    }
    assert_eq!(policy(w, "status", name)["state"], "active");
}

#[test]
fn explicit_restrictions_and_stale_context_withhold_only_the_procedure() {
    let root = workspace();
    let w = root.path();
    let name = "panorama";
    histories(w, name, "align blend crop inspect");
    let draft = record(name, "tower", "tower.dng", "align blend", "draft");
    job(w, "current", &draft, false);
    assert_eq!(pickup(w)["learning"]["next"], "crop");
    for text in [
        draft.replace("tower.dng", "PANORAMA-LAKE"),
        draft.replace("Case: tower", "Case: HILLS"),
        draft.replace("Procedure: panorama", "Procedure: photograph"),
        draft.replace("Result: draft", "Result: verified"),
        format!("No learning.\n{draft}"),
        format!("{draft}\n## Next\nNo learned checks.\nHold dispatch."),
        format!("No procedure suggestions.\n{draft}"),
        format!("No step suggestions.\n{draft}"),
    ] {
        checkpoint(w, "current", &text);
        assert!(pickup(w).get("learning").is_none(), "{text}");
    }
}

#[test]
fn a_limit_on_the_selected_job_prevents_procedure_advice() {
    for limits in [
        "No learned checks. Hold dispatch.",
        "Basic only.",
        "Only literal recall.",
    ] {
        let root = workspace();
        let w = root.path();
        let name = "repair";
        histories(w, name, "inspect mend seal");
        cli(
            w,
            &["work", "claim", "open", "sam", SCOPE, "--brief", "Review"],
            true,
        );
        checkpoint(
            w,
            "open",
            &record(name, "bench", "bench-a", "inspect", "draft"),
        );

        cli(
            w,
            &["memory", "enable", "current", "open", "--limits", limits],
            true,
        );
        let basic = json(w, &["memory", "pickup", SCOPE]);
        assert_eq!(basic["limits"], limits);
        assert_eq!(json(w, &["recall", "pickup", SCOPE]), basic);
    }
}

fn withdraw(w: &Path, name: &str, job: &str) -> Value {
    json(
        w,
        &[
            "recall",
            "learning",
            "withdraw",
            SCOPE,
            job,
            "--procedure",
            name,
        ],
    )
}

#[test]
fn contrary_evidence_withholds_the_method_and_withdrawal_recomputes_support() {
    let root = workspace();
    let w = root.path();
    let name = "book";
    histories(w, name, "fold stitch trim");
    job(
        w,
        "different",
        &record(name, "atlas", "chart", "fold trim stitch", "verified"),
        true,
    );
    job(
        w,
        "current",
        &record(name, "poetry", "poems", "fold", "draft"),
        false,
    );
    assert_eq!(pickup(w)["learning"]["next"], "stitch");
    observe(w, name, "different", true);
    let status = policy(w, "status", name);
    assert_eq!(status["state"], "withheld");
    assert!(status["comparison"]["losses"].as_u64().unwrap() > 0);
    assert!(pickup(w).get("learning").is_none());
    assert_eq!(withdraw(w, name, "different")["state"], "active");
    assert_eq!(pickup(w)["learning"]["next"], "stitch");
    let path = w.join("Handoffs/done/book-cove.md");
    let text = fs::read(&path).unwrap();
    fs::write(&path, "Changed edition").unwrap();
    assert!(pickup(w).get("learning").is_none());
    assert_eq!(withdraw(w, name, "book-cove")["state"], "collecting");
    fs::write(&path, text).unwrap();
    assert!(pickup(w).get("learning").is_none());
    observe(w, name, "book-cove", true);
    assert_eq!(pickup(w)["learning"]["next"], "stitch");
}

#[test]
fn scope_pause_dominates_and_retirement_never_crosses_to_another_method() {
    let root = workspace();
    let w = root.path();
    let first = "book";
    let second = "catalog";
    histories(w, first, "fold stitch trim");
    histories(w, second, "scan index collate");
    job(
        w,
        "current",
        &record(first, "other", "paper", "fold", "draft"),
        false,
    );
    assert_eq!(pickup(w)["learning"]["next"], "stitch");
    assert_eq!(policy(w, "off", first)["state"], "paused");
    assert!(pickup(w).get("learning").is_none());
    cli(w, &["recall", "learning", "off", SCOPE], true);
    assert_eq!(policy(w, "status", second)["state"], "paused");
    cli(
        w,
        &["recall", "learning", "enable", SCOPE, "--procedure", first],
        false,
    );
    cli(w, &["recall", "learning", "enable", SCOPE], true);
    assert!(pickup(w).get("learning").is_none());
    assert_eq!(policy(w, "enable", first)["state"], "active");
    assert_eq!(policy(w, "regress", first)["state"], "retired");
    cli(
        w,
        &["recall", "learning", "enable", SCOPE, "--procedure", first],
        false,
    );
    assert!(pickup(w).get("learning").is_none());
    checkpoint(
        w,
        "current",
        &record(second, "other", "scans", "scan", "draft"),
    );
    assert_eq!(pickup(w)["learning"]["next"], "index");
    cli(w, &["recall", "learning", "regress", SCOPE], true);
    assert!(pickup(w).get("learning").is_none());
    cli(
        w,
        &["recall", "learning", "enable", SCOPE, "--procedure", second],
        false,
    );
    cli(
        w,
        &["recall", "learning", "enable", SCOPE, "--procedure", "new"],
        false,
    );
}

#[test]
fn no_master_no_reused_examples_and_no_disagreement_in_the_proposal() {
    let root = tempfile::tempdir().unwrap();
    let w = root.path();
    let name = "invoice";
    cli(w, &["attach", ".", "--apply"], true);
    cli(
        w,
        &["recall", "learning", "enable", SCOPE, "--procedure", name],
        false,
    );
    assert!(!w.join(".okhema/recall").exists());
    cli(w, &["recall", "learning", "enable", SCOPE], true);
    policy(w, "enable", name);
    for (case, inputs, steps, accepted) in [
        ("east", "Q1 Q2", "match total round", true),
        ("renamed", "q2 q1", "match total round", false),
        ("one", "Q3", "total", false),
        ("duplicate", "Q4", "match total total", false),
        ("mixed", "Q5", "match total;round", false),
        ("west", "Q6", "match round total", true),
        ("south", "Q7", "match total round", true),
    ] {
        job(
            w,
            case,
            &record(name, case, inputs, steps, "verified"),
            true,
        );
        observe(w, name, case, accepted);
    }
    let status = policy(w, "status", name);
    assert_eq!(status["sources"].as_array().unwrap().len(), 3);
    assert_eq!(status["state"], "withheld");
    job(
        w,
        "current",
        &record(name, "north", "Q8", "match", "draft"),
        false,
    );
    assert!(pickup(w).get("learning").is_none());
}
