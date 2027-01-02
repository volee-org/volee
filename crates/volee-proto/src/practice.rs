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
    /// The one advice to show now, when there is one (ADR 0079, section 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advice: Option<Box<Advice>>,
    /// The next actions an open interface starts by itself with a fresh agent,
    /// because the person said so (ADR 0094, point 3).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starts: Vec<crate::fresh::Next>,
}

/// One advice, as the person reads it: what was seen, why it matters, and what
/// one key does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advice {
    /// What names it in an answer.
    pub id: String,
    /// The practice, by name.
    pub practice: String,
    /// Who or what it is about.
    pub subject: Subject,
    /// The subject as a person reads it: the name of an agent, of a project,
    /// of a mission.
    pub about: String,
    /// What was seen, with its number.
    pub seen: String,
    /// Why it matters.
    pub why: String,
    /// What "yes" does, at once. `None` when nothing is left to do now: only
    /// "always" and "not now" are offered then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yes: Option<String>,
    /// Where "always" sets the practice to `look_after`.
    pub always: Scope,
    /// What "yes" asks of the client that reads it, when the act is a launch:
    /// the daemon starts no agent (ADR 0084). The client does it, then answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<crate::grow::Does>,
}

/// An answer to an advice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// Do it, this once.
    Yes,
    /// Not now: the second one for the same practice and subject silences it.
    NotNow,
    /// Do it, and from now on without asking, in the scope the advice names.
    Always,
}

/// Parameters of [`PracticeAnswer`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerParams {
    /// The advice that was read.
    pub id: String,
    /// What the person answered.
    pub answer: Answer,
}

/// Answers the advice that is shown, for the person only. One that is no
/// longer shown is refused: nothing is done for an advice nobody reads.
#[derive(Clone, Copy, Debug)]
pub struct PracticeAnswer;

impl Method for PracticeAnswer {
    const NAME: &'static str = "practice.answer";
    type Params = AnswerParams;
    type Output = Acted;
}

/// What a command reads of the setting: what the files say, and what was
/// silenced.
#[derive(Clone, Copy, Debug)]
pub struct PracticeRead;

impl Method for PracticeRead {
    const NAME: &'static str = "practice.read";
    type Params = Empty;
    type Output = View;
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
    /// Whether it is the answer of the guided start: a new person's.
    #[serde(default)]
    pub guided: bool,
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
