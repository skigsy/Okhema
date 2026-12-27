// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::{fs, path::Path, process::Command};

const SCOPE: &str = "Projects/studio";
const LIMITS: &str = "Draft only. Await a signed proof.";
const NOTE: &str = "Eight confirmed. The earlier count of seven was wrong.\n\n## Verification\nPaper labels smeared. Wax pencil stayed legible.\n\n## Next\nHold printing until signed.\n";

fn cli(root: &Path, args: &[&str], pass: bool) -> Vec<u8> {
    let out = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(root)
        .args(args)
        .env_remove("OKHEMA_IKHNOS_MODEL")
        .env_remove("OKHEMA_IKHNOS_PYTHON")
        .env_remove("OKHEMA_IKHNOS_PACKAGES")
        .output()
        .unwrap();
    assert_eq!(
        out.status.success(),
        pass,
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    if !pass {
        assert!(out.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("Wax pencil"));
    }
    out.stdout
}

fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path();
    cli(w, &["attach", ".", "--apply"], true);
    cli(
        w,
        &[
            "work",
            "claim",
            "proof",
            "writer",
            SCOPE,
            "--brief",
            "Badge order",
        ],
        true,
    );
    cli(
        w,
        &["memory", "enable", "studio", "proof", "--limits", LIMITS],
        true,
    );
    fs::write(w.join("Handoffs/proof.md"), NOTE).unwrap();
    cli(
        w,
        &["work", "checkpoint", "proof", "writer", "checked"],
        true,
    );
    dir
}

#[test]
fn existing_selection_has_identical_basic_output_and_shared_pause() {
    let dir = setup();
    let w = dir.path();
    let saved = w.join(".okhema/memory/studio.json");
    let reference = fs::read(&saved).unwrap();
    for suffix in [
        &["pickup", SCOPE][..],
        &[
            "pickup",
            SCOPE,
            "--topic",
            "waterproof labels",
            "--alternate",
            "paper labels",
        ],
        &["status", "studio"],
        &["read", "studio"],
    ] {
        let mut args = vec!["memory"];
        args.extend_from_slice(suffix);
        let old = cli(w, &args, true);
        let record: Value = serde_json::from_slice(&old).unwrap();
        assert_eq!(record["limits"], LIMITS);
        assert_eq!(record["action_authorized"], false);
        args[0] = "ikhnos";
        assert_eq!(cli(w, &args, true), old);
    }
    assert_eq!(fs::read(&saved).unwrap(), reference);
    assert!(!w.join(".okhema/ikhnos").exists());
    cli(w, &["ikhnos", "off", "studio"], true);
    cli(w, &["memory", "pickup", SCOPE], false);
    cli(w, &["ikhnos", "pickup", SCOPE], false);
    cli(w, &["memory", "resume", "studio", "--limits", LIMITS], true);
    cli(w, &["ikhnos", "pickup", SCOPE], true);
}

#[test]
fn advanced_never_expands_scope_or_revives_stale_evidence() {
    let dir = setup();
    let w = dir.path();
    let advanced = [
        "ikhnos",
        "pickup",
        SCOPE,
        "--topic",
        "water test",
        "--advanced",
    ];
    cli(w, &["ikhnos", "pickup", SCOPE, "--advanced"], false);
    cli(
        w,
        &[
            "ikhnos",
            "pickup",
            SCOPE,
            "--with",
            "Projects/studio",
            "--topic",
            "water test",
            "--advanced",
        ],
        false,
    );
    cli(
        w,
        &[
            "ikhnos",
            "pickup",
            "Projects",
            "--topic",
            "water test",
            "--advanced",
        ],
        false,
    );
    cli(
        w,
        &[
            "memory",
            "pickup",
            SCOPE,
            "--topic",
            "water test",
            "--advanced",
        ],
        false,
    );
    fs::write(w.join("Handoffs/proof.md"), "Changed after checkpoint.").unwrap();
    cli(w, &advanced, false);

    // The encoder must not process an original too long for inline pickup.
    fs::write(w.join("Handoffs/proof.md"), NOTE.repeat(22)).unwrap();
    cli(
        w,
        &[
            "work",
            "checkpoint",
            "proof",
            "writer",
            "Checked long original",
        ],
        true,
    );
    let result: Value = serde_json::from_slice(&cli(w, &advanced, true)).unwrap();
    assert_eq!(result["advanced"]["state"], "review_required");
    assert!(result.get("handoff").is_none());
    assert_eq!(result["limits"], LIMITS);
    cli(
        w,
        &["work", "note", "proof", "editor", "Hold for new review"],
        true,
    );
    cli(w, &advanced, false);
}

#[test]
fn private_solo_boundary_covers_every_entry_point() {
    let dir = setup();
    let w = dir.path();
    let path = w.join(".okhema/config.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    config["work"] = serde_json::json!({"backend":"command","command":["absent-adapter"]});
    fs::write(path, serde_json::to_vec(&config).unwrap()).unwrap();
    for args in [
        &["ikhnos", "learning", "enable", SCOPE][..],
        &["ikhnos", "learning", "status", SCOPE],
        &[
            "ikhnos",
            "pickup",
            SCOPE,
            "--topic",
            "water test",
            "--advanced",
        ],
        &["ikhnos", "status", "studio"],
        &["ikhnos", "read", "studio"],
        &["ikhnos", "off", "studio"],
        &["memory", "pickup", SCOPE],
    ] {
        cli(w, args, false);
    }
    assert!(!w.join(".okhema/ikhnos").exists());
}
