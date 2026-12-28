<a href="../README.md"><img src="media/guide-teamwork.svg" width="100%" alt="Okhema · Coordination"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Coordination](walkthrough.md)

# Okhema application attempts

Try this preview in a synthetic workspace. The CLI records each application’s attempt against the same job. [See the ownership sequence](walkthrough.md#switch-clients-mid-job).

## Ownership

A workspace has a stable SQLite ID. `okhema workspace` prints that ID, the display name, schema and preferred app. A restored copy intentionally retains its ID. Never operate two copies as independent authorities. A fresh install gets a separate ID.

An app observes one run of one job. The work ledger owns the claim. Changing the preferred app affects future bindings only. Existing automation routes retain their own dispatch configuration. The app commands neither launch threads nor grant approvals. A legacy command coordinator handles work only. For remote app bindings use a compatible [host bridge](host.md) and its authoritative ledger.

## Local rehearsal

Run from a fresh fixture. Reuse a single executable. These examples use synthetic identifiers.

```powershell
okhema app prefer t3
okhema work claim site first Projects/site --brief fixture
'{"environmentId":"synthetic","thread":{"projectId":"lab","threadId":"thread:project:lab:site","latestRunId":"run-site","status":"running","pendingRequestCount":0,"pendingBackgroundTasks":[]}}' | okhema app bind site first
okhema app show site
okhema app route site delegation
```

The last command still locates the original T3 thread. `app route` reports a native destination only. A link says nothing about the caller's permissions, connectivity or the state of a native control. Approval bodies, credentials, model controls, queues and transcripts stay with the application. An unsupported capability fails without fallback.

## Registered apps

Choose an [approved app](host.md) with `app prefer NAME` or `app bind JOB OWNER --app NAME`. For a registered app, stdin supplies an optional JSON locator, up to 64 KiB. The adapter looks up the current state using `app.observe`. Return the following shape in the response’s `result` field for a generic app.

```json
{"session":"sample","run":"run-1","state":"busy","sequence":1}
```

States are `busy`, `waiting` and `finished`. Generic apps support `inspect`. A registered `t3` observer returns the native shape shown above. The built-in T3 stdin path accepts unauthenticated fixtures for local rehearsal only. It cannot prove who supplied the data. Use a trusted observer for actual callbacks.

## Refresh and transfer

Use `app refresh JOB OWNER GENERATION REVISION` for the same run. Read the current generation and revision before fetching evidence. A revision guards local updates. Registered observers must supply an advancing integer `sequence` from bind onward; once supplied it must strictly advance on every refresh and `app next`. Clearing a pending decision requires a pinned observer with a newer `sequence`. A terminal run stays terminal. A pending decision pauses writing. A T3 stop requires evidence that child work also ended. With no background list, provide a matching terminal delegation receipt under `task`. Include child and latest terminal run IDs, work state and evidence of no outstanding decisions or children. Preserve encoded native IDs.

For a new turn in the same session use `app next JOB OWNER GENERATION REVISION` with a distinct run after the previous one has settled. The job must still be live. For a change of owner follow these steps.

1. Save the current handoff and run `work checkpoint JOB OWNER NOTE`. Resolve decisions and outstanding effects at their original source.
2. Confirm the old writer has stopped independently. Submit a matching terminal observation. Recheck the current owner and handoff.
3. Use `work transfer JOB OWNER NEXT NOTE --writer-stopped`. The ledger retires the old attempt in the same transaction as the transfer. The former owner loses access. A failed transfer leaves the old binding in place.
4. Bind a distinct native run under the new owner. The new generation starts at revision one. Old observations remain readable through `app show JOB --generation N`. The checkpoint carries the work forward. An approval belongs to its original app and cannot authorize the successor.

---

← [Design decisions](decisions.md) &nbsp; · &nbsp; [All guides](guides.md) &nbsp; · &nbsp; [Runner](runner.md) →

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Coordination](walkthrough.md)  ·  [Back to Bring your tools to the same project →](walkthrough.md)
