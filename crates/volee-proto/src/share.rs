//! The machine agents share, on the socket (ADR 0079, 5.16): how many whole
//! test runs volee sees at once, and the next actions that wait for it.

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::Method;

/// What is shared now. volee counts the runs it hears from the hooks of the
/// agents it knows, in the plain forms it recognises: there may be more.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    /// The whole test runs seen at once: at least that many run.
    pub runs: u32,
    /// Since when they are several, in milliseconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// The next actions that wait for it, the oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<Held>,
}

/// The next action of a mission, which waits while the machine is shared.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// The mission.
    pub mission: String,
    /// The number of the action in it.
    pub action: u32,
    /// Since when it waits.
    pub since: i64,
    /// When it goes on whatever runs.
    pub until: i64,
    /// How many whole runs were seen when it was held.
    pub runs: u32,
}

impl Machine {
    /// The action of `mission` that waits.
    pub fn held_of(&self, mission: &str) -> Option<&Held> {
        self.held.iter().find(|held| held.mission == mission)
    }
}

/// `at least 2 whole test runs at once`.
pub fn runs_say(runs: u32) -> String {
    format!("at least {runs} whole test runs at once")
}

/// Parameters of [`ShareLetGo`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LetGo {
    /// The mission whose next action goes on; all of them when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<String>,
}

/// Lets a held action go on, for the person only. Nothing else changes: the
/// same agent gets it as it would have.
#[derive(Clone, Copy, Debug)]
pub struct ShareLetGo;

impl Method for ShareLetGo {
    const NAME: &'static str = "share.let_go";
    type Params = LetGo;
    type Output = Acted;
}
