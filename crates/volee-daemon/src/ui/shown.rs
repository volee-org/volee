//! The two snapshots the daemon keeps, and who takes which.
//!
//! The whole one is of a reading git was asked for: whatever acts takes it. The
//! shown one is the same with the states listed since (ADR 0003): the open
//! interfaces, the sound and the notifications take it, and nothing else. It is
//! the whole one when nothing moved.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;
use volee_core::state::AgentState;
use volee_proto::ui::{Place, Snapshot};

use crate::agents_view::Agents;
use crate::error::DaemonError;

/// The newest of one of them.
pub(super) type Latest = watch::Receiver<Option<Arc<Snapshot>>>;

/// Where they are published.
pub(super) struct Screens {
    whole: watch::Sender<Option<Arc<Snapshot>>>,
    shown: watch::Sender<Option<Arc<Snapshot>>>,
    /// The reading the whole one is of ([`Agents::reading`]).
    built: watch::Sender<u64>,
    /// Counts the snapshots of both.
    revision: u64,
}

/// Where they are read.
pub(super) struct Views {
    pub(super) whole: Latest,
    pub(super) shown: Latest,
    built: watch::Receiver<u64>,
}

pub(super) fn channels() -> (Screens, Views) {
    let (whole, latest_whole) = watch::channel(None);
    let (shown, latest_shown) = watch::channel(None);
    let (built, last_built) = watch::channel(0);
    let screens = Screens {
        whole,
        shown,
        built,
        revision: 0,
    };
    let views = Views {
        whole: latest_whole,
        shown: latest_shown,
        built: last_built,
    };
    (screens, views)
}

/// Both as they are given, for good.
#[cfg(test)]
pub(super) fn given(snapshot: Snapshot) -> Views {
    let (mut screens, views) = channels();
    screens.publish(Some((snapshot, 0)), None);
    views
}

impl Screens {
    /// Publishes what was built: the whole one of the reading `reading`, when it
    /// was built again, and the shown one, when the states went on. A snapshot
    /// that says what the one before it said is not sent. Gives the one shown.
    pub(super) fn publish(
        &mut self,
        whole: Option<(Snapshot, u64)>,
        ahead: Option<Snapshot>,
    ) -> Option<Arc<Snapshot>> {
        let whole = whole
            .map(|(whole, reading)| (self.newer(self.whole.borrow().as_ref(), whole), reading));
        if let Some((whole, _)) = &whole {
            self.revision = self.revision.max(whole.revision);
        }
        let shown = match (ahead, &whole) {
            (Some(ahead), _) => Some(self.newer(self.shown.borrow().as_ref(), ahead)),
            (None, Some((whole, _))) => Some(Arc::clone(whole)),
            (None, None) => None,
        };
        // First, so that nobody who has the whole one is then shown what was
        // before it.
        if let Some(shown) = &shown {
            self.revision = self.revision.max(shown.revision);
            send(&self.shown, shown);
        }
        if let Some((whole, reading)) = whole {
            send(&self.whole, &whole);
            self.built.send_replace(reading);
        }
        shown.or_else(|| self.shown.borrow().clone())
    }

    /// `next` with its number, or `last` when they say the same.
    fn newer(&self, last: Option<&Arc<Snapshot>>, next: Snapshot) -> Arc<Snapshot> {
        match last {
            Some(last) if same(last, &next) => Arc::clone(last),
            _ => Arc::new(Snapshot {
                revision: self.revision + 1,
                ..next
            }),
        }
    }
}

fn send(to: &watch::Sender<Option<Arc<Snapshot>>>, next: &Arc<Snapshot>) {
    to.send_if_modified(|last| {
        let known = last.as_ref().is_some_and(|last| same(last, next));
        if !known {
            *last = Some(Arc::clone(next));
        }
        !known
    });
}

/// Whether both say the same. The time of the reading moves at every poll and is
/// not a change.
pub(super) fn same(a: &Snapshot, b: &Snapshot) -> bool {
    a.agents == b.agents
        && a.decisions == b.decisions
        && a.lapsed == b.lapsed
        && a.opinions == b.opinions
        && a.error == b.error
        && a.missions == b.missions
        && a.settled == b.settled
        && a.again == b.again
        && a.rested == b.rested
        && a.lead_answers == b.lead_answers
        && a.settings == b.settings
        && a.lead_first == b.lead_first
        && a.disk_low == b.disk_low
        && a.unreadable == b.unreadable
}

/// The work of a mission is on its coordinator, and there to be read once its
/// workers rest: one that went back to work takes it away before git is read.
pub(super) fn unfinish(snapshot: &mut Snapshot) {
    let busy: Vec<String> = snapshot
        .agents
        .iter()
        .filter(|agent| agent.place == Place::Worker && works(agent.state.as_ref()))
        .filter_map(|agent| agent.mission.clone())
        .collect();
    for agent in &mut snapshot.agents {
        if agent.place == Place::Mission && agent.mission.as_ref().is_some_and(|m| busy.contains(m))
        {
            agent.finished = false;
        }
    }
}

fn works(state: Option<&AgentState>) -> bool {
    matches!(
        state,
        Some(AgentState::Working | AgentState::NeedsInput { .. } | AgentState::Launching)
    )
}

impl Views {
    /// Waits until the whole snapshot knows every state listed before the call.
    /// The person acts on what they see, and it is judged on the whole one: an
    /// act is not refused for a state that is over, nor made on an agent that
    /// went back to work.
    ///
    /// # Errors
    ///
    /// git did not answer in time: nothing is judged on numbers nobody read.
    pub(super) async fn caught_up(&self, agents: &Agents) -> Result<(), DaemonError> {
        let mut built = self.built.clone();
        let wait = async {
            agents.settled(Duration::MAX).await;
            let reading = agents.reading();
            // The other end goes only when the daemon stops.
            built.wait_for(|last| *last >= reading).await.is_ok()
        };
        match tokio::time::timeout(agents.patience(), wait).await {
            Ok(true) => Ok(()),
            _ => Err(agents.no_answer()),
        }
    }
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::UiAgent;

    use super::*;

    fn snapshot(state: AgentState) -> Snapshot {
        Snapshot {
            agents: vec![UiAgent {
                session_id: "a".to_owned(),
                state: Some(state),
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        }
    }

    fn state(of: &Latest) -> Option<AgentState> {
        of.borrow().as_ref()?.agents[0].state.clone()
    }

    #[test]
    fn what_acts_keeps_the_whole_snapshot_while_the_screen_goes_on() {
        let (mut screens, mut views) = channels();
        screens.publish(Some((snapshot(AgentState::Working), 1)), None);
        assert_eq!(state(&views.whole), Some(AgentState::Working));
        assert_eq!(state(&views.shown), Some(AgentState::Working));
        views.whole.borrow_and_update();
        views.shown.borrow_and_update();

        screens.publish(None, Some(snapshot(AgentState::Idle)));
        assert_eq!(state(&views.whole), Some(AgentState::Working));
        assert!(!views.whole.has_changed().unwrap());
        assert_eq!(state(&views.shown), Some(AgentState::Idle));
        assert_eq!(*views.built.borrow(), 1);
        views.shown.borrow_and_update();

        // git answered: the screen has that already.
        screens.publish(Some((snapshot(AgentState::Idle), 2)), None);
        assert_eq!(state(&views.whole), Some(AgentState::Idle));
        assert!(!views.shown.has_changed().unwrap(), "nothing new to show");
        assert_eq!(*views.built.borrow(), 2);
    }

    #[test]
    fn each_snapshot_has_a_number_of_its_own() {
        let (mut screens, views) = channels();
        let number = |of: &Latest| of.borrow().as_ref().map(|now| now.revision);
        screens.publish(
            Some((snapshot(AgentState::Working), 1)),
            Some(snapshot(AgentState::Idle)),
        );
        assert_eq!(
            (number(&views.whole), number(&views.shown)),
            (Some(1), Some(2))
        );
        screens.publish(Some((snapshot(AgentState::Stopped), 2)), None);
        assert_eq!(
            (number(&views.whole), number(&views.shown)),
            (Some(3), Some(3))
        );
    }

    #[test]
    fn the_work_of_a_mission_is_not_to_read_once_a_worker_works_again() {
        let agent = |id: &str, place: Place, mission: &str, state: AgentState| UiAgent {
            session_id: id.to_owned(),
            place,
            mission: Some(mission.to_owned()),
            state: Some(state),
            finished: place == Place::Mission,
            ..UiAgent::default()
        };
        let mut now = Snapshot {
            agents: vec![
                agent("c", Place::Mission, "cart", AgentState::Idle),
                agent("w", Place::Worker, "cart", AgentState::Working),
                agent("d", Place::Mission, "docs", AgentState::Idle),
                agent("x", Place::Worker, "docs", AgentState::Idle),
            ],
            ..Snapshot::default()
        };
        unfinish(&mut now);
        let finished: Vec<bool> = now.agents.iter().map(|agent| agent.finished).collect();
        assert_eq!(finished, [false, false, true, false]);
    }
}
