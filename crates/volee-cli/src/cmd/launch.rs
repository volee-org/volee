//! `volee launch` and `volee propose`: what the interface does with `space a w`, for
//! a lead or a coordinator to type from its own pane, so that what it
//! launches lands in the same multiplexer.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use volee_proto::paths::Paths;
use volee_tui::launch::{self, Done, Kind, Repo, Request, Setup};

use super::agent_hooks;
use crate::connect::{connect_or_start, paths};

/// What `volee launch` and the interface need to start a session. The
/// variables and the socket are the caller's.
pub(crate) fn setup(paths: &Paths) -> Result<Setup> {
    let env = volee_mux::process_env();
    let home = PathBuf::from(env.get("HOME").cloned().unwrap_or_default());
    let config = load(paths, &home);
    let claude = claude_program(&config, &env);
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
        models: (config.claude.best, config.claude.light),
        instructions: paths.config_dir.join(launch::own::FOLDER),
    })
}

fn claude_program(config: &volee_config::Config, env: &volee_mux::Vars) -> String {
    let claude = &config.claude.command;
    volee_mux::find_program(claude, env)
        .map_or_else(|| claude.clone(), |path| path.display().to_string())
}

/// What closing a mission needs to reach the sessions. It starts none, so
/// unlike [`setup`] it writes nothing: `--dry-run` rests on that.
pub(crate) fn reach(paths: &Paths) -> volee_tui::close::Reach {
    let env = volee_mux::process_env();
    let home = PathBuf::from(env.get("HOME").cloned().unwrap_or_default());
    volee_tui::close::Reach {
        socket: paths.socket.clone(),
        claude: claude_program(&load(paths, &home), &env),
        home,
        env,
        machine: volee_tui::close::programs::read_machine,
    }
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
    pub(crate) permission_mode: Option<String>,
    pub(crate) lead_answers: Option<bool>,
    pub(crate) questions_first: bool,
    /// Why it is another subject than an open mission (ADR 0093).
    pub(crate) because: Option<String>,
}

/// Where what is launched from this terminal runs.
pub(super) fn typed_in(
    setup: &Setup,
    adapters: &[Box<dyn volee_mux::Multiplexer>],
) -> launch::Where {
    launch::Where::typed_in(
        volee_mux::current(adapters, &setup.env).map(volee_mux::Multiplexer::name),
    )
}

pub(crate) fn run(asked: Asked) -> ExitCode {
    crate::report(perform(asked))
}

fn perform(asked: Asked) -> Result<()> {
    let paths = paths()?;
    start_daemon()?;
    let mut setup = setup(&paths)?;
    // What runs now, so that a name is never used twice.
    let snapshot = running()?;
    setup.busy = launch::Busy::of(&snapshot);
    let here = std::env::current_dir().context("cannot read the current directory")?;
    // Typed by an agent in its session, that session is who asks.
    let parent = setup.env.get("CLAUDE_CODE_SESSION_ID").cloned();
    let parent_name = parent.as_ref().and_then(|id| {
        snapshot
            .agents
            .iter()
            .find(|a| &a.session_id == id)
            .and_then(|a| a.name.clone())
    });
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
        parent,
        parent_name,
        model: asked.model,
        effort: asked.effort,
        worker_model: asked.worker_model,
        worker_effort: asked.worker_effort,
        permission_mode: asked.permission_mode,
        lead_answers: asked.lead_answers,
        action: None,
        words: None,
        from_outside: false,
        questions_first: asked.questions_first,
        because: asked.because,
        ..Request::default()
    };
    start(request, &setup, &snapshot)
}

/// The person opens the launch `waiting` beside the missions that may have its
/// subject (ADR 0093): it is the launch whoever asked wanted.
pub(super) fn beside(waiting: &volee_proto::subject::Waiting) -> Result<()> {
    let mut setup = setup(&paths()?)?;
    let snapshot = running()?;
    setup.busy = launch::Busy::of(&snapshot);
    start(launch::said_yes(waiting, &snapshot), &setup, &snapshot)
}

fn start(mut request: Request, setup: &Setup, snapshot: &volee_proto::ui::Snapshot) -> Result<()> {
    // The advice of a launch (ADR 0079): never a refusal, and nothing of what
    // the person said "never" to, where the model is then their own default.
    let around = launch::advice::Around::of(snapshot);
    let (follows, advice) = launch::advice::for_request(&request, setup, &around);
    let chosen = follows
        .then(|| launch::choose(&mut request, setup))
        .flatten();
    let adapters = adapters(setup);
    let place = typed_in(setup, &adapters);
    let plan = launch::plan(&request, setup, &launch::new_session_id(), place)
        .map_err(anyhow::Error::msg)?;
    let mut done = launch::launch(&plan, setup, &adapters);
    if done.ok && !done.elsewhere {
        let chosen = chosen.map(|line| format!("model      {line}"));
        done.report.lines.extend(chosen);
        let advice = advice
            .iter()
            .map(|advice| format!("advice     {}", advice.line()));
        done.report.lines.extend(advice);
    }
    say(&done)
}

/// The lead `name`, started in `dir` for the guided start: in Claude Code's
/// background, which the interface opens in a terminal of its own.
pub(crate) fn start_lead(
    name: &str,
    dir: &Path,
    model: Option<&str>,
) -> Result<volee_tui::Launched> {
    let paths = paths()?;
    start_daemon()?;
    let mut setup = setup(&paths)?;
    setup.busy = launch::Busy::of(&running()?);
    let request = Request {
        kind: Kind::Lead,
        name: name.to_owned(),
        repos: vec![Repo::at(dir)],
        model: model.map(str::to_owned),
        ..Request::default()
    };
    let adapters = adapters(&setup);
    let plan = launch::plan(
        &request,
        &setup,
        &launch::new_session_id(),
        launch::Where::Background,
    )
    .map_err(anyhow::Error::msg)?;
    let done = launch::launch(&plan, &setup, &adapters);
    if !done.ok {
        bail!("{}", done.report.lines.join(" "));
    }
    Ok(volee_tui::Launched {
        lines: done.report.lines,
        attach: done.open,
    })
}

pub(crate) fn running() -> Result<volee_proto::ui::Snapshot> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("cannot start the async runtime")?
        .block_on(crate::connect::snapshot())
}

pub(crate) fn propose(command: &[String]) -> ExitCode {
    crate::report((|| {
        let paths = paths()?;
        if command
            .first()
            .is_some_and(|word| matches!(word.as_str(), "--project" | "--ignore" | "--session"))
        {
            let proposal = proposal_of(command)?;
            volee_setup::proposal::write(&paths.state_dir, &proposal)
                .map_err(anyhow::Error::msg)?;
            println!(
                "Proposed {} project(s), {} to ignore and {} role(s). Nothing is written: the setup screens \
                 show them and the person validates with one Enter. Stop here and say so.",
                proposal.projects.len(),
                proposal.ignore.len(),
                proposal.roles.len()
            );
            return Ok(());
        }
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

/// `--project <path>` (repeated), `--ignore <path> --because <why>` (repeated),
/// `--session <name> --role <role> [--under <mission>] [--harness <ai>]
/// --because <why>` (repeated): the whole list, once. Only existing absolute
/// directories for the projects.
fn proposal_of(words: &[String]) -> Result<volee_setup::proposal::Proposal> {
    use volee_setup::proposal::{Proposal, Proposed};
    use volee_setup::roles::{Role, RoleLine, Source};

    #[derive(Clone, Copy)]
    enum Last {
        None,
        Project,
        Ignore,
        Session,
    }
    let mut proposal = Proposal::default();
    let mut words = words.iter();
    let mut last = Last::None;
    while let Some(word) = words.next() {
        match word.as_str() {
            "--project" | "--ignore" => {
                let path = PathBuf::from(words.next().context("a path must follow")?);
                if !path.is_absolute() || !path.is_dir() {
                    bail!("{} is not an existing absolute directory", path.display());
                }
                let entry = Proposed {
                    path,
                    note: String::new(),
                };
                if word == "--project" {
                    proposal.projects.push(entry);
                    last = Last::Project;
                } else {
                    proposal.ignore.push(entry);
                    last = Last::Ignore;
                }
            }
            "--session" => {
                let name = words.next().context("a session name must follow")?.clone();
                proposal.roles.push(RoleLine {
                    session: name,
                    id: None,
                    unsure: false,
                    harness: String::new(),
                    role: Role::Alone,
                    under: None,
                    source: Source::Ai,
                    note: String::new(),
                });
                last = Last::Session;
            }
            "--role" | "--under" | "--harness" => {
                let value = words.next().context("a value must follow")?.clone();
                let entry = proposal
                    .roles
                    .last_mut()
                    .with_context(|| format!("{word} follows a --session"))?;
                match word.as_str() {
                    "--role" => {
                        entry.role = Role::parse(&value).with_context(|| {
                            format!("`{value}` is not a role: lead, coordinator, worker or alone")
                        })?;
                    }
                    "--under" => entry.under = Some(value),
                    _ => entry.harness = value,
                }
            }
            "--because" => {
                let why = words.next().context("a reason must follow")?.clone();
                match last {
                    Last::Project => proposal.projects.last_mut().map(|e| e.note = why),
                    Last::Ignore => proposal.ignore.last_mut().map(|e| e.note = why),
                    Last::Session => proposal.roles.last_mut().map(|e| e.note = why),
                    Last::None => None,
                }
                .context("--because follows a --project, an --ignore or a --session")?;
            }
            other => bail!(
                "unexpected `{other}`: use --project, --ignore, --session (with --role, --under, \
                 --harness) and --because"
            ),
        }
    }
    if proposal.projects.is_empty() && proposal.ignore.is_empty() && proposal.roles.is_empty() {
        bail!("nothing proposed");
    }
    Ok(proposal)
}

pub(super) fn adapters(setup: &Setup) -> Vec<Box<dyn volee_mux::Multiplexer>> {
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
    fn roles_are_proposed_by_session_with_a_reason() {
        use volee_setup::roles::Role;
        let words = |w: &[&str]| w.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let proposal = proposal_of(&words(&[
            "--session",
            "codex-forever",
            "--role",
            "alone",
            "--harness",
            "codex",
            "--because",
            "no mission there",
            "--session",
            "shop-api",
            "--role",
            "worker",
            "--under",
            "shop",
        ]))
        .unwrap();
        assert_eq!(proposal.roles.len(), 2);
        assert_eq!(proposal.roles[0].role, Role::Alone);
        assert_eq!(proposal.roles[0].harness, "codex");
        assert_eq!(proposal.roles[0].note, "no mission there");
        assert_eq!(proposal.roles[1].under.as_deref(), Some("shop"));
        assert!(proposal_of(&words(&["--role", "worker"])).is_err());
        assert!(proposal_of(&words(&["--session", "a", "--role", "boss"])).is_err());
    }

    #[test]
    fn a_name_in_use_is_an_error_and_a_failing_exit_code() {
        let setup = Setup {
            busy: launch::Busy {
                missions: vec![("refunds".to_owned(), Vec::new())],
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
        let result = launch::plan(&request, &setup, "id", launch::Where::Background)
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

    #[test]
    fn a_proposal_is_the_whole_list_in_one_command() {
        let dir = tempfile::tempdir().unwrap();
        let (api, trial) = (dir.path().join("api"), dir.path().join("trial"));
        std::fs::create_dir_all(&api).unwrap();
        std::fs::create_dir_all(&trial).unwrap();
        let words =
            |parts: &[&str]| -> Vec<String> { parts.iter().map(ToString::to_string).collect() };
        let proposal = proposal_of(&words(&[
            "--project",
            api.to_str().unwrap(),
            "--because",
            "an API",
            "--ignore",
            trial.to_str().unwrap(),
            "--because",
            "a trial",
        ]))
        .unwrap();
        assert_eq!(proposal.projects.len(), 1);
        assert_eq!(proposal.projects[0].note, "an API");
        assert_eq!(proposal.ignore[0].path, trial);
        assert_eq!(proposal.ignore[0].note, "a trial");
        assert!(proposal_of(&words(&["--project", "relative"])).is_err());
        assert!(proposal_of(&words(&["--because", "x"])).is_err());
        assert!(proposal_of(&words(&["--wat"])).is_err());
    }

    #[test]
    fn what_a_dry_run_of_a_close_needs_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::rooted(dir.path().join("volee"));
        let reach = reach(&paths);
        assert_eq!(reach.socket, paths.socket);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
