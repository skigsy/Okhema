// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Exercise the real local coordinator without granting access to a model or a profile.
use super::*;

fn layer(orbit: bool) -> String {
    use std::fmt::Write;
    let mut svg = String::from("<g transform=\"translate(640 400)\">");
    if orbit {
        for a in [-52, 0, 52] {
            write!(svg,r##"<g transform="rotate({a})" stroke="#dbb778" fill="none"><ellipse rx="366" ry="135" stroke-width="3"/><ellipse rx="356" ry="125"/>"##).unwrap();
            for i in 0..14 {
                let t = i as f64 * std::f64::consts::TAU / 14.;
                write!(svg,r##"<g transform="translate({:.2} {:.2})"><circle r="12" fill="#102120"/><circle r="6" fill="#84dfc6"/><circle r="3" fill="#090b10" stroke="none"/></g>"##,361.*t.cos(),130.*t.sin()).unwrap();
            }
            svg.push_str("</g>");
        }
    } else {
        svg.push_str(r##"<circle r="105" fill="#0a2424" stroke="#e2b976" stroke-width="5"/>"##);
        for i in 0..180 {
            write!(svg,r##"<path transform="rotate({})" stroke="#7bd5bd" stroke-width="1.6" d="M0 -{}V-{}"/>"##,2*i,40+i%9,100-i*17%23).unwrap();
        }
        svg.push_str(
            r##"<circle r="39" fill="#06090e"/><circle cx="-28" cy="-26" r="9" fill="#fff5de"/>"##,
        );
    }
    svg.push_str("</g>");
    svg
}

pub(super) fn run(destination: &Path, apply: bool) -> Result<()> {
    let dir = std::path::absolute(destination)?;
    ensure!(
        !dir.is_symlink() && !dir.try_exists()?,
        "That name is already taken. Choose a new folder name to keep the previous files intact."
    );
    local(dir.parent().context("choose a local parent")?)?;
    if !apply {
        println!(
            "Okhema  ·  Preview

Two workers will draw the rings and iris in parallel.
When one stops, another will verify the saved layer and take over.
This demo runs offline without an AI account.

New folder for the image and handoff
  {}

Preview only. No files created.",
            dir.display()
        );
        if let Ok(folder) = fsutil::shell_path(destination) {
            println!("\nRun the demo\n  okhema trial swarm {folder} --apply");
        } else {
            println!("\nRun the same command again with --apply.");
        }
        return Ok(());
    }
    println!("Okhema  ·  Offline handoff\n");
    let exe = env::current_exe()?;
    let call = |cwd: &Path, args: &[&str], pass: bool| -> Result<String> {
        let mut cmd = Command::new(&exe);
        crate::process::minimal_env(&mut cmd);
        let out = cmd.current_dir(cwd).args(args).output()?;
        ensure!(
            out.status.success() == pass,
            "trial step {args:?}: {} {} {}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(String::from_utf8(if pass {
            out.stdout
        } else {
            out.stderr
        })?)
    };
    fs::create_dir(&dir)?;
    call(
        &dir,
        &[
            "setup",
            "studio",
            "--answers",
            r#"{"apps":["hermes","codex","claude","gemini"]}"#,
            "--apply",
        ],
        true,
    )?;
    let w = dir.join("studio");
    let do_it = |args: &[&str]| call(&w, args, true);
    do_it(&["sync-harnesses", "--apply"])?;
    let ring = "Projects/orbit/rings.svgpart";
    let iris = "Projects/lens/iris.svgpart";
    let build = |job: &str, owner: &str, file: &str| -> Result<()> {
        do_it(&[
            "work",
            "claim",
            job,
            owner,
            &format!("Projects/{job}"),
            "--brief",
            &format!("Draw {job}"),
        ])?;
        do_it(&["work", "check", job, owner, file])?;
        fs::create_dir(w.join("Projects").join(job))?;
        fs::write(w.join(file), layer(job == "orbit"))?;
        Ok(())
    };
    std::thread::scope(|s| -> Result<()> {
        let a = s.spawn(|| build("orbit", "one", ring));
        let b = build("lens", "two", iris);
        a.join()
            .map_err(|_| anyhow::anyhow!("orbit worker stopped"))??;
        b
    })?;
    println!("1. Two workers drew the rings and iris in parallel.");
    let art = "Projects/orbit/relic.svg";
    let blocked = do_it(&[
        "work",
        "claim",
        "finish",
        "three",
        "Projects/orbit",
        "--brief",
        "Combine the layers",
    ])?;
    ensure!(
        blocked.contains("waiting") && blocked.contains("one"),
        "expected an overlapping claim"
    );
    ensure!(
        call(&w, &["work", "check", "finish", "three", art], false)?
            .contains("waiting for ownership"),
        "unexpected waiting check result"
    );
    println!("2. While the final image waited for the rings, a new worker took over the iris.");
    let note = |job: &str, line: &str| -> Result<()> {
        fs::write(
            w.join(format!("Handoffs/{job}.md")),
            format!("# {job}\n\n{line}\n"),
        )?;
        Ok(())
    };
    note(
        "lens",
        "The iris is in Projects/lens/iris.svgpart.\n\n## Next\nCheck the saved layer against the design.",
    )?;
    do_it(&["work", "checkpoint", "lens", "two", "Iris saved"])?;
    do_it(&[
        "work",
        "transfer",
        "lens",
        "two",
        "four",
        "The iris worker exited after saving.",
        "--writer-stopped",
    ])?;
    ensure!(
        call(&w, &["work", "check", "lens", "two", iris], false)?.contains("wrong owner"),
        "unexpected previous owner check result"
    );
    do_it(&["work", "check", "lens", "four", iris])?;
    ensure!(
        do_it(&["work", "show", "lens"])?.contains("Iris saved"),
        "lost checkpoint"
    );
    let lens = fs::read_to_string(w.join(iris))?;
    ensure!(lens == layer(false), "iris changed");
    do_it(&[
        "work",
        "done",
        "lens",
        "four",
        "Verified the saved iris against the design",
    ])?;
    println!("3. The next worker verified the original file against the design.");
    do_it(&["work", "check", "orbit", "one", ring])?;
    let rings = fs::read_to_string(w.join(ring))?;
    ensure!(rings == layer(true), "rings changed");
    note("orbit", "All three rings match the design.")?;
    do_it(&["work", "done", "orbit", "one", "Verified 42 eyes"])?;
    do_it(&["work", "start", "finish", "three"])?;
    do_it(&["work", "check", "finish", "three", art])?;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 800"><title>Okhema • Relic</title><rect width="1280" height="800" fill="#080d12"/>{rings}{lens}</svg>"##
    );
    fs::write(w.join(art), &svg)?;
    ensure!(
        fs::read_to_string(w.join(art))? == svg,
        "composition changed"
    );
    note(
        "finish",
        "Two workers drew the rings and iris in parallel. The compositor waited for orbit. After two stopped, four took over lens and verified the iris. All 42 eyes are in Projects/orbit/relic.svg.",
    )?;
    do_it(&[
        "work",
        "done",
        "finish",
        "three",
        "Verified both layers in relic.svg",
    ])?;
    do_it(&["index", "Handoffs/done/finish.md"])?;
    println!("\nOpen the illustration\n  {}", w.join(art).display());
    if let Ok(studio) = fsutil::shell_path(&destination.join("studio")) {
        println!("\nRead the handoff\n  okhema -C {studio} work show lens");
    } else {
        println!("\nFrom the demo's studio folder, run okhema work show lens.");
    }
    Ok(())
}
