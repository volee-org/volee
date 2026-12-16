//! `volee agents setup|status|remove`: the hooks of the agents found on the
//! machine, at account level (ADR 0022), or in one project's settings with
//! `--project`. The work is in `volee-setup`; this is what a person types and
//! reads, and what `volee doctor` and the guided start call.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value};
use volee_config::hook_port::{Asker, HookPort};
use volee_proto::paths::Paths;
use volee_setup::agents::{
    self, Agent, Change, Env, Hooks, Outcome, Report, Scope, Wiring, claude_launch_settings,
};

use crate::connect::paths;

/// Seconds added to a held question's delay in the hook's timeout, so that
/// the daemon always hands the question back before Claude Code gives up,
/// even after the person's typing extended the hold.
const QUESTION_MARGIN: u64 = 15 + volee_proto::act::QUESTION_EXTENSION_SECS;

/// The list, in the state directory, of the settings files volee created:
/// path, and whether it created the `.claude` directory too.
const CREATED_FILE: &str = "doctor-created.json";

/// What `setup`, `status` and `remove` were asked.
#[derive(Debug)]
pub(crate) struct Options {
    /// Only this agent.
    pub(crate) agent: Option<String>,
    /// A project's settings, not the account's: the directory named, or the
    /// current one when it is `.`.
    pub(crate) project: Option<PathBuf>,
    /// Write nothing, say what would be done.
    pub(crate) dry_run: bool,
    /// Print JSON (`status`).
    pub(crate) json: bool,
}

pub(crate) fn env() -> Env {
    Env {
        home: std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default(),
        vars: volee_mux::process_env(),
    }
}

/// The hook port of this home and the holds of its configuration.
fn port_and_holds(paths: &Paths) -> Result<(HookPort, u64, u64)> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let hooks = volee_config::Config::load(&paths.config_file(), &home)
        .map(|config| config.hooks)
        .unwrap_or_default();
    let port = volee_config::hook_port::resolve(&hooks, &paths.state_dir, Asker::Client)?;
    let question = volee_rules::Settings::default()
        .held_question_timeout()
        .as_secs();
    Ok((port, hooks.permission_timeout, question))
}

/// What a hook entry of this home is made of. `question` is the delay a
/// question is held for, from the rules of the project (or the defaults).
pub(crate) fn wiring(paths: &Paths, project: Option<&Path>) -> Result<Wiring> {
    let (port, permission_timeout, _) = port_and_holds(paths)?;
    let rules = volee_rules::Rules::load(project, Some(&paths.config_dir));
    let question = rules.settings().held_question_timeout().as_secs();
    let program = std::env::current_exe().context("cannot find the volee binary")?;
    // A home that is not the default one is given to the command, which finds
    // its daemon from it: the hook runs in Claude Code's environment, not in
    // the one volee was started in.
    let moved = ["VOLEE_STATE_DIR", "XDG_STATE_HOME"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()));
    Ok(Wiring {
        program,
        state_dir: moved.then(|| paths.state_dir.clone()),
        legacy_port: Some(port.port),
        permission_timeout,
        question_timeout: question + QUESTION_MARGIN,
    })
}

/// The repository's main checkout, the one whose `.claude/settings.local.json`
/// Claude Code reads for a session of any of its work trees. `None` outside a
/// git repository.
pub(crate) fn main_checkout(directory: &Path) -> Option<PathBuf> {
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8(output.stdout).ok())
            .flatten()
            .map(|text| text.trim_end_matches('\n').to_owned())
    };
    let toplevel = git(&["rev-parse", "--show-toplevel"])?;
    let common = git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    let root = common
        .map(PathBuf::from)
        .filter(|common| common.file_name().is_some_and(|name| name == ".git"))
        .and_then(|common| common.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from(toplevel));
    fs::canonicalize(root).ok()
}

/// The scope a person means: the account, or the main checkout of the
/// repository `project` is in. A project outside a repository is refused: its
/// hooks would not be read by anything.
pub(crate) fn scope(project: Option<&Path>, removing: bool) -> Result<Scope> {
    let Some(project) = project else {
        return Ok(Scope::Account);
    };
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let directory = cwd.join(project);
    if !directory.is_dir() {
        bail!("{} is not a directory", directory.display());
    }
    let directory = fs::canonicalize(&directory)
        .with_context(|| format!("cannot read {}", directory.display()))?;
    match main_checkout(&directory) {
        Some(root) => Ok(Scope::Project(root)),
        // Removing is never refused: what was written must be reachable.
        None if removing => Ok(Scope::Project(directory)),
        None => bail!(
            "nothing written: {} is not in a git repository. Say which one: `{} agents setup \
             --project <repository>`, or leave out `--project` for every session of the account",
            directory.display(),
            super::name()
        ),
    }
}

fn agent_of(options: &Options) -> Result<Option<Agent>> {
    options
        .agent
        .as_deref()
        .map(|name| {
            Agent::parse(name)
                .with_context(|| format!("unknown agent `{name}`: claude, codex or opencode"))
        })
        .transpose()
}

pub(crate) fn status(options: &Options) -> Result<()> {
    let paths = paths()?;
    let only = agent_of(options)?;
    let scope = scope(options.project.as_deref(), true)?;
    let wiring = wiring(&paths, project_of(&scope))?;
    let reports = agents::status(&env(), &scope, &wiring, only);
    if options.json {
        println!("{}", serde_json::to_string_pretty(&reports)?);
        return Ok(());
    }
    for report in &reports {
        println!("{}", describe(report));
    }
    if matches!(scope, Scope::Account) {
        for (name, project, count) in earlier_in_projects(&paths, &wiring) {
            let file = agents::claude_file(&env(), &project);
            println!(
                "earlier hooks: {name} holds {count} http entries of this daemon in {}; \
                 `{} agents setup` migrates them",
                file.display(),
                super::name()
            );
        }
    }
    Ok(())
}

fn project_of(scope: &Scope) -> Option<&Path> {
    match scope {
        Scope::Project(root) => Some(root),
        Scope::Account => None,
    }
}

/// One line: `claude: found, current (/path)`.
fn describe(report: &Report) -> String {
    let name = report.agent.name();
    let found = if report.found { "found" } else { "not found" };
    let hooks = match &report.hooks {
        Hooks::Current => "current".to_owned(),
        Hooks::Missing => "missing".to_owned(),
        Hooks::Outdated => "outdated (run `setup` to repair it)".to_owned(),
        Hooks::Unsupported => "unsupported by this version".to_owned(),
        Hooks::Unreadable(why) => format!("not read: {why}"),
    };
    let mut line = format!("{name}: {found}, {hooks}");
    if let Some(file) = &report.file {
        let _ = write!(line, " ({})", file.display());
    }
    if report.other_volee > 0 {
        let _ = write!(
            line,
            "; {} entries of another volee, left alone",
            report.other_volee
        );
    }
    line
}

pub(crate) fn say(outcome: &Outcome, dry_run: bool, adding: bool) -> String {
    let name = outcome.agent.name();
    let would = if dry_run { "would " } else { "" };
    let file = outcome
        .file
        .as_ref()
        .map_or_else(String::new, |file| format!(" in {}", file.display()));
    let mut line = match &outcome.change {
        Change::Nothing if adding => format!("{name}: nothing to change{file}, already set up"),
        Change::Nothing => format!("{name}: no volee hook{file}, nothing to remove"),
        Change::Wrote(count) => format!("{name}: {would}write {count} hook entries{file}"),
        Change::Removed(count) => format!("{name}: {would}remove {count} hook entries{file}"),
        Change::Skipped(why) => format!("{name}: nothing written: {why}"),
        Change::Unsupported => format!("{name}: unsupported by this version, nothing written"),
        Change::NotFound => format!("{name}: not found, nothing written"),
    };
    if outcome.other_volee > 0 {
        let _ = write!(
            line,
            "; {} entries of another volee (another binary or home) left alone",
            outcome.other_volee
        );
    }
    line
}

/// The repositories volee knows (`config.lua` and `repos.json`) whose project
/// settings still hold earlier `http` entries of this daemon, with the number
/// of entries: next to the account's command hooks they would make each event
/// arrive twice.
fn earlier_in_projects(paths: &Paths, wiring: &Wiring) -> Vec<(String, Scope, usize)> {
    let home = env().home;
    let Ok(config) = volee_config::Config::load(&paths.config_file(), &home) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (name, repo) in &config.repos {
        let Some(root) = main_checkout(&repo.path) else {
            continue;
        };
        let scope = Scope::Project(root);
        let report = agents::status(&env(), &scope, wiring, Some(Agent::Claude)).remove(0);
        if report.earlier > 0 {
            found.push((name.clone(), scope, report.earlier));
        }
    }
    found
}

/// After the account's hooks are in place: takes out of the known repositories
/// the earlier `http` entries of this daemon, and says so line by line. Only
/// its own: an entry of another port is another volee's.
fn migrate_projects(paths: &Paths, wiring: &Wiring, dry_run: bool) {
    let would = if dry_run { "would " } else { "" };
    for (name, scope, _) in earlier_in_projects(paths, wiring) {
        let outcome = agents::drop_earlier(&env(), &scope, wiring, dry_run);
        let file = outcome.file.as_ref().map(|file| file.display().to_string());
        match (&outcome.change, file) {
            (Change::Removed(count), Some(file)) => {
                let removed = if dry_run { "remove" } else { "removed" };
                println!(
                    "  migrated {name}: {would}{removed} {count} earlier http entries in {file}"
                );
                if !dry_run && let Err(error) = tidy(paths, &outcome) {
                    println!("  warning  {error}");
                }
            }
            (Change::Skipped(why), _) => println!("  warning  {name}: {why}"),
            _ => {}
        }
    }
}

/// `volee agents setup`.
pub(crate) fn setup(options: &Options) -> Result<()> {
    let paths = paths()?;
    let only = agent_of(options)?;
    let scope = scope(options.project.as_deref(), false)?;
    let wiring = wiring(&paths, project_of(&scope))?;
    let outcomes = agents::setup(&env(), &scope, &wiring, only, options.dry_run);
    note_created(&paths, &outcomes, options.dry_run)?;
    for outcome in &outcomes {
        println!("{}", say(outcome, options.dry_run, true));
    }
    println!(
        "  command  {} hook <Event> (finds its daemon by itself; exits 0 when there is none)",
        wiring.program.display()
    );
    if let Some(state) = &wiring.state_dir {
        println!("  home     {} (given to the command)", state.display());
    }
    if let Scope::Project(root) = &scope {
        warn_unignored(root);
    } else {
        migrate_projects(&paths, &wiring, options.dry_run);
    }
    if matches!(scope, Scope::Account)
        && outcomes
            .iter()
            .any(|o| matches!(o.change, Change::Wrote(_)))
    {
        println!(
            "  scope    every session of the account; a running one takes the hooks at its next \
             turn. `{} agents remove` takes them out.",
            super::name()
        );
    }
    failed(&outcomes)
}

/// `volee agents remove`.
pub(crate) fn remove(options: &Options) -> Result<()> {
    let paths = paths()?;
    let only = agent_of(options)?;
    let scope = scope(options.project.as_deref(), true)?;
    let wiring = wiring(&paths, project_of(&scope))?;
    let outcomes = agents::remove(&env(), &scope, &wiring, only, options.dry_run);
    for outcome in &outcomes {
        println!("{}", say(outcome, options.dry_run, false));
        if !options.dry_run {
            tidy(&paths, outcome)?;
        }
    }
    failed(&outcomes)
}

fn failed(outcomes: &[Outcome]) -> Result<()> {
    if outcomes
        .iter()
        .any(|outcome| matches!(outcome.change, Change::Skipped(_)))
    {
        bail!("some settings were not written");
    }
    Ok(())
}

fn warn_unignored(root: &Path) {
    let ignored = volee_git::GitCli::new()
        .is_ignored(root, Path::new(".claude/settings.local.json"))
        .unwrap_or(false);
    if !ignored {
        println!(
            "  warning  git does not ignore .claude/settings.local.json in {}: keep it out of \
             version control",
            root.display()
        );
    }
}

// ---- the files volee created --------------------------------------------

fn read_created(list: &Path) -> Map<String, Value> {
    fs::read_to_string(list)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_created(list: &Path, created: &Map<String, Value>) -> Result<()> {
    if let Some(parent) = list.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&Value::Object(created.clone()))?;
    text.push('\n');
    fs::write(list, text).with_context(|| format!("cannot write {}", list.display()))
}

/// Remembers the project files `setup` created, so that `remove` can delete
/// one that holds nothing else. The account's file is never created by volee.
pub(crate) fn note_created(paths: &Paths, outcomes: &[Outcome], dry_run: bool) -> Result<()> {
    if dry_run {
        return Ok(());
    }
    let list = paths.state_dir.join(CREATED_FILE);
    let mut created = read_created(&list);
    let mut changed = false;
    for outcome in outcomes {
        let (Some(file), Change::Wrote(_)) = (&outcome.file, &outcome.change) else {
            continue;
        };
        if outcome.created_file && !is_account_file(file) {
            created.insert(
                file.display().to_string(),
                Value::Bool(outcome.created_directory),
            );
            changed = true;
        }
    }
    if changed {
        write_created(&list, &created)?;
    }
    Ok(())
}

fn is_account_file(file: &Path) -> bool {
    file.ends_with(".claude/settings.json")
}

/// After a removal: deletes the file when volee created it and nothing else is
/// in it, and its directory when volee made that too.
pub(crate) fn tidy(paths: &Paths, outcome: &Outcome) -> Result<()> {
    let (Some(file), Change::Removed(_)) = (&outcome.file, &outcome.change) else {
        return Ok(());
    };
    let list = paths.state_dir.join(CREATED_FILE);
    let mut created = read_created(&list);
    let Some(made_directory) = created.remove(&file.display().to_string()) else {
        return Ok(());
    };
    if outcome.now_empty {
        fs::remove_file(file).with_context(|| format!("cannot remove {}", file.display()))?;
        println!(
            "  removed  {}: volee had created it and nothing else was in it",
            file.display()
        );
        if made_directory.as_bool() == Some(true)
            && let Some(parent) = file.parent()
            && fs::remove_dir(parent).is_ok()
        {
            println!("  removed  {} too, which was empty", parent.display());
        }
    }
    write_created(&list, &created)
}

// ---- for the guided start and the sessions volee launches -----------------

/// What the guided start's project screens do, without printing.
pub(crate) fn hooks_on(paths: &Paths, project: &Path) -> Result<()> {
    let scope = scope(Some(project), false)?;
    let wiring = wiring(paths, project_of(&scope))?;
    let outcomes = agents::setup(&env(), &scope, &wiring, Some(Agent::Claude), false);
    note_created(paths, &outcomes, false)?;
    refuse_skipped(&outcomes)
}

/// The inverse of [`hooks_on`].
pub(crate) fn hooks_off(paths: &Paths, project: &Path) -> Result<()> {
    let scope = scope(Some(project), true)?;
    let wiring = wiring(paths, project_of(&scope))?;
    for outcome in agents::remove(&env(), &scope, &wiring, Some(Agent::Claude), false) {
        tidy(paths, &outcome)?;
        refuse_skipped(&[outcome])?;
    }
    Ok(())
}

fn refuse_skipped(outcomes: &[Outcome]) -> Result<()> {
    for outcome in outcomes {
        if let Change::Skipped(why) = &outcome.change {
            bail!("{why}");
        }
    }
    Ok(())
}

/// The project's file as [`hooks_on`] would write it.
pub(crate) fn hooks_preview(paths: &Paths, project: &Path) -> Result<String> {
    let scope = scope(Some(project), false)?;
    let wiring = wiring(paths, project_of(&scope))?;
    agents::preview(&env(), &scope, &wiring).map_err(anyhow::Error::msg)
}

/// How many events volee's hooks relay.
pub(crate) const fn hook_events() -> usize {
    agents::CLAUDE_EVENTS.len()
}

/// The hooks file given, with `--settings`, to the sessions volee launches: a
/// new worktree has not got the repository's local settings. It holds the same
/// entries `setup` writes, so Claude Code runs each handler once when the
/// account's file has them too. It lives in volee's own state directory.
pub(crate) fn launch_settings(paths: &Paths) -> Result<PathBuf> {
    let wiring = wiring(paths, None)?;
    let target = paths.state_dir.join("launch-settings.json");
    fs::create_dir_all(&paths.state_dir)?;
    let mut text = serde_json::to_string_pretty(&claude_launch_settings(&wiring))?;
    text.push('\n');
    fs::write(&target, text).with_context(|| format!("cannot write {}", target.display()))?;
    Ok(target)
}
