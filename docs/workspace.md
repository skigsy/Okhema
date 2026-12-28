<a href="../README.md"><img src="media/guide-workspace.svg" width="100%" alt="Okhema · Workspace"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)

<a id="whats-in-your-workspace"></a>
# Workspace architecture

**Let the work determine the structure.** A writing project, a service and an entire collection of tools can share the same workspace. Five folders separate what you make, how you make it, what you remember, what you deliver and what you keep in reserve.

<picture>
  <source media="(max-width: 600px)" srcset="media/workspace-compact.svg">
  <img src="media/workspace.svg" width="100%" alt="How the five workspace folders connect">
</picture>

## Keep files in place

[Register an existing folder](../HORIZON.md#connect-real-projects-in-place) to give it a place in your workspace without copying its contents. Code, research and ordinary notes can stay with the apps and collaborators already using them. Choose which files to index and keep the originals backed up where they live.

## Set up once

[Ask an agent to open your workspace](../INSTALL.md#with-an-ai-assistant). Okhema checks the folder, identifies an existing home and tests pickup through a fresh read-only process. A returning session can reuse the same workspace. You decide which other applications to connect.

## Start from a blueprint

A [blueprint](../assets/skills/project-blueprint/SKILL.md) gives a project a starting structure for the work ahead. Choose one suited to research, records, procedures or software. Keep the conventions that matter and adapt the rest of the folder as the project grows.

## Set standards once

Use workspace instructions for decisions that apply everywhere. Keep a project’s own rules beside its files and common methods in **Systems**. A new agent can [trace an instruction](#where-did-that-rule-come-from) to the place it came from, so you know which rule to revise.

## Find finished work

Use [Deliverables](#where-finished-files-go) for the files you want to hand over. Keep working originals in Projects, decisions in Ikhnos and archives and caches in Storage. That separation makes it easier to choose a finished file without exposing the working folder.

---

## Working with folders

`Projects` tells you where things live, `Ikhnos/Handoffs` shows where work stopped, and `Systems` maps the connections. One Rust binary and a local SQLite database handle the bookkeeping.

Run `okhema init Studio --preview` from the parent directory. If `Studio` already exists, review which projects the plan would index and which maps it would import. Replace `--preview` with `--apply` only if you want the whole plan.

![Build the executable from the checkout, then use it to set up a separate Studio workspace.](media/layout.webp)

[Where Core lives](architecture.md) · [Move a job between apps](walkthrough.md)

## Follow a job through the files

Here’s how the handoff in the film works with ordinary files. Add two example projects, `App` and `Docs`. Claiming the `app` job creates its handoff.

```text
Studio/
├── SOUL.md                   How you work
├── AGENTS.md                 Instructions for this workspace
├── Projects/
│   ├── App/
│   │   └── README.md         Hermes starts here
│   └── Docs/
│       └── guide.md          Claude Code can edit this at the same time
└── Ikhnos/Handoffs/
    └── app.md                Codex reads this before resuming App
```

![Codex completes the crown of the tower that Hermes started.](media/handoff.webp)

Hermes saves the handoff and stops writing. Once the job transfers, Codex checks ownership, reads the note and opens the same README. You can open both files in any editor and see exactly where the work stands.

The relative paths work the same way on Windows, macOS and Linux. Give each client access to the workspace and [connect it](apps.md). For agents on separate machines, use a [shared host](host.md#enrolled-shared-host). Keep the live `.okhema` database on its host.

## Where finished files go

Suppose you make a pitch deck and a film. Keep the editable scenes, notes and draft slides in `Projects/Launch/`. For a common place to find finished work, add this folder alongside `Projects/` when you have your first delivery.

```text
Studio/
├── Projects/Launch/
│   └── README.md
└── Deliverables/Launch/
    ├── Pitch.pptx
    └── Trailer.mp4
```

In the project README, record the workspace-relative path as plain text, such as `Deliverables/Launch/Pitch.pptx`. Blueprint checks local links within the project. If everyone already edits one shared deck, point to that original instead. Keep your existing project layout and any agreed delivery path.

Three separate decisions matter here. Who can open the deck? Who can revise it? Who can approve sending it to a client? A handoff records the answer for the next person. It grants no access.

New layout 2 installations include this folder. Automatic project discovery skips the workspace’s `Deliverables/` tree, even if a delivery includes sample project files. You can still adopt a project explicitly. Okhema does not enable sync or sharing. Check the destination’s access before saving a file there. If you sync this folder, changes and deletions can travel both ways. Include finished work in an independent backup and test a restore.

[Review the layout change and rollback procedure](layout.md) before moving an existing workspace.

## What setup creates

<details>
<summary><strong>Browse a fresh workspace</strong> · folders, agent instructions and local state</summary>

```text
Studio/
├── START_HERE.md                       First commands
├── AGENTS.md, SOUL.md                  Shared instructions
├── CLAUDE.md, GEMINI.md                Pointers to those instructions
├── .github/, .cursor/                  Tool-specific instruction pointers
├── Projects/    README.md              New projects and adopted project cards
├── Deliverables/                      Approved exports
├── Ikhnos/Handoffs/                   Open jobs
├── Storage/                           Local operating data
├── Systems/Skills/                    13 skill folders with SKILL.md
├── Systems/     README.md, map.md      Systems, dependencies, and source roots
├── .gitignore                          Keeps .okhema/ out of Git
└── .okhema/                            Local CLI, settings, and database
```

Finished and cancelled jobs move to `Ikhnos/Handoffs/done/`. Older handoffs may still be at the top level. Solo adds `Systems/Recovery/` and `Systems/Routines/` when you need them.

</details>

**Already have a folder?** Preview with `okhema attach DIR`. Add `--apply` to create `.okhema/`, its ignore rule, and any missing `Projects/`, `Handoffs/`, `Systems/`, and `Systems/map.md`. Okhema fills in missing folder READMEs, including in existing `Skills/`, `Recovery/`, and `Routines/` folders. Your instructions, skills, READMEs, and map stay yours.

<details>
<summary><strong>Keep build output, archives and backup staging separate</strong></summary>

For a new workspace, choose `storage` during the `guide` preview or run `okhema init Studio --storage cache,archive,staging --preview`. Keep only the options you need. After approval, Okhema creates `Studio/Storage`.

- `Cache` is for files you can rebuild. Okhema skips it in scans. Check that your backup tool excludes it too.
- `Archive` is for retired originals. Include them in your backup.
- `Staging` holds snapshots and manifests until you copy them to independent storage.

Setup moves nothing and never merges into an existing storage folder. Run `okhema doctor` to see your paths. Another folder on the same disk isn't a backup. [Test a sample restore](walkthrough.md#test-a-sample-restore).

</details>

<details>
<summary><strong>What gets saved?</strong> · changed files, handoffs and optional recovery</summary>

Okhema records the SHA-256 of the agent's Markdown handoff at each checkpoint and on completion. It compares claimed files with their state when ownership began and freezes the list as paths are released or the job closes.

Need the exact files later? Before closing, run `okhema work snapshot ID OWNER --input Projects/site/README.md` to save the handoff and that file. Use `okhema work snapshots ID` to see the files and sizes in each revision. `okhema work recover ID 1 Restored` verifies revision 1 and writes copies to a new folder. [Job snapshots](walkthrough.md#save-and-recover-job-evidence) are local and optional.

[Try the two-agent walkthrough](walkthrough.md) · [Bring in completed handoffs](decisions.md#pulse-and-memory)

</details>

## Try it from the terminal

Run these examples from the root of a **new demo workspace** using [the workspace copy of `okhema`](../INSTALL.md#when-a-binary-is-needed). They create sample jobs and system records.

<details>
<summary><strong>Run two agents, find a decision and trace a dependency</strong></summary>

### Who's editing this file?

```sh
okhema work claim edit writer Projects/site --brief "Update the homepage"
okhema work claim review reviewer Projects/site/index.html --brief "Review the copy"
okhema work status
```

`edit` is **active**. `review` is **waiting** on `edit/writer`. The reviewer can request a handoff or work elsewhere. A waiting claim is not permission to write.

<details>
<summary>Send a request, read the inbox, and clear these demo claims</summary>

```sh
okhema work request review reviewer "Let me know when the copy is ready"
okhema work inbox writer
okhema work reply edit writer review "I'll send the draft after the check"
okhema work inbox reviewer
okhema work cancel review reviewer "Demo complete"
okhema work cancel edit writer "Demo complete"
```

For real work, check the exact path before editing, write the handoff, and close with evidence. [See the full workflow](walkthrough.md).

</details>

### Where did that rule come from?

```sh
okhema index SOUL.md
okhema find "Suggested Next Steps" --json
```

The built-in search returns the file, line, quoted text, revision hash, and character offsets. If the file has changed since indexing, Okhema marks the result **stale** and withholds the quote until you reindex.

### What depends on this?

Register the dependencies, then ask what a storage change could affect.

```sh
okhema register storage ops "Restore the verified backup"
okhema register api dev "Reconnect to storage" --needs storage
okhema register site web "Restart after the API recovers" --needs api
okhema impact storage
```

Okhema reports **`api` and `site`** because the site depends on storage through the API. Use `okhema report` to read the current map.

The map reflects the connections you register or import. Health stays **unknown** until you record evidence. The board refreshes every 15 seconds; opening it doesn't start monitoring.

</details>

<a id="all-features"></a>
## Workspace reference

<details>
<summary><strong>Organize projects and knowledge</strong></summary>

- **[Guided setup](../INSTALL.md).** Keep your workflow, clarify one instruction, check links in place, review backup coverage or preview a workspace. Choose solo, team or operations defaults.
- **[Project discovery](walkthrough.md#adopt-an-existing-project).** Scan for project markers, adopt folders in place, create project cards, index notes and suggest checks. Listing a source alone doesn't adopt it.
- **[Shared instructions](#starter-kit).** Set common rules, reuse skills and give agents a consistent way to suggest next steps.
- **[Project blueprints](../assets/skills/project-blueprint/SKILL.md).** Preview a layout, check links and step inputs, generate a Markdown index and verify quotes against local sources.
- **[Citation search](#where-did-that-rule-come-from).** Find exact passages across Markdown and text files. Refresh edits and deletions, remove sources from search or connect an external search command.

</details>

<details>
<summary><strong>Coordinate work and keep the evidence</strong></summary>

- **[Work claims](#whos-editing-this-file).** Reserve paths together, see blockers, wait on prerequisites and check ownership. Renew, narrow or transfer a claim, or run a command under it.
- **[Interrupted actions](walkthrough.md#switch-clients-mid-job).** Transfer a stopped writer's job, check uncertain results at the destination and reuse a confirmed receipt instead of repeating the action.
- **[Inboxes](walkthrough.md).** Message whoever holds a claim, reply, leave notes and check when a job can start.
- **[Project memory](memory.md).** Resume from a brief, inspect job history and changed files, check handoff freshness and import completed Markdown handoffs from flat folders or staged runs.
- **[Job recovery](walkthrough.md#save-and-recover-job-evidence).** Save selected files with a handoff, list revisions and restore verified copies to a new folder.

</details>

<details>
<summary><strong>Understand the system</strong></summary>

- **[System map](decisions.md#system-graph).** Register services, import and export JSON graphs, trace direct and indirect dependencies, and document owners and recovery steps.
- **[Health checks](decisions.md#pulse-and-memory).** Record test exits, probe paths, import batches of observations, flag stale results, inspect history and export a Markdown feed.
- **[App attempts](apps.md).** Inspect a job’s pinned application and locate native controls.

</details>

<details>
<summary><strong>Connect and maintain the workspace</strong></summary>

- **[Agent integrations](#connect-agents).** Use Markdown, the CLI or the Model Context Protocol (MCP). Generate configuration for supported clients and check for drift.
- **[Automation](automation.md).** Watch files, send event notifications, review recurring issues and run approved jobs in parallel through local workers or a compatible app bridge.
- **[Multiple machines](decisions.md#one-authority).** Use authenticated thin clients or delegate coordination to an existing command-line adapter. Only one system grants claims.
- **[Storage and backups](../INSTALL.md#storage-and-backups).** Separate rebuildable files from originals, review backup coverage and test a sample restore.
- **[Maintenance](#backup-and-upgrade).** Diagnose problems, verify database snapshots, migrate older workspaces and review instruction updates without losing your edits.

</details>

### Starter kit

New workspaces include `START_HERE.md`, editable rules, project and handoff folders, and [13 portable skills](../assets/skills.json). Adjust the shared defaults in `SOUL.md`. **Attach** leaves your own instructions in charge and discovers `Skills/*/SKILL.md` instead of installing a second set.

<details>
<summary><strong>Browse all 13 skills</strong> · from planning through review</summary>

- **Plan and design:** `project-blueprint`, `domain-modeling`, `codebase-design`, `prototype`
- **Build and check:** `tdd`, `diagnosing-bugs`, `simplify`, `code-review`
- **Work across agents:** `swarm`, `handoff`, `retrieval`, `writing-for-agents`, `workspace-audit`

</details>

The [project-blueprint skill](../assets/skills/project-blueprint/SKILL.md) includes four guides and 13 templates. Preview a weekly brief with `okhema blueprint scaffold workflow Projects/Weekly`. Add `--apply` to create it, then run `okhema blueprint check Projects/Weekly`.

Layouts cover workflows, records, research, team maps and codebase maps. Before moving a file, see which documents link to it. [Export those links](decisions.md#project-blueprints) to map them alongside your services.

For an existing project, `okhema blueprint check DIR` recognizes entry files such as `AGENTS.md` or `STATUS.md` and checks local links. Use `okhema blueprint links DIR` if you only want links and input paths checked. Neither command installs a workspace, edits files, or decides which result is approved. [Layouts and graph export](decisions.md#project-blueprints)

<details>
<summary><strong>15 optional operator guides</strong> · editable checklists, not running services</summary>

Run `okhema catalog` to browse them. For example, `okhema enable backup` adds `Systems/backup.md`. It does **not** back up your files.

| Area | Guides |
| --- | --- |
| Operations | `monitoring`, `alerts`, `routines`, `review`, `power` |
| Infrastructure | `backup`, `recovery`, `remote`, `storage`, `deployment` |
| Tools and workflows | `agents`, `assistants`, `integrations`, `analytics`, `retrieval` |

[Read the guide contents](../assets/catalog.json)

</details>

### Connect agents

Name your apps during setup. `okhema sync-harnesses` previews rule pointers for known clients (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.cursor/rules/okhema.mdc`, `.github/copilot-instructions.md`) and local MCP snippets for custom apps. Add `--apply` to write local files for manual registration. `okhema doctor` reports drift. Naming an app doesn't connect it or grant access.

`okhema mcp` serves **18 read-only tools** locally over stdio. Work coordination and dispatch are separate opt-ins.

<details>
<summary><strong>MCP tools</strong> · 18 read-only, 9 optional work writes and 2 optional dispatch tools</summary>

Read: `brief`, `work_status`, `work_show`, `work_history`, `work_check`, `work_inbox`, `find`, `cite`, `report`, `impact`, `history`, `handoff_read`, `automation_events`, `agent_threads`, `weekly_review`, `blueprint_check`, `blueprint_links`, and `blueprint_audit`. The three Blueprint tools take a workspace folder path and are local only.

Only `--allow-work-writes` adds `work_claim`, `work_start`, `work_transfer`, `work_checkpoint`, `work_release`, `work_request`, `work_reply`, `work_done`, and `work_cancel`. Each write requires an owner ID. Running commands and reconciling external actions stay on the host.

`--allow-dispatch` adds `agent_routes` and `agent_dispatch`. The assistant can request a host-approved job by route and event ID. It can't supply a command or change the scope. [Remote setup](automation.md#connect-a-remote-assistant)

</details>

**Nothing starts in the background during setup.** Run `okhema run-checks` for a single pass over due checks, watched paths, and registered sources. `okhema schedule` previews a native five-minute task. Installation and removal both require `--apply`. [Configuration and examples](decisions.md#pulse-and-memory)

<details>
<summary><strong>Command reference</strong> · every CLI command by task</summary>

Use `okhema COMMAND --help` or `okhema work COMMAND --help` for arguments.

| Task | Commands |
| --- | --- |
| Set up | `inspect`, `init`, `guide`, `setup`, `attach`, `adopt`, `catalog`, `enable` |
| Project folders (`blueprint`) | `scaffold`, `audit`, `links`, `index`, `quotes`, `check` |
| Resume | `brief`, `handoff-read`, `import-handoffs` |
| Coordinate (`work`) | `claim`, `start`, `check`, `run`, `reconcile`, `checkpoint`, `release`, `transfer`, `done`, `cancel`, `status`, `show` |
| Job evidence (`work`) | `snapshot`, `snapshots`, `recover` |
| Communicate (`work`) | `request`, `reply`, `note`, `inbox` |
| Search | `index`, `find`, `forget` |
| Map systems | `register`, `import`, `export`, `impact` |
| Check health | `verify`, `observe`, `probe`, `run-checks`, `schedule`, `report`, `history` |
| Connect | `app`, `mcp`, `sync-harnesses`, `serve` |
| Automate (`automation`) | `plan`, `approve`, `disable`, `events`, `routes`, `dispatch`, `threads`, `reconcile`, `retire` |
| Weekly improvements | `review` |
| Maintain | `doctor`, `snapshot`, `release`, `update-plan`, `upgrade` |

</details>

## Automate responsibly

[Choose approved routines and permissions](automation.md) and [verify the result](operations-upgrade.md) when another project depends on it.

## Bring your own agent

Use any cloud model, local model, or shell script. Okhema never locks you into one runtime.

- **Can it read files?** Point it at the project card, shared instructions (`AGENTS.md`, `SOUL.md`), and plain Markdown handoffs.
- **Can it run commands?** Use `okhema brief` to catch up, `okhema find "restore" --json` for [hash-checked citations](#where-did-that-rule-come-from), or `okhema impact storage` to trace downstream dependencies.
- **Supports MCP?** [Connect the local server](#connect-agents) over stdio (starts read-only).
- **On another computer?** A [thin client](decisions.md#one-authority) queries the host over a trusted private tunnel or encrypted overlay. Grant project file access separately.

**Switching mid-task?** Checkpoint decisions as you work. Before [transferring a job](walkthrough.md#switch-clients-mid-job), confirm the previous writer and its worker have stopped and check for unconfirmed actions before following the last handoff. A disconnected chat is not proof the work stopped.

### Local AI, smaller context, zero cloud dependency

For slow models or tight context windows, start with `brief`, open the active handoff, and pull only the source lines you need.

If your cloud model goes offline, open the exact same handoff with a local model. Built-in FTS5 keyword search runs locally with zero embedding model and zero external vector database, or you can [connect your own search command](decisions.md#pulse-and-memory). Your model and app still govern where shared context goes.

## Run it on infrastructure you control

**Your team can run different AI providers on the same project.** Keep the workspace on one company-managed host and connect approved tools, including internal apps. Your project history, check receipts, and recovery procedures stay yours when you swap vendors.

<details>
<summary><strong>How a team can run the current preview</strong></summary>

Keep the database on one host. Connect [authenticated clients](decisions.md#one-authority) through a private encrypted connection. If an existing system already coordinates edits, a command adapter can keep it in charge of claims and handoffs.

This preview is for a trusted group. Everyone with the shared host token can coordinate work. Job owner names are cooperative labels, not individual access controls. Keep identity, source permissions, and approvals in your existing systems, and decide which material agents may send to a model provider.

</details>

## Backup and upgrade

**A release is an option, not an order.** Ask your agent to [review the update](../UPDATE.md) against your workspace before installing anything. It might recommend: "Upgrade for the interrupted-job fix, keep your approval rules and leave the Friday review off. You already do that on Mondays."

```text
Compare the latest Okhema release in this repo with my setup.
Review only the files I've authorized. Don't run the upgrade
or change anything.
Identify my installed build and the exact release or commit
you're comparing it with. Flag anything you can't verify.

What should I adopt, adapt or skip, and why? Separate required
upgrade steps from optional changes. Show me what would change,
where it conflicts with my customizations, how we'd test it
and how we'd roll back. If I'm better off waiting, say so.
Stop here and wait for my approval.
```

**`upgrade` applies changes and requires the reviewed SHA-256 plan.** It isn't a preview, and you can't pick individual database migrations. If a required change doesn't fit, stay on your current version until you've resolved it.

<details>
<summary><strong>After you approve the plan</strong> · back up, upgrade and verify</summary>

Have your agent run `CANDIDATE -C WORKSPACE update-plan` on a stopped workspace and confirm the release and workspace still match the reviewed plan. If either changed, stop and get approval for the revised plan. Pause writers and verify a restorable independent backup of the workspace and current binary before proceeding.

Choose `backup` in `okhema guide` to review what your current backup covers without installing or changing anything. `okhema snapshot backup.sqlite` creates and integrity-checks a new database copy, including any saved job revisions. Keep that copy, your configuration, instructions, handoffs, archives and actual project files on another device or with a backup provider. A project card points to the originals; it doesn't contain them.

Have your agent run `CANDIDATE -C WORKSPACE upgrade --plan APPROVED_SHA256` **with the approved newer binary and exact reviewed options**. Before migrating, Okhema saves the originals, previous binary, and `plan.json` under `.okhema/backups/APPROVED_SHA256/`, verifies hashes and permissions, and rehearses the database restore and migrations on a copy. Unedited starter instructions can refresh when `--instructions` is selected; your edited instructions stay in place, with suggestions staged in `.okhema/updates/`.

Have your agent run `okhema doctor` and verify that a fresh chat can still find the right handoff and follow your approval rules without repeating the job. Review any suggestions in `.okhema/updates/` separately. If a check fails, stop and roll back from `.okhema/backups/APPROVED_SHA256/` per [UPDATE.md](../UPDATE.md).

</details>

> **Keep the workspace private.** The index, handoffs, and snapshots can contain your source text and paths. Keep SQLite on one local disk, never on a network share or in a synced folder. Claims coordinate cooperating agents; they are not an OS sandbox and cannot stop an unrelated editor. Use [one work authority](decisions.md#one-authority) across machines.

---

← [Install](../INSTALL.md) &nbsp; · &nbsp; [All guides](guides.md) &nbsp; · &nbsp; [Architecture](architecture.md) →

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Next · Memory you can read and correct →](memory.md)
