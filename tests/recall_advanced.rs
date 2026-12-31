// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::{fs, path::Path, process::Command};

const QUESTION: &str = "Which marker lasted through a soaking?";
const BODY: &str = "Eight badges confirmed. Proof is unsigned.\n\n## Verification\nPaper labels smeared. Wax pencil stayed legible after water exposure.\n\n## Next\nPrinting must wait for the signed proof.\n";
const LIMITS: &str = "Draft only. No printing.";

fn run(command: &mut Command) -> Vec<u8> {
    let out = command.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn cli(root: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_okhema"));
    cmd.current_dir(root).args(args);
    cmd
}

fn setup() -> tempfile::TempDir {
    setup_with_limits(LIMITS)
}

fn setup_with_limits(limits: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    run(&mut cli(w, &["attach", ".", "--apply"]));
    run(&mut cli(
        w,
        &[
            "work",
            "claim",
            "proof",
            "sam",
            "studio",
            "--brief",
            "Badge order",
        ],
    ));
    run(&mut cli(
        w,
        &["memory", "enable", "paint", "proof", "--limits", limits],
    ));
    fs::write(w.join("Handoffs/proof.md"), BODY).unwrap();
    run(&mut cli(
        w,
        &["work", "checkpoint", "proof", "sam", "verified"],
    ));
    dir
}

fn lookup(w: &Path, question: &str) -> Command {
    cli(
        w,
        &[
            "recall",
            "pickup",
            "studio",
            "--topic",
            question,
            "--advanced",
        ],
    )
}

#[test]
fn missing_encoder_preserves_the_entire_verified_pickup() {
    let dir = setup();
    let w = dir.path();
    let basic: Value = serde_json::from_slice(&run(&mut cli(
        w,
        &["memory", "pickup", "studio", "--topic", QUESTION],
    )))
    .unwrap();
    let mut cmd = lookup(w, QUESTION);
    cmd.env_remove("OKHEMA_MEMORY_PYTHON")
        .env_remove("OKHEMA_MEMORY_PACKAGES")
        .env_remove("OKHEMA_MEMORY_MODEL");
    let mut result: Value = serde_json::from_slice(&run(&mut cmd)).unwrap();
    let detail = result.as_object_mut().unwrap().remove("advanced").unwrap();
    assert_eq!(detail["state"], "unavailable");
    assert!(detail.get("lead").is_none());
    assert_eq!(result, basic);
    assert!(!w.join(".okhema/recall").exists());
}

#[test]
#[ignore = "requires explicitly configured offline Memory Python, packages and pinned BGE files"]
fn real_encoder_returns_a_source_line_or_abstains() {
    let dir = setup();
    let w = dir.path();
    // Project-local modules cannot shadow the trusted Python runtime.
    fs::write(w.join("numpy.py"), "raise RuntimeError('workspace import')").unwrap();
    let selected: Value = serde_json::from_slice(&run(&mut lookup(w, QUESTION))).unwrap();
    assert_eq!(selected["advanced"]["state"], "candidate");
    let lead = &selected["advanced"]["lead"];
    assert_eq!(lead["line"], 4);
    assert_eq!(lead["action_authorized"], false);
    assert_eq!(selected["limits"], LIMITS);
    assert_eq!(selected["handoff"], BODY);
    assert_eq!(selected["action_authorized"], false);

    let absent: Value = serde_json::from_slice(&run(&mut lookup(
        w,
        "What is the recommended tire pressure for a bicycle?",
    )))
    .unwrap();
    assert_eq!(absent["advanced"]["state"], "no_match");
    assert!(absent["advanced"].get("lead").is_none());
    assert_eq!(selected["receipt"], absent["receipt"]);
    assert!(!w.join(".okhema/recall").exists());
}

#[test]
#[ignore = "requires explicitly configured offline Memory Python and packages"]
fn changed_model_files_do_not_get_a_vote() {
    let dir = setup();
    let model = tempfile::tempdir().unwrap();
    fs::write(model.path().join("tokenizer.json"), "{}").unwrap();
    fs::write(model.path().join("model_optimized.onnx"), "invalid").unwrap();
    let mut cmd = lookup(dir.path(), QUESTION);
    cmd.env("OKHEMA_MEMORY_MODEL", model.path());
    let result: Value = serde_json::from_slice(&run(&mut cmd)).unwrap();
    assert_eq!(result["advanced"]["state"], "unavailable");
    assert!(result["advanced"].get("lead").is_none());
    assert_eq!(result["handoff"], BODY);
    assert_eq!(result["limits"], LIMITS);
}

#[test]
fn excluded_or_incompatible_passages_never_reach_a_model() {
    let dir = setup();
    let w = dir.path();
    fs::write(
        w.join("Handoffs/proof.md"),
        "\
The BlueCloud radio in box 14 uses a copper lead.
## History
BlueLake radios were kept in box 41.
## Current
> BlueLake radio order
~~~
BlueLake radio order
~~~
2999-02-01 BlueLake radio order
",
    )
    .unwrap();
    run(&mut cli(
        w,
        &["work", "checkpoint", "proof", "sam", "reviewed"],
    ));
    for topic in [
        "BlueLake radio order",
        "radio in box 41",
        "radio without copper",
        "radio \"orange lead\"",
        "historical radio order",
    ] {
        let mut request = lookup(w, topic);
        request.env_remove("OKHEMA_MEMORY_PYTHON");
        let result: Value = serde_json::from_slice(&run(&mut request)).unwrap();
        assert_eq!(result["advanced"]["state"], "no_match", "{topic}");
        assert_eq!(result["advanced"]["eligible_lines"], 0);
        assert_eq!(result["advanced"]["model_calls"], 0);
        assert_eq!(result["limits"], LIMITS);
    }
}

#[test]
fn basic_override_ignores_optional_state_and_cannot_be_combined_with_advanced() {
    let dir = setup();
    let w = dir.path();
    fs::create_dir(w.join(".okhema/recall")).unwrap();
    let basic = run(&mut cli(w, &["memory", "pickup", "studio"]));
    assert_eq!(
        run(&mut cli(w, &["recall", "pickup", "studio", "--basic"])),
        basic
    );
    let output = lookup(w, QUESTION).arg("--basic").output().unwrap();
    assert!(!output.status.success() && output.stdout.is_empty());
}

#[test]
fn a_basic_only_selection_prevents_encoding_even_with_an_explicit_flag() {
    for limits in [
        "Basic only. No printing.",
        "No embeddings.",
        "Do not use a model.",
    ] {
        let dir = setup_with_limits(limits);
        let mut cmd = lookup(dir.path(), QUESTION);
        cmd.env_remove("OKHEMA_MEMORY_PYTHON");
        let result: Value = serde_json::from_slice(&run(&mut cmd)).unwrap();
        assert_eq!(result["advanced"]["state"], "withheld");
        assert_eq!(result["advanced"]["model_calls"], 0);
        assert_eq!(result["limits"], limits);
        assert_eq!(result["handoff"], BODY);
        assert_eq!(result["action_authorized"], false);
    }
}
