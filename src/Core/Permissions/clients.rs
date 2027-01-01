// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A grant describes one authority, project and recipient. The local owner
//! approves the exact preview. Neither app labels nor MCP metadata are identity.
use crate::*;
use anyhow::bail;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::Write;

#[path = "client_store.rs"]
mod state;
#[path = "suggestions.rs"]
mod suggestions;
#[path = "switch.rs"]
mod switch;
pub use state::{active, store};

#[derive(Subcommand)]
pub enum Client {
    /// Preview a new connection. Repeat with --apply DIGEST to create it.
    Add(Box<Add>),
    List,
    /// Test the settings and credential and print client configuration
    Test {
        id: String,
    },
    /// Preview selected reads from two local grants. Never moves or revokes access.
    Switch {
        from: String,
        to: String,
    },
    /// Replace the credential, ending old sessions and subscriptions
    Rotate {
        id: String,
        #[arg(long)]
        secret_file: PathBuf,
        #[arg(long)]
        apply: Option<String>,
    },
    /// Immediately end access, including pending deliveries
    Revoke {
        id: String,
    },
    /// Use the same restricted interface as MCP
    Call {
        id: String,
        tool: String,
        #[arg(long, default_value = "{}")]
        json: String,
    },
    /// Review proposed changes without publishing them
    #[command(subcommand)]
    Suggestions(suggestions::Decision),
    /// Invalidate restored connections before authorizing new credentials
    Reset {
        #[arg(long)]
        apply: Option<String>,
    },
}

#[derive(clap::Args)]
pub struct Add {
    id: String,
    #[arg(long)]
    scope: String,
    #[arg(long)]
    secret_file: PathBuf,
    #[arg(long)]
    role: Option<String>,
    #[arg(long = "source")]
    sources: Vec<String>,
    #[arg(long = "topic")]
    topics: Vec<String>,
    #[arg(long = "job")]
    jobs: Vec<String>,
    #[arg(long = "capability")]
    capabilities: Vec<String>,
    #[arg(long = "event-type")]
    event_types: Vec<String>,
    /// Explicitly restore access to this revoked app ID's selected profile topics
    #[arg(long)]
    reuse_profile: bool,
    /// Unix time in seconds
    #[arg(long)]
    expires: Option<i64>,
    #[arg(long)]
    destination: Option<String>,
    #[arg(long)]
    webhook_key: Option<PathBuf>,
    /// Allow a local HTTP recording receiver for tests
    #[arg(long)]
    loopback: bool,
    /// For receivers with verified deduplication only
    #[arg(long, default_value_t = 0)]
    retry_seconds: i64,
    /// Require a pinned read-only enrolled authority
    #[arg(long)]
    enrolled: bool,
    #[arg(long)]
    apply: Option<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub id: String,
    pub scope: String,
    pub role: Option<String>,
    pub sources: Vec<String>,
    pub revisions: Vec<String>,
    pub topics: Vec<String>,
    pub jobs: Vec<String>,
    pub capabilities: Vec<String>,
    pub enrolled: bool,
    pub generation: i64,
    pub event_types: Vec<String>,
    pub destination: Option<String>,
    pub webhook_key: Option<PathBuf>,
    pub retry_seconds: i64,
    pub loopback: bool,
    pub expires: Option<i64>,
    pub secret_file: PathBuf,
    role_revision: Option<String>,
    authority: String,
    workspace: String,
}

pub fn random() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| anyhow::anyhow!("system randomness unavailable"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
fn digest(blob: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(blob))
}
fn now() -> Result<i64> {
    Ok(std::time::UNIX_EPOCH.elapsed()?.as_secs().try_into()?)
}
fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && fsutil::safe_filename_part(id)
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
}
fn role_text(root: &Path, id: &str) -> Result<String> {
    ensure!(valid_id(id), "invalid role ID");
    let roles = root.join("Roles");
    ensure!(
        !fsutil::is_link(&roles)?
            && fs::read_dir(root)?.any(|p| p.is_ok_and(|e| e.file_name() == "Roles")),
        "invalid roles directory"
    );
    let name = format!("{id}.md");
    let mut found = false;
    for item in fs::read_dir(&roles)? {
        let item = item?;
        let n = item.file_name();
        if n.to_string_lossy().eq_ignore_ascii_case(&name) {
            ensure!(!found && n == name.as_str(), "ambiguous role");
            found = true;
        }
    }
    let path = roles.join(name);
    ensure!(
        found
            && !fsutil::is_link(&path)?
            && path.is_file()
            && !fsutil::has_hard_links(&path)?
            && path.metadata()?.len() <= 16384,
        "role unavailable"
    );
    let text = fs::read_to_string(path)?;
    ensure!(
        !text.trim().is_empty() && !text.contains('\0') && text.len() <= 16384,
        "invalid role"
    );
    Ok(text)
}
fn authority(root: &Path) -> Result<(bool, String)> {
    ensure!(
        workspace::check_layout(root)? && !root.join(".okhema/remote.json").try_exists()?,
        "local authority required"
    );
    let plan = setup::load(root)?;
    ensure!(
        matches!(plan.work, work::Backend::Local { .. }),
        "scoped operations require local enforcement"
    );
    if enrolled::open(root)?.is_some() {
        return Ok((true, enrolled::client_pin(root)?));
    }
    let db = open(&root.join(DB), false)?;
    ensure!(version(&db)? == VERSION, "update the workspace first");
    plugins::guard(&db, &plan)?;
    let id: String = db.query_row("SELECT id FROM workspace WHERE singleton=1", [], |r| {
        r.get(0)
    })?;
    Ok((false, id))
}

impl Grant {
    fn allows(&self, cap: &str) -> bool {
        self.capabilities.iter().any(|n| n == cap)
    }
    fn check(&self, root: &Path) -> Result<()> {
        ensure!(
            self.workspace == digest(serde_json::to_vec(root)?)
                && self.expires.is_none_or(|t| now().is_ok_and(|n| n < t)),
            "inactive connection"
        );
        let (enrolled, pin) = authority(root)?;
        ensure!(
            self.enrolled == enrolled && pin == self.authority,
            "authority changed"
        );
        if let Some(id) = &self.role {
            ensure!(
                self.role_revision == Some(digest(role_text(root, id)?)),
                "role changed"
            );
        }
        ensure!(
            self.revisions == context::revisions(root, self)?,
            "review changed evidence"
        );
        Ok(())
    }
    fn validate(&mut self, root: &Path) -> Result<()> {
        ensure!(valid_id(&self.id), "use a lowercase client ID");
        for list in [
            &self.sources,
            &self.topics,
            &self.jobs,
            &self.event_types,
            &self.capabilities,
        ] {
            ensure!(
                list.len() <= 64
                    && list.iter().enumerate().all(|(i, s)| !s.trim().is_empty()
                        && s.len() <= 256
                        && !s.chars().any(char::is_control)
                        && !list[..i].contains(s)),
                "invalid or duplicate grant selection"
            );
        }
        if self.role.is_some() && !self.allows("role_read") {
            self.capabilities.push("role_read".into());
        }
        ensure!(
            !self.capabilities.is_empty()
                && self
                    .capabilities
                    .iter()
                    .all(|c| schema(c).is_some() || c == "delivery"),
            "select explicit supported capabilities"
        );
        ensure!(
            self.role.is_some() == self.allows("role_read"),
            "role_read requires --role"
        );
        ensure!(
            !self.enrolled
                || self.capabilities.iter().all(|c| matches!(
                    c.as_str(),
                    "memory_focus" | "work_context" | "profile_preview" | "role_read"
                )),
            "unsupported enrolled capability"
        );
        ensure!(
            !self.allows("memory_propose")
                || (self.allows("memory_focus") && !self.sources.is_empty()),
            "suggestions require selected focus evidence"
        );
        ensure!(
            !self.allows("delivery") || self.allows("events_since"),
            "delivery requires events_since"
        );
        ensure!(
            self.allows("events_since")
                || (self.destination.is_none()
                    && self.webhook_key.is_none()
                    && self.event_types.is_empty()
                    && !self.loopback
                    && self.retry_seconds == 0),
            "unexpected event settings"
        );
        if self.allows("events_since") {
            events::validate(self)?;
        }
        self.check(root)?;
        context::validate(root, self)
    }
}

pub fn dispatch(root: &Path, action: Action) -> Result<()> {
    let result = match action {
        Action::Mcp {
            client: Some(id),
            allow_dispatch: false,
            allow_work_writes: false,
        } => return mcp::scoped(root, &id).map_err(|_| anyhow::anyhow!("unavailable")),
        Action::Client(Client::Call {
            id,
            tool,
            json: input,
        }) => (|| -> Result<Value> {
            Session::open(root, &id)?.call(&tool, &serde_json::from_str(&input)?)
        })()
        .map_err(|_| anyhow::anyhow!("unavailable"))?,
        Action::Context { scope, topic, .. } => {
            ensure!(!authority(root)?.0, "use an explicitly enrolled client");
            context::owner(root, &scope, topic.as_deref())?
        }
        Action::Events(cmd) => {
            ensure!(!authority(root)?.0, "events require a local workspace");
            return events::run(root, cmd);
        }
        Action::Client(cmd) => manage(root, cmd)?,
        _ => bail!("unsupported connection flags"),
    };
    println!("{result}");
    Ok(())
}
fn manage(root: &Path, cmd: Client) -> Result<Value> {
    match cmd {
        Client::Add(a) => {
            let (enrolled, authority) = authority(root)?;
            ensure!(
                a.enrolled == enrolled,
                "explicit enrollment must match this workspace"
            );
            let mut grant = Grant {
                id: a.id,
                scope: a.scope,
                role: a.role,
                sources: a.sources,
                topics: a.topics,
                jobs: a.jobs,
                capabilities: a.capabilities,
                enrolled,
                event_types: a.event_types,
                destination: a.destination,
                webhook_key: a.webhook_key,
                retry_seconds: a.retry_seconds,
                loopback: a.loopback,
                expires: a.expires,
                secret_file: a.secret_file,
                authority,
                workspace: digest(serde_json::to_vec(root)?),
                ..Grant::default()
            };
            grant.role_revision = grant
                .role
                .as_ref()
                .map(|id| role_text(root, id).map(digest))
                .transpose()?;
            grant.revisions = context::revisions(root, &grant)?;
            state::authorize(root, grant, false, a.reuse_profile, a.apply)
        }
        Client::Rotate {
            id,
            secret_file,
            apply,
        } => {
            let mut g = active(root, &store(root)?, &id)?;
            g.secret_file = secret_file;
            state::authorize(root, g, true, false, apply)
        }
        Client::Reset { apply } => state::reset(root, apply),
        Client::Revoke { id } => state::revoke(root, &id),
        Client::Test { id } => {
            let db = store(root)?;
            let Ok(g) = active(root, &db, &id) else {
                return Ok(json!({"connected":false,"error":"unavailable"}));
            };
            let connected = state::credential(&db, &g, &g.secret_file).is_ok();
            let status = if g.allows("events_since") {
                events::status(&db, &g)?
            } else {
                Value::Null
            };
            Ok(
                json!({"connected":connected,"id":id,"scope":g.scope,"capabilities":g.capabilities,"events":status,
                "configuration":harness::scoped_server(root,&id,&g.secret_file,&g.capabilities.iter().filter(|c|schema(c).is_some()).cloned().collect::<Vec<_>>())?}),
            )
        }
        Client::Switch { from, to } => Ok(switch::preview(root, &from, &to)),
        Client::List => state::list(root),
        Client::Suggestions(cmd) => suggestions::review(root, cmd),
        Client::Call { .. } => bail!("invalid command"),
    }
}

type Fields = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);
fn fields(name: &str) -> Option<Fields> {
    Some(match name {
        "memory_focus" => (
            "Read approved current directions and holds.",
            &["scope"],
            &["topic"],
        ),
        "memory_pickup" => (
            "Recover a scoped checkpoint and its evidence.",
            &["scope"],
            &["topic", "alternate"],
        ),
        "role_read" => (
            "Read this connection's assigned guidance. Guidance grants no authority.",
            &[],
            &[],
        ),
        "profile_preview" => (
            "Preview one approved preference for this recipient.",
            &["scope", "topic"],
            &[],
        ),
        "work_context" => (
            "Read worker state and independently verified outcome.",
            &["scope"],
            &["job"],
        ),
        "memory_propose" => (
            "Submit a source-backed draft to local review only.",
            &[
                "scope",
                "kind",
                "summary",
                "reason",
                "source_ref",
                "source_revision",
                "request_id",
            ],
            &[],
        ),
        "events_since" => (
            "Read this subscription after an opaque cursor.",
            &[],
            &["after"],
        ),
        _ => return None,
    })
}
fn schema(name: &str) -> Option<Value> {
    let (description, required, optional) = fields(name)?;
    let mut props = json!({});
    for key in required.iter().chain(optional) {
        props[*key] = json!({"type":"string","minLength":1,"maxLength":2048});
    }
    Some(
        json!({"name":name,"description":description,"inputSchema":{"type":"object","required":required,"properties":props,"additionalProperties":false},"annotations":{"readOnlyHint":name!="memory_propose","openWorldHint":false}}),
    )
}
pub struct Session {
    root: PathBuf,
    id: String,
    generation: i64,
    key: PathBuf,
    verifier: String,
}
impl Session {
    pub fn open(root: &Path, id: &str) -> Result<Self> {
        let key = env::var_os("OKHEMA_CLIENT_SECRET_FILE").context("unavailable")?;
        Self::authenticate(root, id, Some(key.into()))
    }

    fn authenticate(root: &Path, id: &str, key: Option<PathBuf>) -> Result<Self> {
        let db = store(root)?;
        let g = active(root, &db, id)?;
        let key = key.unwrap_or_else(|| g.secret_file.clone());
        let verifier = state::credential(&db, &g, &key)?;
        Ok(Self {
            root: root.into(),
            id: id.into(),
            generation: g.generation,
            key,
            verifier,
        })
    }
    fn check(&self, db: &Connection) -> Result<Grant> {
        let g = active(&self.root, db, &self.id)?;
        ensure!(
            g.generation == self.generation
                && self.verifier == state::credential(db, &g, &self.key)?,
            "unavailable"
        );
        Ok(g)
    }
    pub fn tools(&self) -> Result<Vec<Value>> {
        let g = self.check(&store(&self.root)?)?;
        Ok(g.capabilities.iter().filter_map(|n| schema(n)).collect())
    }
    pub fn call(&self, name: &str, args: &Value) -> Result<Value> {
        let mut db = store(&self.root)?;
        let g = self.check(&db)?;
        ensure!(g.allows(name), "unavailable");
        let (_, required, optional) = fields(name).context("unavailable")?;
        let obj = args.as_object().context("unavailable")?;
        ensure!(
            required.iter().all(|k| obj.contains_key(*k))
                && obj.iter().all(|(k, v)| {
                    (required.contains(&k.as_str()) || optional.contains(&k.as_str()))
                        && v.as_str().is_some_and(|s| {
                            !s.trim().is_empty() && s.len() <= 2048 && !s.contains('\0')
                        })
                }),
            "unavailable"
        );
        if let Some(scope) = obj.get("scope") {
            ensure!(scope == &g.scope, "unavailable");
        }
        if let Some(job) = obj.get("job") {
            ensure!(g.jobs.iter().any(|j| job == j), "unavailable");
        }
        if let Some(topic) = obj.get("topic") {
            ensure!(
                g.topics.is_empty() || g.topics.iter().any(|t| topic == t),
                "unavailable"
            );
        }
        let out = match name {
            "memory_propose" => suggestions::submit(&self.root, &mut db, &g, args)?,
            "role_read" => {
                let id = g.role.as_deref().context("unavailable")?;
                let text = role_text(&self.root, id)?;
                ensure!(Some(digest(&text)) == g.role_revision, "unavailable");
                json!({"v":1,"scope":g.scope,"role":id,"revision":g.role_revision,"text":text,"status":"current","action_authorized":false,"limits":["Guidance only"]})
            }
            "events_since" => events::since(&db, &g, args["after"].as_str())?,
            _ => context::read(&self.root, &g, name, args)?,
        };
        ensure!(serde_json::to_vec(&out)?.len() <= 128 * 1024, "unavailable");
        self.check(&store(&self.root)?)?;
        Ok(out)
    }
}
