//! The hook events Claude Code posts to the daemon.
//!
//! Each event is stored as it arrived: the raw JSON payload, plus the few
//! columns that filter and index it. Rows are never updated or deleted, and
//! nothing here interprets a payload: what an event means is decided later,
//! from the raw text.

use rusqlite::params;

use crate::error::StoreError;
use crate::store::Store;

/// A hook event to store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewHookEvent {
    /// When the daemon received it, in milliseconds since the Unix epoch.
    pub received_at: i64,
    /// The hook event name, such as `PreToolUse`.
    pub event: String,
    /// The Claude Code session it belongs to, when the payload names one.
    pub session_id: Option<String>,
    /// The working directory the payload names, when it does.
    pub cwd: Option<String>,
    /// The request body, exactly as received.
    pub payload: String,
}

/// A stored hook event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookEvent {
    /// Its sequence number: increases with arrival order.
    pub seq: i64,
    /// When the daemon received it, in milliseconds since the Unix epoch.
    pub received_at: i64,
    /// The hook event name.
    pub event: String,
    /// The session, when known.
    pub session_id: Option<String>,
    /// The working directory, when known.
    pub cwd: Option<String>,
    /// The request body, exactly as received.
    pub payload: String,
}

/// Which stored hook events to read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HookFilter {
    /// Only this session.
    pub session_id: Option<String>,
    /// Only the newest `limit` events (still returned oldest first).
    pub limit: Option<u32>,
}

fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<HookEvent> {
    Ok(HookEvent {
        seq: row.get(0)?,
        received_at: row.get(1)?,
        event: row.get(2)?,
        session_id: row.get(3)?,
        cwd: row.get(4)?,
        payload: row.get(5)?,
    })
}

/// The events of one session after a number, oldest first. It is asked for
/// each session at each build of what the interfaces show: it is kept
/// prepared, and it must stay so (see `Store::configure`).
pub(crate) const OF_A_SESSION_AFTER: &str = "SELECT seq, received_at, event, session_id, cwd, payload FROM hook_events \
     WHERE session_id = ?1 AND seq > ?2 ORDER BY seq ASC";

impl Store {
    /// Stores a hook event and returns its sequence number.
    pub fn append_hook_event(&self, event: &NewHookEvent) -> Result<i64, StoreError> {
        let seq = self.connection.query_row(
            "INSERT INTO hook_events (received_at, event, session_id, cwd, payload) \
             VALUES (?1, ?2, ?3, ?4, ?5) RETURNING seq",
            params![
                event.received_at,
                event.event,
                event.session_id,
                event.cwd,
                event.payload
            ],
            |row| row.get(0),
        )?;
        Ok(seq)
    }

    /// How many hook events are stored.
    pub fn hook_event_count(&self) -> Result<u64, StoreError> {
        let count: i64 =
            self.connection
                .query_row("SELECT count(*) FROM hook_events", [], |row| row.get(0))?;
        Ok(u64::try_from(count).unwrap_or_default())
    }

    /// The stored hook events matching `filter`, oldest first.
    pub fn hook_events(&self, filter: &HookFilter) -> Result<Vec<HookEvent>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT seq, received_at, event, session_id, cwd, payload FROM ( \
                 SELECT * FROM hook_events \
                 WHERE (?1 IS NULL OR session_id = ?1) \
                 ORDER BY seq DESC LIMIT ?2 \
             ) ORDER BY seq ASC",
        )?;
        let limit = filter.limit.map_or(-1, i64::from);
        let rows = statement.query_map(params![filter.session_id, limit], read)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// The newest event of `session_id` that says how the tool call `call` ended, when
    /// one is stored. It only names the call: the caller reads what it is.
    pub fn end_of_call(
        &self,
        session_id: &str,
        call: &str,
    ) -> Result<Option<HookEvent>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT seq, received_at, event, session_id, cwd, payload FROM hook_events \
             WHERE session_id = ?1 AND event IN ('PostToolUse', 'PostToolUseFailure') \
             AND instr(payload, ?2) ORDER BY seq DESC LIMIT 1",
        )?;
        let mut rows = statement.query_map(params![session_id, call], read)?;
        rows.next().transpose().map_err(Into::into)
    }

    /// Gives `take` the events that may be about a message between agents, the
    /// newest first, until it answers `false`. They only name `SendMessage` or
    /// a message that arrived: the caller reads what each is.
    pub fn each_message_event(
        &self,
        mut take: impl FnMut(HookEvent) -> bool,
    ) -> Result<(), StoreError> {
        // The condition of the index `hook_events_messages`, word for word:
        // without it every event is read.
        let mut statement = self.connection.prepare_cached(
            "SELECT seq, received_at, event, session_id, cwd, payload FROM hook_events \
             WHERE instr(payload, 'SendMessage') OR instr(payload, 'cross-session-message') \
             ORDER BY seq DESC",
        )?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            if !take(read(row)?) {
                break;
            }
        }
        Ok(())
    }

    /// Gives `take` every event received since `since`, the oldest first.
    pub fn each_event_since(
        &self,
        since: i64,
        mut take: impl FnMut(HookEvent),
    ) -> Result<(), StoreError> {
        // The number follows the time: only what is newer is looked at.
        let before: i64 = self.connection.query_row(
            "SELECT coalesce((SELECT seq FROM hook_events WHERE received_at < ?1 \
             ORDER BY seq DESC LIMIT 1), 0)",
            [since],
            |row| row.get(0),
        )?;
        let mut statement = self.connection.prepare_cached(
            "SELECT seq, received_at, event, session_id, cwd, payload FROM hook_events \
             WHERE seq > ?1 ORDER BY seq ASC",
        )?;
        let mut rows = statement.query([before])?;
        while let Some(row) = rows.next()? {
            take(read(row)?);
        }
        Ok(())
    }

    /// The sessions volee heard whose id starts with `start`, letters and digits.
    /// Two at most: from two on, that names nobody.
    pub fn sessions_starting(&self, start: &str) -> Result<Vec<String>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT DISTINCT session_id FROM hook_events \
             WHERE session_id >= ?1 AND session_id < ?1 || '~' LIMIT 2",
        )?;
        let rows = statement.query_map([start], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Gives `take` the events of `session_id`, the oldest first, until it
    /// answers `false`.
    pub fn each_event_from_the_first(
        &self,
        session_id: &str,
        mut take: impl FnMut(HookEvent) -> bool,
    ) -> Result<(), StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT seq, received_at, event, session_id, cwd, payload FROM hook_events \
             WHERE session_id = ?1 ORDER BY seq ASC",
        )?;
        let mut rows = statement.query([session_id])?;
        while let Some(row) = rows.next()? {
            if !take(read(row)?) {
                break;
            }
        }
        Ok(())
    }

    /// Gives `take` the events of `session_id` received before `before`, the
    /// newest first, until it answers `false`.
    pub fn each_event_before(
        &self,
        session_id: &str,
        before: i64,
        mut take: impl FnMut(HookEvent) -> bool,
    ) -> Result<(), StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT seq, received_at, event, session_id, cwd, payload FROM hook_events \
             WHERE session_id = ?1 AND received_at < ?2 ORDER BY seq DESC",
        )?;
        let mut rows = statement.query(params![session_id, before])?;
        while let Some(row) = rows.next()? {
            if !take(read(row)?) {
                break;
            }
        }
        Ok(())
    }

    /// Gives `take` each event of `session_id` stored after the one numbered
    /// `after`, oldest first, without holding them all in memory.
    pub fn each_hook_event(
        &self,
        session_id: &str,
        after: i64,
        mut take: impl FnMut(HookEvent),
    ) -> Result<(), StoreError> {
        let mut statement = self.connection.prepare_cached(OF_A_SESSION_AFTER)?;
        let mut rows = statement.query(params![session_id, after])?;
        while let Some(row) = rows.next()? {
            take(read(row)?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(name: &str, session: Option<&str>, at: i64) -> NewHookEvent {
        NewHookEvent {
            received_at: at,
            event: name.into(),
            session_id: session.map(str::to_owned),
            cwd: Some("/work/alpha".into()),
            payload: format!("{{\"hook_event_name\":\"{name}\"}}"),
        }
    }

    #[test]
    fn the_hooks_of_a_session_are_read_without_preparing_the_query_again() {
        use rusqlite::StatementStatus;
        let store = Store::open_in_memory().unwrap();
        for at in 1..=40 {
            let session = format!("s{}", at % 4);
            store
                .append_hook_event(&event("Stop", Some(&session), at))
                .unwrap();
        }
        // As the daemon asks: each session in turn, from another number, and
        // an event stored between two readings.
        let mut seen = 0;
        for turn in 0..12 {
            let session = format!("s{}", turn % 4);
            store
                .append_hook_event(&event("Stop", Some(&session), 100 + turn))
                .unwrap();
            store
                .each_hook_event(&session, turn, |_| seen += 1)
                .unwrap();
        }
        assert_eq!(seen, 123);
        let statement = store.connection.prepare_cached(OF_A_SESSION_AFTER).unwrap();
        assert_eq!(statement.get_status(StatementStatus::RePrepare), 0);
        // And it still reads through the index of the sessions.
        drop(statement);
        let plan: String = store
            .connection
            .query_row(
                &format!("EXPLAIN QUERY PLAN {OF_A_SESSION_AFTER}"),
                params!["s1", 0],
                |row| row.get(3),
            )
            .unwrap();
        assert!(plan.contains("hook_events_session"), "{plan}");
    }

    #[test]
    fn hook_events_are_counted() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.hook_event_count().unwrap(), 0);
        for at in 1..=3 {
            store
                .append_hook_event(&event("Stop", Some("s1"), at))
                .unwrap();
        }
        assert_eq!(store.hook_event_count().unwrap(), 3);
    }

    #[test]
    fn sessions_are_found_by_the_start_of_their_id() {
        let store = Store::open_in_memory().unwrap();
        for session in ["28ea197e-1", "28ea197e-1", "28ea197f-2", "38ea197e-3"] {
            store
                .append_hook_event(&event("Stop", Some(session), 1))
                .unwrap();
        }
        let of = |start: &str| store.sessions_starting(start).unwrap();
        assert_eq!(of("28ea197e"), ["28ea197e-1"]);
        assert_eq!(of("28ea197").len(), 2);
        assert_eq!(of("48ea197e").len(), 0);
    }

    #[test]
    fn events_are_read_from_a_time_on_and_back_from_it() {
        let store = Store::open_in_memory().unwrap();
        for at in 1..=6 {
            let session = if at % 2 == 0 { "even" } else { "odd" };
            let name = if at < 3 { "Stop" } else { "PreToolUse" };
            store
                .append_hook_event(&event(name, Some(session), at * 10))
                .unwrap();
        }
        let mut since = Vec::new();
        store
            .each_event_since(40, |e| since.push(e.received_at))
            .unwrap();
        assert_eq!(since, [40, 50, 60]);
        since.clear();
        store
            .each_event_since(0, |e| since.push(e.received_at))
            .unwrap();
        assert_eq!(since.len(), 6);
        let mut before = Vec::new();
        let take = |e: HookEvent| {
            before.push(e.received_at);
            e.event != "Stop"
        };
        store.each_event_before("even", 60, take).unwrap();
        assert_eq!(before, [40, 20]);
    }

    #[test]
    fn each_new_event_of_one_session_is_given_once_oldest_first() {
        let store = Store::open_in_memory().unwrap();
        for (name, session) in [("A", "s1"), ("B", "s2"), ("C", "s1"), ("D", "s1")] {
            store
                .append_hook_event(&event(name, Some(session), 1))
                .unwrap();
        }
        let after = |seq| {
            let mut names = Vec::new();
            store
                .each_hook_event("s1", seq, |event| names.push(event.event))
                .unwrap();
            names
        };
        assert_eq!(after(0), ["A", "C", "D"]);
        assert_eq!(after(3), ["D"]);
        assert_eq!(after(4), Vec::<String>::new());
    }

    #[test]
    fn the_events_about_messages_are_found_by_their_index_newest_first() {
        let store = Store::open_in_memory().unwrap();
        for text in ["ls", "SendMessage", "cat", "<cross-session-message>"] {
            let mut event = event("PreToolUse", Some("s1"), 1);
            event.payload = format!("{{\"x\":\"{text}\"}}");
            store.append_hook_event(&event).unwrap();
        }
        let mut seen = Vec::new();
        store
            .each_message_event(|event| {
                seen.push(event.seq);
                true
            })
            .unwrap();
        assert_eq!(seen, [4, 2]);
        seen.clear();
        store
            .each_message_event(|event| {
                seen.push(event.seq);
                false
            })
            .unwrap();
        assert_eq!(seen, [4]);
        let plan: String = store
            .connection
            .query_row(
                "EXPLAIN QUERY PLAN SELECT * FROM hook_events WHERE \
                 instr(payload, 'SendMessage') OR instr(payload, 'cross-session-message') \
                 ORDER BY seq DESC",
                [],
                |row| row.get(3),
            )
            .unwrap();
        assert!(plan.contains("hook_events_messages"), "{plan}");
    }

    #[test]
    fn the_end_of_a_call_is_the_newest_event_of_its_session_that_names_it() {
        let store = Store::open_in_memory().unwrap();
        let put = |name: &str, session: &str, payload: &str| {
            let mut event = event(name, Some(session), 1);
            event.payload = payload.to_owned();
            store.append_hook_event(&event).unwrap();
        };
        put("PreToolUse", "s1", "{\"tool_use_id\":\"t1\"}");
        put("PostToolUse", "s1", "{\"tool_use_id\":\"t1\",\"n\":1}");
        put("PostToolUse", "s2", "{\"tool_use_id\":\"t1\",\"n\":2}");
        put("PostToolUse", "s1", "{\"tool_use_id\":\"t2\"}");
        let found = store.end_of_call("s1", "t1").unwrap().unwrap();
        assert!(found.payload.contains("\"n\":1"), "{}", found.payload);
        assert_eq!(store.end_of_call("s1", "t9").unwrap(), None);
    }

    #[test]
    fn events_come_back_in_arrival_order_with_their_raw_payload() {
        let store = Store::open_in_memory().unwrap();
        let first = store
            .append_hook_event(&event("SessionStart", Some("s1"), 10))
            .unwrap();
        let second = store
            .append_hook_event(&event("Stop", Some("s1"), 20))
            .unwrap();
        assert!(first < second);
        let stored = store.hook_events(&HookFilter::default()).unwrap();
        let names: Vec<&str> = stored.iter().map(|e| e.event.as_str()).collect();
        assert_eq!(names, ["SessionStart", "Stop"]);
        assert_eq!(stored[0].payload, "{\"hook_event_name\":\"SessionStart\"}");
        assert_eq!(stored[0].cwd.as_deref(), Some("/work/alpha"));
    }

    #[test]
    fn a_filter_keeps_one_session_and_the_newest_events() {
        let store = Store::open_in_memory().unwrap();
        for (name, session, at) in [
            ("SessionStart", Some("s1"), 1),
            ("SessionStart", Some("s2"), 2),
            ("PreToolUse", Some("s1"), 3),
            ("Stop", Some("s1"), 4),
            ("Notification", None, 5),
        ] {
            store.append_hook_event(&event(name, session, at)).unwrap();
        }
        let one = store
            .hook_events(&HookFilter {
                session_id: Some("s1".into()),
                limit: None,
            })
            .unwrap();
        assert_eq!(one.len(), 3);
        let newest = store
            .hook_events(&HookFilter {
                session_id: Some("s1".into()),
                limit: Some(2),
            })
            .unwrap();
        let names: Vec<&str> = newest.iter().map(|e| e.event.as_str()).collect();
        assert_eq!(names, ["PreToolUse", "Stop"], "newest two, oldest first");
        let all = store.hook_events(&HookFilter::default()).unwrap();
        assert_eq!(all.len(), 5);
    }
}
