//! The limit of the subscription, on the socket (ADR 0094, point 6): what the status line
//! of an agent says of it.

use serde::{Deserialize, Serialize};

use crate::methods::{Empty, Method};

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
