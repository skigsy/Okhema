// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Owner-only rehearsal of the same restricted reads a client would make.
use super::*;

type Check<T> = std::result::Result<T, &'static str>;

fn same(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|item| b.contains(item))
}

fn selections(a: &Grant, b: &Grant) -> Check<()> {
    if a.scope != b.scope || a.authority != b.authority || a.enrolled != b.enrolled {
        return Err("different_scope");
    }
    if !same(&a.capabilities, &b.capabilities) {
        return Err("different_capabilities");
    }
    // Source order is part of the response, including its approved revisions.
    if a.role != b.role
        || a.role_revision != b.role_revision
        || a.sources != b.sources
        || a.revisions != b.revisions
        || !same(&a.topics, &b.topics)
        || !same(&a.jobs, &b.jobs)
    {
        return Err("different_selection");
    }
    Ok(())
}

fn probes(g: &Grant) -> Vec<(&'static str, Value)> {
    let mut requests = Vec::new();
    if g.allows("role_read") {
        requests.push(("role_read", json!({})));
    }
    for name in ["memory_focus", "memory_pickup", "profile_preview"] {
        if g.allows(name) {
            if name != "profile_preview" {
                requests.push((name, json!({"scope":g.scope})));
            }
            for topic in &g.topics {
                requests.push((name, json!({"scope":g.scope,"topic":topic})));
            }
        }
    }
    if g.allows("work_context") {
        for job in &g.jobs {
            requests.push(("work_context", json!({"scope":g.scope,"job":job})));
        }
    }
    requests
}

fn fingerprint(mut view: Value, tool: &str) -> String {
    // Only the source ID is recipient-specific. Keep preference revision,
    // content, exception and all other evidence in the comparison.
    if tool == "profile_preview" {
        view["evidence"][0]["source_ref"] = Value::Null;
    }
    digest(view.to_string())
}

fn compare(root: &Path, from: &str, to: &str, report: &mut Value) -> Check<()> {
    if from == to {
        return Err("same_reader");
    }
    let db = store(root).map_err(|_| "unavailable")?;
    let a = Session::authenticate(root, from, None).map_err(|_| "origin_unavailable")?;
    let b = Session::authenticate(root, to, None).map_err(|_| "receiver_unavailable")?;
    if a.verifier == b.verifier {
        return Err("shared_credential");
    }
    let source = a.check(&db).map_err(|_| "origin_unavailable")?;
    let target = b.check(&db).map_err(|_| "receiver_unavailable")?;
    selections(&source, &target)?;
    let requests = probes(&source);
    if requests.is_empty() {
        return Err("no_selected_reads");
    }
    report["selection"] = json!({"role":source.role.is_some(),"notes":source.sources.len(),
        "topics":source.topics.len(),"jobs":source.jobs.len(),"reads_per_pass":requests.len()});
    report["expires"] = json!({"origin": source.expires, "receiver":target.expires});
    let mut observed = Vec::new();
    // Catch drift across multiple jobs or preferences without keeping
    // full answers. Each call also rechecks the grant and key.
    for pass in 0..2 {
        for (index, (tool, args)) in requests.iter().enumerate() {
            report["checking"] = json!(tool);
            let left = a.call(tool, args).map_err(|_| "origin_read_failed")?;
            let right = b.call(tool, args).map_err(|_| "receiver_read_failed")?;
            if left["status"] == "review" || left["outcome"] == "unverified" {
                report["review_required"] = json!(true);
            }
            let stamp = fingerprint(left, tool);
            if stamp != fingerprint(right, tool) {
                return Err("different_context");
            }
            if pass == 0 {
                observed.push(stamp);
            } else if stamp != observed[index] {
                return Err("context_changed");
            } else {
                let count = report["checks"][*tool].as_u64().unwrap_or(0);
                report["checks"][*tool] = json!(count + 1);
            }
        }
    }
    a.check(&db).map_err(|_| "origin_unavailable")?;
    b.check(&db).map_err(|_| "receiver_unavailable")?;
    report["checking"] = Value::Null;
    Ok(())
}

pub(super) fn preview(root: &Path, from: &str, to: &str) -> Value {
    let mut report = json!({
        "v":1, "preview_only":true, "ready_for":"matching selected local reads only",
        "action_authorized":false, "app_verified":false, "review_required":false,
        "checks":{}, "checking":null,
        "stays_behind":[
            "Chat history, sign-ins, credentials and provider state",
            "Unselected files, observations, preferences and prior approvals",
            "Job ownership, write access, dispatch and schedules",
            "Event cursors, subscriptions, pending deliveries and receipts"
        ],
        "next":"Keep both connections until the receiving app independently reads the selected evidence. Review holds and verify delivery separately. Revoke only by explicit choice."
    });
    let result = compare(root, from, to, &mut report);
    report["ready"] = json!(result.is_ok());
    report["blocked"] = json!(result.is_err());
    report["reason"] = json!(result.err());
    if result.is_err() {
        report["review_required"] = json!(true);
        report["next"] = json!(
            "Keep the original access. Check the named failure and review both grants before retrying."
        );
    }
    report
}
