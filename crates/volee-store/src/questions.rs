//! The questions agents ask the person, and their answers: those of `ask_human`,
//! which block, and those that ask for an opinion while the agent goes on
//! (ADR 0072).

use std::collections::HashMap;

use rusqlite::{OptionalExtension, Row, Transaction, TransactionBehavior, params};

use crate::error::StoreError;
use crate::letters::{NewLetter, StoredLetter};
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

/// How a question ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The person answered it.
    Answered,
    /// The person wrote to its agent, which was told so.
    Taken,
    /// The person set it aside: nothing was sent.
    SetAside,
    /// Its agent took it back.
    Withdrawn,
    /// Its agent asked again on the same subject.
    Replaced,
    /// Its mission was closed.
    MissionClosed,
}

impl Ended {
    const ALL: [Self; 6] = [
        Self::Answered,
        Self::Taken,
        Self::SetAside,
        Self::Withdrawn,
        Self::Replaced,
        Self::MissionClosed,
    ];

    fn word(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::Taken => "taken",
            Self::SetAside => "set-aside",
            Self::Withdrawn => "withdrawn",
            Self::Replaced => "replaced",
            Self::MissionClosed => "mission-closed",
        }
    }

    /// A word of a newer volee is an end all the same: nobody answers it.
    fn of(word: &str) -> Self {
        let known = Self::ALL.into_iter().find(|ended| ended.word() == word);
        known.unwrap_or(Self::Withdrawn)
    }
}

/// An opinion an agent asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewFeedback {
    /// Who asks.
    pub asker: Asker,
    /// The session that asks, when volee knows it: then two demands of that session
    /// are of the same agent, whatever its name and its directory.
    pub session_id: Option<String>,
    /// What it asks.
    pub text: String,
    /// The address or the file to look at.
    pub look: Option<String>,
    /// The answers it offers.
    pub options: Vec<String>,
    /// Its subject: asked again on the same one, it replaces it.
    pub about: Option<String>,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// An opinion that was asked for, ended or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feedback {
    /// Its number, among the questions.
    pub id: i64,
    /// What was asked.
    pub asked: NewFeedback,
    /// How it ended and when, once it did.
    pub ended: Option<(Ended, i64)>,
    /// The person's answer, when they gave one to it. Of one that is open: the
    /// answer that was lost on its way.
    pub answer: Option<String>,
}

/// An answer the asker had not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// What was asked, with its answer.
    pub to: Feedback,
    /// Whether it blocked: a question, not an opinion.
    pub blocks: bool,
}

/// What came of asking for an opinion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asking {
    /// It is stored.
    Stored {
        /// Its number.
        id: i64,
        /// The one on the same subject that it replaced.
        replaced: Option<i64>,
    },
    /// Its agent has as many open as it may: their subjects, oldest first.
    TooMany(Vec<Option<String>>),
}

/// Which of the `open` demands of one agent a new one on `about` replaces, or
/// the subjects of all of them when it may have no more than `most`.
fn seat(
    open: &[Feedback],
    about: Option<&str>,
    most: usize,
) -> Result<Option<i64>, Vec<Option<String>>> {
    let same = open.iter().find(|one| one.asked.about.as_deref() == about);
    match same {
        Some(same) => Ok(Some(same.id)),
        None if open.len() < most => Ok(None),
        None => Err(open.iter().map(|one| one.asked.about.clone()).collect()),
    }
}

const FEEDBACK: &str = "id, asked_by, harness, cwd, question, options, asked_at, answer, \
                        session_id, look, about, ended, ended_at";

/// The rows of one agent: its session, `?1`; or, when it is not known on one side
/// (an agent just started, or of another AI), the name, the harness and the
/// directory it says.
const SAME_AGENT: &str = "(session_id = ?1 OR (?1 IS NULL OR session_id IS NULL) \
                          AND asked_by = ?2 AND harness = ?3 AND cwd = ?4)";

fn feedback(row: &Row<'_>) -> rusqlite::Result<Feedback> {
    let Question {
        id,
        asker,
        question,
        options,
        asked_at,
        answer,
    } = question(row)?;
    let ended: Option<String> = row.get(11)?;
    let ended_at: Option<i64> = row.get(12)?;
    Ok(Feedback {
        id,
        asked: NewFeedback {
            asker,
            session_id: row.get(8)?,
            text: question,
            look: row.get(9)?,
            options,
            about: row.get(10)?,
            at: asked_at,
        },
        ended: ended.map(|word| (Ended::of(&word), ended_at.unwrap_or(asked_at))),
        answer,
    })
}

/// The open demands of an agent, oldest first.
fn open_of(
    connection: &rusqlite::Connection,
    asker: &Asker,
    session: Option<&str>,
) -> rusqlite::Result<Vec<Feedback>> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT {FEEDBACK} FROM questions \
         WHERE blocks = 0 AND ended IS NULL AND {SAME_AGENT} ORDER BY id"
    ))?;
    let rows = statement.query_map(
        params![session, asker.name, asker.harness, asker.cwd],
        feedback,
    )?;
    rows.collect()
}

/// Ends one demand, once: `false` when it is unknown or ended already.
fn end(
    connection: &rusqlite::Connection,
    id: i64,
    how: Ended,
    answer: Option<&str>,
    at: i64,
) -> rusqlite::Result<bool> {
    let changed = connection.execute(
        "UPDATE questions SET ended = ?2, ended_at = ?3, answer = ?4, \
         answered_at = CASE WHEN ?4 IS NULL THEN NULL ELSE ?3 END \
         WHERE id = ?1 AND blocks = 0 AND ended IS NULL",
        params![id, how.word(), at, answer],
    )?;
    Ok(changed == 1)
}

/// The message `letter` did not arrive: the demand it answers is open again, with
/// those words. Not once its agent asked again on the same subject: the person
/// answers the new one.
pub(crate) fn letter_lost(connection: &rusqlite::Connection, letter: i64) -> rusqlite::Result<()> {
    connection.execute(
        "UPDATE questions SET ended = NULL, ended_at = NULL, answered_at = NULL, \
         read_at = NULL WHERE letter = ?1 AND blocks = 0 AND ended = ?2 AND NOT EXISTS \
         (SELECT 1 FROM questions AS other WHERE other.blocks = 0 AND other.ended IS NULL \
         AND other.about IS questions.about AND other.session_id = questions.session_id)",
        params![letter, Ended::Answered.word()],
    )?;
    Ok(())
}

/// The person took the message `letter` back: the same, and nothing was lost.
pub(crate) fn letter_taken_back(
    connection: &rusqlite::Connection,
    letter: i64,
) -> rusqlite::Result<()> {
    letter_lost(connection, letter)?;
    connection.execute(
        "UPDATE questions SET letter = NULL WHERE letter = ?1",
        [letter],
    )?;
    Ok(())
}

/// The message `letter` arrived, late or not: the demand it answers, or is taken
/// for the answer of, ends when it is open.
pub(crate) fn letter_arrived(
    connection: &rusqlite::Connection,
    letter: i64,
    at: i64,
) -> rusqlite::Result<()> {
    connection.execute(
        "UPDATE questions SET ended = CASE WHEN answer IS NULL THEN ?3 ELSE ?2 END, \
         answered_at = CASE WHEN answer IS NULL THEN NULL ELSE ?4 END, \
         ended_at = ?4, read_at = ?4 WHERE letter = ?1 AND blocks = 0 AND ended IS NULL",
        params![letter, Ended::Answered.word(), Ended::Taken.word(), at],
    )?;
    Ok(())
}

/// The message `letter` of the person is for `session`: once it arrives, it is
/// taken for the answer to the last demand of that session. Not to an older one
/// when another message is on its way for the last.
pub(crate) fn letter_written(
    connection: &rusqlite::Connection,
    letter: i64,
    session: &str,
) -> rusqlite::Result<()> {
    connection.execute(
        &format!(
            "UPDATE questions SET letter = ?2, answer = NULL WHERE id = ({LAST_OF}) \
             AND NOT {ON_ITS_WAY}"
        ),
        params![session, letter],
    )?;
    Ok(())
}

/// The last open demand of the session `?1`.
const LAST_OF: &str = "SELECT max(id) FROM questions WHERE blocks = 0 AND ended IS NULL \
                       AND session_id = ?1";
/// Whether a message of the person about a demand is on its way.
const ON_ITS_WAY: &str = "EXISTS (SELECT 1 FROM letters WHERE letters.id = questions.letter \
                          AND letters.state IN ('waiting', 'sent'))";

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

    /// The questions that block and wait for an answer, oldest first.
    pub fn open_questions(&self) -> Result<Vec<Question>, StoreError> {
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM questions WHERE blocks = 1 AND ended IS NULL ORDER BY id"
        ))?;
        let rows = statement.query_map([], question)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The question `id`, when it blocks and still waits for an answer.
    pub fn open_question(&self, id: i64) -> Result<Option<Question>, StoreError> {
        Ok(self
            .connection
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM questions \
                     WHERE id = ?1 AND blocks = 1 AND ended IS NULL"
                ),
                [id],
                question,
            )
            .optional()?)
    }

    /// Answers question `id`, which blocks; `false` when it is unknown or already
    /// answered.
    pub fn answer(&self, id: i64, answer: &str, at: i64) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "UPDATE questions SET answer = ?2, answered_at = ?3, ended = 'answered', \
             ended_at = ?3 WHERE id = ?1 AND blocks = 1 AND ended IS NULL",
            params![id, answer, at],
        )?;
        Ok(changed == 1)
    }

    /// Stores a demand for an opinion, which ends the one of the same agent on the
    /// same subject. An agent has `most` open at a time.
    pub fn ask_feedback(&self, new: &NewFeedback, most: usize) -> Result<Asking, StoreError> {
        let options = serde_json::to_string(&new.options).map_err(StoreError::Serialize)?;
        // It reads, then writes: the lock first, or another writer in between
        // makes it fail.
        let transaction =
            Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)?;
        let open = open_of(&transaction, &new.asker, new.session_id.as_deref())?;
        let replaced = match seat(&open, new.about.as_deref(), most) {
            Ok(replaced) => replaced,
            Err(subjects) => return Ok(Asking::TooMany(subjects)),
        };
        if let Some(old) = replaced {
            end(&transaction, old, Ended::Replaced, None, new.at)?;
        }
        let id = transaction.query_row(
            "INSERT INTO questions (asked_by, harness, cwd, question, options, asked_at, \
             blocks, look, about, session_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8, ?9) RETURNING id",
            params![
                new.asker.name,
                new.asker.harness,
                new.asker.cwd,
                new.text,
                options,
                new.at,
                new.look,
                new.about,
                new.session_id
            ],
            |row| row.get(0),
        )?;
        transaction.commit()?;
        Ok(Asking::Stored { id, replaced })
    }

    /// The opinions asked for and still open, oldest first. Not one a message of the
    /// person is on its way for: that one is as good as answered, until it is lost.
    pub fn open_feedback(&self) -> Result<Vec<Feedback>, StoreError> {
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT {FEEDBACK} FROM questions WHERE blocks = 0 AND ended IS NULL \
             AND NOT {ON_ITS_WAY} ORDER BY id"
        ))?;
        let rows = statement.query_map([], feedback)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Those of one agent, oldest first: by its `session`, or by who it says it is
    /// when volee does not know it.
    pub fn open_feedback_of(
        &self,
        asker: &Asker,
        session: Option<&str>,
    ) -> Result<Vec<Feedback>, StoreError> {
        Ok(open_of(&self.connection, asker, session)?)
    }

    /// The opinion asked for as `id`, ended or not.
    pub fn feedback(&self, id: i64) -> Result<Option<Feedback>, StoreError> {
        Ok(self
            .connection
            .query_row(
                &format!("SELECT {FEEDBACK} FROM questions WHERE id = ?1 AND blocks = 0"),
                [id],
                feedback,
            )
            .optional()?)
    }

    /// The person's answer to the opinion asked for as `id`; `false` when it is
    /// unknown or ended.
    pub fn answer_feedback(&self, id: i64, answer: &str, at: i64) -> Result<bool, StoreError> {
        Ok(end(
            &self.connection,
            id,
            Ended::Answered,
            Some(answer),
            at,
        )?)
    }

    /// The same, handed over by `letter`: both are written, or none. Its agent
    /// reads it there, so [`Store::take_answers`] does not give it again.
    pub fn answer_feedback_by(
        &self,
        id: i64,
        answer: &str,
        letter: &NewLetter,
    ) -> Result<Option<StoredLetter>, StoreError> {
        let transaction =
            Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)?;
        if !end(&transaction, id, Ended::Answered, Some(answer), letter.at)? {
            return Ok(None);
        }
        let kept = crate::letters::put(&transaction, letter)?;
        transaction.execute(
            "UPDATE questions SET read_at = ?2, letter = ?3 WHERE id = ?1",
            params![id, letter.at, kept.id],
        )?;
        transaction.commit()?;
        Ok(Some(kept))
    }

    /// The open demand the message `letter` is taken for the answer of, and how many
    /// others its agent has open.
    pub fn taken_for(&self, letter: i64) -> Result<Option<(Feedback, usize)>, StoreError> {
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT {FEEDBACK} FROM questions \
             WHERE letter = ?1 AND blocks = 0 AND ended IS NULL AND answer IS NULL"
        ))?;
        let Some(one) = statement.query_row([letter], feedback).optional()? else {
            return Ok(None);
        };
        let others = self.others(&one)?;
        Ok(Some((one, others)))
    }

    /// The person spoke to `session` in its terminal: its last open demand ends with
    /// that. The demand, and how many others it has open.
    pub fn take_feedback(
        &self,
        session: &str,
        at: i64,
    ) -> Result<Option<(Feedback, usize)>, StoreError> {
        let open = self
            .connection
            .query_row(
                &format!("SELECT {FEEDBACK} FROM questions WHERE id = ({LAST_OF})"),
                [session],
                feedback,
            )
            .optional()?;
        let Some(one) = open else {
            return Ok(None);
        };
        if !end(&self.connection, one.id, Ended::Taken, None, at)? {
            return Ok(None);
        }
        let others = self.others(&one)?;
        Ok(Some((one, others)))
    }

    /// The mission of the agents of `sessions` is closed: what they asked for ends.
    /// How many were open.
    pub fn close_feedback_of(&self, sessions: &[String], at: i64) -> Result<usize, StoreError> {
        let mut closed = 0;
        for session in sessions {
            closed += self.connection.execute(
                "UPDATE questions SET ended = ?2, ended_at = ?3, answer = NULL \
                 WHERE session_id = ?1 AND blocks = 0 AND ended IS NULL",
                params![session, Ended::MissionClosed.word(), at],
            )?;
        }
        Ok(closed)
    }

    /// How many open demands the agent of `one` has beside it.
    fn others(&self, one: &Feedback) -> Result<usize, StoreError> {
        let session = one.asked.session_id.as_deref();
        let open = open_of(&self.connection, &one.asked.asker, session)?;
        Ok(open.iter().filter(|other| other.id != one.id).count())
    }

    /// When each session last asked for an opinion, ended or not.
    pub fn opinions_asked_at(&self) -> Result<HashMap<String, i64>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT session_id, max(asked_at) FROM questions \
             WHERE blocks = 0 AND session_id IS NOT NULL GROUP BY session_id",
        )?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Why the last message of the person to the opinion asked for as `id` did not
    /// arrive, and when that was known; `None` when none was lost.
    pub fn opinion_lost(&self, id: i64) -> Result<Option<(String, i64)>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT coalesce(why, ''), coalesce(settled_at, created_at) FROM letters \
             WHERE id = (SELECT letter FROM questions WHERE id = ?1) \
             AND state = 'not-arrived'",
        )?;
        Ok(statement
            .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?)
    }

    /// Ends the opinion asked for as `id` with no answer to read; `false` when it is
    /// unknown or ended.
    pub fn end_feedback(&self, id: i64, how: Ended, at: i64) -> Result<bool, StoreError> {
        Ok(end(&self.connection, id, how, None, at)?)
    }

    /// The answers `asker` has not read yet, oldest question first, marked
    /// read: the questions that block, and the opinions.
    pub fn take_answers(&self, asker: &Asker, at: i64) -> Result<Vec<Answer>, StoreError> {
        let transaction =
            Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)?;
        let answers = {
            let mut statement = transaction.prepare_cached(&format!(
                "SELECT {FEEDBACK}, blocks FROM questions \
                 WHERE asked_by = ?1 AND harness = ?2 AND cwd = ?3 \
                 AND answer IS NOT NULL AND ended IS NOT NULL AND read_at IS NULL ORDER BY id"
            ))?;
            let rows =
                statement.query_map(params![asker.name, asker.harness, asker.cwd], |row| {
                    Ok(Answer {
                        to: feedback(row)?,
                        blocks: row.get(13)?,
                    })
                })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for answered in &answers {
            transaction.execute(
                "UPDATE questions SET read_at = ?2 WHERE id = ?1",
                params![answered.to.id, at],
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
        assert_eq!(read[0].to.answer.as_deref(), Some("yes"));
        assert_eq!(store.take_answers(&asker("reviewer"), 7).unwrap().len(), 0);
    }

    fn opinion(name: &str, session: Option<&str>, about: Option<&str>, at: i64) -> NewFeedback {
        NewFeedback {
            asker: asker(name),
            session_id: session.map(str::to_owned),
            text: format!("Do you like it? ({at})"),
            look: Some("https://example.org/home".to_owned()),
            options: vec!["Keep it".to_owned(), "Too busy".to_owned()],
            about: about.map(str::to_owned),
            at,
        }
    }

    fn asked(store: &Store, new: &NewFeedback) -> i64 {
        match store.ask_feedback(new, 3).unwrap() {
            Asking::Stored { id, .. } => id,
            Asking::TooMany(open) => panic!("too many: {open:?}"),
        }
    }

    #[test]
    fn an_opinion_is_kept_whole_and_is_none_of_the_questions_that_block() {
        let store = Store::open_in_memory().unwrap();
        let new = opinion("lead", Some("s1"), Some("home-page"), 1);
        let id = asked(&store, &new);

        assert_eq!(store.open_questions().unwrap(), []);
        assert!(store.open_question(id).unwrap().is_none());
        assert!(
            !store.answer(id, "yes", 2).unwrap(),
            "not the way of a question"
        );
        let open = store.open_feedback().unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!((open[0].id, &open[0].asked), (id, &new));
        assert_eq!((open[0].ended, open[0].answer.as_deref()), (None, None));

        let question = store
            .ask(&asker("lead"), "Ship it?", &["yes".into(), "no".into()], 3)
            .unwrap();
        assert_eq!(store.open_questions().unwrap()[0].id, question);
        assert_eq!(store.open_feedback().unwrap().len(), 1, "and the reverse");
        assert!(store.feedback(question).unwrap().is_none());
        assert!(!store.end_feedback(question, Ended::Withdrawn, 4).unwrap());
        assert!(!store.answer_feedback(question, "yes", 4).unwrap());
    }

    #[test]
    fn a_seat_is_the_one_of_the_same_subject_or_a_free_one() {
        let store = Store::open_in_memory().unwrap();
        for (at, about) in [(1, Some("a")), (2, None)] {
            asked(&store, &opinion("lead", Some("s1"), about, at));
        }
        let open = store.open_feedback().unwrap();
        assert_eq!(seat(&open, Some("a"), 2), Ok(Some(open[0].id)));
        assert_eq!(
            seat(&open, None, 2),
            Ok(Some(open[1].id)),
            "no subject is one"
        );
        assert_eq!(seat(&open, Some("b"), 3), Ok(None));
        assert_eq!(
            seat(&open, Some("b"), 2),
            Err(vec![Some("a".to_owned()), None])
        );
        assert_eq!(seat(&[], None, 3), Ok(None));
    }

    fn by_letter(nonce: &str, at: i64) -> NewLetter {
        NewLetter {
            key: format!("k-{nonce}"),
            session_id: "s1".to_owned(),
            name: "lead".to_owned(),
            sender: None,
            text: "Keep it, then what was asked".to_owned(),
            nonce: nonce.to_owned(),
            at,
        }
    }

    #[test]
    fn an_answer_goes_by_one_way_only() {
        let store = Store::open_in_memory().unwrap();
        let lead = asker("lead");
        let id = asked(&store, &opinion("lead", Some("s1"), None, 1));
        let kept = store
            .answer_feedback_by(id, "Keep it", &by_letter("n1", 2))
            .unwrap();
        assert_eq!(kept.unwrap().text, "Keep it, then what was asked");
        assert_eq!(store.take_answers(&lead, 3).unwrap(), []);
        // Too late, nothing more is written.
        let again = store.answer_feedback_by(id, "No", &by_letter("n2", 4));
        assert_eq!(again.unwrap(), None);
        assert_eq!(store.letters(None, 10).unwrap().len(), 1);
        // The other way writes no message.
        let id = asked(&store, &opinion("lead", None, None, 5));
        assert!(store.answer_feedback(id, "Keep it", 6).unwrap());
        assert_eq!(store.take_answers(&lead, 7).unwrap().len(), 1);
        assert_eq!(store.letters(None, 10).unwrap().len(), 1);
    }

    #[test]
    fn an_answer_that_is_lost_opens_the_demand_again_with_its_words() {
        let store = Store::open_in_memory().unwrap();
        let id = asked(&store, &opinion("lead", Some("s1"), Some("a"), 1));
        let open = |store: &Store| store.open_feedback().unwrap();
        let answer = |nonce: &str, at: i64| {
            let kept = store.answer_feedback_by(id, "Keep it", &by_letter(nonce, at));
            kept.unwrap().unwrap().id
        };
        let letter = answer("n1", 2);
        assert_eq!(open(&store), []);
        assert!(store.claim_letter(letter, "s1", 3).unwrap());
        assert!(store.letter_lost(letter, "s1", "it ended", 4).unwrap());
        assert_eq!(open(&store)[0].answer.as_deref(), Some("Keep it"));
        assert_eq!(
            store.opinion_lost(id).unwrap(),
            Some(("it ended".to_owned(), 4))
        );
        assert_eq!(store.opinion_lost(id + 1).unwrap(), None);
        // What was lost is no answer to read.
        assert_eq!(store.take_answers(&asker("lead"), 5).unwrap(), []);
        // It had arrived after all.
        assert!(store.letter_arrived(letter, "hook", 6).unwrap());
        assert_eq!(open(&store), []);
        assert_eq!(store.take_answers(&asker("lead"), 7).unwrap(), []);
    }

    #[test]
    fn a_word_of_the_person_is_taken_for_the_last_demand_once_it_arrives() {
        let store = Store::open_in_memory().unwrap();
        let first = asked(&store, &opinion("lead", Some("s1"), Some("a"), 1));
        let last = asked(&store, &opinion("lead", Some("s1"), Some("b"), 2));
        asked(&store, &opinion("api", Some("s2"), None, 3));
        let shown = |store: &Store| -> Vec<i64> {
            let open = store.open_feedback_of(&asker("lead"), Some("s1")).unwrap();
            let there = store.open_feedback().unwrap();
            let there = |id: &i64| there.iter().any(|one| one.id == *id);
            open.iter().map(|one| one.id).filter(there).collect()
        };
        let write = |nonce: &str, at: i64| {
            let kept = store.put_letter_of_the_person(&by_letter(nonce, at));
            kept.unwrap().id
        };
        let letter = write("n1", 4);
        assert_eq!(shown(&store), [first], "one is on its way");
        let (one, others) = store.taken_for(letter).unwrap().unwrap();
        assert_eq!((one.id, others), (last, 1));
        // Another one, before that: about the same thing.
        let more = write("n2", 5);
        assert_eq!(store.taken_for(more).unwrap(), None);
        // Lost, it is asked for again, and the next one is taken for it.
        assert!(store.letter_lost(letter, "s1", "it ended", 6).unwrap());
        assert_eq!(shown(&store), [first, last]);
        assert!(store.opinion_lost(last).unwrap().is_some());
        let next = write("n3", 7);
        assert_eq!(shown(&store), [first]);
        assert!(store.claim_letter(next, "s1", 8).unwrap());
        assert!(store.letter_arrived(next, "hook", 9).unwrap());
        let ended = store.feedback(last).unwrap().unwrap();
        assert_eq!((ended.ended, ended.answer), (Some((Ended::Taken, 9)), None));
        assert_eq!(shown(&store), [first], "one at a time");
        // One that is taken back takes nothing.
        let back = write("n4", 10);
        assert!(store.take_letter_back(back).unwrap());
        assert_eq!(shown(&store), [first]);
        assert_eq!(store.opinion_lost(first).unwrap(), None);
    }

    #[test]
    fn what_was_asked_goes_with_the_agent_into_its_next_session() {
        let store = Store::open_in_memory().unwrap();
        let old = asked(&store, &opinion("lead", Some("s1"), Some("a"), 1));
        assert!(store.keeps_for("s1").unwrap());
        let letter = store.put_letter_of_the_person(&by_letter("n1", 2)).unwrap();
        store.go_on("s1", "s2", "clear", 3).unwrap();
        assert!(!store.keeps_for("s1").unwrap());
        // Its message went with it, and still ends it once it arrives.
        assert_eq!(store.taken_for(letter.id).unwrap().unwrap().0.id, old);
        assert!(store.take_letter_back(letter.id).unwrap());
        // There it replaces it, or takes it back.
        let new = asked(&store, &opinion("other name", Some("s2"), Some("a"), 4));
        let ended = store.feedback(old).unwrap().unwrap().ended;
        assert_eq!(ended, Some((Ended::Replaced, 4)));
        let open = store.open_feedback_of(&asker("lead"), Some("s2")).unwrap();
        assert_eq!(open.iter().map(|one| one.id).collect::<Vec<_>>(), [new]);
    }

    #[test]
    fn what_was_asked_ends_with_the_mission_of_its_agents_only() {
        let store = Store::open_in_memory().unwrap();
        let of = |session: &str| asked(&store, &opinion(session, Some(session), None, 1));
        let (first, other) = (of("s1"), of("s2"));
        let sessions = ["s1".to_owned(), "s3".to_owned()];
        assert_eq!(store.close_feedback_of(&sessions, 2).unwrap(), 1);
        assert_eq!(store.close_feedback_of(&sessions, 3).unwrap(), 0);
        let ended = |id: i64| store.feedback(id).unwrap().unwrap().ended;
        assert_eq!(ended(first), Some((Ended::MissionClosed, 2)));
        assert_eq!(ended(other), None);
    }

    #[test]
    fn a_word_in_the_terminal_takes_the_last_demand_of_that_session() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.take_feedback("s1", 1).unwrap(), None);
        for (about, at) in [("a", 2), ("b", 3)] {
            asked(&store, &opinion("lead", Some("s1"), Some(about), at));
        }
        let take = |at: i64| {
            let taken = store.take_feedback("s1", at).unwrap();
            taken.map(|(one, others)| (one.asked.about.unwrap(), others))
        };
        assert_eq!(take(4), Some(("b".to_owned(), 1)));
        assert_eq!(take(5), Some(("a".to_owned(), 0)));
        assert_eq!(take(6), None);
        assert_eq!(store.take_answers(&asker("lead"), 7).unwrap(), []);
        assert_eq!(
            store.opinions_asked_at().unwrap(),
            [("s1".to_owned(), 3)].into()
        );
    }

    #[test]
    fn an_answer_taken_back_opens_the_demand_again_unless_it_was_asked_anew() {
        let store = Store::open_in_memory().unwrap();
        for (anew, shown) in [(false, "a"), (true, "b")] {
            let id = asked(&store, &opinion("lead", Some("s1"), Some(shown), 1));
            let kept = store.answer_feedback_by(id, "Keep it", &by_letter(shown, 2));
            let new = anew.then(|| asked(&store, &opinion("lead", Some("s1"), Some(shown), 3)));
            assert!(store.take_letter_back(kept.unwrap().unwrap().id).unwrap());
            let open = store.open_feedback().unwrap();
            let mut same = open.iter();
            let same = same.find(|one| one.asked.about.as_deref() == Some(shown));
            assert_eq!(same.unwrap().id, new.unwrap_or(id));
            assert_eq!(store.opinion_lost(id).unwrap(), None);
        }
    }

    #[test]
    fn the_same_subject_replaces_and_the_old_one_takes_no_answer() {
        let store = Store::open_in_memory().unwrap();
        let old = asked(&store, &opinion("lead", Some("s1"), Some("home"), 1));
        let again = opinion("lead", Some("s1"), Some("home"), 2);
        let done = store.ask_feedback(&again, 3).unwrap();
        let Asking::Stored { id, replaced } = done else {
            panic!("{done:?}");
        };
        assert_eq!(replaced, Some(old));
        assert_eq!(store.open_feedback().unwrap().len(), 1);
        let old_one = store.feedback(old).unwrap().unwrap();
        assert_eq!(old_one.ended, Some((Ended::Replaced, 2)));
        assert!(!store.answer_feedback(old, "Keep it", 3).unwrap());
        assert!(store.answer_feedback(id, "Keep it", 3).unwrap());
    }

    #[test]
    fn the_fourth_subject_is_refused_and_changes_nothing() {
        let store = Store::open_in_memory().unwrap();
        for (at, about) in [(1, "a"), (2, "b"), (3, "c")] {
            asked(&store, &opinion("lead", Some("s1"), Some(about), at));
        }
        let fourth = opinion("lead", Some("s1"), Some("d"), 4);
        let names = ["a", "b", "c"].map(|name| Some(name.to_owned())).to_vec();
        assert_eq!(
            store.ask_feedback(&fourth, 3).unwrap(),
            Asking::TooMany(names)
        );
        assert_eq!(store.open_feedback().unwrap().len(), 3);
        // Full, it still asks again on a subject it has; and one that ended
        // leaves its place.
        asked(&store, &opinion("lead", Some("s1"), Some("b"), 5));
        let first = store.open_feedback().unwrap()[0].id;
        assert!(store.end_feedback(first, Ended::SetAside, 6).unwrap());
        asked(&store, &fourth);
        assert_eq!(store.open_feedback().unwrap().len(), 3);
    }

    #[test]
    fn an_agent_is_its_session_or_who_it_says_it_is() {
        let store = Store::open_in_memory().unwrap();
        asked(&store, &opinion("lead", Some("s1"), Some("a"), 1));
        // The same name in another session is another one.
        asked(&store, &opinion("lead", Some("s2"), Some("a"), 2));
        asked(&store, &opinion("other", None, Some("a"), 3));
        assert_eq!(store.open_feedback().unwrap().len(), 3);
        // Another name in the same session is the same one.
        asked(&store, &opinion("renamed", Some("s1"), Some("a"), 4));
        assert_eq!(store.open_feedback().unwrap().len(), 3);
        let of = |name: &str, session: Option<&str>| {
            let open = store.open_feedback_of(&asker(name), session).unwrap();
            open.iter().map(|one| one.asked.at).collect::<Vec<_>>()
        };
        assert_eq!(of("anything", Some("s1")), [4]);
        assert_eq!(of("other", None), [3]);
        assert_eq!(of("nobody", None), Vec::<i64>::new());
        // The session is known on one side only: what it says tells.
        assert_eq!(of("other", Some("s3")), [3]);
        assert_eq!(of("lead", None), [2]);
        asked(&store, &opinion("other", Some("s3"), Some("a"), 5));
        assert_eq!(store.open_feedback().unwrap().len(), 3);
    }

    #[test]
    fn an_opinion_ends_once_and_says_how() {
        for how in Ended::ALL {
            let store = Store::open_in_memory().unwrap();
            let id = asked(&store, &opinion("lead", Some("s1"), None, 1));
            assert!(store.end_feedback(id, how, 2).unwrap(), "{how:?}");
            for later in Ended::ALL {
                assert!(!store.end_feedback(id, later, 3).unwrap(), "{how:?}");
            }
            assert!(!store.answer_feedback(id, "late", 3).unwrap());
            let ended = store.feedback(id).unwrap().unwrap();
            assert_eq!((ended.ended, ended.answer), (Some((how, 2)), None));
            assert_eq!(store.open_feedback().unwrap(), []);
            assert!(!store.end_feedback(id + 1, how, 2).unwrap(), "unknown");
        }
    }

    #[test]
    fn only_what_the_person_answered_is_read_and_it_is_told_from_a_question() {
        let store = Store::open_in_memory().unwrap();
        let liked = asked(&store, &opinion("lead", None, Some("a"), 1));
        let aside = asked(&store, &opinion("lead", None, Some("b"), 2));
        let yes_no = ["yes".to_owned(), "no".to_owned()];
        let question = store.ask(&asker("lead"), "Ship it?", &yes_no, 3).unwrap();
        assert!(store.answer_feedback(liked, "Keep it", 4).unwrap());
        assert!(store.end_feedback(aside, Ended::SetAside, 5).unwrap());
        assert!(store.answer(question, "no", 6).unwrap());

        let read = store.take_answers(&asker("lead"), 7).unwrap();
        let said: Vec<_> = read
            .iter()
            .map(|one| (one.to.id, one.blocks, one.to.answer.as_deref()))
            .collect();
        assert_eq!(
            said,
            [
                (liked, false, Some("Keep it")),
                (question, true, Some("no"))
            ]
        );
        assert_eq!(
            read[0].to.asked.look.as_deref(),
            Some("https://example.org/home")
        );
        assert_eq!(store.take_answers(&asker("lead"), 8).unwrap(), []);
    }
}
