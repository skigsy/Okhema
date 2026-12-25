// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: AGPL-3.0-only

//! A suite is inert project data until the operator approves one specific plan.
//! Only listed inputs are pinned. Readers run as the caller, not in a sandbox.
use super::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, io::Write};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    version: u32,
    checks: Vec<Check>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    id: String,
    provider: String,
    consumer: String,
    candidate: PathBuf,
    reader: PathBuf,
    interpreter: Option<PathBuf>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    inputs: Vec<PathBuf>,
    #[serde(default)]
    provider_inputs: Vec<PathBuf>,
}

#[derive(Serialize, PartialEq)]
pub(super) struct Pins {
    id: String,
    provider: String,
    consumer: String,
    provider_dir: PathBuf,
    consumer_dir: PathBuf,
    // Identified edges in imported registries may coexist for the same pair.
    edges: Vec<(String, String, String)>,
    artifact: PathBuf,
    pub(super) artifact_sha256: String,
    argv: Vec<String>,
    pub(super) executable: PathBuf,
    pub(super) reader: PathBuf,
    pub(super) executable_sha256: String,
    pub(super) reader_sha256: String,
    inputs: BTreeMap<PathBuf, String>,
}

fn pin(db: &Connection, dirs: &Projects, check: Check) -> Result<Pins> {
    let (src, dst) = endpoints(dirs, &check.provider, &check.consumer)?;
    let edges=db.prepare(
       "SELECT id,relationship,metadata FROM edges\n WHERE provider=? AND consumer=? ORDER BY id"
     )?
        .query_map([&check.provider,&check.consumer],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ensure!(!edges.is_empty(), "link the provider and consumer first");
    let artifact = project_file(src, &check.candidate)?;
    ensure!(
        artifact.metadata()?.len() <= LIMIT,
        "candidate exceeds 64 MiB"
    );
    let reader = project_file(dst, &check.reader)?;
    let mut argv = Vec::new();
    if let Some(exe) = check.interpreter {
        ensure!(exe.is_absolute(), "use an absolute interpreter");
        argv.push(exe.to_str().context("expected UTF-8 path")?.to_owned());
    }
    argv.push(reader.to_str().context("expected UTF-8 path")?.to_owned());
    argv.extend(check.args);
    let (executable, _) = reader_paths(dst, &argv)?;
    ensure!(
        check.inputs.len() + check.provider_inputs.len() <= 64,
        "too many inputs"
    );
    let mut inputs = BTreeMap::new();
    for (dir, files) in [(src, check.provider_inputs), (dst, check.inputs)] {
        for rel in files {
            let path = project_file(dir, &rel)?;
            let digest = hash(&path)?;
            ensure!(inputs.insert(path, digest).is_none(), "duplicate input");
        }
    }
    Ok(Pins {
        id: check.id,
        provider: check.provider,
        consumer: check.consumer,
        provider_dir: src.to_owned(),
        consumer_dir: dst.to_owned(),
        edges,
        artifact_sha256: hash(&artifact)?,
        artifact,
        argv,
        executable_sha256: hash(&executable)?,
        reader_sha256: hash(&reader)?,
        executable,
        reader,
        inputs,
    })
}

#[derive(Serialize, PartialEq)]
struct Plan {
    version: u32,
    workspace_id: String,
    manifest_sha256: String,
    checks: Vec<Pins>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn review(root: &Path, db: &Connection, file: &Path) -> Result<Plan> {
    let manifest = read_regular(file, 1024 * 1024)?;
    let spec: Suite = serde_json::from_slice(&manifest)?;
    ensure!(
        spec.version == 1 && (1..=16).contains(&spec.checks.len()),
        "expected version 1 and 1 to 16 checks"
    );
    let dirs = projects(root, db)?;
    let mut ids = BTreeSet::new();
    let mut checks = vec![];
    for check in spec.checks {
        let id = check.id.clone();
        ensure!(
            fsutil::safe_filename_part(&id) && ids.insert(id.clone()),
            "invalid or duplicate check id: {id}"
        );
        checks.push(pin(db, &dirs, check).with_context(|| format!("review {id}"))?);
    }
    let workspace_id = db.query_row("SELECT id FROM workspace WHERE singleton=1", [], |r| {
        r.get(0)
    })?;
    Ok(Plan {
        version: 1,
        workspace_id,
        manifest_sha256: digest(&manifest),
        checks,
    })
}

const RECEIPT_LIMIT: u64 = 16 * 1024 * 1024;
const MAX_ERROR: usize = 1024;

fn plan_id(plan: &Plan) -> Result<String> {
    let plan_value = serde_json::to_value(plan)?;
    let id = digest(&serde_json::to_vec(&plan_value)?);
    // Edges and paths come from the workspace and may dwarf the manifest.
    // Bound every result before launching the first reader. One error at most
    // is recorded, with six bytes per escaped control character in JSON.
    let results: Vec<_> = plan
        .checks
        .iter()
        .map(|c| json!({"id":c.id,"passed":false,"exit":i32::MIN}))
        .collect();
    let budget = serde_json::to_vec_pretty(
        &json!({"plan_sha256":id,"plan":plan_value,"at":i64::MIN,"passed":false,"results":results}),
    )?
    .len();
    ensure!(
        budget + 6 * MAX_ERROR <= RECEIPT_LIMIT as usize,
        "suite receipt exceeds 16 MiB budget. Split the suite or reduce edge metadata."
    );
    Ok(id)
}

pub(super) fn run(
    root: &Path,
    db: &Connection,
    file: &Path,
    apply: Option<&str>,
    receipt: Option<&Path>,
) -> Result<()> {
    let plan = review(root, db, file)?;
    let id = plan_id(&plan)?;
    let Some(approved) = apply else {
        println!("{}", json!({"plan_sha256":id,"plan":plan}));
        return Ok(());
    };
    ensure!(approved == id, "plan changed; review again");
    let dest = receipt.context("choose a new receipt file")?;
    ensure!(
        dest.extension().is_some_and(|x| x == "json"),
        "choose a new .json file"
    );
    // Reserve the path before launching anything. An interrupted file is never valid.
    let mut out = fs::File::create_new(dest).context("choose a new receipt file")?;
    let mut results = vec![];
    let mut passed = true;
    for check in &plan.checks {
        let result = (|| -> Result<Receipt> {
            ensure!(
                review(root, db, file)? == plan,
                "plan changed before replay"
            );
            let result = replay(
                db,
                &check.artifact,
                &check.consumer_dir,
                &check.argv,
                Some(check),
            )?;
            ensure!(
                review(root, db, file)? == plan,
                "plan changed during replay"
            );
            Ok(result)
        })();
        match result {
            Ok(r) => {
                results.push(json!({"id":check.id,"exit":r.exit,"passed":r.passed}));
                passed = r.passed;
            }
            Err(err) => {
                results.push(json!({"id":check.id,"passed":false,"error":err.to_string().chars().take(MAX_ERROR).collect::<String>()}));
                passed = false;
            }
        }
        if !passed {
            break;
        }
    }
    let at: i64 = db.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
    let bytes = serde_json::to_vec_pretty(&json!({
        "plan_sha256":id,"plan":plan,"at":at,"passed":passed,"results":results
    }))?;
    out.write_all(&bytes)?;
    out.sync_all()?;
    drop(out);
    ensure!(
        read_regular(dest, RECEIPT_LIMIT)? == bytes,
        "receipt readback failed"
    );
    println!(
        "{}",
        json!({"passed":passed,"receipt_sha256":digest(&bytes),"receipt":dest,"plan_sha256":id})
    );
    ensure!(passed, "suite failed; inspect the receipt");
    Ok(())
}

// The caller must hold the digest independently. This compares evidence;
// it cannot authenticate a digest supplied by an untrusted reader.
pub(super) fn attest(
    root: &Path,
    db: &Connection,
    file: &Path,
    receipt: &Path,
    expected: &str,
) -> Result<()> {
    let bytes = read_regular(receipt, RECEIPT_LIMIT)?;
    ensure!(digest(&bytes) == expected, "receipt digest mismatch");
    let saved: Value = serde_json::from_slice(&bytes)?;
    let current = review(root, db, file)?;
    let id = plan_id(&current)?;
    ensure!(
        saved["plan_sha256"] == id && saved["plan"] == serde_json::to_value(&current)?,
        "inputs changed; review and run again"
    );
    let success: Vec<_> = current
        .checks
        .iter()
        .map(|c| json!({"id":c.id,"exit":0,"passed":true}))
        .collect();
    ensure!(
        saved["passed"] == true && saved["results"] == json!(success),
        "receipt does not show every check passing"
    );
    println!(
        "{}",
        json!({"passed":true,"plan_sha256":id,"receipt_sha256":expected})
    );
    Ok(())
}
