// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Observations over the documents in one read. Never persist or apply them.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

struct Choice {
    context: String,
    title: String,
    opposed: bool,
    alternatives: Option<(String, String)>,
}

// Require an explicit choice and its object, with the rejected alternative
// or activity intact. Titles are for navigation, never profile instructions.
fn choice(line: &str) -> Option<Choice> {
    let (_, body) = line.split_once(':')?;
    let body = body.trim().trim_end_matches('.').to_lowercase();
    let cut = [" because ", " so that ", " in order to "]
        .iter()
        .filter_map(|s| body.find(s))
        .min()
        .unwrap_or(body.len());
    let words = body[..cut].trim();
    let words = words.strip_prefix("i ").unwrap_or(words);
    let (action, detail) = words.split_once(' ')?;
    let opposed = match action {
        "choose" | "chose" | "prefer" | "preferred" | "use" | "selected" | "keep" | "picked" => {
            false
        }
        "avoid" | "reject" | "rejected" | "dislike" => true,
        _ => return None,
    };
    let detail = detail.strip_prefix("the ").unwrap_or(detail);
    if detail.len() > 108
        || !detail
            .chars()
            .all(|c| c.is_alphabetic() || c == ' ' || c == '-')
        || detail.split_whitespace().any(|w| {
            matches!(
                w,
                "and"
                    | "or"
                    | "no"
                    | "not"
                    | "never"
                    | "except"
                    | "without"
                    | "unless"
                    | "if"
                    | "only"
                    | "it"
                    | "this"
                    | "that"
                    | "these"
                    | "those"
                    | "same"
                    | "other"
                    | "them"
                    | "always"
                    | "sometimes"
                    | "but"
                    | "maybe"
                    | "possibly"
                    | "until"
                    | "before"
                    | "after"
                    | "also"
            )
        })
    {
        return None;
    }
    let [sep] = [
        " over ",
        " instead of ",
        " rather than ",
        " for ",
        " when ",
        " during ",
        " in ",
    ]
    .into_iter()
    .filter(|s| detail.contains(s))
    .collect::<Vec<_>>()[..] else {
        return None;
    };
    let (what, rest) = detail.split_once(sep)?;
    if [what, rest].iter().any(|s| {
        s.trim() != *s || s.len() > 52 || s.chars().filter(|c| c.is_alphabetic()).count() < 2
    }) || rest.contains(sep)
        || what == rest
    {
        return None;
    }
    let pair = matches!(sep, " over " | " instead of " | " rather than ");
    let (context, title) = if pair {
        (
            format!("{}|{}", what.min(rest), what.max(rest)),
            format!("Choosing {what} over {rest}"),
        )
    } else {
        (
            format!("context:{sep}{rest}"),
            format!("Choosing {what}{sep}{rest}"),
        )
    };
    Some(Choice {
        context,
        title,
        opposed,
        alternatives: pair.then(|| (what.to_owned(), rest.to_owned())),
    })
}

#[derive(Default)]
struct Group {
    titles: BTreeSet<String>,
    lines: BTreeSet<String>,
    sources: BTreeSet<String>,
    evidence: Vec<Value>,
}

pub(crate) fn patterns(today: &str, documents: &[(&str, &str, &[Value])]) -> Vec<Value> {
    let mut groups = BTreeMap::<String, Group>::new();
    for &(scope, source, rows) in documents {
        for row in rows {
            if row["date"].as_str().is_some_and(|d| d > today) {
                continue;
            }
            match row["kind"].as_str() {
                // Without a global rule about which document is newer, decline
                // to carry a choice across any outstanding contrary evidence.
                Some(
                    "correction" | "exception" | "withdrawn" | "hold" | "restriction" | "blocked",
                ) => return vec![],
                Some("decision" | "preference") => {}
                _ => continue,
            }
            let Some(line) = row["text"].as_str() else {
                continue;
            };
            if row["active"] != true {
                return vec![];
            }
            let Some(c) = choice(line) else {
                if line.to_lowercase().split_whitespace().any(|w| {
                    matches!(
                        w,
                        "not"
                            | "no"
                            | "never"
                            | "except"
                            | "unless"
                            | "avoid"
                            | "instead"
                            | "reject"
                            | "rejected"
                            | "dislike"
                    )
                }) {
                    return vec![];
                }
                continue;
            };
            let group = groups.entry(c.context).or_default();
            group.titles.insert(c.title);
            if c.opposed {
                group.titles.insert(String::new());
                continue;
            }
            let original = line
                .split_once(':')
                .unwrap()
                .1
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            if group
                .lines
                .insert(original.trim_end_matches(['.', '!']).to_owned())
                && group.sources.insert(source.to_lowercase())
                && group.evidence.len() < 8
            {
                group
                    .evidence
                    .push(json!({"scope":scope,"source":source,"line":row["line"]}));
            }
        }
    }
    groups
        .into_values()
        .filter(|g| g.titles.len() == 1 && g.evidence.len() >= 2)
        .take(12)
        .map(|g| {
            json!({
                "text":g.titles.first(), "confirmed":false,
                "action_authorized":false, "evidence":g.evidence
            })
        })
        .collect()
}

#[derive(Clone, Copy, serde::Serialize)]
struct Citation<'a> {
    scope: &'a str,
    source: &'a str,
    line: u64,
}

fn path_key(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

impl Citation<'_> {
    fn independent(&self, other: &Self) -> bool {
        let a = path_key(self.scope);
        let b = path_key(other.scope);
        !crate::work::covers(&a, &b)
            && !crate::work::covers(&b, &a)
            && path_key(self.source) != path_key(other.source)
    }

    fn project(&self) -> &str {
        self.scope
            .split_once(['/', '\\'])
            .map_or(self.scope, |(_, name)| name)
    }
}

#[derive(Default)]
struct Tradeoff<'a> {
    // A project with both choices or an explicit objection stays out of this comparison.
    projects: BTreeMap<String, Option<(bool, Citation<'a>)>>,
}

impl Tradeoff<'_> {
    fn contrast(&self, first: &str, second: &str) -> Option<Value> {
        let choices = self.projects.values().flatten();
        let (a, b) = choices
            .clone()
            .filter(|(side, _)| *side)
            .find_map(|(_, a)| {
                choices
                    .clone()
                    .find(|(side, b)| !side && a.independent(b))
                    .map(|(_, b)| (a, b))
            })?;
        Some(json!({
            "kind":"contrast", "label":format!("{first} in {} · {second} in {}", a.project(), b.project()),
            "evidence":[a,b], "confirmed":false, "action_authorized":false
        }))
    }
}

#[derive(Default)]
struct Subject<'a> {
    heading: &'a str,
    statements: BTreeSet<String>,
    evidence: Vec<Citation<'a>>,
}

// Match a complete heading, never an inferred topic from a shared keyword.
fn named(heading: &str) -> bool {
    const GENERIC: &str = "a an the and of for my our current recent latest new past prior project \
        projects work status summary update updates notes note log journal record records key \
        decision decisions choice choices preference preferences direction goals next steps";
    heading.len() <= 72
        && heading
            .chars()
            .all(|c| c.is_alphanumeric() || " &-".contains(c))
        && heading.split_whitespace().any(|word| {
            word.chars().filter(|c| c.is_alphabetic()).count() >= 2
                && !GENERIC
                    .split_whitespace()
                    .any(|term| word.eq_ignore_ascii_case(term))
        })
}

/// Cross-project reading leads from explicit, currently eligible decisions.
/// The analyzer retires referenced rows, including withdrawn and corrected choices.
pub(crate) fn comparisons(today: &str, documents: &[(&str, &str, &[Value])]) -> Vec<Value> {
    if !crate::memory::iso(today) {
        return vec![];
    }
    let mut pairs = BTreeMap::<_, Tradeoff>::new();
    let mut subjects = BTreeMap::<_, Subject>::new();
    for &(scope, source, rows) in documents {
        for row in rows {
            if row["active"] != true
                || !matches!(row["kind"].as_str(), Some("decision" | "preference"))
                || row["date"]
                    .as_str()
                    .is_some_and(|d| !crate::memory::iso(d) || d > today)
            {
                continue;
            }
            let (Some(text), Some(line)) = (row["text"].as_str(), row["line"].as_u64()) else {
                continue;
            };
            let citation = Citation {
                scope,
                source,
                line,
            };
            if let Some(heading) = row["heading"].as_str().filter(|h| named(h))
                && let Some((_, body)) = text.split_once(':')
            {
                let group = subjects.entry(heading.to_lowercase()).or_default();
                let statement = body
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase();
                if group.evidence.iter().all(|e| citation.independent(e))
                    && group
                        .statements
                        .insert(statement.trim_end_matches(['.', '!']).to_owned())
                {
                    if group.evidence.is_empty() {
                        group.heading = heading;
                    }
                    group.evidence.push(citation);
                }
            }
            if let Some(Choice {
                alternatives: Some((a, b)),
                opposed,
                ..
            }) = choice(text)
            {
                let first = a < b;
                let key = if first { (a, b) } else { (b, a) };
                pairs
                    .entry(key)
                    .or_default()
                    .projects
                    .entry(path_key(scope))
                    .and_modify(|prior| {
                        if opposed || prior.is_some_and(|(side, _)| side != first) {
                            *prior = None;
                        }
                    })
                    .or_insert((!opposed).then_some((first, citation)));
            }
        }
    }
    let contrasts = pairs
        .into_iter()
        .filter_map(|((a, b), pair)| pair.contrast(&a, &b));
    let recurring = subjects
        .into_values()
        .filter(|s| s.evidence.len() > 1)
        .map(|s| {
            json!({
                "kind":"recurring_subject", "label":s.heading, "evidence":s.evidence,
                "confirmed":false, "action_authorized":false
            })
        });
    contrasts.take(12).chain(recurring.take(12)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::insights::analyze;

    fn compare(a: &str, b: &str) -> Vec<Value> {
        comparisons(
            "2026-01-01",
            &[
                ("Projects/Press", "Press/a.md", &analyze(a)),
                ("Projects/Gallery", "Gallery/b.md", &analyze(b)),
            ],
        )
    }

    #[test]
    fn comparisons_keep_project_context_and_cite_each_selected_line() {
        let first =
            "## 2025-02-01 — Cover fabric\nDecision: Use linen over canvas because it drapes.";
        let second =
            "## 2026-01-01 — Cover fabric\n\nPreference: I prefer canvas instead of linen.";
        let got = compare(first, second);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0]["kind"], "contrast");
        assert_eq!(got[0]["label"], "canvas in Gallery · linen in Press");
        assert_eq!(got[1]["kind"], "recurring_subject");
        assert_eq!(got[1]["label"], "Cover fabric");
        for item in got {
            assert_eq!(item["confirmed"], false);
            assert_eq!(item["action_authorized"], false);
            let evidence = item["evidence"].as_array().unwrap();
            assert_eq!(evidence.len(), 2);
            assert!(
                evidence
                    .contains(&json!({"scope":"Projects/Press","source":"Press/a.md","line":2}))
            );
            assert!(
                evidence.contains(
                    &json!({"scope":"Projects/Gallery","source":"Gallery/b.md","line":3})
                )
            );
        }
    }

    #[test]
    fn same_subject_does_not_imply_the_same_choice_or_an_inverse() {
        let first = "## Cover fabric\nDecision: Use cotton.";
        let other = "## Cover Fabric\nDecision: Wash linen before sewing.";
        let got = compare(first, other);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0]["kind"], "recurring_subject");
        for title in ["Current decisions", "Notes", "Next steps"] {
            assert!(
                compare(
                    &first.replace("Cover fabric", title),
                    &other.replace("Cover Fabric", title)
                )
                .is_empty()
            );
        }
        assert!(compare(first, "## Cover fabric\n2025-01-01 Preference: use cotton!").is_empty());
        assert!(compare(first, "## Cover design\nDecision: Wash cotton.").is_empty());
    }

    #[test]
    fn changing_a_goal_preserves_an_unrelated_choice() {
        let first = "## Cover fabric\nDecision: Choose linen over canvas because it drapes.\nGoal: Print a booklet.\nCorrection: replaces L3 with print a map.";
        let other = "## Cover fabric\nPreference: Prefer canvas over linen because it lasts.";
        let got = compare(first, other);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0]["kind"], "contrast");
        assert!(compare(&format!("{first}\nWithdrawn: L2"), other).is_empty());
    }

    #[test]
    fn comparisons_skip_retired_future_and_uncertain_lines() {
        let first = "## Paper\nDecision: Choose matte over gloss.";
        let other = "## Paper\nPreference: Prefer gloss over matte.";
        for tail in [
            "Hold: L2",
            "Exception: L2",
            "Correction: replaces L2 with satin.",
            "Withdrawn: L2",
            "Hold: Wait.",
        ] {
            assert!(compare(first, &format!("{other}\n{tail}")).is_empty());
        }
        for prefix in ["2027-01-01 — ", "2025-02-29 — ", "Examples ", "Archive "] {
            assert!(compare(first, &other.replace("## ", &format!("## {prefix}"))).is_empty());
        }
        let revised = format!("{other}\nWithdrawn: L2\nDecision: Use satin.");
        let got = compare(first, &revised);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0]["kind"], "recurring_subject");
        assert_eq!(got[0]["evidence"][1]["line"], 4);
    }

    #[test]
    fn contrasts_require_distinct_projects_and_unambiguous_opposites() {
        let first = "Decision: Use linen over canvas.";
        let other = "Decision: Choose canvas rather than linen.";
        for text in [
            "Decision: Avoid canvas over linen.",
            "Preference: Prefer canvas over cotton.",
            "Decision: Use canvas over linen only when dry.",
            &format!("{other}\n{first}"),
        ] {
            assert!(compare(first, text).is_empty());
        }
        for (scope, source) in [("PRESS", "b.md"), ("press/sub", "b.md"), ("book", "A.md")] {
            assert!(
                comparisons(
                    "2026-01-01",
                    &[
                        ("Press", "a.md", &analyze(first)),
                        (scope, source, &analyze(other))
                    ]
                )
                .is_empty()
            );
        }
    }

    #[test]
    fn contrasts_need_distinct_sources_without_reversals() {
        let first = crate::insights::analyze("Decision: Use linen over canvas because it drapes.");
        let second =
            crate::insights::analyze("Preference: Prefer linen over canvas because it lasts.");
        let later = crate::insights::analyze("2027-04-03 Decision: Prefer linen over canvas.");
        assert!(
            patterns(
                "2026-01-01",
                &[("one", "a.md", &first), ("two", "b.md", &later)]
            )
            .is_empty()
        );
        let opposed = crate::insights::analyze("Decision: Choose canvas instead of linen.");
        let a = ("one", "one/A.md", first.as_slice());
        let b = ("two", "two/B.md", second.as_slice());
        assert_eq!(patterns("2026-01-01", &[a, b]).len(), 1);
        assert!(patterns("2026-01-01", &[a, ("two", "two/B.md", &first)]).is_empty());
        assert!(patterns("2026-01-01", &[a, b, ("two", "two/C.md", &opposed)]).is_empty());
        assert!(
            patterns(
                "2026-01-01",
                &[
                    a,
                    b,
                    ("two", "two/C.md", &crate::insights::analyze("Hold: wait"))
                ]
            )
            .is_empty()
        );
    }
    #[test]
    fn keep_activity_and_qualifiers() {
        let a = choice("Preference: Use tables for summaries.").unwrap();
        let b = choice("Decision: I prefer tables for summaries so that I can compare totals.")
            .unwrap();
        assert_eq!(a.title, b.title);
        assert_ne!(
            a.context,
            choice("Decision: use tables for invoices").unwrap().context
        );
        assert!(choice("Decision: Use tables for summaries only if short").is_none());
    }
}
