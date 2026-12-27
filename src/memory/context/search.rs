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

pub(super) struct Query<'a> {
    keys: Vec<&'a str>,
    exact: Vec<&'a str>,
}

impl<'a> Query<'a> {
    pub(super) fn new(text: &'a str, folded: &'a str) -> Option<Self> {
        if historical(text) || !text.matches('"').count().is_multiple_of(2) {
            return None;
        }
        let mut keys: Vec<_> = terms(folded).collect();
        keys.sort_unstable();
        keys.dedup();
        let exact = words(text)
            .filter(|w| w.chars().any(char::is_numeric) || has(w,
                "no never not without except unless before after if only until under over at least most \
                 north south east west kg mg km lb cm mm ml usd eur gb mb ms"))
            .collect();
        (keys.len() >= 2).then_some(Self { keys, exact })
    }

    pub(super) fn matches(&self, text: &str, folded: &str, input: &str) -> bool {
        self.keys.iter().all(|key| terms(folded).any(|w| w == *key))
            && self.preserves_literals(text, input)
    }

    pub(super) fn preserves_literals(&self, text: &str, input: &str) -> bool {
        self.exact.iter().all(|key| words(text).any(|w| w == *key))
            && input.split('"').skip(1).step_by(2).all(|label| {
                let word = |c: char| c.is_alphanumeric() || c == '_';
                !label.is_empty()
                    && text.match_indices(label).any(|(i, _)| {
                        (!label.starts_with(word) || !text[..i].ends_with(word))
                            && (!label.ends_with(word)
                                || !text[i + label.len()..].starts_with(word))
                    })
            })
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
    let products = Products::from_topic(topic);
    let topic_keys = products.fold(&input);
    let alternate_keys = products.fold(&other);
    let Some(direct) = Query::new(&input, &topic_keys) else {
        return json!({"state":"no_match","leads":[]});
    };
    // A rewording can change vocabulary, never a literal, identifier or condition.
    let assisted = Query::new(&other, &alternate_keys).filter(|q| {
        q.exact == direct.exact
            && q.keys.iter().any(|w| direct.keys.contains(w))
            && words(topic)
                .filter(|w| w.chars().any(char::is_uppercase))
                .all(|w| words(&alternate_keys).any(|o| o == w.to_lowercase()))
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
        for (line, date, raw) in passages(&item.body, today) {
            if bad_date(date, raw) {
                continue;
            }
            let text = products.visible(raw, true).to_lowercase();
            let prose = if products.0.is_empty() {
                std::borrow::Cow::Borrowed(text.as_str())
            } else {
                std::borrow::Cow::Owned(products.visible(raw, false).to_lowercase())
            };
            let kind = reason(&prose);
            if kind == Some("restriction") {
                holds = [Some(line), holds[0]];
            }
            let folded = products.fold(&text);
            if !products.present(&folded) {
                continue;
            }
            let via = !direct.matches(&text, &folded, &input);
            if via
                && !assisted
                    .as_ref()
                    .is_some_and(|q| q.matches(&text, &folded, &other))
            {
                continue;
            }
            // Within one original, prefer amendments to repeated subject words.
            // On a date tie the later marked statement is worth checking first.
            let marked = kind.is_some() || has(&prose, "correction amendment instead");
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
    fn compound_filename_and_spaced_hold_share_one_subject() {
        let text =
            "Saved `copperleaf-proof.md`.\nCopper Leaf printing is on hold.\nSaved `old-hold.md`.";
        let found = find(text, "CopperLeaf proof", "CopperLeaf draft");
        let lead = &found["leads"][0];
        assert_eq!(lead["line"], 1);
        assert_eq!(lead["assisted"], false);
        assert_eq!(lead["restriction"]["line"], 2);
        let found = find(
            "Copper Leaf sample approved.",
            "CopperLeaf proof",
            "copper leaf sample",
        );
        assert_eq!(found["leads"][0]["assisted"], true);
        let found = find("Copper Leaf proof ready.", "CopperLeaf proof", "");
        assert_eq!(found["leads"][0]["line"], 1);
    }

    #[test]
    fn compound_is_one_whole_term_and_never_relaxes_constraints() {
        for (text, topic, other) in [
            (
                "Copper https://example.org Leaf proof approved.",
                "CopperLeaf proof",
                "",
            ),
            (
                "Copper `unrelated` Leaf proof approved.",
                "CopperLeaf proof",
                "",
            ),
            ("Copper Leaf ready.", "CopperLeaf leaf", ""),
            ("Copper Leaf ready.", "CopperLeaf", ""),
            ("Copper Leaf proof.", "CopperLeafs proof", ""),
            ("CopperLeafs proof.", "CopperLeaf proof", ""),
            ("Copper Leaf proof.", "\"CopperLeaf\" proof", ""),
            ("Leaf proof.", "CopperLeaf draft", "leaf proof"),
            ("CopperLeaf proof.", "CopperLeaf draft", "CopperLine proof"),
            ("Copper Leaf proof 15 kg.", "CopperLeaf proof 14 kg", ""),
            (
                "Copper Leaf proof.",
                "CopperLeaf draft only",
                "copper leaf proof",
            ),
            ("Copper and Leaf proof.", "CopperLeaf proof", ""),
            ("Leaf Copper proof.", "CopperLeaf proof", ""),
            ("CopperLeafPro proof.", "CopperLeaf proof", ""),
            ("[file](copperleaf-proof.md)", "CopperLeaf proof", ""),
            (
                "https://example.org/copperleaf-proof.md",
                "CopperLeaf proof",
                "",
            ),
            ("`copperleaf-proof()`", "CopperLeaf proof", ""),
        ] {
            assert_eq!(
                find(text, topic, other)["state"],
                "no_match",
                "{text} {topic}"
            );
        }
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
