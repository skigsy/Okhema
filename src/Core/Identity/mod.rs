// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! Recognize only one state owner. Display labels have no authority.
use super::*;

fn present(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub fn check_layout(root: &Path) -> Result<bool> {
    ensure!(
        !present(&root.join(".veebzy"))?,
        "Existing Veebzy workspace. Keep its binary and ledger together. See UPDATE.md."
    );
    // A preview could leave an empty directory after interrupted setup.
    // Ordinary files and populated design folders are not workspace roots.
    if present(root)? {
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            if !fsutil::preview_state(&entry.file_name()) {
                continue;
            }
            let path = entry.path();
            ensure!(
                !fsutil::is_link(&path)?
                    && (!entry.file_type()?.is_dir()
                        || (!present(&path.join("state.sqlite"))?
                            && !present(&path.join("remote.json"))?
                            && fs::read_dir(&path)?.next().transpose()?.is_some())),
                "Legacy workspace found. Keep its original ledger and executable together. See UPDATE.md."
            );
        }
    }
    let state = root.join(".okhema");
    if !present(&state)? {
        return Ok(false);
    }
    ensure!(
        !fsutil::is_link(&state)? && state.is_dir(),
        "invalid or linked state directory"
    );
    for file in [root.join(DB), state.join("remote.json")] {
        ensure!(
            !present(&file)? || (!fsutil::is_link(&file)? && file.is_file()),
            "invalid or linked workspace marker"
        );
    }
    Ok(true)
}

pub fn discover<'a>(explicit: Option<&'a Path>, cwd: &'a Path) -> Result<Option<&'a Path>> {
    if let Some(root) = explicit {
        check_layout(root)?;
        return Ok(Some(root));
    }
    for root in cwd.ancestors() {
        if check_layout(root)? {
            ensure!(
                root.join(DB).is_file() || root.join(".okhema/remote.json").is_file(),
                "partial .okhema state. Inspect the workspace before continuing"
            );
            return Ok(Some(root));
        }
    }
    Ok(None)
}

pub fn show(root: &Path, db: &Connection) -> Result<()> {
    let (id, app): (String, Option<String>) =
        db.query_row("SELECT id,app FROM workspace WHERE singleton=1", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    println!(
        "{}",
        serde_json::json!({"id":id,"name":setup::load(root)?.name,"preferred_app":app,"schema":VERSION})
    );
    Ok(())
}
