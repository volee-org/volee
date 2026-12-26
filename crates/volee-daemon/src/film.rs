//! `film.read`: what the agents did since a moment, for the film of the birds
//! (ADR 0054). Read from the stored hook events, the messages, the journal and
//! the closed missions when the person asks for it, never before. What none of
//! them says is not there.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use volee_proto::between::{AgentMessage, BetweenParams, Delivery, MAX_LIMIT};
use volee_proto::film::{Actor, Film, FilmParams, MAX_MOMENTS, MAX_SAID, MAX_WORDS, Moment, What};
use volee_proto::ui::{Place, Snapshot};
use volee_store::{HookEvent, Store, StoreError};

use crate::between::{People, hidden};
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

/// A request answered sooner was not waited for: a rule answered it, or the
/// agent's own permissions.
const BLINK_MS: i64 = 1_500;
/// A session nobody lists any more, that volee did not launch, is one of a
/// program unless it lasted this long.
const PASSING_MS: i64 = 60_000;
/// How far back the state at the start is looked for, in events.
const LOOK_BACK: usize = 400;

/// Answers `film.read`.
pub(crate) async fn film(shared: &Arc<Shared>, params: FilmParams) -> Result<Film, DaemonError> {
    let until = shared.now();
    let days = shared.settings.history.days;
    // The messages are read as the interface shows them.
    let limit = Some(MAX_LIMIT);
    let messages = crate::between::between(shared, BetweenParams { limit, id: None })
        .await?
        .messages;
    let snapshot = shared
        .ui
        .get()
        .and_then(|ui| ui.with_roles())
        .unwrap_or_default();
    let database = shared
        .services
        .get()
        .and_then(|services| services.database.clone())
        .ok_or_else(|| DaemonError::Unavailable("no hook event is stored here".to_owned()))?;
    let shared = Arc::clone(shared);
    blocking(move || {
        let store = Store::open(&database)?;
        let launches = crate::between::launches(&store.all_launches()?);
        let hidden = hidden(&shared, &store, &launches);
        let film = play(&store, &snapshot, &messages, params.since, until, &hidden)?;
        Ok::<_, StoreError>(Film { days, ..film })
    })
    .await?
    .map_err(|error| DaemonError::Unavailable(format!("cannot read the events: {error}")))
}

/// What one session does as its events go by.
#[derive(Default)]
struct Told {
    first: i64,
    last: i64,
    now: Option<What>,
    /// The subagents that started and did not end.
    launched: Vec<String>,
}

fn play(
    store: &Store,
    snapshot: &Snapshot,
    messages: &[AgentMessage],
    since: i64,
    until: i64,
    hidden: &dyn Fn(&str) -> bool,
) -> Result<Film, StoreError> {
    let people = People::new(snapshot, &store.all_launches()?);
    let mut moments: Vec<Moment> = Vec::new();
    let mut told: BTreeMap<String, Told> = BTreeMap::new();
    store.each_event_since(since, |event| {
        let Some(session) = event.session_id.clone() else {
            return;
        };
        let at = event.received_at;
        let seen = told.entry(session.clone()).or_insert_with(|| Told {
            first: at,
            ..Told::default()
        });
        seen.last = at;
        for what in read(&event) {
            match &what {
                What::Launched { id, .. } => seen.launched.push(id.clone()),
                What::Landed { id } => {
                    // An end without a start is one of Claude Code's own.
                    let Some(place) = seen.launched.iter().position(|l| l == id) else {
                        continue;
                    };
                    seen.launched.swap_remove(place);
                }
                What::Commit { .. } => {}
                state => {
                    if seen.now.as_ref() == Some(state) {
                        continue;
                    }
                    seen.now = Some(state.clone());
                }
            }
            moments.push(Moment {
                at,
                session_id: session.clone(),
                what,
            });
        }
    })?;
    // Who was there before, and still is: it may have done nothing since.
    for agent in snapshot.agents.iter().filter(|a| a.alive) {
        told.entry(agent.session_id.clone()).or_default();
    }
    told.retain(|session, seen| {
        let known = people.listed(session).is_some() || people.launched(session).is_some();
        (known || seen.last - seen.first >= PASSING_MS) && !hidden(session)
    });
    let missions = store.closed_missions(u32::MAX)?;
    let closed: Vec<_> = missions.iter().filter(|m| m.closed_at >= since).collect();
    let mut actors = Vec::new();
    for session in told.keys() {
        let mut actor = actor(&people, session);
        actor.at_first = before(store, session, since)?;
        actors.push(actor);
    }
    actors.retain(|a| a.at_first.is_some() || told.get(&a.session_id).is_some_and(|t| t.last > 0));
    let plays: HashMap<&str, &Actor> = actors.iter().map(|a| (a.session_id.as_str(), a)).collect();
    blinks(&mut moments);
    moments.extend(said(messages, since));
    moments.extend(merged(store, &people, since)?);
    for mission in closed {
        let of = |a: &&Actor| a.mission.as_ref() == Some(&mission.name);
        // A name can serve twice: only who was there before it was closed.
        let there = |a: &&Actor| {
            a.at_first.is_some()
                || told
                    .get(&a.session_id)
                    .is_some_and(|t| t.first > 0 && t.first <= mission.closed_at)
        };
        let mut members = actors.iter().filter(of).filter(there).collect::<Vec<_>>();
        members.sort_by_key(|a| a.place != Place::Mission);
        moments.extend(members.first().map(|chief| Moment {
            at: mission.closed_at,
            session_id: chief.session_id.clone(),
            what: What::Closed {
                mission: mission.name.clone(),
                words: line(&mission.summary),
            },
        }));
    }
    moments.retain(|m| {
        let to = match &m.what {
            What::Message { to, .. } => plays.contains_key(to.as_str()),
            _ => true,
        };
        to && m.at <= until && plays.contains_key(m.session_id.as_str())
    });
    moments.sort_by_key(|m| m.at);
    let mut film = Film {
        since,
        until,
        actors,
        moments,
        days: 0,
    };
    cut(&mut film);
    Ok(film)
}

/// Keeps the newest moments, and starts the film there.
fn cut(film: &mut Film) {
    let extra = film.moments.len().saturating_sub(MAX_MOMENTS);
    if extra == 0 {
        return;
    }
    for gone in film.moments.drain(..extra) {
        film.since = gone.at;
        let actor = film
            .actors
            .iter_mut()
            .find(|a| a.session_id == gone.session_id);
        if let Some(actor) = actor {
            match gone.what {
                What::Left | What::Closed { .. } => actor.at_first = None,
                What::Here
                | What::Working
                | What::Waiting { .. }
                | What::Resting
                | What::Failed => actor.at_first = Some(gone.what),
                _ => {}
            }
        }
    }
}

fn actor(people: &People<'_>, session: &str) -> Actor {
    let party = people.party(session);
    let (place, parent, mission) = match (people.listed(session), people.launched(session)) {
        (Some(agent), _) => (agent.place, agent.parent.clone(), agent.mission.clone()),
        (None, Some(launch)) => (launch.kind, launch.parent.clone(), launch.mission.clone()),
        (None, None) => (Place::Own, None, None),
    };
    Actor {
        session_id: session.to_owned(),
        name: party.name,
        place,
        parent,
        mission,
        at_first: None,
    }
}

/// What the session was doing at `since`; `None` when it was not there.
fn before(store: &Store, session: &str, since: i64) -> Result<Option<What>, StoreError> {
    let mut found = None;
    let mut looked = 0;
    store.each_event_before(session, since, |event| {
        looked += 1;
        let state = read(&event).into_iter().find(|what| {
            !matches!(
                what,
                What::Launched { .. } | What::Landed { .. } | What::Commit { .. }
            )
        });
        found = state;
        found.is_none() && looked < LOOK_BACK
    })?;
    if found.is_none() && looked > 0 {
        found = Some(What::Here);
    }
    Ok(found.filter(|what| *what != What::Left))
}

/// What a stored event says of its session.
fn read(event: &HookEvent) -> Vec<What> {
    let payload: Value = serde_json::from_str(&event.payload).unwrap_or(Value::Null);
    let text = |key: &str| payload.get(key).and_then(Value::as_str);
    let tool = text("tool_name").unwrap_or_default();
    // A subagent's hooks carry the session's id and its own.
    if let Some(id) = text("agent_id") {
        return match event.event.as_str() {
            "SubagentStart" => vec![What::Launched {
                id: id.to_owned(),
                kind: text("agent_type").unwrap_or("subagent").to_owned(),
            }],
            "SubagentStop" => vec![What::Landed { id: id.to_owned() }],
            _ => Vec::new(),
        };
    }
    match event.event.as_str() {
        "SessionStart" => vec![What::Here],
        "SessionEnd" => vec![What::Left],
        "Stop" => vec![What::Resting],
        "StopFailure" => vec![What::Failed],
        "PreToolUse" if tool == "AskUserQuestion" => vec![What::Waiting {
            words: question(&payload),
        }],
        "PermissionRequest" if tool == "AskUserQuestion" => Vec::new(),
        "PermissionRequest" => vec![What::Waiting {
            words: line(&asked(tool, &payload)),
        }],
        "PostToolUse" => {
            let commit = commit(tool, &payload).map(|words| What::Commit { words });
            [What::Working].into_iter().chain(commit).collect()
        }
        "UserPromptSubmit" | "PreToolUse" | "PostToolUseFailure" => vec![What::Working],
        _ => Vec::new(),
    }
}

fn question(payload: &Value) -> String {
    let first = payload.pointer("/tool_input/questions/0/question");
    line(first.and_then(Value::as_str).unwrap_or("a question"))
}

fn asked(tool: &str, payload: &Value) -> String {
    let input = payload.get("tool_input");
    let about = ["command", "file_path", "url", "pattern"]
        .iter()
        .find_map(|key| input?.get(key)?.as_str());
    about.map_or_else(|| tool.to_owned(), |about| format!("{tool}: {about}"))
}

/// The subject of the commit a command made, from the line git writes when it
/// did: `[branch 1a2b3c4] subject`. A quiet commit says nothing, and is not
/// guessed.
fn commit(tool: &str, payload: &Value) -> Option<String> {
    let command = payload.pointer("/tool_input/command")?.as_str()?;
    if tool != "Bash" || !command.contains("git") || !command.contains("commit") {
        return None;
    }
    let said = payload.pointer("/tool_response/stdout")?.as_str()?;
    said.lines().find_map(|said| {
        let (head, subject) = said.trim().strip_prefix('[')?.split_once("] ")?;
        let (_, id) = head.rsplit_once(' ')?;
        let is_id = id.len() >= 7 && id.chars().all(|c| c.is_ascii_hexdigit());
        is_id.then(|| line(subject))
    })
}

/// Leaves out a request that was answered at once.
fn blinks(moments: &mut Vec<Moment>) {
    let mut asked: HashMap<String, (usize, i64)> = HashMap::new();
    let mut out: Vec<usize> = Vec::new();
    for (place, moment) in moments.iter().enumerate() {
        match &moment.what {
            What::Waiting { .. } => {
                asked.insert(moment.session_id.clone(), (place, moment.at));
            }
            What::Working | What::Resting => {
                if let Some((first, at)) = asked.remove(&moment.session_id)
                    && moment.at - at < BLINK_MS
                {
                    out.push(first);
                }
            }
            _ => {}
        }
    }
    let mut place = 0;
    moments.retain(|_| {
        place += 1;
        !out.contains(&(place - 1))
    });
}

fn said(messages: &[AgentMessage], since: i64) -> impl Iterator<Item = Moment> + '_ {
    messages
        .iter()
        .filter(move |m| m.at >= since && m.state != Delivery::Failed)
        .filter_map(|m| {
            Some(Moment {
                at: m.at,
                session_id: m.from.session_id.clone()?,
                what: What::Message {
                    id: m.id.clone(),
                    to: m.to.session_id.clone()?,
                    words: excerpt(&m.text, MAX_SAID),
                },
            })
        })
}

/// The merges of the journal, for the session that had the branch.
fn merged(store: &Store, people: &People<'_>, since: i64) -> Result<Vec<Moment>, StoreError> {
    let merges = store
        .journal(2_000)?
        .into_iter()
        .filter(|entry| entry.kind == "merge" && entry.ok && entry.at >= since);
    Ok(merges
        .filter_map(|entry| {
            let repo = Path::new(&entry.repo);
            let launched = people.launches.iter().rev().find(|l| {
                let branch = l.branch.as_ref().map(|b| b.name.as_str());
                branch == Some(&entry.branch) && l.cwd == repo
            });
            let listed = || {
                let name = repo.file_name().and_then(|n| n.to_str());
                let mut agents = people.agents().iter();
                agents.find(|a| {
                    a.branch.as_deref() == Some(&entry.branch) && a.repo.as_deref() == name
                })
            };
            let session = launched
                .and_then(|l| l.session_id.clone())
                .or_else(|| listed().map(|a| a.session_id.clone()))?;
            Some(Moment {
                at: entry.at,
                session_id: session,
                what: What::Merged {
                    words: line(&entry.message),
                },
            })
        })
        .collect())
}

/// The first [`MAX_WORDS`] characters, on one line.
fn line(text: &str) -> String {
    excerpt(text, MAX_WORDS)
}

/// The start of a text, on one line.
fn excerpt(text: &str, most: usize) -> String {
    let start: String = text.trim_start().chars().take(most * 4).collect();
    let words = start.split_whitespace().collect::<Vec<_>>().join(" ");
    words.chars().take(most).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use volee_proto::between::Party;
    use volee_proto::ui::UiAgent;
    use volee_store::{NewHookEvent, NewJournalEntry};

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

    fn listed(id: &str) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            name: Some(id.to_owned()),
            branch: Some(format!("feat/{id}")),
            repo: Some("shop".to_owned()),
            alive: true,
            ..UiAgent::default()
        }
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            agents: vec![listed("api"), listed("web")],
            ..Snapshot::default()
        }
    }

    fn since(store: &Store, at: i64) -> Film {
        play(store, &snapshot(), &[], at, 1_000_000, &|_| false).unwrap()
    }

    fn of(film: &Film, session: &str) -> Vec<(i64, What)> {
        let its = film.moments.iter().filter(|m| m.session_id == session);
        its.map(|m| (m.at, m.what.clone())).collect()
    }

    #[test]
    fn a_turn_is_told_once_with_its_question_its_commit_and_its_subagent() {
        let store = Store::open_in_memory().unwrap();
        put(&store, "api", 10, "Stop", &json!({}));
        put(&store, "api", 100, "UserPromptSubmit", &json!({}));
        put(
            &store,
            "api",
            110,
            "PreToolUse",
            &json!({"tool_name": "Read"}),
        );
        let run = json!({"tool_name": "Bash",
            "tool_input": {"command": "git commit -m x"},
            "tool_response": {"stdout": "[feat/api 1a2b3c4] feat: add  refunds\n 1 file changed"}});
        put(&store, "api", 120, "PostToolUse", &run);
        let sub = json!({"agent_id": "a1", "agent_type": "Explore"});
        put(&store, "api", 130, "SubagentStart", &sub);
        put(&store, "api", 131, "Stop", &json!({"agent_id": "a1"}));
        put(&store, "api", 140, "SubagentStop", &sub);
        put(
            &store,
            "api",
            141,
            "SubagentStop",
            &json!({"agent_id": "own"}),
        );
        let ask = json!({"tool_name": "AskUserQuestion",
            "tool_input": {"questions": [{"question": "Which\nindex?"}]}});
        put(&store, "api", 200, "PreToolUse", &ask);
        put(&store, "api", 201, "PermissionRequest", &ask);
        put(&store, "api", 9_000, "PostToolUse", &ask);
        put(&store, "api", 9_100, "Stop", &json!({}));
        let film = since(&store, 50);
        let words = |s: &str| s.to_owned();
        assert_eq!(
            of(&film, "api"),
            [
                (100, What::Working),
                (
                    120,
                    What::Commit {
                        words: words("feat: add refunds")
                    }
                ),
                (
                    130,
                    What::Launched {
                        id: words("a1"),
                        kind: words("Explore")
                    }
                ),
                (140, What::Landed { id: words("a1") }),
                (
                    200,
                    What::Waiting {
                        words: words("Which index?")
                    }
                ),
                (9_000, What::Working),
                (9_100, What::Resting),
            ]
        );
        assert_eq!(film.actors.len(), 1, "no event ever came from web");
        assert_eq!(film.actors[0].at_first, Some(What::Resting));
    }

    #[test]
    fn what_a_rule_allowed_at_once_did_not_wait() {
        let store = Store::open_in_memory().unwrap();
        let bash = json!({"tool_name": "Bash", "tool_input": {"command": "ls"}});
        put(&store, "api", 100, "PermissionRequest", &bash);
        put(&store, "api", 400, "PostToolUse", &bash);
        put(&store, "api", 500, "PermissionRequest", &bash);
        put(&store, "api", 5_000, "PostToolUse", &bash);
        let film = since(&store, 50);
        let words = "Bash: ls".to_owned();
        assert_eq!(
            of(&film, "api"),
            [
                (400, What::Working),
                (500, What::Waiting { words }),
                (5_000, What::Working)
            ]
        );
    }

    #[test]
    fn a_session_that_only_passed_or_was_ignored_has_no_part() {
        let store = Store::open_in_memory().unwrap();
        for (session, at) in [("bar", 100), ("bar", 900), ("tab", 100), ("tab", 90_000)] {
            put(&store, session, at, "UserPromptSubmit", &json!({}));
        }
        let film = since(&store, 50);
        let names: Vec<&str> = film.actors.iter().map(|a| a.session_id.as_str()).collect();
        assert_eq!(names, ["tab"]);
        let film = play(&store, &snapshot(), &[], 50, 1_000_000, &|_| true).unwrap();
        assert!(film.actors.is_empty() && film.moments.is_empty());
    }

    #[test]
    fn messages_and_merges_come_from_where_volee_wrote_them() {
        let store = Store::open_in_memory().unwrap();
        put(&store, "api", 10, "Stop", &json!({}));
        put(&store, "web", 10, "Stop", &json!({}));
        for (branch, ok) in [("feat/api", true), ("feat/web", false), ("other", true)] {
            store
                .journal_add(&NewJournalEntry {
                    at: 300,
                    repo: "/code/shop",
                    branch,
                    tip: "abc",
                    kind: "merge",
                    ok,
                    automatic: false,
                    message: "merged",
                })
                .unwrap();
        }
        let party = |id: &str| Party {
            name: id.to_owned(),
            session_id: Some(id.to_owned()),
        };
        let message = |id: &str, to: &str, state| AgentMessage {
            id: id.to_owned(),
            at: 200,
            from: party("api"),
            to: party(to),
            text: "\n Done.\nMore.".to_owned(),
            state,
            ..AgentMessage::default()
        };
        let messages = [
            message("m1", "web", Delivery::Sent),
            message("m2", "web", Delivery::Failed),
            message("m3", "gone", Delivery::Sent),
        ];
        let film = play(&store, &snapshot(), &messages, 50, 1_000, &|_| false).unwrap();
        let sent = What::Message {
            id: "m1".to_owned(),
            to: "web".to_owned(),
            words: "Done. More.".to_owned(),
        };
        assert_eq!(
            excerpt(&"é ".repeat(5_000), MAX_SAID).chars().count(),
            MAX_SAID
        );
        let words = "merged".to_owned();
        assert_eq!(
            of(&film, "api"),
            [(200, sent), (300, What::Merged { words })]
        );
        assert_eq!(of(&film, "web").len(), 0);
    }

    #[test]
    fn too_much_starts_later_with_everybody_as_they_were() {
        let store = Store::open_in_memory().unwrap();
        for n in 0..i64::try_from(MAX_MOMENTS).unwrap() {
            let event = if n % 2 == 0 {
                "UserPromptSubmit"
            } else {
                "Stop"
            };
            put(&store, "api", 100 + n, event, &json!({}));
        }
        put(&store, "web", 100_000, "SessionStart", &json!({}));
        let film = since(&store, 50);
        assert_eq!((film.moments.len(), film.since), (MAX_MOMENTS, 100));
        let api = film.actors.iter().find(|a| a.session_id == "api").unwrap();
        assert_eq!(api.at_first, Some(What::Working));
    }
}
