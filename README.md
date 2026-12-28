![Okhema. Many agents. One workspace.](docs/media/banner.webp)

<a href="https://github.com/skigsy/Okhema/raw/refs/heads/main/docs/media/okhema.mp4">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/overview.webp">
    <img src="docs/media/facets.webp" width="100%" alt="Okhema in 51 seconds. See how projects, tools and agents share one workspace. Download the full film in 1080p.">
  </picture>
</a>

# A workspace that outlasts your tools

**Okhema is a local, modular workspace for your projects, apps and AI agents.** Change your editor, switch models or bring in a new agent. The work stays where you put it, along with the decisions you made and the methods you’ve refined.

The name comes from [ὄχημα](https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionaries.v1%3Alsj-n76213/), Ancient Greek for *vehicle*. The Neoplatonists wrote of a *vehicle of the soul*. Okhema carries your way of working from one generation of tools to the next.

<a id="features"></a>

| Feature | What it does |
| :--- | :--- |
| **Change tools freely** | Connect apps, models and agents through files, the command line, MCP or your own adapters. |
| **Pick up mid-project** | Give a new session the latest decision, evidence and next step without replaying a chat. |
| **Work in parallel** | Reserve only the files each agent needs so independent work can continue. |
| **Avoid edit conflicts** | Agents can request a handoff in a shared inbox and see when the files are free. |
| **Limit agent access** | Start with read-only MCP access. Grant editing and automation separately. |
| **Work across machines** | Coordinate jobs across computers through one record on your private host. |
| **Keep files in place** | Bring existing folders into one catalog without moving the originals. |
| **Set up once** | Find an existing workspace and verify that a fresh client can read its brief. |
| **Start from a blueprint** | Give a new project a structure suited to research, records, workflows or code. |
| **Set standards once** | Share instructions across the workspace and keep exceptions close to each project. |
| **Find finished work** | Give final exports a home of their own, away from drafts, archives and caches. |
| **Find earlier decisions** | Find earlier jobs by project, date or title and follow changes in ownership. |
| **See decisions in context** | Read selected notes and handoffs on a timeline with links to sources and corrections. |
| **Verify a handoff** | Check the saved revision and see when a later note calls a decision into question. |
| **Find the original words** | Search local files down to the line and see which results have gone stale. |
| **Search by meaning** | Use an optional local model to find related wording in a selected handoff. |
| **Personalize each app** | Choose which preferences an app receives. Add exceptions or withdraw them. |
| **Control what Okhema learns** | Turn selected observations into suggestions on demand or on a timer. Cap model spending. |
| **Catch missed steps** | Okhema learns from verified procedures and flags missing or repeated steps. |
| **Reuse your best methods** | Give multiple projects and agents a shared library of skills. |
| **Improve shared skills** | Compare a revised skill on fresh work, approve an improvement and undo it if needed. |
| **Automate routine checks** | Watch chosen files, schedule health checks and get alerts when something changes. |
| **Repair recurring faults** | Let a failed check start an approved repair within limits you set. |
| **Keep threads organized** | Let a compatible app open and archive threads for verified work. Pinned threads stay put. |
| **Spot recurring problems** | Bring repeat failures and missing checks together in a weekly review. |
| **See what depends on what** | Trace a shared component to the projects, services and apps that rely on it. |
| **Test across projects** | Require the project receiving a change to verify that exact version before the job closes. |
| **Avoid duplicate actions** | Pause when confirmation goes missing so you can check the result before retrying. |
| **Recover earlier versions** | Restore saved files to a separate folder and compare them with your current work. |
| **Find recovery gaps** | Compare a test restore with the files you expected to get back. |
| **Rehearse upgrades** | Preview changes and test database updates on a restored copy while keeping the originals. |
| **Work offline** | Run the core and local search without an AI account or a background service. |

## Workspace architecture

**The folders stay familiar as the system grows.** You can add an agent, replace an app or automate a workflow without reorganizing a single project.

<picture>
  <source media="(max-width: 600px)" srcset="docs/media/workspace-compact.svg">
  <img src="docs/media/workspace.svg" width="100%" alt="Projects use shared skills from Systems and connect to decisions in Ikhnos. Deliverables holds finished work. Storage keeps archives and caches separate.">
</picture>

Keep active work in **Projects**. **Systems** holds the skills and routines that projects share. **Deliverables** keeps finished work easy to find. **Storage** keeps the heavier archives and caches out of your way.

**Ikhnos** takes its name from [ἴχνος](https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionaries.v1%3Alsj-n51530/), Ancient Greek for a *footprint* or *trace*. It holds handoffs and optional project memory so you can retrace the decisions behind the work.

## Bring your tools to the same project

**Give each new tool a head start.** A shared brief gives it the current plan, the people and agents involved, and the decisions still open. Accounts and permissions stay with each tool.

![Editors, apps, agents, models, scripts, services and devices connect to the same workspace.](docs/media/connections.webp)

Agents can split a project by the files they need. When their work overlaps, they can pass just that part to the next agent. The rest of the project keeps moving.

![Independent work comes together in a handoff the next session can read.](docs/media/continuity.svg)

## Memory you can read and correct

**Keep the reasoning, even when the conversation is gone.** Choose the notes to include. Follow a correction to the decision it replaced, then open the original wording. A person can explore the timeline and an agent can read the same material as structured data.

![Selected observations can lead to suggestions for a private profile. You choose what to keep.](docs/media/reflection.svg)

A private profile lets you teach an app how you like to work. A preference can belong to one project and one recipient. You can inspect its source, make an exception or withdraw it.

**Reflection starts off.** Turn it on for a single review or run it in batches with a timer. Built-in rules work offline. A trusted adapter can use a local or hosted model. You decide what it can review, how much it can spend and which suggestions to keep.

## Put repeat work on autopilot

**A method you refine once can improve every project that uses it.** Compare two versions of a skill on fresh work. Approve the revision if it does better on at least one check and loses ground on none. Keep the option to roll back.

![A change can trigger approved work in parallel, followed by verification.](docs/media/automation.svg)

Give a routine permission to watch for changes, run a check or start a repair. A weekly review brings repeated failures back to you so you can improve the method behind them.

## Know what a change will affect

**A project can pass its own tests and still break another.** Follow the dependency map to see who uses the output, then ask the receiving project to test it before the job closes.

![A shared component connects to the services and apps that depend on it.](docs/media/dependencies.svg)

If the output or the receiving code changes, the old result no longer counts. For important work, keep a recovery copy and compare a test restore against the files you expect. Keep independent backups of the full projects.

## A small core you control

![Rust runs the core, SQLite holds local history and Markdown keeps handoffs readable.](docs/media/core.svg)

One Rust executable includes SQLite and local search. Run it offline on your computer or coordinate several machines through a private host. Add adapters, models and workers as you need them.

Okhema grew out of daily work across multiple machines, with agents sharing projects, checking changes and recovering from failures.

**The longer you use it, the more you own.** Your instructions, skills and handoffs stay readable even if you leave Okhema behind.

## Install

Give your agent one request.

> Set up https://github.com/skigsy/Okhema as my local workspace. Reuse my existing workspace if I have one and verify that a fresh session can pick up the work.

The agent can handle the native install and check the connection. You choose which projects, apps and optional services to connect.

This page describes the [1.1 source](INSTALL.md#install-the-command). [Ready-made downloads](https://github.com/skigsy/Okhema/releases/latest) currently install 1.0.

[Setup guide](INSTALL.md) · [All guides](docs/guides.md)

---

[MIT](LICENSE) © 2026 Micah Robertson · [CC0 starters](https://creativecommons.org/publicdomain/zero/1.0/) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
