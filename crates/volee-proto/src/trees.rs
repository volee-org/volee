//! The branch a mission has in each repository (ADR 0050): the place of a
//! worker on it, and its deliveries.

use serde::{Deserialize, Serialize};

use crate::methods::Method;
use crate::records::LaunchRecord;

/// Remembers the launch of a worker, as `records.put` does, after giving it its
/// place: on the branch of its mission, which is made when it is the first one
/// in this repository, or in a worktree of its own beside it. The record comes
/// back with its `seat`; without one, the worker is launched as outside of a
/// mission. Refused, with the reason, when a branch or a folder is in the way.
#[derive(Debug, Clone, Copy)]
pub struct MissionSeat;

impl Method for MissionSeat {
    const NAME: &'static str = "mission.seat";
    type Params = LaunchRecord;
    type Output = LaunchRecord;
}

/// Moves the branch of the mission to the last commit of the worker that calls.
#[derive(Debug, Clone, Copy)]
pub struct MissionDeliver;

impl Method for MissionDeliver {
    const NAME: &'static str = "mission.deliver";
    type Params = DeliverParams;
    type Output = Delivered;
}

/// Parameters of [`MissionDeliver`]. The worker, its worktree and the branch
/// are never said: the daemon knows them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliverParams {
    /// The session of the agent that asks, as it says. The daemon also reads
    /// the caller's process, and believes that first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// What a delivery did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivered {
    /// Whether the branch of the mission has the work.
    pub ok: bool,
    /// What happened, or why nothing did, and what to do.
    pub message: String,
}
