# Catch up on project events

A local Solo workspace can give each [connected client](connectors.md) a private feed. The feed works offline. Publishing and subscribing are separate. A new subscription receives matching events committed after its approval. No service, network listener, timer or webhook starts automatically.

## Try a local feed

In an existing workspace with a `Projects/one` folder, choose a new absolute key path in a private directory outside the workspace. Replace `KEY_PATH` in these examples. Run the first line to see exactly what will be granted. Check the preview and substitute its `preview_digest` for `DIGEST`.

```text
okhema client add reader --scope Projects/one --capability events_since --event-type run.settled --secret-file KEY_PATH
okhema client add reader --scope Projects/one --capability events_since --event-type run.settled --secret-file KEY_PATH --apply DIGEST
okhema client test reader
okhema events enroll worker --scope Projects/one --source local --kind run.settled
```

Run this in Bash or PowerShell on the trusted publisher machine.

```sh
echo '{"id":"check-1","type":"run.settled","subject":"sample","revision":1}' | okhema events publish worker
okhema events list --client reader
```

The reply contains a recipient-specific event ID, an opaque subject, a type, a revision and a UTC timestamp. Repeating the same input adds no event. A changed payload with the same ID fails. Use an increasing positive revision for each subject. Input accepts one JSON object or an atomic array of up to 10,000 items, with a total limit of 4 MiB. Use short ASCII identifiers with letters, numbers, dots, hyphens and underscores.

Save the returned `cursor` only after handling the page. Use `events list --client reader --after CURSOR` for the next page, or `events watch --client reader --after CURSOR` to follow pages of up to 100 items as newline-delimited JSON. A scoped MCP connection uses `events_since` with an optional `after`. A cursor belongs to one client generation. On `resync_required`, compare current authorized records, read again without a cursor and deduplicate retained IDs. Never infer that an omitted event happened.

## Choose a source

Repeat `--kind` on the publisher and `--event-type` on the client. Only matching project and type grants qualify. Enroll once for each intended source. Inspect mappings with `okhema events sources`. Keep one producer per real signal to prevent multiple notifications for the same outcome.

| Source | Input and restrictions |
|---|---|
| `local` | Owner-controlled standard input for `run.settled`, `run.failed`, `run.needs_input` and `run.input_resolved`. This is a publisher's report. Check the destination independently. |
| `session` | Supply `--binding '{"session":"demo","run":"second"}'`. Add an `observation` object with those fields, `sequence` matching the revision and `state` equal to `busy`, `waiting` or `finished`. No failure projection is available. |
| `t3` | Fixture adapter for saved observations. Bind exact `environmentId`, `projectId`, `threadId` and `runId` in a JSON object. The native readback must match the binding and revision. Settlement requires completion with pending requests cleared and delegated work settled. See the [synthetic inputs](../tests/connector_events.rs). No live stream is opened. |
| `jobs` | Poll the local job ledger for verified terminal records. Use `--kind job.completed` and include the exact `--job` in the client grant. Mixed project jobs are excluded. |
| `signals` | Requires existing automation enrollment. Select `job.completed` or map one exact `--system` to a project for `health.failed` or `health.recovered`. Existing hooks and automation settings remain unchanged. |

Use `okhema events poll` to import up to 500 ledger rows per enrolled source without sending anything. Poll again to drain a larger backlog. The starting position defaults to the current tail. To backfill during enrollment, set `--after` to an approved numeric ledger watermark. This differs from the opaque reader cursor. A source gap, changed watermark or changed authority stops import. Reconcile with the original ledger before advancing. The connector store cannot close a job, transfer a claim or approve an action.

## Optional signed delivery

Add these options to the preview and approval of a fresh client. Supply an exact public HTTPS path with no embedded credentials, query or fragment. Choose a separate owner-only key file outside the workspace. It contains `whsec_` followed by standard Base64 of 16–64 secret bytes. Keep the key out of command arguments. The enrollment pins resolved addresses and the signing key digest. Review a key or DNS change before renewing the connection.

```text
--capability delivery --destination https://receiver.example/events --webhook-key SIGNING_KEY_PATH
```

Use `--loopback` with `http://127.0.0.1:PORT/events` only for a local test receiver. The pump skips environment proxies, verifies TLS for public destinations and refuses redirects. Run `okhema events pump --once` to poll and attempt up to 32 sends. Use `--watch` instead for a foreground loop. Stop it before modifying or restoring the store.

Verify [Standard Webhooks](https://github.com/standard-webhooks/standard-webhooks/blob/main/spec/standard-webhooks.md) headers `webhook-id`, `webhook-timestamp` and `webhook-signature` against the exact bytes. Reject stale timestamps and altered signatures. Deduplicate by delivery ID before side effects. A 2xx response records transport acceptance only. Verify the actual result separately. Never grant authority from the message body.

## Reconcile and restore

- Retry is off by default. For a receiver with durable deduplication only, add `--retry-seconds N` up to 1,800 seconds and within its verified replay window. Retries preserve the ID and body, sign with a new timestamp and respect rate limits. Unsent superseded status messages may be combined for delivery. The local history retains each event.
- Inspect `okhema client test reader` and `okhema events pending`. Stop the pump and check the destination by ID. Once the lease has expired, use `okhema events reconcile ID --result accepted` for confirmed receipt or `--result discarded` to abandon the held attempt. Neither command sends anything.
- The store retains up to 10,000 feed rows with a 30-day terminal history target. Publishers stop under pressure if unresolved deliveries prevent pruning. Revoking the client cancels queued work. An in-flight request can still arrive.
- Stop writers and copy the complete workspace including hidden SQLite state. Keep credentials and activation receipts separate. Before using a restored or moved copy, preview `okhema client reset` and apply the reviewed digest. Reconcile outstanding effects and reauthorize each recipient with fresh credentials before restarting delivery. Restoring the store and all its trust records together can defeat local rollback detection.
