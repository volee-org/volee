//! What the setup screens need from outside: looking at the machine and
//! writing what the person agreed to. The program that runs the interface
//! provides it, so that the screens write through the same code as the
//! command line (`setup --detect`, `agents setup`, `repos`).

use std::fmt;
use std::path::{Path, PathBuf};

use volee_setup::{Detection, Progress};

use crate::launch::Repo;
use crate::terminal::Attach;
use crate::theme::settings::Settings;

/// Whether volee is connected to one AI's own settings, at the level of the
/// account (`volee agents status`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentLink {
    /// The AI's stable name: `claude`.
    pub id: String,
    /// As people write it: `Claude Code`.
    pub name: String,
    /// Whether the connection is in place.
    pub connected: bool,
    /// The settings file of the account that holds the hooks.
    pub file: Option<PathBuf>,
}

/// The setup session, started.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Launched {
    /// What to tell the person.
    pub lines: Vec<String>,
    /// A session to open in volee's own terminal, started in Claude Code's
    /// background.
    pub attach: Option<Attach>,
}

/// The machine and volee's files. Every method may touch the disk or run a
/// program; only [`detect`](Self::detect) is slow enough to be run off the
/// interface's loop.
pub trait SetupHost: fmt::Debug + Send + Sync {
    /// Whether the setup has never been shown and there is no `config.lua`.
    fn first_run(&self) -> bool;

    /// Remembers that the setup was shown: it never opens by itself again.
    fn mark_seen(&self);

    /// Looks at the machine, read only.
    fn detect(&self) -> Detection;

    /// A light look at the setup session and the repositories listed, made
    /// again and again while the session works.
    fn follow(&self) -> Progress;

    /// The person's home directory, to write `~`.
    fn home(&self) -> PathBuf;

    /// Starts the AI session that registers the projects, in Claude Code's
    /// background, to open in volee. What to tell the person, or why there is none.
    fn open_claude(&self) -> Result<Launched, String>;

    /// `claude` where that session starts, to open in volee's own terminal: when the
    /// session did not start, Claude Code can ask there what it has to ask.
    fn ask_there(&self) -> Result<Attach, String> {
        Err("this build cannot open Claude Code".to_owned())
    }

    /// How the person calls this program.
    fn command(&self) -> &str;

    /// Whether volee is connected to each AI it can work with.
    fn agents_status(&self) -> Result<Vec<AgentLink>, String>;

    /// Connects volee to the AIs found; returns what to tell the person.
    fn agents_setup(&self) -> Result<String, String>;

    /// The settings file of an AI whose connection volee wrote in an earlier
    /// version and should write again, unless the person said no. Read only.
    fn connection_outdated(&self) -> Option<PathBuf> {
        None
    }

    /// Remembers that the person does not want the connection updated, so
    /// that it is not asked at each start.
    fn keep_connection(&self) {}

    /// Writes a `config.lua` for the person to fill when there is none; returns
    /// its path.
    fn write_config(&self) -> Result<PathBuf, String>;

    /// Asks the daemon to keep whether finished work is reviewed by itself, as
    /// the window of the settings does.
    fn write_review(&self, on: bool) -> Result<(), String>;

    /// Asks the daemon to keep what volee does of good practice by itself, for
    /// everything, as the window of the settings does (ADR 0079).
    fn write_practice(&self, position: volee_core::practice::Position) -> Result<(), String>;

    /// Asks the daemon to keep the language of the AI the person typed, as the
    /// window of the settings does, or, with no name, that they passed the
    /// question: the guess stays a guess and is not asked again (ADR 0091).
    fn write_language(&self, name: Option<&str>) -> Result<(), String>;

    /// Writes the theme chosen in volee's own `tui.json`.
    fn write_theme(&self, chosen: &Settings) -> Result<(), String>;

    /// Remembers in volee's own `tui.json` that lazygit is offered first by the
    /// diff.
    fn write_lazygit(&self) -> Result<(), String>;

    /// Lists the repository `path` is in, in `repos.json` unless it is listed
    /// already; returns what to tell the person.
    fn add_repository(&self, path: &Path) -> Result<String, String>;

    /// Tells the daemon to ignore the project at `path`, with why.
    fn ignore_project(&self, path: &Path, reason: &str) -> Result<String, String>;

    /// Forgets a repository of `repos.json`; returns what to tell the person.
    fn forget_repository(&self, name: &str) -> Result<String, String>;

    /// The repositories something can be launched in, as they are now.
    fn repositories(&self) -> Vec<Repo>;

    /// The main checkout of the repository the directory `path` is in.
    fn main_checkout(&self, path: &Path) -> Result<PathBuf, String>;

    /// Records the roles the person validated, one per session; returns what
    /// to tell the person.
    fn write_roles(&self, roles: &[super::RoleChoice]) -> Result<String, String> {
        let _ = roles;
        Err("this build cannot record roles".to_owned())
    }

    /// Starts the lead `name` in `dir`, in Claude Code's background, to open in
    /// volee.
    fn start_lead(&self, name: &str, dir: &Path, model: Option<&str>) -> Result<Launched, String> {
        let _ = (name, dir, model);
        Err("this build cannot start a lead".to_owned())
    }
}
