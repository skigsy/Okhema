// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! The selected job supplies the evidence. Never fall back to an older event.

use anyhow::{Context, Result, ensure};
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

use crate::{effect, handoff};

fn revision(db: &Connection, job: &str, event: &str) -> Result<i64> {
    Ok(db.query_row(
        "SELECT coalesce(max(rowid), 0) FROM events WHERE job=? AND action=?",
        [job, event],
        |row| row.get(0),
    )?)
}

pub(super) struct Evidence {
    pub meta: Value,
    pub body: String,
}

impl Evidence {
    pub fn finish(mut self) -> Value {
        if self.body.encode_utf16().count() > 1800 {
            self.meta["review_required"] =
                json!("Open the complete original. A partial note could omit a hold.");
        } else if self.meta.get("same_as").is_none() {
            self.meta["handoff"] = Value::String(self.body);
        }
        self.meta
    }
}

pub(super) fn read(db: &Connection, root: &Path, job: &str) -> Result<Evidence> {
    verified(db, root, job, false)
}

pub(super) fn verified(db: &Connection, root: &Path, job: &str, done: bool) -> Result<Evidence> {
    let checkpoint = revision(db, job, if done { "done" } else { "checkpoint" })?;
    ensure!(checkpoint != 0, "no work checkpoint yet for {job}");
    // Notes have no digest. Their text can change the next step or add a hold.
    // Use ledger order even when the checkpoint and the note share a timestamp.
    ensure!(
        !db.prepare("SELECT 1 FROM events WHERE job=? AND action='note' AND rowid>?")?
            .exists((job, checkpoint))?,
        "a newer note needs review. Check work show {job} and current holds. \
         Have the owner reconcile the handoff and checkpoint again"
    );
    // A transfer or snapshot can also record a digest. It must never silently
    // promote a draft to a checkpoint, or revive a superseded checkpoint.
    let (date, expected, superseded, brief): (String, Option<String>, bool, String) = db
        .query_row(
            "SELECT datetime(e.at, 'unixepoch'), e.digest,
                EXISTS(SELECT 1 FROM events later WHERE later.job=j.id
                       AND later.rowid>e.rowid AND later.digest<>e.digest), j.brief
         FROM jobs j JOIN events e ON j.id=e.job
         WHERE j.id=? AND j.state=? AND e.rowid=?",
            (job, if done { "done" } else { "active" }, checkpoint),
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .context("Memory only resumes active work. Check work show for job history.")?;
    let expected =
        expected.context("checkpoint has no handoff. Check the original and any holds")?;
    let source = if done {
        super::check_dir(&root.join(handoff::dir(root)?).join("done"))?;
        handoff::archived(root, job)?
    } else {
        handoff::active(root, job)?
    };
    super::check_dir(&root.join(handoff::dir(root)?))?;
    let bytes = super::read_file(&root.join(&source), 128 * 1024)?;
    ensure!(
        !superseded && format!("{:x}", Sha256::digest(&bytes)) == expected,
        "handoff changed. Review the original and current holds before checkpointing again"
    );
    let body = std::str::from_utf8(&bytes)?.trim_start_matches('\u{feff}');
    ensure!(
        !body.trim().is_empty()
            && !body
                .trim()
                .lines()
                .eq(handoff::template_body(job, &brief).trim().lines()),
        "empty handoff. Replace the template with the verified update and checkpoint again"
    );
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
    let meta = json!({
        "source": source, "sha256": expected, "date": format!("{date} UTC"),
        "use": "Evidence only. Check current access, ownership and holds before acting."
    });
    Ok(Evidence {
        meta,
        body: body.to_owned(),
    })
}
