// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use rusqlite::Connection;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, process::Command};

#[test]
fn enrolled_commands_require_the_installed_adapter_and_never_open_solo() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    #[cfg(unix)]
    let root = &root.canonicalize().unwrap();
    let cli = root.join(format!("okhema{}", std::env::consts::EXE_SUFFIX));
    fs::copy(env!("CARGO_BIN_EXE_okhema"), &cli).unwrap();
    let invoke = |args: &[&str], ok: bool| {
        let out = Command::new(&cli)
            .current_dir(root)
            .args(args)
            .env("T3CODE_THREAD_ID", "test-thread")
            .env("OKHEMA_TOKEN", "fixture")
            .env("T3_BRIDGE_HOME", "fixture")
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.success(), ok, "{args:?}: {text}");
        text
    };
    fs::write(
        root.join("registry.json"),
        r#"{"components":[{"id":"cache","owner":"dev","recovery":"rebuild"}],"connections":[]}"#,
    )
    .unwrap();
    invoke(&["attach", ".", "--apply"], true);
    invoke(&["shared", "status"], false);
    let adapter = root.join(format!("adapter{}", std::env::consts::EXE_SUFFIX));
    fs::write(
        root.join("adapter.rs"),
        r#"
        fn main() {
            let args = std::env::args().skip(1).collect::<Vec<_>>();
            assert_eq!(std::env::var("T3CODE_THREAD_ID").unwrap(), "test-thread");
            assert!(std::env::var_os("OKHEMA_TOKEN").is_none());
            assert!(std::env::var_os("T3_BRIDGE_HOME").is_none());
            #[cfg(windows)]
            if !std::path::Path::new("invocation").exists() {
                assert!(std::env::var_os("COMPUTERNAME").is_some() && std::env::var_os("USERPROFILE").is_some());
                assert!(std::process::Command::new("whoami.exe").args(["/user","/fo","csv","/nh"]).output().unwrap().status.success());
                assert!(std::process::Command::new("icacls").arg("/?").output().unwrap().status.success());
            }
            std::fs::write("invocation",args.join(" ")).unwrap();
            if std::path::Path::new("offline").exists() {std::process::exit(1)}
            if let Ok(text) = std::fs::read_to_string("fixture-response") {println!("{}",text);return}
            if std::path::Path::new("invalid").exists() {println!("{{}}"); return}
            println!("{{\"work\":[{{\"requestId\":\"order\",\"ticket\":\"job\"}}],\"coordination\":[],\"test\":true}}");
        }
    "#,
    )
    .unwrap();
    assert!(
        Command::new("rustc")
            .current_dir(root)
            .args(["adapter.rs", "-o"])
            .arg(&adapter)
            .status()
            .unwrap()
            .success()
    );
    let aliases = br#"{"groups":[["repo/shop","projects/shop"]]}"#;
    fs::write(root.join(".okhema/scope-aliases.json"), aliases).unwrap();
    let policy = okhema::aliases::ScopeAliases::parse(aliases)
        .unwrap()
        .digest();
    let digest = format!("{:x}", Sha256::digest(fs::read(&adapter).unwrap()));
    let db = Connection::open(root.join(".okhema/state.sqlite")).unwrap();
    db.execute_batch(okhema::shared::SCHEMA).unwrap();
    db.execute_batch("CREATE TABLE IF NOT EXISTS shared_adapter(singleton INTEGER PRIMARY KEY,workspace TEXT, executable TEXT,sha256 TEXT)").unwrap();
    db.execute(
        "INSERT INTO shared_adapter VALUES(1,?,?,?)",
        [root.to_str().unwrap(), adapter.to_str().unwrap(), &digest],
    )
    .unwrap();
    db.execute(
        "INSERT INTO shared_enrollment VALUES(1,'generation',?)",
        [&policy],
    )
    .unwrap();
    let approval = root.join("shared-adapter.json");
    let pin = json!({"workspace":root,"executable":adapter,"sha256":digest,"policy_digest":policy,"generation":"generation"});
    invoke(&["work", "status"], false);
    assert!(!root.join("invocation").exists());
    fs::write(&approval, pin.to_string()).unwrap();
    assert!(invoke(&["work", "status"], true).contains("\"test\":true"));
    // No Solo reader, grant or inferred step may cross into the shared ledger.
    fs::remove_file(root.join("invocation")).unwrap();
    for args in [
        &["recall", "pickup", "Projects/shop"][..],
        &["recall", "pickup", "Projects/shop", "--basic"],
        &[
            "recall",
            "pickup",
            "Projects/shop",
            "--topic",
            "paper order",
            "--advanced",
        ],
        &["recall", "learning", "enable", "Projects/shop"],
        &[
            "recall",
            "learning",
            "observe",
            "Projects/shop",
            "first",
            "--procedure",
            "proof",
        ],
        &["recall", "status", "shop"],
        &["memory", "pickup", "Projects/shop"],
    ] {
        let refusal = invoke(args, false);
        assert!(
            refusal.contains("unsupported on an enrolled workspace"),
            "{args:?} {refusal}"
        );
        assert!(!root.join(".okhema/recall").exists());
        assert!(!root.join("invocation").exists());
    }
    let empty = invoke(&["brief"], true);
    assert!(empty.contains("Open work") && empty.contains("Local adoption is disabled"));
    assert!(!empty.contains("okhema adopt"), "{empty}");
    let config = root.join(".okhema/config.json");
    let original = fs::read(&config).unwrap();
    let mut plan: serde_json::Value = serde_json::from_slice(&original).unwrap();
    plan["sources"] = json!([root.join("Sample")]);
    fs::write(&config, plan.to_string()).unwrap();
    let source = invoke(&["brief"], true);
    assert!(
        source.contains("Source only") && source.contains("Sample"),
        "{source}"
    );
    assert!(
        source.contains("Local adoption is disabled") && !source.contains("okhema adopt"),
        "{source}"
    );
    fs::write(&config, original).unwrap();
    invoke(
        &[
            "shared",
            "claim",
            "--request-id",
            "order",
            "--scope",
            "repo/shop/src",
        ],
        true,
    );
    assert_eq!(
        fs::read_to_string(root.join("invocation")).unwrap(),
        "work claim --request-id order --scope repo/shop/src"
    );
    invoke(
        &[
            "work",
            "claim",
            "solo",
            "person",
            "repo/shop",
            "--brief",
            "wrong",
        ],
        false,
    );
    invoke(&["shared", "run", "order", "--", "anything"], false);
    invoke(
        &["shared", "claim", "--request-id", "order", "--scope=--help"],
        false,
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM jobs", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        fs::read_to_string(root.join("invocation")).unwrap(),
        "work claim --request-id order --scope repo/shop/src"
    );
    for args in [
        &["report"][..],
        &["plugin", "sources"],
        &["export"],
        &["history"],
        &["find", "shop"],
        &["review"],
        &["workspace"],
    ] {
        invoke(args, true);
    }
    let data_version = || {
        db.query_row("PRAGMA data_version", [], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    let before = data_version();
    invoke(&["update-plan"], false);
    invoke(&["upgrade", "--plan", &"0".repeat(64)], false);
    assert_eq!(data_version(), before);
    invoke(&["doctor"], true);
    let response = root.join("fixture-response");
    let row = json!({"ticket":"job","requestId":"order","owner":"test-thread","expired":0,"closed":null,"phase":"working","scopes":["repo/shop"]});
    fs::write(&response,json!({"work":[row],"coordination":[{"state":"ready","requestId":"ask","scopes":["repo/shop"],"requester":"reader"}]}).to_string()).unwrap();
    let brief = invoke(&["brief"], true);
    assert!(brief.contains("job · order") && brief.contains("ask · ready · reader · repo/shop"));
    invoke(&["start", "order", "test-thread", "repo/shop"], true);
    invoke(&["checkpoint", "job", "test-thread", "proof"], true);
    assert_eq!(
        fs::read_to_string(root.join("invocation")).unwrap(),
        "work phase job renew --evidence proof --owner test-thread"
    );
    invoke(&["finish", "job", "test-thread", "proof"], true);
    assert_eq!(
        fs::read_to_string(root.join("invocation")).unwrap(),
        "work phase job done --evidence proof --owner test-thread"
    );
    fs::write(
        &response,
        json!({"work":[row],"decision":"replay"}).to_string(),
    )
    .unwrap();
    invoke(&["start", "order", "test-thread", "repo/shop"], false);
    fs::remove_file(&response).unwrap();
    fs::write(
        &response,
        json!({"requests": [], "incidents": []}).to_string(),
    )
    .unwrap();
    for owner in [
        "thread:project:mcp%3Aexample:run",
        "thread:delegated-task:mcp%253Aexample",
    ] {
        invoke(&["shared", "inbox", "--owner", owner], true);
        assert_eq!(
            fs::read_to_string(root.join("invocation")).unwrap(),
            format!("work inbox --owner {owner}")
        );
    }
    for bad in ["thread:project:x%2Fexample", "example%3Auser", "--help"] {
        invoke(&["shared", "inbox", "--owner", bad], false);
    }
    invoke(&["shared", "incidents"], true);
    fs::write(
        &response,
        json!({"ticket":"job","decision":"allowed"}).to_string(),
    )
    .unwrap();
    invoke(
        &[
            "shared",
            "phase",
            "job",
            "check",
            "--scope",
            "REPO/Shop/src",
        ],
        true,
    );
    fs::write(
        &response,
        json!({"ticket":"job","decision":"recorded"}).to_string(),
    )
    .unwrap();
    invoke(&["shared", "note", "job", "--evidence", "proof"], true);
    fs::write(
        &response,
        json!({"requestId":"ask","state":"waiting"}).to_string(),
    )
    .unwrap();
    invoke(
        &[
            "shared",
            "request",
            "--request-id",
            "ask",
            "--scope",
            "repo/shop",
            "--evidence",
            "proof",
        ],
        true,
    );
    fs::write(
        &response,
        json!({"requestId":"ask","decision":"finished"}).to_string(),
    )
    .unwrap();
    invoke(
        &["shared", "finish-request", "ask", "--evidence", "proof"],
        true,
    );
    fs::remove_file(response).unwrap();
    assert!(invoke(&["workspace"], true).contains("1000013"));
    assert!(invoke(&["plugin", "sources"], true).contains("\"changed\":false"));
    fs::write(
        root.join("registry.json"),
        r#"{"components":[],"connections":[]}"#,
    )
    .unwrap();
    assert!(invoke(&["plugin", "sources"], true).contains("\"changed\":true"));
    invoke(&["shared", "status", "--ticket", "wrong"], false);
    invoke(
        &[
            "shared",
            "phase",
            "job",
            "check",
            "--scope",
            "repo/shop/src",
        ],
        false,
    );
    invoke(&["shared", "phase", "job", "working"], true);
    invoke(&["shared", "phase", "job", "done"], false);
    invoke(
        &["shared", "phase", "job", "done", "--evidence", "proof"],
        true,
    );
    invoke(
        &["shared", "add", "job", "--scope", "repo/shop/../team"],
        false,
    );
    invoke(
        &[
            "shared",
            "release",
            "job",
            "--scope",
            "repo/shop",
            "--keep",
            "repo/shop/src",
            "--evidence",
            "proof",
        ],
        true,
    );
    invoke(&["review", "--save"], false);
    invoke(&["mcp", "--allow-work-writes"], false);
    invoke(&["plugin", "disable"], false);
    invoke(&["--remote", "http://127.0.0.1:1", "work", "status"], false);
    let mut changed = pin.clone();
    changed["workspace"] = json!(root.parent().unwrap());
    fs::write(&approval, changed.to_string()).unwrap();
    invoke(&["work", "status"], false);
    fs::write(&approval, pin.to_string()).unwrap();
    db.execute("UPDATE shared_adapter SET executable='wrong'", [])
        .unwrap();
    invoke(&["work", "status"], false);
    db.execute(
        "UPDATE shared_adapter SET executable=?",
        [adapter.to_str().unwrap()],
    )
    .unwrap();
    db.execute("UPDATE shared_enrollment SET generation='new'", [])
        .unwrap();
    invoke(&["brief"], false);
    db.execute("UPDATE shared_enrollment SET generation='generation'", [])
        .unwrap();
    fs::write(
        root.join(".okhema/scope-aliases.json"),
        br#"{"groups":[["repo/shop","projects/other"]]}"#,
    )
    .unwrap();
    invoke(&["work", "status"], false);
    fs::write(root.join(".okhema/scope-aliases.json"), aliases).unwrap();
    fs::write(root.join("invalid"), "").unwrap();
    invoke(&["brief"], false);
    fs::remove_file(root.join("invalid")).unwrap();
    invoke(&["brief"], true);
    fs::write(root.join("offline"), "").unwrap();
    invoke(&["work", "status"], false);
    fs::remove_file(root.join("offline")).unwrap();
    fs::write(&adapter, b"changed").unwrap();
    invoke(&["work", "status"], false);
}
