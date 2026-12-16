//! `volee launch` and `volee propose`: what the interface does with `+`, for
//! a lead or a coordinator to type from its own pane, so that what it
//! launches lands in the same multiplexer.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use volee_proto::paths::Paths;
use volee_tui::launch::{self, Done, Kind, Repo, Request, Setup, Where};

use super::agent_hooks;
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
        settings: Some(agent_hooks::launch_settings(paths)?),
        briefs: paths.state_dir.join("briefs"),
        repos: listed(&config),
        socket: paths.socket.clone(),
        here: std::env::current_dir().unwrap_or_default(),
        env,
        busy: launch::Busy::default(),
    })
}

/// volee's configuration; a file that does not load leaves the defaults.
fn load(paths: &Paths, home: &Path) -> volee_config::Config {
    volee_config::Config::load(&paths.config_file(), home)
        .unwrap_or_else(|_| volee_config::Config::default().with_added(&paths.config_file(), home))
}

/// The repositories something can be launched in, as they are now.
pub(crate) fn repositories(paths: &Paths, home: &Path) -> Vec<Repo> {
    listed(&load(paths, home))
}

fn listed(config: &volee_config::Config) -> Vec<Repo> {
    config
        .repos
        .iter()
        .map(|(name, repo)| Repo {
            name: name.clone(),
            path: repo.path.clone(),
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
    let mut setup = setup(&paths)?;
    // What runs now, so that a name is never used twice.
    setup.busy = launch::Busy::of(&running()?);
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

fn running() -> Result<volee_proto::ui::Snapshot> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("cannot start the async runtime")?
        .block_on(crate::connect::snapshot())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_repositories_are_those_of_volee_and_no_other_list() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let paths = Paths {
            config_dir: root.path().join("config"),
            state_dir: root.path().join("state"),
            socket: root.path().join("volee.sock"),
        };
        for dir in ["home/mine", "home/added", "home/other", "config"] {
            std::fs::create_dir_all(root.path().join(dir)).unwrap();
        }
        // A list another tool keeps in the home directory is not volee's.
        let other = home.join(".config/other-tool");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(
            other.join("repos.json"),
            r#"{"repos":{"other":{"path":"~/other"}}}"#,
        )
        .unwrap();
        assert_eq!(repositories(&paths, &home), []);

        std::fs::write(
            paths.config_file(),
            r#"return { repos = { mine = { path = "~/mine" } } }"#,
        )
        .unwrap();
        std::fs::write(
            paths.config_dir.join("repos.json"),
            r#"{"repos":{"added":{"path":"~/added"}}}"#,
        )
        .unwrap();
        let names: Vec<String> = repositories(&paths, &home)
            .into_iter()
            .map(|repo| repo.name)
            .collect();
        assert_eq!(names, ["added", "mine"]);
    }

    #[test]
    fn a_name_in_use_is_an_error_and_a_failing_exit_code() {
        let setup = Setup {
            busy: launch::Busy {
                missions: vec!["refunds".to_owned()],
                ..launch::Busy::default()
            },
            ..Setup::default()
        };
        let request = Request {
            kind: Kind::Mission,
            name: "refunds".to_owned(),
            task: "Do it".to_owned(),
            repos: vec![Repo::at(Path::new("/code/api"))],
            ..Request::default()
        };
        let result = launch::plan(&request, &setup, "id", Where::Background)
            .map_err(anyhow::Error::msg)
            .map(|_| ());
        let why = format!("{:#}", result.as_ref().unwrap_err());
        assert!(why.contains("mission refunds is already open"), "{why}");
        assert!(why.contains("use refunds-2"), "{why}");
        assert_ne!(
            format!("{:?}", crate::report(result)),
            format!("{:?}", ExitCode::SUCCESS)
        );
    }
}
