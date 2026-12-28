use std::process::Command;
use std::thread;

use volee_mux::{Found, MuxError, Pane, Shown, Vars};

use super::*;

/// A multiplexer that finds every agent the same way.
#[derive(Debug)]
struct Fake(Option<How>);

impl Multiplexer for Fake {
    fn name(&self) -> &'static str {
        "rex"
    }
    fn available(&self) -> bool {
        true
    }
    fn current(&self, _env: &Vars) -> bool {
        true
    }
    fn locate(&self, _whereabouts: &Whereabouts) -> Result<Option<Found>, MuxError> {
        Ok(self.0.map(|how| Found {
            pane: Pane::default(),
            how,
        }))
    }
    fn show(&self, _pane: &Pane) -> Result<Shown, MuxError> {
        Ok(Shown::OnScreen)
    }
}

const LISTED: &str = r#"[
  {"sessionId":"tab","pid":4242,"kind":"interactive"},
  {"sessionId":"bg","id":"7d3c1f0a","kind":"background"},
  {"sessionId":"odd","pid":0,"kind":"interactive"}
]"#;

fn found(session: &str, how: Option<How>) -> Result<Target, String> {
    let adapters: Vec<Box<dyn Multiplexer>> = vec![Box::new(Fake(how))];
    find(session, LISTED, &PaneInfo::default(), &adapters)
}

#[test]
fn only_a_pane_found_for_sure_or_a_background_session_is_ended() {
    for how in [How::Variable, How::Process] {
        assert_eq!(
            found("tab", Some(how)),
            Ok(Target::Pane {
                multiplexer: "Rex",
                pid: 4242
            })
        );
    }
    // A guess by directory could be another agent's pane.
    for how in [Some(How::Directory), None] {
        let why = found("tab", how).unwrap_err();
        assert!(why.contains("for sure") && why.contains("/exit"), "{why}");
    }
    // A background session needs no pane.
    assert_eq!(
        found("bg", None),
        Ok(Target::Background {
            id: "7d3c1f0a".into(),
            pid: None
        })
    );
    assert!(
        found("gone", Some(How::Variable))
            .unwrap_err()
            .contains("ended")
    );
    // `kill 0` would signal this whole process group.
    assert!(found("odd", Some(How::Variable)).is_err());
}

#[test]
fn a_process_that_changed_since_the_question_is_not_signalled() {
    let target = |pid| Target::Pane {
        multiplexer: "Rex",
        pid,
    };
    assert!(still("tab", LISTED, &target(4242)));
    assert!(!still("tab", LISTED, &target(9)));
    assert!(!still("gone", LISTED, &target(4242)));
}

#[test]
fn only_the_locks_of_the_ended_process_are_named() {
    let listed = "worktree /r\nHEAD a\n\nworktree /r/a\nlocked claude session a (pid 42 start x)\n\n\
                  worktree /r/b\nlocked claude session b (pid 420 start x)\n\n\
                  worktree /r/c\nlocked kept by me (pid 42 )\n\nworktree /r/d\nlocked\n";
    assert_eq!(locked_by(listed, 42), ["/r/a"]);
}

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn ending_quits_the_process_and_leaves_the_worktree_unlocked_with_its_branch() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().canonicalize().unwrap().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    run(&repo, &["init", "-q", "-b", "main"]);
    run(&repo, &["commit", "-q", "--allow-empty", "-m", "init"]);
    run(&repo, &["worktree", "add", "-q", "-b", "task", "../task"]);
    let tree = repo.parent().unwrap().join("task");
    // Stands for the session: a process that quits when told to.
    let mut child = Command::new("sleep").arg("60").spawn().unwrap();
    let pid = child.id();
    let reason = format!("claude session task (pid {pid} start now)");
    run(&repo, &["worktree", "lock", "--reason", &reason, "../task"]);
    let waited = thread::spawn(move || child.wait());

    let target = Target::Pane {
        multiplexer: "Rex",
        pid,
    };
    let said = end(&target, "claude", &tree).unwrap();
    assert!(said.contains("quit"), "{said}");
    assert!(!waited.join().unwrap().unwrap().success());
    let listed = run(&repo, &["worktree", "list", "--porcelain"]);
    assert!(listed.contains("branch refs/heads/task"), "{listed}");
    assert!(!listed.contains("locked"), "{listed}");
    assert!(tree.is_dir());
}

#[test]
fn a_process_ps_says_nothing_of_is_not_a_dead_one() {
    let said = |code, out: &str, err: &str| {
        Ok(exec::Answer {
            code,
            out: out.to_owned(),
            err: err.to_owned(),
        })
    };
    assert_eq!(runs(said(Some(0), "S+\n", "")), Ok(true));
    assert_eq!(runs(said(Some(0), "Z\n", "")), Ok(false));
    assert_eq!(runs(said(Some(1), "", "")), Ok(false));
    assert!(runs(said(Some(1), "", "ps: fork: no more processes")).is_err());
    assert!(runs(said(None, "", "")).is_err());
    assert!(runs(Err("ps did not answer within 10 s".to_owned())).is_err());
    // For real: this process, and one that was waited for.
    assert_eq!(alive(std::process::id()), Ok(true));
    let mut over = Command::new("true").spawn().unwrap();
    over.wait().unwrap();
    assert_eq!(alive(over.id()), Ok(false));
}

#[test]
fn an_end_the_daemon_did_not_hear_of_is_said() {
    let said = "It quit.".to_owned();
    assert_eq!(without_word(said.clone(), None), said);
    let unheard = without_word(said, Some("no answer in time"));
    assert!(unheard.starts_with("It quit.\n"), "{unheard}");
    assert!(unheard.contains("no answer in time"), "{unheard}");
}

#[test]
fn a_daemon_that_gives_no_word_is_said_with_the_command_that_brings_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("none.sock");
    let wait = Duration::from_millis(200);
    let off = allowed(&socket, EndingParams::ends("s"), wait).unwrap_err();
    assert!(off.contains("not reachable"), "{off}");
    assert!(off.contains("volee daemon start`, then try again"), "{off}");
    assert!(!off.contains("daemon stop"), "{off}");

    let _mute = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let mute = allowed(&socket, EndingParams::ends("s"), wait).unwrap_err();
    assert!(mute.contains("did not answer in time"), "{mute}");
    assert!(mute.contains(&volee_proto::rpc::restart()), "{mute}");

    // To end one agent, the daemon first says where it runs: the same words.
    let one = crate::run::look_to_end("s", "claude", &dir.path().join("off.sock"), dir.path());
    let one = one.unwrap_err();
    assert!(one.contains("volee daemon start`, then try again"), "{one}");
}

#[test]
fn what_its_process_does_says_whether_a_session_is_in_a_turn() {
    let of = |words: &str| {
        let listed = format!(r#"[{{"sessionId":"s"{words}}}]"#);
        is_in_a_turn("s", &listed)
    };
    for turn in [
        r#","status":"busy""#,
        r#","state":"working","status":"busy""#,
        r#","state":"working""#,
        r#","status":"waiting","waitingFor":"permission prompt""#,
        r#","state":"blocked","waitingFor":"input needed""#,
    ] {
        assert!(of(turn), "{turn}");
    }
    for rest in [
        "",
        r#","status":"idle""#,
        r#","state":"working","status":"idle""#,
        r#","state":"blocked""#,
        r#","status":"waiting""#,
        r#","state":"done","status":"busy""#,
    ] {
        assert!(!of(rest), "{rest}");
    }
    assert!(!is_in_a_turn(
        "another",
        r#"[{"sessionId":"s","status":"busy"}]"#
    ));
    assert!(!is_in_a_turn("s", ""));
}
