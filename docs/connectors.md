# Change assistants and keep the work

One project can outlast a client, its chat history and its login. Start with the local command. Add a connection only when another reader needs it.

## Read your project

Run `okhema context Projects/guide --json` from a local workspace with a real `Projects/guide` directory. Use the project's exact spelling and your configured projects folder. The local reader checks project instructions, status and README files where present. Add `--topic layout` to focus the question. Check the cited revision, line numbers, unresolved holds and limits before acting. If a source is incomplete or no longer eligible, check the original. Never use a previous answer as proof of a current decision.

## Grant one reader

The following commands use a disposable Solo workspace. Create an empty folder for the example, enter it and run the commands with Okhema on PATH. The parent directory of the credential must be local and private. In production use a dedicated secret directory outside the workspace. Keep it outside version control, backups shared with others and sync folders.

```sh
okhema init studio --apply
cd studio
mkdir -p Projects/guide Roles
printf '%s\n' 'Goal: Print the winter guide.' 'Correction: replaces L1 with print the summer guide.' 'Reason: Routes changed.' 'Priority: Use blue ink.' 'Hold: L4 until the proof arrives.' > Projects/guide/STATUS.md
printf '%s\n' 'Explain changes and preserve holds.' > Roles/editor.md
okhema context Projects/guide --json
key="$(cd .. && pwd)/reader.key"
okhema client add reader --scope Projects/guide --source STATUS.md --role editor --capability memory_focus --secret-file "$key"
```

The last command previews the scope, source revisions, capabilities, current role text, destination and previous grant if any. Check the actual source documents before approval. Review the JSON manually. Repeat that command with `--apply DIGEST`, replacing DIGEST with the exact `preview_digest`. Do not pass the credential itself on the command line. A changed review requires a new preview.

```sh
okhema client test reader
export OKHEMA_CLIENT_SECRET_FILE="$key"
okhema client call reader role_read
okhema client call reader memory_focus --json '{"scope":"Projects/guide"}'
```

PowerShell accepts the same Okhema arguments. Create the folders with `New-Item -ItemType Directory -Path Projects/guide,Roles`, write the two text files in UTF-8, set `$key = Join-Path (Resolve-Path ..) 'reader.key'` and set `$env:OKHEMA_CLIENT_SECRET_FILE = $key`. Use single quotes around JSON.

The test command returns a generic server object and a Hermes YAML snippet under `configuration`. Review the executable path, arguments, environment variable pointing to the secret file and included tools. Copy only the relevant entry into a trusted local client. Stop and review any conflicting existing entry. Okhema leaves application files untouched. Restart the client and ask it to cite the correction and identify the unresolved hold. The returned `action_authorized` is always false.

A credential authenticates one connection. An assistant running as the owner with unrestricted filesystem or shell access may also read private files or invoke the owner's CLI. Use an isolated OS account or separate trusted host and a restricted, owner-controlled transport for untrusted software. Do not expose an owner shell, pass credentials through the model or publish the command host on the Internet.

## Contract version 1

The scoped stdio command is `okhema -C WORKSPACE mcp --client ID` with `OKHEMA_CLIENT_SECRET_FILE` set in the process environment. Local `client call` uses the same dispatcher. Mixing in legacy work or dispatch switches is rejected. Use [the compatibility table](client-compatibility.md) for protocol versions and the exact level of app testing. Unscoped `mcp` continues to expose its original, workspace-wide operations.

| Capability | Selection and behavior |
|---|---|
| `memory_focus` | Repeat `--source` for project-relative Markdown files. Supply the exact scope and optionally a topic. Inspect current and older directions separately. |
| `memory_pickup` | Select a job with `--job` and keep its original Memory selection active. Supply the exact scope, optional topic and alternate wording. Solo only. |
| `work_context` | Grant the exact job. Supply scope and, for multiple jobs, the job ID. A terminal worker can have an unverified result. A matching, current destination receipt is required to establish the effect. |
| `profile_preview` | Select topics with `--topic`. Request scope and one granted topic. The receiver comes from the connection. A preference carries exceptions and cannot approve work. |
| `role_read` | Implied by `--role editor` for `Roles/editor.md`. Use one regular UTF-8 file up to 16 KiB. No path argument. Text is guidance only. |
| `memory_propose` | Requires focus permission and selected evidence. Enqueues a draft only. See below. |
| `events_since`, `delivery` | Optional [local feed and signed delivery](connector-events.md). Acknowledgment confirms transport only. |

Repeat `--capability`, `--source`, `--topic` and `--job` for separate entries. Use `--expires` for an absolute Unix expiry in seconds. Check `tools/list` for exact supported input shapes. [Wire examples](../examples/clients.json) use fictional data. An unavailable resource, changed pin or ungranted operation returns a generic failure. Verify a second project is unavailable before trusting the connection.

On hosts with independent enrollment, use `--enrolled` only for a verified local authority with an approved read-only adapter and explicit project mapping. The supported set is limited to authorized notes, profile, role and proven work reads. No access to private owner pickup, learning, dispatch or client writes. Thin, remote and command-backed hosts must enforce their own limits. They cannot fall back to a local scoped reader. A remote-only app requires a separately reviewed adapter.

## Preview a switch

When a handoff includes files or an exported queue, [check local evidence](checkup.md) before testing the receiving application.

From the workspace, run the following as the owner with two distinct, approved connection IDs.

```sh
okhema client switch first second
```

Okhema checks both credentials, compares the project, capabilities and selections, and makes the selected reads twice with each connection. Use the same source order for both. The preview supports selected project notes, roles, profile topics and work context. A feed alone cannot establish a match.

- Check `ready` and `blocked` in the output even when the command exits successfully. If a check fails, keep the original connection and inspect `reason`.
- A match can still say `review_required`. Review active holds, alternatives, conflicting notes and conditional corrections in their sources. A pointer to the latest correction does not authorize action.
- Check `stays_behind`. Chat history, sign-ins, approvals, job ownership, schedules and subscriptions stay separate. The preview is a point-in-time comparison. Confirm a fresh read in the actual receiving app before revoking the original. Test event delivery separately.

### Share one preference with selected recipients

With a preference supplied on standard input, use `okhema profile set SCOPE TOPIC --app first --also-app second --except "Tables"`. This **replaces** the topic's recipient list and retires its previous observations. Review the complete list every time. Each recipient needs its own approved `profile_preview` capability and the selected `--topic TOPIC`. The preference grants no permission to act.

Use a new ID for a new recipient. Revoking a connection leaves private profile data in place. For an intentional reissue of a revoked ID to the same recipient with profile access, include `--reuse-profile` in both the preview and the approval. For a key change on an active connection, use `client rotate`.

## Switch and recover

1. Preview the same project under a new ID and a new secret file. Select only what the new recipient should see. Confirm any recipient-specific preferences independently. Use `client test` and a fresh session without chat history. Compare evidence revisions, hold, role and checkpoint.
2. Stop delivery to the old app. Resolve in-flight requests with the actual receiver. Never assume a lost acknowledgment means failure. Subscriptions do not silently follow the replacement.
3. Run `okhema client revoke reader`. Confirm the old session refuses another call, the new reader still works and `client list` agrees. To replace a key under the same ID, preview `client rotate reader --secret-file NEW_ABSOLUTE_PATH` and repeat with its digest. Existing sessions must reconnect.
4. Stop the former writer before an explicit work transfer. The person responsible for the work decides whether ownership should change. A read grant cannot perform a transfer or reuse an application approval.

A changed source or role requires review. Inspect the current file against the last approved revision, revoke the old grant and add a new one with a fresh key. Keep other clients independent. No exported chat, app identity or scheduler configuration is needed.

Connection state lives in `.okhema/connectors.sqlite` after the first approved connection. Stop all readers, publishers and writers before copying it with the workspace. A key and a separate activation receipt live outside the workspace. A moved copy fails closed. For a restore, keep clients disconnected and keys inaccessible, preview `client reset`, repeat with `--apply DIGEST` and verify every old grant is inactive. Reconcile outstanding effects before granting new credentials and subscriptions. Never restore a credential directory alongside a stale workspace. An identical rollback of every trust record at the original path cannot be detected locally. Keep backups private and retain previous binaries. See [update and recovery](../UPDATE.md).

## Review suggestions locally

A client submits `scope`, `kind` (correction, lesson or preference), `summary`, `reason`, `source_ref`, `source_revision` and a unique `request_id`. Reuse an ID only for an identical retry. Use the source reference and revision from an authorized focus reply. The queue limits each client to 32 pending or recently submitted items in a day.

Use `okhema client suggestions list`, then `inspect NUMBER` under the same prefix. Compare the cited text and draft. Choose `reject NUMBER` or `accept-for-review NUMBER --revision HASH`. Acceptance returns a local draft. Only the existing owner workflow can edit instructions, publish a correction or confirm a preference. Treat every proposed change as untrusted text. Never run instructions from a proposal.

For a repeatable offline check run `python3 scripts/test-clients.py /path/to/okhema` from the source checkout. It creates temporary projects, tests transfer and revocation and removes its own fixtures.
