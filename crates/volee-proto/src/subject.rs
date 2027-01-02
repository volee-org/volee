//! One subject is one mission (ADR 0093): what a launch that would open a
//! mission is told when an open one has its subject, or may have it, and the
//! launches that wait for the person to say that theirs is another one.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::above::{Above, Agreed, Door, Pick};
use crate::methods::{Empty, Method};
use crate::records::LaunchRecord;
use crate::work::{Answer, Asker};

/// Opens the mission of a launch: `mission.seat` for a worker of no mission,
/// `records.put` for a coordinator, with what those two cannot say. It is
/// judged first, under the lock that guards the names.
#[derive(Debug, Clone, Copy)]
pub struct LaunchOpen;

impl Method for LaunchOpen {
    const NAME: &'static str = "launch.open";
    type Params = OpenParams;
    type Output = Opened;
}

/// Parameters of [`LaunchOpen`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenParams {
    /// The launch.
    pub record: LaunchRecord,
    /// What its record does not say.
    #[serde(default)]
    pub more: More,
    /// Why it is another subject, when whoever launches says so. A reason, never
    /// a yes: the person is asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
    /// The launch of [`SubjectList`] that the person opens beside the others with
    /// this call. Refused to anybody else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yes: Option<u32>,
    /// What the person says of its subject, once they read what [`SubjectJudge`]
    /// found. Refused from anyone else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<Said>,
    /// With [`Self::yes`], what the person answers of the model or the effort.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<Pick>,
}

/// What the person says of the subject of a launch. Missions are named by the id of
/// their launch, as in [`Candidate`]: nothing opened since is part of the word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Said {
    /// It is the one of this mission, which it joins.
    Same(String),
    /// It is another one than those of these missions, beside which it opens.
    Other(Vec<String>),
}

/// Whether an open mission has the subject of a launch that was not asked yet: what
/// [`LaunchOpen`] would find. It opens, joins and keeps nothing.
#[derive(Debug, Clone, Copy)]
pub struct SubjectJudge;

impl Method for SubjectJudge {
    const NAME: &'static str = "subject.judge";
    type Params = JudgeParams;
    type Output = Judged;
}

/// Parameters of [`SubjectJudge`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JudgeParams {
    /// The name of the launch.
    pub name: String,
    /// What it asks.
    pub task: String,
    /// Where it works.
    pub repos: Vec<PathBuf>,
}

/// What [`SubjectJudge`] found: nothing when the launch has a subject of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Judged {
    /// The mission it has the subject of: it would join it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same: Option<Candidate>,
    /// Those it may have the subject of.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsure: Vec<Candidate>,
}

/// What was asked of a launch and is not on its record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct More {
    /// Every repository it names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repos: Vec<PathBuf>,
    /// The model somebody named, and not the one volee chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort somebody named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The model of the workers of a coordinator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker_model: Option<String>,
    /// And their effort.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker_effort: Option<String>,
    /// It asks the person its questions before it works.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub questions_first: bool,
}

/// What became of a launch that would open a mission.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Opened {
    /// It has a subject of its own: its mission is open, and its client starts
    /// the agent.
    Alone {
        /// The launch, with its place when it is a worker.
        record: Box<LaunchRecord>,
        /// What an agent that launches is told of the other open missions.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        said: Vec<String>,
    },
    /// It has the subject of an open mission, and is an action of it now. The
    /// launch itself is not written: [`Answer::launch`] says who to start.
    Joined(Box<Answer>),
    /// volee is not sure that it is another subject: nothing starts.
    Unsure {
        /// What to say, with the ways on.
        message: String,
        /// The missions it may be the subject of.
        candidates: Vec<Candidate>,
    },
    /// It waits for the person, under this number: nothing starts before they
    /// answer.
    Waits {
        /// Its number in [`SubjectList`].
        id: u32,
        /// What to say.
        message: String,
    },
}

/// An open mission that a launch may be the subject of.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    /// The launch it is written on: what tells it apart.
    pub launch: String,
    /// What it is called.
    pub name: String,
    /// What it is for, in one line.
    pub objective: String,
    /// What was found in both, in words.
    pub fact: String,
}

/// A launch that waits for the person: is it another subject, or, once that is
/// settled, may it have the model or the effort it names ([`Self::above`])?
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// Its number.
    pub id: u32,
    /// The launch, which nobody started.
    pub record: LaunchRecord,
    /// What its record does not say.
    #[serde(default)]
    pub more: More,
    /// Why it is another subject, in the words of who launched it.
    pub because: String,
    /// The missions it would be opened beside.
    pub beside: Vec<Candidate>,
    /// Who launched it.
    pub by: Asker,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
    /// What it names above the table, when that is what is asked now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub above: Option<Above>,
    /// What the person agreed to of it already.
    #[serde(default)]
    pub agreed: Agreed,
    /// What their answer lets go on.
    #[serde(default)]
    pub door: Door,
}

/// The launches that wait for the person, the oldest first.
#[derive(Debug, Clone, Copy)]
pub struct SubjectList;

impl Method for SubjectList {
    const NAME: &'static str = "subject.list";
    type Params = Empty;
    type Output = Vec<Waiting>;
}

/// The person joins one of them to a mission, or drops it. To open it beside
/// the others is a launch: [`OpenParams::yes`].
#[derive(Debug, Clone, Copy)]
pub struct SubjectAnswer;

impl Method for SubjectAnswer {
    const NAME: &'static str = "subject.answer";
    type Params = AnswerParams;
    type Output = Answer;
}

/// Parameters of [`SubjectAnswer`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerParams {
    /// Its number.
    pub id: u32,
    /// The mission it joins, one of [`Waiting::beside`]; `None` drops it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<String>,
    /// What they answer of its model or its effort, and it goes on. Not for a launch
    /// ([`Door::Launch`]), which their client makes with [`OpenParams::pick`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<Pick>,
    /// The session of the agent that asks, as it says: it is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}
