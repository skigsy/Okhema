<a href="../README.md"><img src="media/guide-memory.svg" width="100%" alt="Okhema · Memory"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Memory](memory.md)

# Read a project with Ikhnos

A timeline puts decisions, corrections and the original notes together. Follow either end of a connection to see why the work changed. The same selection produces a local reading page, plain text or structured data for an agent.

## Project guides

In a private Solo workspace with [automatic pickup](memory.md#automatic-pickup) enabled, the [agent startup command](ikhnos.md#start-a-private-session) looks for three guides in the specified project folder. It checks `AGENTS.md`, `STATUS.md` and `README.md` without scanning subfolders. This feature requires a build from the current source. The 1.1.0 downloads support the timeline and history below.

You can pick up a decision even when a later note changes the wording. Ask about a topic and Ikhnos points to the original line and nearby or related passages worth checking. Holds and exceptions get priority, with room for a later correction.

Each entry in `project_guides` identifies the file and its SHA-256. The returned line numbers refer to that exact revision.

- `match_line` is the first case-insensitive occurrence of the phrase, including literal text in examples or markup.
- `review_lines` contains up to four additional leads. It can connect a heading to a dated update, preserve identifiers and keep measurements together. Weak matches can return an empty list.

Open the source before acting. Check who made the decision, what exceptions remain and whether the file still matches. The result contains pointers only. Missing guides are skipped. Unsafe or linked paths block the read.

## Memory map

**Find an idea across projects and jump to the lines that connect them.** On GitHub, use **Download raw file** on the [sample memory map](../examples/memory-map.html) and open it locally. It contains only fictional records.

Search for a topic, pin a node and follow its connections. Each link explains why it appears. Use the timeline to see what changed and the trail to retrace your steps. Pins and the trail last only for the session.

To make your own map, [build from this source](../INSTALL.md#install-the-command). The 1.1.0 downloads support the timeline and history, but lack `--map`. From the workspace root, choose notes you may read and a new private output path outside sync and indexing. Redirection replaces an existing file.

```sh
okhema reader view Projects/Book --notes-only --note STATUS.md --also Projects/Studio --map > private-map.html
```

This reads `STATUS.md` in each project. Repeat `--also` to add projects and `--note` to add the same relative paths in every project. Combining projects requires both `--notes-only` and `--map`. For a single project, add `--map` to the [timeline selection](#open-the-timeline) to include the current page of completed handoffs and any notes you name.

The map picks up lines labeled `Decision:`, `Goal:`, `Idea:`, `Person:`, `Preference:`, `Tool:`, `Exception:`, `Hold:` and `Correction:`. Repeated wording can also connect sources. Check the original lines to see whether the same words mean the same thing.

`--map` writes one self-contained HTML file to standard output. It includes the selected text and runs locally without a model or server. Keep it private. Rerun the command to refresh it. The [plain HTML timeline](#open-the-timeline) remains available with `--html`.

A map accepts up to eight projects with 32 notes and eight MiB in total. It surfaces up to 24 labeled passages per source, giving review items such as holds and corrections priority. The Sources panel keeps the complete readable text. Unavailable handoffs do not contribute text or links. Check the plain timeline for missing evidence.

For an agent, use `--map --json` with the same selection. The graph includes nodes, edges, reasons and source references. Each source includes a revision digest. Follow edges by matching their `from` and `to` IDs within this snapshot. Use `next_offset` for additional pages of handoffs. Check the cited revision and any later corrections. The result always carries `action_authorized: false`.

## Open the timeline

In a build from current source, **Review first** gathers holds, exceptions and records with missing evidence. **Decisions and changes** keeps a decision beside its written reason and effective date. Follow a correction in either direction or select a quoted line to read it in context. Each section appears only when there’s something to show.

From an initialized workspace, substitute the scope and note names that you have permission to read. Use the actual spelling of the folders on disk.

```sh
okhema reader view Projects/Book --note Outline.md --note Notes/Revision.md
okhema reader view Projects/Book --note Outline.md --note Notes/Revision.md --html > private-reader.html
okhema reader view Projects/Book --note Outline.md --note Notes/Revision.md --json
```

Choose a new private output path outside shared folders, sync and indexing. Redirection replaces an existing file. Open the timeline locally in a browser. The `--html` page contains the selected text, with no external requests, active scripts, embedded media or automatic updates. If access changes, remove old copies according to your retention policy and regenerate a permitted view. Never publish the export.

- In Solo, the timeline includes completed handoffs within the scope. Add ordinary Markdown notes one at a time with `--note` relative to the project. No folder scan, private Memory selection or model is required.
- Use `--notes-only` with at least one note to leave job history out. On an enrolled workspace this is the only available reading mode. Its existing access and host checks still apply.
- Use `--focus "paper stock"` to find a phrase. The page puts explicit holds, restrictions, exceptions and withdrawals ahead of matches. The full text remains available even when the last line changes the meaning of the first.
- The reader accepts at most 32 selected UTF-8 Markdown notes, one MiB each and eight MiB together. It excludes hidden and linked paths, private directories, cache folders and nested workspaces. A missing or disallowed note stops the export.

### Show a correction

Use a normal Markdown link to another selected note. Add a relationship at the start of the line to explain the link.

```md
Corrects: [Earlier outline](../Outline.md)
Reason: The approved edition uses the revised sequence.
Effective: 2026-12-01
```

The reader recognizes `Corrects:`, `Supersedes:`, `Depends on:` and `Source:`. Other simple relative Markdown links appear as references. A direct job reference such as `Source: job:proof` resolves to a verified handoff in this view. A link never adds a file to your selection. The original text may itself name files that are not selected. Read the source before sharing.

A correction points back to the earlier record. Both texts remain visible. The reader marks explicit labels, including dates, decisions, proposals and attributions. It does not infer authority, resolve contradictions automatically or issue instructions. Check current holds and permissions before acting.

### Read the evidence

The timeline uses the latest ledger event for a job and the modification time for a selected note. Dates are UTC. A written effective date remains a separate statement from the source. Expand **Source and revisions** to inspect the content fingerprint and job receipt history. Earlier fingerprints describe earlier states. Restoring old file contents requires a saved revision or backup.

A handoff whose current bytes differ from the recorded digest is marked changed and its text is withheld. Missing, oversized and unverifiable handoffs also contribute no text or connections. If a later job note could change the decision, the reader withholds the earlier text and marks the record `review_required`. Check the latest note with `okhema work show ID`. Selected notes are labeled separately with a digest of the bytes read for this copy.

In JSON, `entries` contains the same records with source paths, dates, revisions and available text. Each `connections` item has zero-based `from` and `to` indexes, a named relationship and the one-based line in the source. Each entry’s `landmarks` lists marked lines. An index applies only to its own response. Use the ID, source and digest to check the original.

## Find older work from a new session

```sh
okhema reader history Projects/Book
okhema reader history Projects/Book "cover" --since 2026-01-01 --until 2026-12-31 --json
```

The phrase matches job titles or IDs. The inclusive UTC dates refer to the latest recorded event. The reader follows the configured workspace layout, including older handoff locations. Use the returned ID with `okhema work show ID` to see receipts and current status, then `okhema handoff-read ID` to inspect the original when permitted.

Both commands show up to 30 matching jobs. If more exist, pass `--offset` with the indicated next value. Connections can only appear between sources in that page. History includes current and closed jobs. The timeline includes completed work only. Both narrow results to the requested scope and its descendants. A job spanning other scopes, including released paths, can be absent from a narrower query. A renamed folder remains under its recorded scope. Query the earlier scope explicitly.

MCP clients can call **work_history** with `scope` and optional string fields `query`, `since`, `until` and `offset`. Add it to any client-side tool filter that should allow this lookup. Compatible HTTP hosts and approved host adapters accept history queries only. The full reading page and note selection stay on the local machine. If a host cannot serve historical work, use its authorized lookup route.

A scope filters existing workspace access. Keep separate workspaces for separate audiences. The reader never grants a claim or changes a Memory selection.

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [← Back to Memory you can read and correct](memory.md)
