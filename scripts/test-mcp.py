# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp==1.30.0", "jsonschema==4.26.0", "PyYAML==6.0.5"]
# ///
"""Check a built binary with independent local clients.

Run uv run scripts/test-mcp.py <path-to-okhema>. Uses synthetic data and local
pipes. These are configuration and protocol checks, not hosted app tests.
"""

import asyncio
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from jsonschema import Draft202012Validator
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from mcp.shared.exceptions import McpError
import yaml


MODERN = "2026-07-28"
EXE = Path(sys.argv[1]).resolve(strict=True)
SCOPE = "Projects/one"
GUIDANCE = "Review text only. Leave publication on hold."


def cli(work, *args):
    result = subprocess.run(
        [EXE, *args], cwd=work, capture_output=True, check=True, timeout=45,
        encoding="utf-8",
    )
    return json.loads(result.stdout) if args[0] == "client" else result.stdout


def grant(work, client):
    key = work.parent / f"{client} key"
    add = ("client", "add", client, "--scope", SCOPE, "--role", "writer",
           "--secret-file", key)
    preview = cli(work, *add)
    assert not key.exists()
    cli(work, *add, "--apply", preview["preview_digest"])
    settings = cli(work, "client", "test", client)
    assert settings["connected"] and settings["capabilities"] == ["role_read"]
    config = settings["configuration"]
    # Hermes Agent v1.1.2, hermes_cli/mcp_config.py. Independently parse the
    # output as YAML. Execute its fields directly, without shell interpolation.
    hermes = yaml.safe_load(config["hermes_yaml"])["mcp_servers"]["okhema"]
    assert hermes.pop("tools") == {"include": ["role_read"]}
    assert hermes == config["server"]
    # OpenBot v0.98.1, src/backend/mcp-probe.ts. Validate the command,
    # argument vector and launch environment used by its stdio transport.
    server = config["server"]
    assert set(server) == {"command", "args", "env"}
    assert Path(server["command"]).samefile(EXE)
    assert server["args"][0] == "-C" and Path(server["args"][1]).samefile(work)
    assert server["args"][2:] == ["mcp", "--client", client]
    assert set(server["env"]) == {"OKHEMA_CLIENT_SECRET_FILE"}
    assert Path(server["env"]["OKHEMA_CLIENT_SECRET_FILE"]).samefile(key)
    # The host stores environment entries as key/value pairs. It reconstructs
    # a mapping before launching the stdio transport.
    host = {
        "transport": "stdio",
        "command": server["command"],
        "args": list(server["args"]),
        "env": [{"key": k, "value": v} for k, v in server["env"].items()],
    }
    assert host["env"][0]["key"] == "OKHEMA_CLIENT_SECRET_FILE"
    return hermes, host


def request(idx, method, **params):
    params["_meta"] = {
        "io.modelcontextprotocol/protocolVersion": MODERN,
        "io.modelcontextprotocol/clientCapabilities": {},
    }
    return {"jsonrpc": "2.0", "id": idx, "method": method, "params": params}


def wire(work, host):
    assert host["transport"] == "stdio"
    environment = {entry["key"]: entry["value"] for entry in host["env"]}
    frames = [
        request(1, "tools/call", name="role_read", arguments={}),
        request(2, "server/discover"),
        request(3, "tools/list"),
        request(4, "tools/call", name="work_claim", arguments={}),
        request(5, "tools/call", name="role_read", arguments={"scope": "other"}),
        request(6, "tools/list"),
    ]
    frames[-1]["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] = "2100-01-01"
    process = subprocess.run(
        [host["command"], *host["args"]], cwd=work.parent,
        env={**os.environ, **environment}, timeout=30, capture_output=True,
        input="".join(json.dumps(frame) + "\n" for frame in frames),
        encoding="utf-8", check=True,
    )
    assert not process.stderr
    replies = [json.loads(row) for row in process.stdout.splitlines()]
    assert [r["id"] for r in replies] == list(range(1, 7))
    for reply in replies[:3]:
        result = reply["result"]
        assert result["resultType"] == "complete"
        assert result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"] == "okhema"
    role = replies[0]["result"]["structuredContent"]
    assert role == json.loads(replies[0]["result"]["content"][0]["text"])
    assert role["text"] == GUIDANCE and role["action_authorized"] is False
    assert MODERN in replies[1]["result"]["supportedVersions"]
    for reply in replies[1:3]:
        assert reply["result"]["cacheScope"] == "private" and reply["result"]["ttlMs"] == 0
    descriptor, = replies[2]["result"]["tools"]
    assert descriptor["name"] == "role_read"
    schema = descriptor["inputSchema"]
    Draft202012Validator.check_schema(schema)
    validator = Draft202012Validator(schema)
    assert validator.is_valid({}) and not validator.is_valid({"scope": "other"})
    assert replies[3]["error"] == replies[4]["error"]
    assert replies[5]["error"]["code"] == -32022
    return role


async def sdk(work, params, expected):
    # ClientSession performs the legacy handshake, then sends typed requests.
    async with stdio_client(StdioServerParameters(**params)) as (rx, tx):
        async with ClientSession(rx, tx) as session:
            ready = await session.initialize()
            assert ready.protocolVersion == "2025-11-25"
            tools = (await session.list_tools()).tools
            assert [tool.name for tool in tools] == ["role_read"]
            result = await session.call_tool("role_read", {})
            assert not result.isError and result.structuredContent == expected
            cli(work, "client", "revoke", "alpha")
            for request_fn in (session.list_tools, lambda: session.call_tool("role_read", {})):
                try:
                    await request_fn()
                except McpError as exc:
                    assert exc.error.code == -32602 and exc.error.message == "unavailable"
                else:
                    raise AssertionError("revoked client retained access")


def main():
    with tempfile.TemporaryDirectory(prefix="workspace test ") as folder:
        work = Path(folder) / "sample"
        cli(work.parent, "setup", work.name, "--apply")
        (work / SCOPE).mkdir(parents=True, exist_ok=True)
        (work / "Roles").mkdir(exist_ok=True)
        (work / "Roles/writer.md").write_text(GUIDANCE, encoding="utf-8")
        hermes, server = grant(work, "alpha")
        _, replacement = grant(work, "beta")
        expected = wire(work, server)
        asyncio.run(asyncio.wait_for(sdk(work, hermes, expected), 45))
        assert wire(work, replacement) == expected
        print("Passed MCP SDK 1.30.0, 2026-07-28 stdio, schema, scoped handoff, "
              "revocation, Hermes v1.1.2 YAML and OpenBot v0.98.1 launch fields.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    main()
