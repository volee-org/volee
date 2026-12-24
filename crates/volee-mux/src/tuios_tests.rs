//! Against the answers recorded on tuios 0.12.1
//! (`tests/fixtures/tuios/`).

use std::sync::{Arc, Mutex};

use super::*;
use crate::process::tests::Table;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("../tests/fixtures/tuios/", $name))
    };
}

/// The first window of the session `probe`, whose shell is 37542.
const FIRST: &str = "af9067a6-7713-478b-a511-421e20ed08df";
/// The window `sh` of the session `sz`.
const SH: &str = "8051c36d-c7fe-43e1-b36f-a60eed5afe81";
/// The window `new-window` answers with.
const NEW: &str = "1c0c12f6-7c85-4b59-bed7-acc5e2381e47";

#[derive(Debug, Default)]
struct Fake {
    calls: Mutex<Vec<(String, String, Value)>>,
    nobody_looks: bool,
    text_refused: bool,
    down: bool,
}

#[derive(Debug)]
struct Shared(Arc<Fake>);

impl TuiosRunner for Shared {
    fn program(&self) -> Option<PathBuf> {
        Some("/bin/tuios".into())
    }

    fn call(&self, server: &str, verb: &str, params: &str) -> Result<String, String> {
        let params: Value = serde_json::from_str(params).unwrap();
        self.0
            .calls
            .lock()
            .unwrap()
            .push((server.to_owned(), verb.to_owned(), params.clone()));
        if self.0.down {
            return Err("tuios: the daemon is not running".into());
        }
        Ok(match verb {
            "list-sessions" => fixture!("list-sessions.txt"),
            "list-windows" if params["session"] == "probe" => fixture!("list-windows-probe.txt"),
            "list-windows" => fixture!("list-windows-sz.txt"),
            "list-workspaces" => fixture!("list-workspaces.txt"),
            "resolve-pane" => {
                let pids = params["pids"].as_array().unwrap();
                if pids.contains(&json!(37542)) {
                    fixture!("resolve-pane.txt")
                } else {
                    fixture!("resolve-pane-none.txt")
                }
            }
            "new-window" => fixture!("new-window.txt"),
            "popup" if self.0.nobody_looks => fixture!("popup-no-client.txt"),
            "popup" => fixture!("popup.txt"),
            "send-text" if self.0.text_refused => {
                r#"{"error":{"code":"forbidden","message":"this pane may not write"}}"#
            }
            "focus-window" if params["window"] == "nope" => fixture!("focus-window-gone.txt"),
            _ => r#"{"type":"ok"}"#,
        }
        .to_owned())
    }
}

/// The variables of a recorded pane, `probe`'s first one.
fn pane_env() -> Vars {
    let mut env: Vars = fixture!("pane-env.txt")
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    env.insert("TUIOS_PANE_ID".into(), FIRST.into());
    env.insert("PATH".into(), "/bin".into());
    env
}

fn tuios(fake: Fake, env: Vars) -> (Tuios, Arc<Fake>) {
    let fake = Arc::new(fake);
    let tuios = Tuios::with(
        Box::new(Shared(Arc::clone(&fake))),
        // 900 is a grandchild of the shell of the first window.
        Box::new(Table("900 800\n800 37542\n37542 1\n901 1")),
        env,
    );
    (tuios, fake)
}

fn calls(fake: &Fake, verb: &str) -> Vec<Value> {
    fake.calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, v, _)| v == verb)
        .map(|(_, _, params)| params.clone())
        .collect()
}

fn agent(pid: Option<u32>, cwd: &str, env: Vars) -> Whereabouts {
    Whereabouts {
        pid,
        cwd: cwd.into(),
        env,
        ..Whereabouts::default()
    }
}

fn pane(session: &str, id: &str) -> Pane {
    Pane {
        server: "volee-mux".into(),
        session: session.into(),
        session_label: session.into(),
        window: "1".into(),
        id: id.into(),
    }
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

#[test]
fn a_pane_is_found_by_variable_then_process() {
    let (tuios, _) = tuios(Fake::default(), Vars::new());
    let found = tuios
        .locate(&agent(Some(900), "/x", pane_env()))
        .unwrap()
        .unwrap();
    assert_eq!(found.how, How::Variable);
    assert_eq!(found.pane, pane("probe", FIRST));
    // The variable of another pane, kept by what runs there now: the process
    // decides.
    let mut moved = pane_env();
    moved.insert("TUIOS_PANE_ID".into(), SH.into());
    let found = tuios
        .locate(&agent(Some(900), "/x", moved))
        .unwrap()
        .unwrap();
    assert_eq!((found.pane.id.as_str(), found.how), (FIRST, How::Process));
}

#[test]
fn a_process_outside_every_pane_is_not_the_pane_its_variables_name() {
    let (tuios, _) = tuios(Fake::default(), Vars::new());
    assert_eq!(
        tuios.locate(&agent(Some(901), "/x", pane_env())),
        Ok(None),
        "a tmux started in a tuios pane keeps its variables"
    );
    // Several windows are in that directory: volee does not choose.
    assert_eq!(
        tuios.locate(&agent(Some(901), "/private/tmp/vm", pane_env())),
        Err(MuxError::Ambiguous("tuios"))
    );
}

#[test]
fn the_server_is_the_one_the_agent_names_and_else_the_default_one() {
    let (tuios, fake) = tuios(Fake::default(), Vars::new());
    let _ = tuios.locate(&agent(Some(900), "/x", pane_env()));
    let _ = tuios.locate(&agent(Some(900), "/x", Vars::new()));
    let servers: Vec<String> = fake
        .calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, verb, _)| verb == "resolve-pane")
        .map(|(server, _, _)| server.clone())
        .collect();
    assert_eq!(servers, ["volee-mux", ""]);
}

#[test]
fn a_server_that_is_not_running_has_no_pane() {
    let (tuios, _) = tuios(
        Fake {
            down: true,
            ..Fake::default()
        },
        Vars::new(),
    );
    assert_eq!(tuios.locate(&agent(Some(900), "/x", Vars::new())), Ok(None));
}

#[test]
fn a_tuios_pane_is_not_a_herdr_pane() {
    let env = pane_env();
    assert!(speaks_for_herdr(&env));
    let (tuios, _) = tuios(Fake::default(), env.clone());
    assert!(tuios.current(&env));
    let mut herdr = env;
    herdr.insert("HERDR_SOCKET_PATH".into(), "/h/.config/herdr.sock".into());
    assert!(!speaks_for_herdr(&herdr));
}

#[test]
fn showing_a_pane_moves_the_client_volee_is_on_and_no_other() {
    let (inner, fake) = tuios(Fake::default(), pane_env());
    assert_eq!(inner.show(&pane("sz", SH)), Ok(Shown::OnScreen));
    assert_eq!(
        calls(&fake, "focus-window"),
        [json!({"session": "sz", "window": SH})]
    );
    assert_eq!(calls(&fake, "switch-session"), [json!({"name": "sz"})]);
    let (outer, fake) = tuios(Fake::default(), Vars::new());
    assert!(matches!(
        outer.show(&pane("probe", FIRST)),
        Ok(Shown::PaneOnly(_))
    ));
    assert_eq!(
        outer.show(&pane("sz", SH)),
        Ok(Shown::AttachWith(
            "tuios --server volee-mux attach sz".into()
        ))
    );
    assert_eq!(calls(&fake, "switch-session"), Vec::<Value>::new());
    assert!(outer.show(&pane("sz", "nope")).is_err());
}

#[test]
fn a_tab_is_a_free_workspace_named_after_it() {
    let (inner, fake) = tuios(Fake::default(), pane_env());
    let opened = inner
        .open_tab("", "docs", Path::new("/w"), &words(&["claude", "a task"]))
        .unwrap();
    assert_eq!(opened.id, NEW);
    let new = &calls(&fake, "new-window")[0];
    assert_eq!(new["session"], "probe");
    assert_eq!(new["workspace"], 3, "the first one that holds nothing");
    assert_eq!(new["command"], json!(["claude", "a task"]));
    assert_eq!(new["focus"], false);
    assert_eq!(calls(&fake, "set-workspace-name")[0]["name"], "docs");
}

#[test]
fn a_typed_command_is_not_run_nor_given_the_keyboard() {
    let (inner, fake) = tuios(Fake::default(), pane_env());
    let near = pane("sz", SH);
    let argv = words(&["git push -u origin x"]);
    inner
        .float(&near, Path::new("/w"), &argv, Run::Typed)
        .unwrap();
    assert_eq!(calls(&fake, "new-window")[0]["focus"], false);
    assert_eq!(
        calls(&fake, "send-text"),
        [json!({"session": "sz", "window": NEW, "text": "git push -u origin x"})]
    );
    let before = calls(&fake, "new-window").len();
    assert!(
        inner
            .float(&near, Path::new("/w"), &words(&["x\n"]), Run::Typed)
            .is_err()
    );
    assert_eq!(calls(&fake, "new-window").len(), before);
    // Refused: the window it opened for it does not stay.
    let (refused, fake) = tuios(
        Fake {
            text_refused: true,
            ..Fake::default()
        },
        pane_env(),
    );
    let why = refused
        .float(&near, Path::new("/w"), &argv, Run::Typed)
        .unwrap_err();
    assert!(why.to_string().contains("may not write"), "{why}");
    assert_eq!(calls(&fake, "close-window")[0]["window"], NEW);
}

#[test]
fn a_command_to_run_now_is_a_popup_or_a_window_when_nobody_looks() {
    let argv = words(&["nvim", "a b"]);
    let near = pane("sz", SH);
    let (inner, fake) = tuios(Fake::default(), pane_env());
    inner
        .float(&near, Path::new("/w"), &argv, Run::Now)
        .unwrap();
    assert_eq!(
        calls(&fake, "popup")[0]["command"],
        json!(["/usr/bin/env", "PATH=/bin", "nvim", "a b"])
    );
    assert_eq!(calls(&fake, "new-window"), Vec::<Value>::new());
    let (alone, fake) = tuios(
        Fake {
            nobody_looks: true,
            ..Fake::default()
        },
        pane_env(),
    );
    alone
        .float(&near, Path::new("/w"), &argv, Run::Now)
        .unwrap();
    assert_eq!(calls(&fake, "new-window").len(), 1);
}

#[test]
fn a_pane_volee_did_not_open_is_never_closed() {
    let (inner, fake) = tuios(Fake::default(), pane_env());
    assert!(inner.close(&pane("sz", SH)).is_err());
    assert_eq!(calls(&fake, "close-window"), Vec::<Value>::new());
}

#[test]
fn a_view_is_the_command_that_shows_one_pane_without_this_pane_s_identity() {
    let (inner, _) = tuios(Fake::default(), pane_env());
    let Some(Endpoint::Viewer {
        argv,
        unset,
        process,
        ..
    }) = inner.endpoint(&pane("probe", FIRST))
    else {
        panic!("a view");
    };
    assert_eq!(
        argv,
        words(&[
            "/bin/tuios",
            "--server",
            "volee-mux",
            "pane-view",
            "-s",
            "probe",
            "-w",
            FIRST
        ])
    );
    assert_eq!(process, 37542);
    assert!(unset.contains(&"TUIOS_PANE_TOKEN".to_owned()));
}
