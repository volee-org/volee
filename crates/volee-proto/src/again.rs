//! The agents whose session ended without the person asking for it, and how
//! the client starts them again where they were (ADR 0052).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::Method;
use crate::records::LaunchRecord;
use crate::ui::Place;

/// An agent that no longer runs and can be started again, or why it cannot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Again {
    /// Its Claude Code session: the conversation that goes on.
    pub session_id: String,
    /// Its name.
    pub name: String,
    /// Its role.
    pub place: Place,
    /// Its mission.
    #[serde(default)]
    pub mission: Option<String>,
    /// Where it is started again.
    pub cwd: PathBuf,
    /// When it ended, in milliseconds since the Unix epoch, when known.
    #[serde(default)]
    pub ended_at: Option<i64>,
    /// How it ended, in words.
    pub how: String,
    /// What keeps it out of "all".
    #[serde(default)]
    pub hold: Option<Hold>,
}

/// What keeps an agent out of "all".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "why", rename_all = "kebab-case")]
pub enum Hold {
    /// The person may have ended it: they choose, one by one.
    Ask(String),
    /// It cannot be started again, and why.
    Cannot(String),
}

impl Again {
    /// Whether "all" starts it again.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.hold.is_none()
    }

    /// Whether it can be started again when the person names it.
    #[must_use]
    pub fn possible(&self) -> bool {
        !matches!(self.hold, Some(Hold::Cannot(_)))
    }

    /// How it ended, and what keeps it out of "all".
    #[must_use]
    pub fn words(&self) -> String {
        match &self.hold {
            None | Some(Hold::Ask(_)) => self.how.clone(),
            Some(Hold::Cannot(why)) => format!("cannot be resumed: {why}"),
        }
    }
}

/// Asks to start an agent again. The daemon gives it to one client at a time,
/// and only to the person's: two sessions on one conversation would not see
/// each other's work.
#[derive(Debug, Clone, Copy)]
pub struct AgainClaim;

impl Method for AgainClaim {
    const NAME: &'static str = "again.claim";
    type Params = ClaimParams;
    type Output = Claimed;
}

/// Parameters of [`AgainClaim`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimParams {
    /// The session.
    pub session_id: String,
    /// It is one of "all": refused when only the person can tell.
    #[serde(default)]
    pub all: bool,
    /// The session of the agent that asks, as it says; empty for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// What [`AgainClaim`] answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claimed {
    /// What to start; `None` when it is refused.
    pub start: Option<Start>,
    /// Why it is refused.
    pub refused: Option<String>,
}

/// What the client needs to start an agent again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    /// The agent.
    pub agent: Again,
    /// The effort of its last turn. Claude Code keeps the model and the
    /// permission mode of a conversation, not its effort.
    #[serde(default)]
    pub effort: Option<String>,
    /// Its launch, when volee launched it.
    #[serde(default)]
    pub record: Option<LaunchRecord>,
}

/// Says how it went: the claim is over.
#[derive(Debug, Clone, Copy)]
pub struct AgainDone;

impl Method for AgainDone {
    const NAME: &'static str = "again.done";
    type Params = DoneParams;
    type Output = Acted;
}

/// Parameters of [`AgainDone`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoneParams {
    /// The session.
    pub session_id: String,
    /// It runs.
    pub ok: bool,
    /// What happened, in words.
    pub said: String,
    /// The session of the agent that asks, as it says; empty for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}
