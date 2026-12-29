//! The proof tied to what is delivered (ADR 0079, 5.4).
//!
//! A project declares one check command. The daemon never runs it. When the
//! hooks of an agent say that it ran that very command, plainly, in the root
//! of its worktree, the daemon writes down how it ended and the tree of the
//! files then, uncommitted changes included. Before a merge it compares that
//! tree with the one that is delivered: [`Proofs::of`].
//!
//! Nothing here holds an agent: a hook is answered first, and the record
//! follows in a task of its own, with a time limit. What cannot be read in
//! time, or is not sure, is written as a doubt, and a doubt is never a pass.

mod seen;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;
use volee_core::proof::{Doubt, Ended, Run, Verdict, sentence, verdict};
use volee_git::GitCli;
use volee_store::{CheckRun, Store};

use self::seen::{Seen, seen};

/// How long git may take to say the tree of the files. Past it the run says
/// nothing.
const TREE_LIMIT: Duration = Duration::from_secs(10);

/// An exit code from which the shell says that the command did not run, or
/// was ended by a signal: the check did not fail.
const NOT_RUN: i64 = 126;

/// What volee says of a finished work, and what it rests on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub(crate) verdict: Verdict,
    /// The declared check.
    pub(crate) check: Option<String>,
    /// The name a check is declared under.
    pub(crate) project: String,
    /// How many files differ from what the check passed on, when counted.
    pub(crate) files: Option<usize>,
}

impl Said {
    /// One line for a person, or for the agent above.
    pub(crate) fn sentence(&self) -> String {
        sentence(
            &self.verdict,
            self.check.as_deref(),
            &self.project,
            self.files,
        )
    }

    /// Whether the project declares a check at all.
    pub(crate) fn declared(&self) -> bool {
        self.check.is_some()
    }
}

/// What one hook says of a Bash call.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// It starts.
    Starts,
    /// It ended well.
    Ended,
    /// It ended with this exit code.
    Code(i64),
    /// It was cut, went on in the background, or nothing says how it ended.
    Cut,
}

/// A Bash call as a hook tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Call {
    step: Step,
    session: String,
    id: String,
    cwd: PathBuf,
    /// The line, when the hook carries it.
    line: Option<String>,
}

/// Reads a hook as a step of a Bash call; `None` for anything else.
fn call_of(event: &str, payload: &Value) -> Option<Call> {
    let text = |key: &str| payload.get(key).and_then(Value::as_str);
    if text("tool_name") != Some("Bash") {
        return None;
    }
    let step = match event {
        "PreToolUse" => Step::Starts,
        "PostToolUse" => {
            let response = payload.get("tool_response");
            let has = |key: &str| {
                response
                    .and_then(|response| response.get(key))
                    .is_some_and(|value| !value.is_null() && *value != Value::Bool(false))
            };
            if has("interrupted") || has("backgroundTaskId") || has("timedOutAfterMs") {
                Step::Cut
            } else {
                Step::Ended
            }
        }
        "PostToolUseFailure" => {
            let cut = payload.get("is_interrupt").and_then(Value::as_bool) == Some(true);
            let code = text("error")
                .and_then(|error| error.trim_start().strip_prefix("Exit code "))
                .and_then(|rest| {
                    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                    digits.parse::<i64>().ok()
                });
            match code {
                Some(code) if !cut && code != 0 && code < NOT_RUN => Step::Code(code),
                _ => Step::Cut,
            }
        }
        _ => return None,
    };
    Some(Call {
        step,
        session: text("session_id")?.to_owned(),
        id: text("tool_use_id")?.to_owned(),
        cwd: PathBuf::from(text("cwd")?),
        line: payload
            .pointer("/tool_input/command")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// How a run that started as `kept` ended, from the last hook of its call.
/// Pure: the trees were read by the caller. `moved` is whether the agent did
/// something else while the tree was read.
fn ended(
    kept: &CheckRun,
    step: &Step,
    alone: Option<bool>,
    after: Option<&str>,
    moved: bool,
) -> (Ended, Option<String>) {
    let unknown = |doubt| (Ended::Unknown(doubt), None);
    if *step == Step::Cut {
        return unknown(Doubt::Cut);
    }
    let (Some(before), Some(after)) = (kept.tree_before.as_deref(), after) else {
        return unknown(Doubt::NoTree);
    };
    if moved || before != after {
        return unknown(Doubt::Moved);
    }
    match step {
        Step::Ended => (Ended::Passed, Some(after.to_owned())),
        Step::Code(_) if alone == Some(true) => (Ended::Failed, Some(after.to_owned())),
        _ => unknown(Doubt::NotAlone),
    }
}

fn word_of(ended: Ended) -> &'static str {
    match ended {
        Ended::Passed => "passed",
        Ended::Failed => "failed",
        Ended::Unknown(doubt) => doubt.word(),
    }
}

/// A kept run as the rule reads it. One that never ended says so.
fn run_of(kept: &CheckRun, own: bool) -> Run {
    let ended = match kept.ended.as_deref() {
        Some("passed") => Ended::Passed,
        Some("failed") => Ended::Failed,
        Some(word) => Ended::Unknown(Doubt::of(word).unwrap_or(Doubt::NoAnswer)),
        None => Ended::Unknown(Doubt::NoAnswer),
    };
    Run {
        ended,
        tree: kept.tree.clone(),
        own,
    }
}

/// Sees the runs of the declared checks, and says what they prove.
pub(crate) struct Proofs {
    config: volee_config::Config,
    git: GitCli,
    store: Mutex<Store>,
    /// A folder of volee's own for the copies of an index.
    scratch: PathBuf,
    counter: AtomicU64,
    /// How many tool calls each session started, and those that have not
    /// ended: what tells that an agent did something else while its check
    /// ended and the tree was read.
    started: Mutex<HashMap<String, Calls>>,
    /// One record at a time: the start of a call is written before its end.
    one: Mutex<()>,
    /// The projects that were told how to declare a check, and with which work.
    told: Mutex<HashMap<String, String>>,
}

impl Proofs {
    /// Opens the runs kept in `database`. `scratch` is a folder of volee's.
    pub(crate) fn open(
        config: volee_config::Config,
        database: &Path,
        scratch: PathBuf,
    ) -> Result<Self, String> {
        Ok(Self::with(
            config,
            Store::open(database).map_err(|error| error.to_string())?,
            GitCli::new(),
            scratch,
        ))
    }

    fn with(config: volee_config::Config, store: Store, git: GitCli, scratch: PathBuf) -> Self {
        Self {
            config,
            git,
            store: Mutex::new(store),
            scratch,
            counter: AtomicU64::new(0),
            started: Mutex::default(),
            one: Mutex::new(()),
            told: Mutex::default(),
        }
    }

    /// Whether `tip` is the first work of `project` named here since the
    /// daemon started: what is said once is said of that one, each time it is
    /// asked, and of no other after it.
    pub(crate) fn first(&self, project: &str, tip: &str) -> bool {
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.entry(project.to_owned())
            .or_insert_with(|| tip.to_owned())
            == tip
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn calls_of(&self, session: &str) -> u64 {
        let started = self.started.lock().unwrap_or_else(PoisonError::into_inner);
        started.get(session).map_or(0, |calls| calls.count)
    }

    /// The first part of a hook, done before it is answered and without IO:
    /// counts the call, and says whether [`Self::record`] has something to
    /// do. Most hooks stop here.
    pub(crate) fn notice(&self, event: &str, payload: &Value) -> Option<Noticed> {
        let text = |key: &str| payload.get(key).and_then(Value::as_str);
        let mut others = false;
        if let Some(session) = text("session_id") {
            let mut started = self.started.lock().unwrap_or_else(PoisonError::into_inner);
            let calls = started.entry(session.to_owned()).or_default();
            let id = text("tool_use_id").unwrap_or_default();
            match event {
                "PreToolUse" => {
                    calls.count += 1;
                    calls.open.insert(id.to_owned());
                }
                "PostToolUse" | "PostToolUseFailure" => {
                    calls.open.remove(id);
                    others = !calls.open.is_empty();
                }
                // A turn starts or ends: what never said its end is over.
                "Stop" | "UserPromptSubmit" | "SessionStart" => calls.open.clear(),
                _ => {}
            }
        }
        let call = call_of(event, payload)?;
        let calls = self.calls_of(&call.session);
        Some(Noticed {
            call,
            calls,
            others,
        })
    }

    /// The tree of the files of `dir` now, and the root of its worktree.
    fn files(&self, dir: &Path) -> Option<volee_git::FilesTree> {
        let _ = std::fs::create_dir_all(&self.scratch);
        let number = self.counter.fetch_add(1, Ordering::Relaxed);
        let scratch = self
            .scratch
            .join(format!("index-{}-{number}", std::process::id()));
        self.git
            .files_tree(dir, &scratch, TREE_LIMIT)
            .map_err(|error| tracing::debug!(%error, "the tree of the files was not read"))
            .ok()
            .flatten()
    }

    /// The second part, in a task of its own: reads the tree and keeps the
    /// run. Blocking. `at` is when the hook came.
    pub(crate) fn record(&self, noticed: &Noticed, at: i64) {
        let _one = self.one.lock().unwrap_or_else(PoisonError::into_inner);
        let call = &noticed.call;
        let result = match call.step {
            Step::Starts => self.starts(call, at),
            _ => self.ends(noticed, at),
        };
        if let Err(error) = result {
            tracing::warn!(%error, "a run of a check was not kept");
        }
    }

    /// The declared check of the repository `cwd` is in, with its main
    /// checkout.
    fn declared(&self, cwd: &Path) -> Option<(PathBuf, String)> {
        let repo = volee_git::main_checkout(cwd)?;
        let (_, check) = self.config.check_of(&repo)?;
        Some((repo, check?))
    }

    fn starts(&self, call: &Call, at: i64) -> Result<(), volee_store::StoreError> {
        let Some(line) = call.line.as_deref() else {
            return Ok(());
        };
        let Some((repo, check)) = self.declared(&call.cwd) else {
            return Ok(());
        };
        let said = seen(&check, line);
        let (doubt, files) = match &said {
            Seen::Not => return Ok(()),
            Seen::Hidden => (Some(Doubt::Hidden), None),
            Seen::Plain { folder, .. } => {
                let dir = call.cwd.join(folder);
                match self.files(&dir) {
                    // Only the root of a worktree is where the check is meant.
                    Some(files) if dir.canonicalize().ok().as_ref() != Some(&files.root) => {
                        (Some(Doubt::OtherFolder), Some(files))
                    }
                    Some(files) => (None, Some(files)),
                    None => (None, None),
                }
            }
        };
        let root = files.as_ref().map_or(&call.cwd, |files| &files.root);
        self.store().put_check_run(&CheckRun {
            repo: repo.display().to_string(),
            session_id: call.session.clone(),
            call_id: call.id.clone(),
            folder: root.display().to_string(),
            command: check,
            started_at: at,
            ended_at: doubt.map(|_| at),
            ended: doubt.map(|doubt| doubt.word().to_owned()),
            code: None,
            tree_before: files.map(|files| files.tree),
            tree: None,
        })
    }

    fn ends(&self, noticed: &Noticed, at: i64) -> Result<(), volee_store::StoreError> {
        let call = &noticed.call;
        let Some(mut kept) = self.store().check_run(&call.session, &call.id)? else {
            return Ok(());
        };
        // A doubt written at the start is the last word.
        if kept.ended.is_some() {
            return Ok(());
        }
        let alone = call
            .line
            .as_deref()
            .map(|line| matches!(seen(&kept.command, line), Seen::Plain { alone: true, .. }));
        let after = match call.step {
            Step::Cut => None,
            _ => self.files(Path::new(&kept.folder)),
        };
        let moved = noticed.others || self.calls_of(&call.session) != noticed.calls;
        let after = after.as_ref().map(|files| files.tree.as_str());
        let (how, tree) = ended(&kept, &call.step, alone, after, moved);
        kept.ended_at = Some(at);
        kept.ended = Some(word_of(how).to_owned());
        kept.code = match call.step {
            Step::Ended => Some(0),
            Step::Code(code) => Some(code),
            _ => None,
        };
        kept.tree = tree;
        self.store().put_check_run(&kept)
    }

    /// What the runs seen say of `tip`, the commit that is delivered from the
    /// worktree `cwd` of the repository `repo` (its main checkout, named
    /// `name`). `sessions` are the agent whose work it is and those that work
    /// with it. Blocking: it asks git for one tree, or two.
    pub(crate) fn of(
        &self,
        name: &str,
        repo: &Path,
        cwd: &Path,
        tip: &str,
        sessions: &[String],
    ) -> Said {
        let declared = self.config.check_of(repo);
        let project = declared
            .as_ref()
            .map_or_else(|| name.to_owned(), |(name, _)| name.clone());
        let Some(check) = declared.and_then(|(_, check)| check) else {
            return Said {
                verdict: verdict(false, &[], None),
                check: None,
                project,
                files: None,
            };
        };
        let delivered = self.git.tree_of(cwd, tip).ok().flatten();
        let kept = self
            .store()
            .check_runs(&repo.display().to_string(), &check)
            .unwrap_or_default();
        let here = cwd.canonicalize().unwrap_or_else(|_| cwd.to_owned());
        let runs: Vec<Run> = kept
            .iter()
            .map(|run| {
                let own = Path::new(&run.folder) == here || sessions.contains(&run.session_id);
                run_of(run, own)
            })
            .collect();
        let verdict = verdict(true, &runs, delivered.as_deref());
        let files = match (&verdict, &delivered) {
            (Verdict::Changed(tested), Some(delivered)) => self
                .git
                .files_that_differ(cwd, tested, delivered)
                .ok()
                .flatten(),
            _ => None,
        };
        Said {
            verdict,
            check: Some(check),
            project,
            files,
        }
    }
}

/// The actions that follow the person's setting on good practice, with what
/// sees the checks of this daemon. A daemon that cannot open its runs says no
/// proof, and does everything else.
pub(crate) fn wired(
    shared: &crate::server::Shared,
    database: &Path,
    actions: crate::actions::Actions,
) -> crate::actions::Actions {
    let actions = actions.following(std::sync::Arc::clone(&shared.practice));
    let scratch = database.with_file_name("proof");
    match Proofs::open(shared.settings.clone(), database, scratch) {
        Ok(proofs) => actions.proving(std::sync::Arc::new(proofs)),
        Err(error) => {
            tracing::warn!(%error, "the runs of the checks are not kept");
            actions
        }
    }
}

/// One hook, once it is stored: counts the call, and when it is a step of a
/// Bash call keeps what it says in a task of its own. The hook is answered
/// without waiting for it.
pub(crate) fn observe(
    actions: Option<&std::sync::Arc<crate::actions::Actions>>,
    event: &str,
    payload: &str,
    at: i64,
) {
    let Some(actions) = actions.filter(|actions| actions.proofs.get().is_some()) else {
        return;
    };
    // Only the hooks of a tool call, and the ends of a turn, say something.
    if !matches!(
        event,
        "PreToolUse"
            | "PostToolUse"
            | "PostToolUseFailure"
            | "Stop"
            | "UserPromptSubmit"
            | "SessionStart"
    ) {
        return;
    }
    let Ok(payload) = serde_json::from_str::<Value>(payload) else {
        return;
    };
    let Some(proofs) = actions.proofs.get() else {
        return;
    };
    let Some(noticed) = proofs.notice(event, &payload) else {
        return;
    };
    let actions = std::sync::Arc::clone(actions);
    tokio::task::spawn_blocking(move || {
        if let Some(proofs) = actions.proofs.get() {
            proofs.record(&noticed, at);
            // What is shown of a finished work is read again.
            actions.proof_recorded();
        }
    });
}

/// What was last said of the finished work of each session.
pub(crate) type Latest = std::sync::Arc<Mutex<HashMap<String, volee_proto::act::ProofView>>>;

/// Writes on each agent shown what was last said of its finished work, while
/// it has one.
pub(crate) fn said(
    shared: &crate::server::Shared,
    cards: &[volee_proto::methods::AgentCard],
    agents: &mut [volee_proto::ui::UiAgent],
) {
    let Some(latest) = (shared.agents.as_ref()).map(|agents| &agents.proofs) else {
        return;
    };
    let latest = latest.lock().unwrap_or_else(PoisonError::into_inner);
    for agent in agents {
        let finished = cards
            .iter()
            .any(|card| card.session_id == agent.session_id && card.finished_work);
        agent.proof = latest.get(&agent.session_id).filter(|_| finished).cloned();
    }
}

impl crate::actions::Actions {
    /// Lets the actions say what the declared checks prove.
    pub(crate) fn proving(self, proofs: std::sync::Arc<Proofs>) -> Self {
        let _ = self.proofs.set(proofs);
        self
    }

    /// What volee says of the finished work of `target` at `tip`; `None` in
    /// a daemon that sees no check. Blocking.
    pub(crate) fn proof(
        &self,
        target: &crate::review::Target,
        tip: &str,
        session: &str,
    ) -> Option<Said> {
        let proofs = self.proofs.get()?;
        let mut sessions = self.crew(session);
        sessions.push(session.to_owned());
        Some(proofs.of(
            &target.repo_name,
            &target.repo_root,
            &target.cwd,
            tip,
            &sessions,
        ))
    }
}

impl Said {
    /// What a client is given.
    pub(crate) fn view(&self) -> volee_proto::act::ProofView {
        volee_proto::act::ProofView {
            key: self.verdict.key().to_owned(),
            says: self.sentence(),
        }
    }
}

/// A hook that is a step of a Bash call, and how many calls its session had
/// started when it came.
#[derive(Clone, Debug)]
pub(crate) struct Noticed {
    call: Call,
    calls: u64,
    /// Other calls of the session had not ended when this one did.
    others: bool,
}

/// The tool calls of one session.
#[derive(Debug, Default)]
struct Calls {
    count: u64,
    open: std::collections::HashSet<String>,
}

#[cfg(test)]
mod tests;
