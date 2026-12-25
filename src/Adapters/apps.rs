// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Decode native projections. Keep application data and approval decisions at the source.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct T3Read {
    sequence: Option<i64>,
    environment_id: String,
    thread: Thread,
    task: Option<Task>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    child_thread_id: String,
    child_run_id: String,
    latest_terminal_run_id: Option<String>,
    status: String,
    work_state: String,
    has_pending_child_runs: bool,
    has_pending_question: bool,
    pending_approval: Value,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    project_id: String,
    thread_id: String,
    latest_run_id: String,
    status: String,
    pending_request_count: u32,
    pending_background_tasks: Option<Vec<serde::de::IgnoredAny>>,
    #[serde(default)]
    read_only: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionRead {
    sequence: Option<i64>,
    session: String,
    run: String,
    state: String,
}

pub(super) struct Observation {
    pub(super) identity: Value,
    pub(super) sequence: Option<i64>,
    pub(super) delegated: bool,
    pub(super) terminal: bool,
    pub(super) pending: u32,
    pub(super) stopped: bool,
    pub(super) running: bool,
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 256
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}
// Delegated T3 runs embed colon-delimited IDs, sometimes twice escaped.
// Preserve the wire identity verbatim. Do not decode arbitrary URL characters.
fn native_id(s: &str) -> bool {
    identifier(&s.replace("%253A", ":").replace("%3A", ":")) && s.len() <= 512
}
pub(super) fn readback(app: &str, bytes: &[u8]) -> Result<Observation> {
    match app {
        "t3" => {
            let data: T3Read = serde_json::from_slice(bytes)?;
            let t = data.thread;
            ensure!(
                identifier(&data.environment_id)
                    && native_id(&t.project_id)
                    && native_id(&t.thread_id)
                    && native_id(&t.latest_run_id),
                "invalid native identity"
            );
            ensure!(
                !t.read_only.unwrap_or(false),
                "read-only child cannot bind as a writer"
            );
            let is_terminal = |s: &str| {
                matches!(
                    s,
                    "completed" | "cancelled" | "failed" | "interrupted" | "rolled_back"
                )
            };
            let is_known_status = |s: &str| {
                matches!(
                    s,
                    "idle" | "preparing" | "queued" | "starting" | "running" | "waiting"
                ) || is_terminal(s)
            };
            ensure!(is_known_status(&t.status), "unknown native thread status");
            let delegated = data.task.is_some() || t.thread_id.contains("delegated-task");
            let data_task_absent = !delegated;
            let mut writer_confirmed = !delegated;
            let mut pending = t.pending_request_count;
            let mut settled = false;
            let mut task_terminal = false;
            if let Some(task) = data.task {
                ensure!(is_known_status(&task.status), "unknown native task status");
                ensure!(
                    matches!(
                        task.work_state.as_str(),
                        "working" | "waiting_for_children" | "result_available"
                    ),
                    "unknown native task workState"
                );
                ensure!(
                    task.child_thread_id == t.thread_id && task.child_run_id == t.latest_run_id,
                    "mismatched delegation receipt"
                );
                if task.has_pending_question || !task.pending_approval.is_null() {
                    pending = pending.max(1);
                }
                task_terminal = is_terminal(&task.status)
                    || task.latest_terminal_run_id.as_deref() == Some(&t.latest_run_id);
                writer_confirmed =
                    task.status == "running" && task.work_state == "working" && !task_terminal;
                settled = task.work_state == "result_available"
                    && !task.has_pending_child_runs
                    && task.latest_terminal_run_id.as_deref() == Some(&t.latest_run_id)
                    && task.status == t.status;
            }
            let clear = match t.pending_background_tasks {
                Some(tasks) => tasks.is_empty() && (data_task_absent || settled),
                None => settled,
            };
            let terminal = is_terminal(&t.status) || task_terminal;
            let stopped = terminal && clear && pending == 0;
            Ok(Observation {
                sequence: data.sequence,
                identity: json!({"environmentId":data.environment_id,"projectId":t.project_id,
                    "threadId":t.thread_id,"runId":t.latest_run_id}),
                pending,
                delegated,
                terminal,
                stopped,
                running: writer_confirmed && t.status == "running",
            })
        }
        _ => {
            let t: SessionRead = serde_json::from_slice(bytes)?;
            ensure!(
                identifier(&t.session) && identifier(&t.run),
                "invalid session identity"
            );
            ensure!(
                matches!(t.state.as_str(), "busy" | "finished" | "waiting"),
                "unknown state"
            );
            Ok(Observation {
                sequence: t.sequence,
                identity: json!({"session":t.session,"run":t.run}),
                delegated: false,
                terminal: t.state == "finished",
                pending: u32::from(t.state == "waiting"),
                stopped: t.state == "finished",
                running: t.state == "busy",
            })
        }
    }
}
fn supports(app: &str, cap: &str) -> bool {
    cap == "inspect"
        || (app == "t3"
            && matches!(
                cap,
                "delegation"
                    | "approvals"
                    | "queue"
                    | "model"
                    | "worktree"
                    | "pull_requests"
                    | "devices"
                    | "keebzy"
                    | "schedules"
                    | "attachments"
                    | "stop"
            ))
}
pub(super) fn route(app: &str, identity: &Value, capability: &str) -> Result<Value> {
    ensure!(supports(app, capability), "unsupported native capability");
    let link = match app {
        "t3" => Some(format!(
            "t3-thread://v2/{}/{}",
            identity["environmentId"]
                .as_str()
                .context("missing environment")?,
            identity["threadId"].as_str().context("missing thread")?
        )),
        _ => None,
    };
    Ok(json!({"app":app,"native":identity,"capability":capability,"link":link}))
}
