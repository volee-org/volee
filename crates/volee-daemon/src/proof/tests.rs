//! The hooks of a real repository, from the start of a check to the word
//! volee says of what is delivered. No check ever runs here: the hooks are
//! what an agent's would be.
#![allow(clippy::unwrap_used)] // Tests: a panic is the failure.

use serde_json::json;

use super::*;

const CHECK: &str = "sh check.sh";

struct Desk {
    _dir: tempfile::TempDir,
    repo: PathBuf,
    proofs: Proofs,
    at: std::cell::Cell<i64>,
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

impl Desk {
    fn new(check: Option<&str>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let repo = root.join("shop");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        git(&root, &["init", "--quiet", "--initial-branch=main", "shop"]);
        std::fs::write(repo.join("src/total.rs"), "one\n").unwrap();
        std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();
        git(&repo, &["add", "--all"]);
        git(&repo, &["commit", "--quiet", "--message", "start"]);
        let line = check.map_or_else(String::new, |check| format!(", check = '{check}'"));
        let config = root.join("config.lua");
        std::fs::write(
            &config,
            format!(
                "return {{ repos = {{ shop = {{ path = '{}'{line} }} }} }}",
                repo.display()
            ),
        )
        .unwrap();
        let config = volee_config::Config::load(&config, &root).unwrap();
        let store = Store::open_in_memory().unwrap();
        let proofs = Proofs::with(config, store, GitCli::new(), root.join("scratch"));
        Self {
            _dir: dir,
            repo,
            proofs,
            at: std::cell::Cell::new(0),
        }
    }

    /// One hook, as the hook server passes it.
    fn hook(&self, event: &str, payload: &Value) {
        self.at.set(self.at.get() + 1);
        if let Some(noticed) = self.proofs.notice(event, payload) {
            self.proofs.record(&noticed, self.at.get());
        }
    }

    fn bash(&self, id: &str, line: &str) -> Value {
        json!({"session_id": "s", "tool_name": "Bash", "tool_use_id": id,
            "cwd": self.repo, "tool_input": {"command": line}})
    }

    fn starts(&self, id: &str, line: &str) {
        self.hook("PreToolUse", &self.bash(id, line));
    }

    fn passes(&self, id: &str, line: &str) {
        let mut payload = self.bash(id, line);
        payload["tool_response"] = json!({"stdout": "ok", "interrupted": false});
        self.hook("PostToolUse", &payload);
    }

    fn fails(&self, id: &str, line: &str, code: i64) {
        let mut payload = self.bash(id, line);
        payload["error"] = json!(format!("Exit code {code}\nwords"));
        self.hook("PostToolUseFailure", &payload);
    }

    /// The check runs and passes.
    fn checked(&self, id: &str) {
        self.starts(id, CHECK);
        self.passes(id, CHECK);
    }

    fn write(&self, file: &str, text: &str) {
        std::fs::write(self.repo.join(file), text).unwrap();
    }

    fn commit(&self) -> String {
        git(&self.repo, &["add", "--all"]);
        git(&self.repo, &["commit", "--quiet", "--message", "work"]);
        git(&self.repo, &["rev-parse", "HEAD"])
    }

    fn said(&self) -> Said {
        let tip = git(&self.repo, &["rev-parse", "HEAD"]);
        self.said_of(&tip, &["s".to_owned()])
    }

    fn said_of(&self, tip: &str, sessions: &[String]) -> Said {
        (self.proofs).of("shop", &self.repo, &self.repo, tip, sessions)
    }

    fn word(&self) -> &'static str {
        self.said().verdict.word()
    }

    fn doubt(&self) -> Option<Doubt> {
        match self.said().verdict {
            Verdict::Unknown(doubt) => Some(doubt),
            _ => None,
        }
    }
}

#[test]
fn checked_then_committed_as_it_was_is_tested_on_this_result() {
    let desk = Desk::new(Some(CHECK));
    assert_eq!(desk.word(), "never tested");
    // The work is not committed yet when the check runs.
    desk.write("src/total.rs", "two\n");
    desk.write("src/new.rs", "new\n");
    desk.checked("t1");
    desk.commit();
    let said = desk.said();
    assert_eq!(said.verdict, Verdict::Tested);
    assert_eq!(
        said.sentence(),
        "tested on this result: `sh check.sh` passed on exactly these files"
    );
    // Checked again once committed: still the same tree.
    desk.checked("t2");
    assert_eq!(desk.word(), "tested on this result");
    // Nothing of the agent moved, and nothing of volee is left in its files.
    assert_eq!(git(&desk.repo, &["status", "--porcelain"]), "");
}

#[test]
fn one_file_edited_after_the_check_is_changed_since_the_test() {
    let desk = Desk::new(Some(CHECK));
    desk.write("src/total.rs", "two\n");
    desk.checked("t1");
    desk.write("src/total.rs", "three\n");
    desk.write("src/more.rs", "more\n");
    desk.commit();
    let said = desk.said();
    assert!(matches!(said.verdict, Verdict::Changed(_)), "{said:?}");
    assert_eq!(said.files, Some(2));
    assert_eq!(
        said.sentence(),
        "changed since the test: `sh check.sh` passed, and 2 files differ from what it ran on"
    );
    // Checked again on it: tested.
    desk.checked("t2");
    assert_eq!(desk.word(), "tested on this result");
    // An ignored file is no change.
    std::fs::create_dir_all(desk.repo.join("target")).unwrap();
    desk.write("target/out", "built\n");
    assert_eq!(desk.word(), "tested on this result");
}

#[test]
fn a_failing_last_run_says_that_it_failed_until_it_passes() {
    let desk = Desk::new(Some(CHECK));
    desk.checked("t1");
    desk.write("src/total.rs", "broken\n");
    desk.starts("t2", CHECK);
    desk.fails("t2", CHECK, 101);
    desk.commit();
    assert_eq!(desk.said().verdict, Verdict::Failed(false));
    desk.write("src/total.rs", "fixed\n");
    desk.commit();
    assert_eq!(desk.said().verdict, Verdict::Failed(true));
    desk.checked("t3");
    assert_eq!(desk.word(), "tested on this result");
}

#[test]
fn every_doubt_is_unknown_and_never_tested() {
    // No check declared: even a run of something says nothing.
    let none = Desk::new(None);
    none.checked("t1");
    assert_eq!(none.doubt(), Some(Doubt::NotDeclared));
    assert!(
        none.said()
            .sentence()
            .contains("volee repos check shop \"<command>\""),
        "{}",
        none.said().sentence()
    );

    // A pipe hides the exit code.
    let desk = Desk::new(Some(CHECK));
    let piped = "sh check.sh 2>&1 | tail -5";
    desk.starts("t1", piped);
    desk.passes("t1", piped);
    assert_eq!(desk.doubt(), Some(Doubt::Hidden));

    // Another folder than the root of the worktree.
    let desk = Desk::new(Some(CHECK));
    let below = "cd src && sh check.sh";
    desk.starts("t1", below);
    desk.passes("t1", below);
    assert_eq!(desk.doubt(), Some(Doubt::OtherFolder));

    // The hook of its end never came.
    let desk = Desk::new(Some(CHECK));
    desk.starts("t1", CHECK);
    assert_eq!(desk.doubt(), Some(Doubt::NoAnswer));

    // It went on in the background, or was cut.
    let desk = Desk::new(Some(CHECK));
    desk.starts("t1", CHECK);
    let mut payload = desk.bash("t1", CHECK);
    payload["tool_response"] = json!({"backgroundTaskId": "b1"});
    desk.hook("PostToolUse", &payload);
    assert_eq!(desk.doubt(), Some(Doubt::Cut));
    let desk = Desk::new(Some(CHECK));
    desk.starts("t1", CHECK);
    let mut payload = desk.bash("t1", CHECK);
    payload["error"] = json!("Exit code 1");
    payload["is_interrupt"] = json!(true);
    desk.hook("PostToolUseFailure", &payload);
    assert_eq!(desk.doubt(), Some(Doubt::Cut));
    // The shell could not launch it: it did not fail.
    let desk = Desk::new(Some(CHECK));
    desk.starts("t1", CHECK);
    desk.fails("t1", CHECK, 127);
    assert_eq!(desk.doubt(), Some(Doubt::Cut));

    // A file changed while it ran.
    let desk = Desk::new(Some(CHECK));
    desk.starts("t1", CHECK);
    desk.write("src/total.rs", "during\n");
    desk.passes("t1", CHECK);
    desk.commit();
    assert_eq!(desk.doubt(), Some(Doubt::Moved));

    // Another call of the agent had not ended when the check did.
    let desk = Desk::new(Some(CHECK));
    desk.starts("t1", CHECK);
    desk.hook(
        "PreToolUse",
        &json!({"session_id": "s", "tool_name": "Edit", "tool_use_id": "e1", "cwd": desk.repo}),
    );
    desk.passes("t1", CHECK);
    assert_eq!(desk.doubt(), Some(Doubt::Moved));

    // A merge under way: the files are half somebody else's.
    let desk = Desk::new(Some(CHECK));
    git(&desk.repo, &["checkout", "--quiet", "-b", "side"]);
    desk.write("src/total.rs", "side\n");
    desk.commit();
    git(&desk.repo, &["checkout", "--quiet", "main"]);
    desk.write("src/total.rs", "main\n");
    desk.commit();
    let merged = std::process::Command::new("git")
        .arg("-C")
        .arg(&desk.repo)
        // With its own identity, as every other git of this desk: on a machine
        // where git cannot guess one, a merge refuses before it starts, fails
        // as well, and leaves no merge under way.
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(["merge", "side"])
        .output()
        .unwrap();
    assert!(!merged.status.success());
    assert!(
        desk.repo.join(".git/MERGE_HEAD").exists(),
        "the merge stopped on a conflict: {merged:?}"
    );
    desk.checked("t1");
    assert_eq!(desk.doubt(), Some(Doubt::NoTree));

    // It failed in a line with other commands: nothing says which.
    let desk = Desk::new(Some(CHECK));
    let both = "sh check.sh && sh other.sh";
    desk.starts("t1", both);
    desk.fails("t1", both, 1);
    assert_eq!(desk.doubt(), Some(Doubt::NotAlone));
    // The same line that ends well says that the check passed.
    desk.starts("t2", both);
    desk.passes("t2", both);
    assert_eq!(desk.word(), "tested on this result");
}

#[test]
fn what_is_not_the_check_is_not_a_run() {
    let desk = Desk::new(Some(CHECK));
    for (id, line) in [
        ("t1", "sh other.sh"),
        ("t2", "git commit -m 'sh check.sh passes'"),
        ("t3", "ls"),
    ] {
        desk.starts(id, line);
        desk.passes(id, line);
    }
    // Another tool, and a hook with no call.
    desk.hook(
        "PostToolUse",
        &json!({"session_id": "s", "tool_name": "Edit", "tool_use_id": "e", "cwd": desk.repo}),
    );
    desk.hook("Stop", &json!({"session_id": "s", "cwd": desk.repo}));
    assert_eq!(desk.word(), "never tested");
    // The check of before is not the check of now.
    desk.checked("t4");
    assert_eq!(desk.word(), "tested on this result");
    volee_config::write_check(
        &volee_config::repos_file(&desk.repo.with_file_name("config.lua")),
        "shop",
        Some("make test"),
    )
    .unwrap();
    assert_eq!(desk.word(), "never tested");
    assert_eq!(desk.said().check.as_deref(), Some("make test"));
}

#[test]
fn a_pass_by_another_agent_on_the_very_tree_counts_and_its_other_runs_do_not() {
    let desk = Desk::new(Some(CHECK));
    desk.write("src/total.rs", "two\n");
    let tip = desk.commit();
    // Another session, in another worktree of the repository, on that commit.
    let other = desk.repo.with_file_name("other");
    git(
        &desk.repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            other.to_str().unwrap(),
            &tip,
        ],
    );
    let payload = |event: &str| {
        let mut payload = json!({"session_id": "o", "tool_name": "Bash", "tool_use_id": "o1",
            "cwd": other, "tool_input": {"command": CHECK}});
        if event == "PostToolUse" {
            payload["tool_response"] = json!({"interrupted": false});
        }
        payload
    };
    let nobody: [String; 0] = [];
    assert_eq!(desk.said_of(&tip, &nobody).verdict, Verdict::Never);
    desk.hook("PreToolUse", &payload("PreToolUse"));
    desk.hook("PostToolUse", &payload("PostToolUse"));
    assert_eq!(desk.said_of(&tip, &nobody).verdict, Verdict::Tested);
    // What is delivered moves: the run of the other is not a run of this work.
    desk.write("src/total.rs", "three\n");
    let next = desk.commit();
    assert_eq!(desk.said_of(&next, &nobody).verdict, Verdict::Never);
    // It is one, for the agent that works with it.
    let crew = ["o".to_owned()];
    assert!(matches!(
        desk.said_of(&next, &crew).verdict,
        Verdict::Changed(_)
    ));
}
