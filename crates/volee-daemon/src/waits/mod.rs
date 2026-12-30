//! Who waits for the person with no question volee holds (ADR 0065).
//!
//! Three facts, each from the hook events:
//!
//! - an agent **said so**: `volee waits "<why>"`, kept until the person speaks to
//!   it, it ends a later turn of the agent above it, or it says that it is over;
//! - its last words **say so** ([`words`]): a deduction, from its last message
//!   only, kept until it says something else or the person sets it aside;
//! - a question of its question tool has **no answer and no hold** any more.
//!
//! [`mark`] puts them on the agents of a snapshot. Nothing is typed, and what
//! answers them is a message of the person (ADR 0051).

pub(crate) mod old;
pub(crate) mod unlisted;
pub(crate) mod words;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use volee_core::state::{AgentState, InputRequest};
use volee_proto::act::{Acted, DecideParams, Decision};
use volee_proto::letters::{Letter, LetterState, SendLetter};
use volee_proto::methods::{AgentCard, AgentsView};
use volee_proto::ui::{
    AsksAbove, DecisionCard, DecisionKind, MissionCard, Place, Settled, Snapshot, UiAgent,
    WaitsForPerson,
};
use volee_proto::waits::{
    DeclareWait, Lapsed, Lost, MAX_WHY, SetWaitAside, Unanswered, unanswered,
};
use volee_proto::work::{Action, Step as ActionStep};
use volee_store::{NewJournalEntry, Store, StoreError, WentOn};

use crate::acts::{caller_of, now_ms};
use crate::delegation::{self, Caller};
use crate::digest::Digest;
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;
use words::Speaks;

/// The prefix of the card of a question whose hold ended.
pub(crate) const CARD_PREFIX: &str = "lapsed:";
/// Where the store keeps [`Kept`].
const KEY: &str = "waits";
/// What was kept longer than this is forgotten: an answer, and what was set
/// aside for an agent that is no longer shown.
const KEPT_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// How long after a question was asked it may have neither a card nor an
/// answer without being taken for lapsed.
const SETTLES_MS: i64 = 5_000;

/// Who started a turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Opener {
    /// The person, in its terminal or from volee.
    #[default]
    Person,
    /// The task it was started with: the person's, or that of who launched it.
    Task,
    /// volee (a report, a reminder) or Claude Code (a task that ended).
    Machine,
    /// Another agent.
    Agent,
}

/// Claude Code's envelope around what comes from another session.
const ENVELOPE: &str = "<cross-session-message";
/// What it may write before it.
const WRAPPED: &str = "Another Claude session";

/// The attributes and the words of an [`ENVELOPE`], when `prompt` is one.
fn envelope(prompt: &str) -> Option<(&str, &str)> {
    let text = prompt.trim_start();
    if !text.starts_with(ENVELOPE) && !text.starts_with(WRAPPED) {
        return None;
    }
    let (_, inside) = text.split_once(ENVELOPE)?;
    inside.split_once('>')
}

/// The name the envelope gives to the session that wrote.
fn named(attributes: &str) -> Option<&str> {
    let (_, after) = attributes.split_once("from-name=\"")?;
    let (name, _) = after.split_once('"')?;
    Some(name).filter(|name| !name.is_empty())
}

/// The name of the agent that wrote `prompt`, when an agent did and says it.
pub(crate) fn writer(prompt: &str) -> Option<String> {
    if let Some(name) = envelope(prompt).and_then(|(attributes, _)| named(attributes)) {
        return Some(name.to_owned());
    }
    let words = envelope(prompt).map_or(prompt, |(_, words)| words);
    let first = words.trim_start().lines().next()?;
    let (from, _) = first.split_once(crate::actions::fix::FROM_AN_AGENT)?;
    let name = from.split_once('"')?.1.strip_suffix('"')?;
    Some(name.to_owned())
}

impl Opener {
    /// Who wrote `prompt`. Who carries the words says it first: an agent may
    /// quote what volee signs the person's with.
    pub(crate) fn of(prompt: &str, first: bool) -> Self {
        use crate::actions::fix::{FROM_AN_AGENT, FROM_THE_PERSON, MARK};
        let inside = envelope(prompt);
        // volee has no name to give there.
        if inside.is_some_and(|(attributes, _)| named(attributes).is_some()) {
            return Self::Agent;
        }
        let text = inside.map_or(prompt, |(_, words)| words).trim_start();
        let said = text.lines().next().unwrap_or_default();
        let body = text
            .split_once("</cross-session-message>")
            .map_or(text, |(words, _)| words);
        let signed = body.trim_end().rsplit('\n').next().unwrap_or_default();
        let machine = ["<task-notification", "<system-reminder", "<local-"];
        if text.starts_with(FROM_THE_PERSON) {
            Self::Person
        } else if said.contains(FROM_AN_AGENT) {
            Self::Agent
        } else if signed.starts_with(MARK)
            || text.starts_with(crate::reports::LETTER)
            || machine.iter().any(|start| text.starts_with(start))
        {
            Self::Machine
        } else if inside.is_some() {
            Self::Agent
        } else if first {
            Self::Task
        } else {
            Self::Person
        }
    }

    pub(crate) fn is_the_person(self) -> bool {
        matches!(self, Self::Person | Self::Task)
    }

    /// Whether a turn `self` started speaks to `other` once they write in it.
    pub(crate) fn yields_to(self, other: Self) -> bool {
        let rank = |opener: Self| match opener {
            Self::Machine => 0,
            Self::Agent => 1,
            Self::Task | Self::Person => 2,
        };
        rank(other) > rank(self)
    }
}

/// The turn whose last words are read.
pub(crate) struct Turn<'a> {
    /// Who it speaks to.
    pub(crate) opener: Opener,
    /// The name of the agent that started it.
    pub(crate) writer: Option<&'a str>,
    /// The questions it sent to other agents.
    pub(crate) sent: &'a [String],
}

impl Turn<'_> {
    /// Whether something shows that the question its `words` end with is for
    /// another agent: it was sent to one, or it names one. What answers the person
    /// is for them.
    fn asked_an_agent(&self, words: &str, found: &words::Found) -> bool {
        let sent = |asked: &String| words::is_the_same_question(asked, &found.sentence);
        !self.opener.is_the_person()
            && (words::asks_an_agent(words, self.writer) || self.sent.iter().any(sent))
    }
}

/// What the last words of an agent say of the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Said {
    /// When it first said it.
    pub(crate) at: i64,
    /// Its sentence.
    pub(crate) why: String,
    /// Who it was speaking to.
    to: Opener,
    /// It is only the question its message ends with.
    #[serde(default)]
    asks: bool,
}

impl Said {
    /// What `words`, the last of `turn`, say. A task left running changes nothing: when
    /// it ends, the agent has another turn, whose last words count.
    pub(crate) fn read(words: &str, turn: &Turn<'_>, at: i64) -> Option<Self> {
        let opener = turn.opener;
        let to = match opener {
            Opener::Agent => Speaks::ToAnAgent,
            _ => Speaks::ToThePerson,
        };
        let found = words::waits_for_the_person(words, to, words::login())
            .filter(|found| !(found.asks && turn.asked_an_agent(words, found)))?;
        Some(Self {
            at,
            why: found.sentence,
            to: opener,
            asks: found.asks,
        })
    }

    /// The same, said first at `at`.
    pub(crate) fn since(self, at: i64) -> Self {
        Self { at, ..self }
    }

    /// Whether the agent above has it first: a question at the end of a turn is in
    /// the report that one gets, unless the person spoke to the agent.
    fn is_for_above(&self, has_parent: bool) -> bool {
        self.asks && has_parent && self.to != Opener::Person
    }
}

/// A question of the question tool, as it was asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Asked {
    pub(crate) seq: i64,
    pub(crate) at: i64,
    pub(crate) input: Value,
    /// Its session started again since: no dialog shows it any more.
    #[serde(default)]
    pub(crate) cut: bool,
}

/// What an agent declared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Declared {
    at: i64,
    why: String,
}

/// An answer the person gave to a question whose hold had ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Answered {
    /// When the question was asked.
    asked: i64,
    /// The key of the message that carries the answer.
    key: String,
    /// The answers, by question, to be sent again if it is lost.
    #[serde(default)]
    answers: BTreeMap<String, String>,
    /// How many were lost before it.
    #[serde(default)]
    lost: u32,
}

/// What no hook event says, by session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Kept {
    declared: BTreeMap<String, Declared>,
    /// The `since` of the wait the person set aside.
    aside: BTreeMap<String, i64>,
    /// The same for a doubt (ADR 0063), which may have begun at the same moment: it
    /// ends once the work goes on elsewhere, so nobody inherits it.
    doubts: BTreeMap<String, i64>,
    /// The last question answered by a message.
    answered: BTreeMap<String, Answered>,
    /// The `since` of the wait the person brought back: volee does not set that
    /// one aside by itself (ADR 0079, 5.13).
    back: BTreeMap<String, i64>,
    /// The `since` of the wait volee set aside by itself (ADR 0079, 5.13): it is
    /// in [`Self::aside`] too, and nobody looked at it. Such a wait still keeps
    /// volee from closing its mission by itself.
    forgot: BTreeMap<String, i64>,
}

impl Kept {
    pub(crate) fn read(store: &Store) -> Self {
        let text = store.meta(KEY).unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read who waits for the person");
            None
        });
        text.and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Gives what was kept to the sessions that have the work now (ADR 0063).
    /// Whether something moved.
    pub(crate) fn carry(store: &Store, ways: &crate::follow::Ways) -> Result<bool, StoreError> {
        let mut kept = Self::read(store);
        let declared = ways.take(&mut kept.declared);
        let aside = ways.take(&mut kept.aside);
        let answered = ways.take(&mut kept.answered);
        let back = ways.take(&mut kept.back);
        let forgot = ways.take(&mut kept.forgot);
        if declared.is_empty() && aside.is_empty() && answered.is_empty() && back.is_empty() {
            return Ok(false);
        }
        for (session, said) in declared {
            let end = ways.end(&session).to_owned();
            kept.declared.entry(end).or_insert(said);
        }
        for (session, since) in aside {
            kept.aside
                .entry(ways.end(&session).to_owned())
                .or_insert(since);
        }
        for (session, answer) in answered {
            let end = ways.end(&session).to_owned();
            kept.answered.entry(end).or_insert(answer);
        }
        for (session, since) in back {
            kept.back
                .entry(ways.end(&session).to_owned())
                .or_insert(since);
        }
        for (session, since) in forgot {
            kept.forgot
                .entry(ways.end(&session).to_owned())
                .or_insert(since);
        }
        kept.write(store, now_ms())?;
        Ok(true)
    }

    /// The person does not want to be told of what waits since `since`, a doubt or
    /// something else.
    fn put_aside(&mut self, session: String, since: i64, doubt: bool) {
        // They looked at it: it is no longer one volee forgot by itself.
        self.forgot.remove(&session);
        let kept = if doubt {
            &mut self.doubts
        } else {
            &mut self.aside
        };
        kept.insert(session, since);
    }

    /// volee sets aside, by itself, what waits since `since` (ADR 0079, 5.13):
    /// hidden as what the person sets aside is, and remembered as nobody's look.
    pub(super) fn forget(&mut self, session: String, since: i64) {
        self.put_aside(session.clone(), since, false);
        self.forgot.insert(session, since);
    }

    /// Forgets what was set aside for the agents that are no longer `shown`, once
    /// the wait it names began longer ago than [`KEPT_MS`]. Whether something went.
    ///
    /// A mark names a wait by when it began, so its age says nothing of when the
    /// mark was written: while the agent is shown, its wait may be too, and a mark
    /// that went would bring it back (and volee would set it aside again, every
    /// round). What an agent declared and what the person brought back are never
    /// forgotten here: ADR 0079, 5.13, promises both whatever their age, and each
    /// is one small entry per agent that used it.
    pub(crate) fn forget_gone(&mut self, shown: &HashSet<&str>, now: i64) -> bool {
        let before = self.aside.len() + self.doubts.len();
        let stays = |session: &String, since: &mut i64| {
            shown.contains(session.as_str()) || now - *since < KEPT_MS
        };
        self.aside.retain(stays);
        self.doubts.retain(stays);
        before != self.aside.len() + self.doubts.len()
    }

    fn write(mut self, store: &Store, now: i64) -> Result<(), StoreError> {
        // What volee forgot goes with the wait it was about.
        let aside = &self.aside;
        (self.forgot).retain(|session, since| aside.get(session) == Some(since));
        // Only an answer has an age of its own: the marks of a wait stay while
        // their agent is shown ([`Self::forget_gone`]).
        self.answered
            .retain(|_, answer| now - answer.asked < KEPT_MS);
        store.set_meta(KEY, &serde_json::to_string(&self).unwrap_or_default())
    }

    /// What `session` waits for, whatever it does now, and whether the agent above
    /// it has that first. `above` is the name of
    /// the agent above it. `asked` is when it last asked for an opinion: in that
    /// turn it said what it would like of the person, and that it goes on without
    /// (ADR 0072), so its words are no guess to make.
    fn seems(
        &self,
        session: &str,
        has_parent: bool,
        above: Option<&str>,
        digest: &Digest,
        asked: Option<i64>,
    ) -> Option<(WaitsForPerson, bool)> {
        // The person spoke, or a turn the one above started since has ended
        // and it did not say it again.
        let heard = |at: i64| {
            digest.person_at.is_some_and(|person| person > at)
                || above.is_some_and(|name| digest.heeded(name).is_some_and(|began| began > at))
        };
        let declared = self.declared.get(session).filter(|said| !heard(said.at));
        let declared = declared.map(|said| {
            let wait = WaitsForPerson {
                since: said.at,
                why: said.why.clone(),
                declared: true,
            };
            (wait, false)
        });
        let deduced = || {
            let said = digest.waits.as_ref()?;
            if asked.is_some_and(|asked| asked >= digest.turn_began()) {
                return None;
            }
            let wait = WaitsForPerson {
                since: said.at,
                why: said.why.clone(),
                declared: false,
            };
            Some((wait, said.is_for_above(has_parent)))
        };
        declared.or_else(deduced)
    }

    /// [`Self::seems`], unless that very wait was set aside.
    fn wait(
        &self,
        session: &str,
        has_parent: bool,
        above: Option<&str>,
        digest: &Digest,
        asked: Option<i64>,
    ) -> Option<(WaitsForPerson, bool)> {
        self.seems(session, has_parent, above, digest, asked)
            .filter(|(wait, _)| self.aside.get(session) != Some(&wait.since))
    }

    /// Since when `session` seems to wait for the person, when that very wait
    /// was set aside by volee itself and by nobody since.
    fn forgotten(
        &self,
        session: &str,
        has_parent: bool,
        above: Option<&str>,
        digest: &Digest,
        asked: Option<i64>,
    ) -> Option<i64> {
        let since = *self.forgot.get(session)?;
        let (wait, for_above) = self.seems(session, has_parent, above, digest, asked)?;
        (!for_above && wait.since == since && self.aside.get(session) == Some(&since))
            .then_some(since)
    }
}

/// Whether it is at rest, or its session ended while it was.
fn rests(agent: &UiAgent) -> bool {
    !agent.alive
        || matches!(
            agent.state,
            None | Some(AgentState::Idle | AgentState::Done)
        )
}

/// Whether a message of the person is on its way to it.
pub(crate) fn answered(agent: &UiAgent) -> bool {
    agent.letter.as_ref().is_some_and(|letter| {
        letter.from.is_none() && matches!(letter.state, LetterState::Waiting | LetterState::Sent)
    })
}

/// Whether somebody ended it on purpose, or its work is over: nobody waits.
fn is_over(agent: &UiAgent, closed: bool) -> bool {
    agent.ended.is_some() || agent.left_by.is_some() || closed
}

/// What [`mark`] reads.
pub(crate) struct Scene<'a> {
    pub(crate) decisions: &'a [DecisionCard],
    pub(crate) settled: &'a [Settled],
    pub(crate) kept: &'a Kept,
    pub(crate) missions: &'a [MissionCard],
    /// Whether a mission is closed.
    pub(crate) closed: &'a dyn Fn(&str) -> bool,
    pub(crate) digest: &'a dyn Fn(&str) -> Arc<Digest>,
    /// When the process of a session started, when Claude Code says it.
    pub(crate) started: &'a dyn Fn(&str) -> Option<i64>,
    /// The message left with a key.
    pub(crate) letter: &'a dyn Fn(&str) -> Option<Letter>,
    /// When a session last asked for an opinion, whatever became of it.
    pub(crate) asked: &'a dyn Fn(&str) -> Option<i64>,
    pub(crate) now: i64,
}

impl Scene<'_> {
    /// Whether the action of `agent` got its result since `began`, and it has none
    /// left to do.
    fn has_its_result(&self, agent: &UiAgent, began: i64) -> bool {
        let open = self.missions.iter().filter(|m| m.closed_on.is_none());
        let its = open.flat_map(|mission| &mission.actions);
        let mut its = its.filter(|a| a.agent.is_some() && a.agent == agent.launch);
        let done = |a: &Action| a.done_at.is_some_and(|at| at >= began);
        its.clone().any(done) && !its.any(|a| a.state == ActionStep::Doing)
    }
}

/// How long after a turn was cut the person may still be writing what comes next.
const CUT_MS: i64 = 60_000;

/// Puts on each agent what it waits for, and gives the questions whose hold
/// ended, the oldest first.
pub(crate) fn mark(agents: &mut [UiAgent], scene: &Scene<'_>) -> Vec<Lapsed> {
    let mut lapsed = Vec::new();
    let names: HashMap<String, String> = if scene.kept.declared.is_empty() {
        HashMap::new()
    } else {
        let name = volee_proto::mission::display_name;
        agents
            .iter()
            .map(|agent| (agent.session_id.clone(), name(agent)))
            .collect()
    };
    for agent in agents {
        agent.waits_for_person = None;
        agent.asks_above = None;
        agent.forgotten = None;
        let cut = agent.interrupted.take();
        let session = agent.session_id.as_str();
        let held =
            (scene.decisions.iter()).any(|d| d.session_id == session && !d.is_about_settings());
        let closed = agent.mission.as_deref().is_some_and(scene.closed);
        // Nobody but the person knows where it went on (ADR 0063): its work and its
        // reports wait for their word.
        if agent.place != Place::Own
            && agent.left_by.is_none()
            && !closed
            && let Some(why) = volee_proto::mission::doubt_of(agent)
        {
            // Its last turn, and not its last hook: Claude Code says later that its
            // terminal waits, and what the person set aside would come back.
            let digest = (scene.digest)(session);
            let turn = digest.ended.as_ref().map(|ended| ended.at);
            let last = turn.or(digest.prompted).or(digest.pane_at);
            let since = last.or(agent.since).unwrap_or_default();
            if scene.kept.doubts.get(session) != Some(&since) {
                agent.waits_for_person = Some(WaitsForPerson {
                    since,
                    why: format!("{why}."),
                    declared: false,
                });
            }
            continue;
        }
        if held || agent.preparation.is_some() || is_over(agent, closed) {
            continue;
        }
        let mut digest = (scene.digest)(session);
        // It started again while no daemon was there to hear it: its dialog is gone.
        let started = (scene.started)(session);
        if digest
            .asked
            .as_ref()
            .is_some_and(|asked| !asked.cut && started.is_some_and(|started| started > asked.at))
            && let Some(asked) = &mut Arc::make_mut(&mut digest).asked
        {
            asked.cut = true;
        }
        let question = lapsed_of(agent, scene.settled, &digest, scene.now);
        if let Some(mut question) = question {
            let at = question.card.created_at;
            let answer = scene.kept.answered.get(session);
            let answer = answer.filter(|answer| answer.asked == at);
            let hidden = match answer.map(|answer| (answer, (scene.letter)(&answer.key))) {
                // It did not arrive: the question waits again, with the answer.
                Some((answer, Some(letter))) if letter.state == LetterState::NotArrived => {
                    question.typed.clone_from(&answer.answers);
                    question.lost = Some(Lost {
                        why: letter.why.unwrap_or_else(|| "nothing says why".to_owned()),
                        at: letter.settled_at.unwrap_or(letter.created_at),
                    });
                    false
                }
                // Taken back.
                Some((_, None)) | None => false,
                Some(_) => true,
            };
            if !hidden && scene.kept.aside.get(session) != Some(&at) {
                lapsed.push(question);
            }
        } else if rests(agent) && !answered(agent) {
            let above = agent.parent.as_ref();
            let name = above.and_then(|id| names.get(id)).map(String::as_str);
            let asked = (scene.asked)(session);
            match (scene.kept).wait(session, above.is_some(), name, &digest, asked) {
                Some((wait, true)) => {
                    agent.asks_above = Some(AsksAbove {
                        offer: scene.has_its_result(agent, digest.turn_began()),
                        since: wait.since,
                        why: wait.why,
                    });
                }
                Some((wait, false)) => agent.waits_for_person = Some(wait),
                None => {
                    let kept = scene.kept;
                    agent.forgotten =
                        kept.forgotten(session, above.is_some(), name, &digest, asked);
                    let set_aside = scene.kept.aside.get(session);
                    agent.interrupted = cut
                        .filter(|at| {
                            agent.alive && digest.owes_the_person() && set_aside != Some(at)
                        })
                        .filter(|at| scene.now - at >= CUT_MS);
                }
            }
        }
    }
    lapsed.sort_by_key(|question| question.card.created_at);
    lapsed
}

/// The sessions with a question or a permission nobody answered, held or not.
pub(crate) fn asked_by(decisions: &[DecisionCard], lapsed: &[Lapsed]) -> HashSet<String> {
    let late = lapsed.iter().map(|late| &late.card);
    let cards = decisions.iter().chain(late);
    let cards = cards.filter(|card| !card.is_about_settings());
    cards.map(|card| card.session_id.clone()).collect()
}

/// Says on the cards of `volee agents` what the interfaces show, for those that
/// Claude Code only calls idle or ended.
pub(crate) fn say_on(cards: &mut [AgentCard], snapshot: &Snapshot) {
    for card in cards {
        (card.asks_above, card.interrupted) = (None, None);
        let ended = !card.alive;
        if !ended && !matches!(card.state, AgentState::Idle | AgentState::Done) {
            continue;
        }
        let mut agents = snapshot.agents.iter();
        let Some(agent) = agents.find(|a| a.session_id == card.session_id) else {
            continue;
        };
        card.asks_above.clone_from(&agent.asks_above);
        card.interrupted = agent.interrupted;
        card.waits_for_person = unanswered(snapshot, agent).map(|waits| match waits {
            Unanswered::Asked(asked) => WaitsForPerson {
                since: asked.created_at,
                why: asked.summary.clone(),
                declared: true,
            },
            Unanswered::InWords(wait) => wait.clone(),
        });
    }
}

/// The question of `agent` that nothing holds and nothing answered.
fn lapsed_of(agent: &UiAgent, settled: &[Settled], digest: &Digest, now: i64) -> Option<Lapsed> {
    let asked = digest.asked.as_ref()?;
    let session = &agent.session_id;
    // Answered in volee: the event that says so is on its way, unless its
    // session ended before it took the answer.
    let last = settled
        .iter()
        .rev()
        .find(|s| s.session_id == *session && s.kind == DecisionKind::Question);
    let there = agent.alive && !asked.cut;
    let answered = last.is_some_and(|s| s.how.starts_with("answered by the "));
    if there && answered || now - asked.at < SETTLES_MS {
        return None;
    }
    let only_there = match &agent.state {
        // Resumed, it does not ask again.
        _ if !there => None,
        Some(AgentState::NeedsInput {
            request: InputRequest::Question | InputRequest::Dialog | InputRequest::Other { .. },
        }) => Some(
            "volee no longer holds it, and its dialog is open in its terminal: only an answer \
             there closes it"
                .to_owned(),
        ),
        // The person closed the dialog.
        _ => return None,
    };
    let tool = "AskUserQuestion";
    Some(Lapsed {
        card: DecisionCard {
            id: format!("{CARD_PREFIX}{session}:{}", asked.seq),
            kind: DecisionKind::Question,
            session_id: session.clone(),
            tool_name: tool.to_owned(),
            summary: crate::decisions::summarize(tool, &asked.input),
            tool_input: asked.input.clone(),
            suggestions: Vec::new(),
            questions: asked.input.get("questions").cloned().unwrap_or(Value::Null),
            created_at: asked.at,
            expires_at: 0,
            asked_by: None,
        },
        at: agent.since.unwrap_or(asked.at).max(asked.at),
        only_there,
        typed: BTreeMap::new(),
        lost: None,
    })
}

/// The summary of `session` for [`Scene::digest`]: that of the session its
/// conversation had before, while it has no turn of its own (ADR 0063). Each row
/// leads straight to the last session. A `/clear` on the way ends what waited, and a
/// conversation taken back with `/resume` is another one. The session the person
/// linked in its place is not proven to be the same conversation, but nothing else
/// would show what waited.
pub(crate) fn digest_of(
    session: &str,
    went_on: &[WentOn],
    read: &dyn Fn(&str) -> Arc<Digest>,
) -> Arc<Digest> {
    let own = read(session);
    if !own.is_untouched() {
        return own;
    }
    let copied = |row: &&WentOn| matches!(row.via.as_str(), "background" | "settings" | "linked");
    let before = went_on
        .iter()
        .filter(|row| row.into == session)
        .filter(copied);
    let before = before
        .map(|row| read(&row.session_id))
        .filter(|digest| !digest.is_untouched())
        .max_by_key(|digest| digest.last.as_ref().map(|last| last.at));
    let Some(mut digest) = before else {
        return own;
    };
    // Its dialog stayed behind.
    if digest.asked.is_some()
        && let Some(asked) = &mut Arc::make_mut(&mut digest).asked
    {
        asked.cut = true;
    }
    digest
}

fn no(why: impl Into<String>) -> Acted {
    Acted {
        ok: false,
        message: why.into(),
    }
}

/// Changes what is kept, and shows it.
async fn change(
    shared: &Arc<Shared>,
    work: impl FnOnce(&mut Kept) + Send + 'static,
) -> Result<(), DaemonError> {
    let store = crate::ui::launch_store(shared)?;
    let now = now_ms();
    blocking(move || {
        store.with(|store| {
            let mut kept = Kept::read(store);
            work(&mut kept);
            kept.write(store, now)
        })
    })
    .await?
    .map_err(DaemonError::Unavailable)?;
    crate::ui::launches_changed(shared);
    Ok(())
}

/// Why volee cannot take the word of who calls about itself, in one line for
/// the agent that reads it.
fn who_waits(doubt: delegation::Doubt) -> String {
    format!(
        "refused: volee cannot tell which agent asks: {doubt}. Only an agent volee lists can say \
         that it waits, and it lists the sessions of Claude Code: from another AI, ask with \
         `ask_human` of volee's MCP server, or say it in your last message"
    )
}

/// `waits.declare`: an agent says that only the person's word unblocks it, or
/// that this is over.
pub(crate) async fn declare(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: DeclareWait,
) -> Result<Acted, DaemonError> {
    // The process says who calls. The session it names is no proof.
    let (caller, snapshot) = caller_of(shared, peer, None).await;
    let session = match caller {
        Caller::Agent(session) => session,
        Caller::Person if params.by.is_none() => {
            return Ok(no(
                "refused: an agent says it of itself, from its own session",
            ));
        }
        Caller::Person => return Ok(no(who_waits(delegation::Doubt::Inherited))),
        Caller::Unknown(doubt) => return Ok(no(who_waits(doubt))),
    };
    let agent = snapshot.agents.iter().find(|a| a.session_id == session);
    if params.over {
        note(shared, agent, "no longer waits for the person");
        change(shared, move |kept| {
            kept.declared.remove(&session);
        })
        .await?;
        return Ok(Acted {
            ok: true,
            message: "The person no longer sees that you wait for them.".to_owned(),
        });
    }
    let why = params.why.split_whitespace().collect::<Vec<_>>().join(" ");
    let why: String = why.chars().take(MAX_WHY).collect();
    if why.is_empty() {
        return Ok(no("refused: say what you wait for, in one line"));
    }
    note(shared, agent, &format!("waits for the person: {why}"));
    let said = Declared { at: now_ms(), why };
    change(shared, move |kept| {
        kept.aside.remove(&session);
        kept.declared.insert(session, said);
    })
    .await?;
    Ok(Acted {
        ok: true,
        message: "The person sees that you wait for them, and hears it when your turn ends. End \
                  it now: their answer starts the next one."
            .to_owned(),
    })
}

/// The person's words that answer the questions of `card`.
fn reply(card: &DecisionCard, decision: &Decision) -> Result<String, String> {
    match decision {
        Decision::Answer { answers } => {
            crate::decisions::whole(&card.questions, answers)?;
            let lines = crate::decisions::question_texts(&card.questions)
                .into_iter()
                .map(|question| {
                    let answer = answers.get(&question).map_or("", |a| a.trim());
                    format!("You asked: {question}\nMy answer: {answer}")
                });
            Ok(lines.collect::<Vec<_>>().join("\n\n"))
        }
        Decision::Deny { message } => {
            let why = message.as_deref().filter(|m| !m.trim().is_empty());
            let why = why.unwrap_or("Go on without an answer.");
            Ok(format!(
                "You asked: {}\nI do not answer it. {why}",
                card.summary
            ))
        }
        Decision::Allow { .. } => Err("a question is answered, not allowed".to_owned()),
        Decision::Terminal => Err("its session no longer asks in its terminal".to_owned()),
    }
}

/// `decisions.decide` on a question whose hold ended: the answer goes as a
/// message of the person (ADR 0051), which starts the session again if need be.
/// The caller was judged.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: DecideParams,
) -> Result<Acted, DaemonError> {
    let snapshot = shared.ui.get().and_then(|ui| ui.newest());
    let lapsed = snapshot
        .as_ref()
        .and_then(|now| now.lapsed.iter().find(|l| l.card.id == params.id));
    let Some(lapsed) = lapsed else {
        return Ok(no(
            "this question is gone: it was answered, or its agent went on",
        ));
    };
    if let Some(why) = &lapsed.only_there {
        return Ok(no(why.clone()));
    }
    send(shared, peer, &lapsed.card, params.decision).await
}

/// The key of the message that answers the question `card`, and how many were
/// lost before it. Answered twice, it is still one message; once it is known
/// not to have arrived, the next answer is another one.
fn attempt(store: &Store, kept: &Kept, card: &DecisionCard) -> Result<(String, u32), StoreError> {
    let answer = kept.answered.get(&card.session_id);
    let Some(answer) = answer.filter(|answer| answer.asked == card.created_at) else {
        return Ok((card.id.clone(), 0));
    };
    let letter = store.letter_of(&answer.key)?;
    if letter.is_some_and(|letter| letter.state == volee_store::LetterState::NotArrived) {
        let lost = answer.lost + 1;
        return Ok((format!("{}:{lost}", card.id), lost));
    }
    Ok((answer.key.clone(), answer.lost))
}

/// Sends the answer to the question `card` as a message of the person.
async fn send(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    card: &DecisionCard,
    decision: Decision,
) -> Result<Acted, DaemonError> {
    let text = match reply(card, &decision) {
        Ok(text) => text,
        Err(why) => return Ok(no(why)),
    };
    let store = crate::ui::launch_store(shared)?;
    let of = card.clone();
    let next = move || store.with(|store| attempt(store, &Kept::read(store), &of));
    let (key, lost) = blocking(next).await?.map_err(DaemonError::Unavailable)?;
    let letter = SendLetter {
        to: card.session_id.clone(),
        text,
        key: key.clone(),
        by: None,
    };
    let sent = crate::letters::send(shared, peer, letter).await?;
    if let Some(why) = sent.refused {
        return Ok(no(why));
    }
    let (session, asked) = (card.session_id.clone(), card.created_at);
    let answers = match decision {
        Decision::Answer { answers } => answers,
        _ => BTreeMap::new(),
    };
    change(shared, move |kept| {
        let answer = Answered {
            asked,
            key,
            answers,
            lost,
        };
        kept.answered.insert(session, answer);
    })
    .await?;
    Ok(Acted {
        ok: true,
        message: String::new(),
    })
}

/// Whether `view` says that the session of `card` ended, though a hook still
/// holds it. One that just asked may not be listed yet: `view` says when its listing
/// was asked for.
pub(crate) fn left_behind(card: &DecisionCard, view: &AgentsView) -> bool {
    let read = view.updated_at.filter(|_| view.error.is_none());
    let read = read.is_some_and(|at| at.as_millis() - card.created_at >= SETTLES_MS);
    let listed = view.agents.iter().find(|a| a.session_id == card.session_id);
    read && listed.is_some_and(|agent| !agent.alive)
}

/// Whether the session of `card` is gone by now, looked at right before an
/// answer is given to it: the listing is seconds old. `false` when nothing says
/// it.
pub(crate) async fn is_gone(shared: &Arc<Shared>, card: &DecisionCard) -> bool {
    let snapshot = shared.ui.get().and_then(|ui| ui.newest());
    let agent = snapshot.as_ref().and_then(|now| {
        now.agents
            .iter()
            .find(|agent| agent.session_id == card.session_id)
    });
    match agent {
        Some(agent) if agent.alive => match agent.pid {
            Some(pid) => blocking(move || crate::actions::fix::process_gone(pid))
                .await
                .unwrap_or(false),
            None => false,
        },
        Some(_) => snapshot
            .as_ref()
            .and_then(|now| now.updated_at.filter(|_| now.error.is_none()))
            .is_some_and(|listed| listed - card.created_at >= SETTLES_MS),
        None => false,
    }
}

/// The person answered `card`, still held, and its session is gone: the hook that
/// held it would take the answer and give it to nobody. It goes as a message.
pub(crate) async fn answer_the_gone(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    mut card: DecisionCard,
    decision: Decision,
) -> Result<Acted, DaemonError> {
    if card.kind == DecisionKind::Permission {
        return Ok(no("its session ended: there is nothing left to allow"));
    }
    let store = crate::ui::launch_store(shared)?;
    let session = card.session_id.clone();
    if let Some(asked) = blocking(move || store.asked(&session)).await? {
        card.id = format!("{CARD_PREFIX}{}:{}", card.session_id, asked.seq);
        card.created_at = asked.at;
    }
    send(shared, peer, &card, decision).await
}

/// `waits.set_aside`: the person says that this agent does not wait for them.
pub(crate) async fn set_aside(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: SetWaitAside,
) -> Result<Acted, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, None).await;
    if let Err(why) = delegation::person_only(&caller, "says whom they do not keep waiting") {
        return Ok(no(why));
    }
    let agent = snapshot
        .agents
        .iter()
        .find(|a| a.session_id == params.session_id);
    let waits = agent.and_then(|a| {
        let above = || a.asks_above.as_ref().map(|asked| asked.since);
        let said = a.waits_for_person.as_ref().map(|w| w.since);
        said.or_else(above).or(a.interrupted)
    });
    let lapsed = snapshot
        .lapsed
        .iter()
        .any(|l| l.card.session_id == params.session_id && l.card.created_at == params.since);
    let waits = waits == Some(params.since);
    if !lapsed && !waits {
        return Ok(no("it no longer waits for that"));
    }
    let doubt = waits && agent.is_some_and(|agent| agent.doubt.is_some());
    note(shared, agent, "set aside: it does not wait for the person");
    change(shared, move |kept| {
        kept.put_aside(params.session_id, params.since, doubt);
    })
    .await?;
    Ok(Acted {
        ok: true,
        message: String::new(),
    })
}

/// A line of the Journal about an agent.
fn note(shared: &Shared, agent: Option<&UiAgent>, message: &str) {
    let actions = shared.services.get().and_then(|s| s.actions.as_ref());
    if let (Some(actions), Some(agent)) = (actions, agent) {
        actions.note(&NewJournalEntry {
            at: now_ms(),
            repo: agent.repo.as_deref().unwrap_or_default(),
            branch: &volee_proto::mission::display_name(agent),
            tip: "",
            kind: "waits",
            ok: true,
            automatic: false,
            message,
        });
    }
}

#[cfg(test)]
mod tests;
