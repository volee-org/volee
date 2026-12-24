use std::process::{Child, Command, Stdio};
use std::time::Duration;

use super::*;

/// Stops what a test started, even when it fails.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

fn program(pid: u32, parent: u32, cwd: Option<&str>) -> Program {
    Program {
        pid,
        ppid: parent,
        name: format!("p{pid}"),
        since: "Sat Dec 20 10:11:12 2026".to_owned(),
        cwd: cwd.map(PathBuf::from),
        ..Program::default()
    }
}

/// A program of that name and command.
fn named_program(pid: u32, parent: u32, name: &str) -> Program {
    Program {
        name: name.to_owned(),
        ..program(pid, parent, None)
    }
}

/// The pids that seem left, and those of them that are proven.
/// `marks` is the launch of each, from a session of the mission.
fn judged(machine: &[Program], marks: &[(u32, &str)], ties: &Ties) -> (Vec<u32>, Vec<u32>) {
    let sessions: Vec<(u32, &str)> = marks.iter().map(|(pid, _)| (*pid, "session")).collect();
    judged_from(machine, marks, &sessions, ties)
}

/// The same, with the session that started each.
fn judged_from(
    machine: &[Program],
    marks: &[(u32, &str)],
    sessions: &[(u32, &str)],
    ties: &Ties,
) -> (Vec<u32>, Vec<u32>) {
    let read = |some: &[(u32, &str)]| -> HashMap<u32, String> {
        some.iter()
            .map(|(pid, v)| (*pid, (*v).to_owned()))
            .collect()
    };
    let found = tied(
        machine,
        &read(marks),
        &read(sessions),
        ties,
        &HashSet::new(),
    );
    let pids = |only: bool| {
        let some = found.iter().filter(|p| !only || p.proven);
        some.map(|p| p.pid).collect()
    };
    (pids(false), pids(true))
}

#[test]
fn ps_and_lsof_output_is_read() {
    let table: Vec<Program> = process::rows(
        "  101     1 00:07 Sat Dec 20 10:11:12 2026 /usr/bin/sleep\n\
         5 4 00:07 Mon Jan  1 00:00:00 2027 /Applications/Some App.app/Contents/MacOS/app -x\n\
         junk\n",
    )
    .into_iter()
    .filter_map(named)
    .collect();
    assert_eq!(table.len(), 2);
    assert_eq!(table[0].pid, 101);
    assert_eq!(table[0].name, "sleep");
    assert_eq!(table[0].since, "Sat Dec 20 10:11:12 2026");
    assert_eq!(table[1].ppid, 4);
    let cwds = parse_cwds("p101\nfcwd\nn/tmp/x\np5\nfcwd\nn/work\n");
    assert_eq!(cwds[&101], PathBuf::from("/tmp/x"));
    assert_eq!(cwds[&5], PathBuf::from("/work"));
}

#[test]
fn descendants_and_programs_in_a_worktree_seem_left_and_nothing_else() {
    let machine = vec![
        program(10, 1, None),                   // the agent
        program(11, 10, None),                  // its child
        program(12, 11, None),                  // a grandchild
        program(20, 1, Some("/r/.wt/api/sub")), // a person's shell in the worktree
        program(30, 1, Some("/elsewhere")),     // unrelated
        program(40, 10, Some("/r/.wt/api")),    // a child that is also inside
    ];
    let ties = Ties {
        roots: vec![10],
        trees: vec![PathBuf::from("/r/.wt/api")],
        ..Ties::default()
    };
    // The person's shell seems left, and is not proven: it is not stopped.
    assert_eq!(
        judged(&machine, &[], &ties),
        (vec![11, 12, 20, 40], vec![11, 12, 40])
    );
    // The caller's own line is never reported.
    let found = tied(
        &machine,
        &HashMap::new(),
        &HashMap::new(),
        &ties,
        &HashSet::from([20]),
    );
    assert!(found.iter().all(|p| p.pid != 20));
}

fn launched(launch: &str) -> Ties {
    Ties {
        launches: vec![launch.to_owned()],
        sessions: vec!["session".to_owned()],
        places: vec![PathBuf::from("/r/.wt/api")],
        ..Ties::default()
    }
}

#[test]
fn the_marks_of_a_launch_and_its_session_prove_a_detached_program() {
    let machine = [
        program(50, 1, Some("/r/.wt/api")),
        program(51, 1, Some("/r/.wt/api")),
        program(52, 1, Some("/r/.wt/api")),
    ];
    // 51 has the session of an agent, and not its launch: shown, not stopped.
    let marks = [(50, "ours"), (51, "another")];
    assert_eq!(
        judged(&machine, &marks, &launched("ours")),
        (vec![50, 51], vec![50])
    );
}

#[test]
fn a_launch_handed_to_a_session_a_person_started_proves_nothing() {
    // All three carry the launch, as Claude Code's background service hands it
    // on. Only the first was started by a session of the mission; the session
    // of the second is over, so no living agent says whose it is; the third
    // names none.
    let machine = [
        program(50, 1, Some("/r/.wt/api")),
        program(51, 1, Some("/r/.wt/api")),
        program(52, 1, Some("/r/.wt/api")),
    ];
    let marks = [(50, "ours"), (51, "ours"), (52, "ours")];
    let sessions = [(50, "session"), (51, "by hand")];
    assert_eq!(
        judged_from(&machine, &marks, &sessions, &launched("ours")),
        (vec![50, 51, 52], vec![50])
    );
    // Nor does the session without the launch.
    assert_eq!(
        judged_from(&machine, &[], &sessions, &launched("ours")),
        (vec![50], vec![])
    );
}

#[test]
fn the_mark_alone_never_stops_what_sessions_share() {
    // Claude Code under each of its names, volee, and the multiplexers.
    let mut version = named_program(60, 1, "2.1.346");
    version.path = "/u/.local/share/claude/versions/2.1.346".to_owned();
    let mut node = named_program(61, 1, "node");
    node.command = "node /usr/lib/@anthropic-ai/claude-code/cli.js daemon".to_owned();
    let mut machine = vec![version, node];
    let names = [
        "claude",
        "volee",
        "tmux",
        "-tmux",
        "Rex Server",
        "rex",
        "herdr",
        "zellij",
        "tuios",
        "SCREEN",
        "dtach",
        "abduco",
        "wezterm-mux-server",
        "kitty",
        "ghostty",
        "Terminal",
    ];
    for (pid, name) in (62..).zip(names) {
        machine.push(named_program(pid, 1, name));
    }
    let all: Vec<u32> = machine.iter().map(|p| p.pid).collect();
    let marks: Vec<(u32, &str)> = all.iter().map(|pid| (*pid, "ours")).collect();
    assert_eq!(judged(&machine, &marks, &launched("ours")), (all, vec![]));
}

#[test]
fn what_runs_under_something_shared_is_not_proven() {
    // The agent started a tmux server; a person opened a shell in it.
    let machine = [
        named_program(70, 1, "tmux"),
        program(71, 70, None),
        program(72, 71, None),
    ];
    let marks = [(70, "ours"), (71, "ours"), (72, "ours")];
    assert_eq!(
        judged(&machine, &marks, &launched("ours")),
        (vec![70, 71, 72], vec![])
    );
    // The agent itself runs in tmux: that says nothing of what it started.
    let machine = [
        named_program(80, 1, "tmux"),
        named_program(81, 80, "claude"),
        program(82, 81, None),
    ];
    let ties = Ties {
        roots: vec![81],
        ..Ties::default()
    };
    assert_eq!(judged(&machine, &[], &ties), (vec![82], vec![82]));
}

#[test]
fn what_another_living_agent_runs_or_runs_under_is_not_proven() {
    let machine = [
        program(90, 1, None),               // what the other agent runs under
        program(91, 90, None),              // the other agent
        program(92, 91, None),              // what it runs
        program(93, 1, Some("/r/.wt/api")), // nobody else's
    ];
    let marks = [(90, "ours"), (92, "ours"), (93, "ours")];
    let ties = Ties {
        others: vec![91],
        ..launched("ours")
    };
    assert_eq!(
        judged(&machine, &marks, &ties),
        (vec![90, 92, 93], vec![93])
    );
}

#[test]
fn only_a_program_with_the_same_pid_and_start_time_survives() {
    let before = vec![
        program(1, 0, None),
        program(2, 0, None),
        program(3, 0, None),
    ];
    let mut reused = program(2, 0, None);
    reused.start = "Sun Dec 21 01:00:00 2026".to_owned();
    let now = vec![program(1, 0, None), reused];
    assert_eq!(survivors(&before, &now), [program(1, 0, None)]);
}

#[test]
fn a_real_program_in_a_worktree_is_seen_and_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let tree = dir.path().canonicalize().unwrap();
    let child = Command::new("sleep")
        .arg("60")
        .current_dir(&tree)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let started = Started(child);
    // lsof needs a moment to see the new process.
    let mut found = Vec::new();
    for _ in 0..50 {
        found = collect(
            &Ties {
                trees: vec![tree.clone()],
                ..Ties::default()
            },
            read_machine,
        )
        .unwrap();
        if found.iter().any(|p| p.pid == pid) {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let seen = found.iter().find(|p| p.pid == pid).expect("sleep was seen");
    assert_eq!(seen.name, "sleep");
    assert_eq!(seen.cwd.as_deref(), Some(tree.as_path()));
    assert!(seen.line().contains(&format!("pid {pid}")));
    // Reading it again finds it alive, and nothing signalled it.
    let now = read_machine().unwrap();
    assert_eq!(survivors(&found, &now).len(), found.len());
    drop(started);
}

#[test]
fn a_real_descendant_of_an_agent_process_is_seen() {
    // The "agent" is a shell that runs a sleep in the background.
    let mut agent = Command::new("sh")
        .args(["-c", "sleep 60 & wait"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let root = agent.id();
    let mut found = Vec::new();
    for _ in 0..50 {
        found = collect(
            &Ties {
                roots: vec![root],
                ..Ties::default()
            },
            read_machine,
        )
        .unwrap();
        if !found.is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let sleeper = found.iter().find(|p| p.name == "sleep").cloned();
    // Another agent's now, or another start time: nothing is sent.
    let kept = sleeper.as_ref().map(|sleep| {
        let other = Program {
            start: "Sun Dec 21 01:00:00 2026".to_owned(),
            ..sleep.clone()
        };
        (
            stop(sleep, &[sleep.pid]),
            stop(&other, &[]),
            crate::end::alive(sleep.pid).unwrap(),
        )
    });
    let stopped = sleeper.as_ref().map(|sleep| stop(sleep, &[]));
    // Stop the sleep before anything else can fail.
    let sleepers: Vec<u32> = found
        .iter()
        .filter(|p| p.name == "sleep")
        .map(|p| p.pid)
        .collect();
    for pid in &sleepers {
        Command::new("kill").arg(pid.to_string()).status().ok();
    }
    agent.kill().ok();
    agent.wait().ok();
    assert_eq!(sleepers.len(), 1, "{found:?}");
    assert!(sleeper.unwrap().proven);
    let (others, reused, alive) = kept.unwrap();
    assert!(others.unwrap_err().contains("another agent needs it"));
    assert_eq!(reused, Ok(()));
    assert!(alive);
    assert_eq!(stopped, Some(Ok(())));
}

#[test]
fn a_program_that_does_not_quit_is_said_and_never_forced() {
    let child = Command::new("sh")
        .args(["-c", "trap '' TERM; while :; do sleep 0.2; done"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let started = Started(child);
    // Until the trap is set.
    thread::sleep(Duration::from_millis(500));
    let stubborn = read_machine()
        .unwrap()
        .into_iter()
        .find(|p| p.pid == pid)
        .unwrap();
    let why = stop(&stubborn, &[]).unwrap_err();
    assert!(why.contains("still runs after 5 s"), "{why}");
    assert!(crate::end::alive(pid).unwrap());
    drop(started);
}

#[test]
fn the_line_of_the_caller_is_never_stopped() {
    let own = std::process::id();
    let me = read_machine()
        .unwrap()
        .into_iter()
        .find(|p| p.pid == own)
        .unwrap();
    assert!(stop(&me, &[]).unwrap_err().contains("this very command"));
}

/// An agent's command can start a service of the person's on demand: it keeps
/// the marks of the agent, and is nobody's in particular.
#[test]
fn a_detached_program_out_of_the_worktrees_of_the_mission_is_only_shown() {
    let machine = [
        program(50, 1, Some("/r/.wt/api/sub")),
        program(51, 1, Some("/")),            // gpg-agent, adb, watchman
        program(52, 1, Some("/r")),           // the main checkout
        program(53, 1, None),                 // lsof does not say
        program(54, 1, Some("/r/.wt/api-2")), // a name that only starts the same
    ];
    let marks = [50, 51, 52, 53, 54].map(|pid| (pid, "ours"));
    assert_eq!(
        judged(&machine, &marks, &launched("ours")),
        (vec![50, 51, 52, 53, 54], vec![50])
    );
    // What still runs under the agent is its own, wherever it works.
    let machine = [program(60, 1, None), program(61, 60, Some("/"))];
    let ties = Ties {
        roots: vec![60],
        ..Ties::default()
    };
    assert_eq!(judged(&machine, &[], &ties), (vec![61], vec![61]));
}

#[test]
fn a_table_that_was_not_read_is_not_an_empty_one() {
    let own = std::process::id();
    let row = Row {
        pid: own,
        ppid: 1,
        age_s: 1,
        since: "Sat Dec 20 10:11:12 2026".to_owned(),
        start: "8765432".to_owned(),
        path: "/bin/test".to_owned(),
    };
    let rows = || Some(vec![row.clone()]);
    let cwds = || Ok(HashMap::from([(own, PathBuf::from("/w"))]));
    assert_eq!(joined(rows(), cwds()).unwrap().len(), 1);
    assert!(joined(None, cwds()).unwrap_err().contains("ps"));
    assert!(joined(Some(Vec::new()), cwds()).is_err());
    assert_eq!(joined(rows(), Err("late".to_owned())).unwrap_err(), "late");
    // Not even this very process: lsof said nothing.
    assert!(
        joined(rows(), Ok(HashMap::new()))
            .unwrap_err()
            .contains("where")
    );
}

#[test]
fn a_start_that_ps_rounds_differently_is_the_same_program() {
    let seen = |since: &str, start: &str| Program {
        pid: 7,
        since: since.to_owned(),
        start: start.to_owned(),
        ..Program::default()
    };
    let first = seen("Sat Dec 20 10:11:12 2026", "8765432");
    assert!(first.is(&seen("Sat Dec 20 10:11:13 2026", "8765432")));
    assert!(!first.is(&seen("Sat Dec 20 10:11:12 2026", "9999999")));
}

#[test]
fn the_service_of_claude_code_is_shared_whatever_its_name_is() {
    // Linux names a program by its file, and that of Claude Code is its version.
    let service = Program {
        pid: 7,
        name: "2.1.346".to_owned(),
        path: "2.1.346".to_owned(),
        command: "/home/me/.local/share/claude/versions/2.1.346 daemon run".to_owned(),
        ..Program::default()
    };
    assert!(shared(&service));
}

fn row(path: &Path) -> WorktreeRow {
    WorktreeRow {
        path: path.to_owned(),
        delivered: Some("merged into main".to_owned()),
        ..WorktreeRow::default()
    }
}

/// `sleep` in `dir`, once the system says where it works.
fn sleeper(dir: &Path) -> Started {
    let child = Command::new("sleep")
        .arg("60")
        .current_dir(dir)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let started = Started(child);
    let there = |p: &Program| p.pid == pid && p.cwd.is_some() && p.name == "sleep";
    for _ in 0..50 {
        if read_machine().unwrap().iter().any(there) {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    started
}

/// The person's own shell in a worktree whose work landed: removing it would
/// pull the floor from under that shell.
#[test]
fn a_worktree_where_a_program_runs_stays_and_says_which() {
    let dir = tempfile::tempdir().unwrap();
    let (busy, free) = (dir.path().join("busy"), dir.path().join("free"));
    std::fs::create_dir_all(busy.join("src")).unwrap();
    std::fs::create_dir(&free).unwrap();
    let started = sleeper(&busy.join("src"));
    let mut rows = [row(&busy), row(&free)];
    keep_occupied(&mut rows, read_machine);
    let why = format!("sleep (pid {}) runs in it", started.0.id());
    assert_eq!(rows[0].kept_because.as_deref(), Some(why.as_str()));
    assert_eq!(rows[1].kept_because, None);
    assert_eq!(why_occupied(&busy, read_machine), Some(why));
    assert_eq!(why_occupied(&free, read_machine), None);
    drop(started);
    assert_eq!(why_occupied(&busy, read_machine), None);
}

#[test]
fn a_machine_that_does_not_answer_is_not_an_empty_one() {
    let silent: ReadMachine = || Err("lsof: no answer".to_owned());
    let dir = tempfile::tempdir().unwrap();
    let why = why_occupied(dir.path(), silent).unwrap();
    assert!(why.contains("could not read"), "{why}");
    // The list does not make a reason up; the removal asks again.
    let mut rows = [row(dir.path())];
    keep_occupied(&mut rows, silent);
    assert_eq!(rows[0].kept_because, None);
}

/// volee's own git reads a worktree from inside it, for an instant.
#[test]
fn a_program_that_only_passes_does_not_count() {
    static LOOKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let passing: ReadMachine = || {
        let look = LOOKS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let git = (look == 0).then(|| program(7, 1, Some("/")));
        Ok(git.into_iter().collect())
    };
    assert_eq!(why_occupied(Path::new("/"), passing), None);
    assert_eq!(LOOKS.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[test]
fn claude_code_is_named_and_not_its_version() {
    let mut claude = program(7, 1, None);
    claude.name = "2.1.346".to_owned();
    claude.path = "/home/me/.local/share/claude/versions/2.1.346".to_owned();
    assert_eq!(occupant(&claude), "Claude Code (pid 7) runs in it");
}
