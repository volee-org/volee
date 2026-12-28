//! Preparing the worktree of a new agent before it starts (ADR 0053).
//!
//! The person agrees, project by project, to what runs and to the files that
//! are copied. Only they do: the daemon reads who calls. When a launch asks for
//! its worktree, the daemon makes it, reads again what the project holds, and
//! runs only what still is what they agreed to. The commands run on a thread of
//! their own, bounded, each in a process group that does not outlive it. The
//! client waits, then starts the agent: the daemon never does.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use volee_git::carry::{self, Carried};
use volee_git::{Git as _, GitCli};
use volee_prepare::{Ended, Limits, Recipe, Seen, Stop};
use volee_proto::act::Acted;
use volee_proto::methods::Empty;
use volee_proto::prepare::{
    Choice, ChooseParams, LaunchRef, LookParams, Phase, Preparation, Proposal, ScriptLine,
    StartParams, UnstartedParams, WithScripts,
};
use volee_proto::records::LaunchRecord;
use volee_store::Store;

use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

pub(crate) mod cards;

/// How many preparations run at once: an install already uses every core.
const AT_ONCE: usize = 2;

/// How many of the last lines a card shows.
const TAIL: usize = 12;

/// What the commands get to stop when the daemon does.
const STOPPING: Duration = Duration::from_secs(5);

/// How long an agent may take to be listed once its worktree is ready, in
/// milliseconds: what starts it may have been killed.
const SHOWS: i64 = 2 * 60_000;

/// The step of an agent whose worktree is ready: what failed, when nothing shows it.
pub(crate) const STARTING: &str = "starting the agent";

/// How often the daemon looks for one that never came.
pub(crate) const LOOKS: Duration = Duration::from_secs(10);

/// Why a preparation the daemon left is over.
const LEFT: &str = "volee stopped while it ran";

fn now() -> i64 {
    crate::acts::now_ms()
}

/// Copies what `.worktreeinclude` names, and says the names it refused.
pub(crate) fn copy_included(git: &GitCli, repo: &Path, folder: &Path) {
    match git.copy_included(repo, folder) {
        Ok((_, refused)) if refused.is_empty() => {}
        Ok((_, refused)) => tracing::warn!(
            names = refused.join(", "),
            "named by .worktreeinclude and never copied: production files, keys and certificates"
        ),
        Err(error) => tracing::warn!(%error, "cannot copy what .worktreeinclude names"),
    }
}

/// What the person chose for a project, as it is kept.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Kept {
    Never,
    /// Each yes, given to another content of the same description, the last one
    /// at the end.
    Yes(Vec<Recipe>),
}

/// How many yes stand for a project: branches that go on side by side.
const YES: usize = 8;

/// A process the daemon started, to tell it from another that reuses its pid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Running {
    pid: u32,
    start: String,
}

/// A worktree this preparation made.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Made {
    branch: String,
    tip: String,
}

/// One preparation, as it is kept.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Job {
    view: Preparation,
    #[serde(default)]
    running: Option<Running>,
    #[serde(default)]
    made: Option<Made>,
    /// Asks a preparation that goes on to stop.
    #[serde(skip)]
    stop: Stop,
    /// The daemon stops it, not the person.
    #[serde(skip)]
    cut: bool,
    /// Grows each time it is started: a thread that is late writes nothing.
    #[serde(skip)]
    run: u64,
}

/// The preparations of the launches, and what the person chose.
pub(crate) struct Preparations {
    store: Mutex<Store>,
    jobs: Mutex<BTreeMap<String, Job>>,
    changed: watch::Sender<u64>,
    /// How many run, and who waits for a turn.
    busy: Mutex<usize>,
    turn: Condvar,
    limit: Duration,
}

impl std::fmt::Debug for Preparations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Preparations").finish_non_exhaustive()
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the worktree of a launch is and what it is made from.
#[derive(Clone, Debug)]
struct Place {
    repo: PathBuf,
    folder: PathBuf,
    branch: String,
    /// The branch it starts from when it is made here; the base of the
    /// repository when `None`.
    from: Option<String>,
    /// The base the person set for the repository.
    base: Option<String>,
}

/// The worktree the agent of `record` will work in, when it gets one.
fn place_of(git: &GitCli, record: &LaunchRecord, base: Option<String>) -> Result<Place, String> {
    let info = git
        .repo_info(&record.cwd)
        .map_err(|error| error.to_string())?
        .ok_or("it is not launched in a git repository")?;
    let repo = info.main_checkout;
    let branch = format!("worktree-{}", record.name);
    Ok(match &record.seat {
        Some(seat) if !seat.own => Place {
            folder: seat.folder.clone(),
            branch: seat.branch.clone(),
            from: None,
            repo,
            base,
        },
        Some(seat) => Place {
            folder: seat.folder.clone(),
            branch,
            from: Some(seat.branch.clone()),
            repo,
            base,
        },
        None => Place {
            folder: repo.join(".claude/worktrees").join(&record.name),
            branch,
            from: None,
            repo,
            base,
        },
    })
}

/// Tells a folder from another one made later at the same place.
fn identity(folder: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt as _;
    // The file git writes when it makes a worktree, and never again.
    let of = |path: PathBuf| std::fs::metadata(path).ok();
    let (dir, git) = (of(folder.to_owned())?, of(folder.join(".git"))?);
    Some(format!("{}:{}:{}", dir.dev(), dir.ino(), git.ino()))
}

/// The files of the project in `folder`, the main checkout `repo` or a worktree
/// of it. One git does not track is the person's own in the main checkout, and
/// in a worktree when it is the same there: it was copied. Any other counts.
fn project_files(git: &GitCli, repo: &Path, folder: &Path) -> Result<BTreeSet<String>, String> {
    /// Where commands write, whether git ignores it or not.
    const MADE: [&str; 4] = ["node_modules", ".venv", "target", "vendor"];
    let words = |error: volee_git::GitError| error.to_string();
    let tracked = git.project_files(folder, false).map_err(words)?;
    let mut files: BTreeSet<String> = tracked.into_iter().collect();
    if folder != repo {
        let new = git.project_files(folder, true).map_err(words)?;
        let names = volee_prepare::SETTINGS.map(|name| format!(":(icase){name}"));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let ignored = git.untracked(folder, &names).map_err(words)?;
        files.extend(new.into_iter().chain(ignored).filter(|name| {
            !name.split('/').any(|part| MADE.contains(&part))
                && !same_content(&repo.join(name), &folder.join(name))
        }));
    }
    Ok(files)
}

/// What a folder calls for and holds now, for the commands of `recipe` when the
/// person wrote them, else for those it calls for.
fn read_folder(
    git: &GitCli,
    repo: &Path,
    folder: &Path,
    recipe: Option<&Recipe>,
) -> Result<(Vec<String>, Seen), String> {
    let files = project_files(git, repo, folder)?;
    let guessed = volee_prepare::guess(folder);
    let commands = match recipe {
        Some(recipe) if recipe.written => &recipe.commands,
        _ => &guessed,
    };
    let seen = volee_prepare::read(folder, &files, commands).map_err(|error| error.to_string())?;
    Ok((guessed, seen))
}

/// The one of `recipes` that covers what a folder calls for and holds; else what
/// changed since the last one.
fn covering<'a>(
    recipes: &'a [Recipe],
    guessed: &[String],
    seen: &Seen,
) -> Result<&'a Recipe, Vec<String>> {
    let mut changed = Vec::new();
    for recipe in recipes.iter().rev() {
        let differs = recipe.changed(guessed, seen);
        if differs.is_empty() {
            return Ok(recipe);
        }
        if changed.is_empty() {
            changed = differs;
        }
    }
    Err(changed)
}

/// The names of the files that count: one name for those of many folders.
fn grouped(seen: &Seen) -> Vec<String> {
    let base = |file: &str| file.rsplit('/').next().unwrap_or(file).to_owned();
    let mut named: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for mark in &seen.settings {
        named.entry(base(&mark.file)).or_default().push(&mark.file);
    }
    named
        .into_iter()
        .flat_map(|(name, files)| {
            if files.len() > 3 {
                vec![format!("{name} ({} files)", files.len())]
            } else {
                files.into_iter().cloned().collect()
            }
        })
        .collect()
}

/// The scripts, as they are shown.
fn lines(seen: &Seen) -> Vec<ScriptLine> {
    let line = |script: &volee_prepare::Script| ScriptLine {
        file: script.file.clone(),
        name: script.name.clone(),
        command: script.command.clone(),
    };
    seen.scripts.iter().map(line).collect()
}

/// What the person reads before they choose.
fn proposal(
    git: &GitCli,
    repo: &Path,
    folder: &Path,
    kept: Option<&Kept>,
) -> Result<(Proposal, Vec<String>, Seen), String> {
    let recipes: &[Recipe] = match kept {
        Some(Kept::Yes(recipes)) => recipes,
        _ => &[],
    };
    let last = recipes.last();
    let (guessed, seen) = read_folder(git, repo, folder, last)?;
    let (choice, commands, copies) = match (kept, last) {
        (Some(Kept::Never), _) => (Choice::Never, guessed.clone(), Vec::new()),
        (_, None) => (Choice::Unasked, guessed.clone(), Vec::new()),
        (_, Some(last)) => {
            let commands = if last.written {
                last.commands.clone()
            } else {
                guessed.clone()
            };
            let choice = match covering(recipes, &guessed, &seen) {
                Ok(_) => Choice::Agreed,
                Err(changed) => Choice::Changed(changed),
            };
            (choice, commands, last.copies.clone())
        }
    };
    let with = volee_prepare::with_scripts(&commands);
    let install = Recipe {
        commands: with.clone().unwrap_or_else(|| vec!["npm ci".to_owned()]),
        written: true,
        ..Recipe::default()
    };
    let installs = read_folder(git, repo, folder, Some(&install))?.1;
    let read = serde_json::to_vec(&(&guessed, &seen, &with, &installs))
        .map_err(|error| error.to_string())?;
    let shown = Proposal {
        repo: repo.to_owned(),
        name: repo
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        guessed: guessed.clone(),
        quiet: volee_prepare::run_no_script(&commands),
        full: with.map(|commands| WithScripts {
            commands,
            scripts: lines(&installs),
            settings: grouped(&installs),
        }),
        installs: lines(&installs),
        commands,
        scripts: lines(&seen),
        settings: grouped(&seen),
        offered: git
            .local_settings(repo)
            .map_err(|error| error.to_string())?,
        copies,
        choice,
        token: volee_prepare::digest(&read),
    };
    Ok((shown, guessed, seen))
}

impl Preparations {
    /// The preparations kept in `database`. What a daemon that died left running
    /// is stopped, when it is surely the same process.
    pub(crate) fn open(database: &Path, minutes: u64) -> Result<Self, volee_store::StoreError> {
        let store = Store::open(database)?;
        let mut jobs = BTreeMap::new();
        for body in store.preparations()? {
            let Ok(mut job) = serde_json::from_str::<Job>(&body) else {
                continue;
            };
            if job.view.phase.goes_on() {
                if let Some(running) = job.running.take() {
                    end_left_behind(&running);
                }
                job.view.phase = Phase::Failed;
                job.view.why = Some(LEFT.to_owned());
                named_step(&mut job.view);
                job.view.since = now();
            }
            jobs.insert(job.view.launch.clone(), job);
        }
        Ok(Self {
            store: Mutex::new(store),
            jobs: Mutex::new(jobs),
            changed: watch::channel(0).0,
            busy: Mutex::new(0),
            turn: Condvar::new(),
            limit: Duration::from_secs(minutes.max(1) * 60),
        })
    }

    /// With only `view`, as it is.
    #[cfg(test)]
    pub(crate) fn holding(database: &Path, view: Preparation) -> Self {
        let all = Self::open(database, 1).unwrap();
        let launch = view.launch.clone();
        let job = Job {
            view,
            ..Job::default()
        };
        lock(&all.jobs).insert(launch, job);
        all
    }

    /// Grows each time a preparation moves.
    pub(crate) fn subscribe(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    /// Every preparation.
    pub(crate) fn views(&self) -> Vec<Preparation> {
        lock(&self.jobs)
            .values()
            .map(|job| job.view.clone())
            .collect()
    }

    fn view(&self, launch: &str) -> Option<Preparation> {
        lock(&self.jobs).get(launch).map(|job| job.view.clone())
    }

    fn kept(&self, repo: &Path) -> Result<Option<Kept>, String> {
        let body = lock(&self.store)
            .prepare_choice(&repo.to_string_lossy())
            .map_err(|error| error.to_string())?;
        // One that cannot be read is no agreement.
        Ok(body.and_then(|body| serde_json::from_str(&body).ok()))
    }

    /// Changes a job and keeps it. `run` is the one that writes: once another
    /// was started, the old one says nothing any more.
    fn write(&self, launch: &str, run: Option<u64>, change: impl FnOnce(&mut Job)) -> bool {
        let body = {
            let mut jobs = lock(&self.jobs);
            let Some(job) = jobs.get_mut(launch) else {
                return false;
            };
            if run.is_some_and(|run| run != job.run) {
                return false;
            }
            change(job);
            serde_json::to_string(job).ok()
        };
        if let Some(body) = body
            && let Err(error) = lock(&self.store).put_preparation(launch, &body, now())
        {
            tracing::warn!(%error, "cannot keep the state of a preparation");
        }
        self.changed.send_modify(|count| *count += 1);
        true
    }

    /// Forgets the preparations of the launches `over`: closed, or whose agent
    /// runs. One that goes on is stopped.
    pub(crate) fn forget(&self, over: impl Fn(&Preparation) -> bool) {
        let gone: Vec<String> = {
            let mut jobs = lock(&self.jobs);
            let gone = jobs
                .values()
                .filter(|job| over(&job.view))
                .map(|job| job.view.launch.clone())
                .collect::<Vec<_>>();
            for launch in &gone {
                if let Some(job) = jobs.remove(launch) {
                    job.stop.stop();
                }
            }
            gone
        };
        if gone.is_empty() {
            return;
        }
        self.turn.notify_all();
        for launch in &gone {
            if let Err(error) = lock(&self.store).drop_preparation(launch) {
                tracing::warn!(%error, "cannot forget a preparation");
            }
        }
        self.changed.send_modify(|count| *count += 1);
    }

    /// Stops all that runs and waits until it did, for the end of the daemon.
    pub(crate) fn shut_down(&self) {
        for job in lock(&self.jobs).values_mut() {
            job.cut = !job.stop.asked();
            job.stop.stop();
        }
        self.turn.notify_all();
        let until = Instant::now() + STOPPING;
        while *lock(&self.busy) > 0 && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Starts the preparation of a launch, or says that there is nothing to do.
    fn start(self: &Arc<Self>, place: Place, launch: &str) -> Result<Option<Preparation>, String> {
        let Some(Kept::Yes(recipes)) = self.kept(&place.repo)? else {
            self.forget(|view| view.launch == launch);
            return Ok(None);
        };
        if recipes.iter().all(Recipe::is_empty) || self.is_prepared(&place.folder) {
            self.forget(|view| view.launch == launch);
            return Ok(None);
        }
        let (run, stop) = {
            let mut jobs = lock(&self.jobs);
            let job = jobs.entry(launch.to_owned()).or_default();
            if job.view.phase.goes_on() && job.run > 0 {
                return Ok(Some(job.view.clone()));
            }
            job.run += 1;
            job.stop = Stop::default();
            job.cut = false;
            job.view = Preparation {
                launch: launch.to_owned(),
                repo: place.repo.clone(),
                folder: place.folder.clone(),
                phase: Phase::Queued,
                since: now(),
                ..Preparation::default()
            };
            (job.run, job.stop.clone())
        };
        self.write(launch, Some(run), |_| {});
        let (all, id) = (Arc::clone(self), launch.to_owned());
        thread::Builder::new()
            .name("volee-prepare".to_owned())
            .spawn(move || all.follow(&place, &recipes, &id, run, &stop))
            .map_err(|error| error.to_string())?;
        Ok(self.view(launch))
    }

    /// Its packages were removed: an agent launched there is prepared again.
    pub(crate) fn forget_folder(&self, folder: &Path) {
        if let Err(error) = lock(&self.store).drop_prepared(&folder.to_string_lossy()) {
            tracing::warn!(%error, "the folder is still noted as prepared");
        }
    }

    fn is_prepared(&self, folder: &Path) -> bool {
        identity(folder).is_some_and(|identity| {
            lock(&self.store)
                .is_prepared(&folder.to_string_lossy(), &identity)
                .unwrap_or(false)
        })
    }

    /// Waits for a turn; `false` when it was stopped meanwhile.
    fn take_turn(&self, stop: &Stop) -> bool {
        let mut busy = lock(&self.busy);
        while *busy >= AT_ONCE && !stop.asked() {
            busy = self
                .turn
                .wait_timeout(busy, Duration::from_millis(500))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        if stop.asked() {
            return false;
        }
        *busy += 1;
        true
    }

    /// One preparation, on its own thread.
    fn follow(&self, place: &Place, recipes: &[Recipe], launch: &str, run: u64, stop: &Stop) {
        let turn = self.take_turn(stop);
        let end = if turn {
            self.perform(place, recipes, launch, run, stop)
        } else {
            End::Cancelled
        };
        self.write(launch, Some(run), |job| {
            job.running = None;
            job.view.since = now();
            let (phase, why) = match end {
                End::Ready => (Phase::Ready, None),
                End::Asks(what) => (Phase::Asks, Some(what)),
                End::Failed(why) => (Phase::Failed, Some(why)),
                End::Cancelled if job.cut => (Phase::Failed, Some(LEFT.to_owned())),
                End::Cancelled => (Phase::Cancelled, Some("stopped by you".to_owned())),
            };
            job.view.phase = phase;
            job.view.why = why;
            named_step(&mut job.view);
        });
        // Last: a daemon that stops waits for this.
        if turn {
            *lock(&self.busy) -= 1;
            self.turn.notify_all();
        }
    }

    /// The agents whose worktree is ready and that nothing started: what waited
    /// to do it was killed. Their cards say it, and ask.
    pub(crate) fn not_shown(&self, now: i64) {
        let late: Vec<(String, u64)> = lock(&self.jobs)
            .values()
            .filter(|job| job.view.phase == Phase::Ready && now - job.view.since > SHOWS)
            .map(|job| (job.view.launch.clone(), job.run))
            .collect();
        for (launch, run) in late {
            self.write(&launch, Some(run), |job| {
                job.view.phase = Phase::Failed;
                STARTING.clone_into(&mut job.view.step);
                job.view.why = Some(
                    "nothing shows it after 2 minutes. Look at its terminal, if it has one, \
                     before you try again"
                        .to_owned(),
                );
                job.view.since = now;
            });
        }
    }

    fn step(&self, launch: &str, run: u64, step: &str) {
        self.write(launch, Some(run), |job| {
            job.view.phase = Phase::Running;
            step.clone_into(&mut job.view.step);
            job.view.since = now();
        });
    }

    fn perform(
        &self,
        place: &Place,
        recipes: &[Recipe],
        launch: &str,
        run: u64,
        stop: &Stop,
    ) -> End {
        let git = GitCli::new();
        if !place.folder.exists() {
            self.step(launch, run, "git worktree add");
            match make(&git, place) {
                Ok(made) => {
                    self.write(launch, Some(run), |job| job.made = Some(made));
                }
                Err(why) => return End::Failed(why),
            }
        }
        // Read from the folder itself, before anything runs in it, and again
        // before each command: the one before took a while.
        let agreed = |recipes: &[Recipe]| -> Result<Recipe, End> {
            let (guessed, seen) = read_folder(&git, &place.repo, &place.folder, recipes.last())
                .map_err(End::Failed)?;
            covering(recipes, &guessed, &seen)
                .cloned()
                .map_err(|changed| End::Asks(changed.join(", ")))
        };
        let recipe = match agreed(recipes) {
            Ok(recipe) => recipe,
            Err(end) => return end,
        };
        if !recipe.copies.is_empty() {
            self.step(launch, run, "copying local files");
            match git.carry(&place.repo, &place.folder, &recipe.copies) {
                Ok(done) => {
                    if let Some(why) = refusals(&done) {
                        return End::Failed(why);
                    }
                }
                Err(error) => return End::Failed(error.to_string()),
            }
        }
        let limits = Limits {
            until: Instant::now() + self.limit,
            words: format!("after {} minutes", self.limit.as_secs() / 60),
        };
        let env = volee_prepare::clean_environment(
            std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))),
        );
        for command in &recipe.commands {
            if let Err(end) = agreed(std::slice::from_ref(&recipe)) {
                return end;
            }
            self.step(launch, run, command);
            let (ended, printed) =
                volee_prepare::run(command, &place.folder, &env, &limits, stop, &mut |pid| {
                    let running = started(pid);
                    self.write(launch, Some(run), |job| job.running = running);
                });
            self.write(launch, Some(run), |job| {
                job.running = None;
                job.view.tail = last_lines(&printed);
            });
            match ended {
                Ended::Well => {}
                Ended::Failed(why) => return End::Failed(why),
                Ended::Stopped => return End::Cancelled,
            }
        }
        if stop.asked() {
            return End::Cancelled;
        }
        if let Some(identity) = identity(&place.folder)
            && let Err(error) =
                lock(&self.store).put_prepared(&place.folder.to_string_lossy(), &identity, now())
        {
            tracing::warn!(%error, "cannot note that a folder is prepared");
        }
        End::Ready
    }
}

/// How a preparation ends.
enum End {
    Ready,
    Asks(String),
    Failed(String),
    Cancelled,
}

/// Makes the worktree `claude -w` would make, so that it can be prepared
/// before Claude Code enters it.
fn make(git: &GitCli, place: &Place) -> Result<Made, String> {
    let words = |error: volee_git::GitError| error.to_string();
    let start = match &place.from {
        Some(branch) => branch.clone(),
        None => {
            git.mission_start(&place.repo, place.base.as_deref())
                .map_err(words)?
                .ok_or("volee does not know which branch the work starts from: set its base")?
                .1
        }
    };
    git.add_worktree(&place.repo, &place.folder, &place.branch, &start)
        .map_err(words)?;
    copy_included(git, &place.repo, &place.folder);
    let tip = git
        .branch_tip(&place.repo, &place.branch)
        .map_err(words)?
        .ok_or("the branch was not made")?;
    Ok(Made {
        branch: place.branch.clone(),
        tip,
    })
}

/// The files that were not copied, when that stops the preparation. One the
/// main checkout does not have, or that is there already, does not.
fn refusals(done: &[(String, Carried)]) -> Option<String> {
    let refused: Vec<String> = done
        .iter()
        .filter_map(|(name, what)| match what {
            Carried::Refused(why) => Some(format!("{name} is not copied: {why}")),
            _ => None,
        })
        .collect();
    (!refused.is_empty()).then(|| refused.join("; "))
}

fn last_lines(printed: &str) -> Vec<String> {
    let lines: Vec<&str> = printed
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .collect();
    lines[lines.len().saturating_sub(TAIL)..]
        .iter()
        .map(|line| line.chars().take(200).collect())
        .collect()
}

/// One that waited its turn has no step yet: what failed is named all the same.
fn named_step(view: &mut Preparation) {
    if view.step.is_empty() {
        "its preparation".clone_into(&mut view.step);
    }
}

/// The process as `ps` lists it, to know it again.
fn started(pid: u32) -> Option<Running> {
    let row = volee_mux::process::list(false)?
        .into_iter()
        .find(|row| row.pid == pid)?;
    Some(Running {
        pid,
        start: row.start,
    })
}

/// Stops what a daemon that died left running, only when the process that leads
/// the group still is the one it started.
fn end_left_behind(running: &Running) {
    if started(running.pid).as_ref() == Some(running) {
        tracing::info!(pid = running.pid, "stopping a preparation left behind");
        volee_prepare::end_group(running.pid);
    } else {
        tracing::info!(
            pid = running.pid,
            "a preparation was left behind, and its process is gone: nothing is stopped"
        );
    }
}

fn acted(ok: bool, message: impl Into<String>) -> Acted {
    Acted {
        ok,
        message: message.into(),
    }
}

fn preparations(shared: &Arc<Shared>) -> Result<Arc<Preparations>, DaemonError> {
    shared
        .preparations
        .get()
        .cloned()
        .ok_or_else(|| DaemonError::Unavailable("this daemon prepares no worktree".to_owned()))
}

fn base_of(shared: &Shared, repo: &Path) -> Option<String> {
    let repos = shared.settings.current_repos();
    volee_config::repo_at(&repos, repo)?.1.base.clone()
}

/// The main checkout of `dir`, and the folder to read: the worktree of `launch`
/// when it is there.
fn where_to_read(
    git: &GitCli,
    all: &Preparations,
    dir: &Path,
    launch: Option<&str>,
) -> Result<(PathBuf, PathBuf), String> {
    let repo = git
        .repo_info(dir)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{} is not in a git repository", dir.display()))?
        .main_checkout;
    let folder = launch
        .and_then(|launch| all.view(launch))
        .filter(|view| view.repo == repo && view.folder.is_dir())
        .map_or_else(|| repo.clone(), |view| view.folder);
    Ok((repo, folder))
}

/// `prepare.look`.
pub(crate) async fn look(
    shared: &Arc<Shared>,
    params: LookParams,
) -> Result<Proposal, DaemonError> {
    let all = preparations(shared)?;
    blocking(move || {
        let git = GitCli::new();
        let (repo, folder) = where_to_read(&git, &all, &params.repo, params.launch.as_deref())?;
        let kept = all.kept(&repo)?;
        proposal(&git, &repo, &folder, kept.as_ref()).map(|(shown, _, _)| shown)
    })
    .await?
    .map_err(DaemonError::InvalidParams)
}

/// `prepare.choose`: only the person, and only what they just read.
pub(crate) async fn choose(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: ChooseParams,
) -> Result<Acted, DaemonError> {
    let all = preparations(shared)?;
    let caller = crate::acts::caller_of(shared, peer, None).await.0;
    let what = "says what prepares a project, in volee or with `volee prepare` in a terminal of \
                theirs";
    if let Err(why) = crate::delegation::person_only(&caller, what) {
        return Ok(acted(false, why));
    }
    blocking(move || agree(&all, params))
        .await?
        .map_err(DaemonError::InvalidParams)
}

fn agree(all: &Preparations, params: ChooseParams) -> Result<Acted, String> {
    let git = GitCli::new();
    let (repo, folder) = where_to_read(&git, all, &params.repo, params.launch.as_deref())?;
    let before = all.kept(&repo)?;
    let (shown, guessed, _) = proposal(&git, &repo, &folder, before.as_ref())?;
    let kept = if params.never {
        Kept::Never
    } else {
        if shown.token != params.token {
            return Ok(acted(
                false,
                "nothing was kept: the project changed while you read. Look again",
            ));
        }
        let commands: Vec<String> = params
            .commands
            .iter()
            .map(|command| command.trim().to_owned())
            .filter(|command| !command.is_empty())
            .collect();
        for name in &params.copies {
            if let Some(why) = carry::refused(name) {
                return Ok(acted(false, format!("{name} is never copied: {why}")));
            }
        }
        let mut recipe = Recipe {
            written: commands != guessed,
            commands,
            copies: params.copies,
            seen: Seen::default(),
        };
        recipe.seen = read_folder(&git, &repo, &folder, Some(&recipe))?.1;
        // The same description, for another content: a branch does not take the
        // yes of another. A description the person changes replaces them all.
        let mut all = match before {
            Some(Kept::Yes(all)) if all.iter().all(|one| one.goes_with(&recipe)) => all,
            _ => Vec::new(),
        };
        all.retain(|one| *one != recipe);
        all.push(recipe);
        all.drain(..all.len().saturating_sub(YES));
        Kept::Yes(all)
    };
    let body = serde_json::to_string(&kept).map_err(|error| error.to_string())?;
    lock(&all.store)
        .put_prepare_choice(&repo.to_string_lossy(), &body, now())
        .map_err(|error| error.to_string())?;
    let said = match &kept {
        Kept::Never => format!("{} is never prepared.", shown.name),
        Kept::Yes(all) => match all.last().filter(|recipe| !recipe.is_empty()) {
            None => format!("Nothing prepares {}.", shown.name),
            Some(recipe) => format!(
                "Each new worktree of {} is prepared before its agent: {}.",
                shown.name,
                recipe
                    .commands
                    .iter()
                    .map(String::as_str)
                    .chain((!recipe.copies.is_empty()).then_some("local files copied"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        },
    };
    Ok(acted(true, said))
}

/// The open launch of that id, whoever asks: starting what the person agreed to
/// needs no more rights than launching.
async fn launch(shared: &Arc<Shared>, id: &str) -> Result<LaunchRecord, DaemonError> {
    crate::ui::known_launch(shared, id)
        .await
        .ok_or_else(|| DaemonError::InvalidParams("this launch is over".to_owned()))
}

/// `prepare.start`.
pub(crate) async fn start(
    shared: &Arc<Shared>,
    params: StartParams,
) -> Result<Option<Preparation>, DaemonError> {
    let all = preparations(shared)?;
    let record = launch(shared, &params.launch).await?;
    if params.without || record.kind != volee_proto::ui::Place::Worker {
        all.forget(|view| view.launch == record.id);
        return Ok(None);
    }
    let shared = Arc::clone(shared);
    blocking(move || {
        let git = GitCli::new();
        if matches!(git.repo_info(&record.cwd), Ok(None)) {
            return Ok(None);
        }
        let mut place = place_of(&git, &record, None)?;
        place.base = base_of(&shared, &place.repo);
        all.start(place, &record.id)
    })
    .await?
    .map_err(DaemonError::InvalidParams)
}

/// `prepare.state`. An error for a launch that is over: "nothing to wait for"
/// would start its agent.
pub(crate) async fn state(
    shared: &Arc<Shared>,
    params: LaunchRef,
) -> Result<Option<Preparation>, DaemonError> {
    let all = preparations(shared)?;
    let record = launch(shared, &params.launch).await?;
    Ok(all.view(&record.id))
}

/// `prepare.cancel`: by the person, or by who launched it.
pub(crate) async fn cancel(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: LaunchRef,
) -> Result<Acted, DaemonError> {
    let all = preparations(shared)?;
    let record = launch(shared, &params.launch).await?;
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, None).await;
    if let Err(why) = crate::delegation::may_forget(&snapshot, &caller, &record) {
        return Ok(acted(false, why));
    }
    let stopped = lock(&all.jobs)
        .get(&params.launch)
        .filter(|job| job.view.phase.goes_on())
        .map(|job| job.stop.stop())
        .is_some();
    all.turn.notify_all();
    Ok(if stopped {
        acted(
            true,
            format!("Stopping the preparation of {}.", record.name),
        )
    } else {
        acted(false, "nothing is being prepared for it")
    })
}

/// `prepare.unstarted`: the client could not start the agent.
pub(crate) async fn unstarted(
    shared: &Arc<Shared>,
    params: UnstartedParams,
) -> Result<Empty, DaemonError> {
    let all = preparations(shared)?;
    let record = launch(shared, &params.launch).await?;
    blocking(move || {
        lock(&all.jobs)
            .entry(record.id.clone())
            .or_insert_with(|| Job {
                view: Preparation {
                    launch: record.id.clone(),
                    ..Preparation::default()
                },
                ..Job::default()
            });
        all.write(&record.id, None, |job| {
            job.view.phase = Phase::Failed;
            STARTING.clone_into(&mut job.view.step);
            job.view.why = Some(params.why);
            job.view.since = now();
        });
    })
    .await?;
    Ok(Empty {})
}

/// `prepare.abandon`: the launch is given up. Its worktree goes only when volee
/// made it for this launch and nothing at all was done in it.
pub(crate) async fn abandon(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: LaunchRef,
) -> Result<Acted, DaemonError> {
    let all = preparations(shared)?;
    let record = launch(shared, &params.launch).await?;
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, None).await;
    if let Err(why) = crate::delegation::may_forget(&snapshot, &caller, &record) {
        return Ok(acted(false, why));
    }
    let job = lock(&all.jobs).get(&params.launch).cloned();
    let Some(mut job) = job else {
        return Ok(acted(false, "nothing is being prepared for it"));
    };
    if job.view.phase.goes_on() {
        return Ok(acted(false, "it still runs: stop it first"));
    }
    // Its client may have said too early that it did not start.
    let its = record.clone();
    match blocking(move || crate::missions::runs(&its)).await? {
        Ok(None) => {}
        Ok(Some(pid)) => {
            let why = format!("its agent runs (pid {pid}): look at its terminal, or end it first");
            return Ok(acted(false, why));
        }
        Err(why) => return Ok(acted(false, format!("{why}: try again in a moment"))),
    }
    if job.made.is_none() {
        let store = crate::ui::launch_store(shared)?;
        let launches = blocking(move || store.open())
            .await?
            .map_err(DaemonError::Unavailable)?;
        // The worktree of the mission that this launch opened (ADR 0061).
        if let Some(tree) = crate::missions::made_with(&record, &launches) {
            job.view.repo.clone_from(&tree.repo);
            job.view.folder.clone_from(&tree.folder);
            job.made = Some(Made {
                branch: tree.branch.clone(),
                tip: tree.start.clone(),
            });
        }
    }
    let machine = shared.programs;
    let copies = {
        let all = Arc::clone(&all);
        let repo = job.view.repo.clone();
        blocking(move || match all.kept(&repo) {
            Ok(Some(Kept::Yes(all))) => all.into_iter().flat_map(|one| one.copies).collect(),
            _ => Vec::new(),
        })
        .await?
    };
    crate::ui::close_record(
        shared,
        peer,
        volee_proto::records::CloseParams {
            id: params.launch.clone(),
        },
    )
    .await?;
    all.forget(|view| view.launch == params.launch);
    let name = record.name.clone();
    let said = blocking(move || {
        let what = match remove_unused(&job, &copies, machine) {
            Ok(()) => "its worktree was empty of work and is removed".to_owned(),
            Err(why) => format!("its worktree stays: {why}"),
        };
        acted(true, format!("{name} is given up; {what}."))
    })
    .await?;
    crate::missions::given_up(shared, record, Some(caller)).await?;
    Ok(said)
}

/// Removes the worktree a preparation made, when nothing in it is anybody's
/// work: no commit, no change, no file that a build or the copy did not make,
/// and no program in it.
fn remove_unused(
    job: &Job,
    copies: &[String],
    machine: volee_mux::programs::ReadMachine,
) -> Result<(), String> {
    let Some(made) = &job.made else {
        return Err("it was not made for this launch".to_owned());
    };
    let (git, view) = (GitCli::new(), &job.view);
    let words = |error: volee_git::GitError| error.to_string();
    if git.branch_tip(&view.repo, &made.branch).map_err(words)? != Some(made.tip.clone()) {
        return Err("its branch has moved".to_owned());
    }
    // Whoever works there may have left the branch, with commits of theirs.
    if git.current_branch(&view.folder).map_err(words)?.as_ref() != Some(&made.branch) {
        return Err("another branch, or none, is checked out in it".to_owned());
    }
    let found = volee_git::sensitive::inspect(&view.folder, None);
    if let Some(why) = found.unknown() {
        return Err(why);
    }
    if found.modified > 0 || found.untracked_total > 0 {
        return Err("it holds changes".to_owned());
    }
    let own = |path: &str| {
        copies.iter().any(|copy| copy == path)
            && same_content(&view.repo.join(path), &view.folder.join(path))
    };
    if let Some(other) = found.ignored.iter().find(|one| !own(&one.path)) {
        return Err(format!("it holds {}, which nothing else keeps", other.path));
    }
    if let Some(why) = volee_git::hidden(&view.folder) {
        return Err(why);
    }
    if let Some(why) = volee_mux::programs::why_occupied(&view.folder, machine) {
        return Err(why);
    }
    git.remove_worktree(&view.repo, &view.folder)
        .map_err(words)?;
    // At the very commit it was made at: it holds nothing of its own.
    if let Err(error) = git.delete_branch(&view.repo, &made.branch, &made.tip) {
        tracing::warn!(%error, "the branch of an abandoned launch stays");
    }
    Ok(())
}

fn same_content(one: &Path, other: &Path) -> bool {
    match (std::fs::read(one), std::fs::read(other)) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
