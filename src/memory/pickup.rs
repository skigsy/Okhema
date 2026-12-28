// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! One verified response for an explicit set of exact claims in this workspace.
use super::*;

// Only the exact reservation supplied by the writer can select a private handoff.
// Scope aliases can reserve extra paths for coordination, including other projects.
fn job_for_scope(db: &Connection, root: &Path, scope: &str) -> Result<String> {
    let key = work::scope(scope)?;
    let aliases = work::checked_aliases(db, root)?;
    let job: String = db
        .prepare("SELECT job FROM scopes JOIN jobs ON id=job WHERE path=? AND state='active'")?
        .query_one([&key], |row| row.get(0))
        .context("pickup needs one active job with this exact scope")?;
    if !aliases.digest().is_empty() {
        let inputs: String = db.query_row(
            "SELECT json_extract(note,'$.inputs') FROM events WHERE job=? AND action='scope-aliases' ORDER BY rowid DESC LIMIT 1",
            [&job], |row| row.get(0),
        )?;
        ensure!(
            serde_json::from_str::<Vec<String>>(&inputs)?.contains(&key),
            "use the original claimed scope"
        );
    }
    Ok(job)
}

type Selection = (Reference, Vec<u8>);

// Resolve only the supplied scopes and scan the reference directory once per pass.
fn selections(
    db: &Connection,
    root: &Path,
    dir: &Path,
    workspace: &str,
    scope: &str,
    with: &[String],
) -> Result<Vec<Selection>> {
    ensure!(with.len() <= 4, "include at most four related scopes");
    let mut jobs = Vec::new();
    for path in std::iter::once(scope).chain(with.iter().map(String::as_str)) {
        let job = job_for_scope(db, root, path)?;
        ensure!(!jobs.contains(&job), "use one scope per job");
        jobs.push(job);
    }
    let mut selected: Vec<_> = jobs.iter().map(|_| None).collect();
    visit_references(dir, workspace, |item, bytes| {
        if let Some(i) = jobs.iter().position(|job| *job == item.job) {
            ensure!(
                selected[i].is_none(),
                "multiple selections for this job. Review their limits"
            );
            selected[i] = Some((item, bytes));
        }
        Ok(())
    })?;
    selected
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .context("missing selection. Keep current holds in force")
}

pub(super) fn visit_references(
    dir: &Path,
    workspace: &str,
    mut visit: impl FnMut(Reference, Vec<u8>) -> Result<()>,
) -> Result<()> {
    check_dir(dir)?;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            continue;
        }
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .context("invalid memory name")?;
        check_name(name)?;
        let (item, bytes) = load(&path, name)?;
        ensure!(
            item.workspace == workspace,
            "reference belongs to another workspace"
        );
        visit(item, bytes)?;
    }
    Ok(())
}

pub(super) fn validate(query: Option<(&str, Option<&str>)>) -> Result<()> {
    if let Some((words, alternate)) = query {
        ensure!(
            !words.trim().is_empty() && words.chars().count() <= 256,
            "use a short topic (1 to 256 characters)"
        );
        if let Some(words) = alternate {
            ensure!(
                !words.trim().is_empty() && words.chars().count() <= 256,
                "use a short alternate (1 to 256 characters)"
            );
        }
    }
    Ok(())
}

pub(super) fn read(
    db: &Connection,
    root: &Path,
    dir: &Path,
    workspace: &str,
    scope: &str,
    with: &[String],
    query: Option<(&str, Option<&str>)>,
) -> Result<Value> {
    validate(query)?;
    let before = selections(db, root, dir, workspace, scope, with)?;
    let mut results = Vec::new();
    for (item, _) in &before {
        results.push(evidence(db, root, item)?);
    }
    // Withhold the entire response if even a duplicate is paused, stale or ambiguous.
    let after = selections(db, root, dir, workspace, scope, with)?;
    let mut seen = std::collections::HashMap::new();
    for (((item, bytes), (_, latest)), result) in before.into_iter().zip(after).zip(&mut results) {
        let path = dir.join(format!("{}.json", item.name));
        ensure!(
            bytes == latest && bytes == read_file(&path, MAX_REFERENCE)?,
            "selection changed during pickup"
        );
        let result = &mut result.meta;
        let digest = result["sha256"]
            .as_str()
            .context("missing digest")?
            .to_owned();
        let first = seen
            .entry(digest)
            .or_insert_with(|| result["source"].clone());
        if *first != result["source"] {
            result["same_as"] = first.clone();
        }
        let stamp = receipt(db, &item.job, &bytes)?;
        describe(result, item, stamp);
    }
    annotate(db, &mut results, query)?;
    let mut records = results.into_iter().map(recall::Evidence::finish);
    let mut primary = records.next().context("missing primary selection")?;
    if !with.is_empty() {
        primary["related"] = Value::Array(records.collect());
    }
    Ok(primary)
}

pub(super) fn annotate(
    db: &Connection,
    results: &mut [recall::Evidence],
    query: Option<(&str, Option<&str>)>,
) -> Result<()> {
    if let Some((topic, alternate)) = query {
        let (today, until): (String, String) =
            db.query_row("SELECT date('now'), date('now','+14 days')", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
        if let Some(check) = context::check(results, topic, &today, &until) {
            results[0].meta["check"] = check;
        }
        if let Some(other) = alternate {
            results[0].meta["search"] = context::search(results, topic, other, &today);
        }
    }
    Ok(())
}
