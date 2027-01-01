// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Local, owner-supplied checks. No workspace selection, dispatch or receipt writes.
use crate::fsutil::{has_hard_links, is_link, safe_filename_part};
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(clap::Args)]
pub struct Options {
    /// Reviewed JSON plan. Paths are relative to this file.
    plan: PathBuf,
    /// Exit unsuccessfully if any check needs attention
    #[arg(long)]
    strict: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    version: u32,
    checks: Vec<Check>,
    inbox: Option<Inbox>,
}

#[derive(Deserialize)]
struct Check {
    id: String,
    owner: String,
    #[serde(flatten)]
    probe: Probe,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Probe {
    Pin {
        path: String,
        sha256: String,
    },
    Delivery {
        source: String,
        destination: String,
        max_age_seconds: u64,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inbox {
    path: String,
    max_age_seconds: u64,
    reviews: Vec<Review>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    request_id: String,
    identity_sha256: String,
    proof: Vec<Proof>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    path: String,
    sha256: String,
}

fn label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-:/@".contains(&b))
}

fn digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

fn resolve(base: &Path, name: &str) -> Result<PathBuf> {
    let mut path = base.to_path_buf();
    for part in name.split('/') {
        ensure!(
            safe_filename_part(part),
            "expected a relative path with ordinary file names"
        );
        path.push(part);
        match is_link(&path) {
            Ok(true) => anyhow::bail!("links are not allowed"),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                anyhow::bail!("cannot inspect path")
            }
            _ => {}
        }
    }
    Ok(path)
}

struct Sample {
    hash: String,
    modified: SystemTime,
    size: u64,
}
type State = &'static str;

fn sample(path: &Path, capture: Option<&mut Vec<u8>>) -> std::result::Result<Sample, State> {
    let cap = if capture.is_some() {
        4 << 20
    } else {
        512 << 20
    };
    let meta = fs::symlink_metadata(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "missing"
        } else {
            "unavailable"
        }
    })?;
    if !meta.is_file() || meta.len() > cap {
        return Err("invalid_file");
    }
    if has_hard_links(path).map_err(|_| "unavailable")? {
        return Err("linked_file");
    }
    let file = fs::File::open(path).map_err(|_| "unavailable")?;
    let mut stream = (&file).take(cap + 1);
    let mut hasher = Sha256::new();
    let n = if let Some(buf) = capture {
        let n = stream.read_to_end(buf).map_err(|_| "unavailable")?;
        hasher.update(buf);
        n as u64
    } else {
        std::io::copy(&mut stream, &mut hasher).map_err(|_| "unavailable")?
    };
    let modified = meta.modified().map_err(|_| "unknown_time")?;
    for after in [file.metadata(), fs::symlink_metadata(path)] {
        let m = after.map_err(|_| "unstable")?;
        if !m.is_file() || n != meta.len() || m.len() != n || m.modified().ok() != Some(modified) {
            return Err("unstable");
        }
    }
    Ok(Sample {
        hash: format!("{:x}", hasher.finalize()),
        size: n,
        modified,
    })
}

fn fresh(s: &Sample, now: SystemTime, limit: u64) -> std::result::Result<(), State> {
    if s.size == 0 {
        return Err("empty");
    }
    if now
        .duration_since(s.modified)
        .map_err(|_| "future")?
        .as_secs()
        > limit
    {
        return Err("stale");
    }
    Ok(())
}

fn delivery(a: &Path, b: &Path, now: SystemTime, limit: u64) -> State {
    let left = match sample(a, None) {
        Ok(x) => x,
        Err(_) => return "source_unavailable",
    };
    let right = match sample(b, None) {
        Ok(x) => x,
        Err(e) => return e,
    };
    if a.canonicalize().ok() == b.canonicalize().ok() {
        return "same_file";
    }
    if let Err(e) = fresh(&left, now, limit).and_then(|_| fresh(&right, now, limit)) {
        return e;
    }
    if !sample(a, None).is_ok_and(|end| end.modified == left.modified && end.hash == left.hash) {
        return "unstable";
    }
    if left.hash != right.hash {
        return "mismatch";
    }
    "ok"
}

fn identity(row: &Value) -> Result<String> {
    let mut keys = Vec::new();
    for key in [
        "requestId",
        "requester",
        "ticket",
        "evidence",
        "opened",
        "scopes",
    ] {
        let v = &row[key];
        let valid = match key {
            "ticket" => v.is_null() && row.get(key).is_some() || v.as_str().is_some_and(label),
            "opened" => v.as_u64().is_some_and(|v| v > 0),
            "scopes" => v.as_array().is_some_and(|a| {
                !a.is_empty() && a.iter().all(|s| s.as_str().is_some_and(|x| !x.is_empty()))
            }),
            _ => v.as_str().is_some_and(label),
        };
        ensure!(valid, "invalid request identity");
        keys.push(v);
    }
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(&keys)?)))
}

fn reconcile(base: &Path, inbox: Inbox, now: SystemTime) -> Result<Vec<Value>> {
    ensure!(inbox.max_age_seconds > 0, "missing inbox freshness limit");
    let mut reviews = BTreeMap::new();
    for r in inbox.reviews {
        ensure!(
            label(&r.request_id) && digest(&r.identity_sha256) && !r.proof.is_empty(),
            "invalid review"
        );
        for p in &r.proof {
            ensure!(digest(&p.sha256), "invalid proof digest");
            resolve(base, &p.path)?;
        }
        ensure!(
            reviews.insert(r.request_id.clone(), r).is_none(),
            "duplicate review"
        );
    }
    let mut bytes = vec![];
    let snap = sample(&resolve(base, &inbox.path)?, Some(&mut bytes))
        .map_err(|_| anyhow::anyhow!("inbox unavailable"))?;
    fresh(&snap, now, inbox.max_age_seconds).map_err(|_| anyhow::anyhow!("inbox not current"))?;
    let packet: Value = serde_json::from_slice(&bytes)?;
    ensure!(
        packet.get("error").is_none()
            && packet.get("ok").is_none_or(|v| v == true)
            && packet.get("partial").is_none_or(|v| v == false),
        "incomplete inbox"
    );
    let rows = packet["requests"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("missing requests"))?;
    let mut seen = BTreeSet::new();
    let mut reports = vec![];
    for row in rows {
        let key = identity(row)?;
        let id = row["requestId"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("missing request ID"))?;
        ensure!(seen.insert(id), "duplicate request");
        let review = reviews.remove(id);
        let state = if row["state"] != "ready"
            || !["blockers", "ownScopes"]
                .iter()
                .all(|k| row[*k].as_array().is_some_and(Vec::is_empty))
        {
            "held_or_unknown"
        } else if let Some(r) = review {
            if !r.identity_sha256.eq_ignore_ascii_case(&key) {
                "identity_changed"
            } else {
                let mut verified = true;
                for p in r.proof {
                    let path = resolve(base, &p.path)?;
                    verified &= sample(&path, None)
                        .is_ok_and(|s| s.size > 0 && p.sha256.eq_ignore_ascii_case(&s.hash));
                }
                if verified {
                    "evidence_matches"
                } else {
                    "proof_changed"
                }
            }
        } else {
            "needs_review"
        };
        reports.push(
            json!({"request_id":id,"identity_sha256":key,"state":state,"closure_authorized":false}),
        );
    }
    for id in reviews.keys() {
        reports.push(
            json!({"request_id":id,"state":"absent_from_snapshot","closure_authorized":false}),
        );
    }
    Ok(reports)
}

pub fn run(options: Options) -> Result<()> {
    let name = &options.plan;
    ensure!(!is_link(name)?, "plan must be a regular file");
    let mut bytes = vec![];
    let plan_file =
        sample(name, Some(&mut bytes)).map_err(|_| anyhow::anyhow!("cannot read plan"))?;
    let plan: Plan = serde_json::from_slice(&bytes)?;
    ensure!(
        plan.version == 1 && (!plan.checks.is_empty() || plan.inbox.is_some()),
        "expected nonempty version 1 plan"
    );
    let base = name.canonicalize()?.parent().unwrap().to_owned();
    let now = SystemTime::now();
    let mut groups = BTreeMap::<String, Vec<String>>::new();
    let mut ids = BTreeSet::new();
    let mut checks = vec![];
    for check in plan.checks {
        ensure!(
            label(&check.id) && label(&check.owner) && ids.insert(check.id.clone()),
            "invalid or duplicate check"
        );
        let state = match check.probe {
            Probe::Pin { path, sha256 } => {
                ensure!(digest(&sha256), "invalid pin");
                match sample(&resolve(&base, &path)?, None) {
                    Ok(s) if s.hash.eq_ignore_ascii_case(&sha256) => "ok",
                    Ok(_) => "pin_changed",
                    Err(e) => e,
                }
            }
            Probe::Delivery {
                source,
                destination,
                max_age_seconds,
            } => {
                ensure!(max_age_seconds > 0, "missing freshness limit");
                let a = resolve(&base, &source)?;
                let b = resolve(&base, &destination)?;
                ensure!(a != b, "different paths required");
                delivery(&a, &b, now, max_age_seconds)
            }
        };
        if state != "ok" {
            groups
                .entry(check.owner.clone())
                .or_default()
                .push(check.id.clone());
        }
        checks.push(json!({"id":check.id,"owner":check.owner,"state":state}));
    }
    let requests = plan
        .inbox
        .map(|i| reconcile(&base, i, now))
        .transpose()?
        .unwrap_or_default();
    let clear = groups.is_empty() && requests.iter().all(|v| v["state"] == "evidence_matches");
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"version":1,"observed_at":now.duration_since(UNIX_EPOCH)?.as_secs(),"plan_sha256":plan_file.hash,"checks":checks,"attention_by_owner":groups,"requests":requests,"checks_passed":clear,"action_authorized":false,"delivery_to_app_verified":false})
        )?
    );
    ensure!(!options.strict || clear, "review checkup findings");
    Ok(())
}
