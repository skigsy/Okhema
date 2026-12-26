# Pick up where another agent stopped

Tell a new agent to continue a project. In the alpha.7 source preview, it can start with the project's exact work scope. Your agent can enable Memory once, save material changes in the handoff it already writes and verify the next pickup. The local Solo workspace keeps the original Markdown and one small reference. [Set it up with your agent](#let-your-agent-handle-it).

## Try a handoff

[Install Okhema](../README.md#install) and check `okhema --version` in both terminals. The download provides alpha.6 with named reads. The alpha.7 preview also supports pickup by scope. Use a separate build and scratch workspace to try the preview. This example uses fictional data and works offline without an AI account.

In an empty local directory, start a workspace. Choose `studio` as the name and `proof` as the job to follow.

```sh
okhema init . --apply
okhema work claim proof writer Projects/studio --brief "Check the badge proof"
okhema memory enable studio proof --limits "Draft only. Wait for signed proof before printing."
okhema work check proof writer Projects/studio
```

Confirm that the writer owns the scope. Create the folder `Projects/studio` and a fictional `count.md` inside it with the line **8 May · Eight confirmed, one waiting. Count approved. Print proof unsigned.** Replace the contents of `Handoffs/proof.md` with the writer's update.

```markdown
Studio badge order · 8 May · See [the count sheet](../Projects/studio/count.md). Eight badges confirmed, one waiting. The earlier count of seven was wrong.

## Verification
The paper labels smeared. Wax pencil stayed legible after the water test.

## Next
Prepare the eighth badge. Hold printing until the proof is signed.
```

Save the file, checkpoint it and stop the writer.

```sh
okhema work checkpoint proof writer "Corrected the count and checked the label"
```

In a fresh terminal, return to the same workspace. Run **one** of these commands. With the alpha.7 preview the reader needs only the claimed project path.

```sh
okhema memory pickup Projects/studio
```

On alpha.6, or when the approved name is already known, use the named read.

```sh
okhema memory read studio
```

The JSON includes the full update, `Handoffs/proof.md`, its SHA-256, the checkpoint time in UTC, limits, a receipt and `action_authorized: false`. The reader can report that badge eight needs wax pencil and printing stays on hold. The original writer still owns the job. Verify the transfer and check ownership before editing. Try editing the file without checkpointing. Read again and the stale answer disappears.

## Let your agent handle it

For a private local Solo workspace, give a participating agent one request.

> Turn on Project Memory for this job. Keep my restrictions in force. Use the existing handoff, verify a fresh pickup and handle future checkpoints for me. Leave other projects and global settings alone.

### Once per selection

1. Confirm a private session and the approved workspace. Check `okhema --version`, `okhema work status` and `okhema work show JOB`. Identify the exact active reservation for this work. The owner does not need to supply an ID.
2. Review existing selections and limits with authorized local access. Use `okhema memory status NAME` to inspect a known selection. Respect a pause. Do not create another name to bypass a hold. If there is no selection and the owner approves, pick a short name and run `okhema memory enable NAME JOB --limits "…"` with the actual restrictions. If scope, permission or limits are unclear, keep the work on hold.
3. Verify the client follows the workspace instructions. New alpha.7 workspaces include the rules in [SOUL.md](../assets/soul.md). In an existing or attached workspace, [review the instructions](../UPDATE.md) and merge only approved changes. For alpha.6 use the named read in the project guide. A tool without CLI access needs another authorized route to the original.

### While working

Save a short update at the usual checkpoint. Merge duplicates and carry forward what is still in force. Record only material changes, including scope, date and the original source. Capture the owner's stated reason and exceptions when known. Name the decision a correction replaces. Leave a withdrawn reason withdrawn. Keep failed attempts, verified fixes, open work and holds where they affect the next step. Use links for details. Never infer permission from a preference.

Run `okhema work checkpoint JOB OWNER "short note"` and repeat the read. Check the job, new receipt, timestamp, original hash and limits. The agent owns that verification. There is no second file to maintain.

### When a different tool takes over

On a matching private continuation, a participating agent uses `okhema memory pickup Projects/studio`. Substitute the **exact active claim** from the work ledger. Case and direction of slashes are normalized. A parent, child or path included only through an alias cannot substitute for the original claim. Jobs can cover several paths. Check the whole job belongs in the current audience before reading it.

Pickup reads local reference metadata within this private workspace. Only one active job and one matching reference can supply evidence. Two names for the job are ambiguous, even if one is paused. A malformed reference can also stop automatic lookup. Resolve ambiguity with the owner’s instructions and the relevant originals. A pause, uncertainty or missing evidence never clears a hold.

Check the complete original, newer decisions, current access and restrictions. A reader still needs a [verified transfer](walkthrough.md#switch-clients-mid-job) and a successful path check before editing. Follow links or search authorized originals when the handoff is insufficient. Job history records events and fingerprints. Preserve earlier wording in an authorized original or snapshot if it needs to remain readable.

This is automatic for tools that follow the instructions. Okhema cannot supervise unrelated apps, import past conversations or tell which project an ambiguous request meant.

## Change or pause the selection

- `okhema memory status studio` shows the current receipt and restrictions without reading the note.
- To follow a different active job, check its scope and the current selection. Run `okhema memory select studio NEW_JOB --previous RECEIPT` with the receipt you reviewed. A later job event, change of selection or pause invalidates it. Reconcile before retrying.
- `okhema memory off studio` stops recall and keeps the reference. Both pickup and named recall stop. The original and history remain on disk. Continue to respect the pause and all holds.
- After reviewing access and holds, run `okhema memory resume studio --limits "Draft only. Wait for signed proof before printing."`. The limits must match exactly. Read again before continuing.

Each name has one private reference in `.okhema/memory/`. It stores the workspace ID, selection, restrictions, revision and enabled state. The existing ledger holds checkpoint hashes. Both the reference and output can be sensitive. Keep them local. Choose a simple lowercase name such as `studio` and leave secrets out of limits and commands.

Only active jobs with an explicit checkpoint can return evidence. A changed or missing original, a conflicting later fingerprint or a closed job stops recall. So does an unresolved command or a recorded one-time action that already completed the listed next step. Check `okhema work show proof` for history. A handoff over 1,800 UTF-16 units returns the source and hash for full review instead of an excerpt that could hide a restriction. Files over 128 KiB are refused. The check verifies file contents at read time. It cannot establish that every statement is true or that another process has stopped.

[Back to Okhema](../README.md)
