// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Optional workspace-local .okhema/scope-aliases.json:
//! {"groups":[["project","projects/project","repo/project"],["check/site","infra/site"]]}
//! Each group names the same subtree. Roots must be globally disjoint. A claim above a
//! root also reserves that group's other spellings, never their unrelated siblings.

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path};

#[derive(Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScopeAliases {
    groups: Vec<Vec<String>>,
}

pub fn scope(raw: &str) -> Result<String> {
    let path = raw.replace('\\', "/").to_lowercase();
    ensure!(
        path.split('/').all(|part| !part.is_empty()
            && part.trim() == part
            && !part.ends_with('.')
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || " ._-@+".contains(c))),
        "use a simple relative path without aliases"
    );
    Ok(path)
}

pub fn covers(parent: &str, child: &str) -> bool {
    child == parent
        || child
            .strip_prefix(parent)
            .is_some_and(|s| s.starts_with('/'))
}

impl ScopeAliases {
    pub fn load(root: &Path) -> Result<Self> {
        let file = root.join(".okhema/scope-aliases.json");
        match fs::symlink_metadata(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            meta => ensure!(meta?.is_file(), "scope-aliases.json must be a regular file"),
        }
        Self::parse(&fs::read(file)?).context("invalid .okhema/scope-aliases.json")
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        // Serde also accepts structs as positional arrays. Require the named object.
        ensure!(
            bytes.trim_ascii_start().starts_with(b"{"),
            "expected a JSON object"
        );
        let mut aliases: Self = serde_json::from_slice(bytes)?;
        ensure!(
            !aliases.groups.is_empty(),
            "provide at least one alias group"
        );
        let mut roots = BTreeSet::new();
        for group in &mut aliases.groups {
            ensure!(group.len() >= 2, "provide two or more equivalent scopes");
            for name in group.iter_mut() {
                *name = scope(name)?;
                ensure!(roots.insert(name.clone()), "duplicate alias root");
            }
            group.sort();
        }
        for root in &roots {
            for (i, _) in root.match_indices('/') {
                ensure!(!roots.contains(&root[..i]), "nested alias roots");
            }
        }
        aliases.groups.sort();
        Ok(aliases)
    }

    pub fn digest(&self) -> String {
        if self.groups.is_empty() {
            return String::new();
        }
        let bytes = serde_json::to_vec(self).expect("string lists serialize");
        format!("{:x}", Sha256::digest(bytes))
    }

    pub fn expand(&self, raw: &str) -> Result<Vec<String>> {
        let path = scope(raw)?;
        let mut paths = BTreeSet::from([path.clone()]);
        for group in &self.groups {
            if let Some(prefix) = group.iter().find(|p| covers(p, &path)) {
                let suffix = &path[prefix.len()..];
                paths.extend(group.iter().map(|p| format!("{p}{suffix}")));
            } else if group.iter().any(|p| covers(&path, p)) {
                paths.extend(group.iter().cloned());
            }
        }
        Ok(paths.into_iter().collect())
    }
}
