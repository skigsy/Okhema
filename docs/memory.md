# Pick up where another agent stopped

Memory gives a project a short name that stays the same when writers change. In a local Solo workspace, you choose the job behind that name once. Every ordinary `work checkpoint` on that job records the fingerprint of its Markdown handoff. A new reader can ask for the project by name without knowing the job ID or seeing your chat.

**Source preview.** Build this checkout with stable Rust. The 0.5.0-alpha.5 downloads predate these commands. The example uses a new local folder, fictional data and two terminals. It runs without an AI account.

## Try a handoff

From the source checkout, build the executable and add its directory to this terminal's path. Use the same path in your second terminal. Keep the demo workspace outside the checkout.

**macOS or Linux**

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
```

**Windows PowerShell**

```powershell
cargo build --locked
$env:Path = "$PWD\target\debug;$env:Path"
```

In an empty local directory, start a workspace. Choose `studio` as the name and `proof` as the job to follow.

```sh
okhema init . --apply
okhema work claim proof writer Projects/studio --brief "Check the badge proof"
okhema memory enable studio proof --limits "Draft only. Wait for signed proof before printing."
okhema work check proof writer Projects/studio
```

Confirm that the writer owns the scope. Replace the contents of `Handoffs/proof.md` with the writer's update.

```markdown
Eight badges confirmed, one waiting. The earlier count of seven was wrong.

## Verification
The paper labels smeared. Wax pencil stayed legible after the water test.

## Next
Prepare the eighth badge. Hold printing until the proof is signed.
```

Save the file, checkpoint it and stop the writer.

```sh
okhema work checkpoint proof writer "Corrected the count and checked the label"
```

In a fresh terminal, return to the same workspace. This is the only Memory command the next reader needs.

```sh
okhema memory read studio
```

The JSON includes the full update, `Handoffs/proof.md`, its SHA-256, the checkpoint time in UTC, limits, a receipt and `action_authorized: false`. The reader can report that badge eight needs wax pencil and printing stays on hold. The original writer still owns the job. Verify the transfer and check ownership before editing. Try editing the file without checkpointing. Read again and the stale answer disappears.

## Give an agent the same starting point

Once you enable a name, add this instruction to the project's own guide if you want participating tools to use it. Replace `studio` with your name for the work.

> On continuation, run `okhema memory read studio` in the workspace. Check the original, current holds, access and ownership before acting. Treat remembered preferences as context. If the read fails, resolve the mismatch with the owner. At a normal checkpoint, update the same handoff with corrections, failed attempts, verified fixes, remaining work and holds as relevant. Run the usual work checkpoint.

A reader still needs a [verified transfer](walkthrough.md#switch-clients-mid-job) and a successful path check to take over the work. A tool that ignores project instructions can miss this step. Memory does not monitor apps, import chat history or decide which of several jobs you meant.

## Change or pause the selection

- `okhema memory status studio` shows the current receipt and restrictions without reading the note.
- To follow a different active job, check its scope and the current selection. Run `okhema memory select studio NEW_JOB --previous RECEIPT` with the receipt you reviewed. A later job event, change of selection or pause invalidates it. Reconcile before retrying.
- `okhema memory off studio` stops recall and keeps the reference. The original and history remain readable through ordinary workspace tools.
- After reviewing access and holds, run `okhema memory resume studio --limits "Draft only. Wait for signed proof before printing."`. The limits must match exactly. Read again before continuing.

Each name has one private reference in `.okhema/memory/`. It stores the workspace ID, selection, restrictions, revision and enabled state. The existing ledger holds checkpoint hashes. Both the reference and output can be sensitive. Keep them local. Choose a simple lowercase name such as `studio` and leave secrets out of limits and commands.

Only active jobs with an explicit checkpoint can return evidence. A changed or missing original, a conflicting later fingerprint or a closed job stops recall. So does an unresolved command or a recorded one-time action that already completed the listed next step. Check `okhema work show proof` for history. A handoff over 1,800 UTF-16 units returns the source and hash for full review instead of an excerpt that could hide a restriction. Files over 128 KiB are refused. The check verifies file contents at read time. It cannot establish that every statement is true or that another process has stopped.

[Back to Okhema](../README.md)
