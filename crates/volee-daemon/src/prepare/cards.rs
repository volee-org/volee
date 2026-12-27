//! How a preparation shows: the card of an agent that did not start yet, and
//! the request for the person when it waits for them.

use serde_json::json;
use volee_core::AgentState;
use volee_core::state::InputRequest;
use volee_proto::prepare::{CARD_PREFIX, Phase, Preparation};
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{DecisionCard, DecisionKind, UiAgent};

use crate::missions::STARTS_MS;

/// The session a card stands for: the one volee chose, else a name of its own
/// until Claude Code gives one.
fn session(record: &LaunchRecord) -> String {
    record
        .session_id
        .clone()
        .unwrap_or_else(|| format!("launch:{}", record.id))
}

/// The cards of the launches whose agent does not run yet. `agents` are those
/// listed. The second value names the launches whose agent runs.
pub(crate) fn agents(
    preparations: &[Preparation],
    launches: &[LaunchRecord],
    agents: &[UiAgent],
    now: i64,
) -> (Vec<UiAgent>, Vec<String>) {
    let mut cards = Vec::new();
    let mut started = Vec::new();
    for view in preparations {
        let Some(record) = launches.iter().find(|record| record.id == view.launch) else {
            continue;
        };
        let session = session(record);
        let runs = |agent: &UiAgent| {
            agent.session_id == session || record.is_of(&agent.session_id) || {
                // The client that started it could not say which session came: its
                // card goes. That gives a role to nobody.
                record.is_unproven()
                    && view.phase == Phase::Ready
                    && now - view.since >= STARTS_MS
                    && agent.alive
                    && agent.name.as_deref() == Some(record.name.as_str())
                    && agent.cwd.starts_with(&view.folder)
            }
        };
        if agents.iter().any(runs) {
            started.push(record.id.clone());
            continue;
        }
        cards.push(UiAgent {
            session_id: session,
            name: Some(record.name.clone()),
            state: Some(match view.phase {
                Phase::Queued | Phase::Running | Phase::Ready => AgentState::Launching,
                Phase::Asks => AgentState::NeedsInput {
                    request: InputRequest::Question,
                },
                Phase::Failed => AgentState::Failed,
                Phase::Cancelled => AgentState::Stopped,
            }),
            since: Some(view.since),
            repo: view
                .repo
                .file_name()
                .map(|name| name.to_string_lossy().into_owned()),
            cwd: if view.folder.is_dir() {
                view.folder.clone()
            } else {
                record.cwd.clone()
            },
            launch: Some(record.id.clone()),
            preparation: Some(view.clone()),
            kept: true,
            ..UiAgent::default()
        });
    }
    (cards, started)
}

/// What is asked, in one line.
pub(crate) fn words(view: &Preparation) -> String {
    let why = view.why.as_deref().unwrap_or("no reason was given");
    match view.phase {
        Phase::Asks => format!("what prepares its project changed: {why}. Run it?"),
        Phase::Failed => format!("it did not start: {} failed, {why}", view.step),
        Phase::Cancelled => "you stopped its preparation: it did not start".to_owned(),
        _ => String::new(),
    }
}

/// Whether `card` is about a preparation the person stopped themselves: it waits
/// for an answer like another, and calls nobody.
pub(crate) fn is_quiet(card: &DecisionCard) -> bool {
    card.id.starts_with(CARD_PREFIX) && card.tool_input["quiet"] == true
}

/// The requests for the person, one per card that waits for them.
pub(crate) fn requests(cards: &[UiAgent]) -> Vec<DecisionCard> {
    cards
        .iter()
        .filter_map(|agent| {
            let view = agent.preparation.as_ref()?;
            if !view.phase.needs_the_person() {
                return None;
            }
            let summary = words(view);
            Some(DecisionCard {
                id: format!("{CARD_PREFIX}{}:{}", view.launch, view.since),
                kind: DecisionKind::Question,
                session_id: agent.session_id.clone(),
                tool_name: "volee prepare".to_owned(),
                tool_input: json!({
                    "launch": view.launch,
                    "quiet": view.phase == Phase::Cancelled,
                }),
                suggestions: Vec::new(),
                // An interface that does not know preparations shows this.
                questions: json!([{ "question": summary, "header": "prepare", "options": [] }]),
                summary,
                created_at: view.since,
                expires_at: 0,
                asked_by: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str) -> LaunchRecord {
        LaunchRecord {
            id: id.to_owned(),
            name: "fix".to_owned(),
            cwd: "/work/app".into(),
            ..LaunchRecord::default()
        }
    }

    fn view(phase: Phase) -> Preparation {
        Preparation {
            launch: "l1".to_owned(),
            repo: "/work/app".into(),
            folder: "/work/app/.claude/worktrees/fix".into(),
            phase,
            step: "bun install".to_owned(),
            why: Some("exit code 1".to_owned()),
            ..Preparation::default()
        }
    }

    #[test]
    fn a_launch_shows_before_its_agent_and_not_after() {
        let (cards, started) = agents(&[view(Phase::Running)], &[record("l1")], &[], 0);
        assert_eq!(cards[0].name.as_deref(), Some("fix"));
        assert_eq!(cards[0].state, Some(AgentState::Launching));
        assert_eq!(started, [""; 0]);
        let mut agent = UiAgent {
            session_id: "28ea197e-1111".to_owned(),
            name: Some("fix".to_owned()),
            alive: true,
            cwd: "/work/app/.claude/worktrees/fix".into(),
            ..UiAgent::default()
        };
        let mut launch = record("l1");
        let of = |phase, launch: &LaunchRecord, agent: &UiAgent, now| {
            let (launch, agent) = (std::slice::from_ref(launch), std::slice::from_ref(agent));
            let (cards, started) = agents(&[view(phase)], launch, agent, now);
            (cards.len(), started.len())
        };
        // One of its name there is not it: its preparation goes on.
        assert_eq!(of(Phase::Running, &launch, &agent, i64::MAX), (1, 0));
        assert_eq!(of(Phase::Failed, &launch, &agent, i64::MAX), (1, 0));
        assert_eq!(of(Phase::Ready, &launch, &agent, STARTS_MS - 1), (1, 0));
        // Started for long, and nobody could say which session came.
        assert_eq!(of(Phase::Ready, &launch, &agent, STARTS_MS), (0, 1));
        launch.short_id = Some("28ea197e".to_owned());
        assert_eq!(of(Phase::Ready, &launch, &agent, 0), (0, 1));
        agent.session_id = "mine".to_owned();
        assert_eq!(of(Phase::Ready, &launch, &agent, i64::MAX), (1, 0));
    }

    #[test]
    fn a_launch_that_is_over_shows_nothing() {
        assert_eq!(agents(&[view(Phase::Failed)], &[], &[], 0).0, []);
    }

    #[test]
    fn only_what_waits_for_the_person_asks_them() {
        let asked = |phase| {
            let (cards, _) = agents(&[view(phase)], &[record("l1")], &[], 0);
            requests(&cards)
        };
        for phase in [Phase::Queued, Phase::Running, Phase::Ready] {
            assert_eq!(asked(phase), []);
        }
        let failed = asked(Phase::Failed);
        assert!(
            failed[0]
                .summary
                .contains("bun install failed, exit code 1")
        );
        assert_eq!(asked(Phase::Asks).len(), 1);
        // Stopped by the person: they still choose what becomes of it, and
        // nothing rings.
        let stopped = asked(Phase::Cancelled);
        assert!(is_quiet(&stopped[0]) && !is_quiet(&failed[0]));
        let calls = |cards: &[DecisionCard]| {
            let decisions = cards.to_vec();
            let snapshot = volee_proto::ui::Snapshot {
                decisions,
                ..volee_proto::ui::Snapshot::default()
            };
            crate::calls::of(&snapshot).len()
        };
        assert_eq!((calls(&stopped), calls(&failed)), (0, 1));
    }
}
