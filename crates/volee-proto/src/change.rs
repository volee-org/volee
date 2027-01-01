//! A change read as a pull request is read (ADR 0086): the tree of the files
//! an agent's branch changes and the diff of one of them. The types are those
//! of [`volee_core::change`], which git fills and an interface draws.
//!
//! The methods are called `change.*`: `review.*` is the AI pre-review of ADR
//! 0011, an opinion, and this is the change itself. A daemon older than these
//! methods answers that it does not know them, and its client says so.

use serde::{Deserialize, Serialize};

pub use volee_core::change::{
    Anchor, Answer, Approval, Approved, Beside, ChangeTree, Contents, Counts, FileChange, FileDiff,
    Folder, Group, GroupCount, Hunk, Kind, Limits, Line, LineKind, LineNow, Mark, ModeChange,
    NotCommitted, Origin, Placed, Remark, RemarkState, Rest, Said, Side, Span, Status, folders,
};

pub use volee_core::parts::{Link, LinkChange, Part, PartKind, Parts};

use crate::methods::Method;

/// Parameters of [`Tree`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The commit that was read last: only what changed after it is given.
    /// Absent, the whole branch against its base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// The commit to read the change at, when the caller already read the
    /// tip; absent, the tip of the branch now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Do not count the lines of each file: the tree of a large change
    /// then comes about ten times sooner, and says it is not counted. The
    /// counts are asked again, without this.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncounted: bool,
}

/// Parameters of [`File`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The path of the file, as the tree gives it.
    pub path: String,
    /// The commit the diff starts from, as the tree gave it: the same two
    /// commits give the same lines, whatever the agent commits meanwhile.
    /// Absent, the merge base with the base branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The commit the diff ends at, as the tree gave it. Absent, the tip of
    /// the branch now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The first line to send, counted over the lines of every hunk: the
    /// `offset` of the [`Rest`] of the part before. 0 for the start.
    #[serde(default)]
    pub offset: u32,
    /// How many lines to send at most; absent, the daemon's own limit
    /// ([`Limits::lines_per_file`]). 0 asks for all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<u32>,
    /// Lines shown around each change; absent, git's own (3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<u32>,
}

/// The tree of the change of an agent's branch: every file, in reading
/// order, with its group and its counts. One reading of git.
#[derive(Debug, Clone, Copy)]
pub struct Tree;

impl Method for Tree {
    const NAME: &'static str = "change.tree";
    type Params = TreeParams;
    type Output = ChangeTree;
}

/// The diff of one file of that change, line by line, cut at a named limit
/// with what to ask for the rest.
#[derive(Debug, Clone, Copy)]
pub struct File;

impl Method for File {
    const NAME: &'static str = "change.file";
    type Params = FileParams;
    type Output = FileDiff;
}

/// How the note of a tree starts when the marks of its branch could not be
/// read: an interface drops that note once a mark was kept, since the file
/// was then moved out of the way.
pub const MARKS_NOT_READ: &str = "marks not read: ";

/// Parameters of [`MarkRead`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The path of the file, as the tree gives it.
    pub path: String,
    /// The two contents that were read, as the tree gives them: the mark
    /// holds while the file still has both.
    #[serde(default)]
    pub contents: Contents,
    /// Mark it read; `false` takes the mark away.
    pub read: bool,
}

/// What came of [`MarkRead`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marked {
    /// The mark was kept, or taken away, as asked.
    pub ok: bool,
    /// How many files of the change are read now, among those that are not
    /// folded: what [`Counts::read`] of its tree says.
    #[serde(default)]
    pub read: u32,
    /// What the person should know: why it was refused, or where a file of
    /// marks that could not be read was moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Marks a file of the change read, or takes that mark away (ADR 0086,
/// point 4). Only the person: it is their reading. The marks are kept by
/// repository and branch, on this machine, outside the database.
#[derive(Debug, Clone, Copy)]
pub struct MarkRead;

impl Method for MarkRead {
    const NAME: &'static str = "change.mark";
    type Params = MarkParams;
    type Output = Marked;
}

/// Parameters of [`Approve`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApproveParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The tip the person read, whole, as the tree gave it (`to`): a branch
    /// that moved since is not approved.
    pub tip: String,
}

/// Parameters of [`ApproveBack`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApproveBackParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
}

/// What came of [`Approve`] or [`ApproveBack`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approving {
    /// What was asked was done.
    pub ok: bool,
    /// What is approved of the branch now; `None` when nothing is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved: Option<Approved>,
    /// What the person should know: why it was refused, the files that
    /// were not read, or where a file that could not be read was moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The person ends their reading with nothing to report (ADR 0089): volee
/// keeps that they approved this very commit, with how many files were
/// read of how many. Files not read are said and never refuse it. Only the
/// person: it is their word on the work.
#[derive(Debug, Clone, Copy)]
pub struct Approve;

impl Method for Approve {
    const NAME: &'static str = "change.approve";
    type Params = ApproveParams;
    type Output = Approving;
}

/// Takes the approval of a branch back. Only the person.
#[derive(Debug, Clone, Copy)]
pub struct ApproveBack;

impl Method for ApproveBack {
    const NAME: &'static str = "change.approve_back";
    type Params = ApproveBackParams;
    type Output = Approving;
}

/// Parameters of [`RemarksRead`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemarksParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
}

/// The remarks of the person on a change, as they stand.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remarks {
    /// What was asked was done. Always true for a reading that is allowed.
    pub ok: bool,
    /// Every remark of the branch, by its number: drafts and those sent.
    #[serde(default)]
    pub remarks: Vec<Remark>,
    /// What the person should know: why it was refused, or where a file
    /// that could not be read was moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The remarks of the person on the change of an agent's branch (ADR 0086,
/// point 5). Only the person reads them: a draft is theirs until they send
/// it.
#[derive(Debug, Clone, Copy)]
pub struct RemarksRead;

impl Method for RemarksRead {
    const NAME: &'static str = "change.remarks";
    type Params = RemarksParams;
    type Output = Remarks;
}

/// Parameters of [`RemarkWrite`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemarkParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The draft to change, by its number; absent, a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    /// Where it applies: a line, a file or the whole change.
    #[serde(default)]
    pub anchor: Anchor,
    /// What the person wrote. Empty, the draft is removed.
    pub text: String,
    /// The commit the change was at when it was written, as the tree gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// Writes a remark as a draft, changes one, or removes it. Nothing leaves:
/// a draft is sent only by [`RemarksSend`]. Only the person.
#[derive(Debug, Clone, Copy)]
pub struct RemarkWrite;

impl Method for RemarkWrite {
    const NAME: &'static str = "change.remark";
    type Params = RemarkParams;
    type Output = Remarks;
}

/// Parameters of [`RemarksSend`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The text the person read and said yes to, exactly as [`Sending::text`]
    /// gave it: it leaves only if the drafts still give that text. Absent,
    /// nothing leaves and the answer only says what would.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// What came of [`RemarksSend`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sending {
    /// What was asked was done: the text was made, or the fix request left.
    pub ok: bool,
    /// The fix request left, and the drafts in it are now sent.
    #[serde(default)]
    pub sent: bool,
    /// The one fix request the drafts make, word for word.
    #[serde(default)]
    pub text: String,
    /// How many remarks it holds.
    #[serde(default)]
    pub count: u32,
    /// Every remark of the branch, as they stand after it.
    #[serde(default)]
    pub remarks: Vec<Remark>,
    /// What to tell the person: how it was delivered, or why it was not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Sends every draft as one numbered fix request, by the way a fix request
/// already leaves (ADR 0013). Asked without a text it sends nothing and says
/// what would leave: an interface shows that, asks, and only then calls
/// again with the text. Drafts become sent only once the request is
/// delivered. Only the person.
#[derive(Debug, Clone, Copy)]
pub struct RemarksSend;

impl Method for RemarksSend {
    const NAME: &'static str = "change.send";
    type Params = SendParams;
    type Output = Sending;
}

/// Parameters of [`TouchedParts`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartsParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The commit the change starts from, as the tree gave it. Absent, the
    /// merge base with the base branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The commit the change ends at, as the tree gave it. Absent, the tip
    /// of the branch now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// The parts of the repository a change touches, the links they declare and
/// the links the change adds or removes: facts from git and the manifests,
/// for a drawing (ADR 0086, point 9).
#[derive(Debug, Clone, Copy)]
pub struct TouchedParts;

impl Method for TouchedParts {
    const NAME: &'static str = "change.parts";
    type Params = PartsParams;
    type Output = Parts;
}

/// Parameters of [`Summary`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
}

/// Who stands behind a line of a summary. The three are never mixed: what
/// an agent says of its own work is its word, and no proof.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Voice {
    /// What was asked of the agent, as it received it.
    Request,
    /// What the agent said itself: its word, not a proof.
    Agent,
    /// What volee read or checked itself: git, the check it saw run, the
    /// manifests, the marks of the person.
    Volee,
    /// A voice this version does not know: shown as one that proves nothing.
    #[default]
    #[serde(other)]
    Unknown,
}

impl Voice {
    /// How a line of that voice is labelled, the same on every screen.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Request => "the request",
            Self::Agent => "its word, not a proof",
            Self::Volee => "checked by volee",
            Self::Unknown => "of unknown origin",
        }
    }
}

/// Where a line of a summary was read: the values of [`Piece::from`].
pub mod from {
    /// The task the agent was launched with.
    pub const LAUNCH_TASK: &str = "launch-task";
    /// The action of its mission it works on: its words.
    pub const ACTION: &str = "action";
    /// The first request among the first prompts of its session.
    pub const FIRST_PROMPT: &str = "first-prompt";
    /// The objective of its mission: what a mission result answers.
    pub const OBJECTIVE: &str = "mission-objective";
    /// What it said when it ended its action (`volee done`).
    pub const RESULT: &str = "action-result";
    /// The last words of its conversation.
    pub const LAST_WORDS: &str = "last-words";
    /// The check volee saw run, against the commit read (ADR 0079).
    pub const CHECK: &str = "check";
    /// git: the files, the lines, the commits.
    pub const GIT: &str = "git";
    /// The manifests of the repository: the parts a change touches.
    pub const MANIFESTS: &str = "manifests";
    /// The reading order volee gives the files.
    pub const ORDER: &str = "reading-order";
    /// The files the person marked read.
    pub const MARKS: &str = "marks";
    /// The commit the person approved (ADR 0089).
    pub const APPROVAL: &str = "approval";
}

/// One fact of a summary, with who stands behind it and where it was read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    /// The line.
    pub text: String,
    /// Who stands behind it.
    pub voice: Voice,
    /// Where volee read it: one of the words of [`from`].
    pub from: String,
}

/// One line that says a text again in the person's language (ADR 0090):
/// who wrote that line, and when. Never made of the person's own words,
/// which are quoted as they wrote them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Restated {
    /// The line.
    pub text: String,
    /// The language it is written in, as a tag (`fr`, `en`).
    pub language: String,
    /// Who wrote it: `model` for a small model volee asked, or the name of
    /// the agent that wrote it itself.
    pub by: String,
    /// When, in milliseconds since the Unix epoch.
    #[serde(default)]
    pub at: i64,
    /// Set when the line did not come back in the language that was asked:
    /// the person's own Claude Code instructions can win in a session, and a
    /// screen says so (ADR 0091).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub came_back: Option<crate::language::CameBack>,
}

/// A text somebody wrote about a work, as it was written: the request an
/// agent received, or what the agent said it did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    /// Its first sentence as written, cut cleanly: no model wrote it, and it
    /// is in the language of the text. What a screen shows, and says so,
    /// when there is no [`Self::line`].
    pub sentence: String,
    /// The whole text, as volee has it, [`WHOLE_MAX`] characters at most.
    pub whole: String,
    /// `whole` is only the start of the text: volee keeps the start of a
    /// very long request, and sends [`WHOLE_MAX`] characters at most.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
    /// Whose voice it is: the request, or the word of the agent.
    pub voice: Voice,
    /// Where volee read it: one of the words of [`from`].
    pub from: String,
    /// Who wrote it. Not known unless a fact says it: a prompt of a session
    /// says its text, not who typed it.
    #[serde(default)]
    pub by: Writer,
    /// When, in milliseconds since the Unix epoch, when that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
    /// Who launched the agent with this text, when the daemon saw who called:
    /// "launched by you". It is not who wrote it ([`Self::by`]): the person
    /// may launch what an agent wrote, and a launch never makes a text their
    /// own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launched: Option<Writer>,
    /// The same in one line, in the person's language, when somebody wrote
    /// one. Never for the person's own words ([`Self::own_words`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Restated>,
}

impl Told {
    /// The person wrote it themselves: it is quoted as written, never said
    /// again in other words or in another language.
    #[must_use]
    pub fn own_words(&self) -> bool {
        self.by == Writer::Person
    }

    /// Whose request it is, from what is proven and nothing more: the one
    /// rule every screen follows for "ASKED" (ADR 0090, point 4).
    #[must_use]
    pub fn whose(&self) -> Whose<'_> {
        let launched = self.launched == Some(Writer::Person);
        match &self.by {
            // Typed in the session: the only text that is the person's words.
            Writer::Person if self.from == from::FIRST_PROMPT => Whose::YourWords,
            // Asked in volee: the person ran it, and may not have written it.
            Writer::Person => Whose::AskedByYou,
            Writer::Agent { name } if launched => Whose::Launched { wrote: Some(name) },
            Writer::Agent { name } => Whose::Agent(name),
            Writer::Unknown if launched => Whose::Launched { wrote: None },
            Writer::Unknown => Whose::Unknown,
        }
    }

    /// What a screen shows on one line: the line in the person's language
    /// when there is one and the text is not the person's own, else the
    /// first sentence as written.
    #[must_use]
    pub fn shown(&self) -> &str {
        match &self.line {
            Some(line) if !self.own_words() => &line.text,
            _ => &self.sentence,
        }
    }
}

/// Whose request a text is, as far as a fact says ([`Told::whose`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose<'a> {
    /// The person typed it in the session: their words.
    YourWords,
    /// The person asked it in volee. Who wrote the words is not proven.
    AskedByYou,
    /// The person launched the agent with it; `wrote` is the agent that
    /// wrote it, when one is known.
    Launched {
        /// The agent that wrote the text.
        wrote: Option<&'a str>,
    },
    /// An agent wrote it and gave it.
    Agent(&'a str),
    /// Nobody can tell.
    Unknown,
}

impl Whose<'_> {
    /// The words every screen says it with. `ago` is the age of the text
    /// as the screen writes one ("2 h ago"), when it is known.
    #[must_use]
    pub fn says(&self, ago: Option<&str>) -> String {
        let when = ago.map(|ago| format!(", {ago}")).unwrap_or_default();
        match self {
            Self::YourWords => format!("you{when} \u{b7} your words"),
            Self::AskedByYou => format!("asked by you{when}"),
            Self::Launched { wrote: Some(name) } => {
                format!("{name} wrote it, you launched it{when}")
            }
            Self::Launched { wrote: None } => {
                format!("launched by you{when} \u{b7} volee cannot tell who wrote it")
            }
            Self::Agent(name) => format!("{name}{when} \u{b7} its words"),
            Self::Unknown => "volee cannot tell who wrote it".to_owned(),
        }
    }
}

/// Who wrote a text. A type, not a name: an agent called "person" is an
/// agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "who", rename_all = "snake_case")]
pub enum Writer {
    /// The person, and a fact says so: the daemon proved who asked.
    Person,
    /// An agent, by the name it is shown with.
    Agent {
        /// Its name.
        name: String,
    },
    /// Nobody can tell. Never shown as the person's words.
    #[default]
    #[serde(other)]
    Unknown,
}

impl Writer {
    /// The agent `name`, or nobody known when it has none.
    #[must_use]
    pub fn agent(name: Option<String>) -> Self {
        name.map_or(Self::Unknown, |name| Self::Agent { name })
    }
}

/// The most characters of a text that travel in [`Told::whole`]: a longer
/// one is cut there, and [`Told::cut`] says so.
pub const WHOLE_MAX: usize = 8_000;

/// What volee checked itself of a work, as values: the lines of
/// [`WorkSummary::know`] say the same in words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facts {
    /// Whether the commit read is what the declared check passed on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<crate::act::ProofView>,
    /// The commits the branch has and its base does not.
    #[serde(default)]
    pub commits: u32,
    /// The counts of the change, with the files read.
    #[serde(default)]
    pub counts: Counts,
    /// The files there are to read: the folded groups left out.
    #[serde(default)]
    pub to_read: u32,
    /// How many parts of the repository it touches, when the manifests say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<u32>,
    /// The first file in reading order, among those that are not folded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// The group of that file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_group: Option<Group>,
    /// What the person approved of the branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved: Option<Approved>,
}

/// What a work is, in three parts (ADR 0089): what was asked, what the agent
/// says it did, and what volee checked itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkSummary {
    /// The session.
    pub session_id: String,
    /// The commit it was read at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip: Option<String>,
    /// The line volee already has for this agent (ADR 0033), when it has
    /// one: written by a small model in the person's language, or an
    /// excerpt. It says what the agent is for, and is no part of the three.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<crate::ui::Description>,
    /// ASKED: the request, as written. `None` when volee has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Told>,
    /// DONE: what the agent said, as written: what it said when it ended
    /// its action first, then the last words of its conversation. Empty
    /// when it said nothing volee can read.
    #[serde(default)]
    pub done: Vec<Told>,
    /// TO KNOW: what volee checked itself, one fact a line.
    #[serde(default)]
    pub know: Vec<Piece>,
    /// The same facts, as values.
    #[serde(default)]
    pub facts: Facts,
    /// Why a part is missing, when one is: git that does not answer, a
    /// conversation that cannot be read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// What a finished work is, in three parts, each line marked by where it
/// comes from: the request, the word of the agent, or what volee checked.
/// No model is called: the sentence is the first one of the request.
#[derive(Debug, Clone, Copy)]
pub struct Summary;

impl Method for Summary {
    const NAME: &'static str = "change.summary";
    type Params = SummaryParams;
    type Output = WorkSummary;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rule for whose request a text is: the person's words only for
    /// what they typed in the session, "asked by you" for what they asked
    /// in volee, and a launch never makes a text theirs.
    #[test]
    fn whose_a_request_is_follows_what_is_proven() {
        let told = |from: &str, by: Writer, launched: Option<Writer>| Told {
            from: from.to_owned(),
            by,
            launched,
            ..Told::default()
        };
        let lead = || Writer::Agent {
            name: "lead".to_owned(),
        };
        let person = || Some(Writer::Person);
        let cases = [
            (
                told(from::FIRST_PROMPT, Writer::Person, None),
                Whose::YourWords,
                "you, 2 h ago \u{b7} your words",
            ),
            (
                told(from::ACTION, Writer::Person, None),
                Whose::AskedByYou,
                "asked by you, 2 h ago",
            ),
            (
                told(from::OBJECTIVE, Writer::Person, person()),
                Whose::AskedByYou,
                "asked by you, 2 h ago",
            ),
            (
                told(from::LAUNCH_TASK, Writer::Unknown, person()),
                Whose::Launched { wrote: None },
                "launched by you, 2 h ago \u{b7} volee cannot tell who wrote it",
            ),
            (
                told(from::LAUNCH_TASK, lead(), person()),
                Whose::Launched {
                    wrote: Some("lead"),
                },
                "lead wrote it, you launched it, 2 h ago",
            ),
            (
                told(from::LAUNCH_TASK, lead(), Some(lead())),
                Whose::Agent("lead"),
                "lead, 2 h ago \u{b7} its words",
            ),
            (
                told(from::ACTION, lead(), None),
                Whose::Agent("lead"),
                "lead, 2 h ago \u{b7} its words",
            ),
            (
                told(from::FIRST_PROMPT, Writer::Unknown, None),
                Whose::Unknown,
                "volee cannot tell who wrote it",
            ),
        ];
        for (told, whose, says) in cases {
            assert_eq!(told.whose(), whose, "{told:?}");
            assert_eq!(whose.says(Some("2 h ago")), says);
            // Only what was typed in the session reads as the person's words.
            let theirs = says.contains("your words");
            assert_eq!(theirs, whose == Whose::YourWords, "{says}");
        }
        assert_eq!(Whose::AskedByYou.says(None), "asked by you");
    }

    #[test]
    fn parameters_from_an_older_client_are_read() {
        let tree: TreeParams = serde_json::from_str(r#"{"session_id":"s"}"#).unwrap();
        assert_eq!(tree.since, None);
        let file: FileParams =
            serde_json::from_str(r#"{"session_id":"s","path":"a.rs","later":true}"#).unwrap();
        assert_eq!((file.offset, file.lines), (0, None));
        assert_eq!(
            serde_json::to_string(&file).unwrap(),
            r#"{"session_id":"s","path":"a.rs","offset":0}"#
        );
    }

    #[test]
    fn the_methods_have_names_of_their_own() {
        assert_eq!(Tree::NAME, "change.tree");
        assert_eq!(MarkRead::NAME, "change.mark");
        assert_eq!(Summary::NAME, "change.summary");
        assert_eq!(Approve::NAME, "change.approve");
        assert_eq!(ApproveBack::NAME, "change.approve_back");
        assert_eq!(RemarksRead::NAME, "change.remarks");
        assert_eq!(RemarkWrite::NAME, "change.remark");
        assert_eq!(RemarksSend::NAME, "change.send");
        assert_eq!(File::NAME, "change.file");
        assert_eq!(TouchedParts::NAME, "change.parts");
    }
}
