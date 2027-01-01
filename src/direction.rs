// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A single note can describe direction, never grant authority. Only explicit
//! references can replace a direction. A later date by itself proves nothing.
use crate::memory::iso;
use serde::Serialize;
use serde_json::{Value, json};

const ROWS: usize = 64;
const WIDTH: usize = 512;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Current(&'static str),
    Earlier,
    Review,
    Open,
}

#[derive(Serialize)]
struct Entry<'a> {
    line: usize,
    text: &'a str,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prior: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    changed_by: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    #[serde(skip)]
    state: State,
    #[serde(skip)]
    value: &'a str,
}

impl Entry<'_> {
    fn review(&mut self, reason: &'static str) {
        self.state = State::Review;
        self.reason = Some(reason);
    }
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
        .filter(|w| !w.is_empty())
}

fn uncertain(text: &str) -> bool {
    const CUES: &str = "example examples sample draft proposed possible maybe might could perhaps \
        hypothetical tentative if unless except exception blocked hold pending unclear disputed \
        previous formerly superseded withdrawn revoked paused canceled cancelled completed done \
        resolved closed finished obsolete never not no or unconfirmed archived supersedes replaced \
        delayed abandoned inactive uncertain awaiting";
    dated(text).0.is_some()
        || text.contains([
            '?', '…', '«', '"', '“', '”', '[', ']', '~', '<', '>', ';', ':', '`',
        ])
        || text.contains("...")
        || text.contains(". ")
        || !text.chars().any(char::is_alphabetic)
        || words(&text.to_ascii_lowercase()).any(|w| {
            w.ends_with("n't")
                || w.ends_with("n’t")
                || CUES.split_ascii_whitespace().any(|term| term == w)
        })
}

fn field(text: &str) -> Option<(&'static str, &str)> {
    let (label, value) = text.split_once(':').unwrap_or((text, ""));
    let kind = match label.trim().to_ascii_lowercase().as_str() {
        "goal" | "current goal" => "goal",
        "priority" | "current priority" => "priority",
        "owner direction" | "current direction" => "direction",
        "earlier goal" | "earlier priority" | "earlier direction" | "previous goal"
        | "previous priority" | "previous direction" => "earlier",
        "follow-up" | "follow up" | "next" | "next step" => "follow_up",
        "done" | "completed" | "closed" | "resolved" => "completed",
        "correction" => "correction",
        "withdrawn" | "withdrawal" | "revoked" | "cancelled" | "canceled" => "withdrawn",
        "exception" => "exception",
        "hold" | "blocked" | "restriction" => "hold",
        _ if text.starts_with("[ ] ") => return Some(("follow_up", text[4..].trim())),
        _ if text.starts_with("[x] ") || text.starts_with("[X] ") => {
            return Some(("completed", text[4..].trim()));
        }
        _ if matches!(
            words(&text.to_ascii_lowercase()).next(),
            Some(
                "correction"
                    | "withdrawn"
                    | "withdrawal"
                    | "exception"
                    | "hold"
                    | "revoked"
                    | "blocked"
                    | "superseded"
            )
        ) =>
        {
            "unresolved"
        }
        _ => return None,
    };
    Some((kind, value.trim()))
}

fn has_reference(text: &str) -> bool {
    words(text).any(|word| {
        word.strip_prefix(['L', 'l'])
            .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
    })
}

// Accept one earlier coordinate. Don't pick the first of several targets,
// drop a qualifier from a withdrawal, or turn an explanation into a replacement.
pub(crate) fn explicit_withdrawal(value: &str) -> Option<usize> {
    let mut words = value.split_whitespace();
    if !words.next()?.eq_ignore_ascii_case("withdraw") {
        return None;
    }
    let line = words.next()?.strip_prefix(['l', 'L'])?;
    if !line.bytes().all(|b| b.is_ascii_digit())
        || !words.next()?.eq_ignore_ascii_case("without")
        || !words
            .next()?
            .trim_end_matches('.')
            .eq_ignore_ascii_case("replacement")
        || words.any(has_reference)
    {
        return None;
    }
    line.parse().ok()
}

fn target<'a>(kind: &str, value: &'a str) -> Option<(usize, &'a str)> {
    if kind == "withdrawn"
        && let Some(n) = explicit_withdrawal(value)
    {
        return Some((n, ""));
    }
    let mut tokens = value.split_whitespace();
    if kind == "correction" && !tokens.next()?.eq_ignore_ascii_case("replaces") {
        return None;
    }
    let reference = tokens.next()?;
    let number = reference.strip_prefix(['L', 'l'])?;
    let digits = number.strip_suffix('.').unwrap_or(number);
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n = digits.parse().ok()?;
    let (_, tail) = value.split_once(reference)?;
    let rest = tail.trim();
    if has_reference(rest) {
        return None;
    }
    match kind {
        "correction" => {
            let (with, replacement) = rest.split_once(char::is_whitespace)?;
            (with.eq_ignore_ascii_case("with") && !uncertain(replacement))
                .then_some((n, replacement.trim()))
        }
        "withdrawn" | "completed" if rest.is_empty() => Some((n, rest)),
        "exception" | "hold" if !rest.starts_with(['/', ',', '&']) => Some((n, rest)),
        _ => None,
    }
}

fn change<'a>(rows: &mut [Entry<'a>], row: &mut Entry<'a>) -> bool {
    let Some((n, replacement)) = target(row.kind, row.value) else {
        return false;
    };
    let Some(old) = rows.iter_mut().find(|r| r.line == n) else {
        return false;
    };
    if !matches!(old.state, State::Current(_) | State::Open)
        || (row.kind == "completed" && old.state != State::Open)
        || matches!((row.date, old.date), (Some(d), Some(prior)) if d < prior)
    {
        return false;
    }
    row.prior = Some(n);
    old.changed_by = Some(row.line);
    match row.kind {
        "exception" | "hold" => {
            old.review(row.kind);
            row.review(row.kind);
        }
        "correction" => {
            row.value = replacement;
            row.state = old.state;
            old.state = State::Earlier;
            old.reason = Some("replaced");
        }
        _ => {
            old.state = State::Earlier;
            old.reason = Some(row.kind);
            row.state = State::Earlier;
        }
    }
    true
}

fn dated(text: &str) -> (Option<&str>, &str) {
    let (first, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let date = first.trim_matches(['[', ']', ':']);
    if date.starts_with(|c: char| c.is_ascii_digit()) && date.as_bytes().get(4) == Some(&b'-') {
        (Some(date), rest.trim_start())
    } else {
        (None, text)
    }
}

// A checked box can close the same literal task, never a similar one.
fn same(a: &str, b: &str) -> bool {
    a.trim_end_matches('.')
        .eq_ignore_ascii_case(b.trim_end_matches('.'))
}

pub(crate) fn direction(today: &str, body: &str) -> Value {
    parse(today, body, false)
}

pub(crate) fn selected(today: &str, body: &str) -> Value {
    parse(today, body, true)
}

fn parse(today: &str, body: &str, compare: bool) -> Value {
    let mut entries: Vec<Entry<'_>> = Vec::new();
    let mut choices = std::collections::BTreeSet::new();
    let mut fence: Option<&str> = None;
    let mut comment = false;
    let mut hidden = None;
    let mut dates = [None; 7];
    let mut incomplete = !iso(today);
    let mut unresolved = false;
    for (index, raw) in body.trim_start_matches('\u{feff}').lines().enumerate() {
        let text = raw.trim();
        if let Some(mark) = fence {
            if text.starts_with(mark) && text.bytes().all(|b| b == mark.as_bytes()[0]) {
                fence = None;
            }
            continue;
        }
        if comment || text.contains("<!--") {
            comment = text.rfind("-->") < text.rfind("<!--") || (comment && !text.contains("-->"));
            continue;
        }
        if text.starts_with("~~~") || text.starts_with("```") {
            let ch = text.as_bytes()[0] as char;
            fence = Some(&text[..text.len() - text.trim_start_matches(ch).len()]);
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
            if level > 6 || hidden.is_some_and(|parent| level > parent) {
                continue;
            }
            let title = title.trim();
            incomplete |= title.len() > WIDTH;
            hidden = (title.len() > WIDTH
                || words(&title.to_ascii_lowercase()).any(|w| {
                    matches!(
                        w,
                        "example"
                            | "examples"
                            | "sample"
                            | "samples"
                            | "archive"
                            | "archived"
                            | "draft"
                            | "drafts"
                            | "hypothetical"
                            | "fixture"
                            | "template"
                            | "superseded"
                            | "previous"
                            | "earlier"
                            | "history"
                            | "completed"
                            | "withdrawn"
                    )
                }))
            .then_some(level);
            dates[level..].fill(None);
            dates[level] = dated(title).0;
            continue;
        }
        if hidden.is_some() {
            continue;
        }
        if text.len() > WIDTH {
            incomplete = true;
            continue;
        }
        let content = ["- ", "* ", "+ "]
            .iter()
            .find_map(|&p| text.strip_prefix(p))
            .unwrap_or(text)
            .trim();
        let (stamp, content) = dated(content);
        // Leave an explicit edit to a different choice with the decision
        // reader. It cannot replace a goal in this note.
        if let Some((label, value)) = content.split_once(':')
            && matches!(
                label.trim().to_ascii_lowercase().as_str(),
                "decision" | "preference"
            )
            && !value.trim().is_empty()
        {
            if choices.len() < ROWS {
                choices.insert(index + 1);
            }
            continue;
        }
        let Some((kind, value)) = field(content) else {
            continue;
        };
        if matches!(kind, "correction" | "withdrawn")
            && target(kind, value).is_some_and(|(line, _)| choices.contains(&line))
        {
            if kind == "correction" && choices.len() < ROWS {
                choices.insert(index + 1);
            }
            continue;
        }
        if entries.len() == ROWS {
            incomplete = true;
            break;
        }
        let date = stamp.or_else(|| dates.iter().rev().copied().flatten().next());
        let mut row = Entry {
            line: index + 1,
            text,
            kind,
            date,
            prior: None,
            changed_by: None,
            state: State::Earlier,
            reason: None,
            value,
        };
        if date.is_some_and(|d| !iso(d)) {
            row.review("invalid_date");
            unresolved = true;
        } else if date.is_some_and(|d| d > today) {
            row.review("future");
        } else {
            match kind {
                "earlier" => {}
                "goal" | "priority" | "direction" | "follow_up" if uncertain(value) => {
                    row.review("ambiguous")
                }
                "goal" | "priority" | "direction" => row.state = State::Current(kind),
                "follow_up" => row.state = State::Open,
                "completed" if !has_reference(value) => {
                    for task in entries
                        .iter_mut()
                        .filter(|r| r.state == State::Open && same(r.value, value))
                    {
                        if matches!((date, task.date), (Some(d), Some(prior)) if d < prior) {
                            task.review("out_of_order");
                        } else {
                            task.state = State::Earlier;
                            task.reason = Some("completed");
                            task.changed_by = Some(row.line);
                        }
                    }
                    continue;
                }
                _ if change(&mut entries, &mut row) => {}
                _ => {
                    row.review("unresolved");
                    unresolved = true;
                }
            }
        }
        entries.push(row);
    }

    // Resolve competing statements only after all explicit changes. Neither
    // file order nor a date is a tie-breaker. Never trust a partial reading.
    incomplete |= comment || fence.is_some();
    let mut current = Vec::new();
    let mut earlier = Vec::new();
    let mut review = Vec::new();
    let mut follow_ups = Vec::new();
    for r in &entries {
        let mut item = json!(r);
        let competing = if let State::Current(subject) = r.state {
            entries.iter().any(|other| {
                (r.state == other.state && !same(r.value, other.value))
                    || (other.kind == subject && other.reason == Some("ambiguous"))
            })
        } else {
            false
        };
        match r.state {
            State::Earlier => earlier.push(item),
            State::Review => review.push(item),
            _ if incomplete || unresolved || competing => {
                item["reason"] = json!(if incomplete {
                    "incomplete"
                } else if unresolved {
                    "unresolved"
                } else {
                    "conflict"
                });
                review.push(item);
            }
            State::Open => follow_ups.push(item),
            State::Current(subject) => {
                if compare {
                    // Internal comparison key, removed before returning any evidence.
                    item["comparison"] =
                        json!([subject, r.value.trim_end_matches('.').to_ascii_lowercase()]);
                }
                current.push(item);
            }
        }
    }
    json!({
        "current":current, "earlier":earlier, "review":review, "follow_ups":follow_ups,
        "incomplete":incomplete, "action_authorized":false
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const TODAY: &str = "2026-03-01";

    #[test]
    fn separate_choice_corrections_do_not_rewrite_a_goal() {
        let report = direction(
            "2025-03-02",
            "Goal: Finish printing.\nDecision: Use red.\nCorrection: replaces L2 with blue.",
        );
        assert_eq!(report["current"][0]["line"], 1);
        assert_eq!(report["review"], json!([]));
    }

    #[test]
    fn keeps_the_original_words_and_line_history_across_replacements() {
        let d = direction(
            TODAY,
            "## 2024-02-29 — Paper\r\n- Goal: Print a booklet.\r\nPriority: Use recycled paper.\r\nCorrection: replaces L2 with print a map.\r\n2026-03-01 Correction: replaces L4 with print a chart.\r\nPrevious priority: Colored ink.",
        );
        assert_eq!(d["earlier"][0]["text"], "- Goal: Print a booklet.");
        assert_eq!(d["earlier"][0]["changed_by"], 4);
        assert_eq!(d["earlier"][1]["prior"], 2);
        assert_eq!(d["earlier"][1]["changed_by"], 5);
        assert_eq!(d["earlier"][2]["line"], 6);
        assert_eq!(d["current"][0]["date"], "2024-02-29");
        assert_eq!(d["current"][1]["line"], 5);
        assert_eq!(d["current"][1]["prior"], 4);
        assert_eq!(d["current"][1]["date"], TODAY);
        assert_eq!(d["action_authorized"], false);
    }

    #[test]
    fn qualifications_stay_visible_and_withdrawals_retire_the_target() {
        let d = direction(
            TODAY,
            "Goal: Fold maps.\nPriority: Recycle paper.\nWithdrawn: L1.\nException: L2 on the first run.\nOwner direction: Print locally.",
        );
        assert_eq!(d["current"].as_array().unwrap().len(), 1);
        assert_eq!(d["current"][0]["line"], 5);
        assert_eq!(d["earlier"][0]["changed_by"], 3);
        assert_eq!(d["earlier"][1]["prior"], 1);
        assert_eq!(d["review"][0]["line"], 2);
        assert_eq!(d["review"][1]["prior"], 2);
    }

    #[test]
    fn future_examples_and_quoted_text_cannot_override_the_source() {
        let d = direction(
            TODAY,
            "Goal: Fold maps.\n## Examples\n### Dates\nGoal: Fold cards.\n## 2027-01-01\n### Changes\nCorrection: replaces L1 with print cards.\n## Other\n> Goal: Quoted.\n    Goal: Code.\n~~~~md\n~~~\nGoal: Code.\n~~~~\n<!--\nGoal: Hidden.\n-->",
        );
        assert_eq!(d["current"][0]["line"], 1);
        assert_eq!(d["review"].as_array().unwrap().len(), 1);
        assert_eq!(d["review"][0]["reason"], "future");
        assert_eq!(d["earlier"], json!([]));
    }

    #[test]
    fn checks_each_open_task_against_later_closures() {
        let d = direction(
            TODAY,
            "Next: Check the paper.\nCompleted: L1.\n- [ ] Count maps.\n- [X] Count maps\nFollow-up: Ask the printer.\nWithdrawn: L5\n- [ ] Check the ink.\nNext: Already done.\nFollow-up: Cancelled.\n2027-01-01 Follow-up: Reorder.",
        );
        assert_eq!(d["follow_ups"].as_array().unwrap().len(), 1);
        assert_eq!(d["follow_ups"][0]["line"], 7);
        assert_eq!(d["current"], json!([]));
        let d = direction(
            TODAY,
            "Next: Check paper.\nNext: Check ink.\nCompleted: L1 and L2.",
        );
        assert_eq!(d["follow_ups"], json!([]));
    }

    #[test]
    fn unresolved_conflicting_or_incomplete_readings_cannot_pick_a_winner() {
        for tail in [
            "Current goal: Print locally.",
            "Current goal: Possibly withdrawn.",
            "Goal: 2029-01-01 Print locally.",
            "Correction: replaces L1 and L3 with glue.",
            "Correction: replaces L1 with L2.",
            "Correction: replaces L1 with a draft?",
            "Correction: replaces L4 with glue.",
            "2025-02-29 Withdrawn: L1",
            "2023-01-01 Withdrawn: L1",
            "Hold printing.",
            "<!--",
            "~~~",
            &"a".repeat(WIDTH + 1),
            &"Previous goal: Print cards.\n".repeat(ROWS),
        ] {
            let d = direction(TODAY, &format!("2024-01-01 Goal: Print abroad.\n{tail}"));
            assert_eq!(d["current"], json!([]), "{tail}");
            assert_eq!(d["review"][0]["line"], 1, "{tail}");
        }
    }
}
