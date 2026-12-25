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

/// Says that a worker is done (ADR 0050). The client ends its session and has
/// its worktree removed between the steps; the daemon judges, tells nobody to
/// start it again, and remembers that it is done.
#[derive(Debug, Clone, Copy)]
pub struct MissionRelease;

impl Method for MissionRelease {
    const NAME: &'static str = "mission.release";
    type Params = ReleaseParams;
    type Output = Release;
}

/// Where a release is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReleaseStep {
    /// Only says whether the worker may be released.
    #[default]
    Check,
    /// Judged again, right before its session is ended.
    Ends,
    /// Its session could not be ended: it goes on.
    Kept,
    /// Its session ended: it is done. Nothing starts it until [`Self::Tidied`].
    Done,
    /// Its worktree went, or stays: what waited for the session may go on.
    Tidied,
}

/// Parameters of [`MissionRelease`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseParams {
    /// The worker's session.
    pub session_id: String,
    /// The step.
    pub step: ReleaseStep,
    /// Who went on with its work: what it committed does not have to be in the
    /// branch of the mission, and its worktree stays (ADR 0058).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_by: Option<String>,
    /// The session of the agent that asks, as it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// Whether a worker may be released, and what it leaves.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// Whether it may, or is.
    pub ok: bool,
    /// Why not; or what was done.
    pub message: String,
    /// The launch of the worker, with its place, when it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<LaunchRecord>,
}

/// Says which agent an interface shows in its live view: nobody ends it
/// meanwhile but the person.
#[derive(Debug, Clone, Copy)]
pub struct LiveLooking;

impl Method for LiveLooking {
    const NAME: &'static str = "live.looking";
    type Params = Looking;
    type Output = crate::methods::Empty;
}

/// Parameters of [`LiveLooking`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Looking {
    /// The process of the interface: what it said holds while it runs.
    pub pid: u32,
    /// The session shown, or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

/// What a delivery did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivered {
    /// Whether the branch of the mission has the work.
    pub ok: bool,
    /// What happened, or why nothing did, and what to do.
    pub message: String,
}
