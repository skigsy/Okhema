// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Navigation over the reader's selection. Never open a path or follow a link here.
use super::*;
use serde_json::{Value, json};
use std::collections::VecDeque;

const NOTES: usize = 24;
const TERMS: usize = 96;
const TOPICS: usize = 32;
const MENTIONS: usize = 10;
const LINKS: usize = 256;

fn edge(from: &str, to: &str, kind: &str, why: &str) -> Value {
    json!({"from": from, "to": to, "kind": kind, "why": why})
}

fn source(index: usize) -> String {
    format!("source-{index}")
}

struct Note<'a> {
    line: usize,
    label: &'a str,
    value: &'a str,
    text: &'a str,
    review: bool,
}

struct Hit {
    project: usize,
    entry: usize,
    line: usize,
    tool: bool,
}

type Index = BTreeMap<String, Vec<Hit>>;

// Index literal terms only. A repeated word can suggest reading two passages
// together, but supplies no evidence that the decisions agree.
fn terms(words: &mut BTreeMap<String, usize>, text: &str, line: usize) {
    for token in text.split_whitespace() {
        if words.len() == TERMS {
            break;
        }
        let word = token.trim_matches(['.', ',', ';', ':', '!', '?', '"', '“', '”', '*', '(', ')']);
        if !(2..=48).contains(&word.len()) || !word.chars().all(char::is_alphabetic) {
            continue;
        }
        let key = word.to_lowercase();
        if ![
            "about",
            "after",
            "before",
            "their",
            "there",
            "these",
            "those",
            "which",
            "would",
            "should",
            "project",
            "notes",
            "source",
            "status",
            "handoff",
            "verification",
            "decision",
            "review",
            "change",
            "changes",
        ]
        .contains(&key.as_str())
        {
            words.entry(key).or_insert(line);
        }
    }
}

// Keep room for late corrections even when an early section fills the index.
fn scan<'a>(body: &'a str, project: usize, entry: usize, index: &mut Index) -> Vec<Note<'a>> {
    let mut notes = Vec::new();
    let mut review = VecDeque::new();
    let mut words = BTreeMap::new();
    let mut fence = None;
    for (i, raw) in body.lines().enumerate() {
        let text = raw.trim();
        if let Some(marker) = fence {
            if let Some(tail) = text.strip_prefix(marker)
                && tail.trim_matches(['`', '~']).is_empty()
            {
                fence = None;
            }
            continue;
        }
        if text.starts_with("```") || text.starts_with("~~~") {
            let end = text.trim_start_matches(['`', '~']);
            fence = Some(&text[..text.len() - end.len()]);
            continue;
        }
        if raw.starts_with('\t') || raw.starts_with("    ") {
            continue;
        }
        let line = i + 1;
        let text = text.trim_start_matches("- ");
        if !text.contains("](") && !text.contains("://") && words.len() < TERMS {
            terms(
                &mut words,
                text.split_once(':').map_or(text, |(_, rest)| rest),
                line,
            );
        }
        let Some((label, value)) = text.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        let priority = match label {
            "Hold" | "Blocked" | "Restriction" | "Withdrawn" | "Exception" | "Correction" => true,
            "Decision" | "Goal" | "Idea" | "Person" | "Preference" | "Tool" | "Reason"
            | "Proposal" | "Observation" | "Instruction" | "Author" | "Applied" | "Effective" => {
                false
            }
            _ => continue,
        };
        let note = Note {
            line,
            label,
            value,
            text,
            review: priority,
        };
        if priority {
            if review.len() == NOTES {
                review.pop_front();
            }
            review.push_back(note);
        } else if notes.len() < NOTES {
            notes.push(note);
        }
    }
    notes.truncate(NOTES - review.len());
    notes.extend(review);
    notes.sort_by_key(|n| n.line);

    // A tool name must come from a selected Tool line. Repeated labels with
    // spaces count as a whole name, never as separate tools.
    for note in &notes {
        if note.label == "Tool" && note.value.len() <= 64 {
            let key = note.value.to_lowercase();
            words.remove(&key);
            let hits = index.entry(key).or_default();
            if hits.last().is_none_or(|h| h.entry != entry) {
                hits.push(Hit {
                    project,
                    entry,
                    line: note.line,
                    tool: true,
                });
            }
        }
    }
    for (word, line) in words {
        index.entry(word).or_default().push(Hit {
            project,
            entry,
            line,
            tool: false,
        });
    }
    notes
}

fn topics(index: Index, nodes: &mut Vec<Value>, edges: &mut Vec<Value>) {
    let mut groups = Vec::new();
    for (term, hits) in index {
        if hits.len() < 2 {
            continue;
        }
        let tool = hits.iter().position(|h| h.tool);
        if tool.is_none() && term.chars().count() < 5 {
            continue;
        }
        let shared = hits[0].project != hits[hits.len() - 1].project;
        groups.push((term, hits, tool, shared));
    }
    // Prefer named tools and cross-project matches, then frequency. Ties
    // retain the sorted index order.
    groups.sort_by_key(|(_, hits, tool, shared)| {
        (tool.is_none(), !shared, std::cmp::Reverse(hits.len()))
    });
    for (i, (term, hits, tool, shared)) in groups.into_iter().take(TOPICS).enumerate() {
        let target = if let Some(pos) = tool {
            let hit = &hits[pos];
            format!("note-{}-{}", hit.entry, hit.line)
        } else {
            let id = format!("concept-{i}");
            let project = if shared {
                String::new()
            } else {
                format!("p{}", hits[0].project)
            };
            nodes.push(json!({
                "id": id, "kind": "concept", "title": term, "project": project,
                "text": format!("This word appears in {} selected sources.", hits.len()),
                "date": "", "source": "", "status": "Repeated wording"
            }));
            id
        };
        let mut shown = BTreeMap::new();
        let mut others = Vec::new();
        for (pos, hit) in hits.iter().enumerate() {
            if tool == Some(pos) {
                continue;
            }
            // Show one example from every matching project before repeats.
            if let Some(previous) = shown.insert(hit.project, hit) {
                others.push(previous);
            }
        }
        for hit in shown.into_values().chain(others).take(MENTIONS) {
            let why = format!("Line {} mentions “{term}” (case-insensitive).", hit.line);
            let from = if hit.tool {
                format!("note-{}-{}", hit.entry, hit.line)
            } else {
                source(hit.entry)
            };
            edges.push(edge(&from, &target, "mentions", &why));
        }
    }
}

pub(super) fn build(pages: &[Edition]) -> Value {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut index = Index::new();
    let mut next_offset = BTreeMap::new();
    let mut base = 0;
    for (project, page) in pages.iter().enumerate() {
        let code = format!("p{project}");
        let id = format!("project-{code}");
        if let Some(offset) = page.next_offset {
            next_offset.insert(&page.scope, offset);
        }
        nodes.push(json!({
            "id": id, "kind": "project", "title": page.scope, "project": code,
            "text": "Selected project scope", "date": "", "source": "", "status": "project"
        }));
        for (local, record) in page.entries.iter().enumerate() {
            let Some(body) = &record.body else { continue };
            let entry = base + local;
            let src = source(entry);
            let date = record.recorded_utc.get(..10).unwrap_or_default();
            let description = if record.owner.is_some() {
                "Completed handoff"
            } else {
                "Selected Markdown note"
            };
            nodes.push(json!({
                "id": src, "kind": "source", "title": record.title, "text": description,
                "project": code, "date": date, "source": record.source,
                "status": record.freshness, "entry": entry, "revision": record.revision
            }));
            edges.push(edge(
                &src,
                &id,
                "belongs to",
                "Included in this project selection.",
            ));
            for note in scan(body, project, entry, &mut index) {
                let line = note.line;
                let note_id = format!("note-{entry}-{line}");
                // Do not cut off a possible qualification at the end of a long line.
                let title = if note.value.chars().take(81).count() > 80 {
                    format!("{} · Line {line}", note.label)
                } else {
                    note.value.to_owned()
                };
                let text = if note.text.chars().take(281).count() > 280 {
                    "Read the full passage in context"
                } else {
                    note.text
                };
                let status = if note.review {
                    "Review first"
                } else {
                    "Recorded"
                };
                nodes.push(json!({
                    "id": note_id, "kind": note.label.to_ascii_lowercase(), "title": title,
                    "text": text, "project": code,
                    "date": date, "source": record.source, "status": status, "entry": entry,
                    "line": line, "revision": record.revision
                }));
                let why = format!("Line {line} is labeled “{}”.", note.label);
                edges.push(edge(&note_id, &src, "recorded in", &why));
                edges.push(edge(
                    &note_id,
                    &id,
                    "belongs to",
                    "Its source is in this project selection.",
                ));
            }
        }
        let readable = |i: usize| page.entries.get(i).is_some_and(|e| e.body.is_some());
        for link in page
            .connections
            .iter()
            .filter(|l| readable(l.from) && readable(l.to))
            .take(LINKS)
        {
            let why = match link.line {
                Some(n) => format!("Line {n} links to this selected source."),
                None => "The reader resolved a link between selected sources.".to_owned(),
            };
            edges.push(edge(
                &source(base + link.from),
                &source(base + link.to),
                link.relation,
                &why,
            ));
        }
        // Connection indexes are page-local. Entry indexes count every original
        // record, including withheld entries, in the flattened selection.
        base += page.entries.len();
    }
    topics(index, &mut nodes, &mut edges);
    json!({
        "generated": pages.first().map_or("", |page| page.generated_utc.as_str()),
        "nodes": nodes, "edges": edges, "next_offset": next_offset, "action_authorized": false,
        "notice": format!("{NOTICE} This map shows a limited selection of labels and links. Repeated wording is a reading lead only.")
    })
}
