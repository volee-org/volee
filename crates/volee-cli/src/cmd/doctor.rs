//! `volee doctor`: says what a first run needs, what is missing and whether
//! Claude Code's hooks reach the daemon. A diagnosis writes nothing, neither
//! in a settings file nor in volee's own directories: it names the command
//! that would (`volee agents setup`, ADR 0022).
//!
//! `--remove` is the one exception, and it is asked for by name: it takes
//! volee's entries out of one settings file, `~/.claude/settings.json` with
//! `--user`, else the project's `.claude/settings.local.json`.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use volee_config::hook_port::{Asker, HookPort};
use volee_harness::Version;
use volee_harness::claude::MINIMUM_VERSION;
use volee_proto::client::Client;
use volee_proto::methods::Empty;
use volee_proto::paths::Paths;
use volee_proto::ui::UiSubscribe;
use volee_setup::agents::{self, Agent, Change, Hooks, Report, Scope, Wiring};

use super::agent_hooks;
use crate::connect::paths;

/// How long the daemon has to say whether the lead may answer.
const LEAD_PATIENCE: Duration = Duration::from_secs(2);

/// What `volee doctor` was asked.
#[derive(Debug)]
pub(crate) struct Options {
    /// The project whose hooks are checked; the repository of the current
    /// directory, if any, when absent.
    pub(crate) project: Option<PathBuf>,
    /// Only the account's settings, no project's.
    pub(crate) user: bool,
    /// Remove volee's hooks from that file.
    pub(crate) remove: bool,
}

pub(crate) fn run(options: &Options) -> Result<()> {
    let paths = paths()?;
    if options.remove {
        return remove(options, &paths);
    }
    let project = project(options)?;
    let wiring = agent_hooks::look(&paths)?;
    let hook_port = hook_port(&paths)?;
    let port = hook_port.port;
    report_environment(&paths);
    println!("  port     {port}: {}", hook_port.why());
    // The rules are reported: the project's own, then the personal one.
    let rules = volee_rules::Rules::load(project.as_deref(), Some(&paths.config_dir));
    report_rules(&rules);
    if let Some(legacy) = volee_config::legacy_file(&paths.config_dir) {
        println!(
            "warning: {}",
            volee_config::legacy_warning(&legacy, &super::name())
        );
    }
    report_hooks(&wiring, project);
    report_daemon(port);
    report_lead(&paths);
    Ok(())
}

/// Takes volee's entries out of the one file the person means. Any directory
/// is taken, so that nothing written can be left behind.
fn remove(options: &Options, paths: &Paths) -> Result<()> {
    let scope = if options.user {
        Scope::Account
    } else {
        let here = Path::new(".");
        agent_hooks::scope(Some(options.project.as_deref().unwrap_or(here)), true)?
    };
    let env = agent_hooks::env();
    let wiring = agent_hooks::look(paths)?;
    for outcome in agents::remove(&env, &scope, &wiring, Some(Agent::Claude), false) {
        println!("{}", agent_hooks::say(&outcome, false, false));
        agent_hooks::tidy(paths, &outcome)?;
        if let Change::Skipped(why) = &outcome.change {
            bail!("{why}");
        }
    }
    Ok(())
}

/// The main checkout of the project to check: Claude Code reads that one's
/// file, whichever work tree a session is in. A project the person named must
/// be in a repository; the current directory need not be.
fn project(options: &Options) -> Result<Option<PathBuf>> {
    if options.user {
        return Ok(None);
    }
    let cwd = std::env::current_dir().context("cannot read the current directory")?;
    let Some(asked) = &options.project else {
        return Ok(agent_hooks::main_checkout(&cwd));
    };
    let directory = cwd.join(asked);
    if !directory.is_dir() {
        bail!("{} is not a directory", directory.display());
    }
    match agent_hooks::main_checkout(&directory) {
        Some(root) => Ok(Some(root)),
        None => bail!("{} is not in a git repository", directory.display()),
    }
}

/// Says whether volee hears the sessions, by the account's hooks or by the
/// project's, and the command that changes it.
fn report_hooks(wiring: &Wiring, project: Option<PathBuf>) {
    let look = |scope: &Scope| {
        agents::status(&agent_hooks::env(), scope, wiring, Some(Agent::Claude)).remove(0)
    };
    for line in hook_lines(
        &look(&Scope::Account),
        project.map(|root| look(&Scope::Project(root))).as_ref(),
        &super::name(),
    ) {
        println!("  hooks    {line}");
    }
}

/// The lines about the hooks, `project` being the report of the repository,
/// when there is one.
fn hook_lines(account: &Report, project: Option<&Report>, name: &str) -> Vec<String> {
    let file = |report: &Report| {
        report
            .file
            .as_ref()
            .map_or_else(String::new, |file| format!(" ({})", file.display()))
    };
    let mut lines = Vec::new();
    let covered = account.hooks == Hooks::Current;
    lines.push(match &account.hooks {
        Hooks::Current => format!("the account's hooks cover every session{}", file(account)),
        Hooks::Outdated => format!(
            "the account's hooks were written by another version{}: `{name} agents setup` updates them",
            file(account)
        ),
        Hooks::Unreadable(why) => format!("the account's settings were not read: {why}"),
        Hooks::Missing | Hooks::Unsupported => {
            format!("not set up for the account{}", file(account))
        }
    });
    let of_project = project.map(|report| (&report.hooks, report));
    match of_project {
        Some((Hooks::Unreadable(why), _)) => {
            lines.push(format!("this repository's settings were not read: {why}"));
        }
        Some((Hooks::Current | Hooks::Outdated, report)) if covered && report.earlier > 0 => {
            lines.push(format!(
                "this repository also has {} earlier entries{}, so each event arrives twice: \
                 `{name} doctor --remove` takes them out",
                report.earlier,
                file(report)
            ));
        }
        Some((Hooks::Current | Hooks::Outdated, report)) if covered => lines.push(format!(
            "this repository has them too{}, which is not needed: `{name} doctor --remove` \
             takes them out",
            file(report)
        )),
        Some((Hooks::Current, report)) => {
            lines.push(format!("set up for this repository{}", file(report)));
        }
        Some((Hooks::Outdated, report)) => lines.push(format!(
            "this repository's hooks were written by another version{}: \
             `{name} agents setup --project .` updates them",
            file(report)
        )),
        Some((Hooks::Missing | Hooks::Unsupported, _)) | None => {}
    }
    let heard = covered || project.is_some_and(|report| report.hooks == Hooks::Current);
    if !heard && matches!(account.hooks, Hooks::Missing | Hooks::Unsupported) {
        lines.push(format!(
            "without them volee only sees that a session runs. `{name} agents setup` writes them \
             for every session, `{name} agents setup --project <repository>` for one repository"
        ));
    }
    lines
}

/// The port the daemon of this home receives hooks on. Nothing is remembered.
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
        Asker::Look,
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
    if let Some(text) = tool_version("git") {
        println!("  ok       git {text}");
    } else {
        println!("  MISSING  git: not found. volee reads diffs and merges with it.");
    }
    if let Some(text) = tool_version("gh") {
        println!("  ok       gh {text}");
    } else {
        println!(
            "  optional gh: not found. Without it volee does not show pull requests and checks."
        );
    }
    let sound = volee_sound::Settings::load(&paths.config_file(), &home);
    for line in volee_sound::report(&sound, &home) {
        println!("{line}");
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
        // The first `gh` command of an account writes an identifier for its
        // telemetry, this one included; a diagnosis writes nothing.
        .env("GH_TELEMETRY", "0")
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

/// Says what Claude Code still asks the person while their lead may answer for them. The
/// daemon that runs knows whether that counts; none is started for it.
fn report_lead(paths: &Paths) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    let asked = runtime.block_on(async {
        let asked = async {
            let client = Client::connect(&paths.socket).await.ok()?;
            let snapshot = client.call::<UiSubscribe>(Empty {}).await.ok()?;
            snapshot.still_asked()
        };
        tokio::time::timeout(LEAD_PATIENCE, asked).await.ok()?
    });
    if let Some(asked) = asked {
        println!("  lead     {asked}");
    }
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

    fn found(hooks: Hooks, earlier: usize) -> Report {
        Report {
            agent: Agent::Claude,
            found: true,
            found_how: String::new(),
            file: Some(PathBuf::from("/settings")),
            hooks,
            earlier,
            other_volee: 0,
            others: 0,
        }
    }

    #[test]
    fn the_hooks_are_said_with_the_command_that_changes_them() {
        let said = |account: Hooks, project: Option<Report>| {
            hook_lines(&found(account, 0), project.as_ref(), "volee").join("\n")
        };
        let alone = said(Hooks::Current, Some(found(Hooks::Missing, 0)));
        assert_eq!(alone, "the account's hooks cover every session (/settings)");
        let twice = said(Hooks::Current, Some(found(Hooks::Outdated, 16)));
        assert!(twice.contains("arrives twice"), "{twice}");
        assert!(twice.contains("`volee doctor --remove`"), "{twice}");
        let none = said(Hooks::Missing, None);
        assert!(none.contains("`volee agents setup`"), "{none}");
        let project = said(Hooks::Missing, Some(found(Hooks::Current, 0)));
        assert!(project.contains("set up for this repository"), "{project}");
        assert!(!project.contains("only sees"), "{project}");
        let old = said(Hooks::Outdated, None);
        assert!(
            old.contains("updates them") && !old.contains("only sees"),
            "{old}"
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
