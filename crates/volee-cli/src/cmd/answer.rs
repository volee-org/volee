//! `volee answer`: answers the question an agent asked, held in volee, as the
//! person would in the interface (ADR 0030). For the parent of a worker,
//! which hears of the question in a report: only a question, never a
//! permission, which stays the person's.

use std::collections::BTreeMap;

use anyhow::{Result, bail};
use volee_proto::act::{Decide, DecideParams, Decision};
use volee_proto::ui::{DecisionKind, Snapshot};

use crate::connect::{connect_or_start, snapshot};

/// The session `who` names: its name, its id or the start of its id.
fn session_of(snapshot: &Snapshot, who: &str) -> Result<String> {
    let found: Vec<&str> = snapshot
        .agents
        .iter()
        .filter(|a| a.name.as_deref() == Some(who) || a.session_id.starts_with(who))
        .map(|a| a.session_id.as_str())
        .collect();
    match found.as_slice() {
        [one] => Ok((*one).to_owned()),
        [] => bail!("no agent is called {who}; `volee ls` lists them"),
        _ => bail!("{who} names several agents; give the start of its session id"),
    }
}

/// The answers of a card's questions, in order.
pub(crate) fn answers_for(
    questions: &serde_json::Value,
    given: &[String],
) -> Result<BTreeMap<String, String>> {
    let texts: Vec<&str> = questions
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|q| q.get("question").and_then(serde_json::Value::as_str))
                .collect()
        })
        .unwrap_or_default();
    if texts.is_empty() {
        bail!("the question has no text volee can answer");
    }
    if given.len() != texts.len() {
        bail!(
            "it asks {} question(s), {} answer(s) given: one answer per question, in order:\n{}",
            texts.len(),
            given.len(),
            texts
                .iter()
                .enumerate()
                .map(|(i, t)| format!("  {}. {t}", i + 1))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    Ok(texts
        .into_iter()
        .map(str::to_owned)
        .zip(given.iter().map(|a| a.trim().to_owned()))
        .collect())
}

pub(crate) async fn run(who: String, answers: Vec<String>) -> Result<()> {
    let snapshot = snapshot().await?;
    let session = session_of(&snapshot, &who)?;
    let Some(card) = snapshot
        .decisions
        .iter()
        .find(|card| card.session_id == session && card.kind == DecisionKind::Question)
    else {
        bail!(
            "no question of {who} is held in volee now: it was answered, or it waits in its own \
             terminal, where only the person can answer it. Tell the person (ask_human) if it matters."
        );
    };
    let answers = answers_for(&card.questions, &answers)?;
    let client = connect_or_start().await?;
    let acted = client
        .call::<Decide>(DecideParams {
            id: card.id.clone(),
            decision: Decision::Answer { answers },
        })
        .await?;
    if !acted.ok {
        bail!("{}", acted.message);
    }
    println!("Answered: {}", acted.message);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_answer_per_question_in_order() {
        let questions = serde_json::json!([
            {"question": "Which port?", "options": [{"label": "8080"}]},
            {"question": "Which host?"}
        ]);
        let given = vec!["8080".to_owned(), " local ".to_owned()];
        let answers = answers_for(&questions, &given).expect("two for two");
        assert_eq!(answers.get("Which port?").map(String::as_str), Some("8080"));
        assert_eq!(
            answers.get("Which host?").map(String::as_str),
            Some("local")
        );
        let error = answers_for(&questions, &given[..1]).expect_err("one is missing");
        assert!(error.to_string().contains("2. Which host?"), "{error}");
        assert!(answers_for(&serde_json::Value::Null, &given).is_err());
    }
}
