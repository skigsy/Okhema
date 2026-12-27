// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

const LIMITS: &str = "Studio proofs only";
const ENABLE: &[&str] = &["memory", "enable", "studio", "paint", "--limits", LIMITS];
const READ: &[&str] = &["memory", "read", "studio"];
const SOURCE: &str = "Handoffs/paint.md";
const PROOF: &str = "The cobalt proof passed.\n## Next\nHold printing until the artist signs.\n";

fn cli(w: &Path, args: &[&str], success: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(w)
        .args(args)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.success(), success, "{args:?}: {err}");
    if !success {
        assert!(out.stdout.is_empty() && !err.contains("cobalt"), "{args:?}");
    }
    String::from_utf8(out.stdout).unwrap()
}

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    claim(w, "paint");
    dir
}

fn claim(w: &Path, job: &str) {
    cli(
        w,
        &["work", "claim", job, "sam", job, "--brief", "Proof"],
        true,
    );
}

fn checkpoint(w: &Path, job: &str, body: &str) {
    fs::write(w.join(format!("Handoffs/{job}.md")), body).unwrap();
    cli(w, &["work", "checkpoint", job, "sam", "checked"], true);
}

fn memory(w: &Path, command: &str) -> Value {
    serde_json::from_str(&cli(w, &["memory", command, "studio"], true)).unwrap()
}

#[test]
fn memory_requires_a_valid_opt_in_and_stores_only_a_reference() {
    let dir = workspace();
    let w = dir.path();
    checkpoint(w, "paint", PROOF);
    cli(w, READ, false);
    let folder = w.join(".okhema/memory");
    assert!(!folder.exists());
    for name in ["Studio", "..", "a/b", r"a\b", "nul"] {
        cli(
            w,
            &["memory", "enable", name, "paint", "--limits", LIMITS],
            false,
        );
    }
    cli(
        w,
        &["memory", "enable", "studio", "absent", "--limits", LIMITS],
        false,
    );
    cli(w, ENABLE, true);
    let read = memory(w, "read");
    assert_eq!(read["name"], "studio");
    assert_eq!(read["job"], "paint");
    assert_eq!(read["limits"], LIMITS);
    assert_eq!(read["enabled"], true);
    assert_eq!(read["action_authorized"], false);
    assert_eq!(read["source"], SOURCE);
    assert_eq!(read["sha256"], format!("{:x}", Sha256::digest(PROOF)));
    assert!(read["date"].is_string());
    assert_eq!(read["handoff"], PROOF);
    let status = memory(w, "status");
    assert!(!read["receipt"].as_str().unwrap().is_empty());
    assert_eq!(status["receipt"], read["receipt"]);
    assert!(!status.to_string().contains("cobalt"));
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    let record = fs::read_to_string(folder.join("studio.json")).unwrap();
    assert!(!record.contains("cobalt"));
}

#[test]
fn checkpointing_the_untouched_template_does_not_supply_evidence() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    cli(w, &["work", "checkpoint", "paint", "sam", "renewed"], true);
    cli(w, READ, false);
    cli(w, &["memory", "pickup", "paint"], false);
    checkpoint(w, "paint", PROOF);
    assert_eq!(memory(w, "read")["handoff"], PROOF);
}

#[test]
fn only_the_latest_explicit_checkpoint_of_an_active_job_is_readable() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    cli(w, READ, false);
    checkpoint(w, "paint", "Print the cobalt proof.");
    assert_eq!(memory(w, "read")["handoff"], "Print the cobalt proof.");
    fs::write(w.join(SOURCE), PROOF).unwrap();
    cli(w, READ, false);
    cli(w, &["work", "snapshot", "paint", "sam"], true);
    cli(w, READ, false);
    checkpoint(w, "paint", PROOF);
    assert_eq!(memory(w, "read")["handoff"], PROOF);
    fs::remove_file(w.join(SOURCE)).unwrap();
    cli(w, READ, false);
    fs::write(w.join(SOURCE), "Print the cobalt proof.").unwrap();
    cli(w, READ, false);
    fs::write(w.join(SOURCE), PROOF).unwrap();
    cli(w, &["work", "done", "paint", "sam", "proof checked"], true);
    fs::write(w.join(SOURCE), PROOF).unwrap();
    cli(w, READ, false);
}

#[test]
fn a_checkpoint_pause_or_reselection_invalidates_old_writers() {
    let dir = workspace();
    let w = dir.path();
    claim(w, "frame");
    checkpoint(w, "frame", "Measure the frame.");
    checkpoint(w, "paint", "Draft.");
    cli(w, ENABLE, true);
    let select = |job: &str, read: &Value, success| {
        let receipt = read["receipt"].as_str().unwrap();
        cli(
            w,
            &["memory", "select", "studio", job, "--previous", receipt],
            success,
        );
    };
    let first = memory(w, "read");
    checkpoint(w, "paint", PROOF);
    select("frame", &first, false);
    let corrected = memory(w, "read");
    assert_eq!(corrected["handoff"], PROOF);
    checkpoint(w, "paint", PROOF);
    select("frame", &corrected, false);
    let current = memory(w, "read");
    cli(w, &["memory", "off", "studio"], true);
    cli(w, READ, false);
    let paused = memory(w, "status");
    assert_eq!(paused["enabled"], false);
    assert!(!paused.to_string().contains("paint"));
    cli(
        w,
        &["memory", "resume", "studio", "--limits", "Print"],
        false,
    );
    cli(w, READ, false);
    cli(w, &["memory", "resume", "studio", "--limits", LIMITS], true);
    select("frame", &current, false);
    let resumed = memory(w, "read");
    assert_eq!(resumed["handoff"], PROOF);
    select("frame", &resumed, true);
    select("paint", &resumed, false);
    assert_eq!(memory(w, "read")["handoff"], "Measure the frame.");
}

#[test]
fn long_handoffs_require_full_review_without_a_truncated_excerpt() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    let exact = format!("cobalt{}🎨", "x".repeat(1792));
    checkpoint(w, "paint", &exact);
    assert_eq!(memory(w, "read")["handoff"], exact);
    for body in [exact + "!", format!("cobalt{}", "x".repeat(128 * 1024 - 6))] {
        checkpoint(w, "paint", &body);
        let read = memory(w, "read");
        assert!(!read["review_required"].as_str().unwrap().is_empty());
        assert_eq!(read["source"], SOURCE);
        assert_eq!(read["sha256"], format!("{:x}", Sha256::digest(&body)));
        assert!(read["handoff"].is_null() && !read.to_string().contains("cobalt"));
    }
    checkpoint(w, "paint", &format!("cobalt{}", "x".repeat(128 * 1024 - 5)));
    cli(w, READ, false);
}

#[test]
fn a_copied_reference_cannot_enable_another_workspace() {
    let original = workspace();
    let other = workspace();
    for dir in [&original, &other] {
        checkpoint(dir.path(), "paint", PROOF);
    }
    cli(original.path(), ENABLE, true);
    let folder = ".okhema/memory";
    fs::create_dir(other.path().join(folder)).unwrap();
    let reference = ".okhema/memory/studio.json";
    fs::copy(
        original.path().join(reference),
        other.path().join(reference),
    )
    .unwrap();
    cli(other.path(), READ, false);
}

#[test]
fn restoring_old_bytes_after_a_different_snapshot_needs_a_checkpoint() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(w, "paint", PROOF);
    for body in ["Review cancelled. Hold all work.", PROOF] {
        fs::write(w.join(SOURCE), body).unwrap();
        cli(w, &["work", "snapshot", "paint", "sam"], true);
    }
    cli(w, READ, false);
    cli(w, &["memory", "pickup", "paint"], false);
    checkpoint(w, "paint", PROOF);
    assert_eq!(memory(w, "read")["handoff"], PROOF);
}

#[test]
fn unresolved_actions_withhold_the_original_next_step() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(w, "paint", PROOF);
    // A successful process with no valid receipt leaves an unresolved action.
    cli(
        w,
        &[
            "work",
            "run",
            "paint",
            "sam",
            "--once",
            "proof",
            "--",
            env!("CARGO_BIN_EXE_okhema"),
            "--version",
        ],
        false,
    );
    cli(w, READ, false);
}

#[test]
fn linked_evidence_is_withheld() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(w, "paint", PROOF);
    fs::hard_link(w.join(SOURCE), w.join("alias.md")).unwrap();
    cli(w, READ, false);
}

#[test]
fn an_applied_next_step_is_not_reissued() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(w, "paint", "Draft ready.\n## Next\nRender the proof.");
    let python = if cfg!(windows) { "python" } else { "python3" };
    let receipt = r#"print('{"key":"draft","state":"applied","receipt":"file-15"}')"#;
    cli(
        w,
        &[
            "work", "run", "paint", "sam", "--once", "draft", "--", python, "-I", "-c", receipt,
        ],
        true,
    );
    cli(w, READ, false);
    cli(w, &["memory", "pickup", "paint"], false);
    checkpoint(w, "paint", PROOF);
    assert_eq!(memory(w, "read")["handoff"], PROOF);
}

#[test]
fn pickup_matches_only_the_exact_normalized_claim() {
    let dir = workspace();
    let w = dir.path();
    checkpoint(w, "paint", PROOF);
    cli(w, ENABLE, true);
    cli(
        w,
        &[
            "work",
            "claim",
            "frame",
            "sam",
            "Projects/Studio",
            "--brief",
            "Frame",
        ],
        true,
    );
    checkpoint(w, "frame", "Measure the frame.");
    let pickup = &["memory", "pickup", r"PROJECTS\studio"];
    cli(w, pickup, false);
    cli(
        w,
        &["memory", "enable", "mount", "frame", "--limits", LIMITS],
        true,
    );
    assert_eq!(
        cli(w, pickup, true),
        cli(w, &["memory", "read", "mount"], true)
    );
    for scope in [
        "projects",
        "projects/studio/art",
        "projects/studio2",
        "studio",
        "frame",
    ] {
        cli(w, &["memory", "pickup", scope], false);
    }
}

#[test]
fn pickup_follows_the_latest_checkpoint_and_its_receipt() {
    let dir = workspace();
    let w = dir.path();
    let pickup = &["memory", "pickup", "paint"];
    cli(w, ENABLE, true);
    cli(w, pickup, false);
    checkpoint(w, "paint", "Draft cobalt proof.");
    let first: Value = serde_json::from_str(&cli(w, pickup, true)).unwrap();
    assert_eq!(first, memory(w, "read"));
    fs::write(w.join(SOURCE), PROOF).unwrap();
    cli(w, pickup, false);
    checkpoint(w, "paint", PROOF);
    let current: Value = serde_json::from_str(&cli(w, pickup, true)).unwrap();
    assert_eq!(current, memory(w, "read"));
    assert_eq!(current["handoff"], PROOF);
    assert_ne!(current["receipt"], first["receipt"]);
}

#[test]
fn a_new_note_withholds_both_reads_until_the_owner_checks_it() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(w, "paint", PROOF);
    let pickup = &["memory", "pickup", "paint"];
    let first = memory(w, "read");
    claim(w, "frame");
    cli(w, &["work", "note", "frame", "lea", "Different job"], true);
    assert_eq!(first, memory(w, "read"));
    let hold = &["work", "note", "paint", "lea", "Stop preparing badges"];
    cli(w, hold, true);
    cli(w, READ, false);
    cli(w, pickup, false);
    let pending = memory(w, "status");
    assert_eq!(pending["limits"], LIMITS);
    assert_ne!(pending["receipt"], first["receipt"]);
    cli(w, hold, true);
    assert_eq!(memory(w, "status"), pending);
    let revised = "Update from the studio.\n## Next\nWait for a new count.";
    checkpoint(w, "paint", revised);
    assert_eq!(memory(w, "read")["handoff"], revised);
    cli(w, hold, true);
    cli(w, pickup, false);
}

#[test]
fn repeating_an_instruction_after_a_reversal_is_a_new_note() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(w, "paint", PROOF);
    let note = |text: &str| {
        cli(w, &["work", "note", "paint", "lea", text], true);
        memory(w, "status")["receipt"].clone()
    };
    let hold = "Stop the water test";
    let original = note(hold);
    assert_eq!(note(hold), original);
    let resume = note("Resume the water test");
    assert_ne!(original, resume);
    let renewed = note(hold);
    assert_ne!(resume, renewed);
    assert_eq!(note(hold), renewed);
    let history = cli(w, &["work", "show", "paint"], true);
    assert_eq!(history.matches(hold).count(), 2);
    cli(w, READ, false);
}

#[test]
fn connected_pickup_keeps_each_restriction_and_merges_only_exact_copies() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(w, "paint", PROOF);
    for (job, body, limit) in [
        ("a", PROOF, "No delivery"),
        ("b", "Use ivory", "First proof only"),
        ("c", "Use ivory", "Do not print"),
        ("d", "Use ivory.", "Standard edition only"),
        ("e", "Other project", "Unrelated"),
    ] {
        claim(w, job);
        cli(w, &["memory", "enable", job, job, "--limits", limit], true);
        checkpoint(w, job, body);
    }
    let mut request = vec!["memory", "pickup", "paint"];
    let single = memory(w, "read");
    assert!(!single.to_string().contains("ivory"));
    for id in ["a", "b", "c", "d"] {
        request.extend(["--with", id]);
    }
    let bundle = cli(w, &request, true);
    assert!(!bundle.contains("Unrelated"));
    assert_eq!(bundle.matches("cobalt").count(), 1);
    let mut result: Value = serde_json::from_str(&bundle).unwrap();
    let peers = result.as_object_mut().unwrap().remove("related").unwrap();
    assert_eq!(result, single);
    assert_eq!(peers.as_array().unwrap().len(), 4);
    assert_eq!(peers[0]["same_as"], SOURCE);
    assert_eq!(peers[0]["limits"], "No delivery");
    assert_eq!(peers[1]["handoff"], "Use ivory");
    assert_eq!(peers[2]["same_as"], "Handoffs/b.md");
    assert_eq!(peers[2]["limits"], "Do not print");
    assert_eq!(peers[3]["handoff"], "Use ivory.");
    for (peer, id) in peers.as_array().unwrap().iter().zip(["a", "b", "c", "d"]) {
        let read = cli(w, &["memory", "read", id], true);
        let mut one: Value = serde_json::from_str(&read).unwrap();
        if peer.get("same_as").is_some() {
            one.as_object_mut().unwrap().remove("handoff");
            one["same_as"] = peer["same_as"].clone();
        }
        assert_eq!(peer, &one);
    }
    request.extend(["--with", "e"]);
    cli(w, &request, false);
}

#[test]
fn connected_pickup_never_returns_a_partial_result_or_skips_a_paused_copy() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(w, "paint", PROOF);
    claim(w, "label");
    let both = &["memory", "pickup", "paint", "--with", "label"];
    cli(w, &["memory", "pickup", "paint", "--with", "PAINT"], false);
    cli(w, both, false);
    cli(
        w,
        &["memory", "enable", "ink", "label", "--limits", LIMITS],
        true,
    );
    checkpoint(w, "label", PROOF);
    cli(w, both, true);
    fs::write(w.join("Handoffs/label.md"), "Unconfirmed change").unwrap();
    cli(w, both, false);
    checkpoint(w, "label", PROOF);
    cli(w, &["work", "note", "label", "lea", "Stop"], true);
    cli(w, both, false);
    checkpoint(w, "label", "Stop for review.");
    cli(w, both, true);
    cli(w, &["memory", "off", "ink"], true);
    cli(w, both, false);
    cli(w, &["memory", "pickup", "paint"], true);
    cli(
        w,
        &["memory", "enable", "second", "label", "--limits", LIMITS],
        true,
    );
    cli(w, both, false);
}

#[test]
fn pickup_refuses_paused_and_ambiguous_selections() {
    let dir = workspace();
    let w = dir.path();
    let pickup = &["memory", "pickup", "paint"];
    checkpoint(w, "paint", PROOF);
    cli(w, ENABLE, true);
    cli(w, &["memory", "off", "studio"], true);
    cli(w, pickup, false);
    cli(
        w,
        &["memory", "enable", "second", "paint", "--limits", LIMITS],
        true,
    );
    cli(w, pickup, false);
    cli(w, &["memory", "resume", "studio", "--limits", LIMITS], true);
    cli(w, pickup, false);
}

#[test]
fn pickup_cannot_skip_a_malformed_reference_to_choose_another() {
    let dir = workspace();
    let w = dir.path();
    checkpoint(w, "paint", PROOF);
    cli(w, ENABLE, true);
    fs::write(w.join(".okhema/memory/other.json"), "{").unwrap();
    cli(w, &["memory", "pickup", "paint"], false);
    assert_eq!(memory(w, "read")["handoff"], PROOF);
}

#[test]
fn pickup_rejects_implicit_aliases_and_changed_policy() {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    let aliases = w.join(".okhema/scope-aliases.json");
    fs::write(
        &aliases,
        r#"{"groups":[["projects/studio","repo/studio"]]}"#,
    )
    .unwrap();
    cli(
        w,
        &[
            "work", "claim", "paint", "sam", "Projects", "--brief", "Studio",
        ],
        true,
    );
    checkpoint(w, "paint", PROOF);
    cli(w, ENABLE, true);
    cli(w, &["memory", "pickup", "repo/studio"], false);
    let pickup = &["memory", "pickup", "Projects"];
    assert_eq!(cli(w, pickup, true), cli(w, READ, true));
    fs::remove_file(aliases).unwrap();
    cli(w, pickup, false);
}

#[test]
fn topic_pairs_a_late_correction_with_the_old_instruction_without_expanding_access() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(
        w,
        "paint",
        "2026-06-04 Harbor mural: hold both frames until inspection.\nPrinting requires a signature.",
    );
    for (job, body) in [
        ("frame", "Harbor mural frame delivery."),
        ("permit", "Harbor mural inspection record."),
        (
            "roundup",
            "2026-06-09 Harbor mural frames assigned. Duplicate holds removed. Printing still on hold.",
        ),
    ] {
        claim(w, job);
        cli(
            w,
            &["memory", "enable", job, job, "--limits", "No printing"],
            true,
        );
        checkpoint(w, job, body);
    }
    let mut args = vec![
        "memory",
        "pickup",
        "paint",
        "--topic",
        "Harbor mural frame inspection",
    ];
    let home = cli(w, &args, true);
    assert!(!home.contains("assigned") && !home.contains("roundup"));
    for scope in ["frame", "permit", "roundup"] {
        args.extend(["--with", scope]);
    }
    let result: Value = serde_json::from_str(&cli(w, &args, true)).unwrap();
    let check = &result["check"];
    assert_eq!(check["reason"], "compare");
    assert_eq!(check["source"], "Handoffs/roundup.md");
    assert_eq!(check["line"], 1);
    assert_eq!(check["sha256"], result["related"][2]["sha256"]);
    assert_eq!(check["compare"]["source"], SOURCE);
    assert_eq!(check["compare"]["line"], 1);
    assert_eq!(check["compare"]["sha256"], result["sha256"]);
    assert_eq!(check["review_required"], true);
    assert_eq!(result["action_authorized"], false);
    assert_eq!(result["related"][2]["limits"], "No printing");
    checkpoint(
        w,
        "roundup",
        "2026-06-11 Harbor mural assignments withdrawn. Keep both on hold.\n2026-06-09 Harbor mural frames assigned. Duplicate holds removed.",
    );
    let latest: Value = serde_json::from_str(&cli(w, &args, true)).unwrap();
    assert_eq!(latest["check"]["source"], "Handoffs/roundup.md");
    assert_eq!(latest["check"]["line"], 1);
    assert_ne!(latest["check"]["sha256"], check["sha256"]);
    cli(w, &["memory", "off", "roundup"], true);
    cli(w, &args, false);
}

#[test]
fn topic_preserves_the_full_response_and_never_quotes_a_long_original() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    claim(w, "copy");
    cli(
        w,
        &[
            "memory",
            "enable",
            "copy",
            "copy",
            "--limits",
            "No shipping",
        ],
        true,
    );
    let body = format!(
        "\u{feff}# Notes\r\n{}\r\n\r\nFerry permit on hold until signed.\r\n",
        "🌊".repeat(901)
    );
    for job in ["paint", "copy"] {
        checkpoint(w, job, &body);
    }
    let mut args = vec!["memory", "pickup", "paint"];
    assert_eq!(cli(w, &args, true), cli(w, READ, true));
    args.extend(["--with", "copy"]);
    let ordinary: Value = serde_json::from_str(&cli(w, &args, true)).unwrap();
    for topic in [" ", &"a".repeat(257)] {
        cli(w, &[args.as_slice(), &["--topic", topic]].concat(), false);
    }
    args.extend(["--topic", "ferry permit"]);
    let raw = cli(w, &args, true);
    assert!(!raw.contains("signed") && !raw.contains("🌊"));
    let mut result: Value = serde_json::from_str(&raw).unwrap();
    let check = result.as_object_mut().unwrap().remove("check").unwrap();
    assert_eq!(check["line"], 4);
    assert_eq!(check["reason"], "restriction");
    assert_eq!(check["source"], SOURCE);
    assert!(check.get("compare").is_none());
    assert_eq!(ordinary, result);
    assert_eq!(result["related"][0]["same_as"], SOURCE);
    for entry in [&result, &result["related"][0]] {
        assert!(entry["review_required"].is_string());
    }
    let assisted = [args.as_slice(), &["--alternate", "ferry license"]].concat();
    let with_search = cli(w, &assisted, true);
    assert!(!with_search.contains("signed") && !with_search.contains("🌊"));
    let mut found: Value = serde_json::from_str(&with_search).unwrap();
    let search = found.as_object_mut().unwrap().remove("search").unwrap();
    assert_eq!(found, serde_json::from_str::<Value>(&raw).unwrap());
    let leads = search["leads"].as_array().unwrap();
    assert_eq!(leads.len(), 1);
    assert_eq!(leads[0]["source"], SOURCE);
    assert_eq!(leads[0]["line"], 4);
    assert_eq!(leads[0]["assisted"], false);
    fs::write(w.join("Handoffs/copy.md"), "Edited").unwrap();
    cli(w, &args, false);
    cli(w, &assisted, false);
    checkpoint(w, "copy", &body);
    cli(w, &["work", "note", "copy", "sam", "Stop"], true);
    cli(w, &args, false);
    cli(w, &assisted, false);
    checkpoint(w, "copy", &body);
    cli(w, &["memory", "off", "copy"], true);
    cli(w, &assisted, false);
}

#[test]
fn alternate_requires_a_topic_and_matching_terms_in_one_selected_line() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(w, "paint", "Paper samples faded.\nLabels smudged.");
    claim(w, "other");
    cli(
        w,
        &["memory", "enable", "other", "other", "--limits", LIMITS],
        true,
    );
    checkpoint(w, "other", "Waterproof labels approved.");

    cli(
        w,
        &["memory", "pickup", "paint", "--alternate", "paper labels"],
        false,
    );
    let topic = "waterproof labels";
    let request = |words: &str, alternate: &str, ok| {
        cli(
            w,
            &[
                "memory",
                "pickup",
                "paint",
                "--topic",
                words,
                "--alternate",
                alternate,
            ],
            ok,
        )
    };
    for invalid in [" ", &"é".repeat(257)] {
        request(invalid, "paper labels", false);
        request(topic, invalid, false);
    }
    let mut expected = memory(w, "read");
    expected["search"] = json!({"state":"no_match", "leads":[]});
    for alternate in ["paper labels", "paper samples", &"é".repeat(256)] {
        let found: Value = serde_json::from_str(&request(topic, alternate, true)).unwrap();
        assert_eq!(found, expected);
    }
}

#[test]
fn alternate_adds_only_bounded_review_pointers_and_keeps_the_direct_check() {
    let dir = workspace();
    let w = dir.path();
    cli(w, ENABLE, true);
    checkpoint(
        w,
        "paint",
        "Paper labels smeared.\n## Next\nHold printing until signed.",
    );
    let add = |job: &str, body: &str| {
        claim(w, job);
        cli(w, &["memory", "enable", job, job, "--limits", LIMITS], true);
        checkpoint(w, job, body);
    };
    add("ink", "Waterproof labels failed.");
    let mut args = vec![
        "memory",
        "pickup",
        "paint",
        "--with",
        "ink",
        "--topic",
        "waterproof labels",
    ];
    let mut expected: Value = serde_json::from_str(&cli(w, &args, true)).unwrap();
    assert_eq!(expected["check"]["reason"], "decision");
    assert!(expected.get("search").is_none());
    let direct = &expected["related"][0];
    let leads = json!([
        {"source":direct["source"], "sha256":direct["sha256"], "line":1,
         "assisted":false, "review_required":true},
        {"source":SOURCE, "sha256":expected["sha256"], "line":1,
         "assisted":true, "review_required":true,
         "restriction":{"source":SOURCE, "sha256":expected["sha256"], "line":3}}
    ]);
    expected["search"] = json!({"state":"review", "leads":leads});
    args.extend(["--alternate", "paper labels"]);
    let found: Value = serde_json::from_str(&cli(w, &args, true)).unwrap();
    assert_eq!(found, expected);

    for job in ["dye", "wax"] {
        add(job, &format!("Paper labels tested with {job}."));
        args.extend(["--with", job]);
    }
    let capped: Value = serde_json::from_str(&cli(w, &args, true)).unwrap();
    let top = capped["search"]["leads"].as_array().unwrap();
    assert_eq!(top.len(), 3);
    assert_eq!(top[0], leads[0]);
}
