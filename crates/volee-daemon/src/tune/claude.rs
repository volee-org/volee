//! The real `claude` and git behind a change ([`Hands`]).

use std::fs::{DirBuilder, File, OpenOptions};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use serde_json::Value;
use volee_git::Git;
use volee_mux::{exec, process};
use volee_proto::records::LaunchRecord;
use volee_proto::tune::Temporary;

use super::change::{Answer, Hands, NotStarted, Plan, Row};
use crate::actions::fix::PATIENCE;
use crate::transcript::{Origin, origin};

/// The folder of the answers of `claude`, in the state directory.
pub(crate) const ANSWERS: &str = "tune-answers";

/// The open launches.
type Launches = Box<dyn Fn() -> Result<Vec<LaunchRecord>, String> + Send + Sync>;
type Ended = Box<dyn Fn(&str, i64) -> bool + Send + Sync>;
type Gone = Box<dyn Fn(&str) -> bool + Send + Sync>;

pub(crate) struct Claude {
    pub(crate) program: String,
    pub(crate) git: Option<Arc<dyn Git>>,
    /// Where the answers go: only the person reads them.
    pub(crate) answers: PathBuf,
    /// Where Claude Code writes the conversations.
    pub(crate) projects: Option<PathBuf>,
    pub(crate) launches: Launches,
    /// Whether the person, or an agent that may, ended a session since then.
    pub(crate) ended: Ended,
    /// Whether the person said that the agent of a session is gone.
    pub(crate) gone: Gone,
}

/// Whether the process `pid` of `rows` is the one that `began` then. A list
/// without this program itself, `me`, was not read whole: it says nothing.
fn is_still(rows: &[process::Row], pid: u32, began: &str, me: u32) -> Option<bool> {
    let of = |pid: u32| rows.iter().find(|row| row.pid == pid);
    of(me)?;
    Some(of(pid).is_some_and(|row| row.start == began))
}

/// The start of a session id, as `claude stop` and `claude rm` take it.
pub(crate) fn short(session: &str) -> &str {
    session.get(..8).unwrap_or(session)
}

/// The sessions of `claude agents --json --all`.
pub(crate) fn rows(listing: &str) -> Option<Vec<Row>> {
    let value: Value = serde_json::from_str(listing).ok()?;
    let agents = value.as_array().or_else(|| value.get("agents")?.as_array());
    let row = |entry: &Value| {
        let said = |key: &str| entry.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Row {
            session: said("sessionId")?,
            name: said("name"),
            cwd: said("cwd").map(PathBuf::from),
            background: entry.get("kind").and_then(Value::as_str) == Some("background"),
            pid: entry
                .get("pid")
                .and_then(Value::as_u64)
                .and_then(|pid| u32::try_from(pid).ok()),
        })
    };
    Some(agents?.iter().filter_map(row).collect())
}

/// The short id in `backgrounded · 28ea197e · name`: the line can be cut.
pub(crate) fn started(output: &str) -> Option<String> {
    let mut lines = output.lines().map(str::trim);
    let said = lines.find_map(|line| line.strip_prefix("backgrounded"))?;
    let short = said.split('·').nth(1)?.trim();
    let is_id = short.len() == 8 && short.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_id.then(|| short.to_owned())
}

/// What `claude` writes in `file`, which nobody made before.
fn make(file: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(file)
}

/// Runs `command`, which answers in `file` itself and is of no group of the
/// daemon: it goes on when the daemon is killed. `None` when it did not end in
/// `patience`: it is left alone, since it may be starting something.
///
/// `Err` when it never ran.
pub(crate) fn run_apart(
    mut command: Command,
    file: &Path,
    patience: Duration,
) -> std::io::Result<Option<ExitStatus>> {
    let out = make(file)?;
    let mut child = command
        .stdin(Stdio::null())
        .stderr(out.try_clone()?)
        .stdout(out)
        .process_group(0)
        .spawn()?;
    let (ended, wait) = channel();
    // Waited for to its end, whatever the patience: no process is left behind.
    std::thread::spawn(move || ended.send(child.wait()));
    match wait.recv_timeout(patience) {
        Ok(status) => Ok(status.ok()),
        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => Ok(None),
    }
}

/// Removes the answers in `folder` that no change of `named` needs any more.
pub(crate) fn tidy(folder: &Path, named: impl FnOnce() -> Option<Vec<PathBuf>>) {
    let Ok(there) = std::fs::read_dir(folder) else {
        return;
    };
    // Listed first: a file is written down before it is made.
    let there: Vec<PathBuf> = there.flatten().map(|entry| entry.path()).collect();
    let Some(named) = named() else { return };
    for file in there.iter().filter(|file| !named.contains(file)) {
        if let Err(error) = std::fs::remove_file(file) {
            tracing::warn!(%error, file = %file.display(), "an answer of claude stays");
        }
    }
}

impl Claude {
    /// `Err` holds whether `claude` answered, and what it said.
    fn answer(&self, args: &[&str], cwd: &Path) -> Result<String, (bool, String)> {
        let mut command = Command::new(&self.program);
        command.args(args).current_dir(cwd);
        let output = exec::output(command, "", PATIENCE).map_err(|why| (false, why))?;
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(said);
        }
        let error = String::from_utf8_lossy(&output.stderr).into_owned();
        let error = format!("{} {}", said.trim(), error.trim());
        Err((true, error.trim().to_owned()))
    }

    fn run(&self, args: &[&str], cwd: &Path) -> Result<String, String> {
        self.answer(args, cwd).map_err(|(_, why)| why)
    }
}

impl Hands for Claude {
    fn missing(&self, plan: &Plan) -> Option<String> {
        if let Ok(Some(why)) | Err(why) = self.lost_its_place(plan) {
            return Some(why);
        }
        if !plan.from.is_dir() {
            return Some(format!("its folder {} is gone", plan.from.display()));
        }
        if let Some(file) = plan.files.iter().find(|file| !file.is_file()) {
            return Some(format!("the file {} is gone", file.display()));
        }
        let made = DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.answers);
        if let Err(error) = made {
            return Some(format!("cannot make {}: {error}", self.answers.display()));
        }
        self.run(&["--version"], Path::new("/"))
            .err()
            .map(|why| format!("{} does not run: {why}", self.program))
    }

    fn let_go(&self, plan: &Plan) -> Result<Option<String>, String> {
        let launches = (self.launches)()?;
        let of = |record: &LaunchRecord| record.id == plan.launch;
        let ended =
            || (self.ended)(&plan.session, plan.asked_at).then(|| "it was ended".to_owned());
        Ok(super::taken_back(&launches, of).or_else(ended))
    }

    fn listed(&self) -> Result<Vec<Row>, String> {
        let said = self.run(&["agents", "--json", "--all"], Path::new("/"))?;
        rows(&said).ok_or_else(|| "Claude Code did not say which sessions run".to_owned())
    }

    fn stop(&self, session: &str) -> Result<(), String> {
        self.run(&["stop", short(session)], Path::new("/"))
            .map(|_| ())
    }

    fn forget(&self, session: &str) -> Result<(), String> {
        self.run(&["rm", short(session)], Path::new("/"))
            .map(|_| ())
    }

    fn temporary(&self, plan: &Plan) -> Temporary {
        super::temporary::of(&plan.session, plan.job_dir.as_deref())
    }

    fn answer_file(&self, plan: &Plan) -> PathBuf {
        let now = crate::acts::now_ms();
        let name = format!("{}-{now}-{}", plan.session, plan.answers.len());
        self.answers.join(name)
    }

    fn start(&self, plan: &Plan, options: &[String]) -> Result<String, NotStarted> {
        let refused = |why: String| NotStarted::Refused(why);
        let file = plan.answers.last();
        let file = file.ok_or_else(|| refused("its answer has no place".to_owned()))?;
        // With what it saved, it is woken where it works, as volee always does.
        let from = if options.is_empty() {
            &plan.folder
        } else {
            &plan.from
        };
        let mut command = Command::new(&self.program);
        command
            .args(["--bg", "--resume", plan.session.as_str()])
            .args(options)
            .current_dir(from);
        let ended = run_apart(command, file, PATIENCE)
            .map_err(|error| refused(format!("cannot run {}: {error}", self.program)))?;
        let said = std::fs::read(file).unwrap_or_default();
        let said = String::from_utf8_lossy(&said);
        match (started(&said), ended) {
            (Some(short), _) => Ok(short),
            (None, Some(status)) if !status.success() => Err(refused(said.trim().to_owned())),
            (None, Some(_)) => Err(NotStarted::NoAnswer(format!(
                "claude did not say what it started: {}",
                said.trim()
            ))),
            (None, None) => Err(NotStarted::NoAnswer(format!(
                "claude did not answer within {} s",
                PATIENCE.as_secs()
            ))),
        }
    }

    fn answered(&self, file: &Path) -> Answer {
        match std::fs::read(file) {
            Ok(said) => {
                let short = started(&String::from_utf8_lossy(&said));
                short.map_or(Answer::Silent, Answer::Started)
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Answer::NeverRan,
            Err(_) => Answer::Silent,
        }
    }

    fn lost_its_place(&self, plan: &Plan) -> Result<Option<String>, String> {
        let folder = plan.folder.display();
        if !plan.folder.is_dir() {
            return Ok(Some(format!("its folder {folder} is gone")));
        }
        // Started from elsewhere, it is in a worktree of its own.
        let in_worktree = plan.folder != plan.from;
        let Some(git) = self
            .git
            .as_ref()
            .filter(|_| in_worktree || plan.branch.is_some())
        else {
            return Ok(None);
        };
        let info = git
            .repo_info(&plan.folder)
            .map_err(|error| error.to_string())?;
        let top = info.as_ref().map(|info| info.top_level.as_path());
        if in_worktree && !top.is_some_and(|top| crate::acts::same(top, &plan.folder)) {
            return Ok(Some(format!("{folder} is no worktree any more")));
        }
        let now = info.and_then(|info| info.branch);
        let other = (plan.branch.as_ref()).filter(|branch| now.as_ref() != Some(branch));
        Ok(other.map(|branch| {
            let now = now.as_deref().unwrap_or("no branch");
            format!("{folder} is on {now}, not on {branch}")
        }))
    }

    fn works_there(&self, row: &Row, plan: &Plan) -> Option<bool> {
        let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
        let cwd = row.cwd.as_deref()?;
        Some(real(cwd) == real(&plan.folder))
    }

    fn is_of_another(&self, session: &str, plan: &Plan) -> Result<bool, String> {
        let launches = (self.launches)()?;
        let holds =
            |r: &LaunchRecord| r.id != plan.launch && r.session_id.as_deref() == Some(session);
        Ok(launches.iter().any(holds))
    }

    fn goes_on_from(&self, row: &Row, plan: &Plan) -> bool {
        let cwd = row.cwd.as_deref().unwrap_or(&plan.folder);
        let from = |projects: &PathBuf| origin(projects, cwd, &row.session);
        let from = self.projects.as_ref().map(from);
        from == Some(Origin::Forked(plan.session.clone()))
    }

    fn began(&self, pid: u32) -> Option<String> {
        let rows = process::list(false)?;
        let row = rows.into_iter().find(|row| row.pid == pid)?;
        Some(row.start)
    }

    fn lives(&self, pid: u32, began: Option<&str>) -> Option<bool> {
        if let Some(began) = began {
            return is_still(&process::list(false)?, pid, began, std::process::id());
        }
        let command = process::commands()?.remove(&pid);
        Some(command.is_some_and(|command| command.contains("claude")))
    }

    fn given_up(&self, plan: &Plan) -> bool {
        (self.gone)(&plan.session)
    }

    fn pause(&self, how_long: Duration) {
        std::thread::sleep(how_long);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pid_that_is_used_again_is_another_process() {
        let row = |pid, start: &str| process::Row {
            pid,
            ppid: 1,
            age_s: 1,
            since: start.to_owned(),
            start: start.to_owned(),
            path: "/bin/claude".to_owned(),
        };
        let rows = [row(7, "Mon"), row(9, "Tue")];
        assert_eq!(is_still(&rows, 7, "Mon", 9), Some(true));
        assert_eq!(is_still(&rows, 7, "Sun", 9), Some(false), "used again");
        assert_eq!(is_still(&rows, 8, "Mon", 9), Some(false), "ended");
        assert_eq!(is_still(&rows, 8, "Mon", 3), None, "not a whole list");
    }

    #[test]
    fn the_listing_says_who_runs() {
        let listing = r#"[{"sessionId":"a","name":"cart","pid":7,"cwd":"/w","kind":"background"},{"sessionId":"b"},{"id":"c"}]"#;
        let rows = rows(listing).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].pid, rows[1].pid), (Some(7), None));
        assert!(rows[0].background && !rows[1].background, "not said");
        assert_eq!(rows[0].cwd.as_deref(), Some(Path::new("/w")));
        assert_eq!(rows[0].name.as_deref(), Some("cart"));
        assert!(super::rows("nothing").is_none());
    }

    #[test]
    fn a_session_goes_on_from_the_agent_when_it_is_a_copy_of_its_last_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("-w");
        std::fs::create_dir_all(&project).unwrap();
        let names = |session: &str, before: &[(&str, &str)]| {
            let of = |(id, via): &(&str, &str)| serde_json::json!({"id": id, "via": via});
            let line = serde_json::json!({"type": "derived-from", "sessionId": session,
                "sessions": before.iter().map(of).collect::<Vec<_>>()});
            let file = project.join(format!("{session}.jsonl"));
            std::fs::write(file, format!("{line}\n")).unwrap();
        };
        let claude = Claude {
            program: "false".to_owned(),
            git: None,
            answers: dir.path().join("answers"),
            projects: Some(dir.path().to_owned()),
            launches: Box::new(|| Ok(Vec::new())),
            ended: Box::new(|_, _| false),
            gone: Box::new(|_| false),
        };
        let goes_on = |row: &str, session: &str| {
            let row = Row {
                session: row.to_owned(),
                cwd: Some("/w".into()),
                ..Row::default()
            };
            let plan = Plan {
                session: session.to_owned(),
                ..Plan::default()
            };
            claude.goes_on_from(&row, &plan)
        };
        // Two `/clear`, then a copy: of the last one, wherever it is named.
        names("b", &[("a", "clear")]);
        names("c", &[("b", "clear"), ("a", "clear")]);
        names("d", &[("c", "fork"), ("b", "clear"), ("a", "clear")]);
        assert!(goes_on("d", "c"));
        assert!(!goes_on("d", "a") && !goes_on("d", "b"));
        assert!(!goes_on("c", "b"), "cleared, not copied");
        // A copy of a copy.
        names("e", &[("c", "fork"), ("d", "fork")]);
        assert!(goes_on("e", "d") && !goes_on("e", "c"));
        assert!(!goes_on("nowhere", "c"));
    }

    #[test]
    fn what_was_started_is_read_from_what_claude_prints() {
        let said = "Starting background service…\nbackgrounded · e35d1e2e · cart-abcdef01\n";
        assert_eq!(started(said).as_deref(), Some("e35d1e2e"));
        for cut in [
            "",
            "no",
            "Starting background service…\n",
            "backgrounded",
            "backgrounded · e35d1e",
            "backgrounded ·  · cart-abcdef01",
            // What it says of the one it copied.
            "note: background session c7c4212a keeps its own saved options",
        ] {
            assert_eq!(started(cut), None, "{cut}");
        }
    }

    fn sh(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn an_answer_is_only_for_the_person_and_no_file_is_used_twice() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("one");
        let ended = run_apart(sh("echo out; echo err >&2; exit 3"), &file, PATIENCE);
        assert_eq!(ended.unwrap().unwrap().code(), Some(3));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "out\nerr\n");
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(run_apart(sh("echo again"), &file, PATIENCE).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "out\nerr\n");
    }

    #[test]
    fn what_takes_too_long_is_left_alone_and_answers_later() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("slow");
        // It answers when it is told to, however slow the machine is.
        let go = home.path().join("go");
        let slow = sh(&format!(
            "while [ ! -e '{}' ]; do sleep 0.05; done; echo 'backgrounded · e35d1e2e · cart'",
            go.display()
        ));
        assert!(
            run_apart(slow, &file, Duration::from_millis(50))
                .unwrap()
                .is_none()
        );
        let said = || started(&std::fs::read_to_string(&file).unwrap());
        assert_eq!(said(), None);
        std::fs::write(&go, "").unwrap();
        for _ in 0..3_000 {
            if said().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("it was stopped");
    }

    #[test]
    fn only_the_answers_no_change_needs_are_removed() {
        let home = tempfile::tempdir().unwrap();
        let (kept, over) = (home.path().join("kept"), home.path().join("over"));
        make(&kept).unwrap();
        make(&over).unwrap();
        tidy(home.path(), || None);
        assert!(over.exists(), "nobody could say which are needed");
        tidy(home.path(), || Some(vec![kept.clone()]));
        assert!(kept.exists() && !over.exists());
    }

    /// Claude Code makes a new worktree of that name when the first one went.
    #[test]
    fn an_agent_comes_back_only_in_its_worktree_on_its_branch() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path().canonicalize().unwrap();
        let repo = home.join("shop");
        let folder = repo.join(".claude/worktrees/cart");
        std::fs::create_dir_all(&repo).unwrap();
        let git = |dir: &Path, args: &[&str]| {
            let mut git = Command::new("git");
            git.arg("-C").arg(dir);
            git.args(["-c", "user.name=t", "-c", "user.email=t@t"]);
            git.args(["-c", "commit.gpgsign=false"]);
            let out = git.args(args).output().unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
        };
        let worktree = folder.to_str().unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "one"]);
        git(
            &repo,
            &["worktree", "add", "-q", "-b", "mission/cart", worktree],
        );
        let claude = Claude {
            program: "false".to_owned(),
            git: Some(Arc::new(volee_git::GitCli::new())),
            launches: Box::new(|| Ok(Vec::new())),
            ended: Box::new(|_, _| false),
            gone: Box::new(|_| false),
            answers: home.join("answers"),
            projects: None,
        };
        let mut plan = Plan {
            from: repo.clone(),
            folder: folder.clone(),
            branch: Some("mission/cart".to_owned()),
            ..Plan::default()
        };
        assert_eq!(claude.lost_its_place(&plan), Ok(None));
        git(&folder, &["switch", "-q", "-c", "other"]);
        let said = claude.lost_its_place(&plan).unwrap().unwrap();
        assert!(said.ends_with("is on other, not on mission/cart"), "{said}");
        git(&folder, &["switch", "-q", "--detach"]);
        let said = claude.lost_its_place(&plan).unwrap().unwrap();
        assert!(
            said.ends_with("is on no branch, not on mission/cart"),
            "{said}"
        );
        plan.branch = None;
        assert_eq!(claude.lost_its_place(&plan), Ok(None), "it had none");

        git(&repo, &["worktree", "remove", worktree]);
        let said = claude.lost_its_place(&plan).unwrap().unwrap();
        assert!(said.ends_with("is gone"), "{said}");
        // A folder of that name is not the worktree: git answers for the checkout.
        std::fs::create_dir_all(&folder).unwrap();
        let said = claude.lost_its_place(&plan).unwrap().unwrap();
        assert!(said.ends_with("is no worktree any more"), "{said}");
        // One that works in a folder of the person has no worktree to lose.
        plan.folder.clone_from(&plan.from);
        assert_eq!(claude.lost_its_place(&plan), Ok(None));
    }
}
