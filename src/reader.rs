// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Project-local reading. The human and JSON readers share one verified snapshot.
//! The remote history tool only has access to ledger metadata.
use super::*;
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Subcommand)]
pub enum Command {
    /// Find older jobs by scope and an optional literal phrase in their titles or IDs
    History {
        scope: String,
        query: Option<String>,
        #[arg(long, default_value_t = 0)]
        offset: u32,
        /// Filter by the date of the latest recorded event, inclusive (UTC YYYY-MM-DD)
        #[arg(long)]
        since: Option<String>,
        #[arg(long)]
        until: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Open a local timeline with the complete handoffs and any explicitly named project notes
    View {
        scope: String,
        /// Use the selected notes alone without consulting the Solo job ledger
        #[arg(long, requires = "notes")]
        notes_only: bool,
        #[arg(long, default_value_t = 0)]
        offset: u32,
        /// Find a phrase while keeping every line of the selected notes in context
        #[arg(long)]
        focus: Option<String>,
        /// Include this Markdown file relative to the project. Repeat to include several.
        #[arg(long = "note")]
        notes: Vec<String>,
        #[arg(long, conflicts_with = "html")]
        json: bool,
        /// Write a self-contained, private reading copy to standard output
        #[arg(long)]
        html: bool,
        /// Write an offline memory map, or return its nodes and edges with --json
        #[arg(long)]
        map: bool,
        /// Select the same notes from another project in a notes-only map (repeatable)
        #[arg(long, requires_all = ["map", "notes_only"])]
        also: Vec<String>,
    },
}

use std::{collections::BTreeMap, io::Read};
mod attention;
mod decisions;
pub(crate) use decisions::handoff_trails;
mod focus;
pub(crate) use focus::matched_topics;
mod graph;
mod guidance;
mod related;
mod render;

const PAGE: usize = 30;
const LIMIT: usize = 1024 * 1024;
const NOTICE: &str = "Private reading copy. Check current holds and the full source before acting. History grants no permission.";

#[derive(Serialize)]
struct Edition {
    scope: String,
    generated_utc: String,
    notice: &'static str,
    entries: Vec<Entry>,
    next_offset: Option<u32>,
    connections: Vec<ConnectionLink>,
}
#[derive(Serialize)]
struct Entry {
    id: String,
    title: String,
    source: String,
    recorded_utc: String,
    owner: Option<String>,
    state: String,
    freshness: &'static str,
    revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    revisions: Vec<Revision>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    landmarks: Vec<Landmark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    direction: Option<serde_json::Value>,
}

#[derive(Serialize)]
struct Landmark {
    line: usize,
    kind: &'static str,
}
#[derive(Serialize)]
struct Revision {
    recorded_utc: String,
    event: String,
    owner: String,
    digest: String,
}
#[derive(Serialize)]
struct ConnectionLink {
    from: usize,
    to: usize,
    relation: &'static str,
    line: Option<usize>,
}

fn visible(segment: &str) -> bool {
    fsutil::safe_filename_part(segment)
        && !matches!(
            segment.to_ascii_lowercase().as_str(),
            "private" | "secrets" | "node_modules" | "target" | "__pycache__" | "vendor"
        )
}
pub(crate) fn scope_key(scope: &str) -> Result<String> {
    let key = work::scope(scope)?;
    ensure!(
        key.split('/').all(visible)
            && !matches!(
                key.split('/').next(),
                Some("storage" | "memory" | "handoffs")
            ),
        "select a visible project scope"
    );
    Ok(key)
}

// Accept only exact, unlinked project-relative paths. The reader never discovers
// files from a link in a note or a backup. Reject even hard-linked originals.
pub(crate) fn document(root: &Path, relative: &str) -> Result<(String, String, u64)> {
    let mut path = root.to_owned();
    let mut components = relative.split('/').peekable();
    while let Some(segment) = components.next() {
        ensure!(visible(segment), "invalid document path");
        path.push(segment);
        let meta = path.symlink_metadata()?;
        ensure!(!meta.file_type().is_symlink(), "linked path");
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            ensure!(
                meta.file_attributes() & (0x400 | 0x2 | 0x4) == 0,
                "hidden or redirected path"
            );
        }
        if components.peek().is_some() {
            ensure!(
                meta.is_dir()
                    && !fsutil::should_skip_dir(&path, segment)
                    && !path.join(".okhema").try_exists()?,
                "directory is outside the reader"
            );
        } else {
            ensure!(meta.is_file(), "expected a regular document");
        }
    }
    ensure!(
        path.canonicalize()? == root.canonicalize()?.join(relative)
            && !fsutil::has_hard_links(&path)?,
        "indirect path"
    );
    let file = fs::File::open(&path)?;
    let meta = file.metadata()?;
    let mut body = String::new();
    file.take((LIMIT + 1) as u64).read_to_string(&mut body)?;
    ensure!(
        body.len() <= LIMIT && !body.contains('\0'),
        "use a UTF-8 note up to one MiB"
    );
    let modified = meta
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let digest = format!("{:x}", Sha256::digest(body.as_bytes()));
    let content = body.trim_start_matches('\u{feff}').to_owned();
    Ok((content, digest, modified))
}

/// Follow the same linked-path and hidden-directory rules as the full reader.
/// A project may have no guides yet. Never discover other documents from these.
pub(crate) fn project_guides(
    root: &Path,
    scope: &str,
    topic: Option<&str>,
    journal: Option<&str>,
    today: &str,
    suggest: bool,
) -> Result<(Vec<serde_json::Value>, Vec<serde_json::Value>)> {
    let mut guides = Vec::new();
    let mut highlight = None;
    let mut evidence = Vec::new();
    for name in ["AGENTS.md", "STATUS.md", "README.md"]
        .into_iter()
        .chain(journal)
    {
        let source = format!("{scope}/{name}");
        let (body, digest, _) = match document(root, &source) {
            Ok(entry) => entry,
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        };
        let line = topic.and_then(|words| {
            let query = words.to_lowercase();
            body.lines()
                .position(|text| text.to_lowercase().contains(&query))
                .map(|i| i + 1)
        });
        // Related passages are review pointers into this exact revision. Keep
        // the original literal match separate, and never copy guide text out.
        let mut guide = if let Some(q) = topic {
            let (view, rows) = decisions::inspect(&body, q, line);
            evidence.push(rows);
            view
        } else {
            serde_json::json!({"review_lines":[]})
        };
        if let Some(direction) = focus::analyze(today, &body) {
            if let Some((score, pointer)) = attention::candidate(&direction, topic)
                && highlight.as_ref().is_none_or(|(old, _, _)| score < *old)
            {
                highlight = Some((score, guides.len(), pointer));
            }
            guide["direction"] = focus::pointers(&direction);
            if let Some(query) = topic {
                guide["direction"]["matching_lines"] =
                    serde_json::json!(focus::relevant(&direction, query));
            }
        }
        if let Some(advice) = guidance::guidance(scope, &body, &source) {
            // Keep even explicit reminders inside the guide. The agent must
            // check this revision, including the directive, before reading it.
            guide["local_guidance"] = serde_json::json!({
                "line":advice["line"], "guide_sha256":advice["guide_sha256"],
                "action_authorized":false
            });
        }
        guide["source"] = source.into();
        guide["sha256"] = digest.into();
        guide["match_line"] = line.into();
        guides.push(guide);
    }
    if let Some((_, index, pointer)) = highlight {
        guides[index]["attention"] = pointer;
    }
    let patterns = if suggest && topic.is_some() {
        decisions::recurring(today, scope, &guides, &evidence)
    } else {
        vec![]
    };
    Ok((guides, patterns))
}

fn date(db: &Connection, value: Option<String>) -> Result<Option<String>> {
    if let Some(v) = &value {
        let normalized: Option<String> =
            db.query_row("SELECT date(?,'+0 days')", [v], |row| row.get(0))?;
        ensure!(
            normalized.as_ref() == Some(v),
            "use a valid UTC date in YYYY-MM-DD format"
        );
    }
    Ok(value)
}

struct Filter {
    scope: String,
    query: Option<String>,
    since: Option<String>,
    until: Option<String>,
    offset: u32,
    full: bool,
}

// Scope filters narrow the existing workspace permission. A partial release
// must not bring a formerly mixed-project handoff into a narrower view.
// The ledger expands aliases for collision detection. Check every recorded
// reservation, including those later released, under its original policy.
/// Share the local reader's parsing rules with a selected client. A topic
/// highlights lines inside an approved document. It never removes a hold.
pub(crate) fn selected_focus(today: &str, body: &str, topic: Option<&str>) -> serde_json::Value {
    let mut report = crate::direction::direction(today, body);
    attention::annotate(today, &mut report);
    if let Some(topic) = topic {
        report["matching_lines"] = serde_json::json!(focus::relevant(&report, topic));
    }
    report
}

// A changed policy must never introduce a new path to old work.
pub(crate) fn permits(
    db: &Connection,
    id: &str,
    key: &str,
    aliases: &work::ScopeAliases,
    policy: &str,
) -> Result<bool> {
    let mut aliases_used = false;
    let mut recorded = db.prepare_cached(
        "SELECT json_extract(note,'$.policy'),json_extract(note,'$.inputs')
         FROM events WHERE job=?1 AND action='scope-aliases'",
    )?;
    let mut events = recorded.query([id])?;
    while let Some(event) = events.next()? {
        aliases_used = true;
        let same_policy = event.get::<_, String>(0)? == policy;
        let inputs: Vec<String> = serde_json::from_str(&event.get::<_, String>(1)?)?;
        if inputs.is_empty() {
            return Ok(false);
        }
        for input in inputs {
            if scope_key(&input).is_err() {
                return Ok(false);
            }
            if work::covers(key, &input) {
                continue;
            }
            if !same_policy {
                return Ok(false);
            }
            let expanded = aliases.expand(&input)?;
            let mut equivalent = false;
            for path in &expanded {
                // A broad reservation also locks aliases below it. Those
                // children do not represent the entire original reservation.
                if work::covers(key, path) && aliases.expand(path)? == expanded {
                    equivalent = true;
                    break;
                }
            }
            if !equivalent {
                return Ok(false);
            }
        }
    }
    let mut q = db.prepare_cached(
        "SELECT path FROM scopes WHERE job=?1
         UNION ALL SELECT substr(note,1,instr(note,' · retained ')-1)
         FROM events WHERE job=?1 AND action='release'",
    )?;
    let mut found = false;
    for path in q.query_map([id], |r| r.get::<_, String>(0))? {
        let path = path?;
        if scope_key(&path).is_err() || (!aliases_used && !work::covers(key, &path)) {
            return Ok(false);
        }
        found = true;
    }
    Ok(found)
}

fn jobs(db: &Connection, root: &Path, filter: Filter, page: &mut Edition) -> Result<()> {
    let mut q = db.prepare(
        "SELECT j.id, j.brief, j.owner, j.state, datetime(e.at,'unixepoch'),
             (SELECT digest FROM events WHERE job=j.id AND digest IS NOT NULL ORDER BY rowid DESC LIMIT 1),
             EXISTS(SELECT 1 FROM events n WHERE n.job=j.id AND n.action='note'
                    AND n.rowid>coalesce((SELECT max(rowid) FROM events WHERE job=j.id AND digest IS NOT NULL),0))
         FROM jobs j JOIN events e ON e.rowid=(SELECT max(rowid) FROM events WHERE job=j.id)
         WHERE EXISTS (SELECT 1 FROM scopes s WHERE s.job=j.id AND instr(s.path||'/',?1||'/')=1)
           AND (?2 IS NULL OR date(e.at,'unixepoch')>=?2)
           AND (?3 IS NULL OR date(e.at,'unixepoch')<=?3)
           AND (?4=0 OR j.state='done')
         ORDER BY e.rowid DESC")?;
    let mut rows = q.query(rusqlite::params![
        filter.scope,
        filter.since,
        filter.until,
        filter.full
    ])?;
    let aliases = work::checked_aliases(db, root)?;
    let policy = aliases.digest();
    let text = filter.query.unwrap_or_default().to_lowercase();
    let mut skip = filter.offset;
    let mut used = 0;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let needs_review: bool = row.get(6)?;
        let title: String = if needs_review {
            "Newer note requires review".to_owned()
        } else {
            row.get(1)?
        };
        if !work::valid(&id)
            || !work::file_safe(&id)
            || !(id.to_lowercase().contains(&text) || title.to_lowercase().contains(&text))
            || !permits(db, &id, &filter.scope, &aliases, &policy)?
        {
            continue;
        }
        if skip > 0 {
            skip -= 1;
            continue;
        }
        if page.entries.len() == PAGE {
            page.next_offset = Some(filter.offset.saturating_add(PAGE as u32));
            break;
        }
        let source = handoff::relative(db, root, &id)?;
        let revision: Option<String> = row.get(5)?;
        let mut body = None;
        let freshness = if needs_review {
            // A hold can be added without changing the original handoff's bytes.
            "review_required"
        } else {
            match document(root, &source) {
                Ok((content, digest, _)) if revision.as_ref() == Some(&digest) => {
                    if filter.full {
                        used += content.len();
                        ensure!(
                            used <= 8 * LIMIT,
                            "select a narrower scope to read up to eight MiB"
                        );
                        body = Some(content);
                    }
                    "current"
                }
                Ok(_) if revision.is_some() => "changed",
                Ok(_) => "unverified",
                Err(_) => "unavailable",
            }
        };
        let mut revisions = Vec::new();
        if body.is_some() {
            revisions = db
                .prepare_cached(
                    "SELECT datetime(at,'unixepoch'),action,owner,digest FROM events
                WHERE job=? AND digest IS NOT NULL ORDER BY rowid",
                )?
                .query_map([&id], |r| {
                    Ok(Revision {
                        recorded_utc: r.get(0)?,
                        event: r.get(1)?,
                        owner: r.get(2)?,
                        digest: r.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
        }
        page.entries.push(Entry {
            id,
            title: title.chars().take(180).collect(),
            source,
            revision,
            body,
            revisions,
            landmarks: vec![],
            direction: None,
            freshness,
            owner: Some(row.get(2)?),
            state: row.get(3)?,
            recorded_utc: row.get(4)?,
        });
    }
    Ok(())
}

fn add_notes(db: &Connection, root: &Path, page: &mut Edition, notes: Vec<String>) -> Result<()> {
    ensure!(notes.len() <= 32, "choose at most 32 notes");
    let projects = setup::load(root)?.projects;
    let scope = page.scope.replace('\\', "/");
    ensure!(
        scope
            .strip_prefix(&format!("{projects}/"))
            .is_some_and(|s| !s.is_empty()),
        "select one project under the configured projects directory"
    );
    let mut used = 0;
    for note in notes {
        let note = note.replace('\\', "/");
        ensure!(
            note.to_ascii_lowercase().ends_with(".md"),
            "select a Markdown file under the project"
        );
        let source = format!("{scope}/{note}");
        ensure!(
            !page.entries.iter().any(|e| e.source == source),
            "select each note once"
        );
        let (body, digest, modified) = document(root, &source)?;
        used += body.len();
        ensure!(used <= 8 * LIMIT, "select up to eight MiB of notes");
        let title = body
            .lines()
            .find_map(|s| s.strip_prefix("# "))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&note)
            .chars()
            .take(180)
            .collect();
        let recorded_utc = db.query_row(
            "SELECT datetime(?,'unixepoch')",
            [i64::try_from(modified)?],
            |r| r.get(0),
        )?;
        page.entries.push(Entry {
            id: format!("note:{note}"),
            title,
            source,
            recorded_utc,
            owner: None,
            state: "note".into(),
            freshness: "selected",
            revision: Some(digest),
            body: Some(body),
            revisions: vec![],
            landmarks: vec![],
            direction: None,
        });
    }
    Ok(())
}

// Resolve against the selected records in memory only. A missing endpoint
// cannot create an edge, contribute a title or cause another filesystem read.
fn target(index: &BTreeMap<&str, usize>, source: &str, raw: &str) -> Option<usize> {
    let raw = raw.trim().split('#').next()?;
    if let Some(id) = raw.strip_prefix("job:") {
        return index.get(id).copied();
    }
    if raw.contains([':', '\\', '?']) || raw.starts_with('/') || raw.is_empty() {
        return None;
    }
    let mut parts = source.split('/').collect::<Vec<_>>();
    parts.pop();
    let raw = raw.replace("%20", " ");
    for part in raw.split('/') {
        match part {
            ".." => {
                parts.pop()?;
            }
            "." => {}
            part => parts.push(part),
        }
    }
    let key = parts.join("/");
    index.get(key.as_str()).copied()
}

// A correction can occur in the very last sentence. Keep the full source and
// provide navigation to explicit holds, context and matching lines.
fn mark(entry: &mut Entry, focus: Option<&str>) {
    let Some(body) = &entry.body else { return };
    for (i, line) in body.lines().enumerate() {
        let trimmed = line.trim().trim_start_matches("- ");
        let kind = match trimmed.split_once(':').map(|(k, _)| k) {
            Some("Blocked" | "Hold" | "Restriction" | "Exception" | "Withdrawn") => "Review first",
            Some("Applied" | "Effective") => "Effective date",
            Some("Author") => "Attribution",
            Some(
                "Decision" | "Correction" | "Reason" | "Proposal" | "Observation" | "Instruction",
            ) => "Context",
            _ if focus.is_some_and(|needle| line.to_lowercase().contains(needle)) => "Match",
            _ => continue,
        };
        entry.landmarks.push(Landmark { line: i + 1, kind });
    }
}

fn connect_entries(page: &mut Edition) {
    let mut index = BTreeMap::new();
    for (i, e) in page.entries.iter().enumerate() {
        if e.body.is_some() {
            index.insert(e.source.as_str(), i);
            if e.owner.is_some() {
                index.insert(e.id.as_str(), i);
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for (from, e) in page.entries.iter().enumerate() {
        let Some(body) = &e.body else { continue };
        let mut code = false;
        for (num, line) in body.lines().enumerate() {
            let line = line.trim();
            if line.starts_with("```") || line.starts_with("~~~") {
                code = !code;
                continue;
            }
            if code {
                continue;
            }
            let (relation, value) = match line.trim_start_matches("- ").split_once(':') {
                Some(("Corrects", v)) => ("corrects", v),
                Some(("Supersedes", v)) => ("supersedes", v),
                Some(("Depends on", v)) => ("depends on", v),
                Some(("Source", v)) => ("draws from", v),
                _ => ("references", line),
            };
            let mut add = |v: &str| {
                if let Some(to) = target(&index, &e.source, v)
                    && to != from
                    && seen.insert((from, to, relation))
                {
                    page.connections.push(ConnectionLink {
                        from,
                        to,
                        relation,
                        line: Some(num + 1),
                    });
                }
            };
            if relation != "references" && !value.contains("](") {
                add(value);
            }
            for part in value.split("](").skip(1) {
                if let Some((path, _)) = part.split_once(')') {
                    add(path);
                }
            }
        }
    }
}

fn edition(db: &Connection, root: &Path, command: Command) -> Result<(Edition, bool, bool)> {
    let mut page = Edition {
        generated_utc: db.query_row("SELECT datetime('now')", [], |r| r.get(0))?,
        notice: NOTICE,
        scope: String::new(),
        entries: Vec::new(),
        next_offset: None,
        connections: Vec::new(),
    };
    let plan = setup::load(root)?;
    let local = matches!(plan.work, work::Backend::Local { .. });
    let key = match &command {
        Command::History { scope, .. } | Command::View { scope, .. } => scope_key(scope)?,
    };
    ensure!(
        key != plan.projects.to_lowercase(),
        "choose one project under the projects folder"
    );
    let (json, html) = match command {
        Command::History {
            scope,
            query,
            offset,
            since,
            until,
            json,
        } => {
            ensure!(local, "query history on the authoritative local ledger");
            let since = date(db, since)?;
            let until = date(db, until)?;
            ensure!(
                !matches!((&since,&until),(Some(a),Some(b)) if a>b),
                "invalid date range"
            );
            page.scope = scope;
            jobs(
                db,
                root,
                Filter {
                    scope: key,
                    query,
                    offset,
                    since,
                    until,
                    full: false,
                },
                &mut page,
            )?;
            (json, false)
        }
        Command::View {
            scope,
            notes,
            notes_only,
            focus,
            offset,
            html,
            json,
            ..
        } => {
            page.scope = scope;
            if !notes_only {
                ensure!(
                    local,
                    "use --notes-only or read history on the authoritative ledger"
                );
                jobs(
                    db,
                    root,
                    Filter {
                        scope: key,
                        query: None,
                        offset,
                        since: None,
                        until: None,
                        full: true,
                    },
                    &mut page,
                )?;
            }
            if !notes.is_empty() {
                add_notes(db, root, &mut page, notes)?;
            }
            page.entries
                .sort_by(|a, b| b.recorded_utc.cmp(&a.recorded_utc));
            let focus = focus.map(|s| s.trim().to_lowercase());
            ensure!(focus.as_deref() != Some(""), "give a nonempty phrase");
            for entry in &mut page.entries {
                mark(entry, focus.as_deref());
                if let Some(body) = &entry.body {
                    entry.direction = focus::analyze(&page.generated_utc[..10], body);
                }
            }
            connect_entries(&mut page);
            (json, html)
        }
    };
    Ok((page, json, html))
}

// Map input goes through edition(), including scope, permissions, digest and note
// checks. Additional projects are always explicit notes-only selections.
fn map_pages(root: &Path, db: &Connection, command: &Command) -> Result<Vec<Edition>> {
    let Command::View {
        scope,
        notes,
        notes_only,
        offset,
        focus,
        also,
        ..
    } = command
    else {
        unreachable!("only a reader view has a map")
    };
    ensure!(also.len() < 8, "choose up to eight projects");
    ensure!(
        also.is_empty() || *notes_only,
        "use --notes-only to combine projects"
    );
    ensure!(
        notes.len() * (1 + also.len()) <= 32,
        "choose at most 32 notes in total"
    );
    let mut pages = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut bytes = 0;
    for project in std::iter::once(scope).chain(also) {
        ensure!(seen.insert(scope_key(project)?), "select each project once");
        let (page, _, _) = edition(
            db,
            root,
            Command::View {
                scope: project.clone(),
                notes: notes.clone(),
                offset: *offset,
                notes_only: *notes_only,
                focus: focus.clone(),
                html: false,
                json: false,
                map: false,
                also: vec![],
            },
        )?;
        for entry in &page.entries {
            if entry.owner.is_none() {
                bytes += entry.body.as_ref().map_or(0, String::len);
            }
        }
        ensure!(
            bytes <= 8 * LIMIT,
            "select up to eight MiB of notes in total"
        );
        pages.push(page);
    }
    Ok(pages)
}

fn map_html(pages: &[Edition], mut model: serde_json::Value) -> Result<String> {
    // Keep the verified text in this snapshot only. A withheld entry has no
    // body and cannot be opened. Preserve indices across omitted entries.
    model["sources"] = pages
        .iter()
        .flat_map(|p| &p.entries)
        .map(|e| {
            if e.body.is_some() {
                serde_json::json!({"source":e.source,"revision":e.revision,"body":e.body})
            } else {
                serde_json::Value::Null
            }
        })
        .collect::<Vec<_>>()
        .into();
    // The JSON element is raw text in HTML. Escape '<' even in titles and
    // filenames, and insert the serialized data last to keep it inert.
    let data = serde_json::to_string(&model)?.replace('<', "\\u003c");
    Ok(include_str!("../assets/memory/map/index.html")
        .replace(
            "<span class=\"wordmark\">Memory</span>",
            concat!(
                "<span class=\"wordmark\">",
                include_str!("../assets/memory/map/wordmark.svg"),
                "</span>"
            ),
        )
        .replace(
            "<!-- STYLE -->",
            include_str!("../assets/memory/map/view.css"),
        )
        .replace(
            "<!-- SCRIPT -->",
            include_str!("../assets/memory/map/view.js"),
        )
        .replace("<!-- DATA -->", &data))
}

pub fn run(root: &Path, db: &Connection, command: Command) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    if let Command::View {
        map: true, json, ..
    } = &command
    {
        let pages = map_pages(root, &tx, &command)?;
        tx.commit()?;
        let model = graph::build(&pages);
        if *json {
            println!("{}", serde_json::to_string(&model)?);
        } else {
            println!("{}", map_html(&pages, model)?);
        }
        return Ok(());
    }
    let (page, json, html) = edition(&tx, root, command)?;
    tx.commit()?;
    if json {
        println!("{}", serde_json::to_string(&page)?);
    } else if html {
        println!("{}", render::html(&page));
    } else {
        print!("{}", render::text(&page));
    }
    Ok(())
}
