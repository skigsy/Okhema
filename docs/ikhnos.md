# Ikhnos

A handoff can tell you there should be eight badges. A total of eight can still hide a duplicate.

[Open the offline walkthrough](../examples/ikhnos.html) · [Existing Memory commands](memory.md) · [Review an update](../UPDATE.md)

**Source preview · 0.5.0-alpha.12.** The published alpha.11 installer supports Project Memory. For Ikhnos, build this checkout with `cargo build --locked` and use the resulting `target/debug/okhema` or `okhema.exe` by absolute path in the commands below. Check `okhema --version` first. No AI account or model is needed for the trial.

## The eighth badge

On GitHub, download the [HTML file](../examples/ikhnos.html) using **Download raw file** and open it locally. Choose **Check IDs**, then **Withdraw Noon**. The check loses its support. The print hold remains. The page replays four fictional handoffs without accessing your files.

To run the same case in separate processes, start in an empty local folder outside your projects. Preview first. Use a new folder name for every run.

```sh
okhema trial ikhnos badge-demo
okhema trial ikhnos badge-demo --apply
okhema -C badge-demo ikhnos pickup Projects/studio
okhema -C badge-demo ikhnos learning status Projects/studio
```

The writer corrects seven to eight. A water test rules out paper labels. Three earlier orders support checking every ID. A fresh reader finds two copies of 7 and no 8, even though the total is eight. Inspect `Handoffs/proof.md`, the three examples under `Handoffs/done/` and the separate limits in the output. The CLI leaves the mistake in the draft so you can reproduce it.

Remove just one example from the check in this disposable workspace.

```sh
okhema -C badge-demo ikhnos learning withdraw Projects/studio noon
okhema -C badge-demo ikhnos pickup Projects/studio
```

The `learning` check disappears. The same verified handoff and signature requirement remain. The original Noon file is intact. Only in the example, run `okhema -C badge-demo ikhnos learning observe Projects/studio noon` to admit that example again.

## Basic Memory

A participating agent keeps the ordinary Markdown handoff current. Ask it to set up [one approved Solo job](memory.md#let-your-agent-handle-it), record corrections and their reasons at normal checkpoints, and verify the next pickup. Existing selections work as they are. `ikhnos` and `memory` share the same `enable`, `status`, `select`, `off`, `resume` and `read` controls. Pausing a name through either command pauses both. Only the Ikhnos pickup can add learning or an Advanced lead.

```sh
okhema -C badge-demo ikhnos pickup Projects/studio --topic "waterproof labels" --alternate "paper labels"
```

Use the exact active claim. Supply `--with` only for additional approved selections for this audience. Check each original, its SHA-256, later notes, corrections and restrictions. A new job note, an ambiguous selection or a changed handoff can block pickup. Resolve the issue with the job owner. Never drop a failed source to get an answer.

## Advanced Memory

Use this option only in an approved private session when wording differs enough to defeat text lookup. It sends the topic and eligible lines from one verified handoff to the configured local process. It never needs another project. Omit `--advanced` to skip the encoder, including when learning is on.

```sh
okhema -C badge-demo ikhnos pickup Projects/studio --topic "Which marker lasted through a soaking?" --advanced
```

A candidate points to the water test by source, hash and line. A similarity score measures closeness, not factual confidence. The reader withholds weak and closely tied leads. Review independent restrictions separately. A weak match can still be wrong.

| Field | Interpretation |
| --- | --- |
| `advanced.state = candidate` | Check `advanced.lead.line` in the verified handoff. |
| `no_match` | No decisive suggestion. Keep the Basic result. |
| `unavailable` | The runtime, files, time or input budget did not pass. Basic still works with valid evidence. |
| `review_required` | The full handoff exceeds the inline limit. Read the original. No passage was encoded. |

The optional worker runs for one request. No download, persistent vector cache or background service. It has a 12-second process deadline. It accepts up to 64 nonempty, nonheading lines, each at most 2,048 bytes, with a 512-token limit per input. Use a topic on a single selection. A changed source, changed receipt or pause during inference stops the whole pickup.

### Configure an offline runtime

Use only trusted, separately provisioned files on a local disk. Set these environment variables in the calling process to absolute paths outside the workspace without links. The workspace cannot choose the runtime. Clear the variables to disconnect it.

| Variable | Required contents |
| --- | --- |
| `OKHEMA_IKHNOS_PYTHON` | Python 3.12 executable |
| `OKHEMA_IKHNOS_PACKAGES` | Import directory for NumPy 2.5.5, ONNX Runtime 1.32.0 and tokenizers 0.21.4 |
| `OKHEMA_IKHNOS_MODEL` | Directory containing the two pinned BGE files below |

The preview uses `BAAI/bge-small-en-v1.5` revision `aa8f8b060edb00e03bfdd08813a2949946c8ba55`. It verifies both files before inference. No model or Python package ships with the executable. See the [embedded offline worker](../src/memory/ikhnos/advanced/encoder.py).

- `model_optimized.onnx` · SHA-256 `51f1bd0addd6e859e42c2c8021a5e5461385bb676a649f4b269aa445449f2431`
- `tokenizer.json` · SHA-256 `d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66`

## Self-Improvement

The first portable check asks whether each expected ID occurs exactly once. It works for numbered badges, named files or other batches with explicit identifiers. It compares the recorded lists. A person or agent must still check that those lists describe the actual work.

Enable learning separately for an approved exact scope. Use `ikhnos learning observe SCOPE JOB` only for an independently authorized completed example. The agent can do this after verification. It must never scan history for examples or remove a Memory selection to qualify a job. Normal job completion has no dependency on learning.

The verified example ends with a plain Markdown section like this one.

```markdown
## Verification
Batch: morning
Expected IDs: red blue green
Observed IDs: green red blue
Result: verified
```

For a current draft, use a fresh batch name and `Result: draft`. Keep any next steps or restrictions under `## Next`. Use one plain field per line. Each batch name and ID is 1–128 ASCII letters, digits, underscores, periods or hyphens. Batch names ignore case. IDs are case-sensitive, separated by spaces, with up to 128 entries per list. Repeating an expected ID makes the example ambiguous. The whole draft must fit the inline limit of 1,800 UTF-16 code units.

Use only one unaliased scope per job. A queued job qualifies once its original owner starts it. Before admitting an archive, review the original, checkpoint and completion for restrictions. The reader withholds common warnings and instructions against reuse. It cannot interpret every wording. Use `off`, `withdraw` or `regress` to enforce a decision. A separate hold on printing stays in effect whether or not a check appears.

- Require three distinct batches with different expected sets from the same exact scope. Each must have a native claim, a checkpoint immediately before completion and an unchanged archive with the same fingerprint. Imports, transfers, aliases, jobs with notes and jobs bound to a separate Memory selection are ineligible. Leave their original restrictions in place.
- Check the method against valid lists and deliberately substituted duplicates in both orders. Require improvement over checking totals with no lost controls. A tie leaves guidance withheld. The comparison counts are test results. They do not measure mistakes prevented in ordinary work.
- On pickup, recheck support before comparing a matching draft. `learning.sources` identifies the supporting jobs and hashes. A missing check says nothing about the draft. Verify the original even on a match.

| Command under `okhema ikhnos learning` | Effect |
| --- | --- |
| `status SCOPE` | Inspect eligibility, evidence and comparison results. |
| `enable SCOPE` | Start or resume local checks for this scope. |
| `observe SCOPE JOB` | Admit one reviewed job. Never run text from the handoff. |
| `withdraw SCOPE JOB` | Remove one supporting reference without deleting its original. |
| `off SCOPE` | Pause collection and advice. Basic Memory keeps working. |
| `regress SCOPE` | Retire a harmful method for that scope. Ordinary enable cannot reverse retirement. |

Keep private state in `.okhema/`. Existing selections remain in `memory/` beneath it. Learning stores scope, workspace identity, control state and references under `ikhnos/`. The `recovery capture` command omits both directories. Back them up separately with the matching ledger and original handoffs. Before restoring enabled policies, reconcile later withdrawals, pauses and retirements against the current owner record. A restored policy can become active as soon as its sources verify. See [the update guide](../UPDATE.md). A result always leaves `action_authorized` false. Access, ownership and approval stay with the original work.
