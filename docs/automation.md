<a href="../README.md"><img src="media/guide-automation.svg" width="100%" alt="Okhema · Automation"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)

<a id="automation-and-approvals"></a>
# Automate approved routines

Use a [separate, explicitly enabled event feed](connector-events.md) for readers that need to catch up. It does not enable automation or change existing hooks. Check the destination before retrying an uncertain delivery.

**Give your best work a longer life.** Turn what you learn into methods other agents can reuse, then let Okhema handle the repeat work you choose.

![Automate approved routines](media/automation.svg)

## Reuse your best methods

Keep the way you plan, build and review work in a [shared library of Markdown skills](workspace.md#starter-kit). Different agents can follow the same method across projects. Edit instructions in one place, bring your existing skills along or start with the collection Okhema includes.

## Improve shared skills

Find out whether a revision improves your results. [Compare both versions](methods.md) on fresh work using checks you choose. You can authorize Okhema to adopt the revision only if it improves at least one result and loses ground on none. Keep the original ready to restore.

## Automate routine checks

File watches and health checks run when you call `run-checks` or [schedule a review](#start-with-local-evidence). Watches report changed, missing and restored files. A persistent health failure produces one alert when it starts and another when the system recovers.

## Repair recurring faults

Give a familiar failure an [approved repair](#authorize-a-repair). You choose the trigger, the task and the folder the worker can change. Okhema checks that the problem still needs attention before starting. Independent repairs can run together while jobs that need the same files wait their turn.

## Keep threads organized

A [compatible app](#worker-and-bridge-contract) can open a thread for each job and archive it once the work, verification and handoff are complete. Okhema checks each thread again before archiving. Pinned conversations, threads you joined and anything still waiting for attention stay where you left them.

## Spot recurring problems

A [weekly review](#start-with-local-evidence) brings repeat failures, unresolved issues and gaps in your checks together. Compare the last seven days with a month of activity and follow a recurring problem back through its history. You decide which patterns deserve a change.

---

## Configure a routine

Choose the events a worker can respond to and the routes it can use. Review the plan before you enable it. Four checks govern what happens next.

- **SHA-256 policy lock:** Hooks and workers stay completely inactive until you inspect `okhema automation plan` and run `okhema automation approve FINGERPRINT`.
- **Zero arbitrary prompts or shells from remote assistants:** `--allow-dispatch` only lets a connected assistant request a pre-approved `(route, event_id)`. It cannot supply a command, change scope, or bypass approval.
- **No duplicate launches on timeout:** Launch intent is written before crossing the process boundary; lost replies wait for `automation reconcile` instead of launching a second writer.
- **No silent self-mutation:** Friday reviews report 7-day repeat incidents and evidence gaps and never rewrite your rules or approve repairs.

Start with `okhema guide` and choose **workspace**. Enter one or more app
names, then any of `watch, hooks, friday, agents`. Blank skips automation.
An app name selects connection snippets, not a provider or a login.
`sync-harnesses` previews them; `sync-harnesses --apply` writes them locally.
Use the numbered generic MCP snippets only with apps that support them.

## Start with local evidence

These are setup answers for a new workspace. For an existing one, merge
just the relevant fields into `.okhema/config.json` on the host.

```json
{
  "apps": ["T3 Code", "My editor"],
  "automation": {
    "watch": ["Projects/site/status.txt"],
    "friday": true
  }
}
```

Applying setup enrolls local-only collection. With a hook or worker command,
the entire policy stays inactive. For those commands or an edited config, run
`okhema automation plan`, inspect the exact arguments and routes, then run
the printed `automation approve FINGERPRINT` command only if authorized. The
plan JSON shows `apps`, `automation` and `work` (the backend plus
`require_verify` or an external adapter command), the exact values covered by
the fingerprint.
Approval binds the workspace path, apps, work authority and policy, **not**
the contents of executables or scripts. Keep those programs in a trusted
location outside worker scopes. Use absolute executable paths and fixed JSON
argument arrays. Keep secrets out of setup, arguments, task text and reports.

`okhema run-checks` takes one pass. `okhema schedule` previews a five-minute
timer; installing or removing it is a separate `--apply` decision. Check for
an existing timer before approving a new policy. `automation disable` stops
collection, dispatch and cleanup, not the timer, ordinary checks or running
workers. Re-enabling starts a new baseline, not a replay.

- **Files:** Okhema compares SHA-256 at each pass. Enroll exact, non-hidden
  workspace files up to 64 MiB each. Use `/` between components. No links,
  recursive scans or live OS subscription. Changes between samples can be
  missed. An absent file appearing for the first time counts as `restored`.
- **Health:** `register --watch` still checks existence. For behavior, use
  an approved check command, `verify` or `observe`. A failure, ten failed
  polls and then success produce one `failure` and one `recovered` event.
  An unknown result doesn't count as a recovery.
- **Hooks:** add `"events":["changed","missing","restored","failure","recovered","completed"]`
  and `"hook":["/absolute/path/to/notifier"]` inside `automation`. Select
  only the events needed. `completed` means a local job closed as done.
  The hook receives one final argument such as
  `{"id":12,"event":"failure","source":"site"}`. Exit zero acknowledges it.
  Delivery follows event ID order, up to 50 per pass. On a lost reply,
  check the destination against `automation events`; Okhema won't resend
  an uncertain delivery.
- **Weekly review:** the first pass on or after local Friday catches up the
  latest due week. `review --last` reads the saved report. `review` previews
  the current findings; `review --save` records a manual comparison point.
  Incomplete collection or missing, stale or unknown checks leave the last
  complete baseline intact. Review seven-day repeat incidents, new events,
  open issues and 30-day activity. Use `history` to investigate a proposal.
  `review --decline ID` suppresses it until new incident evidence appears.
  Reports never edit instructions or approve repairs.

## Authorize a repair

Example setup answers for a host with a compatible thread bridge:

```json
{
  "apps": ["My editor"],
  "automation": {
    "bridge": ["/absolute/path/to/thread-bridge"],
    "parallel": 2,
    "friday": true,
    "routes": [{
      "id": "repair-site",
      "app": "My editor",
      "event": "failure",
      "source": "site",
      "scope": "Projects/site",
      "task": "Reproduce the failing site check, fix it in scope and rerun the check. Record the result. Do not deploy.",
      "automatic": false,
      "archive": true
    }]
  }
}
```

Use a registered system ID for health, an enrolled file for file events
or a job ID for completion. A route permits **one** task and path. Keep
triggers independent of worker output to avoid feedback loops. With
`automatic: true`, the next pass queues the latest matching event itself.
Otherwise, after approval, request the current event explicitly:

```sh
okhema automation routes
okhema automation dispatch repair-site 12
okhema run-checks
okhema automation threads
```

Use the actual ID, not necessarily `12`. Repeating a request returns the
same job. Recovery or a newer event supersedes a queued failure. Okhema
claims the scope before launch. Overlapping paths wait; independent jobs
can start together (1–8, default 2). This requires the local work ledger.
Claims coordinate cooperating processes; they aren't a sandbox.

## Connect a remote assistant

Follow the [private host setup](decisions.md#one-authority). Give access
only to trusted work coordinators. Use loopback through a tunnel or an
encrypted overlay, not public HTTP. A token holder already has ordinary
work coordination permissions. Start the host with `serve --allow-dispatch`
and the remote MCP client with `mcp --allow-dispatch` in its database-free
client folder. Neither flag enables the other. No work-write flag is needed
to ask the host for a job.

Read `automation_events`, `weekly_review` and `agent_threads`. With dispatch
enabled, choose a non-null event from `agent_routes` and call `agent_dispatch`
with strings such as `{"route":"repair-site","event":"12"}`. The assistant
cannot send a prompt, scope, executable or approval through that tool.
The host's next `run-checks` pass does the work. Follow the returned job in
`agent_threads` and read `work_show` and `handoff_read` for evidence.

If a provider drops out, [transfer the stopped writer's job](walkthrough.md#switch-clients-mid-job)
instead of dispatching another copy. `work reconcile` checks a business action
on the host; `automation reconcile` identifies a launched app thread. A new job
owner does not inherit permission to archive the original thread.

## Worker and bridge contract

Use an authorized program that accepts one JSON argument after the configured
arguments, with the workspace as its current directory. Okhema doesn't run
a shell, install a provider plugin or borrow an app's login. A stock app
name is not a bridge.

For a one-shot worker, set `"local_workers":true`, omit `archive`, and
provide the worker command as `bridge`. It receives `op: "work"` and has
25 minutes to finish. For app threads the operation is `launch`. Both receive
`app`, `request`, `job`, `owner`, `scope`, `task`, `event`, `kind`, `source`,
`handoff`, `cli` and `instructions`. Use the supplied CLI, job and owner:

1. Run `work check JOB OWNER PATH` before each write. Read the target.
   Stay in scope. Renew with `work checkpoint` before a 30-minute hold expires.
2. Reproduce and verify the fix. Write what finished at the top of the given
   handoff, then the verification receipt. Report blockers instead of claiming success.
3. Run `work done JOB OWNER "verification evidence"` and exit successfully.
   A local worker needs no JSON reply and has no app thread to archive.
   Closing moves the note to `Memory/Handoffs/done/` in [layout 2](layout.md)
   or `Handoffs/done/` in layout 1. If the workspace sets
   `work.require_verify`, run a current `okhema verify` command check for
   every matched project system after taking ownership or closure is refused;
   manual `observe` and path `probe` records never satisfy or replace that
   verify. A worker whose claimed paths match no registered or adopted system
   can pass `--verify NAME` to `work done` to name the system whose current
   passing command check supplies proof; it adds to matched systems and never
   replaces them. The unmapped-claim refusal and worker instructions both
   mention `--verify NAME`.
   Enabling the workspace setting changes the policy fingerprint, so inspect
   and approve automation again before running it.

For an app bridge, exit zero and return one JSON object on stdout. Hooks
and bridge operations have a 30-second deadline each. Detach long-lived
work from the bridge's standard streams. The bridge must:

- **Launch** one new thread per stable request. Return `request`, `thread`
  and `run` as nonempty strings. Persist their association. All subsequent
  operations take and return that exact triple. Validate it against the
  app's records, not just the input. Never look up a thread by title.
- **Read** the current run and thread. Return `state` (`running`, `waiting`,
  `completed`, `failed`, `cancelled` or `archived`). For cleanup, return
  `owned:true`, `pinned:false`, `joined:false`, `current:false`,
  `pending:false`, `keep:false`, a boolean `settled` and a nonempty string
  `revision`. Missing protections prevent cleanup.
- **Settle** and **archive** only if the supplied revision still matches
  and all protections still hold. Reject stale changes atomically. If the
  app can't guarantee that, leave `archive` off. Okhema requires a completed
  run, a matching closed job, verification evidence and an unchanged,
  unblocked handoff. It rereads after settlement and confirms `archived`
  after archival. It never requests deletion.

On a timeout or lost launch response, inspect the original request. Use
`automation reconcile JOB THREAD RUN` only with verified app IDs. Okhema
reads the thread before binding it and doesn't launch a replacement. For
an unresolved or held job, stop the writer, check its effects, close its
claim and use `automation retire JOB --writer-stopped`. This retires the
receipt without touching the app. Resolve outstanding jobs before replacing
the policy.

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Next · Know what a change will affect →](operations-upgrade.md)
