<a href="../README.md"><img src="media/guide-automation.svg" width="100%" alt="Okhema · Automation"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Automation](automation.md)

# Okhema · optional receipt runner

Use a disposable local workspace to try the receipt runner. Running it requires an explicit task, provider and registered system. Installing it, selecting T3 or opening a workspace never starts a second agent. There is no background scheduler.

## A first task

```powershell
okhema register backup ops "Check the destination"
okhema observe backup failed "Destination drive offline"
okhema run check-backup "What happened?" --system backup --provider receipt
okhema handoff-read check-backup
```

The built-in receipt reader needs no model. It reports only the latest observation for the requested system, including its ID, kind, UTC time, recorded state and evidence excerpt. Missing, unknown or stale evidence leaves the current state unconfirmed. Completing an assessment never changes the monitored system's health. A failed backup can have a successfully completed assessment.

The runner claims its handoff through the existing local ledger. A conflicting claim stops the attempt before a new handoff is created. Existing jobs cannot be reused as a fresh run. The runner and app bindings share the ledger. An active standalone attempt rejects an app binding. An active application job cannot start a second writer under its ID. A compatible remote host executes supported requests at the authority. A legacy command coordinator cannot accept runner attempts.

## Optional model

Register a model in the [host configuration](host.md), review its fixed arguments and approve the exact plan. Pass the registered ID to `--provider`. The [loopback example](../examples/local_model.rs) takes a model name and port after its absolute executable path. It requires an existing trusted local server. The provider runs with the invoking user's OS permissions. Keep secrets out of tasks, evidence and command lines.

One process reads one JSON request on stdin and replies on stdout. Request fields are `version` (1), `task`, `system`, `receipt` and `tools`. An explicitly approved `share_soul` also supplies the workspace soul. The first receipt is null. Request the latest observation for the selected system.

```json
{"tool":"latest_observation","system":"backup"}
```

With a receipt, return an answer or request `{"tool":"history","system":"backup"}` once. History supplies at most eight observations for the same system. The final reply must be an answer.

```json
{"answer":"Check whether the destination is mounted."}
```

Evidence supplies the cited observation. Work Lifecycle checks that it is still current before closing the assessment. Suggestions remain unverified. The host permits at most three calls, 32 KiB per reply and 30 seconds total provider time by default. Set `--timeout` between 1 and 120 seconds.

## Stop and recover

Use `okhema cancel JOB` from another client. Check `okhema work show JOB` and `okhema handoff-read JOB` before retrying. Failed and cancelled attempts retain their claim. Use `okhema resume JOB --provider receipt --retry` only after review. A stored pending assessment can finish archiving without calling the model again. Resolve conflicting files before retrying. A newer observation invalidates old proof.

After a crash, independently confirm the previous writer and provider have stopped before adding `--writer-stopped`. Add `--renew` for an expired assessment after checking its handoff. An interrupted writer still needs `--writer-stopped`. An unresolved effect, changed handoff or lost owner requires reconciliation. Retries are always explicit.

---

← [App attempts](apps.md) &nbsp; · &nbsp; [All guides](guides.md) &nbsp; · &nbsp; [Automation](automation.md) →

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Automation](automation.md)  ·  [Back to Automate approved routines →](automation.md)
