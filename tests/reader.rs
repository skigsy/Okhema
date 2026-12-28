// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn run(dir: &Path, args: &[&str], ok: bool) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        ok,
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(if ok { output.stdout } else { output.stderr }).unwrap()
}
fn mcp(dir: &Path, query: Value) -> Value {
    mcp_via(
        dir,
        Command::new(env!("CARGO_BIN_EXE_okhema")).arg("mcp"),
        query,
    )
}
fn mcp_via(dir: &Path, command: &mut Command, query: Value) -> Value {
    let mut proc = command
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(proc.stdin.take().unwrap(),"{}",json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"work_history","arguments":query}})).unwrap();
    let result = proc.wait_with_output().unwrap();
    let data: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(data["result"]["isError"], false, "{data}");
    serde_json::from_str(data["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

fn completed(dir: &Path, folder: &str, id: &str, scope: &str, body: &str) {
    run(
        dir,
        &[
            "work",
            "claim",
            id,
            "author",
            scope,
            "--brief",
            &format!("Project decision {id}"),
        ],
        true,
    );
    fs::write(dir.join(folder).join(format!("{id}.md")), body).unwrap();
    run(dir, &["work", "done", id, "author", "verified"], true);
}
#[test]
fn find_first_of_six_in_both_layouts() {
    for legacy in [true, false] {
        let tmp = tempfile::tempdir().unwrap();
        let folder = if legacy {
            run(
                tmp.path(),
                &["setup", "Studio", "--answers", "{}", "--apply"],
                true,
            );
            "Handoffs"
        } else {
            run(tmp.path(), &["init", "Studio", "--apply"], true);
            "Ikhnos/Handoffs"
        };
        let w = &tmp.path().join("Studio");

        fs::write(
            w.join(".okhema/scope-aliases.json"),
            r#"{"groups":[["Projects/Book","repo/book"]]}"#,
        )
        .unwrap();
        run(w, &["sync-harnesses", "--hermes", "--apply"], true);
        let yaml = fs::read_to_string(w.join(".okhema/harnesses/hermes/mcp.yaml")).unwrap();
        let field = |key: &str| -> Value {
            serde_json::from_str(
                yaml.lines()
                    .find_map(|line| line.trim().strip_prefix(key))
                    .unwrap(),
            )
            .unwrap()
        };
        assert!(
            field("include:")
                .as_array()
                .unwrap()
                .contains(&json!("work_history"))
        );
        let mut hermes = Command::new(field("command:").as_str().unwrap());
        hermes.args(
            field("args:")
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap()),
        );
        for i in 0..6 {
            completed(
                w,
                folder,
                &format!("change{i}"),
                "Projects/Book/notes",
                "Recorded an edit.",
            );
        }
        assert!(
            !run(w, &["brief"], true)
                .split("Recent checkpoints and notes")
                .next()
                .unwrap()
                .contains("change0")
        );
        let rows = mcp_via(
            tmp.path(),
            &mut hermes,
            json!({"scope":"projects/book","query":"decision change0"}),
        );
        assert_eq!(rows["entries"].as_array().unwrap().len(), 1);
        assert_eq!(rows["entries"][0]["id"], "change0");
        assert_eq!(
            rows["entries"][0]["source"],
            format!("{folder}/done/change0.md")
        );
        assert_eq!(rows["entries"][0]["state"], "done");
        assert_eq!(rows["entries"][0]["freshness"], "current");
        let more = mcp(w, json!({"scope":"repo/book","offset":"5"}));
        assert_eq!(more["entries"][0]["id"], "change0");
        assert!(run(w, &["handoff-read", "change0"], true).contains("Recorded an edit"));
        let via_alias = run(w, &["reader", "view", "repo/book", "--json"], true);
        assert!(via_alias.contains("Recorded an edit."));
        run(
            w,
            &[
                "work",
                "claim",
                "mixed",
                "author",
                "Projects/Book",
                "Projects/Elsewhere",
                "--brief",
                "Mixed",
            ],
            true,
        );
        run(
            w,
            &[
                "work",
                "release",
                "mixed",
                "author",
                "Projects/Elsewhere",
                "checked",
            ],
            true,
        );
        for key in ["repo/book", "Projects/Book"] {
            assert_eq!(
                mcp(w, json!({"scope":key,"query":"mixed"}))["entries"],
                json!([])
            );
        }
        run(w, &["work", "cancel", "mixed", "author", "finished"], true);
        run(
            w,
            &[
                "work", "claim", "broad", "author", "Projects", "--brief", "Broad",
            ],
            true,
        );
        assert_eq!(
            mcp(w, json!({"scope":"repo/book","query":"broad"}))["entries"],
            json!([])
        );
        run(w, &["work", "cancel", "broad", "author", "finished"], true);
        fs::write(
            w.join(".okhema/scope-aliases.json"),
            r#"{"groups":[["Projects/Other","repo/book"]]}"#,
        )
        .unwrap();
        assert_eq!(mcp(w, json!({"scope":"repo/book"}))["entries"], json!([]));
        assert_eq!(
            mcp(w, json!({"scope":"Projects/Book"}))["entries"]
                .as_array()
                .unwrap()
                .len(),
            6
        );
    }
}

#[test]
fn actual_notes_and_corrections_are_shared_between_views() {
    let tmp = tempfile::tempdir().unwrap();
    run(tmp.path(), &["init", "Studio", "--apply"], true);
    let w = &tmp.path().join("Studio");
    let project = w.join("Projects/Book");
    fs::create_dir_all(project.join("Drafts")).unwrap();
    fs::write(
        project.join("Drafts/Original.md"),
        "# Original\nRelease the first edition.",
    )
    .unwrap();
    fs::write(project.join("Revisions.md"),format!("# Revised <script>never()</script>\nProposed update.\n{}\nCorrects: [First](Drafts/Original.md)\nSource: job:revision\nBlocked: Hold for corrections.","word ".repeat(4100))).unwrap();
    completed(
        w,
        "Ikhnos/Handoffs",
        "revision",
        "Projects/Book",
        "New decision.\nSupersedes: job:early",
    );
    completed(
        w,
        "Ikhnos/Handoffs",
        "early",
        "Projects/Book/outline",
        "Old decision.",
    );
    completed(
        w,
        "Ikhnos/Handoffs",
        "other",
        "Projects/Bookcase",
        "Not intended.",
    );
    completed(
        w,
        "Ikhnos/Handoffs",
        "hidden",
        "Projects/Book/private",
        "Private project material.",
    );
    let args = &[
        "reader",
        "view",
        "Projects/Book",
        "--note",
        "Revisions.md",
        "--note",
        "Drafts/Original.md",
        "--focus",
        "proposed",
    ];
    let output = run(w, &[&args[..], &["--json"]].concat(), true);
    assert!(!output.contains("Not intended") && !output.contains("Private project material"));
    let edition: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(edition["entries"].as_array().unwrap().len(), 4);
    let links = edition["connections"].as_array().unwrap();
    assert_eq!(links.len(), 3);
    let edge = links.iter().find(|v| v["relation"] == "corrects").unwrap();
    assert_eq!(edge["line"], 4);
    let selected = &edition["entries"][edge["from"].as_u64().unwrap() as usize];
    assert!(
        selected["body"]
            .as_str()
            .unwrap()
            .ends_with("Blocked: Hold for corrections.")
    );
    assert_eq!(selected["revision"].as_str().unwrap().len(), 64);
    assert_eq!(selected["landmarks"][0], json!({"kind":"Match","line":2}));
    assert_eq!(
        selected["landmarks"][1],
        json!({"kind":"Review first","line":6})
    );
    let html = run(w, &[&args[..], &["--html"]].concat(), true);
    assert!(!html.contains("<script>"));
    assert!(html.contains("&lt;script&gt;never()&lt;/script&gt;"));
    assert!(html.contains("supersedes") && html.contains("Hold for corrections."));
    assert!(html.contains(&format!("href=\"#entry-{}\"", edge["to"])));
    assert!(html.contains(selected["revision"].as_str().unwrap()));
    assert!(html.contains("Review first") && html.contains("Line 6"));
    let solo = run(w, &[&args[..], &["--notes-only", "--json"]].concat(), true);
    assert!(!solo.contains("New decision."));
    let solo: Value = serde_json::from_str(&solo).unwrap();
    assert_eq!(solo["connections"].as_array().unwrap().len(), 1);
    fs::write(
        w.join("Ikhnos/Handoffs/done/revision.md"),
        "New draft material.",
    )
    .unwrap();
    let stale = run(w, &[&args[..], &["--json"]].concat(), true);
    assert!(!stale.contains("New draft material.") && !stale.contains("New decision."));
    let stale: Value = serde_json::from_str(&stale).unwrap();
    assert_eq!(stale["connections"].as_array().unwrap().len(), 1);
    let missing = run(
        w,
        &[
            "reader",
            "view",
            "Projects/Book",
            "--note",
            "Revisions.md",
            "--notes-only",
            "--json",
        ],
        true,
    );
    assert!(!missing.contains("Release the first edition."));
    let missing: Value = serde_json::from_str(&missing).unwrap();
    assert_eq!(missing["connections"], json!([]));
}

#[test]
fn reader_stays_inside_explicit_project_boundaries() {
    let tmp = tempfile::tempdir().unwrap();
    run(tmp.path(), &["init", "Studio", "--apply"], true);
    let w = &tmp.path().join("Studio");
    let project = w.join("Projects/Book");
    for folder in [".private", "private", "cache", "target", "nested/.okhema"] {
        fs::create_dir_all(project.join(folder)).unwrap();
        fs::write(project.join(folder).join("note.md"), "Secret").unwrap();
    }
    fs::write(project.join("nested/note.md"), "Secret").unwrap();
    fs::write(project.join("cache/CACHEDIR.TAG"), "cache").unwrap();
    fs::write(w.join("Projects/note.md"), "outside").unwrap();
    fs::hard_link(w.join("Projects/note.md"), project.join("linked.md")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(w.join("Projects/note.md"), project.join("alias.md")).unwrap();
    for note in [
        "../note.md",
        "/note.md",
        ".private/note.md",
        "private/note.md",
        "cache/note.md",
        "target/note.md",
        "linked.md",
        "nested/note.md",
        "alias.md",
    ] {
        run(
            w,
            &["reader", "view", "Projects/Book", "--note", note],
            false,
        );
    }
    run(
        w,
        &[
            "reader",
            "history",
            "Projects/Book",
            "--since",
            "2026-02-30",
        ],
        false,
    );
    run(
        w,
        &[
            "reader",
            "history",
            "Projects/Book",
            "--since",
            "2026-02-01",
            "--until",
            "2026-01-30",
        ],
        false,
    );
    run(
        w,
        &[
            "reader",
            "history",
            "Projects/Book",
            "--since",
            "2026-02-01",
            "--json",
        ],
        true,
    );
    run(
        w,
        &["reader", "view", "Projects/Book", "--notes-only"],
        false,
    );
    run(
        w,
        &[
            "work",
            "claim",
            "both",
            "author",
            "Projects/Book",
            "Projects/Other",
            "--brief",
            "Mixed work",
        ],
        true,
    );
    run(
        w,
        &[
            "work",
            "release",
            "both",
            "author",
            "Projects/Other",
            "checked",
        ],
        true,
    );
    run(w, &["reader", "view", "Projects"], false);
    let page = mcp(w, json!({"scope":"Projects/Book"}));
    assert_eq!(page["entries"], json!([]));
}

#[test]
fn later_hold_invalidates_prior_source_and_connections() {
    let temp = tempfile::tempdir().unwrap();
    run(temp.path(), &["init", "Studio", "--apply"], true);
    let w = &temp.path().join("Studio");
    completed(
        w,
        "Ikhnos/Handoffs",
        "order",
        "Projects/Book",
        "The first order is ready.",
    );
    completed(
        w,
        "Ikhnos/Handoffs",
        "proof",
        "Projects/Book",
        "New proof.\nDepends on: job:order",
    );
    run(
        w,
        &[
            "work",
            "note",
            "order",
            "editor",
            "Hold for revised inventory.",
        ],
        true,
    );
    let output = run(w, &["reader", "view", "Projects/Book", "--json"], true);
    assert!(!output.contains("The first order is ready."));
    let page: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(page["entries"][0]["freshness"], "review_required");
    assert_eq!(page["connections"], json!([]));
}
