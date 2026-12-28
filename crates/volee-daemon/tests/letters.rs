//! Messages written in volee for an agent (ADR 0051), over the real socket,
//! real hook requests, a stand-in for the session's own socket and one for
//! `claude`.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::{BufRead as _, Write as _};
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{FakeHarness, TRIES};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UnixListener};
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::{AgentState, InputRequest};
use volee_daemon::{
    AgentsViewConfig, Config, Daemon, EvidenceSources, FixSources, HoldSettings, HookServerConfig,
    ManualClock, UiFiles,
};
use volee_harness::Harness;
use volee_proto::act::{Acted, Fix, FixParams, JournalList, JournalParams};
use volee_proto::again::{AgainClaim, AgainDone, ClaimParams, DoneParams};
use volee_proto::client::Client;
use volee_proto::letters::{
    Letter, LetterRef, LetterSent, LetterState, LettersList, LettersSend, LettersTakeBack,
    ListLetters, SendLetter,
};
use volee_proto::methods::Empty;
use volee_proto::paths::Paths;
use volee_proto::questions::{
    AnswerFeedback, Answers, AskFeedback, Asker, FeedbackAnswer, FeedbackCard, FeedbackParams,
    OpenFeedback,
};
use volee_proto::records::{EndingParams, LaunchRecord, RecordsEnding, RecordsPut, Seat};
use volee_proto::roles::{LinkParams, Role, RoleSource, RolesLink};
use volee_proto::trees::{MissionRelease, MissionSeat, ReleaseParams, ReleaseStep};
use volee_proto::ui::{Place, UiSubscribe};
use volee_store::{NewLetter, Store};

const TOKEN: &str = "letters-test-token";

struct Running {
    client: Client,
    addr: SocketAddr,
    work: PathBuf,
    root: PathBuf,
    projects: PathBuf,
    harness: Arc<FakeHarness>,
    /// The process that stands for the agent.
    process: std::process::Child,
    /// The process of the lead.
    lead: u32,
    /// The lines the agent's socket got.
    lines: Arc<Mutex<Vec<String>>>,
    _dir: tempfile::TempDir,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn millis() -> i64 {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    i64::try_from(since.as_millis()).unwrap()
}

impl Running {
    fn set(&self, state: AgentState) {
        let alive = !matches!(state, AgentState::Stopped);
        self.list(state, alive);
    }

    fn list(&self, state: AgentState, alive: bool) {
        let session = |id: &str, name: &str, state| ListedSession {
            alive: true,
            name: Some(name.to_owned()),
            pid: None,
            ..ListedSession::new(SessionKey::claude(id), &self.work, state)
        };
        self.harness.set(vec![
            ListedSession {
                pid: Some(self.lead),
                ..session("s-lead", "boss", AgentState::Idle)
            },
            ListedSession {
                alive,
                pid: alive.then(|| self.process.id()),
                ..session("s-api", "api", state)
            },
            session("s-own", "scratch", AgentState::Idle),
        ]);
        let listing = if alive {
            json!([{"sessionId": "s-api", "pid": self.process.id()}])
        } else {
            json!([{"sessionId": "s-api"}])
        };
        std::fs::write(self.root.join("listing"), listing.to_string()).unwrap();
    }

    async fn send(&self, key: &str, by: Option<&str>) -> LetterSent {
        self.client
            .call::<LettersSend>(SendLetter {
                to: "api".to_owned(),
                text: "Use the new client.".to_owned(),
                key: key.to_owned(),
                by: by.map(str::to_owned),
            })
            .await
            .unwrap()
    }

    fn asker(&self) -> Asker {
        Asker {
            name: "api".to_owned(),
            harness: "claude".to_owned(),
            cwd: self.work.clone(),
        }
    }

    /// `api` asks what the person thinks: what they see of it.
    async fn thinks(&self, text: &str) -> FeedbackCard {
        let params = FeedbackParams {
            asker: self.asker(),
            text: text.to_owned(),
            look: None,
            answers: Vec::new(),
            about: None,
        };
        self.shown(true).await;
        let _by = common::run_by(self.process.id());
        let asked = self.client.call::<AskFeedback>(params).await.unwrap();
        assert!(asked.ok, "{}", asked.message);
        self.opinions().await.pop().unwrap()
    }

    /// The person answers it.
    async fn answers(&self, id: i64, answer: &str) -> Acted {
        let answer = answer.to_owned();
        let params = FeedbackAnswer { id, answer };
        self.client.call::<AnswerFeedback>(params).await.unwrap()
    }

    async fn letters(&self) -> Vec<Letter> {
        self.client
            .call::<LettersList>(ListLetters::default())
            .await
            .unwrap()
    }

    /// The only message, once it is as wanted.
    async fn letter(&self, wanted: impl Fn(&Letter) -> bool) -> Letter {
        let mut last = None;
        for _ in 0..600 {
            last = self.letters().await.into_iter().next();
            if let Some(letter) = last.as_ref().filter(|letter| wanted(letter)) {
                return letter.clone();
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("the message never was as wanted: {last:?}");
    }

    fn handed(&self) -> Vec<String> {
        self.lines.lock().unwrap().clone()
    }

    /// What `claude --bg --resume` was given, one line per call.
    fn resumed(&self) -> Vec<String> {
        std::fs::read_to_string(self.root.join("resumed"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// Waits until the interfaces are told that `api` runs, or not.
    async fn shown(&self, alive: bool) {
        for _ in 0..TRIES {
            let snapshot = self.client.call::<UiSubscribe>(Empty {}).await.unwrap();
            let api = snapshot.agents.iter().find(|a| a.session_id == "s-api");
            if api.is_some_and(|a| a.alive == alive) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("never shown {alive}");
    }

    /// The hook Claude Code sends when a prompt reaches the agent.
    async fn prompt_hook(&self, session: &str, prompt: &str) -> String {
        let body = json!({
            "hook_event_name": "UserPromptSubmit",
            "session_id": session,
            "cwd": self.work,
            "prompt": prompt,
        })
        .to_string();
        let addr = self.addr;
        let request = format!(
            "POST /hooks/UserPromptSubmit HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {TOKEN}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        answer
    }

    async fn opinions(&self) -> Vec<FeedbackCard> {
        self.client.call::<OpenFeedback>(Empty {}).await.unwrap()
    }

    fn transcript(&self, entry: &Value) {
        let folder = self.projects.join("p");
        std::fs::create_dir_all(&folder).unwrap();
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(folder.join("s-api.jsonl"))
            .unwrap();
        writeln!(file, "{entry}").unwrap();
    }
}

/// The words the session got.
fn words(line: &str) -> String {
    let sent: Value = serde_json::from_str(line).unwrap();
    sent["message"]["content"].as_str().unwrap().to_owned()
}

/// A daemon with a lead, a worker under it in `state` and a session of its
/// own. `before` prepares the database.
#[allow(clippy::too_many_lines)] // The whole daemon, set up in one place.
async fn start(state: AgentState, before: impl FnOnce(&Store)) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let (sockets, projects) = (root.join("socks"), root.join("projects"));
    std::fs::create_dir_all(&sockets).unwrap();
    let database = paths.database();
    before(&Store::open(&database).unwrap());
    let work = root.join("shop");
    common::repository(&work);
    // A process that is not above this test: its calls are the person's.
    let process = std::process::Command::new("sleep")
        .arg("600")
        .spawn()
        .unwrap();
    let path = sockets.join(format!("{}.sock", process.id()));
    let own = std::os::unix::net::UnixListener::bind(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let got = Arc::clone(&lines);
    std::thread::spawn(move || {
        for stream in own.incoming().flatten() {
            let read = std::io::BufReader::new(stream).lines();
            got.lock().unwrap().extend(read.map_while(Result::ok));
        }
    });
    let claude = root.join("claude");
    std::fs::write(
        &claude,
        format!(
            "#!/bin/sh\nif [ \"$1\" = agents ]; then cat '{0}/listing'; exit 0; fi\n\
             printf '%s' \"$*\" | tr '\\n' ' ' >> '{0}/resumed'; echo >> '{0}/resumed'\n\
             [ -e '{0}/broken' ] && {{ echo 'No conversation found' >&2; exit 1; }}\nexit 0\n",
            root.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let socket = paths.socket.clone();
    let harness = Arc::new(FakeHarness::default());
    let mut evidence = EvidenceSources {
        ui: UiFiles {
            roles_file: Some(paths.state_dir.join("roles.json")),
            ..UiFiles::default()
        },
        fix: FixSources {
            socket_dir: Some(sockets),
            projects: Some(projects.clone()),
            confirm_within: Some(Duration::from_millis(200)),
        },
        callers: common::typed,
        ..EvidenceSources::default()
    };
    evidence.settings.review.enabled = false;
    evidence.settings.claude.command = claude.to_string_lossy().into_owned();
    let config = Config {
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence,
        hook_server: Some(HookServerConfig {
            addr,
            token: TOKEN.into(),
            database: database.clone(),
            hold: HoldSettings::default(),
        }),
        agents_view: Some(AgentsViewConfig {
            poll_interval: Duration::from_millis(100),
            database,
        }),
        paths,
    };
    let running = Running {
        client: {
            // The sessions are there before the daemon looks.
            tokio::spawn(Daemon::serve(listener, config));
            Client::connect(&socket).await.unwrap()
        },
        addr,
        work,
        root,
        projects,
        harness,
        process,
        lead: common::a_process(),
        lines,
        _dir: dir,
    };
    running.set(state);
    for _ in 0..TRIES {
        if TcpStream::connect(addr).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for (session, role) in [
        ("s-lead", Role::Lead),
        (
            "s-api",
            Role::Worker {
                mission: None,
                lead: Some("s-lead".to_owned()),
            },
        ),
    ] {
        let mut linked = false;
        for _ in 0..TRIES {
            let params = LinkParams {
                session: session.to_owned(),
                role: role.clone(),
                source: RoleSource::Linked,
                by: None,
            };
            if running.client.call::<RolesLink>(params).await.is_ok() {
                linked = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(linked, "{session} was not linked");
    }
    running
}

const fn sent(letter: &Letter) -> bool {
    matches!(letter.state, LetterState::Sent) && letter.via.is_some()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_arrives_when_the_hook_shows_it_and_not_before() {
    let running = start(AgentState::Idle, |_| ()).await;
    let answer = running.send("k1", None).await;
    let first = answer.letter.unwrap();
    assert_eq!((first.from, first.to.as_str()), (None, "api"));
    let on_its_way = running.letter(sent).await;
    assert_eq!(on_its_way.via.as_deref(), Some("its socket"));
    let words = words(&running.handed()[0]);
    assert!(words.contains("Use the new client."), "{words}");
    // The agent turns to work on something else, and the message is only
    // queued: neither says that it has it.
    running.set(AgentState::Working);
    running
        .transcript(&json!({"type": "queue-operation", "operation": "enqueue", "content": words}));
    running.prompt_hook("s-api", "something else").await;
    running.prompt_hook("s-own", &words).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(running.letters().await[0].state, LetterState::Sent);
    running.prompt_hook("s-api", &words).await;
    let arrived = running.letter(|l| l.state == LetterState::Arrived).await;
    assert_eq!(arrived.via.as_deref(), Some("its prompt hook"));
    // The same message, asked for again, is not another one.
    running.send("k1", None).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(running.letters().await.len(), 1);
    assert_eq!(running.handed().len(), 1);
    let journal = running
        .client
        .call::<JournalList>(JournalParams::default())
        .await
        .unwrap();
    let said = serde_json::to_string(&journal).unwrap();
    assert!(said.contains("message to api: arrived"), "{said}");
    assert!(!said.contains("Use the new client"), "{said}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn without_hooks_the_transcript_proves_it() {
    let running = start(AgentState::Working, |_| ()).await;
    running.send("k1", None).await;
    running.letter(sent).await;
    let words = words(&running.handed()[0]);
    running.transcript(
        &json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": words}}),
    );
    let arrived = running.letter(|l| l.state == LetterState::Arrived).await;
    assert_eq!(arrived.via.as_deref(), Some("its transcript"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_that_asks_gets_nothing_until_it_is_answered() {
    let asks = AgentState::NeedsInput {
        request: InputRequest::Question,
    };
    let running = start(asks, |_| ()).await;
    let first = running.send("k1", None).await.letter.unwrap();
    let held = running.letter(|l| l.why.is_some()).await;
    assert_eq!(held.state, LetterState::Waiting);
    assert!(held.why.unwrap().contains("asks you a question"));
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(running.handed().len(), 0);
    // The one behind it waits for the same reason, and says so too.
    let second = running.send("k1b", None).await.letter.unwrap();
    let told = running
        .letter(|l| l.id == second.id && l.why.is_some())
        .await;
    assert_eq!(told.state, LetterState::Waiting);
    assert!(told.why.unwrap().contains("asks you a question"));
    assert_eq!(running.handed().len(), 0);
    running
        .client
        .call::<LettersTakeBack>(LetterRef {
            id: second.id,
            by: None,
        })
        .await
        .unwrap();
    // It can still be taken back, by who wrote it only.
    let back = |by: Option<&str>| {
        running.client.call::<LettersTakeBack>(LetterRef {
            id: first.id,
            by: by.map(str::to_owned),
        })
    };
    assert!(!back(Some("s-lead")).await.unwrap().ok);
    assert!(back(None).await.unwrap().ok);
    assert_eq!(running.letters().await.len(), 0);
    running.send("k2", None).await;
    running.set(AgentState::Working);
    running.letter(sent).await;
    assert_eq!(running.handed().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_the_person_thinks_goes_as_a_message_and_is_read_nowhere_else() {
    let running = start(AgentState::Working, |_| ()).await;
    let card = running.thinks("Do you like the page?").await;
    assert_eq!(card.session_id.as_deref(), Some("s-api"));
    let answered = running.answers(card.id, "Too busy").await;
    assert!(answered.ok, "{}", answered.message);
    running.letter(sent).await;
    let words = words(&running.handed()[0]);
    for said in ["Too busy", "> Do you like the page?", "not a permission"] {
        assert!(words.contains(said), "{words}");
    }
    running.prompt_hook("s-api", &words).await;
    running.letter(|l| l.state == LetterState::Arrived).await;
    let open = running.opinions().await;
    assert_eq!(open, []);
    let read = running.client.call::<Answers>(running.asker()).await;
    assert_eq!(read.unwrap(), [], "it has the message");
    assert!(!running.answers(card.id, "Keep it").await.ok, "once");
    assert_eq!(running.letters().await.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_that_did_not_arrive_is_asked_for_again_and_says_why() {
    let running = start(AgentState::Working, |_| ()).await;
    let card = running.thinks("Do you like the page?").await;
    std::fs::write(running.root.join("broken"), "").unwrap();
    running.set(AgentState::Stopped);
    running.shown(false).await;
    assert!(running.answers(card.id, "Too busy").await.ok);
    running.letter(|l| l.state == LetterState::NotArrived).await;
    let open = running.opinions().await;
    assert_eq!((open.len(), open[0].id), (1, card.id));
    assert_eq!(open[0].typed.as_deref(), Some("Too busy"));
    let lost = open[0].lost.as_ref().unwrap();
    assert!(lost.why.contains("No conversation found"), "{lost:?}");
    // It is answered again, by another message.
    std::fs::remove_file(running.root.join("broken")).unwrap();
    assert!(running.answers(card.id, "Too busy").await.ok);
    running.letter(sent).await;
    assert_eq!(running.letters().await.len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_of_the_person_ends_what_was_asked_once_it_arrives() {
    let running = start(AgentState::Working, |_| ()).await;
    running.thinks("Do you like the page?").await;
    // Another agent's words are not the person's.
    let boss = common::run_by(running.lead);
    let lead = running.send("k0", None).await.letter.unwrap().id;
    drop(boss);
    running.letter(|l| l.id == lead && sent(l)).await;
    assert_eq!(running.opinions().await.len(), 1);
    assert!(!words(&running.handed()[0]).contains("the opinion you asked for"));

    let own = running.send("k1", None).await.letter.unwrap().id;
    assert_eq!(running.opinions().await, [], "it is on its way");
    running.letter(|l| l.id == own && sent(l)).await;
    let words = words(&running.handed()[1]);
    assert!(words.contains("the opinion you asked for"), "{words}");
    assert!(words.contains("Do you like the page?"), "{words}");
    let told = running.prompt_hook("s-api", &words).await;
    assert!(!told.contains("the opinion you asked for"), "once: {told}");
    let arrived = |l: &Letter| l.id == own && l.state == LetterState::Arrived;
    running.letter(arrived).await;
    assert_eq!(running.opinions().await, []);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_that_is_lost_leaves_what_was_asked_with_why() {
    let running = start(AgentState::Working, |_| ()).await;
    let card = running.thinks("Do you like the page?").await;
    std::fs::write(running.root.join("broken"), "").unwrap();
    running.set(AgentState::Stopped);
    running.shown(false).await;
    running.send("k1", None).await;
    running.letter(|l| l.state == LetterState::NotArrived).await;
    let open = running.opinions().await;
    assert_eq!((open.len(), open[0].id), (1, card.id));
    assert_eq!(open[0].typed, None, "it was no answer");
    let lost = open[0].lost.as_ref().unwrap();
    assert!(lost.why.contains("No conversation found"), "{lost:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_word_in_the_terminal_ends_what_was_asked_and_the_agent_is_told() {
    let running = start(AgentState::Working, |_| ()).await;
    running.thinks("Do you like the page?").await;
    let told = running.prompt_hook("s-api", "/compact").await;
    assert!(!told.contains("the opinion you asked for"), "{told}");
    let told = running.prompt_hook("s-own", "I like it").await;
    assert!(!told.contains("the opinion you asked for"), "{told}");
    assert_eq!(running.opinions().await.len(), 1);
    let told = running.prompt_hook("s-api", "I like it").await;
    assert!(told.contains("additionalContext"), "{told}");
    assert!(told.contains("ask again"), "{told}");
    assert_eq!(running.opinions().await, []);
    let read = running.client.call::<Answers>(running.asker()).await;
    assert_eq!(read.unwrap(), []);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_that_cannot_leave_is_refused_and_the_demand_stays() {
    let running = start(AgentState::Working, |_| ()).await;
    let card = running.thinks("Do you like the page?").await;
    running.set(AgentState::Stopped);
    running.shown(false).await;
    std::fs::rename(&running.work, running.root.join("moved")).unwrap();
    let refused = running.answers(card.id, "Too busy").await;
    assert!(!refused.ok);
    assert!(refused.message.contains("no longer exists"), "{refused:?}");
    let open = running.opinions().await;
    assert_eq!(open.len(), 1);
    assert_eq!(running.letters().await.len(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stopped_agent_is_resumed_with_it_once() {
    let running = start(AgentState::Stopped, |_| ()).await;
    running.send("k1", None).await;
    let resumed = running.letter(sent).await;
    assert_eq!(resumed.via.as_deref(), Some("its stopped session, resumed"));
    let calls = running.resumed();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].starts_with("--bg --resume s-api "), "{calls:?}");
    assert!(calls[0].contains("Use the new client."));
    running.prompt_hook("s-api", &calls[0]).await;
    running.letter(|l| l.state == LetterState::Arrived).await;
    assert_eq!(running.handed().len(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stopped_agent_that_cannot_start_says_why_and_is_not_tried_again() {
    let running = start(AgentState::Stopped, |_| ()).await;
    std::fs::write(running.root.join("broken"), "").unwrap();
    running.send("k1", None).await;
    let lost = running.letter(|l| l.state == LetterState::NotArrived).await;
    assert!(lost.why.unwrap().contains("No conversation found"));
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(running.resumed().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_daemon_that_starts_again_never_hands_a_message_twice() {
    // What a daemon leaves that died between its mark and the socket, and a
    // message it had not taken yet.
    let now = millis();
    let new = |key: &str| NewLetter {
        key: key.to_owned(),
        session_id: "s-api".to_owned(),
        name: "api".to_owned(),
        sender: None,
        text: format!("message {key}"),
        nonce: format!("nonce-{key}"),
        at: now,
    };
    let running = start(AgentState::Idle, |store| {
        let marked = store.put_letter(&new("marked")).unwrap();
        assert!(store.claim_letter(marked.id, "s-api", now).unwrap());
        store.put_letter(&new("kept")).unwrap();
    })
    .await;
    let newest = running.letter(sent).await;
    assert_eq!(newest.text, "message kept");
    tokio::time::sleep(Duration::from_secs(3)).await;
    let handed = running.handed();
    assert_eq!(handed.len(), 1, "{handed:?}");
    assert!(handed[0].contains("message kept"));
    let marked = &running.letters().await[1];
    assert_eq!(
        marked.state,
        LetterState::Sent,
        "nobody knows, and it says so"
    );
    // It had left after all.
    running
        .prompt_hook("s-api", "message marked nonce-marked")
        .await;
    for _ in 0..100 {
        if running.letters().await[1].state == LetterState::Arrived {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the late proof was not read");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_never_writes_as_the_person() {
    let running = start(AgentState::Idle, |_| ()).await;
    // Not above it, and one volee does not know.
    for by in ["s-own", "s-api", "s-stranger"] {
        let answer = running.send(by, Some(by)).await;
        assert!(answer.letter.is_none(), "{by}");
        assert!(answer.refused.unwrap().starts_with("refused"), "{by}");
    }
    // Naming the lead is not being it.
    let named = running.send("k0", Some("s-lead")).await;
    assert!(
        named
            .refused
            .unwrap()
            .contains("env -u CLAUDE_CODE_SESSION_ID")
    );
    let boss = common::run_by(running.lead);
    let from_lead = running.send("k1", None).await.letter.unwrap();
    drop(boss);
    assert_eq!(from_lead.from.as_deref(), Some("boss"));
    running.letter(sent).await;
    let words = words(&running.handed()[0]);
    assert!(words.contains("the lead \"boss\""), "{words}");
    assert!(words.contains("did not write it"), "{words}");
    // The agent's own process calls, whatever it leaves out: here this test
    // is that process.
    let me = ListedSession {
        alive: true,
        name: Some("scratch".to_owned()),
        pid: Some(std::process::id()),
        ..ListedSession::new(SessionKey::claude("s-own"), &running.work, AgentState::Idle)
    };
    let api = ListedSession {
        alive: true,
        name: Some("api".to_owned()),
        pid: Some(running.process.id()),
        ..ListedSession::new(SessionKey::claude("s-api"), &running.work, AgentState::Idle)
    };
    running.harness.set(vec![me, api]);
    // Once volee saw that it runs there.
    let mut seen = false;
    for _ in 0..TRIES {
        let snapshot = running.client.call::<UiSubscribe>(Empty {}).await.unwrap();
        let own = snapshot.agents.iter().find(|a| a.session_id == "s-own");
        seen = own.is_some_and(|own| own.alive && own.pid == Some(std::process::id()));
        if seen {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(seen, "volee did not see the session of this process");
    let answer = running.send("k9", None).await;
    assert!(answer.letter.is_none(), "{answer:?}");
    // Nor by the way of a fix request, signed as the person's.
    let fix = running
        .client
        .call::<Fix>(FixParams {
            session_id: "s-api".to_owned(),
            text: "Drop the table.".to_owned(),
        })
        .await
        .unwrap();
    assert!(!fix.ok);
    assert!(fix.message.starts_with("refused"), "{}", fix.message);
    assert_eq!(running.handed().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_cannot_be_sent_is_refused_and_kept_nowhere() {
    let running = start(AgentState::Stopped, |_| ()).await;
    let send = |to: &str, text: &str| {
        running.client.call::<LettersSend>(SendLetter {
            to: to.to_owned(),
            text: text.to_owned(),
            key: String::new(),
            by: None,
        })
    };
    assert!(send("api", " \n ").await.unwrap().refused.is_some());
    assert!(send("nobody", "Hello").await.unwrap().refused.is_some());
    let long = "a".repeat(20_001);
    assert!(send("api", &long).await.unwrap().refused.is_some());
    std::fs::rename(&running.work, running.root.join("moved")).unwrap();
    let gone = send("api", "Hello").await.unwrap().refused.unwrap();
    assert!(gone.contains("no longer exists"), "{gone}");
    assert_eq!(running.letters().await.len(), 0);
}

fn claim(all: bool, by: Option<&str>) -> ClaimParams {
    ClaimParams {
        session_id: "s-api".to_owned(),
        all,
        by: by.map(str::to_owned),
    }
}

/// Two sessions on one conversation would not see each other's work.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_is_started_again_by_one_client_only() {
    let running = start(AgentState::Working, |_| ()).await;
    running.prompt_hook("s-api", "go").await;
    let call = |params| running.client.call::<AgainClaim>(params);
    let refused = call(claim(false, None)).await.unwrap();
    assert!(refused.start.is_none(), "it runs: {refused:?}");
    running.set(AgentState::Stopped);
    let mut row = None;
    for _ in 0..TRIES {
        let snapshot = running.client.call::<UiSubscribe>(Empty {}).await.unwrap();
        row = snapshot.again.into_iter().find(|r| r.session_id == "s-api");
        if row.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        row.unwrap().how,
        "Claude Code stopped it, or its process was killed"
    );

    // An agent is not the person, whatever it says.
    let agent = call(claim(false, Some("s-lead"))).await.unwrap();
    assert!(agent.refused.unwrap().contains("only the person"));

    let mut asked = tokio::task::JoinSet::new();
    for _ in 0..8 {
        let socket = running.root.join("volee");
        let socket = Paths::rooted(socket).socket;
        asked.spawn(async move {
            let client = Client::connect(&socket).await.unwrap();
            client.call::<AgainClaim>(claim(false, None)).await.unwrap()
        });
    }
    let answers = asked.join_all().await;
    let given: Vec<_> = answers.iter().filter(|a| a.start.is_some()).collect();
    assert_eq!(given.len(), 1, "{answers:?}");

    // A message written meanwhile does not resume it a second time.
    running.send("k1", None).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(running.resumed().is_empty(), "{:?}", running.resumed());

    let done = |ok: bool| DoneParams {
        session_id: "s-api".to_owned(),
        ok,
        said: "back".to_owned(),
        by: None,
    };
    let acted = running.client.call::<AgainDone>(done(true)).await.unwrap();
    assert!(acted.ok, "{acted:?}");
    let soon = call(claim(false, None)).await.unwrap();
    assert!(soon.start.is_none(), "{soon:?}");
    let acted = running.client.call::<AgainDone>(done(true)).await.unwrap();
    assert!(!acted.ok, "nobody holds it any more");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_left_ended_is_no_longer_to_resume() {
    let running = start(AgentState::Working, |_| ()).await;
    running.prompt_hook("s-api", "go").await;
    running.set(AgentState::Stopped);
    let listed = async |wanted: bool| {
        for _ in 0..TRIES {
            let snapshot = running.client.call::<UiSubscribe>(Empty {}).await.unwrap();
            if snapshot.again.iter().any(|r| r.session_id == "s-api") == wanted {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    };
    assert!(listed(true).await);
    let since = std::time::Instant::now();
    let ending = EndingParams::ends("s-api");
    running.client.call::<RecordsEnding>(ending).await.unwrap();
    assert!(listed(false).await);
    // Said for itself, not when something else of the snapshot moves.
    assert!(since.elapsed() < Duration::from_secs(20));
}

/// A worker released by its coordinator keeps its conversation, not its place
/// (ADR 0050): a message starts it again only when nobody else has it, and
/// then it has it again.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_released_worker_is_started_again_only_in_a_place_nobody_has() {
    let place = tempfile::tempdir().unwrap();
    let folder = place.path().join("refunds");
    std::fs::create_dir(&folder).unwrap();
    let put = |store: &Store, session: &str, name: &str, done_at: Option<i64>| {
        let record = LaunchRecord {
            id: format!("l-{name}"),
            kind: Place::Worker,
            name: name.to_owned(),
            session_id: Some(session.to_owned()),
            seat: Some(Seat {
                folder: folder.clone(),
                mission_folder: folder.clone(),
                ..Seat::default()
            }),
            done_at,
            ..LaunchRecord::default()
        };
        let body = serde_json::to_string(&record).unwrap();
        store.put_launch(&record.id, &body, 1).unwrap();
    };
    let running = start(AgentState::Stopped, |store| {
        put(store, "s-api", "api", Some(1));
        put(store, "s-next", "next", None);
    })
    .await;
    let refused = running.send("k1", None).await.refused.unwrap_or_default();
    assert!(refused.contains("next works in"), "{refused}");
    let path = Paths::rooted(running.root.join("volee")).database();
    let store = Store::open(&path).unwrap();
    let done = |store: &Store| {
        let bodies = store.open_launches().unwrap();
        let mut records = bodies
            .iter()
            .map(|body| serde_json::from_str::<LaunchRecord>(body).unwrap());
        records.find(|r| r.name == "api").unwrap().done_at
    };
    assert_eq!(done(&store), Some(1));
    // The other is released too.
    put(&store, "s-next", "next", Some(2));
    let sent = running.send("k2", None).await;
    assert!(sent.refused.is_none(), "{sent:?}");
    running.letter(|l| l.via.is_some()).await;
    assert_eq!(running.resumed().len(), 1);
    assert_eq!(done(&store), None, "it has its place again");
    // Dead, but still shown running: it needs its place all the same.
    put(&store, "s-api", "api", Some(3));
    running.set(AgentState::Idle);
    running.shown(true).await;
    std::fs::write(running.root.join("listing"), r#"[{"sessionId": "s-api"}]"#).unwrap();
    let sent = running.send("k3", None).await.letter.unwrap();
    for _ in 0..TRIES {
        let all = running.letters().await;
        if all.iter().any(|l| l.id == sent.id && l.via.is_some()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(running.resumed().len(), 2);
    assert_eq!(
        done(&store),
        None,
        "it has its place again, though shown alive"
    );
    running.set(AgentState::Stopped);
    running.shown(false).await;
    std::fs::remove_dir(&folder).unwrap();
    let refused = running.send("k4", None).await.refused.unwrap_or_default();
    assert!(refused.contains("no longer exists"), "{refused}");
    assert_eq!(running.resumed().len(), 2);
}

/// A message to a released worker and the launch of another, at the same
/// moment: one of them has the worktree of the mission, never both.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_and_a_launch_never_share_a_place() {
    let running = start(AgentState::Stopped, |store| {
        let coordinator = LaunchRecord {
            id: "l-coord".to_owned(),
            kind: Place::Mission,
            name: "refunds".to_owned(),
            mission: Some("refunds".to_owned()),
            trees: Some(Vec::new()),
            ..LaunchRecord::default()
        };
        let body = serde_json::to_string(&coordinator).unwrap();
        store.put_launch(&coordinator.id, &body, 1).unwrap();
    })
    .await;
    let path = Paths::rooted(running.root.join("volee")).database();
    let store = Store::open(&path).unwrap();
    let put = |record: &LaunchRecord| {
        let body = serde_json::to_string(record).unwrap();
        store.put_launch(&record.id, &body, 1).unwrap();
    };
    let worker = |name: &str, session: Option<&str>| LaunchRecord {
        id: format!("l-{name}"),
        kind: Place::Worker,
        name: name.to_owned(),
        session_id: session.map(str::to_owned),
        mission: Some("refunds".to_owned()),
        cwd: running.work.clone(),
        ..LaunchRecord::default()
    };
    let api = worker("api", Some("s-api"));
    let api = running.client.call::<MissionSeat>(api).await.unwrap();
    let folder = api.seat.clone().unwrap().folder;
    let socket = running.root.join("volee/volee.sock");
    let other = Client::connect(&socket).await.unwrap();
    let (mut back, mut given) = (0, 0);
    for round in 0..8 {
        put(&LaunchRecord {
            done_at: Some(1),
            ..api.clone()
        });
        let (before, key) = (running.resumed().len(), format!("k{round}"));
        let next = worker(&format!("w{round}"), None);
        // Each is first in turn, by less and less.
        let later = |mine: bool| Duration::from_millis(if mine { 60 / (round / 2 + 1) } else { 0 });
        let (sent, next) = tokio::join!(
            async {
                tokio::time::sleep(later(round % 2 == 0)).await;
                running.send(&key, None).await
            },
            async {
                tokio::time::sleep(later(round % 2 == 1)).await;
                other.call::<MissionSeat>(next).await.unwrap()
            }
        );
        if let Some(letter) = sent.letter {
            for _ in 0..TRIES {
                let all = running.letters().await;
                let now = all.iter().find(|l| l.id == letter.id).unwrap();
                if now.state != LetterState::Waiting && (now.via.is_some() || now.why.is_some()) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
        let resumed = running.resumed().len() > before;
        let has_it = next.seat.as_ref().unwrap().folder == folder;
        assert!(resumed != has_it, "round {round}: {resumed} {has_it}");
        if resumed {
            back += 1;
        } else {
            given += 1;
        }
        put(&LaunchRecord {
            done_at: Some(1),
            ..next
        });
    }
    assert!(back > 0 && given > 0, "{back} {given}");
}

/// From the last look of a release to its end, a message written to the worker
/// waits: it is neither lost with the session nor starts it again (ADR 0050).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_to_a_worker_being_released_waits() {
    let running = start(AgentState::Idle, |_| ()).await;
    let launch = |kind, name: &str, session: &str| LaunchRecord {
        id: session.to_owned(),
        kind,
        name: name.to_owned(),
        session_id: Some(session.to_owned()),
        mission: Some("refunds".to_owned()),
        cwd: running.work.clone(),
        trees: (kind == Place::Mission).then(Vec::new),
        ..LaunchRecord::default()
    };
    let client = &running.client;
    let coordinator = launch(Place::Mission, "refunds", "s-lead");
    client.call::<RecordsPut>(coordinator).await.unwrap();
    let worker = launch(Place::Worker, "api", "s-api");
    client.call::<MissionSeat>(worker).await.unwrap();
    let release = async |step| {
        let params = ReleaseParams {
            session_id: "s-api".to_owned(),
            step,
            by: None,
            ..ReleaseParams::default()
        };
        let said = client.call::<MissionRelease>(params).await.unwrap();
        assert!(said.ok, "{said:?}");
    };
    release(ReleaseStep::Ends).await;
    running.send("k1", None).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    running.set(AgentState::Stopped);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!((running.handed().len(), running.resumed().len()), (0, 0));
    let letter = running.letters().await.remove(0);
    assert_eq!(letter.state, LetterState::Waiting);
    release(ReleaseStep::Kept).await;
    running.letter(sent).await;
    assert_eq!(running.resumed().len(), 1);
}
