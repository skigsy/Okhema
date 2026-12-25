// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
use tempfile::tempdir;

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn ok(root: &Path, args: &[&str]) -> String {
    let out = run(root, args);
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn audit_needs_no_workspace_and_reveals_no_file_contents() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    fs::write(dir.join("AGENTS.md"), "sensitive text").unwrap();
    fs::write(dir.join(".hermes.md"), "private instructions").unwrap();
    fs::write(dir.join("job.py"), "never run").unwrap();
    let before = fs::read_dir(dir).unwrap().count();
    let report = ok(
        dir,
        &[
            "audit",
            ".",
            "--json",
            "--script",
            "job.py",
            "--script",
            "jobs/missing.sh",
        ],
    );
    let data: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(data["hermes_context"], ".hermes.md");
    assert_eq!(data["scripts"]["job.py"], "present");
    assert_eq!(data["scripts"]["jobs/missing.sh"], "missing");
    assert!(!report.contains("sensitive") && !report.contains("private instructions"));
    assert!(
        !run(dir, &["audit", ".", "--script", "missing/../../outside"])
            .status
            .success()
    );
    assert_eq!(before, fs::read_dir(dir).unwrap().count());
}

#[test]
fn hermes_preview_and_reviewed_snippet_drive_the_real_read_only_server() {
    let tmp = tempdir().unwrap();
    let w = tmp.path().join("Project Space");
    ok(
        tmp.path(),
        &[
            "setup",
            "Project Space",
            "--answers",
            r#"{"apps":["Hermes Agent"]}"#,
            "--apply",
        ],
    );
    let file = w.join(".okhema/harnesses/hermes/mcp.yaml");
    let preview = ok(&w, &["sync-harnesses"]);
    assert!(preview.contains("mcp_servers:") && !file.exists());
    ok(&w, &["sync-harnesses", "--apply"]);
    let yaml = fs::read_to_string(&file).unwrap();
    assert!(preview.contains(&yaml));
    assert!(yaml.contains("    tools:") && yaml.contains("brief") && !yaml.contains("--allow"));
    assert!(!w.join(".hermes.md").exists());
    let read = |key: &str| -> Value {
        let value = yaml
            .lines()
            .find_map(|line| line.trim().strip_prefix(key))
            .unwrap();
        serde_json::from_str(value).unwrap()
    };
    let program = read("command:");
    let args = read("args:");
    let mut child = Command::new(program.as_str().unwrap())
        .args(args.as_array().unwrap().iter().map(|v| v.as_str().unwrap()))
        .current_dir(tmp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for (id, method, params) in [
        (
            1,
            "initialize",
            json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}),
        ),
        (2, "tools/list", json!({})),
        (3, "tools/call", json!({"name":"brief","arguments":{}})),
    ] {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
        )
        .unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let rows: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let tools = rows[1]["result"]["tools"].as_array().unwrap();
    for label in read("include:").as_array().unwrap() {
        assert!(tools.iter().any(|t| t["name"] == *label), "{label}");
    }
    assert!(!tools.iter().any(|t| t["name"] == "work_claim"));
    assert_eq!(rows[2]["result"]["isError"], false);
}

#[test]
fn drift_repair_refreshes_owned_copies_and_protects_edits() {
    let tmp = tempdir().unwrap();
    ok(
        tmp.path(),
        &[
            "setup",
            "Studio",
            "--answers",
            r#"{"apps":["hermes","claude"]}"#,
            "--apply",
        ],
    );
    let w = tmp.path().join("Studio");
    fs::write(w.join("CLAUDE.md"), "personal rule").unwrap();
    let apply = ["sync-harnesses", "--apply"];
    ok(&w, &apply);
    let snippet = w.join(".okhema/harnesses/hermes/mcp.yaml");
    let skills = w.join(".okhema/harnesses/hermes/skills.md");
    fs::create_dir(w.join("Skills/extra")).unwrap();
    fs::write(w.join("Skills/extra/SKILL.md"), "additional").unwrap();
    assert!(ok(&w, &["doctor"]).contains("Harness drift"));
    ok(&w, &apply);
    assert!(
        fs::read_to_string(&skills)
            .unwrap()
            .contains("Skills/extra/SKILL.md")
    );
    assert!(!ok(&w, &apply).contains("Harness drift"));
    fs::write(&snippet, "owner override").unwrap();
    fs::remove_file(&skills).unwrap();
    let report = ok(&w, &["audit", ".", "--json"]);
    assert!(report.contains("mcp.yaml") && report.contains("skills.md"));
    assert!(ok(&w, &apply).contains("keep edited"));
    assert!(skills.exists());
    assert_eq!(fs::read_to_string(&snippet).unwrap(), "owner override");
    assert_eq!(
        fs::read_to_string(w.join("CLAUDE.md")).unwrap(),
        "personal rule"
    );
}

#[cfg(unix)]
#[test]
fn linked_targets_are_refused() {
    use std::os::unix::fs::symlink;
    let tmp = tempdir().unwrap();
    ok(
        tmp.path(),
        &[
            "setup",
            "Studio",
            "--answers",
            r#"{"apps":["hermes"]}"#,
            "--apply",
        ],
    );
    let w = tmp.path().join("Studio");
    symlink(tmp.path(), w.join(".okhema/harnesses")).unwrap();
    assert!(!run(&w, &["sync-harnesses", "--apply"]).status.success());
    assert!(
        !run(&w, &["audit", ".", "--script", ".okhema/harnesses/file"])
            .status
            .success()
    );
    assert!(!tmp.path().join("hermes").exists());
}

#[test]
fn add_hermes_without_losing_pinned_choices_or_touching_a_profile() {
    let tmp = tempdir().unwrap();
    let w = tmp.path().join("Mia's demo");
    ok(tmp.path(), &["setup", "Mia's demo", "--apply"]);
    let config = w.join(".okhema/harnesses.json");
    let original = r#"{"harnesses":["claude","custom"]}"#;
    fs::write(&config, original).unwrap();
    let preview = ok(&w, &["sync-harnesses", "--hermes"]);
    assert!(
        preview.contains("hermes mcp add okhema --command ")
            && preview.contains(" --args -C ")
            && preview.contains("hermes mcp test okhema")
    );
    assert!(preview.contains(if cfg!(windows) {
        "Mia''s demo"
    } else {
        "Mia'\\''s demo"
    }));
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    for _ in 0..2 {
        ok(&w, &["sync-harnesses", "--hermes", "--apply"]);
    }
    let selected: Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
    assert_eq!(selected["harnesses"], json!(["claude", "custom", "hermes"]));
    assert!(w.join(".okhema/harnesses/app-2/mcp.json").is_file());
    assert!(w.join(".okhema/harnesses/hermes/mcp.yaml").is_file());
    assert!(!w.join(".hermes.md").exists());
}

#[test]
fn policy_blocks_are_scoped_preserve_owner_text_and_repair_only_unchanged_pointers() {
    let tmp = tempdir().unwrap();
    let w = tmp.path().join("Studio");
    ok(
        tmp.path(),
        &[
            "setup",
            "Studio",
            "--answers",
            r#"{"apps":["claude","hermes"]}"#,
            "--apply",
        ],
    );
    let agents = w.join("AGENTS.md");
    let claude = w.join("CLAUDE.md");
    let guest = w.join("GEMINI.md");
    let guest_before = fs::read(&guest).unwrap();
    fs::write(&agents, "operator intro\r\n").unwrap();
    fs::write(&claude, "personal rule").unwrap();
    fs::write(w.join("rules.md"), "private rule alpha").unwrap();
    fs::write(w.join(".hermes.md"), "owner decides").unwrap();
    let preview = ok(&w, &["sync-harnesses", "--rules", "rules.md"]);
    assert!(
        preview.contains("rules.md")
            && preview.contains(".hermes.md")
            && !preview.contains("private rule alpha")
    );
    assert_eq!(fs::read_to_string(&agents).unwrap(), "operator intro\r\n");
    ok(&w, &["sync-harnesses", "--rules", "rules.md", "--apply"]);
    let first = fs::read_to_string(&agents).unwrap();
    assert!(
        first.starts_with("operator intro\r\n")
            && first.contains("rules.md")
            && !first.contains("private rule alpha")
    );
    let prior = fs::read_to_string(&claude).unwrap();
    assert!(prior.starts_with("personal rule") && prior.contains("rules.md"));
    fs::write(&agents, format!("{first}\nowner epilogue\n")).unwrap();
    assert!(!ok(&w, &["doctor"]).contains("Harness drift"));
    assert!(!ok(&w, &["audit", ".", "--json"]).contains("\"AGENTS.md\":\"edited\""));
    fs::write(w.join("rules.md"), "private rule beta").unwrap();
    assert!(ok(&w, &["doctor"]).contains("Harness drift"));
    ok(&w, &["sync-harnesses", "--apply"]);
    let second = fs::read_to_string(&agents).unwrap();
    assert!(second.ends_with("owner epilogue\n") && !second.starts_with(&first));
    assert_eq!(second.matches("rules.md").count(), 1);
    assert_eq!(
        fs::read_to_string(w.join(".hermes.md")).unwrap(),
        "owner decides"
    );
    assert_eq!(fs::read(&guest).unwrap(), guest_before);
    let edited = second.replace("rules.md", "personal.md");
    fs::write(&agents, &edited).unwrap();
    let conflict = run(&w, &["sync-harnesses", "--apply"]);
    assert!(
        !conflict.status.success()
            && String::from_utf8_lossy(&conflict.stderr).contains("keep edited")
    );
    assert_eq!(fs::read_to_string(&agents).unwrap(), edited);
    for unsafe_name in [
        "../escape.md",
        "AGENTS.md",
        ".okhema/config.json",
        "./CLAUDE.md",
    ] {
        assert!(
            !run(&w, &["sync-harnesses", "--rules", unsafe_name, "--apply"])
                .status
                .success()
        );
    }
}

#[test]
fn policy_sync_serializes_and_preflights_then_recovers_an_interrupted_receipt() {
    let tmp = tempdir().unwrap();
    let w = tmp.path().join("Studio");
    ok(
        tmp.path(),
        &[
            "setup",
            "Studio",
            "--answers",
            r#"{"apps":["claude","hermes"]}"#,
            "--apply",
        ],
    );
    let policy = w.join("policy.md");
    let agents = w.join("AGENTS.md");
    let claude = w.join("CLAUDE.md");
    fs::write(&policy, "initial").unwrap();
    fs::write(&agents, "original").unwrap();
    fs::write(&claude, "claude owner").unwrap();
    let apply = ["sync-harnesses", "--rules", "policy.md", "--apply"];
    let lock = fs::File::create_new(w.join(".okhema/harness-sync.lock")).unwrap();
    lock.try_lock().unwrap();
    assert!(!run(&w, &apply).status.success());
    assert_eq!(fs::read(&agents).unwrap(), b"original");
    drop(lock);

    // The last selected app is read-only. Even the preceding files must remain unchanged.
    let original_mode = fs::metadata(&claude).unwrap().permissions();
    let mut readonly = original_mode.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&claude, readonly).unwrap();
    let refusal = run(&w, &apply);
    fs::set_permissions(&claude, original_mode).unwrap();
    assert!(!refusal.status.success());
    assert_eq!(fs::read(&agents).unwrap(), b"original");
    assert_eq!(fs::read(&claude).unwrap(), b"claude owner");
    assert!(!w.join(".okhema/harnesses/hermes/mcp.yaml").exists());
    let manifest = w.join(".okhema/harnesses/managed.json");
    assert!(!manifest.exists());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&agents, fs::Permissions::from_mode(0o600)).unwrap();
    }
    ok(&w, &apply);
    let original = fs::read(&agents).unwrap();
    let receipt = fs::read(&manifest).unwrap();
    fs::remove_file(&manifest).unwrap();
    ok(&w, &apply);
    assert_eq!(fs::read(&agents).unwrap(), original);
    assert_eq!(fs::read(&manifest).unwrap(), receipt);
    fs::write(policy, "revised").unwrap();
    ok(&w, &apply);
    assert_ne!(fs::read(&agents).unwrap(), original);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(agents).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
