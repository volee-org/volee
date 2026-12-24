//! Against the answers recorded on herdr 0.8.2
//! (`tests/fixtures/herdr/`).

use std::sync::{Arc, Mutex};

use super::*;
use crate::process::tests::Table;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("../tests/fixtures/herdr/", $name))
    };
}

const SOCKET: &str = "/tmp/h/.config/herdr/sessions/volee-probe/herdr.sock";

#[derive(Debug, Default)]
struct Fake {
    calls: Mutex<Vec<Vec<String>>>,
    requests: Mutex<Vec<String>>,
    focus_answer: &'static str,
    run_fails: bool,
}

#[derive(Debug)]
struct Shared(Arc<Fake>);

impl HerdrRunner for Shared {
    fn program(&self) -> Option<PathBuf> {
        Some("/bin/herdr".into())
    }

    fn run(&self, _socket: &str, args: &[String]) -> Result<String, String> {
        self.0.calls.lock().unwrap().push(args.to_vec());
        Ok(match (args[0].as_str(), args[1].as_str()) {
            ("pane", "list") => fixture!("pane-list.txt").to_owned(),
            // Every pane's shell is 28315 in the recording: one per pane here.
            ("pane", "process-info") => fixture!("pane-process-info.txt").replace(
                "\"shell_pid\":28315",
                match args[3].as_str() {
                    "w1:p1" => "\"shell_pid\":28315",
                    "w1:p2" => "\"shell_pid\":200",
                    _ => "\"shell_pid\":300",
                },
            ),
            ("pane", "split") => fixture!("pane-split.txt").to_owned(),
            ("tab", "create") => fixture!("tab-create.txt").to_owned(),
            ("pane", "run") if self.0.run_fails => return Err("no".into()),
            _ => "{}".to_owned(),
        })
    }

    fn request(&self, _socket: &str, line: &str) -> Result<String, String> {
        self.0.requests.lock().unwrap().push(line.to_owned());
        Ok(self.0.focus_answer.to_owned())
    }
}

fn vars(pairs: &[(&str, &str)]) -> Vars {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn inside() -> Vars {
    vars(&[
        ("HERDR_SOCKET_PATH", SOCKET),
        ("HERDR_PANE_ID", "w1:p1"),
        ("HERDR_WORKSPACE_ID", "w1"),
    ])
}

fn herdr(fake: Fake, env: Vars) -> (Herdr, Arc<Fake>) {
    let fake = Arc::new(fake);
    let herdr = Herdr::with(
        Box::new(Shared(Arc::clone(&fake))),
        // 900 is a grandchild of the shell of w1:p3.
        Box::new(Table("900 800\n800 300\n300 1\n201 200\n28315 1")),
        env,
        PathBuf::from("/nowhere/herdr.sock"),
    );
    (herdr, fake)
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

fn calls(fake: &Fake, verb: &str) -> Vec<Vec<String>> {
    fake.calls
        .lock()
        .unwrap()
        .iter()
        .filter(|args| args[1] == verb)
        .cloned()
        .collect()
}

fn agent(pid: Option<u32>, cwd: &str, pane: Option<&str>) -> Whereabouts {
    Whereabouts {
        pid,
        cwd: cwd.into(),
        env: pane.map_or_else(Vars::new, |pane| {
            vars(&[("HERDR_PANE_ID", pane), ("HERDR_SOCKET_PATH", SOCKET)])
        }),
        ..Whereabouts::default()
    }
}

fn found(herdr: &Herdr, whereabouts: &Whereabouts) -> (String, How) {
    let found = herdr.locate(whereabouts).unwrap().unwrap();
    (found.pane.id, found.how)
}

#[test]
fn a_pane_is_found_by_variable_then_process_then_directory() {
    let (herdr, _) = herdr(Fake::default(), vars(&[]));
    assert_eq!(
        found(&herdr, &agent(Some(900), "/x", Some("w1:p3"))),
        ("w1:p3".to_owned(), How::Variable)
    );
    // The id came back after a restart with another shell: the walk decides.
    assert_eq!(
        found(&herdr, &agent(Some(201), "/x", Some("w1:p3"))),
        ("w1:p2".to_owned(), How::Process)
    );
    let mut alone = agent(None, "/tmp/volee-probe/with space", None);
    alone.env = vars(&[("HERDR_SOCKET_PATH", SOCKET)]);
    assert_eq!(found(&herdr, &alone), ("w1:p2".to_owned(), How::Directory));
}

#[test]
fn without_a_socket_named_or_running_nothing_is_asked() {
    let (herdr, fake) = herdr(Fake::default(), vars(&[]));
    assert_eq!(herdr.locate(&agent(Some(900), "/x", None)), Ok(None));
    assert_eq!(*fake.calls.lock().unwrap(), Vec::<Vec<String>>::new());
}

fn pane(id: &str) -> Pane {
    Pane {
        server: SOCKET.into(),
        session: "w1".into(),
        session_label: "volee-probe".into(),
        window: "w1:t1".into(),
        id: id.into(),
    }
}

#[test]
fn a_pane_is_focused_through_the_socket() {
    let answered = fixture!("socket-pane-focus.txt");
    let (inner, fake) = herdr(
        Fake {
            focus_answer: answered,
            ..Fake::default()
        },
        inside(),
    );
    assert_eq!(inner.show(&pane("w4:p2")), Ok(Shown::OnScreen));
    let sent: Value = serde_json::from_str(&fake.requests.lock().unwrap()[0]).unwrap();
    assert_eq!(sent["method"], "pane.focus");
    assert_eq!(sent["params"]["pane_id"], "w4:p2");
    let (outer, _) = herdr(
        Fake {
            focus_answer: answered,
            ..Fake::default()
        },
        vars(&[]),
    );
    let shown = outer.show(&pane("w4:p2")).unwrap();
    assert!(
        matches!(&shown, Shown::PaneOnly(why) if why.contains("herdr session attach volee-probe")),
        "{shown:?}"
    );
    let (gone, _) = herdr(
        Fake {
            focus_answer: fixture!("socket-pane-focus-gone.txt"),
            ..Fake::default()
        },
        inside(),
    );
    assert!(gone.show(&pane("w9:p9")).is_err());
}

#[test]
fn there_is_no_float_a_split_gets_the_typed_or_quoted_line() {
    let (herdr, fake) = herdr(Fake::default(), inside());
    herdr
        .float(
            &pane("w1:p1"),
            Path::new("/work tree"),
            &words(&["git push -u origin x"]),
            Run::Typed,
        )
        .unwrap();
    assert_eq!(
        calls(&fake, "split")[0],
        words(&[
            "pane",
            "split",
            "w1:p1",
            "--direction",
            "down",
            "--cwd",
            "/work tree",
            "--no-focus"
        ])
    );
    assert_eq!(
        calls(&fake, "send-text")[0],
        words(&["pane", "send-text", "w1:p3", "git push -u origin x"])
    );
    assert_eq!(
        calls(&fake, "run"),
        Vec::<Vec<String>>::new(),
        "typed is never run"
    );
    herdr
        .float(
            &pane("w1:p1"),
            Path::new("/w"),
            &words(&["printf", "a b", "$HOME"]),
            Run::Now,
        )
        .unwrap();
    assert_eq!(calls(&fake, "run")[0][3], "printf 'a b' '$HOME'");
    let before = calls(&fake, "split").len();
    assert!(
        herdr
            .float(
                &pane("w1:p1"),
                Path::new("/w"),
                &words(&["x\n"]),
                Run::Typed
            )
            .is_err()
    );
    assert_eq!(calls(&fake, "split").len(), before);
}

#[test]
fn a_tab_opens_in_the_current_workspace_and_is_closed_if_nothing_starts() {
    let (inner, fake) = herdr(Fake::default(), inside());
    let pane_opened = inner
        .open_tab("", "worker", Path::new("/w"), &words(&["claude", "a task"]))
        .unwrap();
    assert_eq!(pane_opened.id, "w1:p2");
    let create = &calls(&fake, "create")[0];
    assert!(
        create.ends_with(&words(&["--no-focus", "--workspace", "w1"])),
        "{create:?}"
    );
    assert_eq!(calls(&fake, "run")[0][3], "claude 'a task'");
    let (failing, fake) = herdr(
        Fake {
            run_fails: true,
            ..Fake::default()
        },
        inside(),
    );
    assert!(
        failing
            .open_tab("", "worker", Path::new("/w"), &words(&["claude", "x"]))
            .is_err()
    );
    assert_eq!(calls(&fake, "close"), [words(&["pane", "close", "w1:p2"])]);
}

#[test]
fn the_herdr_tuios_answers_for_is_left_to_tuios() {
    let env = vars(&[
        ("HERDR_PANE_ID", "w6c89:p9501"),
        ("HERDR_SOCKET_PATH", "/run/tuios/tuios.sock.herdr"),
    ]);
    let (herdr, fake) = herdr(Fake::default(), env.clone());
    assert!(!herdr.current(&env));
    let mut whereabouts = agent(Some(900), "/x", None);
    whereabouts.env = env;
    assert_eq!(herdr.locate(&whereabouts), Ok(None));
    assert_eq!(*fake.calls.lock().unwrap(), Vec::<Vec<String>>::new());
}

#[test]
fn a_view_is_the_command_that_attaches_to_the_terminal_of_the_pane() {
    let (herdr, _) = herdr(Fake::default(), vars(&[]));
    let Some(Endpoint::Viewer { argv, env, .. }) = herdr.endpoint(&pane("w1:p3")) else {
        panic!("a view");
    };
    assert_eq!(argv[..3], words(&["/bin/herdr", "terminal", "attach"]));
    assert!(argv[3].starts_with("term_"), "{argv:?}");
    assert_eq!(env, [("HERDR_SOCKET_PATH".to_owned(), SOCKET.to_owned())]);
    assert!(herdr.endpoint(&pane("w9:p9")).is_none());
}

#[test]
fn a_pane_volee_did_not_open_is_never_closed() {
    let (herdr, fake) = herdr(Fake::default(), inside());
    assert!(herdr.close(&pane("w1:p1")).is_err());
    assert_eq!(calls(&fake, "close"), Vec::<Vec<String>>::new());
}
