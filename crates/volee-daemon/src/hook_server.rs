//! The hook server: receives the events Claude Code posts through
//! `http` hooks and stores them.
//!
//! It decides nothing by itself. Every authenticated request whose body is a
//! JSON object is stored as received and answered with an empty `200`, which
//! Claude Code reads as "no opinion": the session goes on as if the hook did
//! not exist. Two requests are the exception when the person can decide in the
//! interface: a `PermissionRequest` (`/hooks/PermissionRequest`, for a tool
//! and for `AskUserQuestion`, whose dialog Claude Code shows meanwhile) and,
//! for a connection written before 0.20.0, the `PreToolUse` of
//! `AskUserQuestion` (`/decide/AskUserQuestion`) are held until they do (see
//! `decisions.rs`). A request
//! without the token is refused with `401`, a body that is not a JSON object
//! with `400`. Claude Code treats any non-2xx answer, a
//! refused connection and a timeout alike as a non-blocking error for these
//! hooks, so a failure here never stops a session.
//!
//! The server listens on the loopback interface only, and every hook request
//! carries the per-install token in an `Authorization: Bearer` header.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use tokio::net::TcpListener;
use volee_store::{NewHookEvent, Store};

use crate::decisions::{DecisionKind, Held, HoldSettings, Observed, Origin};
use crate::error::DaemonError;

/// The biggest request body the server reads: a transcript excerpt or a long
/// tool result can be large, but never this large.
const MAX_BODY: usize = 8 * 1024 * 1024;

/// How the hook server is set up.
#[derive(Clone, Debug)]
pub struct HookServerConfig {
    /// Where it listens. Must be a loopback address.
    pub addr: SocketAddr,
    /// The token every request must carry.
    pub token: String,
    /// The SQLite database the events go to.
    pub database: PathBuf,
    /// How long permission requests and questions are held.
    pub hold: HoldSettings,
}

/// Binds the listener of `config`, refusing an address that is not loopback.
pub async fn bind(config: &HookServerConfig) -> Result<TcpListener, DaemonError> {
    if !config.addr.ip().is_loopback() {
        return Err(DaemonError::Unavailable(format!(
            "the hook server only listens on the loopback interface, not on {}",
            config.addr.ip()
        )));
    }
    TcpListener::bind(config.addr).await.map_err(|error| {
        DaemonError::Unavailable(format!(
            "cannot listen for hooks on {}: {error}; set another `[hooks] port`",
            config.addr
        ))
    })
}

/// Serves hook requests on `listener` until the future is dropped.
pub async fn serve(listener: TcpListener, token: String, store: Store) -> std::io::Result<()> {
    axum::serve(listener, router(token, store, None)).await
}

/// Serves hook requests, holding the permissions and questions the person can
/// decide when `services` are given.
pub(crate) async fn serve_with(
    listener: TcpListener,
    token: String,
    store: Store,
    services: Option<crate::services::Services>,
) -> std::io::Result<()> {
    axum::serve(listener, router(token, store, services.as_ref())).await
}

#[derive(Clone)]
struct Shared {
    token: Arc<str>,
    store: Arc<Mutex<Store>>,
    /// Told when an event is stored, so that the agents are read again now.
    agents: Option<Arc<crate::agents_view::Agents>>,
    /// The held requests; without the services nobody could decide, so
    /// nothing is held.
    decisions: Option<Arc<crate::decisions::Decisions>>,
    /// The rules, which say how long a question is held in each repository.
    rules: Option<Arc<crate::rules::RulesService>>,
    /// Where the notices of roles wait, and the journal that says when they
    /// leave.
    notices: Option<PathBuf>,
    /// Where the reports to parents wait (ADR 0030).
    reports: Option<PathBuf>,
    actions: Option<Arc<crate::actions::Actions>>,
}

/// How long the rules of the repository of `session_id` hold a question,
/// when they can say.
async fn question_delay(shared: &Shared, session_id: &str) -> Option<std::time::Duration> {
    let rules = shared.rules.clone()?;
    let root = shared
        .agents
        .as_ref()
        .and_then(|agents| agents.peek())
        .and_then(|view| {
            view.agents
                .into_iter()
                .find(|agent| agent.session_id == session_id)
        })
        .and_then(|agent| agent.repo.map(|repo| repo.root));
    tokio::task::spawn_blocking(move || rules.info(root.as_deref()).held_question_timeout)
        .await
        .ok()
}

fn router(token: String, store: Store, services: Option<&crate::services::Services>) -> Router {
    let shared = Shared {
        token: token.into(),
        store: Arc::new(Mutex::new(store)),
        agents: services.map(|s| Arc::clone(&s.agents)),
        decisions: services.map(|s| Arc::clone(&s.decisions)),
        rules: services.and_then(crate::services::Services::rules),
        notices: services.and_then(|s| s.notices_file.clone()),
        reports: services.and_then(|s| s.reports_file.clone()),
        actions: services.and_then(|s| s.actions.clone()),
    };
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/hooks/{event}", post(hook))
        .route("/decide/{tool}", post(decide))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(shared)
}

#[allow(clippy::too_many_lines)] // One path from the event to its answer.
async fn hook(
    State(shared): State<Shared>,
    Path(path_event): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &shared.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Ok(payload) = std::str::from_utf8(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(mut event) = describe(&path_event, payload) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    // A project the person ignores: nothing is stored, nothing is held, so
    // Claude Code asks in its own terminal as if volee were not there.
    if event
        .cwd
        .as_deref()
        .is_some_and(|cwd| ignores(&shared, std::path::Path::new(cwd)))
    {
        return StatusCode::OK.into_response();
    }
    if event.event == "SessionStart" {
        add_pane_variables(&mut event.payload, &headers);
        add_job_dir(&mut event.payload, &headers);
    }
    let store = Arc::clone(&shared.store);
    let name = event.event.clone();
    let session = event.session_id.clone();
    let prompt = prompt_of(&name, payload);
    let stored = tokio::task::spawn_blocking(move || {
        let store = store.lock().unwrap_or_else(PoisonError::into_inner);
        store.append_hook_event(&event)?;
        // Before the interfaces look again: what it answers is gone with it.
        let said = event.session_id.zip(prompt);
        Ok::<_, volee_store::StoreError>(said.and_then(|(session, prompt)| {
            crate::questions::feedback::heard(&store, &session, &prompt, now_millis())
        }))
    })
    .await;
    let taken = match stored {
        Ok(Ok(taken)) => taken,
        Ok(Err(error)) => {
            tracing::error!(%error, "cannot store a hook event");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        Err(error) => {
            tracing::error!(%error, "the hook storing task failed");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    if let Some(agents) = &shared.agents {
        agents.nudge();
    }
    if let Some(session) = &session {
        compare(&shared, session, &name, payload);
    }
    crate::proof::observe(shared.actions.as_ref(), &name, payload, now_millis());
    // A role the person gave, and the reports on the agents under this
    // session, wait for a turn of it: this hook answer carries them, once.
    // A subagent's hooks have the session's id too, but their answers go to
    // the subagent: the words wait for the session itself.
    let own = session.as_deref().filter(|_| !of_a_subagent(payload));
    // What goes with a question is read with its answer only: the hook of the
    // answer carries it.
    let own = if name == "PreToolUse" && asks(payload) {
        hold_back(&shared, own);
        None
    } else {
        own
    };
    let context: Vec<String> = [
        role_notice(&shared, own, &name),
        child_reports(&shared, own, &name),
        aside(&shared, own, &name),
        taken,
    ]
    .into_iter()
    .flatten()
    .collect();
    // Only the four hooks of `notices::HOOKS` carry words, and a
    // `PermissionRequest` is not one of them.
    let plain = || {
        if context.is_empty() {
            return StatusCode::OK.into_response();
        }
        Json(serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": name,
                "additionalContext": context.join("\n\n"),
            }
        }))
        .into_response()
    };
    let Some(decisions) = &shared.decisions else {
        return plain();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else {
        return plain();
    };
    let text = |key: &str| value.get(key).and_then(serde_json::Value::as_str);
    decisions.observe(&Observed {
        event: &name,
        session_id: text("session_id"),
        agent_id: text("agent_id"),
        tool_name: text("tool_name"),
        tool_input: value.get("tool_input"),
    });
    if name != "PermissionRequest" {
        return plain();
    }
    let (Some(session_id), Some(tool_name)) = (text("session_id"), text("tool_name")) else {
        return StatusCode::OK.into_response();
    };
    // A plan needs an `updatedInput` the card cannot build: the terminal
    // keeps it.
    if tool_name == "ExitPlanMode" {
        return StatusCode::OK.into_response();
    }
    // A question is held like a permission: Claude Code shows its dialog
    // meanwhile, and whoever answers first wins (ADR 0027).
    let kind = if tool_name == "AskUserQuestion" {
        let asked = value
            .pointer("/tool_input/questions")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|questions| !questions.is_empty());
        if !asked {
            return StatusCode::OK.into_response();
        }
        DecisionKind::Question
    } else {
        DecisionKind::Permission
    };
    let held = Held {
        origin: Origin::PermissionRequest,
        delay: None,
        kind,
        session_id: session_id.to_owned(),
        agent_id: text("agent_id").map(str::to_owned),
        tool_name: tool_name.to_owned(),
        tool_input: value.get("tool_input").cloned().unwrap_or_default(),
        suggestions: value
            .get("permission_suggestions")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default(),
    };
    answer(decisions.hold(held).await)
}

/// Whether a hook is of a tool whose call waits for the person.
fn asks(payload: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(payload).is_ok_and(|value| {
        value
            .get("tool_name")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|tool| crate::reports::ASKING.contains(&tool))
    })
}

/// Says of the reports that wait for `session` that they wait for its answer.
fn hold_back(shared: &Shared, session: Option<&str>) {
    let (Some(path), Some(session)) = (shared.reports.as_deref(), session) else {
        return;
    };
    let held = crate::reports::update(path, |file| ((), file.hold_back(session, now_millis())));
    if let Err(error) = held {
        tracing::warn!(%error, "cannot say that a report waits for an answer");
    }
}

/// The words of a prompt the session itself got, when this hook is of one.
fn prompt_of(event: &str, payload: &str) -> Option<String> {
    if event != "UserPromptSubmit" || of_a_subagent(payload) {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    value.get("prompt")?.as_str().map(str::to_owned)
}

/// Whether a hook was sent from within a subagent.
fn of_a_subagent(payload: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(payload)
        .is_ok_and(|value| value.get("agent_id").is_some_and(|id| !id.is_null()))
}

/// The words of the notice that waits for `session`, when `event` may carry
/// them; the journal says it left.
fn role_notice(shared: &Shared, session: Option<&str>, event: &str) -> Option<String> {
    let (path, session) = (shared.notices.as_deref()?, session?);
    let (taken, notice) = crate::notices::take(path, session, event, now_millis())?;
    let name = notice.name.clone().unwrap_or_else(|| session.to_owned());
    let (ok, said, text) = match taken {
        crate::notices::Taken::Text(text) => (
            true,
            format!("role told: delivered (hook {event})"),
            Some(text),
        ),
        crate::notices::Taken::Expired => (
            false,
            "role told: not delivered, it waited 24 hours for a turn".to_owned(),
            None,
        ),
    };
    if let Some(actions) = &shared.actions {
        actions.note(&volee_store::NewJournalEntry {
            at: now_millis(),
            repo: "",
            branch: &name,
            tip: "",
            kind: "role",
            ok,
            automatic: true,
            message: &said,
        });
    }
    text
}

/// Compares, once the hook is answered, what the workers of a mission change:
/// the words wait for the next hooks.
fn compare(shared: &Shared, session: &str, event: &str, payload: &str) {
    let tool = serde_json::from_str::<serde_json::Value>(payload)
        .ok()
        .and_then(|value| Some(value.get("tool_name")?.as_str()?.to_owned()));
    if !crate::overlap::may_have_written(event, tool.as_deref()) {
        return;
    }
    let Some(dir) = shared.notices.as_deref().and_then(std::path::Path::parent) else {
        return;
    };
    let (dir, session) = (dir.to_owned(), session.to_owned());
    let (store, actions) = (Arc::clone(&shared.store), shared.actions.clone());
    tokio::task::spawn_blocking(move || {
        let seated = {
            let store = store.lock().unwrap_or_else(PoisonError::into_inner);
            crate::overlap::seated(&store)
        };
        let at = now_millis();
        for said in crate::overlap::check(&seated, &dir, &session, at) {
            if let Some(actions) = &actions {
                said.note(actions, at);
            }
        }
    });
}

/// What the mission has to say to `session` (ADR 0050).
fn aside(shared: &Shared, session: Option<&str>, event: &str) -> Option<String> {
    let file = shared.notices.as_ref()?;
    let file = file.with_file_name(crate::asides::FILE);
    crate::asides::take(&file, session?, event, now_millis())
}

/// The reports that wait for `session`, as a parent, when `event` may carry
/// them; the journal says they left.
fn child_reports(shared: &Shared, session: Option<&str>, event: &str) -> Option<String> {
    if !crate::reports::HOOKS.contains(&event) {
        return None;
    }
    let (path, session) = (shared.reports.as_deref()?, session?);
    let now = now_millis();
    let program = crate::reports::program();
    let (text, taken) = crate::reports::update(path, |file| {
        let taken = file.take(session, event, &program, now);
        let changed = taken.is_some();
        (taken, changed)
    })
    // Not marked as handed over: it is not, or each hook would carry it.
    .ok()??;
    if let Some(actions) = &shared.actions {
        for report in &taken {
            crate::reports::note(
                actions,
                report,
                now,
                true,
                &format!("delivered (hook {event})"),
            );
        }
    }
    Some(text)
}

/// Whether the person asked volee to ignore the project `cwd` is in.
fn ignores(shared: &Shared, cwd: &std::path::Path) -> bool {
    shared
        .agents
        .as_ref()
        .is_some_and(|agents| agents.ignored().covers(cwd))
}

/// Puts the pane variables the `SessionStart` command sends as headers into
/// the stored payload, under `volee_pane`.
fn add_pane_variables(payload: &mut String, headers: &HeaderMap) {
    let found: serde_json::Map<String, serde_json::Value> = volee_proto::ui::PANE_VARIABLES
        .iter()
        .filter_map(|variable| {
            let value = headers
                .get(volee_proto::ui::pane_header(variable))?
                .to_str()
                .ok()?;
            (!value.is_empty()).then(|| ((*variable).to_owned(), value.into()))
        })
        .collect();
    if found.is_empty() {
        return;
    }
    if let Ok(serde_json::Value::Object(mut fields)) = serde_json::from_str(payload) {
        fields.insert("volee_pane".to_owned(), found.into());
        *payload = serde_json::Value::Object(fields).to_string();
    }
}

/// Puts the folder Claude Code gave the session for its temporary files, which the
/// `SessionStart` command sends as a header, into the stored payload, under
/// `volee_job_dir`. Only a whole path: anything else is not kept.
fn add_job_dir(payload: &mut String, headers: &HeaderMap) {
    let folder = headers
        .get(volee_proto::tune::JOB_DIR_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|folder| std::path::Path::new(folder).is_absolute());
    let Some(folder) = folder else {
        return;
    };
    if let Ok(serde_json::Value::Object(mut fields)) = serde_json::from_str(payload) {
        fields.insert("volee_job_dir".to_owned(), folder.into());
        *payload = serde_json::Value::Object(fields).to_string();
    }
}

/// The `PreToolUse` of `AskUserQuestion`, held for an answer. It is not
/// stored: the generic `PreToolUse` hook of the same call is.
async fn decide(
    State(shared): State<Shared>,
    Path(tool): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if !authorized(&headers, &shared.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let (Some(decisions), "AskUserQuestion") = (&shared.decisions, tool.as_str()) else {
        return StatusCode::OK.into_response();
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if value
        .get("cwd")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|cwd| ignores(&shared, std::path::Path::new(cwd)))
    {
        return StatusCode::OK.into_response();
    }
    let text = |key: &str| value.get(key).and_then(serde_json::Value::as_str);
    let input = value.get("tool_input").cloned().unwrap_or_default();
    let (Some(session_id), true, true) = (
        text("session_id"),
        text("tool_name") == Some("AskUserQuestion"),
        input
            .get("questions")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|questions| !questions.is_empty()),
    ) else {
        return StatusCode::OK.into_response();
    };
    let delay = question_delay(&shared, session_id).await;
    answer(
        decisions
            .hold(Held {
                origin: Origin::PreToolUse,
                delay,
                kind: DecisionKind::Question,
                session_id: session_id.to_owned(),
                agent_id: text("agent_id").map(str::to_owned),
                tool_name: "AskUserQuestion".to_owned(),
                tool_input: input,
                suggestions: Vec::new(),
            })
            .await,
    )
}

/// A held request's answer: the body, or an empty `200` for "no opinion".
fn answer(body: Option<serde_json::Value>) -> Response {
    match body {
        Some(body) => Json(body).into_response(),
        None => StatusCode::OK.into_response(),
    }
}

/// The row for a payload, or `None` when the body is not a JSON object or
/// the event name in the path is not a plain word.
fn describe(path_event: &str, payload: &str) -> Option<NewHookEvent> {
    if path_event.is_empty()
        || path_event.len() > 64
        || !path_event.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    let object = value.as_object()?;
    let text = |key: &str| {
        object
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    Some(NewHookEvent {
        received_at: now_millis(),
        // The payload names its own event; the path is the fallback.
        event: text("hook_event_name").unwrap_or_else(|| path_event.to_owned()),
        session_id: text("session_id"),
        cwd: text("cwd"),
        payload: unsaid(object).unwrap_or_else(|| payload.to_owned()),
    })
}

/// The fields of a hook that are a text of the conversation and that volee reads
/// nothing in: the summary a compaction made (`PostCompact`) and the words the
/// person gave it (`PreCompact`). They are never stored (ADR 0079, 5.1).
const UNSAID: [&str; 2] = ["compact_summary", "custom_instructions"];

/// The payload without those fields, when it has one of them.
fn unsaid(object: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    UNSAID.iter().any(|key| object.contains_key(*key)).then(|| {
        let mut kept = object.clone();
        for key in UNSAID {
            kept.remove(key);
        }
        serde_json::Value::Object(kept).to_string()
    })
}

fn authorized(headers: &HeaderMap, token: &str) -> bool {
    let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Some(given) = value.strip_prefix("Bearer ") else {
        return false;
    };
    same(given.as_bytes(), token.as_bytes())
}

/// Compares two byte strings without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0_u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_a_start_names_is_kept_only_as_a_whole_path() {
        let with = |folder: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(volee_proto::tune::JOB_DIR_HEADER, folder.parse().unwrap());
            let mut payload = r#"{"session_id":"s1"}"#.to_owned();
            add_job_dir(&mut payload, &headers);
            let payload: serde_json::Value = serde_json::from_str(&payload).unwrap();
            payload.get("volee_job_dir").cloned()
        };
        assert_eq!(
            with("/home/p/.claude/jobs/0a1b2c3d"),
            Some("/home/p/.claude/jobs/0a1b2c3d".into())
        );
        assert_eq!(with("jobs/0a1b2c3d"), None);
        // No header: the payload is left as it came.
        let mut payload = r#"{"session_id":"s1"}"#.to_owned();
        add_job_dir(&mut payload, &HeaderMap::new());
        assert_eq!(payload, r#"{"session_id":"s1"}"#);
    }

    #[test]
    fn the_payload_names_the_event_the_session_and_the_directory() {
        let event = describe(
            "PreToolUse",
            r#"{"hook_event_name":"PreToolUse","session_id":"s1","cwd":"/work","tool_name":"Bash"}"#,
        )
        .unwrap();
        assert_eq!(event.event, "PreToolUse");
        assert_eq!(event.session_id.as_deref(), Some("s1"));
        assert_eq!(event.cwd.as_deref(), Some("/work"));
        assert!(event.payload.contains("Bash"), "the raw payload is kept");
    }

    #[test]
    fn the_summary_of_a_compaction_is_never_stored() {
        let event = describe(
            "PostCompact",
            r#"{"hook_event_name":"PostCompact","session_id":"s1","trigger":"auto","compact_summary":"what was said"}"#,
        )
        .unwrap();
        assert!(!event.payload.contains("what was said"));
        assert!(event.payload.contains(r#""trigger":"auto""#));
        let event = describe(
            "PreCompact",
            r#"{"session_id":"s1","trigger":"manual","custom_instructions":"keep the names"}"#,
        )
        .unwrap();
        assert!(!event.payload.contains("keep the names"));
        assert!(event.payload.contains("manual"));
    }

    #[test]
    fn the_path_names_the_event_when_the_payload_does_not() {
        let event = describe("Stop", r#"{"session_id":"s1"}"#).unwrap();
        assert_eq!(event.event, "Stop");
    }

    #[test]
    fn what_is_not_a_json_object_or_a_plain_event_name_is_refused() {
        assert!(describe("Stop", "not json").is_none());
        assert!(describe("Stop", "[1]").is_none());
        assert!(describe("Stop", "\"text\"").is_none());
        assert!(describe("", "{}").is_none());
        assert!(describe("a/b", "{}").is_none());
        assert!(describe("x y", "{}").is_none());
    }

    #[test]
    fn only_the_exact_bearer_token_is_authorized() {
        let with = |value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::AUTHORIZATION, value.parse().unwrap());
            headers
        };
        assert!(authorized(&with("Bearer secret"), "secret"));
        assert!(!authorized(&with("Bearer secre"), "secret"));
        assert!(!authorized(&with("Bearer secrets"), "secret"));
        assert!(!authorized(&with("secret"), "secret"));
        assert!(!authorized(&with("bearer secret"), "secret"));
        assert!(!authorized(&HeaderMap::new(), "secret"));
    }
}
