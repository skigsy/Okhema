![Okhema. Many agents. One workspace.](docs/media/banner.webp)

**Runs on Windows, macOS and Linux.** [Install Okhema](#install) · [Supported architectures and features](docs/platforms.md)

<a href="https://github.com/skigsy/Okhema/raw/refs/heads/main/docs/media/okhema.mp4">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/overview.webp">
    <img src="docs/media/okhema-30fps.webp" width="100%" alt="Okhema in 51 seconds. See how projects, tools and agents share one workspace. Download the full film in 1080p.">
  </picture>
</a>

# A workspace that outlasts your tools

**Okhema keeps your project decisions, evidence and unfinished work in one local workspace.** Switch assistants and pick up at the last verified step. Choose the project, role and sources each connection can read. Disconnect one reader without interrupting the others. [Set up with your agent](#install).

You can [review the project locally](docs/connectors.md#read-your-project) before connecting a client. [Scoped access](docs/connectors.md) applies to that connection. Separate shell access, app accounts, chat histories and native approvals stay under their own controls.

The name comes from [ὄχημα](https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionaries.v1%3Alsj-n76213/), Ancient Greek for *vehicle*. The Neoplatonists wrote of a *vehicle of the soul*. Okhema carries your way of working from one generation of tools to the next.

## [When you change your mind](docs/reader.md#current-priorities)

Five lines in an ordinary project note tell the next agent what changed and what still needs a decision.

```markdown
Owner direction: Keep hourly SQLite snapshots.
Correction: replaces L1 with Switch to daily snapshots after lock contention.
Reason: Hourly runs overlapped long builds.
Goal: Run read-only checks offline.
Goal: Sync checks to a hosted dashboard.
```

**Daily snapshots replace hourly ones.** Memory links the change to its reason and keeps the original in view. Both goals stay open for review. The next agent can follow the exact lines in the same version of the note.

<a id="features"></a>

| Feature | What it does |
| :--- | :--- |
| **One workspace** | *Change your tools and keep your work.* |
| [Change tools freely](docs/walkthrough.md#change-tools-freely) | Connect apps, models and agents through files, the command line, MCP or your own adapters. |
| [Pick up mid-project](docs/walkthrough.md#pick-up-mid-project) | Give a new session the latest decision, evidence and next step without replaying a chat. |
| [Keep files in place](docs/workspace.md#keep-files-in-place) | Bring existing folders into one catalog without moving the originals. |
| [Set up once](docs/workspace.md#set-up-once) | Find an existing workspace and verify that a fresh client can read its brief. |
| [Set standards once](docs/workspace.md#set-standards-once) | Share instructions across the workspace and keep exceptions close to each project. |
| [Start from a blueprint](docs/workspace.md#start-from-a-blueprint) | Give a new project a structure suited to research, records, workflows or code. |
| [Find finished work](docs/workspace.md#find-finished-work) | Give final exports a home of their own, away from drafts, archives and caches. |
| [Work offline](docs/architecture.md#work-offline) | Run the core and local search without an AI account or a background service. |
| **Memory & preferences** | *Carry decisions and personal preferences forward.* |
| [Know what needs your attention](docs/reader.md#overview) | Open one view for conflicting plans, upcoming reviews and loose ends across the projects you choose. |
| [Keep the current plan in sight](docs/reader.md#current-priorities) | See which goals still stand, what changed and which questions may still need an answer. |
| [Remember why you chose it](docs/reader.md#decision-trails) | Follow a decision to the reasoning behind it, the result you wanted and the outcome you recorded. |
| [Compare decisions across projects](docs/reader.md#choices-in-context) | Find where two projects took opposite paths and read the reasoning behind each choice. |
| [See how you work](docs/reader.md#overview) | Compare your stated preferences with recurring choices and see where the context changes your mind. |
| [Trace project dependencies](docs/reader.md#overview) | Follow the connections between projects, people and tools back to the notes that explain them. |
| [Map ideas across projects](docs/reader.md#memory-map) | See where an idea comes up again and follow each connection back to the original line. |
| [Keep project guidance fresh](docs/reader.md#project-reminders) | Give the next session a project-specific reminder that steps aside when its instructions change. |
| [See decisions in context](docs/memory.md#see-decisions-in-context) | Read selected notes and handoffs on a timeline with links to sources and corrections. |
| [Find earlier decisions](docs/memory.md#find-earlier-decisions) | Find earlier jobs by project, date or title and follow changes in ownership. |
| [Choose what apps learn](docs/memory.md#choose-what-apps-learn) | Preview a project preference for an approved app. Add exceptions or withdraw it. |
| [Review preferences](docs/memory.md#review-preferences) | Let offline rules suggest preferences from examples you approve. Decide what to keep. |
| [Search by meaning](docs/memory.md#search-by-meaning) | Use an optional local model to find related wording in a selected handoff. |
| [Find the original words](docs/memory.md#find-the-original-words) | Search local files down to the line and see which results have gone stale. |
| [Verify a handoff](docs/memory.md#verify-a-handoff) | Check the saved revision and see when a later note calls a decision into question. |
| [Learn the next step](docs/memory.md#learn-the-next-step) | Get a suggestion from verified procedures. A separate check catches missing or duplicate batch IDs. |
| **Coordination** | *Keep several people and agents productive at once.* |
| [Work in parallel](docs/walkthrough.md#work-in-parallel) | Reserve only the files each agent needs so independent work can continue. |
| [Avoid edit conflicts](docs/walkthrough.md#avoid-edit-conflicts) | Agents can request a handoff in a shared inbox and see when the files are free. |
| [Work across machines](docs/walkthrough.md#work-across-machines) | Coordinate jobs across computers through one record on your private host. |
| [Limit agent access](docs/walkthrough.md#limit-agent-access) | Start with read-only MCP access. Grant editing and automation separately. |
| [Keep threads organized](docs/automation.md#keep-threads-organized) | Let a compatible app open work threads and archive them after verification. Pinned threads stay put. |
| **Skills & automation** | *Turn your best methods into repeatable work.* |
| [Reuse your best methods](docs/automation.md#reuse-your-best-methods) | Give multiple projects and agents a shared library of skills. |
| [Improve shared skills](docs/automation.md#improve-shared-skills) | Compare a revised skill on fresh work, approve an improvement and undo it if needed. |
| [Automate routine checks](docs/automation.md#automate-routine-checks) | Watch chosen files, schedule health checks and get alerts when something changes. |
| [Repair recurring faults](docs/automation.md#repair-recurring-faults) | Let a failed check start an approved repair within limits you set. |
| [Spot recurring problems](docs/automation.md#spot-recurring-problems) | Bring repeat failures and missing checks together in a weekly review. |
| **Reliability & recovery** | *See what a change affects and keep a way back.* |
| [See what depends on what](docs/operations-upgrade.md#see-what-depends-on-what) | Trace a shared component to the projects, services and apps that rely on it. |
| [Test across projects](docs/operations-upgrade.md#test-across-projects) | Require the project receiving a change to verify that exact version before the job closes. |
| [Avoid duplicate actions](docs/operations-upgrade.md#avoid-duplicate-actions) | Pause when confirmation goes missing so you can check the result before retrying. |
| [Recover earlier versions](docs/operations-upgrade.md#recover-earlier-versions) | Restore saved files to a separate folder and compare them with your current work. |
| [Find recovery gaps](docs/operations-upgrade.md#find-recovery-gaps) | Compare a test restore with the files you expected to get back. |
| [Rehearse upgrades](docs/operations-upgrade.md#rehearse-upgrades) | Preview the changes. On approval, Okhema tests the database upgrade on a copy before switching. |

## [Workspace architecture](docs/workspace.md)

**The folders stay familiar as the system grows.** You can add an agent, replace an app or automate a workflow without reorganizing a single project.

<a href="docs/workspace.md">
<picture>
  <source media="(max-width: 600px)" srcset="docs/media/workspace-compact.svg">
  <img src="docs/media/workspace.svg" width="100%" alt="Projects use shared skills from Systems and connect to decisions in Memory. Deliverables holds finished work. Storage keeps archives and caches separate.">
</picture>
</a>

Keep active work in **Projects**. **Systems** holds the skills and routines that projects share. **Deliverables** keeps finished work easy to find. **Storage** keeps the heavier archives and caches out of your way.

**Memory** keeps project handoffs so you can retrace the decisions behind your work.

## [Memory you can read and correct](docs/memory.md)

**Pick up the reasoning, too.** In [Memory](docs/recall.md), you can trace a choice to its original note, read why you made it and see which correction changed the plan. Your next agent can follow those same lines. The offline [memory map](docs/reader.md#memory-map) brings related decisions together across the projects you choose.

[![A memory map connects ideas across projects and points back to the notes behind them.](docs/media/knowledge-map.svg)](docs/reader.md#memory-map)

**New private Solo workspaces start with [automatic pickup](docs/memory.md#automatic-pickup) and offline review enabled.** In a private session, your agent can check the latest handoff, find your confirmed preferences and submit individual examples you approve. You decide which suggestions to keep, correct or withdraw. No chat import, timer or model is needed.

Choose `--no-automatic-memory` during setup or run `okhema recall automatic off` later.

## [Bring your tools to the same project](docs/walkthrough.md)

**Give each new tool a head start.** A shared brief gives it the current plan, the people and agents involved, and the decisions still open. Accounts and permissions stay with each tool.

[![Editors, apps, agents, models, scripts, services and devices connect to the same workspace.](docs/media/connections.webp)](docs/walkthrough.md)

Agents can split a project by the files they need. When their work overlaps, they can pass just that part to the next agent. The rest of the project keeps moving.

[![Independent work comes together in a handoff the next session can read.](docs/media/continuity.svg)](docs/walkthrough.md)

## [Automate approved routines](docs/automation.md)

**Decide which work to delegate and what counts as success.** Compare two versions of a skill on fresh work. Approve the revision if it does better on at least one check and loses ground on none. Keep the option to roll back.

[![A change can trigger approved work in parallel, followed by verification.](docs/media/automation.svg)](docs/automation.md)

Give a routine permission to watch for changes, run a check or start a repair. A weekly review brings repeated failures back to you so you can improve the method behind them.

## [Know what a change will affect](docs/operations-upgrade.md)

**A project can pass its own tests and still break another.** Follow the dependency map to see who uses the output, then ask the receiving project to test it before the job closes.

[![A shared component connects to the services and apps that depend on it.](docs/media/dependencies.svg)](docs/operations-upgrade.md)

If the output or the receiving code changes, the old result no longer counts. For important work, keep a recovery copy and compare a test restore against the files you expect. Keep independent backups of the full projects.

## [A small core you control](docs/architecture.md)

[![Rust runs the core, SQLite holds local history and Markdown keeps handoffs readable.](docs/media/core.svg)](docs/architecture.md)

One Rust executable includes SQLite and local search. Run it offline on your computer or coordinate several machines through a private host. Add adapters, models and workers as you need them.

Okhema grew out of daily work across multiple machines, with agents sharing projects, checking changes and recovering from failures.

**The longer you use it, the more you own.** Your instructions, skills and handoffs stay readable even if you leave Okhema behind.

## [Install](INSTALL.md)

Native downloads are available for **Windows x64**, **macOS on Apple silicon and Intel**, and **Linux x64 and ARM64** with glibc. No compiler is needed for the core workspace.

Give your agent one request.

> Set up https://github.com/skigsy/Okhema for me. Reuse my existing workspace and settings if I have one. Otherwise, install the latest release and create a private Solo workspace. Verify that a fresh session can pick up the work.

[Okhema 1.8.2](INSTALL.md#packaged-downloads) adds an [offline check](docs/checkup.md) for tools, local copies and handoff evidence. You can also [compare two readers](docs/connectors.md) before switching assistants. If you use 1.6.0 or earlier, review the [folder transition](UPDATE.md#memory-folder-transition) first.

[Setup guide](INSTALL.md) · [All guides](docs/guides.md)

---

[MIT](LICENSE) © 2026 Micah Robertson · [CC0 starters](https://creativecommons.org/publicdomain/zero/1.0/) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
