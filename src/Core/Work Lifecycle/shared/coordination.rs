// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! A request is a durable conversation about ownership. Only claim/add grants a write.
use super::*;

pub(super) fn require_scopes(db: &Connection, ticket: &str, keys: &[String]) -> Result<()> {
    let mut held = db.prepare(
        "SELECT 1 FROM work_scope WHERE ticket=?1 AND (scope=?2 OR instr(?2,scope||'/')=1)",
    )?;
    for key in keys {
        ensure!(
            held.exists(params![ticket, key])?,
            "Ticket does not cover {key}"
        );
    }
    Ok(())
}

// Called inside the same immediate transaction as the owner, phase and lease checks.
pub(super) fn release<P: Host>(
    db: &Connection,
    ticket: &str,
    drop: &[String],
    keep: &[String],
) -> Result<()> {
    let drop = P::normalize(drop)?;
    let keep = if keep.is_empty() {
        vec![]
    } else {
        P::normalize(keep)?
    };
    for key in &drop {
        ensure!(
            !P::protected(key),
            "Keep recovery and check scopes through verification"
        );
        ensure!(
            db.execute(
                "DELETE FROM scopes WHERE job=?1 AND path=?2",
                params![ticket, key]
            )? == 1,
            "Not an exact owned scope: {key}"
        );
        audit(db, ticket, "released-scope", key)?;
    }
    for key in &keep {
        ensure!(
            drop.iter()
                .any(|parent| key.starts_with(&format!("{parent}/"))),
            "A retained scope must be a child of a released scope"
        );
        audit(db, ticket, "retained-scope", key)?;
    }
    add_keys(db, ticket, &keep)?;
    ensure!(
        db.prepare("SELECT 1 FROM work_scope WHERE ticket=?1")?
            .exists([ticket])?,
        "Verify and close the ticket to release the last scope"
    );
    Ok(())
}

pub fn request<P: Host>(
    db: &mut Connection,
    id: &str,
    actor: &str,
    parent: Option<&str>,
    scopes: &[String],
    evidence: &str,
) -> Result<()> {
    label(id)?;
    P::owner_label(actor)?;
    label(evidence)?;
    let keys = P::normalize(scopes)?;
    ensure!(
        !keys.iter().any(|k| k.starts_with("check/")),
        "Use work note for a monitored incident"
    );
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    P::fence(&tx)?;
    if let Some(ticket) = parent {
        ensure!(
            tx.prepare(
                "SELECT 1 FROM work_owner WHERE ticket=?1 AND owner=?2 AND closed IS NULL
            AND deadline>unixepoch() AND phase IN ('investigating','working','verifying')"
            )?
            .exists(params![ticket, actor])?,
            "Check the requesting ticket and owner"
        );
    }
    let serialized = serde_json::to_string(&keys)?;
    let added = tx.execute(
        "INSERT INTO work_request(request_id,requester,parent,scopes,evidence)
        VALUES(?1,?2,?3,?4,?5) ON CONFLICT(request_id) DO NOTHING",
        params![id, actor, parent, serialized, evidence],
    )?;
    ensure!(
        tx.prepare(
            "SELECT 1 FROM work_request WHERE request_id=?1 AND requester=?2
        AND parent IS ?3 AND scopes=?4 AND evidence=?5 AND closed IS NULL"
        )?
        .exists(params![id, actor, parent, serialized, evidence])?,
        "Request already closed or different"
    );
    let mut last = None;
    for hit in conflicts(&tx, &keys, parent.unwrap_or(""))? {
        ensure!(
            hit["owner"] != actor,
            "Already yours. Use the existing ticket"
        );
        let ticket = hit["ticket"].as_str().context("Missing ticket")?;
        if added == 1 && last.as_deref() != Some(ticket) {
            audit(&tx, ticket, "coordination", id)?;
            last = Some(ticket.to_owned());
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn finish<P: Host>(
    db: &mut Connection,
    id: &str,
    actor: &str,
    evidence: &str,
) -> Result<Value> {
    label(evidence)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    P::fence(&tx)?;
    let changed = tx.execute(
        "UPDATE work_request SET closed=coalesce(closed,unixepoch()),outcome=?3
        WHERE request_id=?1 AND requester=?2 AND (closed IS NULL OR outcome=?3)",
        params![id, actor, evidence],
    )?;
    ensure!(
        changed == 1,
        "Unknown, differently closed or foreign request"
    );
    tx.commit()?;
    Ok(json!({"requestId":id,"decision":"finished","evidence":evidence}))
}

pub fn inbox(db: &Connection, recipient: Option<&str>) -> Result<Vec<Value>> {
    let mut query = db.prepare(
        "SELECT request_id,requester,parent,scopes,evidence,opened
        FROM work_request WHERE closed IS NULL ORDER BY opened,request_id",
    )?;
    let mut cursor = query.query([])?;
    let mut result = vec![];
    while let Some(row) = cursor.next()? {
        let actor: String = row.get(1)?;
        let parent: Option<String> = row.get(2)?;
        let keys: Vec<String> = serde_json::from_str(&row.get::<_, String>(3)?)?;
        let (own, hits): (Vec<_>, Vec<_>) = conflicts(db, &keys, parent.as_deref().unwrap_or(""))?
            .into_iter()
            .partition(|h| h["owner"] == actor);
        if let Some(who) = recipient
            && who != actor
            && !hits.iter().any(|h| h["owner"] == who)
        {
            continue;
        }
        let state = if !hits.is_empty() {
            "waiting"
        } else if !own.is_empty() {
            "own-overlap"
        } else {
            "ready"
        };
        let id: String = row.get(0)?;
        let mut receipts = db.prepare(
            "SELECT recipient,reason,message_id,state FROM work_notice WHERE request_id=?1",
        )?;
        let deliveries = receipts
            .query_map([&id], |r| {
                Ok(json!({
                    "recipient": r.get::<_,String>(0)?, "reason": r.get::<_,String>(1)?,
                    "messageId": r.get::<_,String>(2)?, "state": r.get::<_,String>(3)?
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        result.push(
            json!({"requestId":id,"notices":deliveries,"requester":actor,
            "ticket":parent, "scopes":keys, "evidence":row.get::<_,String>(4)?,
            "opened":row.get::<_,i64>(5)?, "state":state, "blockers":hits, "ownScopes":own}),
        );
    }
    Ok(result)
}
