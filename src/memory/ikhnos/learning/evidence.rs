// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Only an explicit observation admits an archive. Recompute coverage from its
//! recorded values on every use. A "verified" label alone is insufficient.
use super::{Source, memory};
use crate::{handoff, work};
use anyhow::{Context, Result, ensure};
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io::ErrorKind, path::Path};

#[derive(Clone)]
pub(super) struct Batch {
    pub name: String,
    expected: BTreeSet<String>,
    observed: Vec<String>,
}

fn ids(text: &str) -> Option<Vec<String>> {
    let values: Vec<_> = text.split_ascii_whitespace().map(String::from).collect();
    ((1..=128).contains(&values.len()) && values.iter().all(|id| work::valid(id))).then_some(values)
}

// Observation still requires a human or agent to check the original.
// Treat common warning language conservatively. In a draft, a hold on
// printing or a failed material test can coexist with the ID check.
fn warning(text: &str, draft: bool) -> bool {
    // A line wrap need not start a new instruction.
    text.split(['.', '!', '?'])
        .any(|sentence| warning_sentence(sentence, draft))
}

fn warning_sentence(text: &str, draft: bool) -> bool {
    let mut caution = false;
    let mut method = false;
    for word in text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '\u{27}' | '\u{2019}')) {
        match word.to_ascii_lowercase().as_str() {
            "warning" | "warnings" | "regression" | "withdrawn" | "unsafe" | "unverified"
            | "paused" | "withheld" => return true,
            "blocked" | "failed" | "rejected" | "hold" | "held" | "stop" | "never" | "not"
            | "no" | "avoid" | "pause" | "withdraw" | "disable" | "forbidden" | "don't"
            | "don\u{2019}t" | "cannot" | "prohibited" => caution = true,
            "method" | "methods" | "check" | "checks" | "reuse" | "learn" | "learning"
            | "learned" | "guidance" | "procedure" | "ikhnos" | "coverage" => method = true,
            _ => {}
        }
    }
    caution && (!draft || method)
}

pub(super) fn draft_held(db: &Connection, job: &str, limits: &str) -> Result<bool> {
    if warning(limits, true) {
        return Ok(true);
    }
    let mut notes = db.prepare(
        "SELECT note FROM events WHERE job=?1 AND rowid >=
         (SELECT max(rowid) FROM events WHERE job=?1 AND action='checkpoint')",
    )?;
    let mut rows = notes.query([job])?;
    while let Some(row) = rows.next()? {
        if warning(&row.get::<_, String>(0)?, true) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) struct Coverage {
    missing: Vec<String>,
    duplicate: BTreeSet<String>,
    unexpected: Vec<String>,
}

impl Coverage {
    fn exact(&self) -> bool {
        self.duplicate.is_empty() && self.missing.is_empty() && self.unexpected.is_empty()
    }

    pub fn report(&self) -> Value {
        json!({
            "method": "exact_coverage",
            "outcome": if self.exact() { "match" } else { "mismatch" },
            "missing": self.missing,
            "unexpected": self.unexpected,
            "duplicate": self.duplicate
        })
    }
}

impl Batch {
    // One bounded schema, plain Markdown only. Unknown and repeated fields
    // never turn into instructions or get resolved by taking the first value.
    pub fn parse(body: &str, result: &str) -> Option<Self> {
        if body.contains("~~~") || body.contains("```") || body.contains("<!--") {
            return None;
        }
        let mut lines = body.lines().map(str::trim_end).filter(|s| !s.is_empty());
        let field = |line: &str| {
            line.split_once(':').is_some_and(|(key, _)| {
                ["Batch", "Expected IDs", "Observed IDs", "Result"]
                    .iter()
                    .any(|p| key.trim().eq_ignore_ascii_case(p))
            })
        };
        let mut context = String::new();
        loop {
            let line = lines.next()?;
            if line == "## Verification" {
                break;
            }
            if field(line) || line.trim_start().starts_with("## ") {
                return None;
            }
            context.push_str(line);
            context.push('\n');
        }
        if warning(&context, result == "draft") {
            return None;
        }
        let name = lines
            .next()?
            .strip_prefix("Batch: ")?
            .trim()
            .to_ascii_lowercase();
        let expected = ids(lines.next()?.strip_prefix("Expected IDs: ")?)?;
        let observed = ids(lines.next()?.strip_prefix("Observed IDs: ")?)?;
        if !work::valid(&name) || lines.next()?.strip_prefix("Result: ")? != result {
            return None;
        }
        // A completed example must end with the verified result. Only the
        // current draft can carry next steps, which stay in the handoff.
        if let Some(section) = lines.next() {
            if result != "draft" || section != "## Next" {
                return None;
            }
            context.clear();
            for line in lines {
                if field(line) || line.trim_start().starts_with("## ") {
                    return None;
                }
                context.push_str(line);
                context.push('\n');
            }
            if warning(&context, true) {
                return None;
            }
        }
        let count = expected.len();
        let expected: BTreeSet<_> = expected.into_iter().collect();
        (expected.len() == count).then_some(Self {
            name,
            expected,
            observed,
        })
    }

    pub fn independent(&self, other: &Self) -> bool {
        self.name != other.name && self.expected != other.expected
    }

    pub fn check(&self) -> Coverage {
        let mut seen = BTreeSet::new();
        let mut duplicate = BTreeSet::new();
        for id in &self.observed {
            if !seen.insert(id.clone()) {
                duplicate.insert(id.clone());
            }
        }
        Coverage {
            missing: self.expected.difference(&seen).cloned().collect(),
            unexpected: seen.difference(&self.expected).cloned().collect(),
            duplicate,
        }
    }
}

// A selection can have independent limits or a pause. Do not use a separate
// learning scope to silently read a job that is under that selection.
pub(super) fn unselected(root: &Path, workspace: &str, jobs: &[&str]) -> Result<()> {
    if jobs.is_empty() {
        return Ok(());
    }
    let dir = root.join(".okhema/memory");
    if matches!(dir.symlink_metadata(), Err(e) if e.kind() == ErrorKind::NotFound) {
        return Ok(());
    }
    memory::check_dir(&dir)?;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .context("invalid selection")?;
            memory::check_name(name)?;
            let (item, _) = memory::load(&path, name)?;
            ensure!(
                item.workspace == workspace,
                "selection belongs to another workspace"
            );
            ensure!(
                !jobs.contains(&item.job.as_str()),
                "review the separate Memory selection for this job"
            );
        }
    }
    Ok(())
}

pub(super) fn verify(
    db: &Connection,
    root: &Path,
    scope: &str,
    job: &str,
) -> Result<(Source, Batch)> {
    ensure!(work::valid(job) && work::file_safe(job), "invalid job ID");
    // Ordinary completion commits before archival. Imported history also
    // creates a done event. Require an unchanged native checkpoint, its
    // original single scope, and no unresolved notes or later events.
    let (digest, checkpoint, done): (String, String, String) = db.query_row(
        "SELECT d.digest, c.note, d.note FROM jobs j
         JOIN events d ON d.job=j.id AND d.owner=j.owner AND d.action='done'
         JOIN events c ON c.job=j.id AND c.owner=j.owner AND c.action='checkpoint'
         WHERE j.id=?1 AND j.state='done' AND d.digest=c.digest
         AND d.rowid=(SELECT max(rowid) FROM events WHERE job=j.id)
         AND c.rowid=(SELECT max(rowid) FROM events WHERE job=j.id AND rowid<d.rowid)
         AND EXISTS(
             SELECT 1 FROM events a WHERE a.job=j.id AND a.owner=j.owner AND a.rowid<c.rowid
             AND (a.action='claimed' OR (a.action='start' AND EXISTS(
                 SELECT 1 FROM events q WHERE q.job=j.id AND q.owner=j.owner
                 AND q.action='requested' AND q.rowid<a.rowid
             )))
         )
         AND NOT EXISTS(SELECT 1 FROM events WHERE job=j.id AND action IN ('release','scope-aliases','note','transfer'))
         AND (SELECT count(*) FROM scopes WHERE job=j.id)=1
         AND EXISTS(SELECT 1 FROM scopes WHERE job=j.id AND path=?2)",
        [job, scope], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).context("need native completion immediately after a verified checkpoint in this exact scope")?;
    ensure!(
        !warning(&checkpoint, false) && !warning(&done, false),
        "review the job warning"
    );
    memory::check_dir(&root.join(handoff::DIR))?;
    memory::check_dir(&root.join(handoff::DIR).join("done"))?;
    let bytes = memory::read_file(&root.join(handoff::archived(job)), 128 * 1024)?;
    ensure!(
        format!("{:x}", Sha256::digest(&bytes)) == digest,
        "changed archive"
    );
    let batch = Batch::parse(std::str::from_utf8(&bytes)?, "verified")
        .context("need one plain batch ending at Result: verified")?;
    ensure!(batch.check().exact(), "archived IDs do not match");
    Ok((
        Source {
            job: job.to_owned(),
            sha256: digest,
        },
        batch,
    ))
}

#[derive(Default, PartialEq, serde::Serialize)]
pub(super) struct Comparison {
    controls: usize,
    substitutions: usize,
    wins: usize,
    losses: usize,
    ties: usize,
    orders: usize,
}

impl Comparison {
    pub fn qualifies(&self) -> bool {
        self.orders == 2 && self.wins > 0 && self.losses == 0
    }

    // The controls are observed positives. For each one with at least two
    // different IDs, replace the first ID with the second without changing
    // the count. A substitution is a synthetic negative, never user evidence.
    fn trial(batches: &[Batch], exact_first: bool) -> Self {
        let mut stats = Self::default();
        for batch in batches {
            let mut sample = batch.clone();
            for positive in [true, false] {
                if positive {
                    stats.controls += 1;
                } else if sample.observed.len() >= 2 {
                    sample.observed[0] = sample.observed[1].clone();
                    stats.substitutions += 1;
                } else {
                    continue;
                }
                let count = || sample.observed.len() == sample.expected.len();
                let exact = || sample.check().exact();
                let (simple, strict) = if exact_first {
                    let first = exact();
                    (count(), first)
                } else {
                    (count(), exact())
                };
                match (simple == positive, strict == positive) {
                    (true, true) => stats.ties += 1,
                    (false, true) => stats.wins += 1,
                    (_, false) => stats.losses += 1,
                }
            }
        }
        stats
    }
}

pub(super) fn compare(batches: &[Batch]) -> Comparison {
    let mut result = Comparison::trial(batches, false);
    let reverse = Comparison::trial(batches, true);
    result.orders = if result == reverse { 2 } else { 1 };
    result
}
