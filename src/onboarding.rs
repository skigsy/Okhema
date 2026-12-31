// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A repeatable first connection. The selected location is the only possible new root.
use super::*;
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

pub fn run(destination: PathBuf, apply: bool, no_automatic_memory: bool) -> Result<()> {
    let root = std::path::absolute(&destination)?;
    ensure!(root.file_name().is_some(), "choose a workspace folder");
    if !root.try_exists()? {
        let parent = root
            .parent()
            .context("choose a local parent")?
            .canonicalize()?;
        ensure!(
            workspace::discover(None, &parent)?.is_none(),
            "already inside a workspace. Open its root instead"
        );
        ensure!(
            !parent.ancestors().any(|a| a.join(".git").exists()),
            "choose a new path outside a source checkout"
        );
        setup::install(
            &root,
            serde_json::from_value(json!({"layout":2, "no_automatic_memory":no_automatic_memory}))?,
            apply,
            setup::Preview::Guide,
        )?;
        if !apply {
            println!("Preview only. Use --apply to create this workspace.");
            return Ok(());
        }
    } else {
        ensure!(
            !fsutil::is_link(&root)? && workspace::check_layout(&root)? && root.join(DB).is_file(),
            "No complete local workspace here. Keep existing files intact. Open the correct root, or use adopt from a separate workspace for ordinary project folders."
        );
    }
    ensure!(
        enrolled::open(&root)?.is_none() && !root.join(".okhema/remote.json").try_exists()?,
        "Use the enrolled or remote client's workspace and brief commands. No setup changes made."
    );
    let db = connect(&root.join(DB), false)?;
    let plan = setup::load(&root)?;
    ensure!(
        matches!(plan.work, work::Backend::Local { .. }),
        "Use the configured work adapter to resume here."
    );
    plugins::guard(&db, &plan)?;
    let enabled = memory::assisted::automatic::enabled(&db, &root)?;
    ensure!(
        !no_automatic_memory || !enabled,
        "--no-automatic-memory cannot change an existing workspace. To stop automatic pickup here use recall automatic off."
    );
    setup::doctor(&root, &db)?;
    println!(
        "Automatic Memory is {}.",
        if enabled { "on" } else { "off" }
    );
    let id: String = db.query_row("SELECT id FROM workspace WHERE singleton=1", [], |r| {
        r.get(0)
    })?;
    drop(db);
    // Use the invoking, trusted program. Never launch an executable discovered in a folder.
    let exe = env::current_exe()?;
    let second = Command::new(&exe)
        .arg("-C")
        .arg(&root)
        .arg("workspace")
        .output()?;
    ensure!(
        second.status.success() && serde_json::from_slice::<Value>(&second.stdout)?["id"] == id,
        "fresh process could not confirm workspace identity"
    );
    let mut client = Command::new(exe)
        .arg("-C")
        .arg(&root)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut pipe = client.stdin.take().context("MCP input")?;
    for (n, method, params) in [
        (
            1,
            "initialize",
            json!({"protocolVersion":"2025-06-18","clientInfo":{"name":"Okhema","version":env!("CARGO_PKG_VERSION")},"capabilities":{}}),
        ),
        (2, "tools/list", json!({})),
        (3, "tools/call", json!({"name":"brief","arguments":{}})),
    ] {
        writeln!(
            pipe,
            "{}",
            json!({"jsonrpc":"2.0","id":n,"method":method,"params":params})
        )?;
        if n == 1 {
            writeln!(
                pipe,
                "{}",
                json!({"jsonrpc":"2.0","method":"notifications/initialized"})
            )?;
        }
    }
    drop(pipe);
    let output = client.wait_with_output()?;
    ensure!(output.status.success(), "read-only MCP failed");
    let replies = String::from_utf8(output.stdout)?
        .lines()
        .map(serde_json::from_str::<Value>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let reply = |n: i64| {
        replies
            .iter()
            .find(|v| v["id"] == n)
            .and_then(|v| v.get("result"))
            .context("missing MCP result")
    };
    reply(1)?;
    let tools: Vec<_> = reply(2)?["tools"]
        .as_array()
        .context("no advertised tools")?
        .iter()
        .filter_map(|v| v["name"].as_str())
        .collect();
    let pickup = reply(3)?;
    ensure!(
        tools.contains(&"brief")
            && pickup["isError"] != true
            && pickup["content"][0]["text"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
        "cannot read brief in a fresh client"
    );
    println!(
        "Workspace {id} · {}\nRead-only MCP verified in a fresh process. Available tools: {}\nNo external app connection was assumed. Run brief from the intended client to verify its access.",
        root.display(),
        tools.join(", ")
    );
    Ok(())
}
