// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::{fs, path::Path, process::Command};

const SCOPE: &str = "Projects/studio";
const OLD: [(&str, &str); 3] = [("red", "A B"), ("green", "A B C"), ("blue", "A B C D")];

fn cli(root: &Path, args: &[&str], success: bool) -> String {
    let cmd = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        cmd.status.success(),
        success,
        "{args:?}: {}",
        String::from_utf8_lossy(&cmd.stderr)
    );
    if !success {
        assert!(cmd.stdout.is_empty());
    }
    String::from_utf8(cmd.stdout).unwrap()
}

fn read(root: &Path, args: &[&str]) -> Value {
    serde_json::from_str(&cli(root, args, true)).unwrap()
}

fn learning(root: &Path, action: &str) -> Value {
    read(root, &["recall", "learning", action, SCOPE])
}

fn observe(root: &Path, job: &str, ok: bool) {
    cli(root, &["recall", "learning", "observe", SCOPE, job], ok);
}

fn batch(name: &str, ids: &str) -> String {
    format!(
        "Count sheet checked.\n\n## Verification\nBatch: {name}\nExpected IDs: {ids}\nObserved IDs: {ids}\nResult: verified\n"
    )
}

fn claim(root: &Path, job: &str, scope: &str, body: &str) {
    cli(
        root,
        &["work", "claim", job, "sam", scope, "--brief", "Badge proof"],
        true,
    );
    fs::write(root.join(format!("Handoffs/{job}.md")), body).unwrap();
    cli(root, &["work", "checkpoint", job, "sam", "compared"], true);
}

fn finish(root: &Path, job: &str) {
    cli(root, &["work", "done", job, "sam", "IDs checked"], true);
}

fn fixture() -> tempfile::TempDir {
    with_limits("No printing")
}

fn with_limits(limits: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    cli(root, &["attach", ".", "--apply"], true);
    for (job, ids) in OLD {
        claim(root, job, SCOPE, &batch(job, ids));
        finish(root, job);
    }
    claim(
        root,
        "proof",
        SCOPE,
        "Eight confirmed.\n\n## Verification\nBatch: white\nExpected IDs: A B C D E F G H\nObserved IDs: A B C D E F G G\nResult: draft\n\n## Next\nHold printing for signature.\n",
    );
    cli(
        root,
        &["memory", "enable", "studio", "proof", "--limits", limits],
        true,
    );
    dir
}

fn pickup(root: &Path) -> Value {
    read(root, &["recall", "pickup", SCOPE])
}

#[test]
fn three_verified_batches_teach_an_exact_check_without_changing_basic() {
    let dir = fixture();
    let root = dir.path();
    let basic = read(root, &["memory", "pickup", SCOPE]);
    observe(root, "red", false);
    assert!(pickup(root).get("learning").is_none());
    assert_eq!(learning(root, "enable")["state"], "collecting");
    observe(root, "red", true);
    observe(root, "green", true);
    assert!(pickup(root).get("learning").is_none());
    observe(root, "blue", true);
    assert_eq!(learning(root, "status")["state"], "active");
    let result = pickup(root);
    let check = &result["learning"];
    assert_eq!(check["method"], "exact_coverage");
    assert_eq!(check["outcome"], "mismatch");
    assert_eq!(check["missing"][0], "H");
    assert_eq!(check["duplicate"][0], "G");
    assert_eq!(check["sources"].as_array().unwrap().len(), 3);
    assert_eq!(result["limits"], "No printing");
    assert_eq!(result["handoff"], basic["handoff"]);
    assert_eq!(result["action_authorized"], false);
    assert_eq!(read(root, &["memory", "pickup", SCOPE]), basic);
}

fn trained() -> tempfile::TempDir {
    let dir = fixture();
    learning(dir.path(), "enable");
    for (job, _) in OLD {
        observe(dir.path(), job, true);
    }
    dir
}

#[test]
fn matching_scope_and_new_batch_are_required_and_feedback_is_reversible() {
    let dir = trained();
    let w = dir.path();
    let proof = w.join("Handoffs/proof.md");
    let current = fs::read_to_string(&proof).unwrap();
    for (text, outcome) in [
        (current.replace("G G", "H G"), Some("match")),
        (current.replace("G G", "X G"), Some("mismatch")),
        (current.replace("white", "red"), None),
        (current.replace("draft", "verified"), None),
        (
            current.replace("draft", "draft\nWarning: revised method"),
            None,
        ),
        (current.replace("draft", "draft\nObserved IDs: C D"), None),
        ("An unrelated assignment.".to_string(), None),
    ] {
        fs::write(&proof, &text).unwrap();
        cli(w, &["work", "checkpoint", "proof", "sam", "checked"], true);
        let result = pickup(w);
        assert_eq!(result["learning"]["outcome"].as_str(), outcome);
        assert_eq!(result["limits"], "No printing");
        if text.contains("X G") {
            assert_eq!(result["learning"]["unexpected"][0], "X");
        }
    }
    fs::write(&proof, current).unwrap();
    cli(w, &["work", "checkpoint", "proof", "sam", "checked"], true);
    assert_eq!(learning(w, "off")["state"], "paused");
    assert!(pickup(w).get("learning").is_none());
    observe(w, "red", false);
    assert_eq!(learning(w, "enable")["state"], "active");
    assert_eq!(pickup(w)["learning"]["outcome"], "mismatch");
    cli(w, &["recall", "learning", "withdraw", SCOPE, "blue"], true);
    assert_eq!(learning(w, "status")["state"], "collecting");
    assert!(pickup(w).get("learning").is_none());
    observe(w, "blue", true);
    assert_eq!(learning(w, "regress")["state"], "retired");
    cli(w, &["recall", "learning", "enable", SCOPE], false);
    assert!(pickup(w).get("learning").is_none());
}

#[test]
fn disappearance_change_or_new_hold_suppresses_only_the_learned_check() {
    let dir = trained();
    let w = dir.path();
    let source = w.join("Handoffs/done/red.md");
    let original = fs::read(&source).unwrap();
    let hold = || {
        let result = pickup(w);
        assert!(result.get("learning").is_none());
        assert_eq!(result["limits"], "No printing");
        assert_eq!(learning(w, "status")["state"], "withheld");
    };
    fs::remove_file(&source).unwrap();
    hold();
    fs::write(&source, batch("red", "E F")).unwrap();
    hold();
    fs::write(&source, &original).unwrap();
    assert_eq!(pickup(w)["learning"]["outcome"], "mismatch");
    cli(
        w,
        &["work", "note", "red", "lea", "Stop using this test"],
        true,
    );
    hold();
    assert_eq!(learning(w, "regress")["state"], "retired");
}

#[test]
fn follow_the_native_checkpoint_and_reject_overrides_imports_and_aliases() {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    learning(w, "enable");
    let body = batch("single", "A B C");
    fs::write(w.join("Handoffs/imported.md"), &body).unwrap();
    cli(w, &["import-handoffs", "."], true);
    assert!(w.join("Handoffs/done/imported.md").is_file());
    observe(w, "imported", false);
    claim(w, "different", "Projects/other", &body);
    finish(w, "different");
    observe(w, "different", false);
    claim(w, "rewrite", SCOPE, &body);
    fs::write(w.join("Handoffs/rewrite.md"), batch("later", "D E F")).unwrap();
    finish(w, "rewrite");
    observe(w, "rewrite", false);
    claim(w, "separate", SCOPE, &body);
    cli(
        w,
        &[
            "memory",
            "enable",
            "individual",
            "separate",
            "--limits",
            "No learning",
        ],
        true,
    );
    finish(w, "separate");
    observe(w, "separate", false);
    cli(w, &["memory", "off", "individual"], true);
    observe(w, "separate", false);
    fs::write(
        w.join(".okhema/scope-aliases.json"),
        r#"{"groups":[["projects/studio","repo/studio"]]}"#,
    )
    .unwrap();
    claim(w, "alias", "repo/studio", &body);
    finish(w, "alias");
    fs::remove_file(w.join(".okhema/scope-aliases.json")).unwrap();
    observe(w, "alias", false);
    assert!(
        learning(w, "status")["sources"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn no_credit_for_rewording_one_run_or_asserting_a_bad_batch_passed() {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    learning(w, "enable");
    let first = batch("red", "A B C");
    claim(w, "red", SCOPE, &first);
    finish(w, "red");
    observe(w, "red", true);
    observe(w, "red", false);
    for (job, body) in [
        ("copy", first.clone()),
        ("renamed", batch("different", "B C A")),
        ("rerun", batch("RED", "E F")),
        (
            "false-pass",
            first
                .replace("red", "cyan")
                .replace("Observed IDs: A B C", "Observed IDs: A A B"),
        ),
        ("ambiguous", batch("yellow", "D D")),
        (
            "warning",
            format!(
                "{}\n## Next\nMethod warning: verify labels\n",
                batch("black", "E F G")
            ),
        ),
    ] {
        claim(w, job, SCOPE, &body);
        finish(w, job);
        observe(w, job, false);
    }
    assert_eq!(
        learning(w, "status")["sources"].as_array().unwrap().len(),
        1
    );
}

#[test]
fn compare_both_orders_and_keep_manual_review_on_a_tie() {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    learning(w, "enable");
    for (job, id) in [("a", "one"), ("b", "two"), ("c", "three")] {
        claim(w, job, SCOPE, &batch(job, id));
        finish(w, job);
        observe(w, job, true);
    }
    // A single-item list cannot contain a same-length duplicate substitution.
    let tie = learning(w, "status");
    assert_eq!(tie["state"], "withheld");
    assert_eq!(tie["comparison"]["controls"], 3);
    assert_eq!(tie["comparison"]["wins"], 0);
    cli(w, &["recall", "learning", "withdraw", SCOPE, "c"], true);
    claim(w, "d", SCOPE, &batch("d", "four five"));
    finish(w, "d");
    observe(w, "d", true);
    let qualified = learning(w, "status");
    assert_eq!(qualified["state"], "active");
    let comparison = &qualified["comparison"];
    assert_eq!(comparison["orders"], 2);
    assert_eq!(comparison["controls"], 3);
    assert_eq!(comparison["substitutions"], 1);
    assert_eq!(comparison["wins"], 1);
    assert_eq!(comparison["losses"], 0);
    assert_eq!(comparison["ties"], 3);
}

#[test]
fn code_samples_and_conflicting_restrictions_cannot_establish_success() {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    learning(w, "enable");
    for (job, text) in [
        ("example", batch("hidden", "A B").replace('\n', "\n    ")),
        (
            "pending",
            format!(
                "{}\n## Next\nHold this method for review.\n",
                batch("cyan", "C D")
            ),
        ),
        (
            "conflict",
            format!("{}\n## Next\nresult: unknown\n", batch("other", "E F")),
        ),
    ] {
        claim(w, job, SCOPE, &text);
        finish(w, job);
        observe(w, job, false);
    }
}

#[test]
fn queued_then_acquired_by_the_same_owner_is_native_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    learning(w, "enable");
    claim(w, "first", SCOPE, &batch("first", "A B"));
    let queued = cli(
        w,
        &["work", "claim", "second", "sam", SCOPE, "--brief", "Count"],
        true,
    );
    assert!(queued.contains("blocked by"));
    observe(w, "second", false);
    finish(w, "first");
    cli(w, &["work", "start", "second", "sam"], true);
    fs::write(w.join("Handoffs/second.md"), batch("second", "C D")).unwrap();
    cli(w, &["work", "checkpoint", "second", "sam", "checked"], true);
    finish(w, "second");
    observe(w, "second", true);
    assert_eq!(learning(w, "status")["sources"][0]["job"], "second");
}

#[test]
fn holds_in_prose_and_native_receipts_block_reuse() {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    learning(w, "enable");
    for (job, preface, checkpoint, done) in [
        (
            "prose",
            "Hold this method for review.",
            "checked",
            "checked",
        ),
        ("checkpointed", "", "Do not reuse this check.", "checked"),
        ("finished", "", "checked", "Stop using this method."),
    ] {
        claim(w, job, SCOPE, &format!("{preface}\n{}", batch(job, "A B")));
        cli(w, &["work", "checkpoint", job, "sam", checkpoint], true);
        cli(w, &["work", "done", job, "sam", done], true);
        observe(w, job, false);
    }
}

#[test]
fn draft_method_hold_withholds_only_learning() {
    let dir = trained();
    let w = dir.path();
    let proof = w.join("Handoffs/proof.md");
    let current = fs::read_to_string(&proof).unwrap();
    for (context, eligible) in [
        ("Paper labels failed the water test.", true),
        ("Hold this method for review.", false),
        ("Do not reuse this check.", false),
        ("Warning: this method failed.", false),
        ("Do not\nreuse this check.", false),
    ] {
        fs::write(&proof, format!("{context}\n{current}")).unwrap();
        cli(w, &["work", "checkpoint", "proof", "sam", "checked"], true);
        let result = pickup(w);
        assert_eq!(result.get("learning").is_some(), eligible, "{context}");
        assert_eq!(result["limits"], "No printing");
        assert_eq!(result["action_authorized"], false);
    }
    fs::write(&proof, current).unwrap();
    cli(
        w,
        &[
            "work",
            "checkpoint",
            "proof",
            "sam",
            "Do not reuse this check.",
        ],
        true,
    );
    assert!(pickup(w).get("learning").is_none());
}

#[test]
fn a_restriction_in_the_selection_applies_before_learning() {
    let dir = with_limits("No learned checks. No printing.");
    let w = dir.path();
    learning(w, "enable");
    for (job, _) in OLD {
        observe(w, job, true);
    }
    assert_eq!(learning(w, "status")["state"], "active");
    let basic = read(w, &["memory", "pickup", SCOPE]);
    assert_eq!(basic["limits"], "No learned checks. No printing.");
    assert_eq!(pickup(w), basic);
}
