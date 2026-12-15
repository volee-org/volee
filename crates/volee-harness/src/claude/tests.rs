//! `ClaudeCode` through a fake runner: exact command lines, environment,
//! directories, output handling and errors. No test starts a real `claude`.

use std::ffi::OsString;
use std::path::Path;

use volee_core::harness::{HarnessKind, SessionKey};
use volee_core::state::AgentState;

use super::*;
use crate::error::ParseError;
use crate::testing::FakeRunner;

const SESSION: &str = "7d3c1f0a-2b4e-4c6d-9e8f-0a1b2c3d4e5f";

fn claude(replies: Vec<Result<Output, RunError>>) -> ClaudeCode<FakeRunner> {
    let runner = replies
        .into_iter()
        .fold(FakeRunner::new(), FakeRunner::with_reply);
    ClaudeCode::new(runner)
}

fn only_call(claude: &ClaudeCode<FakeRunner>) -> Invocation {
    let mut calls = claude.runner().calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    calls.remove(0)
}

fn session_variables() -> Vec<OsString> {
    SESSION_VARIABLES.iter().map(OsString::from).collect()
}

#[test]
fn version_runs_claude_version_from_the_query_directory() {
    let claude = claude(vec![Ok(Output::success("2.1.319 (Claude Code)\n"))]);
    assert_eq!(claude.version().unwrap(), Version::new(2, 1, 319));
    let call = only_call(&claude);
    assert_eq!(call.program, Path::new("claude"));
    assert_eq!(call.args_lossy(), ["--version"]);
    assert_eq!(call.cwd.as_deref(), Some(Path::new("/")));
    assert_eq!(call.env_remove, session_variables());
    assert_eq!(call.timeout, Timeouts::default().query);
}

#[test]
fn an_unreadable_version_is_reported() {
    let claude = claude(vec![Ok(Output::success("Claude Code\n"))]);
    let error = claude.version().unwrap_err();
    assert!(
        matches!(
            error,
            HarnessError::UnexpectedOutput {
                source: ParseError::NoVersion(_),
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn capabilities_require_the_minimum_version() {
    let current = claude(vec![Ok(Output::success("2.1.319 (Claude Code)"))]);
    let capabilities = current.capabilities().unwrap();
    assert_eq!(capabilities.version, Version::new(2, 1, 319));

    let old = claude(vec![Ok(Output::success("2.0.14 (Claude Code)"))]);
    let error = old.capabilities().unwrap_err();
    assert!(
        matches!(
            error,
            HarnessError::UnsupportedVersion {
                harness: HarnessKind::ClaudeCode,
                minimum: MINIMUM_VERSION,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(error.to_string().contains("2.1.319 or newer"), "{error}");
}

#[test]
fn a_missing_claude_is_not_installed() {
    let claude = claude(vec![Err(RunError::NotFound {
        program: "claude".into(),
    })]);
    let error = claude.capabilities().unwrap_err();
    assert!(
        matches!(error, HarnessError::NotInstalled { ref program } if program == Path::new("claude")),
        "{error:?}"
    );
}

#[test]
fn list_runs_agents_json_all() {
    let json = format!(
        r#"[{{"pid":1,"id":"7d3c1f0a","cwd":"/work/alpha","kind":"background","startedAt":1,"sessionId":"{SESSION}","name":"alpha worker","status":"busy","state":"working"}}]"#
    );
    let claude = claude(vec![Ok(Output::success(json))]);
    let listing = claude.list().unwrap();
    assert!(listing.complete);
    assert_eq!(listing.sessions.len(), 1);
    assert_eq!(listing.sessions[0].key, SessionKey::claude(SESSION));
    assert_eq!(listing.sessions[0].handle.as_deref(), Some("7d3c1f0a"));
    assert_eq!(listing.sessions[0].state, AgentState::Working);
    let call = only_call(&claude);
    assert_eq!(call.args_lossy(), ["agents", "--json", "--all"]);
    assert_eq!(call.cwd.as_deref(), Some(Path::new("/")));
    assert_eq!(call.env_remove, session_variables());
}

#[test]
fn a_failed_command_reports_its_message() {
    let claude = claude(vec![Ok(Output::failure(1, "  Error: not logged in\n"))]);
    let error = claude.list().unwrap_err();
    match error {
        HarnessError::CommandFailed {
            command,
            code,
            message,
        } => {
            assert_eq!(command, "claude agents --json --all");
            assert_eq!(code, Some(1));
            assert_eq!(message, "Error: not logged in");
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn a_failure_without_stderr_reports_stdout() {
    let output = Output {
        code: Some(2),
        stdout: b"supervisor unavailable\n".to_vec(),
        stderr: Vec::new(),
    };
    let claude = claude(vec![Ok(output)]);
    let error = claude.list().unwrap_err();
    assert!(
        error.to_string().ends_with(": supervisor unavailable"),
        "{error}"
    );
}

#[test]
fn long_failure_messages_are_shortened() {
    let claude = claude(vec![Ok(Output::failure(1, "x".repeat(2_000)))]);
    let HarnessError::CommandFailed { message, .. } = claude.list().unwrap_err() else {
        panic!("expected a command failure");
    };
    assert_eq!(message.chars().count(), MAX_FAILURE_MESSAGE + 1);
    assert!(message.ends_with('\u{2026}'));
}

#[test]
fn a_timeout_is_passed_through() {
    let claude = claude(vec![Err(RunError::TimedOut {
        program: "claude".into(),
        timeout: Duration::from_secs(15),
    })]);
    let error = claude.list().unwrap_err();
    assert!(
        matches!(error, HarnessError::Run(RunError::TimedOut { .. })),
        "{error:?}"
    );
}

#[test]
fn session_variables_are_identity_not_configuration() {
    assert!(SESSION_VARIABLES.contains(&"CLAUDECODE"));
    assert!(SESSION_VARIABLES.contains(&"CLAUDE_CODE_SESSION_ID"));
    assert!(SESSION_VARIABLES.contains(&"CLAUDE_CODE_MESSAGING_TOKEN"));
    assert!(!SESSION_VARIABLES.contains(&"CLAUDE_CODE_SUBAGENT_MODEL"));
    assert!(
        !SESSION_VARIABLES
            .iter()
            .any(|variable| variable.starts_with("ANTHROPIC"))
    );
}
