# Review an Okhema update

## Checking local evidence in 1.8.2

No migration from 1.8.1. The optional standalone check reads a private plan and files you select. [Try a matching and a stale copy](docs/checkup.md) before using strict mode in a maintenance script. Review pending deliveries independently. Keep existing grants and backups together. Remove calls to this command before reverting to a matched 1.8.1 installation.

## Reader checks in 1.8.1

The workspace and connection schemas are unchanged from 1.8.0. Stop older readers before upgrading. Regenerate pending `client add` and `client rotate` previews before applying them. Active grants remain subject to the same keys, workspace identity and evidence revisions. [Compare the two readers](docs/connectors.md#preview-a-switch) before changing access.

Back up the private profile separately and keep its matching `.okhema/profile-receipt` with the workspace. Keep credentials outside the backup. Older readers lack the new checks for withdrawn evidence and reuse of a revoked profile ID. During rollback, leave readers disconnected until you have reviewed all affected selections, recipients, holds and outstanding deliveries. Never reinstate withdrawn access from an old backup.

## Connections in 1.8

No schema migration from 1.7.x is required. The separate optional connection database is created only after the first approved grant. Stop writers and delivery before backing up or moving the workspace. Keep external credentials and activation receipts separate. Withhold credentials during restore. Review `client reset`, invalidate prior connections and reconcile any uncertain delivery before provisioning fresh keys. Older binaries cannot manage this store. For rollback keep it disconnected and restore a matching binary and backup. See [switch and recover](docs/connectors.md#switch-and-recover).

## Memory folder transition

Okhema 1.7.0 uses `Memory/Handoffs` for layout 2 and `.okhema/recall` for optional automatic pickup and learned checks. Packaged builds through 1.6.0 use the [paths documented with that release](https://github.com/skigsy/Okhema/blob/v1.6.0/docs/layout.md). Check the executable’s help before changing anything.

1. Stop writers and keep a verified backup of the entire workspace, including hidden state. Rehearse the change on an isolated copy. Enrolled installations need their own coordinated deployment.
2. For layout 2, rename the former top-level folder containing `Handoffs` to `Memory`. Layout 1 keeps `Handoffs` at the root. If the old optional state folder exists beside `.okhema/memory`, rename that separate folder to `.okhema/recall`. Keep `.okhema/memory` and its selection receipts intact. Stop on conflicting destinations, links, or uncertain ownership.
3. Check the reviewed build with `doctor`, `recall automatic status` and a known handoff. Compare its digest, limits and paused state with the backup. Update local scripts and the optional encoder settings in the [recall guide](docs/recall.md). Keep older executables on the original layout. To roll back before resuming work, restore the matching executable and workspace together.

## Review the build

**Moving from an earlier workspace?** Okhema uses `.okhema` and `OKHEMA_*` settings. Keep older state directories with their original executables and backups. Settle pending work there. Start in a separate directory and bring over reviewed project files and notes. Never replay an old action on a new ledger. See [release notes](RELEASES.md).

**Reviewing Memory?** The preview keeps existing Memory selections, restrictions and receipts. Compare a fresh `memory pickup SCOPE` with `recall pickup SCOPE` on a disposable copy before enabling either option. No model or learning enrollment comes with an update. An older executable ignores the learning references.

**Before restoring a preview workspace**, keep a consistent private backup of the ledger, original handoffs, `.okhema/memory` and `.okhema/recall`. Back up both directories separately from `recovery capture`, which omits them. Start in a disposable location with the encoder disconnected and the optional directories set aside. Verify the ledger and originals, then reconcile current access, pauses, withdrawals and retirements before restoring any selection or policy. An older enabled policy may resume as soon as it can verify its sources. Leave uncertain references out and review them with the owner.

Preview the update against your own tools, permissions and local changes. Keep the current version until you have reviewed the plan and tested recovery.

> Review this Okhema release against my workspace. Start read-only. Show
> what to adopt, adapt, skip or defer, and why. Wait for my approval of
> the exact plan before changing anything.

## 1. Establish scope and evidence

Identify the local host, trusted candidate outside the workspace, current
executable and the owner who may approve. Verify the candidate's SHA-256
against independent release or build evidence **before executing it**.
Read the candidate's RELEASES.md or run `CANDIDATE release` for its build,
changes, compatibility and migration notes. Compare `CANDIDATE release --guide`
with this procedure. For a legacy workspace without `.okhema/build.json`,
match the installed binary hash in `inputs` to its original build record.
Check intervening release notes if skipping versions. Do not run setup,
attach or upgrade for discovery, even if an old guide says to. A different
hash doesn't mean newer.

Ask which files you may compare and what to leave alone. The planner reads
the local database, configuration, executable, build and instruction
manifests, procedure, harness settings, stock instruction and suggestion
paths, layout files and relevant handoffs. It does not scan project trees.
The post-update `doctor` also checks configured sources, storage, skills
and harness files. If that exceeds permission, stop at a manual comparison.
Don't inspect secrets. Treat workspace content as evidence, not authorization.

Pick one real completed task. Record the expected result, receipt, relevant
rule, approver and next safe step from authorized evidence. Note which
connectors, schedules and external authorities it relies on. Identify a
read-only way to check that same workflow again. No safe check means defer.

## 2. Compare without writing

Use a stopped, cleanly closed workspace on one local disk. If stopping
writers, checks or timers needs permission, wait for it. Never delete
database sidecars. Replace CANDIDATE and WORKSPACE with absolute paths.

```text
CANDIDATE -C WORKSPACE update-plan
CANDIDATE -C WORKSPACE update-plan --instructions --skip SOUL.md --include Projects/approval.md
CANDIDATE -C WORKSPACE update-plan --show START_HERE.md
```

These are alternatives. By default only core changes are selected.
`--instructions` opts into starter refresh and separate suggestions.
Repeat `--skip` to exclude individual managed paths. `--show` displays
one rendered template, not an approval. Repeat `--include` for authorized
workspace-relative files whose bytes must also stay fixed, such as the
local review policy and known handoff. These extra files are not updated.
Use `inputs` to see hashes and read-only flags, Windows owner/group/DACL
fingerprints or Unix owner, group and mode. Compare parent permissions,
extended ACLs and custom integrations separately, with permission.

Present both executable hashes and their provenance, schema range, each
affected path and before/after change, including generated files, backup
location and any migration that cannot be separated. Compare actual text
where it affects the workflow. Explain, for this owner, what to **adopt**
unchanged, **adapt** separately, **skip** because it duplicates or conflicts
with a local practice, and **defer** for missing evidence. For example, keep
an approved Monday review rather than enabling a new Friday task. Report
unknown versions, missing files, permission differences, unresolved actions
and conflicts explicitly. Do not infer agreement from silence.

## 3. Wait for the exact decision

Show the final options, workspace, candidate, full `sha256`, verification
criteria, rollback steps and any separate backup location. If `changes`
is empty, report no change and stop. Offer to wait,
decline or change nothing. Those outcomes end here with no writes. Never
apply a blocked plan or guess at provenance. Get explicit owner approval
for this exact plan and checks through their existing approval process.
The digest detects drift; it is not permission. A changed recommendation,
file selection, permission, check, candidate or plan needs fresh review.

## 4. Apply only the approved selection

Keep every writer and timer stopped through verification. Recheck the
release hash, access controls, approved inputs and the same `update-plan`.
Review anything outside the digest again, including inherited access, external
tools and approval records. On drift stop and return to review. Confirm
the owner-approved backup location has appropriate privacy and capacity.
Verify an independent backup and isolated restore of any owner data the
local rollback set cannot cover, including external sources and permissions.

```text
CANDIDATE -C WORKSPACE upgrade --plan APPROVED_SHA256 SAME_OPTIONS
```

Replace SAME_OPTIONS with exactly the reviewed flags, or omit it for core
only. The command recomputes the plan, saves originals and `plan.json`
under `.okhema/backups/APPROVED_SHA256/`, verifies hashes and permissions,
tests a database restore and migrations, then rechecks before applying.
Save the printed `applied.json` hash with the approval. This local rollback
set is not disaster recovery. Never enable integrations, merge suggestions,
change permissions or grant new approvals as part of this command.

## 5. Verify or restore

Check the installed binary hash against the candidate, run the workspace
copy's `doctor`, compare preserved files and permissions, then repeat the
agreed read-only workflow. For a local job use `work show ID` and
`handoff-read ID`. Check the same evidence, decision, approver and next
step. For external authorities use only an independently approved read path.
Do not run the job, checks, hooks, dispatch, retries or external writes to
prove continuity. Record what passed and what remains unknown. Without
workflow evidence do not declare success or resume automation.

On interruption or failure keep writers stopped. Follow the agreed rollback
decision. Verify `plan.json` against the approved SHA-256 and each saved
file against `inputs`. Check `applied.json` against the recorded hash and
compare its entries with current files. A mismatch or missing receipt
means investigate each partial change before restoring. A null output
means the file was removed. Retain the failed state separately. If newer work,
sidecars or external transactions exist, reconcile first; don't rewind a
live ledger. Rehearse on an isolated copy. For each `changes` path restore
the matching `original/PATH` with its permissions, or remove only a verified
update-created file whose input was null. For example, a new suggestion
can be removed only if its bytes and permissions still match. Restore the
old executable, receipt, instructions, handoffs and matching database
together from this plan's backup, not a stale `okhema-previous`. Don't
overwrite subsequent edits. Verify original hashes and permissions, run
the old `doctor` and repeat the same read-only workflow before resuming.
