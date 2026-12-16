//! The questions agents ask the person with `ask_human`, and their answers.

use rusqlite::{OptionalExtension, Row, params};

use crate::error::StoreError;
use crate::store::Store;

/// Who asks: the same name, harness and directory is the same agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asker {
    /// The name the agent gave.
    pub name: String,
    /// The harness it runs in.
    pub harness: String,
    /// The directory it works in.
    pub cwd: String,
}

/// One question, answered or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// Its number.
    pub id: i64,
    /// Who asked it.
    pub asker: Asker,
    /// The question.
    pub question: String,
    /// The answers it offers.
    pub options: Vec<String>,
    /// When it was asked, in milliseconds since the Unix epoch.
    pub asked_at: i64,
    /// The person's answer, once given.
    pub answer: Option<String>,
}

const COLUMNS: &str = "id, asked_by, harness, cwd, question, options, asked_at, answer";

fn question(row: &Row<'_>) -> rusqlite::Result<Question> {
    let options: String = row.get(5)?;
    Ok(Question {
        id: row.get(0)?,
        asker: Asker {
            name: row.get(1)?,
            harness: row.get(2)?,
            cwd: row.get(3)?,
        },
        question: row.get(4)?,
        options: serde_json::from_str(&options).unwrap_or_default(),
        asked_at: row.get(6)?,
        answer: row.get(7)?,
    })
}

impl Store {
    /// Stores a question and returns its number.
    pub fn ask(
        &self,
        asker: &Asker,
        text: &str,
        options: &[String],
        at: i64,
    ) -> Result<i64, StoreError> {
        let options = serde_json::to_string(options).map_err(StoreError::Serialize)?;
        Ok(self.connection.query_row(
            "INSERT INTO questions (asked_by, harness, cwd, question, options, asked_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) RETURNING id",
            params![asker.name, asker.harness, asker.cwd, text, options, at],
            |row| row.get(0),
        )?)
    }

    /// The questions that wait for an answer, oldest first.
    pub fn open_questions(&self) -> Result<Vec<Question>, StoreError> {
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM questions WHERE answer IS NULL ORDER BY id"
        ))?;
        let rows = statement.query_map([], question)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The question `id`, when it still waits for an answer.
    pub fn open_question(&self, id: i64) -> Result<Option<Question>, StoreError> {
        Ok(self
            .connection
            .query_row(
                &format!("SELECT {COLUMNS} FROM questions WHERE id = ?1 AND answer IS NULL"),
                [id],
                question,
            )
            .optional()?)
    }

    /// Answers question `id`; `false` when it is unknown or already answered.
    pub fn answer(&self, id: i64, answer: &str, at: i64) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "UPDATE questions SET answer = ?2, answered_at = ?3 \
             WHERE id = ?1 AND answer IS NULL",
            params![id, answer, at],
        )?;
        Ok(changed == 1)
    }

    /// The answers `asker` has not read yet, oldest question first, marked
    /// read.
    pub fn take_answers(&self, asker: &Asker, at: i64) -> Result<Vec<Question>, StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let answers = {
            let mut statement = transaction.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM questions \
                 WHERE asked_by = ?1 AND harness = ?2 AND cwd = ?3 \
                 AND answer IS NOT NULL AND read_at IS NULL ORDER BY id"
            ))?;
            let rows =
                statement.query_map(params![asker.name, asker.harness, asker.cwd], question)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for answered in &answers {
            transaction.execute(
                "UPDATE questions SET read_at = ?2 WHERE id = ?1",
                params![answered.id, at],
            )?;
        }
        transaction.commit()?;
        Ok(answers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asker(name: &str) -> Asker {
        Asker {
            name: name.into(),
            harness: "codex".into(),
            cwd: "/work/api".into(),
        }
    }

    #[test]
    fn a_question_is_answered_once_and_its_answer_read_once() {
        let store = Store::open_in_memory().unwrap();
        let options = vec!["yes".to_owned(), "no".to_owned()];
        let id = store
            .ask(&asker("reviewer"), "Ship it?", &options, 1)
            .unwrap();
        let open = store.open_questions().unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].options, options);
        assert_eq!(store.take_answers(&asker("reviewer"), 2).unwrap().len(), 0);

        assert!(store.answer(id, "yes", 3).unwrap());
        assert!(!store.answer(id, "no", 4).unwrap(), "already answered");
        assert_eq!(store.open_questions().unwrap().len(), 0);
        assert!(store.open_question(id).unwrap().is_none());

        assert_eq!(store.take_answers(&asker("other"), 5).unwrap().len(), 0);
        let read = store.take_answers(&asker("reviewer"), 6).unwrap();
        assert_eq!(read[0].answer.as_deref(), Some("yes"));
        assert_eq!(store.take_answers(&asker("reviewer"), 7).unwrap().len(), 0);
    }
}
