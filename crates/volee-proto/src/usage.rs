//! What each agent and each mission used (ADR 0094, point 5). Two voices that are never
//! mixed: the tokens, which are read, and the weight, which is an estimate by list
//! prices of one date. It is never a bill, nor a share of a subscription.

use serde::{Deserialize, Serialize};

use crate::methods::Method;
use crate::ui::Place;

/// Reads what agents used.
#[derive(Debug, Clone, Copy)]
pub struct UsageRead;

impl Method for UsageRead {
    const NAME: &'static str = "usage.read";
    type Params = UsageParams;
    type Output = Usage;
}

/// Parameters of [`UsageRead`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageParams {
    /// This mission only, closed or not. Without one: the open missions, and the agents
    /// that are in none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<String>,
}

/// The result of [`UsageRead`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// The missions, in the order they were opened.
    pub missions: Vec<MissionUse>,
    /// The agents that are in no mission, such as a lead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<AgentUse>,
    /// How near the limit of the subscription is (ADR 0094, point 6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<Box<crate::limit::Limit>>,
}

/// What a mission used, with the agents that left it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionUse {
    /// The name it was opened with.
    pub name: String,
    /// The name somebody gave it since, when it is another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    /// Whether it was closed.
    #[serde(default)]
    pub closed: bool,
    /// How many of [`Self::agents`] were read whole: the sums are of what was read.
    pub read: u32,
    /// What its agents used together. A request that two of them have, one being a copy
    /// of the other, counts once here: this may be less than their sum.
    pub used: Used,
    /// Its agents.
    pub agents: Vec<AgentUse>,
}

/// What an agent used, its subagents and its earlier conversations included.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentUse {
    /// Its session, when volee knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Its name.
    pub name: String,
    /// What it is.
    pub place: Place,
    /// It is in the mission no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gone: Option<Gone>,
    /// How much of it was read.
    pub reading: Reading,
    /// What it used, as far as it was read. `None` when nothing was: unknown, and never
    /// zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<Used>,
}

/// How an agent left its mission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Gone {
    /// Its work was done, and it was released.
    Released,
    /// It went to another mission, or under a lead: only what it used before counts.
    Moved,
}

/// How much of what an agent used was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reading {
    /// All of it.
    Whole,
    /// A part: the rest is read soon, or an earlier conversation of it is not there.
    Part,
    /// Nothing: it has no transcript volee can read. Its use is unknown.
    #[default]
    Nothing,
}

/// What requests used.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Used {
    /// How many requests, each counted once.
    pub requests: u64,
    /// How many of them had no id, and count alone: one may be there twice.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub without_id: u64,
    /// The tokens that were read.
    pub tokens: TokensUsed,
    /// The most one request was sent, in tokens.
    pub largest_context: u64,
    /// The estimate. `None` when no model has a known price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate: Option<Estimate>,
    /// The same by model, the most tokens first.
    pub models: Vec<ModelUse>,
}

/// Tokens, by kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokensUsed {
    /// Sent, and not from the cache.
    pub input: u64,
    /// Read again from the cache.
    pub read: u64,
    /// Written to the cache for 5 minutes.
    pub written_5m: u64,
    /// Written to the cache for an hour.
    pub written_1h: u64,
    /// Written to the cache, for how long is not said.
    pub written_unknown: u64,
    /// Answered.
    pub output: u64,
}

impl TokensUsed {
    /// Every token.
    #[must_use]
    pub const fn all(&self) -> u64 {
        self.input
            .saturating_add(self.read)
            .saturating_add(self.written_5m)
            .saturating_add(self.written_1h)
            .saturating_add(self.written_unknown)
            .saturating_add(self.output)
    }
}

/// What tokens weigh by the list prices. An estimate: nobody publishes how a
/// subscription counts a token.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Estimate {
    /// In millionths of a dollar.
    pub micro_dollars: u64,
    /// When the prices were read.
    pub prices_read_on: String,
    /// The tokens it leaves out, for the price of their model is not known.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tokens_left_out: u64,
}

/// What the requests of one model used.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelUse {
    /// Its id, as the transcript says it.
    pub id: String,
    /// Its short name, such as `Opus 5.6`.
    pub name: String,
    /// How many requests.
    pub requests: u64,
    /// Their tokens.
    pub tokens: TokensUsed,
    /// Their estimate. `None`: the price of this model is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate: Option<Estimate>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // What serde asks for.
const fn is_zero(count: &u64) -> bool {
    *count == 0
}
