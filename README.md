<a href="https://micahrobertson.com/assets/okhema.mp4">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/hero.webp">
    <img src="docs/media/facets.webp" width="100%" alt="Okhema · Many agents. One workspace. Watch agents share projects, switch tools and pick up where they left off. Open the 51-second film in 1080p.">
  </picture>
</a>

<div align="center">

[Watch in 1080p](https://micahrobertson.com/assets/okhema.mp4) · [Install](#install) · [Download](https://github.com/skigsy/Okhema/releases/tag/v0.5.0-alpha.13) · [Ikhnos](#ikhnos) · [Try it locally](#try-it-locally) · [Setup](INSTALL.md#your-first-workspace) · [Integrations](docs/architecture.md#bring-your-own-components)

</div>

# A workspace that outlasts your tools

**Okhema is a local workspace for AI agents.** Your projects stay in their own folders. The [tools you connect](docs/architecture.md#bring-your-own-components) can share project rules, see who’s reserved each file and pick up unfinished work from the last saved checkpoint.

One Rust executable keeps the job history and test results in a local SQLite database. Each handoff is a Markdown file you can open in any text editor. Your chats, accounts and permissions stay with each tool.

## Ikhnos

**Eight badges. Two sevens. No eight.**

Ask a new agent to pick up a badge order. The handoff explains why the count changed from seven to eight and why the studio switched to wax pencil. Three earlier orders showed that the studio checked every ID. Ikhnos applies that check to the draft and finds the duplicate. Printing still needs a signed proof.

[![Ikhnos connects the badge order to the draft, earlier orders and print hold.](docs/media/ikhnos.png)](docs/ikhnos.md#the-eighth-badge)

[**Explore the eighth badge**](examples/ikhnos.html) · [**Run the trial**](docs/ikhnos.md#the-eighth-badge) · [**How the checks work**](docs/ikhnos.md#self-improvement)

| Feature | What it does |
| --- | --- |
| [Basic Memory](docs/ikhnos.md#basic-memory) | Picks up a verified handoff with its corrections, evidence and limits. Existing Memory selections work unchanged. |
| [Advanced Memory](docs/ikhnos.md#advanced-memory) | Suggests an original line when your question uses different words. Each request needs an explicit flag and a separately configured local encoder. |
| [Self-Improvement](docs/ikhnos.md#self-improvement) | Catches missing IDs and [learns a sequence](docs/ikhnos.md#learn-the-next-step-in-a-procedure) from independently verified jobs. Suggests a next step only when the prerequisites match. |

**Try Ikhnos locally.** [Install Okhema](#install), then run `okhema trial ikhnos badge-demo` to preview the example. Add `--apply` to create the folder and open `badge-demo/Ikhnos.html`. The trial runs offline without a model. Advanced Memory and learning are off by default in your own workspace.

## Project Memory

**You’ve already explained why the first attempt failed. Switch agents without explaining it again.**

> **You** · Continue the badge order.
>
> **New agent** · Eight confirmed, one waiting. The paper labels smeared in water. Wax pencil stayed legible, so I’ll use it for the draft. Printing stays on hold until the proof is signed.

[**Explore the Memory graph**](docs/memory.md#explore-ikhnos) · [Try the handoff in two terminals](docs/memory.md#try-a-handoff) · [Let your agent set it up](docs/memory.md#let-your-agent-handle-it)

Open **Recount** to see why the count changed. Follow **Water test** to see why the studio chose wax pencil.

In a private Solo workspace, turn on Memory once for the job. Your agent keeps the usual Markdown handoff current. A new agent can find it from the project’s exact work scope and check the original against the saved fingerprint. Both tools need access and must follow the project instructions. No chat import, separate notebook or background service.

**[Try the original Memory example](docs/memory.md#run-the-trial)** · Preview with `okhema trial memory badge-demo`. Add `--apply` to create a fresh local example, then open the HTML file named in the output. [Ask about badge printing](docs/memory.md#find-the-line-that-changed) to see why the order is still on hold.

**[What if you remember different words?](docs/memory.md#find-the-water-test)** · You ask whether the paper stock worked for *waterproof labels*. Both handoffs say *paper labels*. Your agent can try both phrases in one pickup. Run this from the folder containing the new `badge-demo` folder.

```sh
okhema -C badge-demo memory pickup Projects/studio --with Projects/materials --topic "waterproof labels" --alternate "paper labels"
```

The water test appears in `Handoffs/proof.md:4` and `Handoffs/label.md:3`. A separate pointer to `Handoffs/proof.md:7` keeps the print hold in view. Okhema matches words locally in the two approved handoffs. It uses no model and never guesses which projects to open.

**[One name across files and notes](docs/memory.md#match-a-product-name)** · Ask for the CopperLeaf proof. Memory can point to `copperleaf-proof.md` in one line and “Copper Leaf printing is on hold” in another. It reads the approved handoff and leaves the named file alone.

## Why I built Okhema

I wanted one part of my setup I could count on keeping.

I plug everything into Okhema. The rules I’ve written, the decisions I’ve made and the way I organize my projects stay with me. Over time, it’s started to feel like an extension of me.

There’s a real sense of security in that. I can try whatever comes out next without feeling like I have to chase every release.

I keep the core small on purpose. I want the freedom to build just about anything on top of it. Most days I can leave the foundation alone.

## Install

[Okhema 0.5.0-alpha.13](https://github.com/skigsy/Okhema/releases/tag/v0.5.0-alpha.13) is an early preview. Pick your terminal and run one command. No compiler, admin access or AI account required.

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

[**See the 1.0 workspace**](docs/layout.md) · Open Ikhnos for job notes, Projects for editable work and Deliverables for finished exports. Systems keeps the tools and guides. Storage holds local operating data. Existing workspaces stay in their original layout until you choose a migration.

New workspaces start in Solo mode with no background service. You choose which tools to connect and when to enable automation or remote access.

[Workspace basics](docs/workspace.md) · [Ikhnos](docs/ikhnos.md) · [Project map](HORIZON.md#see-what-connects-to-one-project) · [Verification](HORIZON.md#check-a-change-across-projects) · [Recovery](UPDATE.md)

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
