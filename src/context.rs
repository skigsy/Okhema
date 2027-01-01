// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Selected context has no discovery operation. A note is an exact project
//! document and revision. A job grant never broadens the original reservation.
//! All information here is evidence, including text that looks like commands.
use crate::{
    clients::Grant, enrolled, fsutil, handoff, insights, memory, profile, reader, setup, work,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path, time::Duration};

const LIMIT: usize = 64 * 1024;
const MISSING: &str = "context unavailable";
const NOTICE: &str =
    "Selected evidence only. Check all holds and the original source before acting.";

fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s))
}

fn ledger(root: &Path, shared: bool) -> Result<Connection> {
    ensure!(!root.join(".okhema/remote.json").try_exists()?, MISSING);
    let plan = setup::load(root)?;
    ensure!(matches!(plan.work, work::Backend::Local { .. }), MISSING);
    let db = if let Some(db) = enrolled::open(root)? {
        ensure!(shared, MISSING);
        enrolled::client_pin(root)?;
        db
    } else {
        ensure!(!shared, MISSING);
        let db =
            Connection::open_with_flags(root.join(crate::DB), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        ensure!(crate::version(&db)? == crate::VERSION, MISSING);
        db
    };
    db.busy_timeout(Duration::from_secs(2))?;
    crate::plugins::guard(&db, &plan)?;
    Ok(db)
}

// The configured project name is case sensitive even on a folding filesystem.
// Reject ambiguous spellings instead of resolving another project via an alias.
pub(crate) fn project(root: &Path, scope: &str) -> Result<String> {
    let projects = setup::load(root)?.projects;
    let key = reader::scope_key(scope)?;
    let project = scope
        .strip_prefix(&format!("{projects}/"))
        .context(MISSING)?;
    ensure!(
        !project.contains(['/', '\\']) && scope.len() <= 256,
        MISSING
    );
    let dir = root.join(&projects);
    let path = dir.join(project);
    setup::check_dir(&dir)?;
    setup::check_dir(&path)?;
    ensure!(
        path.is_dir()
            && !path.join(".okhema").try_exists()?
            && !fsutil::should_skip_dir(&path, project),
        MISSING
    );
    let mut found = false;
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        if name.to_string_lossy().to_lowercase() == project.to_lowercase() {
            ensure!(name == project && !found, MISSING);
            found = true;
        }
    }
    ensure!(found, MISSING);
    let aliases = work::ScopeAliases::load(root)?;
    let prefix = format!("{}/", projects.to_lowercase());
    for alias in aliases.expand(&key)? {
        ensure!(alias == key || !alias.starts_with(&prefix), MISSING);
    }
    Ok(key)
}

struct Note {
    label: String,
    reference: String,
    body: String,
    revision: String,
}

fn notes(root: &Path, grant: &Grant) -> Result<Vec<Note>> {
    project(root, &grant.scope)?;
    ensure!(grant.sources.len() <= 16, "choose up to 16 notes");
    let mut used = BTreeSet::new();
    let mut total = 0;
    grant
        .sources
        .iter()
        .map(|label| {
            ensure!(
                label.len() <= 256
                    && label.to_ascii_lowercase().ends_with(".md")
                    && used.insert(label.to_lowercase()),
                "use unique project-relative Markdown notes"
            );
            let path = format!("{}/{label}", grant.scope);
            let (body, revision, _) = reader::document(root, &path)?;
            total += body.len();
            ensure!(total <= 1024 * 1024, "select up to one MiB");
            Ok(Note {
                label: label.clone(),
                reference: digest(&format!("note:{path}")),
                body,
                revision,
            })
        })
        .collect()
}

pub fn revisions(root: &Path, grant: &Grant) -> Result<Vec<String>> {
    Ok(notes(root, grant)?
        .into_iter()
        .map(|n| n.revision)
        .collect())
}

fn approved(root: &Path, grant: &Grant) -> Result<Vec<Note>> {
    let selected = notes(root, grant)?;
    ensure!(
        selected.iter().map(|n| &n.revision).eq(&grant.revisions),
        MISSING
    );
    Ok(selected)
}

// Check all current and released paths. A historical alias or a narrowed
// reservation must not make a mixed job visible through its latest scope.
pub(crate) fn job_state(db: &Connection, root: &Path, job: &str, key: &str) -> Result<String> {
    let aliases = work::checked_aliases(db, root)?;
    ensure!(
        work::valid(job)
            && work::file_safe(job)
            && reader::permits(db, job, key, &aliases, &aliases.digest())?,
        MISSING
    );
    let paths = work::paths(db, job)?;
    ensure!(
        paths == aliases.expand(key)? && paths.iter().any(|p| p == key),
        MISSING
    );
    if !aliases.digest().is_empty() {
        let mut q=db.prepare("SELECT json_extract(note,'$.policy'), json_extract(note,'$.inputs') FROM events WHERE job=? AND action='scope-aliases'")?;
        let mut rows = q.query([job])?;
        let mut recorded = false;
        while let Some(row) = rows.next()? {
            let inputs: Vec<String> = serde_json::from_str(&row.get::<_, String>(1)?)?;
            ensure!(
                row.get::<_, String>(0)? == aliases.digest() && inputs == [key],
                MISSING
            );
            recorded = true;
        }
        ensure!(recorded, MISSING);
    }
    Ok(db.query_row(
        "SELECT state FROM jobs WHERE id=? AND state IN ('done','active')",
        [job],
        |r| r.get(0),
    )?)
}

pub fn validate(root: &Path, grant: &Grant) -> Result<()> {
    let db = ledger(root, grant.enrolled)?;
    let key = project(root, &grant.scope)?;
    approved(root, grant)?;
    let has = |name: &str| grant.capabilities.iter().any(|c| c == name);
    ensure!(
        grant.sources.is_empty() || has("memory_focus"),
        "project notes require memory_focus"
    );
    ensure!(
        !has("memory_focus") || !grant.sources.is_empty(),
        "select at least one project note"
    );
    ensure!(
        !has("memory_pickup") || !grant.enrolled,
        "pickup requires Solo"
    );
    ensure!(
        !(has("work_context") || has("memory_pickup")) || !grant.jobs.is_empty(),
        "select a job"
    );
    ensure!(
        !has("profile_preview") || !grant.topics.is_empty(),
        "select a profile topic"
    );
    ensure!(grant.jobs.len() <= 8, "select up to eight jobs");
    for job in &grant.jobs {
        if grant.enrolled {
            enrolled::selected_status(root, job, &key)?;
        } else {
            job_state(&db, root, job, &key)?;
        }
    }
    Ok(())
}

fn today(db: &Connection) -> Result<String> {
    Ok(db.query_row("SELECT date('now')", [], |r| r.get(0))?)
}

// Withdrawals invalidate the complete chain, including evidence and reasons.
// Keep the line coordinates for inspection without returning withdrawn text.
fn analyze(note: &Note, date: &str) -> Result<Value> {
    let mut view = reader::selected_focus(date, &note.body);
    ensure!(view["incomplete"] == false, MISSING);
    let decisions = insights::selected(&note.body).context(MISSING)?;
    let mut withdrawn = BTreeSet::new();
    for row in decisions.iter().rev() {
        if row["kind"] == "withdrawn" {
            withdrawn.insert(row["prior"].as_u64().context(MISSING)?);
        } else if row["line"].as_u64().is_some_and(|n| withdrawn.contains(&n))
            && let Some(prior) = row["prior"].as_u64()
        {
            withdrawn.insert(prior);
        }
    }
    // A direction may refer to a task the decision reader did not label.
    for group in ["earlier", "review", "current", "follow_ups"] {
        let rows = view[group].as_array_mut().context(MISSING)?;
        for row in rows.iter_mut().rev() {
            if row["kind"] == "withdrawn" {
                // A conditional decision may be unresolved as a direction.
                // Only a withdrawal at this same source line may bind it.
                let prior = row["prior"]
                    .as_u64()
                    .or_else(|| {
                        decisions
                            .iter()
                            .find(|d| d["kind"] == "withdrawn" && d["line"] == row["line"])
                            .and_then(|d| d["prior"].as_u64())
                    })
                    .context(MISSING)?;
                withdrawn.insert(prior);
            }
            if row["line"].as_u64().is_some_and(|n| withdrawn.contains(&n)) {
                if let Some(prior) = row["prior"].as_u64() {
                    withdrawn.insert(prior);
                }
                *row = json!({"line":row["line"],"kind":"withdrawn"});
            }
        }
    }
    let retired_choice = decisions.iter().any(|row| {
        row["kind"] == "decision" && row["line"].as_u64().is_some_and(|n| withdrawn.contains(&n))
    });
    let mut standalone = BTreeSet::new();
    let mut trails = Vec::new();
    for row in decisions {
        if withdrawn.contains(&row["line"].as_u64().context(MISSING)?)
            || row["kind"] == "withdrawn"
            || row["kind"] == "preference"
            || row["kind"] == "observation"
        {
            continue;
        }
        if matches!(
            row["kind"].as_str(),
            Some("decision" | "correction" | "hold" | "exception")
        ) || row["links"].as_array().is_some_and(|v| !v.is_empty())
        {
            if row["kind"] == "decision" && row["active"] == true && row.get("date").is_none() {
                standalone.insert(row["line"].as_u64().context(MISSING)?);
            }
            trails.push(json!({"line":row["line"],"kind":row["kind"],"text":row["text"],"prior":row["prior"],"links":row["links"]}));
        }
    }
    // Annotate only retained records. Never infer that a conditional
    // replacement is safe to act on, or reintroduce withdrawn evidence.
    let mut corrections = std::collections::BTreeMap::<u64, Vec<u64>>::new();
    for row in &trails {
        if row["kind"] == "correction"
            && let Some(prior) = row["prior"].as_u64()
        {
            let line = row["line"].as_u64().context(MISSING)?;
            corrections.entry(prior).or_default().push(line);
        }
    }
    for row in &mut trails {
        if let Some(lines) = corrections.get(&row["line"].as_u64().context(MISSING)?) {
            row["corrected_by"] = json!(lines);
        }
    }
    // One unambiguous decision can be shown as a current statement.
    // Keep conditional replacements in review. A revision pointer says
    // which text to inspect and never authorizes it.
    let choices: Vec<_> = trails
        .iter()
        .filter(|row| row["kind"] == "decision")
        .collect();
    if retired_choice && choices.is_empty() {
        // The remaining instructions can depend on the withdrawn choice.
        // Expose a review signal without quoting the retired record.
        view["decision_withdrawn"] = json!(true);
    }
    if let [choice] = choices.as_slice() {
        let mut head = choice["line"].as_u64().context(MISSING)?;
        let mut fork = false;
        while let Some(next) = corrections.get(&head) {
            if next.len() != 1 || next[0] <= head {
                fork = true;
                break;
            }
            head = next[0];
        }
        if !fork {
            view["latest_decision_line"] = json!(head);
        }
        if !fork
            && choice["line"] == head
            && standalone.contains(&head)
            && !trails.iter().any(|r| {
                matches!(
                    r["kind"].as_str(),
                    Some("correction" | "hold" | "exception")
                )
            })
            && view["review"].as_array().context(MISSING)?.is_empty()
        {
            let value = choice["text"].as_str().context(MISSING)?;
            let alternatives = value
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| word.eq_ignore_ascii_case("or"));
            if alternatives {
                view["review"].as_array_mut().context(MISSING)?.push(json!({
                    "line":head,"kind":"decision","text":value,"reason":"alternatives"
                }));
            } else {
                view["current"]
                    .as_array_mut()
                    .context(MISSING)?
                    .push(json!({
                        "line":head,"kind":"decision","text":value,
                        "comparison":["decision",value.trim_end_matches('.').to_ascii_lowercase()]
                    }));
            }
        }
    }
    view["decisions"] = json!(trails);
    view["source_ref"] = json!(note.reference);
    view["revision"] = json!(note.revision);
    view["label"] = json!(note.label);
    Ok(view)
}

// A request to check a selected document and that document's own statement
// answer different questions. Require one whole selected path within a
// review request. A mere mention in an ordinary choice does not suffice.
fn check_reference<'a>(text: &str, own: &str, sources: &'a [String]) -> Option<&'a str> {
    let (_, body) = text.split_once(':')?;
    let (verb, rest) = body.trim().split_once(char::is_whitespace)?;
    if !matches!(
        verb.to_ascii_lowercase().as_str(),
        "inspect" | "read" | "review" | "verify" | "check" | "consult" | "compare"
    ) {
        return None;
    }
    let object = rest.trim_start();
    let mut matches = sources.iter().filter(|source| {
        source.as_str() != own
            && object.match_indices(source.as_str()).any(|(start, name)| {
                let before = &object[..start];
                let after = &object[start + name.len()..];
                (before.is_empty() || before.ends_with(char::is_whitespace))
                    && (after.is_empty()
                        || after == "."
                        || after.starts_with(char::is_whitespace)
                        || after.starts_with(','))
            })
    });
    let source = matches.next()?;
    matches.next().is_none().then_some(source)
}

fn focus(root: &Path, db: &Connection, grant: &Grant, topic: Option<&str>) -> Result<Vec<Value>> {
    let date = today(db)?;
    let mut rows: Vec<_> = approved(root, grant)?
        .iter()
        .map(|n| analyze(n, &date))
        .collect::<Result<_>>()?;
    for note in &mut rows {
        let own = note["label"].as_str().context(MISSING)?.to_owned();
        for row in note["current"].as_array_mut().context(MISSING)? {
            if row["kind"] == "decision"
                && let Some(source) =
                    check_reference(row["text"].as_str().context(MISSING)?, &own, &grant.sources)
            {
                row["check_source"] = json!(source);
                row["comparison"][0] = json!("document_check");
            }
        }
    }
    // Two selected documents are peers. A newer date or a later filename
    // must never break a tie between different goals.
    let subject = |row: &Value| row["comparison"][0].to_string();
    let mut current = std::collections::BTreeMap::<String, BTreeSet<String>>::new();
    for note in &rows {
        for row in note["current"].as_array().context(MISSING)? {
            current
                .entry(subject(row))
                .or_default()
                .insert(row["comparison"][1].as_str().context(MISSING)?.to_owned());
        }
    }
    for note in &mut rows {
        let prior = std::mem::take(note["current"].as_array_mut().context(MISSING)?);
        for mut row in prior {
            let conflicting = current[&subject(&row)].len() > 1;
            row.as_object_mut().context(MISSING)?.remove("comparison");
            if conflicting || note["decision_withdrawn"] == true {
                row["reason"] = json!(if conflicting {
                    "conflict"
                } else {
                    "decision_withdrawn"
                });
                note["review"].as_array_mut().context(MISSING)?.push(row);
            } else {
                note["current"].as_array_mut().context(MISSING)?.push(row);
            }
        }
        if let Some(topic) = topic {
            note["matching_lines"] = json!(reader::selected_matches(note, topic));
        }
        let current_lines: BTreeSet<_> = note["current"]
            .as_array()
            .context(MISSING)?
            .iter()
            .filter_map(|item| item["line"].as_u64())
            .collect();
        for row in note["decisions"].as_array_mut().context(MISSING)? {
            if row["kind"] == "correction" {
                row["review_required"] = json!(
                    row.get("corrected_by").is_none()
                        && !current_lines.contains(&row["line"].as_u64().context(MISSING)?)
                );
            }
        }
    }
    Ok(rows)
}

pub fn source(root: &Path, grant: &Grant, reference: &str) -> Result<(String, String)> {
    ensure!(
        grant.capabilities.iter().any(|s| s == "memory_focus"),
        MISSING
    );
    let db = ledger(root, grant.enrolled)?;
    let rows = focus(root, &db, grant, None)?;
    let note = rows
        .iter()
        .find(|n| n["source_ref"] == reference)
        .context(MISSING)?;
    let excerpt = serde_json::to_string(&note)?;
    ensure!(excerpt.len() <= LIMIT, MISSING);
    Ok((note["revision"].as_str().context(MISSING)?.into(), excerpt))
}

fn answer(scope: &str) -> Value {
    json!({"v":1,"status":"ready","scope":scope,"evidence":[],"limits":NOTICE,"action_authorized":false})
}

fn profile_advice(root: &Path, grant: &Grant, key: &str, topic: &str) -> Result<Value> {
    ensure!(grant.topics.iter().any(|t| t == topic), MISSING);
    let (preferences, _) = profile::preferences(root, key, &grant.id, None, None, false)?;
    let mut eligible = preferences.into_iter().filter(|p| p["topic"] == topic);
    let preference = eligible.next().context(MISSING)?;
    ensure!(eligible.next().is_none(), MISSING);
    let mut reply = answer(&grant.scope);
    reply["preference"] =
        json!({"topic":topic,"value":preference["value"],"except":preference["except"]});
    reply["evidence"] = json!([{"label":"Confirmed preference","revision":preference["revision"],
        "source_ref":digest(&format!("profile:{key}:{}:{topic}",grant.id))}]);
    Ok(reply)
}

fn text(value: &Value) -> Result<&str> {
    let s = value.as_str().context(MISSING)?;
    ensure!(
        !s.trim().is_empty() && s.len() <= 1024 && !s.chars().any(char::is_control),
        MISSING
    );
    Ok(s)
}

fn optional<'a>(value: &'a Value, field: &str) -> Result<Option<&'a str>> {
    value.get(field).map(text).transpose()
}

fn fingerprint(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
}

// Only the installed authority can provide a destination proof. Compare the
// complete intended operation, including its attempt and source revision.
// Receipt, destination and opaque transport details never leave this function.
fn shared_work(root: &Path, grant: &Grant, key: &str, job: &str) -> Result<Value> {
    let row = enrolled::selected_status(root, job, key)?;
    let phase = text(&row["phase"])?;
    ensure!(
        matches!(
            phase,
            "investigating"
                | "working"
                | "verifying"
                | "done"
                | "cancelled"
                | "abandoned"
                | "blocked"
        ),
        MISSING
    );
    let mut report = answer(&grant.scope);
    report["worker_state"] = json!(phase);
    report["outcome"] = json!("unverified");
    let id = digest(&format!("work:{key}:{job}"));
    let Some(context) = row.get("context") else {
        report["evidence"] =
            json!([{"label":"Worker state","source_ref":id,"revision":digest(phase)}]);
        return Ok(report);
    };
    ensure!(
        context["v"] == 1 && fingerprint(&context["revision"]),
        MISSING
    );
    let mut evidence =
        json!({"label":"Worker state","source_ref":id,"revision":context["revision"]});
    if let Some(hold) = optional(context, "hold")? {
        report["hold"] = json!(hold);
        report["status"] = json!("review");
    }
    let proof = &context["proof"];
    let intended = ["operation", "destination", "attempt"];
    for field in intended {
        text(&context[field])?;
    }
    let verified = phase == "done"
        && row["expired"] == 0
        && proof["effect"] == "verified"
        && proof["ticket"] == job
        && proof["revision"] == context["revision"]
        && fingerprint(&proof["receipt"])
        && intended.iter().all(|k| proof[*k] == context[*k]);
    if verified {
        report["outcome"] = json!("verified");
        evidence["proof_ref"] = json!(digest(&format!("proof:{job}:{}", proof["receipt"])));
    } else if phase == "done" {
        report["next"] = json!("Check the exact destination receipt before retrying.");
    }
    if report.get("hold").is_none()
        && row["expired"] == 0
        && verified
        && let Some(next) = optional(context, "next")?
    {
        report["next"] = json!(next);
    }
    report["evidence"] = json!([evidence]);
    Ok(report)
}

// Keep only coordinates from the pickup ranker, never raw paths or the full
// private pickup record. A long or stale checkpoint cannot suggest a next step.
fn checkpoint(view: &mut Value, selected: &Value, date: &str) -> Result<()> {
    let body = selected["handoff"].as_str().context(MISSING)?;
    let job = text(&selected["job"])?;
    let pinned = &selected["sha256"];
    ensure!(fingerprint(pinned), MISSING);
    let mut stamp = json!({"label":"Checkpoint","source_ref":digest(&format!("job:{job}")),
        "revision":pinned,"line_start":1,"line_end":body.lines().count()});
    if let Some(line) = selected["check"]["line"].as_u64() {
        stamp["match_line"] = line.into();
    }
    if let Some(rows) = selected["search"]["leads"].as_array() {
        stamp["matching_lines"] = json!(
            rows.iter()
                .filter_map(|v| v["line"].as_u64())
                .take(4)
                .collect::<Vec<_>>()
        );
    }
    view["evidence"]
        .as_array_mut()
        .context(MISSING)?
        .push(stamp);
    let summary = handoff::summarize(body);
    let directions = reader::selected_focus(date, body);
    ensure!(directions["incomplete"] == false, MISSING);
    ensure!(
        !directions["earlier"]
            .as_array()
            .context(MISSING)?
            .iter()
            .any(|row| row["kind"] == "withdrawn" || row["reason"] == "withdrawn"),
        MISSING
    );
    view["checkpoint"] = json!(summary.finished);
    if let Some(limits) = selected.get("limits") {
        view["limits"] = limits.clone();
    }
    if let Some(receipt) = selected.get("receipt") {
        view["receipt"] = receipt.clone();
    }
    let restrictions = directions["review"].as_array().context(MISSING)?;
    if !restrictions.is_empty() || summary.blocked.is_some() {
        view["status"] = json!("review");
        view["hold"] = json!({"blocked":summary.blocked,"restrictions":restrictions});
    } else if view["status"] == "ready" {
        view["next"] = json!(summary.next);
    }
    Ok(())
}

fn selected(
    db: &Connection,
    root: &Path,
    grant: &Grant,
    key: &str,
    topic: Option<&str>,
    alternate: Option<&str>,
    view: &mut Value,
) -> Result<()> {
    let pickup = memory::selected_pickup(db, root, &grant.scope, topic, alternate)?;
    let job = text(&pickup["job"])?;
    ensure!(
        grant.jobs.iter().any(|s| s == job) && job_state(db, root, job, key)? == "active",
        MISSING
    );
    checkpoint(view, &pickup, &today(db)?)?;
    view["worker_state"] = json!("active");
    Ok(())
}

fn assemble(root: &Path, db: &Connection, grant: &Grant, topic: Option<&str>) -> Result<Value> {
    let mut view = answer(&grant.scope);
    let evidence = focus(root, db, grant, topic)?;
    if evidence.iter().any(|n| {
        n["decision_withdrawn"] == true
            || n["review"].as_array().is_some_and(|rows| !rows.is_empty())
            || n["decisions"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row["review_required"] == true))
    }) {
        view["status"] = json!("review");
    }
    view["evidence"] = Value::Array(evidence);
    Ok(view)
}

fn bounded(reply: Value) -> Result<Value> {
    ensure!(serde_json::to_vec(&reply)?.len() <= LIMIT, MISSING);
    Ok(reply)
}

pub fn read(root: &Path, grant: &Grant, name: &str, args: &Value) -> Result<Value> {
    ensure!(
        grant.capabilities.iter().any(|c| c == name) && args["scope"] == grant.scope,
        MISSING
    );
    let allowed: &[&str] = match name {
        "memory_focus" | "profile_preview" => &["scope", "topic"],
        "memory_pickup" => &["scope", "topic", "alternate"],
        "work_context" => &["scope", "job"],
        _ => anyhow::bail!(MISSING),
    };
    ensure!(
        args.as_object()
            .context(MISSING)?
            .keys()
            .all(|s| allowed.contains(&s.as_str())),
        MISSING
    );
    let topic = optional(args, "topic")?;
    let alternate = optional(args, "alternate")?;
    ensure!(alternate.is_none() || topic.is_some(), MISSING);
    for term in topic.into_iter().chain(alternate) {
        ensure!(
            term.chars().count() <= 256
                && (grant.topics.is_empty() || grant.topics.iter().any(|t| t == term)),
            MISSING
        );
    }
    let key = project(root, &grant.scope)?;
    let db = ledger(root, grant.enrolled)?;
    let tx = db.unchecked_transaction()?;
    let mut view = if name == "profile_preview" {
        answer(&grant.scope)
    } else {
        assemble(root, &tx, grant, topic)?
    };
    match name {
        "memory_focus" => ensure!(!grant.sources.is_empty(), MISSING),
        "profile_preview" => view = profile_advice(root, grant, &key, topic.context(MISSING)?)?,
        "memory_pickup" => {
            ensure!(!grant.enrolled, MISSING);
            selected(&tx, root, grant, &key, topic, alternate, &mut view)?;
        }
        "work_context" => {
            let job = match optional(args, "job")? {
                Some(job) => job,
                None => {
                    ensure!(grant.jobs.len() == 1, MISSING);
                    &grant.jobs[0]
                }
            };
            ensure!(grant.jobs.iter().any(|id| id == job), MISSING);
            if grant.enrolled {
                let mut status = shared_work(root, grant, &key, job)?;
                if view["status"] == "review" {
                    status["status"] = json!("review");
                    if status["outcome"] == "verified" {
                        status.as_object_mut().context(MISSING)?.remove("next");
                    }
                }
                status["evidence"]
                    .as_array_mut()
                    .context(MISSING)?
                    .append(view["evidence"].as_array_mut().context(MISSING)?);
                view = status;
            } else {
                let state = job_state(&tx, root, job, &key)?;
                let update = memory::selected_job(&tx, root, job, state == "done")?;
                checkpoint(&mut view, &update, &today(&tx)?)?;
                view["worker_state"] = state.into();
                view["outcome"] = json!("unverified");
            }
        }
        _ => unreachable!(),
    }
    tx.commit()?;
    ensure!(revisions(root, grant)? == grant.revisions, MISSING);
    bounded(view)
}

pub fn owner(root: &Path, scope: &str, topic: Option<&str>) -> Result<Value> {
    if let Some(q) = topic {
        ensure!(!q.trim().is_empty() && q.len() <= 256, MISSING);
    }
    let key = project(root, scope)?;
    let shared = enrolled::open(root)?.is_some();
    let db = ledger(root, shared)?;
    let tx = db.unchecked_transaction()?;
    let mut grant = Grant::default();
    grant.scope = scope.to_owned();
    grant.enrolled = shared;
    for name in ["AGENTS.md", "STATUS.md", "README.md"] {
        match root.join(scope).join(name).symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            other => {
                other?;
            }
        }
        grant.sources.push(name.into());
    }
    grant.revisions = revisions(root, &grant)?;
    let mut reply = assemble(root, &tx, &grant, topic)?;
    if !shared
        && let Some(job) = tx
            .query_row(
                "SELECT job FROM jobs JOIN scopes ON job=id WHERE path=? AND state='active'",
                [&key],
                |row| row.get::<_, String>(0),
            )
            .optional()?
    {
        grant.jobs.push(job);
        let mut current = reply.clone();
        if selected(&tx, root, &grant, &key, topic, None, &mut current).is_ok() {
            reply = current;
        } else {
            reply["status"] = json!("review");
            reply["pickup"] = json!("unavailable");
        }
    }
    tx.commit()?;
    ensure!(revisions(root, &grant)? == grant.revisions, MISSING);
    bounded(reply)
}
