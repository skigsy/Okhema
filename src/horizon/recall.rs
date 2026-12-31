// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Demonstrate the difference between remembering a count and checking each ID.
use super::*;
use serde_json::json;

const SCOPE: &str = "Projects/studio";
const PICKUP: &[&str] = &["recall", "pickup", SCOPE];
const LIMITS: &str = "Draft only. Wait for signed proof before printing.";
const PROOF: &str = "Eight badges confirmed, one waiting. The earlier count of seven was wrong.
Paper labels smeared. Wax pencil stayed legible after water exposure.

## Verification
Batch: studio
Expected IDs: 1 2 3 4 5 6 7 8
Observed IDs: 1 2 3 4 5 6 7 7
Result: draft

## Next
Hold printing until the proof is signed.\n";

pub(super) fn run(destination: &Path, apply: bool) -> Result<()> {
    let dir = std::path::absolute(destination)?;
    ensure!(
        !dir.is_symlink() && !dir.try_exists()?,
        "Choose a new folder. Existing files and folders are never reused."
    );
    local(dir.parent().context("choose an existing local parent")?)?;
    let exe = env::current_exe()?;
    let command = fsutil::shell_path(&exe).and_then(|path| {
        let prefix = if cfg!(windows) { "& " } else { "" };
        Ok((format!("{prefix}{path}"), fsutil::shell_path(&dir)?))
    });
    if !apply {
        println!(
            "Okhema Memory  ·  Preview\n\n\
             Try a fictional badge order offline. A new reader will check a draft\n\
             against three earlier orders and look for a missing badge.\n\n\
             New Solo workspace and Memory.html\n  {}\n\nPreview only. No files created.",
            dir.display()
        );
        if let Ok((tool, folder)) = command {
            println!("\nRun the trial\n  {tool} trial badges {folder} --apply");
        } else {
            println!("\nRepeat this command with --apply.");
        }
        return Ok(());
    }

    setup::install(&dir, setup::Plan::default(), true, setup::Preview::Quiet)?;
    let step = |args: &[&str]| -> Result<Vec<u8>> {
        let mut cmd = Command::new(&exe);
        crate::process::minimal_env(&mut cmd);
        let out = cmd.current_dir(&dir).args(args).output()?;
        ensure!(
            out.status.success(),
            "trial step {args:?} returned {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(out.stdout)
    };
    let checkpoint = |job: &str, body: &str| -> Result<()> {
        step(&[
            "work",
            "claim",
            job,
            "writer",
            SCOPE,
            "--brief",
            "Studio badge order",
        ])?;
        step(&["work", "check", job, "writer", SCOPE])?;
        fs::write(dir.join(crate::handoff::active(&dir, job)?), body)?;
        step(&[
            "work",
            "checkpoint",
            job,
            "writer",
            "Recorded the badge IDs",
        ])?;
        Ok(())
    };

    // Complete three orders through the native job lifecycle. Only these
    // explicitly selected archives contribute to the check.
    for (job, count, ids) in [
        ("dawn", 2, "1 2"),
        ("noon", 3, "1 2 3"),
        ("dusk", 4, "1 2 3 4"),
    ] {
        let record = format!(
            "Studio badge order · Checked {count} badges for {job}.\n\n\
             ## Verification\nBatch: {job}\nExpected IDs: {ids}\nObserved IDs: {ids}\nResult: verified\n"
        );
        checkpoint(job, &record)?;
        step(&["work", "done", job, "writer", "IDs checked"])?;
    }
    checkpoint("proof", PROOF)?;
    step(&["memory", "enable", "studio", "proof", "--limits", LIMITS])?;
    step(&[
        "work",
        "transfer",
        "proof",
        "writer",
        "reader",
        "Draft ready to check",
        "--writer-stopped",
    ])?;
    let pickup = || -> Result<Value> { Ok(serde_json::from_slice(&step(PICKUP)?)?) };
    let basic = pickup()?;
    ensure!(
        basic["source"] == "Handoffs/proof.md"
            && basic["handoff"] == PROOF
            && basic["limits"] == LIMITS
            && basic["action_authorized"] == false
            && basic.get("learning").is_none(),
        "could not verify the count, water test and printing hold"
    );
    println!("1. Handoffs/proof.md corrects seven to eight. Wax pencil survived the water test.");

    step(&["recall", "learning", "enable", SCOPE])?;
    let observe = |job: &str| step(&["recall", "learning", "observe", SCOPE, job]);
    observe("dawn")?;
    observe("noon")?;
    ensure!(
        pickup()? == basic,
        "two examples must leave pickup unchanged"
    );
    observe("dusk")?;
    let mut next = pickup()?;
    let check = next
        .as_object_mut()
        .and_then(|o| o.remove("learning"))
        .context("expected a check after the third verified example")?;
    ensure!(
        check["method"] == "exact_coverage"
            && check["outcome"] == "mismatch"
            && check["missing"] == json!(["8"])
            && check["duplicate"] == json!(["7"])
            && next == basic,
        "could not verify the duplicate badge and original restrictions"
    );
    println!(
        "2. Three verified orders support checking each ID. Eight badges, but two copies of 7 and no 8."
    );
    println!("3. The draft needs a correction and a signature. Printing stays on hold.");

    let story = dir.join("Memory.html");
    fs::write(&story, include_str!("../../examples/recall.html"))?;
    println!("\nOpen the Memory graph\n  {}", story.display());
    if let Ok((tool, folder)) = command {
        println!(
            "\nCheck the draft again\n  {tool} -C {folder} {}",
            PICKUP.join(" ")
        );
    } else {
        println!(
            "\nIn the new workspace, use this executable with the arguments\n  {}",
            PICKUP.join(" ")
        );
    }
    Ok(())
}
