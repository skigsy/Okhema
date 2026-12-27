<a href="https://micahrobertson.com/assets/okhema.mp4">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/hero.webp">
    <img src="docs/media/facets.webp" width="100%" alt="Okhema · Many agents. One workspace. Watch agents share projects, switch tools and pick up where they left off. Open the 51-second film in 1080p.">
  </picture>
</a>

<div align="center">

[Watch in 1080p](https://micahrobertson.com/assets/okhema.mp4) · [Install](#install) · [Download](https://github.com/skigsy/Okhema/releases/tag/v0.5.0-alpha.9) · [Memory](#project-memory) · [Try it locally](#try-it-locally) · [Setup](INSTALL.md#your-first-workspace) · [Integrations](docs/architecture.md#bring-your-own-components)

</div>

# A workspace that outlasts your tools

**Okhema is a local workspace for AI agents.** Your projects stay in their own folders. The [tools you connect](docs/architecture.md#bring-your-own-components) can share project rules, see who’s reserved each file and pick up unfinished work from the last saved checkpoint.

One Rust executable keeps the job history and test results in a local SQLite database. Each handoff is a Markdown file you can open in any text editor. Your chats, accounts and permissions stay with each tool.

## Project Memory

**You’ve already explained why the first attempt failed. Switch agents without explaining it again.**

> **You** · Continue the badge order.
>
> **New agent** · Eight confirmed, one waiting. The paper labels smeared, so I’ll use wax pencil for badge eight. Printing stays on hold until the proof is signed.

[![Orbit shows a corrected count of eight, the water test and an unsigned proof. Open the offline walkthrough instructions.](docs/media/orbit.png)](docs/memory.md#explore-orbit)

[**Explore Orbit offline**](docs/memory.md#explore-orbit) · [Try the handoff in two terminals](docs/memory.md#try-a-handoff) · [Let your agent set it up](docs/memory.md#let-your-agent-handle-it)

The first agent thought the count was seven. Select **Recount** in Orbit to see why that answer stopped being usable. Then switch agents and open the water test behind the recommendation. The example is fictional. You can run the same checks with the local CLI.

In a private Solo workspace, turn on Memory once for the job. Your agent keeps the usual Markdown handoff current. A new agent can find it from the project’s exact work scope and check the original against the saved fingerprint. Both tools need access and must follow the project instructions. No chat import, separate notebook or background service.

**[Try it with alpha.9](docs/memory.md#run-the-trial)** · Run `okhema trial memory badge-demo` to preview the order. Add `--apply` to create a new local example, then open `badge-demo/Orbit.html`.

**[Find the line that changed](docs/memory.md#find-the-line-that-changed)** · The count changed. Can we print? With `--topic "badge printing"`, the next agent can point straight to line 7 of the proof. The signature is still missing. When a dated decision changes, Memory can also point back to the earlier wording. It checks only the handoffs approved for that pickup.

## Why I built Okhema

I wanted one part of my setup I could count on keeping.

I plug everything into Okhema. The rules I’ve written, the decisions I’ve made and the way I organize my projects stay with me. Over time, it’s started to feel like an extension of me.

There’s a real sense of security in that. I can try whatever comes out next without feeling like I have to chase every release.

I keep the core small on purpose. I want the freedom to build just about anything on top of it. Most days I can leave the foundation alone.

## Install

[Okhema 0.5.0-alpha.9](https://github.com/skigsy/Okhema/releases/tag/v0.5.0-alpha.9) is an early preview. Pick your terminal and run one command. No compiler, admin access or AI account required.

**Windows · PowerShell**

```powershell
irm https://raw.githubusercontent.com/skigsy/Okhema/main/install.ps1 | iex
```

**macOS or Linux · Terminal**

```sh
curl -fsSL https://raw.githubusercontent.com/skigsy/Okhema/main/install.sh | sh
```

The [Windows](install.ps1) and [Mac/Linux](install.sh) scripts check the download and install one executable. They leave your projects alone. [Manual downloads and other options](INSTALL.md#install-the-command)

## Try it locally

Watch two workers build [one illustration](HORIZON.md#make-one-thing-together), then see how another worker picks up the unfinished piece. The demo runs offline.

Use a local folder outside cloud sync. If your terminal can’t find `okhema`, use the commands printed by the installer. On macOS and Linux you can also run `export PATH="$HOME/.local/bin:$PATH"` in this terminal.

**Preview** what will happen. This creates nothing.

```sh
okhema trial swarm okhema-demo
```

**Run the demo** and read the handoff.

```sh
okhema trial swarm okhema-demo --apply
okhema -C okhema-demo/studio work show lens
```

Open the `relic.svg` file Okhema prints. The handoff shows who saved the iris, who took over and how they checked it. To run it again, replace `okhema-demo` with a new folder name in all three commands.

[**Start your own workspace**](INSTALL.md#your-first-workspace) or run `okhema guide` for a guided setup.

## How it fits together

New workspaces start in Solo mode with no background service. You choose which tools to connect and when to enable automation or remote access.

<p align="center">
  <picture>
    <source media="(min-width: 700px)" srcset="docs/media/capabilities-wide.png">
    <img src="docs/media/capabilities.png" width="100%" alt="Workspace essentials include handoffs, parallel work, project memory, a project map, shared rules and recovery to a separate folder. Optional features include verification, automation, monitoring, tool permissions, integrations and access across devices. Eternal Memory is in development.">
  </picture>
</p>

**Working in parallel?** File reservations work when connected tools check them before editing. Stop the current writer before handing a job to another tool.

## Guides

| I want to… | Start here |
| --- | --- |
| Bring in a project | [Use an existing folder](docs/walkthrough.md#adopt-an-existing-project) or [tour the workspace](docs/workspace.md). |
| Connect my tools | [Choose a connection](docs/architecture.md#bring-your-own-components). MCP starts read-only. |
| Switch tools mid-job | [Transfer a job](docs/walkthrough.md#switch-clients-mid-job) or [recover saved files](docs/walkthrough.md#save-and-recover-job-evidence). |
| Check what a change could break | [See what connects to one project](HORIZON.md#see-what-connects-to-one-project) or [test a change](HORIZON.md#check-a-change-across-projects). |
| Automate routine work | [Choose what can run and when](docs/automation.md). |
| Work across machines | [Connect a second computer](HORIZON.md#a-second-machine) or [enroll a shared host](docs/host.md#enrolled-shared-host). |

**Keep your workspace private.** Handoffs, snapshots and the search index can contain source text and paths. Give each tool only the access it needs.

[Design decisions](docs/decisions.md) · [Download source](https://github.com/skigsy/Okhema/archive/refs/heads/main.zip) · [Build and contribute](CONTRIBUTING.md) · [Review a package](docs/packages.md) · [Update or roll back](UPDATE.md)

## License

[MIT](LICENSE) © 2026 Micah Robertson. You can use Okhema at work, modify it and build commercial products with it. Keep the license and copyright notice with copies you distribute.

Okhema’s starter skills, templates and generated workspace files are [CC0](https://creativecommons.org/publicdomain/zero/1.0/). Your own work stays yours. [Third-party notices](THIRD-PARTY-NOTICES.txt)
