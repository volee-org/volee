//! A change of settings that needs a new yes, as a request for the person: it is
//! counted, it rings and it is reminded of as any other (ADRs 0065, 0067).

use std::sync::Arc;

use serde_json::json;
use volee_proto::act::{Acted, DecideParams, Decision};
use volee_proto::mission::display_name;
use volee_proto::tune::{AskParams, CARD_PREFIX, CancelParams, Progress};
use volee_proto::ui::{DecisionCard, DecisionKind, UiAgent};

use super::ends_with;
use crate::error::DaemonError;
use crate::server::Shared;

const YES: &str = "Yes, restart it";
const NO: &str = "Let it go";

/// The requests of the changes that wait for the person, whoever asked them.
pub(crate) fn requests(agents: &[UiAgent]) -> Vec<DecisionCard> {
    agents.iter().filter_map(request).collect()
}

fn request(agent: &UiAgent) -> Option<DecisionCard> {
    let change = agent.change.as_ref()?;
    let Progress::AskAgain { why } = &change.progress else {
        return None;
    };
    let ends = ends_with(agent);
    let (name, words) = (display_name(agent), change.wanted.words());
    let asked = change.by.as_deref().unwrap_or("you");
    let what: Vec<&str> = ends.iter().map(|ends| ends.what.as_str()).collect();
    let mut question = format!("Restart {name} with {words}, as {asked} asked? {why}.");
    if !what.is_empty() {
        question = format!("{question} These end with it: {}.", what.join(", "));
    }
    let seen: Vec<&str> = ends.iter().map(|ends| ends.id.as_str()).collect();
    Some(DecisionCard {
        id: format!("{CARD_PREFIX}{}:{}", agent.session_id, change.since),
        kind: DecisionKind::Question,
        session_id: agent.session_id.clone(),
        tool_name: "volee tune".to_owned(),
        tool_input: json!({ "seen": seen }),
        suggestions: Vec::new(),
        questions: json!([{
            "question": question,
            "header": "settings",
            "options": [
                { "label": YES, "description": "It stops, and goes on with its conversation." },
                { "label": NO, "description": "Its settings stay as they are." },
            ],
        }]),
        summary: question,
        created_at: change.since,
        expires_at: 0,
        asked_by: None,
    })
}

/// `decisions.decide` on one of them. The caller was judged: it is the person.
/// The yes holds for what the request said ends with the agent, and no more.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: DecideParams,
) -> Result<Acted, DaemonError> {
    let no = |message: &str| {
        let message = message.to_owned();
        Ok(Acted { ok: false, message })
    };
    let snapshot = shared.ui.get().and_then(|ui| ui.newest());
    let found = snapshot.as_ref().and_then(|now| {
        let card = now.decisions.iter().find(|card| card.id == params.id)?;
        let mut agents = now.agents.iter();
        let agent = agents.find(|agent| agent.session_id == card.session_id)?;
        Some((card, agent.change.as_ref()?))
    });
    let Some((card, change)) = found else {
        return no("this request is gone: the change was made, or let go");
    };
    let session_id = card.session_id.clone();
    match verdict(&params.decision) {
        Some(true) => {
            let seen = serde_json::from_value(card.tool_input["seen"].clone());
            let ask = AskParams {
                session_id,
                wanted: change.wanted.clone(),
                seen: seen.unwrap_or_default(),
                by: None,
            };
            super::ask(shared, peer, ask).await
        }
        Some(false) => {
            let by = None;
            super::cancel(shared, peer, CancelParams { session_id, by }).await
        }
        None => no("say yes, or let it go"),
    }
}

/// Whether the person agrees; `None` when volee cannot tell.
fn verdict(decision: &Decision) -> Option<bool> {
    match decision {
        Decision::Answer { answers } if answers.len() == 1 => {
            match answers.values().next()?.trim() {
                YES => Some(true),
                NO => Some(false),
                _ => None,
            }
        }
        Decision::Deny { .. } => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use volee_proto::tune::{Change, Wanted};

    use super::*;

    fn agent(progress: Progress) -> UiAgent {
        UiAgent {
            session_id: "s".to_owned(),
            name: Some("cart".to_owned()),
            change: Some(Change {
                wanted: Wanted {
                    model: Some("opus".to_owned()),
                    ..Wanted::default()
                },
                by: Some("chief".to_owned()),
                asked_at: 5,
                since: 7,
                progress,
                doubt: None,
                gone: false,
            }),
            ..UiAgent::default()
        }
    }

    #[test]
    fn a_change_that_needs_a_yes_is_a_request_for_the_person_only() {
        let why = "its permission mode is plan".to_owned();
        let cards = requests(&[agent(Progress::AskAgain { why })]);
        let card = &cards[0];
        assert!(card.is_about_settings());
        for word in ["cart", "opus", "chief", "plan"] {
            assert!(card.summary.contains(word), "{word}: {}", card.summary);
        }
        let why = "it works".to_owned();
        assert_eq!(requests(&[agent(Progress::Waiting { why })]), []);
        // It rings, and no lead has it first.
        let snapshot = volee_proto::ui::Snapshot {
            decisions: cards.clone(),
            lead_answers: true,
            ..volee_proto::ui::Snapshot::default()
        };
        assert_eq!(crate::calls::of(&snapshot).len(), 1);
        let reports = volee_config::Reports::default();
        assert!(crate::delegation::lead_first(&snapshot, reports).is_empty());
    }

    #[test]
    fn only_its_two_answers_count() {
        let answer = |text: &str| {
            let answers = [("q".to_owned(), text.to_owned())].into_iter().collect();
            verdict(&Decision::Answer { answers })
        };
        assert_eq!(answer(YES), Some(true));
        assert_eq!(answer(NO), Some(false));
        assert_eq!(answer("yes but later"), None);
        assert_eq!(verdict(&Decision::Terminal), None);
    }
}
