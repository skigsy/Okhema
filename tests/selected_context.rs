// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! The same black-box tests can exercise a release archive outside this checkout.
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};

const SCOPE: &str = "Projects/one";
const NOTE: &str = "Goal: Print the winter guide.\nCorrection: replaces L1 with print the summer guide.\nReason: Readers need updated routes.\nPriority: Use blue ink.\nHold: L4 until the proof arrives.\n";
const HIDDEN: &str = "Outside material is private.";

struct Workspace {
    _dir: tempfile::TempDir,
    root: PathBuf,
    binary: PathBuf,
}

impl Workspace {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let root = base.join("workspace");
        fs::create_dir(&root).unwrap();
        let binary = base.join(format!("okhema{}", std::env::consts::EXE_SUFFIX));
        fs::copy(
            std::env::var_os("OKHEMA_TEST_BINARY")
                .unwrap_or_else(|| env!("CARGO_BIN_EXE_okhema").into()),
            &binary,
        )
        .unwrap();
        let w = Self {
            _dir: dir,
            root,
            binary,
        };
        w.run(&["attach", ".", "--apply"]);
        for project in ["one", "two"] {
            fs::create_dir_all(w.root.join("Projects").join(project)).unwrap();
        }
        fs::write(w.root.join("Projects/one/STATUS.md"), NOTE).unwrap();
        fs::write(w.root.join("Projects/two/STATUS.md"), HIDDEN).unwrap();
        w
    }

    fn secret(&self, id: &str) -> PathBuf {
        self.root.parent().unwrap().join(format!("{id}.pass"))
    }

    fn invoke(&self, args: &[&str], secret: Option<&str>, input: &str, ok: bool) -> String {
        let mut cmd = Command::new(&self.binary);
        cmd.current_dir(&self.root)
            .args(args)
            .env_remove("OKHEMA_CLIENT_SECRET_FILE")
            .env(
                "OKHEMA_PROFILE_HOME",
                self.root.parent().unwrap().join("private"),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(id) = secret {
            cmd.env("OKHEMA_CLIENT_SECRET_FILE", self.secret(id));
        }
        // A parallel fork can briefly keep a writable handle to the fresh copy on Linux.
        // Retry only a refused exec, never a command that has started.
        let mut delay = 10;
        let mut child = loop {
            match cmd.spawn() {
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && delay <= 160 => {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                    delay *= 2;
                }
                result => break result.unwrap(),
            }
        };
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!text.contains(HIDDEN) && !err.contains(HIDDEN));
        assert_eq!(out.status.success(), ok, "{args:?}: {err} {text}");
        if !ok {
            for value in [
                "winter guide",
                "Old material",
                "protected material",
                "Private reason",
            ] {
                assert!(!err.contains(value) && !text.contains(value));
            }
        }
        text
    }

    fn run(&self, args: &[&str]) -> String {
        self.invoke(args, None, "", true)
    }

    fn grant(&self, id: &str, options: &[&str]) {
        let key = self.secret(id);
        let mut args = vec![
            "client",
            "add",
            id,
            "--scope",
            SCOPE,
            "--secret-file",
            key.to_str().unwrap(),
        ];
        args.extend_from_slice(options);
        let preview: Value = serde_json::from_str(&self.run(&args)).unwrap();
        args.extend(["--apply", preview["preview_digest"].as_str().unwrap()]);
        self.run(&args);
    }

    fn read(&self, id: &str, tool: &str, args: Value, ok: bool) -> Value {
        let text = self.invoke(
            &["client", "call", id, tool, "--json", &args.to_string()],
            Some(id),
            "",
            ok,
        );
        if !ok {
            return Value::Null;
        }
        let reply: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(reply["v"], 1);
        assert_eq!(reply["scope"], SCOPE);
        assert_eq!(reply["action_authorized"], false);
        reply
    }
}

#[test]
fn approved_notes_keep_current_and_retired_directions_separate() {
    let w = Workspace::new();
    let owner: Value = serde_json::from_str(&w.run(&["context", SCOPE, "--json"])).unwrap();
    w.grant(
        "reader",
        &["--source", "STATUS.md", "--capability", "memory_focus"],
    );
    let focus = |ok| w.read("reader", "memory_focus", json!({"scope":SCOPE}), ok);
    let view = focus(true);
    assert_eq!(view["evidence"], owner["evidence"]);
    let source = &view["evidence"][0];
    assert_eq!(source["current"][0]["line"], 2);
    assert_eq!(source["earlier"][0]["line"], 1);
    assert!(source.to_string().contains("Readers need updated routes"));
    assert!(
        source["review"]
            .to_string()
            .contains("until the proof arrives")
    );
    assert_eq!(source["revision"], format!("{:x}", Sha256::digest(NOTE)));
    assert!(
        !view
            .to_string()
            .contains(&w.root.to_string_lossy().to_string())
    );
    for scope in [
        "Projects/two",
        "Projects/one/../two",
        "Projects",
        "projects/one",
    ] {
        w.read("reader", "memory_focus", json!({"scope":scope}), false);
    }
    w.read(
        "reader",
        "memory_focus",
        json!({"scope":SCOPE,"with":["Projects/two"]}),
        false,
    );
    let note = w.root.join("Projects/one/STATUS.md");
    fs::write(&note, HIDDEN).unwrap();
    focus(false);
    fs::remove_file(&note).unwrap();
    focus(false);
    fs::write(&note, NOTE).unwrap();
    focus(true);
    fs::hard_link(&note, w.root.join("Projects/two/linked.md")).unwrap();
    focus(false);
}

#[test]
fn a_paused_selection_cannot_be_recovered_via_job_status() {
    let w = Workspace::new();
    w.run(&["work", "claim", "book", "sam", SCOPE, "--brief", "Proof"]);
    let path = w.root.join("Handoffs/book.md");
    fs::write(&path, "Proof read.\n## Next\nAsk the printer.\n").unwrap();
    w.run(&["work", "checkpoint", "book", "sam", "checked"]);
    w.run(&[
        "memory",
        "enable",
        "saved",
        "book",
        "--limits",
        "For the proof only",
    ]);
    w.grant(
        "reader",
        &[
            "--job",
            "book",
            "--capability",
            "memory_pickup",
            "--capability",
            "work_context",
        ],
    );
    let pickup = |ok| w.read("reader", "memory_pickup", json!({"scope":SCOPE}), ok);
    let work = |ok| {
        w.read(
            "reader",
            "work_context",
            json!({"scope":SCOPE,"job":"book"}),
            ok,
        )
    };
    assert_eq!(pickup(true)["next"], "Ask the printer.");
    assert_eq!(work(true)["outcome"], "unverified");
    w.grant(
        "second",
        &[
            "--job",
            "book",
            "--capability",
            "work_context",
            "--capability",
            "memory_pickup",
        ],
    );
    let preview = switch(&w, "reader", "second");
    assert_eq!(preview["ready"], true);
    assert_eq!(
        preview["checks"],
        json!({"memory_pickup":1,"work_context":1})
    );
    assert_eq!(preview["review_required"], true);
    w.run(&["memory", "off", "saved"]);
    assert_eq!(switch(&w, "reader", "second")["ready"], false);
    pickup(false);
    work(false);
    w.run(&[
        "memory",
        "resume",
        "saved",
        "--limits",
        "For the proof only",
    ]);
    pickup(true);
    fs::write(&path, HIDDEN).unwrap();
    pickup(false);
    work(false);
    fs::write(&path, "Proof read.\n## Next\nAsk the printer.\n").unwrap();
    let before = pickup(true);
    w.run(&[
        "work",
        "transfer",
        "book",
        "sam",
        "lee",
        "First writer stopped",
    ]);
    w.invoke(&["work", "check", "book", "sam", SCOPE], None, "", false);
    w.run(&["work", "check", "book", "lee", SCOPE]);
    let after = pickup(true);
    assert_eq!(before["checkpoint"], after["checkpoint"]);
    assert_ne!(before["receipt"], after["receipt"]);
    w.run(&[
        "work",
        "transfer",
        "book",
        "lee",
        "sam",
        "Second writer stopped",
    ]);
    w.invoke(&["work", "check", "book", "lee", SCOPE], None, "", false);
    assert_eq!(before["evidence"], pickup(true)["evidence"]);
    w.run(&["work", "done", "book", "sam", "proof checked"]);
    pickup(false);
    assert_eq!(work(true)["worker_state"], "done");
}

#[test]
fn ambiguous_jobs_and_released_sibling_scopes_remain_private() {
    let w = Workspace::new();
    w.run(&[
        "work",
        "claim",
        "mixed",
        "sam",
        SCOPE,
        "Projects/two",
        "--brief",
        "Combined",
    ]);
    let path = w.secret("mixed");
    let options = [
        "client",
        "add",
        "mixed",
        "--scope",
        SCOPE,
        "--capability",
        "work_context",
        "--job",
        "mixed",
        "--secret-file",
        path.to_str().unwrap(),
    ];
    w.invoke(&options, None, "", false);
    w.run(&["work", "release", "mixed", "sam", "Projects/two", "checked"]);
    w.invoke(&options, None, "", false);
}

#[test]
fn withdrawn_content_is_not_quoted_and_competing_goals_stay_in_review() {
    let w = Workspace::new();
    fs::write(
        w.root.join("Projects/one/STATUS.md"),
        format!("Decision: {HIDDEN}\nWithdrawn: L1.\nGoal: Print a guide.\n"),
    )
    .unwrap();
    fs::write(
        w.root.join("Projects/one/README.md"),
        "Goal: Publish a calendar.\n",
    )
    .unwrap();
    w.grant(
        "reader",
        &[
            "--capability",
            "memory_focus",
            "--source",
            "STATUS.md",
            "--source",
            "README.md",
        ],
    );
    let reply = w.read("reader", "memory_focus", json!({"scope":SCOPE}), true);
    assert_eq!(reply["status"], "review");
    for note in reply["evidence"].as_array().unwrap() {
        assert_eq!(note["current"], json!([]));
        assert!(note["review"].to_string().contains("conflict"));
    }
}

#[test]
fn profile_is_bound_to_the_recipient_and_topic() {
    let w = Workspace::new();
    w.grant(
        "reader",
        &["--capability", "profile_preview", "--topic", "layout"],
    );
    let preview = |ok| {
        w.read(
            "reader",
            "profile_preview",
            json!({"scope":SCOPE,"topic":"layout"}),
            ok,
        )
    };
    preview(false);
    assert!(!w.root.parent().unwrap().join("private").exists());
    w.run(&["profile", "init"]);
    w.invoke(
        &[
            "profile", "set", SCOPE, "layout", "--app", "reader", "--except", "Tables",
        ],
        None,
        "Short paragraphs",
        true,
    );
    let hint = preview(true);
    assert_eq!(hint["preference"]["value"], "Short paragraphs");
    assert_eq!(hint["preference"]["except"], "Tables");
    w.read(
        "reader",
        "profile_preview",
        json!({"scope":SCOPE,"topic":"layout","app":"other"}),
        false,
    );
    w.grant(
        "other",
        &["--capability", "profile_preview", "--topic", "layout"],
    );
    w.read(
        "other",
        "profile_preview",
        json!({"scope":SCOPE,"topic":"layout"}),
        false,
    );
    w.run(&["profile", "pause"]);
    preview(false);
    w.run(&["profile", "resume"]);
    preview(true);
    w.run(&["profile", "forget", SCOPE, "layout"]);
    preview(false);
}

fn switch(w: &Workspace, from: &str, to: &str) -> Value {
    let reply: Value = serde_json::from_str(&w.run(&["client", "switch", from, to])).unwrap();
    assert_eq!(reply["action_authorized"], false);
    assert_eq!(reply["app_verified"], false);
    assert_eq!(reply["preview_only"], true);
    assert_ne!(reply["ready"], reply["blocked"]);
    assert!(!reply["stays_behind"].as_array().unwrap().is_empty());
    reply
}

#[test]
fn switch_compares_selected_reads_without_moving_access() {
    let w = Workspace::new();
    let note = w.root.join("Projects/one/STATUS.md");
    let body = "Decision: Print the draft.\nCorrection: replaces L1 with print the proof except inserts.\nReason: Updated version.\nPriority: Send copies.\nHold: L4 until reviewed.\n";
    fs::write(&note, body).unwrap();
    fs::create_dir_all(w.root.join("Roles")).unwrap();
    fs::write(w.root.join("Roles/editor.md"), "Check the edition.").unwrap();
    let options = [
        "--source",
        "STATUS.md",
        "--capability",
        "memory_focus",
        "--role",
        "editor",
    ];
    w.grant("first", &options);
    w.grant("second", &options);
    let preview = switch(&w, "first", "second");
    assert_eq!(preview["ready"], true);
    assert_eq!(preview["review_required"], true);
    assert_eq!(preview["checks"], json!({"memory_focus":1, "role_read":1}));
    for private in ["Check the edition", "inserts", ".pass", "STATUS.md"] {
        assert!(!preview.to_string().contains(private));
    }
    let read = |id| w.read(id, "memory_focus", json!({"scope":SCOPE}), true);
    let answer = read("first");
    assert_eq!(answer, read("second"));
    let evidence = &answer["evidence"][0];
    assert_eq!(evidence["decisions"][0]["corrected_by"], json!([2]));
    assert_eq!(evidence["decisions"][1]["review_required"], true);
    assert_eq!(evidence["decisions"][1]["links"][0]["line"], 3);
    assert_eq!(evidence["current"], json!([]));
    assert!(evidence["review"].to_string().contains("until reviewed"));
    assert_eq!(switch(&w, "first", "first")["reason"], "same_reader");
    w.grant("limited", &["--role", "editor"]);
    fs::write(w.root.join("Roles/other.md"), "Check the edition.").unwrap();
    w.grant("different", &["--role", "other"]);
    assert_eq!(
        switch(&w, "limited", "different")["reason"],
        "different_selection"
    );
    assert_eq!(
        switch(&w, "first", "limited")["reason"],
        "different_capabilities"
    );
    let outside = w.secret("outside");
    let outside_args = [
        "client",
        "add",
        "outside",
        "--scope",
        "Projects/two",
        "--secret-file",
        outside.to_str().unwrap(),
        "--role",
        "editor",
    ];
    let draft: Value = serde_json::from_str(&w.run(&outside_args)).unwrap();
    let mut args = outside_args.to_vec();
    args.extend(["--apply", draft["preview_digest"].as_str().unwrap()]);
    w.run(&args);
    assert_eq!(
        switch(&w, "limited", "outside")["reason"],
        "different_scope"
    );
    fs::write(&note, "Withdrawn: L1\n").unwrap();
    assert_eq!(switch(&w, "first", "second")["ready"], false);
    fs::write(&note, body).unwrap();
    w.run(&["client", "revoke", "first"]);
    assert_eq!(
        switch(&w, "first", "second")["reason"],
        "origin_unavailable"
    );
    assert_eq!(answer, read("second"));
}

#[test]
fn a_valid_key_alone_cannot_prove_preference_access() {
    let w = Workspace::new();
    w.run(&["profile", "init"]);
    for id in ["one", "two", "third"] {
        w.grant(
            id,
            &["--capability", "profile_preview", "--topic", "layout"],
        );
    }
    let set = |extra: &[&str], ok| {
        let mut args = vec![
            "profile", "set", SCOPE, "layout", "--app", "one", "--except", "Tables",
        ];
        args.extend_from_slice(extra);
        w.invoke(&args, None, "Short paragraphs", ok);
    };
    let read = |id, ok| {
        w.read(
            id,
            "profile_preview",
            json!({"scope":SCOPE,"topic":"layout"}),
            ok,
        )
    };
    set(&[], true);
    let test: Value = serde_json::from_str(&w.run(&["client", "test", "two"])).unwrap();
    assert_eq!(test["connected"], true);
    assert_eq!(switch(&w, "one", "two")["reason"], "receiver_read_failed");
    set(&["--also-app", "two"], true);
    let paired = switch(&w, "one", "two");
    assert_eq!(paired["ready"], true);
    assert_eq!(paired["review_required"], false);
    assert!(!paired.to_string().contains("Short paragraphs"));
    assert_eq!(
        read("one", true)["preference"],
        read("two", true)["preference"]
    );
    assert_eq!(read("two", true)["preference"]["except"], "Tables");
    read("third", false);
    set(&["--also-app", "one"], false);
    assert_eq!(switch(&w, "two", "one")["ready"], true);
    w.run(&["profile", "pause"]);
    assert_eq!(switch(&w, "one", "two")["ready"], false);
    w.run(&["profile", "resume"]);
    set(&[], true);
    read("two", false);
    set(&["--also-app", "two"], true);
    w.run(&["client", "revoke", "two"]);
    read("one", true);
    read("two", false);
    // The same app ID can be explicitly approved again. Its retired
    // credential must still fail, even with the same profile topic.
    let old = w.secret("retired");
    fs::rename(w.secret("two"), &old).unwrap();
    w.invoke(
        &[
            "client",
            "add",
            "two",
            "--scope",
            SCOPE,
            "--secret-file",
            w.secret("two").to_str().unwrap(),
            "--capability",
            "profile_preview",
            "--topic",
            "layout",
        ],
        None,
        "",
        false,
    );
    w.grant(
        "two",
        &[
            "--capability",
            "profile_preview",
            "--topic",
            "layout",
            "--reuse-profile",
        ],
    );
    assert_eq!(
        read("one", true)["preference"],
        read("two", true)["preference"]
    );
    let new = w.secret("new");
    fs::rename(w.secret("two"), &new).unwrap();
    fs::rename(old, w.secret("two")).unwrap();
    read("two", false);
    assert_eq!(switch(&w, "one", "two")["reason"], "receiver_unavailable");
    fs::remove_file(w.secret("two")).unwrap();
    fs::rename(new, w.secret("two")).unwrap();
    w.run(&["profile", "forget", SCOPE, "layout"]);
    read("two", false);
    read("one", false);
}

#[test]
fn selection_boundary_never_returns_a_partial_withdrawal() {
    let w = Workspace::new();
    let note = w.root.join("Projects/one/STATUS.md");
    let options = ["--source", "STATUS.md", "--capability", "memory_focus"];
    let body = "Decision: Old material.\nCorrection: replaces L1 with protected material.\nReason: Private reason.\n".to_owned() + &"Decision: Print.\n".repeat(62);
    fs::write(&note, &body).unwrap();
    w.grant("full", &options);
    assert_eq!(
        w.read("full", "memory_focus", json!({"scope":SCOPE}), true)["evidence"][0]["decisions"]
            .as_array()
            .unwrap()
            .len(),
        64
    );
    fs::write(&note, format!("{body}Withdrawn: L2.\n")).unwrap();
    w.grant("overflow", &options);
    w.read("overflow", "memory_focus", json!({"scope":SCOPE}), false);
    fs::write(&note,"Decision: Old material.\nCorrection: replaces L1 with protected material.\nReason: Private reason.\nWithdrawn: L2.\n").unwrap();
    w.grant("short", &options);
    let reply = w
        .read("short", "memory_focus", json!({"scope":SCOPE}), true)
        .to_string();
    assert!(!reply.contains("material") && !reply.contains("Private reason"));
}

#[test]
fn selection_boundary_keeps_a_decision_correction_in_review_without_a_hold() {
    let w = Workspace::new();
    fs::write(
        w.root.join("Projects/one/STATUS.md"),
        "Decision: Use red.\nCorrection: replaces L1 with blue.\n",
    )
    .unwrap();
    for id in ["first", "second"] {
        w.grant(
            id,
            &["--source", "STATUS.md", "--capability", "memory_focus"],
        );
    }
    let reply = w.read("first", "memory_focus", json!({"scope":SCOPE}), true);
    assert_eq!(reply["status"], "review");
    assert_eq!(
        reply["evidence"][0]["decisions"][1]["review_required"],
        true
    );
    assert_eq!(switch(&w, "first", "second")["review_required"], true);
}

#[test]
fn selection_boundary_checks_a_corrected_goal_against_its_peers() {
    let w = Workspace::new();
    let folder = w.root.join(SCOPE);
    fs::write(
        folder.join("STATUS.md"),
        "Goal: Print red.\nCorrection: replaces L1 with print blue.\n",
    )
    .unwrap();
    fs::write(folder.join("plan.md"), "Goal: Print green.\n").unwrap();
    w.grant(
        "incoming",
        &[
            "--source",
            "STATUS.md",
            "--source",
            "plan.md",
            "--capability",
            "memory_focus",
        ],
    );
    let reply = w.read("incoming", "memory_focus", json!({"scope":SCOPE}), true);
    assert_eq!(reply["status"], "review");
    for note in reply["evidence"].as_array().unwrap() {
        assert_eq!(note["current"], json!([]));
        assert_eq!(note["review"][0]["reason"], "conflict");
    }
    assert_eq!(
        reply["evidence"][0]["decisions"][0]["review_required"],
        true
    );
}

#[test]
fn switch_requires_current_local_readers() {
    let w = Workspace::new();
    let deadline = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 10;
    let options = ["--source", "STATUS.md", "--capability", "memory_focus"];
    w.grant("long", &options);
    let expires = deadline.to_string();
    let mut timed = options.to_vec();
    timed.extend(["--expires", &expires]);
    w.grant("brief", &timed);
    let left = deadline.saturating_sub(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    );
    std::thread::sleep(std::time::Duration::from_secs(left + 1));
    assert_eq!(
        switch(&w, "long", "brief")["reason"],
        "receiver_unavailable"
    );
    w.grant("other", &options);
    assert_eq!(switch(&w, "long", "other")["ready"], true);
    for id in ["events-a", "events-b"] {
        w.grant(
            id,
            &[
                "--capability",
                "events_since",
                "--event-type",
                "health.failed",
            ],
        );
    }
    assert_eq!(
        switch(&w, "events-a", "events-b")["reason"],
        "no_selected_reads"
    );
    let mut w = w;
    let moved = w.root.with_file_name("moved");
    fs::rename(&w.root, &moved).unwrap();
    w.root = moved;
    assert_eq!(switch(&w, "long", "other")["ready"], false);
}

#[test]
fn selection_boundary_withdrawal_aliases_hide_decisions_and_reasons() {
    let w = Workspace::new();
    let mut body = String::new();
    for (i, label) in [
        "Withdrawn",
        "Withdrawal",
        "Revoked",
        "Cancelled",
        "Canceled",
    ]
    .iter()
    .enumerate()
    {
        body.push_str(&format!(
            "Decision: Private material.\nReason: Private reason.\n{label}: L{}.\n",
            i * 3 + 1
        ));
    }
    fs::write(w.root.join(SCOPE).join("STATUS.md"), body).unwrap();
    w.grant(
        "reader",
        &["--source", "STATUS.md", "--capability", "memory_focus"],
    );
    let response = w.read("reader", "memory_focus", json!({"scope":SCOPE}), true);
    assert_eq!(response["evidence"][0]["decisions"], json!([]));
    assert!(!response.to_string().contains("Private"));
}

#[test]
fn selection_boundary_highlights_only_agreed_effective_goals() {
    let w = Workspace::new();
    let folder = w.root.join(SCOPE);
    fs::write(
        folder.join("STATUS.md"),
        "Goal: Print red.\nCorrection: replaces L1 with print blue.\n",
    )
    .unwrap();
    for (id, text, agrees) in [
        ("aligned", "Goal: PRINT BLUE", true),
        ("conflict", "Goal: Print green.", false),
    ] {
        fs::write(folder.join("plan.md"), text).unwrap();
        w.grant(
            id,
            &[
                "--source",
                "STATUS.md",
                "--source",
                "plan.md",
                "--capability",
                "memory_focus",
            ],
        );
        let reply = w.read(
            id,
            "memory_focus",
            json!({"scope":SCOPE,"topic":"blue"}),
            true,
        );
        assert!(!reply.to_string().contains("comparison"));
        assert_eq!(reply["status"], if agrees { "ready" } else { "review" });
        let notes = reply["evidence"].as_array().unwrap();
        for (index, note) in notes.iter().enumerate() {
            assert_eq!(
                note["matching_lines"],
                if agrees {
                    json!([2 - index])
                } else {
                    json!([])
                }
            );
        }
    }
}

#[test]
fn selected_peer_decisions_are_visible_without_breaking_a_tie_by_filename() {
    let w = Workspace::new();
    let folder = w.root.join(SCOPE);
    fs::write(folder.join("STATUS.md"), "Decision: Use varnish.\n").unwrap();
    fs::write(folder.join("plan.md"), "Decision: Use paint.\n").unwrap();
    w.grant(
        "solo",
        &["--source", "STATUS.md", "--capability", "memory_focus"],
    );
    let view = w.read("solo", "memory_focus", json!({"scope":SCOPE}), true);
    assert_eq!(view["evidence"][0]["current"][0]["kind"], "decision");
    assert_eq!(view["action_authorized"], false);
    for (id, labels) in [
        ("first", ["plan.md", "STATUS.md"]),
        ("second", ["STATUS.md", "plan.md"]),
    ] {
        w.grant(
            id,
            &[
                "--source",
                labels[0],
                "--source",
                labels[1],
                "--capability",
                "memory_focus",
            ],
        );
        let view = w.read(id, "memory_focus", json!({"scope":SCOPE}), true);
        assert_eq!(view["status"], "review");
        for note in view["evidence"].as_array().unwrap() {
            assert_eq!(note["current"], json!([]));
            assert_eq!(note["review"][0]["reason"], "conflict");
        }
    }
}

#[test]
fn selected_decision_chain_preserves_the_exception_and_suppresses_retired_reasons() {
    let w = Workspace::new();
    let path = w.root.join(SCOPE).join("STATUS.md");
    let body = "Decision: Use varnish.\nCorrection: replaces L1 with use paint.\nCorrection: replaces L2 with use oil except on steel.\nReason: Private reason.\n";
    fs::write(&path, body).unwrap();
    let options = ["--source", "STATUS.md", "--capability", "memory_focus"];
    w.grant("before", &options);
    let view = w.read("before", "memory_focus", json!({"scope":SCOPE}), true);
    let note = &view["evidence"][0];
    assert_eq!(view["status"], "review");
    assert_eq!(note["latest_decision_line"], 3);
    assert_eq!(note["decisions"][2]["review_required"], true);
    assert!(
        note["decisions"][2]["text"]
            .as_str()
            .unwrap()
            .contains("except on steel")
    );
    assert_eq!(note["current"], json!([]));
    fs::write(path,format!("{body}Withdrawal: withdraw L3 without replacement under notice.\nHold: L3 until confirmed.\nGoal: Recheck the proof.\n")).unwrap();
    w.read("before", "memory_focus", json!({"scope":SCOPE}), false);
    w.grant("after", &options);
    let reply = w.read("after", "memory_focus", json!({"scope":SCOPE}), true);
    assert_eq!(reply["status"], "review");
    let output = reply.to_string();
    for text in ["varnish", "paint", "oil except", "Private reason"] {
        assert!(!output.contains(text));
    }
    assert!(output.contains("until confirmed") && output.contains("Recheck the proof"));
}

#[test]
fn cited_check_is_distinct_from_the_referenced_statement() {
    let w = Workspace::new();
    let folder = w.root.join(SCOPE);
    fs::write(folder.join("minutes.md"), "Decision: The sample is blue.\n").unwrap();
    for (id, body, check) in [
        ("read", "Decision: Review minutes.md before sealing.", true),
        (
            "verify",
            "Decision: Verify the sample count against minutes.md.",
            true,
        ),
        (
            "prefix",
            "Decision: Check the report in old-minutes.md.",
            false,
        ),
        (
            "lookalike",
            "Decision: Review minutes.md.bak before sealing.",
            false,
        ),
        ("other", "Decision: Use red despite minutes.md.", false),
    ] {
        fs::write(folder.join("STATUS.md"), body).unwrap();
        w.grant(
            id,
            &[
                "--source",
                "STATUS.md",
                "--source",
                "minutes.md",
                "--capability",
                "memory_focus",
            ],
        );
        let reply = w.read(id, "memory_focus", json!({"scope":SCOPE}), true);
        assert_eq!(reply["action_authorized"], false);
        if check {
            assert_eq!(reply["status"], "ready");
            assert_eq!(
                reply["evidence"][0]["current"][0]["check_source"],
                "minutes.md"
            );
            assert_eq!(reply["evidence"][1]["current"][0]["line"], 1);
            assert!(reply.get("outcome").is_none());
        } else {
            assert_eq!(reply["status"], "review");
            assert_eq!(reply["evidence"][0]["review"][0]["reason"], "conflict");
        }
    }
}

#[test]
fn withdrawal_without_a_hold_keeps_the_following_task_under_review() {
    let w = Workspace::new();
    fs::write(w.root.join(SCOPE).join("STATUS.md"),
        "Decision: Use the loading dock.\nWithdrawal: withdraw L1 without replacement.\nGoal: Find another entrance.\n").unwrap();
    w.grant(
        "incoming",
        &["--source", "STATUS.md", "--capability", "memory_focus"],
    );
    let reply = w.read("incoming", "memory_focus", json!({"scope":SCOPE}), true);
    let note = &reply["evidence"][0];
    assert_eq!(reply["status"], "review");
    assert_eq!(note["current"], json!([]));
    assert_eq!(note["decision_withdrawn"], true);
    assert_eq!(note["review"][0]["line"], 3);
    assert!(!reply.to_string().contains("loading dock"));
    assert!(note.get("latest_decision_line").is_none());
}

fn enroll(w: &Workspace) {
    let root = &w.root;
    let adapter = root.join(format!("observer{}", std::env::consts::EXE_SUFFIX));
    fs::write(
        root.join("observer.rs"),
        r#"
        fn main(){
            let args=std::env::args().skip(1).collect::<Vec<_>>();
            assert_eq!(args,["work","status","--ticket","book"]);
            assert!(std::env::var_os("OKHEMA_CLIENT_SECRET_FILE").is_none());
            assert!(std::env::var_os("OKHEMA_TOKEN").is_none());
            use std::io::Write;
            let mut invocations=std::fs::OpenOptions::new().append(true).create(true).open("calls").unwrap();
            writeln!(invocations,"{}",args.join(" ")).unwrap();
            println!("{}",std::fs::read_to_string("observation.json").unwrap());
        }
    "#,
    )
    .unwrap();
    assert!(
        Command::new("rustc")
            .current_dir(root)
            .args(["observer.rs", "-o"])
            .arg(&adapter)
            .status()
            .unwrap()
            .success()
    );
    let aliases = br#"{"groups":[["repo/one","projects/one"]]}"#;
    fs::write(root.join(".okhema/scope-aliases.json"), aliases).unwrap();
    let policy = okhema::aliases::ScopeAliases::parse(aliases)
        .unwrap()
        .digest();
    let digest = format!("{:x}", Sha256::digest(fs::read(&adapter).unwrap()));
    let db = Connection::open(root.join(".okhema/state.sqlite")).unwrap();
    db.execute_batch(okhema::shared::SCHEMA).unwrap();
    db.execute_batch("CREATE TABLE IF NOT EXISTS shared_adapter(singleton INTEGER PRIMARY KEY, workspace TEXT, executable TEXT, sha256 TEXT)").unwrap();
    db.execute(
        "INSERT INTO shared_adapter VALUES(1,?,?,?)",
        [root.to_str().unwrap(), adapter.to_str().unwrap(), &digest],
    )
    .unwrap();
    db.execute(
        "INSERT INTO shared_enrollment VALUES(1,'example',?)",
        [&policy],
    )
    .unwrap();
    let pin = json!({"workspace":root,"executable":adapter,"sha256":digest,"policy_digest":policy,"generation":"example"});
    fs::write(
        w.binary.with_file_name("shared-adapter.json"),
        pin.to_string(),
    )
    .unwrap();
}

// A hosted observer must not conflate a finished job with destination proof.
// Exercise the actual scoped dispatcher across fresh processes and two grants.
#[test]
fn existing_supervisor_preserves_routing_and_requires_independent_proof() {
    let w = Workspace::new();
    enroll(&w);
    let routes = w.root.join("existing-routes.json");
    let original = json!({"observer":1,"previous":"paused","dispatch":true,"writer":"sam","cursor":30,
        "destinations":["a","b"],"inbox":["pending"],"permissions":["status","dispatch"],"unrelated_job":"pending","request":"original"});
    fs::write(&routes, original.to_string()).unwrap();
    let revision = "a".repeat(64);
    let response = w.root.join("observation.json");
    let mut status = json!({"work":[{"ticket":"book","phase":"done","scopes":["repo/one"],"expired":0,
        "owner":HIDDEN,"requestId":"original","context":{"v":1,"attempt":"first","operation":"deliver",
        "destination":"private route","revision":revision,"hold":"Retain the proof hold","next":"Retry now",
        "proof":{"effect":"accepted","ticket":"book","attempt":"first","operation":"deliver",
            "destination":"private route","receipt":"b".repeat(64),"revision":revision}}}],
        "coordination":[{"text":HIDDEN}]});
    let put = |value: &Value| fs::write(&response, value.to_string()).unwrap();
    put(&status);
    let select = [
        "--capability",
        "work_context",
        "--job",
        "book",
        "--source",
        "STATUS.md",
        "--capability",
        "memory_focus",
        "--enrolled",
    ];
    w.grant("observer", &select);
    let calls = || {
        fs::read_to_string(w.root.join("calls"))
            .unwrap()
            .lines()
            .count()
    };
    let initial = calls();
    w.run(&["client", "test", "observer"]);
    w.read("observer", "memory_focus", json!({"scope":SCOPE}), true);
    assert_eq!(calls(), initial);
    let check = |id: &str, ok| w.read(id, "work_context", json!({"scope":SCOPE,"job":"book"}), ok);
    let first = check("observer", true);
    assert_eq!(calls(), initial + 1);
    assert_eq!(first["worker_state"], "done");
    assert_eq!(first["outcome"], "unverified");
    assert_eq!(first["hold"], "Retain the proof hold");
    assert_ne!(first["next"], "Retry now");
    assert!(!first.to_string().contains("private route"));
    assert_eq!(first["evidence"][1]["current"][0]["line"], 2);
    w.read(
        "observer",
        "work_context",
        json!({"scope":SCOPE,"job":"another"}),
        false,
    );
    w.read("observer", "memory_pickup", json!({"scope":SCOPE}), false);
    assert_eq!(calls(), initial + 1);
    status["work"][0]["context"]["proof"]["effect"] = json!("verified");
    for field in ["ticket", "attempt", "operation", "destination", "revision"] {
        let mut mismatch = status.clone();
        mismatch["work"][0]["context"]["proof"][field] = json!("another");
        put(&mismatch);
        assert_eq!(check("observer", true)["outcome"], "unverified");
    }
    put(&status);
    let success = check("observer", true);
    assert_eq!(success["outcome"], "verified");
    assert_eq!(success["hold"], first["hold"]);
    assert_eq!(success, check("observer", true));
    assert!(!success.to_string().contains("Retry now"));
    w.grant("replacement", &select);
    assert_eq!(success, check("replacement", true));
    let mut mixed = status.clone();
    mixed["work"][0]["scopes"] = json!(["repo/one", "repo/two"]);
    put(&mixed);
    check("observer", false);
    fs::remove_file(&response).unwrap();
    check("observer", false);
    put(&status);
    w.run(&["client", "revoke", "observer"]);
    check("observer", false);
    assert_eq!(success, check("replacement", true));
    fs::write(w.root.join("Projects/one/STATUS.md"), HIDDEN).unwrap();
    check("replacement", false);
    fs::write(w.root.join("Projects/one/STATUS.md"), NOTE).unwrap();
    assert_eq!(success, check("replacement", true));
    fs::remove_file(w.binary.with_file_name("shared-adapter.json")).unwrap();
    check("replacement", false);
    assert_eq!(fs::read_to_string(&routes).unwrap(), original.to_string());
}

#[test]
fn history_sections_do_not_supply_the_current_decision() {
    let w = Workspace::new();
    let body =
        "# History\n## Materials\nDecision: Use old paper.\n# Current\nDecision: Use vellum.\n";
    fs::write(w.root.join(SCOPE).join("STATUS.md"), body).unwrap();
    w.grant(
        "incoming",
        &["--source", "STATUS.md", "--capability", "memory_focus"],
    );
    let reply = w.read("incoming", "memory_focus", json!({"scope":SCOPE}), true);
    assert!(!reply.to_string().contains("old paper"));
    assert_eq!(reply["evidence"][0]["current"][0]["line"], 5);
}

#[test]
fn alternatives_are_not_an_unconditional_decision() {
    let w = Workspace::new();
    fs::write(
        w.root.join(SCOPE).join("STATUS.md"),
        "Decision: Choose red or blue.\n",
    )
    .unwrap();
    w.grant(
        "incoming",
        &["--source", "STATUS.md", "--capability", "memory_focus"],
    );
    let reply = w.read("incoming", "memory_focus", json!({"scope":SCOPE}), true);
    assert_eq!(reply["evidence"][0]["current"], json!([]));
    assert_eq!(reply["status"], "review");
    assert!(reply.to_string().contains("red or blue"));
}
