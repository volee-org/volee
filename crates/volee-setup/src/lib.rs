//! What volee finds on a machine: Claude Code, the multiplexer, the sessions
//! already open, the repositories worth listing and the hooks already in
//! place. It is read only, uses no AI and no network, and runs only when
//! someone asks: never on a timer, never from the daemon. Each fact says how
//! it was found.
//!
//! Everything comes from the environment in [`Input`], so that a test gives a
//! home and a `PATH` of its own.

pub mod agents;
pub mod hooks;
mod machine;
mod repositories;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use volee_config::Config;
use volee_harness::claude::{MINIMUM_VERSION, SESSION_VARIABLES, parse_listing};
use volee_harness::{CommandRunner, Invocation, Version};
use volee_mux::Vars;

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
    /// Repositories the person typed the path of.
    pub typed: Vec<PathBuf>,
    /// volee's state directory, where the hook port in use is remembered.
    /// Without it, the port of `config.lua` or the default is assumed.
    pub state_dir: Option<PathBuf>,
}

/// Everything found.
#[derive(Clone, Debug, Serialize)]
pub struct Detection {
    /// Claude Code.
    pub claude: Claude,
    /// The multiplexers volee knows.
    pub multiplexers: Vec<Multiplexer>,
    /// `git`, `gh` and `delta`.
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

    Detection {
        claude,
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
        problems,
    }
}

fn claude(
    input: &Input,
    config: &Config,
    program: Option<&std::path::Path>,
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
    pub(crate) name: Option<String>,
    pub(crate) directory: PathBuf,
    pub(crate) status: &'static str,
}

struct Listing {
    how: String,
    problem: Option<String>,
    list: Vec<Listed>,
}

fn sessions(
    input: &Input,
    program: Option<&std::path::Path>,
    runner: &dyn CommandRunner,
) -> Listing {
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
