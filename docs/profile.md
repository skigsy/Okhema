<a href="../README.md"><img src="media/guide-memory.svg" width="100%" alt="Okhema · Memory"></a>

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [Memory](memory.md)

# A profile you can correct

For a [scoped reader](connectors.md), grant `profile_preview` and explicitly select each topic. The authenticated client supplies the recipient identity. A role alone cannot select a profile or publish a preference.

Choose an app for each project preference. You can see the source, make a correction or withdraw the observation that led to it. **A preference never grants permission to act.** Project rules and current instructions take priority.

[Recurring choices](reader.md#recurring-choices) in the reader are temporary observations. They leave your profile untouched. Check their sources and conditions before deciding whether to save a preference.

**New private Solo workspaces in Okhema 1.2.0 and later** default to [automatic pickup](memory.md#automatic-pickup) and immediate offline review of approved examples. Existing workspaces keep their previous settings.

Check `okhema profile status` first. `automatic_active: true` with `provider: rules` means immediate local review is active. The [agent startup command](recall.md#start-a-private-session) returns applicable confirmed preferences for the exact project and app. Use `--topic` at startup to highlight matching topics while retaining each applicable exception. Use `--skip-preferences` to omit profile advice for one request. Single-topic preview covers general preferences only.

## Make it yours

Use the local CLI from a trusted owner session in your workspace. A new profile requires a private directory outside repositories, cloud sync and shared folders. The application uses the current operating system account. A process running as you can read the same files. On a shared account, leave the profile disconnected unless an isolated owner session is available.

When automatic pickup is on, status and preview can show the defaults before a private store exists. The first saved preference, observation or policy creates the store. If the profile is disconnected, use `okhema profile init` only with explicit owner approval. Check the review mode before submitting observations.

```sh
echo "Lead with the conclusion" | okhema profile set Projects/Studio detail --app editor
okhema profile preview Projects/Studio editor detail
okhema profile show Projects/Studio --markdown
```

The value comes from standard input, one nonempty line of up to 1,024 bytes. With sensitive text, use private input outside shell history. The project name is an exact relative scope, normalized for case and slashes. The app and topic are short lowercase identifiers. Use `--source` to label a decision and `--except` to record an exception. Keep personal content out of command arguments.

- **Inspect.** `profile show SCOPE` returns your confirmed preferences, evidence and tentative suggestions as JSON. The Markdown view includes confirmed material only. Keep these owner views private.
- **Share narrowly.** An approved integration can request `profile preview SCOPE APP TOPIC` and pass its result to that recipient. The owner can see the same response first. An unmatched request receives no preference. App labels describe intent and cannot authenticate a caller. Keep the owner CLI out of untrusted tools. There is no automatic injection into chat, MCP or handoffs.
- **Correct.** `profile set` replaces the topic across all apps and activities in that project with one general preference for the chosen app. It retires prior observations. For a single request, use `preview --skip` with the usual arguments.
- **Pause.** `profile pause` withholds profile advice and suspends collection and reviews. It leaves project handoffs available. The owner can still inspect and correct the profile. `profile resume` restores the current policy.
- **Withdraw.** `profile withdraw SCOPE ID` removes an observation and any preference confirmed from it. `profile forget SCOPE TOPIC` removes the preference and associated observations. Fingerprints block reuse of a withdrawn observation or source ID in the same project. Withdrawal cannot retract text already given to a tool, provider or backup.

## Review selected observations

Start with the built-in rules, which run offline and use no model. Submit only first-hand, independent observations of the owner’s normal choices. Skip sensitive traits, authority, assistant guesses, one-off exceptions, copied summaries and anyone else’s content. Profile review uses only the observations supplied to it.

For automatic review, a participating agent in an authorized private owner session checks `profile status` first. If `automatic_active` is true and the provider is `rules`, the agent can submit one approved, non-sensitive line on standard input to `okhema profile note SCOPE ID TOPIC --app APP`. Use a stable lowercase source ID. Never import a conversation or treat ordinary task instructions as preferences. When the receipt shows `suggestion_ready: true`, review the proposal in `profile show SCOPE`. Only a confirmed preference reaches the app.

For a manual review, choose the on-demand policy explicitly. The following commands change the policy and save observations.

```sh
okhema profile configure on-demand
echo "I prefer reports in bullets" | okhema profile note Projects/Studio review-a format --app editor
echo "Use bullets in my replies" | okhema profile note Projects/Studio review-b format --app editor
okhema profile review Projects/Studio
okhema profile show Projects/Studio
```

The available topics for `profile note` are detail (concise or detailed), tone (formal or casual), format (bullets, paragraphs or tables), spelling (British or American) and units (metric or imperial). The built-in rules match the listed words and skip ambiguous or negated choices. An adapter can interpret other phrasing within the same choices.

A suggestion needs at least two distinct observations in the same project, app and topic. Repeated text after case, punctuation and whitespace normalization counts once. Check independence yourself. Contradictory, unclassified, pending or older-than-90-day evidence blocks a suggestion. Inspect the source lines in the owner view. Use `profile confirm SCOPE SUGGESTION_ID` for the exact proposal or `profile dismiss SCOPE SUGGESTION_ID` to withdraw its supporting observations. Suggestions stay out of app previews until confirmed.

### Remember a preference for one activity

You can teach Okhema how to handle a recurring task without repeating yourself or changing how it handles other work. A pattern can use your own words. It requires automatic local review and never goes to a model adapter.

**Before the first example**, check that every reader supports `okhema profile pattern --help`. The first saved pattern upgrades the private profile. Older builds refuse it, even after withdrawal. Keep a compatible reader and follow [recovery guidance](#storage-and-recovery) before any rollback.

Use the same approval rules as above. Replace uppercase placeholders with your own values. Choose stable lowercase identifiers for the activity and conditions. Submit one JSON line on standard input per independent example, each with its own source ID.

```text
okhema profile pattern SCOPE SOURCE_ID TOPIC --app APP --context ACTIVITY
```

```json
{"example":"APPROVED_LINE","value":"PROPOSED_PREFERENCE","except":"EXCLUDED_CONDITION"}
```

Omit `except` when there is no exception. Omit `value` to extract the wording after an opening “I prefer”, “My preference is” or “I want”. Review the exact proposal and its sources before confirming. Two independent examples must agree on the value and exception for the same project, app, topic and activity.

```text
okhema profile show SCOPE
okhema profile confirm SCOPE SUGGESTION_ID
okhema recall start SCOPE --app APP --context ACTIVITY [--condition CURRENT_CONDITION]
```

Startup returns the confirmed pattern and source IDs only for the matching activity. With an exception, omit the condition if unknown. A missing or excluded condition withholds the pattern.

Disagreement immediately suspends the pattern. For an explicit correction, repeat `--supersedes SOURCE_ID` on the new example for each source it replaces. Use `profile withdraw SCOPE SOURCE_ID` to remove a source and any advice based on it. Review and confirm any new suggestion. **Opt out** with `okhema recall automatic off` to stop automatic pickup and pattern collection without deleting your profile.

### Review timing

| Mode | What happens |
| --- | --- |
| `profile configure automatic` | Review each approved note immediately using offline rules. Requires automatic pickup and an unpaused profile. |
| `profile configure off` | Stop new collection and review. Confirmed preferences remain available until paused or forgotten. |
| `profile configure on-demand` | A manual `profile review SCOPE` processes a batch. |
| `profile configure scheduled` | An owner timer can call `profile tick` for a daily review. |
| `profile configure continuous` | The same timer can review changes in batches every five minutes. |

`okhema recall automatic off` stops automatic pickup and immediate collection. It preserves the profile policy and any separately configured timer. Use `profile configure off` to stop reviews under any policy. Turning pickup back on respects a profile pause and keeps your chosen policy.

For scheduled or continuous review, set `--interval-minutes` to change the interval. Schedule `okhema -C WORKSPACE profile tick` using the trusted owner account and an absolute executable path. The CLI does not install a timer. The first eligible tick can run immediately. Each batch uses up to 24 new, approved observations from one project and app. Quiet ticks skip inference. Manual reviews can run between ticks.

Each observation is bound to the exact policy under which you approved it. A new policy cannot dispatch earlier observations. To process a pending observation under its original policy, restore that policy. `profile status` reports the next eligible time, the last outcome, the model, reserved and spent amounts and any unresolved request. Times are Unix seconds.

## Optional model adapters

Choose a trusted local executable that speaks the protocol below. A hosted adapter can call a remote model without installing a local one. Provider credentials stay with the adapter. Use the same billing unit across the profile. A micro is one millionth of that unit.

```sh
okhema profile configure on-demand --provider local --adapter ABSOLUTE_PATH --sha256 DIGEST --model MODEL
okhema profile configure scheduled --provider hosted --adapter ABSOLUTE_PATH --sha256 DIGEST --model MODEL --allow-paid --max-micros 10000 --budget-micros 100000
```

Choose one route. Replace placeholders with the reviewed executable, its independently verified SHA-256 and model identifier. The numbers above illustrate the syntax. Set your own maximum per batch and total budget before authorizing a paid route. Each hosted observation separately requires `note --share` for that policy. Never send local-only content. Keep the executable and its dependencies outside the workspace under trusted control. Local adapters must operate offline at zero cost. An adapter runs as you and is responsible for enforcing its declared provider and cost limits. Use a provider-side cap as well.

Okhema invokes the executable directly in its own directory with a minimal environment, no extra arguments, one JSON document on standard input and a 45-second deadline. The request includes `version` (1), `request` (a unique idempotency key), `model`, `max_micros` and ordered `examples` with `topic`, `text` and allowed `choices`. The adapter must treat the text as data, deduplicate by request, refuse an unenforceable limit and output only the following JSON fields within 8 KiB.

```json
{"request":"same request ID","cost_micros":0,"labels":["concise","unknown"]}
```

Return one allowed label or `unknown` per example. The system reserves the full batch limit before dispatch, checks the policy and source revisions during processing, then charges the reported amount. Reconfiguring cannot erase previous spending. A lost or invalid reply keeps the reservation and blocks further reviews. After the worker stops, check the provider receipt and run `profile reconcile REQUEST --cost-micros ACTUAL`. Add `--retry` only with zero cost and proof the request never ran. A late result cannot reinstate withdrawn evidence.

## Storage and recovery

The profile lives in a local SQLite database under `%LOCALAPPDATA%/Okhema/Profiles` on Windows or `~/.local/state/okhema/profiles` on Unix. You can set `OKHEMA_PROFILE_HOME` to a dedicated absolute directory before initialization. Keep it owner-only (0700 on Unix). The profile is limited to 4 MiB of active state. Protect this directory using your operating system’s access controls and disk encryption.

The workspace holds only an opaque consistency receipt at `.okhema/profile-receipt`. A missing half, changed location or mismatched revision blocks access. The standard workspace snapshot excludes this personal data. Protect the profile separately, including the current receipt, policy, spending, exclusions and pending requests. Stop timers and profile writers first. Use a consistent SQLite backup or save the closed database with any remaining journal files.

After recovery, compare both halves with the latest independently retained withdrawals, grants and spending records before resuming. Two matching old copies cannot prove freshness. If you cannot establish the latest state, leave the profile disconnected. Never replace only the receipt to force a match. See [workspace recovery](../UPDATE.md).

---

[Okhema](../README.md)  ·  [Features](../README.md#features)  ·  [Guides](guides.md)  ·  [← Back to Memory you can read and correct](memory.md)
