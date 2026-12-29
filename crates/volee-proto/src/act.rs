//! What a user interface does through the daemon: decide held requests, read
//! and act on finished work, open an editor, list the journal and the
//! worktrees.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::methods::{Empty, Method};

macro_rules! method {
    ($(#[$meta:meta])* $name:ident, $wire:literal, $params:ty, $output:ty) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy)]
        pub struct $name;

        impl Method for $name {
            const NAME: &'static str = $wire;
            type Params = $params;
            type Output = $output;
        }
    };
}

method!(
    /// Applies what the person chose on a held request or a question.
    Decide,
    "decisions.decide",
    DecideParams,
    Acted
);
method!(
    /// Answers the question an agent asked with its question tool: the person
    /// from a shell, or the lead above that agent when they let it
    /// (ADR 0031). The daemon checks who calls.
    AnswerAgent,
    "decisions.answer",
    AnswerParams,
    Acted
);
method!(
    /// Keeps a held question waiting while the person types.
    Extend,
    "decisions.extend",
    IdParams,
    Extended
);
method!(
    /// An agent's finished work.
    WorkGet,
    "work.get",
    AgentRef,
    WorkView
);
method!(
    /// Raises or lowers the risk of the branch tip by hand.
    SetRisk,
    "work.set_risk",
    RiskParams,
    Acted
);
method!(
    /// The AI pre-review of the branch tip, an opinion.
    ReviewGet,
    "review.get",
    AgentRef,
    ReviewView
);
method!(
    /// Asks for the AI pre-review now.
    ReviewRequest,
    "review.request",
    AgentRef,
    ReviewView
);
method!(
    /// Merges the finished work, if the branch is still at `tip`.
    Merge,
    "work.merge",
    MergeParams,
    Acted
);
method!(
    /// Sends a fix request to the agent, never typing into its terminal.
    Fix,
    "work.fix",
    FixParams,
    Acted
);
method!(
    /// The words that open an editor; the client runs them.
    EditorCommand,
    "editor.command",
    EditorParams,
    EditorRun
);
method!(
    /// The person's editors and diff tool.
    UiSettings,
    "ui.settings",
    Empty,
    Settings
);
method!(
    /// What was done on finished changes, newest first.
    JournalList,
    "journal.list",
    JournalParams,
    JournalPage
);
method!(
    /// Every worktree of the repositories the daemon knows: read whole before
    /// it answers, or as far as it is read (`now`).
    WorktreesList,
    "worktrees.list",
    ListWorktrees,
    WorktreeList
);
method!(
    /// Removes a linked worktree whose work is delivered. Its branches stay
    /// unless the request says otherwise, and then go only by proof.
    WorktreesTidy,
    "worktrees.tidy",
    TidyWorktree,
    Tidied
);
method!(
    /// Puts away work nothing proves, on the person's word only: its worktree
    /// goes, its branch stays (ADR 0058).
    WorktreesSetAside,
    "worktrees.set_aside",
    SetAside,
    Aside
);

method!(
    /// The projects volee ignores, and the ones with sessions.
    ProjectsList,
    "projects.list",
    Empty,
    ProjectList
);
method!(
    /// Ignores a project: its sessions and their events vanish from volee.
    ProjectsIgnore,
    "projects.ignore",
    IgnoreProject,
    Acted
);
method!(
    /// Takes a project back.
    ProjectsRestore,
    "projects.restore",
    ProjectRef,
    Acted
);

/// How long past its delay a held question may be kept while the person
/// types. `volee agents setup` gives the hook that much more time than the delay.
pub const QUESTION_EXTENSION_SECS: u64 = 600;

/// How much one [`Extend`] gives, from now.
pub const QUESTION_STEP_SECS: u64 = 120;

/// What the person chose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Decision {
    /// Allow a permission, optionally with one of the suggested rules.
    Allow {
        /// The position of the suggested rule.
        suggestion: Option<usize>,
    },
    /// Refuse a permission or a question, with a reason the model sees.
    Deny {
        /// The reason.
        message: Option<String>,
    },
    /// Answer a question: the answer to each question, by its text.
    Answer {
        /// Question text to answer.
        answers: BTreeMap<String, String>,
    },
    /// Let the terminal ask.
    Terminal,
}

/// Parameters of [`Decide`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecideParams {
    /// The card's id.
    pub id: String,
    /// What was chosen.
    pub decision: Decision,
}

/// The short id of a card, as a command names it: the last characters of its
/// id, which are the random ones.
pub fn short_id(id: &str) -> String {
    let skip = id.chars().count().saturating_sub(6);
    id.chars().skip(skip).collect::<String>().to_lowercase()
}

/// What `given` says to `question`: the choice it numbers (`1`, or `1, 3`
/// when several may be chosen), else the words themselves.
fn choice(question: &serde_json::Value, given: &str) -> Result<String, String> {
    let given = given.trim();
    let labels: Vec<&str> = question
        .get("options")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|option| option.get("label").and_then(serde_json::Value::as_str))
        .collect();
    if labels.contains(&given) {
        return Ok(given.to_owned());
    }
    let several = question
        .get("multiSelect")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or_default();
    let numbers: Option<Vec<usize>> = given
        .split(',')
        .map(|part| part.trim().parse::<usize>().ok())
        .collect();
    let chosen: Option<Vec<&str>> = numbers
        .filter(|numbers| several || numbers.len() == 1)
        .and_then(|numbers| {
            numbers
                .into_iter()
                .map(|n| labels.get(n.checked_sub(1)?).copied())
                .collect()
        });
    let Some(chosen) = chosen else {
        return Ok(given.to_owned());
    };
    // "How many?" with the choices 2 and 4: is "1" the first, or one?
    if labels
        .iter()
        .any(|label| label.starts_with(|c: char| c.is_ascii_digit()))
    {
        return Err(format!(
            "\"{given}\" may be the number of a choice or the answer itself: say the choice in \
             its own words ({})",
            labels.join(", ")
        ));
    }
    Ok(chosen.join(", "))
}

/// The answers `given` in order, by the text of each of the card's
/// `questions`. The number of a choice stands for the choice.
///
/// # Errors
///
/// When there is not one answer per question, the error lists the questions;
/// when a number may mean two things, it says so.
pub fn answers_in_order(
    questions: &serde_json::Value,
    given: &[String],
) -> Result<BTreeMap<String, String>, String> {
    let asked: Vec<(&str, &serde_json::Value)> = questions
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|q| Some((q.get("question")?.as_str()?, q)))
        .collect();
    let texts: Vec<&str> = asked.iter().map(|(text, _)| *text).collect();
    if texts.is_empty() {
        return Err("the question has no text volee can answer".to_owned());
    }
    if given.len() != texts.len() {
        let list: Vec<String> = texts
            .iter()
            .enumerate()
            .map(|(i, text)| format!("  {}. {text}", i + 1))
            .collect();
        return Err(format!(
            "it asks {} question(s), {} answer(s) given: one answer per question, in order:\n{}",
            texts.len(),
            given.len(),
            list.join("\n")
        ));
    }
    asked
        .into_iter()
        .zip(given)
        .map(|((text, question), given)| Ok((text.to_owned(), choice(question, given)?)))
        .collect()
}

/// Parameters of [`AnswerAgent`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerParams {
    /// The agent that asks: its name, its session id or the start of it.
    pub agent: String,
    /// The short id ([`short_id`]) of the question answered. An agent must
    /// say it: the one it read may no longer be the one asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    /// One answer per question, in order.
    pub answers: Vec<String>,
    /// The session the caller says it is; the daemon believes its process
    /// first.
    #[serde(default)]
    pub by: Option<String>,
}

/// A held request or question, by its id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdParams {
    /// The card's id.
    pub id: String,
}

/// The new end of a hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extended {
    /// In milliseconds since the Unix epoch; `None` when the card is gone.
    pub expires_at: Option<i64>,
}

/// Whether an action worked, and what to tell the person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acted {
    /// It worked.
    pub ok: bool,
    /// One or two sentences.
    pub message: String,
}

/// An agent, by its Claude Code session id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentRef {
    /// The session id.
    pub session_id: String,
}

/// Parameters of [`SetRisk`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiskParams {
    /// The session id.
    pub session_id: String,
    /// `low`, `medium`, `high`, or `None` to take the choice back.
    pub level: Option<String>,
}

/// Parameters of [`Merge`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeParams {
    /// The session id.
    pub session_id: String,
    /// The tip the person read; a branch that moved since is not merged.
    pub tip: String,
    /// The base the confirmation named; a base that changed since is not
    /// merged into.
    #[serde(default)]
    pub base: Option<String>,
    /// The session of the agent that asks, when an agent does: only a lead
    /// merges, what is under it (ADR 0036). The daemon also reads who calls
    /// from the process.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Check everything and merge nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
}

/// Parameters of [`Fix`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixParams {
    /// The session id.
    pub session_id: String,
    /// What to ask.
    pub text: String,
}

/// The risk of a change, from the rules or set by hand.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Risk {
    /// `low`, `medium` or `high`.
    pub level: String,
    /// Why.
    pub reasons: Vec<String>,
    /// What the rules computed.
    pub computed: String,
    /// The person set `level` by hand.
    pub overridden: bool,
}

/// The review of a branch tip: an opinion, never a gate.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewView {
    /// `none`, `pending`, `running`, `done`, `failed` or `disabled`.
    pub status: String,
    /// The model asked.
    pub model: Option<String>,
    /// What it found.
    pub findings: Vec<Finding>,
    /// Why it failed, or what was said when asking.
    pub message: Option<String>,
}

/// One thing the review found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    /// The file.
    pub file: String,
    /// The line, when it has one.
    pub line: Option<u32>,
    /// How serious it says it is.
    pub severity: Option<String>,
    /// What is wrong.
    pub summary: String,
}

/// A file of the change.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedFile {
    /// Its path in the worktree.
    pub path: String,
    /// `A`, `M`, `D` or `R`.
    pub status: String,
    /// Lines added.
    pub insertions: u32,
    /// Lines removed.
    pub deletions: u32,
}

/// Whether what is delivered is what the declared check passed on (ADR 0079,
/// 5.4). volee saw the check run; it never ran it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofView {
    /// `tested`, `changed`, `failed`, `never` or `unknown`.
    pub key: String,
    /// One line: the agreed word, then what it rests on.
    pub says: String,
}

impl ProofView {
    /// The agreed word alone: `tested on this result`, `never tested`...
    #[must_use]
    pub fn word(&self) -> &str {
        self.says.split(':').next().unwrap_or_default()
    }

    /// One short word, for a card or a narrow column.
    #[must_use]
    pub fn short(&self) -> &'static str {
        match self.key.as_str() {
            "tested" => "tested",
            "changed" => "changed",
            "failed" => "failed",
            "never" => "untested",
            _ => "unknown",
        }
    }
}

/// An agent's finished work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkView {
    /// The session.
    pub session_id: String,
    /// The branch.
    pub branch: Option<String>,
    /// Where it goes.
    pub base: Option<String>,
    /// How `base` is known: `config`, `upstream`, `reflog`,
    /// `main-checkout`, `remote-default` or `guess`.
    #[serde(default)]
    pub base_source: Option<String>,
    /// The commit the screen shows, which a merge must still find. The
    /// commits and the files below are read at this very commit.
    pub tip: Option<String>,
    /// When the daemon began this read, in milliseconds since the epoch. A
    /// reply older than the one on screen is dropped, because replies to
    /// two reads can arrive in either order.
    #[serde(default)]
    pub read_at: u64,
    /// The assistant's final words, or the commit subject.
    pub summary: String,
    /// Its plan, one line per step, with the state it claims.
    pub plan: Vec<String>,
    /// What was left open.
    pub open_points: Vec<String>,
    /// The commits, `sha subject`.
    pub commits: Vec<String>,
    /// The files.
    pub files: Vec<ChangedFile>,
    /// Whether tests ran, in words.
    pub tests: String,
    /// Whether this very tip is what the declared check passed on; `None`
    /// from a daemon that does not say.
    #[serde(default)]
    pub proof: Option<ProofView>,
    /// The risk, when the rules could say.
    pub risk: Option<Risk>,
    /// The review of this tip.
    pub review: ReviewView,
    /// The pull request's number.
    pub pull_request: Option<u64>,
    /// Why there is no diff, when there is none.
    pub diff_error: Option<String>,
    /// The work can be merged now: finished, and the agent not working.
    pub mergeable: bool,
}

/// Parameters of [`EditorCommand`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorParams {
    /// The editor's name.
    pub editor: String,
    /// The agent whose worktree it is about.
    pub session_id: Option<String>,
    /// Or a worktree, when no agent is in it.
    pub dir: Option<PathBuf>,
    /// The file, relative to the worktree; `None` opens the worktree.
    pub file: Option<String>,
    /// The line, from 1.
    pub line: u32,
}

/// Where a command runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunIn {
    /// A terminal program: a floating pane, else this terminal.
    Pane,
    /// An application: run and forget.
    App,
}

/// What to run to open an editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorRun {
    /// The program and its arguments; empty when it could not be resolved.
    pub argv: Vec<String>,
    /// Where it runs.
    pub cwd: PathBuf,
    /// In a pane or as an application.
    pub run_in: RunIn,
    /// Why it cannot run.
    pub error: Option<String>,
}

/// An editor the person set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorInfo {
    /// Its name.
    pub name: String,
    /// Where it runs.
    pub run_in: RunIn,
}

/// What the client needs of the configuration.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// The person's editors, the first one first.
    pub editors: Vec<EditorInfo>,
    /// `delta`, `lazygit`, `nvim` or a command line.
    pub diff: String,
    /// Whether the person set `diff`, rather than this being the default.
    #[serde(default)]
    pub diff_set: bool,
    /// The key that leaves the live view, such as `ctrl+q`; empty for
    /// that default.
    #[serde(default)]
    pub back: String,
    /// The key that opens the requests that wait from the live view, such as
    /// `alt+n`; empty when there is none, and `n` does it in NORMAL.
    #[serde(default)]
    pub requests: String,
    /// Whether the terminal interface animates; `false` until the daemon says.
    #[serde(default = "on")]
    pub animations: bool,
}

/// A daemon that does not say leaves the default.
fn on() -> bool {
    true
}

/// Parameters of [`JournalList`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalParams {
    /// Only entries older than this id.
    pub before: Option<i64>,
    /// How many at most.
    pub limit: u32,
}

/// One entry of the journal.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalLine {
    /// Its id, growing.
    pub id: i64,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
    /// The repository's main checkout.
    pub repo: String,
    /// The branch.
    pub branch: String,
    /// `allow`, `deny`, `answer`, `merge`, `fix`, `editor`, `tidy`...
    pub kind: String,
    /// Whether it worked.
    pub ok: bool,
    /// Done by a rule, not by the person.
    pub automatic: bool,
    /// What happened.
    pub message: String,
}

/// The result of [`JournalList`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalPage {
    /// Newest first.
    pub entries: Vec<JournalLine>,
}

/// One worktree.
#[allow(clippy::struct_excessive_bools)] // Each is a fact of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeRow {
    /// The repository's main checkout.
    pub repo: PathBuf,
    /// The repository's name.
    pub repo_name: String,
    /// The worktree.
    pub path: PathBuf,
    /// Its branch; `None` when detached.
    pub branch: Option<String>,
    /// The branch it is compared with.
    pub base: Option<String>,
    /// How `base` is known (see [`WorkView::base_source`]).
    #[serde(default)]
    pub base_source: Option<String>,
    /// The main checkout, never removed.
    pub main: bool,
    /// Commits the base does not have.
    pub ahead: u32,
    /// Uncommitted or untracked changes.
    pub dirty: bool,
    /// The pull request's number.
    pub pull_request: Option<u64>,
    /// Names of the live agents in it.
    pub agents: Vec<String>,
    /// Why its work counts as delivered, when it does.
    pub delivered: Option<String>,
    /// Why it cannot be tidied, when it cannot.
    pub kept_because: Option<String>,
    /// It could go but for files git ignores and nothing else keeps, which is
    /// then what `kept_because` says: the person decides about them.
    #[serde(default)]
    pub holds_ignored: bool,
    /// Why its work counts as landed when only the person can say that the
    /// worktree goes: a merged pull request holds it, but volee did not note
    /// that it made the worktree (ADR 0035). Nothing else keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub if_agreed: Option<String>,
    /// The branch that has every commit of it, or a copy of each, when nothing
    /// proves that it landed (ADR 0058). Deduced, and no proof.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_by: Option<String>,
    /// The open mission it was made for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<String>,
    /// What was still looked at when nothing proves that its work landed.
    #[serde(default)]
    pub unproven: Option<String>,
    /// Nothing but the proof that its work landed keeps it: the person may set
    /// it aside.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unproven_only: bool,
    /// What closing a mission does with its local branches (the one checked
    /// out, and the one its launch made), once its work is delivered.
    #[serde(default)]
    pub branches: Vec<BranchFate>,
    /// It is still being read: what is said here is not all, or is what was
    /// said last time. It is no proof (ADR 0049): the daemon reads the
    /// worktree whole again before it removes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
}

/// A local branch, and whether it goes when a mission is closed (ADR 0035);
/// in an answer, whether it went.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchFate {
    /// The branch.
    pub name: String,
    /// The commit it was judged at: `git branch <name> <tip>` brings it back.
    pub tip: String,
    /// It goes, or it went.
    pub goes: bool,
    /// The proof when it goes, else why it stays.
    pub why: String,
}

impl WorktreeRow {
    /// Why this worktree stays: nothing is removed without evidence (ADR
    /// 0006). `locked` is the reason of a `git worktree lock`. `leaving` are
    /// agents of `agents` that are about to be gone (closing a mission stops
    /// them first), so that the answer is the one the Worktrees view will
    /// give once they are.
    #[must_use]
    pub fn why_kept(&self, locked: Option<&str>, leaving: &[&str]) -> Option<String> {
        let inside: Vec<&str> = self
            .agents
            .iter()
            .map(String::as_str)
            .filter(|name| !leaving.contains(name))
            .collect();
        if self.main {
            Some("the main checkout".to_owned())
        } else if !inside.is_empty() {
            Some(format!("{} is in it", inside.join(", ")))
        } else if self.dirty {
            Some("uncommitted changes".to_owned())
        } else if let Some(reason) = locked {
            Some(format!("locked {reason}").trim().to_owned())
        } else if self.branch.is_none() && self.delivered.is_none() {
            Some("no branch: nothing would keep its commits".to_owned())
        } else if let (None, Some(proof)) = (&self.delivered, &self.if_agreed) {
            Some(format!(
                "{proof}, but {}: only the person removes it",
                self.unproven.as_deref().unwrap_or("something is not sure")
            ))
        } else if self.delivered.is_none() {
            let why = self.unproven.as_ref().map(|why| format!(": {why}"));
            Some(format!(
                "no proof that its work landed{}",
                why.unwrap_or_default()
            ))
        } else {
            None
        }
    }
}

/// Parameters of [`WorktreesList`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListWorktrees {
    /// Answer at once with what is known, while the daemon reads on: rows
    /// complete themselves, and [`WorktreeList::reading`] says when it is
    /// over. Without it, the answer waits until everything was read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub now: bool,
    /// With `now`: read everything again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// Only which worktrees there are, by path and branch: nothing is read of
    /// them, and every row is [`WorktreeRow::unread`] and stays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub names: bool,
}

/// The result of [`WorktreesList`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeList {
    /// The worktrees, the main checkout of each repository first.
    pub rows: Vec<WorktreeRow>,
    /// Repositories that could not be read.
    pub errors: Vec<String>,
    /// Those git did not answer for in time: what is lost there with a worktree is
    /// not known, and a worktree of theirs may be missing from the rows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silent: Vec<PathBuf>,
    /// The daemon is still reading: ask again for more.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reading: bool,
}

/// Parameters of [`WorktreesTidy`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)] // What was agreed to, each on its own.
pub struct TidyWorktree {
    /// The repository's main checkout.
    pub repo: PathBuf,
    /// The worktree to remove.
    pub path: PathBuf,
    /// The person agreed, for this very worktree, to lose the files git
    /// ignores in it. Without it such a worktree stays.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lose_ignored: bool,
    /// The person agreed, for this very worktree, that it goes although volee
    /// did not note that it made it ([`WorktreeRow::if_agreed`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_noted: bool,
    /// Also delete its local branches that volee created and whose content is
    /// proven in the base (ADR 0035).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub delete_branches: bool,
    /// The mission being closed, when this tidies what it leaves: who may
    /// close it is ADR 0028's rule, not the lead's of ADR 0036.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing: Option<String>,
    /// The session of the agent that asks, when an agent does (ADR 0036).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Check everything and remove nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
}

/// Parameters of [`WorktreesSetAside`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetAside {
    /// The worktree, or a folder inside it.
    pub path: PathBuf,
    /// The commit of its branch the person read. Without it nothing is done:
    /// the answer says what would be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip: Option<String>,
    /// Who went on with the work, when the person says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_by: Option<String>,
    /// The session of the agent that asks, when an agent does: refused, unless
    /// it is a lead, for what is under it or under nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// What [`WorktreesSetAside`] did, or would do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aside {
    /// It was set aside or, without a tip, it can be.
    pub ok: bool,
    /// What was done, or why it was not. Empty when it only can be.
    pub message: String,
    /// The repository's main checkout.
    #[serde(default)]
    pub repo: PathBuf,
    /// The worktree.
    #[serde(default)]
    pub path: PathBuf,
    /// Its branch, which stays.
    #[serde(default)]
    pub branch: String,
    /// The commit the branch is at.
    #[serde(default)]
    pub tip: String,
    /// The branch the work was for.
    #[serde(default)]
    pub base: Option<String>,
    /// How many commits that base does not have.
    #[serde(default)]
    pub ahead: u32,
    /// Who went on with the work, when it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_over: Option<crate::ui::TakenOver>,
    /// The command that takes the work up again.
    #[serde(default)]
    pub back: String,
    /// The mission this work was all of, which is closed with it: nobody
    /// coordinates it, and nothing else is left in it (ADR 0061).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closes: Option<String>,
}

/// What [`WorktreesTidy`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tidied {
    /// The worktree was removed.
    pub ok: bool,
    /// One or two sentences.
    pub message: String,
    /// What became of its branches, when the request asked for them.
    #[serde(default)]
    pub branches: Vec<BranchFate>,
}

/// A project volee ignores. A project is told by its main checkout, which
/// covers its worktrees.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IgnoredProject {
    /// The project's main checkout.
    pub path: PathBuf,
    /// Why it is ignored, in the words of whoever asked.
    #[serde(default)]
    pub reason: Option<String>,
}

/// A project with sessions, or an ignored one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRow {
    /// Its main checkout.
    pub path: PathBuf,
    /// Its display name.
    pub name: String,
    /// Whether volee ignores it.
    pub ignored: bool,
    /// Why it is ignored.
    #[serde(default)]
    pub reason: Option<String>,
    /// The sessions volee shows for it (none while it is ignored).
    pub sessions: usize,
}

/// The result of [`ProjectsList`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectList {
    /// Ignored projects first, then the ones with sessions.
    pub projects: Vec<ProjectRow>,
}

/// Parameters of [`ProjectsIgnore`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IgnoreProject {
    /// A directory of the project: its main checkout is ignored.
    pub path: PathBuf,
    /// Why, when it is worth saying.
    #[serde(default)]
    pub reason: Option<String>,
}

/// Parameters of [`ProjectsRestore`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRef {
    /// The project's main checkout, as listed.
    pub path: PathBuf,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decision_has_a_stable_json() {
        let allow: Decision = serde_json::from_str(r#"{"action":"allow","suggestion":0}"#).unwrap();
        assert_eq!(
            allow,
            Decision::Allow {
                suggestion: Some(0)
            }
        );
        let terminal = serde_json::to_string(&Decision::Terminal).unwrap();
        assert_eq!(terminal, r#"{"action":"terminal"}"#);
    }

    #[test]
    fn one_answer_per_question_in_order() {
        let questions = serde_json::json!([
            {"question": "Which port?", "options": [{"label": "8080"}]},
            {"question": "Which host?"}
        ]);
        let given = vec!["8080".to_owned(), " local ".to_owned()];
        let answers = answers_in_order(&questions, &given).expect("two for two");
        assert_eq!(answers["Which port?"], "8080");
        assert_eq!(answers["Which host?"], "local");
        let error = answers_in_order(&questions, &given[..1]).expect_err("one is missing");
        assert!(error.contains("2. Which host?"), "{error}");
        assert!(answers_in_order(&serde_json::Value::Null, &given).is_err());
    }

    #[test]
    fn the_number_of_a_choice_is_the_choice() {
        let ask = |labels: &[&str], several: bool, given: &str| {
            let options: Vec<_> = labels
                .iter()
                .map(|l| serde_json::json!({ "label": l }))
                .collect();
            let questions = serde_json::json!([
                {"question": "Q?", "multiSelect": several, "options": options}
            ]);
            answers_in_order(&questions, &[given.to_owned()]).map(|a| a["Q?"].clone())
        };
        assert_eq!(ask(&["yes", "no"], false, "1").as_deref(), Ok("yes"));
        assert_eq!(ask(&["yes", "no"], false, " 2 ").as_deref(), Ok("no"));
        assert_eq!(ask(&["a", "b", "c"], true, "1, 3").as_deref(), Ok("a, c"));
        // Words, a number no choice has, and a list where one is chosen.
        assert_eq!(ask(&["yes", "no"], false, "later").as_deref(), Ok("later"));
        assert_eq!(ask(&["yes", "no"], false, "3").as_deref(), Ok("3"));
        assert_eq!(ask(&["a", "b"], false, "1, 2").as_deref(), Ok("1, 2"));
        // Choices that are numbers: their own words win, the rest is not guessed.
        assert_eq!(ask(&["2", "4"], false, "2").as_deref(), Ok("2"));
        assert!(ask(&["2", "4"], false, "1").is_err());
        assert_eq!(ask(&["8080", "9090"], false, "8081").as_deref(), Ok("8081"));
    }

    #[test]
    fn a_short_id_is_the_random_end() {
        assert_eq!(short_id("01JFX3K8Q2ZR7M5N9P4TABCDEF"), "abcdef");
        assert_eq!(short_id("d1"), "d1");
    }
}
