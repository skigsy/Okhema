// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Navigation within one already verified guide. Never resolve a link or interpret an instruction.
use std::borrow::Cow;
use std::collections::BTreeMap;

fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric() && !"-+._/%#−'".contains(c))
        .map(|w| w.trim_end_matches('.'))
        .filter(|w| w.chars().any(char::is_alphanumeric))
}

fn constrained(w: &str) -> bool {
    w.chars().any(|c| c.is_numeric() || "-+_./#%".contains(c))
}

fn key(w: &str) -> &str {
    w.strip_suffix('s')
        .filter(|base| base.len() >= 4 && !base.ends_with(['s', 'u', 'i']) && !constrained(w))
        .unwrap_or(w)
}

fn named(word: &str) -> bool {
    (word.len() >= 2 && word.bytes().all(|b| b.is_ascii_uppercase()))
        || word
            .as_bytes()
            .windows(2)
            .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase())
}

fn opposite(word: &str) -> Option<&'static str> {
    Some(match word {
        "north" => "south",
        "south" => "north",
        "east" => "west",
        "west" => "east",
        _ => return None,
    })
}

// Keep prose around citations. Destinations and link text cannot supply a
// subject or a decision. Decline a broken link rather than guess its extent.
fn prose(line: &str) -> Option<Cow<'_, str>> {
    if !line.contains("](") && !line.contains("://") {
        return Some(Cow::Borrowed(line));
    }
    let mut rest = line;
    let mut visible = String::with_capacity(line.len());
    while let Some((before, after)) = rest.split_once("](") {
        let (prefix, _) = before.rsplit_once('[')?;
        visible.push_str(prefix);
        visible.push(' ');
        let mut depth = 1u32;
        let mut escape = false;
        let end = after.char_indices().find_map(|(pos, ch)| {
            if escape {
                escape = false;
            } else {
                match ch {
                    '\\' => escape = true,
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
            }
            (depth == 0).then_some(pos + 1)
        })?;
        rest = &after[end..];
    }
    visible.push_str(rest);
    Some(Cow::Owned(
        visible
            .split_whitespace()
            .filter(|s| !s.contains("://"))
            .collect::<Vec<_>>()
            .join(" "),
    ))
}

// Ignore list and date prefixes only when checking for a competing identifier.
// A quantity or code in the decision still prevents borrowing the heading.
fn decision(mut s: &str) -> &str {
    let digits = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    for _ in 0..2 {
        let Some((token, tail)) = s.split_once(char::is_whitespace) else {
            break;
        };
        let date = token.trim_matches(['[', ']', ':']);
        let iso = date.len() == 10
            && date.as_bytes()[4] == b'-'
            && date.as_bytes()[7] == b'-'
            && date.split('-').all(digits);
        let ordinal = token.strip_suffix(['.', ')']).is_some_and(digits);
        if !(iso || ordinal || matches!(token, "-" | "*" | "+")) {
            break;
        }
        s = tail.trim_start();
    }
    s
}

fn label(word: &str) -> bool {
    matches!(
        word,
        "hold"
            | "exception"
            | "restriction"
            | "correction"
            | "update"
            | "updated"
            | "instead"
            | "stop"
    )
}

fn refers_to_previous(line: &str) -> bool {
    let mut tokens = words(line);
    let mut first = tokens.next();
    if first.is_some_and(label) {
        first = tokens.next();
    }
    matches!(first, Some("this" | "it" | "those" | "these"))
        && matches!(
            tokens.next(),
            Some(
                "is" | "are"
                    | "was"
                    | "were"
                    | "needs"
                    | "need"
                    | "requires"
                    | "require"
                    | "remains"
                    | "remain"
                    | "must"
                    | "may"
                    | "cannot"
                    | "can"
                    | "will"
                    | "should"
                    | "has"
                    | "have"
                    | "does"
                    | "do"
            )
        )
}

// A marker alone doesn't make a separate sentence about the heading.
// Accept a short qualification or instruction without its own named subject.
fn qualifies_heading(line: &str) -> bool {
    let mut tokens = words(line);
    if !tokens.next().is_some_and(label) {
        return false;
    }
    match tokens.next() {
        None
        | Some(
            "until" | "unless" | "pending" | "under" | "await" | "awaiting" | "wait" | "ask"
            | "check" | "stop" | "do" | "never" | "no" | "only" | "except" | "requires",
        ) => true,
        _ => matches!(
            tokens.next(),
            Some("must" | "stay" | "stays" | "remain" | "remains")
        ),
    }
}

struct Query<'a> {
    terms: BTreeMap<&'a str, u32>,
    required: u32,
    subjects: u32,
    identifier: bool,
    numbered: bool,
    allow_reference: bool,
    phrases: Vec<&'a str>,
    measures: Vec<(&'a str, &'a str)>,
}

impl<'a> Query<'a> {
    fn parse(q: &'a str, original: &str) -> Option<Self> {
        const SKIP: &str = "a about an am and are as at be been both by can could current currently did do does for from get had has have how into is it its latest may me more my need new next now of on or our please project should still tell that the their these this to use want was we were what when where which who why will with work would you your changed change changes status update updates";
        const EXACT: &str = "no not never cannot without except unless before after if only until under over least most north south east west kg mg km lb cm mm ml usd eur gb mb ms";
        if !q.matches('"').count().is_multiple_of(2) {
            return None;
        }
        let phrases: Vec<_> = q.split('"').skip(1).step_by(2).collect();
        if phrases.iter().any(|s| s.trim().is_empty()) {
            return None;
        }
        let mut query = Self {
            terms: BTreeMap::new(),
            required: 0,
            subjects: 0,
            identifier: false,
            numbered: false,
            allow_reference: phrases.is_empty(),
            phrases,
            measures: words(q)
                .zip(words(q).skip(1))
                .filter(|(n, u)| {
                    n.chars().any(char::is_numeric)
                        && matches!(
                            *u,
                            "kg" | "g"
                                | "mg"
                                | "km"
                                | "lb"
                                | "oz"
                                | "ft"
                                | "cm"
                                | "mm"
                                | "ml"
                                | "usd"
                                | "eur"
                                | "gb"
                                | "mb"
                                | "ms"
                                | "hours"
                                | "minutes"
                                | "days"
                        )
                })
                .collect(),
        };
        for word in words(q) {
            if SKIP.split_ascii_whitespace().any(|w| w == word) {
                continue;
            }
            // Each distinct term votes once. Decline long, diffuse requests.
            let bit = 1u32.checked_shl(query.terms.len() as u32)?;
            let bit = *query.terms.entry(key(word)).or_insert(bit);
            if constrained(word) {
                query.required |= bit;
                query.allow_reference &= word.starts_with(char::is_alphabetic);
                if word.chars().any(char::is_numeric) {
                    query.numbered = true;
                }
                if word.chars().any(char::is_alphabetic) {
                    query.identifier = true;
                    query.subjects |= bit;
                }
            } else if word.ends_with("n't") || EXACT.split_ascii_whitespace().any(|w| w == word) {
                query.required |= bit;
                query.allow_reference = false;
                if matches!(word, "north" | "south" | "east" | "west") {
                    query.subjects |= bit;
                }
            } else if word.len() >= 3 {
                query.subjects |= bit;
            }
        }
        // A mixed-case product name is an anchor even without punctuation or digits.
        for word in words(original) {
            let lower = word.to_lowercase();
            if named(word)
                && let Some(&bit) = query.terms.get(key(&lower))
            {
                query.required |= bit;
                query.subjects |= bit;
                query.phrases.push(words(q).find(|w| *w == lower)?);
            }
        }
        Some(query)
    }

    fn matches(&self, bits: u32, line: &str, heading: &str, marked: bool) -> bool {
        if bits & self.required != self.required {
            return false;
        }
        let hits = (bits & self.subjects).count_ones();
        let specific = self.identifier || !self.phrases.is_empty();
        let enough =
            (hits >= 2 || specific || self.numbered) && hits * 2 > self.subjects.count_ones();
        if !(enough || specific && marked) {
            return false;
        }
        let inside = |c: char| c.is_alphanumeric() || "_-".contains(c);
        if !self.measures.iter().all(|pair| {
            let has_pair = |s: &str| words(s).zip(words(s).skip(1)).any(|p| &p == pair);
            has_pair(line)
                || (!heading.is_empty() && !words(line).any(|w| w == pair.0) && has_pair(heading))
        }) {
            return false;
        }
        self.phrases.iter().all(|phrase| {
            [line, heading].into_iter().any(|s| {
                s.match_indices(phrase).any(|(start, _)| {
                    !s[..start].ends_with(inside) && !s[start + phrase.len()..].starts_with(inside)
                })
            })
        })
    }
}

pub(super) fn leads(body: &str, topic: &str, literal: Option<usize>) -> Vec<usize> {
    if topic.chars().nth(256).is_some() {
        return vec![];
    }
    let q = topic
        .to_lowercase()
        .replace(['“', '”', '`'], "\"")
        .replace('’', "'");
    let Some(query) = Query::parse(&q, topic) else {
        return vec![];
    };
    if query.subjects == 0
        || (query.subjects.count_ones() == 1
            && !query.numbered
            && !query.identifier
            && query.phrases.is_empty())
    {
        return vec![];
    }
    let mut fence = None;
    let mut archive = None;
    let mut comment = false;
    let mut heading = 0;
    let mut heading_text = String::new();
    let mut latest_change = None;
    let mut original = None;
    let mut previous = false;
    let mut best = Vec::with_capacity(5);
    let mut reserved = None;
    for (index, raw) in body.lines().enumerate() {
        let number = index + 1;
        let adjacent = std::mem::take(&mut previous);
        let raw = raw.trim();
        if !comment && let Some(mark @ ('`' | '~')) = raw.chars().next() {
            let width = raw.chars().take_while(|&c| c == mark).count();
            if width >= 3 {
                match fence {
                    None => fence = Some((mark, width)),
                    Some((ch, n)) if mark == ch && width >= n && raw.len() == width => fence = None,
                    _ => {}
                }
                continue;
            }
        }
        if fence.is_some() || raw.is_empty() || raw.starts_with('>') {
            continue;
        }
        if comment || raw.contains("<!--") {
            comment = raw.rfind("<!--") >= raw.rfind("-->");
            continue;
        }
        let depth = raw.bytes().take_while(|b| *b == b'#').count();
        let title = (1..=6).contains(&depth) && raw[depth..].starts_with(' ');
        if title {
            heading = 0;
            heading_text.clear();
            if archive.is_none_or(|n| depth <= n) {
                archive = words(raw)
                    .any(|w| {
                        matches!(
                            w.to_ascii_lowercase().as_str(),
                            "archive" | "archived" | "example" | "examples" | "superseded"
                        )
                    })
                    .then_some(depth);
            }
        }
        if archive.is_some() || raw.len() > 8192 {
            continue;
        }
        let Some(visible) = prose(raw) else { continue };
        let text = visible.to_lowercase().replace('’', "'");
        let mut bits = 0;
        let mut changed = false;
        let mut caution = false;
        let decision = decision(&text);
        for w in words(&text) {
            caution |= matches!(
                w,
                "hold" | "held" | "blocked" | "paused" | "stop" | "never" | "not"
            );
            caution |= matches!(
                w,
                "exception" | "except" | "unless" | "restriction" | "withdrawn" | "revoked"
            );
            changed |= matches!(
                w,
                "correction" | "corrected" | "instead" | "updated" | "changed"
            );
            changed |= matches!(
                w,
                "replaced" | "supersedes" | "reversed" | "cancelled" | "canceled"
            );
            if let Some(bit) = query.terms.get(key(w)) {
                bits |= bit;
            }
        }
        let marked = changed || caution;
        let direct = query.matches(bits, &text, "", marked);
        let conflict = || {
            words(decision).any(|w| {
                (constrained(w) && !query.terms.contains_key(key(w)))
                    || opposite(w).is_some_and(|other| query.terms.contains_key(other))
            }) || words(&visible).filter(|w| named(w)).any(|w| {
                let lower = w.to_lowercase();
                !label(&lower) && !query.terms.contains_key(key(&lower))
            })
        };
        let reference = marked && refers_to_previous(decision);
        let scoped = !direct
            && !reference
            && heading != 0
            && (bits & query.subjects != 0 || marked && qualifies_heading(decision))
            && !conflict()
            && query.matches(bits | heading, &text, &heading_text, marked);
        if title {
            heading = bits;
            heading_text.push_str(&text);
        }
        // Explicit references need one adjacent subject. They cannot chain
        // or fall back to a heading across a different decision.
        previous = (direct || scoped) && query.allow_reference && !conflict();
        let linked = adjacent && !title && reference && !conflict();
        if literal == Some(number) {
            reserved = Some(raw);
        }
        if !(direct || scoped || linked) {
            continue;
        }
        let hits = (bits & query.subjects).count_ones();
        let full = bits & query.subjects == query.subjects;
        let rank = (caution, full, marked, hits, number);
        if original.is_none() && direct && full && !marked && !title {
            original = Some((rank, raw));
        }
        if reserved.is_some_and(|s| raw.eq_ignore_ascii_case(s)) {
            continue;
        }
        if changed {
            latest_change = Some((rank, raw));
        }
        best.retain(|&(_, text)| !raw.eq_ignore_ascii_case(text));
        best.push((rank, raw));
        best.sort_unstable_by_key(|&(rank, _)| std::cmp::Reverse(rank));
        best.truncate(4);
    }
    // Keep both sides of a possible change even when repeated holds fill
    // the budget. The raw substring pointer, if any, has a separate slot.
    if let Some(change) = latest_change {
        let before = original.filter(|&(rank, _)| Some(rank.4) != literal && rank.4 < change.0.4);
        for item in [Some(change), before].into_iter().flatten() {
            if best
                .iter()
                .any(|&(_, text)| item.1.eq_ignore_ascii_case(text))
            {
                continue;
            }
            if best.len() == 4
                && let Some(i) = best
                    .iter()
                    .rposition(|&(_, text)| !change.1.eq_ignore_ascii_case(text))
            {
                best.remove(i);
            }
            best.push(item);
        }
    }
    best.into_iter().map(|(rank, _)| rank.4).collect()
}

#[cfg(test)]
mod tests {
    use super::leads;

    #[test]
    fn a_correction_and_its_original_survive_repeated_holds() {
        let body = "Release of the badges is scheduled.\nBadges release held Monday.\nBadges release held Tuesday.\nBadges release held Wednesday.\nBadges release held Thursday.\nCorrection: release of badges moved to Friday.";
        let lines = leads(body, "What changed for the badges release?", None);
        assert_eq!(lines.len(), 4);
        assert!(lines.contains(&1) && lines.contains(&6));
        assert!(lines.contains(&4) && lines.contains(&5));
    }

    #[test]
    fn a_live_literal_already_preserves_the_original() {
        let body = "Badge printing scheduled.\nBadge printing discussed.\nBadge printing held Monday.\nBadge printing held Tuesday.\nBadge printing held Wednesday.\nCorrection: badge printing rescheduled.";
        assert_eq!(leads(body, "badge printing", Some(1)), [5, 4, 3, 6]);
    }

    #[test]
    fn a_local_conflict_interrupts_a_heading_reference() {
        let body = "## US badge printing\nHold: UK badge printing.\nHold: this needs approval.\nException: it must wait.";
        assert!(leads(body, "US badge printing", Some(1)).is_empty());
        let body = "## Crate RC-74\nHold: this needs approval.\nException: it must wait.";
        assert_eq!(leads(body, "RC-74", Some(1)), [2]);
    }

    #[test]
    fn headings_cannot_override_local_acronyms_or_measurements() {
        let body = "## US badge printing\nHold: UK badge printing.\nHOLD: await approval.\nException: badge printing for EU shops.";
        assert_eq!(leads(body, "US badge printing", Some(1)), [3]);
        let body = "## Pier load 12 kg\nHold: pier load 12 lb.\nHold: pier load 12 kg.\nHold: use 12 lb.\nHold: await inspection.";
        assert_eq!(leads(body, "pier load 12 kg", Some(1)), [3, 5]);
    }

    #[test]
    fn a_heading_is_not_the_subject_of_every_hold() {
        let body = "## Badge printing\nHold: server upgrades are blocked.\nException: parking passes are unrestricted.\n2026-06-12 Hold: await approval.\nHold: this needs a signature.\nPrinting is on hold.\nThe coffee machine is on hold.";
        assert_eq!(leads(body, "badge printing", Some(1)), [6, 5, 4]);
    }

    #[test]
    fn an_exact_identifier_can_support_one_unambiguous_reference() {
        let text = "Crate RC-74 shipment.\nHold: this needs approval.\nCorrection: it must wait.\nRC-74 and RC-75 moved.\nHold: this needs clearance.\nRC-74 departed.\nHold: it is now with RC-75.";
        assert_eq!(leads(text, "RC-74", Some(1)), [2, 6, 4]);
        let short = "Crate RC-74.\nHold: this needs approval.";
        assert!(leads(short, "\"RC-74\"", Some(1)).is_empty());
        let denied = "Crate RC-74 not cleared.\nHold: this needs approval.";
        assert!(leads(denied, "RC-74 not cleared", Some(1)).is_empty());
        let measured = "Crate RC-74 12 kg.\nHold: this needs approval.";
        assert!(leads(measured, "RC-74 12 kg", Some(1)).is_empty());
    }

    #[test]
    fn keep_a_correction_even_if_many_holds_match() {
        let s = "Badge printing held Monday.\nBadge printing held Tuesday.\nBadge printing held Wednesday.\nBadge printing held Thursday.\nCorrection: badge printing approved Friday.";
        assert_eq!(
            leads(s, "What changed for badge printing?", None),
            [4, 3, 2, 5]
        );
    }

    #[test]
    fn headings_lend_context_to_dated_and_numbered_changes_only_with_compatible_ids() {
        let s = "## Ridge permits\n2026-06-11 Hold: contractors must wait.\n1. Hold: await inspection.\n2) Hold: ask the owner.\nHold: south gate 12 kg.\n3. Exception for R-77.";
        assert_eq!(leads(s, "ridge permits", Some(1)), [4, 3, 2]);
    }

    #[test]
    fn directions_do_not_bleed_between_sections() {
        let s = "## North gate\nHold: South gate closed.\nHold: under inspection.\n## South gate\nHold: access.";
        assert_eq!(leads(s, "north gate", Some(1)), [3]);
    }

    #[test]
    fn a_citation_does_not_hide_an_update_or_supply_the_topic() {
        let s = "Badge printing approved.\nCorrection: badge printing paused. [Proof](proof.md)\n[Badge printing](hold) only.\n[Proof](badge-printing)\nhttps://example.org/badge/printing\nBadge printing held. https://example.org/ref";
        assert_eq!(leads(s, "badge printing", Some(1)), [6, 2]);
        assert!(
            leads(
                "Hold [link](archive/badge printing)\nHold: <https://foo/n?badge=printing>",
                "badge printing",
                None
            )
            .is_empty()
        );
        assert!(leads("Badge [link](oops printing", "badge printing", None).is_empty());
    }

    #[test]
    fn heading_can_supply_a_product_name_for_a_marked_note() {
        let s = "## InkBarrel\nHold: stop printing.\n## InkBarrels\nHold: stop printing.\n## InkBottle\nHold: InkBottle printing.";
        assert_eq!(leads(s, "InkBarrel", Some(1)), [2]);
    }

    #[test]
    fn keep_numbers_and_units_together() {
        let s =
            "Pier load: 12 lb (5.4 kg).\nPier load: 12 kg.\nPier load: 12  kg.\nPier load: 120 kg.";
        assert_eq!(leads(s, "pier load 12 kg", None), [3, 2]);
    }

    #[test]
    fn acronyms_qualify_subjects_even_when_short() {
        let s = "UK badge printing is on hold.\nUS badge printing approved.\nUsage badge printing.";
        assert_eq!(leads(s, "US badge printing", None), [2]);
    }

    #[test]
    fn only_a_clear_pronoun_subject_can_reference_the_previous_line() {
        let s = "Badge printing approved.\nHold: server upgrades are blocked this week.\nBadge printing delayed.\nHold: this needs approval.\nBadge printing planned.\nCorrection: this week will be dry.";
        assert_eq!(leads(s, "badge printing", Some(1)), [4, 5, 3]);
    }

    #[test]
    fn question_intros_are_not_subjects() {
        assert!(
            leads(
                "Ask about packaging for birthday gifts.",
                "What changed about satellite packaging?",
                None
            )
            .is_empty()
        );
    }

    #[test]
    fn questions_rank_changes_above_mentions_and_keep_original_coordinates() {
        let body = "New charts need review.\r\n\r\nRail charts for the poster.\r\nRail tickets are sold.\r\nCorrection: the rail poster charts moved to Monday.\r\nHold: rail charts for this poster need approval.";
        assert_eq!(
            leads(body, "What changed for the rail poster charts?", None),
            [6, 5, 3]
        );
    }

    #[test]
    fn reserved_literal_still_anchors_a_scoped_exception() {
        let body = "## Ridge permits\nException: contractors must wait.\nHold: drafts stay inside.\n## Office hours\nHold: new schedule.";
        assert_eq!(leads(body, "ridge permits", Some(1)), [3, 2]);
    }

    #[test]
    fn an_explicit_reference_does_not_cross_a_gap_or_chain() {
        let body = "Valve testing starts.\nHold: this needs approval.\nException: this is ready.\n\nHold: it needs a key.";
        assert_eq!(leads(body, "valve testing", Some(1)), [2]);
    }

    #[test]
    fn exact_ids_can_link_a_later_hold_without_matching_a_neighbour() {
        let body = "Crate RC-74 shipment.\nShip RC-740 instead.\nRC-74 is on hold.\nRC-75 shipment is on hold.";
        assert_eq!(
            leads(body, "What changed for RC-74 crate shipment?", None),
            [3, 1]
        );
        assert_eq!(leads(body, "RC-74", Some(1)), [3]);
    }

    #[test]
    fn quantities_conditions_and_quoted_names_do_not_drift() {
        let body = "West pier can carry 12 kg.\nWest pier cannot carry 12 kg.\nWest pier must not carry 120 kg.\nWest pier must not carry 12 lb.\nWest upper pier must not carry 12 kg.\nWest pier must not carry 12 kg.";
        assert_eq!(
            leads(body, "Why must \"West pier\" not carry 12 kg?", None),
            [6]
        );
        assert!(leads(body, "Why must \"West pier not carry 12 kg?", None).is_empty());
        assert!(leads("Last stop lamp.", "\"stop lam\"", None).is_empty());
    }

    #[test]
    fn quantities_must_match_whole_tokens_and_negation_cannot_disappear() {
        let body = "Batch 91 ready.\nBatch 9 delayed.\nBatch -9 is ready.\nBatch 9.1 needs work.";
        assert_eq!(leads(body, "What changed for batch 9?", None), [2]);
        assert!(
            leads(
                "Load timber slabs.",
                "Why cannot we load timber slabs?",
                None
            )
            .is_empty()
        );
        assert_eq!(
            leads("South loading bay.\nNorth loading bay.", "north bay", None),
            [2]
        );
    }

    #[test]
    fn preserve_mixed_case_identifiers_and_bound_the_top_results() {
        let body = "InkBarrel badge release.\nInkBottle badge release.\nInkBarrel hold.\nInkBarrel corrected.\nInkBarrel withdrawn.\nInkBarrel changed.\nInkBarrel replaced.";
        assert_eq!(leads(body, "InkBarrel badge release", None), [5, 3, 1, 7]);
        assert!(leads("InkBottle badge release.", "InkBarrel badge release", None).is_empty());
        assert!(leads("InkBarrels badge release.", "InkBarrel badge release", None).is_empty());
    }

    #[test]
    fn markup_cannot_introduce_or_leak_matches() {
        let body = "## Examples\nStudio badges\n### Nested\nStudio badges\n## Current\n````\n```\nStudio badges\n````\n> Studio badges\n<!--\nStudio badges\n-->\n[More](studio/badges)\nStudio badges are printed.";
        assert_eq!(leads(body, "studio badges", None), [15]);
    }

    #[test]
    fn heading_context_never_overrides_a_conflicting_code() {
        let body = "## Line R-43\nHold: awaiting review.\nException for R-44.\n## Elsewhere\nHold: nothing leaves.";
        assert_eq!(leads(body, "line R-43", Some(1)), [2]);
    }

    #[test]
    fn abstains_on_weak_and_repeated_terms_and_stays_bounded() {
        for topic in [
            "",
            "what changed?",
            "shipping",
            "shipping shipping",
            "shipping boxes",
        ] {
            assert!(leads("Shipping shipping shipping", topic, None).is_empty());
        }
        let body = "Fog lamps are ready.\n".repeat(80) + "Hold: fog lamps need a check.";
        let lead = leads(&body, "fog lamps", Some(1));
        assert_eq!(lead.len(), 1);
        assert_eq!(lead[0], 81);
        assert!(!lead.contains(&1));
    }
}
