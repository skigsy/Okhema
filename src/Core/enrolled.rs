// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Read-only client of one installed shared host. Never hand arguments to a shell,
//! select an executable from the workspace, or dispatch to the Solo lifecycle.
use super::*;

use okhema::{aliases::ScopeAliases, shared::label};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::process::Command;

const SCHEMA: i64 = 1_000_013;

#[derive(clap::Args)]
pub struct Reservation {
    #[arg(long)]
    request_id: String,
    #[arg(long, required = true)]
    scope: Vec<String>,
    #[arg(long)]
    owner: Option<String>,
}

#[derive(Subcommand)]
pub enum Shared {
    Status {
        #[arg(long)]
        ticket: Option<String>,
        #[arg(long)]
        history: bool,
    },
    Inbox {
        #[arg(long)]
        owner: Option<String>,
    },
    Incidents,
    Claim {
        #[command(flatten)]
        reservation: Reservation,
        #[arg(long)]
        incident: Option<String>,
    },
    Add {
        ticket: String,
        #[arg(long, required = true)]
        scope: Vec<String>,
        #[arg(long)]
        owner: Option<String>,
    },
    Release {
        ticket: String,
        #[arg(long, required = true)]
        scope: Vec<String>,
        #[arg(long)]
        keep: Vec<String>,
        #[arg(long)]
        evidence: String,
        #[arg(long)]
        owner: Option<String>,
    },
    Phase {
        ticket: String,
        #[arg(value_parser = ["check","working","renew","verifying","done"])]
        step: String,
        #[arg(long)]
        scope: Vec<String>,
        #[arg(long)]
        evidence: Option<String>,
        #[arg(long)]
        owner: Option<String>,
    },
    Note {
        ticket: String,
        #[arg(long)]
        evidence: String,
    },
    Request {
        #[command(flatten)]
        reservation: Reservation,
        #[arg(long)]
        ticket: Option<String>,
        #[arg(long)]
        evidence: String,
        #[arg(long, value_parser=clap::value_parser!(u32).range(..=30))]
        wait: Option<u32>,
    },
    FinishRequest {
        request_id: String,
        #[arg(long)]
        evidence: String,
        #[arg(long)]
        owner: Option<String>,
    },
}

fn value(cmd: &mut Command, s: &str) -> Result<()> {
    ensure!(!s.starts_with('-'), "expected a value, not an option");
    label(s)?;
    cmd.arg(s);
    Ok(())
}
fn option(cmd: &mut Command, flag: &str, input: Option<&String>) -> Result<()> {
    if let Some(s) = input {
        // Validate the two escaped identifiers that the host accepts. Keep the
        // original spelling for the owner's exact match against the ledger.
        if flag == "--owner"
            && s.len() <= 240
            && (s.starts_with("thread:project:") || s.starts_with("thread:delegated-task:"))
        {
            label(&s.replace("%3A", ":").replace("%25", "_"))?;
            cmd.arg(flag).arg(s);
        } else {
            value(cmd.arg(flag), s)?;
        }
    }
    Ok(())
}
fn scopes(cmd: &mut Command, flag: &str, keys: &[String]) -> Result<()> {
    for key in keys {
        let (kind, path) = key.split_once('/').context("expected a shared scope")?;
        ensure!(
            matches!(
                kind.to_ascii_lowercase().as_str(),
                "repo" | "deploy" | "infra" | "check"
            ) && !path.contains([':', '@'])
                && path
                    .split('/')
                    .all(|s| !s.is_empty() && !s.starts_with('.') && !s.ends_with('.')),
            "invalid shared scope"
        );
        value(cmd.arg(flag), key)?;
    }
    Ok(())
}
impl Reservation {
    fn append(&self, cmd: &mut Command) -> Result<()> {
        value(cmd.arg("--request-id"), &self.request_id)?;
        scopes(cmd, "--scope", &self.scope)?;
        option(cmd, "--owner", self.owner.as_ref())
    }
}

impl Shared {
    fn confirms(&self, reply: &Value) -> bool {
        use Shared::*;
        let work = reply["work"].as_array();
        let same_ticket =
            |t: &str| work.is_some_and(|rows| rows.len() == 1 && rows[0]["ticket"] == t);
        match self {
            Status { ticket, history } => {
                work.is_some()
                    && ticket.as_deref().is_none_or(same_ticket)
                    && (!history || reply["history"].is_array())
            }
            Inbox { .. } => reply["requests"].is_array(),
            Incidents => reply["incidents"].is_array(),
            Claim { reservation, .. } => work.is_some_and(|rows| {
                rows.len() == 1
                    && rows[0]["requestId"] == reservation.request_id
                    && rows[0]["ticket"].is_string()
            }),
            Phase { ticket, step, .. } if step == "check" => {
                reply["ticket"] == *ticket && reply["decision"] == "allowed"
            }
            Add { ticket, .. } | Release { ticket, .. } | Phase { ticket, .. } => {
                same_ticket(ticket)
            }
            Note { ticket, .. } => reply["ticket"] == *ticket && reply["decision"] == "recorded",
            Request { reservation, .. } => {
                reply["requestId"] == reservation.request_id && reply["state"].is_string()
            }
            FinishRequest { request_id, .. } => {
                reply["requestId"] == *request_id && reply["decision"] == "finished"
            }
        }
    }
    fn append(&self, cmd: &mut Command) -> Result<()> {
        use Shared::*;
        cmd.arg("work");
        match self {
            Status { ticket, history } => {
                option(cmd.arg("status"), "--ticket", ticket.as_ref())?;
                if *history {
                    cmd.arg("--history");
                }
            }
            Inbox { owner } => option(cmd.arg("inbox"), "--owner", owner.as_ref())?,
            Incidents => {
                cmd.arg("incidents");
            }
            Claim {
                reservation,
                incident,
            } => {
                reservation.append(cmd.arg("claim"))?;
                option(cmd, "--incident", incident.as_ref())?;
            }
            Add {
                ticket,
                scope,
                owner,
            } => {
                value(cmd.arg("add"), ticket)?;
                scopes(cmd, "--scope", scope)?;
                option(cmd, "--owner", owner.as_ref())?;
            }
            Release {
                ticket,
                scope,
                keep,
                evidence,
                owner,
            } => {
                value(cmd.arg("release"), ticket)?;
                scopes(cmd, "--scope", scope)?;
                scopes(cmd, "--keep", keep)?;
                value(cmd.arg("--evidence"), evidence)?;
                option(cmd, "--owner", owner.as_ref())?;
            }
            Phase {
                ticket,
                step,
                scope,
                evidence,
                owner,
            } => {
                ensure!(
                    scope.is_empty() || step == "check",
                    "only checks accept --scope"
                );
                ensure!(
                    step != "done" || evidence.is_some(),
                    "done requires evidence"
                );
                value(cmd.arg("phase"), ticket)?;
                cmd.arg(step);
                scopes(cmd, "--scope", scope)?;
                option(cmd, "--evidence", evidence.as_ref())?;
                option(cmd, "--owner", owner.as_ref())?;
            }
            Note { ticket, evidence } => {
                value(cmd.arg("note"), ticket)?;
                value(cmd.arg("--evidence"), evidence)?;
            }
            Request {
                reservation,
                ticket,
                evidence,
                wait,
            } => {
                reservation.append(cmd.arg("request"))?;
                option(cmd, "--ticket", ticket.as_ref())?;
                value(cmd.arg("--evidence"), evidence)?;
                if let Some(seconds) = wait {
                    cmd.arg("--wait").arg(seconds.to_string());
                }
            }
            FinishRequest {
                request_id,
                evidence,
                owner,
            } => {
                value(cmd.arg("finish-request"), request_id)?;
                value(cmd.arg("--evidence"), evidence)?;
                option(cmd, "--owner", owner.as_ref())?;
            }
        }
        Ok(())
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    workspace: String,
    executable: String,
    sha256: String,
    generation: String,
    policy_digest: String,
}

impl Approval {
    fn load(root: &Path, db: &Connection) -> Result<Self> {
        let path = env::current_exe()?.with_file_name("shared-adapter.json");
        ensure!(
            path.symlink_metadata()
                .context("missing installed shared adapter approval")?
                .is_file()
                && !fsutil::is_link(&path)?,
            "invalid shared adapter approval"
        );
        let pin: Self = serde_json::from_slice(&fs::read(path)?)?;
        let workspace = Path::new(&pin.workspace);
        ensure!(
            workspace.is_absolute() && workspace.canonicalize()? == root.canonicalize()?,
            "shared adapter belongs to another workspace"
        );
        ensure!(
            !pin.generation.is_empty()
                && !pin.policy_digest.is_empty()
                && ScopeAliases::load(root)?.digest() == pin.policy_digest,
            "missing or changed shared policy"
        );
        ensure!(
            db.prepare(
                "SELECT 1 FROM shared_enrollment e,shared_adapter a
            WHERE e.singleton=1 AND a.singleton=1 AND e.generation=? AND e.policy_digest=?
            AND a.workspace=? AND a.executable=? AND a.sha256=?"
            )?
            .exists([
                &pin.generation,
                &pin.policy_digest,
                &pin.workspace,
                &pin.executable,
                &pin.sha256
            ])?,
            "shared adapter enrollment changed"
        );
        Ok(pin)
    }

    fn verified_image(&self) -> Result<fs::File> {
        let exe = process::executable(std::slice::from_ref(&self.executable))?;
        local(exe)?;
        // Hold the verified image against writes and replacement on Windows.
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(1);
        }
        let mut file = options.open(exe)?;
        let mut hash = Sha256::new();
        std::io::copy(&mut file, &mut hash)?;
        ensure!(
            format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&self.sha256),
            "shared adapter executable changed"
        );
        Ok(file)
    }

    fn call(&self, root: &Path, operation: &Shared) -> Result<Value> {
        let exe = process::executable(std::slice::from_ref(&self.executable))?;
        let mut cmd = Command::new(exe);
        cmd.current_dir(root).env_clear();
        for key in [
            "SystemRoot",
            "WINDIR",
            "TEMP",
            "TMP",
            "TMPDIR",
            "COMPUTERNAME",
            "LOCALAPPDATA",
            "USERPROFILE",
            "APPDATA",
            "T3CODE_THREAD_ID",
        ] {
            if let Some(v) = env::var_os(key) {
                cmd.env(key, v);
            }
        }
        operation.append(&mut cmd)?;
        let _image = self.verified_image()?;
        let out = fsutil::output_with_timeout(&mut cmd, Duration::from_secs(60))
            .context("shared adapter unavailable or interrupted; check status before retrying")?;
        ensure!(
            out.status.success(),
            "shared adapter refused or failed; check status before retrying: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let reply: Value =
            serde_json::from_slice(&out.stdout).context("invalid adapter receipt; check status")?;
        ensure!(
            reply.is_object() && reply["ok"] != false && operation.confirms(&reply),
            "invalid shared adapter response; check status"
        );
        Ok(reply)
    }
}

// A probe uses the live WAL view. Never open an enrolled ledger read-write.
pub fn open(root: &Path) -> Result<Option<Connection>> {
    let path = root.join(DB);
    if !path.try_exists()? {
        return Ok(None);
    }
    local(&path)?;
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(Duration::from_secs(5))?;
    if version(&db)? != SCHEMA {
        ensure!(
            !db.prepare("SELECT 1 FROM sqlite_schema WHERE name='shared_enrollment'")?
                .exists([])?,
            "inconsistent shared enrollment"
        );
        return Ok(None);
    }
    Ok(Some(db))
}

/// A connector cannot use the ordinary enrolled dispatcher or select a
/// different adapter. The binding covers generation, policy and executable.
fn client_approval(root: &Path) -> Result<(Approval, fs::File)> {
    let db = open(root)?.context("missing enrollment")?;
    let pin = Approval::load(root, &db)?;
    let plan = setup::load(root)?;
    ensure!(
        matches!(plan.work, work::Backend::Local { .. }),
        "conflicting work backend"
    );
    plugins::guard(&db, &plan)?;
    let image = pin.verified_image()?;
    Ok((pin, image))
}

pub fn client_pin(root: &Path) -> Result<String> {
    let (pin, _image) = client_approval(root)?;
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(&pin)?)))
}

/// One fixed operation, with no session credentials or raw host output
/// forwarded to a client. Reject broader responses even for a known ticket.
pub(crate) fn selected_status(root: &Path, ticket: &str, key: &str) -> Result<Value> {
    ensure!(!ticket.starts_with('-'), "invalid ticket");
    label(ticket)?;
    let (pin, _image) = client_approval(root)?;
    let aliases = ScopeAliases::load(root)?;
    ensure!(aliases.digest() == pin.policy_digest, "changed policy");
    let expanded = aliases.expand(key)?;
    let bytes = process::exchange(
        root,
        std::slice::from_ref(&pin.executable),
        &["work", "status", "--ticket", ticket],
        vec![],
        std::time::Instant::now() + Duration::from_secs(5),
        128 * 1024,
        || Ok(()),
    )?;
    let reply: Value = serde_json::from_slice(&bytes)?;
    let status = Shared::Status {
        ticket: Some(ticket.into()),
        history: false,
    };
    ensure!(
        reply["ok"] != false && status.confirms(&reply),
        "unverified status"
    );
    let row = &reply["work"][0];
    let scopes = row["scopes"].as_array().context("missing scoped status")?;
    ensure!(scopes.len() == 1, "mixed reservation");
    let path = scopes[0].as_str().context("missing reserved path")?;
    ensure!(
        path.starts_with("repo/")
            && expanded.iter().any(|s| s == path)
            && aliases.expand(path)? == expanded,
        "reservation does not identify this project"
    );
    Ok(row.clone())
}

pub fn run(root: &Path, mut db: Connection, action: Action) -> Result<()> {
    let pin = Approval::load(root, &db)?;
    let plan = setup::load(root)?;
    ensure!(
        matches!(plan.work, work::Backend::Local { .. }),
        "conflicting work backend"
    );
    plugins::guard(&db, &plan)?;
    let status = Shared::Status {
        ticket: None,
        history: false,
    };
    let action = match action {
        Action::Start {
            id,
            owner,
            paths,
            brief,
        } => {
            ensure!(
                brief.is_none(),
                "keep the shared brief with its owner, omit --brief"
            );
            let reply = pin.call(
                root,
                &Shared::Claim {
                    reservation: Reservation {
                        request_id: id,
                        scope: paths,
                        owner: Some(owner.clone()),
                    },
                    incident: None,
                },
            )?;
            println!("{reply}");
            let row = &reply["work"][0];
            ensure!(
                reply["decision"] != "replay"
                    && row["owner"] == owner
                    && row["closed"].is_null()
                    && row["expired"] == 0,
                "check the existing ticket and original owner before proceeding"
            );
            println!(
                "Use shared phase TICKET working, then shared phase TICKET check --scope PATH immediately before each write."
            );
            return Ok(());
        }
        Action::Checkpoint { id, owner, note } => Action::Shared(Shared::Phase {
            ticket: id,
            step: "renew".into(),
            scope: vec![],
            evidence: Some(note),
            owner: Some(owner),
        }),
        Action::Finish {
            id,
            owner,
            evidence,
            verify,
        } => {
            ensure!(
                verify.is_none(),
                "shared verification follows the enrolled host policy"
            );
            Action::Shared(Shared::Phase {
                ticket: id,
                step: "done".into(),
                scope: vec![],
                evidence: Some(evidence),
                owner: Some(owner),
            })
        }
        op => op,
    };
    if let Action::Shared(op) = action {
        println!("{}", pin.call(root, &op)?);
        return Ok(());
    }
    let allowed = match &action {
        Action::Work(work::Work::Status)
        | Action::Brief
        | Action::Workspace
        | Action::Report
        | Action::Impact { .. }
        | Action::History { .. }
        | Action::Export
        | Action::Doctor
        | Action::HandoffRead { .. }
        | Action::Plugin(plugins::Command::Sources) => true,
        Action::Profile(_)
        | Action::Reader(reader::Command::View {
            notes_only: true, ..
        }) => true,
        Action::Find { .. } => plan.retrieval.is_none(),
        Action::Review(options) => options.readonly(),
        _ => false,
    };
    ensure!(
        allowed,
        "unsupported on an enrolled workspace; use shared --help"
    );
    let live = pin.call(root, &status)?;
    match action {
        Action::Work(work::Work::Status) => println!("{live}"),
        Action::Brief => {
            review::brief(&db)?;
            println!("Projects");
            setup::projects(root, &db)?;
            describe_status(&live)?;
            return records::run(&mut db, Action::Brief);
        }
        Action::Workspace => {
            let (id, app): (String, Option<String>) =
                db.query_row("SELECT id,app FROM workspace WHERE singleton=1", [], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?;
            println!(
                "{}",
                json!({"id":id,"name":plan.name,"preferred_app":app,"schema":SCHEMA})
            );
        }
        _ => return execute(root, db, action),
    }
    Ok(())
}

/// Display the two parts of the same status response without collapsing unrelated jobs.
fn describe_status(live: &Value) -> Result<()> {
    let work = live["work"].as_array().context("missing shared work")?;
    let text = |v: &Value| v.as_str().unwrap_or("unknown").to_owned();
    println!("Open work · {} records", work.len());
    for item in work {
        let phase = if item["expired"] == 1 {
            "expired · held".to_owned()
        } else {
            text(&item["phase"])
        };
        let paths = item["scopes"]
            .as_array()
            .map(|keys| keys.iter().map(text).collect::<Vec<_>>().join(", "))
            .unwrap_or_else(|| "unknown scopes".into());
        println!(
            "{} · {} · {} · {} · {}",
            text(&item["ticket"]),
            text(&item["requestId"]),
            text(&item["owner"]),
            phase,
            paths
        );
    }
    if let Some(rows) = live["coordination"].as_array() {
        println!(
            "Coordination · {} requests · acquire and recheck before writing",
            rows.len()
        );
        for row in rows {
            let keys = row["scopes"]
                .as_array()
                .map(|v| v.iter().map(text).collect::<Vec<_>>().join(", "))
                .unwrap_or_else(|| "unknown scopes".into());
            println!(
                "{} · {} · {} · {}",
                text(&row["requestId"]),
                text(&row["state"]),
                text(&row["requester"]),
                keys
            );
        }
    } else {
        println!("Coordination unavailable · check shared inbox");
    }
    Ok(())
}
