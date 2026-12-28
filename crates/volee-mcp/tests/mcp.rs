//! End-to-end test: the MCP server, backed by a real daemon on a temporary
//! socket.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use tokio::net::UnixListener;
use volee_daemon::{Config, Daemon, EvidenceSources, ManualClock};
use volee_mcp::VoleeMcp;
use volee_mcp::tools::{AskArgs, FeedbackArgs, WithdrawArgs};
use volee_mux::process::Line;
use volee_proto::act::{Decide, DecideParams, Decision};
use volee_proto::client::Client;
use volee_proto::methods::{Empty, Method};
use volee_proto::paths::Paths;
use volee_proto::questions::{
    AnswerFeedback, Asker, FeedbackAnswer, FeedbackRef, OpenFeedback, SetFeedbackAside,
};

fn said(result: &CallToolResult) -> String {
    result
        .content
        .iter()
        .filter_map(|block| block.as_text().map(|text| text.text.clone()))
        .collect()
}

/// A daemon in a folder of its own, for which this program is the person.
struct World {
    dir: tempfile::TempDir,
    socket: PathBuf,
}

fn world() -> World {
    called_by(|pid| Some(Line::typed(pid)))
}

/// The same, where `callers` says what runs this program.
fn called_by(callers: fn(u32) -> Option<Line>) -> World {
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
                callers,
                ..EvidenceSources::default()
            },
            hook_server: None,
            agents_view: None,
        },
    ));
    World { dir, socket }
}

impl World {
    /// The MCP server of an agent called `reviewer`.
    fn joined(&self) -> VoleeMcp {
        let asker = Asker {
            name: "reviewer".into(),
            harness: "codex".into(),
            cwd: self.dir.path().to_path_buf(),
        };
        VoleeMcp::new(asker, self.socket.clone())
    }

    /// What the person does, in time.
    async fn does<M: Method>(&self, params: M::Params) -> M::Output {
        let client = Client::connect(&self.socket).await.unwrap();
        let done = tokio::time::timeout(Duration::from_secs(60), client.call::<M>(params));
        done.await.unwrap().unwrap()
    }
}

#[tokio::test]
async fn a_question_is_answered_by_the_person_and_read_once() {
    let world = world();
    let server = world.joined();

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

    let acted = world
        .does::<Decide>(DecideParams {
            id: "msg:1".into(),
            decision: Decision::Answer {
                answers: BTreeMap::from([("Ship it?".into(), "yes".into())]),
            },
        })
        .await;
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

fn shows(look: Option<&str>, about: Option<&str>) -> Parameters<FeedbackArgs> {
    Parameters(FeedbackArgs {
        text: "The home page is ready. Do you like it?".into(),
        look: look.map(str::to_owned),
        answers: vec!["Keep it".into(), "Too busy".into()],
        about: about.map(str::to_owned),
    })
}

#[tokio::test]
async fn an_opinion_is_asked_for_answered_and_read_as_no_permission() {
    let world = world();
    let server = world.joined();
    let page = world.dir.path().canonicalize().unwrap().join("home.html");
    std::fs::write(&page, "<p>home</p>").unwrap();

    let missing = server.ask_feedback(shows(Some("gone.html"), None)).await;
    assert_eq!(missing.unwrap().is_error, Some(true));
    let asked = server
        .ask_feedback(shows(Some("home.html"), Some("home")))
        .await
        .unwrap();
    assert_eq!(asked.is_error, Some(false), "{}", said(&asked));
    assert!(said(&asked).contains("read_answers"), "{}", said(&asked));

    let open = world.does::<OpenFeedback>(Empty {}).await;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].look.as_deref(), page.to_str());
    assert_eq!(open[0].answers, ["Keep it", "Too busy"]);
    let first = open[0].id;

    // Asked again on the same subject: the answer to what was read before goes
    // nowhere.
    let again = server
        .ask_feedback(shows(None, Some("home")))
        .await
        .unwrap();
    assert!(said(&again).contains("replaces"), "{}", said(&again));
    let answer = |id: i64| FeedbackAnswer {
        id,
        answer: "Too busy".into(),
    };
    let late = world.does::<AnswerFeedback>(answer(first)).await;
    assert!(!late.ok, "{}", late.message);
    let none = server.read_answers().await.unwrap();
    assert_eq!(said(&none), "No new answer.");

    let now = world.does::<OpenFeedback>(Empty {}).await[0].id;
    let done = world.does::<AnswerFeedback>(answer(now)).await;
    assert!(done.ok, "{}", done.message);
    let read = said(&server.read_answers().await.unwrap());
    for part in ["Too busy", "Do you like it?", "home", "not a permission"] {
        assert!(read.contains(part), "{part}: {read}");
    }
    assert_eq!(world.does::<OpenFeedback>(Empty {}).await, []);
}

#[tokio::test]
async fn an_opinion_is_taken_back_or_set_aside_and_nothing_is_read() {
    let world = world();
    let server = world.joined();
    let back = |about: Option<&str>| {
        Parameters(WithdrawArgs {
            about: about.map(str::to_owned),
        })
    };
    let nothing = server.withdraw_feedback(back(None)).await.unwrap();
    assert_eq!(nothing.is_error, Some(true));

    server.ask_feedback(shows(None, Some("a"))).await.unwrap();
    server.ask_feedback(shows(None, Some("b"))).await.unwrap();
    let which = server.withdraw_feedback(back(None)).await.unwrap();
    assert!(said(&which).contains("`a`, `b`"), "{}", said(&which));
    let taken = server.withdraw_feedback(back(Some("a"))).await.unwrap();
    assert_eq!(taken.is_error, Some(false), "{}", said(&taken));

    let open = world.does::<OpenFeedback>(Empty {}).await;
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].about.as_deref(), Some("b"));
    let aside = FeedbackRef { id: open[0].id };
    assert!(world.does::<SetFeedbackAside>(aside).await.ok);
    assert!(!world.does::<SetFeedbackAside>(aside).await.ok, "once");
    let none = server.read_answers().await.unwrap();
    assert_eq!(said(&none), "No new answer.");
}

#[tokio::test]
async fn an_agent_never_gives_the_opinion_of_the_person() {
    let world = called_by(|pid| {
        Some(Line {
            agent: true,
            ..Line::typed(pid)
        })
    });
    let server = world.joined();
    let asked = server.ask_feedback(shows(None, None)).await.unwrap();
    assert_eq!(asked.is_error, Some(false), "{}", said(&asked));
    let id = world.does::<OpenFeedback>(Empty {}).await[0].id;
    let answer = FeedbackAnswer {
        id,
        answer: "Keep it".into(),
    };
    let done = world.does::<AnswerFeedback>(answer).await;
    assert!(
        !done.ok && done.message.contains("only the person"),
        "{done:?}"
    );
    let done = world.does::<SetFeedbackAside>(FeedbackRef { id }).await;
    assert!(
        !done.ok && done.message.contains("only the person"),
        "{done:?}"
    );
    assert_eq!(world.does::<OpenFeedback>(Empty {}).await.len(), 1);
}
