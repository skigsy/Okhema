// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

use std::{fs, path::Path};

#[test]
fn core_directory_names_and_ledger_writers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let names = |dir: &Path| {
        fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>()
    };
    assert!(names(&root).iter().any(|n| n == "Core"));
    let core = names(&root.join("Core"));
    for name in [
        "Identity",
        "Permissions",
        "Work Lifecycle",
        "Evidence",
        "Recovery",
    ] {
        assert!(core.iter().any(|n| n == name), "missing Core/{name}");
    }
    check_writers(&root, &root);
}

// Catch inline SQL that bypasses the owning module. Schema migrations live in Recovery.
fn check_writers(root: &Path, dir: &Path) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            check_writers(root, &path);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let source = fs::read_to_string(&path).unwrap().to_ascii_lowercase();
            if !path.starts_with(root.join("Core/Evidence")) {
                let compact: String = source.chars().filter(|c| !c.is_whitespace()).collect();
                assert!(
                    !compact.contains("o.at+s.minutes*60"),
                    "{path:?} duplicates evidence expiry"
                );
            }
            let tokens: Vec<_> = source
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .filter(|s| !s.is_empty())
                .collect();
            for (i, pair) in tokens.windows(2).enumerate() {
                if pair[0] == "from" && (i == 0 || tokens[i - 1] != "delete") {
                    continue;
                }
                if !matches!(pair[0], "into" | "update" | "from") {
                    continue;
                }
                let owner = match pair[1] {
                    "jobs"
                    | "events"
                    | "app_attempts"
                    | "scopes"
                    | "dispatches"
                    | "agent_runs"
                    | "effects"
                    | "needs"
                    | "pending_assessments"
                    | "unconfirmed_runs"
                    | "requests" => "Work Lifecycle",
                    "observations" | "systems" | "registry_sources" | "edges" | "registry"
                    | "documents" | "job_snapshots" | "job_blobs" => "Evidence",
                    _ => continue,
                };
                assert!(
                    path.starts_with(root.join("Core").join(owner)),
                    "{path:?} writes {} outside {owner}",
                    pair[1]
                );
            }
        }
    }
}
