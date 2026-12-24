//! Against the outputs recorded on tmux 3.8
//! (`tests/fixtures/tmux/`).

use std::sync::{Arc, Mutex};

use super::*;
use crate::process::tests::Table;

const LISTED: &str = include_str!("../tests/fixtures/tmux/list-panes-tab.txt");
const WALK: &str = include_str!("../tests/fixtures/tmux/ps-walk.txt");
const CLIENTS_RECORDED: &str = include_str!("../tests/fixtures/tmux/list-clients.txt");
const SOCKET: &str = "/tmp/volee-probe/sock";

#[derive(Debug, Default)]
struct Fake {
    calls: Mutex<Vec<(String, Vec<String>)>>,
    clients: String,
    no_new_pane: bool,
}

#[derive(Debug)]
struct Shared(Arc<Fake>);

impl TmuxRunner for Shared {
    fn run(&self, socket: &str, args: &[String]) -> Result<String, String> {
        self.0
            .calls
            .lock()
            .unwrap()
            .push((socket.to_owned(), args.to_vec()));
        Ok(match args[0].as_str() {
            "list-panes" => LISTED.to_owned(),
            "list-clients" => self.0.clients.clone(),
            "display-message" if args[4] == "#{session_id}" => "$0\n".to_owned(),
            "display-message" => "proj\n".to_owned(),
            "list-sessions" => "$1\tother\n$0\tproj\n".to_owned(),
            "new-pane" if self.0.no_new_pane => return Err("unknown command: new-pane".into()),
            "new-pane" | "split-window" | "new-window" => "%3\n".to_owned(),
            _ => String::new(),
        })
    }
}

fn vars(pairs: &[(&str, &str)]) -> Vars {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

/// A client outside tmux.
fn tmux(fake: Fake) -> (Tmux, Arc<Fake>) {
    tmux_in(fake, vars(&[]))
}

fn tmux_in(fake: Fake, env: Vars) -> (Tmux, Arc<Fake>) {
    let fake = Arc::new(fake);
    let tmux = Tmux::with(
        Box::new(Shared(Arc::clone(&fake))),
        Box::new(Table(WALK)),
        env,
    );
    (tmux, fake)
}

fn inside() -> Vars {
    vars(&[
        ("TMUX", "/tmp/volee-probe/sock,1,0"),
        ("TMUX_PANE", "%0"),
        ("PATH", "/opt/bin:/usr/bin"),
    ])
}

fn agent(pid: Option<u32>, cwd: &str, pane: Option<&str>) -> Whereabouts {
    let mut env = Vars::new();
    if let Some(pane) = pane {
        env = vars(&[
            ("TMUX", "/tmp/volee-probe/sock,24524,0"),
            ("TMUX_PANE", pane),
        ]);
    }
    Whereabouts {
        pid,
        cwd: cwd.into(),
        env,
        ..Whereabouts::default()
    }
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

fn calls(fake: &Fake, verb: &str) -> Vec<Vec<String>> {
    fake.calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, args)| args[0] == verb)
        .map(|(_, args)| args.clone())
        .collect()
}

fn found(tmux: &Tmux, whereabouts: &Whereabouts) -> (String, How) {
    let found = tmux.locate(whereabouts).unwrap().unwrap();
    (found.pane.id, found.how)
}

#[test]
fn the_recorded_list_is_read_path_with_a_space_included() {
    let rows = parse_panes(LISTED);
    assert_eq!(rows.len(), 4);
    assert_eq!((rows[0].id.as_str(), rows[0].shell), ("%1", 24530));
    assert_eq!(rows[2].cwd, "/tmp/volee-probe/with space");
}

#[test]
fn a_named_pane_is_believed_only_when_its_shell_is_an_ancestor() {
    let (tmux, _) = tmux(Fake::default());
    // 25879 is under the shell of %0.
    let at = agent(Some(25879), "/x", Some("%0"));
    assert_eq!(found(&tmux, &at), ("%0".to_owned(), How::Variable));
    // %1 names another program now (a reused id): the walk finds %0.
    let at = agent(Some(25879), "/x", Some("%1"));
    assert_eq!(found(&tmux, &at), ("%0".to_owned(), How::Process));
}

#[test]
fn without_variables_the_walk_then_a_single_directory_find_the_pane() {
    let (tmux, _) = tmux(Fake::default());
    assert_eq!(
        found(&tmux, &agent(Some(25876), "/x", None)),
        ("%0".to_owned(), How::Process)
    );
    assert_eq!(
        found(&tmux, &agent(None, "/tmp/volee-probe/beta", None)),
        ("%1".to_owned(), How::Directory)
    );
    // Two panes in that directory: no guess.
    assert_eq!(
        tmux.locate(&agent(None, "/tmp/volee-probe/alpha", None)),
        Err(MuxError::Ambiguous("tmux"))
    );
    assert_eq!(tmux.locate(&agent(Some(7), "/nowhere", None)), Ok(None));
}

fn pane(id: &str, session: &str) -> Pane {
    Pane {
        server: SOCKET.into(),
        session: session.into(),
        session_label: session.into(),
        window: "0".into(),
        id: id.into(),
    }
}

fn clients() -> Fake {
    Fake {
        clients: CLIENTS_RECORDED.replace(' ', "\t"),
        ..Fake::default()
    }
}

#[test]
fn inside_tmux_the_client_volee_sits_in_is_moved() {
    let (tmux, fake) = tmux_in(clients(), inside());
    // volee's session is proj, the pane is in other.
    assert_eq!(tmux.show(&pane("%1", "other")), Ok(Shown::OnScreen));
    assert_eq!(
        calls(&fake, "switch-client"),
        [words(&["switch-client", "-c", "/dev/ttys018", "-t", "%1"])]
    );
}

#[test]
fn outside_tmux_only_a_client_of_that_session_is_moved() {
    let (tmux, fake) = tmux(clients());
    let shown = tmux.show(&pane("%1", "other")).unwrap();
    assert!(matches!(shown, Shown::PaneOnly(why) if why.contains("ttys019")));
    assert_eq!(calls(&fake, "switch-client")[0][2], "/dev/ttys019");
    // A session no terminal shows: the command that attaches, nothing moved.
    assert_eq!(
        tmux.show(&pane("%5", "hidden")),
        Ok(Shown::AttachWith(
            "tmux -S /tmp/volee-probe/sock attach -t %5".into()
        ))
    );
    assert_eq!(calls(&fake, "switch-client").len(), 1);
}

#[test]
fn a_typed_command_is_sent_literally_and_never_with_a_line_break() {
    let (tmux, fake) = tmux(Fake::default());
    let near = pane("%0", "proj");
    let cwd = Path::new("/work");
    tmux.float(&near, cwd, &words(&["echo a;"]), Run::Typed)
        .unwrap();
    assert_eq!(
        calls(&fake, "new-pane")[0],
        words(&[
            "new-pane",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            "%0",
            "-c",
            "/work",
            "-d"
        ])
    );
    assert_eq!(
        calls(&fake, "send-keys")[0],
        words(&["send-keys", "-t", "%3", "-l", "--", "echo a\\;"])
    );
    assert!(
        tmux.float(&near, cwd, &words(&["touch x\n"]), Run::Typed)
            .is_err()
    );
    assert_eq!(
        calls(&fake, "new-pane").len(),
        1,
        "nothing opens for a refused line"
    );
}

#[test]
fn a_command_run_at_once_keeps_its_arguments_and_an_old_tmux_splits() {
    let (tmux, fake) = tmux_in(
        Fake {
            no_new_pane: true,
            ..Fake::default()
        },
        inside(),
    );
    tmux.float(
        &pane("%0", "proj"),
        Path::new("/work"),
        &words(&["printf", "a b", "end;"]),
        Run::Now,
    )
    .unwrap();
    let split = &calls(&fake, "split-window")[0];
    assert!(
        !split.contains(&"-d".to_owned()),
        "a pane the person asked for gets the keyboard"
    );
    assert_eq!(
        split[split.len() - 6..],
        words(&[
            "--",
            "/usr/bin/env",
            "PATH=/opt/bin:/usr/bin",
            "printf",
            "a b",
            "end\\;"
        ])
    );
}

#[test]
fn a_tab_opens_in_the_session_by_id_without_moving_anyone() {
    let (tmux, fake) = tmux_in(Fake::default(), inside());
    let opened = tmux
        .open_tab("", "worker;", Path::new("/work tree"), &words(&["claude"]))
        .unwrap();
    assert_eq!(opened.id, "%3");
    assert_eq!(
        calls(&fake, "new-window")[0],
        words(&[
            "new-window",
            "-d",
            "-P",
            "-F",
            "#{pane_id}",
            "-t",
            "$0:",
            "-n",
            "worker\\;",
            "-c",
            "/work tree",
            "--",
            "/usr/bin/env",
            "claude",
        ])
    );
    tmux.open_tab("other", "w", Path::new("/w"), &words(&["a", "b"]))
        .unwrap();
    assert_eq!(calls(&fake, "new-window")[1][6], "$1:");
}

#[test]
fn only_a_pane_volee_opened_is_closed() {
    let (tmux, fake) = tmux_in(Fake::default(), inside());
    assert!(tmux.close(&pane("%1", "other")).is_err());
    assert_eq!(calls(&fake, "kill-pane"), Vec::<Vec<String>>::new());
    let opened = tmux
        .open_tab("", "w", Path::new("/w"), &words(&["a", "b"]))
        .unwrap();
    tmux.close(&opened).unwrap();
    assert_eq!(
        calls(&fake, "kill-pane"),
        [words(&["kill-pane", "-t", "%3"])]
    );
}

#[test]
fn shift_enter_is_asked_for_only_in_the_format_volee_reads() {
    #[derive(Debug)]
    struct Options(&'static str, &'static str);
    impl TmuxRunner for Options {
        fn run(&self, _socket: &str, args: &[String]) -> Result<String, String> {
            match args[2].as_str() {
                "extended-keys" => Ok(format!("{}\n", self.0)),
                // tmux before 3.5 has no such option.
                _ if self.1.is_empty() => Err("invalid option".into()),
                _ => Ok(format!("{}\n", self.1)),
            }
        }
    }
    let asked = |keys, format| options_tell_keys_apart(&Options(keys, format), "");
    assert!(asked("on", "csi-u") && asked("always", "csi-u"));
    assert!(!asked("off", "csi-u"));
    assert!(!asked("on", "xterm"));
    assert!(!asked("on", ""));
}
