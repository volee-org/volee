//! The questions agents ask the person with `ask_human`: they wait among the
//! decisions until answered, and the agent reads the answer when it next asks
//! for it.

use std::sync::Mutex;

use serde_json::{Value, json};
use tokio::sync::watch;
use volee_proto::questions::{Answered, AskParams, Asked, Asker, MAX_OPTIONS};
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
        if options.len() > MAX_OPTIONS || options.iter().any(|o| o.chars().count() > MAX_OPTION) {
            return Err(DaemonError::InvalidParams(format!(
                "a question offers at most {MAX_OPTIONS} answers of {MAX_OPTION} characters"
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
            .map(|question| Answered {
                id: question.id,
                question: question.question,
                answer: question.answer.unwrap_or_default(),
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
