<a href="README.md"><img src="docs/media/guide-install.svg" width="100%" alt="Okhema · Getting started"></a>

[Okhema](README.md)  ·  [Features](README.md#features)  ·  [Guides](docs/guides.md)

# Install Okhema

[Setup with an AI assistant](#with-an-ai-assistant) · [Install the command](#install-the-command) · [Your first workspace](#your-first-workspace) · [Packaged downloads](#packaged-downloads)

**Already using an earlier workspace?** Start with the [transition and recovery instructions](UPDATE.md) before changing it. Keep the local path short, especially on Windows. Deeply nested folders can prevent SQLite from opening the backup. Stop if the backup or preview fails.

## Install the command

**Use the [1.8.2 download](#packaged-downloads) for Windows x64, macOS (Apple silicon or Intel), Linux x64 or Linux ARM64.** No compiler is needed. See [platform support](docs/platforms.md) for tested systems, optional services and limits.

**Already using Okhema?** Review the [Memory folder transition](UPDATE.md#memory-folder-transition) before switching executables.

New private Solo workspaces enable [automatic pickup](docs/memory.md#automatic-pickup) and immediate offline review of approved examples. Use `--no-automatic-memory` during setup to opt out. No background service, model or chat import is required.

## Packaged downloads

Run the command for your system or choose an archive from the [1.8.2 release](https://github.com/skigsy/Okhema/releases/tag/v1.8.2). The installer checks SHA-256 for both the archive and executable, runs a version check and installs only the command. It leaves an identical copy alone and refuses to replace a different file. It never creates a workspace.

| System | Default location |
| --- | --- |
| Windows x64, PowerShell | `%LOCALAPPDATA%\Programs\Okhema\okhema.exe` |
| macOS, Apple silicon or Intel | `~/.local/bin/okhema` |
| Linux, x64 with [glibc](docs/platforms.md) 2.38+ or ARM64 with 2.39+ | `~/.local/bin/okhema` |

Use a writable local folder. On Windows, use PowerShell with ZIP support. On macOS and Linux, the command uses `sh`, `curl`, `tar`, `mktemp`, standard file utilities and either `sha256sum` or `shasum`. The CLI uses `df` to check local storage. Choose a filesystem that supports hard links and executable files.

On macOS you can paste the command into zsh. The installer selects the native package automatically. If your device blocks unsigned software, check your organization’s policy before proceeding.

**Intel Mac users** can use the download for [optional semantic search](docs/recall.md#configure-an-offline-runtime) with ONNX Runtime 1.23.2. Basic Memory and the graph need no additional runtime.

**Windows · PowerShell**

```powershell
irm https://raw.githubusercontent.com/skigsy/Okhema/2117b71b4e91873c0665750a34573f65567e2f0e/install.ps1 | iex
```

**macOS or Linux · Terminal**

```sh
curl -fsSL https://raw.githubusercontent.com/skigsy/Okhema/2117b71b4e91873c0665750a34573f65567e2f0e/install.sh | sh
```

Check that `okhema --version` prints `okhema 1.8.2`. On Windows the default installer adds its directory to the current session and the user PATH when possible. On macOS and Linux the installer leaves shell profiles alone. If your terminal can't find the command, use `"$HOME/.local/bin/okhema" guide` or run `export PATH="$HOME/.local/bin:$PATH"` in that terminal.

For a different folder, set `OKHEMA_INSTALL_DIR` to an absolute local path before installing. This leaves PATH alone. For an offline install, save the matching installer and archive, set `OKHEMA_ARCHIVE` to the archive's full path and run the saved script. The scripts and archives are unsigned. You can [inspect the packages](docs/packages.md) and run the extracted executable directly.

Continue with [your first workspace](#your-first-workspace).

## Build from source

Use current stable Rust, [Cargo](https://doc.rust-lang.org/cargo/commands/cargo-install.html) and a native C toolchain. Obtain a trusted checkout of the [repository](https://github.com/skigsy/Okhema) at the revision you reviewed on [main](https://github.com/skigsy/Okhema/tree/main). Keep it separate from the workspace. From the directory containing `Cargo.toml` and `Cargo.lock`, run the following in PowerShell or a Unix shell. Choose unused local paths outside the checkout and cloud sync. Keep any existing installation intact.

```sh
cargo install --path . --locked --root "$HOME/.okhema-source" --target-dir "$HOME/.cache/okhema-build"
```

**Verify the installed command before setup.** On Windows use PowerShell.

```powershell
$okhema = "$HOME/.okhema-source/bin/okhema.exe"
Get-FileHash -Algorithm SHA256 -LiteralPath $okhema
& $okhema release
& $okhema recall --help
```

On macOS or Linux use the terminal.

```sh
okhema_bin="$HOME/.okhema-source/bin/okhema"
if command -v sha256sum >/dev/null; then sha256sum "$okhema_bin"; else shasum -a 256 "$okhema_bin"; fi
"$okhema_bin" release
"$okhema_bin" recall --help
```

Match the file digest to `sha256` in the release output. Check that help lists both `start` and `automatic`. If either check fails, verify the checkout and executable path before continuing.

In the commands below, replace `okhema` with `& $okhema` in PowerShell or `"$okhema_bin"` in a Unix shell. Continue to [your first workspace](#your-first-workspace).

### Remove the command

If you enabled scheduled checks, preview `okhema -C MyWorkspace schedule --remove` and repeat with `--apply` to remove that workspace’s timer. Do this before moving the workspace or removing its command.

For the source installation above, run `cargo uninstall --root "$HOME/.okhema-source" okhema`. For a packaged installation, delete only the installed executable and remove its PATH entry if the installer added it. Keep each workspace and its own `.okhema` directory together.

## Your first workspace

Leave the checkout and run these commands from a local folder outside cloud sync and other workspaces. Use your verified executable throughout. If you already have a workspace, [check it before making changes](UPDATE.md).

**Preview a new folder.** Pick an unused name. Add `--no-automatic-memory` to both `open` commands to start without automatic pickup or review. Check the preview for the setting you want.

```sh
okhema open MyWorkspace
```

**Create it** if the preview looks right. The workspace holds your instructions, project list and work history. No service starts.

```sh
okhema open MyWorkspace --apply
okhema -C MyWorkspace doctor
okhema -C MyWorkspace brief
```

Look for `Ready` and confirmation that a fresh read-only MCP process could read the brief. Compare the SHA-256 of the new workspace copy at `MyWorkspace/.okhema/bin/okhema` (`.exe` on Windows) with the executable you verified. An empty project list is normal. Open `MyWorkspace/START_HERE.md` for a tour.

On 1.8 and later, use [a scoped connection](docs/connectors.md) for a reader that should see only one project. The default workspace-wide MCP command keeps its original access. Check the granted sources and role before copying settings into a client.

**Check your memory settings.** Run `okhema -C MyWorkspace recall automatic status` and `okhema -C MyWorkspace profile status`. A new private Solo workspace normally reports `enabled: true` for pickup and `automatic_active: true` for review with the `rules` provider. Both should be false if you opted out. Use `okhema -C MyWorkspace recall automatic off` to stop both or `okhema -C MyWorkspace recall automatic on` for new work. Turning it on preserves profile settings and separate pauses.

**Bring in one project** if you have one. Keep the same terminal open. Replace `"My Project"` with the path to your project, relative to your current folder or absolute. Replace `me` with the name of the person who looks after it.

```sh
okhema -C MyWorkspace adopt "My Project" me
```

Check the folder in the preview. If you want Okhema to index its Markdown and text files locally, repeat the command with `--apply`. The original project stays where it is.

```sh
okhema -C MyWorkspace adopt "My Project" me --apply
okhema -C MyWorkspace brief
```

You should see your project and the path to its notes under `Projects`. Automatic pickup uses exact work scopes inside the configured projects directory. Adopting an external folder leaves the original in place. [Try a handoff](docs/walkthrough.md#switch-clients-mid-job) when you’re ready.

## Set up a workspace

**Connect your notes.** Once you have project notes, [open the offline memory map](docs/reader.md#memory-map) to follow a decision across projects. Choose what to include and keep the exported file private.

### With an AI assistant

Treat “set up Okhema” as a request to get one workspace ready. Use the current request and the owner’s existing decisions. Skip the questionnaire. Ask only about a real conflict, an unknown destination or missing permission.

1. **Find the existing home.** Check the selected folder and its parents for an existing workspace. If the user has no existing home, default to a separate local folder named Okhema under their home directory. Keep it outside source checkouts and cloud sync. If that path is occupied by ordinary files, leave them in place. Choose an unused location with the owner.
2. **Verify the runtime.** Keep an existing workspace with its trusted executable and current settings. For a new private Solo workspace, [install the matching package](#packaged-downloads) or [build from source](#build-from-source) if your platform needs it. Verify the version, executable digest and commands.
3. **Open the workspace.** Use the verified executable by absolute path. Run `okhema open PATH` to preview a new workspace or check a compatible existing local setup. Preserve any `--no-automatic-memory` choice on both preview and creation. For an authorized new workspace repeat the approved command with `--apply`. Check the [workspace and memory settings](#your-first-workspace) and read its instructions. Inspect partial folders without overwriting them. A shared host uses its [own connection procedure](docs/host.md).
4. **Bring the work.** If the owner picked an existing project, preview `okhema -C PATH adopt PROJECT OWNER`, including for an ordinary folder of notes. Confirm the intended material before applying. The original stays where it is. Skip unrelated scans, provider enrollment, hooks and history imports.
5. **Verify actual access.** Use the chosen app’s connection with the owner’s grants. Compare the identity, open the brief from a fresh session and check that it finds the latest permitted work. For older work use `reader history SCOPE`. Report which client and capabilities you verified. A connection snippet alone does not prove the app can read the workspace.

For authorized work in a private Solo owner session, check `okhema recall --help` and, when supported, `okhema -C PATH recall automatic status`. With pickup enabled, run `okhema -C PATH recall start SCOPE --app APP` using the exact workspace-relative project path and actual app ID. Check the [guides, evidence and confirmed preferences](docs/recall.md#start-a-private-session). A new project may have no handoff yet. After the first real checkpoint, repeat the read and verify the source and limits. Skip private pickup in shared, delegated, restricted or uncertain sessions.

The local connection check confirms a new process can read the brief. Separate client configuration, login and access grants remain with each tool. Use [the workspace guide](docs/workspace.md) for custom folder choices and [browse the guides](docs/guides.md) when you want more capabilities.

## When a binary is needed

Reading the guides needs only the source files. The shared ledger and search require a [verified executable](#install-the-command). In a terminal, `okhema guide` walks through setup. Answer `no-automatic-memory` at confirmation to opt out. With `init` or `setup`, include `--no-automatic-memory` on both preview and creation to make that choice.

## Minimal-touch guardrails (don't over-install)

Okhema is the floor, not a cage. If the owner only needs a tiny fix rather than a full workspace, follow one real task first and stop after the smallest outcome that actually solves their problem:

1. **No change.** If an existing route already answers the question, show the answer and cite the source. Stop without a build, machine inspection or install. Skip project setup for one-off tasks.
2. **One instruction.** If agents miss an existing decision, propose one sentence in the instructions they already read. For example: "When resuming reports, follow the approval in `reviews/current.md` to the current report and next period." Use a real, verified target. After approval, edit only that passage and follow it from the beginning. No new status file, skill or database.
3. **Standalone check.** If references break after moves, use `okhema blueprint links DIR`. For entry files and workflow checks use `okhema blueprint check DIR`. Both read the project recursively: confirm the whole scan is allowed. For narrower permission inspect only the named files by hand. Report broken references and any outside consumers that need separate verification. Stop without attaching, indexing or rearranging the project.
4. **Backup review.** If recovery is the concern, [check coverage](#storage-and-backups) without installing anything. With a binary, choose `backup` in `okhema guide`.
5. **Workspace.** For a new shared home, missing coordination or cross-project search, use the fast-path setup above (or the team/ops section below). Start with one project. Keep existing tools in charge of ownership, handoffs and approvals.

For existing work, ask where decisions live, which files and folders you may inspect, and what to leave alone. Prefer the recorded decision over a filename or timestamp, distinguish a recorded check from one you just ran, and ask which source governs if evidence conflicts. After any outcome, answer the original question using only what a fresh agent can read; if a fresh session is available and authorized, test it blind with just the project and question. A link check alone cannot establish approval.

## Storage and backups

[Layout 2](docs/layout.md) applies to new Okhema 1.x workspaces. Keep earlier layouts intact until a separate review.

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

Team, Operations and attached workspaces skip [automatic pickup](docs/memory.md#automatic-pickup). In private Solo, use a [named selection](docs/memory.md#let-your-agent-handle-it) when the owner approves a specific active job with explicit limits.

Keep extras separate. Preview `sync-harnesses`
and review targets and snippets before applying. Import only completed
handoffs. Review check commands and retrieval adapters before enabling them.
For configured hooks or workers, show `automation plan` and leave them
inactive until the owner authorizes that fingerprint. Prove a connection
with a disposable task and its receipt before offering unattended use.
Never apply `schedule` during onboarding or claim an unverified connection.

---

[Features](README.md#features)  ·  [Guides](docs/guides.md)  ·  [← Back to Okhema](README.md)
