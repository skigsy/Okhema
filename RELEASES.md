# Okhema 1.8.2 · Check a handoff before relying on it · schema 13

**New optional command.** Run `okhema checkup plan.json` to compare approved file hashes, check whether a recent local copy matches the source and review outstanding requests against saved proof. Findings are grouped by owner. Use `--strict` to fail a maintenance script when something needs attention. [Example and limits](docs/checkup.md).

**Updating from 1.8.1.** No schema, folder, grant or configuration migration. The standalone check opens no workspace. It sends no alerts, closes no requests and cannot verify a remote upload or an application response. Enrolled hosts still require coordinated updates.

**Verify and roll back.** Match the source revision and executable SHA-256 to the release record. Run `okhema release`, then check the example with a matching copy and a changed copy. For rollback, stop readers, writers and delivery, preserve newer work, restore the matched 1.8.1 installation and review open receipts before reconnecting. Remove any checkup invocation from older clients. See [update and recovery](UPDATE.md).

# Okhema 1.8.1 · Preview a reader switch · schema 13

**Check the new connection first.** Run `okhema client switch FROM TO` with two approved local connections. Compare the selected evidence and see what stays behind before disconnecting either reader. Review holds separately. The preview grants no access and makes no changes to the connections.

**Review the evidence.** Scoped readers withhold withdrawn decisions and linked reasons, reject incomplete source histories and flag conflicting directions across selected notes. Use `profile set` with `--also-app` to explicitly include a second recipient when replacing a preference. [Review the connection limits](docs/connectors.md#preview-a-switch).

**Updating from 1.8.0.** No folder or schema migration. Existing grants still require the same keys and matching evidence. Generate new previews for pending additions and rotations. Use a fresh ID for a new recipient. Revocation does not erase stored preferences. Enrolled hosts require a coordinated update.

**Verify and roll back.** Check the release revision and executable hash, run `release`, then use `update-plan` and `doctor` on a stopped test copy. Check both readers independently. To roll back, stop readers, writers and delivery. Preserve newer work and restore the matching executable, workspace and separate profile backup together. Keep connections offline until you have reconciled receipts, withdrawals and permissions. See [update and recovery](UPDATE.md).

# Okhema 1.8.0 · Change assistants and keep the work · schema 13

**Pick up the next step.** Read the current evidence with `okhema context SCOPE --json`. Give an assistant its own [scoped connection](docs/connectors.md), verify it, and revoke that connection independently. Review suggestions locally. Event feeds and signed delivery are optional. Existing unscoped tools keep their previous permissions.

**Updating from 1.7.x.** No required folder or schema migration. The optional connection store uses its own schema 1. Keep activation and credential files outside the workspace. A connection does not restrict separate shell or filesystem access. Older installations should follow the [Memory folder transition](UPDATE.md#memory-folder-transition).

**Verify and roll back.** Check the package revision and executable SHA-256, run `release`, preview with `update-plan` and check `doctor` on a stopped test copy. Rehearse a new grant and revocation using fictional evidence. Stop writers and delivery, reconcile uncertain effects and preserve newer work. Restore the previous executable and matching workspace together. Keep restored connections disconnected, review permissions and withdrawals, then use fresh credentials. Enrolled workspaces need a coordinated upgrade.

# Okhema 1.7.1 · Memory on the map · schema 13

**Open a fresh graph.** The offline graph, project reader and preview now use the same name, Memory. Regenerate saved HTML files to see the new heading. Existing exports still work.

**Updating from 1.7.0.** No folder or schema migration is required. Basic Memory stays offline without a model. For optional semantic search on Intel Macs, the download now supports ONNX Runtime 1.23.2. If you use 1.6.0 or earlier, follow the [Memory folder transition](UPDATE.md#memory-folder-transition) first.

**Verify and roll back.** Check the package revision and executable hash, run `release`, preview with `update-plan` and run `doctor` on a test copy. Open the graph from `okhema trial badges`. To roll back, stop writers, preserve newer work and restore the previous executable with its matching workspace backup. Recheck permissions and paused selections before resuming.

# Okhema 1.7.0 · One home for Memory · schema 13

**Find your handoffs in Memory.** New layout 2 workspaces use `Memory/Handoffs`. Run `okhema memory pickup SCOPE` for a saved selection or `okhema recall pickup SCOPE` for assisted pickup. Try a correction with `okhema trial badges`.

**Updating from 1.6.0.** Schema 13 stays the same. The folder names and assisted commands change. Stop writers, back up the whole workspace and rehearse the [folder transition](UPDATE.md#memory-folder-transition) on an isolated copy before upgrading. Layout 1 keeps its root handoffs. Preserve `.okhema/memory` and move any separate automatic and learning state to `.okhema/recall`. Review local scripts and [optional encoder settings](docs/recall.md). No model is required. Use `--no-automatic-memory` during setup to opt out of automatic pickup.

**Verify and roll back.** Check the package revision and executable hash, then compare `release`, `update-plan`, `doctor`, `recall automatic status` and a known handoff with your records. Confirm paused selections stay paused. Regenerate exported maps for the new heading. If verification fails, stop writers, preserve newer work and restore the previous executable and its matching workspace together. Recheck withdrawals before resuming.

# Okhema 1.6.0 · See what needs you · schema 13

Command examples here follow the current source. For an existing binary, use its versioned instructions, including the [1.6.0 release notes](https://github.com/skigsy/Okhema/blob/v1.6.0/RELEASES.md).

**Open Overview in the offline Memory map.** See what needs review, compare the preferences you wrote with patterns across projects, and follow a dependency back to the line that explains it. Switch projects without losing your place. The [three views](docs/reader.md#overview) use only the sources you selected. Your private profile store stays out of the export.

**Pick up one loose end.** Private Solo startup can highlight a single correction, conflict or follow-up across the project guides. The hint points to a line in a checked revision. It creates no task and grants no permission.

**Updating from 1.5.0.** Schema 13 is unchanged. No migration, new dependency or model is required. Existing permissions and opt-outs stay in place. Follow [UPDATE.md](UPDATE.md), preview with `update-plan` and regenerate maps to get Overview. Managed installations follow their own deployment procedure.

**Verify and roll back.** Check the executable hash and source revision against the package receipt. Run `release`, `doctor` and `recall automatic status`. Open a reference from Overview. To roll back, stop writers, preserve newer work and verify 1.5.0 with its matching backup in a separate folder. Recheck exclusions and withdrawals before resuming.

# Okhema 1.5.0 · Follow the thread · schema 13

**Keep your place in the map.** The browser and the map now share one navigation trail. Reload restores the selected record and reading view. Long labels have more room, short screens keep the results reachable, and resizing preserves zoom. Smaller groups on wide screens show how records connect. Pins remain local to the open page.

**Find the guidance that fits the task.** Private startup highlights matching topics among the preferences already approved for the project, app and activity. It points to relevant lines among current goals and corrections. Exceptions stay attached. Use `--skip-preferences` to leave current profile advice and observed patterns out of a request. [See the reader guide](docs/recall.md#start-a-private-session).

**Updating from 1.4.0.** Schema 13 is unchanged. No data migration, new dependency or model is required. Keep your existing permissions and opt-outs. Read [UPDATE.md](UPDATE.md) and preview changes with `update-plan`. Rebuild offline maps from approved sources to get the new controls. Managed workspaces follow their own deployment procedure.

**Verify and roll back.** Compare the executable SHA-256 and source revision with the package receipt. Run `release`, `doctor` and `recall automatic status`. Check a saved preference and a source link. To roll back, stop writers, preserve newer work and verify 1.4.0 with its matching backup in a separate folder. Recheck exclusions and withdrawals before resuming.

# Okhema 1.4.0 · Keep the current plan in sight · schema 13

**See what still applies.** Memory separates current priorities from earlier plans, disputed changes and possible follow-ups. Open Decisions on the offline map or follow the links in the timeline to check the original lines.

- Compare different choices across projects and find subjects that keep coming up in your selected notes. Each comparison links to its evidence and leaves confirmed preferences alone.
- Private Solo pickup points to a project's written priorities, changes and open questions. An optional workflow reminder retires when the rest of its guide changes. [Learn how the reader works](docs/reader.md#current-priorities).
- The reader uses explicit labels and references. Check for changes in other sources. A reading suggestion never grants permission or creates a task.

**Updating from 1.3.0.** Schema 13 and the workspace layout stay the same. No migration, model or new dependency is needed. Existing settings and exclusions carry forward. Read [UPDATE.md](UPDATE.md) and preview the updated instructions with `update-plan`. Managed workspaces keep their own update process.

**Verify and roll back.** Check the source revision and executable SHA-256 against the release receipt. Run `release`, `doctor` and `recall automatic status`. Follow a changed priority to both lines in a private reading copy. For rollback, stop writers, preserve newer work and verify the previous executable with its matching backup in a separate folder. Rebuild offline copies from approved sources.

# Okhema 1.3.0 · Remember why you chose it · schema 13

**Follow a decision back to the reason behind it.** Open Decisions in the offline Memory map. Read the original choice, its purpose and any reported outcome. Follow a correction back to the line it replaced. Inspect the same evidence in `reader view --map --json`.

- Find recurring choices across selected notes. Each suggestion links to its sources and stays separate from your confirmed preferences.
- Give a private Solo agent a topic with `recall start`. The agent gets references to relevant decisions, corrections and explanations. Add `--journal DECISIONS.md` or `--journal docs/DECISIONS.md` to include that project journal.
- Processing stays local and uses the selected text. A reason needs explicit evidence. A statement of intent alone cannot establish a result. Keep map exports private.

**Updating from 1.2.0.** Schema 13 and the layout are unchanged. No data migration, new dependency or model is required. Existing opt-outs and selections stay in place. Review [UPDATE.md](UPDATE.md) and the read-only `update-plan` before accepting the refreshed instructions. Enrolled hosts keep their managed update route.

**Verify and roll back.** Compare the executable digest and source revision with the release record. Check `release`, `doctor`, `recall automatic status` and `profile status`. Follow a decision to its original line in a map. To reverse an update, stop writers, preserve newer work, then test the previous executable and its matching backup in a separate folder. Regenerate reading copies from the appropriate sources.

# Okhema 1.2.0 · Follow the thread across projects · schema 13

**See where a decision came from and where it matters now.** Open selected notes in one offline map with `okhema reader view` and `--map`. Search, pin a topic, follow a connection to its source or trace changes on the timeline. Add `--json` for the same relationships in an agent. Keep exported maps private. They contain the selected text.

- Start a private session with `okhema recall start`. A participating agent can pick up recent work, find relevant lines in project guides and see confirmed preferences alongside corrections and exceptions.
- Keep a preference specific to an activity. Review suggestions before accepting them. Earlier decisions and their supporting passages remain available for comparison.
- New private Solo workspaces start with automatic pickup and local rules for reviewing approved examples. Choose `--no-automatic-memory` during creation to opt out. No model, background service or chat import is required.

**Updating from 1.1.0.** Solo schema 13 is unchanged. No database migration or folder move is required. Existing workspaces keep their settings. Review [UPDATE.md](UPDATE.md) and preview `update-plan` before applying any change. Keep the trusted executable, instructions, private profile and a verified checkpoint together. Enrolled installations keep their managed update procedure.

**Verify and roll back.** Match the executable digest and source revision to the release record. Check `release`, `doctor`, `recall automatic status` and `profile status`. Open a known note with `reader view` and verify a source line. To reverse an update, stop writers, preserve newer work and use the previous executable with its matching restored state in a separate location.

# Okhema 1.1.0 · A workspace that remembers the work · schema 13

**Existing workspaces keep their layout.** Solo schema 13 is unchanged from 1.0.0. No layout move or database migration is required. Use a trusted release to review `update-plan` and the instructions in [UPDATE.md](UPDATE.md) before applying a pinned upgrade. Enrolled installations retain their managed host procedure.

- Run `okhema open PATH` to preview a new workspace or reconnect to an existing local one. A fresh read-only MCP process verifies pickup. External clients still need a connection and separate verification.
- Search earlier handoffs by project and read selected notes together with a timeline and map. Older handoffs now resolve in both supported layouts.
- Manage an optional, correctable profile. Reflection requires an approved adapter, a scope and a budget. Keep personal data, exported reading copies and separate profile backups private. New inference stays off by default.
- Compare skill revisions against the same held-out work with a trusted judge. Gate adoption on improvement without regressions. Preserve the original and the receipt to undo it.
- On Solo, check for newly available work and require a specific downstream test before closing a job. Inspect what a recovery set contains and check it against a separate restore.

**Verification and reversal.** Record the current version and identity. Save the source projects, custom skills, separate private state and recovery set before updating. Afterward check `doctor`, `workspace`, `brief` and a known handoff. Check the permission and withdrawal state before resuming any personal processing. Finish or reconcile outstanding gated jobs with this version. To roll back, stop writers and follow the verified backup procedure in [UPDATE.md](UPDATE.md). Older versions cannot enforce new optional gates or interpret newer personal settings.

# Okhema 1.0.0 · One place to pick up the work · schema 13

New workspaces created with init or guide use layout 2. Open Memory/Handoffs for active notes and done for closed work. Systems contains Skills and the optional Recovery and Routines folders. Keep exports under Deliverables and operating data in Storage. A normal workspace index skips its own Storage tree. A project's Storage subfolder remains searchable.

Start with brief, then use start, checkpoint and finish. These commands use the existing owner and verification checks. On enrolled hosts they use the approved shared adapter. A ready request still needs acquisition and a fresh path check.

The Solo database schema stays at 13. Existing installations retain their current paths until a separate, explicit layout transition. Basic handoffs work with optional retrieval and learning disabled. Back up durable Storage material separately. Recovery capture includes the current layout's notes, selected files and database. It cannot certify your external backups.

Review [layout and rollback](docs/layout.md) and [the update procedure](UPDATE.md). Verify doctor, the installed executable hash, a disposable handoff, notes from before the change and recovery readback. Before returning to an older executable, restore the earlier layout and its matching configuration with all subsequent changes reconciled. Never start two writers.

# Okhema 0.5.0-alpha.13 · The Memory graph · schema 13

**Follow a handoff through the graph.** Open [Memory](docs/recall.md#the-eighth-badge), select **Badge order** and follow the links to the draft, ID check and printing hold. Read a note beside the graph or expand it, then return to the same view. Search by title, drag a note or zoom in to explore a connection. The graph respects reduced motion.

**Since alpha.12** — Both `trial badges` and `trial memory` now create `Memory.html` in a fresh trial folder. Earlier copies of `Orbit.html` still open. Each example contains fictional notes and works offline. The viewer does not read your workspace. Memory selections, restrictions, optional learning and encoder settings are unchanged.

**Verification and rollback** — No schema migration or new dependency. Verify the executable digest against the build receipt. Preview `okhema trial badges badge-demo`, then add `--apply` in a disposable location. Open the graph and withdraw Noon. Confirm that the learned check disappears and printing still requires a signature. Keep the previous executable and its matching workspace and backups. Review [UPDATE.md](UPDATE.md) before changing or restoring a workspace.

## Okhema 0.5.0-alpha.12 · Memory · schema 13

**[Memory](docs/recall.md) brings Memory and self-improvement to Solo.** Recover a correction, follow an optional local search lead and catch a duplicate ID that a correct total concealed. Try the complete example with `okhema trial badges badge-demo`, then repeat with `--apply` in a disposable location.

**Since alpha.11** — Existing Memory commands and references continue to work. In Memory, Advanced Memory takes an explicit request and a separately configured offline encoder. Self-Improvement can check each expected ID or suggest the next step in an ordered procedure. Both require independent verification in the same scope. A named procedure needs separate approval. Use `--basic` for the original Memory result. Advanced lookup and learning are off by default. Workspace creation commands now reject `-C` instead of silently ignoring it. Supply the destination as a positional argument.

**Verification and rollback** — No schema migration or additional Rust dependency. Verify the executable hash against the release receipt, compare both pickup commands, test a paused source, withdraw one example and check that the draft restriction survives. Back up the ledger, handoffs, Memory selections and learning references together. Review current withdrawals before restoring a policy. Keep the prior executable with its matching workspace and guides. See [UPDATE.md](UPDATE.md) before upgrading or restoring.

## Okhema 0.5.0-alpha.11 · One name across files and notes · schema 13

Ask for the CopperLeaf proof. One person saved `copperleaf-proof.md`. Another wrote “Copper Leaf printing is on hold.” A new agent can find the file reference and check the separate restriction in the same handoff.

**Since alpha.10** — Use a complete mixed-case name such as `CopperLeaf` and a second subject word in [Project Memory](docs/memory.md#match-a-product-name). The compound counts once. A match on “leaf” alone cannot stand in for the product. A pickup checks the selected handoff text and never opens the named file.

**Compatibility and choices** — Solo Memory stays opt-in. Schema 13 and the response format are unchanged. No migration, additional service, model, index or dependency is required. Keep the prior executable and its approved instructions together. A match is a lead. Read the originals and check every limit before action.

**Verification and rollback** — Verify the executable hash and `okhema release`. Try the [two-line example](docs/memory.md#match-a-product-name) in a disposable workspace. Confirm the proof on line 1 and the separate printing hold on line 2. Omit the topic for ordinary pickup. For rollback, stop work, preserve a verified backup and follow [UPDATE.md](UPDATE.md) with the previous executable and matching workspace.

## Okhema 0.5.0-alpha.10 · A second way to ask · schema 13

Ask about waterproof labels. The workshop wrote “paper labels” in the test report. The reader can find the failed test and the separate instruction to wait for a signature.

**Since alpha.9** — Add `--alternate` to a private Solo topic pickup for up to three line references in the same approved originals. The optional second wording comes from the caller. Each lead shows which wording found it. A separate restriction can appear beside a lead. Verify both in context. The offline Orbit example and the trial use the same fictional order.

**Compatibility and choices** — Ordinary pickup and the topic response format stay unchanged. Topic checks now skip nested archive sections and headings marked “Example”. Memory stays opt-in on schema 13. No migration, service, index, model or new dependency is required. Review [instruction changes](UPDATE.md) separately. A word match can miss a correction or point to unrelated text. Preserve all limits and confirm authority independently.

**Verification and rollback** — Check the executable hash and `okhema release`. In a disposable folder run `okhema trial memory badge-demo --apply`. Verify the water test at line 3 of the label handoff and the printing hold at line 7 of the proof. Pausing materials must stop the combined pickup. Omit the alternate to return to the previous response. Preserve the stopped workspace, previous binary and matching instructions together and follow [UPDATE.md](UPDATE.md) before any rollback.

## Okhema 0.5.0-alpha.9 · Find the line that changed · schema 13

The badge count changed from seven to eight. Can you print? Check line 7 of the proof. The signature is still missing.

**Since alpha.8** — In a private Solo workspace, add `--topic "badge printing"` to a Memory pickup. It can point to one line inside the handoffs you already selected. A dated correction can include a second pointer to the earlier wording. A check can also highlight a decision, restriction or approaching due date. Read the originals and all limits before acting. A match or a missing hint grants no permission.

Job summaries now leave old next steps and blockers in history once work is inactive or expired. Enrolled projects no longer suggest local adoption.

**Compatibility and choices** — Schema 13 is unchanged. No migration, new dependency, service or index is required. Ordinary pickup and named reads keep their format. Memory stays opt-in. New Solo guides ask agents to use the topic when supported. Existing workspaces can [review instruction updates](UPDATE.md) separately. Similar names and missing context can mislead the word match.

**Verification and rollback** — Verify the executable fingerprint and `okhema release`. In a disposable folder run `okhema trial memory badge-demo --apply`, then `okhema -C badge-demo memory pickup Projects/studio --with Projects/materials --topic badge-printing`. Verify the locator against the proof. Pause materials and check the combined read stops. Preserve the stopped workspace, previous binary and matching instructions together. Follow [UPDATE.md](UPDATE.md) before changing a workspace. With alpha.8 omit the topic and read both approved handoffs.

## Okhema 0.5.0-alpha.8 · Follow the correction · schema 13

Run `okhema trial memory badge-demo` to preview a fictional order. Add `--apply` to create a new local Solo workspace. The trial checks a recount, a water test and an ownership transfer in separate processes. Open `badge-demo/Orbit.html` to replay the story and inspect the sources. Orbit contains a fixed example and never reads your workspace.

**Since alpha.7** — In a private Solo workspace, a reader can add up to four approved exact scopes to `memory pickup` with `--with`. Each job retains its own source, receipt and limits. Identical handoffs share one copy of the text. When a required source fails a check, the entire read stops.

A newer job note now withholds the earlier handoff until the owner reviews the note and checkpoints again. An immediate duplicate note from the same author still coalesces. Repeating it after another job event records it again. A checkpoint of the unchanged starter template supplies no evidence.

**Compatibility and choices** — No schema migration, new dependency, service or reindexing. Single-scope pickup and named reads keep their response format. Memory remains opt-in. The combined read stays local to one Solo workspace. Existing workspaces can [review the new agent guidance](UPDATE.md) separately. The note history change applies to the local work ledger even without Memory.

**Verification and rollback** — Check the release and executable fingerprints. In the disposable example, run `okhema -C badge-demo memory pickup Projects/studio --with Projects/materials`. Pause materials and verify the combined read stops. Preserve the stopped workspace, previous executable and previous instructions together. Follow [UPDATE.md](UPDATE.md) before any change. With alpha.7 read each approved project separately and check job history for newer notes yourself.

## Okhema 0.5.0-alpha.7 · Continue by project · schema 13

In a private local Solo workspace, a participating agent can run `okhema memory pickup Projects/studio` to find the one selected handoff for that exact active claim. The working agent keeps the existing Markdown handoff current. A reader gets the same checkpoint, limits and receipt as a named read. The command cannot approve an action or transfer ownership.

**Since alpha.6** — New workspaces include pickup and checkpoint instructions. Existing workspaces can review the optional instruction changes separately. Owner edits stay under owner control. The new template asks for the reason behind a decision, its exceptions and what changed. Older handoffs are left in place.

**Compatibility** — No migration, new dependency, model, background process or automatic enrollment. The alpha.6 named commands and reference format remain available. Shared and remote workspaces are unchanged. A paused or ambiguous selection, an indirect alias or a stale checkpoint cannot supply a handoff through pickup.

**Verify and roll back** — Check the executable fingerprint and `okhema release`. In a disposable workspace, compare pickup with the named read, then pause the selection and check that neither returns the note. Follow [UPDATE.md](UPDATE.md) before updating. Retain the stopped workspace backup, matching executable and previous instructions together. With alpha.6 use `memory read NAME` for the original workflow.

## Okhema 0.5.0-alpha.6 · Project Memory · schema 13

Give a job a name you can use across sessions. In a local Solo workspace, run `okhema memory enable studio proof --limits "Draft only"` for an active job called `proof`. Save the handoff with the usual `work checkpoint`. A different tool can now run `okhema memory read studio` to recover the verified original, limits and evidence.

**Since alpha.5** — Memory is optional. It stores one reference per name and uses the checkpoint history already in your workspace. A changed file, conflicting snapshot, unresolved operation or closed job can stop recall. Check current ownership, permissions and holds before acting. Tools need to perform the read. No new service, account or model is required.

**Compatibility** — No database migration from alpha.5. The shared host and remote adapters keep their existing behavior. Older executables do not understand the Memory commands.

**Verify and roll back** — Check the package digest and `okhema release`. Try the [handoff example](https://github.com/skigsy/Okhema/blob/v0.5.0-alpha.6/docs/memory.md) in a fresh workspace. Use `okhema memory off studio` to pause recall while preserving the original. Review [UPDATE.md](UPDATE.md) before applying an update. Keep the previous executable and matching stopped workspace backup together for rollback.

## Okhema 0.5.0-alpha.5 · Pick up where you left off · schema 13

Run `okhema` in a new folder to preview an offline handoff. Run it inside a workspace to see how to catch up. The full command list is still under `okhema --help`.

Since alpha.4, `okhema brief` brings each open job, its owner, blockers and next step together. Recent handoffs follow open work. Use `okhema report` for dependencies and recovery instructions. Local `okhema work status` shows who is waiting and when a job is ready to start. `okhema work show ID` separates the handoff from its history. The underlying Markdown is unchanged.

The setup guide previews the folder and settings before asking permission to create anything. Enter `?` at the checklist prompt to browse the options. The demo now prints the commands to run it and read the handoff.

**Compatibility.** No database migration from alpha.4. The terminal layout has changed. With no arguments, Okhema now exits successfully. An empty local work list stays empty when piped. Existing workspace settings, file reservations and service permissions stay in place.

**Verify and roll back.** Check the archive digest, compare `okhema release` with the included build receipt and run the demo in a fresh local folder. Keep your current executable. For an existing workspace, follow [UPDATE.md](UPDATE.md) to preview the change and test recovery. To roll back an applied update, restore its matching backup and executable together.

## Okhema 0.5.0-alpha.4 · native work checks · schema 13

This is the first packaged preview. It adds native downloads alongside the source build. Each archive includes the executable, license notices, a build receipt and a link to the exact source. Installing the CLI creates no workspace or service. Existing users should keep their current executable and [review any workspace change](UPDATE.md) separately.

The `release` receipt describes this build and its Solo schema. Use `okhema workspace` to check the active workspace schema. An independently enrolled shared host uses schema 1000013 and its own deployment receipt. Keep its approved adapter and executable together.

Use the `okhema` command and `.okhema/` for new workspaces. Keep each older ledger with its original binary. See [transition notes](UPDATE.md). Schema 13 adds waiting dispatches to the active attempt view. A pending decision or failed read blocks further writes. A fresh read must confirm ownership, run identity and clearance before work resumes. Uncertain dispatches need writer proof to close. Conflicting delegation receipts cannot authorize writes. Expired assessments require explicit renewal and interrupted writers require independent stop confirmation.

Use stopped copies and review the update plan first. Check the original claims, owner instructions and recorded verification after migration. Reconcile external actions before restoring a paired prior executable and pre-upgrade snapshot. Native applications and model providers remain optional. Keep production services disconnected.

## Okhema 0.5.0-alpha.3 · headless plugin host · schema 12

Private candidate. Adds terminal state fencing, separate host write grants, adapter enrollment and read-only registry references. Review the [host contract](docs/host.md). Reapprove selected commands and configure a separate work token before remote writes. Run the CLI regression suite and restore rehearsal against stopped disposable copies. Existing imported systems require the original source to recover lost fields. For rollback keep the previous executable and pre-upgrade workspace paired and reconcile subsequent effects before restoring.

## Okhema 0.5.0-alpha.2 · optional receipt runner · schema 11

Isolated test build. Schema 11 records read-only attempts, cancellation and explicit recovery. No provider starts by default. Use stopped copies only. Keep the original executable and workspace for rollback and reconcile newer work before restoration. Review [the runner](docs/runner.md) before choosing a provider.

## Okhema 0.5.0-alpha.1 · isolated headless candidate · schema 10

Private test build. Keep the original command, state directory and work protocol for compatibility. Schema 10 adds optional app bindings and registry metadata storage. Use disposable fixtures only. Exercise the release tests and compare release hashes. For rollback stop the candidate, keep its data separately and reopen the original unmodified schema 9 copy with its matching binary. Reconcile later writes before any restoration. No live upgrade is authorized.

## Early workspace preview 0.4.0 · schema 9

This preview changed the command, hidden state directory and environment variable prefix. Keep launchers, authentication settings and operation keys paired with that executable. Review any custom scripts before use. No schema change or automatic conversion. Existing Veebzy installations stay on their own host. For rollback stop the new clients, retain the separate new ledger and return to the previous executable, paths and configuration. Reconcile outstanding work on its originating host. See [UPDATE.md](UPDATE.md).

## Earlier release notes

## Veebzy 0.3.0 preview · owner updates · schema 9

**Owner-reviewed upgrades bound to a SHA-256 plan: no silent updaters, no surprise migrations.**

**Exact build:** `veebzy release` prints the executable SHA-256, release
title, schema and hashes of these notes and the procedure. Match the
executable to independent build evidence; the version alone isn't unique.

**Changed:** An owner's agent can compare a candidate without writing.
`upgrade` now requires the reviewed SHA-256. Old unattended invocations
must stop and go through review. New and attached workspaces receive an
exact build receipt and the same update procedure. No background updater.

**Required to adopt:** Replace a differing executable, record the build and
procedure, repair listed missing layout files and handoffs, archive listed
legacy closed jobs, and apply the entire pending schema range. Supported
starting schemas: 1 through 9 on a stopped local host. Same schema
does not mean same build. Schema 9 separates command verify observations
from manual and probe health records; schema 8 introduced guarded actions;
schema 7 introduced optional automation.

| To schema | Required database change from the preceding schema |
| --- | --- |
| 2 | Handoff fingerprints and work requests |
| 3 | System metadata and named dependency edges |
| 4 | Check commands and observation times |
| 5 | Work request, incident and external references |
| 6 | File baselines and job evidence snapshots |
| 7 | Automation, watches, events, reviews and dispatch receipts |
| 8 | Guarded actions and unconfirmed foreground runs |
| 9 | Observation provenance (`manual`, `probe`, `verify`) for hard-proof checks |

**Optional:** Refresh selected starter guidance and stage suggestions.
Connectors, schedules, external work systems and owner rules stay with
the owner. Review any adaptation as a separate edit.

**Verify and roll back:** Follow UPDATE.md. Keep the old executable and
matching database together. An older ledger cannot know about later
transactions. A downgrade is a restore, not another upgrade.
