![Okhema. Many agents. One workspace.](docs/media/banner.webp)

<a href="https://github.com/skigsy/Okhema/raw/refs/heads/main/docs/media/okhema.mp4">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/overview.webp">
    <img src="docs/media/okhema-30fps.webp" width="100%" alt="Okhema in 51 seconds. See how projects, tools and agents share one workspace. Download the full film in 1080p.">
  </picture>
</a>

# A workspace that outlasts your tools

**Okhema is a local, modular workspace for your projects, apps and AI agents.** Change your editor, switch models or bring in a new agent. The work stays where you put it, along with the decisions you made and the methods you’ve refined.

The name comes from [ὄχημα](https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionaries.v1%3Alsj-n76213/), Ancient Greek for *vehicle*. The Neoplatonists wrote of a *vehicle of the soul*. Okhema carries your way of working from one generation of tools to the next.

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
| [See decisions in context](docs/memory.md#see-decisions-in-context) | Read selected notes and handoffs on a timeline with links to sources and corrections. |
| [Find earlier decisions](docs/memory.md#find-earlier-decisions) | Find earlier jobs by project, date or title and follow changes in ownership. |
| [Choose what apps learn](docs/memory.md#choose-what-apps-learn) | Preview a project preference for an approved app. Add exceptions or withdraw it. |
| [Review preferences](docs/memory.md#review-preferences) | Turn selected observations into suggestions on demand or with your own timer. Cap paid model use. |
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
  <img src="docs/media/workspace.svg" width="100%" alt="Projects use shared skills from Systems and connect to decisions in Ikhnos. Deliverables holds finished work. Storage keeps archives and caches separate.">
</picture>
</a>

Keep active work in **Projects**. **Systems** holds the skills and routines that projects share. **Deliverables** keeps finished work easy to find. **Storage** keeps the heavier archives and caches out of your way.

**Ikhnos** takes its name from [ἴχνος](https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionaries.v1%3Alsj-n51530/), Ancient Greek for a *footprint* or *trace*. It holds handoffs and optional project memory so you can retrace the decisions behind the work.

## [Memory you can read and correct](docs/memory.md)

**Keep the reasoning, even when the conversation is gone.** Choose the notes Ikhnos should include. Follow a correction to the decision it replaced, then open the original wording. A person can explore the timeline and an agent can read the same material as structured data.

[![Selected observations can lead to suggestions for a private profile. You choose what to keep.](docs/media/reflection.svg)](docs/memory.md)

With an optional private profile, you can preview the preferences a connected app may request for a project. Inspect the source, make an exception or withdraw a preference at any time.

**Reflection starts off.** Turn it on for a single review or run it in batches with a timer. Built-in rules work offline. A trusted adapter can use a local or hosted model. You decide what it can review, how much it can spend and which suggestions to keep.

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

Give your agent one request.

> Set up https://github.com/skigsy/Okhema as my local workspace. Reuse my existing workspace if I have one and verify that a fresh session can pick up the work.

The agent can handle the native install and check the connection. You choose which projects, apps and optional services to connect.

[Download Okhema 1.1.0](https://github.com/skigsy/Okhema/releases/tag/v1.1.0) for Windows x64, Linux x64 or ARM64, and Intel Mac. On Apple silicon, use the [1.0.0 installer](https://github.com/skigsy/Okhema/blob/v1.0.0/INSTALL.md) while the native 1.1.0 download is pending.

[Setup guide](INSTALL.md) · [All guides](docs/guides.md)

---

[MIT](LICENSE) © 2026 Micah Robertson · [CC0 starters](https://creativecommons.org/publicdomain/zero/1.0/) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
