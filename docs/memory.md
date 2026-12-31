<a href="../README.md"><img src="media/guide-memory.svg" width="100%" alt="Okhema · Memory"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)

<a id="pick-up-where-another-agent-stopped"></a>
# Memory you can read and correct

Use [context and scoped readers](connectors.md) to see the current evidence for one project. Pausing a selection still applies. A client suggestion goes to a separate review queue and cannot become a published memory by itself.

**The most useful thing a workspace can remember is why you changed your mind.** Memory keeps decisions close to their sources, so you can follow the reasoning and see what still applies.

![Memory you can read and correct](media/reflection.svg)

## Why you chose it

Open [Decisions](reader.md#decision-trails) to retrace the thinking behind your work. A recorded reason explains a choice. An intended result tells you what to look for. A reported outcome tells you what the source says happened. Follow the links back to the original words and any later correction.

[Recurring choices](reader.md#recurring-choices) bring related preferences together across notes you select. You decide whether they belong in your profile.

## Automatic pickup

**New private Solo workspaces in Okhema 1.2.0 and later enable automatic pickup and offline review by default.** Opening or updating an existing workspace preserves its settings. Check `okhema recall --help` for `start` and `automatic` before using the new commands.

A participating agent in your private owner session runs `okhema recall start SCOPE --app APP` for the exact project and current app. It can find the [project guides](reader.md#project-guides), verify a recent handoff and return confirmed preferences with their exceptions. Only use this with permission to read those sources. Skip shared, delegated or restricted sessions. [Check what the agent receives](recall.md#start-a-private-session).

| Your choice | Control |
| --- | --- |
| Check the workspace | `okhema recall automatic status` shows eligibility and whether pickup is enabled. |
| Create without automatic pickup or review | Add `--no-automatic-memory` to `open`, `init` or `setup` when creating the workspace. In `guide`, answer `no-automatic-memory` at confirmation. |
| Stop automatic pickup and immediate review | `okhema recall automatic off` preserves your originals, selections and profile. |
| Turn it on for new work | `okhema recall automatic on` leaves earlier jobs, separate pauses and existing profile settings alone. |
| Check or pause the profile only | Use `okhema profile status` or `okhema profile pause`. Project handoffs stay available. |

Automatic pickup relies on an agent following the workspace instructions. It runs locally without a service, model, timer or chat import. Named selections and separately configured review schedules have their own controls.

## Find earlier decisions

Close a conversation without losing the thread of the work. Search [earlier jobs](reader.md#find-older-work-from-a-new-session) by project, title or date. Follow a job back through the people and agents involved, the checkpoints they saved and the outcome they verified.

## See decisions in context

Read your selected notes alongside completed handoffs in a [project timeline](reader.md#open-the-timeline). Follow a correction back to the decision it replaced.

To see where the same idea comes up in other projects, build an offline [memory map](reader.md#memory-map) from the notes you choose. Follow a connection to its exact source or give an agent the same evidence in JSON.

## Verify a handoff

A later instruction can change a decision even if the original file stays untouched. The reader checks the [saved revision](reader.md#read-the-evidence) and looks for newer notes. If the record needs review, it withholds the earlier text until you can establish what still applies.

## Find the original words

Search indexed files locally and go straight to the passage behind a decision. Each [citation](decisions.md#evidence-citations-and-snapshots) identifies the source, revision and location. If a file changed after indexing, Okhema flags the result so you can reopen the original before relying on it.

## Search by meaning

Sometimes you remember the idea and forget the exact phrase. [Advanced Memory](recall.md#advanced-memory) can use an optional local model to find related wording in a selected handoff. A strong match points you back to the original line. Weak or ambiguous matches stay out of the results.

## Choose what apps learn

Your [private profile](profile.md#make-it-yours) lets you choose which app receives each confirmed project preference. Preview a topic, add an exception or correct the value. A private startup request returns confirmed preferences for the specified project and app. Keep the response private.

## Review preferences

Automatic review uses offline rules on individual examples you approve about detail, tone, format, spelling or units. Two independent examples can suggest a preference. You decide whether to confirm it. Choose [when to review examples](profile.md#review-timing) or separately configure a trusted [local or hosted model](profile.md#optional-model-adapters) and spending limits.

## Learn the next step

With learning enabled separately, Memory learns the order of a [procedure](recall.md#learn-the-next-step-in-a-procedure) from independently verified jobs. It can suggest the next step in unfinished work and show which jobs support that advice. A separate [batch check](recall.md#self-improvement) catches missing or repeated IDs even when the total looks right.

---

## Enable project memory

[Automatic pickup](#automatic-pickup) works without a named selection for eligible new work. To follow a specific active job with explicit limits, use a named selection. [Set it up with your agent](#let-your-agent-handle-it). The commands below continue to work on their documented versions.

<a id="explore-orbit"></a>
## Explore Memory

[Download the Memory graph](../examples/orbit.html) using **Download raw file** and open it offline. Select a node to read alongside the graph, or choose **Notes** to browse the available notes. Follow a link and use the arrows to go back or forward. **Expand note** fills the window. Press Escape to restore the graph, then Escape again to close the pane.

Compare **Earlier count** with **Count sheet**. Open **Water test** to see what survived soaking. **Waterproof labels** links to both passages and the separate print hold. [Find those lines from the terminal](#find-the-water-test).

In **Badge order**, try **Pause materials** or **Change original**. The combined pickup disappears. **Print hold** remains. **Reset** restores the fictional order. The graph never reads your workspace. The earlier checkpoint is included for comparison. In your own work, preserve the original or take an authorized snapshot if you need the earlier wording.

## Run the trial

[Install Okhema](../README.md#install) and run `okhema --version`. Use **0.5.0-alpha.8** or later for this trial. With alpha.7, [try the single-project handoff](#try-a-handoff).

Choose a local folder outside your projects and cloud sync. Use the same executable throughout. Let Okhema create `badge-demo` for you. The offline trial keeps the original `Handoffs/` paths, including on 1.0. Preview the trial first.

```sh
okhema trial memory badge-demo
```

To create that fictional workspace and run the checks, repeat with `--apply`.

```sh
okhema trial memory badge-demo --apply
```

Separate CLI processes save the first count, record a review note and verify that the old handoff is withheld. The writer corrects the handoff, checkpoints and stops. The trial transfers the job, checks that the former writer can no longer edit through the work protocol and verifies the new reader’s pickup. No AI account is involved.

Open the HTML file named in the output. Okhema 1.2.0 writes `badge-demo/Memory.html`. Earlier releases may use a different filename. To check the evidence from a new terminal, start in the same **parent** directory.

```sh
okhema -C badge-demo memory pickup Projects/studio --with Projects/materials
okhema -C badge-demo work show proof
```

Compare the answer with `Handoffs/proof.md`, `Handoffs/label.md` and the linked `Projects/studio/count.md` inside the example. The count sheet needs its own check. Memory fingerprints the selected handoffs. It cannot verify every file mentioned in them.

Before pausing either job, [ask about badge printing](#find-the-line-that-changed) on alpha.9 or later. With alpha.10 or later you can also [find the water test](#find-the-water-test) under different wording.

**Test a pause in this disposable example.** Run the two commands separately. The second one should fail with no handoff output.

```sh
okhema -C badge-demo memory off materials
okhema -C badge-demo memory pickup Projects/studio --with Projects/materials
```

Pausing stops future pickup for that selection. Already saved copies, the offline graph and the originals stay on disk. The example starts no service. When finished, you can discard the example folder. The trial refuses to reuse it.

## Try a handoff

[Install Okhema](../README.md#install) and check `okhema --version` in both terminals. Use 0.5.0-alpha.7 or later for pickup by scope. For the example, choose a new local workspace. This example uses fictional data and works offline without an AI account.

Start in a local directory where `Studio` does not yet exist. Let Okhema create it, then use `studio` as the selection name and `proof` as the job to follow. This gives you [layout 2](layout.md) on 1.0. Running `init .` in an existing directory keeps layout 1. In that case use `Handoffs/proof.md` and link to `../Projects/studio/count.md` instead.

```sh
okhema init Studio --apply
cd Studio
okhema work claim proof writer Projects/studio --brief "Check the badge proof"
okhema memory enable studio proof --limits "Draft only. Wait for signed proof before printing."
okhema work check proof writer Projects/studio
```

Confirm that the writer owns the scope. Create the folder `Projects/studio` and a fictional `count.md` inside it with the line **8 May · Eight confirmed, one waiting. Count approved. Print proof unsigned.** Replace the contents of `Memory/Handoffs/proof.md` with the writer's update.

```markdown
Studio badge order · 8 May · See [the count sheet](../../Projects/studio/count.md). Eight badges confirmed, one waiting. The earlier count of seven was wrong.

## Verification
The paper labels smeared. Wax pencil stayed legible after the water test.

## Next
Prepare the eighth badge. Hold printing until the proof is signed.
```

Save the file, checkpoint it and stop the writer.

```sh
okhema work checkpoint proof writer "Corrected the count and checked the label"
```

In a fresh terminal, return to the same workspace. Run **one** of these commands. For pickup by scope the reader needs only the claimed path.

```sh
okhema memory pickup Projects/studio
```

On alpha.6, or when the approved name is already known, use the named read.

```sh
okhema memory read studio
```

The JSON includes the full update, the note’s path (`Memory/Handoffs/proof.md` here), its SHA-256, the checkpoint time in UTC, limits, a receipt and `action_authorized: false`. The reader can report that badge eight needs wax pencil and printing stays on hold. The original writer still owns the job. Verify the transfer and check ownership before editing. Try editing the file without checkpointing. Read again and the stale answer disappears.

## Let your agent handle it

For a **named selection** in a private local Solo workspace, give a participating agent one request.

> Turn on Project Memory for this job. Keep my restrictions in force. Use the existing handoff, verify a fresh pickup and handle future checkpoints for me. Leave other projects and global settings alone.

### Once per selection

1. Confirm a private session and the approved workspace. Check `okhema --version`, `okhema work status` and `okhema work show JOB`. Identify the exact active reservation for this work. The owner does not need to supply an ID.
2. Review existing selections and limits with authorized local access. Use `okhema memory status NAME` to inspect a known selection. Respect a pause. Do not create another name to bypass a hold. If there is no selection and the owner approves, pick a short name and run `okhema memory enable NAME JOB --limits "…"` with the actual restrictions. If scope, permission or limits are unclear, keep the work on hold.
3. Verify the client follows the workspace instructions. Workspaces created with `setup` include these rules in [SOUL.md](../assets/soul.md). In an existing or attached workspace, [review the instructions](../UPDATE.md) and merge only approved changes. For alpha.6 use the named read in the project guide. A tool without CLI access needs another authorized route to the original.

### While working

Save a short update at the usual checkpoint. Merge duplicates and carry forward what is still in force. Record only material changes, including scope, date and the original source. Capture the owner's stated reason and exceptions when known. Name the decision a correction replaces. Leave a withdrawn reason withdrawn. Keep failed attempts, verified fixes, open work and holds where they affect the next step. Use links for details. Never infer permission from a preference.

Run `okhema work checkpoint JOB OWNER "short note"` and repeat the read. Check the job, new receipt, timestamp, original hash and limits. The agent owns that verification. There is no second file to maintain.

### When a different tool takes over

On a matching private continuation, a participating agent uses `okhema memory pickup Projects/studio`. Substitute the **exact active claim** from the work ledger. Case and direction of slashes are normalized. A parent, child or path included only through an alias cannot substitute for the original claim. Jobs can cover several paths. Check the whole job belongs in the current audience before reading it.

Pickup reads local reference metadata within this private workspace. Each requested scope needs exactly one active job and one matching reference. Two names for the job are ambiguous, even if one is paused. A malformed reference can also stop automatic lookup. Resolve ambiguity with the owner’s instructions and the relevant originals. A pause, uncertainty or missing evidence never clears a hold.

Check the complete original, newer decisions, current access and restrictions. A reader still needs a [verified transfer](walkthrough.md#switch-clients-mid-job) and a successful path check before editing. Follow links or search authorized originals when the handoff is insufficient. Job history records events and fingerprints. Preserve earlier wording in an authorized original or snapshot if it needs to remain readable.

This is automatic for tools that follow the instructions. Okhema cannot supervise unrelated apps, import past conversations or tell which project an ambiguous request meant.

### When another project has the answer

Since alpha.8, add `--with SCOPE` for each related job the owner has already approved for this audience. Include the main job and up to four different related jobs in the same private Solo workspace. For example, the studio needs the result of a label test from the materials job.

```sh
okhema memory pickup Projects/studio --with Projects/materials
```

The main result keeps its usual fields. Each item in `related` has its own source, timestamp, hash, limits and receipt. An exact copy points to the first source in `same_as` instead of repeating its text. Check the original and restrictions at **both** locations. Keep the receipts separate. The primary receipt covers only the main job.

Each original is checked at read time. The ledger serializes checkpoints, but someone can still edit a file. Recheck the originals and receipts before relying on them.

The command returns the requested set together or withholds it. A paused, ambiguous, stale or unconfirmed source stops the read. A long note can still require review of the original before continuing. A newer `work note` withholds a checkpoint even if the file is unchanged. Check `okhema work show JOB`. Have the owner review and reconcile the original before checkpointing again. Okhema checks the order of events. It cannot tell whether the writer interpreted the note correctly.

Use only paths approved for this task. A link in a handoff cannot grant access. If a source fails, keep the restrictions and resolve the issue before relying on the combined answer. The command does not discover or enroll other projects.

### Find the line that changed

**Since alpha.9.** Use the same executable throughout. Confirm that `okhema memory pickup --help` lists `--topic`. From the parent of the running [badge trial](#run-the-trial), before pausing either job, run

```sh
okhema -C badge-demo memory pickup Projects/studio --with Projects/materials --topic "badge printing"
```

Look at `check`. It points to **Handoffs/proof.md, line 7**. The count changed. Permission to print didn't. Open the sheet, read the whole handoff and verify that the proof is still unsigned.

Here's another example. Suppose two approved originals contain these lines.

> **Inspection** · `2026-06-06 Harbor mural frames held for inspection.`
>
> **Allocation** · `2026-06-09 Harbor mural frames assigned. Duplicate holds removed. Printing still on hold.`

With `--topic "Harbor mural frames"`, the reader gets the June 9 line and a `compare` pointer back to June 6. If the writer records a June 11 withdrawal above June 9 and checkpoints again, the pair moves to June 11 and June 9. It works from wording still present in the selected originals. Keep the earlier line or its original when the reason matters.

- New Solo guides tell participating agents to add the subject during ordinary pickup when supported. Keep the **same approved scopes**. Use a few non-sensitive words. Command history may retain arguments. Skip the hint for historical questions and use ordinary pickup with older builds.
- A hint adds at most one `check` with a path, original SHA-256, one-based line and reason. A comparison adds one earlier location. A timing hint looks for a line ending in `due YYYY-MM-DD` from today through 14 days ahead, in UTC. It runs during pickup. There is no reminder service.
- This is a small English word match. The first two distinct subject words need to appear on the same line. Comparisons use leading dates in `YYYY-MM-DD` form and matching subject words. It can miss paraphrases, mix similar subjects or return nothing. The agent still interprets the change, checks every restriction and follows authorized links. Neither a match nor silence grants permission. Omit `--topic` for ordinary pickup or [pause the selection](#change-or-pause-the-selection) to stop recall.

### Find the water test

**Since alpha.10.** On alpha.9, omit `--alternate`. Check that `okhema memory pickup --help` lists `--alternate`. Use that executable for a fresh [badge trial](#run-the-trial) and run this from the parent folder before pausing either job.

```sh
okhema -C badge-demo memory pickup Projects/studio --with Projects/materials --topic "waterproof labels" --alternate "paper labels"
```

Neither handoff says *waterproof labels*. Both say *paper labels*, so `search.state` is `review` and both entries in `search.leads` have `assisted: true`. Open the originals to see what the test actually established.

| Where to look | What to check |
| --- | --- |
| `Handoffs/proof.md:4` | The studio recorded that the paper labels smeared. Follow the water test link. |
| `Handoffs/label.md:3` | Wax pencil stayed legible after water exposure. The next step limits its use to the local proof. |
| `Handoffs/proof.md:7` | The studio lead’s separate `restriction` points here. Printing still requires a signed proof. |

**For agents.** When the task mentions the paper stock, include *paper labels* in the first pickup. Skip an alternate if you’re unsure. The phrases must share a subject word, here *labels*. Preserve names, numbers, units, negatives and conditions. Use only the exact approved scopes. Okhema matches words locally without a model. It never chooses projects for you.

`--alternate` requires `--topic`. Each phrase must be nonblank and at most 256 characters. Keep sensitive wording out of command history.

Only `--alternate` adds `search` to a successful pickup. It contains no handoff text. The usual pickup fields can still contain the originals.

- Direct matches (`assisted: false`) come first. You get up to three leads, at most one per distinct original. Each has `source`, `sha256`, a one-based `line`, `assisted` and `review_required: true`. A detected hold can add its own `restriction` with `source`, `sha256` and `line`.
- If nothing matches, `search.state` is `no_match` and `search.leads` is empty. A word match can miss a restriction. Check every original and its limits either way. All holds remain in force.

## Match a product name

**Since alpha.11.** A designer calls a project CopperLeaf. The workshop writes Copper Leaf. Put the joined name in the topic and include another subject word, such as `proof`. Okhema recognizes the full name in prose and in a lowercase filename. The two parts of the name count as one word.

For example, suppose the studio's current, checkpointed handoff has these two lines.

~~~text
Saved `copperleaf-proof.md`.
Copper Leaf printing is on hold.
~~~

From that workspace, use the exact approved project scope. This example uses `Projects/studio`.

~~~sh
okhema memory pickup Projects/studio --topic "CopperLeaf proof" --alternate "CopperLeaf draft"
~~~

The first lead points to line 1. Its separate `restriction` points to line 2. Read both before deciding what to do. The filename stays text. Pickup never opens it or extends the scope. The badge trial has its own data, so this example requires a separate handoff.

The spelling rule covers simple English names with internal capitals. A lone fragment like *leaf* cannot establish the name. Quoted wording still has to match literally in the search. Check the full original even when a lead is missing.

## Change or pause the selection

- `okhema memory status studio` shows the current receipt and restrictions without reading the note.
- To follow a different active job, check its scope and the current selection. Run `okhema memory select studio NEW_JOB --previous RECEIPT` with the receipt you reviewed. A later job event, change of selection or pause invalidates it. Reconcile before retrying.
- `okhema memory off studio` stops recall and keeps the reference. Both pickup and named recall stop. The original and history remain on disk. Continue to respect the pause and all holds.
- After reviewing access and holds, run `okhema memory resume studio --limits "Draft only. Wait for signed proof before printing."`. The limits must match exactly. Read again before continuing.

Each name has one private reference in `.okhema/memory/`. It stores the workspace ID, selection, restrictions, revision and enabled state. The existing ledger holds checkpoint hashes. Both the reference and output can be sensitive. Keep them local. Choose a simple lowercase name such as `studio` and leave secrets out of limits and commands.

Only active jobs with an explicit checkpoint can return evidence. A changed or missing original, a conflicting later fingerprint or a closed job stops recall. So does an unresolved command or a recorded one-time action that already completed the listed next step. Check `okhema work show proof` for history. A handoff over 1,800 UTF-16 units returns the source and hash for full review instead of an excerpt that could hide a restriction. Files over 128 KiB are refused. The check verifies file contents at read time. It cannot establish that every statement is true or that another process has stopped.

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Next · Bring your tools to the same project →](walkthrough.md)
