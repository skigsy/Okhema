// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Rank only the originals already verified by pickup. No index or query expansion.
use super::*;
use std::cmp::Reverse;

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && !"-+._%:−".contains(c))
        .map(|w| w.trim_end_matches(['.', ':']))
        .filter(|w| !w.is_empty())
}

struct Query<'a> {
    keys: Vec<&'a str>,
    exact: Vec<&'a str>,
}

impl<'a> Query<'a> {
    fn new(text: &'a str) -> Option<Self> {
        if historical(text) || !text.matches('"').count().is_multiple_of(2) {
            return None;
        }
        let mut keys: Vec<_> = terms(text).collect();
        keys.sort_unstable();
        keys.dedup();
        let exact = words(text)
            .filter(|w| w.chars().any(char::is_numeric) || has(w,
                "no never not without except unless before after if only until under over at least most \
                 north south east west kg mg km lb cm mm ml usd eur gb mb ms"))
            .collect();
        (keys.len() >= 2).then_some(Self { keys, exact })
    }

    fn matches(&self, text: &str, input: &str) -> bool {
        self.keys.iter().all(|key| terms(text).any(|w| w == *key))
            && self.exact.iter().all(|key| words(text).any(|w| w == *key))
            && input
                .split('"')
                .skip(1)
                .step_by(2)
                .all(|label| text.contains(label))
    }
}

pub(in crate::memory) fn search(
    records: &[Evidence],
    topic: &str,
    alternate: &str,
    today: &str,
) -> Value {
    let input = topic.to_lowercase();
    let other = alternate.to_lowercase();
    let Some(direct) = Query::new(&input) else {
        return json!({"state":"no_match","leads":[]});
    };
    // A rewording can change vocabulary, never a literal, identifier or condition.
    let assisted = Query::new(&other).filter(|q| {
        q.exact == direct.exact
            && q.keys.iter().any(|w| direct.keys.contains(w))
            && words(topic)
                .filter(|w| w.chars().any(char::is_uppercase))
                .all(|w| words(&other).any(|o| o == w.to_lowercase()))
            && input
                .split('"')
                .skip(1)
                .step_by(2)
                .eq(other.split('"').skip(1).step_by(2))
    });

    let mut ranked = Vec::new();
    for item in records.iter().filter(|e| e.meta.get("same_as").is_none()) {
        let mut best = None;
        let mut holds = [None, None];
        for (line, date, raw) in passages(item, today) {
            if bad_date(date, raw) {
                continue;
            }
            let text = raw
                .split_whitespace()
                .filter(|w| !w.contains("://") && !w.starts_with('`'))
                .map(|w| w.split_once("](").map_or(w, |(label, _)| label))
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            let kind = reason(&text);
            if kind == Some("restriction") {
                holds = [Some(line), holds[0]];
            }
            let via = !direct.matches(&text, &input);
            if via && !assisted.as_ref().is_some_and(|q| q.matches(&text, &other)) {
                continue;
            }
            // Within one original, prefer amendments to repeated subject words.
            // On a date tie the later marked statement is worth checking first.
            let marked = kind.is_some() || has(&text, "correction amendment instead");
            let rank = (date, marked, line, !via);
            best = Some(best.map_or(rank, |prev| std::cmp::max(prev, rank)));
        }
        if let Some((date, marked, line, original)) = best {
            let pointer = |line: usize| json!({"source":item.meta["source"],"sha256":item.meta["sha256"],"line":line});
            let mut lead = pointer(line);
            lead["assisted"] = json!(!original);
            lead["review_required"] = json!(true);
            if let Some(hold) = holds.into_iter().flatten().find(|&n| n != line) {
                lead["restriction"] = pointer(hold);
            }
            ranked.push((Reverse((original, holds[0].is_some(), marked, date)), lead));
        }
    }
    ranked.sort_by_key(|(rank, _)| *rank);
    let leads: Vec<_> = ranked.into_iter().take(3).map(|(_, lead)| lead).collect();
    json!({"state":if leads.is_empty() {"no_match"} else {"review"}, "leads":leads})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn find(text: &str, topic: &str, other: &str) -> Value {
        let sample = Evidence {
            meta: json!({"source":"test","sha256":"one"}),
            body: text.into(),
        };
        search(&[sample], topic, other, "2026-04-10")
    }

    #[test]
    fn alternate_keeps_identifiers_labels_and_conditions() {
        for (text, topic, alt) in [
            (
                "Paper labels 15 kg.",
                "waterproof labels 14 kg",
                "paper labels 15 kg",
            ),
            (
                "Paper labels 14 lb.",
                "waterproof labels 14 kg",
                "paper labels 14 kg",
            ),
            (
                "Paper labels 114 kg.",
                "waterproof labels 14 kg",
                "paper labels 14 kg",
            ),
            (
                "Paper labels 14.5 kg.",
                "waterproof labels 14 kg",
                "paper labels 14 kg",
            ),
            ("Maple permit failed.", "Birch permit", "Maple permit"),
            (
                "South harbor closure.",
                "north harbor gate",
                "south harbor closure",
            ),
            (
                "Restart printing.",
                "do not restart printer",
                "restart printing",
            ),
            (
                "Blue foil paper labels.",
                "waterproof labels \"blue tag\"",
                "paper labels \"blue foil\"",
            ),
            (
                "Waterproof labels.",
                "waterproof labels history",
                "paper labels",
            ),
            (
                "Missing. https://example.org/paper/labels",
                "waterproof labels",
                "paper labels",
            ),
        ] {
            assert_eq!(find(text, topic, alt)["state"], "no_match", "{text}");
        }
    }

    #[test]
    fn current_correction_and_independent_hold_survive_skipped_sections() {
        let text = "2026-03-01 Waterproof labels approved.\n2026-03-02 Paper labels revoked.\nHold printing.\n2026-04-11 Waterproof labels approved.\n## Archive\n### Earlier\nWaterproof labels passed.";
        let found = find(text, "waterproof labels", "paper labels");
        assert_eq!(found["leads"][0]["line"], 2);
        assert_eq!(found["leads"][0]["restriction"]["line"], 3);
        assert_eq!(found["leads"][0]["assisted"], true);
    }
    #[test]
    fn second_wording_never_discards_a_sign_or_condition() {
        for (query, other, line) in [
            (
                "waterproof labels -14 kg",
                "paper labels 14 kg",
                "Paper labels 14 kg.",
            ),
            (
                "waterproof labels -14 kg",
                "paper labels -14 kg",
                "Paper labels 14 kg.",
            ),
            (
                "waterproof labels only if signed",
                "paper labels",
                "Paper labels approved.",
            ),
            (
                "waterproof labels before 12:30",
                "paper labels before 12:30",
                "Paper labels before 30:12.",
            ),
        ] {
            assert_eq!(find(line, query, other)["state"], "no_match", "{query}");
        }
    }

    #[test]
    fn newer_corrections_win_and_matching_holds_do_not_hide_other_holds() {
        for date in ["", "2026-03-02 "] {
            for body in [
                format!(
                    "{date}Waterproof labels approved.\n{date}Correction: Paper labels revoked.\nHold printing."
                ),
                format!("{date}Hold printing.\n{date}Paper labels blocked."),
            ] {
                let found = find(&body, "waterproof labels", "paper labels");
                let lead = &found["leads"][0];
                assert_eq!(lead["line"], 2, "{body}");
                let hold = if body.lines().count() == 2 { 1 } else { 3 };
                assert_eq!(lead["restriction"]["line"], hold, "{body}");
            }
        }
    }
}
