<a href="README.md"><img src="docs/media/guide-install.svg" width="100%" alt="Okhema · Getting started"></a>

[Okhema](README.md)  ·  [Features](README.md#features)  ·  [Guides](docs/guides.md)

# Install Okhema

[Install the command](#install-the-command) · [Your first workspace](#your-first-workspace) · [Setup with an AI assistant](#with-an-ai-assistant)

**Already using an earlier workspace?** Start with the [transition and recovery instructions](UPDATE.md) before changing it. Keep the local path short, especially on Windows. Deeply nested folders can prevent SQLite from opening the backup. Stop if the backup or preview fails.

## Install the command

**Choose a version.** For the 1.1 features on this page, build the current source using the Cargo command below. The installers and downloads still provide [1.0 with its own setup instructions](https://github.com/skigsy/Okhema/blob/v1.0.0/INSTALL.md). Check the installed version before choosing commands.

**Trying Ikhnos?** The [Ikhnos guide](docs/ikhnos.md) shows how to run the offline example in a fresh folder after installation. Use an explicit destination with `setup`, `init` or `attach`. Reserve `-C` for commands that work with an existing workspace.

For a new installation, use the matching installer below or [download an archive](https://github.com/skigsy/Okhema/releases/tag/v1.0.0). The installer checks SHA-256 for both the archive and executable, runs a version check and installs only the command. It leaves an identical copy alone and refuses to replace a different file. It never creates a workspace.

| System | Default location |
| --- | --- |
| Windows x64, PowerShell | `%LOCALAPPDATA%\Programs\Okhema\okhema.exe` |
| macOS, Apple silicon or Intel | `~/.local/bin/okhema` |
| Linux, x64 or ARM64 with glibc | `~/.local/bin/okhema` |

**Windows · PowerShell**

```powershell
irm https://raw.githubusercontent.com/skigsy/Okhema/main/install.ps1 | iex
```

**macOS or Linux · Terminal**

```sh
curl -fsSL https://raw.githubusercontent.com/skigsy/Okhema/main/install.sh | sh
```

Run `okhema --version` to check the result. On Windows the default installer adds its directory to the current session and the user PATH when possible. On macOS and Linux the installer leaves shell profiles alone. If your terminal can't find the command, use `"$HOME/.local/bin/okhema" guide` or run `export PATH="$HOME/.local/bin:$PATH"` in that terminal.

For a different folder, set `OKHEMA_INSTALL_DIR` to an absolute local path before installing. This leaves PATH alone. For an offline install, save the matching installer and archive, set `OKHEMA_ARCHIVE` to the archive's full path and run the saved script. The scripts and archives are unsigned. You can [inspect the packages](docs/packages.md) and run the extracted executable directly.

**Build from source.** With Rust, Cargo, Git and a native C toolchain installed, run this from any directory.

```sh
cargo install --git https://github.com/skigsy/Okhema --locked okhema
```

This builds the current main branch. For a checkout, use `cargo build --release --locked` with a build cache outside the source folder.

**Remove the command.** Delete only the installed executable and remove its PATH entry if the installer added it. For a Cargo installation, run `cargo uninstall okhema`. Keep any workspace and its own `.okhema` directory together.

## Your first workspace

Run these commands in a terminal from a local folder outside cloud sync. Keep the demo separate. If you already have a workspace, [check it before making changes](UPDATE.md).

**Preview a new folder.** Pick a name that doesn’t exist yet. Use the same name throughout.

```sh
okhema init MyWorkspace --preview
```

**Create it** if the preview looks right. The workspace holds your instructions, project list and work history. No service starts.

```sh
okhema init MyWorkspace --apply
okhema -C MyWorkspace doctor
okhema -C MyWorkspace brief
```

Look for `Ready`. An empty project list is normal. Open `MyWorkspace/START_HERE.md` for a tour.

**Bring in one project** if you have one. Keep the same terminal open. Replace `"My Project"` with the path to your project, relative to your current folder or absolute. Replace `me` with the name of the person who looks after it.

```sh
okhema -C MyWorkspace adopt "My Project" me
```

Check the folder in the preview. If you want Okhema to index its Markdown and text files locally, repeat the command with `--apply`. The original project stays where it is.

```sh
okhema -C MyWorkspace adopt "My Project" me --apply
okhema -C MyWorkspace brief
```

You should see your project and the path to its notes under `Projects`. For [Project Memory](docs/memory.md), start the next chat with the project you want to continue. Use `okhema brief` when you want an overview of the workspace. [Try a handoff](docs/walkthrough.md#switch-clients-mid-job) when you’re ready.

## Set up a workspace

### With an AI assistant

Treat “set up Okhema” as a request to get one workspace ready. Use the current request and the owner’s existing decisions. Skip the questionnaire. Ask only about a real conflict, an unknown destination or missing permission.

1. **Find the existing home.** Check the selected folder and its parents for an existing workspace. If the user has no existing home, default to a separate local folder named Okhema under their home directory. Keep it outside source checkouts and cloud sync. If that path is occupied by ordinary files, leave them in place. Choose an unused location with the owner.
2. **Choose the right runtime.** Prefer the trusted installed version. For a new installation, detect the platform and use the matching [installer](#install-the-command). Verify the version and release identity. A source ZIP is sufficient for reading the guides. The shared ledger and search need the executable.
3. **Reuse the workspace.** Run `okhema open PATH` to preview creation or check an existing local setup. For an authorized new workspace repeat with `--apply`. It creates the five-folder layout, runs health checks and opens a fresh, read-only MCP process. Repeating the request preserves an existing workspace. An interrupted setup, a partial folder or a different host requires inspection. Never recover by overwriting it. A shared host uses its [own connection procedure](docs/host.md).
4. **Bring the work.** If the owner picked an existing project, preview `okhema -C PATH adopt PROJECT OWNER`, including for an ordinary folder of notes. Confirm the intended material before applying. The original stays where it is. Skip automatic scanning, provider enrollment, hooks and personal analysis.
5. **Verify actual access.** Use the chosen app’s connection with the owner’s grants. Compare the identity, open the brief from a fresh session and check that it finds the latest permitted work. For older work use `reader history SCOPE`. Report which client and capabilities you verified. A connection snippet alone does not prove the app can read the workspace.

The local connection check confirms a new process can read the brief. Separate client configuration, login and access grants remain with each tool. Use [the workspace guide](docs/workspace.md) for custom folder choices and [browse the guides](docs/guides.md) when you want more capabilities.

## When a binary is needed

Prefer a trusted existing executable. Otherwise check the OS and processor, then use the [installer or source build](#install-the-command) with the owner's approval. If another version is installed, keep it and set `OKHEMA_INSTALL_DIR` to a separate folder for review. Verify the exact command path and `okhema release` before setup. Keep an existing workspace with its own binary.

For a local source build, set `CARGO_TARGET_DIR` to `%LOCALAPPDATA%\Okhema\build-cache` on Windows or `~/.cache/okhema-build` on macOS and Linux unless the owner names another cache. Use the resulting `release/okhema` (`.exe` on Windows). In a terminal, `okhema guide` walks through setup and prints a suggested instruction.

## Minimal-touch guardrails (don't over-install)

Okhema is the floor, not a cage. If the owner only needs a tiny fix rather than a full workspace, follow one real task first and stop after the smallest outcome that actually solves their problem:

1. **No change.** If an existing route already answers the question, show the answer and cite the source. Stop without a build, machine inspection or install. Skip project setup for one-off tasks.
2. **One instruction.** If agents miss an existing decision, propose one sentence in the instructions they already read. For example: "When resuming reports, follow the approval in `reviews/current.md` to the current report and next period." Use a real, verified target. After approval, edit only that passage and follow it from the beginning. No new status file, skill or database.
3. **Standalone check.** If references break after moves, use `okhema blueprint links DIR`. For entry files and workflow checks use `okhema blueprint check DIR`. Both read the project recursively: confirm the whole scan is allowed. For narrower permission inspect only the named files by hand. Report broken references and any outside consumers that need separate verification. Stop without attaching, indexing or rearranging the project.
4. **Backup review.** If recovery is the concern, [check coverage](#storage-and-backups) without installing anything. With a binary, choose `backup` in `okhema guide`.
5. **Workspace.** For a new shared home, missing coordination or cross-project search, use the fast-path setup above (or the team/ops section below). Start with one project. Keep existing tools in charge of ownership, handoffs and approvals.

For existing work, ask where decisions live, which files and folders you may inspect, and what to leave alone. Prefer the recorded decision over a filename or timestamp, distinguish a recorded check from one you just ran, and ask which source governs if evidence conflicts. After any outcome, answer the original question using only what a fresh agent can read; if a fresh session is available and authorized, test it blind with just the project and question. A link check alone cannot establish approval.

## Storage and backups

[Layout 2](docs/layout.md) applies to new Okhema 1.0 workspaces. Keep earlier layouts intact until a separate review.

Opt-in during setup or whenever the user asks about recovery. For a backup
review or new workspace, ask what can't be rebuilt, what already protects it,
and when a restore last worked. If the current setup covers it, keep it.
Otherwise identify the gap and a separate disk or provider. If none is
available, say what's unprotected and let setup continue. Never count another
folder on the same disk as a backup.

For a **new** workspace, offer separate storage if useful. For example,
`okhema init Studio --storage cache,archive,staging --preview` proposes
`Studio/Storage`. In `guide`, type `storage` at the
workspace confirmation. For JSON setup, add `"layout":2,"storage":["cache","archive","staging"]`
to the answers. Omit any unwanted options. The `backup` and `storage`
**packs** are checklists; selecting them does not create these folders.

- `cache`: direct rebuildable output to `Cache`. Okhema adds `CACHEDIR.TAG` and skips it in scans. Confirm the backup tool's own exclusion policy.
- `archive`: keep retired originals in `Archive`. Include it separately, even if the workspace is already backed up.
- `staging`: use `Staging` for fresh database snapshots and manifests awaiting independent backup. Never put the backup destination inside a source.

Show both paths and the inclusion and exclusion list before approval.
Keep active work and the live database local. Do not move files, merge
folders, change backup settings or start a schedule. After setup, check
`doctor` against the approved layout. With permission, [test a sample
restore](docs/walkthrough.md#test-a-sample-restore) from a separate copy.
Report what was restored and what remains unverified.

## Team, automation, and operations setup (opt-in)

Use this section when the user asks for team coordination, multiple machines,
file watches, hooks, Friday review, parallel agents or custom workspace layouts.
For remote clients use a separate folder with `.okhema/remote.json` and no
database. Keep one work authority. If another tool coordinates work, use an
approved [command adapter](docs/decisions.md#one-authority) before issuing
claims. Without one, leave claims with that tool. Never start a host or enable
MCP writes implicitly.

Ask what to call a new workspace (default `Okhema`) and where to put it.
Ask **"Which apps do you use? Codex, T3 Code, Orca, Claude Code, something else, or several?"** Keep their names in `apps`. Offer these independent choices:

- **Watch files:** which workspace files should trigger an event if their contents change, disappear or return?
- **Hooks:** which file, health or completed-job events matter? Keep them local unless the owner approves a particular destination and program.
- **Friday review:** save a weekly report of recurring failures, gaps and proposed improvements? Rule changes stay with the owner.
- **Parallel agents:** should an assistant request each job or should a matching event start it? Identify the app, trusted worker or bridge, exact trigger, allowed path, verification, concurrency limit and whether untouched finished threads may be archived. If the app isn't ready, keep its name and defer connection.

Use [automation setup and permissions](docs/automation.md) for the JSON and bridge contract. Show the trigger and action together in the preview. Record a command only if supplied or confirmed by the owner. App choices are not permission to run programs, dispatch jobs, archive threads or install a schedule.

Offer [separate storage](#storage-and-backups) before finalizing the plan.
`okhema inspect` checks the machine; `inspect PATH` counts shallow project
markers without opening documents. Inspect only approved roots.

- **New folder, defaults:** `okhema init DIR --preview` proposes a starter kit for a destination that doesn't exist yet.
- **New folder, custom setup:** Recommend solo for one owner, team for overlapping edits, or operations for uptime and recovery needs. Offer `Projects` or their label, such as `Clients`. Use `catalog` to offer relevant editable guides, not running services. Solo adds Recovery and Routines only when needed. Preview `okhema setup DEST --answers JSON` with absolute paths and the JSON as one argument. For example:

```json
{"name":"Studio","projects":"Clients","level":"team","sources":[],"modules":["backup","review"],"apps":["T3 Code","My editor"],"automation":{"watch":["Clients/site/status.txt"],"friday":true}}
```

- **Existing projects:** Prefer a separate workspace and preview `okhema adopt PATH OWNER` for a selected project once the workspace exists. Applying indexes its Markdown and text, registers it and writes a workspace card without moving the project. Folders listed in `guide` or `setup` as sources are not adopted or indexed during setup. Only list approved folders: `run-checks` will index their Markdown and text.
- **Existing folder as workspace:** Preview `okhema attach DIR` only if the owner wants files added there. It adds private state, an ignore rule, missing Projects, Handoffs and Systems folders, folder READMEs and Systems/map.md. Existing instructions, skills, READMEs and maps stay intact. Preview `adopt --scan DIR` and `import FILE` separately for approved inputs.
- **Whole directory:** Use `okhema init DIR --preview` on an existing folder only with permission to scan `DIR/Projects` (or the subfolders of `DIR` if `Projects` is absent) and look for registry.json at the top two levels. Applying attaches, indexes discovered projects and merges compatible graphs.

Show the destination, proposed files (including `.okhema/build.json` and
`.okhema/UPDATE.md`), guides, sources to index, graphs and
what stays untouched. For each approved plan repeat the preview command
with `--apply` instead of `--preview` (or append `--apply` if absent).
If interrupted, report partial files. Never delete or overwrite work to retry.

From the workspace root use `./.okhema/bin/okhema` (`.exe` on Windows).
Read START_HERE.md, AGENTS.md and SOUL.md when present. Run `doctor` and
`report`. Check `work status` with the correct authority. With permission,
record one project check using `verify`. Show `brief`, Systems/map.md,
how to open the folder in another agent and the next useful action.
Show the owner how to find `.okhema/UPDATE.md` even if their agent ignores
hidden folders. For attached or customized instructions, propose a pointer
in the file they already use; leave it alone without separate approval.

For provider continuity, try `brief` from a second authorized client without
giving it the job ID. Have it find the owner, latest verified result and
next safe step. For [interrupted external actions](docs/walkthrough.md#switch-clients-mid-job),
use a disposable destination and verify its records independently. Never
test a switch by repeating a real purchase, shipment or send.

For optional [Project Memory](docs/memory.md#let-your-agent-handle-it) in a local Solo workspace, have the agent set up one approved project and verify pickup in a fresh session. Leave all other jobs alone.

Keep extras separate. Preview `sync-harnesses`
and review targets and snippets before applying. Import only completed
handoffs. Review check commands and retrieval adapters before enabling them.
For configured hooks or workers, show `automation plan` and leave them
inactive until the owner authorizes that fingerprint. Prove a connection
with a disposable task and its receipt before offering unattended use.
Never apply `schedule` during onboarding or claim an unverified connection.

---

← [Okhema](README.md) &nbsp; · &nbsp; [All guides](docs/guides.md) &nbsp; · &nbsp; [Workspace](docs/workspace.md) →

---

[Okhema](README.md)  ·  [Features](README.md#features)  ·  [Guides](docs/guides.md)  ·  [Return to Okhema →](README.md)
