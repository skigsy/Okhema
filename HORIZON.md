<a href="README.md"><img src="docs/media/guide-reliability.svg" width="100%" alt="Okhema · Reliability"></a>

[Okhema](README.md)  ·  [Features](README.md#features)  ·  [Guides](docs/guides.md)  ·  [Reliability](docs/operations-upgrade.md)

# Run a swarm from one folder

You can try both workflows offline. Use a trusted local build. From source, run `cargo build --release --locked`. Below, `okhema` means the resulting binary. In Windows PowerShell beside the extracted preview, use `.\okhema.exe`. Choose new folders on a local disk outside cloud sync.

## Make one thing together

```sh
okhema trial swarm crew
okhema trial swarm crew --apply
okhema -C crew/studio work show lens
okhema -C crew/studio find compositor --json
```

The first command previews. The second starts two scripted workers. One draws three rings. The other draws an iris. Each claims its own part of the folder tree. A compositor asks for the rings before their owner releases the path. Only that request waits.

While it waits, the iris changes hands. The new worker reads the checkpoint and verifies the saved layer. The old owner fails its ownership check. Once both layers pass, the compositor combines them. Open `crew/studio/Projects/orbit/relic.svg` and compare it with the two source layers. Read the transfer history and the line cited by the last two commands.

These are real CLI claims, files and checks. The workers follow a fixed script so you can run the whole thing without a model. To use your own agents, [give them access](docs/walkthrough.md) to a workspace you choose. Each must check ownership before editing. Keep accounts, permissions and chat history in their original apps.

## Ask Hermes

```sh
okhema -C crew/studio sync-harnesses --hermes
```

The trial created a read-only connection snippet. Review the paths and tool list. For the narrower connection, merge just the Okhema entry under `mcp_servers` into the selected profile. Preserve existing entries. The suggested registration command connects to the same read-only server but omits the eight-tool filter. Use the YAML if you want that restriction. Run `hermes mcp test okhema` and start a fresh chat. [Hermes MCP setup](https://hermesagent.com/docs/guides/use-mcp-with-hermes)

> What held up the compositor, who took over the iris and where is the finished piece? Cite the handoff and check the history of the lens job.

Look for the rings, the transfer from two to four and the path to the SVG. The snippet selects eight read tools. Work and dispatch require separate grants. A connected client can see workspace evidence, which may contain private text and paths. Keep a separate workspace for each access boundary. Disconnect with `hermes mcp remove okhema` in the same profile before deleting a trial folder.

For another workspace use `sync-harnesses --hermes` to preview adding Hermes to the selected apps. Add `--rules Policies/team.md` to point supported instruction files at an existing shared policy inside the workspace. Add `--apply` after review. This writes workspace files only. Run `doctor` to spot drift and repeat `sync-harnesses --apply` after changing the policy. Review local edits to managed blocks before updating them. An app may give other instructions priority.

## Check a change across projects

```sh
okhema trial start demo
okhema trial start demo --apply
okhema -C demo/studio impact producer
okhema -C demo/studio find rejected --json
okhema -C demo/studio health --strict
```

A producer renames a field and passes its own test. The dashboard rejects the output. The trial runs the reader again after the repair. Inspect both JSON receipts and the dashboard’s results note. To ask Hermes about this run, point its connection at this second workspace.

## See what connects to one project

In the [two-project demo](#check-a-change-across-projects), `impact producer` lists the dashboard. Try `okhema -C demo/studio impact dashboard` and you’ll get an empty list. Nothing else in the demo depends on the dashboard, but it still needs the producer.

Use `impact` to see who could be affected by a change, including indirect users. For the direct connections on both sides, run this in PowerShell 7 from the same folder as the demo commands.

```powershell
$id = 'dashboard'
$map = okhema -C 'demo/studio' export | ConvertFrom-Json -AsHashtable
if ($LASTEXITCODE -or $id -cnotin $map.components.id) {
    throw 'Check the workspace and the exact project ID.'
}
$map.connections |
    Where-Object { $_.from -ceq $id -or $_.to -ceq $id } |
    ForEach-Object { "$($_.from) needs $($_.to)" }
```

You should see `dashboard needs producer`. Change `$id` to `'producer'` and you’ll see the same connection from the other end.

For your own project, replace `demo/studio` with your workspace path and use the ID on its [map](docs/decisions.md#system-graph). The command reads the full export locally and prints only the matching links. Keep the export private.

An empty result for a known ID means the workspace has no direct links recorded for it. If you [attached an existing registry](docs/host.md) and the ID is missing, check the original map. Attaching a registry can leave its records outside the workspace graph.

## Inspect one real project

```sh
okhema audit ./project --script jobs/nightly.py --json
```

Use an actual relative script path or omit that flag. The audit checks the selected folder’s instruction files, possible Hermes precedence conflicts, likely sync paths, managed files and the script paths you name. It never runs them. A sync warning is a hint based on folder names. To check documentation and links recursively with permission, use `okhema blueprint links ./project`.

For a local rule check, optionally pass `--samples examples.json`. Supply a small file inside the selected folder with literal, case-sensitive rules and examples you chose.

```json
{"required":["evidence"],"forbidden":["TODO"],"replies":["included evidence","TODO"]}
```

The report prints counts and a rule digest. This checks text patterns. It cannot establish whether an agent actually followed the instruction. It reads no chat databases.

## Connect real projects in place

[Create a separate workspace](INSTALL.md). Preview adoption for each approved project before repeating it with `--apply`. Adoption reads and indexes eligible Markdown and text files, adds a workspace card and records the project’s current path. It leaves the original folder where it is. Keep the ledger on one local disk.

```sh
okhema -C studio adopt ./producer owner
okhema -C studio adopt ./dashboard owner
```

Once both are adopted, discover direct npm `file:` and `link:` references and supported TypeScript project references, or specify a connection yourself. The link is additive. It preserves other providers and refuses cycles.

```sh
okhema -C studio contract discover
okhema -C studio contract link producer dashboard
okhema -C studio contract link producer dashboard --apply
okhema -C studio impact producer
```

An empty result means there are no recorded consumers. Other dependencies may exist. Discovery reads the manifests of adopted projects and never executes their scripts.

For a real check, replace the example paths with your trusted reader. The candidate path is relative to the producer. Use an absolute native program in the consumer or an absolute interpreter followed by the absolute path of a consumer script. Okhema appends the staged file path as the final argument.

```sh
okhema -C studio contract check producer dashboard output.json -- /usr/bin/python3 /absolute/dashboard/read.py
```

The reader runs with a limited environment in a temporary directory. **It still has your operating system permissions.** Use a trusted offline check. Maximum artifact size is 64 MiB. Timeout is 60 seconds. A nonzero status or a changed input fails the check. Keep the JSON receipt with the job. Verify the exact artifact again before delivery. The result covers this particular interface and revision. It does not change general health or enforce deployment policy.

## Repeat an approved set of checks

Save a manifest such as `suite.json` in the workspace. The candidate and provider inputs are relative to the producer. The native reader and its inputs are relative to the consumer. List any additional files needed to identify the check.

```json
{"version":1,"checks":[{"id":"feed","provider":"producer","consumer":"dashboard","candidate":"output.json","reader":"reader.exe","inputs":["schema.json"],"provider_inputs":["export.txt"]}]}
```

```sh
okhema -C studio contract suite suite.json
okhema -C studio contract suite suite.json --apply PLAN_SHA256 --receipt run.json
okhema -C studio contract attest suite.json run.json --sha256 RECEIPT_SHA256
```

Review the plan before substituting its digest. Use a new receipt path each time. Keep the reported receipt digest separately. Attestation compares that digest, the declared files, reader, relationships and results without rerunning the checks. Undeclared dependencies remain outside this proof. Only run trusted readers.

## Recover a stopped workspace

Stop every writer and close all claims in a local Solo workspace with no enrolled authority or standing approvals. Use fresh private destinations. Preview both commands by omitting `--apply`.

```sh
okhema recovery capture crew/studio backup --input Projects/orbit/relic.svg --apply
okhema recovery restore backup recovered --sha256 MANIFEST_SHA256 --apply
```

Keep the printed manifest digest separately. Capture includes the ledger, settings, selected root instructions, project cards, handoffs and individual files selected with repeated `--input` flags. **The set is unencrypted.** Protect it as carefully as the workspace. Back up other files, adopted projects and credentials separately. Restore checks the set and extracts an inactive copy. Inspect `RECOVERY.md` before rebuilding. Keep one authoritative writer.

## Check the evidence

`health` compares the latest recorded command result with the expected state. It shows newer manual or path observations separately. A missing check stays unknown. Expired evidence is stale. An inconclusive result after a failure leaves the failure unresolved. Use `--strict` in a script to reject empty, unknown, stale or mismatched results.

Use `--expect intent.json` for a JSON object such as `{"dashboard":"ok"}`. Other registered systems default to ok. Use `--at UNIX_SECONDS` to read observations through that instant under the current system list and freshness settings. This replays observations, not historical configuration. Use `verify` to run a specific check. Existing [scheduled checks](docs/automation.md) remain opt-in. A successful command cannot prove later edits were tested.

## A second machine

Use a single [Solo host](docs/host.md) with separate read and work credentials. Keep the existing ledger local to that host. Do not start another writer from a copy. A thin client needs the binary and a new folder. On the same machine preview with `okhema pair client --host 127.0.0.1:7420`. Repeat with `--apply` to write only the locator. Supply the read credential separately through `OKHEMA_TOKEN` and check `okhema -C client brief`.

For two machines, use an existing encrypted overlay with a reachable address in 100.64.0.0/10 and confirm `--encrypted-overlay`. Bind the host to that address. The HTTP transport itself has no TLS. Never use a public or ISP carrier network. Pairing creates no token, database, firewall rule, service or enrollment. A local ledger, an approved external coordinator and an enrolled host have different authority contracts. Keep one owner.

## Rehearse a recovery

Save [a job revision with at least one input](docs/walkthrough.md#save-and-recover-job-evidence). Make a standalone SQLite snapshot and record its SHA-256 independently. On a separate local path, run the matching binary with the snapshot, job ID, saved revision and a fresh output directory.

```sh
okhema recovery drill backup.sqlite example 1 recovered --sha256 DIGEST
```

The drill verifies a private copy, SQLite integrity, foreign keys, the saved manifest, and restored file hashes. Read `RECOVERY.md` and inspect the recovered sample. An unsuccessful rehearsal can leave a partial output folder. Always use a new directory. The drill never activates a database. Back up the remaining project files, configuration and credentials separately. An enrolled host needs independent authority recovery.

To rehearse an uncertain operation on a disposable local job with a checkpoint, make an empty private destination folder. Use absolute paths. The first command intentionally loses its reply after creating a durable local marker. The second checks the original destination.

```sh
okhema work run example owner --once example-1 -- /absolute/okhema recovery receipt apply /absolute/outbox parcel --lose-reply
okhema work reconcile example owner example-1 -- /absolute/okhema recovery receipt lookup /absolute/outbox parcel
```

The marker itself is the delivery. A missing marker is inconclusive. Real services need their own [destination adapter](docs/walkthrough.md#destination-adapter-contract) and independent lookup. Never use this example as evidence that something happened elsewhere.

---

[Okhema](README.md)  ·  [Features](README.md#features)  ·  [Guides](docs/guides.md)  ·  [Reliability](docs/operations-upgrade.md)  ·  [Back to Know what a change will affect →](docs/operations-upgrade.md)
