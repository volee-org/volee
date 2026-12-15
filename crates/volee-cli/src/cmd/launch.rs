//! `volee launch` and `volee propose`: what the interface does with `+`, for
//! a lead or a coordinator to type from its own pane, so that what it
//! launches lands in the same multiplexer.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use volee_proto::paths::Paths;
use volee_tui::launch::{self, Done, Kind, Repo, Request, Setup, Where};

use super::doctor;
use crate::connect::{connect_or_start, paths};

/// What `volee launch` and the interface need to start a session. The
/// variables and the socket are the caller's.
pub(crate) fn setup(paths: &Paths) -> Result<Setup> {
    let env = volee_mux::process_env();
    let home = PathBuf::from(env.get("HOME").cloned().unwrap_or_default());
    let config = load(paths, &home);
    let claude = &config.claude.command;
    let claude = volee_mux::find_program(claude, &env)
        .map_or_else(|| claude.clone(), |path| path.display().to_string());
    Ok(Setup {
        program: std::env::current_exe()
            .context("cannot find this program")?
            .display()
            .to_string(),
        claude,
        settings: Some(doctor::launch_settings(paths)?),
        briefs: paths.state_dir.join("briefs"),
        repos: listed(&config, &home),
        socket: paths.socket.clone(),
        here: std::env::current_dir().unwrap_or_default(),
        env,
    })
}

/// volee's configuration; a file that does not load leaves the defaults.
fn load(paths: &Paths, home: &Path) -> volee_config::Config {
    volee_config::Config::load(&paths.config_file(), home)
        .unwrap_or_else(|_| volee_config::Config::default().with_added(&paths.config_file(), home))
}

/// The repositories something can be launched in, as they are now.
pub(crate) fn repositories(paths: &Paths, home: &Path) -> Vec<Repo> {
    listed(&load(paths, home), home)
}

fn listed(config: &volee_config::Config, home: &Path) -> Vec<Repo> {
    let mut repos: Vec<Repo> = config
        .repos
        .iter()
        .map(|(name, repo)| Repo {
            name: name.clone(),
            path: repo.path.clone(),
        })
        .collect();
    for repo in lab_repos(home) {
        if !repos.iter().any(|r| r.name == repo.name) {
            repos.push(repo);
        }
    }
    repos
}

/// The repositories of rex-cockpit's list, read only, as a fallback for the
/// ones `config.lua` does not name (`VOLEE_LAB_REPOS` names another file, or
/// none when empty).
fn lab_repos(home: &Path) -> Vec<Repo> {
    let file = match std::env::var_os("VOLEE_LAB_REPOS") {
        Some(path) if path.is_empty() => return Vec::new(),
        Some(path) => PathBuf::from(path),
        None => home.join(".config/rex-cockpit/repos.json"),
    };
    let Some(list) = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
    else {
        return Vec::new();
    };
    let Some(repos) = list.get("repos").and_then(serde_json::Value::as_object) else {
        return Vec::new();
    };
    repos
        .iter()
        .filter_map(|(name, repo)| {
            let path = repo.get("path")?.as_str()?;
            let path = path
                .strip_prefix("~/")
                .map_or_else(|| PathBuf::from(path), |rest| home.join(rest));
            path.is_dir().then(|| Repo {
                name: name.clone(),
                path,
            })
        })
        .collect()
}

/// What the command line asked to launch.
#[derive(Debug)]
pub(crate) struct Asked {
    pub(crate) kind: Kind,
    pub(crate) name: String,
    pub(crate) task: String,
    pub(crate) repos: Vec<String>,
    pub(crate) mission: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    pub(crate) worker_model: Option<String>,
    pub(crate) worker_effort: Option<String>,
}

pub(crate) fn run(asked: Asked) -> ExitCode {
    crate::report(perform(asked))
}

fn perform(asked: Asked) -> Result<()> {
    let paths = paths()?;
    start_daemon()?;
    let setup = setup(&paths)?;
    let here = std::env::current_dir().context("cannot read the current directory")?;
    let repos = if asked.repos.is_empty() {
        vec![Repo::at(&here)]
    } else {
        asked
            .repos
            .iter()
            .map(|name| launch::repo_named(&setup, name, &here))
            .collect::<Result<_, _>>()
            .map_err(anyhow::Error::msg)?
    };
    let request = Request {
        kind: asked.kind,
        name: asked.name,
        task: asked.task,
        repos,
        remember: Vec::new(),
        mission: asked.mission,
        // Typed by an agent in its session, that session is who asks.
        parent: setup.env.get("CLAUDE_CODE_SESSION_ID").cloned(),
        model: asked.model,
        effort: asked.effort,
        worker_model: asked.worker_model,
        worker_effort: asked.worker_effort,
    };
    let adapters = adapters(&setup);
    let place = volee_mux::current(&adapters, &setup.env)
        .map_or(Where::Background, |a| Where::Tab(a.name()));
    let plan = launch::plan(&request, &setup, &launch::new_session_id(), place)
        .map_err(anyhow::Error::msg)?;
    say(&launch::launch(&plan, &setup, &adapters))
}

pub(crate) fn propose(command: &[String]) -> ExitCode {
    crate::report((|| {
        let paths = paths()?;
        let env = volee_mux::process_env();
        let setup = Setup {
            socket: paths.socket,
            env,
            ..Setup::default()
        };
        let here = std::env::current_dir().context("cannot read the current directory")?;
        say(&launch::propose(&setup, &adapters(&setup), &here, command))
    })())
}

fn adapters(setup: &Setup) -> Vec<Box<dyn volee_mux::Multiplexer>> {
    let home = PathBuf::from(setup.env.get("HOME").cloned().unwrap_or_default());
    volee_mux::detect(&home, &setup.env)
}

/// Starts the daemon when none runs: it keeps the records.
pub(super) fn start_daemon() -> Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("cannot start the async runtime")?;
    drop(runtime.block_on(connect_or_start())?);
    Ok(())
}

fn say(done: &Done) -> Result<()> {
    let text = done.report.lines.join("\n");
    if !done.ok {
        bail!("{text}");
    }
    println!("{text}");
    Ok(())
}
