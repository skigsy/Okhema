// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

//! Per-workspace approvals. A project, a skill or a model response cannot register executable code.
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Read};

#[derive(Subcommand)]
pub enum Command {
    /// Review commands, grants and executable identities
    Plan,
    /// Enroll exactly the reviewed configuration
    Approve { digest: String },
    /// Stop new adapter calls without deleting history
    Disable,
    /// Inspect registered read-only system sources and drift
    Sources,
    /// Read one explicitly enrolled reference with provenance
    Read { plugin: String, reference: String },
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Model,
    App,
    Source,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plugin {
    pub id: String,
    pub kind: Kind,
    pub version: u32,
    pub command: Vec<String>,
    #[serde(default)]
    pub share_soul: bool,
    #[serde(default)]
    pub references: Vec<String>,
}

fn hash_file(path: &Path) -> Result<String> {
    ensure!(
        path.is_file() && !fsutil::is_link(path)?,
        "expected a regular file"
    );
    for parent in path.ancestors() {
        ensure!(!fsutil::is_link(parent)?, "linked path in registration");
    }
    let mut digest = Sha256::new();
    let n = std::io::copy(
        &mut fs::File::open(path)?.take(512 * 1024 * 1024 + 1),
        &mut digest,
    )?;
    ensure!(n <= 512 * 1024 * 1024, "executable exceeds approval limit");
    Ok(format!("{:x}", digest.finalize()))
}

pub fn identity(args: &[String]) -> Result<Value> {
    let executable = process::executable(args)?;
    let mut files = vec![(executable, hash_file(executable)?)];
    let program = executable
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut script = program.starts_with("python")
        || matches!(
            program.as_str(),
            "node" | "ruby" | "perl" | "deno" | "bun" | "pwsh" | "powershell" | "sh" | "bash"
        );
    for arg in &args[1..] {
        let value = arg
            .split_once('=')
            .filter(|_| arg.starts_with('-'))
            .map_or(arg.as_str(), |(_, s)| s);
        let path = Path::new(value);
        let lower = arg.to_ascii_lowercase();
        let inline_flag = lower.starts_with("-c")
            || lower.starts_with("-e")
            || lower.starts_with("-m")
            || lower.starts_with("-p")
            || lower == "--eval"
            || lower.starts_with("--eval=")
            || lower == "--print"
            || lower.starts_with("--print=")
            || lower == "--command"
            || lower.starts_with("--command=")
            || lower == "--encodedcommand"
            || lower.starts_with("--encodedcommand=")
            || (!matches!(program.as_str(), "pwsh" | "powershell")
                && arg.starts_with('-')
                && !arg.starts_with("--")
                && arg[1..]
                    .chars()
                    .any(|ch| matches!(ch, 'c' | 'e' | 'm' | 'p')));
        if script && inline_flag {
            anyhow::bail!("use an absolute script path instead of inline code");
        }
        if (script && !value.starts_with('-'))
            || path.is_file()
            || path.extension().is_some_and(|s| {
                matches!(
                    s.to_string_lossy().to_lowercase().as_str(),
                    "ps1" | "js" | "cjs" | "mjs" | "py" | "sh" | "rb" | "exe" | "dll" | "jar"
                )
            })
        {
            ensure!(path.is_absolute(), "file arguments must be absolute");
            files.push((path, hash_file(path)?));
            script = false;
        }
    }
    ensure!(!script, "missing pinned adapter script");
    Ok(json!({"argv":args,"files":files}))
}

fn manifest(root: &Path, plan: &setup::Plan) -> Result<(String, Value)> {
    let mut names = BTreeSet::new();
    let mut entries = vec![];
    for plug in &plan.plugins {
        ensure!(
            plug.version == 1
                && work::valid(&plug.id)
                && names.insert(plug.id.to_lowercase())
                && !matches!(
                    plug.id.to_lowercase().as_str(),
                    "receipt" | "session" | "mock"
                )
                && (plug.id != "t3" || plug.kind == Kind::App)
                && (plug.references.is_empty() == (plug.kind != Kind::Source))
                && plug.references.iter().all(|r| work::valid(r))
                && (!plug.share_soul || plug.kind == Kind::Model),
            "invalid plugin identity or grant"
        );
        entries.push(json!({"plugin":plug,"command":identity(&plug.command)?}));
    }
    if let work::Backend::Host { workspace, .. } = &plan.work {
        ensure!(work::valid(workspace), "invalid authority reference");
    }
    if let work::Backend::Command { command } | work::Backend::Host { command, .. } = &plan.work {
        entries.push(json!({"coordinator":identity(command)?,"work":plan.work}));
    }
    if let Some(adapter) = &plan.retrieval {
        entries.push(json!({"retrieval":identity(&adapter.command)?}));
    }
    let data = json!({"root":root.canonicalize()?,"registrations":entries});
    Ok((
        format!("{:x}", Sha256::digest(serde_json::to_vec(&data)?)),
        data,
    ))
}

pub fn approved(db: &Connection, root: &Path, plan: &setup::Plan) -> Result<()> {
    let (digest, _) = manifest(root, plan)?;
    ensure!(
        db.prepare("SELECT 1 FROM plugin_approval WHERE digest=?")?
            .exists([digest])?,
        "adapter not approved or changed; review plugin plan"
    );
    Ok(())
}

pub fn selected(db: &Connection, root: &Path, name: &str, kind: Kind) -> Result<Plugin> {
    let plan = setup::load(root)?;
    approved(db, root, &plan)?;
    plan.plugins
        .into_iter()
        .find(|p| p.id == name && p.kind == kind)
        .context("plugin unavailable for this operation")
}

pub fn run(db: &Connection, root: &Path, cmd: Command) -> Result<()> {
    match cmd {
        Command::Plan => {
            let (digest, manifest) = manifest(root, &setup::load(root)?)?;
            println!("{}", json!({"manifest":manifest,"digest":digest}));
        }
        Command::Approve { digest } => {
            let plan = setup::load(root)?;
            guard(db, &plan)?;
            ensure!(
                manifest(root, &plan)?.0 == digest,
                "registration changed since review"
            );
            let tx = db.unchecked_transaction()?;
            if let Some(binding) = authority(&plan)? {
                ensure!(
                    !tx.prepare("SELECT 1 FROM jobs WHERE state IN ('active','waiting')")?
                        .exists([])?,
                    "resolve local claims first"
                );
                ensure!(
                    !tx.prepare(
                        "SELECT 1 FROM dispatches WHERE state IN ('queued','running','waiting','uncertain','settling','archiving','held')"
                    )?
                    .exists([])?,
                    "resolve pending dispatches first"
                );
                tx.execute("INSERT OR IGNORE INTO coordinator VALUES(1,?)", [binding])?;
                guard(&tx, &plan)?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO plugin_approval VALUES(1,?)",
                [digest],
            )?;
            tx.commit()?;
        }
        Command::Disable => {
            db.execute("DELETE FROM plugin_approval", [])?;
        }
        Command::Read { plugin, reference } => {
            let p = selected(db, root, &plugin, Kind::Source)?;
            ensure!(p.references.contains(&reference), "reference outside grant");
            let result = call(root, &p, "source.read", json!({"reference":reference}))?;
            ensure!(
                result["reference"] == reference
                    && ["revision", "observed", "text"]
                        .iter()
                        .all(|k| result[*k].as_str().is_some_and(|s| !s.trim().is_empty())),
                "missing source provenance"
            );
            println!("{result}");
        }
        Command::Sources => {
            let mut stmt = db.prepare("SELECT path,digest FROM registry_sources ORDER BY path")?;
            for row in
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            {
                let (path, prior) = row?;
                let file = automation::checked_path(root, &path.replace('\\', "/"))?
                    .context("source missing")?;
                let digest = hash_file(&file)?;
                let (nodes, edges) = graph::parse(&file)?.counts();
                println!(
                    "{}",
                    json!({"source":path,"changed":digest!=prior,"digest":digest,"components":nodes,"edges":edges})
                );
            }
        }
    }
    Ok(())
}

pub fn pin(p: &Plugin) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(p, identity(&p.command)?))?)
    ))
}
pub fn call(root: &Path, p: &Plugin, op: &str, input: Value) -> Result<Value> {
    exchange(root, &p.command, op, input, 15)
}
fn exchange(
    root: &Path,
    command: &[String],
    op: &str,
    input: Value,
    timeout: u64,
) -> Result<Value> {
    let id = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    );
    let req = json!({"v":1,"id":id,"op":op,"input":input});
    let bytes = process::exchange(
        root,
        command,
        &[],
        serde_json::to_vec(&req)?,
        std::time::Instant::now() + Duration::from_secs(timeout),
        1024 * 1024,
        || Ok(()),
    )?;
    let mut reply: Value = serde_json::from_slice(&bytes)?;
    ensure!(
        reply["v"] == 1 && reply["id"] == id && reply["ok"] == true && reply["result"].is_object(),
        "invalid or declined plugin reply"
    );
    Ok(reply["result"].take())
}

// A host binding owns all job and attempt transitions. Local state is configuration only.
// Keep the binding after disable so an outage cannot create a second writer.
fn authority(plan: &setup::Plan) -> Result<Option<String>> {
    match &plan.work {
        work::Backend::Local { .. } => Ok(None),
        work::Backend::Host { workspace, .. } => Ok(Some(format!("host:{workspace}"))),
        work::Backend::Command { .. } => Ok(Some(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&plan.work)?)
        ))),
    }
}
pub fn guard(db: &Connection, plan: &setup::Plan) -> Result<()> {
    use rusqlite::OptionalExtension;
    let prior: Option<String> = db
        .query_row("SELECT authority FROM coordinator", [], |r| r.get(0))
        .optional()?;
    ensure!(
        prior.is_none() || authority(plan)? == prior,
        "coordinator changed; reconcile the original authority first"
    );
    Ok(())
}
pub fn forward(
    db: &Connection,
    root: &Path,
    cli_root: Option<&Path>,
    action: &Action,
) -> Result<bool> {
    if matches!(action, Action::Plugin(Command::Plan | Command::Disable)) {
        return Ok(false);
    }
    let plan = setup::load(root)?;
    guard(db, &plan)?;
    let work::Backend::Host { workspace, command } = &plan.work else {
        return Ok(false);
    };
    match action {
        Action::Work(
            work::Work::Run { .. }
            | work::Work::Reconcile { .. }
            | work::Work::Recover { .. }
            | work::Work::Snapshot { .. }
            | work::Work::Snapshots { .. },
        ) => anyhow::bail!("use the authoritative host for local command execution and snapshots"),
        Action::Work(_)
        | Action::App(_)
        | Action::Run(_)
        | Action::Cancel { .. }
        | Action::Resume(_)
        | Action::HandoffRead { .. }
        | Action::Brief
        | Action::Workspace
        | Action::Report
        | Action::History { .. }
        | Action::Reader(reader::Command::History { .. })
        | Action::Impact { .. }
        | Action::Find { .. } => {}
        Action::RunChecks { .. } | Action::Automation(_) => {
            anyhow::bail!("manage automation on the authoritative host")
        }
        Action::Plugin(_) | Action::Doctor => return Ok(false),
        _ => anyhow::bail!("operation unavailable on a thin client; use the authoritative host"),
    }
    approved(db, root, &plan)?;
    ensure!(
        !db.prepare("SELECT 1 FROM jobs WHERE state IN ('active','waiting')")?
            .exists([])?,
        "resolve local claims before switching"
    );
    ensure!(
        !db.prepare(
            "SELECT 1 FROM dispatches WHERE state IN ('queued','running','waiting','uncertain','settling','archiving','held')"
        )?
        .exists([])?,
        "resolve pending dispatches before switching"
    );
    let root_arg = cli_root.map(|p| p.to_string_lossy().into_owned());
    let mut stripped = root_arg.is_none();
    let mut raw = env::args().skip(1);
    let mut args = Vec::new();
    while let Some(arg) = raw.next() {
        if arg == "--" {
            args.push(arg);
            args.extend(raw);
            break;
        }
        if !stripped && let Some(ref expected) = root_arg {
            if arg == "-C" {
                let next = raw.next().context("missing root")?;
                if &next == expected {
                    stripped = true;
                    continue;
                }
                args.push(arg);
                args.push(next);
                continue;
            }
            if arg.strip_prefix("-C=").or_else(|| arg.strip_prefix("-C")) == Some(expected.as_str())
            {
                stripped = true;
                continue;
            }
        }
        args.push(arg);
    }
    let target =
        Cli::try_parse_from(std::iter::once("okhema").chain(args.iter().map(String::as_str)))?;
    ensure!(
        target.root.is_none()
            && target.remote.is_none()
            && std::mem::discriminant(&target.command) == std::mem::discriminant(action),
        "nested host override"
    );
    let mut stdin = String::new();
    if matches!(
        action,
        Action::App(
            app::Command::Bind { .. } | app::Command::Refresh { .. } | app::Command::Next { .. }
        )
    ) {
        std::io::stdin().take(65537).read_to_string(&mut stdin)?;
        ensure!(stdin.len() <= 65536, "oversized observation");
    }
    let answer = exchange(
        root,
        command,
        "host.request",
        json!({"workspace":workspace,"args":args,"stdin":stdin}),
        150,
    )?;
    ensure!(
        answer["workspace"] == *workspace,
        "wrong authority response"
    );
    print!(
        "{}",
        answer["output"].as_str().context("missing host result")?
    );
    Ok(true)
}
