//! `anomalies.list`: what volee finds wrong by itself, for a person or an
//! agent that repairs (ADR 0045). Looked for when asked, never stored.

use serde::{Deserialize, Serialize};

use crate::methods::{Empty, Method};

/// What is wrong.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnomalyKind {
    /// An agent stopped, or rests, and the agent above it was told nothing.
    NoReport,
    /// A message, a report or a role did not reach its agent.
    NotDelivered,
    /// A question or a permission waits for too long.
    Unanswered,
    /// An agent waits for the person in its words, and no question was asked
    /// (ADR 0065).
    NotAsked,
    /// Two things volee knows of an agent cannot both be true.
    Contradiction,
    /// A kind this client does not know.
    #[default]
    #[serde(other)]
    Other,
}

/// One thing that is wrong.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anomaly {
    /// The same at each reading, as long as it lasts.
    pub id: String,
    /// What kind of thing.
    pub kind: AnomalyKind,
    /// The agent it is about, by the name shown.
    pub agent: String,
    /// Its Claude Code session, when it has one.
    #[serde(default)]
    pub session_id: Option<String>,
    /// Its mission.
    #[serde(default)]
    pub mission: Option<String>,
    /// Since when, in milliseconds since the Unix epoch, when known.
    #[serde(default)]
    pub since: Option<i64>,
    /// What is wrong, in a sentence.
    pub what: String,
}

/// The anomalies found now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnomalyList {
    /// The ones that lasted longest first.
    pub anomalies: Vec<Anomaly>,
}

/// Looks for anomalies.
#[derive(Debug, Clone, Copy)]
pub struct Anomalies;

impl Method for Anomalies {
    const NAME: &'static str = "anomalies.list";
    type Params = Empty;
    type Output = AnomalyList;
}
