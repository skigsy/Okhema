<a href="../README.md"><img src="media/guide-memory.svg" width="100%" alt="Okhema · Memory"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Memory](memory.md)

# Read a project with Memory

A timeline puts decisions, corrections and the original notes together. Follow either end of a connection to see why the work changed. The same selection produces a local reading page, plain text or structured data for an agent.

## Project guides

In a private Solo workspace with [automatic pickup](memory.md#automatic-pickup) enabled, the [agent startup command](recall.md#start-a-private-session) looks for three guides in the specified project folder. It checks `AGENTS.md`, `STATUS.md` and `README.md` without scanning subfolders.

You can pick up a decision even when a later note changes the wording. Ask about a topic and Memory points to the original line and nearby or related passages worth checking. Holds and exceptions get priority, with room for a later correction.

Each entry in `project_guides` identifies the file and its SHA-256. The returned line numbers refer to that exact revision.

- `match_line` is the first case-insensitive occurrence of the phrase, including literal text in examples or markup.
- `review_lines` contains up to four additional leads. It can connect a heading to a dated update, preserve identifiers and keep measurements together. Weak matches can return an empty list.

Open the source before acting. Check who made the decision, what exceptions remain and whether the file still matches. The result contains pointers only. Missing guides are skipped. Unsafe or linked paths block the read.

## Reading the map

Choose **Decisions** to compare current choices with earlier ones. Follow a connection to inspect its source. On wide screens, smaller groups have labels on the lines. For denser groups, the details pane explains each connection.

The map and browser arrows follow the same trail. Reload keeps the selected record and view. Pins and the trail last for the open page, so reloading Pinned returns to Browse. Resizing keeps your zoom level. Press **0** to fit the map again.

## Overview

Open **Overview** on a [memory map](#memory-map) and choose a project or keep the full selection. Select any record to open its connections and read the source. Back returns to the previous map record. The map is a private snapshot. Rebuild it to see new notes and recalculate dates.

- **Priorities** separates conflicting direction, changed plans, upcoming reviews, older follow-ups and closed work. End a current goal or follow-up with one marker, ` · review YYYY-MM-DD`, ` · plan YYYY-MM-DD` or ` · due YYYY-MM-DD`. Reviews, planning windows and deadlines appear seven days ahead in UTC. Only `due` indicates a deadline. A dated open item without a marker gets a status check after 14 days. Close a follow-up with `Completed: L7` using its actual line number, or check off the original box.
- **My profile** compares written preferences, exceptions and decisions with possible patterns. Each pattern links to the passages behind it. Confirmed app settings stay in the [private profile](profile.md). The map never reads that store or saves a suggested preference.
- **Relationships** shows people, roles, shared tools and possible connections. Use `Person:`, `Role:` and `Tool:` in selected notes. For a directed link, write `Depends on:` followed by another selected project's exact workspace-relative path. The arrow runs from the project that needs something to its provider. Unmatched references stay as notes. No path is opened from a label.

These views summarize the same limited set of map records. Check **Sources** for the full selected documents. Shared wording alone establishes no dependency.

## Current priorities

**Start with what still applies.** In the offline map, choose **Decisions**. The timeline also has a **Priorities and follow-ups** section with links to the original text. Each source stands on its own. Two projects can have different goals, and a newer file cannot silently override another.

Write `Goal:`, `Priority:` or `Owner direction:` on its own line. Keep the statement short and explicit. An optional leading date or dated heading uses UTC `YYYY-MM-DD`. The reader checks written dates, never file order alone.

- To replace an earlier line in the same note, write `Correction: replaces L2 with …` using its actual one-based line number and the replacement wording. `Withdrawn: L2` retires it. Keep references up to date when editing.
- `Follow-up:`, `Next:` and unchecked boxes flag possible open work. Use `Completed: L2` or a matching checked item to record completion. No task is assigned.
- Competing goals, future dates, unclear references and exceptions can require review. The reader limits each source to 64 direction records and 512 bytes per line. Check incomplete readings against the original.

The selected source's `direction` in `reader view --json` groups `current`, `earlier`, `review` and `follow_ups`. Automatic startup includes only line references under each guide's `direction`. An empty result says nothing about material outside the selection.

## Project reminders

**Keep a project-specific check close to its instructions.** Ask your agent to add a short reviewed reminder to the project's `AGENTS.md`. Private Solo startup points to line one only while the exact project path and the rest of the guide still match. Review the new instructions before renewing a stale reminder.

For the agent, place `Local guidance [PROJECT / SHA256]: REMINDER` on the first line. Use the exact project path supplied to `recall start`. Hash the remaining UTF-8 guide after converting CRLF to LF, including its final newline if present. Use lowercase hexadecimal. Keep the reminder under 241 characters, starting with a letter. Use letters, digits, spaces, commas, hyphens and an optional final period. Keep the rest of the guide nonempty and omit duplicate markers.

The inner hash excludes the reminder itself. Verify the whole file against `project_guides[].sha256` before following `local_guidance.line`. A digest checks consistency. It cannot establish who approved a change. The reminder grants no access.

## Decision trails

**Open Decisions in the [offline map](#memory-map) to see what changed and why.** Select a record to read its explanation, follow an earlier choice or jump to a cited line. A written date comes from the note. A source date comes from the file or handoff. Check the full passage before deciding what still applies.

Okhema 1.3 reads ordinary Markdown. A short label gives the reader a clear relationship to follow.

| In your note | What the reader can connect |
| --- | --- |
| `Decision:`, `Preference:`, `Goal:` or `Observation:` | The original statement and its source line. A dated heading such as `## YYYY-MM-DD — Title` keeps its date together with the entry. |
| `Reason:`, `Why:` or `Rationale:` | The stated reason behind the preceding choice. |
| `Purpose:` or `Intent:` | What you hoped to achieve. |
| `Outcome:` or `Result:` | What the source says happened. |
| `Correction: replaces L12 with …` | The replacement and the earlier record at line 12 of the same file. |
| `Withdrawn: L12`, `Exception: L12 …` or `Hold: L12 …` | A qualification to check before relying on the original. |

Keep supporting lines directly below the record, without a blank line. Short sentences with explicit wording such as “because” or “so that I can” can carry their own explanation. Unambiguous reported relationships can form a sequence of up to five links. Intent stays separate. A sequence alone cannot establish cause.

For a project journal, select the file with `--note DECISIONS.md` in the map or add `--journal DECISIONS.md` to a private [topic lookup](recall.md#start-a-private-session). The second supported journal path for pickup is `docs/DECISIONS.md`. Leave out the flag to keep the standard guide selection.

A topic lookup returns up to eight relevant `decision_trails` per source. Follow `line`, an optional `prior` and the supporting `links` at the given revision. Automatic guide results contain line references only. A short, eligible handoff can include the same pointers. The map JSON includes the selected text in `insight` on the mapped records.

Parsing recognizes explicit English phrases. A note can supply up to 64 records with four links each, on lines up to 512 bytes. The map shows a smaller selection. Longer or ambiguous passages can lack links. Editing lines can change a reference, so review the cited words in the current revision. Rebuild exported maps after changes or withdrawals.

## Recurring choices

**Find a preference you may want to keep.** When distinct notes describe choosing the same alternative or making the same choice for an activity, the map can show a possible pattern. Open its supporting lines to judge whether the context still fits.

Repeated text alone counts once. Reversed choices, qualifications or an unresolved correction can suppress suggestions. Only explicitly selected project notes contribute patterns in a map. Handoffs and repeated keywords alone cannot establish a preference.

A private topic lookup checks only the current project. With automatic review active, `observed_patterns` points to matching evidence without returning guide text. Pausing the profile or having an existing confirmed preference for the project and app suppresses those suggestions. Reading a pattern never writes to the [profile](profile.md), grants permission or changes an app setting.

## Choices in context

**Sometimes a preference depends on the project.** Select notes across projects in the map, then open **Decisions** and look under **Across notes**. Directly reversed tradeoffs appear together. Shared subject headings can connect different decisions even when the choices have little in common. Open both sources to see the conditions behind them.

In the map JSON, a pattern's `comparison` distinguishes `contrast` and `recurring_subject`. These suggestions use active decisions and preferences from separate projects. They never settle a conflict or write to the profile.

## Memory map

**Find an idea across projects and jump to the lines that connect them.** On GitHub, use **Download raw file** on the [sample memory map](../examples/memory-map.html) and open it locally. It contains only fictional records.

Search for a topic, pin a node and follow its connections. Each link explains why it appears. Use the timeline to see what changed and the trail to retrace your steps. Pins and the trail last only for the session.

To make your own map, [install Okhema 1.2.0 or later](../INSTALL.md#install-the-command). From the workspace root, choose notes you may read and a new private output path outside sync and indexing. Redirection replaces an existing file.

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
