// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Observations over the documents in one read. Never persist or apply them.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

struct Choice {
    context: String,
    title: String,
    opposed: bool,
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

#[cfg(test)]
mod tests {
    use super::*;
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
