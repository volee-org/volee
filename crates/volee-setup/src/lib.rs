//! What volee finds on a machine: the coding AIs, the multiplexer, the
//! sessions already open and the repositories worth listing, seen by the marks
//! the AIs leave in them. It is read only, uses no AI and no network, and runs
//! only when someone asks: never on a timer, never from the daemon. Each fact
//! says how it was found.
//!
//! Everything comes from the environment in [`Input`], so that a test gives a
//! home and a `PATH` of its own.

pub mod agents;
pub mod ais;
pub mod hooks;
mod machine;
pub mod proposal;
pub mod reads;
mod repositories;
pub mod roles;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use volee_config::Config;
use volee_harness::claude::{MINIMUM_VERSION, SESSION_VARIABLES, parse_listing};
use volee_harness::{CommandRunner, Invocation, Version};
use volee_mux::Vars;

pub use ais::Ai;
pub use hooks::SettingsFile;
pub use machine::{Multiplexer, Tool};
pub use repositories::Repository;

/// How long each program may take to answer.
const TIMEOUT: Duration = Duration::from_secs(10);

/// What the detection reads.
#[derive(Debug)]
pub struct Input {
    /// The variables of the person's shell; `HOME` and `PATH` among them.
    pub env: Vars,
    /// Where volee was started.
    pub cwd: PathBuf,
    /// volee's `config.lua`, which may not exist.
    pub config_file: PathBuf,
    /// How the person calls volee.
    pub command: String,
    /// volee's state directory, where the hook port in use is remembered.
    /// Without it, the port of `config.lua` or the default is assumed.
    pub state_dir: Option<PathBuf>,
}

/// Everything found.
#[derive(Clone, Debug, Serialize)]
pub struct Detection {
    /// Claude Code.
    pub claude: Claude,
    /// Every coding AI seen on the machine, whether volee works with it or not.
    pub ais: Vec<Ai>,
    /// The multiplexers volee knows.
    pub multiplexers: Vec<Multiplexer>,
    /// `git`, `gh` and `delta`, and `lazygit` when it is there.
    pub tools: Vec<Tool>,
    /// The editors found.
    pub editors: Vec<Tool>,
    /// volee's configuration.
    pub configuration: Configuration,
    /// The person's `~/.claude/settings.json`.
    pub user_settings: SettingsFile,
    /// The sessions already open.
    pub sessions: Sessions,
    /// The repositories listed, then those seen.
    pub repositories: Vec<Repository>,
    /// The roles another tool's registry states for the sessions already
    /// open (rex-cockpit's `agents.json`, read only).
    pub roles: Vec<roles::RoleLine>,
    /// What could not be read.
    pub problems: Vec<String>,
}

/// Claude Code, as found.
#[derive(Clone, Debug, Serialize)]
pub struct Claude {
    /// The program asked for, `claude` unless configured otherwise.
    pub program: String,
    /// Its version; absent when it did not answer.
    pub version: Option<String>,
    /// Whether that version is one volee works with.
    pub supported: bool,
    /// The oldest one it works with.
    pub minimum: String,
    /// How the version was found, or why it was not.
    pub how: String,
    /// `permissions.defaultMode` of the person's settings.
    pub permission_mode: Option<String>,
}

/// volee's own files.
#[derive(Clone, Debug, Serialize)]
pub struct Configuration {
    /// `config.lua`.
    pub file: String,
    /// Whether it is there.
    pub exists: bool,
    /// The list volee owns beside it.
    pub repos_file: String,
    /// The port hooks are expected to post to.
    pub hook_port: u16,
    /// Why that port.
    pub hook_port_why: String,
}

/// The sessions Claude Code lists.
#[derive(Clone, Debug, Serialize)]
pub struct Sessions {
    /// The command they come from.
    pub how: String,
    /// Why there is no list.
    pub problem: Option<String>,
    /// The sessions.
    pub list: Vec<Session>,
}

/// One open session.
#[derive(Clone, Debug, Serialize)]
pub struct Session {
    /// Its identifier: the only thing that tells two sessions of one name apart.
    pub id: String,
    /// Its name, when it has one.
    pub name: Option<String>,
    /// Where it runs.
    pub directory: String,
    /// `working`, `waits for you`, `idle` or `ended`.
    pub status: &'static str,
    /// Whether volee's hooks reach it: `yes`, `no`, `another port` or `not a
    /// repository`.
    pub hooks: &'static str,
}

/// Puts the hook port actually in use in `config` and says why. The choice is
/// remembered in the state directory the first time (see
/// [`volee_config::hook_port`]).
fn hook_port_in_use(input: &Input, config: &mut Config, problems: &mut Vec<String>) -> String {
    let Some(state_dir) = &input.state_dir else {
        return "the default, or `hooks.port` of config.lua".to_owned();
    };
    match volee_config::hook_port::resolve(
        &config.hooks,
        state_dir,
        volee_config::hook_port::Asker::Client,
    ) {
        Ok(chosen) => {
            config.hooks.port = chosen.port;
            chosen.why()
        }
        Err(error) => {
            problems.push(error.to_string());
            "not found".to_owned()
        }
    }
}

/// Looks at the machine. Nothing is written.
pub fn detect(input: &Input, runner: &dyn CommandRunner) -> Detection {
    let home = PathBuf::from(input.env.get("HOME").cloned().unwrap_or_default());
    let mut problems = Vec::new();
    let mut config = Config::load(&input.config_file, &home).unwrap_or_else(|error| {
        problems.push(error.to_string());
        Config::default().with_added(&input.config_file, &home)
    });
    problems.extend(config.repos_warning.clone());
    let hook_port_why = hook_port_in_use(input, &mut config, &mut problems);

    let user_settings = if home.as_os_str().is_empty() {
        SettingsFile::default()
    } else {
        hooks::read(&home.join(".claude/settings.json"))
    };
    if let Some(problem) = &user_settings.problem {
        problems.push(format!("{} {problem}: skipped", user_settings.file));
    }

    let program = volee_mux::find_program(&config.claude.command, &input.env).or_else(|| {
        let path = PathBuf::from(&config.claude.command);
        (path.is_absolute() && path.is_file()).then_some(path)
    });
    let claude = claude(input, &config, program.as_deref(), &user_settings, runner);
    let listing = sessions(input, program.as_deref(), runner);

    let found = repositories::find(
        input,
        &home,
        &config,
        &listing.list,
        &user_settings,
        &mut problems,
    );

    let ais = ais::list(&input.env, &claude, &found.repositories, &found.history);

    let roles = roles_of(input, &home, &found.sessions);

    Detection {
        claude,
        ais,
        multiplexers: machine::multiplexers(&input.env, &home),
        tools: machine::tools(&input.env, runner),
        editors: machine::editors(&input.env, &config),
        configuration: Configuration {
            file: input.config_file.display().to_string(),
            exists: input.config_file.is_file(),
            repos_file: volee_config::repos_file(&input.config_file)
                .display()
                .to_string(),
            hook_port: config.hooks.port,
            hook_port_why,
        },
        user_settings,
        sessions: Sessions {
            how: listing.how,
            problem: listing.problem,
            list: found.sessions,
        },
        repositories: found.repositories,
        roles,
        problems,
    }
}

/// How a session the setup opened is doing, and what is listed so far.
#[derive(Clone, Debug, Serialize)]
pub struct Progress {
    /// The status of the session with that name (`working`, `waits for you`,
    /// `idle` or `ended`); `None` when Claude Code does not list one.
    pub session: Option<&'static str>,
    /// The repositories listed in `config.lua` and `repos.json`.
    pub listed: Vec<(String, PathBuf)>,
    /// What the AI proposed, when it did.
    pub proposal: Option<proposal::Proposal>,
}

/// A light look, made again and again while the setup session works: only
/// the session called `session` and the list of repositories are read.
pub fn follow(input: &Input, session: &str, runner: &dyn CommandRunner) -> Progress {
    let home = PathBuf::from(input.env.get("HOME").cloned().unwrap_or_default());
    let config = Config::load(&input.config_file, &home).unwrap_or_default();
    let program = volee_mux::find_program(&config.claude.command, &input.env).or_else(|| {
        let path = PathBuf::from(&config.claude.command);
        (path.is_absolute() && path.is_file()).then_some(path)
    });
    let listing = sessions(input, program.as_deref(), runner);
    let session = listing
        .list
        .iter()
        .rev()
        .find(|listed| listed.name.as_deref() == Some(session))
        .map(|listed| listed.status);
    let mut listed: Vec<(String, PathBuf)> = config
        .repos
        .iter()
        .map(|(name, repo)| (name.clone(), repo.path.clone()))
        .collect();
    listed.sort();
    let proposal = input.state_dir.as_deref().and_then(proposal::read);
    Progress {
        session,
        listed,
        proposal,
    }
}

fn claude(
    input: &Input,
    config: &Config,
    program: Option<&Path>,
    user: &SettingsFile,
    runner: &dyn CommandRunner,
) -> Claude {
    let name = config.claude.command.clone();
    let asked = format!("`{name} --version`");
    let (version, how) = match program {
        None => (None, format!("{name} is not on the PATH")),
        Some(program) => match machine::first_line(
            runner,
            &machine::invocation(&input.env, program).arg("--version"),
        )
        .and_then(|line| Version::find_in(&line))
        {
            Some(version) => (Some(version), asked),
            None => (None, format!("{asked} gave no version")),
        },
    };
    Claude {
        program: name,
        supported: version.is_some_and(|version| version >= MINIMUM_VERSION),
        version: version.map(|version| version.to_string()),
        minimum: MINIMUM_VERSION.to_string(),
        how,
        permission_mode: user.permission_mode.clone(),
    }
}

/// An open session before its hooks are looked at.
pub(crate) struct Listed {
    pub(crate) id: String,
    pub(crate) name: Option<String>,
    pub(crate) directory: PathBuf,
    pub(crate) status: &'static str,
}

struct Listing {
    how: String,
    problem: Option<String>,
    list: Vec<Listed>,
}

fn sessions(input: &Input, program: Option<&Path>, runner: &dyn CommandRunner) -> Listing {
    let mut listing = Listing {
        how: "`claude agents --json`".to_owned(),
        problem: None,
        list: Vec::new(),
    };
    let Some(program) = program else {
        listing.problem = Some("Claude Code was not found".to_owned());
        return listing;
    };
    let invocation: Invocation = machine::invocation(&input.env, program)
        .args(["agents", "--json"])
        .env_remove(SESSION_VARIABLES.iter().copied())
        .cwd("/");
    let parsed = match runner.run(&invocation) {
        Ok(output) if output.is_success() => {
            parse_listing(&output.stdout).map_err(|error| error.to_string())
        }
        Ok(_) => Err("the command failed".to_owned()),
        Err(error) => Err(error.to_string()),
    };
    match parsed {
        Ok(parsed) => {
            listing.list = parsed
                .sessions
                .into_iter()
                .map(|session| Listed {
                    id: session.key.id.clone(),
                    status: machine::status(&session.state),
                    name: session.name,
                    directory: session.cwd,
                })
                .collect();
        }
        Err(problem) => listing.problem = Some(problem),
    }
    listing
}

/// The roles of the sessions open: the registry's first (by identifier), then
/// the setup AI's, and a doubt for each session whose name others share.
fn roles_of(input: &Input, home: &Path, sessions: &[Session]) -> Vec<roles::RoleLine> {
    let listed: Vec<roles::Listed<'_>> = sessions
        .iter()
        .map(|s| (s.id.as_str(), s.name.as_deref()))
        .collect();
    // What the person linked comes first and is never replaced.
    let mut lines = input
        .state_dir
        .as_deref()
        .map(|dir| roles::linked_by_the_person(dir, &listed))
        .unwrap_or_default();
    let known =
        |lines: &[roles::RoleLine], id: &str| lines.iter().any(|l| l.id.as_deref() == Some(id));
    for line in roles::registry_path(&input.env, home)
        .map(|registry| roles::from_registry(&registry, &listed))
        .unwrap_or_default()
    {
        if !known(&lines, line.id.as_deref().unwrap_or_default()) {
            lines.push(line);
        }
    }
    if let Some(proposal) = input.state_dir.as_deref().and_then(proposal::read) {
        for line in proposal.roles {
            // An identifier (or its start), else a name that is unique.
            let Some((id, name)) = roles::resolve(&line.session, &listed) else {
                continue;
            };
            if !known(&lines, id) {
                lines.push(roles::RoleLine {
                    session: name.map_or_else(|| id.to_owned(), str::to_owned),
                    id: Some(id.to_owned()),
                    source: roles::Source::Ai,
                    unsure: false,
                    ..line
                });
            }
        }
    }
    for (id, name) in &listed {
        let Some(name) = name else { continue };
        let same = listed.iter().filter(|s| s.1 == Some(name)).count();
        if same > 1 && !known(&lines, id) {
            lines.push(roles::RoleLine {
                session: (*name).to_owned(),
                id: Some((*id).to_owned()),
                unsure: true,
                harness: "claude".to_owned(),
                role: roles::Role::Alone,
                under: None,
                source: roles::Source::Ai,
                note: format!("{same} sessions are named {name}"),
            });
        }
    }
    lines
}
