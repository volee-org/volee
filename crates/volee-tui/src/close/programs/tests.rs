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
    }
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
    let trees = [PathBuf::from("/r/.wt/api")];
    let found = seem_left(&machine, &[10], &trees, &HashSet::new());
    let pids: Vec<u32> = found.iter().map(|p| p.pid).collect();
    assert_eq!(pids, [11, 12, 20, 40]);
    // The caller's own line is never reported.
    let found = seem_left(&machine, &[10], &trees, &HashSet::from([20]));
    assert!(found.iter().all(|p| p.pid != 20));
}

#[test]
fn only_a_program_with_the_same_pid_and_start_time_survives() {
    let before = vec![
        program(1, 0, None),
        program(2, 0, None),
        program(3, 0, None),
    ];
    let mut reused = program(2, 0, None);
    reused.since = "Sun Dec 21 01:00:00 2026".to_owned();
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
        found = collect(&[], std::slice::from_ref(&tree));
        if found.iter().any(|p| p.pid == pid) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let seen = found.iter().find(|p| p.pid == pid).expect("sleep was seen");
    assert_eq!(seen.name, "sleep");
    assert_eq!(seen.cwd.as_deref(), Some(tree.as_path()));
    assert!(seen.line().contains(&format!("pid {pid}")));
    // Reading it again finds it alive, and nothing signalled it.
    let now = read_machine();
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
        found = collect(&[root], &[]);
        if !found.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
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
}
