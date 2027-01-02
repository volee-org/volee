//! The next action of a worker whose conversation is heavy (ADR 0094, point 3):
//! whether a fresh agent does it instead, and what waits for that.
//!
//! The daemon starts nobody. An open interface is asked to ([`Board::starts`]), and
//! a client that starts the action itself gets that launch in its answer. What is
//! not taken goes to the agent that is there, as before, and the Journal says why.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use volee_core::practice::{HEAVY_SESSION, Part, Subject, Verdict, find};
use volee_proto::fresh::Next;
use volee_proto::mission::display_name;
use volee_proto::records::{LaunchRecord, Seat};
use volee_proto::tune::Temporary;
use volee_proto::ui::{Snapshot, UiAgent};
use volee_proto::weight::CacheState;

use super::facts::Of;
use super::values::Values;
use super::when::{self, Facts, Moment, heavy_words};
use super::worker::{self, About};
use crate::practice::stands::Stands;
use crate::practice::{Offer, Practices};
use crate::server::Shared;
use crate::ui::LaunchStore;

/// How long an open interface has to take a launch. It hears of it within a second:
/// past that, none of them knows how to, and the action waits for nobody.
pub(crate) const TAKE_MS: i64 = 20_000;

/// How long the next action waits for an answer to the advice. Short: the agent is
/// there, and a person who is at volee sees it at once.
pub(crate) const ANSWER_MS: i64 = 5 * 60_000;

/// How long before its cache turns cold a warm agent is given its action after all.
const BEFORE_COLD_MS: i64 = 60_000;

/// Until when an answer is waited for since `from`: [`ANSWER_MS`], or less when the warm
/// cache of the agent turns cold before, at `cold_at`.
pub(crate) fn answer_by(from: i64, cold_at: Option<i64>) -> i64 {
    let late = from + ANSWER_MS;
    cold_at.map_or(late, |at| late.min(at - BEFORE_COLD_MS))
}

/// What the weighing of the agent an action would go to says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Weighed {
    /// Light, or nobody measured it, or the setting says never: as today.
    Goes,
    /// Heavy, and it holds something.
    Holds { heavy: String, why: String },
    /// Heavy, and nothing of it would be lost.
    Free(Box<Free>),
}

/// A heavy agent that holds nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Free {
    pub(crate) session: String,
    pub(crate) name: String,
    /// How heavy, in words.
    pub(crate) heavy: String,
    pub(crate) tokens: u64,
    /// volee does it by itself; else it is proposed.
    pub(crate) does: bool,
    /// When its warm cache turns cold.
    pub(crate) cold_at: Option<i64>,
    pub(crate) temporary: Temporary,
    pub(crate) stands: Stands,
}

impl Free {
    /// Why a fresh agent does it, after "a new agent does it, ".
    pub(crate) fn why(&self) -> String {
        format!(
            "instead of {}, which holds nothing: {}",
            self.name, self.heavy
        )
    }

    /// What is added to the task of the fresh agent: where the temporary files of the
    /// one before it are.
    pub(crate) fn left(&self) -> Option<String> {
        let Temporary::Holds { count, folder } = &self.temporary else {
            return None;
        };
        Some(format!(
            "{} did the action before, in a conversation that is stopped. Its temporary files \
             ({count}) were left where they are: {}",
            self.name,
            folder.display()
        ))
    }
}

/// Whether an action waits for a fresh agent instead of going to the one there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kept {
    /// It goes to the agent there, with what the Journal says when that one is heavy.
    Goes(Option<String>),
    /// It waits from now on: the interfaces are told at once.
    Anew,
    /// It still waits.
    Waits,
}

/// Whether `agent` is heavy, by the table that a lead is judged by.
pub(crate) fn heavy(agent: &UiAgent, values: &Values, now: i64) -> Option<(u64, Moment)> {
    let facts = Facts {
        tokens: agent.context_tokens,
        window: agent.context_window.map(|window| window.tokens),
        model: agent.model.clone(),
        cache: agent.cache.map(|cache| cache.at(now)),
        ..Facts::default()
    };
    when::heavy(&facts, values)
}

/// What volee does of a heavy conversation where `agent` works.
pub(crate) fn stance(practices: &Practices, agent: &UiAgent) -> (Verdict, Stands) {
    let stands = Stands::of(agent.repo.as_deref(), agent.mission.as_deref());
    let subject = Subject::Agent(agent.session_id.clone());
    let verdict = find(HEAVY_SESSION).map_or(Verdict::Nothing, |practice| {
        let stance = practices.stance(practice, Part::Act, &stands.place(), Some(&subject));
        stance.verdict
    });
    (verdict, stands)
}

/// What weighs an agent: the facts are read where the daemon keeps them.
pub(crate) struct Scale {
    shared: Arc<Shared>,
    values: Values,
}

impl Scale {
    pub(crate) fn new(shared: &Arc<Shared>) -> Self {
        Self {
            shared: Arc::clone(shared),
            values: Values::read(|name| std::env::var(name).ok()),
        }
    }

    pub(crate) fn board(&self) -> &Board {
        &self.shared.practice.next
    }

    /// Whether `agent` is heavy, by the table that a lead is judged by.
    fn heavy(&self, agent: &UiAgent, now: i64) -> Option<(u64, Moment)> {
        heavy(agent, &self.values, now)
    }

    /// Whether `agent` is heavy now.
    pub(crate) fn is_heavy(&self, agent: &UiAgent, now: i64) -> bool {
        self.heavy(agent, now).is_some()
    }

    /// What the setting says of a heavy conversation where `agent` works.
    pub(crate) fn says(&self, agent: &UiAgent) -> Verdict {
        self.stance(agent).0
    }

    /// What volee does of it where `agent` works.
    fn stance(&self, agent: &UiAgent) -> (Verdict, Stands) {
        stance(&self.shared.practice, agent)
    }

    /// Weighs the agent of `launch`, which would get the next action of `mission`.
    /// What it holds is read only when it is heavy and the setting asks.
    pub(crate) fn weigh(
        &self,
        snapshot: &Snapshot,
        store: &LaunchStore,
        launches: &[LaunchRecord],
        mission: &LaunchRecord,
        launch: &LaunchRecord,
    ) -> Weighed {
        let now = crate::acts::now_ms();
        let Some(agent) = crate::missions::agent_of(snapshot, launch) else {
            return Weighed::Goes;
        };
        let Some((tokens, moment)) = self.heavy(agent, now) else {
            return Weighed::Goes;
        };
        let (verdict, stands) = self.stance(agent);
        if verdict == Verdict::Nothing {
            return Weighed::Goes;
        }
        let heavy = heavy_words(tokens, moment);
        let holds = |why: &str| Weighed::Holds {
            heavy: heavy.clone(),
            why: why.to_owned(),
        };
        let services = self.shared.services.get();
        let dir = services.and_then(|s| s.notices_file.as_deref()?.parent());
        let actions = services.and_then(|s| s.actions.as_ref());
        let (Some(dir), Some(actions)) = (dir, actions) else {
            return holds("volee cannot read its own files");
        };
        let Some(seat) = launch.seat.as_ref() else {
            return holds("volee does not know where it works");
        };
        let others = launches.iter().filter(|other| other.id != launch.id);
        let others: Vec<&Seat> = others.filter_map(|other| other.seat.as_ref()).collect();
        let its = mission.actions.iter();
        let its = its.filter(|action| action.agent.as_ref() == Some(&launch.id));
        // Its task reached it a moment after its launch was written, as the words of the
        // person: they are no word said during the action.
        let task = launch.task.as_deref().unwrap_or_default().trim();
        let first = launch.first_turn.as_ref().map(|turn| turn.at);
        let began = first.max(store.task_read_at(&agent.session_id, task));
        let about = About {
            seat,
            others: &others,
            action_at: its.filter_map(|action| action.started_at).max().max(began),
            reports: services.and_then(|s| s.reports_file.clone()),
            claimed: actions.claimed(&agent.session_id),
            quiet_ms: self.values.quiet_on_a_yes_ms,
        };
        let of = Of {
            snapshot,
            store,
            dir,
            agent,
            record: launch.is_of(&agent.session_id).then_some(launch),
            views: &self.shared.views,
        };
        let (held, temporary) = worker::read(&of, &about);
        if let Some(held) = held {
            tracing::debug!(row = ?held.row, why = held.why, "a heavy agent holds something");
            return holds(&held.why);
        }
        let warm = agent.cache.filter(|c| c.at(now) == CacheState::Warm);
        Weighed::Free(Box::new(Free {
            session: agent.session_id.clone(),
            name: display_name(agent),
            heavy,
            tokens,
            does: verdict == Verdict::Do,
            cold_at: warm.and_then(|cache| cache.cold_at),
            temporary,
            stands,
        }))
    }

    /// Whether the action `id` of `mission`, which would go to `launch` now, waits for
    /// a fresh agent. Called at each look, before the
    /// action is handed over.
    pub(crate) fn keeps(
        &self,
        (snapshot, store): (&Snapshot, &LaunchStore),
        launches: &[LaunchRecord],
        mission: &LaunchRecord,
        (id, launch): (u32, &LaunchRecord),
        now: i64,
    ) -> Kept {
        let name = mission.mission.clone().unwrap_or_default();
        let key = (name, id);
        let board = &self.shared.practice.next;
        let opened = || {
            let ui = self.shared.ui.get();
            ui.is_some_and(|ui| ui.is_open_somewhere())
        };
        let goes = |heavy: &str, name: &str, why: &str| {
            let said = format!(
                "action {id} goes to {name} all the same, and no fresh agent does it: {why} \
                 ({heavy})"
            );
            Kept::Goes(Some(said))
        };
        let Some(entry) = board.of(&key) else {
            return match self.weigh(snapshot, store, launches, mission, launch) {
                Weighed::Goes => Kept::Goes(None),
                Weighed::Holds { heavy, why } => goes(&heavy, &launch.name, &why),
                Weighed::Free(free) if !opened() => goes(&free.heavy, &free.name, NOT_OPEN),
                Weighed::Free(free) => {
                    let entry = Entry::new(&free, now);
                    if !free.does {
                        self.shared.practice.offer(offer(&key, &free, board));
                    }
                    board.put(key, entry);
                    Kept::Anew
                }
            };
        };
        let agent = crate::missions::agent_of(snapshot, launch);
        if entry.settled {
            return Kept::Goes(None);
        }
        let subject = Subject::Agent(entry.session.clone());
        let same = agent.filter(|agent| agent.session_id == entry.session);
        let stance = same.map(|agent| self.stance(agent).0);
        let over = match stance {
            // Another agent, or the setting was changed: it is judged again next time.
            None | Some(Verdict::Nothing) => Some(None),
            Some(_) if !opened() => Some(Some(NOT_OPEN)),
            Some(_) if entry.agreed_at.is_some() => {
                let agreed = entry.agreed_at.unwrap_or(now);
                (now - agreed >= TAKE_MS).then_some(Some("no open volee started one in time"))
            }
            Some(Verdict::Do) => {
                board.agree(&key, now);
                return Kept::Anew;
            }
            Some(Verdict::Propose) => {
                let practices = &self.shared.practice;
                if practices.was_answered(HEAVY_SESSION, &subject, &event(&key)) {
                    // The Journal has the answer.
                    Some(None)
                } else {
                    (now >= entry.until).then_some(Some("nobody answered the advice in time"))
                }
            }
        };
        let Some(why) = over else {
            return Kept::Waits;
        };
        self.shared.practice.withdraw(HEAVY_SESSION, &subject);
        board.settle(&key);
        why.map_or(Kept::Goes(None), |why| goes(&entry.heavy, &entry.name, why))
    }

    /// Forgets what waits for a fresh agent and is not in `still`: it was started,
    /// dropped, or its agent works again.
    pub(crate) fn forget(&self, still: &[Key]) {
        for session in self.shared.practice.next.keep_only(still) {
            let subject = Subject::Agent(session);
            self.shared.practice.withdraw(HEAVY_SESSION, &subject);
        }
    }
}

const NOT_OPEN: &str = "volee is open nowhere, and the daemon starts nobody";

/// The mission, by its name, and the number of the action.
pub(crate) type Key = (String, u32);

/// What names the advice of one action: it is said once.
fn event((mission, id): &Key) -> String {
    format!("next:{mission}/{id}")
}

/// The advice, whose yes lets an open interface start the fresh agent.
fn offer(key: &Key, free: &Free, board: &Arc<Board>) -> Offer {
    let (mission, id) = key;
    let (board, of) = (Arc::clone(board), key.clone());
    Offer {
        practice: HEAVY_SESSION,
        part: Part::Act,
        subject: Subject::Agent(free.session.clone()),
        about: free.name.clone(),
        event: event(key),
        agent: Some(free.session.clone()),
        always: free.stands.always(),
        project: free.stands.project.clone(),
        mission: Some(mission.clone()),
        projects: free.stands.unsure(),
        seen: format!("{} is heavy, and action {id} waits for it", free.name),
        why: format!(
            "{}. A fresh agent starts from the result of the action before. Nothing of it would \
             be lost: all is delivered, nothing runs or waits, and its conversation can be \
             resumed",
            free.heavy
        ),
        cost: free.tokens,
        yes: Some((
            format!(
                "releases {} and starts a fresh agent for action {id}",
                free.name
            ),
            Arc::new(move || {
                if board.agree(&of, crate::acts::now_ms()) {
                    Ok(format!(
                        "this volee starts a fresh agent for action {}",
                        of.1
                    ))
                } else {
                    Err("its next action went on already".to_owned())
                }
            }),
        )),
    }
}

/// A next action that waits for a fresh agent.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    session: String,
    name: String,
    heavy: String,
    since: i64,
    until: i64,
    /// When the setting, or the person, said yes.
    agreed_at: Option<i64>,
    /// It goes to the agent that is there: nothing is tried again.
    settled: bool,
}

impl Entry {
    fn new(free: &Free, now: i64) -> Self {
        Self {
            session: free.session.clone(),
            name: free.name.clone(),
            heavy: free.heavy.clone(),
            since: now,
            until: answer_by(now, free.cold_at),
            agreed_at: free.does.then_some(now),
            settled: false,
        }
    }
}

/// The next actions that wait for a fresh agent. In memory only: a daemon that
/// starts again judges again.
#[derive(Debug, Default)]
pub(crate) struct Board {
    waits: Mutex<HashMap<Key, Entry>>,
    /// The sessions volee releases by itself now.
    releases: Mutex<HashSet<String>>,
}

/// While it lives, the release of this session is volee's own.
pub(crate) struct ByItself<'a>(&'a Board, String);

impl Drop for ByItself<'_> {
    fn drop(&mut self) {
        self.0.releases().remove(&self.1);
    }
}

impl Board {
    fn all(&self) -> std::sync::MutexGuard<'_, HashMap<Key, Entry>> {
        // An entry is whole between two statements, whoever panicked.
        self.waits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn releases(&self) -> std::sync::MutexGuard<'_, HashSet<String>> {
        self.releases.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes that volee releases `session` by itself, until what this gives is dropped.
    pub(crate) fn by_itself(&self, session: &str) -> ByItself<'_> {
        self.releases().insert(session.to_owned());
        ByItself(self, session.to_owned())
    }

    /// Whether the release of `session` that runs is volee's own: who runs it writes it in
    /// the Journal.
    pub(crate) fn releases_by_itself(&self, session: &str) -> bool {
        self.releases().contains(session)
    }

    fn of(&self, key: &Key) -> Option<Entry> {
        self.all().get(key).cloned()
    }

    fn put(&self, key: Key, entry: Entry) {
        self.all().insert(key, entry);
    }

    /// Notes the yes. Whether the action still waited for one.
    fn agree(&self, key: &Key, now: i64) -> bool {
        let mut all = self.all();
        let Some(entry) = all.get_mut(key).filter(|entry| !entry.settled) else {
            return false;
        };
        entry.agreed_at.get_or_insert(now);
        true
    }

    /// The action goes to the agent that is there, whatever it weighs.
    pub(crate) fn settle(&self, key: &Key) {
        let mut all = self.all();
        let entry = all.entry(key.clone()).or_insert_with(|| Entry {
            session: String::new(),
            name: String::new(),
            heavy: String::new(),
            since: 0,
            until: 0,
            agreed_at: None,
            settled: false,
        });
        entry.settled = true;
    }

    /// Whether the action goes to the agent that is there, whatever it weighs.
    pub(crate) fn is_settled(&self, key: &Key) -> bool {
        self.all().get(key).is_some_and(|entry| entry.settled)
    }

    /// Whether an interface was asked to start it, and did not yet.
    pub(crate) fn is_offered(&self, next: &Next) -> bool {
        let key = (next.mission.clone(), next.action);
        let all = self.all();
        let entry = all.get(&key).filter(|entry| !entry.settled);
        entry.is_some_and(|entry| entry.agreed_at.is_some() && entry.since == next.since)
    }

    /// Keeps what is settled or in `still`; the sessions of the others.
    fn keep_only(&self, still: &[Key]) -> Vec<String> {
        let mut gone = Vec::new();
        self.all().retain(|key, entry| {
            let keep = entry.settled || still.contains(key);
            if !keep {
                gone.push(entry.session.clone());
            }
            keep
        });
        gone
    }

    /// What an open interface is asked to start.
    pub(crate) fn starts(&self) -> Vec<Next> {
        let all = self.all();
        let agreed = all
            .iter()
            .filter(|(_, entry)| !entry.settled && entry.agreed_at.is_some());
        let mut starts: Vec<Next> = agreed
            .map(|((mission, action), entry)| Next {
                mission: mission.clone(),
                action: *action,
                since: entry.since,
            })
            .collect();
        starts.sort_by(|one, other| {
            (one.since, &one.mission, one.action).cmp(&(other.since, &other.mission, other.action))
        });
        starts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free(does: bool, cold_at: Option<i64>) -> Free {
        Free {
            session: "s1".to_owned(),
            name: "cart".to_owned(),
            heavy: "its conversation is 260k: each turn reads all of it again".to_owned(),
            tokens: 260_000,
            does,
            cold_at,
            temporary: Temporary::Empty,
            stands: Stands::of(Some("shop"), Some("cart")),
        }
    }

    fn key() -> Key {
        ("cart".to_owned(), 2)
    }

    #[test]
    fn what_is_proposed_is_started_only_once_agreed() {
        let board = Arc::new(Board::default());
        board.put(key(), Entry::new(&free(false, None), 10));
        assert_eq!(board.starts(), []);
        let offer = offer(&key(), &free(false, None), &board);
        let (_, yes) = offer.yes.unwrap();
        yes().unwrap();
        let next = Next {
            mission: "cart".to_owned(),
            action: 2,
            since: 10,
        };
        assert_eq!(board.starts(), std::slice::from_ref(&next));
        assert!(board.is_offered(&next));
        // One that went on since is not started by an interface that is late.
        assert!(!board.is_offered(&Next {
            since: 9,
            ..next.clone()
        }));
        board.settle(&key());
        assert!(!board.is_offered(&next) && board.starts().is_empty());
        assert!(yes().is_err());
        assert!(board.is_settled(&key()));
    }

    #[test]
    fn a_warm_agent_is_not_left_to_turn_cold_for_an_answer() {
        assert_eq!(Entry::new(&free(false, None), 0).until, ANSWER_MS);
        let soon = Entry::new(&free(false, Some(3 * 60_000)), 0);
        assert_eq!(soon.until, 2 * 60_000);
        // What the setting says needs no answer.
        assert_eq!(Entry::new(&free(true, None), 7).agreed_at, Some(7));
    }

    #[test]
    fn what_no_longer_waits_is_forgotten_and_what_is_settled_stays() {
        let board = Board::default();
        board.put(key(), Entry::new(&free(true, None), 0));
        board.settle(&("refunds".to_owned(), 1));
        assert_eq!(board.keep_only(&[key()]), Vec::<String>::new());
        assert_eq!(board.keep_only(&[]), ["s1"]);
        assert!(board.is_settled(&("refunds".to_owned(), 1)));
    }

    #[test]
    fn the_fresh_agent_is_told_where_the_temporary_files_are() {
        assert_eq!(free(true, None).left(), None);
        let free = Free {
            temporary: Temporary::Holds {
                count: 3,
                folder: "/jobs/s1/tmp".into(),
            },
            ..free(true, None)
        };
        let said = free.left().unwrap();
        assert!(
            said.contains("(3)") && said.ends_with("/jobs/s1/tmp"),
            "{said}"
        );
    }
}
