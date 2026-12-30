// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! The explicit local reader can show the original. Automatic pickup only
//! points into a checked revision, even when a new field is added to a row.
use super::Entry;
use serde_json::{Value, json};

const GROUPS: [(&str, &str); 4] = [
    ("review", "Review first"),
    ("current", "Current in this source"),
    ("follow_ups", "Possible follow-up"),
    ("earlier", "Earlier in this source"),
];

pub(super) fn analyze(today: &str, body: &str) -> Option<Value> {
    let mut result = crate::direction::direction(today, body);
    super::attention::annotate(today, &mut result);
    GROUPS
        .iter()
        .any(|(key, _)| result[*key].as_array().is_some_and(|a| !a.is_empty()))
        .then_some(result)
}

pub(super) fn pointers(report: &Value) -> Value {
    let mut out = json!({"action_authorized": false});
    for (key, _) in GROUPS {
        out[key] = Value::Array(
            report[key]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| {
                    let mut reference = json!({"line":r["line"]});
                    for name in ["prior", "changed_by"] {
                        if r[name].is_u64() {
                            reference[name] = r[name].clone();
                        }
                    }
                    reference
                })
                .collect(),
        );
    }
    out
}

pub(super) fn rows(e: &Entry) -> impl Iterator<Item = (&'static str, usize, &Value)> {
    e.direction.iter().flat_map(|report| {
        GROUPS.into_iter().flat_map(move |(key, label)| {
            report[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(move |row| Some((label, row["line"].as_u64()? as usize, row)))
        })
    })
}

// Group related words only for navigation. Conditions and permissions still
// come from the profile store. Keep source prose inside the reader.
fn terms(text: &str) -> std::collections::BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.len() >= 3)
        .map(str::to_lowercase)
        .filter(|w| {
            !matches!(
                w.as_str(),
                "the"
                    | "for"
                    | "and"
                    | "with"
                    | "this"
                    | "how"
                    | "what"
                    | "from"
                    | "our"
                    | "about"
                    | "goal"
                    | "current"
                    | "priority"
                    | "decision"
            )
        })
        .map(|w| match w.as_str() {
            "graph" | "graphs" | "brain" | "recall" | "ikhnos" | "reflection" | "memories" => {
                "memory".into()
            }
            "modular" | "complexity" | "simplify" => "architecture".into(),
            "status" | "progress" | "checkpoint" | "verdict" | "update" => "updates".into(),
            "readme" | "showcase" | "promo" | "film" | "video" => "presentation".into(),
            "formatting" | "layout" => "format".into(),
            "voice" => "tone".into(),
            "explain" | "summary" | "summarize" | "report" => "detail".into(),
            "onboarding" | "setup" | "installation" => "install".into(),
            "latency" | "speed" | "fast" => "performance".into(),
            _ => w,
        })
        .collect()
}

pub(crate) fn matched_topics(preferences: &[Value], query: &str) -> Vec<String> {
    let words = terms(query);
    preferences
        .iter()
        .filter_map(|p| p["topic"].as_str())
        .filter(|name| {
            let parts = terms(name);
            (!parts.is_empty() && parts.is_subset(&words)) || query.eq_ignore_ascii_case(name)
        })
        .map(str::to_owned)
        .collect()
}

pub(super) fn overlap(row: &Value, query: &str) -> usize {
    terms(row["text"].as_str().unwrap_or_default())
        .intersection(&terms(query))
        .count()
}

pub(super) fn relevant(report: &Value, query: &str) -> Vec<u64> {
    let words = terms(query);
    let mut hits: Vec<_> = report["current"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let overlap = terms(row["text"].as_str()?).intersection(&words).count();
            let line = row["line"].as_u64()?;
            (overlap > 0).then_some((std::cmp::Reverse(overlap), line))
        })
        .collect();
    hits.sort_unstable();
    hits.into_iter().take(4).map(|(_, line)| line).collect()
}

#[test]
fn rank_only_current_lines() {
    let report = json!({"current":[{"text":"Review graph","line":5},{"text":"Memory architecture","line":3}],
        "earlier":[{"text":"Memory architecture","line":1}]});
    assert_eq!(relevant(&report, "modular brain"), [3, 5]);
    assert!(relevant(&report, "unrelated").is_empty());
}
