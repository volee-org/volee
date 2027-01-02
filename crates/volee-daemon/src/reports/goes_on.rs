//! An action done that leaves the parent nothing to decide (ADR 0094, point 4): one
//! more kind of report that asks nothing, for the practice of [`super::quiet`]. No
//! model: each condition is a fact volee holds, and one it cannot read means that the
//! report asks something.
//!
//! Such a report asks nothing only for as long as another asked action of the mission
//! goes on, whose end the same parent will be told: [`still`] is looked at again at each
//! round, and the report wakes its parent once that no longer holds.
//!
//! Pure, but for [`check_failed`].

use volee_core::AgentState;
use volee_core::proof::Doubt;
use volee_proto::act::ProofView;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{MissionCard, Place, Snapshot, UiAgent};
use volee_proto::waits::unanswered;
use volee_proto::work::{Action, Origin, Step};

use super::{StopFacts, at_rest, busy, mission_of};
use crate::actions::Actions;
use crate::agents_view::Agents;
use crate::missions::wait_for_an_agent;
use crate::review::Target;

/// How long after the last turn of an agent its report may still come: the turn settles,
/// and git is read.
const COMES_MS: i64 = 30_000;

/// The mission whose other actions go on, when the turn `child` ended says only that what
/// it did is done. `None`: the report asks its parent something, or volee does not know.
pub(super) fn of(
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    child: &UiAgent,
    facts: Option<&StopFacts>,
    now: i64,
) -> Option<String> {
    let facts = facts.filter(|stop| stop.cut(now).is_none() && stop.error.is_none())?;
    let (turn, parent) = (facts.prompted.unwrap_or_default(), child.parent.as_deref()?);
    let waits = child.waits_for_person.is_some()
        || child.asks_above.is_some()
        || unanswered(snapshot, child).is_some();
    if waits || child.interrupted.is_some() {
        return None;
    }
    let mission = mission_of(snapshot, child)?;
    let its = |a: &&Action| a.agent.is_some() && a.agent == child.launch;
    let told = |a: &&Action| a.state == Step::Done && a.done_at.is_some_and(|at| at >= turn);
    let mut done = mission.actions.iter().filter(its).filter(told).peekable();
    done.peek()?;
    let mut since = turn;
    for action in done {
        let result = action.result.as_deref().unwrap_or_default();
        if action.stuck || result.trim().is_empty() {
            return None;
        }
        // What it proposed in an earlier turn of the same action was not told yet.
        since = since.min(action.started_at?);
    }
    let silent = |a: &Action| a.state == Step::Doing && a.silent_at.is_some_and(|at| at >= turn);
    let proposed = |a: &Action| {
        a.origin == Origin::Proposed
            && a.by.session.as_ref() == Some(&child.session_id)
            && a.at >= since
    };
    let mut actions = mission.actions.iter();
    if actions.any(|a| its(&a) && silent(a) || proposed(a)) {
        return None;
    }
    goes_on(snapshot, launches, mission, parent).then(|| mission.name.clone())
}

/// Whether a report kept for `parent` by [`of`] still asks it nothing: another action of
/// `mission` goes on, or the report on one that just ended is on its way.
pub(super) fn still<'a>(
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    facts: impl Fn(&str) -> Option<&'a StopFacts>,
    mission: &str,
    parent: &str,
    now: i64,
) -> bool {
    let mut open = snapshot.missions.iter().filter(|m| m.closed_on.is_none());
    let Some(mission) = open.find(|m| m.name == mission) else {
        return false;
    };
    let comes = |action: &Action| {
        let done = action.done_at.filter(|_| action.state == Step::Done);
        let agent = action.agent.as_deref();
        let agent = agent.and_then(|launch| agent_under(snapshot, launch, parent));
        let (Some(done), Some(agent)) = (done, agent) else {
            return false;
        };
        let facts = facts(&agent.session_id);
        let turn = facts.and_then(|stop| stop.prompted).unwrap_or_default();
        let ended = facts.and_then(|stop| stop.at);
        done >= turn
            && (busy(agent.state.as_ref())
                || at_rest(agent.state.as_ref()) && ended.is_some_and(|at| now - at < COMES_MS))
    };
    goes_on(snapshot, launches, mission, parent) || mission.actions.iter().any(comes)
}

/// Whether an asked action of `mission` is in progress or starts by itself, done by an
/// agent under `parent`: it is told of how that one ends.
fn goes_on(
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    mission: &MissionCard,
    parent: &str,
) -> bool {
    // One of them waits for somebody to start an agent.
    if !wait_for_an_agent(snapshot, launches, &mission.name).is_empty() {
        return false;
    }
    mission.actions.iter().any(|action| match action.state {
        Step::Done => false,
        Step::Doing => {
            let agent = action.agent.as_deref();
            let agent = agent.and_then(|launch| agent_under(snapshot, launch, parent));
            // Given to one at rest, without a wake: nothing says when it starts.
            let starts = |agent: &UiAgent| busy(agent.state.as_ref()) || !action.given_at_rest();
            action.silent_at.is_none() && agent.is_some_and(starts)
        }
        Step::Next => starts_by_itself(snapshot, mission, action, parent),
    })
}

/// Whether volee gives `action` to an agent under `parent` without a word of anybody.
/// That no new agent is needed for it is known already.
fn starts_by_itself(
    snapshot: &Snapshot,
    mission: &MissionCard,
    action: &Action,
    parent: &str,
) -> bool {
    let wanted = action.started_by.is_some() || action.origin == Origin::Asked && !action.release;
    let to = action.agent.as_deref().or(action.named.as_deref());
    // Who coordinates the mission starts the rest.
    let given = mission.no_session || action.started_by.is_some() || to.is_some();
    if !wanted || !given || action.missed.is_some() {
        return false;
    }
    // What its agent waits for comes first, and nobody knows when.
    let takes = |agent: &UiAgent| unanswered(snapshot, agent).is_none();
    if let Some(launch) = to {
        return agent_under(snapshot, launch, parent).is_some_and(takes);
    }
    let crew = || {
        let its = |a: &&UiAgent| a.place == Place::Worker && a.ended.is_none();
        let agents = snapshot.agents.iter().filter(its);
        agents.filter(|a| a.mission.as_ref() == Some(&mission.name))
    };
    let launches = crew().filter_map(|a| a.launch.as_deref());
    crew().all(|a| a.parent.as_deref() == Some(parent))
        && (launches.filter_map(|launch| agent_under(snapshot, launch, parent))).any(takes)
}

/// The agent of `launch`, when it is under `parent` and nothing stopped it.
fn agent_under<'a>(snapshot: &'a Snapshot, launch: &str, parent: &str) -> Option<&'a UiAgent> {
    let mut agents = snapshot.agents.iter();
    let agent = agents.find(|a| a.launch.as_deref() == Some(launch))?;
    let stands = agent.alive
        && agent.ended.is_none()
        && agent.quota.is_none()
        && agent.preparation.is_none()
        && !matches!(
            agent.state,
            None | Some(AgentState::Failed | AgentState::Stopped | AgentState::Lost)
        );
    (stands && agent.parent.as_deref() == Some(parent)).then_some(agent)
}

/// What volee knows of the check of what `child` did, asked for now: the card says it
/// only once the whole mission rests. Git is read: only for a report not made yet.
pub(super) fn check_failed(actions: &Actions, agents: &Agents, child: &UiAgent) -> bool {
    let known = agents.known();
    let mut cards = known.iter().flat_map(|now| &now.view.agents);
    let Some(card) = cards.find(|card| card.session_id == child.session_id) else {
        return true;
    };
    if card.repo.is_none() {
        // No project, and no check.
        return false;
    }
    let said = Target::of(card).and_then(|target| {
        let tip = target.tip()?;
        actions.proof(&target, &tip, &card.session_id)
    });
    may_have_failed(said.map(|said| said.view()).as_ref())
}

/// Whether the check failed, or volee cannot say that it did not. A project that
/// declares none has none that failed.
fn may_have_failed(proof: Option<&ProofView>) -> bool {
    proof.is_none_or(|proof| {
        let undeclared = proof.says.contains(Doubt::NotDeclared.says());
        proof.key == "failed" || proof.key == "unknown" && !undeclared
    })
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::WaitsForPerson;
    use volee_proto::weight::QuotaWait;
    use volee_proto::work::Asker;

    use super::*;

    const NOW: i64 = 10_000_000;

    /// A mission with its agents, as the snapshot and the records say it.
    #[derive(Clone)]
    struct Tree {
        agents: Vec<UiAgent>,
        actions: Vec<Action>,
        no_session: bool,
    }

    fn worker(name: &str, state: AgentState) -> UiAgent {
        UiAgent {
            session_id: name.to_owned(),
            launch: Some(format!("l-{name}")),
            place: Place::Worker,
            parent: Some("coord".to_owned()),
            mission: Some("refunds".to_owned()),
            state: Some(state),
            alive: true,
            ..UiAgent::default()
        }
    }

    fn doing(id: u32, name: &str) -> Action {
        Action {
            id,
            state: Step::Doing,
            agent: Some(format!("l-{name}")),
            started_at: Some(NOW - 600_000),
            ..Action::default()
        }
    }

    fn done(id: u32, name: &str) -> Action {
        Action {
            state: Step::Done,
            done_at: Some(NOW - 20_000),
            result: Some("the form is there".to_owned()),
            ..doing(id, name)
        }
    }

    /// `api` just ended its turn.
    fn stop() -> StopFacts {
        StopFacts {
            turn: Some(1),
            prompted: Some(NOW - 300_000),
            at: Some(NOW - 10_000),
            ..StopFacts::default()
        }
    }

    /// `api` did action 1, and `web` is on action 2.
    fn two() -> Tree {
        Tree {
            agents: vec![
                worker("api", AgentState::Idle),
                worker("web", AgentState::Working),
            ],
            actions: vec![done(1, "api"), doing(2, "web")],
            no_session: false,
        }
    }

    impl Tree {
        fn with(mut self, change: impl FnOnce(&mut Self)) -> Self {
            change(&mut self);
            self
        }

        fn read(&self) -> (Snapshot, Vec<LaunchRecord>) {
            let snapshot = Snapshot {
                agents: self.agents.clone(),
                missions: vec![MissionCard {
                    name: "refunds".to_owned(),
                    actions: self.actions.clone(),
                    no_session: self.no_session,
                    ..MissionCard::default()
                }],
                ..Snapshot::default()
            };
            let record = |id: String, kind, session: &str| LaunchRecord {
                id,
                kind,
                name: session.to_owned(),
                session_id: Some(session.to_owned()),
                mission: Some("refunds".to_owned()),
                ..LaunchRecord::default()
            };
            let mut launches = vec![LaunchRecord {
                actions: self.actions.clone(),
                no_session: self.no_session,
                ..record("m".to_owned(), Place::Mission, "coord")
            }];
            launches.extend(self.agents.iter().map(|a| {
                let launch = a.launch.clone().unwrap();
                record(launch, Place::Worker, &a.session_id)
            }));
            (snapshot, launches)
        }

        /// Whether the report on the turn `api` ended asks nothing.
        fn quiet(&self) -> bool {
            let (snapshot, launches) = self.read();
            of(
                &snapshot,
                &launches,
                &snapshot.agents[0],
                Some(&stop()),
                NOW,
            )
            .is_some()
        }

        /// Whether that report, held, still asks nothing at `now`, to `parent`.
        fn still(&self, parent: &str, now: i64) -> bool {
            let (snapshot, launches) = self.read();
            let facts = stop();
            still(
                &snapshot,
                &launches,
                |_| Some(&facts),
                "refunds",
                parent,
                now,
            )
        }
    }

    #[test]
    fn an_action_done_while_another_goes_on_asks_nothing() {
        assert!(two().quiet());
        // The last one wakes: somebody says what comes of the whole.
        assert!(!two().with(|t| t.actions.truncate(1)).quiet());
        // Nothing done in that turn: it says something else.
        assert!(!two().with(|t| t.actions[0].done_at = Some(1)).quiet());
    }

    #[test]
    fn what_the_parent_may_have_to_decide_wakes_it() {
        let asks = |what: &str, change: &dyn Fn(&mut Tree)| {
            assert!(!two().with(|t| change(t)).quiet(), "{what}");
        };
        asks("no result", &|t| t.actions[0].result = None);
        asks("an empty result", &|t| {
            t.actions[0].result = Some(" ".to_owned());
        });
        asks("stuck", &|t| t.actions[0].stuck = true);
        asks("not known since when", &|t| t.actions[0].started_at = None);
        asks("it proposed something, in a turn before", &|t| {
            t.actions.push(Action {
                id: 3,
                origin: Origin::Proposed,
                by: Asker::agent("api", "api"),
                at: NOW - 500_000,
                ..Action::default()
            });
        });
        asks("another action it left without a word", &|t| {
            let silent_at = Some(NOW - 10_000);
            t.actions.push(Action {
                silent_at,
                ..doing(3, "api")
            });
        });
        asks("it waits for the person", &|t| {
            t.agents[0].waits_for_person = Some(WaitsForPerson {
                since: NOW,
                why: "which name".to_owned(),
                declared: true,
            });
        });
    }

    #[test]
    fn a_check_that_failed_or_cannot_be_read_wakes_it() {
        let says = |key: &str, says: &str| {
            let (key, says) = (key.to_owned(), says.to_owned());
            may_have_failed(Some(&ProofView { key, says }))
        };
        assert!(says("failed", "failed: the last run") && says("unknown", "unknown: cut"));
        assert!(may_have_failed(None));
        assert!(!says("tested", "tested") && !says("never", "never tested"));
        // A project with no check has none that failed.
        assert!(!says("unknown", Doubt::NotDeclared.says()));
    }

    #[test]
    fn what_ended_without_its_stop_is_not_known() {
        let (snapshot, launches) = two().read();
        let child = &snapshot.agents[0];
        let of = |facts: Option<&StopFacts>| of(&snapshot, &launches, child, facts, NOW);
        assert!(of(None).is_none());
        let cut = StopFacts {
            open: Some((2, NOW - 100_000)),
            ..stop()
        };
        assert!(of(Some(&cut)).is_none());
    }

    #[test]
    fn a_held_report_asks_again_once_the_other_action_stops() {
        assert!(two().still("coord", NOW));
        let over = |what: &str, change: &dyn Fn(&mut Tree)| {
            let later = NOW + COMES_MS;
            assert!(!two().with(|t| change(t)).still("coord", later), "{what}");
        };
        for state in [AgentState::Failed, AgentState::Stopped, AgentState::Lost] {
            over("its agent stopped", &|t| {
                t.agents[1].state = Some(state.clone());
            });
        }
        over("its agent waits for the quota", &|t| {
            t.agents[1].quota = Some(QuotaWait::default());
        });
        over("its agent is gone", &|t| t.agents.truncate(1));
        over("it was dropped", &|t| t.actions.truncate(1));
        over("left without a word", &|t| {
            t.actions[1].silent_at = Some(NOW);
        });
        // A question of its agent is the person's: it goes on with the answer.
        let request = volee_core::state::InputRequest::Question;
        let asks = two().with(|t| t.agents[1].state = Some(AgentState::NeedsInput { request }));
        assert!(asks.still("coord", NOW));
    }

    /// Two reports on their way go together: the first does not leave while the second
    /// is made.
    #[test]
    fn the_report_on_the_last_action_takes_the_held_ones_along() {
        let ended = two().with(|t| {
            t.agents[0].launch = Some("l-gone".to_owned());
            t.actions[1] = done(2, "web");
        });
        assert!(ended.still("coord", NOW + 1_000_000), "its turn goes on");
        let rests = ended.with(|t| t.agents[1].state = Some(AgentState::Idle));
        assert!(rests.still("coord", NOW));
        assert!(!rests.still("coord", NOW + COMES_MS));
    }

    /// One agent for the whole mission, under the lead: the actions start one after the
    /// other.
    #[test]
    fn the_next_action_of_the_same_agent_goes_on_when_volee_gives_it() {
        let next = Action {
            id: 2,
            ..Action::default()
        };
        let one = Tree {
            agents: vec![worker("api", AgentState::Idle)],
            actions: vec![done(1, "api"), next],
            no_session: true,
        };
        assert!(one.quiet());
        let but = |what: &str, change: &dyn Fn(&mut Tree)| {
            assert!(!one.clone().with(|t| change(t)).quiet(), "{what}");
        };
        but("the coordinator starts it", &|t| t.no_session = false);
        but("it is proposed", &|t| {
            t.actions[1].origin = Origin::Proposed;
        });
        but("it is the release", &|t| t.actions[1].release = true);
        but("it was missed", &|t| {
            t.actions[1].missed = Some("nobody came".to_owned());
        });
        but("it needs another model", &|t| {
            t.actions[1].model = Some("haiku".to_owned());
            t.agents[0].model = Some("claude-opus-5-6".to_owned());
        });
        let given = one.with(|t| {
            t.no_session = false;
            t.actions[1].named = Some("l-api".to_owned());
        });
        assert!(given.quiet());
    }

    /// What goes on under another agent tells this parent nothing.
    #[test]
    fn each_parent_is_judged_for_itself() {
        let lead = two().with(|t| t.agents[1].parent = Some("lead".to_owned()));
        assert!(!lead.quiet());
        assert!(!lead.still("coord", NOW + COMES_MS) && lead.still("lead", NOW));
    }
}
