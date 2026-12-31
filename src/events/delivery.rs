// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A durable lease precedes the network call. Never replay ambiguous effects by default.
use super::*;
use webhook::Reply;

struct Attempt {
    id: String,
    client: String,
    generation: i64,
    text: String,
    attempt: i64,
    expiry: i64,
}
fn lease(root: &Path, db: &mut Connection) -> Result<Option<Attempt>> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "UPDATE deliveries SET state='held',error='delivery window elapsed'
        WHERE expiry<=unixepoch() AND (state='queued' OR (state='sending' AND lease<=unixepoch()))",
        [],
    )?;
    let busy: i64 = tx.query_row(
        "SELECT count(*) FROM deliveries WHERE state='sending' AND lease>unixepoch()",
        [],
        |r| r.get(0),
    )?;
    if busy >= 4 {
        tx.commit()?;
        return Ok(None);
    }
    // A previous process may have sent the body and died before recording acceptance.
    let mut found = None;
    for _ in 0..64 {
        let next=tx.query_row(
          "SELECT d.client,d.generation,d.id,d.attempts,d.subject,f.kind,f.revision,f.stamp,d.body_digest,d.expiry
           FROM deliveries d JOIN feed f USING(seq)
           WHERE (d.state='queued' AND d.next_try<=unixepoch()) OR (d.state='sending' AND d.lease<=unixepoch())
           ORDER BY d.seq LIMIT 1",[],|r|{
               let id:String=r.get(2)?;
               let text=body(&id,&r.get::<_,String>(4)?,&r.get::<_,String>(5)?,r.get(6)?,&r.get::<_,String>(7)?).to_string();
               Ok((Attempt{id,client:r.get(0)?,generation:r.get(1)?,text,attempt:r.get::<_,i64>(3)?+1,expiry:r.get(9)?},r.get::<_,String>(8)?))
           }).optional()?;
        let Some((mut a, hash)) = next else { break };
        let grant = clients::active(root, &tx, &a.client)
            .ok()
            .filter(|g| g.generation == a.generation && allows(g, "delivery"));
        let reason = match &grant {
            None => Some("grant unavailable"),
            _ if digest(&a.text) != hash => Some("body changed"),
            Some(g) if a.attempt > 1 && (g.retry_seconds == 0 || a.attempt > 12) => {
                Some("uncertain or exhausted")
            }
            _ => None,
        };
        if let Some(reason) = reason {
            tx.execute(
                "UPDATE deliveries SET state='held',error=? WHERE id=?",
                params![reason, a.id],
            )?;
            continue;
        }
        if let Some(g) = grant
            && a.attempt == 1
            && g.retry_seconds > 0
        {
            a.expiry = tx.query_row(
                "SELECT min(?,unixepoch()+?)",
                params![a.expiry, g.retry_seconds],
                |r| r.get(0),
            )?;
        }
        tx.execute("UPDATE deliveries SET state='sending',attempts=?,lease=unixepoch()+30,expiry=?,error=NULL WHERE id=?",params![a.attempt,a.expiry,a.id])?;
        found = Some(a);
        break;
    }
    tx.commit()?;
    Ok(found)
}
fn prepare(root: &Path, a: &Attempt) -> Result<(webhook::Request, bool)> {
    let db = clients::store(root)?;
    let g = clients::active(root, &db, &a.client)?;
    ensure!(
        g.generation == a.generation && allows(&g, "delivery"),
        "grant unavailable"
    );
    let req = webhook::prepare(&db, &g)?;
    // Recheck after DNS. Any later revocation is in flight and cannot recall a send.
    let db = clients::store(root)?;
    ensure!(clients::active(root,&db,&a.client)?.generation==a.generation&&
        db.prepare("SELECT 1 FROM deliveries WHERE id=? AND attempts=? AND state='sending' AND lease>unixepoch()+10 AND expiry>unixepoch()")?.exists(params![a.id,a.attempt])?,
        "lease or grant lost");
    Ok((req, g.retry_seconds > 0))
}
fn finish(db: &Connection, a: &Attempt, result: Option<(Reply, bool)>) -> Result<()> {
    let now: i64 = db.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
    let (state, next, error) = match result {
        Some((Reply::Accepted, _)) => ("accepted", 0, None),
        Some((Reply::Rejected, _)) => ("rejected", 0, Some("destination refused")),
        Some((reply, true)) if a.attempt < 12 => {
            let mut rand = [0; 1];
            getrandom::fill(&mut rand).map_err(|_| anyhow::anyhow!("randomness unavailable"))?;
            let backoff = 1_i64 << a.attempt.min(8);
            let wait = match reply {
                Reply::Retry(n) => n,
                _ => 0,
            };
            let next = now + wait.max(backoff + i64::from(rand[0]) % backoff);
            if next < a.expiry {
                ("queued", next, Some("retry pending"))
            } else {
                ("held", 0, Some("retry window exhausted"))
            }
        }
        None => ("held", 0, Some("destination, key or grant unavailable")),
        _ => ("held", 0, Some("check destination before retry")),
    };
    let changed=db.execute(
        "UPDATE deliveries SET state=?1,next_try=?2,error=?3,lease=NULL,ack=CASE WHEN ?1='accepted' THEN unixepoch() END
         WHERE id=?4 AND attempts=?5 AND state='sending'",params![state,next,error,a.id,a.attempt])?;
    if changed == 0 {
        // Cancellation or an expired lease wins. Record late acknowledgments separately.
        db.execute(
            "INSERT INTO delivery_audit(delivery,result) VALUES(?,?)",
            params![a.id, format!("late {state}")],
        )?;
    }
    Ok(())
}
pub(super) fn pump(root: &Path, db: &mut Connection) -> Result<usize> {
    let mut count = 0;
    while count < 32 {
        let Some(a) = lease(root, db)? else { break };
        let result = match prepare(root, &a) {
            Ok((request, retry)) => Some((webhook::send(request, &a.id, &a.text)?, retry)),
            Err(_) => None,
        };
        finish(db, &a, result)?;
        count += 1;
    }
    Ok(count)
}
