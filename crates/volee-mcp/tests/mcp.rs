//! End-to-end test: the MCP server, backed by a real daemon on a temporary
//! socket.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use tokio::net::UnixListener;
use volee_daemon::{Config, Daemon, EvidenceSources, ManualClock};
use volee_mcp::VoleeMcp;
use volee_mcp::tools::AskArgs;
use volee_proto::act::{Decide, DecideParams, Decision};
use volee_proto::client::Client;
use volee_proto::paths::Paths;
use volee_proto::questions::Asker;

fn said(result: &CallToolResult) -> String {
    result
        .content
        .iter()
        .filter_map(|block| block.as_text().map(|text| text.text.clone()))
        .collect()
}

#[tokio::test]
async fn a_question_is_answered_by_the_person_and_read_once() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("volee.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let paths = Paths {
        config_dir: dir.path().join("config"),
        state_dir: dir.path().join("state"),
        socket: socket.clone(),
    };
    tokio::spawn(Daemon::serve(
        listener,
        Config {
            paths,
            clock: Arc::new(ManualClock::at(10)),
            harnesses: Vec::new(),
            harness: None,
            evidence: EvidenceSources {
                callers: |pid| Some(volee_mux::process::Line::typed(pid)),
                ..EvidenceSources::default()
            },
            hook_server: None,
            agents_view: None,
        },
    ));

    let asker = Asker {
        name: "reviewer".into(),
        harness: "codex".into(),
        cwd: dir.path().to_path_buf(),
    };
    let server = VoleeMcp::new(asker, socket.clone());

    let empty = server
        .ask_human(Parameters(AskArgs {
            question: "  ".into(),
            options: Vec::new(),
        }))
        .await
        .unwrap();
    assert_eq!(empty.is_error, Some(true), "{}", said(&empty));

    let question = server
        .ask_human(Parameters(AskArgs {
            question: "Ship it?".into(),
            options: vec!["yes".into(), "no".into()],
        }))
        .await
        .unwrap();
    assert!(
        said(&question).contains("question 1"),
        "{}",
        said(&question)
    );
    let none = server.read_answers().await.unwrap();
    assert_eq!(said(&none), "No new answer.");

    let client = Client::connect(&socket).await.unwrap();
    let acted = tokio::time::timeout(
        Duration::from_secs(60),
        client.call::<Decide>(DecideParams {
            id: "msg:1".into(),
            decision: Decision::Answer {
                answers: BTreeMap::from([("Ship it?".into(), "yes".into())]),
            },
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(acted.ok, "{}", acted.message);

    let read = server.read_answers().await.unwrap();
    assert!(
        said(&read).contains("\"answer\": \"yes\""),
        "{}",
        said(&read)
    );
    let again = server.read_answers().await.unwrap();
    assert_eq!(said(&again), "No new answer.");
}
