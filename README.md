![Okhema. Many agents. One workspace.](docs/media/banner.webp)

<a href="https://github.com/skigsy/Okhema/raw/refs/heads/main/docs/media/okhema.mp4">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/overview.webp">
    <img src="docs/media/facets.webp" width="100%" alt="Okhema in 51 seconds. See how projects, tools and agents share one workspace. Download the full film in 1080p.">
  </picture>
</a>

# A workspace that outlasts your tools

**Okhema is a local, modular workspace for everything you work on.** Your projects, decisions and ways of working live together. Change apps, switch models or bring in a team of agents. Everyone starts from the same foundation.

The name comes from [ὄχημα](https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionaries.v1%3Alsj-n76213/), Ancient Greek for *vehicle*. The Neoplatonists wrote of a *vehicle of the soul*. Okhema carries your preferences, standards and boundaries from one generation of tools to the next.

![Agents, apps, editors, models, scripts, services, devices and more connect to the same workspace.](docs/media/connections.webp)

**Bring your tools to the work.** Open the same project in different apps, give each agent a role and let your automations run alongside them. The next tool you add can build on years of work from day one.

Connect through ordinary files, the command line, MCP or your own adapters. Accounts, conversations and permissions stay with each tool.

## Bring the work you already have

Catalog a project right where it lives or start from a blueprint. Set your standards once and keep project-specific instructions beside the files they govern. One brief tells you what’s active, what’s waiting and where to pick up.

## One project, many hands

Agents can reserve different parts of a project and work in parallel. When two need the same files, they can exchange notes and arrange a handoff through a shared inbox. Only the overlapping work has to wait.

![Parallel work comes together in a shared handoff that the next session can read.](docs/media/continuity.svg)

**Switch tools mid-project.** Save a checkpoint and hand the job to another agent. It can start with the decision, the evidence and the next step. Even a small local model can follow a focused handoff without loading an entire conversation.

## A memory you can read

**Ikhnos** takes its name from [ἴχνος](https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionaries.v1%3Alsj-n51530/), Ancient Greek for a *footprint* or *trace*. Okhema carries your work forward. Ikhnos, its opt-in project memory, lets you retrace it to the note that explains why you changed course.

**Follow the decision back to its source.** Read project handoffs and selected notes as a timeline. Open the map to explore their connections. You and your agents can follow the same record back to the original words, including the corrections.

**Find the idea, even when you forget the phrase.** Search locally down to the file and line. Okhema flags outdated results. An optional local model can find related wording in a selected handoff.

![Selected observations can lead to suggestions for your private profile. You choose what to keep.](docs/media/reflection.svg)

**Make it personal.** Give a tool the preferences that matter for this project. See where each preference came from, make an exception or change your mind.

Reflection starts off. Review selected observations on demand, or use a timer to review them in batches. Use built-in rules or choose a trusted local or hosted model adapter and a spending limit. No local model is required for a personal profile.

## Workspace architecture

Work starts in **Projects**. Each project can draw on the skills and routines in **Systems** and the decisions and handoffs in **Ikhnos**.

<picture>
  <source media="(max-width: 600px)" srcset="docs/media/workspace-compact.svg">
  <img src="docs/media/workspace.svg" width="100%" alt="Projects use skills from Systems and share decisions with Ikhnos. Deliverables holds finished work. Storage keeps archives and caches separate.">
</picture>

Save finished work in **Deliverables**. **Storage** keeps archives and caches separate from active projects. Behind the scenes, the local core tracks who’s working on what, what changed and which checks passed.

## Features

One workspace brings the pieces together. Start with ordinary files and add the capabilities you want.

<picture>
  <source media="(max-width: 650px)" srcset="docs/media/features-mobile.svg">
  <img src="docs/media/features.svg" width="100%" alt="Okhema feature guide. Explore workspace setup, coordination, memory, automation and reliability. Each row describes a feature and its benefit. A text edition follows.">
</picture>

[Read the feature guide as text](docs/features.md)

## See how a change travels

Map how projects, services and tools depend on one another. Before changing a shared component, see which apps rely on it, who looks after them and how to bring them back online.

![A change to a shared component can affect services and every app that relies on them.](docs/media/dependencies.svg)

**Test both sides of a connection.** A change can pass every test in one project and still break another. Okhema can give the proposed output to the project that uses it and check whether it still works.

**Make that check count.** Require a fresh result for the exact change before the job can close. If the output or the reader changes, the old result no longer counts.

## Autonomy on your terms

Start with read-only access through MCP. Let trusted agents coordinate edits when you’re ready. Choose the events that can start work and the exact actions you’ll allow.

![A detected change can trigger approved work in parallel, followed by verification.](docs/media/automation.svg)

**Put routine work on autopilot.** Watch selected files, schedule checks and send alerts. A failed check can launch an approved repair. Independent workers can run side by side.

**Keep your workspace clear.** With a compatible integration, Okhema can open a thread for the job and archive it after verified completion. Threads you join, pin or choose to keep stay put.

## Get better at the work you repeat

**Share the method.** Skills give your tools a common library for planning, building, debugging and review. Add your own. Refine a skill once and every project that uses it benefits.

**Learn from verified work.** Choose which jobs Ikhnos can study. It can spot omissions and duplicates in a list and suggest the next step in a familiar procedure. A weekly review surfaces repeat failures and missing checks.

**Put improvements to the test.** Compare a revised skill with the original on fresh work. With your approval, Okhema can adopt a better version if it wins on at least one check and loses ground on none. Keep the original and a way to undo the change.

## Keep a way back

**Avoid doing things twice.** When a tool loses the reply to a tracked action, Okhema pauses the job. Check what actually happened and resume without repeating a successful action.

**Know what you can recover.** Save selected files with a handoff. Restore a copy to a separate folder and compare it with the recovery set. Check for missing files before you need them. Keep independent backups of your projects and personal settings.

**Upgrade with confidence.** Preview the effects of an update. The updater saves the originals and rehearses database changes on a restored copy before applying them.

## Small by design

![Okhema uses Markdown for handoffs, SQLite for local history and Rust for its core.](docs/media/core.svg)

One Rust executable includes SQLite and local search. The core runs offline without a background service or AI account. Use local models, cloud models or both.

**One machine or several.** Run a private workspace on your computer or a server you control. Connect other machines over a private network and coordinate through one shared record.

**Extend it your way.** Plug in your own search engine, connect an app through an adapter or write a worker for a specialized task. Keep the same projects underneath.

**Built in daily use.** Okhema grew out of running real projects across multiple machines, with agents sharing work, checking changes and recovering from failures.

**The longer you use Okhema, the more you own.** Your instructions, skills and handoffs are ordinary files. You can still read and use them even if you leave Okhema behind.

## Install

Give your agent one request.

> Set up https://github.com/skigsy/Okhema as my local workspace. Reuse my existing workspace if I have one and verify that a fresh session can pick up the work.

The agent can handle the native install and check the connection. You choose which projects, apps and optional services to connect.

[Setup guide](INSTALL.md) · [All guides](docs/guides.md)

---

[MIT](LICENSE) © 2026 Micah Robertson · [CC0 starters](https://creativecommons.org/publicdomain/zero/1.0/) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
