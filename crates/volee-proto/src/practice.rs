//! The setting `practice` on the socket (ADR 0079): what holds, as every
//! interface follows it, and the calls that change it. The rule itself is
//! [`volee_core::practice`]: an interface asks it with what the snapshot gives.

use serde::{Deserialize, Serialize};
pub use volee_core::practice::{
    Class, Entry, Part, Place, Position, Practice, Said, Scope, Source, Stance, Subject, Verdict,
    Why,
};

use crate::act::Acted;
use crate::methods::{Empty, Method};

/// An advice that is no longer said: it was refused twice for this subject.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Silenced {
    /// The practice, by name.
    pub practice: String,
    /// Who or what it was about.
    pub subject: Subject,
    /// The subject as a person reads it: the name of an agent that is still known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// When it was refused for the second time, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// The setting as it holds now, in a snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    /// What the files say, put together, with the projects that `rules.lua`
    /// lets merge by themselves.
    #[serde(default)]
    pub said: Said,
    /// What is no longer said, the newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silenced: Vec<Silenced>,
    /// Whether the daemon knows the setting at all: an older one says nothing,
    /// and nothing is then asked or shown.
    #[serde(default)]
    pub known: bool,
}

/// Parameters of [`PracticeSet`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetParams {
    /// What it is set for.
    pub scope: Scope,
    /// The practice set apart; `None` for the position of the scope itself.
    #[serde(default)]
    pub practice: Option<String>,
    /// The position; `None` takes the choice away.
    #[serde(default)]
    pub position: Option<Position>,
}

/// Changes one position, for the person only. What was refused says why.
#[derive(Clone, Copy, Debug)]
pub struct PracticeSet;

impl Method for PracticeSet {
    const NAME: &'static str = "practice.set";
    type Params = SetParams;
    type Output = Acted;
}

/// The question was put to somebody who updated, and left without an answer:
/// it is not put twice.
#[derive(Clone, Copy, Debug)]
pub struct PracticeAsked;

impl Method for PracticeAsked {
    const NAME: &'static str = "practice.asked";
    type Params = Empty;
    type Output = Acted;
}

/// One advice and its subject.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct About {
    /// The practice, by name.
    pub practice: String,
    /// Who or what it is about.
    pub subject: Subject,
}

/// Gives back an advice that was silenced, for the person only: it is said
/// again when its fact is true again.
#[derive(Clone, Copy, Debug)]
pub struct PracticeGiveBack;

impl Method for PracticeGiveBack {
    const NAME: &'static str = "practice.give_back";
    type Params = About;
    type Output = Acted;
}

/// Parameters of [`PracticeNotNow`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotNowParams {
    /// The practice, by name.
    pub practice: String,
    /// Who or what the advice was about.
    pub subject: Subject,
    /// The subject as the person read it.
    #[serde(default)]
    pub name: Option<String>,
}

/// The person answered "not now" to an advice. The second time for the same
/// practice and the same subject, it is no longer said.
#[derive(Clone, Copy, Debug)]
pub struct PracticeNotNow;

impl Method for PracticeNotNow {
    const NAME: &'static str = "practice.not_now";
    type Params = NotNowParams;
    type Output = Acted;
}

/// Parameters of [`PracticeStance`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StanceParams {
    /// The practice, by name.
    pub practice: String,
    /// Which side of it.
    pub part: Part,
    /// The project it is about, by name.
    #[serde(default)]
    pub project: Option<String>,
    /// The mission it is about, by name.
    #[serde(default)]
    pub mission: Option<String>,
    /// Who or what an advice would be about, to leave out what was silenced.
    #[serde(default)]
    pub subject: Option<Subject>,
}

/// What volee does of a practice in a place, and why. It reads, and changes nothing.
#[derive(Clone, Copy, Debug)]
pub struct PracticeStance;

impl Method for PracticeStance {
    const NAME: &'static str = "practice.stance";
    type Params = StanceParams;
    type Output = Stance;
}
