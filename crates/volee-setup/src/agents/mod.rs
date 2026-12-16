//! Agents' hooks at account level (ADR 0022): `volee agents setup|status|remove`.
//!
//! For each agent found, volee adds its own hook entries to the agent's
//! settings file, the account's by default, and touches nothing else in it.
//! A hook is a command, `<volee> hook <Event>`, that finds the daemon of its
//! home by itself: no port and no token are written in the agent's files.
//! Running it again changes nothing, and `remove` takes out volee's entries
//! only.
//!
//! There is one module per agent. Only Claude Code is wired in this version:
//! Codex and OpenCode are said found or not, and `unsupported`.
//!
//! Nothing here reads the real home on its own: every function takes the
//! [`Env`] it works in, so that a test gives a home of its own.

mod claude;

pub use claude::EVENTS as CLAUDE_EVENTS;

use std::path::{Path, PathBuf};

use serde::Serialize;
use volee_mux::Vars;

/// An agent volee knows by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    /// Claude Code, the one wired in.
    Claude,
    /// Codex CLI: found, not wired yet.
    Codex,
    /// OpenCode: found, not wired yet.
    OpenCode,
}

impl Agent {
    /// Every agent, in the order they are listed.
    pub const ALL: [Self; 3] = [Self::Claude, Self::Codex, Self::OpenCode];

    /// The name the person types: `claude`, `codex`, `opencode`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::OpenCode => "opencode",
        }
    }

    /// The agent called `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|agent| agent.name() == name)
    }

    /// Whether this version of volee writes the agent's hooks.
    #[must_use]
    pub const fn supported(self) -> bool {
        matches!(self, Self::Claude)
    }

    /// The directory the agent keeps its account settings in, under the home.
    fn directory(self) -> &'static str {
        match self {
            Self::Claude => ".claude",
            Self::Codex => ".codex",
            Self::OpenCode => ".config/opencode",
        }
    }
}

/// What the functions read of the machine.
#[derive(Clone, Debug)]
pub struct Env {
    /// The person's home.
    pub home: PathBuf,
    /// The person's variables: `PATH` to find the agents, and Claude Code's
    /// `CLAUDE_CONFIG_DIR` when it moves its directory.
    pub vars: Vars,
}

/// Whose settings: the account's, or one project's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The agent's account file (`~/.claude/settings.json`).
    Account,
    /// The `.claude/settings.local.json` of this checkout, which must be the
    /// repository's main checkout: Claude Code reads that one, not the work
    /// tree's.
    Project(PathBuf),
}

/// What a hook entry is made of: who to call, and for how long to wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wiring {
    /// The absolute path of the volee binary: never `volee` from the `PATH`,
    /// which may be another version.
    pub program: PathBuf,
    /// The state directory to give the command, when the daemon of this home
    /// is not the one a bare environment finds.
    pub state_dir: Option<PathBuf>,
    /// The port of the earlier `http` hooks of this home's daemon. Such
    /// entries are replaced by `setup` and taken out by `remove`; those of
    /// another port are another volee's and are left alone.
    pub legacy_port: Option<u16>,
    /// Seconds Claude Code waits for a permission request to be decided.
    pub permission_timeout: u64,
    /// Seconds it waits for a question to be handed back.
    pub question_timeout: u64,
}

/// What the hooks of one agent are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Hooks {
    /// Every entry volee writes is there, as it would write it.
    Current,
    /// None of volee's is there.
    Missing,
    /// Some are, or they are not as volee would write them now: the binary or
    /// the timeout changed, or an earlier format is left. `setup` repairs it.
    Outdated,
    /// This version does not wire this agent.
    Unsupported,
    /// The file cannot be read or is not JSON: nothing is written to it.
    Unreadable(String),
}

/// What `status` says of one agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    /// The agent.
    pub agent: Agent,
    /// Whether it was found.
    pub found: bool,
    /// How: the program on the `PATH`, or its directory in the home.
    pub found_how: String,
    /// The settings file the hooks go in.
    pub file: Option<PathBuf>,
    /// The state of the hooks.
    pub hooks: Hooks,
    /// Entries of the earlier format (`http`) that volee owns here.
    pub earlier: usize,
    /// Entries another volee wrote (another binary or another home): left
    /// alone.
    pub other_volee: usize,
    /// Entries that are not volee's, left alone.
    pub others: usize,
}

/// What a `setup` or a `remove` did, or would do with `dry_run`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Outcome {
    /// The agent.
    pub agent: Agent,
    /// The settings file.
    pub file: Option<PathBuf>,
    /// What happened.
    pub change: Change,
    /// Entries another volee wrote, left alone.
    pub other_volee: usize,
    /// Whether the file did not exist before (and was written now).
    pub created_file: bool,
    /// Whether the file's directory did not exist before.
    pub created_directory: bool,
    /// After a removal, whether the file holds nothing else.
    pub now_empty: bool,
}

/// How a file changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "count", rename_all = "lowercase")]
pub enum Change {
    /// The file was already as asked: not written.
    Nothing,
    /// Entries added, replaced or migrated from the earlier format.
    Wrote(usize),
    /// Entries taken out.
    Removed(usize),
    /// Not done, and why. The file is untouched.
    Skipped(String),
    /// This version does not wire the agent.
    Unsupported,
    /// The agent was not found: nothing was written for it.
    NotFound,
}

/// The state of every agent, or of `only`.
#[must_use]
pub fn status(env: &Env, scope: &Scope, wiring: &Wiring, only: Option<Agent>) -> Vec<Report> {
    chosen(only)
        .map(|agent| match agent {
            Agent::Claude => claude::status(env, scope, wiring),
            other => unwired(env, other),
        })
        .collect()
}

/// Claude Code's settings file as `setup` would leave it, for a person to read
/// before agreeing.
///
/// # Errors
///
/// When the file cannot be read or is not a JSON object.
pub fn preview(env: &Env, scope: &Scope, wiring: &Wiring) -> Result<String, String> {
    claude::preview(env, scope, wiring)
}

/// The settings file of Claude Code for `scope`.
#[must_use]
pub fn claude_file(env: &Env, scope: &Scope) -> PathBuf {
    claude::file(env, scope)
}

/// A settings document that holds only volee's hooks, for `claude --settings`:
/// the sessions volee launches get the same entries, so that Claude Code,
/// which runs one handler once however many files name it, hears each event
/// once even when the account's file has them too.
#[must_use]
pub fn claude_launch_settings(wiring: &Wiring) -> serde_json::Value {
    claude::launch_settings(wiring)
}

/// Adds volee's entries to the settings of every agent found (or of `only`,
/// even if not found), and nothing else. With `dry_run`, writes nothing and says
/// what it would do.
#[must_use]
pub fn setup(
    env: &Env,
    scope: &Scope,
    wiring: &Wiring,
    only: Option<Agent>,
    dry_run: bool,
) -> Vec<Outcome> {
    act(env, scope, wiring, only, dry_run, Op::Setup)
}

/// Takes out of the settings of `scope` only the earlier `http` entries of this
/// daemon (those of its port), keeping every other entry, volee's commands
/// included: for a project file left behind when the account's hooks arrived,
/// which would make each event arrive twice.
#[must_use]
pub fn drop_earlier(env: &Env, scope: &Scope, wiring: &Wiring, dry_run: bool) -> Outcome {
    claude::drop_earlier(env, scope, wiring, dry_run)
}

/// Takes volee's entries out of the settings of every agent (found or not, the
/// file may remain from before), and nothing else.
#[must_use]
pub fn remove(
    env: &Env,
    scope: &Scope,
    wiring: &Wiring,
    only: Option<Agent>,
    dry_run: bool,
) -> Vec<Outcome> {
    act(env, scope, wiring, only, dry_run, Op::Remove)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Setup,
    Remove,
}

fn act(
    env: &Env,
    scope: &Scope,
    wiring: &Wiring,
    only: Option<Agent>,
    dry_run: bool,
    op: Op,
) -> Vec<Outcome> {
    chosen(only)
        .map(|agent| match agent {
            Agent::Claude => {
                let report = claude::status(env, scope, wiring);
                // An agent that is not there gets nothing, unless it was asked
                // for by name or something of volee's may remain in its file.
                if !report.found && only.is_none() && op == Op::Setup {
                    return Outcome::bare(agent, report.file, Change::NotFound);
                }
                match op {
                    Op::Setup => claude::setup(env, scope, wiring, dry_run),
                    Op::Remove => claude::remove(env, scope, wiring, dry_run),
                }
            }
            other => Outcome::bare(other, None, Change::Unsupported),
        })
        .collect()
}

fn chosen(only: Option<Agent>) -> impl Iterator<Item = Agent> {
    Agent::ALL
        .into_iter()
        .filter(move |agent| only.is_none_or(|only| only == *agent))
}

fn unwired(env: &Env, agent: Agent) -> Report {
    let (found, found_how) = found(env, agent);
    Report {
        agent,
        found,
        found_how,
        file: None,
        hooks: Hooks::Unsupported,
        earlier: 0,
        other_volee: 0,
        others: 0,
    }
}

/// Whether the agent is on the machine, and how it was seen.
fn found(env: &Env, agent: Agent) -> (bool, String) {
    if let Some(program) = volee_mux::find_program(agent.name(), &env.vars) {
        return (true, format!("{} on the PATH", program.display()));
    }
    let directory = env.home.join(agent.directory());
    if directory.is_dir() {
        return (true, format!("{} exists", directory.display()));
    }
    (false, format!("no `{}` on the PATH", agent.name()))
}

impl Outcome {
    fn bare(agent: Agent, file: Option<PathBuf>, change: Change) -> Self {
        Self {
            agent,
            file,
            change,
            other_volee: 0,
            created_file: false,
            created_directory: false,
            now_empty: false,
        }
    }
}

/// Where a file really is: through a symbolic link (dotfiles managed with
/// Stow), so that writing replaces the file and not the link.
fn real_path(file: &Path) -> PathBuf {
    std::fs::canonicalize(file).unwrap_or_else(|_| file.to_owned())
}

#[cfg(test)]
mod tests;
