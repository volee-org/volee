//! What goes on in the missions without anybody there (ADR 0061): the next
//! action reaches the agent that is free, one that rests without a word is
//! reminded once, and what is seen of an agent is noted. The daemon starts no
//! agent: an action that needs a new one waits for a client.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use tokio::sync::watch;
use volee_core::AgentState;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Ended, Place, Snapshot, UiAgent};
use volee_proto::work::{Action, Step};
use volee_store::{LetterState, NewLetter, StoredLetter, WentOn};

use super::next::{self, Who};
use super::under_way::{STARTS_MS, among};
use super::{GIVEN_UP, NEVER_CAME, begin, letter_key, received, record_of, who_is_told};
use crate::digest::Digest;
use crate::letters::{Post, REMINDER, VOLEE};
use crate::prepare::cards::{is_card_of, was_started};
use crate::reports::{StopFacts, settled};
use crate::support::blocking;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// What an action needs now.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Need {
    /// Hand it to the agent of this launch.
    Hand(String),
    /// Its agent has it, since then.
    Got(i64),
    /// Leave its letter: a daemon that died did not.
    Leave,
    /// Its agent did not get it, or gives no sign of it, and why.
    Missed(String),
    /// An agent was asked for it and nobody has it, and why: say so.
    Nobody(String),
    /// The agent it was said to go to does not get it: choose again, and say so.
    Again(next::Left),
    /// Tell the coordinator, whose session this is, that somebody asks for it.
    Tell(String),
    /// Remind the agent, whose session this is.
    Remind(String),
    /// Note since when the agent rests without a word after that, or that it
    /// works again.
    Silent(Option<i64>),
}

/// The programs of this machine, as one round of the keeper knows them. They are read
/// once, before the launches are held: that takes seconds on a loaded machine, and
/// everybody waits for the launches.
#[derive(Debug)]
enum Programs {
    /// Nothing asked for them.
    NotRead,
    /// They could not be read.
    Unread,
    /// The command of each, by its process.
    Read(HashMap<u32, String>),
}

impl Programs {
    /// How the action goes to the agent of `launch`, which was launched for it. `looks`:
    /// whether what is said of it depends on its program. `None` when that is asked only
    /// since they were read: the next round reads them.
    fn way(&self, launch: &LaunchRecord, heard: bool, looks: bool) -> Option<Way> {
        let runs = match self {
            _ if !looks => Some(false),
            Self::NotRead => return None,
            Self::Unread => None,
            Self::Read(commands) => Some(among(commands, launch).is_some()),
        };
        Some(Way::Launch { heard, runs })
    }
}

/// How an action goes to its agent.
#[derive(Clone, Debug)]
enum Way {
    /// It is what the agent was launched for: whether a hook of it was heard, and
    /// whether its program runs once its time is over. `None`: that could not be read.
    Launch { heard: bool, runs: Option<bool> },
    /// By this letter, when it was left.
    Letter(Option<Box<StoredLetter>>),
}

/// How long an action in progress may see its agent rest, with no turn ended
/// since it has it: that turn was cut.
const CUT_MS: i64 = 60_000;

/// Whether the agent of `launch` did not start yet, and still may: its project
/// is prepared, or that waits for the person, who reads why on its card. However
/// long it takes, it is not lost. `false` once it was to be started and nothing
/// showed it, and for one that has no such card.
pub(crate) fn may_still_start(snapshot: &Snapshot, launch: &LaunchRecord) -> bool {
    let mut cards = snapshot.agents.iter().filter(|a| is_card_of(launch, a));
    cards.any(|a| {
        a.preparation
            .as_ref()
            .is_some_and(|view| !was_started(view))
    })
}

/// Why an action is said missed when nothing showed the agent launched for it, while a
/// session may be that agent: who reads it must not have the work done twice, and only
/// the person can say what the session is.
pub(super) const MAY_RUN: &str = "it may run: a session has its name and its folder, and \
                                  nothing proves that it is that one. Do not give it again: \
                                  the person says what it is, with L on it";

/// The same, while its program runs, on a question of its terminal for example.
const RUNS: &str = "it runs, and Claude Code does not list it yet: look at its terminal, where \
                    it may ask something. Do not give it again: volee refuses it while that \
                    program runs";

/// The same, when nothing says for long whether it started: Claude Code says that it is
/// starting, or the running programs cannot be read.
const UNSURE: &str = "nothing says yet whether it started: Claude Code says that it is \
                      starting, or the running programs cannot be read. Look at its terminal, \
                      where it may ask something. Do not give it again: volee refuses it until \
                      that is known";

/// How long nothing may say whether an agent started before that is said.
const UNSURE_MS: i64 = 5 * 60_000;

/// What was said of an agent nothing showed, which what is seen since may change.
const UNSEEN: [&str; 4] = [NEVER_CAME, MAY_RUN, RUNS, UNSURE];

/// Whether who was told `why` was told not to give the action again.
pub(super) fn forbids(why: &str) -> bool {
    [MAY_RUN, RUNS, UNSURE].contains(&why)
}

/// Whether the time of the agent of `launch` is over: as long as it is not, its client
/// may still say which session came.
fn is_overdue(action: &Action, launch: &LaunchRecord, now: i64) -> bool {
    starts_for(action, launch, now) >= STARTS_MS
}

/// For how long the agent of `launch` was to start.
fn starts_for(action: &Action, launch: &LaunchRecord, now: i64) -> i64 {
    let since = action.started_at.unwrap_or(action.at);
    now - launch.starts_at.map_or(since, |at| at.max(since))
}

/// The key of the letter that says `why`. A reason that takes the place of the one
/// `action` has is another letter, as often as it changes: who reads the last one must
/// not be left with what the one before asked. It is the same one for a daemon that died
/// before it wrote that it said it.
fn missed_key(mission: &str, action: &Action, why: &str) -> String {
    let first = format!("missed:{}", letter_key(mission, action));
    if action.missed.as_deref().is_none_or(|before| before == why) {
        return first;
    }
    let after = action.nobody_at.unwrap_or_default();
    let which = UNSEEN.iter().position(|one| *one == why);
    format!("{first}:{after}:{}", which.unwrap_or(UNSEEN.len()))
}

/// What becomes of an action that is on its way to the agent of `launch`, or
/// that it missed: a late sign still counts.
fn of_one_sent(
    snapshot: &Snapshot,
    way: &Way,
    action: &Action,
    launch: Option<&LaunchRecord>,
    now: i64,
) -> Option<Need> {
    let said = action.missed.is_some();
    let missed = |why: &str| (!said).then(|| Need::Missed(why.to_owned()));
    let Some(launch) = launch.filter(|l| l.done_at.is_none()) else {
        return missed("it is gone");
    };
    let agent = next::agent_of(snapshot, launch);
    let since = action.started_at.unwrap_or(action.at);
    let unsure = || {
        let for_long = starts_for(action, launch, now) >= UNSURE_MS;
        missed(UNSURE).filter(|_| for_long)
    };
    match way {
        Way::Launch { heard: true, .. } => Some(Need::Got(since)),
        Way::Launch { .. } if may_still_start(snapshot, launch) => None,
        // A card that is left stands for an agent that nothing showed.
        Way::Launch { runs, .. } => match agent.filter(|a| a.preparation.is_none()) {
            Some(agent) if agent.state == Some(AgentState::Launching) => unsure(),
            Some(_) => Some(Need::Got(since)),
            None if !is_overdue(action, launch, now) => None,
            None => {
                let why = if next::may_run(snapshot, launch) {
                    MAY_RUN
                } else {
                    match runs {
                        Some(true) => RUNS,
                        Some(false) => NEVER_CAME,
                        None => return unsure(),
                    }
                };
                // The person said what that session is, it ended, or one came.
                let before = action.missed.as_deref();
                let changed = before.is_some_and(|b| {
                    // An earlier volee said it, and did not write when.
                    let unwritten = b == NEVER_CAME && action.nobody_at.is_none();
                    UNSEEN.contains(&b) && (b != why || unwritten)
                });
                (!said || changed).then(|| Need::Missed(why.to_owned()))
            }
        },
        Way::Letter(None) => (!said).then_some(Need::Leave),
        Way::Letter(Some(letter)) => {
            let why = letter.why.as_deref();
            match letter.state {
                LetterState::Arrived => Some(Need::Got(letter.sent_at.unwrap_or(since))),
                LetterState::NotArrived => missed(why.unwrap_or("the message did not arrive")),
                // Handed over, with no sign of it: it may have it.
                LetterState::Sent => {
                    let old = letter.sent_at.is_some_and(|at| now - at >= CUT_MS);
                    let rests = agent.is_none_or(|a| next::rests(snapshot, a));
                    why.filter(|_| old && rests).and_then(missed)
                }
                LetterState::Waiting => None,
            }
        }
    }
}

/// What each action of `mission` needs. An agent gets one action at a time.
fn needs(
    snapshot: &Snapshot,
    stops: &HashMap<String, StopFacts>,
    mission: &LaunchRecord,
    launches: &[LaunchRecord],
    ways: &HashMap<u32, Way>,
    now: i64,
) -> Vec<(u32, Need)> {
    let mut found = Vec::new();
    for action in &mission.actions {
        let of = launches
            .iter()
            .find(|l| Some(&l.id) == action.agent.as_ref());
        if let Some(way) = ways.get(&action.id)
            && let Some(need) = of_one_sent(snapshot, way, action, of, now)
        {
            found.push((action.id, need));
        }
    }
    // One left without a word, whose agent got another since: that is settled.
    let left = |a: &Action| {
        let later = |b: &Action| b.agent == a.agent && b.started_at > a.started_at;
        a.silent_at.is_some() && mission.actions.iter().any(later)
    };
    let doing = |a: &&Action| a.state == Step::Doing && !left(a);
    for action in mission.actions.iter().filter(doing) {
        if let Some(need) = of_one_done(snapshot, stops, action, launches, now) {
            found.push((action.id, need));
        }
    }
    let mut given = HashSet::new();
    let waits =
        |a: &&Action| next::is_wanted(a) && a.agent.is_none() && !next::is_launching(a, now);
    for action in mission.actions.iter().filter(waits) {
        // An agent was asked for it: nobody else gets it in silence.
        if let Some(why) = next::nobody_came(action, now) {
            if action.missed.is_none() || action.lost_at != action.started_at {
                found.push((action.id, Need::Nobody(why.to_owned())));
            }
            continue;
        }
        if !mission.no_session {
            // Who coordinates starts it.
            let to = mission.session_id.clone();
            let left = |to: &String| {
                let mut agents = snapshot.agents.iter();
                agents.any(|a| a.session_id == *to && a.ended.is_some())
            };
            if to.as_ref().is_some_and(left) {
                continue;
            }
            let own = to.is_none() || action.by.session == to;
            if let Some(to) =
                to.filter(|_| !own && action.started_by.is_none() && action.named.is_none())
            {
                if action.told_at.is_none() {
                    found.push((action.id, Need::Tell(to)));
                }
                continue;
            }
        }
        // One that was said to go to an agent goes there, though somebody coordinates since.
        if !mission.no_session && action.started_by.is_none() && action.named.is_none() {
            continue;
        }
        if let Some(left) = next::left(snapshot, mission, action, launches) {
            found.push((action.id, Need::Again(left)));
        } else if let Who::Free(launch) = next::who(snapshot, mission, action, launches, false)
            && given.insert(launch.id.clone())
        {
            found.push((action.id, Need::Hand(launch.id.clone())));
        }
    }
    found
}

/// What an action in progress needs, from its agent.
fn of_one_done(
    snapshot: &Snapshot,
    stops: &HashMap<String, StopFacts>,
    action: &Action,
    launches: &[LaunchRecord],
    now: i64,
) -> Option<Need> {
    let launch = launches
        .iter()
        .find(|l| Some(&l.id) == action.agent.as_ref());
    let silent = |at: i64| action.silent_at.is_none().then_some(Need::Silent(Some(at)));
    let Some(launch) = launch.filter(|l| l.done_at.is_none()) else {
        // Released, or closed: it will not say anything more.
        return silent(now);
    };
    // The turn since the action, or the reminder, reached it.
    let since = action.reminded_at.or(action.started_at)?;
    let Some(agent) = next::agent_of(snapshot, launch) else {
        // Not listed any more.
        return silent(now).filter(|_| now - since >= CUT_MS);
    };
    if matches!(agent.state, Some(AgentState::Working)) {
        return action.silent_at.map(|_| Need::Silent(None));
    }
    // Reminding one that failed is no use: it says nothing more by itself.
    let failed = agent.state == Some(AgentState::Failed);
    let over = failed || agent.state == Some(AgentState::Lost);
    if !over && !next::rests(snapshot, agent) {
        return None;
    }
    // It asked the one above: a reminder would end that question.
    if agent.asks_above.is_some() {
        return None;
    }
    let facts = stops.get(&agent.session_id);
    // The conversation before this one had the action: that this one did no turn
    // yet is no silence, and the next action waits (ADR 0063).
    let cut = facts.is_some_and(|facts| facts.cut(now).is_some());
    let none = facts.is_some_and(|facts| facts.took_over && facts.at.is_none() && !cut);
    if agent.alive && !over && none {
        return None;
    }
    let ended = facts.and_then(|facts| facts.at).filter(|at| *at > since);
    match ended {
        Some(ended) if !cut && !failed && agent.alive => {
            if !settled(agent, facts, now) {
                return None;
            }
            // Not one that was stopped: that would start it again.
            if action.reminded_at.is_none() && agent.ended.is_none() {
                Some(Need::Remind(agent.session_id.clone()))
            } else {
                silent(ended)
            }
        }
        // It rests, and no turn ended: that turn was cut, with its process, by
        // the person, or by the machine that stopped. Or it failed.
        _ => {
            let rests = agent.since.unwrap_or(since).max(since);
            silent(rests).filter(|_| now - rests >= CUT_MS)
        }
    }
}

/// What the hooks say of the turns of `session`, and whether it took the work of
/// another one. Before its own first turn, a conversation that only moved has those
/// of the session it left; one that was cleared has none (ADR 0063).
fn stop_of(session: &str, went_on: &[WentOn], read: &dyn Fn(&str) -> Arc<Digest>) -> StopFacts {
    let digest = crate::waits::digest_of(session, went_on, read);
    StopFacts {
        took_over: went_on.iter().any(|row| row.into == session),
        ..crate::reports::stop_facts(&digest)
    }
}

/// What the watch reads and writes.
pub(crate) struct Keeper {
    pub(crate) store: LaunchStore,
    pub(crate) post: Arc<Post>,
    pub(crate) agents: Arc<crate::agents_view::Agents>,
    pub(crate) database: std::path::PathBuf,
    pub(crate) ui: Arc<crate::ui::Ui>,
    pub(crate) program: String,
    pub(crate) machine: volee_mux::programs::ReadMachine,
    pub(crate) halves: std::sync::Mutex<super::Halves>,
    pub(crate) preparations: Option<Arc<crate::prepare::Preparations>>,
    pub(crate) unseen: std::sync::Mutex<Unseen>,
}

/// The actions of `mission` that are not done and that two agents may do: each with the
/// launch that runs for it, and the one that has it. The first was believed lost and came
/// after all. Not one that has another action of the mission since.
fn twice<'a>(
    snapshot: &Snapshot,
    mission: &'a LaunchRecord,
    launches: &'a [LaunchRecord],
) -> Vec<(&'a Action, &'a LaunchRecord, &'a LaunchRecord)> {
    let actions = &mission.actions;
    let has_one = |l: &LaunchRecord| actions.iter().any(|a| a.agent.as_ref() == Some(&l.id));
    let is_there = |l: &LaunchRecord| {
        let agent = next::agent_of(snapshot, l);
        agent.is_some_and(|a| a.alive && a.preparation.is_none() && a.ended.is_none())
    };
    let both = |late: &'a LaunchRecord| {
        let is_its = |a: &&Action| late.action == Some(a.id) && a.state != Step::Done;
        let action = actions.iter().find(is_its)?;
        let has = action.agent.as_ref()?;
        let has = launches
            .iter()
            .find(|l| l.id == *has && l.done_at.is_none())?;
        Some((action, late, has))
    };
    launches
        .iter()
        .filter(|l| l.kind == Place::Worker && l.mission == mission.mission)
        .filter(|l| l.done_at.is_none() && !has_one(l) && is_there(l))
        .filter_map(both)
        .collect()
}

/// The agents that have to get an action and that volee does not see, by mission and
/// action, and since when.
pub(crate) type Unseen = HashMap<(String, u32), i64>;

impl Keeper {
    fn stops(
        &self,
        snapshot: &Snapshot,
        of: &HashSet<&str>,
    ) -> Result<HashMap<String, StopFacts>, String> {
        let store = volee_store::Store::open(&self.database).map_err(|e| e.to_string())?;
        let went_on = store.went_on().map_err(|e| e.to_string())?;
        let read = |session: &str| self.agents.digests().of(&store, session);
        let facts = snapshot
            .agents
            .iter()
            .filter(|a| of.contains(a.session_id.as_str()))
            .map(|a| {
                let facts = stop_of(&a.session_id, &went_on, &read);
                (a.session_id.clone(), facts)
            });
        Ok(facts.collect())
    }

    /// Whether the agent of `launch` was heard, and whether what is said of `action`, which
    /// it was launched for, depends on its program: only once its time is over, and no
    /// more once it is said that none came.
    fn looks(
        &self,
        snapshot: &Snapshot,
        action: &Action,
        launch: &LaunchRecord,
        now: i64,
    ) -> (bool, bool) {
        let session = launch.session_id.as_deref();
        let heard = session.is_some_and(|id| self.store.was_heard(id));
        let looks = !heard
            && action.missed.as_deref() != Some(NEVER_CAME)
            && is_overdue(action, launch, now)
            && !may_still_start(snapshot, launch);
        (heard, looks)
    }

    /// Reads the programs, when one round needs them. It holds nothing: what it is for is
    /// judged again on the launches of then.
    fn programs(&self, snapshot: &Snapshot) -> Result<Programs, String> {
        let launches = crate::trees::with_links(self.store.open()?, snapshot);
        let now = crate::acts::now_ms();
        let looks = |action: &Action| {
            let is_its = |l: &&LaunchRecord| {
                Some(&l.id) == action.agent.as_ref() && l.action == Some(action.id)
            };
            let launch = launches.iter().find(is_its);
            action.state == Step::Next
                && launch.is_some_and(|l| self.looks(snapshot, action, l, now).1)
        };
        let missions = launches.iter().filter(|l| l.kind == Place::Mission);
        if !missions.flat_map(|m| &m.actions).any(looks) {
            return Ok(Programs::NotRead);
        }
        Ok(match volee_mux::process::commands() {
            Some(commands) => Programs::Read(commands),
            None => {
                tracing::warn!("the running programs could not be read: an agent may run unseen");
                Programs::Unread
            }
        })
    }

    /// How each action of `mission` that an agent does not have yet goes to it.
    fn ways(
        &self,
        snapshot: &Snapshot,
        mission: &LaunchRecord,
        launches: &[LaunchRecord],
        programs: &Programs,
        now: i64,
    ) -> Result<HashMap<u32, Way>, String> {
        let mut ways = HashMap::new();
        for action in mission.actions.iter().filter(|a| a.state == Step::Next) {
            let Some(id) = &action.agent else { continue };
            let launch = launches.iter().find(|l| l.id == *id);
            let way = if let Some(launch) = launch.filter(|l| l.action == Some(action.id)) {
                let (heard, looks) = self.looks(snapshot, action, launch, now);
                let Some(way) = programs.way(launch, heard, looks) else {
                    continue;
                };
                way
            } else {
                let letter = self.store.letter_of(&letter_key(&mission.id, action))?;
                Way::Letter(letter.map(Box::new))
            };
            ways.insert(action.id, way);
        }
        Ok(ways)
    }

    /// Looks at every mission once. Whether something changed.
    fn round(&self) -> Result<bool, String> {
        let Some(snapshot) = self.ui.with_roles() else {
            return Ok(false);
        };
        // What Claude Code said before it stopped to answer may be over.
        if snapshot.error.is_some() || snapshot.updated_at.is_none() {
            return Ok(false);
        }
        let programs = self.programs(&snapshot)?;
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let mut launches = self.store.open()?;
        let now = crate::acts::now_ms();
        let mut halves = self.halves.lock().unwrap_or_else(PoisonError::into_inner);
        let preparations = self.preparations.as_ref().map(|all| all.views());
        let all = super::Launches {
            store: &self.store,
            snapshot: &snapshot,
            preparations: &preparations.unwrap_or_default(),
        };
        let mut changed = halves.clear(&all, &launches, self.machine, now)?;
        drop(halves);
        if changed {
            launches = self.store.open()?;
        }
        let launches = crate::trees::with_links(launches, &snapshot);
        let missions: Vec<&LaunchRecord> = launches
            .iter()
            .filter(|l| l.kind == Place::Mission && !l.actions.is_empty())
            .collect();
        if missions.is_empty() {
            return Ok(changed);
        }
        let sessions = launches
            .iter()
            .filter(|l| l.kind == Place::Worker && l.mission.is_some())
            .filter_map(|l| l.session_id.as_deref())
            .collect();
        let stops = self.stops(&snapshot, &sessions)?;
        let mut before = self.unseen.lock().unwrap_or_else(PoisonError::into_inner);
        let mut unseen = Unseen::new();
        for mission in missions {
            // A state shows before git is read for it, and what an agent needs is told
            // from both: the reading that is under way ends in another round.
            let is_its = |agent: &&UiAgent| agent.mission == mission.mission;
            if snapshot.agents.iter().filter(is_its).any(|a| a.unread) {
                let its = before.iter().filter(|(key, _)| key.0 == mission.id);
                unseen.extend(its.map(|(key, since)| (key.clone(), *since)));
                continue;
            }
            let ways = self.ways(&snapshot, mission, &launches, &programs, now)?;
            let of = mission.mission.as_deref();
            let closing = of.is_some_and(|name| self.store.is_closing(name));
            for (id, need) in needs(&snapshot, &stops, mission, &launches, &ways, now) {
                if closing && matches!(&need, Need::Nobody(_) | Need::Missed(_)) {
                    // Its agents are stopped for the close: nothing failed.
                    continue;
                }
                if matches!(&need, Need::Again(left) if left.unseen) {
                    // It may only not be listed yet, by a daemon that just started.
                    let key = (mission.id.clone(), id);
                    let since = *before.get(&key).unwrap_or(&now);
                    if now - since < STARTS_MS {
                        unseen.insert(key, since);
                        continue;
                    }
                }
                changed |= self.meet(&snapshot, mission, &launches, id, &need, now)?;
            }
            if !closing {
                changed |= self.say_twice(&snapshot, mission, &launches, now)?;
            }
        }
        *before = unseen;
        Ok(changed)
    }

    /// Leaves a message of volee's for `session`, once.
    fn leave(
        &self,
        snapshot: &Snapshot,
        session: &str,
        (key, from): (String, &str),
        text: String,
        now: i64,
    ) -> Result<bool, String> {
        let mut agents = snapshot.agents.iter();
        let name = agents
            .find(|a| a.session_id == session)
            .map_or_else(|| session.to_owned(), volee_proto::mission::display_name);
        self.post.leave(NewLetter {
            key,
            session_id: session.to_owned(),
            name,
            sender: Some((from.to_owned(), VOLEE.to_owned())),
            text,
            nonce: String::new(),
            at: now,
        })
    }

    /// Says once, to who is above and in the Journal, that two agents may do one action.
    /// None is stopped: only who reads it knows which one is to go on.
    fn say_twice(
        &self,
        snapshot: &Snapshot,
        mission: &LaunchRecord,
        launches: &[LaunchRecord],
        now: i64,
    ) -> Result<bool, String> {
        let mut changed = false;
        for (action, late, has) in twice(snapshot, mission, launches) {
            if action.also.contains(&late.id) {
                continue;
            }
            let text = next::twice(mission, action, &late.name, &has.name);
            if let Some(above) = who_is_told(mission) {
                let key = format!("twice:{}:{}", late.id, letter_key(&mission.id, action));
                self.leave(snapshot, above, (key, VOLEE), text.clone(), now)?;
            }
            let written = self.store.rewrite(&mission.id, |record| {
                let mut actions = record.actions.iter_mut();
                if let Some(action) = actions.find(|a| a.id == action.id) {
                    action.also.push(late.id.clone());
                }
            })?;
            if written {
                let of = mission.mission.as_deref().unwrap_or(&mission.name);
                let said = text.strip_prefix("From volee: ").unwrap_or(&text);
                self.post.note_action(of, said);
            }
            changed |= written;
        }
        Ok(changed)
    }

    /// Chooses who does `action` again, and says so to who started it and in the
    /// Journal: nothing that was said to go to one agent goes to another in silence.
    fn again(
        &self,
        snapshot: &Snapshot,
        mission: &LaunchRecord,
        launches: &[LaunchRecord],
        action: &Action,
        left: &next::Left,
        now: i64,
    ) -> Result<bool, String> {
        let mut after = mission.clone();
        next::name_one(snapshot, &mut after, action.id, launches, false);
        let named = after.actions.iter().find(|a| a.id == action.id);
        let named = named.and_then(|a| a.named.clone());
        let to = launches.iter().find(|l| Some(&l.id) == named.as_ref());
        let to = to.map(|l| l.name.as_str());
        let text = next::renamed(mission, action, left, to, &self.program);
        // One that was stopped is not woken for that.
        let there = |id: &str| {
            let mut agents = snapshot.agents.iter();
            agents.any(|a| a.session_id == id && a.ended.is_none())
        };
        let by = action.started_by.as_ref().unwrap_or(&action.by);
        if let Some(by) = by.session.as_deref().filter(|id| there(id)) {
            let of = action.named.as_deref().unwrap_or_default();
            let at = action.chosen_at.unwrap_or(action.at);
            let key = format!("again:{}:{}:{at}:{of}", mission.id, action.id);
            self.leave(
                snapshot,
                by,
                (key, VOLEE),
                format!("From volee: {text}"),
                now,
            )?;
        }
        let written = self.store.rewrite(&mission.id, |record| {
            if let Some(action) = record.actions.iter_mut().find(|a| a.id == action.id) {
                action.named = named;
            }
        })?;
        if written {
            let of = mission.mission.as_deref().unwrap_or(&mission.name);
            self.post.note_action(of, &text);
        }
        Ok(written)
    }

    /// Writes that `action` reached its agent, or that nobody has it, and says it: an
    /// action asked for does not wait in silence, and nobody is launched for one whose
    /// agent is there after all. The letter is left first, under a key of its own: a daemon
    /// that dies before it is written says it once.
    fn lost_or_there(
        &self,
        snapshot: &Snapshot,
        mission: &LaunchRecord,
        launches: &[LaunchRecord],
        action: &Action,
        need: &Need,
        now: i64,
    ) -> Result<bool, String> {
        let id = action.id;
        let mut its = launches.iter();
        let agent = its.find(|l| Some(&l.id) == action.agent.as_ref());
        let name = agent.map_or("its agent", |l| l.name.as_str());
        let change = |change: &dyn Fn(&mut Action)| {
            self.store.rewrite(&mission.id, |record| {
                if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
                    change(action);
                }
            })
        };
        let above = who_is_told(mission);
        let say = |key: String, text: &str| match above {
            Some(above) => self
                .leave(snapshot, above, (key, VOLEE), text.to_owned(), now)
                .map(|_| ()),
            None => Ok(()),
        };
        let (key, why) = match need {
            Need::Nobody(why) => (format!("nobody:{}", letter_key(&mission.id, action)), why),
            Need::Missed(why) => (missed_key(&mission.id, action, why), why),
            &Need::Got(at) => {
                if let Some(lost) = action.lost_at {
                    let key = format!("there:{}:{id}:{lost}", mission.id);
                    say(key, &next::there(mission, action, name))?;
                }
                return change(&|action| {
                    received(action, at);
                    (action.lost_at, action.nobody_at) = (None, None);
                });
            }
            _ => return Ok(false),
        };
        let of_a_launch = agent.is_none_or(|l| l.action == Some(id));
        // Somebody stopped its agent: nothing failed, and whoever did knows it.
        let ended = agent.and_then(|l| next::agent_of(snapshot, l)?.ended.as_ref());
        let knows = match ended {
            Some(Ended::ByAnAgent { session, .. }) => above == Some(session.as_str()),
            Some(Ended::WithItsMission) => true,
            Some(Ended::ByThePerson) | None => false,
        };
        let stopped = match ended {
            Some(_) => Some("its agent was stopped"),
            None => Some(why.as_str()).filter(|why| *why == GIVEN_UP),
        };
        let text = if agent.is_none() || stopped.is_some() || why == NEVER_CAME {
            // As it will be, for who could do it now.
            let mut mission = mission.clone();
            for action in mission.actions.iter_mut().filter(|a| a.id == id) {
                action.agent = None;
            }
            let who = next::who(snapshot, &mission, action, launches, false);
            match stopped {
                Some(why) => next::stopped(&mission, action, why, &who, &self.program),
                None => next::nobody(&mission, action, why, &who, &self.program),
            }
        } else {
            next::missed(mission, action, name, why, &self.program)
        };
        if !knows {
            say(key, &text)?;
        }
        let written = change(&|action| {
            (action.missed, action.nobody_at) = (Some(why.clone()), Some(now));
            if of_a_launch {
                action.lost_at = action.started_at;
            }
        })?;
        if written && of_a_launch {
            // For the person, whoever is above.
            let of = mission.mission.as_deref().unwrap_or(&mission.name);
            let said = text.strip_prefix("From volee: ").unwrap_or(&text);
            self.post.note_action(of, said);
        }
        Ok(written)
    }

    /// Does what one action needs. A letter has one key, so that a daemon that
    /// dies in between hands nothing twice: the next one leaves what it did not.
    fn meet(
        &self,
        snapshot: &Snapshot,
        mission: &LaunchRecord,
        launches: &[LaunchRecord],
        id: u32,
        need: &Need,
        now: i64,
    ) -> Result<bool, String> {
        let Some(action) = mission.actions.iter().find(|a| a.id == id) else {
            return Ok(false);
        };
        let write = |what: &str, session: &str, text: String| {
            let from = if what == "reminder" { REMINDER } else { VOLEE };
            let key = if what == "action" {
                letter_key(&mission.id, action)
            } else {
                format!("{what}:{}:{id}:{}", mission.id, action.at)
            };
            self.leave(snapshot, session, (key, from), text, now)
        };
        let change = |change: &dyn Fn(&mut Action)| {
            self.store.rewrite(&mission.id, |record| {
                if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
                    change(action);
                }
            })
        };
        match need {
            Need::Tell(session) => {
                write(
                    "asked",
                    session,
                    next::asked(mission, action, &self.program),
                )?;
                change(&|action| action.told_at = Some(now))
            }
            Need::Hand(launch) => {
                let by = action.started_by.clone().unwrap_or(action.by.clone());
                let mut mission = mission.clone();
                begin(&mut mission, id, launch, by.clone(), now);
                let written = self
                    .store
                    .rewrite(&mission.id, |record| begin(record, id, launch, by, now))?;
                if written {
                    self.meet(snapshot, &mission, launches, id, &Need::Leave, now)?;
                }
                Ok(written)
            }
            Need::Leave => {
                let launch = launches
                    .iter()
                    .find(|l| Some(&l.id) == action.agent.as_ref());
                let Some(session) = launch.and_then(|l| l.session_id.as_deref()) else {
                    return Ok(false);
                };
                write(
                    "action",
                    session,
                    next::letter(mission, action, &self.program),
                )
            }
            Need::Again(left) => self.again(snapshot, mission, launches, action, left, now),
            Need::Got(_) | Need::Nobody(_) | Need::Missed(_) => {
                self.lost_or_there(snapshot, mission, launches, action, need, now)
            }
            Need::Remind(session) => {
                write(
                    "reminder",
                    session,
                    next::reminder(mission, action, &self.program),
                )?;
                change(&|action| action.reminded_at = Some(now))
            }
            Need::Silent(at) => change(&|action| action.silent_at = *at),
        }
    }
}

/// Looks at the missions each time something changes, and every few seconds: a
/// turn settles with time.
pub(crate) async fn watch(keeper: Keeper, mut stop: watch::Receiver<bool>) {
    let keeper = Arc::new(keeper);
    let mut snapshots = keeper.ui.snapshots();
    loop {
        snapshots.borrow_and_update();
        let working = Arc::clone(&keeper);
        match blocking(move || working.round()).await {
            Ok(Ok(true)) => keeper.ui.look_again(),
            Ok(Ok(false)) => {}
            Ok(Err(error)) => tracing::warn!(%error, "cannot look at the missions, will retry"),
            Err(error) => tracing::warn!(%error, "cannot look at the missions, will retry"),
        }
        tokio::select! {
            changed = snapshots.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(Duration::from_secs(5)) => {}
            _ = stop.changed() => return,
        }
    }
}

/// The mission `name` and what is asked there, for the reports: the actions
/// that wait for a new agent.
pub(crate) fn wait_for_an_agent(
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    name: &str,
) -> Vec<String> {
    let Some(mission) = record_of(launches, name) else {
        return Vec::new();
    };
    mission
        .actions
        .iter()
        .filter(|a| next::is_wanted(a))
        .filter_map(|a| {
            // Nobody gets it by itself, though one may be free.
            let lost = a.missed.as_deref().filter(|_| a.agent.is_none());
            if let Some(why) = lost {
                return Some(format!("{}: {why}", next::cited(a)));
            }
            match next::who(snapshot, mission, a, launches, false) {
                Who::New(why) => Some(format!("{}: {why}", next::cited(a))),
                Who::Free(_) | Who::Busy(_) => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use volee_proto::prepare::{Phase, Preparation};
    use volee_proto::ui::MayBe;
    use volee_proto::work::{Asker, Origin};

    use super::*;

    const NOW: i64 = 1_000_000;

    fn launch() -> LaunchRecord {
        LaunchRecord {
            id: "l".to_owned(),
            kind: Place::Worker,
            name: "api".to_owned(),
            session_id: Some("api".to_owned()),
            mission: Some("cart".to_owned()),
            ..LaunchRecord::default()
        }
    }

    fn doing(reminded_at: Option<i64>, silent_at: Option<i64>) -> Action {
        Action {
            id: 1,
            state: Step::Doing,
            agent: Some("l".to_owned()),
            started_at: Some(NOW - 500_000),
            reminded_at,
            silent_at,
            ..Action::default()
        }
    }

    fn mission(actions: Vec<Action>, no_session: bool) -> LaunchRecord {
        LaunchRecord {
            id: "m".to_owned(),
            kind: Place::Mission,
            name: "cart".to_owned(),
            session_id: Some("coord".to_owned()),
            mission: Some("cart".to_owned()),
            no_session,
            actions,
            ..LaunchRecord::default()
        }
    }

    /// What the action needs, for an agent in `state` that ended a turn at
    /// `ended`.
    fn need(action: Action, state: AgentState, ended: i64, tasks: usize) -> Vec<(u32, Need)> {
        let snapshot = Snapshot {
            agents: vec![UiAgent {
                session_id: "api".to_owned(),
                alive: true,
                state: Some(state),
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        };
        let facts = StopFacts {
            turn: Some(1),
            at: Some(ended),
            background_tasks: tasks,
            ..StopFacts::default()
        };
        let stops = HashMap::from([("api".to_owned(), facts)]);
        needs(
            &snapshot,
            &stops,
            &mission(vec![action], true),
            &[launch()],
            &HashMap::new(),
            NOW,
        )
    }

    /// One that failed says nothing more: it is not reminded, and what it did has
    /// no result yet. An action left that way is settled once its agent got another.
    #[test]
    fn an_agent_that_failed_or_went_on_is_asked_nothing_more() {
        use AgentState::{Failed, Working};
        let old = NOW - 100_000;
        let silent = [(1, Need::Silent(Some(NOW - 500_000)))];
        assert_eq!(need(doing(None, None), Failed, old, 0), silent);
        assert_eq!(need(doing(None, Some(old)), Failed, old, 0), []);
        let again = [(1, Need::Silent(None))];
        assert_eq!(need(doing(None, Some(old)), Working, old, 0), again);

        let later = Action {
            id: 2,
            started_at: Some(NOW - 1000),
            ..doing(None, None)
        };
        for state in [Working, AgentState::Idle] {
            let snapshot = Snapshot {
                agents: vec![UiAgent {
                    session_id: "api".to_owned(),
                    alive: true,
                    state: Some(state),
                    ..UiAgent::default()
                }],
                ..Snapshot::default()
            };
            let of = mission(vec![doing(None, Some(old)), later.clone()], true);
            let none = HashMap::new();
            let found = needs(&snapshot, &none, &of, &[launch()], &HashMap::new(), NOW);
            assert_eq!(found, []);
        }
    }

    /// Two agents at work, an action said to go to the first one, and the other is
    /// free before: it gets nothing. Once the first one cannot, somebody is told.
    #[test]
    fn an_action_goes_to_no_other_agent_than_the_one_named() {
        let web = LaunchRecord {
            id: "w".to_owned(),
            name: "web".to_owned(),
            session_id: Some("web".to_owned()),
            ..launch()
        };
        let crew = [launch(), web];
        let seen = |api: AgentState, web: AgentState| Snapshot {
            agents: [("api", api), ("web", web)]
                .map(|(id, state)| UiAgent {
                    session_id: id.to_owned(),
                    alive: true,
                    state: Some(state),
                    ..UiAgent::default()
                })
                .into(),
            ..Snapshot::default()
        };
        let asked = Action {
            id: 2,
            by: Asker::person(),
            named: Some("l".to_owned()),
            ..Action::default()
        };
        let of = |snapshot: &Snapshot, first: Action| {
            let m = mission(vec![first, asked.clone()], true);
            let found = needs(snapshot, &HashMap::new(), &m, &crew, &HashMap::new(), NOW);
            let mut found = found.into_iter().filter(|(id, _)| *id == 2);
            found.next().map(|(_, need)| need)
        };
        let done = Action {
            state: Step::Done,
            ..doing(None, None)
        };
        let first = seen(AgentState::Working, AgentState::Idle);
        assert_eq!(of(&first, doing(None, None)), None);
        let then = seen(AgentState::Idle, AgentState::Idle);
        assert_eq!(of(&then, done.clone()), Some(Need::Hand("l".to_owned())));
        let failed = of(&seen(AgentState::Failed, AgentState::Idle), done);
        let left = next::Left {
            name: "api".to_owned(),
            why: "api failed".to_owned(),
            unseen: false,
        };
        assert_eq!(failed, Some(Need::Again(left)));
    }

    #[test]
    fn an_agent_that_rests_without_a_word_is_reminded_once() {
        use AgentState::{Idle, Working};
        let old = NOW - 60_000;
        let remind = vec![(1, Need::Remind("api".to_owned()))];
        assert_eq!(need(doing(None, None), Idle, old, 0), remind);
        // Not in the middle of something, nor right after its turn.
        assert_eq!(need(doing(None, None), Working, old, 0), []);
        assert_eq!(need(doing(None, None), Idle, NOW - 1000, 0), []);
        assert_eq!(need(doing(None, None), Idle, old, 1), []);
        // The turn that ended is the one before the action: the one since was cut.
        assert_eq!(
            need(doing(None, None), Idle, NOW - 600_000, 0),
            [(1, Need::Silent(Some(NOW - 500_000)))]
        );
        // Reminded, it did no turn since, then one: never a second reminder.
        assert_eq!(need(doing(Some(old + 1), None), Idle, old, 0), []);
        assert_eq!(
            need(doing(Some(old - 1), None), Idle, old, 0),
            [(1, Need::Silent(Some(old)))]
        );
        assert_eq!(need(doing(Some(old - 1), Some(old)), Idle, old, 0), []);
        assert_eq!(
            need(doing(Some(old - 1), Some(old)), Working, old, 0),
            [(1, Need::Silent(None))]
        );
    }

    /// `/clear` in the middle of an action: it is not given up without a word,
    /// and the next one does not start.
    #[test]
    fn a_session_that_took_over_and_did_no_turn_yet_is_not_silent() {
        use AgentState::{Failed, Idle, Stopped};
        let next = Action {
            id: 2,
            by: Asker::person(),
            ..Action::default()
        };
        let found = |state: AgentState, alive: bool, facts: StopFacts| {
            let snapshot = Snapshot {
                agents: vec![UiAgent {
                    session_id: "api".to_owned(),
                    alive,
                    state: Some(state),
                    since: Some(NOW - 400_000),
                    ..UiAgent::default()
                }],
                ..Snapshot::default()
            };
            let of = mission(vec![doing(None, None), next.clone()], true);
            let stops = HashMap::from([("api".to_owned(), facts)]);
            needs(&snapshot, &stops, &of, &[launch()], &HashMap::new(), NOW)
        };
        let took = || StopFacts {
            took_over: true,
            ..StopFacts::default()
        };
        let silent = [(1, Need::Silent(Some(NOW - 400_000)))];
        assert_eq!(found(Idle, true, took()), []);
        // One that took nothing over had its turn cut.
        assert_eq!(found(Idle, true, StopFacts::default()), silent);
        // Its program ended, or it failed: it says nothing more.
        assert_eq!(found(Stopped, false, took()), silent);
        assert_eq!(found(Failed, true, took()), silent);
        // The person cut its first turn, which has no end.
        let open = |ago: i64| StopFacts {
            open: Some((9, NOW - ago)),
            ..took()
        };
        assert_eq!(found(Idle, true, open(1000)), [], "it may still work");
        assert_eq!(found(Idle, true, open(400_000)), silent);
        // It ended a turn of its own without a word: reminded, as any other.
        let own = StopFacts {
            turn: Some(1),
            at: Some(NOW - 60_000),
            ..took()
        };
        let remind = [(1, Need::Remind("api".to_owned()))];
        assert_eq!(found(Idle, true, own), remind);
    }

    #[test]
    fn a_question_that_waits_is_no_silence() {
        let snapshot = Snapshot {
            agents: vec![UiAgent {
                session_id: "api".to_owned(),
                alive: true,
                state: Some(AgentState::Idle),
                ..UiAgent::default()
            }],
            decisions: vec![
                serde_json::from_value(serde_json::json!({
    "id": "ask:1", "kind": "question", "session_id": "api", "tool_name": "ask_human",
                "summary": "Which?", "tool_input": {}, "suggestions": [], "questions": [],
                "created_at": 1, "expires_at": NOW + 1
            }))
                .unwrap(),
            ],
            ..Snapshot::default()
        };
        let facts = StopFacts {
            turn: Some(1),
            at: Some(NOW - 60_000),
            ..StopFacts::default()
        };
        let stops = HashMap::from([("api".to_owned(), facts)]);
        let m = mission(vec![doing(None, None)], true);
        assert_eq!(
            needs(&snapshot, &stops, &m, &[launch()], &HashMap::new(), NOW),
            []
        );
    }

    #[test]
    fn a_free_agent_gets_one_action_and_a_coordinator_is_only_told() {
        let asked = |id: u32| Action {
            id,
            by: Asker::person(),
            ..Action::default()
        };
        let snapshot = Snapshot {
            agents: vec![UiAgent {
                session_id: "api".to_owned(),
                alive: true,
                state: Some(AgentState::Idle),
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        };
        let proposed = Action {
            origin: Origin::Proposed,
            ..asked(1)
        };
        let release = Action {
            release: true,
            origin: Origin::Proposed,
            ..asked(4)
        };
        let all = vec![proposed, asked(2), asked(3), release.clone()];
        let look = |actions: Vec<Action>, alone: bool| {
            let m = mission(actions, alone);
            needs(
                &snapshot,
                &HashMap::new(),
                &m,
                &[launch()],
                &HashMap::new(),
                NOW,
            )
        };
        let hand = |id: u32| vec![(id, Need::Hand("l".to_owned()))];
        assert_eq!(look(all.clone(), true), hand(2));
        assert_eq!(look(vec![release.clone()], true), [], "never alone");
        let tell = |id: u32| (id, Need::Tell("coord".to_owned()));
        assert_eq!(look(all, false), [tell(2), tell(3)]);
        let started = Action {
            started_by: Some(Asker::person()),
            ..release
        };
        assert_eq!(look(vec![started], true), hand(4));
        // What a coordinator asks is its own to start.
        let own = Action {
            by: Asker::agent("coord", "coord"),
            ..asked(5)
        };
        assert_eq!(look(vec![own], false), []);
    }

    /// The action it has stays in progress, and the next one stays in the list,
    /// until the person has answered.
    #[test]
    fn an_agent_that_waits_in_words_is_neither_reminded_nor_silent() {
        let next = Action {
            id: 2,
            by: Asker::person(),
            ..Action::default()
        };
        let m = mission(vec![doing(None, None), next], true);
        let facts = StopFacts {
            turn: Some(1),
            at: Some(NOW - 400_000),
            ..StopFacts::default()
        };
        let stops = HashMap::from([("api".to_owned(), facts)]);
        let of = |state: AgentState, waits: Option<bool>| {
            let agent = UiAgent {
                session_id: "api".to_owned(),
                alive: state == AgentState::Idle,
                state: Some(state),
                since: Some(NOW - 400_000),
                waits_for_person: waits.map(|declared| volee_proto::ui::WaitsForPerson {
                    since: NOW - 400_000,
                    why: "I wait for your go.".to_owned(),
                    declared,
                }),
                ..UiAgent::default()
            };
            let snapshot = Snapshot {
                agents: vec![agent],
                ..Snapshot::default()
            };
            needs(&snapshot, &stops, &m, &[launch()], &HashMap::new(), NOW)
        };
        for state in [AgentState::Idle, AgentState::Stopped] {
            for declared in [true, false] {
                assert_eq!(of(state.clone(), Some(declared)), [], "{state:?}");
            }
            assert_eq!(of(state, None).len(), 1, "as before, once answered");
        }
        // A question the one above has first: a reminder would end it.
        let agent = UiAgent {
            session_id: "api".to_owned(),
            alive: true,
            state: Some(AgentState::Idle),
            since: Some(NOW - 400_000),
            asks_above: Some(volee_proto::ui::AsksAbove::default()),
            ..UiAgent::default()
        };
        let snapshot = Snapshot {
            agents: vec![agent],
            ..Snapshot::default()
        };
        let m = mission(vec![doing(None, None)], true);
        let needs = needs(&snapshot, &stops, &m, &[launch()], &HashMap::new(), NOW);
        assert_eq!(needs, []);
    }

    /// Cleared, it has no turn; moved with the left arrow, it has those before.
    #[test]
    fn a_session_that_took_over_has_the_turns_it_remembers() {
        let went = |via: &str| WentOn {
            session_id: "old".to_owned(),
            into: "api".to_owned(),
            via: via.to_owned(),
            at: NOW - 200_000,
        };
        let digest = |hooks: &[(&str, serde_json::Value)]| {
            let mut digest = Digest::default();
            for (seq, (event, payload)) in (1..).zip(hooks) {
                digest.take(&volee_store::HookEvent {
                    seq,
                    received_at: NOW - 400_000 + seq,
                    event: (*event).to_owned(),
                    session_id: Some("x".to_owned()),
                    cwd: None,
                    payload: payload.to_string(),
                });
            }
            Arc::new(digest)
        };
        let turn = [
            ("UserPromptSubmit", serde_json::json!({"prompt": "go"})),
            (
                "Stop",
                serde_json::json!({"last_assistant_message": "Half of it."}),
            ),
        ];
        let old = digest(&turn);
        let of = |source: &str, went_on: &[WentOn]| {
            let new = digest(&[("SessionStart", serde_json::json!({"source": source}))]);
            let read = |id: &str| Arc::clone(if id == "old" { &old } else { &new });
            stop_of("api", went_on, &read)
        };

        let cleared = of("clear", &[went("clear")]);
        assert!(cleared.took_over && cleared.turn.is_none());
        assert!(!of("startup", &[]).took_over, "nothing before it");
        // Moved, its conversation has the turns of the one it left.
        let moved = of("resume", &[went("background")]);
        assert!(moved.took_over && moved.turn.is_some());
    }

    /// Cut in the middle of the turn of its action (a restart of the machine),
    /// resumed or not: nobody does it, and it is not reminded.
    #[test]
    fn an_agent_cut_in_its_turn_has_no_result_yet() {
        let of = |agent: UiAgent, facts: StopFacts| {
            let snapshot = Snapshot {
                agents: vec![agent],
                ..Snapshot::default()
            };
            let stops = HashMap::from([("api".to_owned(), facts)]);
            let m = mission(vec![doing(None, None)], true);
            needs(&snapshot, &stops, &m, &[launch()], &HashMap::new(), NOW)
        };
        let agent = |state: AgentState, since: i64| UiAgent {
            session_id: "api".to_owned(),
            alive: state != AgentState::Stopped,
            state: Some(state),
            since: Some(since),
            ..UiAgent::default()
        };
        let old = NOW - 400_000;
        let silent = vec![(1, Need::Silent(Some(old)))];
        for state in [AgentState::Idle, AgentState::Stopped, AgentState::Lost] {
            assert_eq!(of(agent(state.clone(), old), StopFacts::default()), silent);
            assert_eq!(of(agent(state, NOW - 5_000), StopFacts::default()), []);
        }
        // A turn ended since, then the next one was cut.
        let facts = StopFacts {
            turn: Some(1),
            at: Some(NOW - 450_000),
            open: Some((2, old)),
            ..StopFacts::default()
        };
        for state in [AgentState::Idle, AgentState::Stopped] {
            assert_eq!(of(agent(state, old), facts.clone()), silent);
        }
        // Its session is not listed any more.
        let gone = needs(
            &Snapshot::default(),
            &HashMap::new(),
            &mission(vec![doing(None, None)], true),
            &[launch()],
            &HashMap::new(),
            NOW,
        );
        assert_eq!(gone, [(1, Need::Silent(Some(NOW)))]);
    }

    /// What a daemon finds when it starts, for each step the one before died at.
    #[test]
    fn an_action_goes_on_from_what_is_seen_of_it() {
        let sent_at = NOW - 200_000;
        let action = |missed: Option<&str>| Action {
            id: 1,
            agent: Some("l".to_owned()),
            started_by: Some(Asker::person()),
            started_at: Some(sent_at),
            missed: missed.map(str::to_owned),
            ..Action::default()
        };
        let of = |way: Way, action: Action, there: bool| {
            let agent = UiAgent {
                session_id: "api".to_owned(),
                alive: true,
                state: Some(AgentState::Idle),
                ..UiAgent::default()
            };
            let snapshot = Snapshot {
                agents: there.then_some(agent).into_iter().collect(),
                ..Snapshot::default()
            };
            let ways = HashMap::from([(1, way)]);
            let m = mission(vec![action], true);
            let mut all = needs(&snapshot, &HashMap::new(), &m, &[launch()], &ways, NOW);
            assert!(all.len() < 2, "{all:?}");
            all.pop().map(|(_, need)| need)
        };
        let letter = |state: LetterState, why: Option<&str>| {
            Way::Letter(Some(Box::new(StoredLetter {
                id: 1,
                session_id: "api".to_owned(),
                name: "api".to_owned(),
                sender: None,
                text: String::new(),
                nonce: "n".to_owned(),
                state,
                created_at: sent_at,
                sent_at: (state != LetterState::Waiting).then_some(sent_at),
                settled_at: None,
                via: None,
                why: why.map(str::to_owned),
            })))
        };
        let missed = |why: &str| Some(Need::Missed(why.to_owned()));
        assert_eq!(of(Way::Letter(None), action(None), true), Some(Need::Leave));
        let waits = letter(LetterState::Waiting, Some("a dialog is open in it"));
        assert_eq!(of(waits, action(None), true), None);
        let lost = letter(LetterState::NotArrived, Some("gone"));
        assert_eq!(of(lost.clone(), action(None), true), missed("gone"));
        assert_eq!(of(lost, action(Some("gone")), true), None, "said once");
        // It may have it: never handed over again without a word.
        assert_eq!(
            of(letter(LetterState::Sent, None), action(None), true),
            None
        );
        let doubt = letter(LetterState::Sent, Some("no sign"));
        assert_eq!(of(doubt, action(None), true), missed("no sign"));
        // A sign that comes late still counts.
        for before in [None, Some("no sign")] {
            let arrived = letter(LetterState::Arrived, None);
            assert_eq!(of(arrived, action(before), true), Some(Need::Got(sent_at)));
        }
        let launched = || Way::Launch {
            heard: false,
            runs: Some(false),
        };
        assert_eq!(of(launched(), action(None), true), Some(Need::Got(sent_at)));
        assert_eq!(
            of(launched(), action(None), false),
            missed("the new agent asked for never came")
        );
        assert_eq!(
            of(launched(), action(Some("late")), true),
            Some(Need::Got(sent_at))
        );
    }

    /// A launch whose agent has no session yet.
    fn unproven() -> LaunchRecord {
        LaunchRecord {
            session_id: None,
            ..launch()
        }
    }

    /// A session of the same name, which may be that agent when `may_be` says so.
    fn namesake(may_be: bool) -> UiAgent {
        UiAgent {
            session_id: "other".to_owned(),
            name: Some("api".to_owned()),
            alive: true,
            state: Some(AgentState::Working),
            may_be: may_be.then(|| MayBe {
                launch: "l".to_owned(),
                place: Place::Worker,
                mission: Some("cart".to_owned()),
                went_from: None,
                others: Vec::new(),
            }),
            ..UiAgent::default()
        }
    }

    /// What the action `launch` was made for, of ten minutes ago, needs.
    fn of_launch(launch: LaunchRecord, agents: Vec<UiAgent>, missed: Option<&str>) -> Option<Need> {
        of_program(launch, agents, missed, Some(false))
    }

    /// The same, for one whose program `runs`.
    fn of_program(
        launch: LaunchRecord,
        agents: Vec<UiAgent>,
        missed: Option<&str>,
        runs: Option<bool>,
    ) -> Option<Need> {
        let snapshot = Snapshot {
            agents,
            ..Snapshot::default()
        };
        let action = Action {
            id: 1,
            agent: Some("l".to_owned()),
            started_by: Some(Asker::person()),
            started_at: Some(NOW - 600_000),
            missed: missed.map(str::to_owned),
            nobody_at: missed.map(|_| NOW - 1000),
            ..Action::default()
        };
        let ways = HashMap::from([(1, Way::Launch { heard: false, runs })]);
        let m = mission(vec![action], true);
        let mut all = needs(&snapshot, &HashMap::new(), &m, &[launch], &ways, NOW);
        assert!(all.len() < 2, "{all:?}");
        all.pop().map(|(_, need)| need)
    }

    /// One reading serves the round, and what is asked only since waits for the next one:
    /// it is neither said lost nor said to run.
    #[test]
    fn the_programs_are_read_once_and_only_for_what_asked_for_them() {
        let of = |programs: &Programs, looks: bool| {
            let way = programs.way(&launch(), false, looks);
            way.map(|way| match way {
                Way::Launch { runs, .. } => runs,
                Way::Letter(_) => panic!("{way:?}"),
            })
        };
        let one = |command: &str| Programs::Read(HashMap::from([(7, command.to_owned())]));
        let its = one("claude --session-id l -- do it");
        let another = one("claude --session-id other -- do it");
        assert_eq!(of(&its, true), Some(Some(true)));
        assert_eq!(of(&another, true), Some(Some(false)));
        assert_eq!(of(&Programs::Unread, true), Some(None));
        assert_eq!(of(&Programs::NotRead, true), None);
        for programs in [its, another, Programs::Unread, Programs::NotRead] {
            assert_eq!(of(&programs, false), Some(Some(false)), "{programs:?}");
        }
    }

    /// It came once its action was another agent's: both may do it, and only that is said.
    #[test]
    fn an_agent_that_runs_for_an_action_another_has_is_found() {
        let late = LaunchRecord {
            id: "late".to_owned(),
            name: "late".to_owned(),
            session_id: Some("late".to_owned()),
            action: Some(1),
            ..launch()
        };
        let agents = |alive: bool| Snapshot {
            agents: vec![UiAgent {
                session_id: "late".to_owned(),
                alive,
                state: Some(AgentState::Working),
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        };
        let has = |id: u32, agent: &str, state: Step| Action {
            id,
            agent: Some(agent.to_owned()),
            state,
            ..Action::default()
        };
        let found = |alive: bool, actions: Vec<Action>| {
            let launches = [launch(), late.clone()];
            let m = mission(actions, true);
            let found = twice(&agents(alive), &m, &launches);
            let names = |(a, late, has): &(&Action, &LaunchRecord, &LaunchRecord)| {
                (a.id, late.id.clone(), has.id.clone())
            };
            found.iter().map(names).collect::<Vec<_>>()
        };
        let both = [(1, "late".to_owned(), "l".to_owned())];
        for state in [Step::Next, Step::Doing] {
            assert_eq!(found(true, vec![has(1, "l", state)]), both);
        }
        assert_eq!(found(false, vec![has(1, "l", Step::Doing)]), []);
        assert_eq!(found(true, vec![has(1, "l", Step::Done)]), []);
        assert_eq!(found(true, vec![has(1, "late", Step::Doing)]), []);
        // It went on to something else.
        let others = vec![has(1, "l", Step::Doing), has(2, "late", Step::Doing)];
        assert_eq!(found(true, others), []);
    }

    /// The same, by the card that stands for the agent. Another of its name runs,
    /// and is not the one.
    fn of_one_that_starts(card: Option<Preparation>, state: AgentState) -> Option<Need> {
        let mut agents = vec![namesake(false)];
        agents.extend(card.map(|view| UiAgent {
            session_id: "launch:l".to_owned(),
            name: Some("api".to_owned()),
            launch: Some("l".to_owned()),
            preparation: Some(view),
            state: Some(state),
            ..UiAgent::default()
        }));
        of_launch(unproven(), agents, None)
    }

    fn preparing(phase: Phase, step: &str) -> Preparation {
        Preparation {
            launch: "l".to_owned(),
            phase,
            step: step.to_owned(),
            since: NOW - 500_000,
            why: Some("exit 1".to_owned()),
            ..Preparation::default()
        }
    }

    #[test]
    fn an_agent_whose_project_is_prepared_for_long_is_not_lost() {
        for phase in [Phase::Queued, Phase::Running, Phase::Ready] {
            let card = preparing(phase, "npm ci");
            let need = of_one_that_starts(Some(card), AgentState::Launching);
            assert_eq!(need, None, "{phase:?}");
        }
    }

    #[test]
    fn an_agent_that_waits_for_long_for_the_yes_of_the_person_is_not_lost() {
        let asks = AgentState::NeedsInput {
            request: volee_core::state::InputRequest::Question,
        };
        let card = preparing(Phase::Asks, "npm ci");
        assert_eq!(of_one_that_starts(Some(card), asks), None);
    }

    /// Its action is not said lost: its card says why it did not start, and asks
    /// the person what to do.
    #[test]
    fn a_preparation_that_failed_or_was_stopped_is_said_by_its_card() {
        for (phase, state, says) in [
            (
                Phase::Failed,
                AgentState::Failed,
                "it did not start: npm ci failed, exit 1",
            ),
            (
                Phase::Cancelled,
                AgentState::Stopped,
                "you stopped its preparation: it did not start",
            ),
        ] {
            let card = preparing(phase, "npm ci");
            assert!(phase.needs_the_person());
            assert_eq!(crate::prepare::cards::words(&card), says);
            assert_eq!(of_one_that_starts(Some(card), state), None, "{phase:?}");
        }
    }

    #[test]
    fn an_agent_that_never_came_is_said_lost_whether_a_card_is_left_or_not() {
        let lost = Some(Need::Missed(NEVER_CAME.to_owned()));
        assert_eq!(of_one_that_starts(None, AgentState::Failed), lost);
        // Its project was ready, it was to be started, and nothing showed it.
        let card = preparing(Phase::Failed, crate::prepare::STARTING);
        assert_eq!(of_one_that_starts(Some(card), AgentState::Failed), lost);
    }

    #[test]
    fn an_agent_that_a_session_may_be_is_not_said_lost() {
        let in_doubt = Some(Need::Missed(MAY_RUN.to_owned()));
        let sees = |may_be, missed| of_launch(unproven(), vec![namesake(may_be)], missed);
        assert_eq!(sees(true, None), in_doubt);
        assert_eq!(sees(true, Some(MAY_RUN)), None, "said once");
        // It is seen a little after the other was said.
        assert_eq!(sees(true, Some(NEVER_CAME)), in_doubt);
        // Who coordinates cannot say what it is, and must not have it done twice.
        assert!(MAY_RUN.contains("Do not give it again: the person says"));
        // Its client may still say which one came.
        let starting = LaunchRecord {
            starts_at: Some(NOW - 1_000),
            ..unproven()
        };
        assert_eq!(of_launch(starting, vec![namesake(false)], None), None);
    }

    #[test]
    fn an_agent_whose_program_runs_is_not_said_lost() {
        let of = |missed, runs| of_program(unproven(), Vec::new(), missed, runs);
        let runs = Some(Need::Missed(RUNS.to_owned()));
        let lost = Some(Need::Missed(NEVER_CAME.to_owned()));
        assert_eq!(of(None, Some(true)), runs);
        assert_eq!(of(Some(RUNS), Some(true)), None, "said once");
        assert_eq!(of(Some(RUNS), Some(false)), lost, "it ended");
        // The programs could not be read: what was said holds.
        assert_eq!(of(Some(RUNS), None), None);
    }

    /// Nothing says whether it started. For a while that is only waited for; then who is
    /// above reads it as a doubt, once, until something is known.
    #[test]
    fn a_start_nobody_can_judge_is_said_as_a_doubt() {
        let doubt = Some(Need::Missed(UNSURE.to_owned()));
        let lost = Some(Need::Missed(NEVER_CAME.to_owned()));
        let since = |ago: i64| LaunchRecord {
            starts_at: Some(NOW - ago),
            ..unproven()
        };
        // The programs cannot be read.
        let unread = |ago, missed| of_program(since(ago), Vec::new(), missed, None);
        assert_eq!(unread(UNSURE_MS - 1, None), None);
        assert_eq!(unread(UNSURE_MS, None), doubt);
        assert_eq!(unread(UNSURE_MS, Some(UNSURE)), None, "said once");
        // Claude Code says that it is starting, for ever.
        let starting = |ago, missed| {
            let launch = LaunchRecord {
                session_id: Some("other".to_owned()),
                ..since(ago)
            };
            let agent = UiAgent {
                state: Some(AgentState::Launching),
                ..namesake(false)
            };
            of_launch(launch, vec![agent], missed)
        };
        assert_eq!(starting(UNSURE_MS - 1, None), None);
        assert_eq!(starting(UNSURE_MS, None), doubt);
        assert_eq!(starting(UNSURE_MS, Some(UNSURE)), None, "said once");
        // It is known at last.
        assert_eq!(of_launch(since(UNSURE_MS), vec![], Some(UNSURE)), lost);
        assert!(forbids(UNSURE) && UNSURE.contains("Do not give it again"));
    }

    /// A new agent was asked for, and its launch died before it had its place, or failed.
    /// Another one is free: it gets nothing, and what happened is said once.
    #[test]
    fn what_a_new_agent_was_asked_for_goes_to_nobody_else() {
        let asked_at = NOW - 2 * STARTS_MS;
        let action = |started_at: i64, missed: Option<&str>, lost_at: Option<i64>| Action {
            id: 1,
            started_by: Some(Asker::person()),
            started_at: Some(started_at),
            missed: missed.map(str::to_owned),
            lost_at,
            ..Action::default()
        };
        let snapshot = Snapshot {
            agents: vec![UiAgent {
                session_id: "api".to_owned(),
                alive: true,
                state: Some(AgentState::Idle),
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        };
        let of = |action: Action, no_session: bool| {
            let m = mission(vec![action], no_session);
            let none = HashMap::new();
            needs(&snapshot, &none, &m, &[launch()], &HashMap::new(), NOW)
        };
        let nobody = [(1, Need::Nobody(NEVER_CAME.to_owned()))];
        for no_session in [true, false] {
            let of =
                |started_at, missed, lost_at| of(action(started_at, missed, lost_at), no_session);
            let launching = of(NOW - 1000, None, None);
            assert!(launching.is_empty(), "{launching:?}");
            assert_eq!(of(asked_at, None, None), nobody);
            // Its client said that it failed: at once.
            assert_eq!(of(NOW - 1000, Some(NEVER_CAME), None), nobody);
            let told = of(asked_at, Some(NEVER_CAME), Some(asked_at));
            assert!(told.is_empty(), "{told:?}");
            // Another launch, which died too.
            assert_eq!(of(asked_at, None, Some(asked_at - 1)), nobody);
        }
        let m = mission(
            vec![action(asked_at, Some(NEVER_CAME), Some(asked_at))],
            true,
        );
        let waits = wait_for_an_agent(&snapshot, &[m, launch()], "cart");
        assert_eq!(waits.len(), 1, "{waits:?}");
        assert!(waits[0].ends_with(NEVER_CAME), "{waits:?}");
    }

    #[test]
    fn what_the_person_says_of_that_session_settles_the_action() {
        // It is that agent: its action reached it.
        let its = LaunchRecord {
            session_id: Some("other".to_owned()),
            ..launch()
        };
        let reached = Some(Need::Got(NOW - 600_000));
        assert_eq!(
            of_launch(its, vec![namesake(false)], Some(MAY_RUN)),
            reached
        );
        // It is not: now it is said lost, once, and by a letter of its own.
        let lost = Some(Need::Missed(NEVER_CAME.to_owned()));
        let sees = |missed| of_launch(unproven(), vec![namesake(false)], Some(missed));
        assert_eq!(sees(MAY_RUN), lost);
        assert_eq!(sees(NEVER_CAME), None, "said once");
    }

    /// One letter for each thing said, the same one when a daemon died before it wrote it.
    #[test]
    fn each_reason_has_one_letter_of_its_own() {
        let key = |started_at: i64, missed: Option<(&str, i64)>, why: &str| {
            let action = Action {
                started_at: Some(started_at),
                missed: missed.map(|(before, _)| before.to_owned()),
                nobody_at: missed.map(|(_, at)| at),
                ..Action::default()
            };
            missed_key("m", &action, why)
        };
        let first = key(1, None, NEVER_CAME);
        assert_eq!(first, key(1, None, NEVER_CAME));
        // The next launch for it failed the same way.
        assert_ne!(first, key(2, None, NEVER_CAME));
        // Another reason, and the first one again.
        let runs = key(1, Some((NEVER_CAME, 5)), RUNS);
        let again = key(1, Some((RUNS, 6)), NEVER_CAME);
        let last = key(1, Some((NEVER_CAME, 7)), RUNS);
        let all: HashSet<&String> = [&first, &runs, &again, &last].into();
        assert_eq!(all.len(), 4, "{all:?}");
        assert_eq!(runs, key(1, Some((NEVER_CAME, 5)), RUNS));
        assert_ne!(runs, key(1, Some((NEVER_CAME, 5)), MAY_RUN));
    }

    /// A database of before: it is said lost in other words, and nothing says when.
    #[test]
    fn what_an_earlier_volee_said_lost_is_the_same_loss() {
        let mut kept = serde_json::to_value(Action {
            id: 1,
            agent: Some("l".to_owned()),
            started_at: Some(1),
            ..Action::default()
        })
        .unwrap();
        kept["missed"] = "it was launched, and never came".into();
        let action: Action = serde_json::from_value(kept).unwrap();
        assert_eq!(action.nobody_has_it(), Some(NEVER_CAME));
        // It is written once, under the letter that said it.
        let ways = |action: &Action| {
            let way = Way::Launch {
                heard: false,
                runs: Some(false),
            };
            let all = HashMap::from([(1, way)]);
            let m = mission(vec![action.clone()], true);
            let none = HashMap::new();
            needs(&Snapshot::default(), &none, &m, &[unproven()], &all, NOW)
        };
        assert_eq!(ways(&action), [(1, Need::Missed(NEVER_CAME.to_owned()))]);
        let said = missed_key("m", &action, NEVER_CAME);
        assert_eq!(said, format!("missed:{}", letter_key("m", &action)));
        let written = Action {
            nobody_at: Some(NOW),
            ..action
        };
        assert_eq!(ways(&written), []);
    }
}
