# Platform support

The [connection tools](connectors.md) run locally on the same supported targets as the CLI. Optional HTTPS delivery uses bundled roots and needs outbound connectivity to the approved endpoint. No inbound service or timer is required. App support is tracked in [client compatibility](client-compatibility.md).

[Install Okhema](../INSTALL.md#packaged-downloads) · [Update a workspace](../UPDATE.md) · [Review packages](packages.md)

Okhema 1.8.2 runs locally on Windows, macOS and Linux. Use the same CLI commands on each system. The executable bundles SQLite and full-text search. Basic Memory and the offline graph need no model, account or background service.

| System | Native downloads | Tested host | Optional five-minute checks |
| --- | --- | --- | --- |
| Windows | x64 | Windows Server 2025, Windows 11 locally | Task Scheduler, signed-in user |
| macOS | Apple silicon (ARM64) and Intel (x64) | macOS 26.7.3 on each architecture | launchd user agent |
| Linux | x64 and ARM64, glibc | Ubuntu 24.04 on each architecture | systemd user timer |

**Linux.** The 1.8.2 downloads require glibc 2.38 or later on x64 and 2.39 or later on ARM64. The x64 minimum rose from 2.34 in 1.7.1. Both test hosts ran glibc 2.39. Check yours with `getconf GNU_LIBC_VERSION`.

**macOS.** The 1.8.2 binaries declare deployment targets of macOS 11.0 on Apple silicon and 10.12 on Intel. The native tests cover macOS 26.7.3 only. Run `uname -m` in a native terminal. Expect `arm64` on Apple silicon or `x86_64` on Intel. The installer also checks for Rosetta translation. Both Mac tests used native shells.

Windows ARM64 and musl distributions such as Alpine are outside this test matrix.

## What works across the five targets

| Feature | What the checks exercise |
| --- | --- |
| Install and startup | Verify the download, open a new Solo workspace in a path with spaces and accented text, check its embedded command, then remove the external command and reopen the workspace. |
| Workspace and search | Preview without writing, adopt a project in place, index a file, search over stdio and withhold a stale quote after an edit. |
| [Memory](memory.md) | Read the selected handoff, preserve its limits, detect a missing ID and a duplicate, withdraw an example and fall back to basic pickup without an encoder. |
| [Optional semantic search](recall.md#configure-an-offline-runtime) | Run the source build with real model files, check the source line for a match, abstain on an unrelated question and reject a damaged model. |
| [Graph](recall.md#the-eighth-badge) | Open the generated HTML from disk, follow a note by keyboard and filter the graph with web requests blocked. Headless Chromium on all five hosts and headless WebKit on both Macs. |
| [Coordination](walkthrough.md) and MCP | Queue an overlapping claim, reject the wrong owner, read through the local MCP process and reject an unapproved write. |
| [Connections](connectors.md) | Open two scoped readers, verify the same project evidence, review a proposal, rotate a credential and revoke access during a session. |
| [Monitoring](automation.md) and [receipt runner](runner.md) | Check a watched path, read the observation into a handoff, register a native timer, confirm its presence and remove it. The test runs checks directly and does not wait for a scheduled tick. |
| [Recovery](../UPDATE.md) | Verify the SQLite snapshot, rehearse upgrades from 1.0.0 and 1.6.0 (layout 2) and restore an earlier workspace with its matching executable. Back up project files and private state separately. |

[Native builds and tests](https://github.com/skigsy/Okhema/actions/runs/53174558195) · [1.0.0 upgrade and rollback](https://github.com/skigsy/Okhema/actions/runs/53176932566) · [1.8.1 public installs](https://github.com/skigsy/Okhema/actions/runs/53086699026) · [1.8.1 installed workspaces](https://github.com/skigsy/Okhema/actions/runs/53086687763) · [1.6.0 transition and source encoder](https://github.com/skigsy/Okhema/actions/runs/53007903148)

## Before enabling extras

- Keep the live workspace on a writable local disk outside cloud sync. Use short paths for Windows backups. On macOS and Linux, use physical paths without symlinks for registered commands and private profiles. The profile directory must belong to your account with mode `0700`.
- Run `okhema -C MyWorkspace run-checks` for one pass. Preview `schedule` before opting in. Remove a timer with `okhema -C MyWorkspace schedule --remove --apply` before moving or deleting that workspace. Removing the external command alone leaves the workspace copy and timer in place.
- [Advanced search](recall.md#configure-an-offline-runtime) uses separately installed Python packages and model files. On Intel Macs, use ONNX Runtime 1.23.2. The other four targets use 1.32.0.
- [App bindings](apps.md), [remote hosts](host.md) and external providers require their own setup and permissions. The suite uses synthetic fixtures for adapter contracts. It does not certify third-party logins or a particular live deployment.
- The downloads are unsigned. Hosted tests do not exercise graphical security prompts, Finder downloads, interactive Safari or accessibility tools. Follow your device policy if installation is blocked.
