use std::process::{Child, Command, Stdio};

use super::*;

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

/// Stops what a test started, even when it fails.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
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
    let here = Place {
        cwd: Some("/w".into()),
        code: Vec::new(),
    };
    let cwds = || Ok(HashMap::from([(own, here.clone())]));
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
    let rows = Occupants::new(read_machine);
    let why = format!("sleep (pid {}) runs in it", started.0.id());
    assert_eq!(rows.of(&busy).as_deref(), Some(why.as_str()));
    assert_eq!(rows.of(&free), None);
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
    assert_eq!(Occupants::new(silent).of(dir.path()), None);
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

/// A server built in the worktree and started from another folder.
#[test]
fn a_program_that_runs_from_a_worktree_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let tree = dir.path().join("tree");
    std::fs::create_dir_all(tree.join("target")).unwrap();
    let server = tree.join("target/sleep");
    std::fs::copy("/bin/sleep", &server).unwrap();
    let link = dir.path().join("sleep");
    std::os::unix::fs::symlink(&server, &link).unwrap();
    let child = Command::new(&link)
        .arg("60")
        .current_dir("/")
        .spawn()
        .unwrap();
    let started = Started(child);
    let mut why = None;
    for _ in 0..50 {
        why = why_occupied(&tree, read_machine);
        if why.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let pid = started.0.id();
    assert!(why.is_some_and(|why| why.contains(&format!("pid {pid}"))));
}

/// Several agents start together: each has the answer of a reading begun after it asked.
#[test]
fn who_asks_together_shares_one_reading_even_one_that_failed() {
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    const MANY: usize = 12;
    for answer in [Some(7), None] {
        let (last, reads, together) = (Last::default(), AtomicUsize::new(0), Barrier::new(MANY));
        let ask = || {
            together.wait();
            let began = || {
                thread::sleep(Duration::from_millis(300));
                reads.fetch_add(1, SeqCst) + 1
            };
            let read = || (began(), answer);
            at_one_reading(&last, read, |(_, said)| assert_eq!(*said, answer));
        };
        thread::scope(|scope| {
            for _ in 0..MANY {
                scope.spawn(ask);
            }
        });
        let count = reads.load(SeqCst);
        assert!(count < MANY, "{count}");
        // Whoever comes later is not told what was read before.
        let next = at_one_reading(&last, || (0, answer), |(read, _)| *read);
        assert_eq!(next, 0);
    }
}

/// A hook runs in a shell, and the agent may run another one of its own.
#[test]
fn the_ai_that_runs_a_process_is_the_nearest_one() {
    let day = "00:10 Sat Dec 20 10:11:12 2026";
    let table = [
        (1, 0, "/sbin/launchd"),
        (10, 1, "/bin/zsh"),
        (20, 10, "/home/me/.local/bin/claude"),
        (30, 20, "/bin/sh"),
        (31, 30, "/home/me/.local/bin/volee"),
        (40, 20, "/bin/sh"),
        (41, 40, "/home/me/.local/bin/claude"),
        (42, 41, "/home/me/.local/bin/volee"),
    ];
    let lines = table.map(|(pid, ppid, path)| format!("{pid} {ppid} {day} {path}"));
    let words = "claude --settings /b/cart-l1.json";
    let commands = HashMap::from([
        (10, "zsh with a secret".to_owned()),
        (20, words.to_owned()),
        (41, "claude".to_owned()),
    ]);
    let agents = agents_of(process::rows(&lines.join("\n")), commands);
    let of = |pid: u32| nearest_agent(&agents, pid);
    let its = of(31).unwrap();
    assert_eq!(
        (its.pid, its.start.as_str()),
        (20, "Sat Dec 20 10:11:12 2026")
    );
    assert_eq!(its.command, words);
    assert_eq!(of(42).unwrap().pid, 41);
    assert_eq!(of(41).unwrap().pid, 41, "itself first");
    // The person's own shell, and a process that is gone.
    assert_eq!(of(10), None);
    assert_eq!(of(99), None);
    // Nothing of the programs that are no AI is kept.
    assert_eq!(agents.programs.len(), 2);
}
