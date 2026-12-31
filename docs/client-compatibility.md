# Client compatibility

Use a [scoped connection](connectors.md) when an assistant needs one project. Start with a local read. A wake-up is optional and needs a separate delivery grant.

| Client or transport | What the checks exercise | What still depends on your setup |
|---|---|---|
| Local MCP over stdio | Legacy initialization, modern per-request metadata, discovery, typed results and revocation on open pipes | The client must launch a command on the workspace host and pass the credential file reference. |
| OpenBot host v0.98.1 | Custom stdio launch fields and a local receiver using the Standard Webhooks signature and routine filter rules | A running host, actual account, routine, relay, permission settings and notification destination |
| Hermes Agent v1.1.2 | Generated YAML, environment, included tools, a real SDK call and a local receiver using the generic gateway signature and route rules | The selected profile, gateway, account grants and delivery channels |
| Remote-only assistants | No direct stdio connection | A separately authorized adapter must enforce the same identity, project, capability and revocation rules. |

The app rows are **contract checks** against the linked versions. No vendor account, hosted bot, mobile notification or end-to-end app installation is tested. Keep app permissions and schedules separate. Anyone with independent shell access to the workspace may have broader access.

## Read a project over stdio

1. Preview and approve a grant using the [connection guide](connectors.md). Use an absolute path outside the workspace for a new credential file. Keep it readable only by the selected local account.
2. Run `okhema -C <workspace> client test <id>`. Check `connected`, `scope` and `capabilities`. The `configuration` object contains launch settings. The environment reference is a path. Never paste the file contents into a command line, assistant prompt or configuration snippet.
3. Run the client from a new session. Compare `tools/list` with the approved capabilities. Delivery is a subscription setting and does not add a tool. If you granted a role, call `role_read` with `{}`. Verify a tool outside the grant is refused.
4. For a handoff, repeat the preview and grant with another client ID and fresh credential path. Compare the two results, revoke the original client, then check the open session loses access. Native app approvals and active work ownership are separate.

### OpenBot

Use the host's **custom stdio client** settings. Set the command to `configuration.server.command`, enter each item of `configuration.server.args` as one argument in order, and enter `OKHEMA_CLIENT_SECRET_FILE` with the path from `configuration.server.env`. Keep paths with spaces as single values. Test from the machine running the host. OpenBot's own MCP server exposes OpenBot tools to clients and points in the opposite direction.

Pinned references for the [launch environment](https://github.com/openbot-hub/openbot/blob/v0.98.1/src/backend/mcp-provider-shapes.ts) and [stdio probe](https://github.com/openbot-hub/openbot/blob/v0.98.1/src/backend/mcp-probe.ts) show the mapping. If a client cannot pass a server-specific environment reference, leave that connection disabled.

### Hermes

Parse the `configuration.hermes_yaml` string and inspect its `mcp_servers.okhema` entry. Merge that entry into the intended profile after checking for a name conflict. Preserve unrelated server entries. Keep the exact argument vector, environment path and `tools.include` list. The include list helps the client present tools. The server independently checks every grant. Use the [Hermes MCP test](https://hermesagent.com/docs/user-guide/features/mcp) and confirm the effective [profile](https://hermesagent.com/docs/user-guide/features/personality). The [pinned configuration source](https://github.com/NousResearch/hermes-agent/blob/v1.1.2/hermes_cli/mcp_config.py) describes its server map.

## Protocol details

- [MCP 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning) accepts direct requests and optional [discovery](https://modelcontextprotocol.io/specification/2026-07-28/server/discover). Include both metadata fields below on **every** request. Capabilities and identity are informational. The local credential determines access.
- [Stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio) uses one UTF-8 JSON-RPC message per line. Each line, including its delimiter, can be up to 1 MiB. Use an integer ID or a string ID up to 1,024 bytes. Keep IDs distinct while requests are pending. A single worker handles tools in order. Cancellation suppresses a pending response and can stop an active read subprocess. A write already underway may complete. Check the original receipt before retrying.
- Modern discovery and list replies have `cacheScope: "private"` and `ttlMs: 0`. Refresh the list after a grant change. A version mismatch returns `-32022` and the supported versions. Missing required metadata returns `-32602`. Modern results include `resultType: "complete"`. Session initialization and ping belong to the legacy protocol.
- The legacy `initialize` request negotiates 2025-11-25, 2025-06-18, 2025-03-26 or 2024-11-05. A legacy client should check the selected version before proceeding. Modern stdio and the legacy handshake do not create an HTTP endpoint.

A complete discovery request fits on one line.

```json
{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}
```

## Optional signed wake-ups

Try the feed first. For webhook delivery use a fixed HTTPS destination and an independent, owner-only signing file outside the workspace. Use `whsec_` followed by standard base64 for a random 32-byte key. Never share the MCP credential as a webhook key. Test with a local recording receiver and fictional events before authorizing any live effects.

The sender signs the exact JSON bytes with the [Standard Webhooks](https://www.standardwebhooks.com/) headers `webhook-id`, `webhook-timestamp` and `webhook-signature`. The timestamp header is Unix time in seconds for this attempt. The body timestamp is the original event time. Each retry keeps the original delivery ID and body. An example of the logical body follows. IDs and subjects are opaque per recipient.

```json
{"v":1,"id":"sample-id","type":"run.settled","timestamp":"2026-08-01T12:00:00Z","data":{"subject":"sample-subject","revision":1}}
```

**OpenBot routine.** Choose the [Standard Webhooks sender format](https://github.com/openbot-hub/openbot/blob/v0.98.1/docs/webhooks.md#standard-webhooks-senders). Use the same routine secret on both ends. Match `type` to the event name. A filter reads from the whole signed body, so `/data/revision` selects the number above. A paused routine or a filter mismatch can still return 202. The host retains delivery receipts for seven days. The [local script routine](https://github.com/openbot-hub/openbot/blob/v0.98.1/docs/automation.md) does not provide the same retry guarantee.

**Hermes gateway.** Select the exact route and profile, enable it and use `signature: generic` with the matching shared secret. For example, the fixture routes `run.settled` to `/p/demo/webhooks/check`. The [pinned gateway](https://github.com/NousResearch/hermes-agent/blob/v1.1.2/gateway/platforms/webhook.py) uses the body’s `type` for this payload. Check the route’s allowed events and filters. An ignored event may receive a success response. The gateway uses a one-hour cache on some paths and [bounded replay records](https://github.com/NousResearch/hermes-agent/blob/v1.1.2/gateway/platforms/webhook_replay.py).

Treat a 2xx as transport acceptance only. Check the intended route, resulting run and destination evidence separately. Enable automatic retries only after verifying deduplication for that destination and window. After an uncertain send, reconcile the original effect first.

## Reproduce the checks

Use the candidate executable on a clean test machine. The Python checks use pinned test dependencies through [uv](https://docs.astral.sh/uv/). They create disposable workspaces. The webhook test binds only to 127.0.0.1 and sends only to its own two receivers. Neither tool is needed to run Okhema.

```sh
cargo test --locked --test mcp_modern
uv run scripts/test-mcp.py /absolute/path/to/okhema
uv run scripts/test-webhooks.py /absolute/path/to/okhema
```

The [MCP check](../scripts/test-mcp.py) parses the emitted YAML, converts launch fields to host records, validates JSON Schema 2020-12, runs the Python SDK and an independent modern wire client, then checks revocation. The [receiver check](../scripts/test-webhooks.py) validates real local deliveries with the Standard Webhooks library and a separate Python HMAC verifier. It rejects stale timestamps and changed signatures, IDs and bytes, tests filters, and verifies duplicate input does not produce duplicate delivery.
