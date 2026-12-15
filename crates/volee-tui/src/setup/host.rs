//! What the setup screens need from outside: looking at the machine and
//! writing what the person agreed to. The program that runs the interface
//! provides it, so that the screens write through the same code as the
//! command line (`setup --detect`, `doctor --project`, `repos`).

use std::fmt;
use std::path::{Path, PathBuf};

use volee_setup::Detection;

use crate::launch::Repo;
use crate::theme::settings::Settings;

/// The machine and volee's files. Every method may touch the disk or run a
/// program; only [`detect`](Self::detect) is slow enough to be run off the
/// interface's loop.
pub trait SetupHost: fmt::Debug + Send + Sync {
    /// Whether the setup has never been shown and there is no `config.lua`.
    fn first_run(&self) -> bool;

    /// Remembers that the setup was shown: it never opens by itself again.
    fn mark_seen(&self);

    /// Looks at the machine, read only. `typed` are repositories whose path
    /// the person typed.
    fn detect(&self, typed: &[PathBuf]) -> Detection;

    /// The person's home directory, to write `~`.
    fn home(&self) -> PathBuf;
    /// Opens the Claude Code session that proposes a setup in a new tab:
    /// what to tell the person, or why there is none.
    fn open_claude(&self) -> Result<Vec<String>, String>;
    /// How the person calls this program.
    fn command(&self) -> &str;

    /// How many events volee's hooks post.
    fn hook_events(&self) -> usize;

    /// The hooks file of `repository` as it would be written, its token not
    /// shown.
    fn hooks_preview(&self, repository: &Path) -> Result<String, String>;

    /// Writes a `config.lua` when there is none; returns its path.
    fn write_config(
        &self,
        repositories: &[(String, PathBuf)],
        auto_review: bool,
    ) -> Result<PathBuf, String>;

    /// Writes the theme chosen in volee's own `tui.json`.
    fn write_theme(&self, chosen: &Settings) -> Result<(), String>;

    /// Writes volee's hooks in the repository's local settings.
    fn write_hooks(&self, repository: &Path) -> Result<(), String>;

    /// Takes them out.
    fn remove_hooks(&self, repository: &Path) -> Result<(), String>;

    /// Lists the repository `path` is in, in `repos.json` unless it is listed
    /// already; returns what to tell the person.
    fn add_repository(&self, path: &Path) -> Result<String, String>;

    /// Forgets a repository of `repos.json`; returns what to tell the person.
    fn forget_repository(&self, name: &str) -> Result<String, String>;

    /// The repositories something can be launched in, as they are now.
    fn repositories(&self) -> Vec<Repo>;

    /// The main checkout of the repository the directory `path` is in.
    fn main_checkout(&self, path: &Path) -> Result<PathBuf, String>;
}
