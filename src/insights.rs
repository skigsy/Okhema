// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Read evidence from one selected source. All coordinates refer to the original
//! Markdown. Neither the file's age nor the order of entries implies a reason.
use crate::memory::iso;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const ROWS: usize = 64;
const LINKS: usize = 4;
const WIDTH: usize = 512;

#[derive(Serialize)]
struct Record<'a> {
    line: usize,
    text: &'a str,
    kind: &'static str,
    active: bool,
    links: Vec<Link<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prior: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    heading: Option<&'a str>,
}

#[derive(Serialize)]
struct Link<'a> {
    line: usize,
    text: &'a str,
    relation: &'static str,
    from: &'a str,
    to: &'a str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    chain: Vec<usize>,
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
        .filter(|s| !s.is_empty())
}

// Screen the entire statement, including the action. A capability explicitly
// described as a purpose is never promoted to an observed result.
fn clear(text: &str) -> bool {
    if text.contains([
        '?', '…', '`', '<', '>', ';', ':', '"', '“', '”', '[', ']', '~',
    ]) || text.contains("...")
        || text.contains(". ")
        || text.contains("! ")
        || !text.chars().any(char::is_alphabetic)
    {
        return false;
    }
    let lower = text.to_ascii_lowercase();
    let screened = lower
        .replace("so that i can ", "so that i ")
        .replace("so that we can ", "so that we ");
    const UNCERTAIN: &str = "not no never cannot can could might may would should will unlikely \
        possibly possible probably maybe perhaps apparently allegedly unclear reportedly expected \
        if unless seems seem assume assumed suspect denied unproven planned proposal proposed pending \
        unconfirmed unverified example examples draft hypothetical quoted fixture disputed tentative \
        potentially hardly presumably assumes alleged claimed predicts appears likely";
    !words(&screened).any(|w| {
        w.ends_with("n't")
            || w.ends_with("n’t")
            || UNCERTAIN.split_ascii_whitespace().any(|term| term == w)
    })
}

fn link<'a>(
    line: usize,
    text: &'a str,
    relation: &'static str,
    action: &'a str,
    detail: &'a str,
) -> Option<Link<'a>> {
    let clean = |s: &'a str| s.trim_matches([' ', ',', '.', '!']);
    let (action, detail) = (clean(action), clean(detail));
    for part in [action, detail] {
        if !part.chars().any(char::is_alphabetic)
            || matches!(
                part.to_ascii_lowercase().as_str(),
                "it" | "this" | "that" | "they" | "we" | "i" | "them" | "he" | "she" | "which"
            )
        {
            return None;
        }
    }
    if action.eq_ignore_ascii_case(detail) {
        return None;
    }
    let (from, to) = if relation == "reason" {
        (detail, action)
    } else {
        (action, detail)
    };
    Some(Link {
        line,
        text,
        relation,
        from,
        to,
        chain: Vec::new(),
    })
}

fn inline(line: usize, value: &str) -> Option<Link<'_>> {
    let lower = value.to_ascii_lowercase();
    let mut found = None;
    for cue in ["because of ", "because ", "due to "] {
        if lower.starts_with(cue) {
            let (reason, effect) = value[cue.len()..].split_once(", ")?;
            if reason.contains(',') || effect.contains(',') {
                return None;
            }
            found = Some(("reason", effect, reason));
            break;
        }
    }
    for (cue, relation) in [
        (" because ", "reason"),
        (" due to ", "reason"),
        (" resulted from ", "reason"),
        (" so that ", "intended"),
        (" in order to ", "intended"),
        (" led to ", "outcome"),
        (" resulted in ", "outcome"),
        (" caused ", "outcome"),
    ] {
        for (start, _) in lower.match_indices(cue) {
            if found.is_some() {
                return None;
            }
            let left = &value[..start];
            let right = &value[start + cue.len()..];
            found = Some(
                if cue == " caused " && right.to_ascii_lowercase().starts_with("by ") {
                    let (effect, verb) = left.rsplit_once(' ')?;
                    if !matches!(
                        verb.to_ascii_lowercase().as_str(),
                        "was" | "were" | "is" | "are"
                    ) {
                        return None;
                    }
                    ("reason", effect, &right[3..])
                } else if cue == " because " && right.to_ascii_lowercase().starts_with("of ") {
                    (relation, left, &right[3..])
                } else {
                    (relation, left, right)
                },
            );
        }
    }
    let (relation, action, detail) = found?;
    if !clear(value) {
        return None;
    }
    link(line, detail, relation, action, detail)
}

// Only unique, literal multi-word intermediate statements in this source can
// connect two reports. Discard cycles, branches and overlong paths.
fn chains(rows: &mut [Record<'_>]) {
    let mut entering = BTreeMap::new();
    let mut leaving = BTreeMap::new();
    for edge in rows
        .iter()
        .flat_map(|r| &r.links)
        .filter(|e| e.relation != "intended")
    {
        for (index, term) in [(&mut entering, edge.to), (&mut leaving, edge.from)] {
            let key = term.to_ascii_lowercase();
            if words(&key)
                .filter(|w| w.chars().all(char::is_alphabetic))
                .nth(1)
                .is_some()
                && !matches!(
                    words(&key).next(),
                    Some(
                        "it" | "this"
                            | "that"
                            | "they"
                            | "we"
                            | "he"
                            | "she"
                            | "these"
                            | "those"
                            | "our"
                            | "their"
                    )
                )
            {
                index
                    .entry(key)
                    .and_modify(|v| *v = None)
                    .or_insert(Some((edge.line, edge.from)));
            }
        }
    }
    for edge in rows
        .iter_mut()
        .flat_map(|r| &mut r.links)
        .filter(|e| e.relation != "intended")
    {
        let mut path = vec![edge.line];
        let mut term = edge.from.to_ascii_lowercase();
        while let (Some(Some((line, prior))), Some(Some(_))) =
            (entering.get(&term), leaving.get(&term))
        {
            if path.len() == 5 || path.contains(line) {
                path.clear();
                break;
            }
            path.push(*line);
            term = prior.to_ascii_lowercase();
        }
        if path.len() > 1 {
            path.reverse();
            edge.chain = path;
        }
    }
}

fn label(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "decision" => "decision",
        "preference" => "preference",
        "goal" | "current goal" => "goal",
        "priority" | "current priority" => "priority",
        "owner direction" | "current direction" => "direction",
        "observation" => "observation",
        "correction" => "correction",
        "withdrawn" | "withdrawal" | "revoked" | "cancelled" | "canceled" => "withdrawn",
        "exception" => "exception",
        "hold" | "blocked" | "restriction" => "hold",
        "why" | "reason" | "rationale" => "reason",
        "intent" | "purpose" => "intended",
        "outcome" | "result" => "outcome",
        _ => return None,
    })
}

fn reference(kind: &str, value: &str) -> Option<usize> {
    if kind == "withdrawn"
        && let Some(n) = crate::direction::explicit_withdrawal(value)
    {
        return Some(n);
    }
    if !clear(value) {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    let tail = if kind == "correction" {
        lower.strip_prefix("replaces ")?
    } else {
        &lower
    };
    let number = tail
        .strip_prefix('l')?
        .split_whitespace()
        .next()?
        .trim_end_matches(['.', ',']);
    if !number.bytes().all(|b| b.is_ascii_digit())
        || tail
            .split_whitespace()
            .nth(1)
            .is_some_and(|w| matches!(w, "and" | "or" | "through" | "to" | "/"))
        || words(tail)
            .filter(|w| {
                w.strip_prefix('l')
                    .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
            })
            .count()
            != 1
    {
        return None;
    }
    number.parse().ok()
}

// A revision without a unique earlier target can qualify any choice. Keep
// its text for inspection and withhold pattern evidence across this source.
pub(crate) fn analyze(body: &str) -> Vec<Value> {
    parse(body).0
}

// A partial history is unsafe for a scoped reader. A later line could
// withdraw an earlier record or one of its attached reasons.
pub(crate) fn selected(body: &str) -> Option<Vec<Value>> {
    let (rows, complete) = parse(body);
    complete.then_some(rows)
}

fn parse(body: &str) -> (Vec<Value>, bool) {
    let mut rows: Vec<Record<'_>> = Vec::new();
    let mut fence: Option<&str> = None;
    let mut comment = false;
    let mut hidden: Option<usize> = None;
    let mut heading = None;
    let mut date = None;
    let mut first = false;
    let mut complete = true;
    let mut eligible = true;
    let mut adjacent: Option<&str> = None;

    for (index, raw) in body.lines().enumerate() {
        let line = index + 1;
        let text = raw.trim();
        let previous = adjacent.take();
        if let Some(marker) = fence {
            let mark = if marker.starts_with('`') { '`' } else { '~' };
            if text.starts_with(marker) && text.trim_matches(mark).is_empty() {
                fence = None;
            }
            continue;
        }
        if comment || text.contains("<!--") {
            comment = text.rfind("-->") < text.rfind("<!--") || (comment && !text.contains("-->"));
            continue;
        }
        if text.starts_with("```") || text.starts_with("~~~") {
            let marker = if text.starts_with('`') { '`' } else { '~' };
            fence = Some(&text[..text.len() - text.trim_start_matches(marker).len()]);
            continue;
        }
        if text.is_empty()
            || text.starts_with('>')
            || raw.starts_with("    ")
            || raw.starts_with('\t')
        {
            continue;
        }
        if text.starts_with('#') {
            let title = text.trim_start_matches('#');
            let level = text.len() - title.len();
            if hidden.is_some_and(|parent| level > parent) {
                continue;
            }
            let title = title.trim();
            if title.len() > WIDTH {
                complete = false;
            }
            hidden = (title.len() > WIDTH
                || words(&title.to_ascii_lowercase()).any(|w| {
                    matches!(
                        w,
                        "archive"
                            | "archived"
                            | "examples"
                            | "example"
                            | "draft"
                            | "drafts"
                            | "fixture"
                            | "superseded"
                            | "hypothetical"
                    )
                }))
            .then_some(level);
            let (stamp, name) = title.split_once(' ').unwrap_or((title, ""));
            date = iso(stamp).then_some(stamp);
            if date.is_none()
                && stamp.as_bytes().get(4) == Some(&b'-')
                && stamp.as_bytes().get(7) == Some(&b'-')
            {
                hidden = Some(level);
                complete = false;
            }
            let name = if date.is_some() {
                name.trim_start_matches([' ', '-', '—', '–', '·'])
            } else {
                title
            };
            heading = (!name.is_empty()).then_some(name);
            first = date.is_some();
            continue;
        }
        if hidden.is_some() {
            continue;
        }
        let journal = std::mem::take(&mut first);
        if text.len() > WIDTH {
            complete = false;
            continue;
        }
        let content = ["- ", "* ", "+ "]
            .iter()
            .find_map(|&prefix| text.strip_prefix(prefix))
            .unwrap_or(text)
            .trim();
        let (stamp, content) = content
            .split_once(' ')
            .filter(|(d, _)| iso(d))
            .map_or((date, content), |(d, s)| (Some(d), s.trim()));
        if !content.contains(':')
            && matches!(
                words(&content.to_ascii_lowercase()).next(),
                Some(
                    "correction"
                        | "withdrawn"
                        | "withdrawal"
                        | "exception"
                        | "hold"
                        | "restriction"
                        | "blocked"
                        | "revoked"
                        | "superseded"
                )
            )
        {
            eligible = false;
        }
        let (kind, value) = match content.split_once(':') {
            Some((name, rest)) => match label(name.trim()) {
                Some(kind) => (kind, rest.trim()),
                None => continue,
            },
            None if journal || inline(line, content).is_some() => ("observation", content),
            None => continue,
        };
        if matches!(kind, "reason" | "intended" | "outcome") {
            if let (Some(action), Some(row)) = (previous, rows.last_mut())
                && clear(value)
                && let Some(edge) = link(line, text, kind, action, value)
            {
                if row.links.len() == LINKS {
                    complete = false;
                } else {
                    row.links.push(edge);
                    adjacent = previous;
                }
            }
            continue;
        }
        let mut prior = None;
        if matches!(kind, "correction" | "exception" | "withdrawn" | "hold") {
            if let Some(n) = reference(kind, value)
                && let Some(target) = rows.iter_mut().find(|r| {
                    r.line == n
                        && matches!(
                            r.kind,
                            "decision"
                                | "preference"
                                | "correction"
                                | "goal"
                                | "priority"
                                | "direction"
                        )
                })
            {
                target.active = false;
                prior = Some(n);
            } else {
                eligible = false;
            }
        }
        if value.is_empty() {
            continue;
        }
        if rows.len() == ROWS {
            complete = false;
            break;
        }
        let links = inline(line, value).into_iter().collect::<Vec<_>>();
        let unambiguous = clear(value)
            && (!links.is_empty()
                || !words(&value.to_ascii_lowercase())
                    .any(|w| matches!(w, "because" | "caused" | "led" | "resulted")));
        let active = unambiguous
            && matches!(kind, "decision" | "preference")
            && !words(&value.to_ascii_lowercase()).any(|w| {
                matches!(
                    w,
                    "except"
                        | "exception"
                        | "withdrawn"
                        | "revoked"
                        | "superseded"
                        | "temporary"
                        | "hold"
                        | "blocked"
                        | "corrected"
                        | "formerly"
                        | "previously"
                        | "cancelled"
                        | "canceled"
                )
            });
        if unambiguous {
            adjacent = Some(links.first().map_or(value, |e| {
                if e.relation == "reason" { e.to } else { e.from }
            }));
        }
        rows.push(Record {
            line,
            text,
            kind,
            active,
            links,
            prior,
            date: stamp,
            heading,
        });
    }
    if !eligible || !complete || comment || fence.is_some() {
        for row in &mut rows {
            row.active = false;
        }
    }
    if complete && !comment && fence.is_none() {
        chains(&mut rows);
    }
    (
        rows.into_iter().map(|r| json!(r)).collect(),
        complete && !comment && fence.is_none(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_journal_coordinates_and_distinguishes_purpose_from_result() {
        let rows = analyze(
            "## 2024-02-29 — Bindings\r\n- Decision: Sew pages because staples rust.\r\nPurpose: Avoid stains.\r\nResult: Fewer stains.\r\n\r\nReason: Unrelated.\r\nPreference: Wide margins so that I can add notes.",
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["date"], "2024-02-29");
        assert_eq!(rows[0]["heading"], "Bindings");
        assert_eq!(
            rows[0]["text"],
            "- Decision: Sew pages because staples rust."
        );
        assert_eq!(
            rows[0]["links"][0],
            json!({"line":2,"relation":"reason","from":"staples rust","to":"Sew pages","text":"staples rust."})
        );
        assert_eq!(rows[0]["links"][1]["relation"], "intended");
        assert_eq!(rows[0]["links"][2]["relation"], "outcome");
        assert_eq!(rows[0]["links"].as_array().unwrap().len(), 3);
        assert_eq!(rows[1]["links"][0]["line"], 7);
        assert_eq!(rows[1]["links"][0]["relation"], "intended");
    }

    #[test]
    fn explicit_changes_preserve_history_and_ambiguous_ones_prevent_patterns() {
        let text = "Preference: Blue covers.\nDecision: Sew pages.\nCorrection: replaces L2 with glue.\nWithdrawn: L3.";
        let rows = analyze(text);
        assert_eq!(rows[0]["active"], true);
        assert_eq!(rows[1]["active"], false);
        assert_eq!(rows[2]["prior"], 2);
        assert_eq!(rows[3]["prior"], 3);
        for caveat in [
            "Exception: L1 or L2",
            "Hold: L9",
            "Correction: not replacing L2",
            "Withdrawn: old choice",
        ] {
            let rows = analyze(&format!("{text}\n{caveat}"));
            assert!(rows[4].get("prior").is_none());
            assert!(rows.iter().all(|r| r["active"] == false));
        }
    }

    #[test]
    fn reported_paths_require_unique_intermediates() {
        let body = "Observation: Rain caused paper damage.\nObservation: Press delays resulted from paper damage.\nObservation: Press delays led to reprints.";
        let rows = analyze(body);
        assert_eq!(rows[2]["links"][0]["chain"], json!([1, 2, 3]));
        for other in [
            "Steam caused paper damage.",
            "Reprints caused paper damage.",
        ] {
            let rows = analyze(&format!("{body}\nObservation: {other}"));
            assert!(rows[1]["links"][0].get("chain").is_none());
        }
    }

    #[test]
    fn ignores_quoted_examples_and_unsupported_causes() {
        let rows = analyze(
            "~~~~md\n~~~\nDecision: Example\n~~~~\n<!--\nDecision: Hidden\n-->\n> Hold: Quoted\n    Decision: Code\n## Examples\nDecision: Draft\n## Choices\nObservation: Rain never caused delays.\nObservation: Faster presses might have led to fewer errors.\nDecision: Wait because pages curled because humidity rose.\nOutcome: Fewer errors expected.",
        );
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2]["active"], false);
        assert!(rows.iter().all(|r| r["links"] == json!([])));
    }

    #[test]
    fn fronted_and_passive_reasons_point_to_the_effect() {
        let rows = analyze(
            "## 2024-02-29 — Ink\nBecause rain fell, labels smeared.\n2024-03-01 Observation: Press delays were caused by paper damage.",
        );
        let reason = &rows[0]["links"][0];
        assert_eq!(reason["from"], "rain fell");
        assert_eq!(reason["to"], "labels smeared");
        assert_eq!(rows[1]["date"], "2024-03-01");
        assert_eq!(rows[1]["links"][0]["from"], "paper damage");
        assert_eq!(rows[1]["links"][0]["to"], "Press delays");
    }

    #[test]
    fn notes_with_open_caveats_do_not_supply_patterns() {
        for tail in ["Hold printing.", "~~~", "<!--", "Hold: L1", "Exception: L1"] {
            let rows = analyze(&format!("Decision: Use glue for covers.\n{tail}"));
            assert_eq!(rows[0]["active"], false);
        }
    }

    #[test]
    fn truncated_notes_are_ineligible_for_patterns() {
        let body = "Decision: Use glue.\n".repeat(ROWS + 1) + "Hold: Pause.";
        let rows = analyze(&body);
        assert_eq!(rows.len(), ROWS);
        assert!(rows.iter().all(|r| r["active"] == false));
    }
}
