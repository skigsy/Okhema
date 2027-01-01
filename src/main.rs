// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};

#[path = "Core/Work Lifecycle/attempts.rs"]
mod app;
mod automation;
mod blueprint;
mod checkup;
#[path = "Core/Permissions/clients.rs"]
mod clients;
mod context;
#[path = "Core/Evidence/contracts.rs"]
mod contracts;
mod direction;
#[path = "Core/Work Lifecycle/dispatch.rs"]
mod dispatch;
#[path = "Core/Work Lifecycle/effects.rs"]
mod effect;
#[path = "Core/enrolled.rs"]
mod enrolled;
mod events;
#[path = "Core/Evidence/mod.rs"]
mod evidence;
mod fsutil;
#[path = "Core/Evidence/registry.rs"]
mod graph;
#[path = "Core/Evidence/handoff.rs"]
mod handoff;
mod harness;
#[path = "Core/Evidence/health.rs"]
mod health;
mod insights;
mod mcp;
mod memory;
mod methods;
mod net;
mod onboarding;
mod patterns;
#[path = "Core/Permissions/mod.rs"]
mod plugins;
#[path = "horizon/portfolio.rs"]
mod portfolio;
#[path = "Core/Permissions/process.rs"]
mod process;
mod profile;
mod pulse;
mod reader;
#[path = "Core/Evidence/records.rs"]
mod records;
#[path = "horizon/recovery.rs"]
mod recovery;
mod review;
#[path = "Core/Work Lifecycle/assessment.rs"]
mod runner;
mod setup;
mod storage;
#[path = "Core/Work Lifecycle/mod.rs"]
mod work;
#[path = "Core/Identity/mod.rs"]
mod workspace;

const NOTICE: &str = "Copyright (C) 2026 Micah Robertson. MIT License. See LICENSE for terms.";

#[derive(Parser)]
#[command(
    version,
    about = "Okhema  ·  A local workspace for AI agents\n\nRun okhema for a quick start or okhema guide for setup.",
    after_help = NOTICE
)]
struct Cli {
    /// Authenticated host, e.g. http://127.0.0.1:7420
    #[arg(long, global = true)]
    remote: Option<String>,
    /// Installed workspace root (defaults to nearest ancestor)
    #[arg(short = 'C', global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Read the current selected evidence for one exact project
    Context {
        scope: String,
        #[arg(long)]
        topic: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Preview, authorize or disconnect a scoped reader
    #[command(subcommand)]
    Client(clients::Client),
    /// Manage an opt-in local event feed
    #[command(subcommand)]
    Events(events::Events),
    /// Preview, create or reconnect to one local workspace and verify read-only pickup
    Open {
        destination: PathBuf,
        /// Create a workspace without automatic local pickup or reflection
        #[arg(long)]
        no_automatic_memory: bool,
        #[arg(long)]
        apply: bool,
    },
    /// Explore real project notes, handoffs and history
    #[command(subcommand)]
    Reader(reader::Command),
    /// Manage private preferences and local reflection
    #[command(subcommand)]
    Profile(profile::Command),
    /// Compare skill revisions on held-out work and undo approved improvements
    #[command(subcommand)]
    Methods(methods::Command),
    /// Inspect an explicit project without adopting it or reading an agent profile
    Audit(harness::Audit),
    /// Check local pins, recent copies and reviewed inbox evidence without changing a workspace
    Checkup(checkup::Options),
    /// Try an offline handoff or test a change across two sample projects
    #[command(subcommand)]
    Trial(portfolio::Trial),
    /// Inspect and test recorded links between local projects
    #[command(subcommand)]
    Contract(contracts::Contract),
    /// Compare expected checks with measured results and their age
    Health(health::Health),
    /// Create a database-free client for one existing Solo host
    Pair(net::Pair),
    /// Rehearse a restore or run the local receipt adapter
    #[command(subcommand)]
    Recovery(recovery::Recovery),
    /// Plan, inspect and verify a project folder without moving existing files
    #[command(subcommand)]
    Blueprint(blueprint::Command),
    /// Preview a new workspace or connect an existing folder
    Init {
        #[arg(default_value = ".")]
        destination: PathBuf,
        /// Create a workspace without automatic local pickup or reflection
        #[arg(long)]
        no_automatic_memory: bool,
        /// New workspace only: create selected folders inside Storage (comma separated)
        #[arg(long, value_delimiter = ',')]
        storage: Vec<storage::Part>,
        #[arg(long, conflicts_with = "preview")]
        apply: bool,
        #[arg(long)]
        preview: bool,
    },
    /// Add private state to an existing local workspace
    Attach {
        destination: PathBuf,
        #[arg(long, conflicts_with = "preview")]
        apply: bool,
        /// Show the proposed changes without writing (default)
        #[arg(long)]
        preview: bool,
    },
    /// Preview or merge a JSON system graph
    Import {
        file: PathBuf,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        prune: bool,
        /// Explicitly set this check for every imported system
        #[arg(long)]
        check_cmd: Option<String>,
    },
    /// Print the system graph as JSON
    Export,
    /// Check the machine and optionally count project markers without reading documents
    Inspect { folder: Option<PathBuf> },
    /// Preview a new workspace. Supply --apply to create it
    Setup {
        destination: PathBuf,
        /// Create a workspace without automatic local pickup or reflection
        #[arg(long)]
        no_automatic_memory: bool,
        #[arg(long, default_value = r#"{"layout":2}"#)]
        answers: String,
        #[arg(long)]
        apply: bool,
    },
    /// Walk through setup, review a handoff or check links and backups
    Guide,
    /// Show optional operator guides
    Catalog,
    /// Check the installed binary, instructions, skills and database
    Doctor,
    /// Show the base build and Solo schema. Use workspace to check the active schema
    Release {
        #[arg(long)]
        guide: bool,
    },
    /// Compare this candidate with an authorized, stopped workspace without writing
    UpdatePlan {
        #[command(flatten)]
        options: setup::update::Options,
        /// Print just the proposed template for a managed path
        #[arg(long, value_name = "PATH")]
        show: Option<String>,
    },
    /// Apply an owner-approved update-plan digest after rechecking and testing recovery
    Upgrade {
        /// Full digest from the approved review, with the same options
        #[arg(long, value_name = "SHA256")]
        plan: String,
        #[command(flatten)]
        options: setup::update::Options,
    },
    /// Reserve a job. On enrolled hosts ID is a stable request ID. Save the returned ticket
    Start {
        id: String,
        owner: String,
        #[arg(required = true)]
        paths: Vec<String>,
        /// Solo handoff title. Shared hosts keep the brief in the owning run
        #[arg(long)]
        brief: Option<String>,
    },
    /// Record progress and renew. On enrolled hosts use the ticket and a receipt ID
    Checkpoint {
        id: String,
        owner: String,
        note: String,
    },
    /// Close verified work. Enrolled tickets must already be in verification
    Finish {
        id: String,
        owner: String,
        evidence: String,
        #[arg(long)]
        verify: Option<String>,
    },
    /// Catch up on owners, handoffs and current service health
    Brief,
    /// Serve workspace tools to an MCP client over stdio (read-only by default)
    Mcp {
        /// Use only this connection's reviewed tools
        #[arg(long, conflicts_with_all = ["allow_work_writes", "allow_dispatch"])]
        client: Option<String>,
        #[arg(long)]
        allow_work_writes: bool,
        /// Allow agents to enqueue approved routes, never arbitrary commands
        #[arg(long)]
        allow_dispatch: bool,
    },
    /// Read a job's Markdown snapshot
    HandoffRead { id: String },
    /// Preview workspace rule pointers and MCP snippets
    SyncHarnesses {
        #[arg(long)]
        apply: bool,
        /// Include Hermes even when this workspace already has clients
        #[arg(long)]
        hermes: bool,
        /// Link a workspace-relative Markdown policy from managed instructions
        #[arg(long)]
        rules: Option<String>,
    },
    /// Host authenticated thin clients
    Serve {
        #[arg(long, default_value = "127.0.0.1:7420")]
        bind: std::net::SocketAddr,
        #[arg(long, default_value = "OKHEMA_TOKEN")]
        token_env: String,
        /// Separate credential for clients allowed to change work
        #[arg(long)]
        work_token_env: Option<String>,
        /// Permit authenticated clients to queue approved agent routes
        #[arg(long)]
        allow_dispatch: bool,
    },
    /// Install an optional operator guide under Systems
    Enable { pack: String },
    /// Check registered --watch paths now and record the results
    Probe,
    /// Index a Markdown or text file, or sweep a folder: add new and changed files, drop deleted ones
    Index { path: PathBuf },
    /// Remove a file, or every file under a folder, from search
    Forget { path: PathBuf },
    /// Search for a phrase with line citations and freshness checks
    Find {
        phrase: String,
        /// Print citations as JSON: path, revision hash, character offsets and quote
        #[arg(long)]
        json: bool,
    },
    /// Register or replace a service and its complete dependency list
    Register {
        id: String,
        owner: String,
        recovery: String,
        #[arg(long, default_value_t = 1440)]
        minutes: u32,
        #[arg(long)]
        needs: Vec<String>,
        #[arg(long)]
        watch: Option<PathBuf>,
        #[arg(long)]
        check_cmd: Option<String>,
    },
    /// Record a manual service check
    Observe(pulse::Observe),
    /// Probe paths, run due checks, refresh indexes and execute approved automation
    RunChecks {
        #[arg(long)]
        emit_feed: Option<PathBuf>,
    },
    /// Review local automation settings, events and agent dispatches
    #[command(subcommand)]
    Automation(automation::Command),
    /// Preview a weekly audit of actual failures, changes and incomplete evidence
    Review(review::Options),
    /// Preview a per-user five-minute task. Never installed automatically
    Schedule {
        #[arg(long)]
        remove: bool,
        #[arg(long)]
        apply: bool,
    },
    /// Import completed flat or staged Markdown handoffs
    ImportHandoffs { dir: PathBuf },
    /// Reference an existing project folder in place. Preview first, then add --apply
    Adopt(setup::Adopt),
    /// Run a check in the foreground and record its exit code as evidence
    Verify {
        id: String,
        /// The command and its arguments, after --
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// Show current health, evidence and recovery notes
    Report,
    /// Show dependent services, including indirect consumers
    Impact { id: String },
    /// Show the most recent checks, optionally for one service
    History { id: Option<String> },
    /// Write and integrity-check a new SQLite snapshot
    Snapshot { file: PathBuf },
    /// Coordinate changes across threads
    #[command(subcommand)]
    Work(work::Work),
    /// Follow a selected job's verified handoff in a local Solo workspace
    #[command(subcommand)]
    Memory(memory::Command),
    /// Pick up verified work with optional local search and learned checks
    #[command(subcommand)]
    Recall(memory::assisted::Command),
    /// Coordinate work through the installed adapter on an enrolled host
    #[command(subcommand)]
    Shared(enrolled::Shared),
    /// Bind and inspect app attempts independently of ownership
    #[command(subcommand)]
    App(app::Command),
    /// Review and approve external adapters
    #[command(subcommand)]
    Plugin(plugins::Command),
    /// Show workspace identity, display name, schema and preferred app
    Workspace,
    /// Assess one system's latest receipt without an application
    Run(runner::Start),
    /// Start an explicitly authorized new attempt after review
    Resume(runner::Resume),
    /// Request cancellation of an active standalone attempt
    Cancel { id: String },
}

const DB: &str = ".okhema/state.sqlite";
/// Version 1 is schema.sql. Migration N moves a database from version N-1 to N.
const MIGRATIONS: &[&str] = &[
    include_str!("Core/Recovery/002.sql"),
    include_str!("Core/Recovery/003.sql"),
    include_str!("Core/Recovery/004.sql"),
    include_str!("Core/Recovery/005.sql"),
    include_str!("Core/Recovery/006.sql"),
    include_str!("Core/Recovery/007.sql"),
    include_str!("Core/Recovery/008.sql"),
    include_str!("Core/Recovery/009.sql"),
    include_str!("Core/Recovery/010.sql"),
    include_str!("Core/Recovery/011.sql"),
    include_str!("Core/Recovery/012.sql"),
    include_str!("Core/Recovery/013.sql"),
];
const VERSION: i64 = 1 + MIGRATIONS.len() as i64;

fn local(path: &Path) -> Result<()> {
    let real = path.canonicalize()?;
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let Some(Component::Prefix(p)) = real.components().next() else {
            anyhow::bail!("expected a local drive")
        };
        let (Prefix::Disk(d) | Prefix::VerbatimDisk(d)) = p.kind() else {
            anyhow::bail!("network storage is not supported; use a local drive")
        };
        unsafe extern "system" {
            fn GetDriveTypeW(root: *const u16) -> u32;
        }
        let drive = [d as u16, 58, 92, 0];
        // The drive root is a NUL-terminated UTF-16 string, including the trailing slash.
        ensure!(
            matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 6),
            "SQLite requires a local drive"
        );
    }
    #[cfg(unix)]
    {
        let output = std::process::Command::new("df")
            .arg("-P")
            .arg(real)
            .output()?;
        let listing = String::from_utf8(output.stdout)?;
        let device = listing
            .lines()
            .nth(1)
            .and_then(|l| l.split_whitespace().next())
            .context("cannot identify storage")?;
        ensure!(
            output.status.success() && !device.starts_with("//") && !device.contains(':'),
            "SQLite requires a local filesystem"
        );
    }
    Ok(())
}
fn open(path: &Path, create: bool) -> Result<Connection> {
    local(if create {
        path.parent().context("missing database folder")?
    } else {
        path
    })?;
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE
    }
    let mut db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.pragma_update(None, "foreign_keys", "ON")?;
    if create {
        db.pragma_update(None, "journal_mode", "WAL")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("Core/Recovery/schema.sql"))?;
        tx.commit()?;
        migrate(&mut db)?;
    }
    Ok(db)
}
fn version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}
fn connect(path: &Path, create: bool) -> Result<Connection> {
    let db = open(path, create)?;
    let found = version(&db)?;
    ensure!(
        found <= VERSION,
        "this workspace database is version {found}, newer than this okhema (version {VERSION}). Use the workspace's own .okhema/bin copy or a newer release"
    );
    ensure!(
        found == VERSION,
        "this workspace database is version {found}. Review `okhema update-plan` before approving `okhema upgrade --plan SHA256` to migrate to version {VERSION}"
    );
    Ok(db)
}
/// Apply every pending migration in one immediate transaction. Returns the starting version.
fn migrate(db: &mut Connection) -> Result<i64> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let from = version(&tx)?;
    ensure!(
        (1..=VERSION).contains(&from),
        "unsupported database version {from}"
    );
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(from as usize - 1) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as i64 + 2)?;
    }
    tx.commit()?;
    Ok(from)
}
/// Copy the live database to a new single file and confirm the copy passes an
/// integrity check. The copy stays in WAL mode so any release can restore it.
/// The check uses a read-write connection: closing it removes the -wal and
/// -shm files, which a read-only connection would leave behind.
fn snapshot(db: &Connection, file: &Path) -> Result<()> {
    local(
        std::path::absolute(file)?
            .parent()
            .context("missing backup folder")?,
    )?;
    fs::File::create_new(file)?;
    struct Cleanup<'a>(Option<&'a Path>);
    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            if let Some(p) = self.0.take() {
                let _ = fs::remove_file(p);
            }
        }
    }
    let mut guard = Cleanup(Some(file));
    db.backup(
        rusqlite::MAIN_DB,
        file,
        None::<fn(rusqlite::backup::Progress)>,
    )?;
    let copy = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    ensure!(
        copy.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? == "ok",
        "snapshot check failed"
    );
    drop(copy);
    guard.0 = None;
    Ok(())
}
fn main() -> Result<()> {
    // The unoptimized clap derive expansion exceeds the default Windows stack.
    // Host requests parse arguments again, so both paths need the larger stack.
    #[cfg(all(windows, debug_assertions))]
    {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(run_cli)?
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }
    #[cfg(not(all(windows, debug_assertions)))]
    run_cli()
}

fn welcome() -> Result<()> {
    let cwd = env::current_dir()?;
    if workspace::discover(None, &cwd)?.is_some() {
        println!(
            "Okhema  ·  Pick up where you left off

  okhema brief          Catch up on projects and handoffs
  okhema work status    See who’s working on what
  okhema --help         See every command"
        );
        return Ok(());
    }

    let mut demo = String::from("okhema-demo");
    let mut next = 2;
    while Path::new(&demo).is_symlink() || Path::new(&demo).try_exists()? {
        demo = format!("okhema-demo-{next}");
        next += 1;
    }
    println!(
        "Okhema  ·  A workspace that outlasts your tools

See a handoff in action
  Two workers draw one image. Another picks up where one left off.
  Preview the offline demo without creating any files.

  okhema trial swarm {demo}

  okhema guide     Set up your own workspace
  okhema --help    See every command"
    );
    Ok(())
}

fn run_cli() -> Result<()> {
    if env::args_os().len() == 1 {
        return welcome();
    }
    let mut cli = Cli::parse();
    // Standalone tools must not select a parent ledger or a remote target by accident.
    let standalone = || {
        ensure!(
            cli.remote.is_none() && cli.root.is_none(),
            "standalone command: omit -C and --remote"
        );
        Ok::<_, anyhow::Error>(())
    };
    match cli.command {
        Action::Attach { .. } | Action::Init { .. } | Action::Setup { .. } => standalone()?,
        Action::Open {
            destination,
            apply,
            no_automatic_memory,
        } => {
            standalone()?;
            return onboarding::run(destination, apply, no_automatic_memory);
        }
        Action::Checkup(args) => {
            standalone()?;
            return checkup::run(args);
        }
        Action::Audit(args) => {
            standalone()?;
            return harness::audit(args);
        }
        Action::Trial(args) => {
            standalone()?;
            return portfolio::trial(args);
        }
        Action::Pair(args) => {
            standalone()?;
            return net::pair(args);
        }
        Action::Recovery(args) => {
            standalone()?;
            return recovery::run(args);
        }
        _ => {}
    }
    if let Action::Release { guide } = cli.command {
        return setup::update::release(guide);
    }
    let cwd = env::current_dir()?;
    let root = if matches!(
        &cli.command,
        Action::Setup { .. }
            | Action::Attach { .. }
            | Action::Init { .. }
            | Action::Catalog
            | Action::Inspect { .. }
    ) {
        ensure!(cli.remote.is_none(), "local command only");
        None
    } else {
        workspace::discover(cli.root.as_deref(), &cwd)?
    };
    // Never forward connection management, credentials or a scoped read to a
    // legacy host. Each new route checks its own authority before reading.
    if matches!(
        &cli.command,
        Action::Client(_)
            | Action::Context { .. }
            | Action::Events(_)
            | Action::Mcp {
                client: Some(_),
                ..
            }
    ) {
        ensure!(cli.remote.is_none(), "local connection required");
        let root = root.context("workspace required")?;
        let root = fsutil::strip_verbatim(root.canonicalize()?);
        return clients::dispatch(&root, cli.command);
    }
    // The stopped-workspace updater uses its own immutable, version-gated reader.
    if let Some(root) = root
        && !matches!(
            cli.command,
            Action::UpdatePlan { .. } | Action::Upgrade { .. }
        )
        && let Some(db) = enrolled::open(root)?
    {
        ensure!(
            cli.remote.is_none() && !root.join(".okhema/remote.json").try_exists()?,
            "remote override on an enrolled workspace"
        );
        return enrolled::run(root, db, cli.command);
    }
    ensure!(
        !matches!(cli.command, Action::Shared(_)),
        "shared commands require an enrolled workspace"
    );
    // Normalize before the usual host, remote and plugin permission checks.
    cli.command = match cli.command {
        Action::Start {
            id,
            owner,
            paths,
            brief,
        } => Action::Work(work::Work::Claim {
            id,
            owner,
            paths,
            brief: brief.context("give the Solo job a --brief")?,
            after: vec![],
            request_id: None,
            incident: None,
            external_ref: None,
        }),
        Action::Checkpoint { id, owner, note } => {
            Action::Work(work::Work::Checkpoint { id, owner, note })
        }
        Action::Finish {
            id,
            owner,
            evidence,
            verify,
        } => Action::Work(work::Work::Done {
            id,
            owner,
            evidence,
            verify,
        }),
        other => other,
    };
    let remote = net::remote(root, cli.remote.as_deref())?;
    let host_thin = remote.is_none()
        && root.is_some_and(|r| {
            setup::load(r).is_ok_and(|p| matches!(p.work, work::Backend::Host { .. }))
        });
    if let Action::Mcp {
        client: None,
        allow_work_writes,
        allow_dispatch,
    } = cli.command
    {
        let root = root.unwrap_or(&cwd);
        if remote.is_none() {
            connect(&root.join(DB), false)?;
        }
        return mcp::serve(
            root,
            allow_work_writes,
            allow_dispatch,
            cli.remote.as_deref(),
            remote.is_none(),
            host_thin,
        );
    }
    if let Some(remote) = remote {
        if net::supported(&cli.command) {
            return net::client(&remote);
        }
        ensure!(
            cli.remote.is_none() && matches!(cli.command, Action::Inspect { .. } | Action::Catalog),
            "remote workspace: command not supported; operate on host"
        );
    }
    match cli.command {
        Action::Blueprint(cmd) => {
            if let Some(r) = root {
                let plan = setup::load(r)?;
                if matches!(plan.work, work::Backend::Host { .. }) {
                    let db = connect(&r.join(DB), false)?;
                    plugins::guard(&db, &plan)?;
                    anyhow::bail!(
                        "operation unavailable on a thin client; use the authoritative host"
                    );
                }
            }
            return cmd.run(cli.root.as_deref().unwrap_or(&cwd), root);
        }
        Action::Init {
            destination,
            storage,
            apply,
            preview,
            no_automatic_memory,
        } => return setup::init(&destination, storage, apply, preview, no_automatic_memory),
        Action::Attach {
            destination, apply, ..
        } => return setup::attach(&destination, apply),
        Action::Inspect { folder } => return setup::inspect(folder.as_deref()),
        Action::Setup {
            destination,
            answers,
            apply,
            no_automatic_memory,
        } => {
            let mut plan: setup::Plan = serde_json::from_str(&answers)?;
            plan.no_automatic_memory |= no_automatic_memory;
            return setup::install(&destination, plan, apply, setup::Preview::Full);
        }
        Action::Guide => return setup::guide(cli.root.as_deref().unwrap_or(&cwd)),
        Action::Catalog => return setup::catalog(),
        _ => {}
    }
    let root = root.context(
        "No workspace found here. Run this from your workspace folder or use okhema -C PATH before the command.\nFor guided setup, run okhema guide.",
    )?;
    match &cli.command {
        Action::UpdatePlan { options, show } => {
            return setup::update::review(root, options, show.as_deref());
        }
        Action::Upgrade { plan, options } => return setup::update::upgrade(root, options, plan),
        _ => {}
    }
    let db = connect(&root.join(DB), false)?;
    if plugins::forward(&db, root, cli.root.as_deref(), &cli.command)? {
        return Ok(());
    }
    execute(root, db, cli.command)
}
fn execute(root: &Path, mut db: Connection, command: Action) -> Result<()> {
    let updates_map = match &command {
        Action::Import { apply, .. } => *apply,
        Action::Adopt(project) => project.apply,
        Action::Register { .. } | Action::Observe(_) | Action::Verify { .. } | Action::Probe => {
            true
        }
        _ => false,
    };
    let result = match command {
        Action::Serve {
            bind,
            token_env,
            work_token_env,
            allow_dispatch,
        } => {
            drop(db);
            return net::serve(
                root,
                bind,
                &token_env,
                work_token_env.as_deref(),
                allow_dispatch,
            );
        }
        Action::Reader(cmd) => reader::run(root, &db, cmd),
        Action::Profile(cmd) => profile::run(&db, root, cmd),
        Action::Methods(cmd) => methods::run(root, &mut db, cmd),
        Action::Contract(cmd) => contracts::run(root, &mut db, cmd),
        Action::Health(options) => health::health(&db, options),
        Action::SyncHarnesses {
            apply,
            hermes,
            rules,
        } => harness::configure(root, apply, hermes, rules),
        Action::HandoffRead { id } => {
            ensure!(work::valid(&id) && work::file_safe(&id), "invalid job id");
            let path = root.join(handoff::relative(&db, root, &id)?);
            ensure!(
                !fsutil::is_link(&path)?
                    && path.symlink_metadata()?.is_file()
                    && path
                        .canonicalize()?
                        .starts_with(root.canonicalize()?.join(handoff::dir(root)?)),
                "expected a local handoff"
            );
            if let Some(status) = effect::summary(&db, &id)? {
                println!("{status}\n");
            }
            print!("{}", fs::read_to_string(path)?);
            Ok(())
        }
        Action::Import {
            file,
            apply,
            prune,
            check_cmd,
        } => graph::import(&mut db, &file, apply, prune, check_cmd.as_deref()),
        Action::Observe(input) => pulse::observe(&mut db, input),
        Action::Automation(cmd) => automation::run(root, &mut db, cmd),
        Action::Review(options) => review::run(&mut db, options),
        Action::RunChecks { emit_feed } => {
            let feed = emit_feed.map(std::path::absolute).transpose()?;
            let root = std::path::absolute(root)?;
            if let Some(file) = &feed {
                setup::prepare_output(&root, file)?;
            }
            env::set_current_dir(&root)?;
            let result = pulse::checks(&root, &mut db, feed.as_deref());
            return graph::refresh(&root, &mut db, result);
        }
        Action::Schedule { remove, apply } => pulse::schedule(root, remove, apply),
        Action::ImportHandoffs { dir } => pulse::import(root, &mut db, &dir),
        Action::Find { phrase, json } => records::find(&db, root, &phrase, json),
        Action::Export => {
            println!("{}", serde_json::to_string_pretty(&graph::read(&db)?)?);
            Ok(())
        }
        Action::Brief => brief(root, &mut db),
        Action::Enable { pack } => setup::enable(root, &pack),
        Action::Adopt(project) => setup::adopt(root, &mut db, project),
        Action::Run(s) => runner::start(&mut db, root, s),
        Action::Resume(r) => runner::resume(&mut db, root, r),
        Action::Cancel { id } => runner::cancel(&db, root, &id),
        Action::Workspace => workspace::show(root, &db),
        Action::Plugin(cmd) => plugins::run(&db, root, cmd),
        Action::App(cmd) => app::run(&mut db, root, cmd),
        Action::Work(cmd) => work::run(&mut db, root, cmd),
        Action::Memory(cmd) => memory::run(&mut db, root, cmd),
        Action::Recall(cmd) => memory::assisted::run(&mut db, root, cmd),
        Action::Doctor => setup::doctor(root, &db),
        Action::Snapshot { ref file } => {
            setup::prepare_output(root, file)?;
            records::run(&mut db, command)
        }
        action => records::run(&mut db, action),
    };
    if updates_map {
        graph::refresh(root, &mut db, result)
    } else {
        result
    }
}
fn brief(root: &Path, db: &mut Connection) -> Result<()> {
    review::brief(db)?;
    println!("Projects");
    setup::projects(root, db)?;
    let plan = setup::load(root)?;
    if !matches!(plan.work, work::Backend::Local { .. }) {
        println!("Open work");
        work::run(db, root, work::Work::Status)?;
        println!("System health");
        return records::run(db, Action::Report);
    }
    plugins::guard(db, &plan)?;
    work::handoffs(db, root)?;
    records::run(db, Action::Brief)
}
