//! An agent that waits for the person outside of any question volee holds
//! (ADR 0065): one that says so, one volee thinks does, and the questions
//! whose hold ended without an answer.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::Method;
use crate::ui::{DecisionCard, Snapshot, UiAgent, WaitsForPerson};

/// How long what nothing holds is for the agent above before it is the person's: the
/// question that ends a turn, and an action nobody has. The time of a longer turn.
pub const ABOVE_FIRST_MS: i64 = 5 * 60_000;

/// The longest reason kept, in characters.
pub const MAX_WHY: usize = 400;

/// A question whose hold ended while nobody had answered it. Its card is the
/// one that was held, with the same id: `decisions.decide` answers both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lapsed {
    /// The request, as it was held.
    pub card: DecisionCard,
    /// When the hold ended, in milliseconds since the Unix epoch.
    pub at: i64,
    /// Why only its own terminal can take the answer now; `None` when volee can
    /// hand it over, as a message of the person (ADR 0051).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only_there: Option<String>,
    /// The answers the person gave already, by question, when the message that
    /// carried them did not arrive.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub typed: BTreeMap<String, String>,
    /// How that message was lost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<Lost>,
}

/// An answer that did not arrive.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lost {
    /// Why, in words.
    pub why: String,
    /// When it was known, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// What an agent asked the person, or waits for, with no answer yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unanswered<'a> {
    /// A question or a permission, held or whose hold ended.
    Asked(&'a DecisionCard),
    /// It says so in words, or volee thinks that it does.
    InWords(&'a WaitsForPerson),
}

/// What the person did not answer to `agent` yet: the one rule of what may not
/// happen to it meanwhile. An answer, or setting it aside, ends it. What volee asks
/// about its settings is no question of its own.
#[must_use]
pub fn unanswered<'a>(snapshot: &'a Snapshot, agent: &'a UiAgent) -> Option<Unanswered<'a>> {
    let late = snapshot.lapsed.iter().map(|late| &late.card);
    let mut cards = snapshot.decisions.iter().chain(late);
    let asked = cards.find(|card| card.session_id == agent.session_id && !card.is_about_settings());
    let in_words = agent.waits_for_person.as_ref();
    asked
        .map(Unanswered::Asked)
        .or_else(|| in_words.map(Unanswered::InWords))
}

/// An agent says that only the person's word unblocks it. The daemon reads who
/// calls from the machine.
#[derive(Debug, Clone, Copy)]
pub struct WaitsDeclare;

impl Method for WaitsDeclare {
    const NAME: &'static str = "waits.declare";
    type Params = DeclareWait;
    type Output = Acted;
}

/// Parameters of [`WaitsDeclare`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclareWait {
    /// What it waits for, in one line.
    #[serde(default)]
    pub why: String,
    /// It no longer waits for what it declared.
    #[serde(default)]
    pub over: bool,
    /// The Claude Code session the client runs in, when it says one.
    #[serde(default)]
    pub by: Option<String>,
}

/// The person says that an agent does not wait for them, until its next turn
/// ends.
#[derive(Debug, Clone, Copy)]
pub struct WaitsSetAside;

impl Method for WaitsSetAside {
    const NAME: &'static str = "waits.set_aside";
    type Params = SetWaitAside;
    type Output = Acted;
}

/// Parameters of [`WaitsSetAside`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetWaitAside {
    /// The agent's session.
    pub session_id: String,
    /// The `since` of the wait that was read: another one is not set aside.
    pub since: i64,
}

/// Brings back the wait that was set aside for an agent, by the person or by
/// volee itself (ADR 0079, 5.13): it is shown again while the agent still says
/// so, and volee does not set that one aside by itself again. The person brings
/// back any; an agent only its own.
#[derive(Debug, Clone, Copy)]
pub struct WaitsBringBack;

impl Method for WaitsBringBack {
    const NAME: &'static str = "waits.bring_back";
    type Params = BringWaitBack;
    type Output = Acted;
}

/// Parameters of [`WaitsBringBack`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BringWaitBack {
    /// The agent's session.
    pub session_id: String,
    /// The Claude Code session the client runs in, when it says one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// Whether the terminal of an interface has the focus, told each time it
/// changes on the connection that reads the snapshots. An interface that never
/// says counts as one that is looked at.
#[derive(Debug, Clone, Copy)]
pub struct UiFocus;

impl Method for UiFocus {
    const NAME: &'static str = "ui.focus";
    type Params = Focus;
    type Output = Acted;
}

/// Parameters of [`UiFocus`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Focus {
    /// The process of the interface.
    pub pid: u32,
    /// Whether its terminal has the focus.
    pub focused: bool,
}
