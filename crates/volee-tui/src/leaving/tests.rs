use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;

use ratatui::crossterm::event::KeyEvent;

use super::*;
use crate::fixture::snapshot;
use crate::run::call;

/// A daemon that answers one request with `result`, `after` a while; without
/// one it never answers.
fn daemon(at: &Path, after: Duration, result: Option<&str>) -> PathBuf {
    let socket = at.join("s");
    let listener = UnixListener::bind(&socket).unwrap();
    let answer = result.map(|result| format!(r#"{{"jsonrpc":"2.0","id":1,"result":{result}}}"#));
    thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut asked = String::new();
        BufReader::new(&stream).read_line(&mut asked).unwrap();
        thread::sleep(after);
        match answer {
            Some(answer) => writeln!(&stream, "{answer}").unwrap(),
            None => thread::sleep(Duration::from_secs(60)),
        }
    });
    socket
}

struct Out {
    way: Way,
    app: App,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
    go_on: Sender<()>,
    _keyboard: Receiver<()>,
}

/// What the wait gave: what is left, what it said on screen, how long it took.
type Waited = (Closed, Vec<String>, Duration);

impl Out {
    fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        let (go_on, keyboard) = mpsc::channel();
        let mut app = App::new("volee");
        app.now = crate::fixture::NOW;
        app.take(snapshot());
        Self {
            way: Way::default(),
            app,
            sender,
            receiver,
            go_on,
            _keyboard: keyboard,
        }
    }

    fn does(&self, asked: &Call, socket: &Path) {
        call(
            asked,
            socket,
            self.way.carry(self.app.deed(asked), &self.sender),
        );
    }

    fn waits(&self, patience: Patience) -> Waited {
        let mut said = Vec::new();
        let since = Instant::now();
        let unconfirmed = last_word(
            &self.way,
            &self.receiver,
            &self.go_on,
            patience,
            |_| {},
            |words| said.push(words.to_owned()),
        );
        let closed = Closed {
            result: Ok(()),
            unconfirmed,
        };
        (closed, said, since.elapsed())
    }

    fn types(&self, code: KeyCode, modifiers: KeyModifiers) {
        let key = Event::Key(KeyEvent::new(code, modifiers));
        self.sender.send(Message::Input(key)).unwrap();
    }
}

fn allow() -> Call {
    Call::Decide("d1".to_owned(), Decision::Allow { suggestion: None })
}

const DONE: &str = r#"{"ok":true,"message":"allowed"}"#;
const LONG: Patience = Patience {
    short: Duration::from_secs(30),
    long: Duration::from_secs(30),
};

#[test]
fn an_answer_on_its_way_is_waited_for() {
    let dir = tempfile::tempdir().unwrap();
    let slow = Duration::from_millis(700);
    let socket = daemon(dir.path(), slow, Some(DONE));
    let out = Out::new();
    out.does(&allow(), &socket);
    let (closed, said, took) = out.waits(LONG);
    assert_eq!(closed.words("volee"), None);
    assert!(took >= slow && took < LONG.short, "{took:?}");
    assert_eq!(
        said,
        ["closing (q leaves at once) · still on its way: your answer to api-orders (allow)"]
    );
}

#[test]
fn a_daemon_that_never_answers_is_not_waited_for_long_and_it_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let socket = daemon(dir.path(), Duration::ZERO, None);
    let out = Out::new();
    out.does(&allow(), &socket);
    let short = Duration::from_secs(1);
    let (closed, _, took) = out.waits(Patience { short, ..LONG });
    assert!(took >= short && took < LONG.short, "{took:?}");
    assert_eq!(
        closed.words("volee").unwrap(),
        "not confirmed when volee closed:\n  \
         your answer to api-orders (allow)\n    \
         no answer after 1 seconds\n\
         Claude Code still shows its own question if the answer did not reach it."
    );
}

#[test]
fn a_daemon_that_is_gone_costs_no_wait() {
    let dir = tempfile::tempdir().unwrap();
    let out = Out::new();
    out.does(&allow(), &dir.path().join("none"));
    let (closed, _, took) = out.waits(LONG);
    assert!(took < Duration::from_secs(5), "{took:?}");
    let words = closed.words("volee").unwrap();
    assert!(
        words.contains("your answer to api-orders (allow)"),
        "{words}"
    );
    assert!(
        words.contains("the volee daemon is not reachable"),
        "{words}"
    );
}

#[test]
fn nothing_on_its_way_is_no_wait_and_a_read_is_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let socket = daemon(dir.path(), Duration::ZERO, None);
    let out = Out::new();
    out.does(&Call::Journal, &socket);
    let (closed, said, took) = out.waits(LONG);
    assert_eq!(closed.words("volee"), None);
    assert!(
        said.is_empty() && took < Duration::from_millis(100),
        "{took:?}"
    );
}

#[test]
fn a_second_q_and_ctrl_c_leave_at_once_and_no_other_key() {
    for (code, modifiers) in [
        (KeyCode::Char('q'), KeyModifiers::NONE),
        (KeyCode::Char('c'), KeyModifiers::CONTROL),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let socket = daemon(dir.path(), Duration::ZERO, None);
        let out = Out::new();
        out.does(&allow(), &socket);
        out.types(KeyCode::Char('c'), KeyModifiers::NONE);
        out.types(KeyCode::Enter, KeyModifiers::NONE);
        out.types(code, modifiers);
        let (closed, _, took) = out.waits(LONG);
        assert!(took < Duration::from_secs(5), "{took:?}");
        let words = closed.words("volee").unwrap();
        assert!(words.contains("you left before the answer came"), "{words}");
    }
    // Other keys were let through one after the other, `ctrl+q` too, which stops
    // writing to an agent: none left.
    let dir = tempfile::tempdir().unwrap();
    let socket = daemon(dir.path(), Duration::from_millis(400), Some(DONE));
    let out = Out::new();
    out.does(&allow(), &socket);
    out.types(KeyCode::Char('q'), KeyModifiers::CONTROL);
    out.types(KeyCode::Esc, KeyModifiers::NONE);
    assert_eq!(out.waits(LONG).0.words("volee"), None);
}

#[test]
fn a_refusal_that_comes_during_the_wait_is_said_with_the_words_typed() {
    let dir = tempfile::tempdir().unwrap();
    let refused = r#"{"ok":false,"message":"Not sent: it works on something else."}"#;
    let socket = daemon(dir.path(), Duration::ZERO, Some(refused));
    let out = Out::new();
    let fix = Call::Fix("api-orders".to_owned(), "rename it\nand test it".to_owned());
    out.does(&fix, &socket);
    let (closed, ..) = out.waits(LONG);
    assert_eq!(
        closed.words("volee").unwrap(),
        "not confirmed when volee closed:\n  \
         your fix request to api-orders\n    \
         Not sent: it works on something else.\n    \
         your words:\n      \
         rename it\n      \
         and test it"
    );
}

/// The answer came, and the loop never drew it: the person does not know.
#[test]
fn a_refusal_is_said_until_it_was_on_screen_and_not_after() {
    let refusal = || {
        let acted = Acted {
            ok: false,
            message: "no".to_owned(),
        };
        Message::Reply(Box::new(Reply::Setting(acted)))
    };
    let out = Out::new();
    let deed = || Some(Deed::asked("the setting theme"));
    for _ in 0..2 {
        let sent = out.way.carry(deed(), &out.sender).send(refusal());
        assert!(sent.is_ok());
    }
    let ids: Vec<u64> = (out.receiver.try_iter())
        .map(|message| match message {
            Message::Came(id, Some(_)) => id,
            _ => panic!("an answer has the number of its action"),
        })
        .collect();
    // One was drawn. The other came with the key that quits.
    out.way.heard(ids[0]);
    out.way.shown();
    out.way.heard(ids[1]);
    let (closed, ..) = out.waits(LONG);
    assert_eq!(closed.unconfirmed.len(), 1);
}

/// One setting leaves once the one before is answered: quitting waits for both.
#[test]
fn what_waits_for_an_answer_leaves_during_the_wait() {
    let out = Out::new();
    let ask = |name: &str, after: Duration| {
        let deed = Deed::asked(format!("the setting {name}"));
        let carrier = out.way.carry(Some(deed), &out.sender);
        thread::spawn(move || {
            thread::sleep(after);
            let acted = Acted {
                ok: true,
                message: String::new(),
            };
            carrier.send(Message::Reply(Box::new(Reply::Setting(acted))))
        });
    };
    ask("theme", Duration::ZERO);
    // It is answered before the wait starts, and the loop did not hear it yet.
    thread::sleep(Duration::from_millis(100));
    let slow = Duration::from_millis(300);
    let mut second = false;
    let since = Instant::now();
    let left = last_word(
        &out.way,
        &out.receiver,
        &out.go_on,
        LONG,
        |_| {
            if !std::mem::replace(&mut second, true) {
                ask("sound", slow);
            }
        },
        |_| {},
    );
    assert_eq!(left, []);
    assert!(second && since.elapsed() >= slow);
}

/// What this program does itself, a merge or a removal is not cut by the wait of an
/// answer, nor is what was agreed to with it.
#[test]
fn what_is_better_slow_than_cut_is_waited_for_longer() {
    let out = Out::new();
    let patience = Patience {
        short: Duration::from_millis(200),
        ..LONG
    };
    let tidy = Call::Tidy("/r".into(), "/r/birch".into(), false);
    // Its answer launches the agent the action needs.
    let start = Call::Act(Box::new(volee_proto::work::ActParams {
        mission: "m".to_owned(),
        what: volee_proto::work::Change::Start {
            id: 1,
            model: None,
            effort: None,
            now: false,
            untested: false,
        },
        by: None,
        key: String::new(),
    }));
    for deed in [
        Some(Deed::here("the close of the mission m")),
        out.app.deed(&tidy),
        out.app.deed(&start),
    ] {
        let carrier = out.way.carry(deed, &out.sender);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(700));
            let acted = Acted {
                ok: true,
                message: String::new(),
            };
            carrier.send(Message::Reply(Box::new(Reply::Acted {
                title: "close",
                acted,
            })))
        });
        assert_eq!(out.waits(patience).0.words("volee"), None);
    }
}

/// One yes to several worktrees: each leaves after the one before, and those that
/// never did are named.
#[test]
fn the_worktrees_agreed_to_at_once_follow_each_other_or_are_named() {
    let mut app = Out::new().app;
    let going = |name: &str| crate::act::trees::Going {
        repo: "/r".into(),
        path: format!("/r/{name}").into(),
        name: format!("r {name}"),
        proof: String::new(),
        not_noted: false,
    };
    app.tidy_all(vec![going("birch"), going("elm"), going("oak")]);
    let ok = Acted {
        ok: true,
        message: String::new(),
    };
    let next = app.reply(Reply::Acted {
        title: "tidy",
        acted: ok,
    });
    let Some(crate::app::Effect::Call(next)) = next else {
        panic!("{next:?}");
    };
    assert_eq!(
        app.deed(&next).unwrap().what,
        "the removal of the worktree elm"
    );
    let left: Vec<String> = app
        .never_left()
        .into_iter()
        .map(|one| one.deed.what)
        .collect();
    assert_eq!(left, ["the removal of the worktree r oak"]);
}

#[test]
fn what_stops_without_an_answer_is_no_wait_and_is_said() {
    let out = Out::new();
    let carrier = out
        .way
        .carry(Some(Deed::here("the launch of birch")), &out.sender);
    thread::spawn(move || drop(carrier));
    let (closed, _, took) = out.waits(LONG);
    assert!(took < Duration::from_secs(5), "{took:?}");
    let words = closed.words("volee").unwrap();
    assert!(
        words.contains("the launch of birch\n    it stopped without an answer"),
        "{words}"
    );
}

/// What this program does itself ends with it, what the daemon does may have
/// been done: neither is said to be sent or lost.
#[test]
fn what_is_not_known_is_not_said_to_be_known() {
    let out = Out::new();
    let answers = BTreeMap::from([("Which tree?".to_owned(), "the old oak".to_owned())]);
    let answer = Call::Decide("d1".to_owned(), Decision::Answer { answers });
    let _carriers = [
        out.way.carry(out.app.deed(&answer), &out.sender),
        out.way
            .carry(Some(Deed::asked("the setting theme")), &out.sender),
        out.way
            .carry(Some(Deed::here("the launch of birch")), &out.sender),
    ];
    let (closed, said, _) = out.waits(Patience {
        short: Duration::from_millis(400),
        long: Duration::from_millis(400),
    });
    assert_eq!(
        said,
        ["closing (q leaves at once) · still on its way: your answer to api-orders, and 2 more"]
    );
    insta::assert_snapshot!(closed.words("volee").unwrap(), @r"
    not confirmed when volee closed:
      your answer to api-orders
        no answer after 0 seconds
        your words:
          the old oak
      the setting theme
        no answer after 0 seconds
      the launch of birch
        no answer after 0 seconds
    Claude Code still shows its own question if the answer did not reach it.
    It may have been done or not: `volee` shows what is there now.
    What volee was doing itself stopped with it, maybe halfway: `volee` shows what is there now.
    ");
}

#[test]
fn the_wait_is_said_over_the_last_line_only() {
    let mut buffer = Buffer::with_lines(["the tree of agents", "NORMAL  q quit   "]);
    draw("closing once this is answered", &mut buffer);
    let row = |y| -> String { (0..18).map(|x| buffer[(x, y)].symbol()).collect() };
    assert_eq!(row(0), "the tree of agents");
    assert_eq!(row(1), "  closing once th…");
    draw(
        "no room",
        &mut Buffer::empty(ratatui::layout::Rect::new(0, 0, 10, 0)),
    );
}

#[test]
fn what_was_asked_of_a_mission_is_said_with_the_name_people_call_it() {
    let mut out = Out::new();
    let mut machine = crate::fixture::missions();
    machine.missions[0].shown = Some("faster-checkout".to_owned());
    let mission = machine.missions[0].name.clone();
    out.app.take(machine);
    let ask = Call::Act(Box::new(volee_proto::work::ActParams {
        mission: mission.clone(),
        what: volee_proto::work::Change::Ask {
            words: "Add a test".to_owned(),
            model: None,
            effort: None,
            now: false,
        },
        by: None,
        key: String::new(),
    }));
    let rename = Call::Rename(Box::new(volee_proto::work::RenameParams {
        mission,
        name: "checkout".to_owned(),
        by: None,
    }));
    let said = |call: &Call| out.app.deed(call).unwrap().what;
    assert_eq!(said(&ask), "what you asked of the mission faster-checkout");
    assert_eq!(said(&rename), "the new name of faster-checkout");
}
