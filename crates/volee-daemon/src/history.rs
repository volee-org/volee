//! Old hook events are erased (ADR 0043): a session keeps its summary
//! ([`crate::digest`]), the rest of the database is not touched.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use volee_store::{Store, StoreError, StoredDigest};

use crate::agents_view::Agents;
use crate::clock::Clock;
use crate::digest::Digests;
use crate::support::blocking;

/// How long after its start the daemon erases for the first time: a start is
/// busy enough.
const FIRST: Duration = Duration::from_secs(60);
/// How long between two erasures.
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// How many events go in one transaction. Hooks wait for it to end.
const BATCH: u32 = 500;
/// The pause after a batch, for whoever waits to write.
const PAUSE: Duration = Duration::from_millis(20);

/// Erases the events older than `days`, now and then, until told to stop.
/// Zero keeps every event.
pub(crate) async fn keep_short(
    database: PathBuf,
    reports: Option<PathBuf>,
    days: u32,
    agents: Arc<Agents>,
    clock: Arc<dyn Clock>,
    mut stop: watch::Receiver<bool>,
) {
    if days == 0 {
        return;
    }
    let mut wait = FIRST;
    loop {
        tokio::select! {
            () = tokio::time::sleep(wait) => {}
            _ = stop.changed() => return,
        }
        wait = EVERY;
        let before = clock.now().as_millis() - i64::from(days) * 24 * 60 * 60 * 1000;
        if let Some(path) = reports.clone() {
            match blocking(move || crate::reports::forget_old(&path, before)).await {
                Ok(Ok(_)) => {}
                Ok(Err(error)) => tracing::warn!(%error, "cannot forget old reports, will retry"),
                Err(error) => tracing::warn!(%error, "cannot forget old reports, will retry"),
            }
        }
        let messages = database.clone();
        let forgotten = blocking(move || Store::open(&messages)?.forget_letters(before)).await;
        if !matches!(forgotten, Ok(Ok(_))) {
            tracing::warn!(?forgotten, "cannot forget old messages, will retry");
        }
        let living = living(&agents).await;
        let digests = Arc::clone(agents.digests());
        let database = database.clone();
        let stopping = stop.clone();
        let done =
            blocking(move || erase(&database, &digests, before, living.as_ref(), &stopping)).await;
        match done {
            Ok(Ok(0)) => {}
            Ok(Ok(erased)) => tracing::info!(erased, "old hook events erased"),
            Ok(Err(error)) => tracing::warn!(%error, "cannot erase old hook events, will retry"),
            Err(error) => tracing::warn!(%error, "cannot erase old hook events, will retry"),
        }
    }
}

/// The sessions there are now, ignored projects included. `None` when they
/// could not be listed: nothing says then which ones are gone.
async fn living(agents: &Agents) -> Option<HashSet<String>> {
    let view = agents.latest().await;
    if view.error.is_some() || view.updated_at.is_none() {
        return None;
    }
    let unseen = agents.unseen().await;
    Some(
        view.agents
            .into_iter()
            .chain(unseen)
            .map(|agent| agent.session_id)
            .collect(),
    )
}

/// Erases the events received before `before`, in batches, once each of their
/// sessions has its summary stored. The summary of a session that is not
/// `living`, that no launch names and whose events are all gone goes too.
/// Returns how many events went.
fn erase(
    database: &Path,
    digests: &Digests,
    before: i64,
    living: Option<&HashSet<String>>,
    stop: &watch::Receiver<bool>,
) -> Result<usize, StoreError> {
    let store = Store::open(database)?;
    let mut erased = 0;
    loop {
        // The next daemon goes on.
        if *stop.borrow() {
            return Ok(erased);
        }
        let old = store.old_hook_events(before, BATCH)?;
        if old.seqs.is_empty() {
            break;
        }
        let mut kept = Vec::with_capacity(old.sessions.len());
        for session in &old.sessions {
            // With every event of the session, the ones to erase included.
            let digest = digests.advance(&store, session)?;
            kept.push(StoredDigest {
                session_id: session.clone(),
                upto: digest.upto,
                body: serde_json::to_string(digest.as_ref()).map_err(|error| StoreError::Io {
                    context: "cannot write the summary of a session".to_owned(),
                    source: error.into(),
                })?,
            });
        }
        store.erase_hook_events(&old.seqs, &kept)?;
        erased += old.seqs.len();
        std::thread::sleep(PAUSE);
    }
    if let Some(living) = living {
        let launched = launched(&store)?;
        for session in store.sessions_without_events()? {
            if living.contains(&session) || launched.contains(&session) {
                continue;
            }
            let last = digests
                .advance(&store, &session)?
                .last
                .as_ref()
                .map(|l| l.at);
            if last.is_none_or(|at| at < before) && store.forget_digest(&session)? {
                digests.forget(&session);
            }
        }
    }
    // Nobody can open again what Claude Code no longer has.
    if let Some(living) = living {
        for step in store.went_on()? {
            if !living.contains(&step.session_id) {
                store.forget_step(&step.session_id, before)?;
            }
        }
    }
    store.give_space_back()?;
    Ok(erased)
}

/// The sessions of the open launches.
fn launched(store: &Store) -> Result<HashSet<String>, StoreError> {
    Ok(store
        .open_launches()?
        .iter()
        .filter_map(|body| {
            serde_json::from_str::<volee_proto::records::LaunchRecord>(body)
                .ok()?
                .session_id
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use volee_store::{HookFilter, NewHookEvent};

    use super::*;

    const DAY: i64 = 24 * 60 * 60 * 1000;

    fn put(store: &Store, session: &str, at: i64, event: &str, payload: &serde_json::Value) {
        store
            .append_hook_event(&NewHookEvent {
                received_at: at,
                event: event.to_owned(),
                session_id: Some(session.to_owned()),
                cwd: Some("/work".to_owned()),
                payload: payload.to_string(),
            })
            .unwrap();
    }

    /// A session with a pane, a request, a subagent, a background command and
    /// last words.
    fn worked(store: &Store, session: &str, at: i64) {
        let shell = json!({"tool_name": "Bash", "tool_input": {"command": "serve"},
            "tool_response": {"backgroundTaskId": "t1"}});
        for (event, payload) in [
            (
                "SessionStart",
                json!({"model": "claude-opus-5-6", "volee_pane": {"TMUX_PANE": "%1"}}),
            ),
            (
                "UserPromptSubmit",
                json!({"prompt": "Write the migration guide of the protocol"}),
            ),
            (
                "PreToolUse",
                json!({"tool_name": "Agent", "tool_input": {"description": "look"}}),
            ),
            ("SubagentStart", json!({"agent_id": "a"})),
            ("PostToolUse", shell),
            (
                "Stop",
                json!({"last_assistant_message": "Done.", "background_tasks": [{"id": "t1"}]}),
            ),
        ] {
            put(store, session, at, event, &payload);
        }
    }

    #[test]
    fn an_idle_session_says_the_same_once_its_events_are_gone_and_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("volee.db");
        let store = Store::open(&path).unwrap();
        worked(&store, "idle", DAY);
        for turn in 0..600 {
            put(&store, "busy", DAY + turn, "PreToolUse", &json!({}));
        }
        put(&store, "busy", 20 * DAY, "Stop", &json!({}));
        let digests = Digests::default();
        let idle = digests.of(&store, "idle");
        let busy = digests.of(&store, "busy");

        let living: HashSet<String> = ["idle".to_owned()].into();
        // A daemon that has read neither yet.
        let fresh = Digests::default();
        assert_eq!(
            erase(
                &path,
                &fresh,
                15 * DAY,
                Some(&living),
                &watch::channel(false).1
            )
            .unwrap(),
            606
        );
        let left = store.hook_events(&HookFilter::default()).unwrap();
        assert_eq!(left.len(), 1);
        for read in [&digests, &fresh, &Digests::default()] {
            assert_eq!(read.of(&store, "idle"), idle);
            assert_eq!(read.of(&store, "busy"), busy);
        }
        // What comes next adds to it, a second erasure changes nothing.
        put(
            &store,
            "idle",
            21 * DAY,
            "PreToolUse",
            &json!({"tool_name": "Read"}),
        );
        assert_eq!(
            erase(
                &path,
                &fresh,
                15 * DAY,
                Some(&living),
                &watch::channel(false).1
            )
            .unwrap(),
            0
        );
        let after = Digests::default().of(&store, "idle");
        assert_eq!(after, fresh.of(&store, "idle"));
        assert_eq!(after.events, 7);
        assert_eq!(after.first_request, idle.first_request);
        assert_eq!(after.drones(), idle.drones());
        assert_eq!(after.doing.as_deref(), Some("Read"));
    }

    #[test]
    fn the_summary_of_a_session_that_is_gone_goes_too_once_it_is_sure() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("volee.db");
        let store = Store::open(&path).unwrap();
        for session in ["gone", "living", "launched"] {
            worked(&store, session, DAY);
        }
        store.put_launch("l", &launch("launched"), DAY).unwrap();
        let digests = Digests::default();
        let kept = |session| store.stored_digest(session).unwrap().is_some();
        // The sessions could not be listed: every summary stays.
        erase(&path, &digests, 15 * DAY, None, &watch::channel(false).1).unwrap();
        assert!(kept("gone") && kept("living") && kept("launched"));
        let living: HashSet<String> = ["living".to_owned()].into();
        erase(
            &path,
            &digests,
            15 * DAY,
            Some(&living),
            &watch::channel(false).1,
        )
        .unwrap();
        assert!(!kept("gone") && kept("living") && kept("launched"));
        assert_eq!(digests.of(&store, "gone").events, 0);
    }

    #[test]
    fn where_a_session_went_on_is_forgotten_once_nobody_can_open_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("volee.db");
        let store = Store::open(&path).unwrap();
        for (from, into, at) in [
            ("gone", "x", DAY),
            ("living", "y", DAY),
            ("late", "z", 20 * DAY),
        ] {
            store.go_on(from, into, "clear", at).unwrap();
        }
        let living: HashSet<String> = ["living".to_owned()].into();
        let sweep = |living: Option<&HashSet<String>>| {
            let stop = watch::channel(false).1;
            erase(&path, &Digests::default(), 15 * DAY, living, &stop).unwrap();
            let rows = store.went_on().unwrap().into_iter();
            rows.map(|row| row.session_id).collect::<Vec<_>>()
        };
        assert_eq!(sweep(None).len(), 3);
        assert_eq!(sweep(Some(&living)), ["living", "late"]);
    }

    fn launch(session: &str) -> String {
        serde_json::to_string(&volee_proto::records::LaunchRecord {
            id: session.to_owned(),
            session_id: Some(session.to_owned()),
            ..volee_proto::records::LaunchRecord::default()
        })
        .unwrap()
    }
}
