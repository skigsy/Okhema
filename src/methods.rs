// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Evaluate two skill texts against the same held-out work. Only a reviewed
//! plan may replace an exact skill revision. The original is preserved first.
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, time::Instant};

#[derive(Subcommand)]
pub enum Command {
    /// Inspect the comparison plan. Supply its digest to run the trusted judge.
    Compare {
        skill: String,
        candidate: PathBuf,
        /// Absolute trusted executable, optionally followed by fixed arguments
        #[arg(long)]
        judge: String,
        #[arg(long, allow_hyphen_values = true)]
        arg: Vec<String>,
        /// Distinct held-out inputs, including at least one regression check
        #[arg(long = "case", required = true)]
        cases: Vec<PathBuf>,
        #[arg(long)]
        approve: Option<String>,
        /// Replace this one revision only on strict improvement. Part of the approval.
        #[arg(long)]
        adopt_if_better: bool,
    },
    /// Restore the exact previous skill. Requires the digest printed on adoption.
    Rollback { skill: String, receipt: String },
}

fn sha(data: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let metadata = path.symlink_metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() <= limit && !fsutil::has_hard_links(path)?,
        "expected a bounded, single-owner file"
    );
    for p in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        ensure!(!fsutil::is_link(p)?, "no linked inputs")
    }
    let bytes = fs::read(path)?;
    ensure!(
        bytes.len() as u64 <= limit && !bytes.is_empty(),
        "empty or oversized input"
    );
    Ok(bytes)
}
fn text(path: &Path) -> Result<String> {
    Ok(String::from_utf8(read(path, 128 * 1024)?)?)
}
fn skill_path(root: &Path, skill: &str) -> Result<PathBuf> {
    ensure!(
        work::valid(skill) && work::file_safe(skill) && !skill.ends_with('.'),
        "use a simple skill name"
    );
    let plan = setup::load(root)?;
    ensure!(
        matches!(plan.work, work::Backend::Local { .. }),
        "use the local skills owner"
    );
    Ok(root
        .join(if plan.nested() {
            "Systems/Skills"
        } else {
            "Skills"
        })
        .join(skill)
        .join("SKILL.md"))
}
#[derive(Serialize, Deserialize)]
struct Receipt {
    workspace: String,
    skill: String,
    original: String,
    replacement: String,
    approval: String,
    scores: Vec<(u8, u8)>,
}
fn better(scores: &[(u8, u8)]) -> bool {
    scores.len() >= 2
        && scores.iter().all(|&(a, b)| b >= a && b <= 100)
        && scores.iter().any(|&(a, b)| b > a)
}
fn store(root: &Path) -> Result<PathBuf> {
    let dir = root.join(".okhema/methods");
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    ensure!(
        dir.is_dir() && !fsutil::is_link(&dir)?,
        "invalid history directory"
    );
    Ok(dir)
}
fn publish(path: &Path, expected: &str, replacement: &str) -> Result<()> {
    ensure!(text(path)? == expected, "skill changed since review");
    fsutil::write_atomic(path, replacement.as_bytes())?;
    ensure!(text(path)? == replacement, "skill readback failed");
    Ok(())
}

pub fn run(root: &Path, db: &mut Connection, cmd: Command) -> Result<()> {
    let workspace: String =
        db.query_row("SELECT id FROM workspace WHERE singleton=1", [], |r| {
            r.get(0)
        })?;
    let root = &root.canonicalize()?;
    match cmd {
        Command::Rollback { skill, receipt } => {
            ensure!(
                receipt.len() == 64 && receipt.bytes().all(|b| b.is_ascii_hexdigit()),
                "invalid receipt"
            );
            let target = skill_path(root, &skill)?;
            let raw = read(&store(root)?.join(format!("{receipt}.json")), 1024 * 1024)?;
            ensure!(sha(&raw) == receipt, "receipt changed");
            let previous: Receipt = serde_json::from_slice(&raw)?;
            ensure!(
                previous.workspace == workspace && previous.skill == skill,
                "wrong skill or workspace"
            );
            let _lock = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            publish(
                &target,
                &text_checked(&target, &previous.replacement)?,
                &previous.original,
            )?;
            println!(
                "{}",
                json!({"rolled_back":skill,"sha256":sha(&previous.original)})
            );
        }
        Command::Compare {
            skill,
            candidate,
            judge,
            arg,
            cases,
            approve,
            adopt_if_better,
        } => {
            let target = skill_path(root, &skill)?;
            let candidate = std::path::absolute(candidate)?;
            let original = text(&target)?;
            let next = text(&candidate)?;
            ensure!(
                !next.trim().is_empty() && next != original,
                "expected a changed, nonempty skill"
            );
            ensure!(
                (2..=24).contains(&cases.len()),
                "provide 2 to 24 independent held-out cases"
            );
            let args: Vec<_> = std::iter::once(judge).chain(arg).collect();
            let exe = process::executable(&args)?;
            let judge_hash = sha(fs::read(exe)?);
            let inputs = cases
                .iter()
                .map(|p| text(&std::path::absolute(p)?))
                .collect::<Result<Vec<_>>>()?;
            let hashes = inputs.iter().map(sha).collect::<Vec<_>>();
            ensure!(
                hashes.iter().collect::<HashSet<_>>().len() == inputs.len(),
                "duplicate case"
            );
            let plan = json!({"workspace":workspace,"skill":skill,"current":sha(&original),"candidate":sha(&next),"judge":args,"judge_sha256":judge_hash,"cases":hashes,"adopt_if_better":adopt_if_better});
            let id = sha(serde_json::to_vec(&plan)?);
            let Some(approval) = approve else {
                println!("{}", json!({"plan":plan,"approve":id}));
                return Ok(());
            };
            ensure!(approval == id, "comparison changed. Review again.");
            let still_current = || -> Result<()> {
                ensure!(
                    text(&target)? == original
                        && text(&candidate)? == next
                        && sha(fs::read(exe)?) == judge_hash,
                    "inputs changed"
                );
                for (path, digest) in cases.iter().zip(&hashes) {
                    ensure!(
                        sha(text(&std::path::absolute(path)?)?) == *digest,
                        "case changed"
                    );
                }
                Ok(())
            };
            let until = Instant::now() + Duration::from_secs(90);
            let mut scores = vec![];
            for case in &inputs {
                let judge = |method: &str| -> Result<u8> {
                    still_current()?;
                    let input = serde_json::to_vec(&json!({"skill":method,"case":case}))?;
                    let raw = process::exchange(root, &args, &[], input, until, 2048, || Ok(()))?;
                    #[derive(Deserialize)]
                    #[serde(deny_unknown_fields)]
                    struct Grade {
                        score: u8,
                    }
                    let grade: Grade = serde_json::from_slice(&raw)?;
                    ensure!(grade.score <= 100, "invalid score");
                    Ok(grade.score)
                };
                scores.push((judge(&original)?, judge(&next)?));
            }
            still_current()?;
            let improved = better(&scores);
            let mut result =
                json!({"scores":scores,"improved":improved,"adopted":false,"approval":approval});
            if improved && adopt_if_better {
                let _lock = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
                still_current()?;
                let entry = Receipt {
                    workspace,
                    skill: skill.clone(),
                    original: original.clone(),
                    replacement: sha(&next),
                    approval,
                    scores,
                };
                let data = serde_json::to_vec(&entry)?;
                let digest = sha(&data);
                let backup = store(root)?.join(format!("{digest}.json"));
                if !backup.try_exists()? {
                    fsutil::write_atomic(&backup, &data)?;
                }
                ensure!(read(&backup, 1024 * 1024)? == data, "invalid backup");
                eprintln!("Rollback receipt: {digest}");
                publish(&target, &original, &next)?;
                result["rollback"] = digest.into();
                result["adopted"] = true.into();
            }
            println!("{result}");
        }
    }
    Ok(())
}
fn text_checked(path: &Path, expected: &str) -> Result<String> {
    let value = text(path)?;
    ensure!(sha(&value) == expected, "newer edits exist");
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn must_improve_without_regression() {
        assert!(better(&[(20, 80), (90, 90)]));
        for sample in [
            vec![(20, 99), (95, 94)],
            vec![(20, 20), (90, 90)],
            vec![(0, 100)],
            vec![(0, 101), (90, 90)],
        ] {
            assert!(!better(&sample));
        }
    }
    #[test]
    fn edit_preserves_newer_work() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().canonicalize().unwrap().join("SKILL.md");
        fs::write(&path, "owner change").unwrap();
        assert!(publish(&path, "before", "candidate").is_err());
        assert_eq!(text(&path).unwrap(), "owner change");
        publish(&path, "owner change", "candidate").unwrap();
        assert!(text_checked(&path, &sha("old")).is_err());
        publish(
            &path,
            &text_checked(&path, &sha("candidate")).unwrap(),
            "owner change",
        )
        .unwrap();
    }
}
