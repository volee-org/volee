//! The messages written in volee for an agent (ADR 0051), and how far each one
//! got. A message leaves [`LetterState::Waiting`] once, before anything is
//! handed to the session: a daemon that dies at any point never hands it over
//! a second time.

use rusqlite::{OptionalExtension, Row, params};

use crate::error::StoreError;
use crate::store::Store;

/// Where a message is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LetterState {
    /// volee holds it: nothing was handed to the session.
    Waiting,
    /// It was handed to the session, or was about to be; nothing proves that
    /// the agent has it.
    Sent,
    /// The agent has it, and something proves it.
    Arrived,
    /// The agent does not have it.
    NotArrived,
}

impl LetterState {
    fn of(word: &str) -> Self {
        match word {
            "waiting" => Self::Waiting,
            "arrived" => Self::Arrived,
            "not-arrived" => Self::NotArrived,
            _ => Self::Sent,
        }
    }
}

/// A message to store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewLetter {
    /// What the client calls it: the same key is the same message.
    pub key: String,
    /// The session it is for.
    pub session_id: String,
    /// The name that session had.
    pub name: String,
    /// The agent that wrote it: its session and its name. None: the person.
    pub sender: Option<(String, String)>,
    /// The words.
    pub text: String,
    /// What it is recognised by once it arrives.
    pub nonce: String,
    /// When it was written, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// A stored message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredLetter {
    /// Its number.
    pub id: i64,
    /// The session it is for.
    pub session_id: String,
    /// The name that session had.
    pub name: String,
    /// The agent that wrote it: its session and its name. None: the person.
    pub sender: Option<(String, String)>,
    /// The words.
    pub text: String,
    /// What it is recognised by once it arrives.
    pub nonce: String,
    /// Where it is.
    pub state: LetterState,
    /// When it was written.
    pub created_at: i64,
    /// When it was handed over.
    pub sent_at: Option<i64>,
    /// When it arrived, or was known not to.
    pub settled_at: Option<i64>,
    /// How it went, or what proves that it arrived.
    pub via: Option<String>,
    /// Why it waits, or did not arrive.
    pub why: Option<String>,
}

const COLUMNS: &str = "id, session_id, name, sender, sender_name, text, nonce, state, \
                       created_at, sent_at, settled_at, via, why";

fn letter(row: &Row<'_>) -> rusqlite::Result<StoredLetter> {
    let sender: Option<String> = row.get(3)?;
    let sender_name: Option<String> = row.get(4)?;
    let state: String = row.get(7)?;
    Ok(StoredLetter {
        id: row.get(0)?,
        session_id: row.get(1)?,
        name: row.get(2)?,
        sender: sender.map(|id| {
            let name = sender_name.unwrap_or_else(|| id.clone());
            (id, name)
        }),
        text: row.get(5)?,
        nonce: row.get(6)?,
        state: LetterState::of(&state),
        created_at: row.get(8)?,
        sent_at: row.get(9)?,
        settled_at: row.get(10)?,
        via: row.get(11)?,
        why: row.get(12)?,
    })
}

/// Stores a message, or finds the one that has its key already.
pub(crate) fn put(
    connection: &rusqlite::Connection,
    new: &NewLetter,
) -> rusqlite::Result<StoredLetter> {
    let (sender, sender_name) = new.sender.clone().unzip();
    connection.execute(
        "INSERT INTO letters (key, session_id, name, sender, sender_name, text, nonce, \
             state, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'waiting', ?8) \
             ON CONFLICT (key) DO NOTHING",
        params![
            new.key,
            new.session_id,
            new.name,
            sender,
            sender_name,
            new.text,
            new.nonce,
            new.at
        ],
    )?;
    connection.query_row(
        &format!("SELECT {COLUMNS} FROM letters WHERE key = ?1"),
        [&new.key],
        letter,
    )
}

impl Store {
    /// Stores a message, or finds the one that has its key already.
    pub fn put_letter(&self, new: &NewLetter) -> Result<StoredLetter, StoreError> {
        Ok(put(&self.connection, new)?)
    }

    /// The same for words of the person that answer nothing else: they are taken for
    /// what they think of the last thing its agent asked them about (ADR 0072).
    pub fn put_letter_of_the_person(&self, new: &NewLetter) -> Result<StoredLetter, StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let kept = put(&transaction, new)?;
        if kept.nonce == new.nonce {
            crate::questions::letter_written(&transaction, kept.id, &kept.session_id)?;
        }
        transaction.commit()?;
        Ok(kept)
    }

    /// The message `id`.
    pub fn letter(&self, id: i64) -> Result<Option<StoredLetter>, StoreError> {
        Ok(self
            .connection
            .query_row(
                &format!("SELECT {COLUMNS} FROM letters WHERE id = ?1"),
                [id],
                letter,
            )
            .optional()?)
    }

    /// The message left with `key`.
    pub fn letter_of(&self, key: &str) -> Result<Option<StoredLetter>, StoreError> {
        Ok(self
            .connection
            .query_row(
                &format!("SELECT {COLUMNS} FROM letters WHERE key = ?1"),
                [key],
                letter,
            )
            .optional()?)
    }

    /// The messages that may still move, the oldest first: those that wait,
    /// those handed over without a proof, and those given up after `since`,
    /// which a late proof can still save.
    pub fn open_letters(&self, since: i64) -> Result<Vec<StoredLetter>, StoreError> {
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM letters WHERE state IN ('waiting', 'sent') \
             OR (state = 'not-arrived' AND sent_at >= ?1) ORDER BY id"
        ))?;
        let rows = statement.query_map([since], letter)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The newest messages, the newest first; `session_id` keeps those for one
    /// session.
    pub fn letters(
        &self,
        session_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<StoredLetter>, StoreError> {
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM letters WHERE ?1 IS NULL OR session_id = ?1 \
             ORDER BY id DESC LIMIT ?2"
        ))?;
        let rows = statement.query_map(params![session_id, limit], letter)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The newest message of each session, among those written after `since`.
    pub fn newest_letters(&self, since: i64) -> Result<Vec<StoredLetter>, StoreError> {
        let mut statement = self.connection.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM letters WHERE id IN \
             (SELECT max(id) FROM letters WHERE created_at >= ?1 GROUP BY session_id)"
        ))?;
        let rows = statement.query_map([since], letter)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Takes the message to hand it over to `session`: true for one caller
    /// only, once. False when it is for another session since: the agent went
    /// on there.
    pub fn claim_letter(&self, id: i64, session: &str, at: i64) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "UPDATE letters SET state = 'sent', sent_at = ?2, why = NULL \
             WHERE id = ?1 AND session_id = ?3 AND state = 'waiting'",
            params![id, at, session],
        )?;
        Ok(changed == 1)
    }

    /// Says why a message that is not settled is where it is, and how it was
    /// handed over. Whether that changed something.
    pub fn explain_letter(
        &self,
        id: i64,
        via: Option<&str>,
        why: Option<&str>,
    ) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "UPDATE letters SET via = coalesce(?2, via), why = ?3 WHERE id = ?1 \
             AND state IN ('waiting', 'sent') \
             AND (why IS NOT ?3 OR (?2 IS NOT NULL AND via IS NOT ?2))",
            params![id, via, why],
        )?;
        Ok(changed == 1)
    }

    /// The agent has the message: `via` is the proof. Never for one that was
    /// not handed over.
    pub fn letter_arrived(&self, id: i64, via: &str, at: i64) -> Result<bool, StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let changed = transaction.execute(
            "UPDATE letters SET state = 'arrived', via = ?2, why = NULL, settled_at = ?3 \
             WHERE id = ?1 AND state IN ('sent', 'not-arrived') AND sent_at IS NOT NULL",
            params![id, via, at],
        )?;
        if changed == 1 {
            crate::questions::letter_arrived(&transaction, id, at)?;
        }
        transaction.commit()?;
        Ok(changed == 1)
    }

    /// The message did not arrive in `session`. Nothing is said of one that is
    /// for another session since: the agent went on there, with it. An opinion it
    /// answered is open again.
    pub fn letter_lost(
        &self,
        id: i64,
        session: &str,
        why: &str,
        at: i64,
    ) -> Result<bool, StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let changed = transaction.execute(
            "UPDATE letters SET state = 'not-arrived', why = ?2, settled_at = ?3 \
             WHERE id = ?1 AND session_id = ?4 AND state IN ('waiting', 'sent')",
            params![id, why, at, session],
        )?;
        if changed == 1 {
            crate::questions::letter_lost(&transaction, id)?;
        }
        transaction.commit()?;
        Ok(changed == 1)
    }

    /// Takes back a message that was not handed over yet. An opinion it answered
    /// is open again.
    pub fn take_letter_back(&self, id: i64) -> Result<bool, StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let changed = transaction.execute(
            "DELETE FROM letters WHERE id = ?1 AND state = 'waiting'",
            [id],
        )?;
        if changed == 1 {
            crate::questions::letter_taken_back(&transaction, id)?;
        }
        transaction.commit()?;
        Ok(changed == 1)
    }

    /// The messages of the person stored under `nonce`: the session each was
    /// for, and its words. What proves that a request an agent received as
    /// relayed by volee is theirs (ADR 0051). Whatever became of them: one
    /// that still waits was written by the person all the same.
    pub fn letters_of_the_person_signed(
        &self,
        nonce: &str,
    ) -> Result<Vec<(String, String)>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT session_id, text FROM letters WHERE nonce = ?1 AND sender IS NULL",
        )?;
        let rows = statement.query_map([nonce], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Whether a prompt with `nonce` was submitted in `session_id` at `since`
    /// or later: Claude Code's `UserPromptSubmit` hook holds the prompt.
    pub fn prompt_seen(
        &self,
        session_id: &str,
        nonce: &str,
        since: i64,
    ) -> Result<bool, StoreError> {
        Ok(self
            .connection
            .prepare_cached(
                "SELECT 1 FROM hook_events WHERE session_id = ?1 AND event = 'UserPromptSubmit' \
                 AND received_at >= ?2 AND instr(payload, ?3) LIMIT 1",
            )?
            .exists(params![session_id, since, nonce])?)
    }

    /// Erases the settled messages written before `before`.
    pub fn forget_letters(&self, before: i64) -> Result<usize, StoreError> {
        Ok(self.connection.execute(
            "DELETE FROM letters WHERE created_at < ?1 AND state IN ('arrived', 'not-arrived')",
            [before],
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::NewHookEvent;

    fn new(key: &str, session: &str, at: i64) -> NewLetter {
        NewLetter {
            key: key.to_owned(),
            session_id: session.to_owned(),
            name: "api".to_owned(),
            sender: None,
            text: "Do it.".to_owned(),
            nonce: format!("n-{key}"),
            at,
        }
    }

    #[test]
    fn the_messages_of_the_person_are_found_by_what_signs_them() {
        let store = Store::open_in_memory().unwrap();
        store.put_letter(&new("a", "s1", 1)).unwrap();
        let mut by_an_agent = new("b", "s1", 2);
        by_an_agent.sender = Some(("s9".to_owned(), "lead".to_owned()));
        store.put_letter(&by_an_agent).unwrap();
        let found = store.letters_of_the_person_signed("n-a").unwrap();
        assert_eq!(found, [("s1".to_owned(), "Do it.".to_owned())]);
        // What an agent wrote is never the person's, and an id nobody has.
        assert_eq!(store.letters_of_the_person_signed("n-b").unwrap(), []);
        assert_eq!(store.letters_of_the_person_signed("n-z").unwrap(), []);
    }

    #[test]
    fn the_same_key_is_the_same_message() {
        let store = Store::open_in_memory().unwrap();
        let first = store.put_letter(&new("a", "s1", 1)).unwrap();
        let mut again = new("a", "s1", 9);
        again.text = "Something else.".to_owned();
        assert_eq!(store.put_letter(&again).unwrap(), first);
        assert_eq!(store.letters(None, 10).unwrap().len(), 1);
        assert_eq!(first.state, LetterState::Waiting);
        let mut agent = new("b", "s1", 2);
        agent.sender = Some(("s9".to_owned(), "boss".to_owned()));
        assert_eq!(store.put_letter(&agent).unwrap().sender, agent.sender);
    }

    #[test]
    fn a_message_is_taken_to_be_handed_over_once_even_by_another_daemon() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("volee.db");
        let store = Store::open(&path).unwrap();
        let id = store.put_letter(&new("a", "s1", 1)).unwrap().id;
        assert!(store.claim_letter(id, "s1", 2).unwrap());
        // The daemon died here.
        drop(store);
        let store = Store::open(&path).unwrap();
        assert!(!store.claim_letter(id, "s1", 3).unwrap());
        let open = store.open_letters(0).unwrap();
        assert_eq!(open[0].state, LetterState::Sent);
        assert_eq!(open[0].sent_at, Some(2));
        assert!(!store.take_letter_back(id).unwrap());
    }

    #[test]
    fn only_what_was_handed_over_can_arrive_even_late() {
        let store = Store::open_in_memory().unwrap();
        let id = store.put_letter(&new("a", "s1", 1)).unwrap().id;
        assert!(!store.letter_arrived(id, "hook", 2).unwrap());
        assert!(store.explain_letter(id, None, Some("it asks")).unwrap());
        assert!(!store.explain_letter(id, None, Some("it asks")).unwrap());
        store.claim_letter(id, "s1", 3).unwrap();
        assert!(store.explain_letter(id, Some("its socket"), None).unwrap());
        assert!(store.letter_lost(id, "s1", "it ended", 4).unwrap());
        assert_eq!(store.open_letters(3).unwrap().len(), 1);
        assert_eq!(store.open_letters(4).unwrap(), []);
        assert!(store.letter_arrived(id, "hook", 5).unwrap());
        let now = store.letter(id).unwrap().unwrap();
        assert_eq!((now.state, now.why), (LetterState::Arrived, None));
        // Settled for good.
        assert!(!store.letter_lost(id, "s1", "no", 6).unwrap());
    }

    #[test]
    fn a_message_never_handed_over_is_not_looked_for_again() {
        let store = Store::open_in_memory().unwrap();
        let id = store.put_letter(&new("a", "s1", 1)).unwrap().id;
        store
            .letter_lost(id, "s1", "its mission is closed", 2)
            .unwrap();
        assert_eq!(store.open_letters(0).unwrap(), []);
        assert!(!store.claim_letter(id, "s1", 3).unwrap());
    }

    #[test]
    fn the_newest_of_each_session_is_shown_and_old_ones_go_once_settled() {
        let store = Store::open_in_memory().unwrap();
        for (key, session, at) in [("a", "s1", 1), ("b", "s1", 2), ("c", "s2", 3)] {
            store.put_letter(&new(key, session, at)).unwrap();
        }
        let mut newest: Vec<i64> = store
            .newest_letters(0)
            .unwrap()
            .iter()
            .map(|l| l.created_at)
            .collect();
        newest.sort_unstable();
        assert_eq!(newest, [2, 3]);
        assert_eq!(store.letters(Some("s1"), 1).unwrap()[0].created_at, 2);
        store.letter_lost(1, "s1", "no", 5).unwrap();
        assert_eq!(store.forget_letters(3).unwrap(), 1);
        assert_eq!(store.letters(None, 10).unwrap().len(), 2);
        assert!(store.take_letter_back(2).unwrap());
    }

    #[test]
    fn the_prompt_hook_of_that_session_is_the_proof() {
        let store = Store::open_in_memory().unwrap();
        let add = |event: &str, session: &str, at: i64| {
            store
                .append_hook_event(&NewHookEvent {
                    received_at: at,
                    event: event.to_owned(),
                    session_id: Some(session.to_owned()),
                    cwd: None,
                    payload: r#"{"prompt":"Do it. (volee message n-a)"}"#.to_owned(),
                })
                .unwrap();
        };
        add("PreToolUse", "s1", 10);
        add("UserPromptSubmit", "s2", 10);
        add("UserPromptSubmit", "s1", 4);
        assert!(!store.prompt_seen("s1", "n-a", 5).unwrap());
        store
            .append_hook_event(&NewHookEvent {
                received_at: 11,
                event: "UserPromptSubmit".to_owned(),
                session_id: Some("s1".to_owned()),
                cwd: None,
                payload: r#"{"prompt":"Do it. (volee message n-a)"}"#.to_owned(),
            })
            .unwrap();
        assert!(store.prompt_seen("s1", "n-a", 5).unwrap());
        assert!(!store.prompt_seen("s1", "n-b", 5).unwrap());
    }
}
