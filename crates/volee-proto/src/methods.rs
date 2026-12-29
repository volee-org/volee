//! Every method of the protocol, with its parameters and result.
//!
//! A method is a type implementing [`Method`]; clients call
//! [`Client::call::<M>`](crate::client::Client::call) and get a typed result.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use volee_core::harness::HarnessKind;
use volee_core::time::Timestamp;

/// A protocol method.
pub trait Method {
    /// The method name on the wire.
    const NAME: &'static str;
    /// Its parameters.
    type Params: Serialize + DeserializeOwned + Send + 'static;
    /// Its result.
    type Output: Serialize + DeserializeOwned + Send + 'static;
}

macro_rules! method {
    ($(#[$meta:meta])* $name:ident, $wire:literal, $params:ty, $output:ty) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy)]
        pub struct $name;

        impl Method for $name {
            const NAME: &'static str = $wire;
            type Params = $params;
            type Output = $output;
        }
    };
}

/// No parameters or no result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Empty {}

// ---- daemon ---------------------------------------------------------------

/// Parameters of [`Status`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusParams {
    /// The protocol version the client speaks.
    pub protocol: u32,
}

/// What the daemon knows about a harness on this machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessStatus {
    /// The harness.
    pub kind: HarnessKind,
    /// Whether volee can use it.
    pub available: bool,
    /// Its version, when known.
    pub version: Option<String>,
    /// Why it is unavailable, or a note.
    pub detail: Option<String>,
}

/// What the daemon knows about the forge client it asks for pull requests,
/// such as the GitHub CLI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgeStatus {
    /// The program, such as `gh`.
    pub program: String,
    /// Whether volee can use it: installed and signed in.
    pub available: bool,
    /// Its version, when known.
    pub version: Option<String>,
    /// Why it is unavailable, or a note.
    pub detail: Option<String>,
}

/// The result of [`Status`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusInfo {
    /// The daemon's volee version.
    pub version: String,
    /// The daemon's protocol version.
    pub protocol: u32,
    /// The daemon's process id.
    pub pid: u32,
    /// When the daemon started.
    pub started_at: Timestamp,
    /// Harnesses found on this machine.
    pub harnesses: Vec<HarnessStatus>,
    /// The forge client for pull requests; `None` when the daemon has none,
    /// or has not checked it yet.
    #[serde(default)]
    pub forge: Option<ForgeStatus>,
    /// Why the daemon does not use `config.lua`, when it did not load as the
    /// daemon started: the defaults apply, but no history is erased.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_unread: Option<String>,
}

method!(
    /// Daemon version, health and counters. Also checks protocol versions.
    Status,
    "daemon.status",
    StatusParams,
    StatusInfo
);

method!(
    /// Asks the daemon to stop after answering.
    Shutdown,
    "daemon.shutdown",
    Empty,
    Empty
);

// ---- agents view ----------------------------------------------------------

/// Parameters of [`ViewAgents`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewParams {
    /// How old the daemon's last reading may be, in milliseconds, before it
    /// reads again; 2 seconds when absent, 0 to always read again.
    #[serde(default)]
    pub max_age_ms: Option<u64>,
}

/// What the daemon knows of Claude Code's sessions now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentsView {
    /// When the sessions were last listed successfully; `None` when never.
    pub updated_at: Option<Timestamp>,
    /// Why the last listing failed, when it did: `agents` is then the one
    /// before, possibly stale.
    #[serde(default)]
    pub error: Option<String>,
    /// The sessions, the ones that need a person first.
    pub agents: Vec<AgentCard>,
}

/// One Claude Code session, with what hooks and git say about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentCard {
    /// The Claude Code session id: what hook events are joined on.
    pub session_id: String,
    /// The session's name, when it has one.
    pub name: Option<String>,
    /// Whether it runs in Claude Code's background supervisor rather than a
    /// terminal.
    pub background: bool,
    /// What `claude attach` and `claude stop` call it, for a session of the
    /// background: after a `/clear` there, no longer the start of its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    /// Whether its process is alive.
    pub alive: bool,
    /// Its process id, when the listing gives one.
    pub pid: Option<u32>,
    /// Its working directory.
    pub cwd: std::path::PathBuf,
    /// When it started, when known.
    pub started_at: Option<Timestamp>,
    /// What it does now, as Claude Code reports it.
    pub state: volee_core::state::AgentState,
    /// What it waits for, in Claude Code's words, when it waits.
    pub waiting_for: Option<String>,
    /// What it waits for from the person while `state` says that it rests or
    /// ended (ADR 0065): a question whose hold ended, or its own words. `declared`
    /// is false when volee only guesses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for_person: Option<crate::ui::WaitsForPerson>,
    /// The question its turn ended with, while the agent above it has it first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks_above: Option<crate::ui::AsksAbove>,
    /// When its turn was cut after the person told it something, and it did not go on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interrupted: Option<i64>,
    /// The repository it works in, when its directory is in one.
    pub repo: Option<RepoFacts>,
    /// What git says of its branch, when it has one.
    pub git: Option<GitFacts>,
    /// Why git could not be read, when it could not: `repo` and `git` are then what
    /// it said last, and nothing acts on them.
    #[serde(default)]
    pub git_error: Option<String>,
    /// Since when git does not say what its work is, or a part of it: another
    /// repository of its mission may be the silent one (ADR 0083).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_silence: Option<crate::reread::GitSilence>,
    /// What its hook events say.
    pub hooks: HookFacts,
    /// Whether it stopped and left commits its base branch does not have
    /// (`volee_core::finished::is_finished_work`).
    pub finished_work: bool,
}

/// Where an agent works.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoFacts {
    /// The repository's display name.
    pub name: String,
    /// Its main checkout.
    pub root: std::path::PathBuf,
    /// The linked worktree the agent works in; `None` in the main checkout.
    pub worktree: Option<std::path::PathBuf>,
    /// The checked-out branch; `None` when `HEAD` is detached.
    pub branch: Option<String>,
    /// The branch the work goes into: the one the agent's branch was
    /// created from when that can be known, else the default branch.
    pub base: Option<String>,
    /// How `base` is known: `upstream`, `reflog`, `nearest` or `default`
    /// (a guess, the weakest).
    #[serde(default)]
    pub base_source: Option<String>,
}

/// What git says of an agent's branch against its base.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitFacts {
    /// Commits the branch has and its base does not.
    pub ahead: u32,
    /// Of those, the ones whose change is not already in the base as a patch.
    pub unique: u32,
    /// Commits the base has and the branch does not.
    pub behind: u32,
    /// Uncommitted changes in the worktree.
    pub dirty: bool,
    /// The branch is merged into its base, as far as git can tell.
    pub merged: bool,
    /// The commit that was merged, abbreviated, while the branch still
    /// points at it. Absent for a branch that moved since, or that was made
    /// again under the same name.
    #[serde(default)]
    pub merged_commit: Option<String>,
    /// The branch it went into, when that is not its base: released into the
    /// default branch from an old release branch.
    #[serde(default)]
    pub merged_into: Option<String>,
    /// Files and lines changed against the merge base.
    pub diff: volee_core::delivery::DiffStat,
    /// Whether the branch reached its remote.
    pub push: volee_core::delivery::PushState,
    /// How the merge is known when `merged`: `history` (the branch's last
    /// tip is part of the base), `pull-request` (the forge says its pull
    /// request was merged) or `proof` (for an ended agent: the base has its
    /// work, which went in through another branch).
    #[serde(default)]
    pub merge_source: Option<String>,
    /// Why a squash merge cannot be told from here, when the branch has
    /// commits the base lacks and the forge could not be asked: no GitHub
    /// remote, `gh` missing or signed out, or an error. `None` when it was
    /// told, or there is nothing to tell.
    #[serde(default)]
    pub merge_unknown: Option<String>,
    /// The branch's pull request, when the forge was asked and found one.
    #[serde(default)]
    pub pull_request: Option<PullRequestFacts>,
    /// Of an ended agent whose work nothing proves: the branch that has every
    /// commit of it, or a copy of each (ADR 0058). Deduced, and no proof.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_by: Option<String>,
    /// Of the same: how many of its lines the default branch has, in percent.
    /// A hint, and no proof.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines_landed: Option<u8>,
}

/// A pull request, as the forge says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequestFacts {
    /// Its number.
    pub number: u64,
    /// Its web address.
    pub url: String,
    /// Its state.
    pub state: volee_core::delivery::PrState,
}

/// What an agent's hook events say.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookFacts {
    /// How many events the daemon stored for the session.
    pub events: u64,
    /// The newest event's name.
    pub last_event: Option<String>,
    /// When it arrived, in milliseconds since the Unix epoch.
    pub last_event_at: Option<i64>,
    /// When the agent last did something and when it last stopped.
    pub activity: volee_core::finished::Activity,
}

method!(
    /// The agents the daemon sees (`claude agents --json`), joined to their
    /// hook events and to git.
    ViewAgents,
    "agents.view",
    ViewParams,
    AgentsView
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn method_names_are_unique_and_namespaced() {
        let names = [Status::NAME, Shutdown::NAME, ViewAgents::NAME];
        let mut sorted = names.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
        assert!(names.iter().all(|name| name.contains('.')));
    }
}
