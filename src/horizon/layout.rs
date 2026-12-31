// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Move only known directories in a stopped Solo installation. The journal
//! blocks normal readers after an interruption. Never execute a saved plan.
use super::*;

const JOURNAL: &str = ".okhema/layout-transition.json";

#[derive(Serialize)]
struct Change {
    source: PathBuf,
    destination: PathBuf,
    hashes: BTreeMap<String, String>,
}
#[derive(Serialize)]
struct Review {
    workspace: PathBuf,
    before: Set,
    to: u8,
    moves: Vec<Change>,
}

fn files(dir: &Path) -> Result<BTreeMap<String, String>> {
    let mut members = BTreeSet::new();
    inventory(dir, "", &mut members, true)?;
    members
        .into_iter()
        .map(|key| {
            let hash = digest(&regular(dir, &key)?)?;
            Ok((key, hash))
        })
        .collect()
}

fn review(root: &Path, to: u8) -> Result<Review> {
    let before = collect(root, &[])?;
    // A plan hash binds the bytes we see. Separately verify those bytes
    // against the last recorded digest before proposing any directory move.
    let db = stopped_ledger(root, DB)?;
    let mut jobs=db.prepare("SELECT id, (SELECT digest FROM events WHERE job=jobs.id AND digest IS NOT NULL ORDER BY rowid DESC LIMIT 1) FROM jobs WHERE state IN ('done','cancelled')")?;
    for row in jobs.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
    })? {
        let (id, saved) = row?;
        if let Some(expected) = saved {
            ensure!(work::valid(&id) && work::file_safe(&id), "invalid job ID");
            let note = crate::handoff::relative(&db, root, &id)?;
            ensure!(
                before.files.get(&format!("files/{note}")) == Some(&expected),
                "missing or changed recorded handoff {id}"
            );
        }
    }
    ensure!(
        root.join("Systems").is_dir(),
        "prepare a Systems directory before migrating"
    );
    for name in ["Memory", "Systems", "Storage", "Deliverables"] {
        setup::check_dir(&root.join(name))?;
    }
    let config = setup::load(root)?;
    ensure!(config.nested() != (to == 2), "layout already selected");
    ensure!(
        config.projects.eq_ignore_ascii_case("Projects"),
        "custom project roots require a separate layout review"
    );
    // An older installed copy cannot safely honor the layout flag.
    let local = regular(root, &setup::binary())?;
    ensure!(
        digest(&local)? == digest(&std::env::current_exe()?)?,
        "complete the executable upgrade first"
    );
    let mut moves = vec![];
    let mut propose = |legacy: PathBuf, nested: PathBuf, required: bool| -> Result<()> {
        let (source, destination) = if to == 2 {
            (legacy, nested)
        } else {
            (nested, legacy)
        };
        setup::check_dir(&source)?;
        ensure!(
            destination.symlink_metadata().is_err() && !destination.try_exists()?,
            "conflicting destination {}",
            destination.display()
        );
        if source.try_exists()? {
            let hashes = files(&source)?;
            moves.push(Change {
                source,
                destination,
                hashes,
            });
        } else {
            ensure!(!required, "missing source {}", source.display());
        }
        Ok(())
    };
    propose(root.join("Handoffs"), root.join("Memory/Handoffs"), true)?;
    for name in ["Skills", "Recovery", "Routines"] {
        propose(root.join(name), root.join("Systems").join(name), false)?;
    }
    if !config.storage.is_empty() {
        let old = crate::storage::sibling(root)?;
        setup::check_dir(&old)?;
        for part in config.storage {
            propose(
                old.join(part.folder(false)),
                root.join("Storage").join(part.folder(true)),
                true,
            )?;
        }
    }
    Ok(Review {
        workspace: root.to_owned(),
        before,
        to,
        moves,
    })
}

pub fn run(workspace: &Path, to: u8, approved: Option<&str>) -> Result<()> {
    let root = directory(workspace)?;
    let plan = review(&root, to)?;
    let bytes = serde_json::to_vec(&plan)?;
    let hash = format!("{:x}", sha2::Sha256::digest(&bytes));
    let Some(pin) = approved else {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({"sha256":hash,"plan":plan}))?
        );
        return Ok(());
    };
    ensure!(pin == hash, "layout plan changed. Review again");
    let settings = regular(&root, SETTINGS)?;
    let original = fs::read(&settings)?;
    ensure!(
        format!("{:x}", sha2::Sha256::digest(&original)) == plan.before.files[CONFIG],
        "configuration changed"
    );
    let mut config: serde_json::Value = serde_json::from_slice(&original)?;
    if to == 2 {
        config["layout"] = 2.into()
    } else {
        config
            .as_object_mut()
            .context("invalid settings")?
            .remove("layout");
    }
    let updated = serde_json::to_vec_pretty(&config)?;
    let journal = root.join(JOURNAL);
    let rollback = root.join(format!(".okhema/layout-{hash}.json"));
    if rollback.try_exists()? {
        ensure!(
            !fsutil::is_link(&rollback)? && fs::read(&rollback)? == original,
            "unexpected rollback copy"
        );
    } else {
        write(&rollback, &original)?;
    }
    write(&journal, &bytes)?;
    if to == 2 {
        for name in ["Storage", "Deliverables"] {
            if !root.join(name).try_exists()? {
                make(&root.join(name))?;
            }
        }
    }
    for item in &plan.moves {
        closed(&root, DB)?;
        let parent = item.destination.parent().context("missing parent")?;
        if !parent.try_exists()? {
            make(parent)?;
        }
        setup::check_dir(parent)?;
        ensure!(
            files(&item.source)? == item.hashes
                && !item.destination.try_exists()?
                && item.destination.symlink_metadata().is_err(),
            "changed source or destination"
        );
        fs::rename(&item.source, &item.destination)?;
        ensure!(
            files(&item.destination)? == item.hashes,
            "file mismatch after move"
        );
    }
    ensure!(
        fs::read(&settings)? == original
            && digest(&regular(&root, DB)?)? == plan.before.files[LEDGER],
        "settings or ledger changed during move"
    );
    fsutil::write_atomic(&settings, &updated)?;
    ensure!(
        fs::read(&settings)? == updated && fs::read(&journal)? == bytes,
        "unexpected layout write"
    );
    fs::remove_file(&journal)?;
    ensure!(
        setup::load(&root)?.nested() == (to == 2),
        "unexpected layout"
    );
    println!(
        "Verified layout {to} · {hash}. Check doctor, existing job notes, backups and update-plan --instructions before resuming."
    );
    Ok(())
}
