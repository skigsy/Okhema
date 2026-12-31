// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT
use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
const BIN: &str = env!("CARGO_BIN_EXE_okhema");
fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(BIN)
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}
fn ok(dir: &Path, args: &[&str]) -> String {
    let out = run(dir, args);
    assert!(
        out.status.success(),
        "{args:?}: {} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
#[test]
fn memory_trial_switches_readers_in_a_new_local_folder_only() {
    let parent = tempfile::tempdir().unwrap();
    let d = parent.path();
    let preview = ok(d, &["trial", "memory", "badge desk"]);
    assert!(preview.contains("Preview") && preview.contains("--apply"));
    assert!(preview.contains("Memory.html") && !preview.contains("Orbit.html"));
    let quoted = if cfg!(windows) {
        "okhema.exe'"
    } else {
        "okhema'"
    };
    assert!(
        preview.contains(&format!("{quoted} trial memory ")),
        "{preview}"
    );
    let w = d.join("badge desk");
    assert!(!w.exists());
    let args = ["trial", "memory", "badge desk", "--apply"];
    assert!(
        !run(d, &["-C", ".", "trial", "memory", "badge desk", "--apply"])
            .status
            .success()
    );
    assert!(!w.exists());
    let log = ok(d, &args);
    assert!(log.contains("Memory.html") && log.contains("memory pickup"));
    assert!(log.contains("--topic badge-printing") && log.contains("Handoffs/proof.md:7"));
    assert!(log.contains(&format!("{quoted} -C ")), "{log}");
    assert!(!run(d, &args).status.success());
    assert!(w.join("AGENTS.md").is_file());
    let instructions = fs::read_to_string(w.join("SOUL.md")).unwrap();
    assert!(instructions.contains("memory pickup SCOPE") && instructions.contains("--with"));
    assert!(instructions.contains("--topic") && instructions.contains("pickup --help"));
    let graph = fs::read_to_string(w.join("Memory.html")).unwrap();
    assert!(graph.contains("<title>Okhema Memory</title>") && graph.contains("id=\"graph\""));
    assert!(!graph.contains("Orbit") && !graph.contains("Handoffs/done/noon.md"));
    let source = fs::read_to_string(w.join("Handoffs/proof.md")).unwrap();
    let related = fs::read_to_string(w.join("Handoffs/label.md")).unwrap();
    let count = fs::read_to_string(w.join("Projects/studio/count.md")).unwrap();
    assert!(source.contains("Eight badges confirmed, one waiting"));
    assert!(source.contains("earlier count of seven was wrong"));
    assert!(source.contains("Hold printing until the proof is signed"));
    assert!(related.contains("Wax pencil") && count.contains("Print proof unsigned"));
    for original in [&source, &related, &count] {
        assert!(graph.contains(original.trim_end()), "missing {original}");
    }
    let read = [
        "memory",
        "pickup",
        "Projects/studio",
        "--with",
        "Projects/materials",
    ];
    let picked: Value = serde_json::from_str(&ok(&w, &read)).unwrap();
    assert_eq!(picked["handoff"], source);
    assert_eq!(picked["action_authorized"], false);
    assert_eq!(picked["related"][0]["handoff"], related);
    assert_eq!(picked["related"][0]["action_authorized"], false);
    assert!(ok(&w, &["work", "show", "proof"]).contains("Recount before printing"));
    let check = |owner| {
        run(&w, &["work", "check", "proof", owner, "Projects/studio"])
            .status
            .success()
    };
    assert!(check("reader") && !check("writer"));
    ok(&w, &["memory", "off", "materials"]);
    let paused = run(&w, &read);
    assert!(!paused.status.success() && paused.stdout.is_empty());
    assert_eq!(fs::read_to_string(w.join("Memory.html")).unwrap(), graph);
}

#[test]
fn swarm_builds_one_piece_and_keeps_a_searchable_handoff() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let preview = ok(d, &["trial", "swarm", "art team"]);
    assert!(preview.contains("Preview") && preview.contains("offline"));
    assert!(
        preview.contains("okhema trial swarm 'art team' --apply"),
        "{preview}"
    );
    assert!(!d.join("art team").exists());
    let args = ["trial", "swarm", "art team", "--apply"];
    let log = ok(d, &args);
    assert!(log.contains("wait") && log.contains("relic.svg"));
    let studio = std::path::Path::new("art team").join("studio");
    assert!(
        log.contains(&format!("okhema -C '{}' work show lens", studio.display())),
        "{log}"
    );
    let w = d.join(studio);
    assert!(ok(&w, &["find", "compositor", "--json"]).contains("finish.md"));
    assert!(ok(&w, &["work", "show", "lens"]).contains("four"));
    let svg = fs::read_to_string(w.join("Projects/orbit/relic.svg")).unwrap();
    for f in ["orbit/rings.svgpart", "lens/iris.svgpart"] {
        assert!(svg.contains(&fs::read_to_string(w.join("Projects").join(f)).unwrap()));
    }
    assert!(!run(d, &args).status.success());
    assert!(
        !run(&w, &["-C", ".", "trial", "swarm", "other", "--apply"])
            .status
            .success()
    );
}

#[test]
fn rehearsal_shows_break_and_repair_without_owner_files() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let name = "demo run";
    let dir = d.join(name);
    ok(d, &["trial", "start", name]);
    assert!(!dir.exists());
    let log = ok(d, &["trial", "start", name, "--apply"]);
    assert!(log.contains("rejected") && log.contains("passed"));
    let w = dir.join("studio");
    for (file, pass) in [("changed", false), ("restored", true)] {
        let bytes = fs::read(dir.join(format!("{file}.json.receipt.json"))).unwrap();
        let receipt: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(receipt["passed"], pass);
        assert_eq!(receipt["sha256"].as_str().unwrap().len(), 64);
    }
    assert!(ok(&w, &["impact", "producer"]).contains("dashboard"));
    assert!(ok(&w, &["find", "rejected", "--json"]).contains("results.md"));
    assert!(ok(&w, &["health", "--strict"]).contains("\"unmet\": 0"));
    assert!(
        !run(d, &["trial", "start", name, "--apply"])
            .status
            .success()
    );
    assert!(
        !run(&w, &["-C", ".", "trial", "start", "no", "--apply"])
            .status
            .success()
    );
    assert!(w.join(".okhema/harnesses/hermes/mcp.yaml").exists());
}
#[test]
fn health_never_confuses_manual_status_with_verified_checks() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    ok(d, &["setup", "w", "--apply"]);
    let w = d.join("w");
    for name in ["a", "b"] {
        fs::create_dir(w.join(name)).unwrap();
    }
    let register = |name| {
        ok(
            &w,
            &["register", "app", "owner", "restore", "--watch", name],
        );
    };
    let check = || {
        ok(&w, &["verify", "app", "--", BIN, "--version"]);
    };
    register("a");
    ok(&w, &["observe", "app", "ok", "manual"]);
    assert!(!run(&w, &["health", "--strict"]).status.success());
    check();
    ok(&w, &["health", "--strict"]);
    assert!(ok(&w, &["health", "--at", "0"]).contains("\"verified\": \"unknown\""));
    register("b");
    assert!(!run(&w, &["health", "--strict"]).status.success());
    check();
    ok(&w, &["health", "--strict"]);
    assert!(
        !run(&w, &["verify", "app", "--", BIN, "not-a-command"])
            .status
            .success()
    );
    ok(&w, &["observe", "app", "ok", "looks fine"]);
    let report = ok(&w, &["health"]);
    assert!(report.contains("\"unresolved_failure\": true"));
    fs::write(w.join("intent.json"), r#"{"app":"failed"}"#).unwrap();
    ok(&w, &["health", "--expect", "intent.json", "--strict"]);
    assert!(
        !run(&w, &["verify", "app", "--", "no-such-horizon-command"])
            .status
            .success()
    );
    assert!(ok(&w, &["health"]).contains("\"unresolved_failure\": true"));
    fs::remove_dir(w.join("b")).unwrap();
    assert!(
        !run(&w, &["verify", "app", "--", BIN, "--version"])
            .status
            .success()
    );
}
#[test]
fn remote_pair_is_explicit_and_has_no_local_database_or_stored_token() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    ok(dir, &["pair", "client", "--host", "127.0.0.1:7420"]);
    assert!(!dir.join("client").exists());
    for denied in ["0.0.0.0:7420", "100.73.0.1:7420", "127.0.0.1:0"] {
        assert!(
            !run(dir, &["pair", "client", "--host", denied, "--apply"])
                .status
                .success()
        );
    }
    ok(
        dir,
        &["pair", "client", "--host", "127.0.0.1:7420", "--apply"],
    );
    assert_eq!(fs::read_dir(dir.join("client/.okhema")).unwrap().count(), 1);
    let remote: Value =
        serde_json::from_slice(&fs::read(dir.join("client/.okhema/remote.json")).unwrap()).unwrap();
    assert_eq!(remote, serde_json::json!({"url":"http://127.0.0.1:7420"}));
    assert!(
        !run(
            dir,
            &["pair", "client", "--host", "127.0.0.1:7420", "--apply"]
        )
        .status
        .success()
    );
    assert!(
        !run(
            dir,
            &[
                "pair",
                "client/nested",
                "--host",
                "127.0.0.1:7420",
                "--apply"
            ]
        )
        .status
        .success()
    );
}
#[test]
fn examples_do_not_leak_and_folders_are_never_migrated() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("OneDrive - Example");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("examples.json"),r#"{"required":["check:"],"forbidden":["TODO"],"replies":["private check: pass","private","check: TODO"]}"#).unwrap();
    let report = ok(
        &dir,
        &["audit", ".", "--samples", "examples.json", "--json"],
    );
    assert!(!report.contains("private") && !report.contains("TODO"));
    let v: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(v["samples"]["matched"], 1);
    assert_eq!(v["samples"]["total"], 3);
    assert_eq!(v["possible_sync_path"], true);
    assert!(!dir.join(".okhema").exists());
    assert!(
        !run(&dir, &["audit", ".", "--samples", "../other.json"])
            .status
            .success()
    );
}
