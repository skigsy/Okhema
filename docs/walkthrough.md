<a href="../README.md"><img src="media/guide-teamwork.svg" width="100%" alt="Okhema · Coordination"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)

<a id="two-agents-one-release"></a>
# Bring your tools to the same project

**Change the team without starting over.** Give each person and agent a common place to find the project, understand its current state and take responsibility for the next part.

![Bring your tools to the same project](media/continuity.svg)

## Change tools freely

Your projects and instructions live in ordinary files. Open them in the editor you prefer, connect an agent through [MCP](workspace.md#connect-agents) or build an adapter for a specialized tool. Each app keeps its own accounts and permissions while drawing on the same project history.

## Pick up mid-project

A checkpoint gives the next session a place to begin. Save what changed, what you verified and what remains open. When you [switch clients](#switch-clients-mid-job), the incoming agent can read that handoff and check the outcome of unfinished actions before taking over.

## Work in parallel

Divide a project by the files each agent needs. Independent work can proceed at the same time, even inside one folder. When part of a job is ready, [release just that portion](#release-part-of-a-folder) and keep the remaining files reserved while someone else reviews the finished work.

## Avoid edit conflicts

When two participating agents need the same files, Okhema identifies the overlap. A [shared inbox](decisions.md#coordination-and-claims) lets the waiting agent request a handoff, read the reply and check when the files become available. It must establish ownership before editing.

## Limit agent access

Start with read-only access through MCP. Grant work coordination separately, then decide whether a connected assistant can request [approved automation](automation.md#connect-a-remote-assistant). You choose the actions on the host. The requesting assistant can only select from what you made available.

## Work across machines

Keep one [workspace host](host.md#who-decides) on infrastructure you control. Connected computers can consult the same record and coordinate ownership over a private network. The live database stays on its host, so switching machines never requires passing a writable copy back and forth.

---

## Follow a handoff

These examples assume a new [layout 2 workspace](layout.md). In earlier workspaces, omit the Ikhnos prefix on handoff paths.

A claim covers a path. Another agent can work on unrelated files while it waits for that path. Try the [handoff from the film](media/okhema.mp4) with two clients or two terminals.

![Three agents build different parts of one city in parallel.](media/coordination.webp)

For an offline run, [make the artwork](../HORIZON.md#make-one-thing-together). For an interactive run, use two terminals or two clients with their own access to the same workspace.

### Connect several clients

Start with a separate test workspace. Give each approved app its own stdio process pointing to the same root. `okhema -C Studio mcp` gives a reviewer read access. Check that it sees `work_show` and cannot see `work_claim`.

For a trusted coordinating client, explicitly choose `okhema -C Studio mcp --allow-work-writes`. If the client uses a tool allowlist, include the operations it needs, such as `work_claim`, `work_check`, `work_checkpoint`, `work_show`, `work_start`, `work_transfer`, `work_release` and `work_done`. This grant lets a client change the work ledger. It does not grant filesystem access or dispatch. Owner labels coordinate trusted clients and do not authenticate users.

Have two writers claim different folders. Request a file inside the first claim from the second client under a new job ID. Check the exact file with `work_check`. The new job must wait, while both original jobs keep their paths. Have the reviewer read a checkpoint. Stop the original writer before transferring its job. Verify the old owner loses the path, the successor can check it and the waiting job starts only after release.

### Try the same steps in a terminal

In a new workspace use the local binary in START_HERE.md wherever this page says `okhema`. Agent A owns the site. Agent B can work on documentation immediately, but its release depends on the site.

```sh
okhema work claim site-a thread-a Projects/site --brief "Update the site"
okhema work check site-a thread-a Projects/site/index.html
okhema work claim docs-b thread-b Projects/docs --brief "Review docs"
okhema work claim ship-b thread-b Projects/site/index.html --after site-a --brief "Review final build"
okhema work status
```

A waiting request has no ownership. Check the returned state and always run `work check` on the exact target before writing. A successful claim command can mean the request was recorded as waiting. Use one consistent relative name per resource across agents. Do not use symlink aliases. Read the other thread's brief with `work show ID`.

Agent B asks for what it needs. Agent A reads its inbox at the next checkpoint and answers.

```sh
okhema work request ship-b thread-b "Need the final index.html to review the build"
okhema work inbox thread-a
okhema work reply site-a thread-a ship-b "Build lands after the title fix"
okhema work inbox thread-b
```

Each claim created a handoff under Ikhnos, such as Ikhnos/Handoffs/site-a.md. Agent A writes what finished and changed at the top, the checks under `## Verification` and the next step under `## Next`, then checkpoints to record it. When the original writer has stopped, transfer the task. Check the files and actually run verification before recording evidence. These receipts are examples.

```sh
okhema work checkpoint site-a thread-a "Draft ready. Check the title and run the build."
okhema work transfer site-a thread-a thread-c "Writer stopped. Continue from draft."
okhema work show site-a
okhema work check site-a thread-c Projects/site/index.html
# Update Ikhnos/Handoffs/site-a.md with the result, then close.
okhema work done site-a thread-c "Build passed, receipt 12"
okhema work start ship-b thread-b
okhema work check ship-b thread-b Projects/site/index.html
okhema work done ship-b thread-b "Reviewed receipt 12"
okhema work done docs-b thread-b "Links checked"
```

`work show` reports whether the handoff changed since its last checkpoint, what finished, the next step and the claimed files that changed. `work done` refuses until the handoff says what finished, so Agent B writes Ikhnos/Handoffs/ship-b.md and Ikhnos/Handoffs/docs-b.md before closing them. For hard proof, add `"require_verify": true` inside `"work"` in `.okhema/config.json` while keeping `"backend": "local"`. Then `work done` also refuses until every registered or adopted system whose ID matches the claimed path prefix has a latest command-verify check (`okhema verify` or a configured `check_cmd` run by `run-checks`) with state `ok`, recorded at or after the job acquired ownership and still inside that system's check window. Only verify-sourced rows count; manual `observe` and path `probe` health records never satisfy the gate or replace the latest verify. Failed, missing, older or stale checks on matched systems block closure and print the exact `okhema verify NAME -- COMMAND` to run (quoted when the system name contains spaces; other shell-special registered IDs are reported without a copy-paste hint). An unmatched claim lists its paths and tells you to adopt or register a project, pass `--verify NAME` to `work done`, or remove the workspace switch. `work cancel`, `work release` and external `command` work adapters are unchanged. To name proof for a claim that matches no system, pass `--verify NAME` to `work done` with a registered or adopted system whose current passing command check supplies proof. The named system is added to any systems matched from the claimed paths, never replacing them, so the flag cannot skip a matched check. Passing `--verify NAME` also runs the same gate as a one-job opt-in when `work.require_verify` is off. Checkpoint before 30 minutes to renew. An expired owner retains exclusivity. Confirm the writer before renewing. Use `work release ID OWNER PATH EVIDENCE --keep PATH/CHILD` to free siblings. Cancellation leaves dependents blocked. Review them and issue replacement jobs if appropriate.

### Release part of a folder

One file is ready for review. You’re still editing its neighbor. In a fresh Solo workspace, claim the folder and check both paths.

```sh
okhema work claim draft thread-a Projects/guide --brief "Prepare two chapters"
okhema work check draft thread-a Projects/guide/start.md
okhema work check draft thread-a Projects/guide/end.md
```

This exercise only reserves paths. On real work, finish and verify the first file before releasing it. Use the actual result as evidence.

```sh
okhema work release draft thread-a Projects/guide "First chapter reviewed" --keep Projects/guide/end.md
okhema work claim review thread-b Projects/guide/start.md --brief "Review the first chapter"
okhema work check review thread-b Projects/guide/start.md
okhema work check draft thread-a Projects/guide/end.md
```

Both checks should pass. Try `okhema work check review thread-b Projects/guide/end.md` and expect `path outside claim`. The first writer has also lost its claim on `start.md`.

**Everything under the released folder except the paths you keep becomes available.** Repeat `--keep` for each unfinished path. A waiting writer still needs a successful check before editing. Record each result in its handoff and [close the jobs](#try-the-same-steps-in-a-terminal) when the work is done.

## Switch clients mid-job

![One job keeps its evidence across a change of owner.](media/transfer.webp)

If a tool stops before it receives a reply, the action might already have succeeded. A new tool can read the handoff and check the original result before anyone tries again.

Use one host and a fresh Solo workspace. Put `okhema` on your PATH and create an empty folder named `outbox` in the workspace. The [local receipt exercise](../HORIZON.md#rehearse-a-recovery) writes one marker there and deliberately loses the reply. Nothing leaves the machine.

```sh
okhema work claim export first Projects/export --brief "Save the reviewed draft"
okhema work checkpoint export first "Draft ready. Check the destination before retrying."
okhema work run export first --once export-1 -- okhema recovery receipt apply outbox draft --lose-reply
```

The last command should report `export-1 unconfirmed`. In the second client, run `okhema brief` to find the job. Read `okhema work show export` and `okhema handoff-read export`. An unconfirmed action takes priority over the next step in the handoff.

Confirm on the host that the first writer and its worker have stopped. If either could still be running, leave the claim alone. The flag below records your confirmation. It cannot stop a process.

```sh
okhema work transfer export first second "Confirmed worker exited" --writer-stopped
okhema work reconcile export second export-1 -- okhema recovery receipt lookup outbox draft
okhema work show export
okhema work check export second Projects/export
```

The lookup should find the original marker. The first owner can no longer pass `work check`. Until the result is confirmed, even the new owner cannot pass a check, run another action, release the path, complete the job or cancel it. Record the result and next step in the handoff before closing.

An MCP client with `--allow-work-writes` can call `work_transfer` with
`{"id":"export","owner":"first","next":"second","note":"Confirmed worker exited","writer_stopped":true}`.
The same stop check applies to an expired local hold.

### Destination adapter contract

`work run --once KEY` and `work reconcile ID OWNER KEY` run only on the host.
Okhema passes `OKHEMA_OPERATION_KEY` and `OKHEMA_OPERATION_MODE` (`apply` or
`lookup`) to the program. It has 60 seconds to exit zero and print one JSON
object. Use non-secret keys (1–128 ASCII letters, digits, `.`, `_`, `-`,
starting with a letter or digit) and short, non-secret receipt references.

```json
{"key":"export-1","state":"applied","receipt":"delivery-718"}
```

- **Applied:** the adapter must verify the original destination, item and
  request. Reusing the key with the same job and command returns the saved
  receipt without repeating the action. Another job or command cannot reuse it.
- **Absent:** only a lookup can report `{"key":"export-1","state":"absent","receipt":"rejection-24"}`.
  Use this only for a definitive negative: the original request cannot still
  settle. This permits, but never launches, a retry with the original key and
  command. Use the same destination idempotency key on every attempt.
- **Unknown:** return a nonzero exit if the result is ambiguous, including a
  delayed listing or an outstanding request. A failed, malformed or mismatched
  reply leaves the job on hold. Escalate to the destination owner rather than
  inventing a receipt, changing keys or retrying outside Okhema.

Plain `work run` has no destination contract. After a failed or interrupted
run, Okhema blocks the identical command on that job. Only use `--retry-safe`
after checking that repeating it is safe. If it already took effect, record
the evidence instead. Different arguments, commands outside Okhema and
unrecorded actions can't be deduplicated this way.

## Save and recover job evidence

**What breaks without this:** The original files get overwritten or deleted three weeks later, leaving you with a handoff and zero proof of what actually shipped. Here is SHA-256-verified recovery straight from the local ledger.

For an active job on the local ledger, capture the current handoff before
closing. Repeat `--input` for each file to preserve, or omit it to save just
the handoff. Each call creates a separate revision with its own selection.
For example, after editing the site and its handoff and before `work done`:

```sh
okhema work snapshot site-a thread-c --input Projects/site/index.html
okhema work snapshots site-a
okhema work recover site-a 1 Restored
```

`work snapshots` lists each revision's recovery paths and byte sizes from
the ledger without reading the originals or writing files. Identical files
share storage, so adding up these sizes can overstate database growth.
Listing and recovery both work after closure or deletion of the originals.
Recovery checks every SHA-256 before creating `Restored`, then writes
`handoff.md` and `inputs/Projects/site/index.html` beneath it.
Choose a new folder under an existing directory. Nothing is replaced.

Paths are workspace-relative. Choose regular, non-hidden files, not links
or directories. The handoff and inputs together can be up to 16 MiB per
revision. Only save files you can keep in the private database and its
backups. These commands are unavailable through remote clients, MCP and
external work adapters.

## Adopt an existing project

**What breaks without this:** Setting up a new tool usually means moving repos, rewriting folders, or trusting an agent's verbal "tests passed." Here is zero-migration adoption beside an existing repo with a real recorded `verify` receipt.

```sh
okhema adopt ../site editor
okhema adopt ../site editor --apply --recovery "Redeploy the last tagged build"
okhema verify site -- cargo test --locked
okhema brief
```

The preview lists the project's markers, the files to read first and suggested checks, and writes nothing. Applying indexes the project's Markdown and text files, registers `site` on the system map watching its folder, writes Projects/site.md and lists the folder in .okhema/config.json. Nothing inside the project changes. Rerunning keeps the card, owner and restore plan. `verify` runs in the project's folder and records `exit 0` or the failing exit code as the latest observation, so a new chat's `brief` shows the project, its card and a checked result. Use `--name` when the folder name is taken or unclear. Claim work on it as `site` or a path under it.

Open `Systems/map.md` for source roots and a snapshot of ownership, health and dependencies. Use `report` to check freshness. Open and waiting jobs stay in `Ikhnos/Handoffs/`. `work done` and `work cancel` archive them in `Ikhnos/Handoffs/done/`. `work show` and `handoff-read` follow the move. An [approved update](../UPDATE.md) can archive older closed jobs.

## Find a decision and check its dependencies

```sh
okhema index .
okhema find "local"
okhema find "local" --json
okhema enable recovery
okhema register storage operator "Restore the verified copy" --watch Recovery --minutes 60
okhema register site editor "Rebuild after storage returns" --needs storage
okhema probe
okhema report
okhema impact storage
okhema history storage
okhema snapshot Recovery/example.sqlite
```

`impact storage` lists `site` because the site needs storage. To see what the site itself needs, use the [direct lookup](../HORIZON.md#see-what-connects-to-one-project) with `$id = 'site'` and `-C .` from this workspace.

The probe checks path existence only. Use `observe site ok "receipt reference"` after a real service check. Re-registering a system replaces its dependencies, interval and watch setting. File arguments resolve from the process working directory. `-C` selects a database. Search covers UTF-8 .md, .markdown and .txt files up to 4 MiB each. Indexing a folder sweeps it: new and changed files are indexed, unchanged ones are skipped, and documents whose files were deleted leave search. The sweep passes over hidden entries, node_modules, links and build caches marked with CACHEDIR.TAG, and lists files it could not read. Rerun it after edits. `find --json` prints structured citation evidence: the absolute path, the file's SHA-256 as source_hash and revision, the line, and start and end character offsets into the text after any byte order mark. A source that changed since indexing returns match_status stale with no quote. Use `forget PATH` to remove a file or folder from search. Existing snapshots retain their copies.

A database snapshot includes saved job revisions but does not automatically copy the binary, configuration, instructions or project files. Store those separately. Test recovery in an isolated copy before trusting the backup.

## Test a sample restore

**What breaks without this:** An untested backup is just a rumor until your disk dies. Here is the exact four-file SHA-256-verified restore drill on an isolated folder.

Use a completed job on the **local** ledger. For an external work adapter,
use its recovery procedure instead. The example assumes `Studio` was set
up with `--storage staging`. Run from `Studio` with a trusted binary:

```sh
okhema work show menu
okhema snapshot "Storage/Staging/menu.sqlite"
```

1. Choose a job with `handoff current`. Note its ID, handoff path and next action. Give each snapshot a new filename. Without staging, use a new file in another approved local folder.
2. Record the backup date and SHA-256 of the snapshot, `.okhema/config.json`, the handoff and one real project file. Use `Get-FileHash -Algorithm SHA256` on Windows or `shasum -a 256` on macOS. Preserve the record separately. Let your backup tool copy those files to another device or provider. Protect instructions, skills, archives and external projects too. Exclude rebuildable caches, the live database and its sidecars.
3. Restore the four files **from that copy** into an empty, isolated local folder. Use `.okhema/state.sqlite` for the snapshot. Keep the config, project file and handoff at their original relative paths. Never restore over live data. Compare all four hashes **before** opening SQLite. Stop if anything is missing or different.
4. Check the restored config uses local work. From the restored folder, run `okhema work show menu` with a trusted matching binary. Require `handoff current` and the recorded next action. Open the restored project file. Record the restore date, files tested, matches and gaps. A passing sample says nothing about files you didn't restore.

---

← [Architecture](architecture.md) &nbsp; · &nbsp; [All guides](guides.md) &nbsp; · &nbsp; [Host](host.md) →

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Next · Automate approved routines →](automation.md)
