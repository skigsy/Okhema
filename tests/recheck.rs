// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn call(w: &Path, args: &[&str], stdin: &str, success: bool) -> String {
    let mut p = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .args(args)
        .current_dir(w)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if !stdin.is_empty() {
        let _ = p.stdin.take().unwrap().write_all(stdin.as_bytes());
    }
    let o = p.wait_with_output().unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    assert_eq!(o.status.success(), success, "{args:?}: {err}");
    if success {
        String::from_utf8(o.stdout).unwrap()
    } else {
        err
    }
}

fn ok(w: &Path, args: &[&str]) -> String {
    call(w, args, "", true)
}

fn fail(w: &Path, args: &[&str]) -> String {
    call(w, args, "", false)
}

fn python_exe() -> PathBuf {
    let cmd = Command::new(if cfg!(windows) { "python" } else { "python3" })
        .args(["-I", "-c", "import sys;print(sys.executable)"])
        .output()
        .unwrap();
    assert!(cmd.status.success());
    fs::canonicalize(String::from_utf8(cmd.stdout).unwrap().trim()).unwrap()
}

fn register_plugin(w: &Path, id: &str, script_name: &str, script_body: &str) {
    let script = w.join(script_name);
    fs::write(&script, script_body).unwrap();
    let exe = python_exe();
    let file = w.join(".okhema/config.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let list = config["plugins"].as_array_mut();
    let entry = json!({"id":id,"version":1,"kind":"app","command":[exe,"-I","-B",script]});
    if let Some(arr) = list {
        arr.push(entry);
    } else {
        config["plugins"] = json!([entry]);
    }
    fs::write(&file, config.to_string()).unwrap();
    let plan: Value = serde_json::from_str(&ok(w, &["plugin", "plan"])).unwrap();
    ok(w, &["plugin", "approve", plan["digest"].as_str().unwrap()]);
}

fn t3(id: &str, status: &str, pending: u32, seq: Option<i64>) -> Value {
    let mut v = json!({
        "environmentId": "lab",
        "thread": {
            "threadId": format!("thread:project:p:{id}"),
            "projectId": "p",
            "latestRunId": format!("run-{id}"),
            "status": status,
            "pendingRequestCount": pending,
            "pendingBackgroundTasks": []
        }
    });
    if let Some(s) = seq {
        v["sequence"] = json!(s);
    }
    v
}

#[test]
fn unpinned_or_unsequenced_terminal_cannot_clear_pending() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Lab", "--apply"]);
    let w = &tmp.path().join("Lab");
    ok(
        w,
        &[
            "work",
            "claim",
            "a",
            "alice",
            "Projects/a",
            "--brief",
            "lab",
        ],
    );
    call(
        w,
        &["app", "bind", "a", "alice", "--app", "t3"],
        &t3("a", "interrupted", 1, None).to_string(),
        true,
    );
    ok(w, &["work", "checkpoint", "a", "alice", "saved"]);
    // Stale unpinned terminal projection must NOT clear pending > 0.
    let err = call(
        w,
        &["app", "refresh", "a", "alice", "1", "1"],
        &t3("a", "interrupted", 0, None).to_string(),
        false,
    );
    assert!(err.contains("pending"), "{err}");
    let shown: Value = serde_json::from_str(&ok(w, &["app", "show", "a"])).unwrap();
    assert_eq!(shown["pending"], 1);
    assert_eq!(shown["stopped"], false);

    // Pinned observer must supply a monotonic sequence from bind onward.
    register_plugin(
        w,
        "t3",
        "obs.py",
        r#"import json,sys
q=json.load(sys.stdin)
assert q["op"]=="app.observe"
print(json.dumps({"v":1,"ok":True,"id":q["id"],"result":q["input"]["locator"]}))
"#,
    );
    ok(
        w,
        &["work", "claim", "b", "bob", "Projects/b", "--brief", "lab"],
    );
    call(
        w,
        &["app", "bind", "b", "bob", "--app", "t3"],
        &t3("b", "running", 1, None).to_string(),
        false,
    );
    call(
        w,
        &["app", "bind", "b", "bob", "--app", "t3"],
        &t3("b", "running", 1, Some(1)).to_string(),
        true,
    );
    // Clearing pending requires strictly increasing sequence.
    call(
        w,
        &["app", "refresh", "b", "bob", "1", "1"],
        &t3("b", "running", 0, Some(1)).to_string(),
        false,
    );
    call(
        w,
        &["app", "refresh", "b", "bob", "1", "1"],
        &t3("b", "running", 0, Some(2)).to_string(),
        true,
    );
    ok(w, &["work", "check", "b", "bob", "Projects/b"]);
    call(
        w,
        &["app", "refresh", "b", "bob", "1", "2"],
        &t3("b", "completed", 0, Some(3)).to_string(),
        true,
    );
    let b_shown: Value = serde_json::from_str(&ok(w, &["app", "show", "b"])).unwrap();
    assert_eq!(b_shown["stopped"], true);
}

#[test]
fn parallel_external_dispatch_holds_launch_lock_until_bound() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Lab", "--apply"]);
    let w = &tmp.path().join("Lab");
    ok(w, &["register", "slow", "ops", "fix"]);
    ok(w, &["register", "fast", "ops", "fix"]);
    let fast_info = w.join("fast-launched.json");
    let bridge = w.join("bridge.py");
    let exe = python_exe();
    fs::write(
        &bridge,
        format!(
            r#"import json, pathlib, sys, time
req = json.loads(sys.argv[1])
op = req["op"]
if op == "launch":
    if req["source"] == "slow":
        time.sleep(1.5)
    else:
        pathlib.Path({fast_info:?}).write_text(json.dumps({{"job": req["job"], "owner": req["owner"], "scope": req["scope"]}}))
    print(json.dumps({{"request": req["request"], "thread": "th-" + req["source"], "run": "run-1"}}))
elif op == "read":
    print(json.dumps({{"request": req["request"], "thread": req["thread"], "run": req["run"], "state": "running", "owned": True, "pending": False}}))
"#,
            fast_info = fast_info.to_string_lossy(),
        ),
    )
    .unwrap();
    let cfg_path = w.join(".okhema/config.json");
    let mut cfg: Value = serde_json::from_slice(&fs::read(&cfg_path).unwrap()).unwrap();
    cfg["apps"] = json!(["t3"]);
    cfg["automation"] = json!({
        "local_workers": false,
        "parallel": 2,
        "bridge": [exe, "-I", "-B", bridge],
        "routes": [
            {"id": "r-slow", "event": "failure", "source": "slow", "scope": "Projects/slow", "task": "fix slow", "app": "t3", "automatic": true},
            {"id": "r-fast", "event": "failure", "source": "fast", "scope": "Projects/fast", "task": "fix fast", "app": "t3", "automatic": true}
        ]
    });
    fs::write(&cfg_path, cfg.to_string()).unwrap();
    let plan = ok(w, &["automation", "plan"]);
    ok(
        w,
        &[
            "automation",
            "approve",
            plan.split_whitespace().last().unwrap(),
        ],
    );
    ok(w, &["observe", "slow", "failed", "down"]);
    ok(w, &["observe", "fast", "failed", "down"]);
    let w_clone = w.to_path_buf();
    let info_clone = fast_info.clone();
    let probe = std::thread::spawn(move || {
        for _ in 0..80 {
            if info_clone.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        // Wait 200ms so the fast bridge process has exited while slow is still sleeping (~1.5s).
        std::thread::sleep(std::time::Duration::from_millis(200));
        let data: Value = serde_json::from_slice(&fs::read(&info_clone).unwrap()).unwrap();
        let job = data["job"].as_str().unwrap();
        let owner = data["owner"].as_str().unwrap();
        let scope = data["scope"].as_str().unwrap();
        ok(&w_clone, &["work", "check", job, owner, scope])
    });
    ok(w, &["run-checks"]);
    let checked = probe.join().unwrap();
    assert!(checked.contains("active"), "{checked}");
}

#[test]
fn import_handoffs_rejects_case_collision_and_external_backend() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Lab", "--apply"]);
    let w = &tmp.path().join("Lab");
    ok(
        w,
        &[
            "work",
            "claim",
            "web",
            "alice",
            "Projects/web",
            "--brief",
            "web",
        ],
    );
    fs::write(w.join("Ikhnos/Handoffs/web.md"), "# Web\n\nActive work.\n").unwrap();
    ok(w, &["work", "done", "web", "alice", "verified"]);

    // Case-colliding external handoff must fail closed without inserting duplicate row.
    let ext = tmp.path().join("ext");
    fs::create_dir_all(&ext).unwrap();
    fs::write(ext.join("WEB.md"), "# Web\n\nActive work.\n").unwrap();
    let err = fail(w, &["import-handoffs", ext.to_str().unwrap()]);
    assert!(err.contains("conflict"), "{err}");
    let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    let count: i64 = db
        .query_row("SELECT count(*) FROM jobs", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);

    // Backend::Command workspace must refuse import-handoffs.
    ok(tmp.path(), &["setup", "ExtWs", "--apply"]);
    let ext_w = &tmp.path().join("ExtWs");
    let mock = tmp.path().join("mock.py");
    fs::write(
        &mock,
        "import json,sys\nsys.stdin.readline()\nprint(json.dumps({'ok':True,'output':'ok'}))\n",
    )
    .unwrap();
    let cfg_path = ext_w.join(".okhema/config.json");
    let mut cfg: Value = serde_json::from_slice(&fs::read(&cfg_path).unwrap()).unwrap();
    cfg["work"] = json!({"backend": "command", "command": [python_exe(), "-I", "-B", mock]});
    fs::write(&cfg_path, cfg.to_string()).unwrap();
    let plan: Value = serde_json::from_str(&ok(ext_w, &["plugin", "plan"])).unwrap();
    ok(
        ext_w,
        &["plugin", "approve", plan["digest"].as_str().unwrap()],
    );
    let err = fail(ext_w, &["import-handoffs", ext.to_str().unwrap()]);
    assert!(err.contains("local work ledger"), "{err}");
    let ext_db = rusqlite::Connection::open(ext_w.join(".okhema/state.sqlite")).unwrap();
    let ext_count: i64 = ext_db
        .query_row("SELECT count(*) FROM jobs", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ext_count, 0);
}

#[test]
fn app_next_enforces_monotonic_native_seq() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Lab", "--apply"]);
    let w = &tmp.path().join("Lab");
    ok(
        w,
        &[
            "work",
            "claim",
            "a",
            "alice",
            "Projects/a",
            "--brief",
            "lab",
        ],
    );
    call(
        w,
        &["app", "bind", "a", "alice", "--app", "t3"],
        &t3("a", "running", 0, Some(10)).to_string(),
        true,
    );
    call(
        w,
        &["app", "refresh", "a", "alice", "1", "1"],
        &t3("a", "completed", 0, Some(12)).to_string(),
        true,
    );
    let mut stale = t3("a", "running", 0, Some(5));
    stale["thread"]["latestRunId"] = json!("run-0");
    let err = call(
        w,
        &["app", "next", "a", "alice", "1", "2"],
        &stale.to_string(),
        false,
    );
    assert!(err.contains("stale native sequence"), "{err}");

    let mut missing_seq = t3("a", "running", 0, None);
    missing_seq["thread"]["latestRunId"] = json!("run-0");
    let err = call(
        w,
        &["app", "next", "a", "alice", "1", "2"],
        &missing_seq.to_string(),
        false,
    );
    assert!(err.contains("stale native sequence"), "{err}");

    let mut fresh = t3("a", "running", 0, Some(13));
    fresh["thread"]["latestRunId"] = json!("run-2");
    call(
        w,
        &["app", "next", "a", "alice", "1", "2"],
        &fresh.to_string(),
        true,
    );
}

#[test]
fn t3_readback_validates_statuses_and_propagates_task_terminal() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Lab", "--apply"]);
    let w = &tmp.path().join("Lab");
    ok(
        w,
        &[
            "work",
            "claim",
            "a",
            "alice",
            "Projects/a",
            "--brief",
            "lab",
        ],
    );
    // Unknown thread status must fail.
    call(
        w,
        &["app", "bind", "a", "alice", "--app", "t3"],
        &t3("a", "error", 0, None).to_string(),
        false,
    );
    // Delegated task terminal mismatch sets terminal=true so running replay is blocked.
    let mut running = t3("a", "running", 0, None);
    running["thread"]["threadId"] = json!("thread:delegated-task:a");
    running["task"] = json!({
        "childThreadId": "thread:delegated-task:a",
        "childRunId": "run-a",
        "status": "running",
        "workState": "working",
        "latestTerminalRunId": null,
        "hasPendingChildRuns": false,
        "hasPendingQuestion": false,
        "pendingApproval": null
    });
    call(
        w,
        &["app", "bind", "a", "alice", "--app", "t3"],
        &running.to_string(),
        true,
    );

    let mut bad_work_state = running.clone();
    bad_work_state["task"]["workState"] = json!("paused");
    call(
        w,
        &["app", "refresh", "a", "alice", "1", "1"],
        &bad_work_state.to_string(),
        false,
    );

    let mut task_interrupted = running.clone();
    task_interrupted["task"]["status"] = json!("interrupted");
    task_interrupted["task"]["workState"] = json!("result_available");
    task_interrupted["task"]["latestTerminalRunId"] = json!("run-a");
    call(
        w,
        &["app", "refresh", "a", "alice", "1", "1"],
        &task_interrupted.to_string(),
        true,
    );
    // Replaying running/working must be rejected because terminal became true.
    call(
        w,
        &["app", "refresh", "a", "alice", "1", "2"],
        &running.to_string(),
        false,
    );
}

#[test]
fn work_checkpoint_does_not_renew_disabled_app_or_expired_dispatch() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Lab", "--apply"]);
    let w = &tmp.path().join("Lab");
    register_plugin(
        w,
        "sample",
        "sample.py",
        r#"import json,sys
q=json.load(sys.stdin)
print(json.dumps({"v":1,"ok":True,"id":q["id"],"result":q["input"]["locator"]}))
"#,
    );
    ok(
        w,
        &[
            "work",
            "claim",
            "a",
            "alice",
            "Projects/a",
            "--brief",
            "lab",
        ],
    );
    call(
        w,
        &["app", "bind", "a", "alice", "--app", "sample"],
        &json!({"session":"s1","run":"r1","state":"busy","sequence":1}).to_string(),
        true,
    );
    ok(w, &["plugin", "disable"]);
    let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    let short_deadline: i64 = db
        .query_row("SELECT unixepoch() + 60", [], |r| r.get(0))
        .unwrap();
    db.execute("UPDATE jobs SET deadline=? WHERE id='a'", [short_deadline])
        .unwrap();
    ok(w, &["work", "checkpoint", "a", "alice", "disabled-check"]);
    let after: i64 = db
        .query_row("SELECT deadline FROM jobs WHERE id='a'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        after, short_deadline,
        "disabled app checkpoint extended deadline"
    );

    // Expired uncertain dispatch must NOT be revived by work checkpoint.
    ok(
        w,
        &[
            "work",
            "claim",
            "d1",
            "d1",
            "Projects/d1",
            "--brief",
            "disp",
        ],
    );
    db.execute(
        "INSERT INTO signals(id,kind,source) VALUES(1,'failure','svc')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO dispatches(signal,route,job,policy,state) VALUES(1,'r1','d1','p1','uncertain')",
        [],
    )
    .unwrap();
    db.execute("UPDATE jobs SET deadline=1 WHERE id='d1'", [])
        .unwrap();
    ok(w, &["work", "checkpoint", "d1", "d1", "expired-disp"]);
    let d_after: i64 = db
        .query_row("SELECT deadline FROM jobs WHERE id='d1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(d_after, 1, "expired dispatch checkpoint extended deadline");
}

#[test]
fn thin_client_forward_preserves_dash_c_arguments() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Host", "--apply"]);
    ok(tmp.path(), &["setup", "Client", "--apply"]);
    let host = &tmp.path().join("Host");
    let client = &tmp.path().join("Client");
    let bridge = client.join("bridge.py");
    fs::write(
        &bridge,
        r#"import sys,json,subprocess
req=json.load(sys.stdin)
a=req["input"]
o=subprocess.run([sys.argv[1],*a["args"]],input=a["stdin"],text=True,cwd=sys.argv[2],capture_output=True)
print(json.dumps(dict(v=1,id=req["id"],ok=o.returncode==0,result=dict(output=o.stdout,workspace=sys.argv[3]))))
"#,
    )
    .unwrap();
    let cfg_path = client.join(".okhema/config.json");
    let mut cfg: Value = serde_json::from_slice(&fs::read(&cfg_path).unwrap()).unwrap();
    cfg["work"] = json!({
        "backend": "host",
        "workspace": "studio",
        "command": [python_exe(), "-I", "-B", bridge, env!("CARGO_BIN_EXE_okhema"), host, "studio"]
    });
    fs::write(&cfg_path, cfg.to_string()).unwrap();
    let plan: Value = serde_json::from_str(&ok(client, &["plugin", "plan"])).unwrap();
    ok(
        client,
        &["plugin", "approve", plan["digest"].as_str().unwrap()],
    );

    ok(
        client,
        &[
            "work",
            "claim",
            "j1",
            "alice",
            "Projects/j1",
            "--brief=-Check brief",
        ],
    );
    // Without -C: "-Check note" and "-Check passed" after -- must NOT be stripped.
    ok(
        client,
        &["work", "note", "j1", "alice", "--", "-Check note"],
    );
    // With -C before subcommand: only the real -C <client> is stripped, leaving "--brief=-Check2" intact.
    ok(
        tmp.path(),
        &[
            "-C",
            client.to_str().unwrap(),
            "work",
            "claim",
            "j2",
            "alice",
            "Projects/j2",
            "--brief=-Check2",
        ],
    );
    fs::write(
        host.join("Ikhnos/Handoffs/j1.md"),
        "# J1\n\nVerified finished.\n",
    )
    .unwrap();
    ok(
        client,
        &["work", "done", "j1", "alice", "--", "-Check passed"],
    );
    let shown1 = ok(host, &["work", "show", "j1"]);
    assert!(
        shown1.contains("-Check brief")
            && shown1.contains("-Check note")
            && shown1.contains("-Check passed"),
        "{shown1}"
    );
    let shown2 = ok(host, &["work", "show", "j2"]);
    assert!(shown2.contains("-Check2"), "{shown2}");
}

#[test]
fn host_authority_blocks_unresolved_dispatches_and_filters_mcp_and_blueprint() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Host", "--apply"]);
    ok(tmp.path(), &["setup", "Client", "--apply"]);
    let host = &tmp.path().join("Host");
    let client = &tmp.path().join("Client");
    let bridge = client.join("bridge.py");
    fs::write(
        &bridge,
        r#"import sys,json,subprocess
req=json.load(sys.stdin)
a=req["input"]
o=subprocess.run([sys.argv[1],*a["args"]],input=a["stdin"],text=True,cwd=sys.argv[2],capture_output=True)
print(json.dumps(dict(v=1,id=req["id"],ok=o.returncode==0,result=dict(output=o.stdout,workspace=sys.argv[3]))))
"#,
    )
    .unwrap();
    let cfg_path = client.join(".okhema/config.json");
    let mut cfg: Value = serde_json::from_slice(&fs::read(&cfg_path).unwrap()).unwrap();
    cfg["work"] = json!({
        "backend": "host",
        "workspace": "studio",
        "command": [python_exe(), "-I", "-B", bridge, env!("CARGO_BIN_EXE_okhema"), host, "studio"]
    });
    fs::write(&cfg_path, cfg.to_string()).unwrap();

    // Unresolved held dispatch blocks switching authority to host.
    let db = rusqlite::Connection::open(client.join(".okhema/state.sqlite")).unwrap();
    db.execute(
        "INSERT INTO signals(id,kind,source) VALUES(1,'failure','svc')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO dispatches(signal,route,job,policy,state) VALUES(1,'r1','old-d','p1','held')",
        [],
    )
    .unwrap();
    let plan: Value = serde_json::from_str(&ok(client, &["plugin", "plan"])).unwrap();
    let err = fail(
        client,
        &["plugin", "approve", plan["digest"].as_str().unwrap()],
    );
    assert!(err.contains("dispatch"), "{err}");

    // Clear the held dispatch and approve.
    db.execute(
        "UPDATE dispatches SET state='retired' WHERE job='old-d'",
        [],
    )
    .unwrap();
    ok(
        client,
        &["plugin", "approve", plan["digest"].as_str().unwrap()],
    );

    // Forward only the ledger query. Never open project notes via host adapters.
    ok(
        host,
        &["work", "claim", "old", "me", "book", "--brief", "Cover"],
    );
    let page = ok(client, &["reader", "history", "book", "--json"]);
    let page: Value = serde_json::from_str(&page).unwrap();
    assert_eq!(page["entries"][0]["id"], "old");
    assert!(fail(client, &["reader", "view", "book"]).contains("thin client"));

    // Blueprint must refuse on host thin client.
    let bp_err = fail(client, &["blueprint", "check", "."]);
    assert!(bp_err.contains("thin client"), "{bp_err}");

    // MCP on host thin client must not advertise blocked blueprint/automation/review/dispatch tools.
    let req = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}).to_string() + "\n";
    let out = call(client, &["mcp", "--allow-dispatch"], &req, true);
    let listed: Value = serde_json::from_str(out.trim()).unwrap();
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    for forbidden in [
        "blueprint_links",
        "blueprint_check",
        "blueprint_audit",
        "automation_events",
        "agent_threads",
        "weekly_review",
        "agent_routes",
        "agent_dispatch",
    ] {
        assert!(
            !names.contains(&forbidden),
            "host thin MCP advertised {forbidden}: {names:?}"
        );
    }
}

#[test]
fn permissions_rejects_attached_inline_code_flags() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Lab", "--apply"]);
    let w = &tmp.path().join("Lab");
    let dummy = w.join("dummy.txt");
    fs::write(&dummy, "dummy").unwrap();
    let exe = python_exe();
    let cfg_path = w.join(".okhema/config.json");
    for flag in [
        "-cprint(1)",
        "-Icprint(1)",
        "-mhttp.server",
        "-e1",
        "-p1",
        "--eval=1",
    ] {
        let mut cfg: Value = serde_json::from_slice(&fs::read(&cfg_path).unwrap()).unwrap();
        cfg["plugins"] = json!([{
            "id": "bad",
            "kind": "app",
            "version": 1,
            "command": [exe, flag, dummy]
        }]);
        fs::write(&cfg_path, cfg.to_string()).unwrap();
        let err = fail(w, &["plugin", "plan"]);
        assert!(
            err.contains("inline code"),
            "flag {flag} should fail: {err}"
        );
    }
}

#[test]
fn run_checks_scrubs_env() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), &["setup", "Lab", "--apply"]);
    let w = &tmp.path().join("Lab");
    let checker = w.join("check_env.py");
    fs::write(
        &checker,
        "import os, sys\nsys.exit(1 if 'OKHEMA_SECRET_LEAK' in os.environ else 0)\n",
    )
    .unwrap();
    let cmd_json = json!([python_exe(), "-I", "-B", checker]).to_string();
    ok(
        w,
        &["register", "svc", "ops", "fix", "--check-cmd", &cmd_json],
    );
    let out = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .args(["run-checks"])
        .current_dir(w)
        .env("OKHEMA_SECRET_LEAK", "top-secret")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "run-checks leaked env: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
