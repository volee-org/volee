//! `messages.between`: what the agents wrote to one another (ADR 0044), read
//! from the stored hook events when the person looks at it, never before. The
//! reports volee delivers (ADR 0030) are among them, marked as such.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;

use volee_proto::between::{
    AgentMessage, AgentMessages, BetweenParams, DEFAULT_LIMIT, Delivery, MAX_LIMIT, MAX_SUMMARY,
    MAX_TEXT, Party,
};
use volee_proto::mission::display_name;
use volee_proto::notice::NoticeState;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Snapshot, UiAgent};
use volee_store::{HookEvent, Store, StoreError};

use crate::error::DaemonError;
use crate::ignored::View;
use crate::reports::Report;
use crate::server::Shared;
use crate::support::blocking;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Answers `messages.between`.
pub(crate) async fn between(
    shared: &Arc<Shared>,
    params: BetweenParams,
) -> Result<AgentMessages, DaemonError> {
    let limit = match params.id {
        Some(_) => usize::MAX,
        None => params.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT) as usize,
    };
    let days = shared.settings.history.days;
    let since = if days == 0 {
        i64::MIN
    } else {
        shared.now() - i64::from(days) * DAY_MS
    };
    let snapshot = shared
        .ui
        .get()
        .and_then(|ui| ui.with_roles())
        .unwrap_or_default();
    let services = shared.services.get();
    let reports_file = services.and_then(|services| services.reports_file.clone());
    let database = services
        .and_then(|services| services.database.clone())
        .ok_or_else(|| DaemonError::Unavailable("no hook event is stored here".to_owned()))?;
    let shared = Arc::clone(shared);
    blocking(move || {
        // One view for the whole reading.
        let view = shared.agents.as_ref().map(|agents| agents.ignored().view());
        let ignored = |cwd: &Path| view.as_ref().is_some_and(|view| view.covers(cwd));
        let store = Store::open(&database)?;
        let people = People::new(&snapshot, &store.all_launches()?);
        let mut reports =
            reports_file.map_or_else(Vec::new, |path| crate::reports::read(&path).reports);
        let hidden = hidden_in(view.clone(), &shared, &store, &people.launches);
        reports.retain(|r| !hidden(&r.child) && !hidden(&r.parent));
        let (mut messages, more) = gather(&store, &people, &reports, since, limit, &ignored)?;
        if let Some(id) = &params.id {
            messages.retain(|message| message.id == *id);
        }
        Ok::<_, StoreError>(AgentMessages {
            messages,
            more,
            days,
        })
    })
    .await?
    .map_err(|error| DaemonError::Unavailable(format!("cannot read the messages: {error}")))
}

/// The launches, the oldest first.
pub(crate) fn launches(stored: &[String]) -> Vec<LaunchRecord> {
    stored
        .iter()
        .filter_map(|body| serde_json::from_str(body).ok())
        .collect()
}

/// Tells whether a session, gone or not, works in a project the person
/// ignores: by where its hooks came from, and where it was launched. For one
/// reading only: what it answered once for a session, it answers again.
pub(crate) fn hidden<'a>(
    shared: &'a Shared,
    store: &'a Store,
    launches: &'a [LaunchRecord],
) -> impl Fn(&str) -> bool + 'a {
    let view = shared.agents.as_ref().map(|agents| agents.ignored().view());
    hidden_in(view, shared, store, launches)
}

fn hidden_in<'a>(
    view: Option<View>,
    shared: &'a Shared,
    store: &'a Store,
    launches: &'a [LaunchRecord],
) -> impl Fn(&str) -> bool + 'a {
    let agents = shared.agents.as_ref();
    let hidden = view.map(|view| {
        once_each(view, move |session| {
            let digest = agents.map(|agents| agents.digests().of(store, session));
            let worked = digest.iter().flat_map(|digest| {
                let last = digest.last.as_ref().and_then(|last| last.cwd.as_ref());
                digest.worked_in.iter().chain(last).map(PathBuf::from)
            });
            let started_in = launches
                .iter()
                .filter(|l| l.session_id.as_deref() == Some(session))
                .map(|l| l.cwd.clone());
            worked.chain(started_in).collect()
        })
    });
    move |session| hidden.as_ref().is_some_and(|hidden| hidden(session))
}

/// Whether one of the `places` of a session is ignored, looked for once per
/// session: hundreds of reports speak of a few dozen.
fn once_each<'a, R: Fn(&Path) -> PathBuf + 'a>(
    view: View<R>,
    places: impl Fn(&str) -> Vec<PathBuf> + 'a,
) -> impl Fn(&str) -> bool + 'a {
    let known: RefCell<HashMap<String, bool>> = RefCell::default();
    move |session| {
        if view.is_empty() {
            return false;
        }
        if let Some(hidden) = known.borrow().get(session) {
            return *hidden;
        }
        let hidden = places(session).iter().any(|place| view.covers(place));
        known.borrow_mut().insert(session.to_owned(), hidden);
        hidden
    }
}

/// Who the sessions are, those that are gone included.
pub(crate) struct People<'a> {
    agents: &'a [UiAgent],
    /// The oldest first.
    pub(crate) launches: Vec<LaunchRecord>,
}

impl<'a> People<'a> {
    pub(crate) fn new(snapshot: &'a Snapshot, stored: &[String]) -> Self {
        Self {
            agents: &snapshot.agents,
            launches: launches(stored),
        }
    }

    pub(crate) fn agents(&self) -> &'a [UiAgent] {
        self.agents
    }

    pub(crate) fn listed(&self, session: &str) -> Option<&UiAgent> {
        self.agents.iter().find(|a| a.session_id == session)
    }

    pub(crate) fn launched(&self, session: &str) -> Option<&LaunchRecord> {
        let of = |l: &&LaunchRecord| l.session_id.as_deref() == Some(session);
        self.launches.iter().rev().find(of)
    }

    pub(crate) fn party(&self, session: &str) -> Party {
        let name = self
            .listed(session)
            .map(display_name)
            .or_else(|| self.launched(session).map(|l| l.name.clone()))
            .unwrap_or_else(|| session.chars().take(8).collect());
        Party {
            name,
            session_id: Some(session.to_owned()),
        }
    }

    fn mission(&self, session: Option<&str>) -> Option<String> {
        let session = session?;
        match self.listed(session) {
            Some(agent) => agent.mission.clone(),
            None => self.launched(session)?.mission.clone(),
        }
    }

    /// The agent `to` names, as a sender writes it: a name, with its reference
    /// or not, a session id, or the address of a message it answers. Two
    /// agents of the same name are told apart by nothing.
    fn addressed(&self, to: &str) -> Party {
        let to = to.trim();
        let name = match to.rsplit_once(" [") {
            Some((name, reference)) if reference.ends_with(']') => name,
            _ => to,
        };
        // `uds:/tmp/cc-socks/<pid>.sock`
        let pid = to
            .strip_prefix("uds:")
            .and_then(|path| Path::new(path).file_stem()?.to_str()?.parse::<u32>().ok());
        let running = |a: &&UiAgent| a.alive && pid.is_some() && a.pid == pid;
        let found = self
            .listed(to)
            .or_else(|| self.agents.iter().find(running))
            .map(|a| a.session_id.clone())
            .or_else(|| self.launched(to)?.session_id.clone())
            .or_else(|| self.named(name));
        found.map_or_else(
            || Party {
                name: name.to_owned(),
                session_id: None,
            },
            |session| self.party(&session),
        )
    }

    fn named(&self, name: &str) -> Option<String> {
        let called = |alive: bool| -> Vec<&UiAgent> {
            let of = |a: &&UiAgent| a.alive == alive && a.name.as_deref() == Some(name);
            self.agents.iter().filter(of).collect()
        };
        for alive in [true, false] {
            match called(alive).as_slice() {
                [] => {}
                [one] => return Some(one.session_id.clone()),
                _ => return None,
            }
        }
        let gone: HashSet<&String> = self
            .launches
            .iter()
            .filter(|l| l.name == name)
            .filter_map(|l| l.session_id.as_ref())
            .collect();
        match gone.len() {
            1 => gone.into_iter().next().cloned(),
            _ => None,
        }
    }
}

/// A prompt that carried messages of other sessions.
struct Prompt {
    seq: i64,
    session: String,
    text: String,
    used: bool,
}

/// The newest `limit` messages received since `since`, the oldest first, and
/// whether older ones were left out.
fn gather(
    store: &Store,
    people: &People<'_>,
    reports: &[Report],
    since: i64,
    limit: usize,
    ignored: &dyn Fn(&Path) -> bool,
) -> Result<(Vec<AgentMessage>, bool), StoreError> {
    let mut failed: HashSet<String> = HashSet::new();
    let mut prompts: Vec<Prompt> = Vec::new();
    let mut found: Vec<(i64, AgentMessage)> = Vec::new();
    let mut hidden: HashMap<String, bool> = HashMap::new();
    store.each_message_event(|event| {
        if event.received_at < since {
            return false;
        }
        if let Some(cwd) = &event.cwd
            && *hidden
                .entry(cwd.clone())
                .or_insert_with(|| ignored(Path::new(cwd)))
        {
            return true;
        }
        match read(&event) {
            Some(Found::Failed(call)) => {
                failed.insert(call);
            }
            Some(Found::Arrived(text)) => prompts.push(Prompt {
                seq: event.seq,
                session: event.session_id.unwrap_or_default(),
                text,
                used: false,
            }),
            Some(Found::Sent {
                call,
                to,
                text,
                summary,
            }) => {
                let from = event.session_id.as_deref().unwrap_or_default();
                let to = people.addressed(&to);
                let mission = people
                    .mission(Some(from))
                    .or_else(|| people.mission(to.session_id.as_deref()));
                let (text, cut) = clip(&text);
                let state = if call.is_some_and(|call| failed.contains(&call)) {
                    Delivery::Failed
                } else {
                    Delivery::Sent
                };
                found.push((
                    event.seq,
                    AgentMessage {
                        id: format!("event-{}", event.seq),
                        at: event.received_at,
                        from: people.party(from),
                        to,
                        mission,
                        summary,
                        text,
                        cut,
                        by_volee: false,
                        state,
                    },
                ));
            }
            None => {}
        }
        found.len() <= limit
    })?;
    // The oldest first: of two same words, the first sent arrived first.
    prompts.reverse();
    for (seq, message) in found.iter_mut().rev() {
        let Some(session) = &message.to.session_id else {
            continue;
        };
        let words = message.text.trim();
        let arrived = prompts.iter_mut().find(|prompt| {
            !prompt.used
                && prompt.seq > *seq
                && prompt.session == *session
                && prompt.text.contains(words)
        });
        if let (Delivery::Sent, Some(prompt)) = (message.state, arrived) {
            prompt.used = true;
            message.state = Delivery::Delivered;
        }
    }
    let mut messages: Vec<AgentMessage> = found.into_iter().map(|(_, message)| message).collect();
    messages.extend(
        reports
            .iter()
            .filter(|report| report.created_at >= since)
            .filter_map(|report| of_volee(report, people)),
    );
    messages.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
    let extra = messages.len().saturating_sub(limit);
    messages.drain(..extra);
    Ok((messages, extra > 0))
}

/// A report volee handed over, or could not. One that waits has not left; one no
/// wake could carry failed to leave, until a turn of its parent reads it.
fn of_volee(report: &Report, people: &People<'_>) -> Option<AgentMessage> {
    let state = match report.state {
        NoticeState::Waiting if report.waits_unwoken() => Delivery::Failed,
        NoticeState::Waiting => return None,
        NoticeState::Delivered => Delivery::Delivered,
        NoticeState::NotDelivered => Delivery::Failed,
    };
    let party = |session: &str, name: Option<&String>| {
        let mut party = people.party(session);
        if people.listed(session).is_none()
            && let Some(name) = name
        {
            party.name.clone_from(name);
        }
        party
    };
    let (text, cut) = clip(&report.text);
    Some(AgentMessage {
        id: format!("report-{}", report.id),
        at: report.delivered_at.unwrap_or(report.created_at),
        from: party(&report.child, report.child_name.as_ref()),
        to: party(&report.parent, report.parent_name.as_ref()),
        mission: people
            .mission(Some(&report.child))
            .or_else(|| people.mission(Some(&report.parent))),
        summary: None,
        text,
        cut,
        by_volee: true,
        state,
    })
}

fn clip(text: &str) -> (String, bool) {
    match text.char_indices().nth(MAX_TEXT) {
        Some((end, _)) => (text[..end].to_owned(), true),
        None => (text.to_owned(), false),
    }
}

/// The words a sender gave its message, on one line.
fn one_line(said: &str) -> Option<String> {
    let words: Vec<&str> = said.split_whitespace().collect();
    let line: String = words.join(" ").chars().take(MAX_SUMMARY).collect();
    (!line.is_empty()).then_some(line)
}

/// What a stored event says of a message.
enum Found {
    Sent {
        call: Option<String>,
        to: String,
        text: String,
        summary: Option<String>,
    },
    /// This call did not send it.
    Failed(String),
    /// A turn started with it.
    Arrived(String),
}

fn read(event: &HookEvent) -> Option<Found> {
    let payload: Value = serde_json::from_str(&event.payload).ok()?;
    let text = |value: &Value, key: &str| value.get(key)?.as_str().map(str::to_owned);
    if event.event == "UserPromptSubmit" {
        return text(&payload, "prompt")
            .filter(|prompt| prompt.contains("<cross-session-message"))
            .map(Found::Arrived);
    }
    if payload.get("tool_name")?.as_str()? != "SendMessage" {
        return None;
    }
    let call = text(&payload, "tool_use_id");
    match event.event.as_str() {
        "PreToolUse" => {
            let input = payload.get("tool_input")?;
            // No words: it only asked to hear when that session rests.
            let words = text(input, "message").filter(|words| !words.trim().is_empty())?;
            Some(Found::Sent {
                call,
                to: text(input, "to").filter(|to| !to.trim().is_empty())?,
                text: words,
                summary: text(input, "summary").and_then(|said| one_line(&said)),
            })
        }
        "PostToolUseFailure" => call.map(Found::Failed),
        "PostToolUse" => {
            let refused = payload.get("tool_response")?.get("success")? == &Value::Bool(false);
            call.filter(|_| refused).map(Found::Failed)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use volee_proto::ui::Place;
    use volee_store::NewHookEvent;

    use super::*;

    fn put(store: &Store, session: &str, at: i64, event: &str, payload: &Value) {
        store
            .append_hook_event(&NewHookEvent {
                received_at: at,
                event: event.to_owned(),
                session_id: Some(session.to_owned()),
                cwd: Some(format!("/work/{session}")),
                payload: payload.to_string(),
            })
            .unwrap();
    }

    fn send(store: &Store, session: &str, at: i64, to: &str, message: &str) {
        let payload = json!({"tool_name": "SendMessage", "tool_use_id": format!("t{at}"),
            "tool_input": {"to": to, "message": message, "summary": "s"}});
        put(store, session, at, "PreToolUse", &payload);
    }

    fn snapshot() -> Snapshot {
        let agent = |id: &str, name: &str, mission: Option<&str>, pid| UiAgent {
            session_id: id.to_owned(),
            name: Some(name.to_owned()),
            mission: mission.map(str::to_owned),
            place: Place::Worker,
            alive: true,
            pid: Some(pid),
            ..UiAgent::default()
        };
        Snapshot {
            agents: vec![
                agent("s-coord", "coord", Some("refunds"), 20),
                agent("s-api", "api", Some("refunds"), 30),
                agent("s-solo", "solo", None, 40),
                agent("s-boss", "boss", None, 50),
            ],
            ..Snapshot::default()
        }
    }

    fn all(
        store: &Store,
        reports: &[Report],
        since: i64,
        limit: usize,
    ) -> (Vec<AgentMessage>, bool) {
        let snapshot = snapshot();
        let gone = json!({"id": "l", "kind": "worker", "name": "old-one", "session_id": "s-gone",
            "mission": "sales", "objective": null, "parent": null, "cwd": "/work"});
        let people = People::new(&snapshot, &[gone.to_string()]);
        gather(store, &people, reports, since, limit, &|cwd| {
            cwd.ends_with("s-secret")
        })
        .unwrap()
    }

    #[test]
    fn a_message_has_its_people_its_mission_and_its_whole_text() {
        let store = Store::open_in_memory().unwrap();
        send(&store, "s-api", 1, "coord", "Done.\nTwo commits.");
        send(&store, "s-coord", 2, "uds:/tmp/cc-socks/30.sock", "Thanks");
        send(&store, "s-boss", 3, "coord [3fa9c1]", "How far?");
        send(&store, "s-boss", 4, "solo", "Hello");
        send(&store, "s-gone", 5, "nobody", "Anyone?");
        send(&store, "s-secret", 6, "coord", "hidden project");
        send(&store, "s-api", 7, "coord", " ");
        put(
            &store,
            "s-api",
            8,
            "PreToolUse",
            &json!({"tool_name": "Bash", "tool_input": {"command": "grep SendMessage"}}),
        );
        let (found, more) = all(&store, &[], 0, 10);
        let said: Vec<_> = found
            .iter()
            .map(|m| {
                (
                    m.from.name.as_str(),
                    m.to.name.as_str(),
                    m.mission.as_deref(),
                    m.text.as_str(),
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                ("api", "coord", Some("refunds"), "Done.\nTwo commits."),
                ("coord", "api", Some("refunds"), "Thanks"),
                ("boss", "coord", Some("refunds"), "How far?"),
                ("boss", "solo", None, "Hello"),
                ("old-one", "nobody", Some("sales"), "Anyone?"),
            ]
        );
        assert!(!more && found.iter().all(|m| m.state == Delivery::Sent));
        assert_eq!(found[4].to.session_id, None);
        // Only the newest, and nothing past the days kept.
        let (newest, more) = all(&store, &[], 0, 2);
        assert_eq!((newest.len(), newest[1].at, more), (2, 5, true));
        assert_eq!(all(&store, &[], 4, 10).0.len(), 2);
    }

    #[test]
    fn a_message_keeps_the_words_its_sender_gave_it() {
        let store = Store::open_in_memory().unwrap();
        for (at, summary) in [
            (1, json!("Tests pass,\n  two commits")),
            (2, json!(" ")),
            (3, json!(null)),
            (4, json!("x".repeat(MAX_SUMMARY + 9))),
        ] {
            let payload = json!({"tool_name": "SendMessage",
                "tool_input": {"to": "coord", "message": "Done.", "summary": summary}});
            put(&store, "s-api", at, "PreToolUse", &payload);
        }
        let (found, _) = all(&store, &[], 0, 10);
        assert_eq!(found[0].summary.as_deref(), Some("Tests pass, two commits"));
        assert_eq!((&found[1].summary, &found[2].summary), (&None, &None));
        assert_eq!(found[3].summary.as_ref().unwrap().len(), MAX_SUMMARY);
    }

    #[test]
    fn a_delivery_is_said_only_when_something_proves_it() {
        let store = Store::open_in_memory().unwrap();
        for at in 1..=4 {
            send(&store, "s-api", at, "coord", "ok");
        }
        send(&store, "s-api", 5, "coord", "never read");
        put(
            &store,
            "s-api",
            6,
            "PostToolUse",
            &json!({"tool_name": "SendMessage", "tool_use_id": "t1",
                "tool_response": {"success": false, "message": "no agent"}}),
        );
        put(
            &store,
            "s-api",
            7,
            "PostToolUseFailure",
            &json!({"tool_name": "SendMessage", "tool_use_id": "t2", "error": "denied"}),
        );
        // Accepted by Claude Code: in the inbox, which proves no reading.
        put(
            &store,
            "s-api",
            8,
            "PostToolUse",
            &json!({"tool_name": "SendMessage", "tool_use_id": "t4",
                "tool_response": {"success": true}}),
        );
        let arrived =
            json!({"prompt": "<cross-session-message from=\"x\">\nok\n</cross-session-message>"});
        put(&store, "s-coord", 9, "UserPromptSubmit", &arrived);
        put(&store, "s-solo", 10, "UserPromptSubmit", &arrived);
        let states: Vec<_> = all(&store, &[], 0, 10).0.iter().map(|m| m.state).collect();
        assert_eq!(
            states,
            [
                Delivery::Failed,
                Delivery::Failed,
                Delivery::Delivered,
                Delivery::Sent,
                Delivery::Sent
            ]
        );
    }

    #[test]
    fn the_reports_of_volee_are_among_them_once_they_left() {
        let store = Store::open_in_memory().unwrap();
        send(&store, "s-api", 5, "coord", "Look at this");
        let report = |id: &str, state: &str, at: i64| -> Report {
            serde_json::from_value(json!({"id": id, "parent": "s-coord", "child": "s-api",
                "what": "ended", "summary": "s", "text": "From volee: api ended its turn",
                "created_at": at, "state": state, "delivered_at": at + 1}))
            .unwrap()
        };
        let reports = [
            report("a", "delivered", 2),
            report("b", "waiting", 6),
            report("c", "not-delivered", 7),
        ];
        let (found, _) = all(&store, &reports, 0, 10);
        let said: Vec<_> = found.iter().map(|m| (m.by_volee, m.state)).collect();
        assert_eq!(
            said,
            [
                (true, Delivery::Delivered),
                (false, Delivery::Sent),
                (true, Delivery::Failed)
            ]
        );
        assert_eq!(found[0].from.name, "api");
        assert_eq!(found[0].mission.as_deref(), Some("refunds"));
    }

    #[test]
    fn what_is_resolved_does_not_grow_with_the_reports() {
        let dir = tempfile::tempdir().unwrap();
        let ignored: Vec<_> = (0..19)
            .map(|n| volee_proto::act::IgnoredProject {
                path: dir.path().join(format!("p{n}")),
                reason: None,
            })
            .collect();
        let resolved = |reports: usize| {
            let count = std::cell::Cell::new(0);
            let resolve = |path: &Path| {
                count.set(count.get() + 1);
                path.to_path_buf()
            };
            // A session is hidden by any of its places, not by the first.
            let places = |session: &str| {
                let own = |n: &str| dir.path().join(n);
                match session {
                    "s-0" => vec![own("web"), own("p3/src")],
                    _ => vec![own("web"), own("api")],
                }
            };
            let hidden = once_each(View::new(&ignored, resolve), places);
            for n in 0..reports {
                assert_eq!(hidden(&format!("s-{}", n % 5)), n % 5 == 0);
            }
            drop(hidden);
            count.get()
        };
        assert_eq!(resolved(5), 19 + 5 * 2);
        assert_eq!(resolved(400), resolved(5));
    }

    #[test]
    fn with_nothing_ignored_no_place_is_looked_for() {
        let view = View::new(&[], |_: &Path| unreachable!("nothing to resolve"));
        let hidden = once_each(view, |_| unreachable!("nothing to look for"));
        assert!(!hidden("s-api"));
    }

    #[test]
    fn a_very_long_text_is_cut_and_says_so() {
        assert_eq!(clip("é"), ("é".to_owned(), false));
        let (text, cut) = clip(&"é".repeat(MAX_TEXT + 1));
        assert_eq!((text.chars().count(), cut), (MAX_TEXT, true));
    }
}
