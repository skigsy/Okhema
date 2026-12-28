// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Standalone local rehearsal, and a provenance-aware read view over existing observations.
use super::*;
use serde_json::Value;
use std::process::Command;
#[path = "ikhnos.rs"]
mod ikhnos;
#[path = "memory.rs"]
mod memory;
#[path = "swarm.rs"]
mod swarm;

#[derive(Subcommand)]
pub enum Trial {
    /// Recall a corrected count and catch a repeated ID using three verified orders
    Ikhnos {
        destination: PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// Pass a fictional order to a new reader and explore the evidence in Ikhnos
    Memory {
        destination: PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// Build one artwork with parallel workers, a waiting claim and a transfer
    Swarm {
        destination: PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// Create two example projects and prove a downstream break and repair
    Start {
        destination: PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// Synthetic reader used by this trial. No external script is loaded.
    #[command(hide = true)]
    Read { file: PathBuf },
    #[command(hide = true)]
    Produce { file: PathBuf },
}

pub fn trial(action: Trial) -> Result<()> {
    let consumer = matches!(action, Trial::Read { .. });
    match action {
        Trial::Ikhnos { destination, apply } => ikhnos::run(&destination, apply),
        Trial::Memory { destination, apply } => memory::run(&destination, apply),
        Trial::Swarm { destination, apply } => swarm::run(&destination, apply),
        Trial::Read { file } | Trial::Produce { file } => {
            let payload: Value = serde_json::from_slice(&fs::read(file)?)?;

            ensure!(
                if consumer {
                    payload["pending"].is_u64()
                } else {
                    payload
                        .as_object()
                        .is_some_and(|o| o.values().any(Value::is_u64))
                },
                "reader expects a numeric pending field"
            );
            Ok(())
        }
        Trial::Start { destination, apply } => demo(&destination, apply),
    }
}

fn demo(destination: &Path, apply: bool) -> Result<()> {
    let dir = std::path::absolute(destination)?;
    ensure!(
        !dir.try_exists()?,
        "use a new directory. Existing folders are never reused"
    );
    let exe = env::current_exe()?;
    local(
        dir.parent()
            .context("choose a folder in an existing local directory")?,
    )?;
    println!(
        "Offline trial in {}: a producer, its dashboard and a private Solo workspace. No agent settings change.",
        dir.display()
    );
    if !apply {
        println!("Add --apply to create and run the example.");
        return Ok(());
    }
    fs::create_dir(&dir)?;
    let project = dir.join("producer");
    let reader = dir.join("dashboard");
    let studio = dir.join("studio");
    fs::create_dir(&project)?;
    fs::create_dir(&reader)?;
    fs::write(
        reader.join("package.json"),
        br#"{"dependencies":{"producer":"file:../producer"}}"#,
    )?;
    fs::write(
        reader.join("README.md"),
        "The dashboard reads the pending field. It must be a nonnegative integer.\n",
    )?;
    fs::write(
        project.join("README.md"),
        "The producer emits a count. Run the dashboard check before changing its field name.\n",
    )?;
    fs::write(project.join("changed.json"), br#"{"queued":4}"#)?;
    fs::write(project.join("restored.json"), br#"{"pending":4}"#)?;
    let call = |cwd: &Path, args: &[&str], expected: bool| -> Result<String> {
        let result = Command::new(&exe).current_dir(cwd).args(args).output()?;
        ensure!(
            result.status.success() == expected,
            "trial step {args:?} returned {}: {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        );
        Ok(String::from_utf8(result.stdout)?)
    };
    call(
        &dir,
        &[
            "setup",
            "studio",
            "--answers",
            r#"{"apps":["hermes"]}"#,
            "--apply",
        ],
        true,
    )?;
    for name in ["producer", "dashboard"] {
        call(
            &studio,
            &["adopt", &format!("../{name}"), "trial", "--apply"],
            true,
        )?;
    }
    let discovered: Value = serde_json::from_str(&call(&studio, &["contract", "discover"], true)?)?;
    ensure!(
        discovered[0]["consumer"] == "dashboard" && discovered[0]["provider"] == "producer",
        "missing trial dependency"
    );
    call(
        &studio,
        &["contract", "link", "producer", "dashboard", "--apply"],
        true,
    )?;
    let impact = call(&studio, &["impact", "producer"], true)?;
    ensure!(
        impact.contains("dashboard"),
        "dashboard missing from impact"
    );
    println!("1. The dashboard depends on the producer.");
    let bin = exe
        .to_str()
        .context("trial requires a UTF-8 program path")?;
    call(
        &studio,
        &[
            "verify",
            "producer",
            "--",
            bin,
            "trial",
            "produce",
            "changed.json",
        ],
        true,
    )?;
    println!("2. The producer passed its own check after a field rename.");
    for (file, expected) in [("changed.json", false), ("restored.json", true)] {
        let receipt = call(
            &studio,
            &[
                "contract",
                "check",
                "producer",
                "dashboard",
                file,
                "--",
                bin,
                "trial",
                "read",
            ],
            expected,
        )?;
        let value: Value = serde_json::from_str(&receipt)?;
        ensure!(
            value["passed"] == expected && value["exit"].is_number() && value["sha256"].is_string(),
            "expected a completed reader check"
        );
        fs::write(dir.join(format!("{file}.receipt.json")), receipt)?;
        println!(
            "{}",
            if expected {
                "4. Restoring pending passed the same dashboard check."
            } else {
                "3. The dashboard rejected queued. It still needs pending."
            }
        );
    }
    call(
        &studio,
        &[
            "verify",
            "dashboard",
            "--",
            bin,
            "trial",
            "read",
            "../producer/restored.json",
        ],
        true,
    )?;
    call(
        &studio,
        &[
            "verify",
            "producer",
            "--",
            bin,
            "trial",
            "produce",
            "restored.json",
        ],
        true,
    )?;
    fs::write(
        reader.join("results.md"),
        "# Compatibility trial\n\nThe producer's local check passed. The dashboard rejected changed.json because the pending field was missing. The same reader accepted restored.json. The two receipts at the trial root identify the tested bytes. These are synthetic projects.\n",
    )?;
    call(
        &studio,
        &["adopt", "../dashboard", "trial", "--apply"],
        true,
    )?;
    call(&studio, &["sync-harnesses", "--apply"], true)?;
    println!(
        "Inspect both JSON receipts in {}. Ask a new session what depends on producer and which field the dashboard needs.\nRead-only Hermes preview: okhema -C \"{}\" sync-harnesses",
        dir.display(),
        studio.display()
    );
    Ok(())
}
