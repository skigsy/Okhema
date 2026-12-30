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
fn scan<'a>(
    body: &'a str,
    project: usize,
    entry: usize,
    index: &mut Index,
    rows: &BTreeMap<usize, &'a Value>,
    direction: &BTreeMap<usize, (&str, &'a Value)>,
) -> Vec<Note<'a>> {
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
        let (label, value) = text.split_once(':').unwrap_or(("", text));
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        // The analyzer recognizes dated records and explicit references. Keep
        // ordinary labels (including long lines) in the existing map as well.
        let (label, priority) = match label {
            _ if direction.contains_key(&line) => {
                let (status, row) = direction[&line];
                (
                    row["kind"].as_str().unwrap_or("direction"),
                    status == "Review first",
                )
            }
            "Hold" | "Blocked" | "Restriction" | "Withdrawn" | "Exception" | "Correction" => {
                (label, true)
            }
            "Decision" | "Goal" | "Idea" | "Role" | "Depends on" | "Person" | "Preference"
            | "Tool" | "Reason" | "Why" | "Rationale" | "Purpose" | "Intent" | "Outcome"
            | "Result" | "Proposal" | "Observation" | "Instruction" | "Author" | "Applied"
            | "Effective" => (label, false),
            _ => {
                let Some(kind) = rows.get(&line).and_then(|r| r["kind"].as_str()) else {
                    continue;
                };
                (
                    kind,
                    matches!(
                        kind,
                        "hold"
                            | "blocked"
                            | "restriction"
                            | "withdrawn"
                            | "exception"
                            | "correction"
                    ),
                )
            }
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

// Only draw edges between visible passages. Same-line clauses and references
// outside the display limit remain accessible through the record's own links.
fn trail(entry: usize, row: &Value, visible: &[Note<'_>], edges: &mut Vec<Value>) {
    let Some(from) = row["line"].as_u64() else {
        return;
    };
    let mut connect = |line: &Value, relation: &str| {
        if let Some(to) = line.as_u64()
            && from != to
            && visible.iter().any(|n| n.line as u64 == to)
        {
            edges.push(edge(
                &format!("note-{entry}-{from}"),
                &format!("note-{entry}-{to}"),
                relation,
                &format!("Line {from} · {relation} · line {to} in the same source."),
            ));
        }
    };
    let change = match row["kind"].as_str() {
        Some("correction") => "corrects",
        Some("withdrawn") => "withdraws",
        Some("exception") => "exception to",
        Some("hold") => "holds",
        _ => "references",
    };
    connect(&row["prior"], change);
    for link in row["links"].as_array().into_iter().flatten() {
        if let Some(relation) = link["relation"].as_str() {
            connect(&link["line"], relation);
        }
        if let Some(chain) = link["chain"].as_array()
            && let [.., previous, _] = chain.as_slice()
        {
            connect(previous, "reported sequence");
        }
    }
}

fn patterns(
    today: &str,
    notes: &[(&str, &str, Vec<Value>)],
    nodes: &mut Vec<Value>,
    edges: &mut Vec<Value>,
) {
    let input = notes
        .iter()
        .map(|(scope, source, rows)| (*scope, *source, rows.as_slice()))
        .collect::<Vec<_>>();
    // Fall back to the source if the exact line did not fit on the map.
    let visible: BTreeMap<_, _> = nodes
        .iter()
        .filter_map(|n| {
            Some((
                (n["source"].as_str()?, n["line"].as_u64()),
                n["id"].as_str()?,
            ))
        })
        .collect();
    let mut suggestions = Vec::new();
    for (i, pattern) in crate::patterns::patterns(today, &input)
        .into_iter()
        .chain(crate::patterns::comparisons(today, &input))
        .take(TOPICS)
        .enumerate()
    {
        let id = format!("pattern-{i}");
        for citation in pattern["evidence"].as_array().into_iter().flatten() {
            let (Some(path), Some(line)) = (citation["source"].as_str(), citation["line"].as_u64())
            else {
                continue;
            };
            if let Some(target) = visible
                .get(&(path, Some(line)))
                .or_else(|| visible.get(&(path, None)))
            {
                edges.push(edge(
                    &id,
                    target,
                    "example",
                    &format!("Line {line} is one example. Check its scope and exceptions."),
                ));
            }
        }
        let (title, explanation) = match pattern["kind"].as_str() {
            Some("contrast") => (
                &pattern["label"],
                "The projects favor different options. Compare their constraints before carrying a preference across.",
            ),
            Some("recurring_subject") => (
                &pattern["label"],
                "This subject comes up in multiple projects. Check what each one decided.",
            ),
            _ => (
                &pattern["text"],
                "These notes describe similar choices. Check the examples before treating this as a preference. It grants no permission.",
            ),
        };
        suggestions.push(json!({
            "id":id, "kind":"pattern", "comparison":pattern["kind"], "title":title, "status":"Unconfirmed",
            "project":"", "date":"", "source":"", "confirmed":false, "action_authorized":false,
            "evidence":pattern["evidence"],
            "text":explanation
        }));
    }
    nodes.extend(suggestions);
}

pub(super) fn build(pages: &[Edition]) -> Value {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut index = Index::new();
    let mut next_offset = BTreeMap::new();
    let mut selected_notes = Vec::new();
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
            let analysis = crate::insights::analyze(body);
            let rows = analysis
                .iter()
                .filter_map(|r| Some((r["line"].as_u64()? as usize, r)))
                .collect();
            let direction = focus::rows(record)
                .map(|(status, line, row)| (line, (status, row)))
                .collect();
            let notes = scan(body, project, entry, &mut index, &rows, &direction);
            for note in &notes {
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
                let mut node = json!({
                    "id": note_id, "kind": note.label.to_ascii_lowercase(), "title": title,
                    "text": text, "project": code,
                    "date": date, "source": record.source, "status": status, "entry": entry,
                    "line": line, "revision": record.revision
                });
                if let Some(row) = rows.get(&line) {
                    node["insight"] = (*row).clone();
                    trail(entry, row, &notes, &mut edges);
                }
                if let Some((status, row)) = direction.get(&line) {
                    node["direction"] = (*row).clone();
                    node["status"] = json!(status);
                    if let Some(prior) = row["prior"].as_u64()
                        && notes.iter().any(|n| n.line as u64 == prior)
                        && !edges.iter().rev().take(8).any(|e| {
                            e["from"] == note_id && e["to"] == format!("note-{entry}-{prior}")
                        })
                    {
                        edges.push(edge(
                            &note_id,
                            &format!("note-{entry}-{prior}"),
                            "refers to",
                            &format!(
                                "Line {line} refers to the earlier direction on line {prior}."
                            ),
                        ));
                    }
                }
                // A literal scope can connect two selected projects. Never resolve
                // the label as a path or open an additional file.
                if note.label == "Depends on"
                    && let Some(target) = pages.iter().position(|p| p.scope == note.value)
                    && project != target
                {
                    edges.push(edge(
                        &note_id,
                        &format!("project-p{target}"),
                        "depends on",
                        &format!("Line {line} names the selected project as a dependency."),
                    ));
                }
                nodes.push(node);
                let why = format!(
                    "Line {line} records this {}.",
                    note.label.to_ascii_lowercase()
                );
                edges.push(edge(&note_id, &src, "recorded in", &why));
                edges.push(edge(
                    &note_id,
                    &id,
                    "belongs to",
                    "Its source is in this project selection.",
                ));
            }
            if record.owner.is_none() {
                selected_notes.push((page.scope.as_str(), record.source.as_str(), analysis));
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
    if selected_notes.len() > 1 {
        patterns(
            pages[0].generated_utc.get(..10).unwrap_or_default(),
            &selected_notes,
            &mut nodes,
            &mut edges,
        );
    }
    topics(index, &mut nodes, &mut edges);
    json!({
        "generated": pages.first().map_or("", |page| page.generated_utc.as_str()),
        "nodes": nodes, "edges": edges, "next_offset": next_offset, "action_authorized": false,
        "notice": format!("{NOTICE} This map shows a limited selection of labels and links. Repeated wording is a reading lead only.")
    })
}
