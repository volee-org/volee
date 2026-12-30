//! The table is written by hand, except where a real program is started.

use std::process::Command;
use std::time::Duration;

use super::*;

fn proc(number: u32, parent: u32, age_s: u64, command: &str, launch: Option<&str>) -> Proc {
    Proc {
        pid: number,
        ppid: parent,
        age_s,
        command: command.to_owned(),
        launch: launch.map(str::to_owned),
        session: None,
    }
}

/// The same program, run by a session of Claude Code.
fn of_session(session: &str, p: Proc) -> Proc {
    Proc {
        session: Some(session.to_owned()),
        ..p
    }
}

/// What the agent of process 100 launched.
fn found(procs: &[Proc], launch: Option<&str>, kept: &[(u32, i64)]) -> Vec<Drone> {
    let agent = Launcher {
        pid: Some(100),
        launch,
        session: "s-1",
        told: &[],
        earlier: &[],
    };
    Machine::new(procs, [100]).launched_by(agent, kept, 1_000_000)
}

fn kinds(drones: &[Drone]) -> Vec<&str> {
    drones.iter().map(|d| d.kind.as_str()).collect()
}

#[test]
fn a_program_of_the_agent_is_listed_but_its_wrappers_and_helpers_are_not() {
    let shell = "/bin/zsh -c source /h/.claude/shell-snapshots/s.sh && eval 'cargo test'";
    let procs = [
        proc(1, 0, 5000, "launchd", None),
        proc(100, 1, 600, "claude", None),
        // Started with the session: a server of the agent.
        proc(101, 100, 600, "node mcp-server.js", None),
        proc(102, 100, 598, "caffeinate -i -t 300", None),
        // A tool call: a wrapper shell, then the command it runs.
        proc(110, 100, 40, shell, None),
        proc(111, 110, 39, "cargo test --workspace", None),
        proc(112, 111, 30, "rustc --crate-name a", None),
        // Too young.
        proc(113, 100, 1, "git status", None),
    ];
    let found = found(&procs, None, &[]);
    assert_eq!(kinds(&found), ["cargo"]);
    assert_eq!(found[0].task.as_deref(), Some("test --workspace"));
    assert_eq!(found[0].source, DroneSource::Program);
    assert_eq!(found[0].started_at, 1_000_000 - 39_000);
    assert!(!found[0].uncertain, "the agent is above it");
}

/// How Claude Code watches a repository, read on macOS (2.1.358).
#[test]
fn the_git_claude_code_runs_for_itself_is_not_a_program_of_the_agent() {
    let git = "/opt/homebrew/bin/git -c protocol.ext.allow=never -c \
               core.alternateRefsCommand=f() { git --git-dir=\"$1\" for-each-ref; }; f \
               -c gc.auto=0 fsmonitor--daemon run";
    let watch = format!(
        "/bin/sh -c exec 3<&0; \"$@\" & watcher=$!; (read -r _ <&3; kill 0) & stopper=$!; \
         wait $watcher; kill $stopper sh {git}"
    );
    let procs = [
        proc(100, 1, 600, "claude", None),
        proc(110, 100, 300, &watch, None),
        proc(111, 110, 300, git, None),
        proc(112, 110, 300, &watch, None),
        proc(113, 111, 299, "git-remote-https origin", None),
        // The agent's own git, and its own script that reads its input twice.
        proc(120, 100, 40, "git clone https://example.org/big", None),
        proc(121, 100, 40, "/bin/bash -c exec 3<&0; ./serve", None),
        proc(122, 121, 40, "./serve", None),
    ];
    assert_eq!(kinds(&found(&procs, None, &[])), ["git", "serve"]);
    // Left behind by a session that ended, still not the agent's.
    let left = [
        proc(100, 1, 600, "claude", None),
        of_session("s-1", proc(110, 1, 300, &watch, None)),
        of_session("s-1", proc(111, 110, 300, git, None)),
    ];
    assert_eq!(found(&left, None, &[]), Vec::new());
}

#[test]
fn a_command_the_hooks_told_of_is_not_listed_twice() {
    let shell = "/bin/zsh -c source /h/.claude/shell-snapshots/s.sh && eval \
                 'cd web\\012npm run '\"'\"'dev'\"'\"'' \\< /dev/null && pwd -P";
    let procs = [
        proc(100, 1, 600, "claude", None),
        proc(110, 100, 40, shell, None),
        proc(111, 110, 39, "node dev.js", None),
    ];
    let of = |told: &[&str]| {
        let agent = Launcher {
            pid: Some(100),
            launch: None,
            session: "s-1",
            earlier: &[],
            told,
        };
        Machine::new(&procs, [100]).launched_by(agent, &[], 0).len()
    };
    assert_eq!(of(&["cargo test"]), 1);
    assert_eq!(of(&["cd web\nnpm run 'dev'"]), 0);
}

/// The commands in front `events` left open.
fn open(calls: &[(&str, &str)]) -> crate::digest::Digest {
    let mut digest = crate::digest::Digest::default();
    for (seq, (id, command)) in (1..).zip(calls) {
        digest.take(&volee_store::HookEvent {
            seq,
            received_at: 900_000,
            event: "PreToolUse".to_owned(),
            session_id: Some("s-1".to_owned()),
            cwd: None,
            payload: serde_json::json!({"tool_name": "Bash", "tool_use_id": id,
                "tool_input": {"command": command}})
            .to_string(),
        });
    }
    digest
}

#[test]
fn a_command_in_front_is_shown_once_its_shell_is_found() {
    let shell = |text: &str| {
        format!("/bin/zsh -c source /h/.claude/shell-snapshots/s.sh && eval '{text}' && pwd -P")
    };
    let procs = [
        proc(100, 1, 600, "claude", None),
        // The same command, in the background since before.
        proc(105, 100, 300, &shell("cargo test"), None),
        proc(110, 100, 40, &shell("cargo test"), None),
        proc(111, 110, 39, "cargo test", None),
        proc(120, 100, 40, &shell("cargo test --doc"), None),
        proc(200, 1, 600, "claude", None),
        proc(210, 200, 40, &shell("make all"), None),
    ];
    let machine = Machine::new(&procs, [100, 200]);
    let waited = |agent, calls: &[(&str, &str)]| {
        let digest = open(calls);
        let found = machine.in_front(agent, digest.lately.open(), 1_000_000);
        let mut found: Vec<_> = found
            .into_iter()
            .inspect(|d| assert!(d.front && d.source == DroneSource::Command))
            .map(|d| (d.id, d.shell, d.started_at))
            .collect();
        found.sort();
        found
    };
    let at = 1_000_000 - 40_000;
    let two = [("t1", "cargo test"), ("t2", "cargo test --doc")];
    assert_eq!(
        waited(Some(100), &two),
        [
            ("t1".to_owned(), Some(110), at),
            ("t2".to_owned(), Some(120), at)
        ]
    );
    // One of another agent, one no shell runs (a question holds it), no program.
    assert_eq!(waited(Some(100), &[("t3", "make all")]), []);
    assert_eq!(waited(Some(100), &[("t3", "rm -r out")]), []);
    assert_eq!(waited(None, &two), []);
}

#[test]
fn a_command_cut_by_esc_ends_when_its_process_does() {
    let running = |started_at| Drone {
        id: "t1".to_owned(),
        front: true,
        started_at,
        command: Some("make".to_owned()),
        ..Drone::default()
    };
    let mut seen = Vec::new();
    wait(&mut seen, vec![running(1_000)], |_| true, true, 6_000);
    wait(&mut seen, vec![running(1_900)], |_| true, true, 11_000);
    assert_eq!((seen[0].started_at, seen[0].ended_at), (1_000, None));
    assert!(shows(&seen[0], 11_000));
    let ran = seen.clone();
    // Its process is gone: its hook may still be on its way.
    wait(&mut seen, Vec::new(), |_| true, true, 16_000);
    assert!(!shows(&seen[0], 16_000));
    wait(&mut seen, Vec::new(), |_| true, true, 21_000);
    assert!(shows(&seen[0], 21_000));
    assert_eq!(
        (seen[0].started_at, seen[0].ended_at, seen[0].how),
        (1_000, Some(16_000), Some(How::Unknown))
    );
    assert_eq!(seen[0].command, None);
    // Kept while nobody reads the table, but never made up after such a time.
    wait(&mut seen, Vec::new(), |_| true, false, 900_000);
    assert_eq!(seen[0].ended_at, Some(16_000));
    let mut late = ran.clone();
    wait(&mut late, Vec::new(), |_| true, false, 900_000);
    assert_eq!(late, []);
    // A hook said how it ended: its line comes from there.
    let mut told = ran;
    wait(&mut told, Vec::new(), |_| false, true, 16_000);
    assert_eq!(told, []);
}

#[test]
fn a_program_has_a_clear_name_and_an_end_nobody_told() {
    let procs = [
        proc(100, 1, 600, "claude", None),
        proc(
            110,
            100,
            40,
            "/usr/bin/python3 /w/import.py --token hunter2",
            None,
        ),
    ];
    let found = found(&procs, None, &[]);
    assert_eq!(found[0].name.as_deref(), Some("python3 import.py"));
    assert_eq!(found[0].how, None);
    let mut seen = Vec::new();
    follow(&mut seen, found, 1_000_000);
    follow(&mut seen, Vec::new(), 1_005_000);
    assert_eq!(seen[0].how, Some(How::Unknown));
}

#[test]
fn a_detached_script_is_found_by_the_launch_tag_and_by_nothing_else() {
    let procs = [
        proc(100, 1, 600, "claude", None),
        proc(200, 1, 120, "/bin/bash /w/gate.sh --all", Some("rec-1")),
        proc(201, 200, 100, "cargo test", Some("rec-1")),
        // Another agent's detached script.
        proc(300, 1, 120, "/bin/bash /w/other.sh", Some("rec-2")),
    ];
    let tagged = found(&procs, Some("rec-1"), &[]);
    assert_eq!(kinds(&tagged), ["gate.sh"]);
    assert!(tagged[0].uncertain, "only the tag says so");
    assert_eq!(found(&procs, None, &[]), []);
}

#[test]
fn a_program_seen_under_its_agent_stays_its_own_once_it_left_it() {
    let under = [
        proc(100, 1, 600, "claude", None),
        proc(200, 100, 100, "node serve.js", Some("rec-1")),
    ];
    let mut seen = Vec::new();
    follow(&mut seen, found(&under, Some("rec-1"), &[]), 1_000_000);
    assert!(!seen[0].uncertain);
    let kept = [(200, seen[0].started_at)];
    let left = [
        proc(100, 1, 600, "claude", None),
        proc(200, 1, 100, "node serve.js", Some("rec-1")),
    ];
    let now = found(&left, Some("rec-1"), &kept);
    assert!(now[0].uncertain);
    follow(&mut seen, now, 1_000_000);
    assert!(!seen[0].uncertain && seen.len() == 1);
}

#[test]
fn a_detached_script_whose_shell_hides_its_environment_is_found_by_a_tagged_child() {
    let procs = [
        proc(100, 1, 600, "claude", None),
        // /bin/bash hides its environment: no tag on the script itself.
        proc(200, 1, 120, "/bin/bash /w/gate.sh", None),
        proc(201, 200, 100, "python3 journeys/run.py", Some("rec-1")),
        proc(202, 201, 90, "tmux new-session", Some("rec-1")),
    ];
    assert_eq!(kinds(&found(&procs, Some("rec-1"), &[])), ["gate.sh"]);
}

#[test]
fn what_ran_before_the_agent_is_never_its_doing() {
    // The agent asked a multiplexer that was already there for a pane.
    let procs = [
        proc(50, 1, 9000, "tmux new-session", None),
        proc(100, 1, 600, "claude", None),
        proc(200, 50, 120, "cargo watch", Some("rec-1")),
    ];
    assert_eq!(kinds(&found(&procs, Some("rec-1"), &[])), ["cargo"]);
}

#[test]
fn a_script_found_once_stays_listed_when_its_tagged_child_is_gone() {
    // The loop's `sleep 1` is not there now: only having seen it says it is ours.
    let procs = [
        proc(100, 1, 600, "claude", None),
        proc(200, 1, 120, "/bin/bash /w/wait.sh", None),
    ];
    assert_eq!(found(&procs, Some("rec-1"), &[]), []);
    assert_eq!(found(&procs, Some("rec-1"), &[(200, 881_000)]).len(), 1);
    // Another program that got the same process id is not the script.
    assert_eq!(found(&procs, Some("rec-1"), &[(200, 500_000)]), []);
}

#[test]
fn a_script_detached_right_after_the_agent_started_is_listed() {
    let procs = [
        proc(100, 1, 60, "claude", None),
        // Detached 4 s after the agent started: inside the helpers' margin.
        proc(200, 1, 56, "/bin/bash /w/wait.sh", None),
        proc(201, 200, 55, "/tmp/copy 1", Some("rec-1")),
        // A server of the agent: born with it, still its child.
        proc(300, 100, 59, "node mcp-server.js", Some("rec-1")),
    ];
    assert_eq!(kinds(&found(&procs, Some("rec-1"), &[])), ["wait.sh"]);
}

#[test]
fn a_script_outlives_the_agent_that_detached_it() {
    let procs = [
        proc(200, 1, 120, "/bin/bash /w/gate.sh", None),
        proc(201, 200, 100, "cargo test", Some("rec-1")),
    ];
    let gone = Launcher {
        pid: None,
        launch: Some("rec-1"),
        session: "s-1",
        told: &[],
        earlier: &[],
    };
    let found = Machine::new(&procs, []).launched_by(gone, &[], 0);
    assert_eq!(kinds(&found), ["gate.sh"]);
}

#[test]
fn a_program_is_shown_under_the_nearest_agent_only() {
    let procs = [
        proc(100, 1, 600, "claude", None),
        // An agent the first one started, with what it runs.
        proc(150, 100, 300, "claude", Some("rec-1")),
        proc(151, 150, 100, "cargo test", Some("rec-1")),
    ];
    let machine = Machine::new(&procs, [100, 150]);
    let of = |pid, launch| {
        let agent = Launcher {
            pid: Some(pid),
            launch,
            session: "s-1",
            told: &[],
            earlier: &[],
        };
        machine.launched_by(agent, &[], 0)
    };
    assert_eq!(of(100, Some("rec-1")), []);
    assert_eq!(kinds(&of(150, None)), ["cargo"]);
}

#[test]
fn a_launch_record_another_session_carries_proves_nothing() {
    // The person's own session got the record from the background service.
    let mut procs = vec![
        proc(90, 1, 700, "claude daemon", Some("rec-1")),
        proc(100, 90, 600, "claude", Some("rec-1")),
        proc(150, 90, 300, "claude", Some("rec-1")),
        proc(200, 1, 100, "node server.js", Some("rec-1")),
    ];
    let agent = Launcher {
        pid: Some(100),
        launch: Some("rec-1"),
        session: "s-1",
        told: &[],
        earlier: &[],
    };
    let found = |procs: &[Proc]| Machine::new(procs, [100, 150]).launched_by(agent, &[], 0);
    assert_eq!(found(&procs), []);
    // With a record of its own, or one the agent itself started, no doubt.
    procs[2].launch = None;
    assert_eq!(kinds(&found(&procs)), ["node"]);
    procs[2] = proc(150, 100, 300, "claude", Some("rec-1"));
    assert_eq!(kinds(&found(&procs)), ["node"]);
}

#[test]
fn a_shared_launch_record_still_proves_nothing_once_the_other_session_ended() {
    let mut procs = vec![
        proc(100, 1, 600, "claude", Some("rec-1")),
        proc(150, 1, 300, "claude", Some("rec-1")),
        proc(200, 1, 100, "node server.js", Some("rec-1")),
    ];
    let agent = Launcher {
        pid: Some(100),
        launch: Some("rec-1"),
        session: "s-1",
        told: &[],
        earlier: &[],
    };
    let mut shared = HashSet::new();
    let mut found = |procs: &[Proc], agents: &[u32]| {
        let machine = Machine::new(procs, agents.iter().copied());
        let agent = machine.proven(agent, &mut shared);
        machine.launched_by(agent, &[], 0)
    };
    assert_eq!(found(&procs, &[100, 150]), []);
    // The other session ends; what it detached still runs, with the record.
    procs.remove(1);
    assert_eq!(found(&procs, &[100]), []);
}

#[test]
fn the_session_says_whose_a_detached_script_is_whatever_launch_it_carries() {
    // Three sessions of one background service, which hands all of them the
    // launch record of the first: two of volee, one of the person that ended.
    let procs = [
        proc(100, 90, 600, "claude", Some("rec-1")),
        proc(150, 90, 300, "claude", Some("rec-1")),
        proc(200, 1, 100, "/bin/bash /w/first.sh", None),
        of_session("s-1", proc(201, 200, 99, "cargo test", Some("rec-1"))),
        proc(300, 1, 100, "/bin/bash /w/second.sh", None),
        of_session("s-2", proc(301, 300, 99, "cargo test", Some("rec-1"))),
        of_session("s-9", proc(400, 1, 100, "node by-hand.js", Some("rec-1"))),
    ];
    let machine = Machine::new(&procs, [100, 150]);
    let of = |pid: u32, session: &str, launch: &str| {
        let agent = Launcher {
            pid: Some(pid),
            launch: Some(launch),
            session,
            told: &[],
            earlier: &[],
        };
        kinds(&machine.launched_by(agent, &[], 0)).join(" ")
    };
    assert_eq!(of(100, "s-1", "rec-1"), "first.sh");
    assert_eq!(of(150, "s-2", "rec-2"), "second.sh");
}

#[test]
fn a_program_detached_at_once_is_found_under_the_reaper_of_a_linux_session() {
    // What loses its parent goes to the user's service manager, not to pid 1.
    let procs = [
        proc(50, 1, 9000, "/usr/lib/systemd/systemd --user", None),
        proc(100, 90, 60, "claude", None),
        of_session("s-1", proc(200, 50, 58, "node server.js", None)),
        // Below the agent, what starts with it is a helper of its own.
        proc(300, 100, 58, "node mcp.js", None),
    ];
    let agent = Launcher {
        pid: Some(100),
        session: "s-1",
        ..Launcher::default()
    };
    let machine = Machine::new(&procs, [100]);
    assert_eq!(kinds(&machine.launched_by(agent, &[], 0)), ["node"]);
}

#[test]
fn a_shell_that_runs_text_is_called_by_that_text() {
    let procs = [
        proc(100, 1, 600, "claude", None),
        proc(200, 1, 50, "sh -c sleep 15; echo done", Some("r")),
    ];
    let found = found(&procs, Some("r"), &[]);
    assert_eq!(found[0].kind, "sh");
    assert_eq!(found[0].task.as_deref(), Some("sleep 15; echo done"));
}

#[test]
fn a_program_that_stops_running_ends_and_is_forgotten_later() {
    let mut seen = Vec::new();
    let one = Drone {
        id: "7".into(),
        kind: "sleep".into(),
        source: DroneSource::Program,
        ..Drone::default()
    };
    follow(&mut seen, vec![one], 1000);
    assert_eq!(seen[0].ended_at, None);
    follow(&mut seen, Vec::new(), 2000);
    assert_eq!(seen[0].ended_at, Some(2000));
    follow(&mut seen, Vec::new(), 2000 + REMEMBERED_MS);
    assert_eq!(seen.len(), 0);
}

/// Against the real process table: a program detached from this process that
/// carries the launch variable is found by it alone. It is a copy of `sleep`:
/// macOS hides the environment of the system's own programs. The copy keeps the
/// name: on some Linux systems one program is all of them, and its name says
/// which. It says its number: it is ended when this test is over, whatever the
/// test found, and it outlives a machine that takes its time to read its programs.
#[test]
fn a_really_detached_program_is_found_by_its_tag() {
    struct Ended(String);
    impl Drop for Ended {
        fn drop(&mut self) {
            Command::new("kill").arg(&self.0).status().ok();
        }
    }

    let folder = tempfile::tempdir().unwrap();
    let tag = format!("test-{}", std::process::id());
    let sleeper = folder.path().join("sleep");
    std::fs::copy("/bin/sleep", &sleeper).unwrap();
    let line = format!("nohup {} 600 >/dev/null 2>&1 & echo $!", sleeper.display());
    let started = Command::new("sh")
        .args(["-c", &line])
        .env(LAUNCH_VARIABLE, &tag)
        // The tests may themselves be run by a session of Claude Code.
        .env_remove(SESSION_VARIABLE)
        .output()
        .unwrap();
    assert!(started.status.success());
    let pid = String::from_utf8_lossy(&started.stdout).trim().to_owned();
    assert!(pid.parse::<u32>().is_ok(), "{started:?}");
    let _ended = Ended(pid.clone());
    std::thread::sleep(Duration::from_secs(MIN_AGE_S + 1));
    let mut table = Table::default();
    let agent = Launcher {
        pid: None,
        launch: Some(&tag),
        session: "s-1",
        told: &[],
        earlier: &[],
    };
    // Read twice: the second reading uses what the first one kept. A reading the
    // machine gave no answer to says nothing of the program: it is made again, and
    // what was not read then is read by the next one.
    let mut scans: Vec<Vec<Drone>> = Vec::new();
    for _ in 0..20 {
        if !table.refresh() {
            continue;
        }
        let found = Machine::new(&table.procs, []).launched_by(agent, &[], 0);
        if found.is_empty() && scans.is_empty() {
            continue;
        }
        scans.push(found);
        if scans.len() == 2 {
            break;
        }
    }
    assert_eq!(
        scans.len(),
        2,
        "it was never found: {:?}",
        table.procs.len()
    );
    for found in &scans {
        assert_eq!(kinds(found), ["sleep"], "{found:?}");
        assert_eq!(found[0].id, pid);
    }
}

/// After the left arrow the agent has another program and another session: what
/// it started before is its own all the same.
#[test]
fn what_an_earlier_session_started_is_still_the_agents() {
    let procs = [
        // The first terminal, on the list of the agents, and what runs there.
        proc(10, 1, 9000, "claude", Some("rec-1")),
        of_session("s-0", proc(11, 10, 9000, "node mcp-server.js", None)),
        of_session("s-0", proc(12, 10, 800, "cargo test", None)),
        proc(100, 1, 60, "claude", None),
        of_session("s-0", proc(200, 1, 700, "node server.js", None)),
        of_session("s-9", proc(300, 1, 30, "node other.js", None)),
    ];
    let of = |earlier: &[Earlier]| {
        let agent = Launcher {
            pid: Some(100),
            launch: Some("rec-1"),
            session: "s-1",
            earlier,
            told: &[],
        };
        let found = Machine::new(&procs, [100]).launched_by(agent, &[], 0);
        found.into_iter().map(|d| d.id).collect::<Vec<_>>()
    };
    let earlier = |pid: Option<u32>| Earlier {
        session: "s-0".to_owned(),
        pid,
    };
    assert_eq!(of(&[earlier(Some(10))]), ["12", "200"]);
    assert!(!of(&[]).contains(&"200".to_owned()));
}
