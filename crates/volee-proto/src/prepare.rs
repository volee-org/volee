//! Preparing the worktree of a new agent before it starts (ADR 0053): what the
//! person agrees to, project by project, and where a preparation is.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::{Empty, Method};

/// How the ids of the cards that ask the person about a preparation start.
pub const CARD_PREFIX: &str = "prepare:";

/// What the person's yes does not cover, said wherever it is given.
pub const NOT_WATCHED: &str = "What these files call in turn, and what the packages hold. The \
                               files volee knows are listed in its guide, and that list is never \
                               complete.";

/// Said beside commands that run no script of the project.
pub const NO_SCRIPTS: &str = "The install scripts of the project and of its packages do not run.";

/// The title of [`Proposal::installs`] beside a command just written.
pub const MAY_RUN: &str = "SCRIPTS OF THE PROJECT THAT YOUR COMMAND MAY RUN";

/// Said beside those that may.
pub const TRUST: &str = "A command of yours, or an install script, can run any file of the \
                         project: to agree is to trust what agents commit in it.";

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

method!(
    /// What prepares a project, and what the person chose.
    PrepareLook,
    "prepare.look",
    LookParams,
    Proposal
);
method!(
    /// Keeps what the person chose for a project. Refused to anyone else.
    PrepareChoose,
    "prepare.choose",
    ChooseParams,
    Acted
);
method!(
    /// Prepares the worktree of a launch, when the person agreed to it.
    PrepareStart,
    "prepare.start",
    StartParams,
    Option<Preparation>
);
method!(
    /// Where the preparation of a launch is; `None` when there is none.
    PrepareState,
    "prepare.state",
    LaunchRef,
    Option<Preparation>
);
method!(
    /// Stops a preparation. Its agent does not start.
    PrepareCancel,
    "prepare.cancel",
    LaunchRef,
    Acted
);
method!(
    /// Gives the launch up: its record goes, and its worktree when volee made it
    /// for this launch and nothing was done in it.
    PrepareAbandon,
    "prepare.abandon",
    LaunchRef,
    Acted
);
method!(
    /// The client could not start the agent of a prepared worktree.
    PrepareUnstarted,
    "prepare.unstarted",
    UnstartedParams,
    Empty
);

/// Which project, and where its files are read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookParams {
    /// A folder of the project: its main checkout is found from it.
    pub repo: PathBuf,
    /// The launch that waits for the person: its worktree is what is read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<String>,
}

/// A script of the project an install runs by itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptLine {
    /// Its `package.json`.
    pub file: String,
    /// `postinstall`, and the like.
    pub name: String,
    /// What it runs.
    pub command: String,
}

/// What the person chose for a project.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Choice {
    /// Nothing yet: agents start without a preparation.
    #[default]
    Unasked,
    /// They agreed, and nothing changed since.
    Agreed,
    /// They agreed, and this changed since: names only.
    Changed(Vec<String>),
    /// Never prepare it.
    Never,
}

/// The same commands with the install scripts of the project and its packages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WithScripts {
    /// The commands.
    pub commands: Vec<String>,
    /// The project's own scripts that would run.
    pub scripts: Vec<ScriptLine>,
    /// The names of the files that would change what runs.
    pub settings: Vec<String>,
}

/// What would prepare a project, ready to show.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Proposal {
    /// The main checkout.
    pub repo: PathBuf,
    /// Its name.
    pub name: String,
    /// What the lock files call for.
    pub guessed: Vec<String>,
    /// The commands agreed to, else the guessed ones.
    pub commands: Vec<String>,
    /// The project's own scripts that an install runs.
    pub scripts: Vec<ScriptLine>,
    /// The names of the settings an install obeys. Never what they hold.
    pub settings: Vec<String>,
    /// The commands run no script of the project.
    pub quiet: bool,
    /// The same with the install scripts, when that is another thing.
    pub full: Option<WithScripts>,
    /// The project's own scripts that an install runs, whatever the commands: for
    /// those the person writes, which volee has not read yet.
    pub installs: Vec<ScriptLine>,
    /// The local files git ignores that may be copied: names only.
    pub offered: Vec<String>,
    /// Those the person chose.
    pub copies: Vec<String>,
    /// What they chose.
    pub choice: Choice,
    /// Stands for all that is shown: given back with the choice, so that what is
    /// agreed to is what was read.
    pub token: String,
}

/// What the person chooses.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChooseParams {
    /// The main checkout.
    pub repo: PathBuf,
    /// See [`LookParams::launch`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<String>,
    /// [`Proposal::token`] of what they read.
    pub token: String,
    /// Never prepare this project; the rest does not count.
    #[serde(default)]
    pub never: bool,
    /// The commands, in order.
    #[serde(default)]
    pub commands: Vec<String>,
    /// The files to copy, by exact name.
    #[serde(default)]
    pub copies: Vec<String>,
}

/// Which launch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchRef {
    /// The id of its record.
    pub launch: String,
}

/// Which launch, and how.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartParams {
    /// The id of its record.
    pub launch: String,
    /// Start its agent without a preparation.
    #[serde(default)]
    pub without: bool,
}

/// Which launch, and what went wrong.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnstartedParams {
    /// The id of its record.
    pub launch: String,
    /// Why its agent did not start.
    pub why: String,
}

/// Where a preparation is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Other preparations run: it waits its turn.
    #[default]
    Queued,
    /// It runs.
    Running,
    /// What the person agreed to changed: it waits for their yes.
    Asks,
    /// It is over: the agent starts.
    Ready,
    /// It failed: the agent does not start.
    Failed,
    /// The person stopped it.
    Cancelled,
}

impl Phase {
    /// Whether it goes on by itself.
    #[must_use]
    pub const fn goes_on(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }

    /// Whether the person must say what to do.
    #[must_use]
    pub const fn needs_the_person(self) -> bool {
        matches!(self, Self::Asks | Self::Failed | Self::Cancelled)
    }
}

/// The preparation of a worktree.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preparation {
    /// The id of the launch it is for.
    pub launch: String,
    /// The project's main checkout.
    pub repo: PathBuf,
    /// The worktree.
    pub folder: PathBuf,
    /// Where it is.
    pub phase: Phase,
    /// What runs now, or what failed: a command, or a step of volee.
    pub step: String,
    /// Since when that runs, in milliseconds since the Unix epoch.
    pub since: i64,
    /// What went wrong, or what changed.
    pub why: Option<String>,
    /// The last lines the commands printed.
    pub tail: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preparation_survives_the_wire() {
        let one = Preparation {
            phase: Phase::Asks,
            why: Some("package.json".to_owned()),
            ..Preparation::default()
        };
        let line = serde_json::to_string(&one).unwrap();
        assert_eq!(serde_json::from_str::<Preparation>(&line).unwrap(), one);
        let choice = Choice::Changed(vec!["the commands".to_owned()]);
        let line = serde_json::to_string(&choice).unwrap();
        assert_eq!(serde_json::from_str::<Choice>(&line).unwrap(), choice);
    }
}
