//! The questions agents ask the person with `ask_human`: they wait among the
//! decisions until answered, and the agent reads the answer when it next asks
//! for it. [`feedback`] is what they ask an opinion on, while they go on.

pub(crate) mod feedback;

use std::sync::Mutex;

use serde_json::{Value, json};
use tokio::sync::watch;
use volee_proto::questions::{
    Answered, AskParams, Asked, Asker, MAX_OPTIONS, MIN_OPTIONS, NOT_A_PERMISSION,
};
use volee_proto::ui::{DecisionCard, DecisionKind};
use volee_store::{Question, Store};

use crate::error::DaemonError;

/// The prefix of the card of a question.
pub(crate) const CARD_PREFIX: &str = "msg:";

/// The longest question, and the longest offered answer, in characters.
const MAX_QUESTION: usize = 4_000;
const MAX_OPTION: usize = 200;

/// The stored questions, and a counter that moves with every change.
#[derive(Debug)]
pub(crate) struct Questions {
    store: Mutex<Store>,
    changed: watch::Sender<u64>,
}

impl Questions {
    pub(crate) fn new(store: Store) -> Self {
        Self {
            store: Mutex::new(store),
            changed: watch::Sender::new(0),
        }
    }

    /// Wakes a reader at each question asked or answered.
    pub(crate) fn subscribe(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        // A connection is never left half-written: a poisoned lock still
        // holds a usable one.
        self.store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn ask(&self, params: &AskParams, at: i64) -> Result<Asked, DaemonError> {
        let question = params.question.trim();
        let options: Vec<String> = params
            .options
            .iter()
            .map(|option| option.trim().to_owned())
            .filter(|option| !option.is_empty())
            .collect();
        if question.is_empty() || question.chars().count() > MAX_QUESTION {
            return Err(DaemonError::InvalidParams(format!(
                "a question has from 1 to {MAX_QUESTION} characters"
            )));
        }
        if !(MIN_OPTIONS..=MAX_OPTIONS).contains(&options.len())
            || options.iter().any(|o| o.chars().count() > MAX_OPTION)
        {
            return Err(DaemonError::InvalidParams(format!(
                "a question offers from {MIN_OPTIONS} to {MAX_OPTIONS} answers of at most \
                 {MAX_OPTION} characters"
            )));
        }
        if params.asker.name.trim().is_empty() {
            return Err(DaemonError::InvalidParams("the asker needs a name".into()));
        }
        let id = self
            .store()
            .ask(&stored(&params.asker), question, &options, at)?;
        self.changed.send_modify(|count| *count += 1);
        Ok(Asked { id })
    }

    pub(crate) fn open(&self, id: i64) -> Result<Option<Question>, DaemonError> {
        Ok(self.store().open_question(id)?)
    }

    /// Answers question `id`; `false` when it is already answered.
    pub(crate) fn answer(&self, id: i64, answer: &str, at: i64) -> Result<bool, DaemonError> {
        let answered = self.store().answer(id, answer, at)?;
        if answered {
            self.changed.send_modify(|count| *count += 1);
        }
        Ok(answered)
    }

    pub(crate) fn answers(&self, asker: &Asker, at: i64) -> Result<Vec<Answered>, DaemonError> {
        Ok(self
            .store()
            .take_answers(&stored(asker), at)?
            .into_iter()
            .map(|answer| Answered {
                id: answer.to.id,
                question: answer.to.asked.text,
                answer: answer.to.answer.unwrap_or_default(),
                look: answer.to.asked.look,
                about: answer.to.asked.about,
                note: (!answer.blocks).then(|| NOT_A_PERMISSION.to_owned()),
            })
            .collect())
    }

    /// The questions that wait, as decision cards.
    pub(crate) fn cards(&self) -> Vec<DecisionCard> {
        match self.store().open_questions() {
            Ok(questions) => questions.iter().map(card).collect(),
            Err(error) => {
                tracing::warn!(%error, "cannot read the questions");
                Vec::new()
            }
        }
    }
}

fn stored(asker: &Asker) -> volee_store::Asker {
    volee_store::Asker {
        name: asker.name.trim().to_owned(),
        harness: asker.harness.clone(),
        cwd: asker.cwd.to_string_lossy().into_owned(),
    }
}

/// The card of a question: no countdown, it waits.
pub(crate) fn card(question: &Question) -> DecisionCard {
    let options: Vec<Value> = question
        .options
        .iter()
        .map(|option| json!({ "label": option }))
        .collect();
    DecisionCard {
        id: format!("{CARD_PREFIX}{}", question.id),
        kind: DecisionKind::Question,
        session_id: format!("ask:{}", question.id),
        tool_name: "ask_human".to_owned(),
        summary: question
            .question
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned(),
        tool_input: Value::Null,
        suggestions: Vec::new(),
        questions: json!([{ "question": question.question, "options": options }]),
        created_at: question.asked_at,
        expires_at: 0,
        asked_by: Some(question.asker.name.clone()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn questions() -> Questions {
        Questions::new(Store::open_in_memory().unwrap())
    }

    fn ask(question: &str, options: &[&str]) -> AskParams {
        AskParams {
            asker: Asker {
                name: "reviewer".into(),
                harness: "codex".into(),
                cwd: PathBuf::from("/work"),
            },
            question: question.into(),
            options: options.iter().map(|o| (*o).to_owned()).collect(),
        }
    }

    #[test]
    fn two_to_six_answers_are_accepted() {
        let questions = questions();
        for count in MIN_OPTIONS..=MAX_OPTIONS {
            let options: Vec<String> = (0..count).map(|n| format!("answer {n}")).collect();
            let options: Vec<&str> = options.iter().map(String::as_str).collect();
            assert!(
                questions.ask(&ask("Ship it?", &options), 1).is_ok(),
                "{count}"
            );
        }
    }

    #[test]
    fn fewer_than_two_or_more_than_six_answers_are_refused() {
        let questions = questions();
        assert!(questions.ask(&ask("Ship it?", &[]), 1).is_err());
        assert!(questions.ask(&ask("Ship it?", &["yes"]), 1).is_err());
        // Blank answers do not count.
        assert!(questions.ask(&ask("Ship it?", &["yes", "  "]), 1).is_err());
        let seven = ["a", "b", "c", "d", "e", "f", "g"];
        assert!(questions.ask(&ask("Ship it?", &seven), 1).is_err());
    }

    #[test]
    fn the_length_limits_are_enforced() {
        let questions = questions();
        let long_option = "x".repeat(MAX_OPTION + 1);
        assert!(
            questions
                .ask(&ask("Ship it?", &["yes", &long_option]), 1)
                .is_err()
        );
        let edge_option = "x".repeat(MAX_OPTION);
        assert!(
            questions
                .ask(&ask("Ship it?", &["yes", &edge_option]), 1)
                .is_ok()
        );
        assert!(
            questions
                .ask(&ask(&"q".repeat(MAX_QUESTION + 1), &["yes", "no"]), 1)
                .is_err()
        );
        assert!(
            questions
                .ask(&ask(&"q".repeat(MAX_QUESTION), &["yes", "no"]), 1)
                .is_ok()
        );
        assert!(questions.ask(&ask("   ", &["yes", "no"]), 1).is_err());
    }
}
