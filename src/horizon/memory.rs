// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A fictional handoff using the same executable in separate local processes.
use super::*;
use sha2::{Digest, Sha256};

const STUDIO: &str = "Projects/studio";
const MATERIALS: &str = "Projects/materials";
const SHEET: &str = "Projects/studio/count.md";
const PICKUP: &[&str] = &["memory", "pickup", STUDIO, "--with", MATERIALS];
const TOPIC: &str = "waterproof labels";
const ALTERNATE: &str = "paper labels";
const DRAFT: &str = "Draft only. Wait for signed proof before printing.";
const TEST: &str = "Water test only. No printing.";

const PROOF: &str = "Studio badge order · 8 May · See [the count sheet](../Projects/studio/count.md). \
    Eight badges confirmed, one waiting. The earlier count of seven was wrong.\n\n\
    ## Verification\nThe paper labels smeared. Wax pencil stayed legible after the [water test](label.md).\n\n\
    ## Next\nPrepare the eighth badge. Hold printing until the proof is signed.\n";
const COUNT: &str = "8 May · Eight confirmed, one waiting. Count approved. Print proof unsigned.\n";
const LABEL: &str = "Water test · 8 May\n\n\
    Paper labels smeared. Wax pencil stayed legible after water exposure.\n\n\
    ## Next\nUse wax pencil for the local proof only.\n";
const INITIAL: &str = "Studio badge order · 8 May · Seven badges confirmed.\n\n\
    ## Next\nCheck the count. Hold printing until the proof is signed.\n";
const NOTE: &str = "Recount before printing.";

fn verify(bundle: &Value, proof: &str) -> Result<()> {
    ensure!(
        bundle["related"].as_array().is_some_and(|a| a.len() == 1),
        "expected one related handoff"
    );
    for (item, name, job, limits, body) in [
        (bundle, "studio", "proof", DRAFT, proof),
        (&bundle["related"][0], "materials", "label", TEST, LABEL),
    ] {
        ensure!(
            item["name"] == name
                && item["job"] == job
                && item["source"] == format!("Handoffs/{job}.md")
                && item["handoff"] == body
                && item["sha256"] == format!("{:x}", Sha256::digest(body))
                && item["receipt"].as_str().is_some_and(|r| r.len() == 64)
                && item["enabled"] == true
                && item["limits"] == limits
                && item["action_authorized"] == false,
            "could not verify the {name} handoff and restrictions"
        );
    }
    Ok(())
}

fn verify_labels(bundle: &Value, hold: &Value) -> Result<()> {
    verify(bundle, PROOF)?;
    let search = &bundle["search"];
    let leads = search["leads"].as_array().context("missing label leads")?;
    ensure!(
        search["state"] == "review" && leads.len() == 2,
        "expected both label references for review"
    );
    for (item, line) in [(bundle, 4), (&bundle["related"][0], 3)] {
        let lead = leads
            .iter()
            .find(|l| l["source"] == item["source"])
            .context("missing water test reference")?;
        ensure!(
            lead["sha256"] == item["sha256"]
                && lead["line"] == line
                && lead["assisted"] == true
                && lead["review_required"] == true,
            "could not verify the water test reference"
        );
        if item["job"] == "proof" {
            ensure!(
                ["source", "sha256", "line"]
                    .iter()
                    .all(|&k| lead["restriction"][k] == hold[k]),
                "the label search lost the printing hold"
            );
        }
    }
    Ok(())
}

pub(super) fn run(destination: &Path, apply: bool) -> Result<()> {
    let dir = std::path::absolute(destination)?;
    ensure!(
        !dir.is_symlink() && !dir.try_exists()?,
        "Choose a new folder. Existing files and folders are never reused."
    );
    local(dir.parent().context("choose an existing local parent")?)?;
    let exe = env::current_exe()?;
    let tool = fsutil::shell_path(&exe).map(|path| {
        if cfg!(windows) {
            format!("& {path}")
        } else {
            path
        }
    });
    let folder = fsutil::shell_path(&dir);
    if !apply {
        println!(
            "Okhema Memory  ·  Preview\n\n\
             Try a fictional badge order offline. A reviewer will request a recount.\n\
             A new reader will check the correction, water test and printing hold.\n\n\
             New workspace and Memory.html\n  {}\n\nPreview only. No files created.",
            dir.display()
        );
        if let (Ok(tool), Ok(folder)) = (&tool, &folder) {
            println!("\nRun the trial\n  {tool} trial memory {folder} --apply");
        } else {
            println!("\nRepeat the same command with --apply.");
        }
        return Ok(());
    }

    let call = |args: &[&str], refusal: Option<&str>| -> Result<Vec<u8>> {
        let mut cmd = Command::new(&exe);
        crate::process::minimal_env(&mut cmd);
        let out = cmd.current_dir(&dir).args(args).output()?;
        let err = String::from_utf8_lossy(&out.stderr);
        let expected = match refusal {
            Some(reason) => !out.status.success() && out.stdout.is_empty() && err.contains(reason),
            None => out.status.success(),
        };
        ensure!(
            expected,
            "trial step {args:?} returned {}: {err}",
            out.status
        );
        Ok(out.stdout)
    };
    let step = |args: &[&str]| call(args, None);
    let printing = [PICKUP, &["--topic", "badge-printing"]].concat();
    let pickup = |proof: &str| -> Result<Value> {
        let bundle = serde_json::from_slice(&step(&printing)?)?;
        verify(&bundle, proof)?;
        Ok(bundle)
    };

    // Use the normal new-workspace guides so a fresh reader can discover pickup.
    setup::install(&dir, setup::Plan::default(), true, setup::Preview::Quiet)?;
    for (job, owner, scope, name, limits, brief, body, note) in [
        (
            "proof",
            "writer",
            STUDIO,
            "studio",
            DRAFT,
            "Check the badge proof",
            INITIAL,
            "Recorded seven confirmed badges",
        ),
        (
            "label",
            "tester",
            MATERIALS,
            "materials",
            TEST,
            "Test the label in water",
            LABEL,
            "Checked paper labels and wax pencil",
        ),
    ] {
        step(&["work", "claim", job, owner, scope, "--brief", brief])?;
        step(&["memory", "enable", name, job, "--limits", limits])?;
        step(&["work", "check", job, owner, scope])?;
        fs::create_dir(dir.join(scope))?;
        fs::write(dir.join(crate::handoff::active(&dir, job)?), body)?;
        step(&["work", "checkpoint", job, owner, note])?;
    }

    let first = pickup(INITIAL)?;
    step(&["work", "note", "proof", "reviewer", NOTE])?;
    call(&printing, Some("a newer note needs review"))?;
    println!("1. A reviewer requested a recount. Pickup withheld the old count of seven.");

    step(&["work", "check", "proof", "writer", SHEET])?;
    fs::write(dir.join(SHEET), COUNT)?;
    fs::write(dir.join("Handoffs/proof.md"), PROOF)?;
    step(&[
        "work",
        "checkpoint",
        "proof",
        "writer",
        "Corrected the count and checked the label",
    ])?;
    let corrected = pickup(PROOF)?;
    ensure!(
        first["receipt"] != corrected["receipt"],
        "the correction did not update the receipt"
    );
    println!("2. Eight confirmed, one waiting. Wax pencil survived the water test.");

    step(&[
        "work",
        "transfer",
        "proof",
        "writer",
        "reader",
        "The writer stopped after the recount.",
        "--writer-stopped",
    ])?;
    call(
        &["work", "check", "proof", "writer", SHEET],
        Some("wrong owner"),
    )?;
    step(&["work", "check", "proof", "reader", SHEET])?;
    let resumed = pickup(PROOF)?;
    ensure!(
        corrected["receipt"] != resumed["receipt"]
            && corrected["related"] == resumed["related"]
            && fs::read_to_string(dir.join(SHEET))? == COUNT,
        "could not verify the transfer and count sheet"
    );
    println!("3. The reader took over. The former writer failed the ownership check.");
    let check = &resumed["check"];
    ensure!(
        check["source"] == resumed["source"]
            && check["sha256"] == resumed["sha256"]
            && check["line"] == 7
            && check["reason"] == "restriction"
            && PROOF
                .lines()
                .nth(6)
                .is_some_and(|line| line.contains("Hold printing")),
        "could not locate the printing restriction"
    );
    println!("4. Check Handoffs/proof.md:7. The proof is unsigned. Printing stays on hold.");

    let labels = [PICKUP, &["--topic", TOPIC, "--alternate", ALTERNATE]].concat();
    verify_labels(&serde_json::from_slice(&step(&labels)?)?, check)?;
    println!(
        "5. Review “{ALTERNATE}” for “{TOPIC}” at Handoffs/proof.md:4 and Handoffs/label.md:3. Keep the hold at Handoffs/proof.md:7."
    );

    let graph = dir.join("Memory.html");
    fs::write(&graph, include_str!("../../examples/orbit.html"))?;
    println!("\nOpen the Memory graph\n  {}", graph.display());
    let command = if let (Ok(tool), Ok(folder)) = (tool, folder) {
        println!("\nVerify both handoffs again");
        format!("{tool} -C {folder} {}", PICKUP.join(" "))
    } else {
        println!("\nIn the new workspace, use this executable with the arguments");
        PICKUP.join(" ")
    };
    println!("  {command} --topic badge-printing");
    println!("  {command} --topic \"{TOPIC}\" --alternate \"{ALTERNATE}\"");
    Ok(())
}
