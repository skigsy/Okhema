// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A durable reservation precedes every call. An ambiguous reply cannot launch a retry.
use super::*;
use crate::process;
use std::{
    fs,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, clap::ValueEnum, Default)]
#[serde(rename_all = "kebab-case")]
enum Mode {
    #[default]
    Off,
    /// Review each approved observation immediately with the built-in offline rules
    Automatic,
    OnDemand,
    Scheduled,
    Continuous,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, clap::ValueEnum, Default)]
#[serde(rename_all = "kebab-case")]
enum Provider {
    #[default]
    Rules,
    Local,
    Hosted,
}

#[derive(Clone, Serialize, Deserialize, Default, clap::Args)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    #[arg(value_enum)]
    mode: Mode,
    #[arg(long, value_enum, default_value = "rules")]
    provider: Provider,
    /// Absolute path to a trusted single-purpose executable
    #[arg(long)]
    adapter: Option<String>,
    /// Expected SHA-256 of that executable
    #[arg(long)]
    sha256: Option<String>,
    #[arg(long)]
    model: Option<String>,
    /// Total lifetime spending ceiling, in millionths of the provider's billing unit
    #[arg(long, default_value_t = 0)]
    budget_micros: u64,
    /// Maximum cost per review. The trusted adapter must also enforce this ceiling.
    #[arg(long, default_value_t = 0)]
    max_micros: u64,
    #[arg(long)]
    allow_paid: bool,
    #[arg(long,value_parser=clap::value_parser!(u32).range(1..=525600))]
    interval_minutes: Option<u32>,
}

fn choices(topic: &str) -> Result<&'static [&'static str]> {
    Ok(match topic {
        "detail" => &["concise", "detailed"],
        "tone" => &["formal", "casual"],
        "format" => &["bullets", "paragraphs", "tables"],
        "spelling" => &["british", "american"],
        "units" => &["metric", "imperial"],
        _ => bail!("review supports detail, tone, format, spelling and units"),
    })
}

impl Policy {
    pub(super) fn automatic() -> Self {
        Self {
            mode: Mode::Automatic,
            ..Self::default()
        }
    }

    pub(super) fn immediate(&self) -> bool {
        self.mode == Mode::Automatic
    }

    fn pin(&self) -> Result<()> {
        let path = process::executable(std::slice::from_ref(
            self.adapter.as_ref().context("provide --adapter")?,
        ))?;
        let mut hash = Sha256::new();
        std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
        ensure!(
            format!("{:x}", hash.finalize())
                .eq_ignore_ascii_case(self.sha256.as_deref().context("provide --sha256")?),
            "adapter digest changed"
        );
        Ok(())
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            !self.immediate()
                || (self.provider == Provider::Rules && self.interval_minutes.is_none()),
            "automatic review uses only built-in rules, without a timer"
        );
        if self.provider == Provider::Rules {
            ensure!(
                self.adapter.is_none() && self.sha256.is_none() && self.model.is_none(),
                "built-in review needs no adapter or model"
            );
        } else {
            self.pin()?;
            check_text(self.model.as_deref().context("provide --model")?)?;
        }
        if self.provider == Provider::Hosted {
            ensure!(
                self.allow_paid && self.max_micros > 0 && self.max_micros <= self.budget_micros,
                "hosted review requires explicit cost approval and a positive per-call and total ceiling"
            );
        } else {
            ensure!(
                !self.allow_paid && self.max_micros == 0 && self.budget_micros == 0,
                "local review must be free"
            );
        }
        Ok(())
    }
    fn fingerprint(&self) -> Result<String> {
        Ok(digest(&serde_json::to_vec(self)?))
    }
    pub(super) fn grant(&self, topic: &str, share: bool) -> Result<String> {
        ensure!(self.mode != Mode::Off, "reflection is off");
        choices(topic)?;
        ensure!(
            share == (self.provider == Provider::Hosted),
            "hosted notes require --share for this exact policy. Omit --share for local-only notes"
        );
        self.fingerprint()
    }
    fn period(&self) -> Option<u64> {
        let minutes = match self.mode {
            Mode::Continuous => self.interval_minutes.unwrap_or(5),
            Mode::Scheduled => self.interval_minutes.unwrap_or(1440),
            _ => return None,
        };
        Some(60 * u64::from(minutes))
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Review {
    spent: u64,
    last: Option<u64>,
    next: u64,
    pending: Option<Reservation>,
    counter: u64,
    report: Option<Value>,
}

impl Review {
    pub(super) fn invalidate(&mut self) {
        if let Some(p) = self.pending.as_mut() {
            p.cancelled = true
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Reservation {
    request: String,
    policy: String,
    max_micros: u64,
    started: u64,
    revisions: Vec<String>,
    cancelled: bool,
}

#[derive(Serialize)]
struct Example<'a> {
    topic: &'a str,
    text: &'a str,
    choices: &'static [&'static str],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    request: String,
    cost_micros: u64,
    labels: Vec<String>,
}

struct Batch {
    policy: Policy,
    reservation: Reservation,
    input: Value,
}

fn revision(note: &Note) -> Result<String> {
    Ok(digest(&serde_json::to_vec(note)?))
}

impl State {
    // The new observation and its free classification commit together. This
    // path never enters the adapter code, even if the owner changes policy.
    pub(super) fn review_new_example(&mut self, scope: &str) -> Result<()> {
        if self.policy.immediate()
            && let Some(batch) = self.reserve(Some(scope))?
        {
            let reply = rules(&batch)?;
            self.finish(&batch, reply)?;
        }
        Ok(())
    }

    pub(super) fn configure(&mut self, p: Policy) -> Result<()> {
        p.validate()?;
        ensure!(
            p.mode == Mode::Off || self.review.pending.is_none(),
            "reconcile the pending review first"
        );
        if let Some(r) = self.review.pending.as_mut() {
            r.cancelled = true;
        }
        self.policy = p;
        self.review.next = 0;
        Ok(())
    }

    fn reserve(&mut self, scope: Option<&str>) -> Result<Option<Batch>> {
        let now = timestamp();
        if scope.is_none()
            && (self.paused || self.policy.period().is_none() || self.review.next > now)
        {
            return Ok(None);
        }
        ensure!(
            !self.paused && self.policy.mode != Mode::Off,
            "reflection is off or paused"
        );
        ensure!(
            self.review.pending.is_none(),
            "a review is in flight or needs reconciliation"
        );
        let policy = self.policy.fingerprint()?;
        let mut revisions = vec![];
        let mut examples = vec![];
        let mut project = scope;
        let mut audience: Option<&str> = None;
        for n in &self.notes {
            if n.label.is_some()
                || n.policy != policy
                || n.submitted.saturating_add(90 * 86400) < now
            {
                continue;
            }
            if project.get_or_insert(&n.scope) != &n.scope
                || audience.get_or_insert(&n.app) != &n.app
            {
                continue;
            }
            revisions.push(revision(n)?);
            examples.push(Example {
                topic: &n.topic,
                text: &n.line,
                choices: choices(&n.topic)?,
            });
            if examples.len() >= 24 {
                break;
            }
        }
        if examples.is_empty() {
            return Ok(None);
        }
        let max_micros = self.policy.max_micros;
        ensure!(
            max_micros == 0
                || self
                    .review
                    .spent
                    .checked_add(max_micros)
                    .is_some_and(|n| n <= self.policy.budget_micros),
            "review exceeds remaining budget"
        );
        self.policy.validate()?;
        self.review.counter += 1;
        let request = digest(&serde_json::to_vec(&(
            &self.nonce,
            &policy,
            &revisions,
            self.review.counter,
            now,
        ))?);
        let input = json!({"version":1,"request":request,"max_micros":max_micros,"model":self.policy.model,"examples":examples});
        let reservation = Reservation {
            request,
            policy,
            max_micros,
            started: now,
            revisions,
            cancelled: false,
        };
        self.review.pending = Some(reservation.clone());
        self.review.next = now.saturating_add(self.policy.period().unwrap_or(0));
        Ok(Some(Batch {
            policy: self.policy.clone(),
            reservation,
            input,
        }))
    }

    fn current(&self, b: &Batch) -> Result<()> {
        ensure!(
            !self.paused
                && self.review.pending.as_ref() == Some(&b.reservation)
                && self.policy.fingerprint()? == b.reservation.policy,
            "review authority changed"
        );
        for hash in &b.reservation.revisions {
            ensure!(
                self.notes
                    .iter()
                    .any(|n| n.label.is_none() && revision(n).as_ref().ok() == Some(hash)),
                "review source withdrawn"
            );
        }
        Ok(())
    }

    fn finish(&mut self, b: &Batch, r: Reply) -> Result<Value> {
        self.current(b)?;
        let res = &b.reservation;
        ensure!(
            r.request == res.request
                && r.cost_micros <= res.max_micros
                && r.labels.len() == res.revisions.len(),
            "invalid review receipt"
        );
        for (hash, label) in res.revisions.iter().zip(r.labels) {
            let n = self
                .notes
                .iter_mut()
                .find(|n| revision(n).as_ref().ok() == Some(hash))
                .context("source no longer available")?;
            ensure!(
                label == "unknown" || choices(&n.topic)?.contains(&label.as_str()),
                "unexpected suggestion"
            );
            n.label = Some(label);
        }
        self.record(r.cost_micros, "complete")?;
        Ok(self.status())
    }

    fn record(&mut self, cost: u64, result: &str) -> Result<()> {
        let item = self.review.pending.take().context("no pending review")?;
        self.review.spent = self
            .review
            .spent
            .checked_add(cost)
            .context("invalid cost")?;
        self.review.last = Some(timestamp());
        self.review.report = Some(
            json!({"request":item.request,"result":result,"sources":item.revisions.len(),"cost_micros":cost}),
        );
        Ok(())
    }

    pub(super) fn reconcile(&mut self, request: &str, cost: u64, retry: bool) -> Result<()> {
        let r = self.review.pending.as_ref().context("no pending review")?;
        ensure!(
            r.request == request && (!retry || cost == 0),
            "confirm the request and cost before reconciling"
        );
        if !retry {
            for n in &mut self.notes {
                if n.label.is_none() && r.revisions.contains(&revision(n)?) {
                    n.label = Some("unknown".into())
                }
            }
        }
        if cost > r.max_micros {
            self.policy = Policy::default()
        }
        self.record(
            cost,
            if retry {
                "confirmed not run"
            } else {
                "reconciled without suggestions"
            },
        )
    }

    pub(super) fn status(&self) -> Value {
        let r = &self.review;
        let reserved = r.pending.as_ref().map(|v| v.max_micros).unwrap_or(0);
        json!({"enabled":true,"paused":self.paused,"mode":self.policy.mode,"provider":self.policy.provider,"model":self.policy.model,
               "budget_micros":self.policy.budget_micros,"max_micros":self.policy.max_micros,"spent_micros":r.spent,"reserved_micros":reserved,
               "last_run":r.last,"last_review":r.report,"next_eligible":self.policy.period().filter(|_|!self.paused&&r.pending.is_none()).map(|_|r.next),
               "pending":r.pending.as_ref().map(|v|&v.request),"observations":self.notes.len(),"confirmed":self.confirmed.len(),"action_authorized":false})
    }
}

fn classify(text: &str, options: &[Value]) -> String {
    let text = text.to_lowercase();
    let words: Vec<_> = text.split(|c: char| !c.is_alphabetic()).collect();
    let mut matches = options
        .iter()
        .filter_map(Value::as_str)
        .filter(|v| words.contains(v));
    let choice = matches.next();
    if matches.next().is_some()
        || [
            "no", "not", "never", "avoid", "except", "don", "isn", "wasn", "without",
        ]
        .iter()
        .any(|v| words.contains(v))
    {
        return "unknown".into();
    }
    choice.unwrap_or("unknown").to_owned()
}

fn rules(batch: &Batch) -> Result<Reply> {
    let examples = batch.input["examples"]
        .as_array()
        .context("missing examples")?;
    let labels = examples
        .iter()
        .map(|v| {
            classify(
                v["text"].as_str().unwrap_or_default(),
                v["choices"].as_array().unwrap(),
            )
        })
        .collect();
    Ok(Reply {
        request: batch.reservation.request.clone(),
        cost_micros: 0,
        labels,
    })
}

pub(super) fn review(store: &mut Store, scope: Option<String>) -> Result<Value> {
    let Some(batch) = store.change(false, |s| s.reserve(scope.as_deref()))? else {
        return store.change(false, |s| Ok(s.status()));
    };
    let p = &batch.policy;
    let result = (|| {
        let reply = if p.provider == Provider::Rules {
            rules(&batch)?
        } else {
            p.pin()?;
            let app = p.adapter.as_ref().context("missing approved adapter")?;
            let data = process::exchange(
                Path::new(app)
                    .parent()
                    .context("missing adapter directory")?,
                std::slice::from_ref(app),
                &[],
                serde_json::to_vec(&batch.input)?,
                Instant::now() + Duration::from_secs(45),
                8192,
                || store.change(false, |s| s.current(&batch)),
            )?;
            p.pin()?;
            serde_json::from_slice(&data)
                .map_err(|_| anyhow::anyhow!("malformed adapter response"))?
        };
        store.change(false, |s| s.finish(&batch, reply))
    })();
    result.with_context(|| {
        format!(
            "review {} requires reconciliation. No automatic retry",
            batch.reservation.request
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withdrawal_or_pause_invalidates_an_in_flight_decision_even_after_resume() {
        for withdraw in [true, false] {
            let mut state = State::default();
            state
                .configure(Policy {
                    mode: Mode::OnDemand,
                    ..Policy::default()
                })
                .unwrap();
            state
                .apply(
                    Command::Note {
                        scope: "desk".into(),
                        id: "source".into(),
                        topic: "tone".into(),
                        app: "editor".into(),
                        share: false,
                    },
                    Some("formal prose".into()),
                )
                .unwrap();
            let reserved = state.reserve(Some("desk")).unwrap().unwrap();
            assert!(state.reserve(Some("desk")).is_err());
            if withdraw {
                state
                    .apply(
                        Command::Withdraw {
                            scope: "desk".into(),
                            id: "source".into(),
                        },
                        None,
                    )
                    .unwrap();
            } else {
                state.apply(Command::Pause, None).unwrap();
                state.apply(Command::Resume, None).unwrap();
            }
            let request = reserved.reservation.request.clone();
            let late = Reply {
                request: request.clone(),
                cost_micros: 0,
                labels: vec!["formal".into()],
            };
            assert!(state.finish(&reserved, late).is_err());
            assert!(state.notes.iter().all(|n| n.label.is_none()));
            state.reconcile(&request, 0, false).unwrap();
            assert!(state.reserve(Some("desk")).unwrap().is_none());
        }
    }
}
