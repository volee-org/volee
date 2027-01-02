//! One branch per mission and per repository (ADR 0050): the daemon makes it
//! with the first worker, gives each worker its place, and moves the branch
//! forward when one delivers.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use volee_git::{AdvanceRefusal, Advanced, Git, GitCli};
use volee_proto::records::{LaunchRecord, MissionTree, NewBranch, Seat};
use volee_proto::roles::RoleSource;
use volee_proto::subject::Opened;
use volee_proto::trees::{DeliverParams, Delivered};
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_store::{NewJournalEntry, Store};

use crate::asides::{self, Aside};
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::missions;
use crate::missions::pending;
use crate::missions::subject::{self, Ask, Gate, Opens, Stopped};
use crate::server::Shared;
use crate::support::blocking;

/// Where Claude Code puts the worktrees it makes, and volee this one.
const WORKTREES: &str = ".claude/worktrees";

/// One place given or one delivery at a time.
pub(crate) static ONE: Mutex<()> = Mutex::new(());

fn now() -> i64 {
    crate::acts::now_ms()
}

/// The open launch of the coordinator of `mission`, when the mission has one
/// branch per repository.
pub(crate) fn mission<'a>(launches: &'a [LaunchRecord], name: &str) -> Option<&'a LaunchRecord> {
    launches.iter().rev().find(|record| {
        record.kind == Place::Mission
            && record.mission.as_deref() == Some(name)
            && record.trees.is_some()
    })
}

/// The worker that works in the worktree of the mission itself.
pub(crate) fn occupant<'a>(
    launches: &'a [LaunchRecord],
    mission_folder: &Path,
) -> Option<&'a LaunchRecord> {
    launches.iter().rev().find(|record| {
        record.done_at.is_none()
            && record.mission.is_some()
            && record
                .seat
                .as_ref()
                .is_some_and(|seat| !seat.own && seat.folder == mission_folder)
    })
}

/// The branches of the missions and the places on them, as the launches say:
/// what a branch started from is known, never guessed.
#[derive(Clone, Debug, Default)]
pub(crate) struct Bases {
    /// The branches of the missions, those of the closed ones too: what a close
    /// kept is judged by the same base.
    trees: Vec<(LaunchRecord, MissionTree)>,
    /// The open launches of the workers that have a place.
    workers: Vec<(LaunchRecord, Seat)>,
    /// The missions that are open.
    open: HashSet<String>,
}

/// How many branches of closed missions are followed, one made on the other.
const MISSIONS_DEEP: usize = 8;

/// What a branch is compared with, as the launches say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Known<'a> {
    pub(crate) base: Option<&'a str>,
    /// The branch it started from, when nothing has that name any more.
    pub(crate) gone: Option<&'a str>,
}

/// Whether `base` names a commit, here or on `origin`. Also when git does not
/// say: nothing is replaced on a doubt.
fn names_a_commit(repo: &Path, base: &str) -> bool {
    [
        format!("refs/remotes/origin/{base}"),
        format!("refs/heads/{base}"),
    ]
    .iter()
    .any(|name| {
        let name = format!("{name}^{{commit}}");
        let args = [
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &name,
        ];
        crate::acts::ask_git(repo, &args).is_none_or(|(code, _)| code != Some(1))
    })
}

impl Bases {
    pub(crate) fn read(store: &Store) -> Self {
        let parsed = |bodies: Vec<String>, with: &str| -> Vec<LaunchRecord> {
            bodies
                .iter()
                .filter(|body| body.contains(with))
                .filter_map(|body| serde_json::from_str(body).ok())
                .collect()
        };
        let open = store.open_launches().unwrap_or_default();
        Self {
            trees: parsed(store.all_launches().unwrap_or_default(), "\"trees\":[{")
                .into_iter()
                .flat_map(|record| {
                    let trees = record.trees.clone().unwrap_or_default();
                    trees.into_iter().map(move |tree| (record.clone(), tree))
                })
                .collect(),
            open: parsed(open.clone(), "\"trees\":[{")
                .into_iter()
                .map(|record| record.id)
                .collect(),
            workers: parsed(open, "\"seat\":")
                .into_iter()
                .filter_map(|record| record.seat.clone().map(|seat| (record, seat)))
                .collect(),
        }
    }

    /// The open mission whose branch `branch` of `repo` is.
    pub(crate) fn open_mission(&self, repo: &Path, branch: &str) -> Option<&LaunchRecord> {
        let mut trees = self.trees.iter().rev();
        trees
            .find(|(of, tree)| {
                tree.branch == branch && tree.repo == repo && self.open.contains(&of.id)
            })
            .map(|(record, _)| record)
    }

    /// What `branch` of `repo` is compared with: the base of a mission, or the
    /// branch of the mission for a worker that delivers into it.
    pub(crate) fn base_of(&self, repo: &Path, branch: Option<&str>) -> Option<&str> {
        let branch = branch?;
        if let Some((_, tree)) = self
            .trees
            .iter()
            .rev()
            .find(|(_, tree)| tree.branch == branch && tree.repo == repo)
        {
            return Some(&tree.base);
        }
        let delivers = |(record, seat): &&(LaunchRecord, Seat)| {
            seat.own
                && seat.mission_folder.starts_with(repo)
                && branch.strip_prefix("worktree-") == Some(record.name.as_str())
        };
        let own = self.workers.iter().rev().find(delivers);
        own.map(|(_, seat)| seat.branch.as_str())
    }

    /// The same, when that branch may be gone: closing a mission deletes its
    /// branch, and the workers it kept started there. What the mission itself
    /// was compared with then takes its place, and the name that is gone is
    /// said: work the mission never had proves nothing by itself elsewhere.
    pub(crate) fn still_there(&self, repo: &Path, branch: Option<&str>) -> Known<'_> {
        let mut known = Known {
            base: self.base_of(repo, branch),
            gone: None,
        };
        // A mission on the branch of another one, itself closed.
        for _ in 0..MISSIONS_DEEP {
            let Some(base) = known.base.filter(|base| !names_a_commit(repo, base)) else {
                break;
            };
            known.gone.get_or_insert(base);
            known.base = self.base_of(repo, Some(base)).filter(|next| *next != base);
        }
        known
    }

    /// The branches of the missions, with the launch that has each.
    pub(crate) fn trees(&self) -> impl Iterator<Item = (&LaunchRecord, &MissionTree)> {
        self.trees.iter().map(|(record, tree)| (record, tree))
    }

    /// The trees of the open missions whose work is shown on `session`.
    pub(crate) fn led_by(&self, session: &str) -> Vec<&MissionTree> {
        self.trees()
            .filter(|(record, tree)| self.shown_on(record, tree) == Some(session))
            .map(|(_, tree)| tree)
            .collect()
    }

    /// The session the work of a mission is shown on: its coordinator. Without
    /// one (ADR 0061), the agent in the worktree of the mission, else the last
    /// one it had there.
    pub(crate) fn shown_on<'a>(
        &'a self,
        record: &'a LaunchRecord,
        tree: &MissionTree,
    ) -> Option<&'a str> {
        if !record.no_session {
            return record.session_id.as_deref();
        }
        self.workers
            .iter()
            .filter(|(worker, seat)| {
                worker.mission == record.mission && seat.mission_folder == tree.folder
            })
            .max_by_key(|(worker, seat)| (worker.done_at.is_none(), !seat.own, seat.given_at))
            .and_then(|(worker, _)| worker.session_id.as_deref())
    }

    /// The workers that work, or may, on the branch of `tree`.
    pub(crate) fn on(&self, tree: &MissionTree) -> impl Iterator<Item = (&LaunchRecord, &Seat)> {
        self.workers
            .iter()
            .filter(|(record, seat)| record.done_at.is_none() && seat.mission_folder == tree.folder)
            .map(|(record, seat)| (record, seat))
    }

    /// The sessions that worked on the branches led by `session`, the released
    /// ones too: they ran the tests of the mission, not its coordinator.
    pub(crate) fn crew(&self, session: &str) -> Vec<String> {
        let crew = self.crew_of(session);
        crew.filter_map(|(record, _)| record.session_id.clone())
            .collect()
    }

    /// The sessions that worked on the branch of `tree`, the released ones too, and the
    /// folders they work in: one may go on there under another id.
    pub(crate) fn who_worked_on(&self, tree: &MissionTree) -> (Vec<String>, Vec<PathBuf>) {
        let its = self.workers.iter();
        let its = its.filter(|(_, seat)| seat.mission_folder == tree.folder);
        let its: Vec<_> = its.collect();
        let sessions = its
            .iter()
            .filter_map(|(record, _)| record.session_id.clone());
        let folders = its.iter().map(|(_, seat)| seat.folder.clone());
        (sessions.collect(), folders.collect())
    }

    fn crew_of(&self, session: &str) -> impl Iterator<Item = &(LaunchRecord, Seat)> {
        let led = self.led_by(session);
        self.workers
            .iter()
            .filter(move |(_, seat)| led.iter().any(|tree| tree.folder == seat.mission_folder))
    }

    /// The place given to `session`, by its last launch.
    pub(crate) fn seat_of(&self, session: &str) -> Option<&Seat> {
        let of =
            |(record, _): &&(LaunchRecord, Seat)| record.session_id.as_deref() == Some(session);
        self.workers.iter().rfind(of).map(|(_, seat)| seat)
    }

    /// Whether `session` is a worker of a mission with one branch: its work is
    /// shown with the mission, not on it.
    pub(crate) fn has_seat(&self, session: &str) -> bool {
        self.workers
            .iter()
            .any(|(record, _)| record.session_id.as_deref() == Some(session))
    }
}

/// What [`seat`] needs besides the launches.
struct Around<'a> {
    git: &'a GitCli,
    /// The base the person set for a repository.
    base: &'a dyn Fn(&Path) -> Option<String>,
    /// Whether an agent lives in a folder.
    lived_in: &'a dyn Fn(&Path) -> bool,
    /// Whether the agent of a launch may still come.
    under_way: &'a dyn Fn(&LaunchRecord) -> bool,
    /// Writes a branch on the open launch of that coordinator, or takes it off
    /// with `false`. Refuses when the mission was closed.
    note: &'a dyn Fn(&str, &MissionTree, bool) -> Result<(), String>,
}

/// Puts `tree` among the branches of a launch, or takes it off.
fn noted(record: &mut LaunchRecord, tree: &MissionTree, there: bool) {
    let trees = record.trees.get_or_insert_default();
    trees.retain(|old| old.repo != tree.repo);
    if there {
        trees.push(tree.clone());
    }
}

/// The branch of `mission` in `repo`, and its worktree, made when it has none yet:
/// for an agent that goes there with a folder of its own. Whether it was made now.
pub(crate) fn branch_of(
    store: &crate::ui::LaunchStore,
    config: &volee_config::Config,
    launches: &[LaunchRecord],
    mission: &LaunchRecord,
    repo: &Path,
) -> Result<(MissionTree, bool), String> {
    let mut trees = mission.trees.iter().flatten();
    let known = trees.find(|tree| tree.repo == repo);
    if let Some(tree) = known.filter(|tree| tree.made_at != 0) {
        if tree.folder.is_dir() {
            return Ok((tree.clone(), false));
        }
        return Err(format!(
            "the worktree of the mission {} is gone: {}",
            mission.name,
            tree.folder.display()
        ));
    }
    let around = Around {
        git: &GitCli::new(),
        base: &|repo| {
            let repos = config.current_repos();
            volee_config::repo_at(&repos, repo)?.1.base.clone()
        },
        // Nobody is given that folder.
        lived_in: &|_| false,
        under_way: &|_| true,
        note: &|id, tree, there| {
            let open = store.rewrite(id, |record| noted(record, tree, there))?;
            open.then_some(()).ok_or_else(|| CLOSED.to_owned())
        },
    };
    Ok((make(repo, mission, known, launches, &around)?, true))
}

/// Gives the worker of `record` its place, and makes the branch of its mission
/// when it is the first there: that branch is given too.
fn seat(
    record: LaunchRecord,
    launches: &[LaunchRecord],
    around: &Around<'_>,
) -> Result<(LaunchRecord, Option<MissionTree>), String> {
    let git = around.git;
    let of = record
        .mission
        .as_deref()
        .filter(|_| record.kind == Place::Worker);
    let Some(coordinator) = of.and_then(|name| mission(launches, name)) else {
        return Ok((record, None));
    };
    let repo = match git.repo_info(&record.cwd) {
        Ok(Some(info)) => info.main_checkout,
        // Work outside of git has no branch, and no place to be given.
        Ok(None) if coordinator.no_session => return Ok((record, None)),
        Ok(None) => {
            return Err(format!(
                "{} is not in a git repository",
                record.cwd.display()
            ));
        }
        Err(error) => return Err(error.to_string()),
    };
    let known = coordinator
        .trees
        .iter()
        .flatten()
        .find(|tree| tree.repo == repo);
    let made = known.filter(|tree| tree.made_at != 0);
    let tree = if let Some(tree) = made {
        if !tree.folder.is_dir() {
            let tip = git.branch_tip(&repo, &tree.branch);
            if tip.is_ok_and(|tip| tip.is_none()) {
                return Err(format!(
                    "the worktree of the mission is gone, and its branch {} too: close the \
                     mission {} and open another one",
                    tree.branch, coordinator.name
                ));
            }
            return Err(format!(
                "the worktree of the mission is gone: {}. To bring it back, in {}: git worktree \
                 prune, then git worktree add {0} {}",
                tree.folder.display(),
                repo.display(),
                tree.branch
            ));
        }
        tree.clone()
    } else {
        make(&repo, coordinator, known, launches, around)?
    };
    let free = made.is_none() || is_free(&tree, &record, launches, around);
    let seat = |folder: PathBuf, own: bool| Seat {
        branch: tree.branch.clone(),
        mission_folder: tree.folder.clone(),
        folder,
        own,
        given_at: now(),
    };
    let mut record = record;
    if free {
        record.branch = None;
        record.seat = Some(seat(tree.folder.clone(), false));
    } else {
        let folder = repo.join(WORKTREES).join(&record.name);
        let branch = format!("worktree-{}", record.name);
        nobody_makes(&folder, &record.id, launches, around)?;
        nothing_at(git, &repo, &folder, &branch)?;
        record.branch = Some(NewBranch {
            name: branch,
            absent_at: now(),
        });
        record.seat = Some(seat(folder, true));
    }
    let new = made.is_none().then_some(tree);
    Ok((record, new))
}

/// Whether the worktree of the mission waits for a worker: it is on the branch
/// of the mission, and nobody was given it, lives in it or left something in
/// it.
fn is_free(
    tree: &MissionTree,
    record: &LaunchRecord,
    launches: &[LaunchRecord],
    around: &Around<'_>,
) -> bool {
    // One that was handed over to another mission still works there (ADR 0085).
    let handed = launches.iter().any(|by| {
        let there = |seat: &Seat| seat.folder == tree.folder;
        by.id != record.id && by.handed.is_some() && by.seat.as_ref().is_some_and(there)
    });
    let held = handed || occupant(launches, &tree.folder).is_some_and(|by| by.id != record.id);
    let at_rest = || {
        on_branch(around.git, &tree.folder, &tree.branch).is_ok_and(|on| on)
            && around
                .git
                .under_way(&tree.folder)
                .is_ok_and(|what| what.is_none())
            && around
                .git
                .uncommitted(&tree.folder)
                .is_ok_and(|files| files.is_empty())
    };
    !held && !(around.lived_in)(&tree.folder) && at_rest()
}

/// Whether `folder` is on `branch`: what is committed there goes on it.
fn on_branch(git: &GitCli, folder: &Path, branch: &str) -> Result<bool, volee_git::GitError> {
    Ok(git.current_branch(folder)?.as_deref() == Some(branch))
}

/// Refuses a folder that the agent of another launch than `id` is about to make:
/// both would work in it. Two launches may have one name.
fn nobody_makes(
    folder: &Path,
    id: &str,
    launches: &[LaunchRecord],
    around: &Around<'_>,
) -> Result<(), String> {
    let mut others = launches.iter().filter(|other| {
        other.id != id
            && other
                .seat
                .as_ref()
                .is_some_and(|seat| seat.folder == folder)
            && (around.under_way)(other)
    });
    let Some(other) = others.next() else {
        return Ok(());
    };
    Err(format!(
        "an agent called {} is being launched in {}: choose another name",
        other.name,
        folder.display()
    ))
}

/// Refuses a branch or a folder that is there: nobody knows whose work it is.
fn nothing_at(git: &GitCli, repo: &Path, folder: &Path, branch: &str) -> Result<(), String> {
    let there = git
        .branch_tip(repo, branch)
        .map_err(|error| error.to_string())?;
    if there.is_some() {
        return Err(format!(
            "the branch {branch} is already in {}, and volee does not take it over: choose \
             another name",
            repo.display()
        ));
    }
    if folder.symlink_metadata().is_ok() {
        return Err(format!(
            "{} is already there, and volee does not take it over: choose another name",
            folder.display()
        ));
    }
    Ok(())
}

/// Makes the branch of the mission of `coordinator` in `repo`, and its
/// worktree. It is noted before it is made, so that a daemon that dies in
/// between leaves a branch the next one knows: `before` is that note.
fn make(
    repo: &Path,
    coordinator: &LaunchRecord,
    before: Option<&MissionTree>,
    launches: &[LaunchRecord],
    around: &Around<'_>,
) -> Result<MissionTree, String> {
    let (git, name) = (around.git, coordinator.name.as_str());
    let said = |error: volee_git::GitError| error.to_string();
    let made = |mut tree: MissionTree| {
        tree.made_at = now();
        let noted = (around.note)(&coordinator.id, &tree, true);
        if noted.as_ref().is_err_and(|why| why == CLOSED) {
            unmake(git, &tree);
        }
        noted.map(|()| tree)
    };
    let branch = format!("mission/{name}");
    let folder = repo.join(WORKTREES).join(name);
    nobody_makes(&folder, "", launches, around)?;
    still_listed(git, repo, &folder)?;
    if let Some(tree) = before
        && take_up(git, tree).map_err(said)?
    {
        return made(tree.clone());
    }
    nothing_at(git, repo, &folder, &branch)?;
    let unknown = || {
        format!(
            "volee does not know which branch of {} the work starts from: set its base in \
             config.lua",
            repo.display()
        )
    };
    let base = (around.base)(repo);
    let known = git.mission_start(repo, base.as_deref()).map_err(said)?;
    let (base, from) = match (known, base) {
        (Some(known), _) => known,
        (None, Some(_)) => return Err(unknown()),
        // Neither the person nor git names one: what is checked out, as Claude
        // Code does for a worktree of its own.
        (None, None) => {
            let branch = git.current_branch(repo).map_err(said)?;
            branch
                .map(|name| (name.clone(), name))
                .ok_or_else(unknown)?
        }
    };
    let start = git.commit_of(repo, &from).map_err(said)?;
    let tree = MissionTree {
        repo: repo.to_owned(),
        branch,
        folder,
        base,
        absent_at: now(),
        made_at: 0,
        used_at: None,
        start: start.ok_or_else(unknown)?,
    };
    (around.note)(&coordinator.id, &tree, true)?;
    if let Err(error) = git.add_worktree(repo, &tree.folder, &tree.branch, &tree.start) {
        // One it left half made stays noted, to be taken up.
        if git
            .branch_tip(repo, &tree.branch)
            .is_ok_and(|tip| tip.is_none())
        {
            (around.note)(&coordinator.id, &tree, false)?;
        }
        return Err(error.to_string());
    }
    made(tree)
}

/// Refuses a folder that was deleted by hand and that git still lists: git
/// makes no worktree there until the person has it forget the old one.
fn still_listed(git: &GitCli, repo: &Path, folder: &Path) -> Result<(), String> {
    if folder.symlink_metadata().is_ok() {
        return Ok(());
    }
    let listed = git.worktrees(repo).map_err(|error| error.to_string())?;
    if listed.iter().any(|worktree| worktree.path == folder) {
        return Err(format!(
            "{} was deleted, and git still lists it as a worktree. Run this, then launch \
             again: git -C {} worktree prune",
            folder.display(),
            repo.display()
        ));
    }
    Ok(())
}

/// Takes back the branch and the worktree this launch just made, for a mission
/// that was closed meanwhile: no agent was started there. git refuses one that
/// changed or moved, and it then stays, as one with a file nothing else keeps.
fn unmake(git: &GitCli, tree: &MissionTree) {
    if let Some(why) = crate::acts::would_lose(&tree.folder) {
        tracing::warn!(
            why,
            branch = tree.branch,
            "the worktree of a closed mission stays"
        );
        return;
    }
    let gone = git
        .remove_worktree(&tree.repo, &tree.folder)
        .and_then(|()| git.delete_branch(&tree.repo, &tree.branch, &tree.start));
    if let Err(error) = gone {
        tracing::warn!(%error, branch = tree.branch, "the branch of a closed mission stays");
    }
}

/// Takes back every branch of a mission whose only agent never came. `false`:
/// something is there that is nobody's to remove, and the mission stays.
pub(crate) fn take_back(mission: &LaunchRecord, machine: volee_mux::programs::ReadMachine) -> bool {
    let git = GitCli::new();
    let trees = || mission.trees.iter().flatten();
    let gone = |tree: &MissionTree| {
        git.branch_tip(&tree.repo, &tree.branch)
            .is_ok_and(|tip| tip.is_none())
            && tree.folder.symlink_metadata().is_err()
    };
    let untouched = |tree: &MissionTree| {
        let there = tree.folder.is_dir();
        git.branch_tip(&tree.repo, &tree.branch)
            .is_ok_and(|tip| tip.as_ref() == Some(&tree.start))
            && (!there
                || volee_mux::programs::why_occupied(&tree.folder, machine).is_none()
                    && on_branch(&git, &tree.folder, &tree.branch).is_ok_and(|on| on))
    };
    if !trees().all(|tree| gone(tree) || untouched(tree)) {
        return false;
    }
    for tree in trees().filter(|tree| !gone(tree)) {
        if tree.folder.is_dir() {
            unmake(&git, tree);
        } else if let Err(error) = git.delete_branch(&tree.repo, &tree.branch, &tree.start) {
            tracing::warn!(%error, branch = tree.branch, "the branch of a mission stays");
        }
    }
    trees().all(gone)
}

/// Takes up the branch noted as `tree`, which nobody saw made: only one that
/// is still where it started, with no worktree or its own, clean.
fn take_up(git: &GitCli, tree: &MissionTree) -> Result<bool, volee_git::GitError> {
    if git.branch_tip(&tree.repo, &tree.branch)?.as_ref() != Some(&tree.start) {
        return Ok(false);
    }
    if tree.folder.symlink_metadata().is_err() {
        git.check_out_worktree(&tree.repo, &tree.folder, &tree.branch)?;
        return Ok(true);
    }
    Ok(on_branch(git, &tree.folder, &tree.branch)?
        && git.under_way(&tree.folder)?.is_none()
        && git.uncommitted(&tree.folder)?.is_empty())
}

const CLOSED: &str = "the mission was closed meanwhile";

/// Whether an agent lives in `folder`. The list can be late: one that was just
/// released is in it still, and its process is not.
fn lives_in(
    live: &[(PathBuf, String, Option<u32>)],
    folder: &Path,
    machine: volee_mux::programs::ReadMachine,
) -> bool {
    let mut there = live
        .iter()
        .filter(|(dir, ..)| crate::acts::same(dir, folder))
        .peekable();
    if there.peek().is_none() {
        return false;
    }
    let Ok(running) = machine() else { return true };
    let runs = |pid: u32| running.iter().any(|program| program.pid == pid);
    there.any(|(.., pid)| pid.is_none_or(runs))
}

/// `mission.seat`.
pub(crate) async fn give_seat(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    record: LaunchRecord,
) -> Result<LaunchRecord, DaemonError> {
    match give_place(shared, peer, record, None).await? {
        Opened::Alone { record, .. } => Ok(*record),
        stopped => {
            let stopped = Stopped {
                opened: stopped,
                noted: None,
            };
            Err(DaemonError::InvalidParams(stopped.in_words()))
        }
    }
}

/// What the lock gave a worker: its place, or why it opens nothing.
enum Placed {
    Given(Box<(LaunchRecord, Option<MissionTree>, Opens)>),
    Stopped(Box<Stopped>),
}

/// Gives a worker its place. One of no mission opens one, and is judged first,
/// with what its client says in `ask` (ADR 0093).
#[allow(clippy::too_many_lines)] // One place, given under one lock.
pub(crate) async fn give_place(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    mut record: LaunchRecord,
    ask: Option<Ask>,
) -> Result<Opened, DaemonError> {
    let (store, asked) = (crate::ui::launch_store(shared)?, record.clone());
    let known = blocking(move || missions::asked_again(&store, &asked)).await?;
    if let Some(known) = known.map_err(DaemonError::Unavailable)? {
        copy_into(shared, &known, None).await?;
        return Ok(Opened::Alone {
            record: Box::new(known.as_said()),
            said: Vec::new(),
        });
    }
    crate::ui::may_put_record(shared, peer, &record).await?;
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, None).await;
    // What only the daemon says.
    (record.trees, record.seat, record.done_at) = (None, None, None);
    (record.taken_by, record.left_by) = (None, None);
    crate::launches::not_said(&mut record);
    crate::launches::from_client(&mut record, caller == Caller::Person);
    let live = crate::acts::facts(shared).await?.live;
    let store = crate::ui::launch_store(shared)?;
    let preparations = missions::preparations(shared);
    let (config, machine) = (shared.settings.clone(), shared.programs);
    let practice = Arc::clone(&shared.practice);
    let post = missions::post_of(shared);
    let by = missions::asker(&snapshot, &caller);
    let placed = blocking(move || {
        // Git is read before the lock, and never under it.
        let opens = record.kind == Place::Worker && record.mission.is_none();
        let ground = if opens {
            let dirs = subject::dirs_of(&record, ask.as_ref());
            Some(subject::read(&store.open()?, &dirs))
        } else {
            None
        };
        let dirs = subject::dirs_of(&record, ask.as_ref());
        let around = missions::Around::read(&practice, &record, ask.as_ref(), &dirs);
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        if store.is_written(&record.id, peer)? {
            return Err("refused: this launch has its place already".to_owned());
        }
        if let Some(mission) = &record.mission {
            missions::not_closing(&store, mission)?;
        }
        let mut launches = store.open()?;
        let all = missions::Launches {
            store: &store,
            snapshot: &snapshot,
            preparations: &preparations,
        };
        let mut opens = Opens::default();
        // One a daemon that stopped opened for it already was judged then.
        let left = missions::opened_by(&record.id);
        if launches.iter().all(|l| l.id != left) {
            if ground.is_some() && missions::cleared_left(&all, &launches, &record.name, machine)? {
                launches = store.open()?;
            }
            let (judges, ask) = ((ground.as_ref(), &around), ask.as_ref());
            match missions::judged(&all, &launches, &caller, &mut record, judges, ask)? {
                Gate::Opens(more) => opens = more,
                Gate::Stops(stopped) => return Ok(Placed::Stopped(stopped)),
            }
        }
        // Who asked, when the person says yes to the launch of an agent.
        let waited = opens.yes.as_ref().map(|waited| waited.by.clone());
        // Read before the launch is given the number of a new action, and kept
        // only on a launch that never had a row.
        if !store.was_written(&record.id)? {
            let mut who = crate::launches::Who::of(&record, &snapshot, &caller, &launches);
            if let Some(waited) = waited.as_ref().filter(|by| !by.is_person()) {
                who.wrote = Some(waited.clone());
            }
            who.note(&mut record);
        }
        let opened = missions::opened(&all, &launches, &mut record, machine)?;
        if opened.is_some() {
            launches = store.open()?;
        }
        let given = (|| {
            let is_new = opened.is_some();
            let of = missions::joined(&snapshot, &caller, &launches, &mut record, is_new)?;
            let asked = record.action;
            let given = seat(
                record,
                &launches,
                &Around {
                    git: &GitCli::new(),
                    base: &|repo| {
                        let repos = config.current_repos();
                        volee_config::repo_at(&repos, repo)?.1.base.clone()
                    },
                    lived_in: &|folder| lives_in(&live, folder, machine),
                    // One nobody can say anything of may come.
                    under_way: &|launch| all.why(launch).map_or(true, |why| why.is_some()),
                    note: &|id, tree, there| {
                        let open = store.rewrite(id, |record| noted(record, tree, there))?;
                        open.then_some(()).ok_or_else(|| CLOSED.to_owned())
                    },
                },
            )?;
            let (mut given, made) = given;
            let (by, at) = (missions::asker(&snapshot, &caller), now());
            if let Some(of) = of {
                // Its number is known before it is written: nobody else adds one.
                let mut as_noted = of.clone();
                let id = missions::started(&mut as_noted, &given, by.clone(), at);
                given.action = Some(id);
                given.launched_for = missions::launched_for(&as_noted, id);
            }
            let begin = |record: &mut LaunchRecord| {
                let mut begun = given.clone();
                begun.action = asked;
                let id = missions::started(record, &begun, by, at);
                let mut actions = record.actions.iter_mut();
                if let (Some(waited), Some(action)) = (waited, actions.find(|a| a.id == id)) {
                    action.by = waited;
                }
            };
            if !store.join(&given, of.map(|record| record.id.as_str()), begin, peer)? {
                if let Some(tree) = made {
                    unmake(&GitCli::new(), &tree);
                }
                return Err(CLOSED.to_owned());
            }
            Ok((given, made))
        })();
        if let (Err(_), Some(id)) = (&given, &opened) {
            store.close(id)?;
        }
        let (given, made) = given?;
        let into = given.mission.as_deref();
        pending::opened(&store, post.as_deref(), &snapshot, &opens, into)?;
        Ok(Placed::Given(Box::new((given, made, opens))))
    })
    .await?
    .map_err(DaemonError::InvalidParams)?;
    let (given, made, opens) = match placed {
        Placed::Given(given) => *given,
        Placed::Stopped(stopped) => return Ok(stopped.say(shared, &by)),
    };
    crate::ui::launches_changed(shared);
    let said = opens.say(shared, given.mission.as_deref().unwrap_or_default(), &by);
    copy_into(shared, &given, made).await?;
    // Its client goes on with the session it chose, proven or not.
    Ok(Opened::Alone {
        record: Box::new(given.as_said()),
        said,
    })
}

/// Copies what `.worktreeinclude` names into the worktree of the mission, for
/// the worker that was just given it. The other places are given meanwhile. A
/// copy that was cut is completed for the next worker.
async fn copy_into(
    shared: &Arc<Shared>,
    given: &LaunchRecord,
    made: Option<MissionTree>,
) -> Result<(), DaemonError> {
    let Some(folder) = given.seat.as_ref().filter(|seat| !seat.own) else {
        return Ok(());
    };
    let (folder, cwd, id) = (folder.folder.clone(), given.cwd.clone(), given.id.clone());
    let of = given.mission.clone();
    let store = crate::ui::launch_store(shared)?;
    let open = blocking(move || {
        let git = GitCli::new();
        match git.repo_info(&cwd) {
            Ok(Some(info)) => {
                crate::prepare::copy_included(&git, &info.main_checkout, &folder);
            }
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, "cannot copy what .worktreeinclude names"),
        }
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open()?;
        let closed = of.is_none_or(|name| mission(&launches, &name).is_none());
        if let Some(tree) = made.filter(|_| closed) {
            unmake(&git, &tree);
        }
        Ok::<_, String>(launches.iter().any(|record| record.id == id))
    })
    .await?;
    if open.map_err(DaemonError::Unavailable)? {
        Ok(())
    } else {
        Err(DaemonError::InvalidParams(CLOSED.to_owned()))
    }
}

/// Notes that the workers whose own worktree was at `folder` are done: it was
/// removed, with nothing left in it to deliver.
pub(crate) async fn tidied(shared: &Arc<Shared>, folder: PathBuf) -> Result<(), DaemonError> {
    let Ok(store) = crate::ui::launch_store(shared) else {
        return Ok(());
    };
    blocking(move || {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let there = |record: &&LaunchRecord| {
            let own = record.seat.as_ref().filter(|seat| seat.own);
            record.done_at.is_none() && own.is_some_and(|seat| seat.folder == folder)
        };
        for record in store.open()?.iter().filter(there) {
            store.rewrite(&record.id, |record| record.done_at = Some(now()))?;
        }
        Ok::<_, String>(())
    })
    .await?
    .map_err(DaemonError::Unavailable)?;
    crate::ui::launches_changed(shared);
    Ok(())
}

/// Whether the person, or a lead, linked `agent` to what it is.
pub(crate) fn is_linked(agent: &UiAgent) -> bool {
    matches!(
        agent.role_source,
        Some(RoleSource::Linked | RoleSource::Proposed)
    )
}

/// The open launches and, after them, that of each agent launched for something
/// else and linked since as a worker of a mission: it counts as that worker,
/// with the place its worktree has there. `snapshot` has the roles as they are
/// recorded: what an agent says of itself links nothing. Each mission is as it is led
/// now ([`missions::led`]).
pub(crate) fn with_links(launches: Vec<LaunchRecord>, snapshot: &Snapshot) -> Vec<LaunchRecord> {
    let mut all = launches;
    for record in all.iter_mut().filter(|l| l.kind == Place::Mission) {
        *record = missions::led(record, snapshot);
    }
    let linked = snapshot
        .agents
        .iter()
        .filter(|agent| is_linked(agent) && agent.place == Place::Worker);
    for agent in linked.filter(|agent| agent.mission.is_some()) {
        let launch = all.iter().find(|record| {
            agent.launch.as_ref() == Some(&record.id)
                || record.session_id.as_ref() == Some(&agent.session_id)
        });
        let Some(launch) = launch.filter(|record| !is_as(record, agent)) else {
            continue;
        };
        let record = LaunchRecord {
            id: launch.id.clone(),
            kind: Place::Worker,
            name: launch.name.clone(),
            session_id: Some(agent.session_id.clone()),
            mission: agent.mission.clone(),
            parent: agent.parent.clone(),
            task: launch.task.clone(),
            cwd: launch.cwd.clone(),
            options: launch.options.clone(),
            done_at: launch.done_at,
            taken_by: launch.taken_by.clone(),
            starts_at: launch.starts_at,
            seat: seat_there(&all, agent),
            ..LaunchRecord::default()
        };
        all.push(record);
    }
    all
}

/// The start of the id of a launch volee did not make.
const BY_HAND: &str = "by-hand:";

/// Whether `record` stands for a session the person opened themselves.
pub(crate) fn is_by_hand(record: &LaunchRecord) -> bool {
    record.id.starts_with(BY_HAND)
}

/// The worker of a mission that `session` was linked to, when volee holds no
/// launch of it: the person opened it.
pub(crate) fn opened_by_hand<'a>(
    launches: &[LaunchRecord],
    snapshot: &'a Snapshot,
    session: &str,
) -> Option<&'a UiAgent> {
    let mut agents = snapshot.agents.iter();
    let agent = agents.find(|agent| agent.session_id == session)?;
    let by_volee = agent.launch.is_some()
        || launches
            .iter()
            .any(|record| record.session_id.as_deref() == Some(session));
    let works = is_linked(agent) && agent.place == Place::Worker && agent.mission.is_some();
    (works && !by_volee).then_some(agent)
}

/// [`with_links`], and `session` too when the person opened it and linked it:
/// it delivers and says what it did as any worker. Only for what the session
/// itself says: volee gives it no work, and does not end it.
pub(crate) fn with_caller(
    launches: Vec<LaunchRecord>,
    snapshot: &Snapshot,
    session: &str,
) -> Vec<LaunchRecord> {
    let mut all = with_links(launches, snapshot);
    if let Some(agent) = opened_by_hand(&all, snapshot, session) {
        let record = LaunchRecord {
            id: format!("{BY_HAND}{session}"),
            kind: Place::Worker,
            name: volee_proto::mission::display_name(agent),
            session_id: Some(session.to_owned()),
            mission: agent.mission.clone(),
            parent: agent.parent.clone(),
            cwd: agent.cwd.clone(),
            seat: seat_there(&all, agent),
            ..LaunchRecord::default()
        };
        all.push(record);
    }
    all
}

/// Whether `record` is a launch for what `agent` is now.
fn is_as(record: &LaunchRecord, agent: &UiAgent) -> bool {
    record.kind == agent.place && record.mission == agent.mission
}

/// The place `agent` has in the mission it was linked to, from the worktree it
/// works in: one of its own, in a repository where the mission has a branch.
/// The main checkout is nobody's: what is there is not its work.
fn seat_there(launches: &[LaunchRecord], agent: &UiAgent) -> Option<Seat> {
    if agent.place_guessed {
        return None;
    }
    let folder = crate::agents_view::git_root(agent.folder())?;
    if !folder.join(".git").is_file() {
        return None;
    }
    let shared = |top: &Path| {
        let (_, common) = crate::agents_view::git_dirs(top)?;
        common.canonicalize().ok()
    };
    let repo = shared(&folder)?;
    let coordinator = mission(launches, agent.mission.as_deref()?)?;
    let mut trees = coordinator.trees.iter().flatten();
    let tree = trees.find(|tree| shared(&tree.repo).as_ref() == Some(&repo))?;
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    Some(Seat {
        branch: tree.branch.clone(),
        mission_folder: tree.folder.clone(),
        own: real(&folder) != real(&tree.folder),
        folder,
        given_at: 0,
    })
}

/// Whether `folder` is the worktree of a mission: no worker takes it along.
pub(crate) fn is_of_a_mission(launches: &[LaunchRecord], folder: &Path) -> bool {
    let mut trees = launches.iter().flat_map(|r| r.trees.iter().flatten());
    trees.any(|tree| tree.folder == folder)
}

/// The launch of the agent that calls, by its session or, for one whose
/// session was not noted yet, by what the view linked. Of an agent linked since
/// it was launched, only a launch for what it is now counts ([`with_links`]).
pub(crate) fn launch_of<'a>(
    launches: &'a [LaunchRecord],
    snapshot: &Snapshot,
    session: &str,
) -> Option<&'a LaunchRecord> {
    let mut agents = snapshot.agents.iter();
    let agent = agents.find(|agent| agent.session_id == session);
    let linked = agent.and_then(|agent| agent.launch.as_deref());
    let role = agent.filter(|agent| is_linked(agent));
    let is = |record: &&LaunchRecord| {
        (record.session_id.as_deref() == Some(session) || Some(record.id.as_str()) == linked)
            && role.is_none_or(|agent| is_as(record, agent))
    };
    // Another launch that names the session takes no place from it.
    let mut placed = launches.iter().rev().filter(|record| record.seat.is_some());
    placed.find(is).or_else(|| launches.iter().rev().find(is))
}

/// The launch `session` works by: [`launch_of`], when it is a worker's. One that was
/// linked since as the coordinator of its mission still does what it was launched for.
pub(crate) fn work_of<'a>(
    launches: &'a [LaunchRecord],
    snapshot: &Snapshot,
    session: &str,
) -> Option<&'a LaunchRecord> {
    let works = |record: &&LaunchRecord| record.kind == Place::Worker;
    let coordinates = || {
        let mut agents = snapshot.agents.iter();
        let agent = agents.find(|agent| agent.session_id == session)?;
        launches.iter().rev().filter(works).find(|record| {
            agent.place == Place::Mission
                && record.mission.is_some()
                && record.mission == agent.mission
                && record.session_id.as_deref() == Some(session)
        })
    };
    launch_of(launches, snapshot, session)
        .filter(works)
        .or_else(coordinates)
}

/// Why the coordinator of a mission does not deliver from a worktree of its own
/// (ADR 0050), though it was launched as the worker of `record`. What it left there has
/// a way out, which it is told.
fn delivers(record: &LaunchRecord, snapshot: &Snapshot, session: &str) -> Result<(), String> {
    let mut agents = snapshot.agents.iter();
    let coordinates = agents.find(|a| a.session_id == session && a.place == Place::Mission);
    let seat = record.seat.as_ref().filter(|seat| seat.own);
    let (Some(agent), Some(seat)) = (coordinates, seat) else {
        return Ok(());
    };
    let refused = "refused: only a worker of a mission delivers, and you coordinate this one";
    if crate::release::undelivered(&GitCli::new(), seat, false).is_ok() {
        return Err(refused.to_owned());
    }
    let who = missions::called(agent, &snapshot.agents);
    let mission = volee_mux::shell::quote(record.mission.as_deref().unwrap_or_default());
    Err(format!(
        "{refused}. What you did in your worktree is not all in {}. For that, the person, or the \
         lead above, makes you a worker again: `volee link {who} worker --mission {mission}`. \
         Commit, deliver, then they link you back: `volee link {who} mission {mission}`",
        seat.branch
    ))
}

/// A delivery that moved the branch.
struct Moved {
    message: String,
    tip: String,
    /// The session whose files moved, and what it reads.
    tell: Option<(String, String)>,
}

/// Moves the branch of the mission to the last commit of `record`'s worker.
fn deliver_from(
    git: &GitCli,
    record: &LaunchRecord,
    launches: &[LaunchRecord],
) -> Result<Moved, String> {
    let seat = record.seat.as_ref().filter(|_| record.mission.is_some());
    let seat = seat.ok_or(
        "refused: your mission has no branch of its own in this repository: your work stays on \
         your branch",
    )?;
    let branch = &seat.branch;
    // The branch volee made for this mission, whatever a launch says, and never
    // the one it is merged into.
    let made = record.mission.as_deref().and_then(|m| mission(launches, m));
    let made = made.into_iter().flat_map(|c| c.trees.iter().flatten());
    let mut made = made.filter(|tree| tree.folder == seat.mission_folder);
    if !made.any(|tree| tree.branch == *branch && tree.base != *branch) {
        return Err(format!(
            "refused: {branch} is not the branch of your mission, or the mission is closed"
        ));
    }
    let said = |error: &volee_git::GitError| format!("nothing was delivered: {error}");
    if !seat.own {
        if !on_branch(git, &seat.folder, branch).map_err(|e| said(&e))? {
            return Err(format!(
                "nothing was delivered: your worktree is not on {branch}, so what you commit \
                 there is not either. Bring your commits onto it (`git switch {branch}`, then \
                 `git cherry-pick` them)"
            ));
        }
        return Ok(Moved {
            message: format!(
                "You work in the worktree of the mission: your commits are on {branch} already"
            ),
            tip: String::new(),
            tell: None,
        });
    }
    let dirty = git.uncommitted(&seat.folder).map_err(|e| said(&e))?;
    if !dirty.is_empty() {
        return Err(format!(
            "nothing was delivered: not committed in your worktree: {}. Commit it, ignore it or \
             remove it, then deliver again",
            some(&dirty.into_iter().collect::<Vec<_>>())
        ));
    }
    let tip = git
        .head(&seat.folder)
        .map_err(|e| said(&e))?
        .ok_or("nothing was delivered: there is no commit")?;
    let first = occupant(launches, &seat.mission_folder);
    let who = first.map_or_else(|| "nobody volee knows".to_owned(), |r| r.name.clone());
    let done = git
        .advance(&seat.mission_folder, branch, &tip)
        .map_err(|why| match why {
            // Handed over from another mission (ADR 0085): its commits may be those
            // of a whole branch, which a rebase would write again.
            AdvanceRefusal::Behind if record.handed.is_some() => format!(
                "nothing was delivered: {branch} has commits you do not have. In your worktree, \
                 run `git merge {branch}` (never a rebase: you were handed over with commits \
                 that are not to be written again), settle the conflicts (with their author by \
                 message when needed), run the tests, then deliver again"
            ),
            AdvanceRefusal::Behind => format!(
                "nothing was delivered: {branch} has commits you do not have. In your worktree, \
                 run `git rebase {branch}`, settle the conflicts (with their author by message \
                 when needed), run the tests, then deliver again"
            ),
            AdvanceRefusal::Uncommitted(files) => format!(
                "nothing was delivered: {who} is changing {} in the worktree of the mission. \
                 Settle it with them by message; once they committed, `git rebase {branch}` and \
                 deliver again",
                some(&files)
            ),
            AdvanceRefusal::UnderWay(what) => format!(
                "nothing was delivered: {what} of {who} is under way in the worktree of the \
                 mission. Try again in a moment"
            ),
            why => format!("nothing was delivered: in the worktree of the mission, {why}"),
        })?;
    let Advanced::Moved { commits, files } = done else {
        return Ok(Moved {
            message: format!("{branch} has all your commits already"),
            tip,
            tell: None,
        });
    };
    let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let moved = format!(
        "{}, {}",
        count(commits as usize, "commit"),
        count(files.len(), "file")
    );
    let tell = first.and_then(|r| r.session_id.clone()).map(|session| {
        (
            session,
            format!(
                "{} delivered into {branch}, so the files of your worktree moved ({moved}: {}). \
                 Read again what you had read of them, and run again the tests that were running.",
                record.name,
                some(&files)
            ),
        )
    });
    Ok(Moved {
        message: format!("{}{moved}", delivered_into(branch)),
        tip,
        tell,
    })
}

fn delivered_into(branch: &str) -> String {
    format!("Delivered into {branch}: ")
}

/// How many commits an entry of the journal says that `name` delivered into
/// `branch`: `cart-api: Delivered into mission/cart: 3 commits, 5 files`. None
/// for another agent, and when all was there already.
pub(crate) fn commits_said(entry: &str, name: &str, branch: &str) -> Option<u32> {
    let said = entry.strip_prefix(name)?.strip_prefix(": ")?;
    let said = said.strip_prefix(&delivered_into(branch))?;
    said.split(' ').next()?.parse().ok()
}

/// The first names of a list.
fn some(files: &[String]) -> String {
    const SHOWN: usize = 8;
    let mut said = files
        .iter()
        .take(SHOWN)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if files.len() > SHOWN {
        let _ = write!(said, " and {} more", files.len() - SHOWN);
    }
    said
}

/// The file of the words for the workers, beside `roles.json`.
pub(crate) fn asides_file(shared: &Shared) -> Option<PathBuf> {
    let notices = shared.services.get()?.notices_file.as_ref()?;
    Some(notices.with_file_name(asides::FILE))
}

/// `mission.deliver`.
pub(crate) async fn deliver(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: DeliverParams,
) -> Result<Delivered, DaemonError> {
    let refused = |message: String| Ok(Delivered { ok: false, message });
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, params.by).await;
    let Caller::Agent(session) = caller else {
        return refused(
            "refused: only a worker of a mission delivers, from its own session".to_owned(),
        );
    };
    let store = crate::ui::launch_store(shared)?;
    let done = blocking(move || {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = with_caller(store.open()?, &snapshot, &session);
        let record = work_of(&launches, &snapshot, &session)
            .filter(|record| record.mission.is_some())
            .ok_or("refused: only a worker of a mission delivers")?;
        delivers(record, &snapshot, &session)?;
        let moved = deliver_from(&GitCli::new(), record, &launches)?;
        Ok::<_, String>((record.clone(), moved))
    })
    .await?;
    let (record, moved) = match done {
        Ok(done) => done,
        Err(why) => return refused(why),
    };
    // What the mission has now is not left to the next reading of a slow repository.
    if let (Some(agents), Some(seat)) = (&shared.agents, &record.seat)
        && !moved.tip.is_empty()
    {
        agents.hasten(&seat.mission_folder);
    }
    if let (Some(path), Some((session, text))) = (asides_file(shared), moved.tell) {
        let at = now();
        blocking(move || {
            asides::put(
                &path,
                Aside {
                    session,
                    text,
                    at,
                    about: None,
                },
            );
        })
        .await?;
    }
    if let Some(actions) = shared.services.get().and_then(|s| s.actions.clone())
        && let Some(seat) = record.seat.filter(|_| !moved.tip.is_empty())
    {
        actions.note(&NewJournalEntry {
            at: now(),
            repo: &record.cwd.to_string_lossy(),
            branch: &seat.branch,
            tip: &moved.tip,
            kind: "deliver",
            ok: true,
            automatic: true,
            message: &format!("{}: {}", record.name, moved.message),
        });
    }
    Ok(Delivered {
        ok: true,
        message: moved.message,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn commit(dir: &Path, file: &str, text: &str) {
        fs::write(dir.join(file), text).unwrap();
        git(dir, &["add", "."]);
        git(dir, &["commit", "-qm", file]);
    }

    /// The open launches, as the daemon keeps them.
    struct World {
        _dir: tempfile::TempDir,
        repo: PathBuf,
        launches: Vec<LaunchRecord>,
        lived: Vec<PathBuf>,
        /// What happens while a place is given.
        event: Event,
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Event {
        None,
        /// The mission is closed before its branch is noted.
        Closed,
        /// It is closed while the branch is made.
        ClosedLate,
        /// The daemon dies right after the branch is noted, or made.
        DiesNoted,
        DiesMade,
    }

    impl World {
        fn new(trees: Option<Vec<MissionTree>>) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let repo = dir.path().canonicalize().unwrap().join("alpha");
            fs::create_dir_all(&repo).unwrap();
            git(&repo, &["init", "-q", "-b", "main"]);
            commit(&repo, "a.rs", "a\n");
            let coordinator = LaunchRecord {
                id: "c".to_owned(),
                kind: Place::Mission,
                name: "refunds".to_owned(),
                mission: Some("refunds".to_owned()),
                cwd: repo.clone(),
                trees,
                ..LaunchRecord::default()
            };
            Self {
                _dir: dir,
                repo,
                launches: vec![coordinator],
                lived: Vec::new(),
                event: Event::None,
            }
        }

        fn launch(&mut self, name: &str) -> Result<LaunchRecord, String> {
            let record = LaunchRecord {
                id: name.to_owned(),
                kind: Place::Worker,
                name: name.to_owned(),
                session_id: Some(format!("s-{name}")),
                mission: Some("refunds".to_owned()),
                cwd: self.repo.clone(),
                ..LaunchRecord::default()
            };
            let launches = std::cell::RefCell::new(self.launches.clone());
            let given = seat(
                record,
                &self.launches,
                &Around {
                    git: &GitCli::new(),
                    base: &|_| None,
                    lived_in: &|dir| self.lived.iter().any(|lived| lived == dir),
                    under_way: &|_| true,
                    note: &|id, tree, there| {
                        let dead = || Err("the daemon died".to_owned());
                        match self.event {
                            Event::Closed => return Err(CLOSED.to_owned()),
                            Event::ClosedLate if tree.made_at != 0 => {
                                return Err(CLOSED.to_owned());
                            }
                            Event::DiesMade if tree.made_at != 0 => return dead(),
                            _ => {}
                        }
                        let mut launches = launches.borrow_mut();
                        let record = launches.iter_mut().find(|r| r.id == id).unwrap();
                        noted(record, tree, there);
                        if self.event == Event::DiesNoted {
                            return dead();
                        }
                        Ok(())
                    },
                },
            );
            self.launches = launches.into_inner();
            let (record, _) = given?;
            self.launches.retain(|old| old.id != record.id);
            self.launches.push(record.clone());
            // What `claude -w` does for one with a worktree of its own.
            if let Some(seat) = record.seat.as_ref().filter(|seat| seat.own) {
                let folder = seat.folder.display().to_string();
                let branch = format!("worktree-{name}");
                git(
                    &self.repo,
                    &[
                        "worktree",
                        "add",
                        "-q",
                        "-b",
                        &branch,
                        &folder,
                        &seat.branch,
                    ],
                );
            }
            Ok(record)
        }

        fn deliver(&self, record: &LaunchRecord) -> Result<Moved, String> {
            deliver_from(&GitCli::new(), record, &self.launches)
        }
    }

    fn place(record: &LaunchRecord) -> Seat {
        record.seat.clone().unwrap()
    }

    #[test]
    fn a_mission_opened_before_keeps_a_branch_per_worker() {
        let mut world = World::new(None);
        let one = world.launch("cart").unwrap();
        assert_eq!(one.seat, None);
        assert!(!world.repo.join(WORKTREES).exists());
        assert!(world.deliver(&one).unwrap_err_text().contains("refused"));
    }

    #[test]
    fn the_first_works_on_the_branch_and_the_next_beside_it() {
        let mut world = World::new(Some(Vec::new()));
        let one = place(&world.launch("cart").unwrap());
        let folder = world.repo.join(".claude/worktrees/refunds");
        assert_eq!((one.own, &one.folder), (false, &folder));
        assert_eq!(
            git(&folder, &["branch", "--show-current"]),
            "mission/refunds"
        );
        let two = place(&world.launch("tests").unwrap());
        assert!(two.own);
        assert_eq!(two.folder, world.repo.join(".claude/worktrees/tests"));
        assert_eq!(two.mission_folder, folder);
        // One branch in the records, however many workers.
        let trees = mission(&world.launches, "refunds").unwrap().trees.clone();
        assert_eq!(trees.unwrap().len(), 1);
    }

    #[test]
    fn the_place_of_one_that_is_done_is_taken_unless_something_is_left_there() {
        let mut world = World::new(Some(Vec::new()));
        let folder = place(&world.launch("cart").unwrap()).folder;
        world.launches.last_mut().unwrap().done_at = Some(1);
        fs::write(folder.join("left.rs"), "").unwrap();
        assert!(place(&world.launch("two").unwrap()).own);
        fs::remove_file(folder.join("left.rs")).unwrap();
        world.lived.push(folder.clone());
        assert!(place(&world.launch("three").unwrap()).own);
        world.lived.clear();
        assert!(!place(&world.launch("four").unwrap()).own);
        assert!(place(&world.launch("five").unwrap()).own);
    }

    #[test]
    fn a_branch_or_a_folder_that_is_there_is_never_taken_over() {
        let mut world = World::new(Some(Vec::new()));
        git(&world.repo, &["branch", "mission/refunds"]);
        let why = world.launch("cart").unwrap_err();
        assert!(
            why.contains("the branch mission/refunds is already"),
            "{why}"
        );
        git(&world.repo, &["branch", "-D", "mission/refunds"]);
        fs::create_dir_all(world.repo.join(".claude/worktrees/refunds")).unwrap();
        let why = world.launch("cart").unwrap_err();
        assert!(why.contains("worktrees/refunds is already"), "{why}");
        assert_eq!(git(&world.repo, &["branch", "--list", "mission/*"]), "");
        // And for the second worker, whose worktree Claude Code makes.
        fs::remove_dir(world.repo.join(".claude/worktrees/refunds")).unwrap();
        world.launch("cart").unwrap();
        git(&world.repo, &["branch", "worktree-tests"]);
        assert!(world.launch("tests").is_err());
        assert!(world.launch("refunds").is_err(), "the mission's own folder");
    }

    #[test]
    fn a_delivery_moves_the_branch_and_tells_the_one_whose_files_moved() {
        let mut world = World::new(Some(Vec::new()));
        let one = world.launch("cart").unwrap();
        let two = world.launch("tests").unwrap();
        let (shared, own) = (place(&one).folder, place(&two).folder);
        assert!(world.deliver(&one).unwrap().message.contains("already"));

        fs::write(own.join("b.rs"), "b\n").unwrap();
        assert!(world.deliver(&two).unwrap_err_text().contains("b.rs"));
        commit(&own, "b.rs", "b\n");
        let moved = world.deliver(&two).unwrap();
        assert_eq!(
            moved.message,
            "Delivered into mission/refunds: 1 commit, 1 file"
        );
        let (session, text) = moved.tell.unwrap();
        assert_eq!(session, "s-cart");
        assert!(
            text.contains("tests delivered") && text.contains("b.rs"),
            "{text}"
        );
        assert!(shared.join("b.rs").exists());

        // The first commits: the second is behind.
        commit(&shared, "c.rs", "c\n");
        commit(&own, "d.rs", "d\n");
        let why = world.deliver(&two).unwrap_err_text();
        assert!(why.contains("git rebase mission/refunds"), "{why}");
        git(&own, &["rebase", "-q", "mission/refunds"]);
        // The first is changing the file that would come.
        fs::write(shared.join("d.rs"), "mine\n").unwrap();
        let why = world.deliver(&two).unwrap_err_text();
        assert!(why.contains("cart is changing d.rs"), "{why}");
        fs::remove_file(shared.join("d.rs")).unwrap();
        world.deliver(&two).unwrap();
        assert_eq!(git(&shared, &["status", "--porcelain"]), "");
    }

    #[test]
    fn a_branch_a_daemon_died_on_is_taken_up_only_where_it_started() {
        let folder = |world: &World| world.repo.join(".claude/worktrees/refunds");
        for died in [Event::DiesNoted, Event::DiesMade] {
            let mut world = World::new(Some(Vec::new()));
            world.event = died;
            assert!(world.launch("cart").is_err());
            world.event = Event::None;
            let place = place(&world.launch("tests").unwrap());
            assert_eq!((place.own, &place.folder), (false, &folder(&world)));
            let trees = world.launches[0].trees.clone().unwrap();
            assert_eq!(trees.len(), 1);
            assert!(trees[0].made_at > 0 && !trees[0].start.is_empty());
        }
        // The branch without its worktree.
        let mut world = World::new(Some(Vec::new()));
        world.event = Event::DiesMade;
        assert!(world.launch("cart").is_err());
        world.event = Event::None;
        let at = folder(&world);
        git(&world.repo, &["worktree", "remove", at.to_str().unwrap()]);
        assert!(!place(&world.launch("cart").unwrap()).own);
        // Somebody worked on it: it is not taken over.
        let mut world = World::new(Some(Vec::new()));
        world.event = Event::DiesMade;
        assert!(world.launch("cart").is_err());
        world.event = Event::None;
        commit(&folder(&world), "b.rs", "b\n");
        let why = world.launch("cart").unwrap_err();
        assert!(why.contains("mission/refunds is already"), "{why}");
    }

    #[test]
    fn the_journal_says_how_many_commits_who_delivered() {
        let entry = "cart-api: Delivered into mission/cart: 12 commits, 5 files";
        let said = |name, branch| commits_said(entry, name, branch);
        assert_eq!(said("cart-api", "mission/cart"), Some(12));
        assert_eq!(said("cart", "mission/cart"), None);
        assert_eq!(said("cart-api", "mission/car"), None);
        let nothing = "cart-api: mission/cart has all your commits already";
        assert_eq!(commits_said(nothing, "cart-api", "mission/cart"), None);
    }

    #[test]
    fn nothing_is_made_for_a_mission_closed_meanwhile() {
        for event in [Event::Closed, Event::ClosedLate] {
            let mut world = World::new(Some(Vec::new()));
            world.event = event;
            assert_eq!(world.launch("cart").unwrap_err(), CLOSED);
            assert_eq!(git(&world.repo, &["branch", "--list", "mission/*"]), "");
            assert!(!world.repo.join(WORKTREES).join("refunds").exists());
            let listed = git(&world.repo, &["worktree", "list"]);
            assert_eq!(listed.lines().count(), 1);
        }
    }

    /// The worktree of a mission closed meanwhile stays with what someone put in
    /// it, under the name of a build too.
    #[test]
    fn what_is_taken_back_keeps_a_folder_filled_by_hand() {
        let mut world = World::new(Some(Vec::new()));
        world.launch("cart").unwrap();
        let tree = world.launches[0].trees.as_ref().unwrap()[0].clone();
        fs::write(world.repo.join(".git/info/exclude"), "dist\n").unwrap();
        fs::create_dir(tree.folder.join("dist")).unwrap();
        fs::write(tree.folder.join("dist/notes.md"), "x").unwrap();
        unmake(&GitCli::new(), &tree);
        assert!(tree.folder.join("dist/notes.md").is_file());
        fs::remove_dir_all(tree.folder.join("dist")).unwrap();
        unmake(&GitCli::new(), &tree);
        assert!(!tree.folder.exists());
    }

    #[test]
    fn a_folder_deleted_by_hand_is_said_with_the_way_out() {
        for event in [Event::None, Event::DiesMade] {
            let mut world = World::new(Some(Vec::new()));
            world.event = event;
            let _ = world.launch("cart");
            world.event = Event::None;
            fs::remove_dir_all(world.repo.join(WORKTREES).join("refunds")).unwrap();
            let why = world.launch("tests").unwrap_err();
            assert!(why.contains("worktree prune"), "{why}");
            assert!(why.contains("refunds"), "{why}");
        }
    }

    #[test]
    fn a_worktree_that_left_the_branch_is_given_to_nobody_and_delivers_nothing() {
        for away in [
            &["checkout", "-q", "--detach"][..],
            &["checkout", "-qb", "aside"],
        ] {
            let mut world = World::new(Some(Vec::new()));
            let one = world.launch("cart").unwrap();
            git(&place(&one).folder, away);
            commit(&place(&one).folder, "work.rs", "work\n");
            let why = world.deliver(&one).unwrap_err_text();
            assert!(why.contains("not on mission/refunds"), "{why}");
            world.launches.last_mut().unwrap().done_at = Some(1);
            assert!(place(&world.launch("tests").unwrap()).own);
        }
    }

    #[test]
    fn nothing_is_delivered_into_the_base_whatever_the_launch_says() {
        let mut world = World::new(Some(Vec::new()));
        world.launch("cart").unwrap();
        let mut two = world.launch("tests").unwrap();
        let folder = place(&two).folder;
        commit(&folder, "b.rs", "b\n");
        let before = git(&world.repo, &["rev-parse", "main"]);
        two.seat = Some(Seat {
            branch: "main".to_owned(),
            mission_folder: world.repo.clone(),
            ..place(&two)
        });
        assert!(world.deliver(&two).unwrap_err_text().contains("refused"));
        assert_eq!(git(&world.repo, &["rev-parse", "main"]), before);
    }

    /// An agent launched for a mission of its own, in a worktree it made, and
    /// what volee shows of it once it was linked to `refunds`, or not.
    fn launched_alone(world: &mut World, link: Option<RoleSource>) -> (PathBuf, Snapshot) {
        let folder = world.repo.join(WORKTREES).join("prices");
        let path = folder.display().to_string();
        let made = ["worktree", "add", "-q", "-b", "prices", &path, "main"];
        git(&world.repo, &made);
        world.launches.push(LaunchRecord {
            id: "p".to_owned(),
            kind: Place::Mission,
            name: "prices".to_owned(),
            session_id: Some("s-prices".to_owned()),
            mission: Some("prices".to_owned()),
            cwd: world.repo.clone(),
            ..LaunchRecord::default()
        });
        let linked = link.is_some();
        let agent = UiAgent {
            session_id: "s-prices".to_owned(),
            launch: Some("p".to_owned()),
            place: if linked {
                Place::Worker
            } else {
                Place::Mission
            },
            mission: Some(if linked { "refunds" } else { "prices" }.to_owned()),
            role_source: link,
            cwd: folder.clone(),
            ..UiAgent::default()
        };
        let snapshot = Snapshot {
            agents: vec![agent],
            ..Snapshot::default()
        };
        (folder, snapshot)
    }

    #[test]
    fn one_linked_as_a_worker_delivers_as_that_worker() {
        for source in [RoleSource::Linked, RoleSource::Proposed] {
            let mut world = World::new(Some(Vec::new()));
            world.launch("cart").unwrap();
            let (folder, snapshot) = launched_alone(&mut world, Some(source));
            commit(&folder, "p.rs", "p\n");
            world.launches = with_links(world.launches.clone(), &snapshot);
            let record = launch_of(&world.launches, &snapshot, "s-prices").unwrap();
            assert_eq!(
                (record.id.as_str(), record.kind, record.mission.as_deref()),
                ("p", Place::Worker, Some("refunds"))
            );
            let seat = place(record);
            assert!(seat.own);
            assert_eq!(seat.branch, "mission/refunds");
            // Not delivered yet: it is not released.
            assert!(crate::release::undelivered(&GitCli::new(), &seat, false).is_err());
            let moved = world.deliver(record).unwrap();
            assert!(moved.message.contains("1 commit"), "{}", moved.message);
            assert!(seat.mission_folder.join("p.rs").exists());
            assert_eq!(
                crate::release::undelivered(&GitCli::new(), &seat, false),
                Ok(())
            );
        }
    }

    /// The person opened it in a worktree of theirs, and linked it.
    #[test]
    fn one_opened_by_hand_and_linked_delivers_and_is_the_persons_to_end() {
        let mut world = World::new(Some(Vec::new()));
        world.launch("cart").unwrap();
        let (folder, mut snapshot) = launched_alone(&mut world, Some(RoleSource::Linked));
        world.launches.retain(|record| record.id != "p");
        snapshot.agents[0].launch = None;
        commit(&folder, "p.rs", "p\n");
        let all = |world: &World, snapshot: &Snapshot| {
            with_caller(world.launches.clone(), snapshot, "s-prices")
        };
        let launches = all(&world, &snapshot);
        let record = launch_of(&launches, &snapshot, "s-prices").unwrap();
        assert!(is_by_hand(record));
        let moved = deliver_from(&GitCli::new(), record, &launches).unwrap();
        assert!(moved.message.contains("1 commit"), "{}", moved.message);
        assert!(place(record).mission_folder.join("p.rs").exists());
        // Nobody else takes it for a worker volee has.
        assert_eq!(
            with_links(world.launches.clone(), &snapshot),
            world.launches
        );
        // What it says of itself links nothing.
        for source in [None, Some(RoleSource::Registry)] {
            snapshot.agents[0].role_source = source;
            assert_eq!(all(&world, &snapshot), world.launches);
        }
    }

    #[test]
    fn only_a_recorded_link_makes_a_worker() {
        // What it was launched for, as long as nobody linked it.
        let mut world = World::new(Some(Vec::new()));
        world.launch("cart").unwrap();
        let (_, snapshot) = launched_alone(&mut world, None);
        let launches = with_links(world.launches.clone(), &snapshot);
        assert_eq!(launches, world.launches);
        let record = launch_of(&launches, &snapshot, "s-prices").unwrap();
        assert_eq!(record.kind, Place::Mission);
        // Linked, it has no longer the rights of its launch, even where it has
        // no place: the main checkout is nobody's.
        let (_, mut snapshot) = {
            let mut world = World::new(Some(Vec::new()));
            launched_alone(&mut world, Some(RoleSource::Linked))
        };
        snapshot.agents[0].cwd = world.repo.clone();
        let launches = with_links(world.launches.clone(), &snapshot);
        let record = launch_of(&launches, &snapshot, "s-prices").unwrap();
        assert_eq!((record.kind, &record.seat), (Place::Worker, &None));
        assert!(world.deliver(record).unwrap_err_text().contains("refused"));
        // Linked where it was launched already: its launch says it all.
        let cart = world.launches[1].clone();
        snapshot.agents[0].session_id = "s-cart".to_owned();
        snapshot.agents[0].launch = Some(cart.id.clone());
        let launches = with_links(world.launches.clone(), &snapshot);
        assert_eq!(launches, world.launches);
        assert_eq!(launch_of(&launches, &snapshot, "s-cart"), Some(&cart));
    }

    trait Refused {
        fn unwrap_err_text(self) -> String;
    }

    impl Refused for Result<Moved, String> {
        fn unwrap_err_text(self) -> String {
            self.err().expect("refused")
        }
    }
}
