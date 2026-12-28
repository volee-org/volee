//! How a preparation shows: the card of an agent that did not start yet, and
//! the request for the person when it waits for them.

use serde_json::json;
use volee_core::AgentState;
use volee_core::state::InputRequest;
use volee_proto::prepare::{CARD_PREFIX, Phase, Preparation};
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{DecisionCard, DecisionKind, UiAgent};

use super::STARTING;

/// The session a card stands for: the one volee chose, else a name of its own
/// until Claude Code gives one.
fn session(record: &LaunchRecord) -> String {
    record
        .session_id
        .clone()
        .unwrap_or_else(|| format!("launch:{}", record.id))
}

/// The cards of the launches whose agent does not run yet. `agents` are those
/// listed. The second value names the launches whose agent runs: a session that
/// only has its name and its folder is not it, and the card says that it is there,
/// but for those the person or a lead `said` something of.
pub(crate) fn agents(
    preparations: &[Preparation],
    launches: &[LaunchRecord],
    agents: &[UiAgent],
    said: &dyn Fn(&str) -> bool,
) -> (Vec<UiAgent>, Vec<String>) {
    let mut cards = Vec::new();
    let mut started = Vec::new();
    for view in preparations {
        let Some(record) = launches.iter().find(|record| record.id == view.launch) else {
            continue;
        };
        let session = session(record);
        let runs = |agent: &UiAgent| agent.session_id == session || record.is_of(&agent.session_id);
        if agents.iter().any(runs) {
            started.push(record.id.clone());
            continue;
        }
        let mut view = view.clone();
        // The client that started it could not say which session came, or none did.
        let namesake = |agent: &&UiAgent| {
            agent.alive
                && agent.name.as_deref() == Some(record.name.as_str())
                && agent.cwd.starts_with(&view.folder)
                && !said(&agent.session_id)
        };
        if record.is_unproven()
            && was_started(&view)
            && let Some(agent) = agents.iter().find(namesake)
        {
            let short: String = agent.session_id.chars().take(8).collect();
            let why = view.why.get_or_insert_default();
            if !why.is_empty() {
                why.push_str(". ");
            }
            why.push_str("A session of that name is there (");
            why.push_str(&short);
            why.push_str("), and nothing proves that it is this agent: L on it says what it is");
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
            preparation: Some(view),
            kept: true,
            ..UiAgent::default()
        });
    }
    (cards, started)
}

/// Whether `agent` is the card made here for `launch`: no session is known for it, and
/// the daemon wrote itself whose card it is. Never a session, whatever its name.
pub(crate) fn is_card_of(launch: &LaunchRecord, agent: &UiAgent) -> bool {
    agent.preparation.is_some() && agent.launch.as_ref() == Some(&launch.id)
}

/// Whether its agent was to be started, and nothing showed it.
pub(crate) fn was_started(view: &Preparation) -> bool {
    view.phase == Phase::Failed && view.step == STARTING
}

/// Why nothing is kept for an agent that has no session yet, after its name or "it",
/// and what starts it: said to its card, which nobody reads, it would be lost.
pub(crate) fn unstarted(view: &Preparation, name: &str) -> String {
    let why = view.why.as_deref().unwrap_or("no reason was given");
    let again = format!("`volee prepare retry {name}` starts it again");
    match view.phase {
        Phase::Queued | Phase::Running => {
            "is being prepared: do this again once it runs".to_owned()
        }
        Phase::Ready => "is starting: do this again in a moment".to_owned(),
        Phase::Asks => "waits for a yes to what prepares its project: the person gives it in \
                        volee, under For you"
            .to_owned(),
        Phase::Failed if was_started(view) => format!(
            "was to start, and volee cannot tell which session it is: {why}. If it runs, the \
             person says so with `L` on that session in volee. If it does not, {again}"
        ),
        Phase::Failed => format!("did not start: {} failed, {why}. {again}", view.step),
        Phase::Cancelled => {
            format!("did not start: the person stopped its preparation. {again}")
        }
    }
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
        let nobody = |_: &str| false;
        let (cards, started) = agents(&[view(Phase::Running)], &[record("l1")], &[], &nobody);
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
        let of = |phase, launch: &LaunchRecord, agent: &UiAgent| {
            let (launch, agent) = (std::slice::from_ref(launch), std::slice::from_ref(agent));
            let (cards, started) = agents(&[view(phase)], launch, agent, &nobody);
            (cards.len(), started.len())
        };
        // One of its name there is not it: its preparation goes on.
        for phase in [Phase::Running, Phase::Failed, Phase::Ready] {
            assert_eq!(of(phase, &launch, &agent), (1, 0));
        }
        launch.short_id = Some("28ea197e".to_owned());
        assert_eq!(of(Phase::Ready, &launch, &agent), (0, 1));
        agent.session_id = "mine".to_owned();
        assert_eq!(of(Phase::Ready, &launch, &agent), (1, 0));
    }

    /// Nothing showed the agent, and a session of its name is in its folder: it may be
    /// the person's, and the card of an agent that never started must stay.
    #[test]
    fn a_card_says_that_a_session_of_its_name_is_there() {
        let mine = UiAgent {
            session_id: "28ea197e-1111".to_owned(),
            name: Some("fix".to_owned()),
            alive: true,
            cwd: "/work/app/.claude/worktrees/fix/src".into(),
            ..UiAgent::default()
        };
        let asks = |view: Preparation, said: &dyn Fn(&str) -> bool| {
            let there = std::slice::from_ref(&mine);
            let (cards, started) = agents(&[view], &[record("l1")], there, said);
            assert_eq!(started, [""; 0]);
            requests(&cards).remove(0).summary
        };
        let late = || Preparation {
            step: STARTING.to_owned(),
            why: Some("nothing shows it".to_owned()),
            ..view(Phase::Failed)
        };
        let said = asks(late(), &|_| false);
        assert!(said.contains("nothing shows it. A session of that name is there (28ea197e)"));
        // The person said what it is, or no agent was to come yet.
        assert!(!asks(late(), &|id| id == mine.session_id).contains("of that name"));
        assert!(!asks(view(Phase::Failed), &|_| false).contains("of that name"));
    }

    #[test]
    fn what_is_refused_for_one_that_did_not_start_says_the_way_out() {
        let said = |phase| unstarted(&view(phase), "fix");
        for (phase, words) in [
            (Phase::Queued, "being prepared"),
            (Phase::Running, "being prepared"),
            (Phase::Ready, "is starting"),
            (Phase::Asks, "the person gives it in volee"),
            (Phase::Failed, "bun install failed, exit code 1"),
            (Phase::Failed, "volee prepare retry fix"),
            (Phase::Cancelled, "the person stopped its preparation"),
            (Phase::Cancelled, "volee prepare retry fix"),
        ] {
            assert!(said(phase).contains(words), "{}", said(phase));
            assert!(!said(phase).contains("`L`"), "no session to settle");
        }
        // It may run: only the person can say which session it is.
        let lost = Preparation {
            step: STARTING.to_owned(),
            ..view(Phase::Failed)
        };
        let lost = unstarted(&lost, "fix");
        assert!(
            lost.contains("`L` on that session") && lost.contains("retry fix"),
            "{lost}"
        );
    }

    #[test]
    fn a_launch_that_is_over_shows_nothing() {
        assert_eq!(agents(&[view(Phase::Failed)], &[], &[], &|_| false).0, []);
    }

    #[test]
    fn only_what_waits_for_the_person_asks_them() {
        let asked = |phase| {
            let (cards, _) = agents(&[view(phase)], &[record("l1")], &[], &|_| false);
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
