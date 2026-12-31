// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Black-box contract, including a loopback-only recording receiver.
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

fn invoke(root: &Path, args: &[&str], input: Value, ok: bool) -> String {
    let mut proc = Command::new(env!("CARGO_BIN_EXE_okhema"))
        .current_dir(root)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if !input.is_null() {
        proc.stdin
            .take()
            .unwrap()
            .write_all(input.to_string().as_bytes())
            .unwrap();
    }
    let out = proc.wait_with_output().unwrap();
    assert_eq!(
        out.status.success(),
        ok,
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
fn cli(root: &Path, args: &[&str]) -> String {
    invoke(root, args, Value::Null, true)
}
fn desk() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    cli(tmp.path(), &["init", "desk", "--apply"]);
    fs::create_dir_all(tmp.path().join("desk/Projects/one")).unwrap();
    tmp
}
fn grant(root: &Path, name: &str, extra: &[&str]) {
    let key = root.parent().unwrap().join(name);
    let mut args = vec![
        "client",
        "add",
        name,
        "--scope",
        "Projects/one",
        "--capability",
        "events_since",
        "--event-type",
        "run.settled",
        "--secret-file",
        key.to_str().unwrap(),
    ];
    args.extend(extra);
    let preview: Value = serde_json::from_str(&cli(root, &args)).unwrap();
    args.extend(["--apply", preview["preview_digest"].as_str().unwrap()]);
    cli(root, &args);
}
fn item(i: i64) -> Value {
    json!({"id":format!("a{i}"),"type":"run.settled","subject":"private_job","revision":i})
}
fn enroll(root: &Path) {
    cli(
        root,
        &[
            "events",
            "enroll",
            "worker",
            "--scope",
            "Projects/one",
            "--source",
            "local",
            "--kind",
            "run.settled",
        ],
    );
}
fn publish(root: &Path, input: Value, ok: bool) -> String {
    invoke(root, &["events", "publish", "worker"], input, ok)
}

#[test]
fn feeds_are_recipient_bound_atomic_and_replay_safe() {
    let tmp = desk();
    let root = &tmp.path().join("desk");
    grant(root, "alpha", &[]);
    grant(root, "beta", &[]);
    enroll(root);
    publish(root, json!([item(1), item(2)]), true);
    publish(root, item(1), true);
    let mut conflict = item(2);
    conflict["subject"] = json!("something_else");
    publish(root, json!([item(3), conflict]), false);
    let list = |c| -> Value {
        serde_json::from_str(&cli(root, &["events", "list", "--client", c])).unwrap()
    };
    let a = list("alpha");
    assert_eq!(a["events"].as_array().unwrap().len(), 2);
    assert!(!a.to_string().contains("private_job"));
    assert_ne!(a["events"][0]["id"], list("beta")["events"][0]["id"]);
    let cursor = a["cursor"].as_str().unwrap();
    let after = |c| -> Value {
        serde_json::from_str(&cli(
            root,
            &["events", "list", "--client", c, "--after", cursor],
        ))
        .unwrap()
    };
    assert_eq!(after("beta")["status"], "resync_required");
    assert_eq!(after("alpha")["events"], json!([]));
    publish(root, item(3), true);
    assert_eq!(after("alpha")["events"][0]["data"]["revision"], 3);
    cli(root, &["client", "revoke", "alpha"]);
    invoke(
        root,
        &["events", "list", "--client", "alpha"],
        Value::Null,
        false,
    );
    assert_eq!(list("beta")["events"].as_array().unwrap().len(), 3);
}

fn recorder(
    listener: TcpListener,
    replies: &'static [&'static str],
) -> std::thread::JoinHandle<Vec<String>> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use hmac::{Hmac, Mac};
    use std::io::{BufRead, BufReader};
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let mut bodies = vec![];
        for reply in replies {
            let start = std::time::Instant::now();
            let (mut conn, _) = loop {
                if let Ok(s) = listener.accept() {
                    break s;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(30),
                    "receiver timeout"
                );
                std::thread::sleep(Duration::from_millis(20));
            };
            // Windows can pass the listener's nonblocking mode to accepted sockets.
            // Wait for request bytes even when accept wins the race with the sender.
            conn.set_nonblocking(false).unwrap();
            conn.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
            let mut input = BufReader::new(&conn);
            let mut headers = std::collections::HashMap::new();
            let mut line = String::new();
            input.read_line(&mut line).unwrap();
            assert_eq!(line.trim(), "POST /events HTTP/1.1");
            loop {
                line.clear();
                assert!(input.read_line(&mut line).unwrap() > 0);
                if line.trim().is_empty() {
                    break;
                }
                let (k, v) = line.trim().split_once(':').unwrap();
                headers.insert(k.to_ascii_lowercase(), v.trim().to_string());
            }
            let mut body = vec![0u8; headers["content-length"].parse::<usize>().unwrap()];
            input.read_exact(&mut body).unwrap();
            let text = String::from_utf8(body).unwrap();
            let value: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(value["id"], headers["webhook-id"]);
            assert_eq!(value["type"], "run.settled");
            assert!(!text.contains("private_job") && !text.contains("Projects/"));
            let sig = STANDARD
                .decode(headers["webhook-signature"].strip_prefix("v1,").unwrap())
                .unwrap();
            let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&[7u8; 32]).unwrap();
            mac.update(
                format!(
                    "{}.{}.{}",
                    headers["webhook-id"], headers["webhook-timestamp"], text
                )
                .as_bytes(),
            );
            mac.clone().verify_slice(&sig).unwrap();
            mac.update(b"altered");
            assert!(mac.verify_slice(&sig).is_err());
            bodies.push(text);
            if !reply.is_empty() {
                write!(
                    conn,
                    "HTTP/1.1 {reply}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
            }
        }
        bodies
    })
}
fn webhook(root: &Path, seconds: &str) -> TcpListener {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let file = root.parent().unwrap().join("key.txt");
    fs::write(&file, format!("whsec_{}", STANDARD.encode([7u8; 32]))).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/events", socket.local_addr().unwrap());
    grant(
        root,
        "receiver",
        &[
            "--capability",
            "delivery",
            "--destination",
            &url,
            "--webhook-key",
            file.to_str().unwrap(),
            "--loopback",
            "--retry-seconds",
            seconds,
        ],
    );
    enroll(root);
    socket
}
fn pump(root: &Path) {
    cli(root, &["events", "pump", "--once"]);
}
fn db(root: &Path) -> rusqlite::Connection {
    rusqlite::Connection::open(root.join(".okhema/connectors.sqlite")).unwrap()
}
fn state(db: &rusqlite::Connection) -> String {
    db.query_row(
        "SELECT state FROM deliveries ORDER BY seq DESC LIMIT 1",
        [],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn duplicate_effects_are_prevented_across_crashes_and_rate_limits() {
    let tmp = desk();
    let root = &tmp.path().join("desk");
    let server = recorder(
        webhook(root, "120"),
        &[
            "",
            "429 Slow\r\nRetry-After: 60",
            "204 OK",
            "307 Temporary Redirect\r\nLocation: /unexpected",
        ],
    );
    let db = db(root);
    publish(root, item(1), true);
    pump(root);
    assert_eq!(state(&db), "queued");
    db.execute("UPDATE deliveries SET next_try=0", []).unwrap();
    pump(root);
    assert!(
        db.query_row("SELECT next_try>=unixepoch()+45 FROM deliveries", [], |r| r
            .get::<_, bool>(0))
            .unwrap()
    );
    // Crash after the HTTP effect but before committing the acknowledgment.
    db.execute(
        "UPDATE deliveries SET state='sending',lease=unixepoch()-1",
        [],
    )
    .unwrap();
    pump(root);
    assert_eq!(state(&db), "accepted");
    publish(root, item(2), true);
    pump(root);
    assert_eq!(state(&db), "rejected");
    let bodies = server.join().unwrap();
    assert_eq!(bodies[0], bodies[1]);
    assert_eq!(bodies[1], bodies[2]);
    assert_ne!(bodies[0], bodies[3]);
    let effects = std::collections::HashSet::<_>::from_iter(&bodies[..3]);
    assert_eq!(effects.len(), 1);
}

#[test]
fn ambiguous_delivery_requires_reconciliation_and_revocation_stops_new_effects() {
    let tmp = desk();
    let root = &tmp.path().join("desk");
    let server = recorder(webhook(root, "0"), &[""]);
    let db = db(root);
    publish(root, item(1), true);
    pump(root);
    assert_eq!(state(&db), "held");
    pump(root);
    let text = server.join().unwrap().pop().unwrap();
    let id = serde_json::from_str::<Value>(&text).unwrap();
    cli(
        root,
        &[
            "events",
            "reconcile",
            id["id"].as_str().unwrap(),
            "--result",
            "accepted",
        ],
    );
    assert_eq!(state(&db), "confirmed");
    publish(root, item(2), true);
    db.execute(
        "UPDATE deliveries SET state='sending',attempts=1,lease=0 WHERE state='queued'",
        [],
    )
    .unwrap();
    pump(root);
    assert_eq!(state(&db), "held");
    publish(root, item(3), true);
    db.execute("UPDATE deliveries SET expiry=0 WHERE state='queued'", [])
        .unwrap();
    pump(root);
    assert_eq!(state(&db), "held");
    publish(root, item(4), true);
    cli(root, &["client", "revoke", "receiver"]);
    assert_eq!(state(&db), "cancelled");
    pump(root);
    assert_eq!(state(&db), "cancelled");
}
#[test]
fn bounded_feed_survives_reopen_then_requires_resync_after_pruning() {
    let tmp = desk();
    let root = &tmp.path().join("desk");
    grant(root, "alpha", &[]);
    grant(root, "beta", &[]);
    enroll(root);
    let start = std::time::Instant::now();
    let records = Value::Array((1..=10_000).map(item).collect());
    publish(root, records, true);
    let elapsed = start.elapsed();
    let db = db(root);
    let count = |s: &str| db.query_row(s, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT count(*) FROM deliveries"), 20_000);
    assert_eq!(count("SELECT sum(attempts) FROM deliveries"), 0);
    let size = count("PRAGMA page_count") * count("PRAGMA page_size");
    let page = cli(root, &["events", "list", "--client", "alpha"]);
    let page = serde_json::from_str::<Value>(&page).unwrap();
    let first = page["events"][0]["id"].as_str().unwrap();
    eprintln!("10,000 events, 20,000 local rows, {elapsed:?}, {size} SQLite bytes");
    publish(root, item(10_001), true);
    assert_eq!(count("SELECT count(*) FROM feed"), 10_000);
    let after = cli(
        root,
        &["events", "list", "--client", "alpha", "--after", first],
    );
    assert_eq!(
        serde_json::from_str::<Value>(&after).unwrap()["status"],
        "resync_required"
    );
    publish(root, item(1), true);
    assert_eq!(count("SELECT max(seq) FROM feed"), 10_001);
}

#[test]
fn native_identity_and_settlement_are_verified_before_publication() {
    let tmp = desk();
    let root = &tmp.path().join("desk");
    grant(root, "alpha", &[]);
    let bind = json!({"environmentId":"env","projectId":"demo","threadId":"delegated-task:example","runId":"run"});
    cli(
        root,
        &[
            "events",
            "enroll",
            "native",
            "--scope",
            "Projects/one",
            "--source",
            "t3",
            "--kind",
            "run.settled",
            "--binding",
            &bind.to_string(),
        ],
    );
    let mut data = item(1);
    data["observation"] = json!({"environmentId":"env","sequence":1,
      "thread":{"projectId":"demo","threadId":"delegated-task:example","latestRunId":"run","status":"completed","pendingRequestCount":0,"pendingBackgroundTasks":[]},
      "task":{"childThreadId":"delegated-task:example","childRunId":"run","latestTerminalRunId":"run","status":"completed","workState":"result_available","hasPendingChildRuns":false,"hasPendingQuestion":false,"pendingApproval":null}});
    let emit = |v, ok| invoke(root, &["events", "publish", "native"], v, ok);
    let mut wrong = data.clone();
    wrong["observation"]["environmentId"] = json!("different");
    emit(wrong, false);
    let mut pending = data.clone();
    pending["observation"]["task"]["hasPendingQuestion"] = json!(true);
    emit(pending, false);
    let mut children = data.clone();
    children["observation"]["task"]["hasPendingChildRuns"] = json!(true);
    emit(children, false);
    let mut missing = data.clone();
    missing["observation"]["task"] = Value::Null;
    emit(missing, false);
    emit(data.clone(), true);
    data["id"] = json!("duplicate-revision");
    emit(data, false);
    cli(
        root,
        &[
            "events",
            "enroll",
            "other",
            "--scope",
            "Projects/one",
            "--source",
            "session",
            "--kind",
            "run.settled",
            "--binding",
            r#"{"session":"demo","run":"second"}"#,
        ],
    );
    let mut local = item(2);
    local["observation"] = json!({"session":"demo","run":"second","sequence":2,"state":"finished"});
    invoke(root, &["events", "publish", "other"], local, true);
    let events: Value =
        serde_json::from_str(&cli(root, &["events", "list", "--client", "alpha"])).unwrap();
    assert_eq!(events["events"].as_array().unwrap().len(), 2);
}

#[test]
fn durable_snapshot_and_catchup_with_an_authorized_job_only() {
    let tmp = desk();
    let root = &tmp.path().join("desk");
    cli(
        root,
        &[
            "start",
            "sample",
            "editor",
            "Projects/one",
            "--brief",
            "Example",
        ],
    );
    grant(
        root,
        "alpha",
        &["--job", "sample", "--event-type", "job.completed"],
    );
    cli(
        root,
        &[
            "events",
            "enroll",
            "ledger",
            "--scope",
            "Projects/one",
            "--source",
            "jobs",
            "--kind",
            "job.completed",
        ],
    );
    let disabled = [
        "events",
        "enroll",
        "signals",
        "--scope",
        "Projects/one",
        "--source",
        "signals",
        "--kind",
        "job.completed",
    ];
    invoke(root, &disabled, Value::Null, false);
    fs::write(
        root.join("Memory/Handoffs/sample.md"),
        "Done.\n\n## Verification\nChecked result.\n",
    )
    .unwrap();
    cli(root, &["finish", "sample", "editor", "checked"]);
    cli(root, &["events", "poll"]);
    cli(root, &["events", "poll"]);
    let page = cli(root, &["events", "list", "--client", "alpha"]);
    let events: Value = serde_json::from_str(&page).unwrap();
    assert_eq!(events["events"].as_array().unwrap().len(), 1);
    assert_eq!(events["events"][0]["type"], "job.completed");
    assert!(!page.contains("sample"));
    let source = rusqlite::Connection::open(root.join(".okhema/state.sqlite")).unwrap();
    source
        .execute(
            "UPDATE events SET note='rewritten' WHERE rowid=(SELECT max(rowid) FROM events)",
            [],
        )
        .unwrap();
    invoke(root, &["events", "poll"], Value::Null, false);
}

#[test]
fn concurrent_duplicate_publishers_and_stale_inputs() {
    let tmp = desk();
    let root = &tmp.path().join("desk");
    grant(root, "alpha", &[]);
    enroll(root);
    std::thread::scope(|s| {
        let a = s.spawn(|| publish(root, item(8), true));
        let b = s.spawn(|| publish(root, item(8), true));
        let result = [a.join().unwrap(), b.join().unwrap()];
        assert_eq!(
            result
                .iter()
                .filter(|x| x.contains("\"published\":1"))
                .count(),
            1
        );
    });
    publish(root, item(2), false);
    let mut invalid = item(9);
    invalid["type"] = json!("job.completed");
    publish(root, invalid, false);
    let source = db(root);
    assert_eq!(
        source
            .query_row("SELECT count(*) FROM feed", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}
#[test]
fn downtime_and_address_change_never_retarget_delivery() {
    let tmp = desk();
    let root = &tmp.path().join("desk");
    drop(webhook(root, "600"));
    let db = db(root);
    publish(root, item(1), true);
    pump(root);
    assert_eq!(state(&db), "queued");
    db.execute("UPDATE subscriptions SET addresses='changed'", [])
        .unwrap();
    db.execute("UPDATE deliveries SET next_try=0", []).unwrap();
    pump(root);
    assert_eq!(state(&db), "held");
    // The owner can still inspect a held delivery after the credential is revoked.
    cli(root, &["client", "revoke", "receiver"]);
    let report = cli(root, &["events", "pending"]);
    assert!(report.contains("\"held\"") && !report.contains("private_job"));
}
