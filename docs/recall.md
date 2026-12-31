<a href="../README.md"><img src="media/guide-memory.svg" width="100%" alt="Okhema · Memory"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Memory](memory.md)

# Memory

Trace a decision back to its source, find related wording and learn from verified work. These offline exercises let you inspect the evidence behind each suggestion.

[Map your own notes](reader.md#memory-map) · [Try the badge example](#the-eighth-badge) · [Existing Memory commands](memory.md) · [Review an update](../UPDATE.md)

[Install Okhema](../README.md#install). Automatic pickup and the cross-project map require version 1.2.0 or later. Check with `okhema --version`. The trial runs locally without a model or AI account. To build from source, use `cargo build --locked` and run `target/debug/okhema` or `okhema.exe` by absolute path.

## Start a private session

With [automatic pickup](memory.md#automatic-pickup) enabled, a participating agent can resume one project without a named selection. Confirm private owner access to the project and app first. Skip this step in shared, delegated, restricted or uncertain sessions.

```sh
okhema recall start SCOPE --app APP
```

Use the exact workspace-relative path under the configured projects folder and the current app’s lowercase identifier. Add `--topic` for a subject or include `--alternate` with it for a second wording of the same subject. Leave sensitive text out of arguments.

In 1.5, `matched_topics` highlights confirmed preferences related to your topic. Look up each name in `preferences` and check its exception. The full list still contains all applicable preferences for the exact project, app and activity. Matching uses topic words and a small English vocabulary. It cannot decide which rule takes precedence.

Under each project guide, `direction.matching_lines` points to up to four current lines related to the topic. Check those lines in the original revision, along with any corrections and cautions. An empty list means no match. The alternate wording searches the handoff only.

Add `--skip-preferences` to leave out current profile advice and observed patterns. This is useful when reading earlier work. It does not reconstruct a past profile or change the date of the project guides.

With 1.3 or later, ask about a decision with `--topic`. If you have permission to read the project's decision journal, include `--journal DECISIONS.md` or `--journal docs/DECISIONS.md`. These flags add [decision trails](reader.md#decision-trails) to the same local read.

- `observed_patterns` points to [recurring choices](reader.md#recurring-choices) in the current project. Each remains unconfirmed.
- `project_guides` lists [original files](reader.md#project-guides) to open and check.
- `evidence` contains an active checkpoint or a verified completed handoff. Memory looks first for the active job on this exact scope, then for the most recent job outside the waiting queue. Only jobs created after activation with a single original scope and no releases or aliases qualify.
- `preferences` contains confirmed values and exceptions for this project and app unless the [profile](profile.md) is paused. An app label cannot authenticate the caller.

If the active job has no checkpoint, expect `awaiting_checkpoint`. If the latest job was cancelled or began before activation, `evidence` is empty. A paused or ambiguous selection, a changed handoff or a later job note can block the read. Never fall back to older instructions or bypass a refusal. Verify the source, restrictions, current ownership and holds before acting. When you own the active job, update the original handoff, checkpoint it and repeat the read.

### One item to review

At most one entry in `project_guides` includes an `attention` pointer. Check its source and SHA-256 before reading the line. Conflicts and uncertain dates come first, followed by deadlines, due reviews, open planning windows, a correction matching your topic, upcoming windows and older open items. Ordinary pickup can stay quiet. A pointer carries no passage text, schedules nothing and grants no authority. See [review dates and the offline Overview](reader.md#overview).

## Follow an idea across projects

With Okhema 1.2.0 or later, use the [memory map](reader.md#memory-map) to compare notes you select from several projects. For an agent, `okhema reader view SCOPE --notes-only --note STATUS.md --map --json` returns connections and the sources behind them. Add `--also OTHER_SCOPE` to include the same note from another project. A preference in a note stays separate from the [confirmed profile](profile.md).

## The eighth badge

On GitHub, download the [Memory graph](../examples/recall.html) using **Download raw file** and open it offline. Select **ID check** to see the two sevens and the missing eight. Choose **Withdraw Noon** to remove one of the three earlier orders. The learned check disappears and the print hold remains. **Reset** restores the original graph.

Select a node to read beside the graph, or choose **Notes** to find a note by name. On a phone in portrait the note opens below the graph. Use the arrows in the pane to revisit notes. **Expand note** fills the window. Escape restores the split view, then closes the pane. The × button closes it directly.

Hover over a note to highlight its links. Drag to move a note or pan the canvas. Zoom with the mouse wheel, a pinch or the + and − keys. Choose **Local graph** under **Linked notes** or right-click a node to explore its neighborhood. The gear opens search, groups, display and layout settings. Press Escape to go back or 0 to fit the graph.

The graph breathes gently when idle. Pulses show which notes are linked. Open a note or focus a node with the keyboard to pause them. For a still graph, enable reduced motion on your device.

The download uses four fictional records and never reads your files. The bundled HTML in older releases can look different.

To run the same case in separate processes, start in an empty local folder outside your projects. Preview first. Use a new folder name for every run.

```sh
okhema trial badges badge-demo
okhema trial badges badge-demo --apply
okhema -C badge-demo recall pickup Projects/studio
okhema -C badge-demo recall learning status Projects/studio
```

The writer corrects seven to eight. A water test rules out paper labels. Three earlier orders support checking every ID. A fresh reader finds two copies of 7 and no 8, even though the total is eight. Inspect `Handoffs/proof.md`, the three examples under `Handoffs/done/` and the separate limits in the output. The CLI leaves the mistake in the draft so you can reproduce it.

Remove just one example from the check in this disposable workspace.

```sh
okhema -C badge-demo recall learning withdraw Projects/studio noon
okhema -C badge-demo recall pickup Projects/studio
```

The `learning` check disappears. The same verified handoff and signature requirement remain. The original Noon file is intact. Only in the example, run `okhema -C badge-demo recall learning observe Projects/studio noon` to admit that example again.

## Basic Memory

A participating agent keeps the ordinary Markdown handoff current. Ask it to set up [one approved Solo job](memory.md#let-your-agent-handle-it), record corrections and their reasons at normal checkpoints, and verify the next pickup. Existing selections work as they are. `recall` and `memory` share the same `enable`, `status`, `select`, `off`, `resume` and `read` controls. Pausing a name through either command pauses both. An eligible active job can include a separately enabled learned check on `recall start` or `recall pickup`. Use `okhema recall pickup SCOPE --basic` on a named selection to skip learning and semantic search for one read.

```sh
okhema -C badge-demo recall pickup Projects/studio --topic "waterproof labels" --alternate "paper labels"
```

Use the exact active claim. Supply `--with` only for additional approved selections for this audience. Check each original, its SHA-256, later notes, corrections and restrictions. A new job note, an ambiguous selection or a changed handoff can block pickup. Resolve the issue with the job owner. Never drop a failed source to get an answer.

## Advanced Memory

Only a named `recall pickup` with `--advanced` can call the optional offline encoder. Use this option only in an approved private session when wording differs enough to defeat text lookup. It sends the topic and eligible lines from one verified handoff to the configured local process. Check that subject to the saved restrictions before requesting inference. Omit any secrets. Never send this material to a remote service. It never needs another project. Omit `--advanced` to skip the encoder, including when learning is on.

```sh
okhema -C badge-demo recall pickup Projects/studio --topic "Which marker lasted through a soaking?" --advanced
```

A candidate points to the water test by source, hash and line. A similarity score measures closeness, not factual confidence. The reader withholds weak and closely tied leads. Review independent restrictions separately. A weak match can still be wrong.

| Field | Interpretation |
| --- | --- |
| `advanced.state = candidate` | Check `advanced.lead.line` in the verified handoff. |
| `no_match` | No decisive suggestion. Keep the Basic result. |
| `unavailable` | The runtime, files, time or input budget did not pass. Basic still works with valid evidence. |
| `review_required` | The full handoff exceeds the inline limit. Read the original. No passage was encoded. |
| `withheld` | The selection restricts inference. Keep the Basic result and review the limits with the owner. |

First check the exact subject, numeric identifiers, quoted phrases and conditions. The encoder cannot override these checks. Archived headings, examples, quotations, fenced code, future entries, detected restrictions, lines containing URLs or inline code and handoffs with hidden HTML comments are excluded from ranking. The full authorized pickup retains the original evidence. Explicit restrictions such as “Basic only” or “No embeddings” prevent encoding. Always check the original limits yourself.

Use at least two meaningful topic words. The `advanced` object reports `eligible_lines`, the number of inference batches in `model_calls` and elapsed milliseconds when ranking is attempted. A null count means the worker failed or timed out and its progress is unknown. One batch fits eight inputs including the topic. A missing suggestion can mean the reader was unable to establish a match.

The optional worker runs for one request. No download, persistent vector cache or background service. It has a 12-second process deadline. It accepts up to 64 nonempty, nonheading lines, each at most 2,048 bytes, with a 512-token limit per input. Use a topic on a single selection. A changed source, changed receipt or pause during inference stops the whole pickup.

### Configure an offline runtime

Use only trusted, separately provisioned files on a local disk. Set these environment variables in the calling process to absolute paths outside the workspace without links. The workspace cannot choose the runtime. Clear the variables to disconnect it.

| Variable | Required contents |
| --- | --- |
| `OKHEMA_MEMORY_PYTHON` | Python 3.12 executable |
| `OKHEMA_MEMORY_PACKAGES` | Import directory for NumPy 2.5.5, ONNX Runtime (see below) and tokenizers 0.21.4 |
| `OKHEMA_MEMORY_MODEL` | Directory containing the two pinned BGE files below |

Use ONNX Runtime **1.32.0** on Windows x64, Linux x64 or ARM64, and Apple silicon with native Python. On **Intel Macs**, use **1.23.2** with the [source build](../INSTALL.md#build-from-source). The 1.7.0 download expects 1.32.0, which has no [Intel Mac wheel](https://pypi.org/project/onnxruntime/1.32.0/#files). Basic Memory and the offline graph work without these packages.

Use the [optimized ONNX files](https://huggingface.co/Qdrant/bge-small-en-v1.5-onnx-Q/tree/aa8f8b060edb00e03bfdd08813a2949946c8ba55) for `BAAI/bge-small-en-v1.5` at revision `aa8f8b060edb00e03bfdd08813a2949946c8ba55`. The worker verifies both files before inference. No model or Python package ships with the executable. See the [embedded offline worker](../src/memory/assisted/advanced/encoder.py).

- `model_optimized.onnx` · SHA-256 `51f1bd0addd6e859e42c2c8021a5e5461385bb676a649f4b269aa445449f2431`
- `tokenizer.json` · SHA-256 `d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66`

## Self-Improvement

Two checks are available. [Ordered procedures](#learn-the-next-step-in-a-procedure) use the steps of independently verified jobs. The ID check asks whether each expected ID occurs exactly once. It works for numbered badges, named files or other batches with explicit identifiers. It compares the recorded lists. A person or agent must still check that those lists describe the actual work.

Enable learning separately for an approved exact scope. Use `recall learning observe SCOPE JOB` only for an independently authorized completed example. The agent can do this after verification. It must never scan history for examples or remove a Memory selection to qualify a job. Normal job completion has no dependency on learning.

Include the verified outcome above the final Markdown section. For example, record “Compared the morning order against the signed count sheet.” Then finish the handoff with these fields.

```markdown
## Verification
Batch: morning
Expected IDs: red blue green
Observed IDs: green red blue
Result: verified
```

For a current draft, use a fresh batch name and `Result: draft`. Keep any next steps or restrictions under `## Next`. Use one plain field per line. Each batch name and ID is 1–128 ASCII letters, digits, underscores, periods or hyphens. Batch names ignore case. IDs are case-sensitive, separated by spaces, with up to 128 entries per list. Repeating an expected ID makes the example ambiguous. The whole draft must fit the inline limit of 1,800 UTF-16 code units.

Use only one unaliased scope per job. A queued job qualifies once its original owner starts it. Before admitting an archive, review the original, checkpoint and completion for restrictions. The reader withholds examples with common warnings and instructions against reuse. It cannot interpret every wording. Use `off`, `withdraw` or `regress` to enforce a decision. A separate hold on printing stays in effect whether or not a check appears.

- Require three distinct batches with different expected sets from the same exact scope. Each must have a native claim, a checkpoint immediately before completion and an unchanged archive with the same fingerprint. Imports, transfers, aliases, jobs with notes and jobs bound to a separate Memory selection are ineligible. Leave their original restrictions in place.
- Check the method against valid lists and deliberately substituted duplicates in both orders. Require improvement over checking totals with no lost controls. A tie leaves guidance withheld. The comparison counts are test results. They do not measure mistakes prevented in ordinary work.
- On pickup, recheck support before comparing a matching draft. `learning.sources` identifies the supporting jobs and hashes. A missing check says nothing about the draft. Verify the original even on a match.

| Command under `okhema recall learning` | Effect |
| --- | --- |
| `status SCOPE` | Inspect eligibility, evidence and comparison results. |
| `enable SCOPE` | Start or resume local checks for this scope. |
| `observe SCOPE JOB` | Admit one reviewed job. Never run text from the handoff. |
| `withdraw SCOPE JOB` | Remove one supporting reference without deleting its original. |
| `off SCOPE` | Pause collection and advice. Basic Memory keeps working. |
| `regress SCOPE` | Retire a harmful method for that scope. Ordinary enable cannot reverse retirement. |

Keep private state in `.okhema/`. Existing selections remain in `memory/` beneath it. The `recall/` directory holds the automatic pickup setting and any learning state. The `recovery capture` command omits both directories. Back them up separately with the matching ledger and original handoffs. Before restoring enabled policies, reconcile later withdrawals, pauses and retirements against the current owner record. A restored policy can become active as soon as its sources verify. See [the update guide](../UPDATE.md). A result always leaves `action_authorized` false. Access, ownership and approval stay with the original work.

## Learn the next step in a procedure

Suppose three print jobs passed independent review. Each went through inspection, proofing and sign-off, in that order. With only an inspection recorded on a new job, Memory can point to proofing. If someone skips inspection, the reader stays silent. A suggested step never authorizes signing, printing or sending.

Enable the scope and the specific procedure separately. You can use this feature without first training the ID check.

```sh
okhema recall learning enable Projects/shop
okhema recall learning enable Projects/shop --procedure press-proof
```

Use the established job workflow. Check the files and record what actually happened in the handoff. An eligible completed example looks like this.

```markdown
Compared the spring proof against the signed sample.

## Verification
Procedure: press-proof
Case: spring
Inputs: spring.pdf stock-a
Completed: inspect proof sign
Result: verified
```

After the owner of each job verifies and checkpoints the final handoff, completes the work and checks the archive, admit only approved examples. In these commands, `spring`, `summer` and `winter` stand for three existing job IDs.

```sh
okhema recall learning observe Projects/shop spring --procedure press-proof
okhema recall learning observe Projects/shop summer --procedure press-proof
okhema recall learning observe Projects/shop winter --procedure press-proof
okhema recall learning status Projects/shop --procedure press-proof
```

Two agreeing examples propose the sequence. A third independent example tests it. The reader compares checking the set of steps with checking their order, using the verified sequence and swaps of neighboring steps. A contradiction in any admitted case withholds advice. Up to 12 cases can support a named procedure. Rewording the same case or reordering its input list cannot add support. Only admit genuinely separate work. Labels alone cannot prove independence.

Use a new case and input set on the next selected job. Record only completed steps.

```markdown
Checked the source file. The owner still needs to review the proof.

## Verification
Procedure: press-proof
Case: autumn
Inputs: autumn.pdf stock-b
Completed: inspect
Result: draft

## Next
Hold dispatch until the owner signs.
```

After checkpointing, `okhema recall pickup Projects/shop` can return `learning.next` as `proof`, with `inspect` under `learning.prerequisites` and the original jobs and hashes under `learning.sources`. Only a nonempty, unfinished sequence that matches the beginning of the learned order can receive advice. Repeated, skipped, reordered or finished steps receive none.

Use 2–32 unique step labels in a completed example. Procedure and step labels follow Memory naming rules. Start with a lowercase ASCII letter or digit, use up to 64 lowercase letters, digits, hyphens or underscores and avoid reserved device names. Case and input labels follow the batch ID grammar above and ignore case. Use a single verification block in each handoff.

To stop a specific check, use `off` with its name. To remove one example, use `withdraw` with its original job ID. To retire a procedure after a regression, use `regress` with its name. Scope-wide pause and retirement take precedence over every procedure. Enabling the scope again cannot clear a named pause or retirement.

```sh
okhema recall learning off Projects/shop --procedure press-proof
okhema recall learning withdraw Projects/shop spring --procedure press-proof
```

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [← Back to Memory you can read and correct](memory.md)
