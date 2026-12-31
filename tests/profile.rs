// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

struct Owner(tempfile::TempDir);

impl Owner {
    fn new() -> Self {
        Self::create(&["init", "desk", "--no-automatic-memory", "--apply"])
    }
    fn create(args: &[&str]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_okhema"))
            .env(
                "OKHEMA_PROFILE_HOME",
                dir.path().canonicalize().unwrap().join("private"),
            )
            .args(args)
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Self(dir)
    }
    fn root(&self) -> &Path {
        self.0.path()
    }
    fn call(&self, args: &[&str], line: &str, success: bool) -> Value {
        self.invoke(&[&["profile"][..], args].concat(), line, success)
    }
    fn invoke(&self, args: &[&str], line: &str, success: bool) -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_okhema"))
            .current_dir(self.root().join("desk"))
            .env(
                "OKHEMA_PROFILE_HOME",
                self.root().canonicalize().unwrap().join("private"),
            )
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(line.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(
            out.status.success(),
            success,
            "{args:?}: {}\n{}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        if success {
            serde_json::from_slice(&out.stdout).unwrap()
        } else {
            assert!(out.stdout.is_empty());
            Value::Null
        }
    }
    fn get(&self, args: &[&str]) -> Value {
        self.call(args, "", true)
    }
    fn preview(&self) -> Value {
        self.get(&["preview", "projects/work", "desk", "detail"])
    }
    fn note(&self, id: &str, line: &str) -> Value {
        self.call(
            &["note", "projects/work", id, "detail", "--app", "desk"],
            line,
            true,
        )
    }
    fn read(&self, args: &[&str]) -> Value {
        self.invoke(args, "", true)
    }
}

const START: &[&str] = &["recall", "start", "Projects/work", "--app", "desk"];
const AUTOMATIC: &[&str] = &["recall", "automatic", "status"];

const PATTERN: &[&str] = &["--app", "desk", "--context", "review"];
const PRIVATE_REVIEW: &[&str] = &["--context", "review", "--condition", "internal"];

#[test]
fn pattern_extraction_keeps_qualifications_and_conflicts_are_local() {
    let w = Owner::create(&["init", "desk", "--apply"]);
    let add = |app: &str, id: &str, example: &str, ok: bool| {
        w.call(
            &[
                "pattern",
                "Projects/work",
                id,
                "layout",
                "--app",
                app,
                "--context",
                "review",
            ],
            &serde_json::json!({"example":example}).to_string(),
            ok,
        )
    };
    let show = || w.get(&["show", "Projects/work"]);
    let current = |app: &str| {
        show()["suggestions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["app"] == app)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    add(
        "desk",
        "noise",
        "The second example said I prefer something",
        false,
    );
    assert!(!w.root().join("private").exists());
    add(
        "desk",
        "one",
        "I prefer no chart unless coverage is 95%.",
        true,
    );
    add(
        "desk",
        "two",
        "My preference is no chart unless coverage is 95%.",
        true,
    );
    let prior = current("desk");
    add("other", "three", "I want the chart first.", true);
    add("other", "four", "I prefer the chart first.", true);
    assert_eq!(current("desk"), prior);
    let second = current("other");
    assert_eq!(
        add("desk", "contra", "I want all charts included.", true)["conflict"],
        true
    );
    w.get(&["withdraw", "Projects/work", "contra"]);
    w.call(&["confirm", "Projects/work", &prior], "", false);
    w.get(&["confirm", "Projects/work", &second]);
    w.get(&["confirm", "Projects/work", &current("desk")]);
    let read = |app: &str| {
        w.read(&[
            "recall",
            "start",
            "Projects/work",
            "--app",
            app,
            "--context",
            "review",
        ])
    };
    assert_eq!(
        read("desk")["preferences"][0]["value"],
        "no chart unless coverage is 95%"
    );
    assert_eq!(read("other")["preferences"][0]["value"], "the chart first");
    add("desk", "later", "I prefer a diagram instead.", true);
    assert_eq!(read("desk")["preferences"], serde_json::json!([]));
    assert_eq!(read("other")["preferences"][0]["value"], "the chart first");
}

#[test]
fn pattern_sources_are_never_offered_to_an_adapter_or_merged_with_a_generic_label() {
    let w = Owner::create(&["init", "desk", "--apply"]);
    let invalid = &[
        "pattern",
        "Projects/work",
        "first",
        "detail",
        "--app",
        "desk",
        "--context",
        "review",
    ];
    for input in [
        r#"{"example":"I prefer a heading.","share":true}"#,
        r#"{"example":"I prefer a heading.","except":"Two words"}"#,
        r#"{"example":"I prefer a heading.","value":"invalid\nline"}"#,
    ] {
        w.call(invalid, input, false);
    }
    assert!(!w.root().join("private").exists());
    w.call(invalid, r#"{"example":"I prefer a heading."}"#, true);
    w.call(
        &["note", "Projects/work", "mixed", "detail", "--app", "desk"],
        "Keep concise.",
        false,
    );
    w.get(&["configure", "on-demand"]);
    let status = w.get(&["review", "Projects/work"]);
    assert!(status["last_review"].is_null());
    assert_eq!(status["observations"], 1);
}

fn pattern(w: &Owner, id: &str, options: &[&str], example: &str, value: &str, ok: bool) -> Value {
    let input = serde_json::json!({"example":example,"value":value,"except":"external"});
    w.call(
        &[&["pattern", "Projects/work", id, "ordering"][..], options].concat(),
        &input.to_string(),
        ok,
    )
}

#[test]
fn owner_patterns_require_independent_examples_and_exact_context() {
    let w = Owner::create(&["init", "desk", "--apply"]);
    let value = "Start with the unresolved decision";
    let first = pattern(
        &w,
        "a",
        PATTERN,
        "Show the open decision first.",
        value,
        true,
    );
    assert_eq!(first["suggestion_ready"], false);
    pattern(
        &w,
        "copy",
        PATTERN,
        "SHOW the open decision first!",
        value,
        false,
    );
    let second = pattern(
        &w,
        "b",
        PATTERN,
        "Please lead with the remaining question.",
        value,
        true,
    );
    assert_eq!(second["suggestion_ready"], true);
    let candidate = w.get(&["show", "Projects/work"])["suggestions"][0].clone();
    assert_eq!(candidate["context"], "review");
    assert_eq!(candidate["except"], "external");
    let request = [START, PRIVATE_REVIEW].concat();
    assert_eq!(w.read(&request)["preferences"], serde_json::json!([]));
    w.get(&[
        "confirm",
        "Projects/work",
        candidate["id"].as_str().unwrap(),
    ]);
    let output = w.read(&request);
    let advice = &output["preferences"][0];
    assert_eq!(advice["value"], value);
    assert_eq!(advice["evidence"], serde_json::json!(["a", "b"]));
    assert_eq!(advice["except"], "external");
    assert_eq!(advice["context"], "review");
    assert_eq!(output["action_authorized"], false);
    assert!(!output.to_string().contains("remaining question"));
    for args in [
        START.to_vec(),
        [START, &["--context", "review"]].concat(),
        [START, &["--context", "review", "--condition", "external"]].concat(),
        [START, &["--context", "draft", "--condition", "internal"]].concat(),
        [
            &["recall", "start", "Projects/work", "--app", "other"][..],
            PRIVATE_REVIEW,
        ]
        .concat(),
        [
            &["recall", "start", "Projects/other", "--app", "desk"][..],
            PRIVATE_REVIEW,
        ]
        .concat(),
    ] {
        assert_eq!(w.read(&args)["preferences"], serde_json::json!([]));
    }
    assert!(w.get(&["preview", "Projects/work", "desk", "ordering"])["preference"].is_null());
    w.get(&["pause"]);
    assert_eq!(w.read(&request)["preferences"], serde_json::json!([]));
    pattern(
        &w,
        "c",
        PATTERN,
        "Please close with questions.",
        "Close with questions",
        false,
    );
    w.get(&["resume"]);
    let conflict = pattern(
        &w,
        "c",
        PATTERN,
        "Please close with questions.",
        "Close with questions",
        true,
    );
    assert_eq!(conflict["conflict"], true);
    assert_eq!(w.read(&request)["preferences"], serde_json::json!([]));
    w.call(
        &[
            "confirm",
            "Projects/work",
            candidate["id"].as_str().unwrap(),
        ],
        "",
        false,
    );
    for options in [
        &["--app", "else", "--context", "review", "--supersedes", "a"][..],
        &["--app", "desk", "--context", "draft", "--supersedes", "b"],
    ] {
        pattern(
            &w,
            "replacement",
            options,
            "End with questions.",
            "Close with questions",
            false,
        );
    }
    let replace = [PATTERN, &["--supersedes", "a", "--supersedes", "b"]].concat();
    let resolved = pattern(
        &w,
        "d",
        &replace,
        "End with unanswered points.",
        "Close with questions",
        true,
    );
    assert_eq!(resolved["suggestion_ready"], true);
    assert_eq!(resolved["conflict"], false);
    let show = w.get(&["show", "Projects/work"]);
    assert_eq!(
        show["suggestions"][0]["evidence"],
        serde_json::json!(["c", "d"])
    );
    assert!(!show.to_string().contains("remaining question"));
    w.get(&[
        "confirm",
        "Projects/work",
        show["suggestions"][0]["id"].as_str().unwrap(),
    ]);
    assert_eq!(
        w.read(&request)["preferences"][0]["value"],
        "Close with questions"
    );
    w.get(&["withdraw", "Projects/work", "d"]);
    assert_eq!(w.read(&request)["preferences"], serde_json::json!([]));
    pattern(
        &w,
        "again",
        PATTERN,
        "Show the open decision first.",
        value,
        false,
    );
}

#[test]
fn pattern_collection_obeys_opt_out_policy_exceptions_and_dismissal() {
    let w = Owner::new();
    pattern(&w, "one", PATTERN, "First line", "Outline the risks", false);
    assert!(!w.root().join("private").exists());
    w.read(&["recall", "automatic", "on"]);
    w.get(&["configure", "on-demand"]);
    pattern(&w, "one", PATTERN, "First line", "Outline the risks", false);
    w.get(&["configure", "automatic"]);
    pattern(&w, "one", PATTERN, "First line", "Outline the risks", true);
    let body = r#"{"example":"Another line","value":"Outline the risks"}"#;
    let second = w.call(
        &[
            &["pattern", "Projects/work", "two", "ordering"][..],
            PATTERN,
        ]
        .concat(),
        body,
        true,
    );
    assert_eq!(second["conflict"], true);
    w.get(&["withdraw", "Projects/work", "two"]);
    pattern(
        &w,
        "three",
        PATTERN,
        "Show risks first",
        "Outline the risks",
        true,
    );
    let show = w.get(&["show", "Projects/work"]);
    w.get(&[
        "dismiss",
        "Projects/work",
        show["suggestions"][0]["id"].as_str().unwrap(),
    ]);
    pattern(&w, "one", PATTERN, "First line", "Outline the risks", false);
    w.read(&["recall", "automatic", "off"]);
    pattern(&w, "four", PATTERN, "New line", "Outline the risks", false);
    assert_eq!(w.get(&["status"])["observations"], 0);
}

#[test]
fn new_solo_connections_review_examples_locally_and_only_recall_confirmed_advice() {
    let w = Owner::create(&["open", "desk", "--apply"]);
    assert_eq!(w.read(AUTOMATIC)["enabled"], true);
    assert_eq!(w.get(&["status"])["mode"], "automatic");
    assert_eq!(w.get(&["status"])["automatic_active"], true);
    assert_eq!(w.read(START)["preferences"], serde_json::json!([]));
    assert!(!w.root().join("private").exists());
    w.call(
        &["configure", "automatic", "--provider", "hosted"],
        "",
        false,
    );
    w.call(
        &[
            "note",
            "projects/work",
            "bad",
            "detail",
            "--app",
            "desk",
            "--share",
        ],
        "invalid",
        false,
    );
    assert!(!w.root().join("private").exists());
    assert_eq!(
        w.note("one", "I prefer concise reviews.")["suggestion_ready"],
        false
    );
    assert_eq!(
        w.note("two", "Keep my responses concise")["suggestion_ready"],
        true
    );
    let state = w.get(&["status"]);
    assert_eq!(state["provider"], "rules");
    assert_eq!(state["spent_micros"], 0);
    assert_eq!(state["last_review"]["result"], "complete");
    let show = w.get(&["show", "projects/work"]);
    let id = show["suggestions"][0]["id"].as_str().unwrap();
    assert_eq!(w.read(START)["preferences"], serde_json::json!([]));
    w.get(&["confirm", "projects/work", id]);
    let output = w.read(START);
    assert_eq!(output["preferences"][0]["value"], "concise");
    assert_eq!(output["action_authorized"], false);
    assert!(!output.to_string().contains("I prefer"));
    for (project, app) in [("Projects/another", "desk"), ("Projects/work", "other")] {
        assert_eq!(
            w.read(&["recall", "start", project, "--app", app])["preferences"],
            serde_json::json!([])
        );
    }
    w.get(&["pause"]);
    assert_eq!(w.read(START)["preferences"], serde_json::json!([]));
    w.read(&["recall", "automatic", "off"]);
    assert_eq!(w.read(START)["enabled"], false);
    w.read(&["recall", "automatic", "on"]);
    assert_eq!(w.read(START)["preferences"], serde_json::json!([]));
    w.get(&["resume"]);
    w.read(&["recall", "automatic", "off"]);
    assert_eq!(w.get(&["status"])["automatic_active"], false);
    w.call(
        &["note", "projects/work", "third", "tone", "--app", "desk"],
        "formal",
        false,
    );
    assert_eq!(w.get(&["status"])["observations"], 2);
    w.read(&["recall", "automatic", "on"]);
    w.get(&["withdraw", "projects/work", "one"]);
    assert_eq!(w.read(START)["preferences"], serde_json::json!([]));
}

#[test]
fn no_automatic_memory_leaves_no_private_store_and_reopening_respects_the_choice() {
    let w = Owner::new();
    assert_eq!(w.read(AUTOMATIC)["enabled"], false);
    let output = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(w.root())
        .env(
            "OKHEMA_PROFILE_HOME",
            w.root().canonicalize().unwrap().join("private"),
        )
        .args(["open", "desk", "--apply"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(w.read(START)["enabled"], false);
    w.call(
        &["note", "projects/work", "one", "tone", "--app", "desk"],
        "formal",
        false,
    );
    assert!(!w.root().join("private").exists());
    assert!(!w.root().join("desk/.okhema/profile-receipt").exists());
}

#[test]
fn private_profile_is_opt_in_exact_and_correctable() {
    let w = Owner::new();
    assert_eq!(w.get(&["status"])["enabled"], false);
    assert!(!w.root().join("private").exists());
    w.get(&["init"]);
    let set = [
        "set",
        "projects/work",
        "detail",
        "--app",
        "desk",
        "--source",
        "owner",
    ];
    w.call(&set, "Short paragraphs", true);
    assert_eq!(w.preview()["preference"], "Short paragraphs");
    for (scope, app, key) in [
        ("projects/work/child", "desk", "detail"),
        ("projects/work", "else", "detail"),
        ("projects/work", "desk", "tone"),
    ] {
        let p = w.get(&["preview", scope, app, key]);
        assert!(p["preference"].is_null());
        assert_eq!(p["action_authorized"], false);
    }
    w.call(&set, "Include background", true);
    assert_eq!(w.preview()["preference"], "Include background");
    assert!(
        w.get(&["preview", "projects/work", "desk", "detail", "--skip"])["preference"].is_null()
    );
    assert_eq!(
        w.get(&["show", "projects/work"])["confirmed"][0]["revision"],
        2
    );
    w.get(&["pause"]);
    assert!(w.preview()["preference"].is_null());
    w.get(&["resume"]);
    w.get(&["forget", "projects/work", "detail"]);
    assert!(w.preview()["preference"].is_null());
    assert!(
        !w.get(&["show", "projects/work"])
            .to_string()
            .contains("Include background")
    );
}

#[test]
fn only_independent_evidence_can_suggest_and_owner_must_confirm() {
    let w = Owner::new();
    w.get(&["init"]);
    w.call(&["review", "projects/work"], "", false);
    w.get(&["configure", "on-demand"]);
    w.note("one", "I prefer concise reviews.");
    w.call(
        &["note", "projects/work", "copy", "detail", "--app", "desk"],
        "  I PREFER   concise reviews. ",
        false,
    );
    w.get(&["review", "projects/work"]);
    assert!(
        w.get(&["show", "projects/work"])["suggestions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    w.note("two", "Keep my responses concise");
    w.get(&["review", "projects/work"]);
    let show = w.get(&["show", "projects/work"]);
    let id = show["suggestions"][0]["id"].as_str().unwrap();
    assert!(w.preview()["preference"].is_null());
    w.get(&["confirm", "projects/work", id]);
    assert_eq!(w.preview()["preference"], "concise");
    w.get(&["withdraw", "projects/work", "one"]);
    assert!(w.preview()["preference"].is_null());
    w.call(&["confirm", "projects/work", id], "", false);
    w.call(
        &["note", "projects/work", "again", "detail", "--app", "desk"],
        "I prefer concise reviews.",
        false,
    );
}

#[test]
fn a_stale_receipt_cannot_bring_back_a_preference() {
    let w = Owner::new();
    w.get(&["init"]);
    let receipt = w.root().join("desk/.okhema/profile-receipt");
    let old = fs::read(&receipt).unwrap();
    w.call(
        &["set", "projects/work", "detail", "--app", "desk"],
        "Only the outcome",
        true,
    );
    fs::write(receipt, old).unwrap();
    w.call(&["preview", "projects/work", "desk", "detail"], "", false);
}

#[test]
fn only_due_ticks_review_new_material_and_conflicts_abstain() {
    let w = Owner::new();
    w.get(&["init"]);
    w.get(&["configure", "scheduled"]);
    assert!(w.get(&["tick"])["last_run"].is_null());
    w.note("one", "A concise reply");
    w.note("two", "Detailed reviews please");
    let first = w.get(&["tick"]);
    assert_eq!(first["last_review"]["sources"], 2);
    assert!(first["next_eligible"].as_u64().unwrap() > first["last_run"].as_u64().unwrap());
    assert!(
        w.get(&["show", "projects/work"])["suggestions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    w.note("three", "Concise please");
    assert_eq!(w.get(&["tick"])["last_review"], first["last_review"]);
    w.get(&["configure", "continuous"]);
    // A changed policy cannot pick up approvals granted to the old one.
    assert_eq!(w.get(&["tick"])["last_review"], first["last_review"]);
    w.note("four", "I want concise text");
    assert_eq!(w.get(&["tick"])["last_review"]["sources"], 1);
    w.get(&["configure", "off"]);
    w.call(&["review", "projects/work"], "", false);
}

// This fixture speaks the hosted protocol locally. It never opens a network connection.
#[test]
fn hosted_adapter_is_pinned_scoped_and_budgeted() {
    use sha2::{Digest, Sha256};
    let w = Owner::new();
    w.get(&["init"]);
    w.get(&["configure", "on-demand"]);
    w.note("local", "Only local notes");
    let src = w.root().join("adapter.rs");
    let exe = w
        .root()
        .canonicalize()
        .unwrap()
        .join(format!("adapter{}", std::env::consts::EXE_SUFFIX));
    fs::write(
        &src,
        r##"
use std::io::Read;
fn main(){
    let mut input=String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    assert!(!input.contains("Only local"));
    assert!(!input.contains("projects/work"));
    assert!(input.contains("concise"));
    if input.contains("malformed"){return}
    let id=input.split("\"request\":\"").nth(1).unwrap().split('"').next().unwrap();
    println!(r#"{{"request":"{}","cost_micros":6,"labels":["concise"]}}"#,id);
}
"##,
    )
    .unwrap();
    let output = Command::new("rustc")
        .current_dir(w.root())
        .arg("--edition=2024")
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let digest = format!("{:x}", Sha256::digest(fs::read(&exe).unwrap()));
    let mut policy = [
        "configure",
        "on-demand",
        "--provider",
        "hosted",
        "--adapter",
        exe.to_str().unwrap(),
        "--sha256",
        "incorrect",
        "--model",
        "fixture",
        "--budget-micros",
        "10",
        "--max-micros",
        "8",
        "--allow-paid",
    ];
    w.call(&policy, "", false);
    policy[7] = &digest;
    w.call(&policy[..14], "", false);
    w.get(&policy);
    let mut args = [
        "note",
        "projects/work",
        "a",
        "detail",
        "--app",
        "desk",
        "--share",
    ];
    w.call(&args[..6], "A concise reply", false);
    w.call(&args, "A concise reply", true);
    let review = ["review", "projects/work"];
    let first = w.get(&review);
    assert_eq!(first["spent_micros"], 6);
    assert_eq!(first["reserved_micros"], 0);
    args[2] = "b";
    w.call(&args, "More concise please", true);
    w.call(&review, "", false);
    w.get(&policy);
    // Reconfiguring cannot zero previous charges.
    w.call(&review, "", false);
    policy[11] = "100";
    w.get(&policy);
    args[2] = "c";
    w.call(&args, "malformed and concise", true);
    w.call(&review, "", false);
    let status = w.get(&["status"]);
    let id = status["pending"].as_str().unwrap();
    assert_eq!(status["reserved_micros"], 8);
    w.call(&review, "", false);
    w.call(
        &["reconcile", id, "--cost-micros", "4", "--retry"],
        "",
        false,
    );
    w.get(&["reconcile", id, "--cost-micros", "4"]);
    let final_status = w.get(&review);
    assert_eq!(final_status["spent_micros"], 10);
    assert!(final_status["pending"].is_null());
}

#[test]
fn mixed_topics_focus_only_applicable_rules() {
    let w = Owner::create(&["init", "desk", "--apply"]);
    for (topic, app) in [
        ("tone", "desk"),
        ("memory", "desk"),
        ("architecture", "desk"),
        ("updates", "mobile"),
    ] {
        w.call(
            &[
                "set",
                "Projects/work",
                topic,
                "--app",
                app,
                "--except",
                "When the owner asks",
            ],
            "Check the source",
            true,
        );
    }
    let args = [
        START,
        &["--topic", "brain graph and modular design progress"],
    ]
    .concat();
    let result = w.read(&args);
    assert_eq!(
        result["matched_topics"],
        serde_json::json!(["memory", "architecture"])
    );
    assert_eq!(result["preferences"].as_array().unwrap().len(), 3);
    assert_eq!(result["preferences"][1]["except"], "When the owner asks");
    assert_eq!(w.read(START)["matched_topics"], serde_json::json!([]));
    let hidden = w.read(&[&args[..], &["--skip-preferences"]].concat());
    assert_eq!(hidden["preferences"], serde_json::json!([]));
    assert_eq!(hidden["matched_topics"], serde_json::json!([]));
    w.get(&["pause"]);
    assert_eq!(w.read(&args)["matched_topics"], serde_json::json!([]));
}
