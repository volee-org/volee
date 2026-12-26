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
use volee_proto::ui::{Place, Snapshot};
use volee_proto::work::{Action, Step};
use volee_store::NewLetter;

use super::next::{self, Who};
use super::{begin, record_of};
use crate::letters::{Post, REMINDER, VOLEE};
use crate::reports::{StopFacts, settled};
use crate::support::blocking;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// What an action needs now.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Need {
    /// Hand it to the agent of this launch.
    Hand(String),
    /// Tell the coordinator, whose session this is, that somebody asks for it.
    Tell(String),
    /// Remind the agent, whose session this is.
    Remind(String),
    /// Note since when the agent rests without a word after that, or that it
    /// works again.
    Silent(Option<i64>),
}

/// What each action of `mission` needs. An agent gets one action at a time.
fn needs(
    snapshot: &Snapshot,
    stops: &HashMap<String, StopFacts>,
    mission: &LaunchRecord,
    launches: &[LaunchRecord],
    now: i64,
) -> Vec<(u32, Need)> {
    let mut found = Vec::new();
    for action in mission.actions.iter().filter(|a| a.state == Step::Doing) {
        if let Some(need) = of_one_done(snapshot, stops, action, launches, now) {
            found.push((action.id, need));
        }
    }
    let mut given = HashSet::new();
    for action in mission.actions.iter().filter(|a| next::is_wanted(a)) {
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
            if let Some(to) = to.filter(|_| !own && action.started_by.is_none()) {
                found.push((action.id, Need::Tell(to)));
                continue;
            }
        }
        if (mission.no_session || action.started_by.is_some())
            && let Who::Free(launch) = next::who(snapshot, mission, action, launches, false)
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
    let agent = next::agent_of(snapshot, launch)?;
    if matches!(agent.state, Some(AgentState::Working)) {
        return action.silent_at.map(|_| Need::Silent(None));
    }
    let facts = stops.get(&agent.session_id)?;
    // The end of a turn it did since the action, or the reminder, reached it.
    let since = action.reminded_at.or(action.started_at)?;
    let ended = facts.at.filter(|at| *at > since)?;
    if !next::rests(snapshot, agent) || !settled(agent, Some(facts), now) {
        return None;
    }
    match action.reminded_at {
        // Not one that was stopped: that would start it again.
        None if agent.alive && agent.ended.is_none() => {
            Some(Need::Remind(agent.session_id.clone()))
        }
        _ => silent(ended),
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
}

impl Keeper {
    fn stops(
        &self,
        snapshot: &Snapshot,
        of: &HashSet<&str>,
    ) -> Result<HashMap<String, StopFacts>, String> {
        let store = volee_store::Store::open(&self.database).map_err(|e| e.to_string())?;
        let facts = snapshot
            .agents
            .iter()
            .filter(|a| of.contains(a.session_id.as_str()))
            .map(|a| {
                let digest = self.agents.digests().of(&store, &a.session_id);
                (a.session_id.clone(), crate::reports::stop_facts(&digest))
            });
        Ok(facts.collect())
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
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = self.store.open()?;
        let missions: Vec<&LaunchRecord> = launches
            .iter()
            .filter(|l| l.kind == Place::Mission && !l.actions.is_empty())
            .collect();
        if missions.is_empty() {
            return Ok(false);
        }
        let sessions = launches
            .iter()
            .filter(|l| l.kind == Place::Worker && l.mission.is_some())
            .filter_map(|l| l.session_id.as_deref())
            .collect();
        let stops = self.stops(&snapshot, &sessions)?;
        let now = crate::acts::now_ms();
        let mut changed = false;
        for mission in missions {
            for (id, need) in needs(&snapshot, &stops, mission, &launches, now) {
                changed |= self.meet(&snapshot, mission, &launches, id, &need, now)?;
            }
        }
        Ok(changed)
    }

    /// Does what one action needs. The letter goes first: it has one key, and a
    /// daemon that dies in between hands nothing twice.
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
            let name = snapshot
                .agents
                .iter()
                .find(|a| a.session_id == session)
                .map_or_else(|| session.to_owned(), volee_proto::mission::display_name);
            self.post.leave(NewLetter {
                key: format!("{what}:{}:{id}:{}", mission.id, action.at),
                session_id: session.to_owned(),
                name,
                sender: Some((from.to_owned(), VOLEE.to_owned())),
                text,
                nonce: String::new(),
                at: now,
            })
        };
        let change = |change: &dyn Fn(&mut Action)| {
            self.store.rewrite(&mission.id, |record| {
                if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
                    change(action);
                }
            })
        };
        match need {
            Need::Tell(session) => write(
                "asked",
                session,
                next::asked(mission, action, &self.program),
            ),
            Need::Hand(launch) => {
                let session = launches
                    .iter()
                    .find(|l| l.id == *launch)
                    .and_then(|l| l.session_id.as_deref());
                let Some(session) = session else {
                    return Ok(false);
                };
                write(
                    "action",
                    session,
                    next::letter(mission, action, &self.program),
                )?;
                let by = action.started_by.clone().unwrap_or(action.by.clone());
                self.store
                    .rewrite(&mission.id, |record| begin(record, id, launch, by, now))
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
        .filter_map(|a| match next::who(snapshot, mission, a, launches, false) {
            Who::New(why) => Some(format!("action {} ({}): {why}", a.id, a.goal)),
            Who::Free(_) | Who::Busy(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::UiAgent;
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
            NOW,
        )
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
        // The turn that ended is the one before the action.
        assert_eq!(need(doing(None, None), Idle, NOW - 600_000, 0), []);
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
        assert_eq!(needs(&snapshot, &stops, &m, &[launch()], NOW), []);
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
            needs(&snapshot, &HashMap::new(), &m, &[launch()], NOW)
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
}
