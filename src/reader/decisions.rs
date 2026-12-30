// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Project-local navigation for an agent. Never copy guide prose into pickup.
use super::related;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) fn inspect(body: &str, topic: &str, literal: Option<usize>) -> (Value, Vec<Value>) {
    let review = related::leads(body, topic, literal);
    let rows = crate::insights::analyze(body);
    let trails = pointers(&rows, &review, literal);
    (
        json!({"review_lines":review,"decision_trails":trails}),
        rows,
    )
}

fn pointers(rows: &[Value], review: &[usize], literal: Option<usize>) -> Vec<Value> {
    let mut hits: BTreeSet<_> = review
        .iter()
        .copied()
        .chain(literal)
        .map(|n| n as u64)
        .collect();
    let related = |v: &Value, set: &BTreeSet<u64>| v.as_u64().is_some_and(|n| set.contains(&n));
    // A query can land on the rationale itself. A later correction can be
    // several paragraphs away from the original and use entirely new words.
    for row in rows {
        if row["links"]
            .as_array()
            .is_some_and(|links| links.iter().any(|l| related(&l["line"], &hits)))
            && let Some(line) = row["line"].as_u64()
        {
            hits.insert(line);
        }
    }
    for row in rows {
        if related(&row["prior"], &hits)
            && let Some(line) = row["line"].as_u64()
        {
            hits.insert(line);
        }
    }
    let mut retired = BTreeSet::new();
    let mut traces = Vec::new();
    for row in rows.iter().rev() {
        let withdrawn = row["kind"] == "withdrawn" || related(&row["line"], &retired);
        if withdrawn && let Some(n) = row["prior"].as_u64() {
            retired.insert(n);
        }
        if !related(&row["line"], &hits) || related(&row["line"], &retired) {
            continue;
        }
        let mut links = Vec::new();
        if !withdrawn {
            for link in row["links"].as_array().into_iter().flatten() {
                let mut pointer = json!({"relation":link["relation"],"line":link["line"]});
                if let Some(chain) = link["chain"].as_array()
                    && chain.iter().all(|n| n.is_u64() && !related(n, &retired))
                {
                    pointer["chain"] = json!(chain);
                }
                links.push(pointer);
            }
        }
        let mut trace = json!({"line":row["line"],"kind":row["kind"],"links":links});
        if !withdrawn && row["prior"].is_u64() && !related(&row["prior"], &retired) {
            trace["prior"] = row["prior"].clone();
        }
        traces.push(trace);
        if traces.len() == 8 {
            break;
        }
    }
    traces
}

pub(crate) fn handoff_trails(body: &str, topic: &str) -> Value {
    let query = topic.to_lowercase();
    let line = body
        .lines()
        .position(|s| s.to_lowercase().contains(&query))
        .map(|n| n + 1);
    inspect(body, topic, line).0["decision_trails"].take()
}

pub(super) fn recurring(
    today: &str,
    scope: &str,
    guides: &[Value],
    evidence: &[Vec<Value>],
) -> Vec<Value> {
    let docs: Vec<_> = guides
        .iter()
        .zip(evidence)
        .map(|(guide, rows)| (scope, guide["source"].as_str().unwrap(), rows.as_slice()))
        .collect();
    crate::patterns::patterns(today, &docs)
        .into_iter()
        .filter_map(|item| {
            let sources = item["evidence"].as_array()?;
            if !sources.iter().any(|e| {
                guides.iter().any(|g| {
                    g["source"] == e["source"]
                        && g["decision_trails"]
                            .as_array()
                            .is_some_and(|v| v.iter().any(|r| r["line"] == e["line"]))
                })
            }) {
                return None;
            }
            Some(json!({"confirmed":false,"action_authorized":false,"evidence":sources}))
        })
        .collect()
}
