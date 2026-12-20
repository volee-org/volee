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

use crate::ui::{DecisionKind, Snapshot, UiAgent};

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
        Some(AgentState::Working | AgentState::Launching) => Standing::Working,
        Some(AgentState::Failed) => Standing::Failed,
        _ => Standing::Other,
    }
}

/// The name of an agent as people read it.
#[must_use]
pub fn display_name(agent: &UiAgent) -> String {
    agent
        .name
        .clone()
        .unwrap_or_else(|| agent.session_id.chars().take(8).collect())
}

/// Why `mission` cannot be closed yet, one line per agent in the way; empty
/// when it can be. Finished work is not in the way: closing stops what
/// finished, and keeps its worktree unless the work landed.
#[must_use]
pub fn holds_open(snapshot: &Snapshot, mission: &str) -> Vec<String> {
    snapshot
        .agents
        .iter()
        .filter(|a| a.mission.as_deref() == Some(mission))
        .filter_map(|agent| {
            let running = agent.alive && agent.subagents.iter().any(|s| s.ended_at.is_none());
            let why = match standing(snapshot, agent) {
                Standing::Permission => "waits for your permission",
                Standing::Question => "asks you a question",
                Standing::Waiting => "waits for you in its terminal",
                Standing::Failed => "stopped on an error",
                Standing::Working => "is working",
                _ if running => "has a subagent working",
                Standing::Other => return None,
            };
            Some(format!("{} {why}.", display_name(agent)))
        })
        .collect()
}

/// The refusal as it is shown: its title line, then why. `None` when the
/// mission may be closed.
#[must_use]
pub fn refusal(snapshot: &Snapshot, mission: &str) -> Option<Vec<String>> {
    let mut lines = holds_open(snapshot, mission);
    if lines.is_empty() {
        return None;
    }
    lines.insert(0, NOT_CLOSED.to_owned());
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{DecisionCard, Subagent};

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
    fn an_idle_mission_closes() {
        let snap = snapshot(vec![agent("s1", "a")]);
        assert!(refusal(&snap, "m").is_none());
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
        let lines = refusal(&snapshot(vec![busy]), "m").unwrap();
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
    fn a_failed_agent_and_a_running_subagent_hold_it_open() {
        let mut failed = agent("s1", "f");
        failed.state = Some(AgentState::Failed);
        let mut parent = agent("s2", "p");
        parent.subagents.push(Subagent::default());
        let lines = holds_open(&snapshot(vec![failed, parent]), "m");
        assert_eq!(
            lines,
            ["f stopped on an error.", "p has a subagent working."]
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
}
