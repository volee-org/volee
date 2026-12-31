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

use std::time::Duration;

use volee_core::state::AgentState;
use volee_proto::blocking;
use volee_proto::letters::{Letter, LetterState, LettersList, ListLetters};
use volee_proto::methods::Empty;
use volee_proto::mission::display_name;
use volee_proto::notice::NoticeState;
use volee_proto::ui::{Place, Snapshot, UiAgent, UiSubscribe};
use volee_proto::work::Step;

use super::{Plan, Reach, Stop};

/// What the close may do beyond removing what is proven.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// The agents of the mission that rest may be stopped. Without it, a
    /// mission one of whose agents would have to be stopped is not closed.
    pub stops: bool,
    /// When whoever asks for this close last saw the mission move, in
    /// milliseconds since the Unix epoch: an agent that moved or was written to
    /// since is not stopped, whatever it does now. volee gives it when it closes
    /// by itself: it judged the mission quiet up to then.
    pub quiet_since: Option<i64>,
}

/// What is true right now of the agents a close would stop: the screen of the
/// daemon, and every message for one of them that it did not read. Read by
/// [`look`], right before a judgment: never kept from the plan.
#[derive(Clone, Debug, Default)]
pub struct Now {
    /// The daemon's view.
    pub snapshot: Snapshot,
    /// The messages for those agents that did not arrive, the old ones included:
    /// the card of an agent shows only its newest.
    pub unread: Vec<Letter>,
    /// When the newest message for each of those agents was written, by
    /// session, read or not.
    pub written: Vec<(String, i64)>,
}

/// Reads [`Now`] for the agents `plan` would stop.
///
/// # Errors
///
/// The daemon did not answer: in words. Nothing is known then, and nobody is
/// stopped.
pub fn look(plan: &Plan, reach: &Reach) -> Result<Now, String> {
    let snapshot = blocking::call::<UiSubscribe>(&reach.socket, Empty {}, ASK)
        .map_err(|error| format!("the daemon did not say how its agents are: {error}"))?;
    let mut unread = Vec::new();
    let mut written = Vec::new();
    for stop in &plan.stop {
        let asked = ListLetters {
            session_id: Some(stop.session.clone()),
            limit: Some(MESSAGES),
            ..ListLetters::default()
        };
        let letters =
            blocking::call::<LettersList>(&reach.socket, asked, ASK).map_err(|error| {
                format!(
                    "the daemon did not say which messages {} has: {error}",
                    stop.name
                )
            })?;
        let newest = (letters.iter())
            .filter(|letter| letter.session_id == stop.session)
            .map(|letter| letter.created_at)
            .max();
        written.extend(newest.map(|at| (stop.session.clone(), at)));
        unread.extend(letters.into_iter().filter(|letter| {
            letter.session_id == stop.session && letter.state != LetterState::Arrived
        }));
    }
    Ok(Now {
        snapshot,
        unread,
        written,
    })
}

/// How long the daemon has to answer one of those.
const ASK: Duration = Duration::from_secs(60);
/// How many of the messages of one agent are looked at, the newest first.
const MESSAGES: u32 = 200;

/// Why `agent`, which the close would stop, must not be stopped without the
/// person in front of it; `None` when nothing holds it. In doubt, it is held.
fn held(agent: &UiAgent, mission: &str, now: &Now, asked: Asked) -> Option<&'static str> {
    // The mission was judged quiet up to a moment: what moved since is not it.
    let after = |at: i64| asked.quiet_since.is_some_and(|quiet| at > quiet);
    let written = (now.written.iter())
        .any(|(session, at)| *session == agent.session_id && after(*at))
        || (agent.letter.as_ref()).is_some_and(|letter| after(letter.created_at));
    // A state volee does not know is no rest.
    let still = matches!(
        agent.state,
        Some(AgentState::Idle | AgentState::Done | AgentState::Stopped)
    );
    let unread = (now.unread.iter()).any(|letter| letter.session_id == agent.session_id)
        || (agent.letter.as_ref()).is_some_and(|letter| letter.state != LetterState::Arrived);
    let report = (agent.report.as_ref()).is_some_and(|report| {
        report.state == NoticeState::Waiting || report.waiting > 0 || report.held.is_some()
    });
    let asks = (now.snapshot.decisions.iter()).any(|card| card.session_id == agent.session_id)
        || (now.snapshot.lapsed.iter()).any(|one| one.card.session_id == agent.session_id);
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
    } else if asks || agent.waits_for_person.is_some() || agent.asks_above.is_some() {
        Some("seems to wait for an answer")
    } else if agent.interrupted.is_some() {
        Some("was interrupted and may be waiting for what you write next")
    } else if unread {
        Some("has a message that it did not read yet")
    } else if written {
        Some("was written to since volee saw the mission quiet")
    } else if agent.since.is_some_and(after) {
        Some("moved since volee saw the mission quiet")
    } else if report {
        Some("has a report on its agents that it did not read yet")
    } else if agent.preparation.is_some() {
        Some("did not start yet")
    } else if agent.doubt.is_some() {
        Some("may go on in another session")
    } else {
        None
    }
}

/// Why the agent of `stop` must not be stopped now, as a sentence; `None`
/// when it may be.
#[must_use]
pub fn holds(plan: &Plan, stop: &Stop, now: &Now, asked: Asked) -> Option<String> {
    let agents = &now.snapshot.agents;
    let agent = agents.iter().find(|agent| agent.session_id == stop.session);
    let name = agent.map_or_else(|| stop.name.clone(), display_name);
    if !asked.stops {
        return Some(format!(
            "{name} is still there, at rest: closing would stop it, and this close stops nobody"
        ));
    }
    match agent.map(|agent| held(agent, &plan.mission, now, asked)) {
        None => Some(format!("{name} is no longer listed")),
        Some(Some(held)) => Some(format!("{name} {held}")),
        Some(None) => None,
    }
}

/// Why `plan` is not the close of a mission that is entirely over, one
/// sentence each. Empty: it may be closed as it is planned.
#[must_use]
pub fn refusals(plan: &Plan, now: &Now, asked: Asked) -> Vec<String> {
    let mut why = Vec::new();
    if plan.resumed {
        why.push("it is closed already: what that close left is yours to decide".to_owned());
    }
    // What its agent was stuck on has a result, and is still not done: it is
    // not said as something nobody spoke of.
    let numbers = |stuck: bool| -> Vec<String> {
        (plan.undone.iter())
            .filter(|action| (action.stuck && action.state == Step::Done) == stuck)
            .map(|action| action.id.to_string())
            .collect()
    };
    let (silent, stuck) = (numbers(false), numbers(true));
    if !silent.is_empty() {
        why.push(format!(
            "nobody said that action {} is done",
            silent.join(", ")
        ));
    }
    if !stuck.is_empty() {
        why.push(format!(
            "its agent was stuck on action {}, and nobody took it over",
            stuck.join(", ")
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
    why.extend(guards(plan, now, asked));
    why
}

/// Why one of the agents `plan` would stop must not be: what changes while a
/// plan is read, and is judged again right before each stop.
#[must_use]
pub fn guards(plan: &Plan, now: &Now, asked: Asked) -> Vec<String> {
    (plan.stop.iter())
        .filter_map(|stop| holds(plan, stop, now, asked))
        .collect()
}

/// What is said of an agent that was not tried because another one was held.
pub const NOT_TRIED: &str = "not tried: the close ended before it";

/// The refusal of a close that ended while it stopped the agents: who was
/// held, and who was already stopped. `ended` is in the order of `plan.stop`.
#[must_use]
pub fn late(plan: &Plan, ended: &[Result<String, String>]) -> Vec<String> {
    let mut lines = vec![format!(
        "Not closed: {} stopped being entirely over while it was closed.",
        plan.mission
    )];
    let mut stopped = Vec::new();
    for (stop, ended) in plan.stop.iter().zip(ended) {
        match ended {
            Ok(_) => stopped.push(stop.name.as_str()),
            Err(why) if why == NOT_TRIED => {}
            Err(why) if why.starts_with(&stop.name) => lines.push(format!("- {why}")),
            Err(why) => lines.push(format!("- {}: {why}", stop.name)),
        }
    }
    lines.push(if stopped.is_empty() {
        "- Nobody else was stopped, and no worktree was removed.".to_owned()
    } else {
        format!(
            "- Nobody else was stopped, and no worktree was removed. Stopped before that, at \
             rest, and its conversation stays: {}.",
            stopped.join(", ")
        )
    });
    lines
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

    use super::super::{Note, Tidy};
    use super::*;

    const STOPS: Asked = Asked {
        stops: true,
        quiet_since: None,
    };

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

    fn snapshot(agents: Vec<UiAgent>) -> Now {
        Now {
            snapshot: Snapshot {
                agents,
                ..Snapshot::default()
            },
            unread: Vec::new(),
            written: Vec::new(),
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
        assert!(why.contains("this close stops nobody"), "{why}");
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
        // A state volee does not know is no rest.
        let mut unknown = agent("a");
        unknown.state = None;
        assert!(one(&plan(&["a"]), vec![unknown], STOPS).contains("is not at rest"));
        // One that the listing lost between the plan and now is not stopped blind.
        let why = one(&plan(&["a"]), Vec::new(), STOPS);
        assert!(why.contains("no longer listed"), "{why}");
    }

    #[test]
    fn an_agent_that_moved_since_the_mission_was_judged_quiet_is_never_stopped() {
        const QUIET: i64 = 1_000_000;
        let since = Asked {
            stops: true,
            quiet_since: Some(QUIET),
        };
        // It rested before, and nothing was written to it since.
        let mut quiet = agent("a");
        quiet.since = Some(QUIET - 5_000);
        let mut now = snapshot(vec![quiet.clone()]);
        now.written = vec![("a".to_owned(), QUIET - 9_000)];
        assert_eq!(refusals(&plan(&["a"]), &now, since), Vec::<String>::new());
        // The person wrote to it while the close read the machine: it read the
        // message, answered and rests again. It is not stopped.
        now.written = vec![("a".to_owned(), QUIET + 2_000)];
        let why = refusals(&plan(&["a"]), &now, since);
        assert!(why[0].contains("agent-a was written to since"), "{why:?}");
        // The same close, asked by the person, has no such moment.
        assert_eq!(refusals(&plan(&["a"]), &now, STOPS), Vec::<String>::new());
        // A message for somebody else holds nobody.
        now.written = vec![("z".to_owned(), QUIET + 2_000)];
        assert_eq!(refusals(&plan(&["a"]), &now, since), Vec::<String>::new());
        // It went to work and came back to rest since.
        quiet.since = Some(QUIET + 3_000);
        let why = refusals(&plan(&["a"]), &snapshot(vec![quiet]), since);
        assert!(why[0].contains("agent-a moved since"), "{why:?}");
    }

    #[test]
    fn an_agent_with_anything_unread_is_never_stopped() {
        use volee_proto::report::ReportView;
        let letter = |state: LetterState| Letter {
            session_id: "a".to_owned(),
            state,
            ..Letter::default()
        };
        // Its newest message did not arrive.
        for state in [
            LetterState::Waiting,
            LetterState::Sent,
            LetterState::NotArrived,
        ] {
            let mut written = agent("a");
            written.letter = Some(letter(state));
            let why = one(&plan(&["a"]), vec![written], STOPS);
            assert!(why.contains("a message that it did not read"), "{why}");
        }
        // Its newest arrived, and an older one still waits.
        let mut read = agent("a");
        read.letter = Some(letter(LetterState::Arrived));
        let mut now = snapshot(vec![read.clone()]);
        assert_eq!(refusals(&plan(&["a"]), &now, STOPS), Vec::<String>::new());
        now.unread = vec![letter(LetterState::Waiting)];
        let why = refusals(&plan(&["a"]), &now, STOPS);
        assert!(why[0].contains("a message that it did not read"), "{why:?}");
        // A message for somebody else holds nobody.
        now.unread[0].session_id = "z".to_owned();
        assert_eq!(refusals(&plan(&["a"]), &now, STOPS), Vec::<String>::new());

        // A report on its agents that waits, is held, or is one of several.
        let report = |state: NoticeState, waiting: usize| ReportView {
            state,
            summary: String::new(),
            created_at: 0,
            via: None,
            why: None,
            waiting,
            held: None,
        };
        for (state, waiting) in [(NoticeState::Waiting, 0), (NoticeState::Delivered, 1)] {
            let mut told = agent("a");
            told.report = Some(report(state, waiting));
            let why = one(&plan(&["a"]), vec![told], STOPS);
            assert!(why.contains("a report on its agents"), "{why}");
        }
        let mut told = agent("a");
        told.report = Some(report(NoticeState::Delivered, 0));
        assert_eq!(
            refusals(&plan(&["a"]), &snapshot(vec![told]), STOPS),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_agent_that_did_not_start_or_may_go_on_elsewhere_is_not_stopped() {
        let mut doubted = agent("a");
        doubted.doubt = Some(volee_proto::ui::Doubt::default());
        let why = one(&plan(&["a"]), vec![doubted], STOPS);
        assert!(why.contains("may go on in another session"), "{why}");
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
        // One fact, one sentence: what its agent was stuck on is said as that.
        undone.undone.push(Action {
            id: 5,
            state: Step::Done,
            stuck: true,
            ..Action::default()
        });
        let why = refusals(&undone, &snapshot(Vec::new()), STOPS);
        assert_eq!(
            why,
            [
                "nobody said that action 3 is done",
                "its agent was stuck on action 5, and nobody took it over"
            ]
        );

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
