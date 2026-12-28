<a href="../README.md"><img src="media/guide-reliability.svg" width="100%" alt="Okhema · Reliability"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)

<a id="operations-in-a-local-workspace"></a>
# Know what a change will affect

**See how far a change reaches before you make it.** Follow connections between projects, test the result where it matters and keep a way back.

![Know what a change will affect](media/dependencies.svg)

## See what depends on what

Start with one component and [trace the projects, services and apps](../HORIZON.md#see-what-connects-to-one-project) that rely on it, directly or through other systems. Okhema can [discover project links](../HORIZON.md#connect-real-projects-in-place) from supported npm and TypeScript files. Add the connections only you know about to complete the picture.

## Test across projects

Let the project that uses an output decide whether it works. You can [require a passing check](#require-a-downstream-check) on the exact version before a job closes. If the output, the receiving code or a declared input changes, Okhema requires a fresh result.

## Avoid duplicate actions

A lost reply can leave you wondering whether an action went through. For [actions with a confirmation key](walkthrough.md#destination-adapter-contract), Okhema records the request first and pauses the job if the reply goes missing. Even after a [change of owner](walkthrough.md#switch-clients-mid-job), the next agent can check the destination and reuse the original confirmation.

## Recover earlier versions

Save a [revision of a job](walkthrough.md#save-and-recover-job-evidence) with its handoff and the files that mattered at that point. You can recover it even after the job closes or the originals disappear. Okhema verifies each file and restores everything into a new folder for comparison with current work.

## Find recovery gaps

Tell Okhema which files you expect to get back. A [coverage report](#see-exactly-what-a-restore-covers) shows which files survived a test restore. It lists missing files, counts saved skills and handoffs, and identifies what needs separate protection, including external projects, private profiles and learned procedures.

## Rehearse upgrades

[Preview an update](../UPDATE.md#2-compare-without-writing) down to the files it would change. Keep your instructions or review suggested updates separately. Once you approve a plan, Okhema saves the originals and [tests the database upgrade](../UPDATE.md#4-apply-only-the-approved-selection) on a restored copy before applying it to your workspace.

---

## Set up verification

[Check connected projects](../HORIZON.md#repeat-an-approved-set-of-checks) · [Manage automation](automation.md) · [Restore a workspace](../HORIZON.md#recover-a-stopped-workspace)

These controls are optional. The local workspace host owns the job ledger. Run the same current Okhema release on every path that can close work. An older executable does not understand the new gate.

## Receive one ready signal

Run `okhema automation ready OWNER` to collect newly unblocked jobs for one local owner. Add `--wait 60` to wait up to a minute. The maximum is one hour. A timer can also collect the JSON array. No scheduler, external hook or login is required.

The command checks for live blockers and records delivery together. Two listeners cannot consume the same job twice. A writer with an expired hold still blocks delivery. If a signal is lost, `okhema work inbox OWNER` still shows the current state and unread notes.

A signal grants no access. New work may have arrived. Run `okhema work start JOB OWNER`, check each target with `okhema work check JOB OWNER PATH` and reread the files. If blocked again, consult the inbox. The signal is sent once per job.

## Require a downstream check

Use a trusted [version 1 suite](../HORIZON.md#repeat-an-approved-set-of-checks). Each candidate must be under the active job’s reservations. Claim the adopted provider ID or a path below it. A provider ID that collides with a workspace folder is ambiguous. Keep manifests and receipts in non-hidden locations under the workspace using relative paths and forward slashes.

```sh
okhema contract gate JOB OWNER suite.json
okhema contract gate JOB OWNER suite.json --arm GATE_SHA256
okhema contract gate JOB OWNER suite.json --apply GATE_SHA256 --receipt run.json
```

1. Review the exact plan, the job, the owner and the required scopes. Use its `gate_sha256`. Include every relevant input in the suite. **Readers run with your operating system permissions.** Only use trusted, offline checks.
2. Arm the gate to require proof before closing. This step runs no reader. Applying a plan directly also arms the gate before launching the first check. A preview alone changes nothing.
3. Use a new receipt on every attempt. A rejected candidate or interrupted check leaves the job open. Correct the inputs, preview the same suite again and approve the new digest. Keep the receipt with the job. Never replace the required manifest with a different suite.
4. Finish the handoff and use `work done` as usual. Okhema rechecks the receipt and current candidate, reader, executable, graph links and declared inputs. A transfer or 30 minutes invalidates the result. Rerun under the current owner. Any required system checks still apply.

One suite can cover up to 16 checks. You can release unrelated paths while keeping all required files reserved. If the original signed-off scope has changed, cancel the stopped job and start a new one with the revised scope. Ordinary suite receipts and unrelated passing jobs cannot fulfill this obligation. A gate enforces completion in the local ledger. It does not deploy a release or verify undeclared dependencies.

## See exactly what a restore covers

Keep the [Solo recovery set](../HORIZON.md#recover-a-stopped-workspace) private and its manifest digest separate. The set includes indexed text and history. The report may identify private paths.

```sh
okhema recovery coverage SET --sha256 MANIFEST_SHA256
okhema recovery coverage SET --sha256 MANIFEST_SHA256 --restored READBACK --expect AGENTS.md
```

The first command verifies membership, file digests, database integrity and workspace identity. It reports UTC verification time, captured files, handoff and skill counts, configured source directories and categories requiring independent protection. It never follows source paths from the captured settings.

The second also checks every restored member against the same pinned set in a separate, inactive folder produced by `recovery restore`. The restore verification time is the current readback time. It stays empty until a readback is supplied and passes. Keep the JSON report for your records. Repeat `--expect` for required workspace files. If one is missing, the report lists the gap and the command exits unsuccessfully.

A project card or search result does not contain the original project. Protect external sources, unselected skills, private profiles, memory selections, learned procedures, current permissions and withdrawals separately. Reconcile the latest permissions and withdrawals before enabling personal recall after recovery. This report never activates a workspace or grants access.

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Next · A small core you control →](architecture.md)
