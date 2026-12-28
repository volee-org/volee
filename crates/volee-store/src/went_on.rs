//! The conversations that went on under another session id (ADR 0063): after
//! `/clear`, once moved to the background, or opened again by the person. One
//! row says where the work of a session went; the session at the end of the
//! rows has it now, and has no row.

use std::collections::HashMap;

use rusqlite::params;

use crate::error::StoreError;
use crate::store::Store;

/// Where the work of a session went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WentOn {
    /// The session that had it.
    pub session_id: String,
    /// The session that has it since.
    pub into: String,
    /// How, in a word: `clear`, `background`, `resume`, `settings`. Of several
    /// steps, `clear` as soon as one of them is: that session remembers nothing
    /// of this one.
    pub via: String,
    /// When the last step was, in milliseconds since the Unix epoch.
    pub at: i64,
}

impl Store {
    /// Notes that `into` has the work of `from`, and gives it what this
    /// database keeps for that session: the messages, the colours, the opinions it
    /// asked for and the line that says what it is for. A message already handed to `from` and not
    /// proven yet stays with it: that is where its proof is. Said twice, it
    /// changes nothing more.
    pub fn go_on(&self, from: &str, into: &str, via: &str, at: i64) -> Result<(), StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        // Seen before it was known, `into` was given colours as another agent.
        // Once the step is written, those it has are the ones of `from`.
        transaction.execute(
            "DELETE FROM plumages WHERE session_id = ?2 AND NOT EXISTS \
             (SELECT 1 FROM went_on WHERE session_id = ?1 AND into_id = ?2)",
            params![from, into],
        )?;
        // The one that has the work has no row: no walk along them turns round.
        transaction.execute("DELETE FROM went_on WHERE session_id = ?1", [into])?;
        transaction.execute(
            "INSERT INTO went_on (session_id, into_id, via, at) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (session_id) DO UPDATE SET into_id = excluded.into_id, \
             via = excluded.via, at = excluded.at",
            params![from, into, via, at],
        )?;
        // Each session leads to the last one at once.
        transaction.execute(
            "UPDATE went_on SET into_id = ?2, at = ?3, \
             via = CASE WHEN ?4 = 'clear' THEN ?4 ELSE via END WHERE into_id = ?1",
            params![from, into, at, via],
        )?;
        carry(&transaction)?;
        transaction.commit()?;
        Ok(())
    }

    /// Whether this database keeps something for `session`: a message, its
    /// colours, an opinion it asked for, or the line that says what it is for.
    pub fn keeps_for(&self, session: &str) -> Result<bool, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM plumages WHERE session_id = ?1) \
             OR EXISTS (SELECT 1 FROM agent_descriptions WHERE session_id = ?1) \
             OR EXISTS (SELECT 1 FROM letters WHERE session_id = ?1) \
             OR EXISTS (SELECT 1 FROM letters WHERE sender = ?1) \
             OR EXISTS (SELECT 1 FROM questions WHERE session_id = ?1 AND ended IS NULL)",
        )?;
        Ok(statement.query_row([session], |row| row.get(0))?)
    }

    /// Forgets that the work of `session` went on elsewhere, when that was
    /// before `before`. Whether it was known.
    pub fn forget_step(&self, session: &str, before: i64) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "DELETE FROM went_on WHERE session_id = ?1 AND at < ?2",
            params![session, before],
        )?;
        Ok(changed == 1)
    }

    /// Gives again to the session that has the work what is still kept for the
    /// ones before it: a message proven since, or what a daemon that died did
    /// not carry. Whether something moved.
    pub fn carry_on(&self) -> Result<bool, StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let moved = carry(&transaction)?;
        transaction.commit()?;
        Ok(moved)
    }

    /// Every session whose work went on in another one.
    pub fn went_on(&self) -> Result<Vec<WentOn>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT session_id, into_id, via, at FROM went_on ORDER BY at, session_id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(WentOn {
                session_id: row.get(0)?,
                into: row.get(1)?,
                via: row.get(2)?,
                at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The session that has the work of `session` now, when it is another one.
    pub fn goes_on_in(&self, session: &str) -> Result<Option<String>, StoreError> {
        let rows = self.went_on()?;
        let last = end(&rows, session);
        Ok((last != session).then(|| last.to_owned()))
    }
}

/// The session at the end of the rows from `session`.
fn end<'a>(rows: &'a [WentOn], session: &'a str) -> &'a str {
    let next: HashMap<&str, &str> = rows
        .iter()
        .map(|row| (row.session_id.as_str(), row.into.as_str()))
        .collect();
    let mut at = session;
    // One step for each row at most, should a file changed by hand turn round.
    for _ in 0..rows.len() {
        match next.get(at) {
            Some(into) => at = into,
            None => break,
        }
    }
    at
}

/// Gives to the session that has the work what the ones before it still have.
/// One statement for each table, however many sessions went on.
fn carry(transaction: &rusqlite::Transaction<'_>) -> Result<bool, StoreError> {
    let to = |table: &str, column: &str, how: &str, only: &str| {
        format!(
            "UPDATE {how} {table} SET {column} = \
             (SELECT into_id FROM went_on WHERE went_on.session_id = {table}.{column}) \
             WHERE {column} IN (SELECT session_id FROM went_on) {only}"
        )
    };
    let mut moved = 0;
    for statement in [
        to("letters", "session_id", "", "AND state <> 'sent'"),
        to("letters", "sender", "", ""),
        to("plumages", "session_id", "OR REPLACE", ""),
        to("agent_descriptions", "session_id", "OR IGNORE", ""),
        to("questions", "session_id", "", ""),
    ] {
        moved += transaction.execute(&statement, [])?;
    }
    Ok(moved > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LetterState, NewLetter, StoredPlumage};

    fn letter(store: &Store, session: &str, sender: Option<&str>) -> i64 {
        let new = NewLetter {
            key: format!("{session}-{}", store.letters(None, 100).unwrap().len()),
            session_id: session.to_owned(),
            name: "boss".to_owned(),
            sender: sender.map(|id| (id.to_owned(), "boss".to_owned())),
            text: "words".to_owned(),
            nonce: "n1".to_owned(),
            at: 5,
        };
        store.put_letter(&new).unwrap().id
    }

    #[test]
    fn the_last_session_has_the_work_whatever_the_way_there() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.goes_on_in("a").unwrap(), None);
        store.go_on("a", "b", "clear", 1).unwrap();
        store.go_on("b", "c", "clear", 2).unwrap();
        assert_eq!(store.goes_on_in("a").unwrap().as_deref(), Some("c"));
        assert_eq!(store.goes_on_in("b").unwrap().as_deref(), Some("c"));
        assert_eq!(store.goes_on_in("c").unwrap(), None);
        // Back to the first one: it has it again, and nothing turns round.
        store.go_on("c", "a", "resume", 3).unwrap();
        assert_eq!(store.goes_on_in("a").unwrap(), None);
        assert_eq!(store.goes_on_in("b").unwrap().as_deref(), Some("a"));
        assert_eq!(store.goes_on_in("c").unwrap().as_deref(), Some("a"));
        store.go_on("c", "a", "resume", 3).unwrap();
        assert_eq!(store.went_on().unwrap().len(), 2);
    }

    #[test]
    fn a_step_can_be_forgotten_and_the_others_still_lead_to_the_last_one() {
        let store = Store::open_in_memory().unwrap();
        for (from, into, at) in [("a", "b", 1), ("b", "c", 2), ("c", "d", 9)] {
            store.go_on(from, into, "clear", at).unwrap();
        }
        // Each row says the end by itself, since the last step.
        let rows = store.went_on().unwrap();
        assert!(rows.iter().all(|row| row.into == "d" && row.at == 9));
        // And whether something was cleared on the way.
        store.go_on("m", "n", "background", 1).unwrap();
        let via = || {
            let rows = store.went_on().unwrap();
            rows.into_iter().find(|row| row.session_id == "m").unwrap()
        };
        store.go_on("n", "o", "settings", 2).unwrap();
        assert_eq!(
            (via().into.as_str(), via().via.as_str()),
            ("o", "background")
        );
        store.go_on("o", "p", "clear", 3).unwrap();
        store.go_on("p", "q", "background", 4).unwrap();
        assert_eq!((via().into.as_str(), via().via.as_str()), ("q", "clear"));
        assert!(!store.forget_step("b", 9).unwrap());
        assert!(store.forget_step("b", 10).unwrap());
        assert_eq!(store.goes_on_in("a").unwrap().as_deref(), Some("d"));
        assert_eq!(store.goes_on_in("b").unwrap(), None);
    }

    #[test]
    fn it_says_what_is_kept_for_a_session() {
        let store = Store::open_in_memory().unwrap();
        letter(&store, "a", Some("w"));
        for (session, kept) in [("a", true), ("w", true), ("z", false)] {
            assert_eq!(store.keeps_for(session).unwrap(), kept, "{session}");
        }
    }

    #[test]
    fn what_waits_goes_with_it_and_what_was_handed_over_stays_where_its_proof_is() {
        let store = Store::open_in_memory().unwrap();
        let waits = letter(&store, "a", None);
        let sent = letter(&store, "a", None);
        assert!(store.claim_letter(sent, "a", 6).unwrap());
        let wrote = letter(&store, "w", Some("a"));
        let colours = StoredPlumage {
            session_id: "a".to_owned(),
            mission: Some("cart".to_owned()),
            rank: "coordinator".to_owned(),
            body: "{}".to_owned(),
        };
        store.put_plumage(&colours, 1).unwrap();

        store.go_on("a", "b", "clear", 7).unwrap();
        let of = |id: i64| store.letter(id).unwrap().unwrap();
        assert_eq!(of(waits).session_id, "b");
        assert_eq!(of(waits).state, LetterState::Waiting);
        assert_eq!(of(sent).session_id, "a");
        assert_eq!(of(wrote).sender.unwrap().0, "b");
        assert!(store.plumage_of("a").unwrap().is_none());
        assert_eq!(store.plumage_of("b").unwrap().unwrap().body, "{}");

        // Said twice, it keeps them.
        store.go_on("a", "b", "clear", 7).unwrap();
        assert_eq!(store.plumage_of("b").unwrap().unwrap().body, "{}");

        // Proven since, it joins the others.
        assert!(!store.carry_on().unwrap());
        assert!(store.letter_arrived(sent, "its prompt hook", 8).unwrap());
        assert!(store.carry_on().unwrap());
        assert_eq!(of(sent).session_id, "b");
    }

    #[test]
    fn colours_given_before_the_step_was_known_do_not_stay() {
        let store = Store::open_in_memory().unwrap();
        let colours = |session: &str, body: &str| {
            let row = StoredPlumage {
                session_id: session.to_owned(),
                mission: None,
                rank: "worker".to_owned(),
                body: body.to_owned(),
            };
            store.put_plumage(&row, 1).unwrap();
        };
        let body = |session: &str| store.plumage_of(session).unwrap().map(|row| row.body);
        // The colours of `a` are here: they take the place of the others.
        colours("a", "first");
        colours("b", "other");
        store.go_on("a", "b", "settings", 2).unwrap();
        assert_eq!((body("a"), body("b").as_deref()), (None, Some("first")));
        // Those of `c` are written with its launch: nothing hides them.
        colours("d", "other");
        store.go_on("c", "d", "settings", 3).unwrap();
        assert_eq!(body("d"), None);
    }
}
