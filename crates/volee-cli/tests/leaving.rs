//! `↵` then `q` in one go, with the real program on a real terminal: volee
//! closes once the answer arrived, or says that nobody confirmed it. The daemon
//! is a stand-in, and every directory a temporary one.

#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use volee_live::{Code, Input, Key, Program, Size, Update};
use volee_proto::act::Decide;
use volee_proto::methods::{Method, Status};
use volee_proto::ui::{DecisionCard, DecisionKind, Snapshot, UiAgent, UiSubscribe};

/// How the stand-in takes a decision.
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    /// After a while.
    Late(Duration),
    Never,
    /// Its socket goes away as soon as the interface is there.
    Gone,
}

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(since.unwrap().as_millis()).unwrap()
}

/// One agent, which asks for a permission.
fn snapshot() -> Snapshot {
    Snapshot {
        revision: 1,
        updated_at: Some(now()),
        agents: vec![UiAgent {
            session_id: "s-birch".to_owned(),
            name: Some("birch".to_owned()),
            ..UiAgent::default()
        }],
        decisions: vec![DecisionCard {
            id: "d1".to_owned(),
            kind: DecisionKind::Permission,
            session_id: "s-birch".to_owned(),
            tool_name: "Bash".to_owned(),
            summary: "Bash: ls trees".to_owned(),
            tool_input: json!({ "command": "ls trees" }),
            suggestions: Vec::new(),
            questions: Value::Null,
            created_at: now(),
            expires_at: now() + 600_000,
            asked_by: None,
        }],
        ..Snapshot::default()
    }
}

fn answer(mut stream: &UnixStream, result: &Value) {
    let _ = writeln!(
        stream,
        "{}",
        json!({"jsonrpc": "2.0", "id": 1, "result": result})
    );
}

/// Answers one connection. What it does not know it leaves without an answer:
/// a read, which nothing waits for.
fn serve(stream: &UnixStream, takes: Takes, took: &AtomicBool) {
    let mut lines = BufReader::new(stream).lines();
    while let Some(Ok(line)) = lines.next() {
        let asked: Value = serde_json::from_str(&line).unwrap();
        let id = asked["id"].clone();
        let method = asked["method"].as_str().unwrap_or_default();
        if method == Status::NAME {
            let status = json!({
                "version": env!("CARGO_PKG_VERSION"),
                "protocol": volee_proto::PROTOCOL_VERSION,
                "pid": std::process::id(),
                "started_at": now(),
                "harnesses": [],
            });
            let said = json!({"jsonrpc": "2.0", "id": id, "result": status});
            let _ = writeln!(&*stream, "{said}");
        } else if method == UiSubscribe::NAME {
            answer(stream, &serde_json::to_value(snapshot()).unwrap());
        } else if method == Decide::NAME
            && let Takes::Late(after) = takes
        {
            thread::sleep(after);
            took.store(true, Ordering::SeqCst);
            answer(stream, &json!({"ok": true, "message": "allowed"}));
        }
    }
}

struct Terminal {
    keys: volee_live::Handle,
    frames: Receiver<Update>,
    screen: Arc<Mutex<String>>,
}

impl Terminal {
    fn open(program: Program) -> Self {
        let (keys, inbox) = volee_live::channel();
        let (said, frames) = mpsc::channel();
        thread::spawn(move || {
            let size = Size {
                columns: 140,
                rows: 44,
            };
            volee_live::run_program(inbox, &program, size, &mut |update| {
                let _ = said.send(update);
            });
        });
        Self {
            keys,
            frames,
            screen: Arc::default(),
        }
    }

    /// Waits until the screen shows `words`, and returns it.
    fn shows(&self, words: &str) -> String {
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(40) {
            let Ok(Update::Frame(frame)) = self.frames.recv_timeout(Duration::from_secs(1)) else {
                continue;
            };
            let rows = (0..frame.rows).map(|y| {
                let row = frame.row(y).iter().map(|cell| {
                    if cell.text.is_empty() {
                        " "
                    } else {
                        cell.text.as_str()
                    }
                });
                row.collect::<String>().trim_end().to_owned()
            });
            let text = rows.collect::<Vec<_>>().join("\n");
            self.screen.lock().unwrap().clone_from(&text);
            if text.contains(words) {
                return text;
            }
        }
        panic!("{words:?} never came:\n{}", self.screen.lock().unwrap());
    }

    /// Types `keys`, where a new line is `↵`.
    fn types(&self, keys: &str) {
        for c in keys.chars() {
            let code = if c == '\n' {
                Code::Enter
            } else {
                Code::Char(c)
            };
            self.keys.send(Input::Key(Key {
                code,
                shift: false,
                ctrl: false,
                alt: false,
            }));
        }
    }
}

/// Answers and quits in one go. What the terminal says once volee is closed,
/// how long it took to close, and whether the answer had arrived by then.
fn answers_and_quits(root: &Path, takes: Takes) -> (String, Duration, bool) {
    for name in ["home", "config", "state"] {
        std::fs::create_dir(root.join(name)).unwrap();
    }
    std::fs::write(root.join("config/config.lua"), "return {}\n").unwrap();
    let socket = root.join("state/volee.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let took = Arc::new(AtomicBool::new(false));
    let noted = Arc::clone(&took);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let (stream, noted) = (stream.unwrap(), Arc::clone(&noted));
            thread::spawn(move || serve(&stream, takes, &noted));
        }
    });
    let at = |name: &str| root.join(name).display().to_string();
    let env = [
        ("HOME", at("home")),
        ("VOLEE_CONFIG_DIR", at("config")),
        ("VOLEE_STATE_DIR", at("state")),
        ("VOLEE_SOCKET", socket.display().to_string()),
        ("PATH", "/usr/bin:/bin".to_owned()),
    ];
    // The shell of the person, who sees what volee leaves on their terminal.
    let script = format!(
        "'{}'; echo closed with $?; sleep 60",
        env!("CARGO_BIN_EXE_volee")
    );
    let terminal = Terminal::open(Program {
        argv: ["/bin/sh", "-c", &script].map(str::to_owned).to_vec(),
        cwd: root.to_owned(),
        env: env.map(|(name, value)| (name.to_owned(), value)).to_vec(),
        unset: ["TMUX", "TUIOS_ENV", "HERDR_ENV", "REX_BLOCK", "NO_COLOR"]
            .map(str::to_owned)
            .to_vec(),
        at_once: true,
        colours: volee_live::Colours::default(),
    });
    terminal.shows("ls trees");
    terminal.types("M");
    terminal.shows("this time only");
    // A request takes no key right after it appears.
    thread::sleep(Duration::from_secs(1));
    terminal.types("1");
    thread::sleep(Duration::from_secs(1));
    if takes == Takes::Gone {
        std::fs::remove_file(&socket).unwrap();
    }
    let since = Instant::now();
    // It is sent and Messages closes. The `q` that closed it, pressed twice, leaves
    // nothing: the next one quits, long before the answer leaves by itself.
    terminal.types("\nq");
    thread::sleep(Duration::from_secs(1));
    terminal.types("q");
    let left = terminal.shows("closed with 0");
    (left, since.elapsed(), took.load(Ordering::SeqCst))
}

fn home() -> tempfile::TempDir {
    // Under /tmp: the path of a socket may not be long.
    tempfile::Builder::new().tempdir_in("/tmp").unwrap()
}

#[test]
fn an_answer_given_right_before_quitting_arrives() {
    let root = home();
    let late = Takes::Late(Duration::from_millis(1500));
    let (left, _, arrived) = answers_and_quits(root.path(), late);
    assert!(arrived, "volee closed before its answer arrived:\n{left}");
    assert!(!left.contains("not confirmed"), "{left}");
}

#[test]
fn an_answer_nobody_confirms_is_said_in_the_terminal() {
    let root = home();
    let (left, took, _) = answers_and_quits(root.path(), Takes::Never);
    assert!(took >= Duration::from_secs(5), "{took:?}");
    for words in [
        "not confirmed when volee closed:",
        "your answer to birch (allow)",
        "no answer after 5 seconds",
        "Claude Code still shows its own question",
    ] {
        assert!(left.contains(words), "{words}:\n{left}");
    }
}

#[test]
fn a_daemon_that_is_gone_does_not_hold_the_terminal() {
    let root = home();
    let (left, took, _) = answers_and_quits(root.path(), Takes::Gone);
    assert!(took < Duration::from_secs(5), "{took:?}");
    assert!(left.contains("the volee daemon is not reachable"), "{left}");
}
