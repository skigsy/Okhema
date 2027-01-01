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

mod pattern;
mod reflection;
mod store;
use reflection::{Policy, Review};
use store::Store;

#[derive(clap::Subcommand)]
pub enum Command {
    /// Create a local personal profile explicitly, using this workspace's defaults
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
        /// Replace this topic for exactly the named apps. Repeat for more recipients.
        #[arg(long = "also-app")]
        also_app: Vec<String>,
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
    /// Learn from approved JSON on stdin with example, optional value and optional except
    Pattern(pattern::Input),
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
    // Older clients reject unknown State fields. Keep them from silently
    // treating a context-restricted preference as general advice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pattern_schema: Option<pattern::Schema>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    context: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pattern: Option<pattern::Details>,
}

#[derive(Serialize)]
struct Suggestion {
    id: String,
    topic: String,
    app: String,
    value: String,
    evidence: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    context: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    except: Option<String>,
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
    fn check_new_source(&self, scope: &str, id: &str, line: &str) -> Result<()> {
        let fp = fingerprint(scope, line);
        ensure!(
            !self.excluded.contains(&fp)
                && !self
                    .excluded
                    .contains(&digest(format!("source:{scope}:{id}").as_bytes()))
                && !self
                    .notes
                    .iter()
                    .any(|n| n.scope == scope && (n.id == id || fingerprint(scope, &n.line) == fp)),
            "repeated or withdrawn observation"
        );
        Ok(())
    }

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
        type Group<'a> = (&'a str, &'a str, Option<&'a str>);
        let mut groups: BTreeMap<Group<'_>, Vec<&Note>> = BTreeMap::new();
        for n in &self.notes {
            let context = n.context();
            if n.scope == scope
                && !self.confirmed.iter().any(|p| {
                    p.scope == scope
                        && p.topic == n.topic
                        && (context.is_none() || p.app == n.app)
                        && p.context.as_deref() == context
                })
            {
                groups
                    .entry((&n.topic, &n.app, context))
                    .or_default()
                    .push(n);
            }
        }
        groups
            .into_iter()
            .filter_map(|((topic, app, context), notes)| {
                let value = notes.first()?.label.as_ref()?;
                let except = notes.first()?.exception();
                if notes.len() < 2
                    || value == "unknown"
                    || notes.iter().any(|n| {
                        n.label.as_ref() != Some(value)
                            || n.exception() != except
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
                    context: context.map(String::from),
                    except: except.map(String::from),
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
                    !self.paused
                        && !skip
                        && p.context.is_none()
                        && p.scope == scope
                        && p.topic == topic
                        && p.app == app
                });
                return Ok(
                    json!({"preference":found.map(|p| &p.value),"except":found.and_then(|p|p.except.as_ref()),"revision":found.map(|p|p.revision),"action_authorized":false}),
                );
            }
            Set {
                scope,
                topic,
                app,
                also_app,
                source,
                except,
            } => {
                let scope = scope_key(&scope)?;
                identifier(&topic)?;
                ensure!(also_app.len() < 16, "select at most 16 recipients");
                let mut recipients = std::collections::BTreeSet::new();
                for recipient in std::iter::once(app).chain(also_app) {
                    identifier(&recipient)?;
                    ensure!(recipients.insert(recipient), "duplicate recipient");
                }
                check_text(&source)?;
                if let Some(e) = &except {
                    check_text(e)?;
                }
                let value = input.context("provide the preference on standard input")?;
                self.forget(&scope, &topic);
                self.serial += 1;
                let confirmed_at = timestamp();
                for app in recipients {
                    self.confirmed.push(Preference {
                        scope: scope.clone(),
                        topic: topic.clone(),
                        app,
                        value: value.clone(),
                        source: source.clone(),
                        except: except.clone(),
                        confirmed_at,
                        revision: self.serial,
                        evidence: vec![],
                        context: None,
                    });
                }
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
                        except: s.except,
                        context: s.context,
                        confirmed_at: timestamp(),
                        revision: self.serial,
                        evidence: s.evidence,
                    });
                } else {
                    self.remove(&scope, &s.evidence)
                }
            }
            Forget { scope, topic } => self.forget(&scope_key(&scope)?, &topic),
            Pattern(args) => {
                return self.learn_pattern(
                    args,
                    input.context("provide a JSON example on standard input")?,
                );
            }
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
                    !self.confirmed.iter().any(|p| p.scope == scope
                        && p.topic == topic
                        && (p.context.is_none() || p.app == app)),
                    "a confirmed preference already governs this topic. Edit or forget it first"
                );
                let line = input.context("provide the observation on standard input")?;
                self.check_new_source(&scope, &id, &line)?;
                ensure!(
                    !self.notes.iter().any(|n| n.scope == scope
                        && n.app == app
                        && n.topic == topic
                        && n.pattern.is_some()),
                    "use the existing contextual topic or a different topic"
                );
                self.notes.push(self::Note {
                    scope: scope.clone(),
                    id,
                    topic,
                    app,
                    line,
                    submitted: timestamp(),
                    policy,
                    label: None,
                    pattern: None,
                });
                self.review_new_example(&scope)?;
                if self.policy.immediate() {
                    let latest = self.notes.last().context("missing observation")?;
                    let ready = self
                        .suggestions(&scope)
                        .iter()
                        .any(|s| s.app == latest.app && s.topic == latest.topic);
                    let mut report = self.status();
                    report["suggestion_ready"] = ready.into();
                    return Ok(report);
                }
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

pub(crate) fn preferences(
    root: &Path,
    scope: &str,
    app: &str,
    context: Option<&str>,
    condition: Option<&str>,
    skip: bool,
) -> Result<(Vec<Value>, bool)> {
    identifier(app)?;
    for name in context.into_iter().chain(condition) {
        identifier(name)?;
    }
    if skip {
        return Ok((vec![], false));
    }
    let Some(mut store) = Store::open(root, false)? else {
        return Ok((vec![], true));
    };
    store.change(false, |state| {
        // Suppress even tentative leads when the owner has paused review or
        // already expressed a preference here, including a conditional one.
        let suggest = !state.paused
            && state.policy.immediate()
            && !state
                .confirmed
                .iter()
                .any(|p| p.scope == scope && p.app == app);
        Ok((
            state
                .confirmed
                .iter()
                .filter(|p| {
                    !state.paused
                        && p.scope == scope
                        && p.app == app
                        && p.applies(context, condition)
                })
                .map(Preference::advice)
                .collect(),
            suggest,
        ))
    })
}

fn fresh() -> State {
    State {
        policy: Policy::automatic(),
        ..State::default()
    }
}

pub fn run(db: &rusqlite::Connection, root: &Path, cmd: Command) -> Result<()> {
    use Command::*;
    let input = if matches!(cmd, Set { .. } | Note { .. } | Pattern(_)) {
        Some(read_line()?)
    } else {
        None
    };
    // Serialize automatic collection with the opt-out switch. Actual model
    // reviews stay on the explicit review/tick route, outside this transaction.
    let guard = matches!(
        cmd,
        Note { .. } | Pattern(_) | Set { .. } | Init | Configure(_) | Pause
    )
    .then(|| rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate))
    .transpose()?;
    let automatic = crate::memory::assisted::automatic::enabled(db, root)?;
    if let Pattern(args) = &cmd {
        ensure!(automatic, "automatic collection is off");
        args.validate_project(root)?;
    }
    let markdown = matches!(cmd, Command::Show { markdown: true, .. });
    let existing = Store::open(root, false)?;
    let mut data = match existing {
        Some(mut store) => match cmd {
            Init => bail!("profile already initialized"),
            Tick => reflection::review(&mut store, None)?,
            Review { scope } => reflection::review(&mut store, Some(scope_key(&scope)?))?,
            _ => store.change(false, |state| {
                ensure!(
                    automatic || !matches!(cmd, Note { .. }) || !state.policy.immediate(),
                    "automatic collection is off"
                );
                state.apply(cmd, input)
            })?,
        },
        None if automatic && matches!(cmd, Status | Show { .. } | Preview { .. }) => {
            fresh().apply(cmd, None)?
        }
        None if matches!(cmd, Init)
            || (automatic
                && matches!(
                    cmd,
                    Note { .. } | Pattern(_) | Set { .. } | Pause | Configure(_)
                )) =>
        {
            // Validate the first operation before creating any private file.
            let mut state = if automatic { fresh() } else { State::default() };
            // The first observation can already produce a review receipt.
            state.nonce = db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
            let result = state.apply(cmd, input)?;
            Store::open(root, true)?
                .context("failed to initialize profile")?
                .change(true, |initial| {
                    *initial = state;
                    Ok(result)
                })?
        }
        None if matches!(cmd, Status) => json!({"enabled":false,"mode":"off"}),
        None => bail!("profile disconnected. An owner can opt in with profile init"),
    };
    if let Some(tx) = guard {
        tx.commit()?;
    }
    if data.get("mode").is_some() {
        data["automatic_active"] =
            (automatic && data["mode"] == "automatic" && data["paused"] == false).into();
    }
    if markdown {
        println!("# Confirmed preferences\n");
        for p in data["confirmed"].as_array().context("invalid profile")? {
            if let Some(context) = p["context"].as_str() {
                println!("Context {context} · evidence {}", p["evidence"]);
            }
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
