//! An action leaves the mission it was put in (ADR 0093, section 6): for a mission of
//! its own, or for another one that is open. What it did stays where it is.

use serde::{Deserialize, Serialize};

use crate::methods::Method;
use crate::work::Answer;

/// Takes an action out of its mission: the person, or a lead above both missions.
#[derive(Debug, Clone, Copy)]
pub struct MissionSplit;

impl Method for MissionSplit {
    const NAME: &'static str = "mission.split";
    type Params = SplitParams;
    type Output = Answer;
}

/// Parameters of [`MissionSplit`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitParams {
    /// The mission the action is in.
    pub mission: String,
    /// Its number there.
    pub id: u32,
    /// The open mission it goes to; `None` opens one for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
    /// The session of the agent that asks, as it says; the daemon reads the
    /// caller's process first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}
