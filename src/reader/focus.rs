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
    let result = crate::direction::direction(today, body);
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
