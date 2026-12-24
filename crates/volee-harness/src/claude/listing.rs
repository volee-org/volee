//! `claude agents --json --all`: every Claude Code session on the machine.

use std::path::PathBuf;

use serde::Deserialize;
use serde_json::Value;
use volee_core::harness::{HarnessKind, SessionKey};
use volee_core::reconcile::{ListedSession, Listing};
use volee_core::state::{AgentState, InputRequest};
use volee_core::time::Timestamp;

use crate::error::ParseError;
use crate::lenient;

/// One element of the listing, as Claude Code 2.1.319 prints it.
///
/// Only `sessionId` is required. Unknown fields are ignored, and a known
/// field with an unexpected type is treated as missing.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSession {
    session_id: String,
    /// Background sessions only: the id `stop`, `rm`, `logs` and `attach`
    /// take.
    #[serde(default, deserialize_with = "lenient::optional")]
    id: Option<String>,
    #[serde(default, deserialize_with = "lenient::optional")]
    cwd: Option<PathBuf>,
    /// `interactive` or `background`.
    #[serde(default, deserialize_with = "lenient::optional")]
    kind: Option<String>,
    #[serde(default, deserialize_with = "lenient::optional")]
    name: Option<String>,
    /// Milliseconds since the Unix epoch.
    #[serde(default, deserialize_with = "lenient::optional")]
    started_at: Option<i64>,
    /// Background sessions only: `working`, `blocked`, `done`, `failed` or
    /// `stopped`.
    #[serde(default, deserialize_with = "lenient::optional")]
    state: Option<String>,
    /// Present while the process is alive.
    #[serde(default)]
    pid: Option<Value>,
    /// While the process is alive: `busy`, `waiting` or `idle`.
    #[serde(default, deserialize_with = "lenient::optional")]
    status: Option<String>,
    /// While waiting: what for, such as `permission prompt`.
    #[serde(default, deserialize_with = "lenient::optional")]
    waiting_for: Option<String>,
}

impl RawSession {
    fn into_listed(self) -> ListedSession {
        let alive = self.pid.is_some();
        ListedSession {
            state: session_state(
                self.state.as_deref(),
                self.status.as_deref(),
                self.waiting_for.as_deref(),
                alive,
            ),
            key: SessionKey::claude(self.session_id),
            name: self.name.filter(|name| !name.trim().is_empty()),
            cwd: self.cwd.unwrap_or_default(),
            alive,
            background: self.kind.as_deref() == Some("background"),
            handle: self.id.filter(|id| !id.trim().is_empty()),
            pid: self
                .pid
                .as_ref()
                .and_then(Value::as_u64)
                .and_then(|pid| u32::try_from(pid).ok()),
            started_at: self.started_at.map(Timestamp::from_millis),
        }
    }
}

/// Maps the output of `claude agents --json --all` to a [`Listing`].
///
/// Each session is keyed by its session UUID, keeps the `id` Claude Code
/// takes in its commands as its [`handle`](ListedSession::handle) (only
/// background sessions have one), is alive while it has a process id, and
/// is a background session when its kind is `background`; [`session_state`]
/// maps its state. The listing is complete (it includes finished sessions)
/// unless an element could not be read: such an element is skipped and the
/// listing is marked incomplete, so that it can never make a session look
/// gone.
pub fn parse_listing(stdout: &[u8]) -> Result<Listing, ParseError> {
    let elements: Vec<Value> = serde_json::from_slice(stdout).map_err(ParseError::Listing)?;
    let mut complete = true;
    let mut sessions = Vec::with_capacity(elements.len());
    for element in elements {
        match serde_json::from_value::<RawSession>(element) {
            Ok(raw) if !raw.session_id.trim().is_empty() => {
                let listed = raw.into_listed();
                // A conversation can be listed twice: the row of the
                // background session it started in, ended, and the
                // interactive session that resumed it in a volee host. The
                // live one is the session.
                match sessions
                    .iter_mut()
                    .find(|known: &&mut ListedSession| known.key == listed.key)
                {
                    Some(known) if listed.alive && !known.alive => *known = listed,
                    Some(_) => {}
                    None => sessions.push(listed),
                }
            }
            Ok(_) => {
                complete = false;
                tracing::warn!("skipped a Claude Code session without a session id");
            }
            Err(error) => {
                complete = false;
                tracing::warn!(%error, "skipped a Claude Code session in an unknown shape");
            }
        }
    }
    Ok(Listing {
        harness: HarnessKind::ClaudeCode,
        sessions,
        complete,
    })
}

/// Maps the state Claude Code reports for a session to volee's.
///
/// Background sessions report a `state`:
///
/// | `state` | volee state |
/// | --- | --- |
/// | `working` | working while the process is busy; idle when the process says `idle` (the session ended its turn without saying it was done: measured on 2.1.353, a coordinator showed `status: idle, state: working` for hours); stopped when no process runs |
/// | `blocked` | needs input, with `input_request` of `waitingFor`; with no `waitingFor` it is a session at rest at its prompt: idle |
/// | `done` | done while the process is alive ("ready for the next prompt"), stopped otherwise |
/// | `failed` | failed |
/// | `stopped` | stopped |
///
/// Interactive sessions report only the `status` of their process, which is
/// also the fallback for an unknown or missing `state`:
///
/// | `status` | volee state |
/// | --- | --- |
/// | `busy` | working |
/// | `waiting` | needs input, with `input_request` of `waitingFor`; with no `waitingFor`, idle |
/// | `idle` | idle |
/// | none | idle while the process is alive, stopped otherwise |
pub fn session_state(
    state: Option<&str>,
    status: Option<&str>,
    waiting_for: Option<&str>,
    alive: bool,
) -> AgentState {
    let waiting_for = waiting_for.map(str::trim).filter(|what| !what.is_empty());
    // Claude Code says `blocked` or `waiting` for a session at rest at its
    // prompt too, then with no reason: nothing is asked of the person.
    let rest = if alive {
        AgentState::Idle
    } else {
        AgentState::Stopped
    };
    let needs_input = || {
        waiting_for.map_or_else(
            || rest.clone(),
            |what| AgentState::NeedsInput {
                request: input_request(what),
            },
        )
    };
    match state.map(str::trim) {
        // `state` is what the session last said of its task; `status` is
        // what its process does now. A process at rest runs no turn.
        Some("working") => match status.map(str::trim) {
            _ if !alive => AgentState::Stopped,
            Some("idle") => AgentState::Idle,
            Some("waiting") => needs_input(),
            _ => AgentState::Working,
        },
        Some("blocked") => needs_input(),
        Some("done") if alive => AgentState::Done,
        Some("done" | "stopped") => AgentState::Stopped,
        Some("failed") => AgentState::Failed,
        _ => match status.map(str::trim) {
            Some("busy") => AgentState::Working,
            Some("waiting") => needs_input(),
            Some("idle") => AgentState::Idle,
            _ => rest,
        },
    }
}

/// Maps Claude Code's `waitingFor` text to what the session needs.
///
/// `permission prompt` is a permission (the tool is not reported), `input
/// needed` a question, `dialog open` a dialog; anything else, such as
/// `sandbox request` or `worker request`, is kept as is.
fn input_request(waiting_for: &str) -> InputRequest {
    match waiting_for.trim() {
        "permission prompt" => InputRequest::Permission { tool: None },
        "input needed" => InputRequest::Question,
        "dialog open" => InputRequest::Dialog,
        other => InputRequest::Other {
            detail: other.to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two elements shaped exactly like Claude Code 2.1.319's output (same
    /// keys and value types), with invented values.
    const SAMPLE: &str = r#"[
{"id":"7d3c1f0a","cwd":"/Users/you/work/alpha","kind":"background","startedAt":1790000000000,"sessionId":"7d3c1f0a-2b4e-4c6d-9e8f-0a1b2c3d4e5f","name":"refactor the parser","state":"done"},
{"pid":4242,"id":"c4e5a6b7","cwd":"/Users/you/work/beta/.claude/worktrees/fix-login","kind":"background","startedAt":1790000360000,"sessionId":"c4e5a6b7-8901-4cde-8f01-23456789abcd","name":"fix the login flow","status":"busy","state":"working"}
]"#;

    fn parse(json: &str) -> Listing {
        parse_listing(json.as_bytes()).unwrap()
    }

    fn only(json: &str) -> ListedSession {
        let mut listing = parse(json);
        assert_eq!(listing.sessions.len(), 1, "{listing:?}");
        listing.sessions.remove(0)
    }

    fn needs(request: InputRequest) -> AgentState {
        AgentState::NeedsInput { request }
    }

    #[test]
    fn an_adopted_conversation_is_its_live_session() {
        // As measured: the ended background row, then the interactive
        // session that resumed it in a volee host.
        let session = only(
            r#"[
              {"id":"35edc1ef","sessionId":"35edc1ef-e6d0-47d0-b4f2-23d17a703eac","kind":"background","state":"done","cwd":"/work/alpha"},
              {"sessionId":"35edc1ef-e6d0-47d0-b4f2-23d17a703eac","kind":"interactive","pid":7819,"status":"idle","cwd":"/work/alpha"}
            ]"#,
        );
        assert!(session.alive);
        assert!(!session.background);
        assert_eq!(session.state, AgentState::Idle);
    }

    #[test]
    fn maps_elements_shaped_like_claude_output() {
        let listing = parse(SAMPLE);
        assert_eq!(listing.harness, HarnessKind::ClaudeCode);
        assert!(listing.complete);
        assert_eq!(
            listing.sessions,
            [
                ListedSession {
                    key: SessionKey::claude("7d3c1f0a-2b4e-4c6d-9e8f-0a1b2c3d4e5f"),
                    name: Some("refactor the parser".into()),
                    cwd: "/Users/you/work/alpha".into(),
                    state: AgentState::Stopped,
                    alive: false,
                    background: true,
                    handle: Some("7d3c1f0a".into()),
                    pid: None,
                    started_at: Some(Timestamp::from_millis(1_790_000_000_000)),
                },
                ListedSession {
                    key: SessionKey::claude("c4e5a6b7-8901-4cde-8f01-23456789abcd"),
                    name: Some("fix the login flow".into()),
                    cwd: "/Users/you/work/beta/.claude/worktrees/fix-login".into(),
                    state: AgentState::Working,
                    alive: true,
                    background: true,
                    handle: Some("c4e5a6b7".into()),
                    pid: Some(4242),
                    started_at: Some(Timestamp::from_millis(1_790_000_360_000)),
                },
            ]
        );
    }

    #[test]
    fn maps_interactive_sessions_by_process_status() {
        let session = |status: &str| {
            only(&format!(
                r#"[{{"pid":1,"cwd":"/w","kind":"interactive","startedAt":1,"sessionId":"aaaa1111-0000-0000-0000-000000000000","name":"","status":"{status}"}}]"#
            ))
        };
        let busy = session("busy");
        assert_eq!(busy.state, AgentState::Working);
        assert!(busy.alive);
        assert!(!busy.background);
        assert_eq!(busy.name, None, "an empty name is no name");
        assert_eq!(busy.handle, None, "interactive sessions have no id");
        assert_eq!(busy.pid, Some(1));
        assert_eq!(busy.started_at, Some(Timestamp::from_millis(1)));
        assert_eq!(session("waiting").state, AgentState::Idle);
        assert_eq!(session("idle").state, AgentState::Idle);
    }

    #[test]
    fn an_interactive_session_waiting_for_permission_says_so() {
        let session = only(
            r#"[{"pid":1,"cwd":"/w","kind":"interactive","sessionId":"s1","status":"waiting","waitingFor":"permission prompt"}]"#,
        );
        assert_eq!(
            session.state,
            needs(InputRequest::Permission { tool: None })
        );
    }

    #[test]
    fn maps_every_documented_waiting_reason() {
        let cases = [
            ("permission prompt", InputRequest::Permission { tool: None }),
            ("input needed", InputRequest::Question),
            ("dialog open", InputRequest::Dialog),
            (
                "sandbox request",
                InputRequest::Other {
                    detail: "sandbox request".into(),
                },
            ),
            (
                "worker request",
                InputRequest::Other {
                    detail: "worker request".into(),
                },
            ),
        ];
        for (waiting_for, request) in cases {
            let session = only(&format!(
                r#"[{{"pid":7,"id":"cccc3333","cwd":"/w","kind":"background","sessionId":"cccc3333-0000-0000-0000-000000000000","status":"waiting","waitingFor":"{waiting_for}","state":"blocked"}}]"#
            ));
            assert_eq!(session.state, needs(request), "{waiting_for}");
        }
    }

    #[test]
    fn blocked_without_a_reason_is_a_session_at_rest() {
        assert_eq!(
            session_state(Some("blocked"), None, None, true),
            AgentState::Idle
        );
        assert_eq!(
            session_state(Some("blocked"), None, Some("  "), true),
            AgentState::Idle
        );
        assert_eq!(
            session_state(Some("blocked"), None, None, false),
            AgentState::Stopped
        );
    }

    #[test]
    fn a_session_whose_process_rests_is_never_shown_working() {
        assert_eq!(
            session_state(Some("working"), Some("idle"), None, true),
            AgentState::Idle
        );
        assert_eq!(
            session_state(Some("working"), Some("busy"), None, true),
            AgentState::Working
        );
        assert_eq!(
            session_state(Some("working"), None, None, true),
            AgentState::Working
        );
        assert_eq!(
            session_state(Some("working"), None, None, false),
            AgentState::Stopped
        );
        assert_eq!(
            session_state(Some("working"), Some("waiting"), Some("input needed"), true),
            needs(InputRequest::Question)
        );
    }

    #[test]
    fn done_means_ready_while_alive_and_stopped_otherwise() {
        assert_eq!(
            session_state(Some("done"), Some("idle"), None, true),
            AgentState::Done
        );
        assert_eq!(
            session_state(Some("done"), None, None, false),
            AgentState::Stopped
        );
    }

    #[test]
    fn failed_and_stopped_map_directly() {
        assert_eq!(
            session_state(Some("failed"), None, None, false),
            AgentState::Failed
        );
        assert_eq!(
            session_state(Some("stopped"), None, None, false),
            AgentState::Stopped
        );
    }

    #[test]
    fn a_missing_or_unknown_state_falls_back_to_the_process() {
        assert_eq!(session_state(None, None, None, true), AgentState::Idle);
        assert_eq!(session_state(None, None, None, false), AgentState::Stopped);
        assert_eq!(
            session_state(Some("paused"), Some("busy"), None, true),
            AgentState::Working
        );
        let session = only(
            r#"[{"pid":3,"id":"dddd4444","cwd":"/w","kind":"background","sessionId":"dddd4444-0000-0000-0000-000000000000","status":"idle"}]"#,
        );
        assert_eq!(session.state, AgentState::Idle);
    }

    #[test]
    fn unknown_fields_are_ignored_and_missing_ones_tolerated() {
        let session = only(
            r#"[{"sessionId":"eeee5555-0000-0000-0000-000000000000","state":"working","pid":12,"color":"teal","worktree":{"path":"/w"},"startedAt":"yesterday","kind":42}]"#,
        );
        assert_eq!(session.state, AgentState::Working);
        assert_eq!(session.cwd, PathBuf::new());
        assert_eq!(session.name, None);
        assert!(session.alive);
        assert!(!session.background, "an unreadable kind is not background");
        assert_eq!(session.started_at, None, "an unreadable start is no start");
        assert_eq!(session.handle, None);
    }

    #[test]
    fn odd_process_ids_and_handles_are_dropped_not_fatal() {
        let session = only(
            r#"[{"sessionId":"eeee5555-0000-0000-0000-000000000000","id":"  ","pid":"1234"}]"#,
        );
        assert!(session.alive, "a pid of any type means a live process");
        assert_eq!(session.pid, None);
        assert_eq!(session.handle, None, "a blank id is no handle");
        let huge = only(r#"[{"sessionId":"s","pid":99999999999}]"#);
        assert_eq!(huge.pid, None);
    }

    #[test]
    fn an_unreadable_element_is_skipped_and_the_listing_is_incomplete() {
        let listing = parse(
            r#"[{"cwd":"/w","kind":"background","state":"done"},{"sessionId":""},{"sessionId":"ffff6666-0000-0000-0000-000000000000","state":"done","pid":null}]"#,
        );
        assert!(!listing.complete);
        assert_eq!(listing.sessions.len(), 1);
        let session = &listing.sessions[0];
        assert!(!session.alive, "a null pid is no process");
        assert_eq!(session.state, AgentState::Stopped);
    }

    #[test]
    fn an_empty_listing_is_complete() {
        let listing = parse("[]\n");
        assert!(listing.complete);
        assert_eq!(listing.sessions, []);
    }

    #[test]
    fn anything_but_an_array_is_an_error() {
        for bad in ["", "{}", "No sessions", "[{]"] {
            assert!(
                matches!(parse_listing(bad.as_bytes()), Err(ParseError::Listing(_))),
                "{bad:?}"
            );
        }
    }
}
