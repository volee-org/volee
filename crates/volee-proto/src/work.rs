//! What a mission has to do (ADR 0061): its actions, the version it prepares,
//! and how an agent, the person or a lead changes them. All of it is written by
//! the daemon only: what a client says of them in a record is not read.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::methods::Method;
use crate::records::LaunchRecord;

/// How long a goal may be, in characters: one line of a screen.
pub const GOAL: usize = 120;

/// One thing asked of a mission.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    /// Its number in the mission, from 1. It does not change when the order does:
    /// the order is the one of the list.
    pub id: u32,
    /// What is wanted, in one line.
    pub goal: String,
    /// The whole words, when they are more than the goal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// Asked, or proposed.
    pub origin: Origin,
    /// Who asked or proposed.
    pub by: Asker,
    /// When, in milliseconds since the Unix epoch, as every time here.
    pub at: i64,
    /// Where it is.
    pub state: Step,
    /// The launch of the agent that does it, or did. On an action that is not
    /// started, the one it is on its way to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The launch of the agent that was said to get it, while it waits for that one:
    /// it goes to no other in silence. Not [`Self::agent`], which it is on its way to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<String>,
    /// The model it names: an agent of another one does not do it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort it names, the same way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Who started it, from the moment they did: one that waits for its agent
    /// has it already. What was asked starts by itself when the agent is free:
    /// then it is who asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_by: Option<Asker>,
    /// When they chose it, whenever its agent gets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_at: Option<i64>,
    /// When.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    /// Why its agent did not get it, or gives no sign of it. It is still to do,
    /// and nothing hands it over again by itself: somebody starts it again.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "in_words_of_now"
    )]
    pub missed: Option<String>,
    /// The [`Self::started_at`] of the launch that was said to have brought nobody:
    /// it is said once, and so is that its agent came after all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost_at: Option<i64>,
    /// When [`Self::missed`] was noted, and who is above told, if somebody is: they have
    /// had since then to go on. `None` until it is, a few seconds after the loss.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nobody_at: Option<i64>,
    /// Who said it is done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_by: Option<Asker>,
    /// When.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_at: Option<i64>,
    /// What came of it, in the words of who said it is done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// When its agent, at rest without a word, was reminded: once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reminded_at: Option<i64>,
    /// Since when the agent rests again without having said that it is done:
    /// "no result yet".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silent_at: Option<i64>,
    /// The key of the request that asked for it: the same request made twice asks
    /// for it once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// When the coordinator was told that it is asked: once, whatever becomes of
    /// that message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told_at: Option<i64>,
    /// The release of the version the mission prepares: always the last one,
    /// started only by the person or the lead above.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub release: bool,
    /// Its agent said that it is stuck on it, after two failed tries: it is not
    /// done, and [`Self::result`] is what that agent tried and saw.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stuck: bool,
    /// A fresh agent takes it: none that was there before does. It takes over
    /// what another one was stuck on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
}

/// Whether somebody asked for an action or an agent of the mission proposed it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// Asked: it starts when the agent is free.
    #[default]
    Asked,
    /// Proposed: it starts only when somebody chooses it.
    Proposed,
}

/// Where an action is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// Not started.
    #[default]
    Next,
    /// An agent does it.
    Doing,
    /// Somebody said it is done.
    Done,
}

/// Who asked, started or ended an action.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asker {
    /// The session of the agent; `None` for the person. For an action volee
    /// wrote itself it may be the word `volee`, which is no session:
    /// nothing is ever sent to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// What [`Action::missed`] says when a new agent was asked for, and none came: only that
/// it was not heard. It may wait on a question of its terminal.
pub const NEVER_CAME: &str = "volee has not heard from the new agent. If its tab is open, it may \
                              ask something there";

/// How volee said [`NEVER_CAME`] before: a database of then still has it.
const NEVER_CAME_BEFORE: &str = "it was launched, and never came";

/// Reads [`Action::missed`]: one reason has one text, whoever wrote it.
fn in_words_of_now<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    let missed = Option::<String>::deserialize(from)?;
    let is_before = |why: &str| why == NEVER_CAME_BEFORE;
    Ok(match missed {
        Some(why) if is_before(&why) => Some(NEVER_CAME.to_owned()),
        missed => missed,
    })
}

impl Action {
    /// Whether it is on its way to its agent, which did not get it yet.
    #[must_use]
    pub fn on_its_way(&self) -> bool {
        self.state == Step::Next && self.agent.is_some() && self.missed.is_none()
    }

    /// Whether a hand over gave it to its agent, at rest and without waking
    /// it (ADR 0085), and nothing was heard of it since.
    #[must_use]
    pub fn given_at_rest(&self) -> bool {
        let handed = (self.key.as_deref()).is_some_and(|key| key.starts_with(crate::hand::KEY));
        handed && self.state == Step::Doing && self.reminded_at.is_none()
    }

    /// The launch of the agent it waits for, while it is not on its way.
    #[must_use]
    pub fn waits_for(&self) -> Option<&str> {
        let waits = self.state == Step::Next && self.agent.is_none();
        self.named.as_deref().filter(|_| waits)
    }

    /// Who asked for it, started it and ended it.
    pub fn people(&mut self) -> impl Iterator<Item = &mut Asker> {
        let later = [&mut self.started_by, &mut self.done_by];
        std::iter::once(&mut self.by).chain(later.into_iter().flatten())
    }

    /// Why nobody has it, though an agent was asked for it, when that is sure: somebody
    /// has to give it again. `None` while an agent may have it, or still come.
    #[must_use]
    pub fn nobody_has_it(&self) -> Option<&str> {
        let why = self.missed.as_deref();
        why.filter(|why| {
            // Its launch may be open still: the agent it names is the one that never came.
            self.state == Step::Next && (self.agent.is_none() || *why == NEVER_CAME)
        })
    }

    /// Whether its agent is on it, or about to be: not once that agent rested
    /// without a word on what came of it.
    #[must_use]
    pub fn holds_its_agent(&self) -> bool {
        self.on_its_way() || self.state == Step::Doing && self.silent_at.is_none()
    }
}

impl Asker {
    /// The person.
    #[must_use]
    pub fn person() -> Self {
        Self::default()
    }

    /// The agent of `session`, called `name`.
    #[must_use]
    pub fn agent(session: &str, name: &str) -> Self {
        Self {
            session: Some(session.to_owned()),
            name: Some(name.to_owned()),
        }
    }

    /// Whether it is the person.
    #[must_use]
    pub const fn is_person(&self) -> bool {
        self.session.is_none()
    }

    /// In words: `you`, or the name of the agent.
    #[must_use]
    pub fn spoken(&self) -> String {
        match (&self.name, &self.session) {
            (Some(name), Some(_)) => name.clone(),
            (None, Some(session)) => session.chars().take(8).collect(),
            _ => "you".to_owned(),
        }
    }
}

/// The version a mission prepares. Its number may change until the release;
/// the name and the branch of the mission do not follow it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    /// The main checkout of the repository.
    pub repo: PathBuf,
    /// `0.25.1`, without the `v`.
    pub number: String,
    /// Whether the tags of the repository start with `v`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub v: bool,
    /// What volee knows of the tests of the mission: all of them `passed`, or some
    /// `failed`. `None`: it saw neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests: Option<String>,
    /// When that run started: what changed meanwhile is after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests_at: Option<i64>,
    /// The command that runs all of them where they failed: its pass clears that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests_clear: Option<String>,
    /// When the branch of the mission last changed: a commit or a delivery.
    /// Tests that ran before it say nothing of what is there now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_at: Option<i64>,
    /// Its worktree has changes nobody committed: they are not in what a
    /// release takes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loose: bool,
    /// When its release first started here, while no tag had its number: a tag
    /// that comes after that is the one of this release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began_at: Option<i64>,
    /// When the tag of its release was seen on `origin`, or here when there is
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tagged_at: Option<i64>,
    /// Its number has a tag, and its release did not start here before: volee
    /// does not say whose it is. This is the next number nobody took.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<String>,
}

impl Version {
    /// The tag of the release.
    #[must_use]
    pub fn tag(&self) -> String {
        format!("{}{}", if self.v { "v" } else { "" }, self.number)
    }
}

/// Whether the list of the actions of a version is closed: somebody started its
/// release, whether its agent has it yet or not.
#[must_use]
pub fn frozen(actions: &[Action]) -> bool {
    let started = |a: &Action| a.state != Step::Next || a.started_by.is_some();
    actions.iter().any(|a| a.release && started(a))
}

/// What somebody asked for, or chose, and that nobody said to be done: closing
/// the mission needs the person's word about it (ADR 0061). The release of a
/// version that is out is over, whatever its agent said. An action its agent was
/// stuck on is one of them until somebody took it over ([`stuck_left`]).
#[must_use]
pub fn undone(actions: &[Action], released: bool) -> Vec<&Action> {
    let wanted = |a: &Action| match a.state {
        Step::Done => is_stuck_left(actions, a),
        Step::Doing => true,
        Step::Next => a.started_by.is_some() || a.origin == Origin::Asked && !a.release,
    };
    let of = |a: &&Action| wanted(a) && !(a.release && released);
    actions.iter().filter(of).collect()
}

/// Whether `action` is one its agent was stuck on (`volee done --stuck`) that
/// nobody took over: the fresh action proposed for it was not done, or was
/// stuck too. Who may say that an action is done (its agent, the one above it,
/// the person) takes the mark away by saying so after all, with `volee done`:
/// only a second `--stuck` is refused.
fn is_stuck_left(actions: &[Action], action: &Action) -> bool {
    if !action.stuck || action.state != Step::Done {
        return false;
    }
    let key = format!("stuck-{}", action.id);
    let took = |other: &Action| {
        other.key.as_deref() == Some(&key) && other.state == Step::Done && !other.stuck
    };
    !actions.iter().any(took)
}

/// The actions an agent was stuck on that nobody took over: they are not done,
/// whatever ended after them.
#[must_use]
pub fn stuck_left(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| is_stuck_left(actions, action))
        .collect()
}

/// Those of [`undone`] that did not start. One in progress whose agent rests is
/// not there: the silence of an agent hides no work it committed.
#[must_use]
pub fn waiting(actions: &[Action]) -> Vec<&Action> {
    let mut left = undone(actions, false);
    left.retain(|action| action.state == Step::Next);
    left
}

/// Why closing `mission` waits for the word of the person about `undone`, as it
/// is shown, with the option that says it.
#[must_use]
pub fn drops(mission: &str, undone: &[&Action]) -> String {
    let mut lines = vec![crate::mission::NOT_CLOSED.to_owned()];
    lines.extend(undone.iter().map(|action| undone_line(action)));
    let ids: Vec<String> = undone.iter().map(|a| a.id.to_string()).collect();
    lines.push(format!(
        "To close anyway: {} mission close {mission} --undone {}",
        crate::command_name(),
        ids.join(",")
    ));
    lines.join("\n")
}

/// One of those, in a line.
#[must_use]
pub fn undone_line(action: &Action) -> String {
    let by = if action.by.is_person() {
        "the person".to_owned()
    } else {
        action.by.spoken()
    };
    let what = match action.state {
        Step::Done => "its agent was stuck on it and nobody took it over",
        Step::Doing => "no result given",
        Step::Next => "not started",
    };
    let goal = &action.goal;
    format!("Action {}, asked by {by}, {what}: {goal}", action.id)
}

/// What holds the release of a version back, one line each. What an agent
/// proposed does not, nor tests whose result nobody knows ([`tests_unknown`]).
#[must_use]
pub fn waits_for(actions: &[Action], version: &Version) -> Vec<String> {
    let count = |state: Step| {
        let wanted = |a: &Action| a.origin == Origin::Asked || a.started_by.is_some();
        let of = |a: &&Action| !a.release && a.state == state && wanted(a);
        actions.iter().filter(of).count()
    };
    // A proposed one that somebody started is work like the others.
    let doing = actions
        .iter()
        .filter(|a| !a.release && a.state == Step::Doing)
        .count();
    let mut waits = Vec::new();
    if let Some(next) = &version.instead {
        waits.push(out_already(&version.tag(), Some(next)));
    }
    if doing > 0 {
        waits.push(format!("{doing} in progress"));
    }
    if count(Step::Next) > 0 {
        waits.push(format!("{} asked and not started", count(Step::Next)));
    }
    if version.loose {
        waits.push("changes nobody committed".to_owned());
    }
    // There is nothing to test either.
    let Some(changed) = version.changed_at else {
        waits.push("nothing on its branch yet".to_owned());
        return waits;
    };
    if version.tests.as_deref() == Some("failed") && version.tests_at > Some(changed) {
        let clear = version
            .tests_clear
            .as_ref()
            .map_or_else(String::new, |all| {
                format!(": `{all}` clears that, once it passes at the root of the worktree")
            });
        waits.push(format!("the last tests failed{clear}"));
    }
    waits
}

/// What is said of a version whose tag is there, and whose release did not start
/// in volee before: `next` is the number after it.
#[must_use]
pub fn out_already(tag: &str, next: Option<&str>) -> String {
    let next = next.unwrap_or("another number");
    format!("{tag} is out, and this mission did not release it here: close it, or take {next}")
}

/// Why nobody knows whether the tests pass on what is there now; `None` when
/// volee saw them pass, or fail, or when there is nothing to test yet.
#[must_use]
pub fn tests_unknown(version: &Version) -> Option<String> {
    let changed = version.changed_at?;
    let why = match version.tests.as_deref() {
        None => "no run of all of them seen",
        // Something that changes while they run is after them.
        Some(_) if version.tests_at <= Some(changed) => {
            "no run of all of them seen since the last change"
        }
        Some(_) => return None,
    };
    Some(why.to_owned())
}

/// The first line of `words` that says something, cut to a line of a screen.
#[must_use]
pub fn one_line(words: &str) -> String {
    let line = words
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if line.chars().count() <= GOAL {
        return line;
    }
    let mut cut: String = line.chars().take(GOAL - 1).collect();
    if let Some(at) = cut.rfind(' ').filter(|at| *at > GOAL / 2) {
        cut.truncate(at);
    }
    cut.push('…');
    cut
}

/// Words that say nothing of the subject, in English and in French.
const EMPTY: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "at", "for", "and", "or", "with", "that", "is",
    "are", "it", "its", "my", "our", "this", "do", "does", "why", "how", "what", "where", "when",
    "which", "le", "la", "les", "un", "une", "des", "du", "de", "d", "l", "s", "n", "c", "qu",
    "que", "qui", "et", "ou", "au", "aux", "en", "dans", "pour", "avec", "est", "sont", "ce", "se",
    "ses", "son", "sa", "pourquoi", "comment", "quoi", "quel", "quelle", "quand",
];

/// A name for a mission or an agent, from the words of what is asked: up to
/// four of the first sentence, in lower case, without accents. `work` when it
/// holds none.
#[must_use]
pub fn name_from(words: &str) -> String {
    let line = one_line(words);
    let ends = |at: usize, c: char| {
        let next = line[at + c.len_utf8()..].chars().next();
        matches!(c, '?' | '!' | ';') || c == '.' && next.is_none_or(char::is_whitespace)
    };
    let end = line.char_indices().find(|(at, c)| ends(*at, *c));
    let bare: String = line[..end.map_or(line.len(), |(at, _)| at)]
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect();
    let mut name = String::new();
    let kept = bare
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty() && !EMPTY.contains(word));
    for word in kept.take(4) {
        if name.len() + word.len() > 30 {
            break;
        }
        if !name.is_empty() {
            name.push('-');
        }
        name.push_str(word);
    }
    if name.is_empty() {
        "work".to_owned()
    } else {
        name
    }
}

/// The branch of a mission as an interface shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeCard {
    /// The main checkout of the repository.
    pub repo: PathBuf,
    /// `mission/<name>`.
    pub branch: String,
    /// Its worktree.
    pub folder: PathBuf,
    /// Whether it has a commit or a change: before that, nobody has to be told
    /// that there is a branch.
    #[serde(default)]
    pub shown: bool,
}

/// The version of a mission as an interface shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionCard {
    /// The version, with its tests and its tag.
    pub version: Version,
    /// Its release started, or it is out: the list is closed.
    #[serde(default)]
    pub frozen: bool,
    /// What holds its release back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits_for: Vec<String>,
    /// Why nobody knows whether its tests pass, when that is so: the release may
    /// start, once whoever starts it read that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests_unknown: Option<String>,
}

impl VersionCard {
    /// The card of `version`, whose mission has `actions`.
    #[must_use]
    pub fn of(version: Version, actions: &[Action]) -> Self {
        Self {
            frozen: frozen(actions) || version.tagged_at.is_some(),
            waits_for: waits_for(actions, &version),
            tests_unknown: tests_unknown(&version),
            version,
        }
    }

    /// Whether nothing holds its release back. Its tests may not be known.
    #[must_use]
    pub fn can_release(&self) -> bool {
        self.waits_for.is_empty() && !self.frozen
    }

    /// Whether nothing holds its release back, and volee saw its tests pass
    /// since the last change.
    #[must_use]
    pub fn ready(&self) -> bool {
        self.can_release() && self.tests_unknown.is_none()
    }

    /// Whether its tag is on `origin`: the mission can be closed.
    #[must_use]
    pub const fn released(&self) -> bool {
        self.version.tagged_at.is_some()
    }
}

/// An agent says that its action is done, and what could come next; or the
/// person, or the lead above, says it of the action of another.
#[derive(Debug, Clone, Copy)]
pub struct MissionDone;

impl Method for MissionDone {
    const NAME: &'static str = "mission.done";
    type Params = DoneParams;
    type Output = Answer;
}

/// Parameters of [`MissionDone`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoneParams {
    /// What came of it.
    pub result: String,
    /// What the caller proposes next, a goal each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<String>,
    /// The action. Without it, the only one the caller ever had there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ActionRef>,
    /// The session of the agent that asks, as it says. The daemon also reads
    /// the caller's process, and believes that first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// The agent is stuck on it after two failed tries: `result` is what it
    /// tried and what it saw. The action is then marked stuck, not done.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stuck: bool,
}

/// One action of one mission.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionRef {
    /// The mission.
    pub mission: String,
    /// The number of the action.
    pub id: u32,
}

/// Something wrong in a repository, for its next version: an action asked of the
/// open mission of that version, or a mission opened for it. Any agent may ask;
/// it gives it no other right there.
#[derive(Debug, Clone, Copy)]
pub struct MissionFix;

impl Method for MissionFix {
    const NAME: &'static str = "mission.fix";
    type Params = FixParams;
    type Output = Answer;
}

/// Parameters of [`MissionFix`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixParams {
    /// The repository.
    pub repo: PathBuf,
    /// What is wrong.
    pub words: String,
    /// The model the caller names, when it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort it names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The session of the agent that asks, as it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Another one for each request ([`Action::key`]). Empty: none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
}

/// Changes what a mission has to do: the person, the lead above it, or its
/// coordinator (who does not start a release).
#[derive(Debug, Clone, Copy)]
pub struct MissionAct;

impl Method for MissionAct {
    const NAME: &'static str = "mission.act";
    type Params = ActParams;
    type Output = Answer;
}

/// Parameters of [`MissionAct`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActParams {
    /// The mission.
    pub mission: String,
    /// What to do.
    pub what: Change,
    /// The session of the agent that asks, as it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Another one for each request ([`Action::key`]). Empty: none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
}

/// One change to what a mission has to do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Change {
    /// Asks for one more action. It starts when the agent is free.
    Ask {
        /// What is wanted.
        words: String,
        /// The model named, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// The effort named, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
        /// It cannot wait: a new agent does it beside the one at work.
        #[serde(default)]
        now: bool,
    },
    /// Starts one, asked or proposed, or the release.
    Start {
        /// Its number.
        id: u32,
        /// The model named for it now, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// The effort named for it now, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
        /// It cannot wait for the agent at work.
        #[serde(default)]
        now: bool,
        /// For a release: whoever starts it read that its tests are not known.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        untested: bool,
    },
    /// Takes one that is not done out of the list. The release goes back to
    /// waiting, and the list opens again.
    Drop {
        /// Its number.
        id: u32,
    },
    /// Puts one that did not start before another, or last.
    Move {
        /// Its number.
        id: u32,
        /// The one it goes before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        before: Option<u32>,
    },
    /// Changes the number of the version the mission prepares.
    Version {
        /// `0.26.0`.
        number: String,
    },
}

/// Gives a mission another name to show (ADR 0068): the person, or the lead above
/// it. Its branch, its folder and what is written of it keep the name it was
/// opened with, which still means it.
#[derive(Debug, Clone, Copy)]
pub struct MissionRename;

impl Method for MissionRename {
    const NAME: &'static str = "mission.rename";
    type Params = RenameParams;
    type Output = Answer;
}

/// Parameters of [`MissionRename`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameParams {
    /// The mission, by any of its names.
    pub mission: String,
    /// The new name.
    pub name: String,
    /// The session of the agent that asks, as it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// Gives a lead another name to show: only the person, an agent is refused. Its
/// session, its role, its missions, its messages and its links keep what they have,
/// and every name it had still means it. On the session of a coordinator, it is its
/// mission that is renamed, as [`MissionRename`] does.
#[derive(Debug, Clone, Copy)]
pub struct LeadRename;

impl Method for LeadRename {
    const NAME: &'static str = "lead.rename";
    type Params = LeadRenameParams;
    type Output = Answer;
}

/// Parameters of [`LeadRename`]. The answer says in one line why nothing was done:
/// `a lead is called billing already: choose another name`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadRenameParams {
    /// The lead: the id of its session, the start of that id, or any of its names.
    pub session_id: String,
    /// The new name.
    pub name: String,
    /// The session of the agent that asks, as it says: it is refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// How long a name may be.
pub const LONGEST_NAME: usize = 40;

/// Whether `name` can name a mission or an agent: it is also the name of a session,
/// a branch and a folder.
pub fn check_name(name: &str) -> Result<(), String> {
    let good = !name.is_empty()
        && name.len() <= LONGEST_NAME
        && !name.starts_with(['-', '.'])
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    good.then_some(()).ok_or_else(|| {
        format!(
            "a name is up to {LONGEST_NAME} letters, digits, `-`, `_` or `.`, and starts with \
             neither `-` nor `.`"
        )
    })
}

/// What came of [`MissionDone`], [`MissionFix`], [`MissionAct`], [`MissionRename`] or
/// [`LeadRename`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// Whether it was done.
    pub ok: bool,
    /// What happened, or why nothing did.
    pub message: String,
    /// The action it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ActionRef>,
    /// Whether the mission was opened for it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub opened: bool,
    /// The agent the caller has to launch for it: the daemon starts none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<Box<NewAgent>>,
}

/// An agent an action needs, for the client to launch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewAgent {
    /// Its launch: name, mission, action, folder and task are set. The client
    /// gives it an id and its options.
    pub record: LaunchRecord,
    /// The words of the action alone, from which the model and the effort are
    /// chosen: its task also holds what came before.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// Whether those words are of an agent that leads nothing, and that nobody
    /// above said yes to: they never choose the most.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_outside: bool,
    /// The model the action names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The effort it names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The session at rest, with everything delivered, to release first: the new
    /// agent then works in the worktree of the mission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_first: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rename_of_a_lead_is_asked_with_its_session_and_a_name() {
        assert_eq!(LeadRename::NAME, "lead.rename");
        let asked: LeadRenameParams =
            serde_json::from_str(r#"{"session_id":"aaaaaaaa-1","name":"billing"}"#).unwrap();
        assert_eq!(asked.session_id, "aaaaaaaa-1");
        assert_eq!(asked.name, "billing");
        assert_eq!(asked.by, None);
        assert_eq!(
            serde_json::to_string(&asked).unwrap(),
            r#"{"session_id":"aaaaaaaa-1","name":"billing"}"#
        );
    }

    #[test]
    fn nobody_has_an_action_whose_new_agent_never_came() {
        let of = |agent: Option<&str>, missed: Option<&str>, state| {
            let action = Action {
                agent: agent.map(str::to_owned),
                missed: missed.map(str::to_owned),
                state,
                ..Action::default()
            };
            action.nobody_has_it().map(str::to_owned)
        };
        let never = Some(NEVER_CAME.to_owned());
        assert_eq!(of(None, Some(NEVER_CAME), Step::Next), never);
        assert_eq!(of(Some("w"), Some(NEVER_CAME), Step::Next), never);
        assert!(of(None, Some("its agent is gone"), Step::Next).is_some());
        // That one may have it.
        assert_eq!(of(Some("w"), Some("it may run"), Step::Next), None);
        assert_eq!(of(None, None, Step::Next), None, "it only waits");
        assert_eq!(of(None, Some(NEVER_CAME), Step::Done), None);
    }

    fn action(id: u32, origin: Origin, state: Step) -> Action {
        Action {
            id,
            origin,
            state,
            ..Action::default()
        }
    }

    #[test]
    fn an_action_its_agent_was_stuck_on_is_not_done_until_it_is_taken_over() {
        let stuck = |id| Action {
            stuck: true,
            ..action(id, Origin::Asked, Step::Done)
        };
        let ids = |actions: &[Action]| -> Vec<u32> {
            undone(actions, false).iter().map(|a| a.id).collect()
        };
        // Whatever ended after it: it is still not done.
        let later = vec![
            action(1, Origin::Asked, Step::Done),
            stuck(2),
            action(3, Origin::Asked, Step::Done),
        ];
        assert_eq!(ids(&later), [2]);
        let line = undone_line(&later[1]);
        assert!(line.contains("its agent was stuck on it"), "{line}");
        // The fresh action proposed for it, while nobody did it, changes nothing.
        let take = |state| Action {
            key: Some("stuck-2".to_owned()),
            fresh: true,
            ..action(4, Origin::Proposed, state)
        };
        let mut proposed = later.clone();
        proposed.push(take(Step::Next));
        assert_eq!(ids(&proposed), [2]);
        // Started: both are owed.
        let mut started = later.clone();
        started.push(take(Step::Doing));
        assert_eq!(ids(&started), [2, 4]);
        // Done by the fresh agent: taken over.
        let mut taken = later.clone();
        taken.push(take(Step::Done));
        assert_eq!(ids(&taken), Vec::<u32>::new());
        // The fresh agent was stuck too: neither is done.
        let mut again = later.clone();
        again.push(Action {
            stuck: true,
            ..take(Step::Done)
        });
        assert_eq!(ids(&again), [2, 4]);
        // The person said it is done after all (`volee done` without `--stuck`).
        let mut said = later;
        said[1].stuck = false;
        assert_eq!(ids(&said), Vec::<u32>::new());
    }

    /// What holds a version back, why its tests are not known, and whether it is
    /// ready.
    fn told(actions: &[Action], version: Version) -> (Vec<String>, Option<String>, bool) {
        let card = VersionCard::of(version, actions);
        assert_eq!(card.can_release(), card.waits_for.is_empty());
        let ready = card.ready();
        (card.waits_for, card.tests_unknown, ready)
    }

    fn tested(tests: Option<&str>, tests_at: i64) -> Version {
        Version {
            tests: tests.map(str::to_owned),
            tests_at: tests.map(|_| tests_at),
            changed_at: Some(10),
            ..Version::default()
        }
    }

    #[test]
    fn a_version_is_ready_once_nothing_asked_waits_and_the_tests_passed() {
        let mut actions = vec![
            action(1, Origin::Asked, Step::Done),
            action(2, Origin::Proposed, Step::Next),
            Action {
                release: true,
                ..action(3, Origin::Proposed, Step::Next)
            },
        ];
        let passed = || tested(Some("passed"), 20);
        assert_eq!(told(&actions, passed()), (vec![], None, true));
        let failed = Version {
            tests_clear: Some("cargo test --workspace".to_owned()),
            ..tested(Some("failed"), 20)
        };
        let why = "the last tests failed: `cargo test --workspace` clears that, once it passes at \
                   the root of the worktree";
        assert_eq!(told(&actions, failed), (vec![why.to_owned()], None, false));
        actions[1].state = Step::Doing;
        actions.push(action(4, Origin::Asked, Step::Next));
        assert_eq!(
            told(&actions, passed()).0,
            ["1 in progress", "1 asked and not started"]
        );
    }

    #[test]
    fn tests_nobody_knows_hold_no_release_back_and_are_never_ready() {
        for (version, why) in [
            (tested(None, 0), "no run of all of them seen"),
            (
                tested(Some("passed"), 9),
                "no run of all of them seen since the last change",
            ),
            // What failed may be right by now.
            (
                tested(Some("failed"), 9),
                "no run of all of them seen since the last change",
            ),
            // Something that changes while they run is after them.
            (
                tested(Some("passed"), 10),
                "no run of all of them seen since the last change",
            ),
        ] {
            assert_eq!(told(&[], version), (vec![], Some(why.to_owned()), false));
        }
    }

    #[test]
    fn a_version_needs_something_committed_on_its_branch() {
        let nothing = Version {
            changed_at: None,
            ..tested(Some("passed"), 5)
        };
        assert_eq!(
            told(&[], nothing),
            (vec!["nothing on its branch yet".to_owned()], None, false)
        );
        let loose = Version {
            loose: true,
            ..tested(Some("passed"), 20)
        };
        assert_eq!(told(&[], loose).0, ["changes nobody committed"]);
    }

    #[test]
    fn the_list_closes_when_the_release_starts() {
        let mut release = Action {
            release: true,
            ..action(1, Origin::Proposed, Step::Next)
        };
        assert!(!frozen(std::slice::from_ref(&release)));
        release.state = Step::Doing;
        assert!(frozen(std::slice::from_ref(&release)));
    }

    #[test]
    fn a_goal_is_the_first_line_that_says_something() {
        assert_eq!(one_line("\n  Fix  the\tcart \nmore"), "Fix the cart");
        let long = one_line(&"word ".repeat(60));
        assert!(long.chars().count() <= GOAL && long.ends_with("word…"));
        assert_eq!(one_line(&"é".repeat(300)).chars().count(), GOAL);
        assert_eq!(one_line("  \n"), "");
    }

    #[test]
    fn a_name_comes_from_the_words_that_say_the_subject() {
        for (words, name) in [
            ("Fix the cart that loses its items", "fix-cart-loses-items"),
            ("Écarte l'aperçu à l'arrêt", "ecarte-apercu-arret"),
            ("  \n?!", "work"),
            ("../../etc; rm -rf ~", "etc"),
            (
                "Why is the checkout slow? Look at the cart.",
                "checkout-slow",
            ),
            ("Pourquoi v1.2 est lente. Regarde", "v1-2-lente"),
            ("日本語", "work"),
        ] {
            assert_eq!(name_from(words), name, "{words}");
        }
        let long = "x".repeat(80);
        assert_eq!(name_from(&long), "work");
        assert_eq!(name_from(&format!("fix {long}")), "fix");
    }

    #[test]
    fn the_person_and_an_agent_are_named() {
        assert_eq!(Asker::person().spoken(), "you");
        assert_eq!(Asker::agent("0123456789", "boss").spoken(), "boss");
    }
}
