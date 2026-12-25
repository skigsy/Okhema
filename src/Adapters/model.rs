// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! One bounded model turn per process. Providers are explicitly selected trusted programs.
use super::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Reply {
    Read { tool: String, system: String },
    Finish { answer: String },
}
pub(super) enum Provider {
    Receipt,
    Command {
        args: Vec<String>,
        soul: Option<String>,
        identity: Value,
    },
}
impl Provider {
    pub(super) fn parse(db: &Connection, root: &Path, input: &str) -> Result<Self> {
        if input == "receipt" {
            return Ok(Self::Receipt);
        }
        let plugin = plugins::selected(db, root, input, plugins::Kind::Model)?;
        let soul = if plugin.share_soul {
            let name = setup::soul_file(root)?;
            let path = root.join(name);
            ensure!(
                !fsutil::is_link(&path)? && path.is_file(),
                "expected local {name}"
            );
            use std::io::Read;
            let mut text = String::new();
            fs::File::open(&path)?
                .take(65537)
                .read_to_string(&mut text)?;
            ensure!(text.len() <= 65536, "soul exceeds 64 KiB");
            Some(text)
        } else {
            None
        };
        let identity = plugins::identity(&plugin.command)?;
        Ok(Self::Command {
            args: plugin.command,
            soul,
            identity,
        })
    }
    pub(super) fn reply(
        &self,
        request: Value,
        mut check: impl FnMut() -> Result<()>,
        until: Instant,
    ) -> Result<Reply> {
        check()?;
        let Self::Command {
            args,
            soul,
            identity,
        } = self
        else {
            return if request["receipt"].is_null() {
                Ok(Reply::Read {
                    tool: "latest_observation".into(),
                    system: request["system"].as_str().context("missing system")?.into(),
                })
            } else {
                Ok(Reply::Finish {
                    answer: String::new(),
                })
            };
        };
        ensure!(
            plugins::identity(args)? == *identity,
            "provider changed during run"
        );
        let mut request = request;
        if let Some(s) = soul {
            request["soul"] = json!(s);
        }
        let bytes = process::exchange(
            &env::temp_dir(),
            args,
            &[],
            serde_json::to_vec(&request)?,
            until,
            32768,
            check,
        )?;
        serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("invalid provider response"))
    }
}
pub(super) fn request(task: &str, system: &str, receipt: Option<&Value>) -> Value {
    json!({"version":1,"task":task,"system":system,"receipt":receipt,
        "tools":if receipt.is_some(){vec![]}else{vec!["latest_observation"]}})
}
