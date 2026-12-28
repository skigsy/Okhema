<a href="../README.md"><img src="media/guide-core.svg" width="100%" alt="Okhema · Core"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)

<a id="where-does-core-live"></a>
# A small core you control

**Your workspace should still make sense if you change every tool connected to it.** Okhema puts long-lived decisions in readable files and uses a small local engine to keep track of work in progress.

![A small core you control](media/core.svg)

## Work offline

The Rust executable includes SQLite and local search. Markdown keeps instructions, skills and handoffs legible in an ordinary editor. You can read, search and coordinate local work without a model account. [See what lives where](#source-and-workspace) before moving a workspace or choosing what to back up.

---

## Where the core lives

[Workspace tour](workspace.md) · [Follow a handoff](walkthrough.md) · [Host contract](host.md)

Build Okhema once. Put the executable in the workspace where your agents work. A folder called `Core` appears in the source tree because that’s where the Rust code lives. The installed executable already contains that code.

![Source code in the checkout becomes the executable. Setup creates a separate workspace.](media/layout.webp)

## How agents share the workspace

![Three clients use Core to check ownership. The workspace holds the files and SQLite records claims and history.](media/architecture.webp)

The [film](media/okhema.mp4) follows a job through a folder, a change of writer and a change of tools. The [offline demo](../HORIZON.md#make-one-thing-together) records a real transfer you can inspect.

## Bring your own components

![Three custom components connect to the same folder.](media/components.webp)

Start with the smallest connection your tool needs. A script can call the CLI. An agent with MCP support can read the same workspace. For deeper integration, plug your component into an existing interface.

| What you’re building | Where it connects |
| --- | --- |
| A tool that works with project files | [CLI and workspace](workspace.md). Check ownership before each edit. |
| An agent that reads project history | [MCP](walkthrough.md#connect-several-clients). Grant work updates separately. |
| A custom source, app or model | [Plugin contract](host.md#enroll-a-trusted-implementation). Register an adapter and approve its exact permissions. |
| An automated worker | [Runner](runner.md). Choose which jobs it can execute and how it reports results. |

Your component can live in the project or stay in its own repository. The workspace keeps track of the work across tools. Each integration has its own permissions and can be changed independently of the project files.

## What changes when you switch harnesses?

| Layer | What it owns | What survives a switch |
| --- | --- | --- |
| Agent app | Model, chat, account and tool grants | The app keeps these private. The next agent gets its own connection. |
| CLI or MCP | Requests to the same Rust core | The next tool can read the same job by ID. |
| Core | Ownership checks, checkpoints and transfer rules | The claim stays with the current writer until a verified handoff. |
| Local SQLite | Job history, citations and recorded evidence | Both clients see the same ledger. |
| Folders | Source files, instructions and handoff notes | Any editor with access can open the current work. |

To add a harness, start with its access to the files and the CLI or a local MCP server. Add an [app adapter](apps.md) for native job tracking or a [runner](runner.md) for approved execution. Neither is required to share the workspace.

## Follow a job

1. An agent reads the brief, claims a path and checks the exact file. A waiting request has no permission to edit.
2. The agent records what it tried in the job’s Markdown file. Look in `Ikhnos/Handoffs/` in a new workspace or `Handoffs/` in layout 1. A checkpoint saves the revision. Tests run through Okhema can supply evidence for closing the job.
3. Once the writer and its workers have stopped, transfer the job. The next app reads the same record and checks the path under its own identity. [Try the commands](walkthrough.md).

![Hermes leaves the central tower unfinished at a saved checkpoint.](media/transfer.webp)

## Source and workspace

| In the checkout | In a fresh Solo workspace |
| --- | --- |
| [Identity](../src/Core/Identity/mod.rs) | The workspace keeps its ID when you change apps. |
| [Permissions](../src/Core/Permissions/mod.rs) | The host checks grants before approved commands run. |
| [Work Lifecycle](../src/Core/Work%20Lifecycle/mod.rs) | Claims, waiting requests, attempts and transfers share a job record. |
| [Evidence](../src/Core/Evidence/mod.rs) | Handoff revisions, checks and observed results stay with the job. |
| [Recovery](../src/Core/Recovery/schema.sql) | SQLite holds local state. A database snapshot covers only part of a restore. |
| [App](../src/Adapters/apps.rs) and [model](../src/Adapters/model.rs) adapters | Optional integrations translate requests. Installing the CLI doesn’t grant access to an app or a model. |

```text
Studio/
├── START_HERE.md     First commands
├── SOUL.md           Your operating preferences
├── AGENTS.md         Instructions for agents
├── Projects/         Work and project references
├── Deliverables/     Finished exports
├── Ikhnos/
│   └── Handoffs/     Open job notes and a done/ folder for closed work
├── Systems/          Dependencies and health records
│   └── Skills/       Reusable instructions
├── Storage/          Local operating data
└── .okhema/          Local executable, settings and state.sqlite
```

This is [layout 2](layout.md), the default when `init` or `guide` creates a new directory. Existing workspaces keep their paths. Running `init .` in an existing directory and running the offline trials both use the original layout.

The Recovery module in the source handles database setup and upgrades. The optional `Systems/Recovery/` folder holds your own restore instructions and snapshots. [See all generated instructions and optional folders](workspace.md).

## When more than one machine is involved

Keep the database local to a single host. Other machines need a compatible connection to that authority. Never put a live SQLite database on a network share or in a sync folder. A disconnected client must stop before writing.

A fresh install uses schema 13. The [enrolled host interface](host.md#enrolled-shared-host) also supports a separately provisioned host with a pinned adapter and a different schema. This checkout doesn’t provision that host. [Review the design decisions](decisions.md) before implementing an adapter.

## What survives a restore?

Save your [database snapshot](workspace.md), configuration, instructions, project files and handoffs together. A project card may point to originals outside the workspace. Include those originals. Check the restored copy in isolation and reconcile external actions before bringing a writer online. [Upgrade and rollback](../UPDATE.md)

---

← [Workspace](workspace.md) &nbsp; · &nbsp; [All guides](guides.md) &nbsp; · &nbsp; [Walkthrough](walkthrough.md) →

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Next · Install →](../INSTALL.md)
