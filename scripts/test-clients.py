# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
"""Portable packaged-client smoke test. Standard library only, no external effects."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def exercise(binary, base):
    root = base / "test workspace"
    scope = "Projects/guide"
    settings = dict(os.environ, OKHEMA_PROFILE_HOME=str(base / "profile"))
    settings.pop("OKHEMA_CLIENT_SECRET_FILE", None)

    def run(*args, client=None, ok=True, target=root):
        env = settings.copy()
        if client:
            env["OKHEMA_CLIENT_SECRET_FILE"] = str(base / client)
        proc = subprocess.run(
            [binary, *args], cwd=target, capture_output=True, env=env,
            text=True, encoding="utf-8", timeout=90,
        )
        if (proc.returncode == 0) != ok:
            raise AssertionError((args, proc.returncode, proc.stderr))
        if not ok:
            assert not proc.stdout
            return
        return proc.stdout

    def load(*args, **kw):
        return json.loads(run(*args, **kw))

    def apply(*args):
        digest = load(*args)["preview_digest"]
        return load(*args, "--apply", digest)

    def call(client, name, *, ok=True, key=None, **arguments):
        output = run("client", "call", client, name, "--json",
                     json.dumps(arguments), client=key or client, ok=ok)
        if ok:
            result = json.loads(output)
            assert result["action_authorized"] is False
            return result

    run("init", str(root), "--apply", target=base)
    (root / scope).mkdir(parents=True)
    (root / "Roles").mkdir(exist_ok=True)
    (root / "Roles/editor.md").write_text("Report only verified facts.", encoding="utf-8")
    note = root / scope / "STATUS.md"
    note.write_text("Goal: Print the winter guide.\nCorrection: replaces L1 with print the summer guide.\n"
                    "Reason: Readers need updated routes.\nPriority: Use blue ink.\n"
                    "Hold: L4 until the proof arrives.\n", encoding="utf-8")
    run("work", "claim", "issue", "writer", scope, "--brief", "Check the proof")
    (root / "Memory/Handoffs/issue.md").write_text(
        "# Guide\n\n## Verification\n\nThe proof is incomplete.\n\n## Next\n\nVerify the ink.\n", encoding="utf-8")
    run("work", "checkpoint", "issue", "writer", "First proof")
    results = []
    for client in ["alpha", "beta"]:
        apply("client", "add", client, "--scope", scope, "--source", "STATUS.md",
              "--role", "editor", "--job", "issue", "--capability", "memory_focus",
              "--capability", "memory_propose", "--capability", "work_context",
              "--secret-file", str(base / client))
        assert load("client", "test", client)["connected"]
        view = call(client, "memory_focus", scope=scope)
        call(client, "memory_focus", scope="Projects/other", ok=False)
        call(client, "work_context", scope=scope, job="other", ok=False)
        work = call(client, "work_context", scope=scope, job="issue")
        role = call(client, "role_read")
        assert "summer" in json.dumps(view) and "verified facts" in role["text"]
        results.append((view, work, role))
    assert results[0] == results[1]
    evidence = view["evidence"][0]
    suggestion = dict(scope=scope, kind="correction", request_id="proof-7",
                      source_ref=evidence["source_ref"], source_revision=evidence["revision"],
                      summary="Draft only: verify paper size.", reason="A second edition is planned.")
    receipt = call("beta", "memory_propose", **suggestion)
    assert call("beta", "memory_propose", **suggestion) == receipt
    call("beta", "memory_propose", ok=False, **dict(suggestion, reason="Conflicting content"))
    assert "paper size" not in json.dumps(call("alpha", "memory_focus", scope=scope))
    review = load("client", "suggestions", "inspect", "1")
    run("client", "suggestions", "accept-for-review", "1", "--revision", "stale", ok=False)
    draft = load("client", "suggestions", "accept-for-review", "1", "--revision", review["revision"])
    assert not draft["published"] and "paper size" not in note.read_text(encoding="utf-8")
    run("client", "revoke", "alpha")
    call("alpha", "role_read", ok=False)
    assert call("beta", "role_read") == role
    run("work", "check", "issue", "writer", scope)
    run("work", "transfer", "issue", "writer", "receiver", "The first process stopped")
    run("work", "check", "issue", "writer", scope, ok=False)
    run("work", "check", "issue", "receiver", scope)
    apply("client", "rotate", "beta", "--secret-file", str(base / "rotated"))
    call("beta", "role_read", ok=False)
    assert call("beta", "role_read", key="rotated") == role
    copy = base / "moved"
    shutil.copytree(root, copy)
    run("client", "call", "beta", "role_read", client="rotated", target=copy, ok=False)
    note.write_text("Unreviewed replacement", encoding="utf-8")
    call("beta", "memory_focus", key="rotated", scope=scope, ok=False)
    run("client", "revoke", "beta")
    print("PASS: scoped reads, review, transfer, rotation, relocation, stale evidence and revocation")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Do not run with Python assertions disabled")
    with tempfile.TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(strict=True), Path(directory).resolve())
