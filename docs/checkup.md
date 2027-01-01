# Check a handoff before relying on it

Run `okhema checkup plan.json --strict` in a private folder. This local command reads files without opening a workspace, updating approvals, contacting a service or scheduling work. Omit `--strict` to inspect findings with a successful exit. Malformed input always fails. A failed check prints JSON before the strict exit.

## Verify a dependency and a delivered copy

Save this plan next to your test files. For a passing example put the three ASCII bytes `abc` without a newline in each of three separate regular files. Use your own independently reviewed SHA-256 for a real dependency.

```json
{
  "version": 1,
  "checks": [
    {"id":"worker","kind":"pin","owner":"build","path":"worker.bin","sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"},
    {"id":"handoff","kind":"delivery","owner":"build","source":"sent.txt","destination":"received.txt","max_age_seconds":900}
  ]
}
```

Change the destination and rerun. A mismatch and a changed tool appear together under the same owner in `attention_by_owner`, with separate findings under `checks`. Review the dependency against the release record before changing a pin. For a renamed folder, verify the original provider ID and use the actual receiving path. Never generate the expected hash from the running program as part of the check.

Delivery compares nonempty bytes and modification times, including the source. A copied timestamp can mislead. A match cannot establish a remote upload, independent custody, application activity or a reply. Use the provider and receiving application for those checks. For a client change, keep both grants and follow [the switch rehearsal](connectors.md#preview-a-switch). Verify the exact job, attempt, hold and destination in the receiving app before deciding whether to revoke a connection.

## Review an exported coordination inbox

For a shared host, save a fresh complete `shared inbox` JSON response into `inbox.json` in this folder. Confirm the command succeeded. Start with this plan.

```json
{"version":1,"checks":[],"inbox":{"path":"inbox.json","max_age_seconds":300,"reviews":[]}}
```

Each request starts without a review. The reported identity covers its request ID, requester, ticket, evidence reference, opening time and ordered scopes. Verify the underlying result yourself. Add an entry to `reviews` using that identity and a SHA-256 from the reviewed evidence.

```json
{"request_id":"example","identity_sha256":"<64 hex digits>","proof":[{"path":"receipt.json","sha256":"<64 hex digits>"}]}
```

Export the inbox again and rerun. Missing requests, changed identity, changed or missing proof, blockers, existing overlapping scopes and unknown states require review. Matching evidence only means that the listed bytes match an earlier review. A ready row can still be open. Only the requester can acknowledge it through the host. Never infer permission from a match or absence. Keep an intentional hold out of automated success decisions.

## Limits

Use a trusted, stable directory and trusted plan. All paths use ordinary relative components separated by forward slashes. No links, hidden components or parent traversal. Limit plans and inboxes to 4 MiB and individual evidence files to 512 MiB. Keep secrets and private files outside the review folder. The command is a point-in-time check without a filesystem lock. Refresh snapshots from their original source each time. Keep the plan and results private. A local owner can change either.
