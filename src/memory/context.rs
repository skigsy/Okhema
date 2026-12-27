// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A reading aid over the same verified bytes. No path lookup or inferred permissions.
use super::recall::Evidence;
use serde_json::{Value, json};

// Search is a short reading list. It cannot select a job or infer a decision.
mod search;
pub(super) use search::search;

fn terms(text: &str) -> impl Iterator<Item = &str> {
    const SKIP: &str = "a about all and are both can change changed check continue current did for from have how latest need next now our please project resume should still the this today use was what when where which will with work would you your";
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| {
            s.len() > 2
                && s.chars().any(char::is_alphabetic)
                && !SKIP.split_whitespace().any(|word| word == *s)
        })
        .map(|s| {
            if s.len() > 4 && !s.ends_with("ss") {
                s.strip_suffix('s').unwrap_or(s)
            } else {
                s
            }
        })
}

fn iso(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let y = s[..4].parse::<u16>().unwrap();
    let days = match &s[5..7] {
        "02" if y.is_multiple_of(400) || (y.is_multiple_of(4) && !y.is_multiple_of(100)) => 29,
        "02" => 28,
        "04" | "06" | "09" | "11" => 30,
        "01" | "03" | "05" | "07" | "08" | "10" | "12" => 31,
        _ => 0,
    };
    y > 0 && (1..=days).contains(&s[8..].parse::<u8>().unwrap())
}

struct Hit<'a> {
    meta: &'a Value,
    line: usize,
    date: &'a str,
    text: String,
}

impl Hit<'_> {
    fn pointer(&self) -> Value {
        json!({"source":self.meta["source"],"sha256":self.meta["sha256"],"line":self.line})
    }
}

fn numbers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
}

fn reason(text: &str) -> Option<&'static str> {
    if text.contains("no longer") || has(text, "lifted removed cleared") {
        // The line may have retired one hold while retaining others.
        Some("decision")
    } else if has(
        text,
        "hold held blocked paused forbidden unsigned stop requires required must withheld",
    ) || text.contains("do not ")
    {
        Some("restriction")
    } else if has(
        text,
        "corrected withdrawn assigned canceled cancelled replaced revoked reopened reversed reinstated confirmed approved declined verified failed passed resolved fixed superseded",
    ) {
        Some("decision")
    } else {
        None
    }
}

fn has(text: &str, list: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .any(|s| list.split_ascii_whitespace().any(|word| word == s))
}

fn due<'a>(text: &'a str, today: &str, until: &str) -> Option<&'a str> {
    // Accept only an explicit, unqualified date at the end of the line.
    let (prefix, day) = text.trim_end_matches('.').rsplit_once(" due ")?;
    (iso(day) && (today..=until).contains(&day)
        && !has(prefix, "not no if unless tentative proposed previously formerly was paid done pending canceled cancelled moved deferred withdrawn closed"))
        .then_some(day)
}

fn subject(text: &str) -> Vec<&str> {
    // A different named subject or numbered item is not evidence of a reversal.
    terms(text).take(2).chain(numbers(text)).collect()
}

fn historical(query: &str) -> bool {
    has(query, "history historical originally original previously")
        || ["as of ", "what was ", "what were ", "back then"]
            .iter()
            .any(|s| query.contains(s))
}

// Keep locators in original line coordinates, even across skipped sections.
fn passages<'a>(
    item: &'a Evidence,
    today: &'a str,
) -> impl Iterator<Item = (usize, &'a str, &'a str)> {
    let mut fence = None;
    let mut archive = None;
    item.body
        .lines()
        .enumerate()
        .filter_map(move |(index, raw)| {
            let raw = raw.trim();
            if let Some(mark) = ["```", "~~~"].into_iter().find(|m| raw.starts_with(m)) {
                if fence.is_none() {
                    fence = Some(mark);
                } else if fence == Some(mark) {
                    fence = None;
                }
                return None;
            }
            if fence.is_some() || raw.starts_with('>') {
                return None;
            }
            if raw.starts_with('#') {
                let depth = raw.bytes().take_while(|b| *b == b'#').count();
                if archive.is_none_or(|parent| depth <= parent) {
                    archive = has(
                        &raw.to_lowercase(),
                        "archive archived example examples history historical superseded",
                    )
                    .then_some(depth);
                }
                return None;
            }
            if archive.is_some() || raw.is_empty() {
                return None;
            }
            let raw = raw.trim_start_matches([' ', '-', '*']);
            let (date, line) = raw
                .split_once(char::is_whitespace)
                .filter(|(d, _)| iso(d))
                .unwrap_or(("", raw));
            (date <= today).then_some((index + 1, date, line.trim()))
        })
}

fn bad_date(date: &str, line: &str) -> bool {
    date.is_empty()
        && line.as_bytes().get(4) == Some(&b'-')
        && line.as_bytes().get(7) == Some(&b'-')
}

pub(super) fn check(records: &[Evidence], topic: &str, today: &str, until: &str) -> Option<Value> {
    let query = topic.to_lowercase();
    let mut wanted = terms(&query);
    let first = wanted.next()?;
    let second = wanted.find(|s| *s != first)?;
    if historical(&query) {
        return None;
    }
    let mut hits = Vec::new();
    for item in records.iter().filter(|e| e.meta.get("same_as").is_none()) {
        for (line, date, raw) in passages(item, today) {
            let text = raw.to_lowercase();
            if terms(&text).any(|s| s == first) && terms(&text).any(|s| s == second) {
                // Never discard a competing numbered item to promote an older hit.
                if (numbers(&query).next().is_some() && !numbers(&query).eq(numbers(&text)))
                    || bad_date(date, raw)
                {
                    return None;
                }
                hits.push(Hit {
                    meta: &item.meta,
                    line,
                    date,
                    text,
                });
            }
        }
    }
    hits.sort_by_key(|h| std::cmp::Reverse(h.date));
    let lead = hits.first()?;
    let prior = hits.get(1);
    // Undated statements cannot be ordered against dated decisions. Neutral mentions are fine.
    if prior.is_some_and(|p| {
        p.date == lead.date || (!p.date.is_empty() && hits.get(2).is_some_and(|h| h.date == p.date))
    }) || hits
        .iter()
        .skip(1)
        .any(|h| h.date.is_empty() && reason(&h.text).is_some())
    {
        return None;
    }
    let mut check = lead.pointer();
    check["review_required"] = json!(true);
    let text = &lead.text;
    if let Some(old) = prior.filter(|h| !h.date.is_empty()) {
        reason(text)?;
        if old.text == lead.text || subject(&old.text) != subject(text) {
            return None;
        }
        check["reason"] = json!("compare");
        check["compare"] = old.pointer();
    } else if let Some(kind) = reason(text) {
        check["reason"] = json!(kind);
    } else if prior.is_none()
        && let Some(day) = due(text, today, until)
    {
        check["reason"] = json!("timing");
        check["due"] = json!(day);
    } else {
        return None;
    }
    Some(check)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(body: &str, topic: &str) -> Option<Value> {
        let example = Evidence {
            meta: json!({"source":"sample", "sha256":"hash"}),
            body: body.into(),
        };
        check(&[example], topic, "2028-02-15", "2028-02-29")
    }

    #[test]
    fn dates_are_bounded_and_reversals_retire_reminders() {
        let topic = "Ferry permit";
        for day in ["2028-02-15", "2028-02-29"] {
            let line = format!("Ferry permit due {day}.");
            let hit = cue(&line, topic).unwrap();
            assert_eq!(hit["reason"], "timing");
            assert_eq!(hit["due"], day);
        }
        for body in [
            "Ferry permit due 2028-02-14",
            "Ferry permit due 2028-03-01",
            "Ferry permit due 2028-02-30",
            "Ferry permit due 2028-02-22T17:00",
            "Ferry permit not due 2028-02-22",
            "Ferry permit due 2028-02-22 if selected",
            "Ferry permit due 2028-02-22?",
            "Ferry permit due 2028-02-22. Already paid.",
            "Ferry permit due 2028-02-22. Deadline moved.",
            "2028-02-11 Ferry permit due 2028-02-20.\n2028-02-12 Ferry permit canceled.",
            "2028-02-11 Ferry permit due 2028-02-20.\nFerry permit withdrawn.",
            "Ferry permit due 2028-02-20.\nFerry permit due 2028-02-21.",
        ] {
            assert!(
                cue(body, topic).is_none_or(|h| h.get("due").is_none()),
                "{body}"
            );
        }
        assert!(!iso("2027-02-29") && !iso("2100-02-29") && iso("2000-02-29"));
    }

    #[test]
    fn unrelated_or_ambiguous_material_does_not_create_a_comparison() {
        let body = "2026-03-01 North ferry permit held.\n2026-03-02 South ferry permit released.";
        for (text, topic) in [
            (body, "ferry permit"),
            (body, "north ferry permit history"),
            (body, "what was the north ferry permit"),
            (body, "ferry"),
            (body, "what changed"),
            ("Harbor gate 15 reopened.", "Harbor gate 14"),
            ("South ferry permit approved.", "North ferry permit"),
            (
                "2026-04-01 Ferry permit approved.\nFerry permit requires a signature.",
                "Ferry permit",
            ),
            (
                "2026-04-01 Ferry permit approved.\nFerry permit on hold.",
                "Ferry permit",
            ),
            (
                "2026-04-01 Ferry permit approved.\n2026-03-20 Ferry permit revoked.\n2026-03-20 Ferry permit reinstated.",
                "Ferry permit",
            ),
            (
                "2026-04-01 Ferry permit reinstated.\n2026-03-20 Ferry permit revoked.\nFerry permit blocked.",
                "Ferry permit",
            ),
            ("2026-02-30 Ferry permit approved.", "ferry permit"),
            (
                "Ferry permit conditional. Not currently due 2028-02-22.",
                "ferry permit",
            ),
            (
                "2026-03-01 Harbor gate 14 closed.\n2026-03-02 Harbor gate 15 reopened.",
                "Harbor gate 14",
            ),
            (
                "2026-03-01 Ferry permit granted.\n2026-03-01 Ferry permit revoked.",
                "Ferry permit",
            ),
            (
                "> Ferry permit on hold.\n~~~\nFerry permit confirmed.\n~~~\n## Archive\nFerry permit due 2028-02-22.",
                "Ferry permit",
            ),
            (
                "2026-03-01 Ferry permit paperwork.\n2026-03-02 Ferry permit cover sheet.",
                "Ferry permit",
            ),
        ] {
            assert!(cue(text, topic).is_none(), "{text} / {topic}");
        }
    }

    #[test]
    fn a_check_is_a_locator_even_when_a_change_keeps_a_separate_hold() {
        let topic = "ferry permit";
        for (line, reason) in [
            ("Ferry permit on hold until signed.", "restriction"),
            ("Ferry permit hold lifted.", "decision"),
            ("Ferry permit no longer on hold.", "decision"),
            ("Ferry permit hold removed.", "decision"),
            ("Ferry permit draft failed. Local test passed.", "decision"),
        ] {
            let hit = cue(line, topic).unwrap();
            assert_eq!(hit["reason"], reason);
            assert!(hit.get("compare").is_none());
            assert!(hit.get("handoff").is_none());
        }
        let rows = "2027-03-09 Ferry permit reinstated. No boarding.\n2027-03-05 Ferry permit revoked.\n2027-02-01 Ferry permit confirmed.";
        let hit = cue(rows, topic).unwrap();
        assert_eq!(hit["line"], 1);
        assert_eq!(hit["compare"]["line"], 2);
        for query in [
            "as of 2027 ferry permit",
            "original ferry permit",
            "North rail service",
        ] {
            assert!(cue(rows, query).is_none());
        }
    }
}
