// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Private, local agreement on a free-form proposal. No source or proposal ever
//! enters the adapter queue. Only explicit owner confirmation creates advice.
use super::*;

#[derive(Serialize, Deserialize)]
pub(super) enum Schema {
    #[serde(rename = "context-v1")]
    ContextV1,
}

#[derive(clap::Args)]
pub struct Input {
    scope: String,
    /// Stable identifier of this original, independent example
    id: String,
    topic: String,
    #[arg(long)]
    app: String,
    /// Exact activity identifier, for example design-review
    #[arg(long)]
    context: String,
    /// Earlier source explicitly corrected by this example. Repeat for each correction.
    #[arg(long, value_name = "ID")]
    supersedes: Vec<String>,
}

impl Input {
    pub(super) fn validate_project(&self, root: &Path) -> Result<()> {
        let projects = crate::setup::load(root)?.projects.to_lowercase();
        let key = crate::reader::scope_key(&self.scope)?;
        ensure!(
            key.starts_with(&format!("{projects}/")),
            "choose an exact project scope"
        );
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Example {
    example: String,
    value: Option<String>,
    except: Option<String>,
}

impl Example {
    // Recognize only an explicit preference at the start of the owner's line.
    // Preserve negatives, qualifiers, case and numbers in the entire remainder.
    fn proposal(&self) -> Result<String> {
        let text = self.example.trim();
        let value = match self.value.as_deref() {
            Some(value) => value.trim(),
            None => {
                let clause = ["I prefer ", "My preference is ", "I want "]
                    .into_iter()
                    .find_map(|prefix| {
                        let first = text.get(..prefix.len())?;
                        first
                            .eq_ignore_ascii_case(prefix)
                            .then(|| &text[prefix.len()..])
                    })
                    .context("use a clear statement of preference or supply a proposed value")?
                    .trim();
                clause.strip_suffix('.').unwrap_or(clause)
            }
        };
        check_text(value)?;
        ensure!(
            value != "unknown" && value.chars().any(char::is_alphanumeric),
            "missing proposed preference"
        );
        Ok(value.to_owned())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Details {
    context: String,
    except: Option<String>,
    supersedes: Vec<String>,
    group_revision: u64,
}

impl Note {
    pub(super) fn context(&self) -> Option<&str> {
        self.pattern.as_ref().map(|p| p.context.as_str())
    }

    pub(super) fn exception(&self) -> Option<&str> {
        self.pattern.as_ref()?.except.as_deref()
    }
}

impl Preference {
    pub(super) fn applies(&self, context: Option<&str>, condition: Option<&str>) -> bool {
        // Older general preferences keep their existing free-text exceptions.
        self.context.is_none()
            || (self.context.as_deref() == context
                && self
                    .except
                    .as_deref()
                    .is_none_or(|excluded| condition.is_some_and(|current| current != excluded)))
    }

    pub(super) fn advice(&self) -> Value {
        let mut advice = json!({"topic":self.topic, "value":self.value, "except":self.except, "revision":self.revision});
        if let Some(context) = &self.context {
            advice["context"] = json!(context);
            advice["evidence"] = json!(self.evidence);
            advice["confirmed_at"] = json!(self.confirmed_at);
        }
        advice
    }
}

impl State {
    pub(super) fn learn_pattern(&mut self, args: Input, text: String) -> Result<Value> {
        ensure!(
            !self.paused && self.policy.immediate(),
            "use an unpaused automatic rules profile"
        );
        let scope = scope_key(&args.scope)?;
        for key in [&args.id, &args.topic, &args.app, &args.context] {
            identifier(key)?;
        }
        ensure!(
            text.starts_with('{'),
            "provide a JSON object with example and optional value and except"
        );
        let sample: Example = serde_json::from_str(&text)
            .map_err(|_| anyhow::anyhow!("expected example with optional value and except"))?;
        check_text(&sample.example)?;
        let value = sample.proposal()?;
        if let Some(except) = &sample.except {
            identifier(except)?;
        }
        self.check_new_source(&scope, &args.id, &sample.example)?;
        let same_topic = |n: &Note| n.scope == scope && n.topic == args.topic && n.app == args.app;
        let matching = |n: &Note| same_topic(n) && n.context() == Some(&args.context);
        let governs =
            |p: &Preference| p.scope == scope && p.topic == args.topic && p.app == args.app;
        ensure!(
            !self
                .confirmed
                .iter()
                .any(|p| governs(p) && p.context.is_none())
                && !self
                    .notes
                    .iter()
                    .any(|n| same_topic(n) && n.context().is_none()),
            "a general preference or observation already covers this topic"
        );
        // Validate the entire correction before withdrawing even one source.
        let mut seen = BTreeSet::new();
        for old in &args.supersedes {
            ensure!(
                seen.insert(old) && self.notes.iter().any(|n| matching(n) && &n.id == old),
                "correction needs distinct current sources for this topic, app and context"
            );
        }
        self.remove(&scope, &args.supersedes);

        // Preserve spelling, punctuation, case and numbers. A differing exception
        // is itself a conflict. No majority or newer timestamp overrules it.
        let conflict = self.notes.iter().any(|n| {
            matching(n)
                && (n.label.as_ref() != Some(&value) || n.exception() != sample.except.as_deref())
        });
        if conflict {
            self.confirmed
                .retain(|p| !governs(p) || p.context.as_ref() != Some(&args.context));
        }
        self.pattern_schema = Some(Schema::ContextV1);
        self.serial += 1;
        // Bind confirmation to this group's current evidence, including a
        // contradiction later withdrawn. Other projects keep their review IDs.
        for note in self.notes.iter_mut().filter(|n| matching(n)) {
            if let Some(pattern) = &mut note.pattern {
                pattern.group_revision = self.serial;
            }
        }
        self.notes.push(Note {
            scope: scope.clone(),
            id: args.id,
            topic: args.topic.clone(),
            app: args.app.clone(),
            line: sample.example,
            submitted: timestamp(),
            // Local evidence is already labelled. Adapter approval fingerprints
            // are hex strings, so even an unlabeled copy would remain ineligible.
            policy: "local-pattern-v1".into(),
            label: Some(value),
            pattern: Some(Details {
                context: args.context.clone(),
                except: sample.except,
                supersedes: args.supersedes,
                group_revision: self.serial,
            }),
        });
        let ready = self.suggestions(&scope).iter().any(|s| {
            s.topic == args.topic && s.app == args.app && s.context.as_ref() == Some(&args.context)
        });
        Ok(json!({"conflict":conflict, "suggestion_ready":ready, "action_authorized":false}))
    }
}

#[test]
fn the_first_pattern_marks_the_store_for_context_aware_readers() {
    let mut state = fresh();
    let legacy = serde_json::to_value(&state).unwrap();
    assert!(legacy.get("pattern_schema").is_none());
    state = serde_json::from_value(legacy).unwrap();
    state
        .learn_pattern(
            Input {
                scope: "Projects/work".into(),
                id: "one".into(),
                topic: "order".into(),
                app: "desk".into(),
                context: "review".into(),
                supersedes: vec![],
            },
            r#"{"example":"I prefer blockers first."}"#.into(),
        )
        .unwrap();
    let mut stored = serde_json::to_value(state).unwrap();
    assert_eq!(stored["pattern_schema"], "context-v1");
    stored["pattern_schema"] = json!("unsupported");
    assert!(serde_json::from_value::<State>(stored).is_err());
}
