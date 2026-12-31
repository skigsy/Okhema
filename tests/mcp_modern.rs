// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Exercise the executable over real pipes, independent of its protocol code.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use tempfile::tempdir;

const EXE: &str = env!("CARGO_BIN_EXE_okhema");
const VERSION: &str = "2026-07-28";
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

fn cli(dir: &Path, args: &[&str]) -> String {
    let output = Command::new(EXE)
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn workspace() -> tempfile::TempDir {
    let tmp = tempdir().unwrap();
    cli(tmp.path(), &["setup", "work", "--apply"]);
    tmp
}

fn modern(id: i64, method: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":method,"params":{"_meta":{
        "io.modelcontextprotocol/protocolVersion":VERSION,
        "io.modelcontextprotocol/clientCapabilities":{}
    }}})
}

fn tool(id: i64, name: &str, arguments: Value) -> Value {
    let mut req = modern(id, "tools/call");
    req["params"]["name"] = json!(name);
    req["params"]["arguments"] = arguments;
    req
}

fn exchange(dir: &Path, req: &[Value], prefix: &[u8], secret: Option<&Path>) -> Vec<Value> {
    let mut cmd = Command::new(EXE);
    cmd.current_dir(dir).arg("mcp");
    if let Some(path) = secret {
        cmd.args(["--client", "alpha"])
            .env("OKHEMA_CLIENT_SECRET_FILE", path);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let out = std::thread::scope(|scope| {
        scope.spawn(move || {
            stdin.write_all(prefix).unwrap();
            for row in req {
                writeln!(stdin, "{row}").unwrap();
            }
        });
        child.wait_with_output().unwrap()
    });
    assert!(
        out.status.success() && out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| {
            let response: Value = serde_json::from_str(line).unwrap();
            assert_eq!(response["jsonrpc"], "2.0");
            response
        })
        .collect()
}

#[test]
fn modern_direct_call_and_discovery_need_no_handshake() {
    let t = workspace();
    let req = [
        tool(1, "brief", json!({})),
        modern(2, "server/discover"),
        modern(3, "tools/list"),
        modern(4, "ping"),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/list"}),
        modern(6, "server/discover"),
    ];
    let rows = exchange(&t.path().join("work"), &req, &[], None);
    assert_eq!(rows.len(), req.len());
    for n in [0, 1, 2, 5] {
        let result = &rows[n]["result"];
        assert_eq!(result["resultType"], "complete");
        assert_eq!(
            result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
            "okhema"
        );
    }
    assert_eq!(rows[0]["result"]["isError"], false);
    for row in &rows[1..=2] {
        assert_eq!(row["result"]["cacheScope"], "private");
        assert_eq!(row["result"]["ttlMs"], 0);
    }
    let discovery = &rows[1]["result"];
    assert!(discovery["capabilities"]["tools"].is_object());
    assert!(discovery["capabilities"].get("subscriptions").is_none());
    let versions = discovery["supportedVersions"].as_array().unwrap();
    for v in [VERSION].into_iter().chain(LEGACY) {
        assert!(versions.contains(&json!(v)));
    }
    let tools = rows[2]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 18);
    assert!(
        tools
            .iter()
            .all(|t| t["annotations"]["readOnlyHint"] == true)
    );
    assert_eq!(rows[3]["error"]["code"], -32601);
    assert_eq!(rows[4]["error"]["code"], -32602);
    assert_eq!(*discovery, rows[5]["result"]);
}

#[test]
fn malformed_requests_fail_and_notifications_never_dispatch() {
    let t = workspace();
    let mut wrong = modern(1, "tools/list");
    wrong["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] = json!("2099-12-01");
    let mut missing = modern(2, "server/discover");
    missing["params"]["_meta"]
        .as_object_mut()
        .unwrap()
        .remove("io.modelcontextprotocol/clientCapabilities");
    let mut invalid = modern(3, "tools/list");
    invalid["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"] = json!(true);
    let mut null = modern(4, "server/discover");
    null["id"] = Value::Null;
    let mut injected = modern(5, "tools/list");
    injected["params"]["cursor"] = json!("not-issued");
    let mut prefix = vec![b'x'; 1024 * 1024 + 1];
    prefix.extend_from_slice(b"\n\xff\n");
    let req = [
        wrong,
        missing,
        invalid,
        null,
        injected,
        tool(6, "brief", json!({"extra":true})),
        tool(7, "work_claim", json!({})),
        tool(8, "brief", json!(null)),
        json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":9}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"brief"}}),
        json!({"jsonrpc":"2.0","id":9,"result":{}}),
        modern(9, "server/discover"),
    ];
    let rows = exchange(&t.path().join("work"), &req, &prefix, None);
    assert_eq!(rows.len(), 11);
    assert_eq!(rows[0]["error"]["code"], -32600);
    assert_eq!(rows[1]["error"]["code"], -32700);
    assert_eq!(rows[2]["error"]["code"], -32022);
    assert_eq!(rows[2]["error"]["data"]["requested"], "2099-12-01");
    assert!(
        rows[2]["error"]["data"]["supported"]
            .as_array()
            .unwrap()
            .contains(&json!(VERSION))
    );
    for row in &rows[3..10] {
        assert_eq!(
            row["error"]["code"],
            if row["id"].is_null() { -32600 } else { -32602 }
        );
    }
    assert_eq!(rows[10]["id"], 9);
    assert_eq!(rows[10]["result"]["resultType"], "complete");
}

#[test]
fn handshakes_and_legacy_ping_survive_a_modern_probe() {
    let t = workspace();
    for v in LEGACY {
        let rows = exchange(
            &t.path().join("work"),
            &[
                modern(1, "server/discover"),
                json!({"jsonrpc":"2.0","method":"initialize","id":"legacy","params":{"protocolVersion":v,"capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}}),
                json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
                json!({"jsonrpc":"2.0","method":"ping","id":3}),
                json!({"jsonrpc":"2.0","method":"tools/list","id":4}),
            ],
            &[],
            None,
        );
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1]["id"], "legacy");
        assert_eq!(rows[1]["result"]["protocolVersion"], v);
        assert_eq!(rows[2]["result"], json!({}));
        assert!(rows[3]["result"].get("resultType").is_none());
        assert_eq!(rows[3]["result"]["tools"].as_array().unwrap().len(), 18);
    }
}

#[test]
fn scoped_calls_return_only_granted_structured_content() {
    let tmp = workspace();
    let dir = tmp.path().join("work");
    fs::create_dir_all(dir.join("Projects/one")).unwrap();
    fs::create_dir_all(dir.join("Roles")).unwrap();
    fs::write(dir.join("Roles/writer.md"), "Only review prepared text.").unwrap();
    let path = tmp.path().join("reader.key");
    let mut args = vec![
        "client",
        "add",
        "alpha",
        "--scope",
        "Projects/one",
        "--role",
        "writer",
        "--secret-file",
        path.to_str().unwrap(),
    ];
    let preview: Value = serde_json::from_str(&cli(&dir, &args)).unwrap();
    args.extend(["--apply", preview["preview_digest"].as_str().unwrap()]);
    cli(&dir, &args);
    let mut spoof = tool(4, "find", json!({"phrase":"hidden"}));
    spoof["params"]["_meta"]["io.modelcontextprotocol/clientInfo"] =
        json!({"name":"owner","version":"1"});
    let rows = exchange(
        &dir,
        &[
            modern(1, "tools/list"),
            tool(2, "role_read", json!({})),
            tool(3, "role_read", json!({"path":"Roles/other.md"})),
            spoof,
            tool(5, "work_claim", json!({})),
            tool(6, "ungranted", json!({})),
        ],
        &[],
        Some(&path),
    );
    assert_eq!(rows.len(), 6);
    let tools = rows[0]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], "role_read");
    let data = &rows[1]["result"]["structuredContent"];
    assert_eq!(data["action_authorized"], false);
    assert!(data.to_string().contains("Only review prepared text."));
    let decoded: Value =
        serde_json::from_str(rows[1]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(decoded, *data);
    for row in &rows[2..] {
        assert_eq!(row["error"], rows[5]["error"]);
        assert_eq!(row["error"]["code"], -32602);
    }
}
