# One workspace across releases

For workspaces made by packaged versions through 1.6.0, review the [Memory folder transition](../UPDATE.md#memory-folder-transition) before switching binaries.

Okhema 1.0 keeps Solo schema 13. A separate layout number describes where files live. Look in the workspace’s private `.okhema/config.json`. An absent number or `"layout":1` means the original layout. New folders created with `init`, `guide` or `setup` use layout 2. Existing `attach` folders and previously saved JSON answers retain their conventions. Add `"layout":2` when composing a new answers file.

| Purpose | Layout 1 | Layout 2 |
| --- | --- | --- |
| Editable work | Projects | Projects |
| Finished exports | Deliverables when needed | Deliverables |
| Current and closed job notes | Handoffs and Handoffs/done | Memory/Handoffs and Memory/Handoffs/done |
| Skills | Skills | Systems/Skills |
| Optional instructions | Recovery and Routines | Systems/Recovery and Systems/Routines |
| Operating data | Selected folders beside the workspace | Storage inside the workspace |

Existing notes stay readable with their original identifiers. A checkpoint records the hash of the same file each agent edits. The folder name leaves Memory, learning and external access settings unchanged. The offline trials deliberately retain their original paths.

## Try a job in a new workspace

```sh
okhema init Studio --preview
okhema init Studio --apply
cd Studio
okhema brief
okhema start proof editor Projects/cover --brief "Verify cover artwork"
okhema work check proof editor Projects/cover
```

Check the actual path before writing. A waiting reservation grants no rights. Do the work, write the result in `Memory/Handoffs/proof.md` and record how to verify it. After checking the destination, continue with the real evidence.

```sh
okhema checkpoint proof editor "Export complete, verifying the file"
okhema work inbox editor
okhema finish proof editor "Compared the exported image with the approved proof"
okhema work show proof
```

The original `work` commands remain available. To resume a waiting claim, use `work start ID OWNER` after blockers clear. Read the handoff, check the target again and confirm any pending external effect before retrying.

On an [enrolled host](host.md#enrolled-shared-host), use the approved client. `brief` displays open work and coordination from one adapter response. `start REQUEST OWNER SCOPE` sends a reservation to the shared host. Keep the brief with the owning run. Save the returned ticket. Enter the working phase and check each target with `shared phase TICKET check --scope SCOPE`. `checkpoint TICKET OWNER RECEIPT` renews with an evidence ID. `finish TICKET OWNER RECEIPT` requests completion under the host’s verification protocol. Host holds, pins and checks remain authoritative.

## Change an existing local Solo layout

1. Review [the executable upgrade](../UPDATE.md) separately. Install the reviewed 1.0 executable into the Solo workspace first. Close open work and all writers. Take a private independent backup, including optional state and any selected external storage. Test it in isolation. A local snapshot alone cannot recover a failed disk.
2. Run the following command **outside** the workspace. The preview reads the stopped database, configuration, notes, known folders and selected storage. It changes nothing. Inspect every source, destination and file list. Rehearse separately before moving originals.

```sh
okhema recovery layout Studio --to 2
```

3. Check paths used by launchers, links in hand-written notes, scripts, adapters, backup exclusions and restore tooling. A directory rename preserves original bytes. It cannot rewrite your own links or external automation. Exclude the root Storage directory from general workspace indexing and backup inputs. Protect Archive, operating state and other durable content independently. Keep project folders named Storage in scope.
4. Once approved, supply the exact digest from that review. A changed input, colliding destination, linked folder or stale review stops the change. The tool moves only known directories. It leaves other items and old parent folders untouched.

```sh
okhema recovery layout Studio --to 2 --plan REVIEWED_SHA256
okhema -C Studio doctor
okhema -C Studio update-plan --instructions
```

5. Review instruction updates separately. Check stock files and owner-edited suggestions, external launchers, notes, adopted paths, permissions and an independent recovery sample. Keep a separate copy of the approved plan. Never share its private paths.

This operation accepts a stopped, local Solo workspace with a standard Projects root and a matching installed executable. It excludes shared enrollment, external adapters, automation and active work. Those installations need coordinated updates under their existing authority. Do not manually change an enrolled database or adapter approval to force a layout upgrade.

## Reverse or recover

For a completed move, keep the 1.0 executable in place and review `okhema recovery layout Studio --to 1`. Verify the current files and supply the newly reviewed digest with `--plan`. This reversal moves current notes and keeps edits made since the first move. Restore matching instructions and tools before starting an older executable. Reconcile additional files and independent backups separately.

If a move stops after creating `.okhema/layout-transition.json`, keep writers stopped. Use the private plan and saved `.okhema/layout-<digest>.json` configuration to reconcile each directory by name and hash. Restore the original tree and matching settings or finish the approved moves. Resolve any divergent files independently. Preserve the journal outside the workspace before clearing it once all hashes and settings agree. Check doctor, job history and independent recovery before resuming.
