// Copyright (C) 2026 Micah Robertson
// SPDX-License-Identifier: MIT

use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Write};

const STATE: &str = ".okhema/harnesses/managed.json";
const CONFIG: &str = ".okhema/harnesses.json";
type Managed = BTreeMap<String, String>;

#[derive(clap::Args)]
pub struct Audit {
    /// Selected local project or workspace. Reads fixed instruction paths only.
    folder: PathBuf,
    /// Check existence of a scheduled script relative to that folder. Repeatable. Never run.
    #[arg(long = "script", value_name = "PATH")]
    scripts: Vec<String>,
    /// Score explicit reply examples against literal rules in a project-local JSON file
    #[arg(long, value_name = "PATH")]
    samples: Option<String>,
    /// Emit a machine-readable report
    #[arg(long)]
    json: bool,
}

// Reject links (including broken links) before accessing any child.
fn exists(root: &Path, name: &str) -> Result<bool> {
    let relative = Path::new(name);
    ensure!(
        !name.is_empty()
            && !name.chars().any(char::is_control)
            && !name.contains(':')
            && relative.components().all(|c| matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )),
        "choose a relative path inside the project"
    );
    let mut path = root.to_path_buf();
    for part in relative.components() {
        path.push(part);
        match fsutil::is_link(&path) {
            Ok(link) => ensure!(!link, "refusing linked harness path {name}"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.into()),
        }
    }
    ensure!(path.is_file(), "expected file at {name}");
    Ok(true)
}

fn read(root: &Path, name: &str) -> Result<Option<Vec<u8>>> {
    if !exists(root, name)? {
        return Ok(None);
    }
    let path = root.join(name);
    ensure!(
        path.metadata()?.len() <= 2_097_152,
        "oversized harness file {name}"
    );
    Ok(Some(fs::read(path)?))
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn state(root: &Path) -> Result<Managed> {
    match read(root, STATE)? {
        Some(bytes) => Ok(serde_json::from_slice(&bytes)?),
        None => Ok(Managed::new()),
    }
}

// A workspace can supply its own manifest. Never let it choose arbitrary audit inputs.
fn generated_path(name: &str) -> bool {
    if TARGETS.iter().any(|(_, file)| *file == name) {
        return true;
    }
    let Some((folder, file)) = name
        .strip_prefix(".okhema/harnesses/")
        .and_then(|s| s.split_once('/'))
    else {
        return false;
    };
    (folder == "hermes"
        || TARGETS.iter().any(|(id, _)| *id == folder)
        || folder
            .strip_prefix("app-")
            .is_some_and(|n| n.parse::<usize>().is_ok()))
        && matches!(file, "skills.md" | "mcp.yaml" | "mcp.toml" | "mcp.json")
}

// Deliberately never open any client's transcript database. Evaluate only an explicit
// file of examples, and omit both the rules and replies from the report.
fn score(root: &Path, name: &str) -> Result<serde_json::Value> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Examples {
        #[serde(default)]
        required: Vec<String>,
        #[serde(default)]
        forbidden: Vec<String>,
        replies: Vec<String>,
    }
    let input = read(root, name)?.context("missing sample file")?;
    let Examples {
        required,
        forbidden,
        replies,
    } = serde_json::from_slice(&input)?;
    let count = required.len() + forbidden.len();
    ensure!(
        (1..=64).contains(&count)
            && required
                .iter()
                .chain(&forbidden)
                .all(|s| !s.trim().is_empty()),
        "supply 1 to 64 nonempty literal rules"
    );
    ensure!(!replies.is_empty(), "supply at least one example");
    let matched = replies
        .iter()
        .filter(|r| {
            required.iter().all(|s| r.contains(s)) && forbidden.iter().all(|s| !r.contains(s))
        })
        .count();
    let key = digest(&serde_json::to_vec(&(&required, &forbidden))?);
    Ok(json!({"rules_sha256":key,"matched":matched,"total":replies.len()}))
}

pub fn audit(options: Audit) -> Result<()> {
    let root = &options.folder;
    ensure!(
        !fsutil::is_link(root)? && root.is_dir(),
        "select the real project folder"
    );
    let mut instructions = Vec::new();
    for file in [
        ".hermes.md",
        "AGENTS.override.md",
        "AGENTS.md",
        "CLAUDE.md",
        ".cursorrules",
        "SOUL.md",
        "GEMINI.md",
        ".github/copilot-instructions.md",
        ".cursor/rules/okhema.mdc",
    ] {
        if exists(root, file)? {
            instructions.push(file);
        }
    }
    // Only the selected folder is inspected. Parent repositories and profiles may add context.
    let context = instructions.first().copied().filter(|f| {
        matches!(
            *f,
            ".hermes.md" | "AGENTS.override.md" | "AGENTS.md" | "CLAUDE.md" | ".cursorrules"
        )
    });
    let mut scripts = BTreeMap::new();
    for script in options.scripts {
        let status = if exists(root, &script)? {
            "present"
        } else {
            "missing"
        };
        scripts.insert(script, status);
    }
    let mut drift = BTreeMap::new();
    let tracked = state(root)?;
    for (name, hash) in &tracked {
        ensure!(
            generated_path(name),
            "unknown generated path in harness manifest"
        );
        match read(root, name)? {
            None => {
                drift.insert(name, "missing");
            }
            Some(bytes) if !matches_generated(&bytes, hash) => {
                drift.insert(name, "edited");
            }
            _ => {}
        }
    }
    let sample_score = options
        .samples
        .as_deref()
        .map(|file| score(root, file))
        .transpose()?;
    let sync_path = root.canonicalize()?.components().any(|part| {
        let name = part.as_os_str().to_string_lossy().to_ascii_lowercase();
        matches!(
            name.as_str(),
            "onedrive" | "dropbox" | "icloud drive" | "iclouddrive" | "google drive"
        ) || name.starts_with("onedrive - ")
    });
    let shadowed = instructions.contains(&"AGENTS.md") && context != Some("AGENTS.md");
    if options.json {
        println!(
            "{}",
            json!({"instructions":instructions,"hermes_context":context,
            "agents_shadowed":shadowed,"samples":sample_score,"possible_sync_path":sync_path,"scripts":scripts,"tracked":tracked.len(),"drift":drift})
        );
    } else {
        println!("Selected folder only. No project changes or commands run.");
        println!(
            "Instructions: {}",
            if instructions.is_empty() {
                "none".to_owned()
            } else {
                instructions.join(", ")
            }
        );
        println!(
            "Hermes context candidate: {}",
            context.unwrap_or("none in this folder")
        );
        if shadowed {
            println!("Review Hermes precedence: AGENTS.md may be skipped.");
        }
        if sync_path {
            println!(
                "Possible cloud-sync path. Keep the SQLite workspace on a local drive outside sync."
            );
        }
        if let Some(score) = sample_score {
            println!(
                "Reply examples matching all rules: {} of {} · rules {}",
                score["matched"], score["total"], score["rules_sha256"]
            );
        }
        for (file, status) in scripts {
            println!("Script {status}: {file}");
        }
        println!("Generated files tracked: {}", tracked.len());
        for (name, status) in drift {
            println!("Harness drift: {name} ({status})");
        }
    }
    Ok(())
}

pub fn scoped_server(
    root: &Path,
    id: &str,
    key: &Path,
    tools: &[String],
) -> Result<serde_json::Value> {
    let server = serde_json::json!({
        "command": crate::fsutil::strip_verbatim(std::env::current_exe()?),
        "args": ["-C", root, "mcp", "--client", id],
        "env": {"OKHEMA_CLIENT_SECRET_FILE": key}
    });
    let yaml = format!(
        "mcp_servers:\n  okhema:\n    command: {}\n    args: {}\n    env: {}\n    tools:\n      include: {}\n",
        server["command"],
        server["args"],
        server["env"],
        serde_json::to_string(tools)?
    );
    Ok(serde_json::json!({"server":server,"hermes_yaml":yaml}))
}

fn hermes_yaml(server: &serde_json::Value) -> String {
    format!(
        "mcp_servers:\n  okhema:\n    command: {}\n    args: {}\n    tools:\n      include: [\"brief\", \"work_status\", \"work_show\", \"work_history\", \"handoff_read\", \"cite\", \"report\", \"impact\", \"history\"]\n",
        server["command"], server["args"]
    )
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Harnesses {
    harnesses: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rules: Option<String>,
}
const TARGETS: [(&str, &str); 5] = [
    ("codex", "AGENTS.md"),
    ("claude", "CLAUDE.md"),
    ("gemini", "GEMINI.md"),
    ("copilot", ".github/copilot-instructions.md"),
    ("cursor", ".cursor/rules/okhema.mdc"),
];
const SETUP_POINTER: &str =
    "Read the workspace root AGENTS.md and SOUL.md before working. Use their skill index.\n";
const LEGACY_SETUP_POINTER: &str =
    "Read the workspace root AGENTS.md and soul.md before working. Use their skill index.\n";

fn is_default_setup_rule(name: &str, body: &str) -> bool {
    let normalized = body.replace("\r\n", "\n");
    for pointer in [SETUP_POINTER, LEGACY_SETUP_POINTER] {
        let matches = if name == "cursor" {
            normalized == format!("---\nalwaysApply: true\n---\n{pointer}")
        } else {
            normalized == pointer
        };
        if matches {
            return true;
        }
    }
    false
}

pub fn on_path(tool: &str) -> bool {
    let path = env::var_os("PATH").unwrap_or_default();
    let suffixes: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    env::split_paths(&path).any(|dir| {
        suffixes
            .iter()
            .any(|ext| dir.join(format!("{tool}{ext}")).is_file())
    })
}

pub fn detect(root: &Path) -> Vec<String> {
    let mut found: Vec<String> = TARGETS
        .into_iter()
        .filter(|(name, file)| {
            if on_path(name) {
                return true;
            }
            // Ignore untouched setup pointers, unreadable files and linked locations.
            matches!(read(root,file), Ok(Some(body)) if !is_default_setup_rule(name,&String::from_utf8_lossy(&body)))
        })
        .map(|(name, _)| name.into())
        .collect();
    if on_path("hermes") || root.join(".hermes.md").is_file() {
        found.push("hermes".into());
    }
    found
}

const BEGIN: &str = "<!-- okhema:workspace-rules -->";
const END: &str = "<!-- /okhema:workspace-rules -->";

// Compare just the managed pointer. Everything around it belongs to the owner.
fn section(body: &str) -> Result<Option<&str>> {
    match (body.find(BEGIN), body.find(END)) {
        (None, None) => Ok(None),
        (Some(a), Some(b))
            if a < b && body.rfind(BEGIN) == Some(a) && body.rfind(END) == Some(b) =>
        {
            Ok(Some(&body[a..b + END.len()]))
        }
        _ => anyhow::bail!("ambiguous workspace rules block"),
    }
}

fn block_hash(block: &str) -> String {
    format!("block:{}", digest(block.replace("\r\n", "\n").as_bytes()))
}

fn matches_generated(bytes: &[u8], hash: &str) -> bool {
    if hash.starts_with("block:") {
        return std::str::from_utf8(bytes)
            .ok()
            .and_then(|s| section(s).ok().flatten())
            .is_some_and(|body| block_hash(body) == hash);
    }
    digest(bytes) == hash
}

fn rules_pointer(root: &Path, name: &str) -> Result<String> {
    ensure!(
        name.to_ascii_lowercase().ends_with(".md")
            && name.split('/').all(fsutil::safe_filename_part)
            && !name.contains(['\\', '`', '<', '>'])
            && !TARGETS
                .iter()
                .any(|(_, target)| target.eq_ignore_ascii_case(name)),
        "choose a workspace-relative Markdown policy such as Policies/team.md, separate from app instructions"
    );
    let bytes = read(root, name)?.context("missing workspace rules")?;
    ensure!(
        !std::str::from_utf8(&bytes)?.trim().is_empty(),
        "empty workspace rules"
    );
    Ok(format!(
        "{BEGIN}\nRead the workspace rules at `{name}` relative to the workspace root before working.\n<!-- revision {} -->\n{END}",
        digest(&bytes)
    ))
}

// No app config reads or processes. The operator chooses a profile and registers in Hermes.
fn registration(root: &Path) -> Result<()> {
    let shell = if cfg!(windows) {
        "PowerShell"
    } else {
        "POSIX shell"
    };
    println!(
        "Optional {shell} command for the selected Hermes profile. Check for an existing okhema entry first. Choose tools interactively or use the YAML instead."
    );
    println!(
        "hermes mcp add okhema --command {} --args -C {} mcp",
        fsutil::shell_path(&root.join(setup::binary()))?,
        fsutil::shell_path(root)?
    );
    println!("hermes mcp test okhema");
    Ok(())
}

// Keep a stable lock inode. A crash releases the OS lock without removing the file
// underneath another synchronizer. Preview and doctor never create a lock.
fn lock_sync(root: &Path) -> Result<fs::File> {
    const LOCK: &str = ".okhema/harness-sync.lock";
    exists(root, LOCK)?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(LOCK))?;
    lock.try_lock()
        .context("another harness sync is in progress or locking is unavailable")?;
    Ok(lock)
}

struct Staged {
    name: String,
    prior: Option<Vec<u8>>,
    temp: Option<PathBuf>,
}
impl Drop for Staged {
    fn drop(&mut self) {
        if let Some(p) = self.temp.take() {
            let _ = fs::remove_file(p);
        }
    }
}
impl Staged {
    fn prepare(root: &Path, name: String, prior: Option<Vec<u8>>, body: &[u8]) -> Result<Self> {
        let target = root.join(&name);
        let parent = target.parent().context("missing harness parent")?;
        fs::create_dir_all(parent)?;
        ensure!(
            read(root, &name)? == prior,
            "harness file changed during sync: {name}"
        );
        ensure!(body.len() <= 2_097_152, "oversized generated file: {name}");
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let path = parent.join(format!(
            ".okhema-sync-{}-{}.tmp",
            std::process::id(),
            digest(name.as_bytes())
        ));
        let mut out = options.open(&path)?;
        let item = Self {
            name,
            prior,
            temp: Some(path.clone()),
        };
        if item.prior.is_some() {
            setup::update::copy_access(&target, &path)?;
        }
        out.write_all(body)?;
        out.sync_all()?;
        drop(out);
        Ok(item)
    }
    fn publish(mut self, root: &Path) -> Result<()> {
        let dest = root.join(&self.name);
        ensure!(
            read(root, &self.name)? == self.prior,
            "harness file changed during sync: {}",
            self.name
        );
        let temp = self.temp.as_ref().context("missing staged path")?;
        if self.prior.is_some() {
            fs::rename(temp, dest)?;
            self.temp = None;
        } else {
            // Atomically refuse to replace an owner-created file.
            fs::hard_link(temp, dest)
                .context("new harness file requires local hard-link support")?;
        }
        Ok(())
    }
}

pub fn configure(root: &Path, apply: bool, hermes: bool, rules: Option<String>) -> Result<()> {
    synchronize(root, apply, false, hermes, rules)
}
pub fn sync(root: &Path, apply: bool, doctor: bool) -> Result<()> {
    synchronize(root, apply, doctor, false, None)
}
fn synchronize(
    root: &Path,
    apply: bool,
    doctor: bool,
    hermes: bool,
    rules: Option<String>,
) -> Result<()> {
    let _lock = apply.then(|| lock_sync(root)).transpose()?;
    let config = read(root, CONFIG)?;
    if doctor && config.is_none() {
        return Ok(());
    }
    let mut selection = if let Some(bytes) = &config {
        serde_json::from_slice::<Harnesses>(bytes)?
    } else {
        let apps = setup::load(root)?.apps;
        Harnesses {
            harnesses: if apps.is_empty() { detect(root) } else { apps },
            rules: None,
        }
    };
    let mut changed = config.is_none();
    if hermes
        && !selection.harnesses.iter().any(|name| {
            matches!(
                name.to_ascii_lowercase().as_str(),
                "hermes" | "hermes agent"
            )
        })
    {
        selection.harnesses.push("hermes".to_owned());
        changed = true;
    }
    if rules.is_some() && rules != selection.rules {
        selection.rules = rules;
        changed = true;
    }
    let names = &selection.harnesses;
    let block = selection
        .rules
        .as_deref()
        .map(|name| rules_pointer(root, name))
        .transpose()?;
    if let Some(name) = &selection.rules
        && !doctor
    {
        println!(
            "Workspace policy: {name}. Sync the managed pointer in AGENTS.md and selected app rule files. Keep all other text."
        );
    }
    let skills = setup::discovered(root)?;
    let mut pointer = String::from(
        "Read the workspace root AGENTS.md and SOUL.md when present. Run okhema brief.\n",
    );
    if let Some(rules) = &block {
        pointer.push_str(rules);
        pointer.push('\n');
    }
    for path in &skills {
        pointer.push_str(&format!("- {path}\n"));
    }
    let abs = std::path::absolute(root)?;
    let server = json!({"command":abs.join(setup::binary()),"args":["-C",abs,"mcp"]});
    let mut files = vec![];
    let mut scoped = std::collections::BTreeSet::new();
    for (index, app) in names.iter().enumerate() {
        let lower = app.to_ascii_lowercase();
        let name = match lower.as_str() {
            "hermes agent" => "hermes",
            "claude code" => "claude",
            "github copilot" => "copilot",
            other => other,
        };
        let target = TARGETS.iter().find(|(id, _)| *id == name);
        // User-supplied app labels are never paths or executable names.
        let folder = if target.is_some() || name == "hermes" {
            name.to_owned()
        } else {
            format!("app-{}", index + 1)
        };
        if !doctor {
            println!("{app}: .okhema/harnesses/{folder}");
        }
        let header = if name == "cursor" {
            "---\nalwaysApply: true\n---\n"
        } else {
            ""
        };
        let marker = format!("{header}<!-- okhema:managed -->\n");
        let rule_body = format!("{marker}{pointer}");
        let snippet = if name == "hermes" {
            let yaml = hermes_yaml(&server);
            if !doctor && !apply {
                if let Err(e) = registration(&abs) {
                    println!("Command unavailable ({e}). Use the YAML below.");
                }
                println!(
                    "Review this read-only Hermes configuration. Merge the okhema entry under mcp_servers in your chosen profile and run hermes mcp test okhema. No profile changes are made.\n{yaml}"
                );
            }
            yaml
        } else if name == "codex" {
            format!(
                "[mcp_servers.okhema]\ncommand = {}\nargs = {}\n",
                server["command"], server["args"]
            )
        } else {
            serde_json::to_string_pretty(&json!({"mcpServers":{"okhema":server}}))?
        };
        let ext = match name {
            "codex" => "toml",
            "hermes" => "yaml",
            _ => "json",
        };
        files.push((format!(".okhema/harnesses/{folder}/mcp.{ext}"), snippet));
        files.push((
            format!(".okhema/harnesses/{folder}/skills.md"),
            pointer.clone(),
        ));
        let Some(&(_, rule)) = target else { continue };
        if block.is_some() {
            scoped.insert(rule);
        } else {
            files.push((rule.to_string(), rule_body));
        }
    }
    if !doctor {
        println!("Harnesses: {}", names.join(", "));
    }
    let prior_state = read(root, STATE)?;
    let mut managed: Managed = prior_state
        .as_deref()
        .map(serde_json::from_slice)
        .transpose()?
        .unwrap_or_default();
    let original = managed.clone();
    let mut updates = BTreeMap::new();
    if let Some(block) = &block {
        // AGENTS.md is the common entrypoint. Hermes also reads that file;
        // never create a higher-priority .hermes.md that would mask it.
        scoped.insert("AGENTS.md");
        for hidden in [".hermes.md", "AGENTS.override.md"] {
            if exists(root, hidden)? {
                println!(
                    "Review {hidden}: it may take precedence over AGENTS.md. Keeping it unchanged."
                );
            }
        }
        for path in scoped {
            let bytes = read(root, path)?;
            let initial = if path == ".cursor/rules/okhema.mdc" {
                "---\nalwaysApply: true\n---\n"
            } else {
                ""
            };
            let text = bytes
                .as_deref()
                .map(std::str::from_utf8)
                .transpose()?
                .unwrap_or(initial);
            let current = section(text).with_context(|| format!("review edited {path}"))?;
            let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
            let desired = block.replace('\n', newline);
            let hash = block_hash(block);
            let next = if let Some(current) = current {
                // A prior run may have stopped after publishing this pointer
                // but before committing its manifest. Adopt only exact output.
                if current == desired {
                    if managed.get(path) != Some(&hash) {
                        println!("Harness drift: {path} (workspace rules receipt)");
                        managed.insert(path.to_owned(), hash);
                    }
                    continue;
                }
                if managed.get(path) != Some(&block_hash(current)) {
                    println!(
                        "Harness drift: keep edited {path}. Review the workspace rules block before synchronizing."
                    );
                    if apply {
                        anyhow::bail!("keep edited workspace rules, no changes applied");
                    }
                    continue;
                }
                text.replacen(current, &desired, 1)
            } else {
                let sep = if text.is_empty() || text.ends_with('\n') {
                    ""
                } else {
                    newline
                };
                format!("{text}{sep}{desired}{newline}")
            };
            println!("Harness drift: {path} (workspace rules)");
            updates.insert(path.to_owned(), (bytes, next));
            managed.insert(path.to_owned(), hash);
        }
    }

    for (path, body) in files {
        let before = read(root, &path)?;
        if let Some(old) = &before {
            if old == body.as_bytes() {
                // A matching generated snippet from an older release can be adopted safely.
                if path.starts_with(".okhema/harnesses/")
                    || managed.contains_key(&path)
                    || body.contains("<!-- okhema:managed -->")
                {
                    managed.insert(path, digest(old));
                }
                continue;
            }
            let cursor = path == ".cursor/rules/okhema.mdc";
            let marked = if cursor {
                old.starts_with(b"---\nalwaysApply: true\n---\n<!-- okhema:managed -->\n")
            } else {
                old.starts_with(b"<!-- okhema:managed -->\n")
            };
            // The manifest alone never authorizes replacing an unmarked owner rule.
            if (!path.starts_with(".okhema/harnesses/") && !marked)
                || managed.get(&path) != Some(&digest(old))
            {
                if path.starts_with(".okhema/") || managed.contains_key(&path) || marked {
                    println!(
                        "Harness drift: keep edited {path}. Move it aside before regenerating."
                    );
                } else if !doctor
                    && !is_default_setup_rule(
                        if cursor { "cursor" } else { "" },
                        &String::from_utf8_lossy(old),
                    )
                {
                    println!("Keep owner rules {path}");
                }
                continue;
            }
        }
        println!("Harness drift: {path}");
        if !apply {
            continue;
        }
        managed.insert(path.clone(), digest(body.as_bytes()));
        updates.insert(path, (before, body));
    }
    if changed {
        println!("Harness drift: {CONFIG}");
    }
    if !apply {
        return Ok(());
    }
    // Validate access and prepare every replacement before publishing any.
    // Publish the manifest and selection last. An interrupted apply can be
    // replayed with the same flags; matching blocks are adopted above.
    let mut staged = Vec::new();
    for (path, (before, body)) in updates {
        staged.push(Staged::prepare(root, path, before, body.as_bytes())?);
    }
    if managed != original {
        staged.push(Staged::prepare(
            root,
            STATE.into(),
            prior_state.clone(),
            &serde_json::to_vec_pretty(&managed)?,
        )?);
    }
    if changed {
        staged.push(Staged::prepare(
            root,
            CONFIG.into(),
            config.clone(),
            &serde_json::to_vec_pretty(&selection)?,
        )?);
    }
    ensure!(
        read(root, CONFIG)? == config && read(root, STATE)? == prior_state,
        "harness selection or manifest changed during sync"
    );
    if let Some(name) = &selection.rules {
        ensure!(
            Some(rules_pointer(root, name)?) == block,
            "workspace rules changed during sync"
        );
    }
    for item in staged {
        item.publish(root)?;
    }
    Ok(())
}
