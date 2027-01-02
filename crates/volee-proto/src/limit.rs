//! The limit of the subscription, on the socket (ADR 0094, point 6): what the status line
//! of an agent says of it, and what waits because it is near.

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::{Empty, Method};
use crate::share::LetGo;

/// What was used of a window of the subscription, and when it starts again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    /// In percent, rounded down.
    pub used: u8,
    /// In milliseconds since the Unix epoch.
    pub resets_at: i64,
}

/// Parameters of [`LimitSeen`]: numbers only. No path, no name, no word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// Which account, as a digest: two of them are never mixed.
    pub account: u64,
    /// The same for the same answer of the same agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<u64>,
    /// The window of five hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub five_hour: Option<Window>,
    /// The window of seven days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seven_day: Option<Window>,
}

/// Said by the status line of an agent volee started. Nobody waits for the answer.
#[derive(Clone, Copy, Debug)]
pub struct LimitSeen;

impl Method for LimitSeen {
    const NAME: &'static str = "limit.seen";
    type Params = Seen;
    type Output = Empty;
}

/// What volee knows of the limit, and what waits for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limit {
    /// What the last answer of any agent of this account said; absent: the limit is
    /// unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<Read>,
    /// Why it is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown: Option<String>,
    /// What is near, in words, and until when: `82 % of the 5 hours is used`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<Near>,
    /// What waits, the oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<HeldStart>,
}

/// A reading of the limit. A window that started again since is not in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Read {
    /// When it was read, in milliseconds since the Unix epoch.
    pub at: i64,
    /// Nobody said anything newer for a while: more may be used since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub old: bool,
    /// The window of five hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub five_hour: Option<Window>,
    /// The window of seven days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seven_day: Option<Window>,
}

/// The limit is near, or was reached.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Near {
    /// What was seen, in words.
    pub seen: String,
    /// Until when what is next waits, at most.
    pub until: i64,
    /// Whether the person let what waits go: nothing more waits for it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub let_go: bool,
}

/// A start that waits for the limit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldStart {
    /// Its mission, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<String>,
    /// The number of the action, when it is the next one of its mission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<u32>,
    /// The id of the launch, when it is one that an agent asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<String>,
    /// What it is, in one line: the goal of the action, or the name of the launch.
    pub what: String,
    /// Since when it waits.
    pub since: i64,
    /// Until when, at most; in the past, it waits for its turn: one goes on at a time.
    pub until: i64,
}

impl Limit {
    /// Whether the launch `id` waits.
    #[must_use]
    pub fn holds_launch(&self, id: &str) -> bool {
        let mut held = self.held.iter();
        held.any(|held| held.launch.as_deref() == Some(id))
    }
}

/// Asked by a client right before it starts the agent of a launch. The launch of a person
/// never waits.
#[derive(Clone, Copy, Debug)]
pub struct LimitStart;

impl Method for LimitStart {
    const NAME: &'static str = "limit.start";
    type Params = StartParams;
    type Output = StartSaid;
}

/// Parameters of [`LimitStart`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartParams {
    /// The id of the launch, which is written already.
    pub launch: String,
}

/// Answer of [`LimitStart`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartSaid {
    /// It waits: why, and until when, in words. Ask again later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<String>,
    /// It starts, and this is what the person is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<String>,
}

/// Lets what waits for the limit go on, for the person only. Without a mission, nothing
/// waits any more until a window comes near again.
#[derive(Clone, Copy, Debug)]
pub struct LimitLetGo;

impl Method for LimitLetGo {
    const NAME: &'static str = "limit.let_go";
    type Params = LetGo;
    type Output = Acted;
}
