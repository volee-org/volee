//! Multiplexer adapters: find the pane an agent runs in, and show it.
//!
//! An adapter only **locates, focuses and opens panes of its own**. It never
//! reads a screen and never types into an agent (volee observes, it does not
//! own terminals). The client runs it, with its own environment: the daemon
//! only says where an agent is (the web interface is the exception until it
//! is removed, ADR 0036).
//!
//! Programs are run with an argument list, never through a shell, and every
//! call has a timeout. Today there is one adapter, [`rex::Rex`].

pub mod exec;
pub mod rex;

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::path::{Path, PathBuf};

/// Environment variables: of the client, or of an agent's session.
pub type Vars = BTreeMap<String, String>;

/// Where an agent runs, as far as the daemon knows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Whereabouts {
    /// The agent's process id.
    pub pid: Option<u32>,
    /// The parent of the process that ran its `SessionStart` hook.
    pub parent_pid: Option<u32>,
    /// Its working directory.
    pub cwd: PathBuf,
    /// The pane variables its session sent.
    pub env: Vars,
}

/// One pane of a multiplexer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pane {
    /// The session that holds it.
    pub session: String,
    /// The session's name, for people.
    pub session_label: String,
    /// The window (a tab) that holds it.
    pub window: String,
    /// The pane itself.
    pub id: String,
}

/// How a pane was found, the most certain first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// The session said which pane it is in.
    Variable,
    /// The agent's process runs in it.
    Process,
    /// It is the only pane in the agent's directory: a guess.
    Directory,
}

/// A pane that was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The pane.
    pub pane: Pane,
    /// How sure that is.
    pub how: How,
}

/// What showing a pane achieved, to tell the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// It is in front of them.
    OnScreen,
    /// The pane is focused inside its session, which could not be brought
    /// forward; why.
    PaneOnly(String),
    /// Nothing shows it: the command that attaches.
    AttachWith(String),
}

/// Whether a command opened in a pane waits for Enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    /// Typed, not run: the person presses Enter.
    Typed,
    /// Run at once.
    Now,
}

/// Why an adapter could not do what was asked. Shown to the person as it is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MuxError {
    /// The multiplexer's program failed, timed out or answered nonsense.
    #[error("{0}")]
    Program(String),
    /// Several panes could be the agent's, and volee does not guess.
    #[error("several {0} terminals are in this directory")]
    Ambiguous(&'static str),
    /// The adapter cannot do this.
    #[error("{0} cannot do this yet")]
    Unsupported(&'static str),
}

/// A multiplexer volee can talk to.
pub trait Multiplexer: Send + Sync + Debug {
    /// A short name.
    fn name(&self) -> &'static str;
    /// Whether it can work now (the program is there and running).
    fn available(&self) -> bool;
    /// Whether a process with these variables runs inside it.
    fn current(&self, env: &Vars) -> bool;
    /// The pane of the agent at `whereabouts`, `None` when it is in none of
    /// this multiplexer's.
    fn locate(&self, whereabouts: &Whereabouts) -> Result<Option<Found>, MuxError>;
    /// Focuses a pane and brings it to the person.
    fn show(&self, pane: &Pane) -> Result<Shown, MuxError>;
    /// Runs `argv` in `cwd` in a new floating pane next to `near`.
    fn float(&self, near: &Pane, cwd: &Path, argv: &[String], run: Run) -> Result<Pane, MuxError> {
        let _ = (near, cwd, argv, run);
        Err(MuxError::Unsupported(self.name()))
    }
    /// Opens a tab named `name` in the session `group` and runs `argv` there.
    fn open_tab(
        &self,
        group: &str,
        name: &str,
        cwd: &Path,
        argv: &[String],
    ) -> Result<Pane, MuxError> {
        let _ = (group, name, cwd, argv);
        Err(MuxError::Unsupported(self.name()))
    }
}

/// The adapters this machine has, for a client with the variables `env`.
pub fn detect(home: &Path, env: &Vars) -> Vec<Box<dyn Multiplexer>> {
    let mut found: Vec<Box<dyn Multiplexer>> = Vec::new();
    if let Some(rex) = rex::Rex::detect(home, &|name| env.get(name).cloned()) {
        found.push(Box::new(rex));
    }
    found
}

/// The variables of this process.
pub fn process_env() -> Vars {
    std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
        .collect()
}
