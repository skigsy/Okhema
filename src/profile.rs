// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! An owner controls explicit preferences, observations and inference separately.
use crate::{fsutil, work};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

mod reflection;
mod store;
use reflection::{Policy, Review};
use store::Store;

#[derive(clap::Subcommand)]
pub enum Command {
    /// Create a local personal profile. Reflection starts off.
    Init,
    /// Inspect mode, spending and last review without exposing preferences
    Status,
    /// List confirmed preferences and candidate evidence in an exact project
    Show {
        scope: String,
        #[arg(long)]
        markdown: bool,
    },
    /// Read one explicit owner preference from standard input, superseding earlier advice
    Set {
        scope: String,
        topic: String,
        #[arg(long)]
        app: String,
        #[arg(long, default_value = "owner")]
        source: String,
        #[arg(long)]
        except: Option<String>,
    },
    /// Preview one exact app and topic. Skip suppresses this request only.
    Preview {
        scope: String,
        app: String,
        topic: String,
        #[arg(long)]
        skip: bool,
    },
    /// Confirm an exact, current suggestion after reading its sources
    Confirm { scope: String, id: String },
    /// Discard a suggestion and suppress its observations
    Dismiss { scope: String, id: String },
    /// Stop using this preference and its observations
    Forget { scope: String, topic: String },
    /// Approve one original, non-sensitive owner example from standard input
    Note {
        scope: String,
        id: String,
        topic: String,
        #[arg(long)]
        app: String,
        /// Permit this example to reach the currently pinned hosted adapter
        #[arg(long)]
        share: bool,
    },
    /// Remove an observation and any preference confirmed from it
    Withdraw { scope: String, id: String },
    /// Suppress preference pickup and reviews
    Pause,
    /// Re-enable an existing profile with its current policy
    Resume,
    /// Choose the model, limits and review cadence for subsequent observations
    Configure(Policy),
    /// Manually review pending examples from this project
    Review { scope: String },
    /// Run at most one due batch. Call from a trusted owner timer.
    Tick,
    /// Resolve an uncertain review against a provider receipt after the worker has stopped
    Reconcile {
        request: String,
        #[arg(long)]
        cost_micros: u64,
        /// Only after confirming the request was never performed
        #[arg(long)]
        retry: bool,
    },
}

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct State {
    nonce: String,
    paused: bool,
    serial: u64,
    policy: Policy,
    confirmed: Vec<Preference>,
    notes: Vec<Note>,
    excluded: BTreeSet<String>,
    review: Review,
}

#[derive(Serialize, Deserialize)]
struct Preference {
    scope: String,
    topic: String,
    app: String,
    value: String,
    source: String,
    except: Option<String>,
    confirmed_at: u64,
    revision: u64,
    evidence: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Note {
    scope: String,
    id: String,
    topic: String,
    app: String,
    line: String,
    submitted: u64,
    policy: String,
    label: Option<String>,
}

#[derive(Serialize)]
struct Suggestion {
    id: String,
    topic: String,
    app: String,
    value: String,
    evidence: Vec<String>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn check_text(line: &str) -> Result<()> {
    ensure!(
        !line.trim().is_empty() && line.len() <= 1024 && !line.chars().any(char::is_control),
        "expected one non-empty line, up to 1024 bytes"
    );
    Ok(())
}
fn read_line() -> Result<String> {
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .take(1027)
        .read_to_string(&mut line)?;
    ensure!(line.len() < 1027, "input too large");
    let line = line.trim().to_owned();
    check_text(&line)?;
    Ok(line)
}
fn identifier(s: &str) -> Result<()> {
    ensure!(
        !s.is_empty()
            && s.len() <= 64
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-".contains(&c)),
        "use a short lowercase identifier"
    );
    Ok(())
}
fn scope_key(raw: &str) -> Result<String> {
    ensure!(raw.len() <= 256, "project scope too long");
    work::scope(raw)
}
fn fingerprint(scope: &str, text: &str) -> String {
    let simple = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    digest(format!("{scope}\n{simple}").as_bytes())
}

impl State {
    fn remove(&mut self, scope: &str, ids: &[String]) {
        self.confirmed
            .retain(|p| p.scope != scope || !p.evidence.iter().any(|n| ids.contains(n)));
        self.notes.retain(|note| {
            if note.scope == scope && ids.contains(&note.id) {
                self.excluded.insert(fingerprint(scope, &note.line));
                self.excluded
                    .insert(digest(format!("source:{scope}:{}", note.id).as_bytes()));
                return false;
            }
            true
        });
    }

    fn forget(&mut self, scope: &str, topic: &str) {
        let ids: Vec<_> = self
            .notes
            .iter()
            .filter(|n| n.scope == scope && n.topic == topic)
            .map(|n| n.id.clone())
            .collect();
        self.remove(scope, &ids);
        self.confirmed
            .retain(|p| p.scope != scope || p.topic != topic);
    }

    fn suggestions(&self, scope: &str) -> Vec<Suggestion> {
        let mut groups: BTreeMap<(&str, &str), Vec<&Note>> = BTreeMap::new();
        for n in &self.notes {
            if n.scope == scope
                && !self
                    .confirmed
                    .iter()
                    .any(|p| p.scope == scope && p.topic == n.topic)
            {
                groups.entry((&n.topic, &n.app)).or_default().push(n);
            }
        }
        groups
            .into_iter()
            .filter_map(|((topic, app), notes)| {
                let value = notes.first()?.label.as_ref()?;
                if notes.len() < 2
                    || value == "unknown"
                    || notes.iter().any(|n| {
                        n.label.as_ref() != Some(value)
                            || n.submitted.saturating_add(90 * 86400) < timestamp()
                    })
                {
                    return None;
                }
                let evidence: Vec<_> = notes.iter().map(|n| n.id.clone()).collect();
                let id = digest(&serde_json::to_vec(&notes).ok()?);
                Some(Suggestion {
                    id,
                    app: app.to_owned(),
                    topic: topic.to_owned(),
                    value: value.clone(),
                    evidence,
                })
            })
            .collect()
    }

    fn show(&self, scope: &str) -> Value {
        let confirmed: Vec<_> = self.confirmed.iter().filter(|p| p.scope == scope).collect();
        let observations: Vec<_> = self.notes.iter().filter(|n| n.scope == scope).collect();
        json!({"scope":scope,"paused":self.paused,"confirmed":confirmed,"observations":observations,"suggestions":self.suggestions(scope),"action_authorized":false})
    }

    fn apply(&mut self, cmd: Command, input: Option<String>) -> Result<Value> {
        use Command::*;
        let confirm = matches!(cmd, Command::Confirm { .. });
        match cmd {
            Init | Status => {}
            Pause => {
                self.paused = true;
                self.review.invalidate();
            }
            Resume => self.paused = false,
            Show { scope, .. } => return Ok(self.show(&scope_key(&scope)?)),
            Preview {
                scope,
                app,
                topic,
                skip,
            } => {
                let scope = scope_key(&scope)?;
                identifier(&topic)?;
                identifier(&app)?;
                let found = self.confirmed.iter().find(|p| {
                    !self.paused && !skip && p.scope == scope && p.topic == topic && p.app == app
                });
                return Ok(
                    json!({"preference":found.map(|p| &p.value),"except":found.and_then(|p|p.except.as_ref()),"revision":found.map(|p|p.revision),"action_authorized":false}),
                );
            }
            Set {
                scope,
                topic,
                app,
                source,
                except,
            } => {
                let scope = scope_key(&scope)?;
                identifier(&topic)?;
                identifier(&app)?;
                check_text(&source)?;
                if let Some(e) = &except {
                    check_text(e)?;
                }
                let value = input.context("provide the preference on standard input")?;
                self.forget(&scope, &topic);
                self.serial += 1;
                self.confirmed.push(Preference {
                    scope,
                    topic,
                    app,
                    value,
                    source,
                    except,
                    confirmed_at: timestamp(),
                    revision: self.serial,
                    evidence: vec![],
                });
            }
            Confirm { scope, id } | Dismiss { scope, id } => {
                let scope = scope_key(&scope)?;
                let s = self
                    .suggestions(&scope)
                    .into_iter()
                    .find(|s| s.id == id)
                    .context("suggestion changed or expired. Inspect profile show")?;
                if confirm {
                    self.serial += 1;
                    self.confirmed.push(Preference {
                        scope,
                        topic: s.topic,
                        app: s.app,
                        value: s.value,
                        source: "owner-confirmed suggestion".into(),
                        except: None,
                        confirmed_at: timestamp(),
                        revision: self.serial,
                        evidence: s.evidence,
                    });
                } else {
                    self.remove(&scope, &s.evidence)
                }
            }
            Forget { scope, topic } => self.forget(&scope_key(&scope)?, &topic),
            Withdraw { scope, id } => {
                let scope = scope_key(&scope)?;
                ensure!(
                    self.notes.iter().any(|n| n.scope == scope && n.id == id),
                    "observation not found"
                );
                self.remove(&scope, &[id]);
            }
            Note {
                scope,
                id,
                app,
                topic,
                share,
            } => {
                let scope = scope_key(&scope)?;
                identifier(&id)?;
                identifier(&app)?;
                let policy = self.policy.grant(&topic, share)?;
                ensure!(!self.paused, "profile paused");
                ensure!(
                    !self
                        .confirmed
                        .iter()
                        .any(|p| p.scope == scope && p.topic == topic),
                    "a confirmed preference already governs this topic. Edit or forget it first"
                );
                let line = input.context("provide the observation on standard input")?;
                let fp = fingerprint(&scope, &line);
                ensure!(
                    !self.excluded.contains(&fp)
                        && !self
                            .excluded
                            .contains(&digest(format!("source:{scope}:{id}").as_bytes()))
                        && !self.notes.iter().any(|n| n.scope == scope
                            && (n.id == id || fingerprint(&scope, &n.line) == fp)),
                    "repeated or withdrawn observation"
                );
                self.notes.push(self::Note {
                    scope,
                    id,
                    topic,
                    app,
                    line,
                    submitted: timestamp(),
                    policy,
                    label: None,
                });
            }
            Configure(policy) => self.configure(policy)?,
            Reconcile {
                request,
                cost_micros,
                retry,
            } => self.reconcile(&request, cost_micros, retry)?,
            Review { .. } | Tick => unreachable!(),
        }
        Ok(self.status())
    }
}

pub fn run(root: &Path, cmd: Command) -> Result<()> {
    let init = matches!(cmd, Command::Init);
    let Some(mut store) = Store::open(root, init)? else {
        ensure!(
            matches!(cmd, Command::Status),
            "profile disconnected. An owner can opt in with profile init"
        );
        println!("{}", json!({"enabled":false,"mode":"off"}));
        return Ok(());
    };
    let markdown = matches!(cmd, Command::Show { markdown: true, .. });
    let data = match cmd {
        Command::Tick => reflection::review(&mut store, None)?,
        Command::Review { scope } => reflection::review(&mut store, Some(scope_key(&scope)?))?,
        _ => {
            let input = if matches!(cmd, Command::Set { .. } | Command::Note { .. }) {
                Some(read_line()?)
            } else {
                None
            };
            store.change(init, |state| state.apply(cmd, input))?
        }
    };
    if markdown {
        println!("# Confirmed preferences\n");
        for p in data["confirmed"].as_array().context("invalid profile")? {
            println!(
                "- **{}** for {} · revision {}\n\n      {}\n      Source: {}\n      Exception: {}\n",
                p["topic"].as_str().unwrap_or_default(),
                p["app"].as_str().unwrap_or_default(),
                p["revision"],
                p["value"].as_str().unwrap_or_default(),
                p["source"].as_str().unwrap_or_default(),
                p["except"].as_str().unwrap_or("none")
            );
        }
    } else {
        println!("{data}")
    }
    Ok(())
}
