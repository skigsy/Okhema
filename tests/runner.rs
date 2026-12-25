// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use serde_json::json;
use std::{
    fs,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

fn command(w: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_okhema"));
    c.current_dir(w);
    c
}
fn cli(w: &Path, args: &[&str], pass: bool) -> String {
    let out = command(w).args(args).output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.success(), pass, "{args:?}: {err}");
    if pass {
        String::from_utf8(out.stdout).unwrap()
    } else {
        err.into_owned()
    }
}
fn workspace() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    let w = t.path();
    cli(w, &["attach", ".", "--apply"], true);
    for name in ["backup", "private", "empty"] {
        cli(w, &["register", name, "ops", "inspect"], true);
    }
    cli(w, &["observe", "private", "ok", "not-for-this-task"], true);
    cli(w, &["observe", "backup", "failed", "disk full"], true);
    t
}
#[test]
fn contention_does_not_create_a_handoff_or_a_waiting_job() {
    let temp = workspace();
    let w = temp.path();
    cli(
        w,
        &[
            "work", "claim", "other", "native", "Handoffs", "--brief", "guard",
        ],
        true,
    );
    cli(
        w,
        &[
            "run",
            "busy",
            "why",
            "--provider",
            "receipt",
            "--system",
            "backup",
        ],
        false,
    );
    assert!(!w.join("Handoffs/busy.md").exists());
    cli(w, &["work", "show", "busy"], false);
    cli(
        w,
        &["work", "check", "other", "native", "Handoffs/busy.md"],
        true,
    );
}
#[test]
fn stale_evidence_remains_unconfirmed() {
    let temp = workspace();
    let w = temp.path();
    fs::write(
        w.join("old.json"),
        r#"[{"id":"empty","state":"ok","evidence":"old receipt","at":1}]"#,
    )
    .unwrap();
    cli(w, &["observe", "--batch", "old.json"], true);
    cli(
        w,
        &[
            "run",
            "old",
            "why",
            "--provider",
            "receipt",
            "--system",
            "empty",
        ],
        true,
    );
    let saved = cli(w, &["handoff-read", "old"], true);
    assert!(saved.contains("old receipt") && saved.contains("unconfirmed"));
}
#[test]
fn offline_receipt_and_unknown_are_distinct() {
    let t = workspace();
    let w = t.path();
    cli(w, &["run", "audit", "why", "--system", "backup"], false);
    assert!(!w.join("Handoffs/audit.md").exists());
    cli(
        w,
        &[
            "run",
            "audit",
            "why",
            "--system",
            "backup",
            "--provider",
            "receipt",
        ],
        true,
    );
    let report = cli(w, &["handoff-read", "audit"], true);
    assert!(
        report.contains("disk full")
            && report.contains("observation #")
            && report.contains("failed")
            && !report.contains("not-for-this-task"),
        "{report}"
    );
    assert!(cli(w, &["work", "show", "audit"], true).contains("done"));
    cli(
        w,
        &[
            "run",
            "audit",
            "duplicate",
            "--system",
            "backup",
            "--provider",
            "receipt",
        ],
        false,
    );
    cli(
        w,
        &[
            "run",
            "missing",
            "why",
            "--system",
            "empty",
            "--provider",
            "receipt",
        ],
        true,
    );
    assert!(cli(w, &["handoff-read", "missing"], true).contains("unconfirmed"));
    cli(
        w,
        &[
            "work",
            "claim",
            "live",
            "t3",
            "Projects/site",
            "--brief",
            "current",
        ],
        true,
    );
    cli(
        w,
        &[
            "run",
            "live",
            "collision",
            "--system",
            "backup",
            "--provider",
            "receipt",
        ],
        false,
    );
    cli(w, &["work", "check", "live", "t3", "Projects/site"], true);
}

fn provider(w: &Path, mode: &str) -> String {
    let file = w.join("provider.py");
    if !file.exists() {
        fs::write(
            &file,
            r#"import sys,json,pathlib,time,os
here=pathlib.Path(__file__).parent
r=json.load(sys.stdin)
assert 'not-for-this-task' not in str(r)
assert 'OKHEMA_CANARY' not in os.environ
if sys.argv[1]=='soul':assert r['soul']=='Use short sentences.'
else:assert 'soul' not in r
mode=sys.argv[1]
if mode=='bad':
    print(json.dumps({'tool':'latest_observation','system':'private'}))
elif mode=='history' and r['receipt'] is not None:
    if 'history' not in r:print(json.dumps(dict(tool='history',system='backup')))
    else:
        assert len(r['history'])==2
        print(json.dumps(dict(answer='Check the second sample.')))
elif mode=='race' and r['receipt'] is not None:
    (here/'ready').touch()
    for _ in range(500):
        if (here/'finish').exists():break
        time.sleep(.01)
    print(json.dumps(dict(answer='Outdated answer.')))
elif mode=='sleep':
    (here/'started').touch()
    for _ in range(600):
        if (here/'stop-provider').exists():
            (here/'provider-stopped').touch()
            sys.exit(0)
        time.sleep(.025)
elif mode=='loop':
    print(json.dumps({'tool':'latest_observation','system':'backup'}))
elif mode=='partial':
    print('{')
elif mode=='answer':
    print(json.dumps({'answer':'invented delivery'}))
elif r['receipt'] is None:
    print(json.dumps({'tool':'latest_observation','system':'backup'}))
else:
    assert r['receipt']['evidence']=='disk full'
    print(json.dumps({'answer':'Inspect storage.'}))
"#,
        )
        .unwrap();
    }
    let py = if cfg!(windows) { "python" } else { "python3" };
    let exe = Command::new(py)
        .args(["-I", "-B", "-c", "import sys;print(sys.executable)"])
        .output()
        .unwrap();
    let command = json!([
        fs::canonicalize(String::from_utf8(exe.stdout).unwrap().trim()).unwrap(),
        "-I",
        "-B",
        file,
        mode
    ]);
    let config = w.join(".okhema/config.json");
    let mut plan: serde_json::Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
    plan["plugins"] = json!([{"id":"sample","version":1,"kind":"model","command":command,"share_soul":mode=="soul"}]);
    fs::write(config, plan.to_string()).unwrap();
    let manifest: serde_json::Value =
        serde_json::from_str(&cli(w, &["plugin", "plan"], true)).unwrap();
    cli(
        w,
        &["plugin", "approve", manifest["digest"].as_str().unwrap()],
        true,
    );
    "sample".to_string()
}

#[test]
fn provider_is_scoped_bounded_and_explicitly_resumable() {
    let t = workspace();
    let w = t.path();
    for mode in ["bad", "partial", "loop", "answer"] {
        let p = provider(w, mode);
        cli(
            w,
            &["run", mode, "why", "--system", "backup", "--provider", &p],
            false,
        );
        let report = cli(w, &["handoff-read", mode], true);
        assert!(!report.contains("invented delivery") && !report.contains("not-for-this-task"));
        cli(w, &["resume", mode, "--provider", "receipt"], false);
        cli(
            w,
            &["resume", mode, "--provider", "receipt", "--retry"],
            true,
        );
        assert!(cli(w, &["handoff-read", mode], true).contains("disk full"));
    }
    let p = provider(w, "normal");
    let result = command(w)
        .env("OKHEMA_CANARY", "private")
        .args([
            "run",
            "check",
            "why",
            "--system",
            "backup",
            "--provider",
            &p,
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result.stderr);
    assert!(cli(w, &["handoff-read", "check"], true).contains("Inspect storage."));
}
#[test]
fn cancel_timeout_and_crash_do_not_replay() {
    let t = workspace();
    let w = t.path();
    let slow = provider(w, "sleep");
    for name in ["cancelled", "timeout", "crash"] {
        let start = Instant::now();
        let mut task = command(w)
            .args([
                "run",
                name,
                "why",
                "--system",
                "backup",
                "--provider",
                &slow,
                "--timeout",
                if name == "timeout" { "2" } else { "8" },
            ])
            .spawn()
            .unwrap();
        while !w.join("started").exists() {
            assert!(start.elapsed() < Duration::from_secs(5) && task.try_wait().unwrap().is_none());
            std::thread::sleep(Duration::from_millis(25));
        }
        if name == "cancelled" {
            cli(
                w,
                &["app", "bind", name, "okhema-runner", "--app", "mock"],
                false,
            );
            cli(
                w,
                &["resume", name, "--provider", "receipt", "--retry"],
                false,
            );
            cli(w, &["cancel", name], true);
        }
        if name == "crash" {
            task.kill().unwrap();
        }
        assert!(!task.wait().unwrap().success());
        assert!(start.elapsed() < Duration::from_secs(7));
        fs::remove_file(w.join("started")).unwrap();
        cli(w, &["resume", name, "--provider", "receipt"], false);
        let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
        db.execute("UPDATE jobs SET deadline=1 WHERE id=?", [name])
            .unwrap();
        cli(
            w,
            &["resume", name, "--provider", "receipt", "--retry"],
            false,
        );
        if name == "crash" {
            cli(
                w,
                &[
                    "resume",
                    name,
                    "--provider",
                    "receipt",
                    "--retry",
                    "--renew",
                ],
                false,
            );
            fs::write(w.join("stop-provider"), "stop").unwrap();
            while !cfg!(windows) && !w.join("provider-stopped").exists() {
                assert!(start.elapsed() < Duration::from_secs(8));
                std::thread::sleep(Duration::from_millis(25));
            }
            cli(
                w,
                &[
                    "resume",
                    name,
                    "--provider",
                    "receipt",
                    "--retry",
                    "--writer-stopped",
                    "--renew",
                ],
                true,
            );
        } else {
            cli(
                w,
                &[
                    "resume",
                    name,
                    "--provider",
                    "receipt",
                    "--retry",
                    "--renew",
                ],
                true,
            );
        }
        assert!(cli(w, &["handoff-read", name], true).contains("disk full"));
    }
}
#[test]
fn crash_transfer_requires_stop_and_retires_runner() {
    let t = workspace();
    let w = t.path();
    let slow = provider(w, "sleep");
    let mut child = command(w)
        .args([
            "run",
            "lost",
            "why",
            "--system",
            "backup",
            "--provider",
            &slow,
        ])
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !w.join("started").exists() {
        assert!(start.elapsed().as_secs() < 6);
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    fs::write(w.join("stop-provider"), "stop").unwrap();
    let mut args = vec![
        "work",
        "transfer",
        "lost",
        "okhema-runner",
        "new",
        "reviewed",
    ];
    cli(w, &args, false);
    args.push("--writer-stopped");
    cli(w, &args, true);
    let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    assert_eq!(
        db.query_row("SELECT phase FROM agent_runs WHERE job='lost'", [], |r| {
            r.get::<_, String>(0)
        })
        .unwrap(),
        "cancelled"
    );
    cli(
        w,
        &["work", "check", "lost", "new", "Handoffs/lost.md"],
        true,
    );
}
#[test]
fn soul_is_explicit_and_adapter_changes_revoke_trust() {
    let t = workspace();
    let w = t.path();
    fs::write(w.join("SOUL.md"), "Use short sentences.").unwrap();
    for mode in ["soul", "normal"] {
        let p = provider(w, mode);
        cli(
            w,
            &["run", mode, "why", "--system", "backup", "--provider", &p],
            true,
        );
        assert!(!cli(w, &["handoff-read", mode], true).contains("Use short sentences."));
    }
    fs::write(w.join("provider.py"), "raise Exception('changed')").unwrap();
    assert!(
        cli(
            w,
            &[
                "run",
                "blocked",
                "why",
                "--system",
                "backup",
                "--provider",
                "sample"
            ],
            false
        )
        .contains("approved")
    );
    assert!(!w.join("Handoffs/blocked.md").exists());
}
#[test]
fn assessment_can_report_failure_with_proof_required() {
    let t = workspace();
    let w = t.path();
    fs::write(
        w.join(".okhema/config.json"),
        r#"{"work":{"backend":"local","require_verify":true}}"#,
    )
    .unwrap();
    cli(
        w,
        &[
            "run",
            "audit",
            "why",
            "--system",
            "backup",
            "--provider",
            "receipt",
        ],
        true,
    );
    assert!(cli(w, &["work", "show", "audit"], true).contains("done"));
    assert!(cli(w, &["handoff-read", "audit"], true).contains("disk full"));
}
#[test]
fn history_is_limited_to_selected_system() {
    let t = workspace();
    let w = t.path();
    cli(w, &["observe", "backup", "failed", "second sample"], true);
    let p = provider(w, "history");
    cli(
        w,
        &[
            "run",
            "explain",
            "why",
            "--system",
            "backup",
            "--provider",
            &p,
        ],
        true,
    );
    let report = cli(w, &["handoff-read", "explain"], true);
    assert!(report.contains("Check the second sample.") && report.contains("observation #"));
}
#[test]
fn superseded_observation_blocks_closure() {
    let t = workspace();
    let w = t.path();
    let p = provider(w, "race");
    let mut task = command(w)
        .args(["run", "race", "why", "--system", "backup", "--provider", &p])
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !w.join("ready").exists() {
        assert!(start.elapsed().as_secs() < 8);
        std::thread::sleep(Duration::from_millis(20));
    }
    cli(w, &["observe", "backup", "ok", "new receipt"], true);
    fs::write(w.join("finish"), "done").unwrap();
    assert!(!task.wait().unwrap().success());
    assert!(!cli(w, &["handoff-read", "race"], true).contains("Outdated"));
    cli(
        w,
        &["resume", "race", "--provider", "receipt", "--retry"],
        true,
    );
    assert!(cli(w, &["handoff-read", "race"], true).contains("new receipt"));
}
#[test]
fn recheck_archive_collision_preserves_answer() {
    let t = workspace();
    let w = t.path();
    fs::create_dir_all(w.join("Handoffs/done")).unwrap();
    let target = w.join("Handoffs/done/audit.md");
    fs::write(&target, "another answer").unwrap();
    let p = provider(w, "normal");
    cli(
        w,
        &[
            "run",
            "audit",
            "why",
            "--system",
            "backup",
            "--provider",
            &p,
        ],
        false,
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), "another answer");
    fs::remove_file(target).unwrap();
    cli(
        w,
        &["resume", "audit", "--retry", "--provider", "receipt"],
        true,
    );
    assert!(cli(w, &["handoff-read", "audit"], true).contains("Inspect storage."));
}
#[test]
fn recheck_expired_paused_assessment() {
    let t = workspace();
    let w = t.path();
    let p = provider(w, "bad");
    cli(
        w,
        &[
            "run",
            "pause",
            "why",
            "--system",
            "backup",
            "--provider",
            &p,
        ],
        false,
    );
    let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    db.execute("UPDATE jobs SET deadline=1 WHERE id='pause'", [])
        .unwrap();
    cli(
        w,
        &["resume", "pause", "--retry", "--provider", "receipt"],
        false,
    );
    cli(
        w,
        &[
            "resume",
            "pause",
            "--retry",
            "--renew",
            "--provider",
            "receipt",
        ],
        true,
    );
}
