// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn call(w: &Path, args: &str, data: Value, success: bool) -> String {
    let mut p = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .args(args.split_whitespace())
        .current_dir(w)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if !data.is_null() {
        let _ = p
            .stdin
            .take()
            .unwrap()
            .write_all(data.to_string().as_bytes());
    }
    let o = p.wait_with_output().unwrap();
    let err = String::from_utf8(o.stderr).unwrap();
    assert_eq!(o.status.success(), success, "{args}: {err}");
    if success {
        String::from_utf8(o.stdout).unwrap()
    } else {
        err
    }
}
fn ok(w: &Path, args: &str) -> String {
    call(w, args, Value::Null, true)
}
fn show(w: &Path, id: &str) -> Value {
    serde_json::from_str(&ok(w, &format!("app show {id}"))).unwrap()
}
fn t3(id: &str, status: &str, pending: u32) -> Value {
    json!({"environmentId":"lab","thread":{"threadId":format!("thread:project:p:{id}"),
        "projectId":"p","latestRunId":format!("run-{id}"),"status":status,
        "pendingRequestCount":pending,"pendingBackgroundTasks":[],
        "runtimeMode":"approval-required","model":"sample","providerInstanceId":"fixture",
        "pinned":true,"items":[{"text":"private-transcript"}]}})
}
fn t3_seq(id: &str, status: &str, pending: u32, seq: i64) -> Value {
    let mut v = t3(id, status, pending);
    v["sequence"] = json!(seq);
    v
}
fn mock(id: &str) -> Value {
    json!({"session":id,"run":"mock-1","state":"busy","sequence":1})
}
#[test]
fn switch_during_approval_then_transfer() {
    let temp = tempfile::tempdir().unwrap();
    ok(temp.path(), "setup Lab --apply");
    let w = &temp.path().join("Lab");
    register_apps(w);
    ok(w, "app prefer t3");
    for id in ["a", "b"] {
        ok(
            w,
            &format!("work claim {id} alice Projects/{id} --brief fixture"),
        );
        call(
            w,
            &format!("app bind {id} alice"),
            t3_seq(id, "running", u32::from(id == "a"), 1),
            true,
        );
    }
    let original = show(w, "a");
    assert_eq!(original["app"], "t3");
    assert_eq!(original["pending"], 1);
    assert!(call(w, "work check a alice Projects/a", Value::Null, false).contains("pending"));
    ok(w, "work check b alice Projects/b");
    assert_eq!(original["generation"], 1);
    assert_eq!(original["revision"], 1);
    assert!(!original.to_string().contains("private-transcript"));
    ok(w, "app prefer sample");
    ok(w, "work claim c bob Projects/c --brief fixture");
    call(w, "app bind c bob", mock("third"), true);
    assert_eq!(show(w, "c")["app"], "sample");
    assert_eq!(show(w, "a"), original);
    assert_eq!(show(w, "b")["app"], "t3");
    assert!(ok(w, "app route a delegation").contains("thread:project:p:a"));
    assert!(call(w, "app route c delegation", Value::Null, false).contains("unsupported"));
    fs::write(
        w.join("Memory/Handoffs/a.md"),
        "# Site\n\nBuild passed.\n## Next\nReview link.",
    )
    .unwrap();
    ok(w, "work checkpoint a alice proof");
    let transfer = "work transfer a alice bob approved --writer-stopped";
    assert!(call(w, transfer, Value::Null, false).contains("pending"));
    call(
        w,
        "app refresh a alice 1 1",
        t3_seq("b", "completed", 0, 2),
        false,
    );
    assert_eq!(show(w, "a"), original);
    call(
        w,
        "app refresh a alice 1 1",
        t3_seq("a", "completed", 0, 2),
        true,
    );
    call(
        w,
        "app refresh a alice 1 1",
        t3_seq("a", "running", 0, 3),
        false,
    );
    call(w, "work transfer a alice bob approved", Value::Null, false);
    ok(w, transfer);
    call(w, "work check a alice Projects/a", Value::Null, false);
    ok(w, "work check a bob Projects/a");
    call(w, "app bind a bob", mock("next"), true);
    let moved = show(w, "a");
    assert_eq!(moved["app"], "sample");
    assert_eq!(moved["generation"], 2);
    assert_eq!(moved["pending"], 0);
    assert!(!moved.to_string().contains("approval-required"));
    ok(w, "app prefer t3");
    call(
        w,
        "app refresh a alice 1 2",
        t3_seq("a", "running", 0, 4),
        false,
    );
    call(w, "app refresh a bob 1 1", mock("next"), false);
    assert_eq!(show(w, "a"), moved);
    assert_eq!(show(w, "b")["app"], "t3");
    assert_eq!(show(w, "c")["app"], "sample");
    assert!(ok(w, "handoff-read a").contains("Build passed"));
    assert_eq!(show(w, "a --generation 1")["revision"], 2);
}

#[test]
fn native_identity_stop_and_checkpoint_are_independent_guards() {
    let temp = tempfile::tempdir().unwrap();
    ok(temp.path(), "setup Lab --apply");
    let w = &temp.path().join("Lab");
    register_session(w);
    ok(w, "app prefer sample");
    ok(w, "work claim task first Projects/docs --brief fixture");
    ok(w, "work claim second first Projects/app --brief fixture");
    let mut read = t3("one", "running", 0);
    call(w, "app bind task wrong --app t3", read.clone(), false);
    call(w, "app bind task first --app t3", read.clone(), true);
    call(w, "app bind second first --app t3", read.clone(), false);
    call(w, "app bind task first", mock("replacement"), false);
    let transfer = "work transfer task first next cleared --writer-stopped";
    assert!(call(w, transfer, Value::Null, false).contains("stopped"));
    let refresh = "app refresh task first 1 1";
    for key in ["projectId", "latestRunId", "threadId"] {
        let mut changed = read.clone();
        changed["thread"][key] = json!("different");
        call(w, refresh, changed, false);
    }
    let mut different = read.clone();
    different["environmentId"] = json!("other");
    call(w, refresh, different, false);
    read["thread"]["status"] = json!("completed");
    read["thread"]["pendingBackgroundTasks"] = json!([{"kind":"command"}]);
    call(w, refresh, read.clone(), true);
    call(w, transfer, Value::Null, false);
    read["thread"]["pendingBackgroundTasks"] = Value::Null;
    call(w, "app refresh task first 1 2", read, true);
    call(w, transfer, Value::Null, false);
    call(
        w,
        "app refresh task first 1 3",
        t3("one", "completed", 0),
        true,
    );
    assert!(call(w, transfer, Value::Null, false).contains("checkpoint"));
    ok(w, "work checkpoint task first captured");
    fs::write(
        w.join("Memory/Handoffs/task.md"),
        "Changed after checkpoint.",
    )
    .unwrap();
    assert!(call(w, transfer, Value::Null, false).contains("checkpoint"));
    ok(w, "work checkpoint task first again");
    ok(w, transfer);
    call(
        w,
        "app bind task next --app t3",
        t3("one", "completed", 0),
        false,
    );
    call(w, "app bind task next", mock("new"), true);
    call(
        w,
        "app refresh task next 2 1",
        json!({"session":"new","run":"mock-1","state":"waiting","sequence":2}),
        true,
    );
    call(w, "work cancel task next dismissed", Value::Null, false);
    assert_eq!(show(w, "task")["pending"], 1);
    call(
        w,
        "app refresh task next 2 2",
        json!({"session":"new","run":"mock-1","state":"finished","sequence":3}),
        true,
    );
    ok(w, "work cancel task next finished");
    call(w, "app show task", Value::Null, false);
    assert_eq!(show(w, "task --generation 2")["retired"], true);
}
#[test]
fn new_turn_holds_same_thread_with_distinct_history() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), "setup Lab --apply");
    let w = &tmp.path().join("Lab");
    ok(w, "work claim a alice Projects/a --brief lab");
    call(w, "app bind a alice --app t3", t3("a", "running", 0), true);
    let mut second = t3("a", "running", 0);
    second["thread"]["latestRunId"] = json!("run-2");
    call(w, "app next a alice 1 1", second.clone(), false);
    call(w, "app refresh a alice 1 1", t3("a", "completed", 0), true);
    call(w, "app next a alice 1 2", t3("other", "running", 0), false);
    call(w, "app next a alice 1 2", second, true);
    assert_eq!(show(w, "a")["generation"], 2);
    assert_eq!(show(w, "a --generation 1")["retired"], true);
    call(w, "app refresh a alice 1 2", t3("a", "running", 0), false);
    ok(w, "work check a alice Projects/a");
}
#[test]
fn terminal_with_pending_work_cannot_be_reopened() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), "setup Lab --apply");
    let w = &tmp.path().join("Lab");
    ok(w, "work claim a alice Projects/a --brief lab");
    call(
        w,
        "app bind a alice --app t3",
        t3("a", "interrupted", 1),
        true,
    );
    call(w, "app refresh a alice 1 1", t3("a", "running", 0), false);
}

fn register_apps(w: &Path) {
    let script = w.join("fixture.py");
    fs::write(
        &script,
        r#"import json,sys
q=json.load(sys.stdin)
assert q["op"]=="app.observe"
print(json.dumps({"v":1,"ok":True,"id":q["id"],"result":q["input"]["locator"]}))
"#,
    )
    .unwrap();
    let cmd = Command::new(if cfg!(windows) { "python" } else { "python3" })
        .args(["-I", "-c", "import sys;print(sys.executable)"])
        .output()
        .unwrap();
    let exe = fs::canonicalize(String::from_utf8(cmd.stdout).unwrap().trim()).unwrap();
    let file = w.join(".okhema/config.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    config["plugins"] = json!([
        {"id":"sample","version":1,"kind":"app","command":[exe,"-I","-B",script]},
        {"id":"t3","version":1,"kind":"app","command":[exe,"-I","-B",script]}
    ]);
    fs::write(file, config.to_string()).unwrap();
    let plan: Value = serde_json::from_str(&ok(w, "plugin plan")).unwrap();
    ok(
        w,
        &format!("plugin approve {}", plan["digest"].as_str().unwrap()),
    );
}
fn register_session(w: &Path) {
    let script = w.join("fixture.py");
    fs::write(
        &script,
        r#"import json,sys
q=json.load(sys.stdin)
assert q["op"]=="app.observe"
print(json.dumps({"v":1,"ok":True,"id":q["id"],"result":q["input"]["locator"]}))
"#,
    )
    .unwrap();
    let cmd = Command::new(if cfg!(windows) { "python" } else { "python3" })
        .args(["-I", "-c", "import sys;print(sys.executable)"])
        .output()
        .unwrap();
    let exe = fs::canonicalize(String::from_utf8(cmd.stdout).unwrap().trim()).unwrap();
    let file = w.join(".okhema/config.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    config["plugins"] =
        json!([{"id":"sample","version":1,"kind":"app","command":[exe,"-I","-B",script]}]);
    fs::write(file, config.to_string()).unwrap();
    let plan: Value = serde_json::from_str(&ok(w, "plugin plan")).unwrap();
    ok(
        w,
        &format!("plugin approve {}", plan["digest"].as_str().unwrap()),
    );
}
#[test]
fn hostile_refresh_cannot_reopen_or_hide_children() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), "setup Lab --apply");
    let w = &tmp.path().join("Lab");
    ok(w, "app prefer t3");
    ok(w, "work claim a alice Projects/a --brief lab");
    call(w, "app bind a alice", t3("a", "running", 0), true);
    call(
        w,
        "app refresh a alice 1 1",
        t3("a", "interrupted", 0),
        true,
    );
    call(w, "app refresh a alice 1 2", t3("a", "running", 0), false);
    call(w, "work check a alice Projects/a", Value::Null, false);
    let mut child = t3("b", "completed", 0);
    child["thread"]["threadId"] = json!("thread:delegated-task:b");
    ok(w, "work claim b bob Projects/b --brief lab");
    call(w, "app bind b bob", child, true);
    assert_eq!(show(w, "b")["stopped"], false);
}
#[test]
fn expired_stop_is_evidence_only() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), "setup Lab --apply");
    let w = &tmp.path().join("Lab");
    ok(w, "work claim a alice Projects/a --brief lab");
    call(w, "app bind a alice --app t3", t3("a", "running", 0), true);
    ok(w, "work checkpoint a alice saved");
    let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    db.execute("UPDATE jobs SET deadline=1 WHERE id='a'", [])
        .unwrap();
    call(w, "app refresh a alice 1 1", t3("a", "completed", 0), true);
    call(w, "work check a alice Projects/a", Value::Null, false);
    ok(w, "work transfer a alice bob saved --writer-stopped");
}
#[test]
fn external_host_owns_jobs_and_native_bindings() {
    let tmp = tempfile::tempdir().unwrap();
    ok(tmp.path(), "setup Host --apply");
    ok(tmp.path(), "setup Client --apply");
    let w = &tmp.path().join("Client");
    let host = &tmp.path().join("Host");
    let script = w.join("bridge.py");
    fs::write(&script,r#"import sys,json,subprocess
req=json.load(sys.stdin)
a=req["input"]
assert req["op"]=="host.request" and a["workspace"]==sys.argv[3]
o=subprocess.run([sys.argv[1],*a["args"]],input=a["stdin"],text=True,cwd=sys.argv[2],capture_output=True)
print(json.dumps(dict(v=1,id=req["id"],ok=o.returncode==0,result=dict(output=o.stdout,workspace=sys.argv[3]))))
"#).unwrap();
    let cmd = Command::new(if cfg!(windows) { "python" } else { "python3" })
        .args(["-I", "-c", "import sys;print(sys.executable)"])
        .output()
        .unwrap();
    let exe = fs::canonicalize(String::from_utf8(cmd.stdout).unwrap().trim()).unwrap();
    let file = w.join(".okhema/config.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    config["work"] = json!({"backend":"host","workspace":"studio","command":[exe,"-I","-B",script,env!("CARGO_BIN_EXE_okhema"),host,"studio"]});
    fs::write(&file, config.to_string()).unwrap();
    let plan: Value = serde_json::from_str(&ok(w, "plugin plan")).unwrap();
    ok(
        w,
        &format!("plugin approve {}", plan["digest"].as_str().unwrap()),
    );
    ok(w, "app prefer t3");
    ok(w, "work claim a alice Projects/a --brief lab");
    call(w, "app bind a alice", t3("a", "running", 0), true);
    assert_eq!(show(host, "a"), show(w, "a"));
    ok(w, "work check a alice Projects/a");
    ok(host, "register alert ops investigate");
    ok(host, "observe alert failed late");
    ok(w, "run audit why --system alert --provider receipt");
    assert!(ok(w, "handoff-read audit").contains("late"));
    assert!(ok(host, "work show audit").contains("done"));
    let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM jobs", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    fs::write(&script, "raise SystemExit(1)").unwrap();
    call(w, "work check a alice Projects/a", Value::Null, false);
    config["work"] = json!({"backend":"local"});
    fs::write(file, config.to_string()).unwrap();
    call(
        w,
        "work claim other alice Projects/a --brief lab",
        Value::Null,
        false,
    );
}
#[test]
fn recheck_cached_pending_and_expired_checkpoint() {
    let dir = tempfile::tempdir().unwrap();
    ok(dir.path(), "setup Lab --apply");
    let w = &dir.path().join("Lab");
    register_apps(w);
    ok(w, "work claim a alice Projects/a --brief test");
    call(
        w,
        "app bind a alice --app t3",
        t3_seq("a", "running", 0, 1),
        true,
    );
    call(
        w,
        "app refresh a alice 1 1",
        t3_seq("a", "running", 1, 2),
        true,
    );
    call(
        w,
        "app refresh a alice 1 2",
        t3_seq("a", "running", 0, 2),
        false,
    );
    call(w, "work check a alice Projects/a", Value::Null, false);
    let db = rusqlite::Connection::open(w.join(".okhema/state.sqlite")).unwrap();
    db.execute("UPDATE jobs SET deadline=1 WHERE id='a'", [])
        .unwrap();
    call(
        w,
        "app refresh a alice 1 2",
        t3_seq("a", "completed", 0, 3),
        true,
    );
    ok(w, "work checkpoint a alice seal");
    let mut turn = t3_seq("a", "running", 0, 4);
    turn["thread"]["latestRunId"] = json!("run-2");
    call(w, "app next a alice 1 3", turn, false);
    ok(w, "work transfer a alice bob verified --writer-stopped");
}
#[test]
fn conflicting_delegation_cannot_authorize_a_writer() {
    let dir = tempfile::tempdir().unwrap();
    ok(dir.path(), "setup Lab --apply");
    let w = &dir.path().join("Lab");
    ok(w, "work claim child alice Projects/a --brief test");
    let mut observed = t3("child", "running", 0);
    observed["thread"]["threadId"] = json!("thread:delegated-task:child");
    observed["task"] = json!({"childThreadId":"thread:delegated-task:child",
        "childRunId":"run-child","status":"interrupted","workState":"result_available",
        "latestTerminalRunId":"run-child","hasPendingChildRuns":false,
        "hasPendingQuestion":false,"pendingApproval":null});
    call(w, "app bind child alice --app t3", observed, true);
    call(w, "work check child alice Projects/a", Value::Null, false);
}
#[test]
fn recheck_disable_freezes_bound_writer() {
    let dir = tempfile::tempdir().unwrap();
    ok(dir.path(), "setup Lab --apply");
    let w = &dir.path().join("Lab");
    register_session(w);
    ok(w, "work claim a alice Projects/a --brief test");
    call(w, "app bind a alice --app sample", mock("test"), true);
    ok(w, "work check a alice Projects/a");
    ok(w, "plugin disable");
    call(w, "work check a alice Projects/a", Value::Null, false);
    let plan: Value = serde_json::from_str(&ok(w, "plugin plan")).unwrap();
    ok(
        w,
        &format!("plugin approve {}", plan["digest"].as_str().unwrap()),
    );
    call(
        w,
        "app refresh a alice 1 1",
        json!({"session":"test","run":"mock-1","state":"finished","sequence":2}),
        true,
    );
    ok(w, "work cancel a alice stopped");
}
