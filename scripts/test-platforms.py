# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
"""Exercise the pinned downloads from a disposable directory, outside the checkout."""

import hashlib
import json
import os
import platform
import re
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
WINDOWS = sys.platform == "win32"
MAC = sys.platform == "darwin"


def run(*args, stdin=None, reject=False):
    proc = subprocess.run(args, input=stdin, capture_output=True, encoding="utf-8",
                          errors="replace", timeout=120)
    if (proc.returncode != 0) != reject:
        raise RuntimeError(f"{args} exited {proc.returncode}\n{proc.stdout}\n{proc.stderr}")
    return proc.stderr if reject else proc.stdout


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def mcp(cli):
    requests = [
        ("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                        "clientInfo": {"name": "platform-test", "version": "1"}}),
        ("notifications/initialized", {}),
        ("tools/list", {}),
        ("tools/call", {"name": "find", "arguments": {"phrase": "kingfisher"}}),
        ("tools/call", {"name": "work_claim", "arguments": {
            "id": "denied", "owner": "other", "path": "Projects/denied", "brief": "test"}}),
    ]
    lines = []
    for i, (method, params) in enumerate(requests):
        msg = {"jsonrpc": "2.0", "method": method, "params": params}
        if not method.startswith("notifications/"):
            msg["id"] = i
        lines.append(json.dumps(msg))
    output = cli("mcp", stdin="\n".join(lines) + "\n")
    replies = {r["id"]: r for r in map(json.loads, output.splitlines())}
    assert replies[0]["result"]["protocolVersion"] == "2025-06-18"
    tools = replies[2]["result"]["tools"]
    assert tools and all(t["annotations"]["readOnlyHint"] for t in tools)
    assert "kingfisher" in replies[3]["result"]["content"][0]["text"]
    assert "error" in replies[4] or replies[4]["result"]["isError"]
    assert "denied" not in cli("work", "status")
    print(f"MCP search and write refusal passed with {len(tools)} read-only tools")


def graph(page_path):
    from playwright.sync_api import sync_playwright

    with sync_playwright() as pw:
        for engine in ([pw.webkit, pw.chromium] if MAC else [pw.chromium]):
            browser = engine.launch()
            page = browser.new_page(reduced_motion="reduce")
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            # Block network traffic without disabling local file navigation in WebKit.
            page.route(re.compile(r"^https?://"), lambda route: route.abort())
            page.goto(page_path.as_uri())
            node = page.locator("#graph .node:visible").first
            node.wait_for()
            title = node.text_content()
            node.press("Enter")
            page.locator("#reader article:visible").wait_for()
            assert title in page.locator("#reader").inner_text()
            page.locator("#closePane").click()
            page.locator("#filter").click()
            page.locator("#search").fill("no-such-note-123456")
            page.locator("#empty").wait_for()
            page.locator("#search").fill("")
            node.wait_for()
            assert not errors, errors
            print(f"Offline graph navigation and filtering passed in {engine.name} {browser.version}")
            browser.close()


def schedule(cli):
    preview = cli("schedule")
    assert "run-checks every 5 minutes" in preview
    name = re.search(r"Install (okhema-[a-f0-9]{16}):", preview)[1]
    assert name in cli("schedule", "--remove")
    # Never register a timer on a developer machine.
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        return
    if MAC:
        query = ["launchctl", "list", name]
    elif WINDOWS:
        query = ["schtasks.exe", "/Query", "/TN", name, "/XML"]
    else:
        if not Path(f"/run/user/{os.getuid()}/bus").exists():
            print("No user systemd bus. Verified timer preview only.")
            return
        query = ["systemctl", "--user", "is-enabled", name + ".timer"]
    run(*query, reject=True)
    cli("schedule", "--apply")
    try:
        run(*query)
    finally:
        cli("schedule", "--remove", "--apply")
    run(*query, reject=True)
    print("Native timer registration, lookup and removal passed")


def exercise(base):
    bin_dir = base / "Tools here"
    os.environ["OKHEMA_INSTALL_DIR"] = str(bin_dir)
    os.environ["OKHEMA_PROFILE_HOME"] = str(base / "profile")
    os.environ.pop("OKHEMA_ARCHIVE", None)
    exe = bin_dir / ("okhema.exe" if WINDOWS else "okhema")
    if WINDOWS:
        run("pwsh", "-NoProfile", "-File", REPO / "install.ps1")
    else:
        run("sh", REPO / "install.sh")
        assert os.access(exe, os.X_OK)
        if MAC:
            assert run("lipo", "-archs", exe).strip() == platform.machine()
            assert run("zsh", "-f", "-c", '"$1" --version', "test", exe) == run(exe, "--version")
    print(platform.platform(), platform.machine(), run(exe, "--version").strip(), digest(exe))
    assert digest(exe) in run(exe, "release").lower()

    root = base / "Field notes café"
    run(exe, "open", root)
    assert not root.exists()
    assert "Read-only MCP verified" in run(exe, "open", root, "--apply")
    local = root / ".okhema/bin" / exe.name
    assert digest(local) == digest(exe)

    def cli(*args, **kwargs):
        return run(exe, "-C", root, *args, **kwargs)

    assert "Ready" in cli("doctor")
    assert json.loads(cli("profile", "status"))["automatic_active"]
    if not WINDOWS:
        profile = base / "profile"
        profile.mkdir(mode=0o700, exist_ok=True)
        profile.chmod(0o755)
        assert "owner-only" in cli("profile", "status", reject=True)
        profile.chmod(0o700)
        assert json.loads(cli("profile", "status"))["automatic_active"]
    note = root / "Projects/Field report.md"
    note.write_text("A kingfisher flew over the lake.", encoding="utf-8")
    cli("index", note)
    mcp(cli)
    note.write_text("Survey pending.", encoding="utf-8")
    result = cli("find", "kingfisher", "--json")
    assert "stale" in result and "flew over" not in result
    cli("work", "claim", "review", "one", "Projects/site", "--brief", "Review the site")
    assert "waiting" in cli("work", "claim", "second", "two", "Projects/site", "--brief", "Wait")
    assert "wrong owner" in cli("work", "check", "review", "two", "Projects/site", reject=True)
    cli("register", "field", "ops", "Check the note", "--watch", note)
    assert "field · ok" in cli("run-checks")
    cli("run", "proof", "Check the field note", "--system", "field", "--provider", "receipt")
    assert "Recorded state ok" in cli("handoff-read", "proof")
    snapshot = base / "backup.sqlite"
    cli("snapshot", snapshot)
    with sqlite3.connect(snapshot.as_uri() + "?mode=ro", uri=True) as db:
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
    db.close()
    print("Workspace, permissions, stale search, claims, checks, offline receipt and snapshot passed")
    schedule(cli)
    run(exe, "trial", "badges", "badges", "--apply")
    proof = json.loads(run(exe, "-C", "badges", "recall", "pickup", "Projects/studio"))
    assert proof["learning"]["outcome"] == "mismatch" and proof["action_authorized"] is False
    if "--browser" in sys.argv:
        graph(base / "badges/Memory.html")
    exe.unlink()
    assert not exe.exists() and "Ready" in run(local, "-C", root, "doctor")
    assert "Recorded state ok" in run(local, "-C", root, "handoff-read", "proof")
    print("Removed the external command and reopened the workspace with its own copy")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run Python with assertions enabled")
    start = Path.cwd()
    with tempfile.TemporaryDirectory(prefix="ok-test-") as folder:
        base = Path(folder).resolve()
        if any((p / ".okhema").exists() for p in base.parents):
            raise RuntimeError("Choose a temporary directory outside any workspace")
        os.chdir(base)
        try:
            exercise(base)
        finally:
            os.chdir(start)
