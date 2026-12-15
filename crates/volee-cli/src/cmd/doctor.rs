//! `volee doctor`: writes the hook settings that make Claude Code post its
//! events to the daemon, and checks that the daemon answers.
//!
//! The entries go to one settings file and nowhere else: the project's
//! `.claude/settings.local.json` by default (Claude Code keeps that file out
//! of version control), or `~/.claude/settings.json` only with `--user`.
//! Everything else in the file is left as it is, and so is any hook that is
//! not volee's; running the command again replaces volee's entries, so it is
//! safe to repeat, and `--remove` takes them out.
//!
//! A project's file is written only inside a git repository, and without
//! `--project` only from the repository's own root: anywhere else the person
//! says which project. The files volee creates are written down in its state
//! directory, so that `--remove` can delete one that holds nothing else.

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use volee_harness::Version;
use volee_proto::paths::Paths;
use volee_setup::MIN_CLAUDE;
use volee_setup::hooks::is_volee_entry;

use crate::connect::paths;
use crate::hook_token;

/// The hook events volee asks Claude Code to post.
const EVENTS: &[&str] = &[
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "PermissionDenied",
    "Notification",
    "Stop",
    "StopFailure",
    "SubagentStart",
    "SubagentStop",
    "TaskCreated",
    "TaskCompleted",
    "PreCompact",
];

/// Seconds Claude Code waits for the daemon before it goes on without it.
/// The daemon answers at once; a hung one must not stall a session.
const HOOK_TIMEOUT: u64 = 5;

/// How long Claude Code waits for the daemon to decide a request it holds.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Holds {
    /// A permission request, in seconds: the hook's timeout.
    pub(crate) permission_timeout: u64,
    /// A question, in seconds: the daemon hands it back to the terminal
    /// after this; the hook's timeout adds a margin.
    pub(crate) question_delay: u64,
}

impl Default for Holds {
    fn default() -> Self {
        Self {
            permission_timeout: volee_config::DEFAULT_PERMISSION_TIMEOUT,
            question_delay: volee_rules::Settings::default()
                .held_question_timeout()
                .as_secs(),
        }
    }
}

/// Seconds added to a held question's delay in the hook's timeout, so that
/// the daemon always hands the question back before Claude Code gives up,
/// even after the person's typing extended the hold.
const QUESTION_MARGIN: u64 = 15 + volee_proto::act::QUESTION_EXTENSION_SECS;

/// What `volee doctor` was asked.
#[derive(Debug)]
pub(crate) struct Options {
    /// The project whose `.claude/settings.local.json` is written; the
    /// current directory, when it is a repository's root, if absent.
    pub(crate) project: Option<PathBuf>,
    /// Write `~/.claude/settings.json` instead.
    pub(crate) user: bool,
    /// Remove volee's hooks instead of writing them.
    pub(crate) remove: bool,
}

pub(crate) fn run(options: &Options) -> Result<()> {
    let paths = paths()?;
    let (port, mut holds) = settings(&paths);
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let target = settings_file(options, &cwd);
    let created = paths.state_dir.join(CREATED_FILE);
    if options.remove {
        return remove(&target?, &created);
    }
    // The checks are worth reading even when there is nowhere to write.
    report_environment(&paths);
    // How long a question is held is a rule (`held_question_timeout`): the
    // project's own, then the personal one. A user-wide file has no project.
    let project = match &target {
        Ok(target) if !options.user => target.parent().and_then(Path::parent),
        _ => None,
    };
    let rules = volee_rules::Rules::load(project, Some(&paths.config_dir));
    holds.question_delay = rules.settings().held_question_timeout().as_secs();
    report_rules(&rules);
    if let Some(legacy) = volee_config::legacy_file(&paths.config_dir) {
        println!(
            "warning: {}",
            volee_config::legacy_warning(&legacy, &super::name())
        );
    }
    let target = match target {
        Ok(target) => target,
        Err(why) => {
            report_daemon(port);
            return Err(why);
        }
    };
    let token = hook_token::read_or_create(&paths.hook_token_file())
        .with_context(|| format!("cannot create {}", paths.hook_token_file().display()))?;
    write(&target, port, holds, &token, options.user, &created)?;
    report_daemon(port);
    Ok(())
}

/// Says what a first run needs and what is missing, one line each: `ok`,
/// `MISSING` (volee cannot work without it) or `optional`. Nothing is
/// changed here; every line that is not `ok` says what to do.
fn report_environment(paths: &Paths) {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let claude = volee_config::Config::load(&paths.config_file(), &home)
        .map_or_else(|_| "claude".to_owned(), |config| config.claude.command);
    println!("Checks");
    match tool_version(&claude) {
        None => println!(
            "  MISSING  {claude}: not found. Install Claude Code (https://code.claude.com); \
             volee only observes it."
        ),
        Some(text) => match Version::find_in(&text) {
            Some(version) if version < MIN_CLAUDE => println!(
                "  MISSING  {claude} {text}: too old, {MIN_CLAUDE} or later is needed (`claude update`)"
            ),
            _ => println!("  ok       {claude} {text}"),
        },
    }
    match tool_version("git") {
        Some(text) => println!("  ok       git {text}"),
        None => println!("  MISSING  git: not found. volee reads diffs and merges with it."),
    }
    match tool_version("gh") {
        Some(text) => println!("  ok       gh {text}"),
        None => println!(
            "  optional gh: not found. Without it volee does not show pull requests and checks."
        ),
    }
    if let Some(path) = legacy_database(&paths.database()) {
        println!(
            "  MISSING  {} is the database of volee 0.x: v2 refuses to open it, so that 0.x keeps \
             working on it. Give v2 its own directories (VOLEE_STATE_DIR, VOLEE_CONFIG_DIR, \
             VOLEE_DATA_DIR: the `volee2` command from scripts/install-local.sh does it) or move \
             the file away.",
            path.display()
        );
    }
    if paths.config_file().is_file() {
        println!("  ok       configuration {}", paths.config_file().display());
    } else {
        println!(
            "  optional no configuration file, defaults are used. `{} config init` writes a \
             commented example at {}",
            super::name(),
            paths.config_file().display()
        );
    }
}

/// The database at `path` when it is one of volee 0.x: a SQLite file whose
/// header says schema version 1 (v2 applies all its migrations when it first
/// opens one, so it never leaves a database there). Only the 100-byte header
/// is read, so that nothing is opened, locked or created. A write-ahead log
/// not yet folded in can make this miss a database; the daemon's own check
/// does not.
fn legacy_database(path: &Path) -> Option<PathBuf> {
    let mut header = [0_u8; 100];
    fs::File::open(path).ok()?.read_exact(&mut header).ok()?;
    let version = u32::from_be_bytes(header[60..64].try_into().ok()?);
    (header.starts_with(b"SQLite format 3\0") && version == 1).then(|| path.to_path_buf())
}

/// The first line of `<program> --version` with the program's own name
/// removed, or `None` when the program cannot be run.
fn tool_version(program: &str) -> Option<String> {
    let output = std::process::Command::new(program)
        .arg("--version")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().next()?.trim();
    // "2.1.330 (Claude Code)", "git version 2.50.1", "gh version 2.80.0 (...)".
    let line = line.rsplit("version ").next().unwrap_or(line);
    Some(line.to_owned())
}

/// Says what is wrong with the rules files, one line each, with file and
/// line: a broken file makes every answer the safest one, and that must
/// never go unnoticed.
fn report_rules(rules: &volee_rules::Rules) {
    for error in rules.errors() {
        println!("rules error: {error}");
    }
    for warning in rules.warnings() {
        println!("rules warning: {warning}");
    }
    if rules.is_degraded() {
        println!("  until fixed, every change is treated as high risk with no automatic merge");
    }
}

/// The holds a project's hooks are written with: the configuration's, and the
/// question delay of the project's rules.
fn holds_of(paths: &Paths, project: &Path) -> (u16, Holds) {
    let (port, mut holds) = settings(paths);
    let rules = volee_rules::Rules::load(Some(project), Some(&paths.config_dir));
    holds.question_delay = rules.settings().held_question_timeout().as_secs();
    (port, holds)
}

/// The settings file of the repository at `project`, as `doctor --project`
/// takes it: only inside a git repository.
fn project_file(project: &Path, remove: bool) -> Result<PathBuf> {
    let options = Options {
        project: Some(project.to_owned()),
        user: false,
        remove,
    };
    settings_file(&options, project)
}

/// What `doctor --project` does, without printing: for the setup screens.
pub(crate) fn hooks_on(paths: &Paths, project: &Path) -> Result<()> {
    let target = project_file(project, false)?;
    let (port, holds) = holds_of(paths, project);
    let token = hook_token::read_or_create(&paths.hook_token_file())
        .with_context(|| format!("cannot create {}", paths.hook_token_file().display()))?;
    let list = paths.state_dir.join(CREATED_FILE);
    install(&target, port, holds, &token, &list)
}

/// What `doctor --remove --project` does, without printing.
pub(crate) fn hooks_off(paths: &Paths, project: &Path) -> Result<()> {
    let target = project_file(project, true)?;
    uninstall(&target, &paths.state_dir.join(CREATED_FILE)).map(drop)
}

/// The file as [`hooks_on`] would write it, its token not shown.
pub(crate) fn hooks_preview(paths: &Paths, project: &Path) -> Result<String> {
    let target = project_file(project, false)?;
    let (port, holds) = holds_of(paths, project);
    let merged = with_hooks(read_settings(&target)?, port, holds, "<a token>")?;
    Ok(serde_json::to_string_pretty(&merged)?)
}

/// How many events volee's hooks post.
pub(crate) const fn hook_events() -> usize {
    EVENTS.len()
}

pub(crate) fn settings_port(paths: &Paths) -> u16 {
    settings(paths).0
}

/// The hook port and the holds, from the configuration (defaults when it
/// cannot be read).
fn settings(paths: &Paths) -> (u16, Holds) {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    volee_config::Config::load(&paths.config_file(), &home).map_or(
        (volee_config::DEFAULT_HOOK_PORT, Holds::default()),
        |config| {
            (
                config.hooks.port,
                Holds {
                    permission_timeout: config.hooks.permission_timeout,
                    ..Holds::default()
                },
            )
        },
    )
}

/// The hooks file volee gives, with `--settings`, to the sessions it
/// launches: a new worktree has not got the repository's local settings. It
/// lives in volee's own state directory and touches no file of the person.
pub(crate) fn launch_settings(paths: &Paths) -> Result<PathBuf> {
    let (port, mut holds) = settings(paths);
    let rules = volee_rules::Rules::load(None, Some(&paths.config_dir));
    holds.question_delay = rules.settings().held_question_timeout().as_secs();
    let token = hook_token::read_or_create(&paths.hook_token_file())
        .with_context(|| format!("cannot create {}", paths.hook_token_file().display()))?;
    let target = paths.state_dir.join("launch-settings.json");
    save(&target, &with_hooks(json!({}), port, holds, &token)?)?;
    Ok(target)
}

/// The settings file the person means. A project's file holds the token: it
/// is never written outside a git repository, and a project that is not the
/// directory the person stands at the root of is named, not guessed. Removing
/// takes any directory, so that nothing written can be left behind.
fn settings_file(options: &Options, cwd: &Path) -> Result<PathBuf> {
    if options.user {
        let home = std::env::var_os("HOME").context("HOME is not set")?;
        return Ok(PathBuf::from(home).join(".claude/settings.json"));
    }
    let asked = options.project.as_deref();
    let project = asked.map_or_else(|| cwd.to_path_buf(), |project| cwd.join(project));
    if !project.is_dir() {
        bail!("{} is not a directory", project.display());
    }
    let project =
        fs::canonicalize(&project).with_context(|| format!("cannot read {}", project.display()))?;
    let file = project.join(".claude/settings.local.json");
    if options.remove {
        return Ok(file);
    }
    let name = super::name();
    let Some(root) = repository_root(&project) else {
        bail!(
            "no hooks written: {} is not in a git repository. Say which project: `{name} doctor \
             --project <repository>` (or `--user` for every session)",
            project.display()
        );
    };
    if asked.is_none() && root != project {
        bail!(
            "no hooks written: {} is inside the repository {root}. To write {root}/.claude/\
             settings.local.json, run `{name} doctor --project {root}`",
            project.display(),
            root = root.display()
        );
    }
    Ok(file)
}

/// The root of the git work tree `directory` is in.
fn repository_root(directory: &Path) -> Option<PathBuf> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(["rev-parse", "--show-toplevel"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let root = String::from_utf8(output.stdout).ok()?;
    fs::canonicalize(root.trim_end_matches('\n')).ok()
}

/// The list, in the state directory, of the settings files volee created:
/// path, and whether it created the `.claude` directory too.
const CREATED_FILE: &str = "doctor-created.json";

fn read_created(list: &Path) -> Map<String, Value> {
    fs::read_to_string(list)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_created(list: &Path, created: Map<String, Value>) -> Result<()> {
    save(list, &Value::Object(created))
}

fn install(target: &Path, port: u16, holds: Holds, token: &str, list: &Path) -> Result<()> {
    let existed = target.exists();
    let made_directory = target.parent().is_some_and(|parent| !parent.exists());
    let existing = read_settings(target)?;
    let ours = without_hooks(existing.clone())?.1 > 0;
    let merged = with_hooks(existing, port, holds, token)?;
    save(target, &merged)?;
    let key = target.display().to_string();
    let mut created = read_created(list);
    if !existed {
        created.insert(key, Value::Bool(made_directory));
        write_created(list, created)?;
    } else if !ours && created.remove(&key).is_some() {
        // A file without volee's hooks is not the one volee created there.
        write_created(list, created)?;
    }
    Ok(())
}

fn write(
    target: &Path,
    port: u16,
    holds: Holds,
    token: &str,
    user: bool,
    list: &Path,
) -> Result<()> {
    install(target, port, holds, token, list)?;
    println!("Wrote volee's hooks to {}", target.display());
    println!("  events   {}", EVENTS.join(", "));
    println!("  url      http://127.0.0.1:{port}/hooks/<event>");
    println!("  note     SessionStart takes no http hook: it runs a silent curl to the same url");
    println!("  auth     Authorization: Bearer <token> (written in that file in clear)");
    println!("  timeout  {HOOK_TIMEOUT} s; a daemon that is down never blocks a session");
    println!(
        "  held     PermissionRequest for up to {} s and AskUserQuestion for {} s, until you decide in volee; then the terminal asks",
        holds.permission_timeout, holds.question_delay
    );
    if user {
        println!(
            "  scope    every Claude Code session of this user. `{} doctor --user --remove` \
             takes them out.",
            super::name()
        );
    } else {
        println!(
            "  scope    sessions started in this project. The file holds the token: Claude Code \
             keeps `settings.local.json` out of git, check that yours does."
        );
    }
    Ok(())
}

fn remove(target: &Path, list: &Path) -> Result<()> {
    for line in uninstall(target, list)? {
        println!("{line}");
    }
    Ok(())
}

/// Takes volee's hooks out of `target`; returns what to tell the person.
fn uninstall(target: &Path, list: &Path) -> Result<Vec<String>> {
    if !target.exists() {
        return Ok(vec![format!(
            "{} does not exist: nothing to remove.",
            target.display()
        )]);
    }
    let existing = read_settings(target)?;
    let (cleaned, removed) = without_hooks(existing)?;
    if removed == 0 {
        return Ok(vec![format!(
            "No volee hook in {}: nothing to remove.",
            target.display()
        )]);
    }
    let mut said = Vec::new();
    let empty = cleaned.as_object().is_some_and(Map::is_empty);
    let mut created = read_created(list);
    let made = created.remove(&target.display().to_string());
    if let (true, Some(made_directory)) = (empty, &made) {
        fs::remove_file(target).with_context(|| format!("cannot remove {}", target.display()))?;
        said.push(format!(
            "Removed {removed} volee hook entries, and {}: volee had created it and nothing \
             else was in it.",
            target.display()
        ));
        if made_directory.as_bool() == Some(true)
            && let Some(parent) = target.parent()
            && fs::remove_dir(parent).is_ok()
        {
            said.push(format!(
                "Removed {} too, which was empty.",
                parent.display()
            ));
        }
    } else {
        save(target, &cleaned)?;
        said.push(format!(
            "Removed {removed} volee hook entries from {}",
            target.display()
        ));
        if empty {
            said.push(
                "It now holds an empty object. volee cannot tell who created it, so it stays."
                    .to_owned(),
            );
        }
    }
    if made.is_some() {
        write_created(list, created)?;
    }
    Ok(said)
}

/// The settings in `target`, or an empty object when there are none yet. A
/// file that is not a JSON object is refused: it is never overwritten.
fn read_settings(target: &Path) -> Result<Value> {
    let text = match fs::read_to_string(target) {
        Ok(text) if text.trim().is_empty() => return Ok(json!({})),
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        Err(error) => {
            return Err(error).with_context(|| format!("cannot read {}", target.display()));
        }
    };
    let value: Value = serde_json::from_str(&text).with_context(|| {
        format!(
            "{} is not valid JSON; fix it by hand, volee does not overwrite it",
            target.display()
        )
    })?;
    if !value.is_object() {
        bail!("{} does not hold a JSON object", target.display());
    }
    Ok(value)
}

fn save(target: &Path, settings: &Value) -> Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }
    let mut text = serde_json::to_string_pretty(settings)?;
    text.push('\n');
    // Written beside the target and renamed over it: a crash never leaves
    // half a settings file. The file holds the token: owner only.
    let temporary = target.with_extension("json.volee-tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temporary)
        .with_context(|| format!("cannot write {}", temporary.display()))?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600))?;
    fs::rename(&temporary, target)
        .with_context(|| format!("cannot replace {}", target.display()))?;
    Ok(())
}

/// The hook for `event`. Claude Code accepts `http` hooks on every event but
/// `SessionStart` (which takes `command` and `mcp_tool` only): there a `curl`
/// command posts the same request. It exits 0 whatever happens and prints
/// nothing, since a `SessionStart` hook's output goes to the model.
fn hook_for(event: &str, port: u16, holds: Holds, token: &str) -> Value {
    let url = format!("http://127.0.0.1:{port}/hooks/{event}");
    if event == "SessionStart" {
        // Where this session's terminal is, for `see` (read by the shell the
        // hook runs in; curl leaves out a header whose value is empty).
        let pane =
            volee_proto::ui::PANE_VARIABLES
                .iter()
                .fold(String::new(), |mut headers, variable| {
                    // Writing to a `String` cannot fail.
                    let _ = write!(
                        headers,
                        "--header \"{}: ${{{variable}:-}}\" ",
                        volee_proto::ui::pane_header(variable)
                    );
                    headers
                });
        return json!({
            "type": "command",
            "command": format!(
                "curl --silent --show-error --max-time {HOOK_TIMEOUT} --output /dev/null \
                 --request POST --header 'Content-Type: application/json' \
                 --header 'Authorization: Bearer {token}' {pane}--data-binary @- {url} \
                 2>/dev/null || true"
            ),
            "timeout": HOOK_TIMEOUT + 2,
        });
    }
    // A permission request is held for the person: Claude Code waits that
    // long, and the daemon holds for the same time.
    let timeout = if event == "PermissionRequest" {
        holds.permission_timeout
    } else {
        HOOK_TIMEOUT
    };
    json!({
        "type": "http",
        "url": url,
        "headers": { "Authorization": format!("Bearer {token}") },
        "timeout": timeout,
    })
}

/// The `PreToolUse` entry that holds `AskUserQuestion`, next to the plain
/// one that stores every `PreToolUse`: the held request posts to `/decide/`,
/// stores nothing, and answers after at most the configured delay.
fn question_entry(port: u16, holds: Holds, token: &str) -> Value {
    json!({
        "matcher": "AskUserQuestion",
        "hooks": [{
            "type": "http",
            "url": format!("http://127.0.0.1:{port}/decide/AskUserQuestion"),
            "headers": { "Authorization": format!("Bearer {token}") },
            "timeout": holds.question_delay + QUESTION_MARGIN,
        }],
    })
}

/// `settings` with volee's hooks for `port` and `token`, replacing any
/// earlier volee entries and keeping everything else.
fn with_hooks(settings: Value, port: u16, holds: Holds, token: &str) -> Result<Value> {
    let (mut settings, _) = without_hooks(settings)?;
    let root = settings
        .as_object_mut()
        .context("settings must be an object")?;
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .context("`hooks` in the settings must be an object")?;
    for event in EVENTS {
        let entry = json!({ "hooks": [hook_for(event, port, holds, token)] });
        let list = hooks
            .entry((*event).to_owned())
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .with_context(|| format!("`hooks.{event}` in the settings must be a list"))?;
        list.push(entry);
        if *event == "PreToolUse" {
            list.push(question_entry(port, holds, token));
        }
    }
    Ok(settings)
}

/// `settings` without volee's hook entries, and how many were removed. Empty
/// lists and an empty `hooks` object left behind are dropped too.
fn without_hooks(mut settings: Value) -> Result<(Value, usize)> {
    let mut removed = 0;
    let root = settings
        .as_object_mut()
        .context("settings must be an object")?;
    if let Some(hooks) = root.get_mut("hooks") {
        let hooks = hooks
            .as_object_mut()
            .context("`hooks` in the settings must be an object")?;
        for (event, entries) in hooks.iter_mut() {
            let list = entries
                .as_array_mut()
                .with_context(|| format!("`hooks.{event}` in the settings must be a list"))?;
            let before = list.len();
            list.retain(|entry| !is_volee_entry(entry));
            removed += before - list.len();
        }
        hooks.retain(|_, entries| entries.as_array().is_none_or(|list| !list.is_empty()));
        if hooks.is_empty() {
            root.remove("hooks");
        }
    }
    Ok((settings, removed))
}

/// Says whether the daemon's hook server answers.
fn report_daemon(port: u16) {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    match health(addr) {
        Ok(()) => println!("  daemon   hook server answers on 127.0.0.1:{port}"),
        Err(why) => println!(
            "  daemon   not answering on 127.0.0.1:{port} ({why}). Start it with `{} daemon \
             start`; until then Claude Code reports each hook as a non-blocking error and the \
             session goes on.",
            super::name()
        ),
    }
}

pub(crate) fn health(addr: SocketAddr) -> std::result::Result<(), String> {
    let timeout = Duration::from_secs(1);
    let mut stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    stream
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .map_err(|e| e.to_string())?;
    let mut answer = String::new();
    stream
        .read_to_string(&mut answer)
        .map_err(|e| e.to_string())?;
    if answer.starts_with("HTTP/1.1 200") && answer.ends_with("ok") {
        Ok(())
    } else {
        Err("something else answers".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "t0k3n";

    #[test]
    fn a_database_at_schema_version_one_is_taken_for_a_0x_one() {
        let dir = tempfile::tempdir().unwrap();
        let header = |version: u32| {
            let mut bytes = vec![0_u8; 4096];
            bytes[..16].copy_from_slice(b"SQLite format 3\0");
            bytes[60..64].copy_from_slice(&version.to_be_bytes());
            bytes
        };
        let old = dir.path().join("old.db");
        fs::write(&old, header(1)).unwrap();
        assert_eq!(legacy_database(&old), Some(old));
        let current = dir.path().join("current.db");
        fs::write(&current, header(6)).unwrap();
        assert_eq!(legacy_database(&current), None);
        let other = dir.path().join("other");
        fs::write(&other, vec![1_u8; 4096]).unwrap();
        assert_eq!(legacy_database(&other), None);
        assert_eq!(legacy_database(&dir.path().join("missing.db")), None);
    }

    fn urls(settings: &Value, event: &str) -> Vec<String> {
        settings["hooks"][event]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|entry| entry["hooks"][0]["url"].as_str().map(str::to_owned))
            .collect()
    }

    #[test]
    fn every_event_posts_to_its_own_path_with_the_token_and_a_short_timeout() {
        let settings = with_hooks(json!({}), 4000, Holds::default(), TOKEN).unwrap();
        for event in EVENTS.iter().filter(|event| **event != "SessionStart") {
            let mut expected = vec![format!("http://127.0.0.1:4000/hooks/{event}")];
            if *event == "PreToolUse" {
                expected.push("http://127.0.0.1:4000/decide/AskUserQuestion".to_owned());
            }
            assert_eq!(urls(&settings, event), expected);
        }
        let hook = &settings["hooks"]["PermissionRequest"][0]["hooks"][0];
        assert_eq!(hook["type"], "http");
        assert_eq!(hook["headers"]["Authorization"], "Bearer t0k3n");
        assert_eq!(
            hook["timeout"], 3600,
            "a permission request is held: a long, explicit timeout"
        );
        let plain = &settings["hooks"]["PostToolUse"][0]["hooks"][0];
        assert_eq!(plain["timeout"], HOOK_TIMEOUT);
        assert!(
            hook.get("onFailure").is_none(),
            "never asks to block on failure"
        );
    }

    #[test]
    fn session_start_takes_no_http_hook_so_it_gets_a_silent_curl_that_never_fails() {
        let settings = with_hooks(json!({}), 4000, Holds::default(), TOKEN).unwrap();
        let hook = &settings["hooks"]["SessionStart"][0]["hooks"][0];
        assert_eq!(hook["type"], "command");
        let command = hook["command"].as_str().unwrap();
        assert!(
            command.contains("http://127.0.0.1:4000/hooks/SessionStart"),
            "{command}"
        );
        assert!(command.contains("Authorization: Bearer t0k3n"), "{command}");
        assert!(
            command.contains("--data-binary @-"),
            "the payload is on stdin: {command}"
        );
        assert!(command.ends_with("|| true"), "never a failure: {command}");
        assert!(
            command.contains("--output /dev/null"),
            "no output reaches the model"
        );
        let (without, removed) = without_hooks(settings).unwrap();
        assert_eq!(
            removed,
            EVENTS.len() + 1,
            "the curl entry is recognized as volee's"
        );
        assert_eq!(without, json!({}));
    }

    #[test]
    fn the_events_the_plan_requires_are_all_there() {
        for required in [
            "SessionStart",
            "SessionEnd",
            "UserPromptSubmit",
            "PreToolUse",
            "PostToolUse",
            "PermissionRequest",
            "Notification",
            "Stop",
            "SubagentStart",
            "SubagentStop",
            "TaskCreated",
            "TaskCompleted",
        ] {
            assert!(EVENTS.contains(&required), "{required}");
        }
    }

    #[test]
    fn other_settings_and_other_hooks_are_kept() {
        let existing = json!({
            "model": "haiku",
            "permissions": { "allow": ["Bash(ls)"] },
            "hooks": {
                "PreToolUse": [
                    { "matcher": "Bash", "hooks": [{ "type": "command", "command": "check.sh" }] },
                    { "hooks": [{ "type": "http", "url": "http://localhost:9000/other" }] }
                ],
                "Elsewhere": [{ "hooks": [{ "type": "command", "command": "x" }] }]
            }
        });
        let settings = with_hooks(existing, 4000, Holds::default(), TOKEN).unwrap();
        assert_eq!(settings["model"], "haiku");
        assert_eq!(settings["permissions"]["allow"][0], "Bash(ls)");
        assert_eq!(
            settings["hooks"]["Elsewhere"][0]["hooks"][0]["command"],
            "x"
        );
        let pre = settings["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(pre.len(), 4, "the two earlier hooks and volee's two");
        assert_eq!(pre[0]["hooks"][0]["command"], "check.sh");
        assert_eq!(pre[1]["hooks"][0]["url"], "http://localhost:9000/other");
    }

    #[test]
    fn running_again_replaces_volees_entries_instead_of_adding_more() {
        let once = with_hooks(json!({}), 4000, Holds::default(), TOKEN).unwrap();
        let twice = with_hooks(once.clone(), 4000, Holds::default(), TOKEN).unwrap();
        assert_eq!(once, twice);
        let moved = with_hooks(twice, 5000, Holds::default(), "other").unwrap();
        assert_eq!(
            urls(&moved, "Stop"),
            ["http://127.0.0.1:5000/hooks/Stop"],
            "a new port replaces the old entry"
        );
        assert_eq!(
            moved["hooks"]["Stop"][0]["hooks"][0]["headers"]["Authorization"],
            "Bearer other"
        );
    }

    #[test]
    fn removing_takes_out_volees_hooks_and_leaves_the_rest() {
        let existing = json!({
            "model": "haiku",
            "hooks": { "PreToolUse": [
                { "hooks": [{ "type": "command", "command": "check.sh" }] }
            ] }
        });
        let with = with_hooks(existing.clone(), 4000, Holds::default(), TOKEN).unwrap();
        let (without, removed) = without_hooks(with).unwrap();
        assert_eq!(removed, EVENTS.len() + 1);
        assert_eq!(without, existing);
        let (nothing, removed) =
            without_hooks(with_hooks(json!({}), 4000, Holds::default(), TOKEN).unwrap()).unwrap();
        assert_eq!(removed, EVENTS.len() + 1);
        assert_eq!(nothing, json!({}), "an empty hooks object is dropped too");
    }

    #[test]
    fn a_settings_file_that_is_not_json_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(".claude/settings.local.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{ not json").unwrap();
        let list = dir.path().join(CREATED_FILE);
        let error = write(&file, 4000, Holds::default(), TOKEN, false, &list).unwrap_err();
        assert!(error.to_string().contains("not valid JSON"), "{error:#}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "{ not json");
        fs::write(&file, "[1]").unwrap();
        assert!(write(&file, 4000, Holds::default(), TOKEN, false, &list).is_err());
    }

    #[test]
    fn the_file_is_written_private_and_one_volee_created_goes_with_its_hooks() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(".claude/settings.local.json");
        let list = dir.path().join("state").join(CREATED_FILE);
        write(&file, 4000, Holds::default(), TOKEN, false, &list).unwrap();
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(
            !file.with_extension("json.volee-tmp").exists(),
            "no temporary file is left"
        );
        let written: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(urls(&written, "Stop").len(), 1);
        // Run twice, as a person does after changing the port.
        write(&file, 4001, Holds::default(), TOKEN, false, &list).unwrap();
        remove(&file, &list).unwrap();
        assert!(!file.parent().unwrap().exists(), "the file and its folder");
        assert!(read_created(&list).is_empty());
    }

    #[test]
    fn a_file_volee_did_not_create_stays_even_when_it_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(".claude/settings.local.json");
        let list = dir.path().join(CREATED_FILE);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "{}").unwrap();
        write(&file, 4000, Holds::default(), TOKEN, false, &list).unwrap();
        remove(&file, &list).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "{}\n");
    }

    #[test]
    fn what_the_person_added_to_a_created_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(".claude/settings.local.json");
        let list = dir.path().join(CREATED_FILE);
        write(&file, 4000, Holds::default(), TOKEN, false, &list).unwrap();
        let mut added: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        added["model"] = json!("haiku");
        fs::write(&file, added.to_string()).unwrap();
        remove(&file, &list).unwrap();
        let after: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(after, json!({ "model": "haiku" }));
    }

    #[test]
    fn hooks_go_into_a_repository_the_person_named_or_stands_in() {
        let dir = tempfile::tempdir().unwrap();
        let outside = fs::canonicalize(dir.path()).unwrap();
        let repository = outside.join("shop");
        let inside = repository.join("src");
        fs::create_dir_all(&inside).unwrap();
        let init = std::process::Command::new("git")
            .args(["init", "--quiet"])
            .arg(&repository)
            .status()
            .unwrap();
        assert!(init.success());
        let ask = |project: Option<&Path>, cwd: &Path, remove| {
            let options = Options {
                project: project.map(Path::to_path_buf),
                user: false,
                remove,
            };
            settings_file(&options, cwd)
        };
        let file = repository.join(".claude/settings.local.json");
        assert_eq!(ask(None, &repository, false).unwrap(), file);
        assert_eq!(ask(Some(Path::new("shop")), &outside, false).unwrap(), file);

        let refused = ask(None, &outside, false).unwrap_err().to_string();
        assert!(refused.contains("not in a git repository"), "{refused}");
        assert!(refused.contains("--project"), "{refused}");
        let refused = ask(Some(&outside), &repository, false).unwrap_err();
        assert!(refused.to_string().contains("not in a git repository"));

        let refused = ask(None, &inside, false).unwrap_err().to_string();
        assert!(
            refused.contains(&format!("--project {}", repository.display())),
            "{refused}"
        );
        assert!(ask(Some(&inside), &outside, false).is_ok(), "named");

        assert!(
            ask(None, &outside, true).is_ok(),
            "removing is never refused"
        );
    }

    #[test]
    fn the_health_check_tells_a_hook_server_from_silence() {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = free.local_addr().unwrap();
        drop(free);
        assert!(health(addr).is_err(), "nothing listens there");
    }

    #[test]
    fn the_holds_come_from_the_configuration() {
        let holds = Holds {
            permission_timeout: 30,
            question_delay: 9,
        };
        let settings = with_hooks(json!({}), 4000, holds, TOKEN).unwrap();
        assert_eq!(
            settings["hooks"]["PermissionRequest"][0]["hooks"][0]["timeout"],
            30
        );
        let question = &settings["hooks"]["PreToolUse"][1];
        assert_eq!(question["matcher"], "AskUserQuestion");
        assert_eq!(
            question["hooks"][0]["url"],
            "http://127.0.0.1:4000/decide/AskUserQuestion"
        );
        assert_eq!(question["hooks"][0]["timeout"], 9 + QUESTION_MARGIN);
        let plain = &settings["hooks"]["PreToolUse"][0];
        assert!(
            plain.get("matcher").is_none(),
            "every PreToolUse is still stored"
        );
        assert_eq!(plain["hooks"][0]["timeout"], HOOK_TIMEOUT);
    }
}
