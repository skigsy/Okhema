// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! The selected job supplies the evidence. Never fall back to an older event.

use anyhow::{Context, Result, ensure};
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

use crate::{effect, handoff};

fn revision(db: &Connection, job: &str) -> Result<i64> {
    Ok(db.query_row(
        "SELECT coalesce(max(rowid), 0) FROM events WHERE job=? AND action='checkpoint'",
        [job],
        |row| row.get(0),
    )?)
}

pub(super) fn read(db: &Connection, root: &Path, job: &str) -> Result<Value> {
    let checkpoint = revision(db, job)?;
    ensure!(checkpoint != 0, "no work checkpoint yet for {job}");
    // A transfer or snapshot can also record a digest. It must never silently
    // promote a draft to a checkpoint, or revive a superseded checkpoint.
    let (date, expected, superseded): (String, Option<String>, bool) = db
        .query_row(
            "SELECT datetime(e.at, 'unixepoch'), e.digest,
                EXISTS(SELECT 1 FROM events later WHERE later.job=j.id
                       AND later.rowid>e.rowid AND later.digest<>e.digest)
         FROM jobs j JOIN events e ON j.id=e.job
         WHERE j.id=? AND j.state='active' AND e.rowid=?",
            (job, checkpoint),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .context("Memory only resumes active work. Check work show for job history.")?;
    let expected =
        expected.context("checkpoint has no handoff. Check the original and any holds")?;
    let source = handoff::active(job);
    super::check_dir(&root.join(handoff::DIR))?;
    let bytes = super::read_file(&root.join(&source), 128 * 1024)?;
    ensure!(
        !superseded && format!("{:x}", Sha256::digest(&bytes)) == expected,
        "handoff changed. Review the original and current holds before checkpointing again"
    );
    let body = std::str::from_utf8(&bytes)?.trim_start_matches('\u{feff}');
    ensure!(!body.trim().is_empty(), "empty handoff");
    ensure!(
        effect::pending(db, job)?.is_none() && !effect::unconfirmed_run(db, job)?,
        "unconfirmed action. Check work show and reconcile with the destination before continuing"
    );
    if let Some(next) = handoff::summarize(body).next {
        ensure!(
            effect::next_allowed(db, job, &next)?,
            "next step already applied. Verify the receipt and update the handoff"
        );
    }
    let mut result = json!({
        "source": source, "sha256": expected, "date": format!("{date} UTC"),
        "use": "Evidence only. Check current access, ownership and holds before acting."
    });
    if body.encode_utf16().count() <= 1800 {
        result["handoff"] = json!(body);
    } else {
        result["review_required"] =
            json!("Open the complete original. A partial note could omit a hold.");
    }
    Ok(result)
}
