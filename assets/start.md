# {name}

{profile}

Okhema is your local floor. Your rules, tools, and approvals stay in charge. Start with one real handoff and prove a fresh chat knows what changed, what passed, and what needs approval next.

Use `./{bin} doctor` here. For convenience the examples below use `okhema` for this executable. Run it from this root. Use `-C` with the workspace path from elsewhere.

To change assistants, check an existing project with `okhema context {folder}/NAME --json`. For a restricted reader, preview a separate grant with `okhema client add --help`. Review the exact sources and role before applying. Use `okhema client test ID` to check the connection. A reader cannot take over a writer's job. See the [connection guide](https://github.com/skigsy/Okhema/blob/main/docs/connectors.md).

New projects go in {folder}. Open {map_link} for source roots, dependencies and the latest recorded checks. Okhema generates this file. Keep it private along with the database, search index and paths. Keep this folder on one local disk.

Different tools look in different places: Claude Code reads `CLAUDE.md`, Gemini CLI reads `GEMINI.md`, Cursor reads `.cursor/rules/okhema.mdc` and GitHub Copilot reads `.github/copilot-instructions.md`. All four point to the same `AGENTS.md` and `SOUL.md`. Edit the shared instructions there.

- Start with the requested project. For an authorized continuation in a private local Solo workspace, follow the pickup instructions in SOUL.md. Use `okhema brief` only when you need an authorized workspace overview. The local ledger shows all open handoffs and five recent closed ones. For older jobs, look in `Handoffs/done/` (local MCP: `blueprint_audit` on that folder). Use the filename without `.md` as the ID for `work show ID` or `work_show`.
- `Source only` means a folder is listed for indexing by `okhema run-checks` but has no project card. To preview a project, run `okhema adopt PATH OWNER` with its folder and owner. Only repeat with `--apply` after approval. That indexes its notes, registers its folder, writes a card in {folder} and lists the folder in `Systems/map.md`. Run a suggested check with `okhema verify NAME -- COMMAND`. Its exit code becomes the evidence in `report` and `brief`.
- Run `okhema work status` to see who owns each change. Run `okhema work --help` for the claim, check, checkpoint, messaging and completion commands.
- Use `okhema index PATH` on an approved Markdown or text file or folder. Rerun it on the folder to pick up edits and deletions. `okhema find "phrase"` locates lines, and `--json` returns citations with the file's SHA-256 and character offsets.
- Run `okhema report` for current health and `okhema catalog` for optional guides in Systems. `okhema enable recovery` and `okhema enable routines` create Recovery for restore notes and Routines for schedules if needed.

Guides require an operator. No account connections, timers or external messages were enabled.

## Local project memory

For a private Solo owner session, follow [SOUL.md](SOUL.md). Your agent runs `okhema recall start SCOPE --app APP` for the exact project and app. It checks the current job or the latest completed handoff, points to local guides and returns confirmed preferences. It never grants permission. Shared or restricted sessions skip this step.

Use `okhema recall automatic status` to check the workspace. New Solo installations include local pickup and immediate offline review of approved examples. Use `okhema recall automatic off` to stop both, or `okhema recall automatic on` for new work. This preserves existing records and separate pauses. No chat history is imported.

Use `okhema profile status` for reflection settings. The first saved preference or observation creates private profile storage outside the workspace. Keep that store and its matching `.okhema/profile-receipt` together in protected backups. Preserve `.okhema/recall/` and any `.okhema/memory/` selections. Reconcile current withdrawals before using a restored copy.

## Finished work

Keep drafts and source files in their project. If you want one place to find finished files, create `Deliverables/<project>/` at the workspace root with the first delivery. Record the workspace-relative path in the handoff. If the team already edits a shared original, point to it instead of creating another editable copy.

Check who can see the destination before saving there. A synced folder can send the file immediately and carry edits or deletions both ways. Finishing a job grants no permission to share it.

## Optional automation

`okhema sync-harnesses` previews snippets for the chosen apps. Register them separately. `okhema automation plan` shows the local policy and approval command if configured. Review each executable, event, scope and task before authorizing it. `okhema automation disable` stops future passes from acting; it doesn't stop running workers.

`okhema run-checks` polls enrolled files and can execute approved hooks and agent jobs. Inspect `okhema automation events` and `okhema automation threads` for receipts. For an uncertain launch, find the original request in the app and reconcile its exact thread and run instead of launching again.

`okhema review` previews repeated incidents and evidence gaps. With Friday reviews enabled, the first eligible check pass saves a report. Read `okhema review --last` and confirm the cause before changing any rule. `okhema schedule` only previews a timer.

## Storage and backups

{storage}

Choose `backup` in `okhema guide` to review coverage without changing it. `okhema snapshot FILE` saves a consistent database copy to a new local file. Back it up alongside `.okhema/config.json`, instructions, skills, handoffs, finished files in `Deliverables/`, archived work and the actual project folders, including external ones. Do not sync a live database. A folder on the same disk is not an independent backup.

For a local ledger, pick a finished job with a current handoff. At backup time, record the date, job ID, next action and SHA-256 of the snapshot, config, a project file and the handoff. Restore those four files from the independent copy into an empty local folder at their original relative paths, using the snapshot as `.okhema/state.sqlite`. Check the hashes before opening the database. Confirm the config uses local work, then run a trusted `okhema work show ID` there. Require `handoff current` and the expected next action. Stop on a mismatch. Record the restore date, what passed and what remains untested. For external work, use that system's recovery procedure.

## Before a shared change

Keep the project's existing approval process. If another tool owns claims or handoffs, use it directly until an approved adapter connects it. Do not run a second ledger.

For Okhema-managed work, use the same path spelling in every thread. Use a unique job ID and your actual thread ID. Replace the example values below. A waiting request never authorizes a write.

```sh
okhema work claim edit-1 thread-a "{folder}/site" --brief "Review the homepage"
okhema work check edit-1 thread-a "{folder}/site/index.html"
```

If waiting, read `work show ID` and ask the blocking owner for what you need with `work request ID OWNER "message"`. Owners answer with `work reply`. Read `work inbox OWNER` at each checkpoint. After blockers clear, run `work start ID OWNER`, check the exact target and reread it. Leave context on another job with `work note ID YOU "text"`.

## Handoffs

Open jobs stay at the top of `Handoffs/`. `work done` and `work cancel` move their files to `Handoffs/done/`. `work show ID` finds either location.

Each claim creates Handoffs/ID.md. Keep it short: what finished and changed first, then `## Verification` with receipts and `## Next` with the next action or a line starting `Blocked:`. Renew with `work checkpoint ID OWNER "short note"` before 30 minutes. It records the handoff's SHA-256, so `work show` and `brief` can tell the next reader whether the file changed since. Only transfer after confirming the previous writer stopped. Finish with `work done ID OWNER "verification evidence"` once the handoff says what finished. For services use `register --help` and record observations with `observe`.

## Switching clients mid-job

Run `okhema work show ID` in the same workspace. Compare the handoff with the latest receipts. A disconnected chat is not proof the writer stopped. Verify the writer and any workers stopped before `work transfer ID OLD NEW "stop evidence" --writer-stopped`. Check the exact path again before writing.

For approved external actions use `work run ID OWNER --once KEY -- ADAPTER` with a stable business key and a trusted receipt adapter. If unconfirmed, ignore the old Next step. On the host use `work reconcile ID OWNER KEY -- LOOKUP` with a separate read-only destination lookup. Only retry after definitive absence, with the original key and command. For unkeyed failures, `--retry-safe` requires independent verification that repetition is safe. Never guess from the exit code.

## Agents without a shell

`okhema mcp` serves brief, status, show, check, inbox, find, cite, report, impact, history, handoff_read, automation_events, agent_threads and weekly_review over stdio. Local workspaces also offer `blueprint_check`, `blueprint_links` and `blueprint_audit` for project folders. Register the absolute path of {bin} as the command with arguments `-C`, this folder's absolute path and `mcp`. `--allow-work-writes` adds claim, start, transfer, checkpoint, release, request, reply, done and cancel. `work_transfer` requires `id`, `owner`, `next`, `note` and `writer_stopped: true`. Separately, `--allow-dispatch` adds `agent_routes` and `agent_dispatch` for host-approved jobs. Keep both off unless approved.

## Newer versions

Ask your agent to follow [.okhema/UPDATE.md](.okhema/UPDATE.md) for a release review, update or rollback. `okhema release` identifies this build. Compare a trusted candidate with `update-plan` first. `upgrade` writes changes and requires your approval of the exact plan. Keeping this version is a valid choice.
