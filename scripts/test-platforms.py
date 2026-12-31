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
            wordmark = page.locator("#brand svg")
            assert wordmark.is_visible() and wordmark.get_attribute("aria-label") == "Memory"
            assert wordmark.locator("text:visible").all_text_contents() == ["Memory"]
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



def upgrade(base, exe):
    """Rehearse the layout 2 transition on a new 1.6.0 workspace only."""
    import shutil
    import tarfile
    import urllib.request
    import zipfile

    archives = {
        "aarch64-unknown-linux-gnu.tar.gz": "a28c18f73f39b69e7b4f7deb6d797914cbfdd1670f185903ad6f08e7051a4d83",
        "x86_64-unknown-linux-gnu.tar.gz": "20b736029bfcbb2cea2ce3b918653a031703c2c23a762309b865a1a600a2c11c",
        "aarch64-apple-darwin.tar.gz": "96c7d706795abd17504e24825f91761a257d9224d0c783a7875648c8489d5a62",
        "x86_64-apple-darwin.tar.gz": "842a26c4a770c6cdce5b6c02a23411074b43974397e39ab9c969c9249e611974",
        "x86_64-pc-windows-msvc.zip": "2631bbf6f834b7b4b185ca1d1eb7a5a83bdb67c50fa968146d0c94d3784c2651",
    }
    arch = "aarch64" if platform.machine() in ("arm64", "aarch64") else "x86_64"
    target = "apple-darwin.tar.gz" if MAC else "unknown-linux-gnu.tar.gz"
    suffix = "x86_64-pc-windows-msvc.zip" if WINDOWS else f"{arch}-{target}"
    archive = base / f"okhema-1.6.0-{suffix}"
    url = "https://github.com/skigsy/Okhema/releases/download/v1.6.0/" + archive.name
    urllib.request.urlretrieve(url, archive)
    assert digest(archive) == archives[suffix]
    old = base / exe.name
    if WINDOWS:
        with zipfile.ZipFile(archive) as package:
            old.write_bytes(package.read(exe.name))
    else:
        with tarfile.open(archive) as package:
            old.write_bytes(package.extractfile("./okhema").read())
        old.chmod(0o700)

    desk = base / "Desk"
    run(old, "init", desk, "--apply")
    handoffs, = desk.glob("*/Handoffs")
    policy, = desk.glob(".okhema/*/automatic.json")
    limits = "Wait for a signed proof."
    for job in ("proof", "ink"):
        run(old, "-C", desk, "work", "claim", job, "one", f"Projects/{job}", "--brief", "Check copy")
        run(old, "-C", desk, "memory", "enable", job, job, "--limits", limits)
        (handoffs / f"{job}.md").write_text("Eight confirmed. Hold printing.", encoding="utf-8")
        run(old, "-C", desk, "work", "checkpoint", job, "one", "Count checked")
    run(old, "-C", desk, "memory", "off", "ink")
    pickup = ["memory", "pickup", "Projects/proof"]
    before = json.loads(run(old, "-C", desk, *pickup))
    assert before["receipt"] and before["limits"] == limits
    assert before["sha256"] == digest(handoffs / "proof.md")
    state = digest(policy)
    backup = shutil.copytree(desk, base / "backup")
    handoffs.parent.rename(desk / "Memory")
    policy.parent.rename(desk / ".okhema/recall")
    options = ["--instructions", "--include", "Memory/Handoffs/proof.md"]
    review = json.loads(run(exe, "-C", desk, "update-plan", *options))
    plan = review["plan"]
    assert not plan["blockers"] and not plan["migrations"] and plan["schema"] == 13
    assert plan["installed"]["sha256"] == digest(old) and plan["candidate"]["sha256"] == digest(exe)
    run(exe, "-C", desk, "upgrade", *options, "--plan", review["sha256"])
    restored = shutil.copytree(backup, base / "restored")
    for folder, binary in ((desk, exe), (restored, old)):
        local = folder / ".okhema/bin" / exe.name
        assert digest(local) == digest(binary) and "Ready" in run(local, "-C", folder, "doctor")
        after = json.loads(run(local, "-C", folder, *pickup))
        for key in ("receipt", "sha256", "limits", "handoff", "action_authorized"):
            assert after[key] == before[key], key
        assert json.loads(run(local, "-C", folder, "memory", "status", "ink"))["enabled"] is False
        current, = folder.glob(".okhema/*/automatic.json")
        assert digest(current) == state
    print("1.6.0 layout 2 upgrade and rollback passed with receipt, hold, pause and policy intact")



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
    if "--upgrade" in sys.argv:
        upgrade(base, exe)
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
