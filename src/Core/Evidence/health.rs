// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use serde_json::json;
#[derive(clap::Args)]
pub struct Health {
    /// Compare recorded observations at this Unix second (uses the current topology)
    #[arg(long)]
    at: Option<i64>,
    /// A JSON object mapping system names to required command states: ok or failed
    #[arg(long)]
    expect: Option<PathBuf>,
    /// Exit unsuccessfully for unmet or unknown expectations
    #[arg(long)]
    strict: bool,
}

/// Keep the newest command result distinct from other observations. A timed-out
/// observation cannot settle a previous failure, even when reported later.
pub fn health(db: &Connection, args: Health) -> Result<()> {
    use std::collections::BTreeMap;
    let now: i64 = db.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
    let at = args.at.unwrap_or(now);
    ensure!(
        (0..=now).contains(&at),
        "expected Unix seconds through the present"
    );
    let mut intent: BTreeMap<String, String> = match args.expect {
        None => BTreeMap::new(),
        Some(p) => serde_json::from_slice(&fs::read(p)?)?,
    };
    ensure!(
        intent.values().all(|s| s == "ok" || s == "failed"),
        "expected ok or failed"
    );
    // A new watch root invalidates evidence from its predecessor. Compare IDs as
    // well as timestamps: several observations may land during one second.
    let mut stmt = db.prepare(
        "WITH target AS (
            SELECT system, max(id) AS boundary FROM observations
            WHERE at<=?1 AND kind='manual' AND evidence='Watch target changed. Probe again.'
            GROUP BY system
        ), checks AS (
            SELECT o.* FROM observations o LEFT JOIN target t ON t.system=o.system
            WHERE o.kind='verify' AND o.at<=?1 AND o.id>coalesce(t.boundary,0)
        )
        SELECT s.id, s.minutes, v.at, v.state, o.kind, o.state, o.at,
            (SELECT state FROM checks WHERE system=s.id AND state!='unknown'
             ORDER BY at DESC,id DESC LIMIT 1)
        FROM systems s
        LEFT JOIN observations v ON v.id=(SELECT id FROM checks WHERE system=s.id
            ORDER BY at DESC,id DESC LIMIT 1)
        LEFT JOIN observations o ON o.id=(SELECT id FROM observations WHERE system=s.id
            AND at<=?1 ORDER BY at DESC,id DESC LIMIT 1)
        ORDER BY s.id",
    )?;
    let mut rows = stmt.query([at])?;
    let mut results = Vec::new();
    let mut unmet = 0;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let minutes: i64 = row.get(1)?;
        let check: Option<i64> = row.get(2)?;
        let result: Option<String> = row.get(3)?;
        let expected = intent.remove(&id).unwrap_or_else(|| "ok".into());
        let state = match check {
            None => "unknown",
            Some(t) if (at - t) / 60 >= minutes => "stale",
            _ => result.as_deref().unwrap_or("unknown"),
        };
        let last: Option<String> = row.get(7)?;
        let unresolved = last.as_deref() == Some("failed") && state != "ok";
        let matches = state == expected;
        if !matches {
            unmet += 1
        }
        results.push(json!({"system":id,"expected":expected,"verified":state,"verified_at":check,
            "last_command_result":result,"last_observation":{"kind":row.get::<_,Option<String>>(4)?,"state":row.get::<_,Option<String>>(5)?,"at":row.get::<_,Option<i64>>(6)?},
            "unresolved_failure":unresolved,"matches":matches}));
    }
    ensure!(
        intent.is_empty(),
        "unregistered systems: {:?}",
        intent.keys()
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"as_of":at,"systems":results,"unmet":unmet}))?
    );
    ensure!(
        !args.strict || (unmet == 0 && !results.is_empty()),
        "missing or unmet system checks"
    );
    Ok(())
}
