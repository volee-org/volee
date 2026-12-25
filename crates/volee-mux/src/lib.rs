//! Multiplexer adapters: find the pane an agent runs in, and show it.
//!
//! An adapter only **locates, focuses and opens panes of its own**. It never
//! reads a screen and never types into an agent (volee observes, it does not
//! own terminals). The live view does both, only while it is open: that is
//! `volee-live` (ADR 0017), which an adapter only tells how to connect. The client runs it, with its own environment: the daemon
//! only says where an agent is.
//!
//! Programs are run with an argument list, never through a shell, and every
//! call has a timeout. The adapters are [`tmux::Tmux`], [`herdr::Herdr`],
//! [`tuios::Tuios`] and [`rex::Rex`]. They also open panes and tabs of their own (launching agents,
//! proposing a command), and close nothing they did not open.

pub mod exec;
pub mod herdr;
mod owned;
pub mod process;
pub mod programs;
pub mod rex;
pub mod shell;
pub mod tmux;
pub mod tuios;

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
    /// The server that holds it, when a multiplexer has several: its socket.
    /// Empty for the default one.
    pub server: String,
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

/// How to talk to a multiplexer's server, for the live view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Endpoint {
    /// Rex's API, on its Unix socket.
    Rex {
        /// The socket file.
        socket: PathBuf,
    },
    /// A tmux server, through its control mode.
    Tmux {
        /// The `tmux` program.
        program: PathBuf,
        /// The server's socket; empty for the default one.
        socket: String,
    },
    /// A multiplexer whose own command shows one pane in a terminal: volee
    /// runs it on a terminal of its own, while the view is open (tuios,
    /// herdr).
    Viewer {
        /// The command, then its arguments.
        argv: Vec<String>,
        /// Variables it needs, on top of the client's.
        env: Vec<(String, String)>,
        /// Variables of the client it must not get.
        unset: Vec<String>,
        /// A process on the pane's terminal: its shell, or its program.
        process: u32,
    },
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
    /// Runs `argv` in `cwd` in a new floating pane next to `near`. A
    /// [`Run::Typed`] command does not take the keyboard: it may open at any
    /// moment, and the Enter of somebody typing elsewhere would run it. A
    /// [`Run::Now`] one was just asked for, and gets the focus.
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
    /// The command that attaches a terminal to the session of `pane`, when
    /// running it in another pane brings it to the person.
    fn attach_argv(&self, pane: &Pane) -> Option<Vec<String>> {
        let _ = pane;
        None
    }
    /// How the live view reaches the server of `pane`; `None` when this
    /// multiplexer has no live view.
    fn endpoint(&self, pane: &Pane) -> Option<Endpoint> {
        let _ = pane;
        None
    }
    /// Whether a client with these variables is on the server that holds
    /// `pane`, so that showing the pane brings it in front of that client.
    fn serves(&self, pane: &Pane, env: &Vars) -> bool {
        let _ = pane;
        self.current(env)
    }
    /// Whether the pane is still there.
    fn exists(&self, pane: &Pane) -> Result<bool, MuxError> {
        let _ = pane;
        Err(MuxError::Unsupported(self.name()))
    }
    /// The program `pane` was started with, which tells it from another pane
    /// that took its id after the multiplexer started again. `None`: unknown.
    fn process(&self, pane: &Pane) -> Option<u32> {
        let _ = pane;
        None
    }
    /// Closes a pane this adapter opened itself; any other is refused.
    fn close(&self, pane: &Pane) -> Result<(), MuxError> {
        let _ = pane;
        Err(MuxError::Unsupported(self.name()))
    }
}

/// The adapters this machine has, for a client with the variables `env`. The
/// order is from the innermost likely multiplexer to the outermost: a tmux or
/// a herdr keeps the variables of the tuios it runs in, tuios clears theirs,
/// and Rex is the terminal.
pub fn detect(home: &Path, env: &Vars) -> Vec<Box<dyn Multiplexer>> {
    let mut found: Vec<Box<dyn Multiplexer>> = Vec::new();
    if let Some(tmux) = tmux::Tmux::detect(env) {
        found.push(Box::new(tmux));
    }
    if let Some(herdr) = herdr::Herdr::detect(home, env) {
        found.push(Box::new(herdr));
    }
    if let Some(tuios) = tuios::Tuios::detect(env) {
        found.push(Box::new(tuios));
    }
    if let Some(rex) = rex::Rex::detect(home, &|name| env.get(name).cloned()) {
        found.push(Box::new(rex));
    }
    found
}

/// Looks for the pane of an agent in every adapter and keeps the surest: one
/// found by variable or process beats a guess by directory, and among equals
/// the first adapter wins. Failures are returned beside it.
pub fn locate<'a>(
    adapters: &'a [Box<dyn Multiplexer>],
    whereabouts: &Whereabouts,
) -> (Option<(&'a dyn Multiplexer, Found)>, Vec<MuxError>) {
    let mut guess = None;
    let mut failures = Vec::new();
    for adapter in adapters.iter().filter(|a| a.available()) {
        match adapter.locate(whereabouts) {
            Ok(Some(found)) if found.how != How::Directory => {
                return (Some((adapter.as_ref(), found)), failures);
            }
            Ok(Some(found)) => {
                if guess.is_none() {
                    guess = Some((adapter.as_ref(), found));
                }
            }
            Ok(None) => {}
            Err(error) => failures.push(error),
        }
    }
    (guess, failures)
}

/// The adapter of the multiplexer a client with `env` sits in, the innermost.
pub fn current<'a>(
    adapters: &'a [Box<dyn Multiplexer>],
    env: &Vars,
) -> Option<&'a dyn Multiplexer> {
    adapters
        .iter()
        .find(|adapter| adapter.current(env) && adapter.available())
        .map(AsRef::as_ref)
}

/// Whether "view in Rex" or "view in tmux" applies: the pane was found for
/// sure, and the client with `env` sits innermost in that same multiplexer
/// and server.
pub fn reachable(
    adapters: &[Box<dyn Multiplexer>],
    env: &Vars,
    owner: &dyn Multiplexer,
    found: &Found,
) -> bool {
    found.how != How::Directory
        && current(adapters, env)
            .is_some_and(|here| here.name() == owner.name() && owner.serves(&found.pane, env))
}

/// `name` as an executable file on the `PATH` of `env`.
pub fn find_program(name: &str, env: &Vars) -> Option<PathBuf> {
    std::env::split_paths(env.get("PATH")?)
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
}

/// The variables of this process.
pub fn process_env() -> Vars {
    std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
        .collect()
}
