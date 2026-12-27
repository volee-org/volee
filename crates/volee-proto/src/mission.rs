//! When a mission may be closed.
//!
//! One rule, shared by the terminal interface (`space a c`), the command
//! (`volee mission close`) and the daemon (`records.close_mission`): a mission
//! is not closed while an agent of it still needs the person or is still at
//! work. What closing then tidies is decided by the client (ADR 0028); this
//! rule only says whether it may start.
//!
//! The rule is a pure function of the snapshot, so that the interface, the
//! command and the daemon cannot disagree. A later option (a frozen mission,
//! for instance) is one more parameter of [`holds_open`], not a second copy
//! of it.

use volee_core::state::{AgentState, InputRequest};

use crate::tune::Change;
use crate::ui::{DecisionKind, MissionCard, Place, Snapshot, UiAgent};

/// The first line of every refusal, whoever is refused.
pub const NOT_CLOSED: &str = "Not closed, nothing changed:";

/// What an agent is doing, as far as closing is concerned.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    Permission,
    Question,
    Waiting,
    Failed,
    Working,
    /// A coordinator that says it works although it ended its turn.
    Frozen,
    Other,
}

fn standing(snapshot: &Snapshot, agent: &UiAgent) -> Standing {
    if let Some(held) = snapshot
        .decisions
        .iter()
        .find(|d| d.session_id == agent.session_id)
    {
        return match held.kind {
            DecisionKind::Permission => Standing::Permission,
            DecisionKind::Question => Standing::Question,
        };
    }
    if !agent.alive {
        return Standing::Other;
    }
    match &agent.state {
        Some(AgentState::NeedsInput { request }) => match request {
            InputRequest::Permission { .. } => Standing::Permission,
            InputRequest::Question => Standing::Question,
            InputRequest::Dialog | InputRequest::Other { .. } => Standing::Waiting,
        },
        Some(AgentState::Working) if frozen_looking(agent) => Standing::Frozen,
        Some(AgentState::Working | AgentState::Launching) => Standing::Working,
        Some(AgentState::Failed) => Standing::Failed,
        _ => Standing::Other,
    }
}

/// A coordinator whose latest hook is a stop and that has no subagent at
/// work: Claude Code still lists it as working (`state: working` beside
/// `status: idle`), but nothing proves it. Any hook after the stop, a running
/// subagent, or an agent that is not a coordinator is not this.
fn frozen_looking(agent: &UiAgent) -> bool {
    agent.place == Place::Mission && agent.stopped_last && !agent.runs_a_subagent()
}

impl MissionCard {
    /// What people call it now.
    #[must_use]
    pub fn called(&self) -> &str {
        self.shown.as_deref().unwrap_or(&self.name)
    }
}

/// The mission whoever says `said` means (ADR 0068): an open one before a closed
/// one, and in each, the name it was opened with, then the one it has now, then
/// one it had in between. An agent goes on with the name it was told.
#[must_use]
pub fn meant<'a>(missions: &'a [MissionCard], said: &str) -> Option<&'a MissionCard> {
    let ranks: [fn(&MissionCard, &str) -> bool; 3] = [
        |card, said| card.name == said,
        |card, said| card.shown.as_deref() == Some(said),
        |card, said| card.before.iter().any(|name| name == said),
    ];
    [true, false].into_iter().find_map(|open| {
        ranks.iter().find_map(|is| {
            let mut cards = missions.iter();
            cards.find(|card| card.closed_on.is_none() == open && is(card, said))
        })
    })
}

/// The name the mission meant by `said` was opened with, or `said` when no
/// mission is called so.
#[must_use]
pub fn identity<'a>(missions: &'a [MissionCard], said: &'a str) -> &'a str {
    meant(missions, said).map_or(said, |card| card.name.as_str())
}

/// What people call the mission opened as `name` now: the open one, when a closed
/// one had that name before it.
#[must_use]
pub fn called<'a>(missions: &'a [MissionCard], name: &'a str) -> &'a str {
    let named = || missions.iter().filter(|card| card.name == name);
    let card = named()
        .find(|card| card.closed_on.is_none())
        .or_else(|| named().next());
    card.map_or(name, MissionCard::called)
}

/// The name of an agent as people read it.
#[must_use]
pub fn display_name(agent: &UiAgent) -> String {
    agent
        .name
        .clone()
        .unwrap_or_else(|| agent.session_id.chars().take(8).collect())
}

/// The agents `who` means: of that id or that name, else the ones whose session
/// Claude Code calls so now, else the ones whose id starts so.
#[must_use]
pub fn agents_named<'a>(agents: &'a [UiAgent], who: &str) -> Vec<&'a UiAgent> {
    let all = |is: &dyn Fn(&UiAgent) -> bool| agents.iter().filter(|a| is(a)).collect::<Vec<_>>();
    let tries: [&dyn Fn(&UiAgent) -> bool; 3] = [
        &|a| a.session_id == who || a.name.as_deref() == Some(who),
        &|a| a.session_name.as_deref() == Some(who),
        &|a| !who.is_empty() && a.session_id.starts_with(who),
    ];
    let found = tries.into_iter().map(all).find(|found| !found.is_empty());
    found.unwrap_or_default()
}

/// Several agents, to choose one: `cart (28ea197e), till (5b0c1d2e)`.
#[must_use]
pub fn each_named(agents: &[&UiAgent]) -> String {
    let one = |agent: &&UiAgent| {
        let short: String = agent.session_id.chars().take(8).collect();
        format!("{} ({short})", display_name(agent))
    };
    agents.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// Whether closing `mission` takes up a close that left something: the
/// mission is closed already, and no open one has its name.
#[must_use]
pub fn resumed(snapshot: &Snapshot, mission: &str) -> bool {
    let named = || snapshot.missions.iter().filter(|m| m.name == mission);
    let open = named().any(|m| m.closed_on.is_none())
        || snapshot
            .agents
            .iter()
            .any(|a| a.mission.as_deref() == Some(mission));
    !open
        && (named().next().is_some()
            || snapshot
                .agents
                .iter()
                .any(|a| a.left_by.as_deref() == Some(mission)))
}

/// The agents closing `mission` is about: its own, or those a first close
/// left behind.
#[must_use]
pub fn parts<'a>(snapshot: &'a Snapshot, mission: &str) -> Vec<&'a UiAgent> {
    let left = resumed(snapshot, mission);
    snapshot
        .agents
        .iter()
        .filter(|a| {
            let of = if left { &a.left_by } else { &a.mission };
            of.as_deref() == Some(mission)
        })
        .collect()
}

/// Why `mission` cannot be closed yet, one line per agent in the way; empty
/// when it can be. Finished work is not in the way: closing stops what
/// finished, and keeps its worktree unless the work landed.
#[must_use]
pub fn holds_open(snapshot: &Snapshot, mission: &str) -> Vec<String> {
    parts(snapshot, mission)
        .into_iter()
        .filter_map(|agent| {
            let name = display_name(agent);
            if let Some(one) = &agent.preparation
                && one.phase.needs_the_person()
            {
                return Some(format!(
                    "{name} did not start: its project is not prepared, and it waits for you. \
                     To give it up: volee prepare give-up {name}."
                ));
            }
            if agent.change.as_ref().is_some_and(Change::is_lost) {
                return Some(format!(
                    "{name} was stopped for a change of its settings, and was not seen since. \
                     If it is gone, say so: volee tune {name} --cancel."
                ));
            }
            let running = agent.alive && agent.runs_a_subagent();
            let why = match standing(snapshot, agent) {
                Standing::Permission => "waits for your permission",
                Standing::Question => "asks you a question",
                Standing::Waiting => "waits for you in its terminal",
                Standing::Failed => "stopped on an error",
                Standing::Working => "is working",
                Standing::Frozen => return None,
                _ if running => "has a subagent working",
                Standing::Other => return None,
            };
            Some(format!("{name} {why}."))
        })
        .collect()
}

/// The coordinators of `mission` that seem frozen: listed as working, but
/// they ended their turn and nothing shows them at work. Only meaningful
/// when [`holds_open`] is empty: any agent really at work, or waiting for
/// the person, always blocks.
#[must_use]
pub fn frozen(snapshot: &Snapshot, mission: &str) -> Vec<String> {
    parts(snapshot, mission)
        .into_iter()
        .filter(|a| standing(snapshot, a) == Standing::Frozen)
        .map(display_name)
        .collect()
}

/// What the person confirms when they close past a frozen coordinator.
#[must_use]
pub fn frozen_line(name: &str) -> String {
    format!(
        "{name} is listed as working, but it ended its turn and every worker has finished: \
         it seems frozen."
    )
}

/// The refusal as it is shown: its title line, then why. `None` when the
/// mission may be closed. A frozen coordinator is refused too unless the
/// person confirmed (`frozen`), and the refusal then names the option.
#[must_use]
pub fn refusal(snapshot: &Snapshot, mission: &str, confirmed: bool) -> Option<Vec<String>> {
    let mut lines = holds_open(snapshot, mission);
    if lines.is_empty() && !confirmed {
        lines = frozen(snapshot, mission)
            .iter()
            .map(|name| frozen_line(name))
            .collect();
        if !lines.is_empty() {
            lines.push(format!(
                "To close anyway: volee mission close {mission} --frozen."
            ));
        }
    }
    if lines.is_empty() {
        return None;
    }
    lines.insert(0, NOT_CLOSED.to_owned());
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{DecisionCard, Drone, DroneSource};

    fn agent(session: &str, name: &str) -> UiAgent {
        UiAgent {
            session_id: session.to_owned(),
            name: Some(name.to_owned()),
            mission: Some("m".to_owned()),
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

    #[test]
    fn an_agent_answers_to_its_name_then_to_the_one_of_its_session() {
        let renamed = |session: &str, name: &str, now: &str| UiAgent {
            session_name: Some(now.to_owned()),
            ..agent(session, name)
        };
        let agents = [
            renamed("aaaaaaaa-1", "cart", "river"),
            renamed("bbbbbbbb-1", "till", "both"),
            renamed("cccccccc-1", "docs", "both"),
            agent("dddddddd-1", "river"),
        ];
        let found = |who: &str| -> Vec<&str> {
            let found = agents_named(&agents, who).into_iter();
            found.map(|a| a.session_id.as_str()).collect()
        };
        assert_eq!(found("cart"), ["aaaaaaaa-1"]);
        assert_eq!(
            found("river"),
            ["dddddddd-1"],
            "a name of its own goes first"
        );
        assert_eq!(found("bbbb"), ["bbbbbbbb-1"]);
        assert_eq!(found(""), Vec::<&str>::new());
        assert_eq!(
            each_named(&agents_named(&agents, "both")),
            "till (bbbbbbbb), docs (cccccccc)"
        );
    }

    #[test]
    fn a_mission_answers_to_every_name_it_had() {
        let card = |name: &str, shown: Option<&str>, before: &[&str], closed: bool| MissionCard {
            name: name.to_owned(),
            shown: shown.map(str::to_owned),
            before: before.iter().map(|&name| name.to_owned()).collect(),
            closed_on: closed.then(|| "2026-12-27".to_owned()),
            ..MissionCard::default()
        };
        let missions = [
            card("cart", Some("basket"), &[], true),
            card("proto", Some("volee-0.28"), &["draft"], false),
            card("cart", None, &[], false),
        ];
        for (said, name) in [
            ("proto", "proto"),
            ("volee-0.28", "proto"),
            ("draft", "proto"),
            ("cart", "cart"),
            ("nobody", "nobody"),
        ] {
            assert_eq!(identity(&missions, said), name, "{said}");
        }
        // Of two that were opened with one name, the open one is meant by it.
        assert!(meant(&missions, "cart").unwrap().closed_on.is_none());
        assert!(meant(&missions, "basket").unwrap().closed_on.is_some());
        assert_eq!(called(&missions, "proto"), "volee-0.28");
        assert_eq!(called(&missions, "cart"), "cart");
        assert_eq!(called(&missions, "gone"), "gone");
    }

    #[test]
    fn an_idle_mission_closes() {
        let snap = snapshot(vec![agent("s1", "a")]);
        assert!(refusal(&snap, "m", false).is_none());
    }

    #[test]
    fn another_missions_agents_do_not_count() {
        let mut busy = agent("s1", "a");
        busy.state = Some(AgentState::Working);
        busy.mission = Some("other".to_owned());
        assert_eq!(holds_open(&snapshot(vec![busy]), "m"), Vec::<String>::new());
    }

    #[test]
    fn a_working_agent_holds_the_mission_open() {
        let mut busy = agent("s1", "coordinator");
        busy.state = Some(AgentState::Working);
        let lines = refusal(&snapshot(vec![busy]), "m", false).unwrap();
        assert_eq!(lines, [NOT_CLOSED, "coordinator is working."]);
    }

    #[test]
    fn a_held_decision_wins_over_the_state() {
        let mut busy = agent("s1", "w");
        busy.state = Some(AgentState::Working);
        let mut snap = snapshot(vec![busy]);
        snap.decisions.push(DecisionCard {
            session_id: "s1".to_owned(),
            id: "d1".to_owned(),
            kind: DecisionKind::Question,
            tool_name: String::new(),
            summary: String::new(),
            tool_input: serde_json::Value::Null,
            suggestions: Vec::new(),
            questions: serde_json::Value::Null,
            created_at: 0,
            expires_at: 0,
            asked_by: None,
        });
        assert_eq!(holds_open(&snap, "m"), ["w asks you a question."]);
    }

    #[test]
    fn an_agent_whose_project_is_not_prepared_is_given_up_first() {
        let mut card = agent("s1", "w");
        card.state = Some(AgentState::NeedsInput {
            request: InputRequest::Question,
        });
        card.preparation = Some(crate::prepare::Preparation {
            phase: crate::prepare::Phase::Cancelled,
            ..crate::prepare::Preparation::default()
        });
        let lines = holds_open(&snapshot(vec![card]), "m");
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("w did not start:"), "{lines:?}");
        assert!(lines[0].ends_with("volee prepare give-up w."), "{lines:?}");
    }

    #[test]
    fn a_failed_agent_and_a_running_subagent_hold_it_open() {
        let mut failed = agent("s1", "f");
        failed.state = Some(AgentState::Failed);
        let mut parent = agent("s2", "p");
        parent.drones.push(Drone::default());
        let lines = holds_open(&snapshot(vec![failed, parent]), "m");
        assert_eq!(
            lines,
            ["f stopped on an error.", "p has a subagent working."]
        );
    }

    #[test]
    fn a_command_or_a_program_still_running_does_not_hold_it_open() {
        // A development server would hold it open for ever: closing says what
        // still runs instead.
        let mut parent = agent("s2", "p");
        for source in [
            DroneSource::Command,
            DroneSource::Monitor,
            DroneSource::Program,
        ] {
            parent.drones.push(Drone {
                source,
                ..Drone::default()
            });
        }
        assert_eq!(
            holds_open(&snapshot(vec![parent]), "m"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn finished_work_does_not_hold_it_open() {
        let mut done = agent("s1", "w");
        done.alive = false;
        done.finished = true;
        assert_eq!(holds_open(&snapshot(vec![done]), "m"), Vec::<String>::new());
    }

    #[test]
    fn an_unnamed_agent_is_shown_by_the_start_of_its_id() {
        let mut busy = agent("0123456789", "x");
        busy.name = None;
        busy.state = Some(AgentState::Working);
        assert_eq!(
            holds_open(&snapshot(vec![busy]), "m"),
            ["01234567 is working."]
        );
    }

    fn coordinator(stopped_last: bool) -> UiAgent {
        let mut c = agent("c", "coord");
        c.place = Place::Mission;
        c.state = Some(AgentState::Working);
        c.stopped_last = stopped_last;
        c
    }

    #[test]
    fn a_coordinator_whose_last_hook_is_a_stop_seems_frozen_and_needs_the_option() {
        let snap = snapshot(vec![coordinator(true), agent("w", "worker")]);
        assert_eq!(holds_open(&snap, "m"), Vec::<String>::new());
        assert_eq!(frozen(&snap, "m"), ["coord"]);
        let lines = refusal(&snap, "m", false).unwrap();
        assert_eq!(lines[0], NOT_CLOSED);
        assert!(lines[1].contains("coord is listed as working"));
        assert_eq!(lines[2], "To close anyway: volee mission close m --frozen.");
        assert!(refusal(&snap, "m", true).is_none());
    }

    #[test]
    fn a_hook_after_the_stop_or_a_running_subagent_proves_the_work() {
        for snap in [snapshot(vec![coordinator(false)]), {
            let mut c = coordinator(true);
            c.drones.push(Drone {
                started_at: 1,
                ended_at: None,
                ..Drone::default()
            });
            snapshot(vec![c])
        }] {
            assert_eq!(frozen(&snap, "m"), Vec::<String>::new());
            assert_eq!(refusal(&snap, "m", true).unwrap().len(), 2);
        }
    }

    #[test]
    fn a_worker_listed_as_working_always_blocks_and_a_frozen_one_alone_does_not() {
        let mut worker = agent("w", "worker");
        worker.state = Some(AgentState::Working);
        worker.stopped_last = true;
        // Frozen looks only at coordinators.
        let snap = snapshot(vec![coordinator(true), worker]);
        assert_eq!(holds_open(&snap, "m"), ["worker is working."]);
        assert_eq!(refusal(&snap, "m", true).unwrap()[1], "worker is working.");
    }

    #[test]
    fn an_agent_lost_in_a_change_holds_the_mission_and_says_the_way_out() {
        let mut lost = agent("a", "api");
        lost.state = Some(AgentState::Launching);
        lost.change = Some(Change {
            wanted: crate::tune::Wanted::default(),
            by: None,
            asked_at: 0,
            since: 0,
            progress: crate::tune::Progress::Stopped,
            doubt: None,
            gone: false,
        });
        assert_eq!(
            holds_open(&snapshot(vec![lost.clone()]), "m"),
            ["api is working."]
        );
        lost.change.as_mut().unwrap().doubt = Some("no answer".to_owned());
        let lines = holds_open(&snapshot(vec![lost]), "m");
        assert!(lines[0].contains("volee tune api --cancel"), "{lines:?}");
    }
}
