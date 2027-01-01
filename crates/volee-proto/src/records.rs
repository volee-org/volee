//! What volee remembers of the sessions it launched: who is a lead, which
//! mission a session leads or works for, and who asked for it. Claude Code
//! knows none of that.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::methods::{Empty, Method};
use crate::plumage::Plumage;
use crate::ui::Place;
use crate::work::{Action, Version};

/// The variable volee sets, to the id of its record, in the environment of
/// every agent it launches. What the agent starts keeps it, even a script
/// detached from the agent: it is how volee finds the drones of an agent
/// that have no hook and no parent left.
pub const LAUNCH_VARIABLE: &str = "VOLEE_LAUNCH";

/// One launch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchRecord {
    /// Names the record; putting the same one again replaces it.
    pub id: String,
    /// Lead, mission or worker.
    pub kind: Place,
    /// The session's `--name`.
    pub name: String,
    /// Its Claude Code session id, when volee chose or read it.
    pub session_id: Option<String>,
    /// The start of that id, which `claude --bg` says when it started the
    /// session: written at once, before Claude Code lists it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_id: Option<String>,
    /// What an agent that launched it, or a program volee cannot tell, said of its
    /// session: a role waits for a proof (ADR 0059). Only the daemon writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<SaidSession>,
    /// The mission it leads or works for.
    pub mission: Option<String>,
    /// What its mission is for.
    pub objective: Option<String>,
    /// The session that asked for it.
    pub parent: Option<String>,
    /// The session that launched it, when it is not under it: an agent that
    /// asked for something in the mission of another (ADR 0061). It may only say
    /// which session came, or that none did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launched_by: Option<String>,
    /// The task it was given when it was launched, when it was given one.
    #[serde(default)]
    pub task: Option<String>,
    /// Who launched it with that task, as the daemon saw who called when the
    /// launch was first written: the person, or an agent. It says who launched,
    /// never who wrote the task. `None`: nobody can tell, as for a launch
    /// written before volee kept it. Only the daemon writes it, and what a
    /// client says here is not read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<crate::work::Asker>,
    /// The agent that wrote the task, when the daemon keeps those words itself
    /// (an action an agent asked or proposed, what one said came of it) and the
    /// task holds them. Only the daemon writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written_by: Option<crate::work::Asker>,
    /// The directory it was launched in.
    pub cwd: PathBuf,
    /// The closed mission that left it behind: closing that mission again
    /// takes it up (ADR 0028).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_by: Option<String>,
    /// Who went on with its work, as the person or the coordinator of its
    /// mission said (ADR 0058).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_by: Option<String>,
    /// The branch this launch makes, when volee saw right before it that no
    /// branch had that name (ADR 0035).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<NewBranch>,
    /// On the launch of a coordinator: the branch its mission has in each
    /// repository, made with the first worker there (ADR 0050). `None`: a
    /// mission opened before volee gave it one, whose workers each have a
    /// branch of their own until it is closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trees: Option<Vec<MissionTree>>,
    /// On the launch of a worker of such a mission: where it works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<Seat>,
    /// When the worker was ended on purpose, in milliseconds since the Unix
    /// epoch: its place is free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_at: Option<i64>,
    /// The options of `claude` it was launched with that a resume gives again
    /// (ADR 0052).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// Whether it was launched with `-w`, in a worktree Claude Code removes with
    /// its session (ADR 0067). `None`: nobody wrote it down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_worktree: Option<bool>,
    /// The model it is given, as `--model` takes it. The three options below are
    /// written apart from `options`: a change of settings replaces them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The permission mode it is given. Only the person names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<String>,
    /// Whether its lead answers for it. `None`: as the person set for all. Only
    /// the person says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_answers: Option<bool>,
    /// On the launch of a mission: nobody coordinates it in a session of its
    /// own, whoever asked for it does (ADR 0061). Its `session_id` is then its
    /// own id, which no session has.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_session: bool,
    /// On the launch of a mission: the coordinator it was given after it was
    /// opened (ADR 0084). Only the daemon writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grew: Option<crate::grow::Grew>,
    /// On the launch of an agent: the mission it was handed over from, with the
    /// work it still held (ADR 0085). Only the daemon writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handed: Option<crate::hand::Handed>,
    /// On the launch of an agent: when its hand over was taken back. Volee does
    /// not hand that agent over by itself again, nor propose it: the person
    /// said no by taking it back, and the command stays theirs (ADR 0085). Only
    /// the daemon writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_back: Option<i64>,
    /// On the launch of a mission: what it has to do, in order. The daemon only
    /// writes it, as the next two.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Action>,
    /// On the launch of a mission: the version it prepares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Version>,
    /// On the launch of an agent: when it was first seen to have written code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote_at: Option<i64>,
    /// On the launch of an agent: the action of its mission it is started for.
    /// Without one, its task is a new action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<u32>,
    /// On the launch of an agent: that action, told from any other. It stays when the action
    /// is dropped, and `action` does not. Only the daemon writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launched_for: Option<LaunchedFor>,
    /// On the launch of an agent: when a client last said that it starts it now,
    /// in milliseconds since the Unix epoch. Only the daemon writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_at: Option<i64>,
    /// On the launch of an agent: the first prompt it read. `None`: it had no turn yet, or
    /// is from before this. Only the daemon writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_turn: Option<FirstTurn>,
    /// The colours of its agent, or those kept for the mission when nobody
    /// coordinates it (ADR 0062). Only the daemon writes it, once.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::plumage::known"
    )]
    pub plumage: Option<Plumage>,
}

/// A session somebody named, which nothing proved to be the one of a launch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaidSession {
    /// Its whole id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// The start of it, as in [`LaunchRecord::short_id`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_id: Option<String>,
}

/// How long the short id of a session is. A shorter one would name several.
const SHORT: usize = 8;

impl LaunchRecord {
    /// Whether `session` is the one this launch started, by its id or by the
    /// start of it Claude Code gave. Never by its name: anybody can start a
    /// session of the same name in the same folder.
    pub fn is_of(&self, session: &str) -> bool {
        match (&self.session_id, &self.short_id) {
            (Some(id), _) => id == session,
            (None, Some(short)) => is_short(short) && session.starts_with(short.as_str()),
            (None, None) => false,
        }
    }

    /// The same launch with the session its client said, proven or not: to know what
    /// was said already, never to give anything to that session. What the person said of
    /// it, the start of an id included, goes before the word of anybody else.
    #[must_use]
    pub fn as_said(&self) -> Self {
        let mut launch = self.clone();
        if let Some(said) = launch.said.take()
            && self.is_unproven()
        {
            (launch.session_id, launch.short_id) = (said.session_id, said.short_id);
        }
        launch
    }

    /// Whether it has only the id volee chose for the session of a tab, and somebody who
    /// is not the person says that another session came. Both are kept: the word of the
    /// person stays until something proves the other.
    pub fn another_was_said(&self) -> bool {
        self.said.is_some() && self.session_id.as_ref() == Some(&self.id)
    }

    /// Whether nothing says yet which session it started.
    pub fn is_unproven(&self) -> bool {
        self.another_was_said()
            || self.session_id.is_none() && !self.short_id.as_deref().is_some_and(is_short)
    }
}

/// Whether `id` is a short id as Claude Code gives one.
pub fn is_short(id: &str) -> bool {
    id.len() == SHORT && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The branch of a mission in one repository, and its worktree.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionTree {
    /// The main checkout of the repository.
    pub repo: PathBuf,
    /// `mission/<name>`.
    pub branch: String,
    /// The worktree it is checked out in.
    pub folder: PathBuf,
    /// The branch it started from, and is merged into.
    pub base: String,
    /// Right before it was made, in milliseconds since the Unix epoch.
    pub absent_at: i64,
    /// Right after. `0`: noted, and not seen made yet.
    pub made_at: i64,
    /// The commit it was made at: a branch still there was not worked on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub start: String,
    /// When it was first seen with a commit or a change (ADR 0061).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_at: Option<i64>,
}

/// Where a worker of a mission works.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    /// The branch of the mission.
    pub branch: String,
    /// The worktree of that branch.
    pub mission_folder: PathBuf,
    /// The worktree the worker works in: the mission's, or its own.
    pub folder: PathBuf,
    /// Whether it is its own: it then delivers with `volee deliver`.
    pub own: bool,
    /// When it was given, in milliseconds since the Unix epoch.
    #[serde(default)]
    pub given_at: i64,
}

/// A branch a launch makes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewBranch {
    /// Its name.
    pub name: String,
    /// When volee saw that it did not exist, in milliseconds since the Unix
    /// epoch.
    pub absent_at: i64,
}

/// Remembers a launch.
#[derive(Debug, Clone, Copy)]
pub struct RecordsPut;

impl Method for RecordsPut {
    const NAME: &'static str = "records.put";
    type Params = LaunchRecord;
    type Output = Empty;
}

/// Forgets a launch: its session is on its own again. Sent by a client that could not
/// start its agent: one that may still come keeps its launch (ADR 0061).
#[derive(Debug, Clone, Copy)]
pub struct RecordsClose;

impl Method for RecordsClose {
    const NAME: &'static str = "records.close";
    type Params = FailedParams;
    type Output = Empty;
}

/// Asked by a client right before it starts the agent of a launch, which may
/// have waited for its project to be prepared. Refused, with the reason, when
/// that agent is not wanted any more: the client then starts nothing.
#[derive(Debug, Clone, Copy)]
pub struct LaunchStarts;

impl Method for LaunchStarts {
    const NAME: &'static str = "launch.starts";
    type Params = CloseParams;
    type Output = Empty;
}

/// Said by a hook of the agent a launch started, from under its program: what proves
/// which session came (ADR 0059). It never fails: a hook has nobody to tell.
#[derive(Debug, Clone, Copy)]
pub struct LaunchCame;

impl Method for LaunchCame {
    const NAME: &'static str = "launch.came";
    type Params = CameParams;
    type Output = Came;
}

/// Parameters of [`LaunchCame`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameParams {
    /// The id of the launch.
    pub id: String,
    /// The process above the hook, as it says itself: what lets the daemon tell a
    /// program it read already. It proves nothing.
    #[serde(default)]
    pub parent: Option<u32>,
    /// What the agent is about to read, at the hook of a prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<FirstWords>,
}

/// A prompt an agent is about to read. It is compared with the task of its launch, and
/// neither kept nor written in the log: its `Debug` hides it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstWords {
    /// The session that reads it.
    pub session: String,
    /// The prompt, whole.
    pub prompt: String,
}

impl std::fmt::Debug for FirstWords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FirstWords")
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}

/// An action, told from any other: a mission may be opened again under the same name, and
/// the number of an action that was dropped is given again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchedFor {
    /// The id of the launch that makes its mission.
    pub mission: String,
    /// Its number.
    pub action: u32,
    /// When it was written, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// Answer of [`LaunchCame`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Came {
    /// What the agent has to read with its prompt: its action is not its own any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tell: Option<String>,
}

/// The first prompt the agent of a launch read. Of what it said, nothing is kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstTurn {
    /// The session that read it.
    pub session: String,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// Parameters of [`RecordsClose`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailedParams {
    /// The record's id.
    pub id: String,
    /// Whether its agent may come all the same: its program was started, and nothing says
    /// what became of it. A client from before this never says so.
    #[serde(default)]
    pub may_come: bool,
}

impl FailedParams {
    /// The launch `id` failed, and nothing was started.
    pub fn of(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            may_come: false,
        }
    }
}

/// Parameters of [`LaunchStarts`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseParams {
    /// The record's id.
    pub id: String,
}

/// Closes a mission, at the person's request: it is kept with its date and a
/// line, and what it launched is taken back, except the workers it must keep
/// (ADR 0028). The daemon refuses with the reason while an agent of the
/// mission is working or waits for the person (`volee_proto::mission`). It
/// touches no session, worktree or branch itself: the client stopped and
/// tidied what it could before.
#[derive(Debug, Clone, Copy)]
pub struct RecordsCloseMission;

impl Method for RecordsCloseMission {
    const NAME: &'static str = "records.close_mission";
    type Params = CloseMissionParams;
    type Output = Empty;
}

/// Says that the person, or an agent for them, ends sessions through volee,
/// before the first one is stopped; or that it is over. An ended session is
/// not started again to read a report (ADR 0030), and while a mission is being
/// closed nobody is woken about its agents.
#[derive(Debug, Clone, Copy)]
pub struct RecordsEnding;

impl Method for RecordsEnding {
    const NAME: &'static str = "records.ending";
    type Params = EndingParams;
    type Output = Empty;
}

/// Parameters of [`RecordsEnding`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndingParams {
    /// The sessions ended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<String>,
    /// The mission being closed, when they are ended for that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<String>,
    /// The numbers of the actions that were asked and are not done, as the person
    /// was told: the close drops them, and is refused when one is not named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undone: Vec<u32>,
    /// The agents of the mission that live and are not to be stopped, by session:
    /// the close is refused when one lives that is neither here nor in
    /// `sessions`. `None`: an earlier volee, which does not say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaves: Option<Vec<String>>,
    /// True before they are ended; false when `mission` is no longer being
    /// closed, or when `sessions` could not be ended.
    pub ends: bool,
    /// The session of the agent that asks, as it says; empty for the person.
    /// The daemon also reads the caller's process, and believes that first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

impl EndingParams {
    /// The person ends `session`.
    pub fn ends(session: &str) -> Self {
        Self {
            sessions: vec![session.to_owned()],
            mission: None,
            undone: Vec::new(),
            leaves: None,
            ends: true,
            by: None,
        }
    }

    /// `session` could not be ended.
    pub fn kept(session: &str) -> Self {
        Self {
            ends: false,
            ..Self::ends(session)
        }
    }
}

/// Parameters of [`RecordsCloseMission`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseMissionParams {
    /// The mission's name.
    pub name: String,
    /// The line to keep; empty keeps the first line of its objective.
    pub summary: String,
    /// The session of the agent that asks, when an agent does, for the
    /// journal. Empty when the person closes it, from the interface or a
    /// shell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Workers whose work stays after the close (their worktree was kept, or
    /// they could not be stopped): their sessions, which move under the
    /// mission's lead instead of being taken back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<String>,
    /// One line on what was stopped, tidied and kept, for the journal.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub report: String,
    /// The person confirmed that a coordinator which says it works but ended
    /// its turn is frozen (`volee_proto::mission`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub frozen: bool,
    /// The numbers of the actions that were asked and are not done, as the person
    /// was told: the close drops them, and is refused when one is not named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undone: Vec<u32>,
    /// The agents of the mission that live and were not stopped, by session: the
    /// close is refused when another one lives. `None`: an earlier volee, which
    /// does not say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaves: Option<Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A launch written before volee kept who launched it says nothing of it.
    #[test]
    fn an_older_launch_does_not_say_who_launched_it() {
        let old = r#"{"id":"w","kind":"worker","name":"w","session_id":null,"mission":null,
            "objective":null,"parent":null,"task":"Do it","cwd":"/r"}"#;
        let read: LaunchRecord = serde_json::from_str(old).unwrap();
        assert_eq!(read.asked_by, None);
        assert!(!serde_json::to_string(&read).unwrap().contains("asked_by"));
    }

    #[test]
    fn what_an_agent_is_about_to_read_is_never_printed() {
        let words = FirstWords {
            session: "s".to_owned(),
            prompt: "my secret".to_owned(),
        };
        let shown = format!("{words:?}");
        assert!(
            shown.contains("\"s\"") && !shown.contains("secret"),
            "{shown}"
        );
    }
}
