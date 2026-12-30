//! Closing a mission that is finished, without the person in front of it
//! (ADR 0079, 5.14): `volee mission close <name> --finished`.
//!
//! The plan is the one of every close. This module only reads it, and refuses
//! the whole close as soon as one thing would not go as it does for a mission
//! that is entirely over: something kept, somebody left, a consent to give,
//! a doubt. Each refusal is a sentence. Nothing is done when there is one: no
//! agent is stopped and no worktree is removed for a close that would stop
//! half way.
//!
//! It never widens what a close removes: the proofs are those of the plan
//! (ADRs 0006 and 0035), and the ignored files of a worktree, a build
//! included, are a consent only the person gives (`--remove`, never given
//! here).

use volee_core::state::AgentState;
use volee_proto::letters::LetterState;
use volee_proto::mission::display_name;
use volee_proto::ui::{Place, Snapshot, UiAgent};

use super::Plan;

/// What the close may do beyond removing what is proven.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// The agents of the mission that rest may be stopped. Without it, a
    /// mission one of whose agents would have to be stopped is not closed.
    pub stops: bool,
}

/// Why `agent`, which the close would stop, must not be stopped without the
/// person in front of it; `None` when nothing holds it.
fn held(agent: &UiAgent, mission: &str) -> Option<&'static str> {
    let still = matches!(
        agent.state,
        None | Some(AgentState::Idle | AgentState::Done | AgentState::Stopped)
    );
    if agent.place == Place::Lead {
        Some("is a lead: volee never stops one by itself")
    } else if agent.mission.as_deref() != Some(mission) {
        Some("is not only of this mission")
    } else if !still {
        Some("is not at rest")
    } else if agent.drones.iter().any(|drone| drone.ended_at.is_none()) {
        Some("still has something running")
    } else if agent.crons.is_some() {
        Some("has a prompt scheduled")
    } else if agent.waits_for_person.is_some() || agent.asks_above.is_some() {
        Some("seems to wait for an answer")
    } else if agent.interrupted.is_some() {
        Some("was interrupted and may be waiting for what you write next")
    } else if (agent.letter.as_ref()).is_some_and(|letter| letter.state != LetterState::Arrived) {
        Some("has a message that it did not read yet")
    } else if agent.preparation.is_some() {
        Some("did not start yet")
    } else if agent.doubt.is_some() {
        Some("may go on in another session")
    } else {
        None
    }
}

/// Why `plan` is not the close of a mission that is entirely over, one
/// sentence each. Empty: it may be closed as it is planned.
#[must_use]
pub fn refusals(plan: &Plan, snapshot: &Snapshot, asked: Asked) -> Vec<String> {
    let mut why = Vec::new();
    if plan.resumed {
        why.push("it is closed already: what that close left is yours to decide".to_owned());
    }
    if !plan.undone.is_empty() {
        let numbers: Vec<String> = (plan.undone.iter())
            .map(|action| action.id.to_string())
            .collect();
        why.push(format!(
            "nobody said that action {} is done",
            numbers.join(", ")
        ));
    }
    if plan.unanswered > 0 {
        why.push(format!(
            "{} opinion(s) asked in it have no answer of yours",
            plan.unanswered
        ));
    }
    for name in &plan.frozen {
        why.push(format!("{name} is listed as working and seems frozen"));
    }
    for note in &plan.untouched {
        why.push(format!(
            "{} would be left as it is: {}",
            note.name, note.why
        ));
    }
    for note in &plan.kept {
        let branch = note.branch.as_deref().unwrap_or("its branch");
        why.push(format!(
            "the worktree of {} ({branch}) would stay: {}",
            note.name, note.why
        ));
    }
    if !plan.leaves.is_empty() {
        why.push(format!(
            "{} agent(s) of it live and would not be stopped",
            plan.leaves.len()
        ));
    }
    if !plan.terminals.is_empty() {
        why.push("a program is left in a terminal one of its agents was moved out of".to_owned());
    }
    if plan.tidy.iter().any(|tidy| tidy.consented) {
        why.push("a worktree holds ignored files only you agree to lose".to_owned());
    }
    for stop in &plan.stop {
        let agent = (snapshot.agents.iter()).find(|agent| agent.session_id == stop.session);
        let name = agent.map_or_else(|| stop.name.clone(), display_name);
        if !asked.stops {
            why.push(format!(
                "{name} is still there, at rest: closing would stop it, and volee stops nobody \
                 without your yes"
            ));
            continue;
        }
        match agent.map(|agent| held(agent, &plan.mission)) {
            None => why.push(format!("{name} is no longer listed")),
            Some(Some(held)) => why.push(format!("{name} {held}")),
            Some(None) => {}
        }
    }
    why
}

/// The refusal as it is printed: its title, then each reason.
#[must_use]
pub fn refusal(mission: &str, why: &[String]) -> Vec<String> {
    let mut lines = vec![format!(
        "Not closed, nothing changed: {mission} is not entirely over."
    )];
    lines.extend(why.iter().map(|why| format!("- {why}")));
    lines
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::{AsksAbove, Drone, WaitsForPerson};
    use volee_proto::work::Action;

    use super::super::{Note, Stop, Tidy};
    use super::*;

    const STOPS: Asked = Asked { stops: true };

    fn agent(session: &str) -> UiAgent {
        UiAgent {
            session_id: session.to_owned(),
            name: Some(format!("agent-{session}")),
            mission: Some("refunds".to_owned()),
            place: Place::Worker,
            state: Some(AgentState::Idle),
            alive: true,
            ..UiAgent::default()
        }
    }

    fn snapshot(agents: Vec<UiAgent>) -> Snapshot {
        Snapshot {
            agents,
            ..Snapshot::default()
        }
    }

    fn plan(stops: &[&str]) -> Plan {
        Plan {
            mission: "refunds".to_owned(),
            stop: (stops.iter())
                .map(|session| Stop {
                    name: format!("agent-{session}"),
                    session: (*session).to_owned(),
                    cwd: std::path::PathBuf::from("/work"),
                    target: crate::end::Target::Background {
                        id: (*session).to_owned(),
                        pid: None,
                    },
                })
                .collect(),
            tidy: vec![Tidy {
                name: "agent-a".to_owned(),
                branch: "worktree-a".to_owned(),
                ..Tidy::default()
            }],
            ..Plan::default()
        }
    }

    fn one(plan: &Plan, agents: Vec<UiAgent>, asked: Asked) -> String {
        let why = refusals(plan, &snapshot(agents), asked);
        assert_eq!(why.len(), 1, "{why:?}");
        why[0].clone()
    }

    #[test]
    fn a_mission_entirely_over_is_closed_as_planned() {
        let stopped = plan(&["a"]);
        assert_eq!(
            refusals(&stopped, &snapshot(vec![agent("a")]), STOPS),
            Vec::<String>::new()
        );
        // With nobody to stop, it needs no leave to stop.
        let empty = plan(&[]);
        assert_eq!(
            refusals(&empty, &snapshot(Vec::new()), Asked::default()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn nobody_is_stopped_without_the_leave_to() {
        let why = one(&plan(&["a"]), vec![agent("a")], Asked::default());
        assert!(why.contains("agent-a is still there, at rest"), "{why}");
        assert!(why.contains("stops nobody without your yes"), "{why}");
    }

    #[test]
    fn a_lead_is_never_stopped() {
        let mut lead = agent("a");
        lead.place = Place::Lead;
        let why = one(&plan(&["a"]), vec![lead], STOPS);
        assert!(why.contains("is a lead"), "{why}");
    }

    #[test]
    fn an_agent_of_another_mission_too_is_not_stopped() {
        let mut other = agent("a");
        other.mission = Some("orders".to_owned());
        let why = one(&plan(&["a"]), vec![other], STOPS);
        assert!(why.contains("not only of this mission"), "{why}");
    }

    #[test]
    fn only_an_agent_that_rests_with_nothing_pending_is_stopped() {
        type Change = Box<dyn Fn(&mut UiAgent)>;
        let cases: Vec<(&str, Change)> = vec![
            (
                "is not at rest",
                Box::new(|a| a.state = Some(AgentState::Working)),
            ),
            (
                "still has something running",
                Box::new(|a| a.drones = vec![Drone::default()]),
            ),
            ("has a prompt scheduled", Box::new(|a| a.crons = Some(1))),
            (
                "seems to wait for an answer",
                Box::new(|a| a.waits_for_person = Some(WaitsForPerson::default())),
            ),
            (
                "seems to wait for an answer",
                Box::new(|a| a.asks_above = Some(AsksAbove::default())),
            ),
            ("was interrupted", Box::new(|a| a.interrupted = Some(1))),
        ];
        for (said, change) in cases {
            let mut one_agent = agent("a");
            change(&mut one_agent);
            let why = one(&plan(&["a"]), vec![one_agent], STOPS);
            assert!(why.contains(said), "{said}: {why}");
        }
        // One that the listing lost between the plan and now is not stopped blind.
        let why = one(&plan(&["a"]), Vec::new(), STOPS);
        assert!(why.contains("no longer listed"), "{why}");
    }

    #[test]
    fn anything_kept_left_or_undone_refuses_the_whole_close() {
        let mut kept = plan(&[]);
        kept.kept = vec![Note {
            name: "agent-b".to_owned(),
            branch: Some("worktree-b".to_owned()),
            why: "2 commits are not in main".to_owned(),
            ..Note::default()
        }];
        let why = one(&kept, Vec::new(), STOPS);
        assert_eq!(
            why,
            "the worktree of agent-b (worktree-b) would stay: 2 commits are not in main"
        );

        let mut untouched = plan(&[]);
        untouched.untouched = vec![Note {
            name: "agent-c".to_owned(),
            why: "volee cannot place it with certainty".to_owned(),
            ..Note::default()
        }];
        assert!(one(&untouched, Vec::new(), STOPS).contains("agent-c would be left as it is"));

        let mut undone = plan(&[]);
        undone.undone = vec![Action {
            id: 3,
            ..Action::default()
        }];
        assert!(one(&undone, Vec::new(), STOPS).contains("action 3 is done"));

        let mut several = plan(&[]);
        several.resumed = true;
        several.unanswered = 1;
        several.frozen = vec!["coord".to_owned()];
        several.leaves = vec!["s9".to_owned()];
        several.terminals = vec![42];
        several.tidy[0].consented = true;
        assert_eq!(refusals(&several, &snapshot(Vec::new()), STOPS).len(), 6);
    }

    #[test]
    fn the_refusal_says_that_nothing_changed() {
        let lines = refusal("refunds", &["one".to_owned(), "two".to_owned()]);
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("Not closed, nothing changed: refunds"));
        assert_eq!(lines[2], "- two");
    }
}
