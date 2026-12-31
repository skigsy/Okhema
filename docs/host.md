<a href="../README.md"><img src="media/chapter-3.webp" width="100%" alt="Okhema · Core"></a>

# Okhema headless host

Okhema 1.8.0 · schema 13. Run okhema from the workspace or use -C to select it. Local state lives in .okhema/.

The existing machine host accepts a limited command protocol. It cannot serve scoped MCP or create a connection on another user's behalf. Use [scoped stdio](connectors.md) on the enforcing host. An enrolled adapter must independently prove the project, permitted operation and current authority. Use a fresh read-only grant and leave existing dispatch permissions alone.

## Who decides

The CLI and a compatible host can use the same [Core](architecture.md). Configuration selects the adapter and authority. Read the implementation in [src/Core](../src/Core).

| Folder | Responsibility |
|---|---|
| [Work Lifecycle](../src/Core/Work%20Lifecycle/mod.rs) | Sole owner of claims, expiry, scope, attempts, dispatch, effects, transfer and closure. App, automation and assessment attempts refer to the same job. |
| [Evidence](../src/Core/Evidence/mod.rs) | Sole owner of observations, registry records, source fingerprints, history, handoffs and immutable snapshots. It supplies the proof Work Lifecycle checks before closing a job. |
| [Identity](../src/Core/Identity/mod.rs) | Identify the workspace and its preferred app. |
| [Permissions](../src/Core/Permissions/mod.rs) | Validate enrollment and grants and supervise approved commands. |
| [Recovery](../src/Core/Recovery/schema.sql) | Define the initial schema and ordered upgrades. |

Keep native decisions in the app and source facts at their origin. [App](../src/Adapters/apps.rs) and [model](../src/Adapters/model.rs) adapters translate messages. They cannot confer a claim or write a second copy of the job history. A client of a remote authority forwards supported operations and rejects unsupported writes. A replaced command for the same host workspace needs fresh approval. Loss of the host never activates a local substitute.

## Where the soul lives

`SOUL.md` belongs to the owner at the workspace root, next to `AGENTS.md`. Setup seeds it from [the shared starter](../assets/soul.md). Attachment keeps existing instructions. Review updates through `update-plan` and keep the original text if the owner has edited it. A project’s instructions refine the workspace guidance. Neither can authorize a command, relax a check or grant access to another system.

Native apps follow their existing discovery path. Okhema never copies the soul into an app binding. An approved standalone model receives the UTF-8 root file in the `soul` field only with `share_soul: true`. This gives that provider the text of the whole file. Only enable it for an appropriate destination. A missing, linked or oversized file fails before the job starts. The ceiling is 64 KiB. Receipt mode requires no provider and shares nothing.

## One release, two ways to use it

| Workspace | Execution |
|---|---|
| Fresh | Local work coordinator, local search, Markdown handoffs. Use `--provider receipt` offline or select a registered model. |
| Attached | Run `okhema attach . --preview` to review read-only registry sources. Repeat with `--apply` to attach. Use `init --preview` if you also want to adopt and index projects. Existing registry files stay authoritative. `plugin sources` compares the recorded digest with the current source. Explicit `import` creates editable data independently. |
| Client of an existing authority | A registered host bridge forwards the supported operations to one authority. Only that authority owns work, app attempts and assessment receipts. A disconnected or changed adapter blocks access. |

### Enroll a trusted implementation

Edit the existing config in a disposable workspace. Keep other fields intact. This example uses fictitious executables. Use absolute paths. Keep credentials out of arguments, logs and source control.

```json
{
  "plugins": [
    { "id": "studio", "version": 1, "kind": "model", "command": ["C:/Tools/studio.exe"], "share_soul": false },
    { "id": "editor", "version": 1, "kind": "app", "command": ["C:/Tools/editor-observer.exe"] },
    { "id": "delivery", "version": 1, "kind": "source", "command": ["C:/Tools/receipts.exe"], "references": ["alert"] }
  ]
}
```

1. Run `okhema plugin plan`. Inspect the workspace, fixed arguments, executable and script fingerprints, reference list and soul-sharing setting.
2. After reviewing that exact manifest, use `okhema plugin approve DIGEST` locally. Replacing the adapter or changing a grant requires another review. External legacy work and retrieval commands also need approval. Existing automation has its own `automation plan` and `automation approve` flow.
3. Use `okhema plugin read delivery alert`, `okhema app prefer editor` or `okhema run audit "Explain the status" --system site --provider studio` as appropriate.
4. Reconcile pending work and dependent bindings before changing an implementation. `okhema plugin disable` removes the enrollment for future calls. It does not cancel processes or remove history. Recover the original registration to finish pinned attempts. A bound coordinator cannot be replaced by editing the config. Switching authorities requires a separate, reconciled migration.

### Protocols

Generic apps and sources receive one JSON request on stdin. Respond on stdout with version 1, the exact request ID, an explicit success flag and an object. Stderr is discarded. Responses with missing or mismatched IDs fail closed.

```json
{"v":1,"id":"sample-1","op":"source.read","input":{"reference":"alert"}}
{"v":1,"id":"sample-1","ok":true,"result":{"reference":"alert","revision":"12","observed":"2026-12-23T12:00:00Z","text":"Delivery unconfirmed."}}
```

- `app.observe` receives job, owner, expected generation and revision, a next-turn flag and an optional locator. The adapter must independently look up and verify the session. It returns a projection in the [app contract](apps.md). Native capabilities stay in the originating app.
- `source.read` is limited to the listed references. The source must enforce caller visibility, protect its own credentials and supply provenance. The model has no automatic right to call it.
- Model commands use the narrower [runner contract](runner.md). No plugins are discovered from skills, project folders or model output.
- The legacy command coordinator retains its work request on stdin and `ok` plus `output` reply. Existing retrieval receives `--` and the phrase. Automation retains its single payload argument. These compatibility arguments may be visible locally. Never include secrets.
- `work.backend = "host"` requires a fixed `command` array plus a `workspace` identifier. The `host.request` envelope contains `workspace`, parsed-command arguments in `args` and native input in `stdin`. Return the same workspace plus textual `output`. The bridge is responsible for authentication, actor mapping, scope and checkout resolution, fencing and delivery reconciliation. Never pass arbitrary strings to a shell. The test bridge uses a separate workspace and the same executable. This protocol requires a compatible adapter. Do not point it directly at a legacy work executable.

Approved adapters execute as the local user. Only install trusted code. File identity checks do not cover imported libraries or turn the process into a sandbox. The host limits input, output and runtime, supplies a minimal environment and supervises the process tree with a Windows job or Unix process group. An unknown outcome requires reconciliation. Never automatically repeat a launch or external side effect.

## Access and recovery

The machine host accepts a read token. Mutating work requires a separate credential selected by `serve --work-token-env NAME`. Use distinct values. With `--allow-dispatch`, read clients can list approved routes. Enqueuing a route also requires the write credential. MCP flags alone do not grant the host permission. Keep production endpoints disconnected during rehearsal.

A fresh build creates schema 13. Use a stopped copy and its matching prior executable for any upgrade test. Follow [the update procedure](../UPDATE.md). Check saved owner files, identity, handoffs, claims, current native state and integrity before accepting an upgrade. Restore a verified pre-upgrade snapshot and paired binary only after reconciling newer actions. Previously lost registry data requires the authoritative source.

The release tests cover synthetic and recorded cases. Real T3 callbacks, alternate native apps, provider delivery and live migration remain separate integration work.

### Equivalent resources

On a local workspace, an optional `.okhema/scope-aliases.json` file can declare equivalent subtree names. For example, `{"groups":[["repo/shop","projects/shop"],["check/storage","infra/storage"]]}` treats each pair as one resource. Use globally disjoint roots. Install the mapping before claiming work. Keep it with the database for recovery. Changes while a job is open require restoring the original mapping before continuing.

### Enrolled shared host

Setup and attachment create Solo workspaces at schema 13. A separate host migration can enroll the [shared lifecycle library](../src/Core/Work%20Lifecycle/shared/mod.rs) at schema 1000013. It uses the existing jobs, scopes, events and blocker graph. On that schema the CLI opens SQLite read-only. One approved host adapter checks the independent writer generation and handles each shared operation.

Run `okhema work status` for current owners or `okhema brief` for owners, recent work and system health. Use `okhema shared --help` for host operations. For example, on the enrolled host, check a ticket before editing its file.

```sh
okhema shared status --ticket TICKET --history
okhema shared phase TICKET check --scope repo/shop/src/cart.rs --owner handoff:cart
```

Use the ticket’s actual owner. In a bound thread, omit `--owner` so the host checks the current identity. The host handles `claim`, `add`, `release`, `phase`, `note`, `request`, `finish-request`, `inbox`, `incidents` and `status`. Use the host directly for guarded execution and recovery. The CLI accepts no shell command through `shared`.

Run `okhema workspace` to check the active schema. The `release` receipt identifies the base build and its Solo schema even when you run it on an enrolled host. Check the host’s deployment receipt separately.

Before enrollment, the operator supplies `.okhema/scope-aliases.json` with at least one valid group. The adapter verifies its policy digest. The host migration owns the `shared_adapter` table. The shared lifecycle schema leaves that table to the host. Store one approved row with `singleton = 1`, `workspace`, `executable` and `sha256`. The [enrollment test](../tests/enrolled_cli.rs) shows the contract with a disposable adapter. A fresh setup does not provision a writer.

The host migration must install a protected `shared-adapter.json` beside the trusted CLI. Its five string fields are `workspace` and `executable` (absolute local paths), `sha256` (the installed adapter’s digest), `generation` and `policy_digest` (the canonical scope alias digest). The first three must match the singleton row in `shared_adapter`. The other two must match `shared_enrollment`. Keep the approved executable, its directory and this file under operator control. Keep the existing local backend setting. Selecting a different backend or adding a remote override blocks access.

The CLI also checks live status before `workspace`, `doctor`, `report`, `impact`, `history`, `export`, `plugin sources`, `handoff-read`, local `find` and read-only `review`. A missing host, changed approval or stale generation stops the operation. Solo writes stay disabled. After a lost reply, check the original request ID, ticket history and destination receipts before considering another action. Restoring a backup requires independent reconciliation and host activation.

---

← [Walkthrough](walkthrough.md) &nbsp; · &nbsp; [All guides](guides.md) &nbsp; · &nbsp; [Design decisions](decisions.md) →
