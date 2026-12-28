// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! A suite is inert project data until the operator approves one specific plan.
//! Only listed inputs are pinned. Readers run as the caller, not in a sandbox.
use super::*;
use crate::{automation, work};
use rusqlite::OptionalExtension;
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
    let (receipt_sha256, passed) = execute(root, db, file, dest, plan, &id, None)?;
    println!(
        "{}",
        json!({"passed":passed,"receipt_sha256":receipt_sha256,"receipt":dest,"plan_sha256":id})
    );
    ensure!(passed, "suite failed; inspect the receipt");
    Ok(())
}

fn execute(
    root: &Path,
    db: &Connection,
    file: &Path,
    dest: &Path,
    plan: Plan,
    id: &str,
    owner: Option<(&str, &str)>,
) -> Result<(String, bool)> {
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
            // A multi-reader run can outlast the original claim. Before
            // each launch recheck that this worker may continue.
            if let Some((job, writer)) = owner {
                validate_owner(root, db, job, writer)?;
            }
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
    Ok((digest(&bytes), passed))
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
    let id = verify(root, db, file, receipt, expected)?;
    println!(
        "{}",
        json!({"passed":true,"plan_sha256":id,"receipt_sha256":expected})
    );
    Ok(())
}

fn verify(
    root: &Path,
    db: &Connection,
    file: &Path,
    receipt: &Path,
    expected: &str,
) -> Result<String> {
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
    Ok(id)
}

// Keep obligations on the existing append-only job history. No remote
// instruction or user-supplied receipt can synthesize a passing event.
#[derive(Serialize, Deserialize)]
struct Gate {
    file: String,
    manifest_sha256: String,
    paths: BTreeSet<String>,
    proof: Option<Proof>,
}

#[derive(Serialize, Deserialize)]
struct Proof {
    receipt: String,
    receipt_sha256: String,
}

fn current_gate(db: &Connection, job: &str) -> Result<Option<Gate>> {
    let note: Option<String> = db.query_row(
        "SELECT note FROM events WHERE job=? AND action IN ('contract-required','contract-passed')
         ORDER BY rowid DESC LIMIT 1", [job], |r| r.get(0),
    ).optional()?;
    Ok(note.map(|n| serde_json::from_str(&n)).transpose()?)
}

fn covered(paths: &BTreeSet<String>, held: &[String]) -> Result<()> {
    for path in paths {
        ensure!(
            held.iter().any(|scope| path == scope
                || path
                    .strip_prefix(scope)
                    .is_some_and(|suffix| suffix.starts_with('/'))),
            "a contract requires the job to own {path} through completion"
        );
    }
    Ok(())
}

pub(crate) fn retain_required(db: &Connection, job: &str, held: &[String]) -> Result<()> {
    if let Some(gate) = current_gate(db, job)? {
        covered(&gate.paths, held)?;
    }
    Ok(())
}

fn gate_path(root: &Path, name: &str, new: bool) -> Result<PathBuf> {
    ensure!(
        name.split('/').all(fsutil::safe_filename_part),
        "use a non-hidden workspace-relative path with / separators"
    );
    let path = automation::checked_path(root, name)?;
    if new {
        ensure!(
            path.is_none() && name.ends_with(".json"),
            "choose a new JSON receipt"
        );
        let file = root.join(name);
        ensure!(
            file.parent().is_some_and(Path::is_dir),
            "receipt folder must exist"
        );
        Ok(file)
    } else {
        path.context("contract file missing")
    }
}

fn validate_owner(root: &Path, db: &Connection, job: &str, owner: &str) -> Result<()> {
    ensure!(
        matches!(setup::load(root)?.work, work::Backend::Local { .. }),
        "requires local work"
    );
    work::checked_aliases(db, root)?;
    work::check_active_job(
        db,
        job,
        owner,
        &work::Work::Check {
            id: job.to_owned(),
            owner: owner.to_owned(),
            path: String::new(),
        },
    )?;
    ensure!(
        !crate::effect::unconfirmed_run(db, job)?,
        "reconcile pending work"
    );
    Ok(())
}

pub(super) fn gate(
    root: &Path,
    db: &mut Connection,
    job: &str,
    owner: &str,
    file: &str,
    approval: Option<&str>,
    receipt: Option<&str>,
) -> Result<()> {
    ensure!(work::valid(job) && work::file_safe(job), "invalid work id");
    validate_owner(root, db, job, owner)?;
    // Share the lock used by release, transfer, command execution and closure.
    let lock = if approval.is_some() {
        let f = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(root.join(format!(".okhema/run-{job}.lock")))?;
        f.try_lock().context("foreground job still running")?;
        Some(f)
    } else {
        None
    };
    let manifest = gate_path(root, file, false)?;
    let plan = review(root, db, &manifest)?;
    let id = plan_id(&plan)?;
    let mut paths = BTreeSet::new();
    for check in &plan.checks {
        let relative = check
            .artifact
            .strip_prefix(&check.provider_dir)?
            .to_str()
            .context("expected a UTF-8 path")?;
        let provider = work::scope(&check.provider)?;
        ensure!(
            !provider.contains('/') && !root.join(&provider).try_exists()?,
            "use an unambiguous adopted provider ID"
        );
        paths.insert(work::scope(&format!("{provider}/{relative}"))?);
    }
    let mut binding = Gate {
        file: file.to_owned(),
        manifest_sha256: plan.manifest_sha256.clone(),
        paths,
        proof: None,
    };
    let tx = db.transaction_with_behavior(if approval.is_some() {
        TransactionBehavior::Immediate
    } else {
        TransactionBehavior::Deferred
    })?;
    validate_owner(root, &tx, job, owner)?;
    if let Some(bound) = current_gate(&tx, job)? {
        ensure!(
            bound.file == file
                && bound.manifest_sha256 == binding.manifest_sha256
                && bound.paths == binding.paths,
            "another contract is already required. Restore its reviewed manifest."
        );
    }
    let held = work::paths(&tx, job)?;
    covered(&binding.paths, &held)?;
    let epoch: i64 = tx.query_row(
        "SELECT max(rowid) FROM events WHERE job=? AND action IN ('claimed','start','transfer')",
        [job],
        |r| r.get(0),
    )?;
    let key = digest(&serde_json::to_vec(&(job, owner, epoch, file, &id, &held))?);
    let Some(approved) = approval else {
        println!(
            "{}",
            json!({"job":job,"owner":owner,"gate_sha256":key,"plan":plan,
            "required_scopes":binding.paths})
        );
        return Ok(());
    };
    ensure!(
        approved == key,
        "contract or ownership changed. Review again."
    );
    let destination = receipt
        .map(|name| gate_path(root, name, true))
        .transpose()?;
    work::event(
        &tx,
        job,
        owner,
        "contract-required",
        &serde_json::to_string(&binding)?,
        None,
    )?;
    tx.commit()?;
    let (Some(name), Some(destination)) = (receipt, destination) else {
        println!("{}", json!({"job":job,"required":true,"passed":false}));
        return Ok(());
    };
    let (pin, passed) = execute(
        root,
        db,
        &manifest,
        &destination,
        plan,
        &id,
        Some((job, owner)),
    )?;
    ensure!(
        passed,
        "contract failed. Review the receipt and rerun before closing."
    );
    ensure!(
        verify(root, db, &manifest, &destination, &pin)? == id,
        "contract inputs changed"
    );
    binding.proof = Some(Proof {
        receipt: name.to_owned(),
        receipt_sha256: pin.clone(),
    });
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate_owner(root, &tx, job, owner)?;
    work::event(
        &tx,
        job,
        owner,
        "contract-passed",
        &serde_json::to_string(&binding)?,
        None,
    )?;
    tx.commit()?;
    drop(lock);
    println!(
        "{}",
        json!({"job":job,"required":true,"passed":true,
        "receipt":name,"receipt_sha256":pin,"plan_sha256":id})
    );
    Ok(())
}

// Hash potentially large inputs outside the write transaction. The caller
// holds the job lock. Refuse a concurrent ledger change during this read.
pub(crate) fn before_close(root: &Path, db: &Connection, job: &str) -> Result<Option<i64>> {
    let Some(gate) = current_gate(db, job)? else {
        return Ok(None);
    };
    let version: i64 = db.query_row("PRAGMA data_version", [], |r| r.get(0))?;
    let proof = gate
        .proof
        .context("downstream contract required. Run contract gate before closing.")?;
    covered(&gate.paths, &work::paths(db, job)?)?;
    let manifest = gate_path(root, &gate.file, false)?;
    let receipt = gate_path(root, &proof.receipt, false)?;
    verify(root, db, &manifest, &receipt, &proof.receipt_sha256)
        .context("downstream contract changed. Review and rerun contract gate.")?;
    Ok(Some(version))
}

pub(crate) fn check_closure(
    db: &Connection,
    job: &str,
    owner: &str,
    version: Option<i64>,
) -> Result<()> {
    let Some(expected) = version else {
        ensure!(
            current_gate(db, job)?.is_none(),
            "contract added during closure. Retry."
        );
        return Ok(());
    };
    let actual: i64 = db.query_row("PRAGMA data_version", [], |r| r.get(0))?;
    ensure!(
        actual == expected,
        "workspace changed during contract verification. Retry."
    );
    ensure!(
        db.prepare(
            "SELECT 1 FROM events e WHERE job=?1 AND owner=?2
        AND action='contract-passed' AND unixepoch()-at BETWEEN 0 AND 1799
        AND rowid=(SELECT max(rowid) FROM events WHERE job=?1
             AND action IN ('transfer','contract-required','contract-passed'))"
        )?
        .exists([job, owner])?,
        "downstream contract is stale or ownership changed. Review and rerun contract gate."
    );
    Ok(())
}
