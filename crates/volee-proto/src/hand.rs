//! The work that is left, handed over to another mission (ADR 0085): the mark
//! the launch of the agent keeps, and what a client asks of the daemon.
//!
//! No commit moves. The daemon rewrites the launch of the agent, which is of
//! the other mission from then on, and the agent delivers its commits there
//! by its ordinary `volee deliver`.

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::Method;
use crate::records::Seat;

/// The mark the launch of an agent keeps of the mission it was handed over
/// from: what the way back puts back. Only the daemon writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handed {
    /// The mission it was of, as it was opened.
    pub from: String,
    /// The mission it is of now.
    pub to: String,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
    /// Who asked, in words; "volee" when the setting did.
    #[serde(default)]
    pub by: String,
    /// The session of the lead that asked, [`BY_VOLEE`] when the setting of
    /// the person did, and nothing when the person did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_session: Option<String>,
    /// Who it reported to before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Where it worked before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<Seat>,
    /// What its mission was for, as its launch said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    /// The last commit it held then.
    #[serde(default)]
    pub tip: String,
    /// How many commits were left.
    #[serde(default)]
    pub commits: u32,
    /// What the agent reads once, at its next step. [`ACTION`] stands in it for
    /// the action it is given, until that one has its number.
    #[serde(default)]
    pub words: String,
    /// The action it was given in the mission it is of now, once it is added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<u32>,
    /// Whether the agent was told.
    #[serde(default)]
    pub told: bool,
    /// Its action was split off and took it along (ADR 0093): the way back is
    /// another split, which takes the action back too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub split: bool,
}

/// **The switch of this version.** volee makes no hand over advice and hands
/// nobody over by itself, whatever the setting says: only the person's command
/// (`volee mission handover`, its dry run and `--back`) hands over. A real run
/// showed an advice that pushed to a wrong act: work handed from a mission to
/// another was at once proposed on to a third one, with the wrong agent. It
/// goes when a rule holds on a fact that lasts as long as the commit does.
pub const ONLY_BY_THE_COMMAND: bool = true;

/// Why, in the one sentence the settings window says beside the practice
/// `hand_over` while [`ONLY_BY_THE_COMMAND`] holds.
#[rustfmt::skip]
pub const WHY_ONLY_BY_THE_COMMAND: &str =
    "In this version volee neither advises nor does this, whatever is chosen here: a real run \
     showed an advice for the wrong agent and the wrong mission. `volee mission handover \
     <agent>` hands over, `--dry-run` says what it would do, and `--back` takes it back.";

/// **The one line a real trial changes.** The trial where the agent delivers by
/// itself in the mission it joined passed once in three: until it passes each
/// time, a hand over is done only on the person's yes, and "volee looks after
/// it", even set apart for this practice, stays an advice.
pub const ONLY_ON_A_YES: bool = true;

/// Why, in the one sentence the settings window says beside the practice
/// `hand_over` while [`ONLY_ON_A_YES`] holds.
#[rustfmt::skip]
pub const WHY_ONLY_ON_A_YES: &str =
    "For now volee asks before it hands an agent over, even when it looks after it: the trial \
     where the agent delivers by itself in the mission it joined passed once in three, and this \
     comes back when it passes each time.";

/// What stands for a session when volee did it by itself, as the setting of
/// the person says: no session has that id, and it is not the person.
pub const BY_VOLEE: &str = "volee";

/// How the key of an action that a hand over added starts.
pub const KEY: &str = "handover:";

/// What stands for the action in [`Handed::words`].
pub const ACTION: &str = "<mission>/<action>";

/// Hands the work an agent holds over to another mission, or takes that back:
/// the person, or a lead above both missions.
#[derive(Debug, Clone, Copy)]
pub struct MissionHandOver;

impl Method for MissionHandOver {
    const NAME: &'static str = "mission.hand_over";
    type Params = HandOverParams;
    type Output = Acted;
}

/// Parameters of [`MissionHandOver`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandOverParams {
    /// The agent: its name, its session or the start of it.
    pub agent: String,
    /// The mission its work goes to. Without one, the only mission that can
    /// take it; refused when several can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Take it back: the agent is again of the mission it was handed over from.
    #[serde(default)]
    pub back: bool,
    /// Only say what would be done.
    #[serde(default)]
    pub dry_run: bool,
    /// The session of the agent that asks, as it says; the daemon reads the
    /// caller's process first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}
