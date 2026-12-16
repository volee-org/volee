//! `volee doctor`: sets up the hooks that make Claude Code relay its events to
//! the daemon, and checks that the daemon answers. It is `volee agents setup`
//! for Claude Code, with the checks of a first run (ADR 0022).
//!
//! The entries go to one settings file and nowhere else: the main checkout's
//! `.claude/settings.local.json` of a project (`--project`), or
//! `~/.claude/settings.json` with `--user`. Everything else in the file is
//! left as it is, and so is any hook that is not volee's; running the command
//! again changes nothing, and `--remove` takes volee's entries out.
//!
//! A project's file is written only inside a git repository, and without
//! `--project` only from the repository's own root: anywhere else the person
//! says which project. The files volee creates are written down in its state
//! directory, so that `--remove` can delete one that holds nothing else.

use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use volee_config::hook_port::{Asker, HookPort};
use volee_harness::Version;
use volee_harness::claude::MINIMUM_VERSION;
use volee_proto::paths::Paths;
use volee_setup::agents::{self, Agent, Scope};

use super::agent_hooks;
use crate::connect::paths;

/// What `volee doctor` was asked.
#[derive(Debug)]
pub(crate) struct Options {
    /// The project whose `.claude/settings.local.json` is written; the
    /// current directory, when it is a repository's root, if absent.
    pub(crate) project: Option<PathBuf>,
    /// Write `~/.claude/settings.json` instead.
    pub(crate) user: bool,
    /// Remove volee's hooks from that file instead of writing them.
    pub(crate) remove: bool,
}

pub(crate) fn run(options: &Options) -> Result<()> {
    let paths = paths()?;
    let hook_port = hook_port(&paths)?;
    let port = hook_port.port;
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let target = settings_file(options, &cwd);
    let scope: Option<Scope> = target.as_ref().ok().map(|target| {
        if options.user {
            Scope::Account
        } else {
            // Claude Code reads the main checkout's file, whichever work tree
            // the session is in.
            let root = target
                .parent()
                .and_then(Path::parent)
                .unwrap_or(target.as_path());
            Scope::Project(agent_hooks::main_checkout(root).unwrap_or_else(|| root.to_owned()))
        }
    });
    let env = agent_hooks::env();
    if options.remove {
        let Some(scope) = scope else {
            return Err(target.unwrap_err());
        };
        let wiring = agent_hooks::wiring(&paths, None)?;
        for outcome in agents::remove(&env, &scope, &wiring, Some(Agent::Claude), false) {
            println!("{}", agent_hooks::say(&outcome, false, false));
            agent_hooks::tidy(&paths, &outcome)?;
        }
        return Ok(());
    }
    // The checks are worth reading even when there is nowhere to write.
    report_environment(&paths);
    println!("  port     {port}: {}", hook_port.why());
    // How long a question is held is a rule (`held_question_timeout`): the
    // project's own, then the personal one. A user-wide file has no project.
    let project = match &scope {
        Some(Scope::Project(root)) => Some(root.as_path()),
        _ => None,
    };
    let rules = volee_rules::Rules::load(project, Some(&paths.config_dir));
    report_rules(&rules);
    if let Some(legacy) = volee_config::legacy_file(&paths.config_dir) {
        println!(
            "warning: {}",
            volee_config::legacy_warning(&legacy, &super::name())
        );
    }
    let Some(scope) = scope.clone() else {
        report_daemon(port);
        return Err(target.unwrap_err());
    };
    let wiring = agent_hooks::wiring(&paths, project)?;
    let outcomes = agents::setup(&env, &scope, &wiring, Some(Agent::Claude), false);
    agent_hooks::note_created(&paths, &outcomes, false)?;
    for outcome in &outcomes {
        println!("{}", agent_hooks::say(outcome, false, true));
        if let agents::Change::Skipped(why) = &outcome.change {
            bail!("{why}");
        }
    }
    println!(
        "  command  {} hook <Event>: finds the daemon of this home itself, exits 0 when there is none",
        wiring.program.display()
    );
    println!(
        "  held     PermissionRequest for up to {} s and AskUserQuestion for {} s, until you decide in volee; then the terminal asks",
        wiring.permission_timeout,
        wiring
            .question_timeout
            .saturating_sub(15 + volee_proto::act::QUESTION_EXTENSION_SECS)
    );
    if options.user {
        println!(
            "  scope    every Claude Code session of this user; a running one takes the hooks at \
             its next turn. `{} doctor --user --remove` takes them out.",
            super::name()
        );
    } else {
        println!(
            "  scope    sessions of this project, in any of its work trees; a running one takes \
             the hooks at its next turn."
        );
    }
    report_daemon(port);
    Ok(())
}

/// The port the daemon of this home receives hooks on.
fn hook_port(paths: &Paths) -> Result<HookPort> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let hooks = volee_config::Config::load(&paths.config_file(), &home)
        .map(|config| config.hooks)
        .unwrap_or_default();
    Ok(volee_config::hook_port::resolve(
        &hooks,
        &paths.state_dir,
        Asker::Client,
    )?)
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
            Some(version) if version < MINIMUM_VERSION => println!(
                "  MISSING  {claude} {text}: too old, {MINIMUM_VERSION} or later is needed (`claude update`)"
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
    if let Some(path) = paths.earlier_database()
        && volee_store::refuse_earlier(&path).is_err()
    {
        println!(
            "  optional {} is the database of volee 0.18 or earlier: it is left as it is, this \
             volee keeps its own in {}",
            path.display(),
            paths.state_dir.display()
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
}
