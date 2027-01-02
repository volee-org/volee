//! When a snapshot is worth sending, and what it says of the work of an agent git
//! was not read for since it moved (ADR 0003).

use std::collections::HashSet;

use volee_core::state::AgentState;
use volee_proto::ui::{Place, Snapshot, UiAgent};

/// Whether both say the same. The time of the reading moves at every poll and is
/// not a change.
pub(super) fn same(a: &Snapshot, b: &Snapshot) -> bool {
    a.unread == b.unread && a.agents == b.agents && same_beside_agents(a, b)
}

/// Whether both look the same: that git was read since is for the daemon alone.
pub(super) fn looks_the_same(a: &Snapshot, b: &Snapshot) -> bool {
    let looks = |a: &UiAgent, b: &UiAgent| {
        a == b || {
            let read = a.unread != b.unread;
            read && UiAgent {
                unread: b.unread,
                ..a.clone()
            } == *b
        }
    };
    a.agents.len() == b.agents.len()
        && a.agents.iter().zip(&b.agents).all(|(a, b)| looks(a, b))
        && same_beside_agents(a, b)
}

fn same_beside_agents(a: &Snapshot, b: &Snapshot) -> bool {
    a.decisions == b.decisions
        && a.lapsed == b.lapsed
        && a.opinions == b.opinions
        && a.error == b.error
        && a.missions == b.missions
        && a.settled == b.settled
        // A launch that waits for the person is often all that moved.
        && a.beside == b.beside
        && a.above == b.above
        && a.again == b.again
        && a.rested == b.rested
        && a.lead_answers == b.lead_answers
        && a.settings == b.settings
        && a.practice == b.practice
        && a.lead_first == b.lead_first
        && a.disk_low == b.disk_low
        && a.machine == b.machine
        && a.unreadable == b.unreadable
        // Asked, chosen or guessed: an interface that opens next must know.
        && a.language == b.language
}

/// Only git says that work is finished. The work of a mission is on its
/// coordinator, and there to be read once its workers rest: one that moved takes it
/// away until git is read. One of `rested` only ended: it takes nothing away.
pub(super) fn unfinish(agents: &mut [UiAgent], rested: &HashSet<String>) {
    let moved = |agent: &UiAgent| agent.unread && !rested.contains(&agent.session_id);
    let open: Vec<String> = agents
        .iter()
        .filter(|agent| agent.place == Place::Worker)
        .filter(|agent| moved(agent) || works(agent.state.as_ref()))
        .filter_map(|agent| agent.mission.clone())
        .collect();
    for agent in agents {
        let leads = |mission: &String| agent.place == Place::Mission && open.contains(mission);
        if moved(agent) || agent.mission.as_ref().is_some_and(leads) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str, place: Place, mission: &str, state: AgentState) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            place,
            mission: Some(mission.to_owned()),
            state: Some(state),
            finished: true,
            ..UiAgent::default()
        }
    }

    #[test]
    fn a_change_of_what_volee_does_by_itself_is_a_change_to_show() {
        let before = Snapshot::default();
        let mut after = Snapshot::default();
        after.practice.said.asked = true;
        assert!(!same(&before, &after) && !looks_the_same(&before, &after));
        assert!(looks_the_same(&before, &before.clone()));
    }

    /// An agent at rest launches what waits for the person: nothing else moves.
    #[test]
    fn a_launch_that_waits_for_the_person_is_a_change_to_show() {
        let before = Snapshot::default();
        let after = Snapshot {
            beside: vec![volee_proto::subject::Waiting::default()],
            ..Snapshot::default()
        };
        assert!(!same(&before, &after) && !looks_the_same(&before, &after));
    }

    /// The language of the AI moves alone: passed, chosen or guessed again,
    /// with nothing else new. An interface that opens next must be told, or
    /// the question asked once comes a second time.
    #[test]
    fn a_change_of_the_language_of_the_ai_is_a_change_to_show() {
        use volee_proto::language::{AiLanguage, Asked};
        let with = |asked: Asked, value: &str| Snapshot {
            language: Some(Box::new(AiLanguage {
                value: value.to_owned(),
                asked,
                ..AiLanguage::default()
            })),
            ..Snapshot::default()
        };
        let never = with(Asked::Never, "English");
        for after in [
            with(Asked::Skipped, "English"),
            with(Asked::Never, "french"),
            Snapshot::default(),
        ] {
            assert!(!same(&never, &after) && !looks_the_same(&never, &after));
        }
        assert!(same(&never, &never.clone()));
    }

    #[test]
    fn no_work_is_finished_until_git_was_read_for_whoever_did_it() {
        let rests =
            |id: &str, place: Place, mission: &str| agent(id, place, mission, AgentState::Idle);
        let mut agents = vec![
            rests("c", Place::Mission, "cart"),
            agent("w", Place::Worker, "cart", AgentState::Working),
            rests("d", Place::Mission, "docs"),
            rests("x", Place::Worker, "docs"),
            rests("e", Place::Mission, "end"),
            UiAgent {
                unread: true,
                ..rests("y", Place::Worker, "end")
            },
            rests("f", Place::Mission, "files"),
            UiAgent {
                unread: true,
                ..rests("z", Place::Worker, "files")
            },
        ];
        unfinish(&mut agents, &HashSet::from(["z".to_owned()]));
        let finished: Vec<bool> = agents.iter().map(|agent| agent.finished).collect();
        // "z" only ended: what it left is as it was read.
        assert_eq!(
            finished,
            [false, true, true, true, false, false, true, true]
        );
    }

    #[test]
    fn that_git_was_read_moves_the_daemon_and_not_the_screen() {
        let of = |unread: bool, state: AgentState| Snapshot {
            agents: vec![UiAgent {
                unread,
                ..agent("a", Place::Own, "", state)
            }],
            ..Snapshot::default()
        };
        let (before, read) = (of(true, AgentState::Idle), of(false, AgentState::Idle));
        assert!(!same(&before, &read) && looks_the_same(&before, &read));
        let works = of(false, AgentState::Working);
        assert!(!looks_the_same(&read, &works) && !looks_the_same(&before, &works));
    }
}
