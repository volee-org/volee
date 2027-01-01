//! `change.approve` and `change.approve_back`: the person ends their reading
//! with nothing to report (ADR 0089). volee keeps which commit they
//! approved, when, and how many files were read of how many at that moment:
//! files that were not read are said, and never refuse it.
//!
//! An approval is of one commit. While the branch is at that commit the work
//! no longer waits to be read; one more commit and it waits again, and says
//! why. Nothing is taken away by a commit: the approval stays, with how far
//! the branch went since, until the person approves again or takes it back.
//!
//! Only the person approves: it is their word on the work, as a read mark is
//! their reading. An agent is refused, and so is a caller volee cannot tell
//! from one. It is kept in the file of the branch ([`super::kept`]).

use std::sync::Arc;

use volee_core::change::{Approval, Approved, Beside, ChangeTree, NotCommitted};
use volee_core::time::Timestamp;
use volee_git::GitCli;
use volee_proto::change::{ApproveBackParams, ApproveParams, Approving, TreeParams};
use volee_proto::methods::AgentCard;
use volee_proto::ui::{ToReview, UiAgent};

use super::kept::{self, Found, Open, Place};
use crate::acts::{caller_of, one_shown, services};
use crate::delegation::{Caller, person_only};
use crate::error::DaemonError;
use crate::review::Target;
use crate::server::Shared;
use crate::support::blocking;

/// Whether `caller` may approve a work, or take that back: the person, and
/// nobody else.
pub(crate) fn may_approve(caller: &Caller) -> Result<(), String> {
    person_only(caller, "approves a work: it is their word on it")
}

/// Where the work of `target` is against `approval`. It always answers: what
/// git cannot say is a doubt that is said, never an approval that vanishes.
fn against(git: &GitCli, target: &Target, approval: Approval) -> Approved {
    let mut approved = Approved {
        approval,
        ..Approved::default()
    };
    let doubt = |error: &dyn std::fmt::Display| {
        tracing::debug!(%error, branch = %target.branch, "an approval could not be compared");
        Some("git did not answer".to_owned())
    };
    let commit = approved.approval.commit.clone();
    let Some(tip) = target.tip() else {
        // The branch is gone: merged then tidied, or the repository moved.
        match git.commits_after(&target.repo_root, &commit, &target.base) {
            Ok(Some(_)) => approved.landed = true,
            Ok(None) => {
                approved.doubt = Some(format!(
                    "the branch {} is gone, and {} does not hold that commit",
                    target.branch, target.base
                ));
            }
            Err(error) => {
                approved.doubt = Some(format!(
                    "the branch {} is gone, and git did not say whether {} holds that commit",
                    target.branch, target.base
                ));
                tracing::debug!(%error, branch = %target.branch, "an approval could not be compared");
            }
        }
        return approved;
    };
    match git.commits_after(&target.cwd, &commit, &tip) {
        Ok(since) => approved.since = since,
        Err(error) => {
            approved.doubt = doubt(&error);
            return approved;
        }
    }
    // What is edited beside the commits: the person approved with it as it
    // was, and it must still be that. A folder that is gone holds nothing
    // edited.
    if !target.cwd.is_dir() {
        return approved;
    }
    match now_beside(git, &target.cwd) {
        State::Kept(now) => {
            approved.uncommitted = u32::try_from(now.len()).unwrap_or(u32::MAX);
            if let Some(then) = &approved.approval.beside {
                approved.moved = moved(then, &now);
            }
        }
        // Too much to compare: it differs for sure from a state that was
        // kept, which is never that much.
        State::TooMuch(count, _) => {
            approved.uncommitted = count;
            if approved.approval.beside.is_some() {
                approved.moved = Some(format!("{} edited and not committed", files(count)));
            }
        }
        State::Unread(_) => approved.doubt = Some("git did not answer".to_owned()),
    }
    approved
}

/// The most files edited and not committed that an approval keeps.
const MOST_FILES: usize = 50;
/// The most these files may weigh together, in bytes, to be read.
const MOST_BYTES: u64 = 8 * 1024 * 1024;
/// How many of their names are said before the choice.
const NAMES: usize = 5;

/// What is edited and not committed in a worktree, now.
enum State {
    /// Each file with a name of its content: what an approval keeps.
    Kept(Vec<Beside>),
    /// That many files, too many or too heavy to keep, and why in words.
    TooMuch(u32, String),
    /// git did not say, or a file could not be read.
    Unread(String),
}

/// `1 file` or `3 files`.
fn files(count: u32) -> String {
    if count == 1 {
        "1 file".to_owned()
    } else {
        format!("{count} files")
    }
}

/// Reads what is edited and not committed in `cwd`: tracked files that
/// changed and untracked files git does not ignore, as `git status` shows
/// them. Nothing is written, and no content leaves this function: only the
/// name git gives it.
fn now_beside(git: &GitCli, cwd: &std::path::Path) -> State {
    let unread = |error: &dyn std::fmt::Display| {
        tracing::debug!(%error, "what is not committed could not be read");
        State::Unread("git did not say what is edited and not committed".to_owned())
    };
    let paths: Vec<String> = match git.uncommitted(cwd) {
        Ok(paths) => paths.into_iter().collect(),
        Err(error) => return unread(&error),
    };
    let count = u32::try_from(paths.len()).unwrap_or(u32::MAX);
    if paths.len() > MOST_FILES {
        let why = format!(
            "{} are edited and not committed, more than volee keeps ({MOST_FILES})",
            files(count)
        );
        return State::TooMuch(count, why);
    }
    match git.content_names(cwd, &paths, MOST_BYTES) {
        Ok(Some(names)) => State::Kept(
            paths
                .into_iter()
                .zip(names)
                .map(|(path, content)| Beside { path, content })
                .collect(),
        ),
        Ok(None) => State::TooMuch(
            count,
            "what is edited and not committed weighs more than volee reads (8 MiB)".to_owned(),
        ),
        Err(error) => unread(&error),
    }
}

/// How what is not committed `now` differs from what it was `then`, when the
/// work was approved: a content that changed, a file more, a file less.
/// `None` when it is the same.
fn moved(then: &[Beside], now: &[Beside]) -> Option<String> {
    let at = |all: &[Beside], path: &str| all.iter().find(|file| file.path == path).cloned();
    let changed: Vec<&str> = now
        .iter()
        .filter(|file| at(then, &file.path).is_some_and(|was| was.content != file.content))
        .map(|file| file.path.as_str())
        .collect();
    let more = now.iter().filter(|file| at(then, &file.path).is_none());
    let more = u32::try_from(more.count()).unwrap_or(u32::MAX);
    let fewer: Vec<&str> = then
        .iter()
        .filter(|file| at(now, &file.path).is_none())
        .map(|file| file.path.as_str())
        .collect();
    let named = |paths: &[&str]| match paths {
        [one] => (*one).to_owned(),
        [one, rest @ ..] => format!("{one} and {} more", rest.len()),
        [] => String::new(),
    };
    let mut why = Vec::new();
    if !changed.is_empty() {
        why.push(format!("{} changed since you approved", named(&changed)));
    }
    match more {
        0 => {}
        1 => why.push("1 more file edited and not committed".to_owned()),
        n => why.push(format!("{n} more files edited and not committed")),
    }
    match fewer.len() {
        0 => {}
        1 => why.push(format!("{} is no longer edited", named(&fewer))),
        _ => why.push(format!("{} are no longer edited", named(&fewer))),
    }
    (!why.is_empty()).then(|| why.join(", "))
}

/// What is edited and not committed where the work of `target` is, for the
/// person who is about to approve it: the first names, and whether the work
/// would leave To review.
fn not_committed(git: &GitCli, target: &Target) -> NotCommitted {
    if !target.cwd.is_dir() {
        return NotCommitted::default();
    }
    let stays = |why: &str| {
        Some(format!(
            "Approved now, this work stays in To review: {why}."
        ))
    };
    match now_beside(git, &target.cwd) {
        State::Kept(now) => {
            let mut names: Vec<String> = now.into_iter().map(|file| file.path).collect();
            let more = names.len().saturating_sub(NAMES);
            names.truncate(NAMES);
            NotCommitted {
                names,
                more: u32::try_from(more).unwrap_or(u32::MAX),
                stays: None,
            }
        }
        State::TooMuch(count, why) => NotCommitted {
            names: Vec::new(),
            more: count,
            stays: stays(&why),
        },
        State::Unread(why) => NotCommitted {
            names: Vec::new(),
            more: 0,
            stays: stays(&why),
        },
    }
}

/// What the person approved of the branch of `target`, and where the work is
/// now against it. Nothing is written. An error when what was kept cannot be
/// read: nobody can then say that nothing was approved.
pub(crate) fn read(
    git: &GitCli,
    place: &Place,
    target: &Target,
) -> Result<Option<Approved>, String> {
    match place.find() {
        (_, Found::Nothing) => Ok(None),
        (_, Found::Unreadable(why)) => Err(why),
        (_, Found::Read(kept)) => Ok(kept
            .approval()
            .map(|approval| against(git, target, approval))),
    }
}

/// Says in `tree` what was approved of its branch.
pub(crate) fn read_into(place: &Place, target: &Target, tree: &mut ChangeTree) {
    let git = GitCli::new();
    tree.approved = read(&git, place, target).unwrap_or_default();
    tree.not_committed = not_committed(&git, target);
}

/// Says on each agent whose work is finished whether it waits to be read,
/// and what was approved of its branch. Blocking: one small file per
/// finished work, and git only for a branch that has an approval.
pub(crate) fn said(shared: &Arc<Shared>, cards: &[AgentCard], agents: &mut [UiAgent]) {
    let git = GitCli::new();
    for agent in agents {
        agent.approved = None;
        agent.to_review = None;
        if !agent.finished {
            continue;
        }
        let target = cards
            .iter()
            .find(|card| card.session_id == agent.session_id)
            .and_then(Target::of);
        let read = target.and_then(|target| {
            let place = super::marks::place(shared, &target)?;
            Some(read(&git, &place, &target))
        });
        agent.to_review = Some(match read {
            Some(Err(why)) => ToReview::in_doubt(&why),
            Some(Ok(approved)) => {
                agent.approved = approved;
                ToReview::of(agent.approved.as_ref())
            }
            None => ToReview::of(None),
        });
    }
}

fn refused(why: impl Into<String>) -> Approving {
    Approving {
        ok: false,
        approved: None,
        note: Some(why.into()),
    }
}

/// Why a work that is not finished is not approved.
pub(crate) const STILL_AT_WORK: &str = "Not approved: this agent is still at work. What you \
                                        approve is a commit, and it is still moving";

/// Whether the work of `session` is finished, as the list shows it. In doubt
/// (an agent the list does not show) it is not.
fn is_finished(agents: &[UiAgent], session: &str) -> bool {
    (agents.iter())
        .find(|shown| shown.session_id == session)
        .is_some_and(|shown| shown.finished)
}

/// The agent, its branch and where its reading is kept, for `caller`. With
/// `finished`, only for a work that is finished: what is approved is a commit,
/// and the commit of an agent at work still moves. Taking an approval back
/// is always allowed.
async fn asked(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    session: &str,
    finished: bool,
) -> Result<Result<(Target, Place), Approving>, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, None).await;
    if let Err(why) = may_approve(&caller) {
        return Ok(Err(refused(why)));
    }
    let agent = one_shown(&services(shared)?.agents, session).await?;
    if finished && !is_finished(&snapshot.agents, &agent.session_id) {
        return Ok(Err(refused(STILL_AT_WORK)));
    }
    let Some(target) = Target::of(&agent) else {
        return Ok(Err(refused(
            "this agent has no branch with a known base: there is no change to approve",
        )));
    };
    let Some(place) = super::marks::place(shared, &target) else {
        return Ok(Err(refused(
            "volee has no state folder here (no database): an approval cannot be kept",
        )));
    };
    Ok(Ok((target, place)))
}

/// `change.approve`.
pub(crate) async fn approve(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: ApproveParams,
) -> Result<Approving, DaemonError> {
    let (target, place) = match asked(shared, peer, &params.session_id, true).await? {
        Ok(found) => found,
        Err(refused) => return Ok(refused),
    };
    let now = shared.now();
    let approving = blocking(move || approve_in(&place, &target, &params.tip, now)).await?;
    look_again(shared, &approving);
    Ok(approving)
}

/// `change.approve_back`.
pub(crate) async fn back(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: ApproveBackParams,
) -> Result<Approving, DaemonError> {
    let (_, place) = match asked(shared, peer, &params.session_id, false).await? {
        Ok(found) => found,
        Err(refused) => return Ok(refused),
    };
    let now = shared.now();
    let approving = blocking(move || back_in(&place, now)).await?;
    look_again(shared, &approving);
    Ok(approving)
}

/// The list of the agents says whether a work waits: it is built again.
fn look_again(shared: &Arc<Shared>, approving: &Approving) {
    if approving.ok
        && let Some(ui) = shared.ui.get()
    {
        ui.look_again();
    }
}

/// Keeps that the person approved `tip`, when the branch of `target` is
/// still there.
fn approve_in(place: &Place, target: &Target, tip: &str, now: i64) -> Approving {
    if !(40..=64).contains(&tip.len()) || !tip.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return refused(
            "`tip` must be the whole name of the commit you read, as the tree gives it",
        );
    }
    let Some(at) = target.tip() else {
        return refused(format!(
            "Not approved: the branch {} is not in {}",
            target.branch,
            target.cwd.display()
        ));
    };
    if at != tip {
        return refused(
            "Not approved, nothing changed: the branch moved since you read it, read it again",
        );
    }
    // What was read of it, counted at that very commit.
    let params = TreeParams {
        to: Some(tip.to_owned()),
        uncounted: true,
        ..TreeParams::default()
    };
    let mut tree = match super::change::read_tree(&GitCli::new(), target, &params) {
        Ok(tree) => tree,
        Err(error) => return refused(format!("Not approved: {error}")),
    };
    let writing = kept::writing();
    let Open {
        file,
        mut kept,
        note,
    } = match place.open(now) {
        Ok(open) => open,
        Err(why) => return refused(why),
    };
    super::marks::apply(&mut tree, &kept.marks());
    let to_read = tree
        .files
        .iter()
        .filter(|file| !file.group.folded())
        .count();
    // What is edited and not committed, as it is at this moment: the person
    // approves knowing it. What cannot be kept is not: the work then waits.
    let git = GitCli::new();
    let (beside, kept_not) = if target.cwd.is_dir() {
        match now_beside(&git, &target.cwd) {
            State::Kept(now) => (Some(now), None),
            State::TooMuch(_, why) | State::Unread(why) => (None, Some(why)),
        }
    } else {
        (Some(Vec::new()), None)
    };
    let approval = Approval {
        commit: tip.to_owned(),
        at: Timestamp::from_millis(now),
        read: tree.counts.read,
        files: u32::try_from(to_read).unwrap_or(u32::MAX),
        beside,
    };
    if let Err(why) = kept.approve(&approval) {
        return refused(why);
    }
    kept.base = Some(target.base.clone());
    if let Err(error) = place.write(&file, &mut kept, now) {
        return refused(format!("the approval could not be written: {error}"));
    }
    drop(writing);
    let not_committed = approval.beside.as_ref().map(Vec::len);
    let approved = Approved {
        approval,
        since: Some(0),
        uncommitted: not_committed.map_or(tree.counts.edited, |count| {
            u32::try_from(count).unwrap_or(u32::MAX)
        }),
        ..Approved::default()
    };
    let mut said: Vec<String> = note.into_iter().collect();
    said.extend(approved.unread());
    match (not_committed, kept_not) {
        (_, Some(why)) => said.push(format!(
            "This work stays in To review: {why}, so volee could not tell a later change"
        )),
        (Some(0) | None, None) => {}
        (Some(1), None) => said.push(
            "1 file is edited and not committed: approved as it is now, the work comes back if \
             it changes"
                .into(),
        ),
        (Some(n), None) => said.push(format!(
            "{n} files are edited and not committed: approved as they are now, the work comes \
             back if one changes"
        )),
    }
    Approving {
        ok: true,
        approved: Some(approved),
        note: (!said.is_empty()).then(|| said.join(". ")),
    }
}

/// Takes the approval of the branch back. Nothing is written when there was
/// none.
fn back_in(place: &Place, now: i64) -> Approving {
    let writing = kept::writing();
    if matches!(place.find(), (_, Found::Nothing)) {
        return refused("nothing was approved on this branch");
    }
    let Open {
        file,
        mut kept,
        note,
    } = match place.open(now) {
        Ok(open) => open,
        Err(why) => return refused(why),
    };
    if !kept.unapprove() {
        return Approving {
            ok: false,
            approved: None,
            note: Some(note.unwrap_or_else(|| "nothing was approved on this branch".to_owned())),
        };
    }
    if let Err(error) = place.write(&file, &mut kept, now) {
        return refused(format!("the approval could not be taken back: {error}"));
    }
    drop(writing);
    Approving {
        ok: true,
        approved: None,
        note,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use volee_proto::change::MarkParams;

    use crate::delegation::Doubt;

    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t.invalid"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// A repository where `feat/refunds` changes a file, adds one and
    /// changes a lock file.
    fn work() -> (tempfile::TempDir, Target) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        git(path, &["init", "-q", "-b", "main"]);
        std::fs::write(path.join("lib.rs"), "one\ntwo\n").unwrap();
        std::fs::write(path.join("Cargo.lock"), "a\n").unwrap();
        git(path, &["add", "-A"]);
        git(path, &["commit", "-q", "-m", "start"]);
        git(path, &["checkout", "-q", "-b", "feat/refunds"]);
        std::fs::write(path.join("lib.rs"), "one\n2\n").unwrap();
        std::fs::write(path.join("new.rs"), "new\n").unwrap();
        std::fs::write(path.join("Cargo.lock"), "b\n").unwrap();
        git(path, &["add", "-A"]);
        git(path, &["commit", "-q", "-m", "work"]);
        let target = Target {
            repo_name: "refunds-api".to_owned(),
            repo_root: path.to_owned(),
            cwd: path.to_owned(),
            branch: "feat/refunds".to_owned(),
            base: "main".to_owned(),
            guessed: false,
        };
        (dir, target)
    }

    fn now_at(place: &Place, target: &Target) -> Option<Approved> {
        read(&GitCli::new(), place, target).unwrap()
    }

    /// Approved at X, then a file is edited with no commit: the tip is still
    /// X and the worktree is not what was approved. It waits, and says why.
    #[test]
    fn a_file_edited_after_the_approval_and_not_committed_brings_the_work_back() {
        let (dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let tip = target.tip().unwrap();
        assert!(approve_in(&place, &target, &tip, 10).ok);
        assert!(now_at(&place, &target).unwrap().holds());

        std::fs::write(dir.path().join("lib.rs"), "one\nedited\n").unwrap();
        std::fs::write(dir.path().join("notes.rs"), "new\n").unwrap();
        let edited = now_at(&place, &target).unwrap();
        let short = &tip[..7];
        assert_eq!((edited.since, edited.uncommitted), (Some(0), 2));
        assert!(!edited.holds());
        assert_eq!(
            edited.says(),
            format!("approved at {short}, 2 files edited and not committed")
        );
        let review = ToReview::of(Some(&edited));
        assert!(review.waits);
        assert_eq!(
            review.why,
            Some("back in To review: 2 more files edited and not committed".to_owned())
        );
        // With a commit too, both are said.
        git(dir.path(), &["commit", "-q", "-am", "more"]);
        let both = ToReview::of(now_at(&place, &target).as_ref()).why.unwrap();
        assert_eq!(
            both,
            format!(
                "back in To review: 1 commit since you approved {short}, 1 more file edited and \
                 not committed"
            )
        );
    }

    /// The branch is gone. Merged: the approved commit is in the base, the
    /// work does not wait. Not merged: a doubt, which is said and waits.
    #[test]
    fn a_branch_that_is_gone_is_landed_or_a_doubt_and_never_silence() {
        let (dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let tip = target.tip().unwrap();
        assert!(approve_in(&place, &target, &tip, 10).ok);
        git(dir.path(), &["checkout", "-q", "main"]);
        git(
            dir.path(),
            &["merge", "-q", "--no-ff", "-m", "merge", "feat/refunds"],
        );
        git(dir.path(), &["branch", "-q", "-D", "feat/refunds"]);
        let landed = now_at(&place, &target).unwrap();
        assert!(landed.landed && landed.holds());
        assert!(landed.says().ends_with("which is in the base"));
        let review = ToReview::of(Some(&landed));
        assert!(!review.waits && review.why.is_some());

        // The same approval, and a base that never got the commit.
        git(dir.path(), &["reset", "-q", "--hard", "HEAD~1"]);
        let lost = now_at(&place, &target).unwrap();
        assert!(!lost.landed && !lost.holds());
        let review = ToReview::of(Some(&lost));
        assert!(review.waits);
        let why = review.why.unwrap();
        assert!(
            why.contains("volee cannot say where the branch is"),
            "{why}"
        );
        assert!(why.contains("the branch feat/refunds is gone"), "{why}");
    }

    /// What is approved is a commit: the work of an agent that is still at
    /// work, or that the list does not show, is not approved.
    #[test]
    fn only_finished_work_is_approved() {
        let agent = |session: &str, finished| UiAgent {
            session_id: session.to_owned(),
            finished,
            ..UiAgent::default()
        };
        let agents = [agent("s-done", true), agent("s-busy", false)];
        assert!(is_finished(&agents, "s-done"));
        assert!(!is_finished(&agents, "s-busy"));
        assert!(!is_finished(&agents, "s-unknown"), "in doubt it is not");
        assert!(STILL_AT_WORK.contains("still at work") && !STILL_AT_WORK.contains('\n'));
    }

    /// A mark and an approval written at the same time: both are kept, and
    /// the file is never left half written.
    #[test]
    fn two_writes_at_once_lose_nothing() {
        let (_dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let tip = target.tip().unwrap();
        let tree = super::super::change::read_tree(&GitCli::new(), &target, &TreeParams::default())
            .unwrap();
        let contents = |path: &str| {
            let file = tree.files.iter().find(|file| file.path == path).unwrap();
            file.contents()
        };
        std::thread::scope(|scope| {
            for round in 0..6 {
                let (place, target, tip) = (&place, &target, &tip);
                scope.spawn(move || assert!(approve_in(place, target, tip, 10 + round).ok));
                for path in ["lib.rs", "new.rs"] {
                    let mark = MarkParams {
                        session_id: "s".to_owned(),
                        path: path.to_owned(),
                        contents: contents(path),
                        read: true,
                    };
                    scope.spawn(move || {
                        assert!(super::super::marks::mark_in(place, target, &mark, 20 + round).ok);
                    });
                }
            }
        });
        let (_, Found::Read(kept)) = place.find() else {
            panic!("the file cannot be read after writes at once");
        };
        assert_eq!(kept.marks().len(), 2);
        assert_eq!(kept.approval().unwrap().commit, tip);
    }

    /// What was kept cannot be read: nobody says that nothing was approved.
    #[test]
    fn an_approval_that_cannot_be_read_is_a_doubt_that_waits() {
        let (_dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        assert!(approve_in(&place, &target, &target.tip().unwrap(), 10).ok);
        let folder = state.path().join("reviews");
        let file = std::fs::read_dir(&folder).unwrap().next().unwrap().unwrap();
        std::fs::write(file.path(), "{ not json").unwrap();
        let why = read(&GitCli::new(), &place, &target).unwrap_err();
        let review = ToReview::in_doubt(&why);
        assert!(review.waits);
        assert!(
            review
                .why
                .unwrap()
                .starts_with("volee cannot read what you approved of this branch"),
        );
        // Approving again never passes over it in silence: what was there is
        // said, whether it is kept aside or refused.
        let over = approve_in(&place, &target, &target.tip().unwrap(), 20);
        assert!(over.note.is_some(), "{over:?}");
    }

    #[test]
    fn only_the_person_approves() {
        assert_eq!(may_approve(&Caller::Person), Ok(()));
        let agent = may_approve(&Caller::Agent("worker".to_owned())).unwrap_err();
        assert!(agent.contains("only the person approves a work"), "{agent}");
        let unknown = may_approve(&Caller::Unknown(Doubt::Unread)).unwrap_err();
        assert!(unknown.contains("cannot tell who asks"), "{unknown}");
    }

    #[test]
    fn an_approval_is_of_one_commit_and_the_work_comes_back_when_the_branch_moves() {
        let (dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        assert_eq!(now_at(&place, &target), None);
        assert!(ToReview::of(None).waits);

        // One file of the two was read: said, and it does not refuse.
        let tip = target.tip().unwrap();
        let tree = super::super::change::read_tree(&GitCli::new(), &target, &TreeParams::default())
            .unwrap();
        let lib = tree
            .files
            .iter()
            .find(|file| file.path == "lib.rs")
            .unwrap();
        let mark = MarkParams {
            session_id: "s".to_owned(),
            path: "lib.rs".to_owned(),
            contents: lib.contents(),
            read: true,
        };
        assert!(super::super::marks::mark_in(&place, &target, &mark, 5).ok);
        let approving = approve_in(&place, &target, &tip, 10);
        assert!(approving.ok, "{:?}", approving.note);
        let approved = approving.approved.unwrap();
        assert_eq!(approved.approval.commit, tip);
        assert_eq!(approved.approval.at, Timestamp::from_millis(10));
        // The lock file is folded: it is not to read.
        assert_eq!((approved.approval.read, approved.approval.files), (1, 2));
        assert_eq!(approving.note.as_deref(), Some("1 of 2 files was not read"));

        // At its tip: it no longer waits.
        let short = &tip[..7];
        let at_tip = now_at(&place, &target).unwrap();
        assert_eq!(at_tip.says(), format!("approved at {short}"));
        let review = ToReview::of(Some(&at_tip));
        assert!(!review.waits);
        assert_eq!(review.why, Some(format!("approved at {short}")));

        // One more commit: it waits again, and says why.
        std::fs::write(dir.path().join("lib.rs"), "one\n3\n").unwrap();
        git(dir.path(), &["commit", "-q", "-am", "more"]);
        let moved = now_at(&place, &target).unwrap();
        assert_eq!(moved.says(), format!("approved at {short}, 1 commit since"));
        let review = ToReview::of(Some(&moved));
        assert!(review.waits);
        assert_eq!(
            review.why,
            Some(format!(
                "back in To review: 1 commit since you approved {short}"
            ))
        );

        // The tree of the change says the same.
        let mut tree =
            super::super::change::read_tree(&GitCli::new(), &target, &TreeParams::default())
                .unwrap();
        read_into(&place, &target, &mut tree);
        assert_eq!(tree.approved, Some(moved));

        // The tip the person read is no longer the tip: refused, as a merge is.
        let late = approve_in(&place, &target, &tip, 20);
        assert!(!late.ok);
        assert!(
            late.note
                .unwrap()
                .contains("the branch moved since you read it")
        );

        // Approved again at the new tip, then taken back.
        let again = approve_in(&place, &target, &target.tip().unwrap(), 30);
        assert!(again.ok);
        assert!(now_at(&place, &target).unwrap().holds());
        let back = back_in(&place, 40);
        assert!(back.ok && back.approved.is_none());
        assert_eq!(now_at(&place, &target), None);
        let twice = back_in(&place, 41);
        assert!(!twice.ok);
        assert_eq!(
            twice.note.as_deref(),
            Some("nothing was approved on this branch")
        );
    }

    #[test]
    fn a_history_written_again_is_said_and_the_work_waits() {
        let (dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let tip = target.tip().unwrap();
        assert!(approve_in(&place, &target, &tip, 10).ok);
        git(
            dir.path(),
            &["commit", "-q", "--amend", "-m", "work, said better"],
        );
        let moved = now_at(&place, &target).unwrap();
        assert_eq!(moved.since, None);
        assert!(moved.says().ends_with("which the branch no longer holds"));
        assert!(ToReview::of(Some(&moved)).waits);
    }

    #[test]
    fn what_is_asked_is_checked_and_nothing_is_written_when_it_is_refused() {
        let (_dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        for tip in ["HEAD", "", &"0".repeat(40)] {
            let approving = approve_in(&place, &target, tip, 10);
            assert!(!approving.ok && approving.note.is_some(), "{tip}");
        }
        assert!(!back_in(&place, 11).ok);
        assert!(!state.path().join(kept::FOLDER).exists());
    }

    /// The defect of use: a file the agent forgot to commit. The person who
    /// approves knowing it is obeyed, and the work comes back only when what
    /// is not committed is no longer what it was.
    #[test]
    fn a_work_approved_with_a_file_not_committed_leaves_and_comes_back_when_it_changes() {
        let (dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let tip = target.tip().unwrap();
        std::fs::write(dir.path().join("lib.rs"), "one\nforgotten\n").unwrap();
        // Said before the choice: its name, and that the work will leave.
        let mut tree = ChangeTree::default();
        read_into(&place, &target, &mut tree);
        assert_eq!(tree.not_committed.names, ["lib.rs"]);
        assert_eq!(
            (tree.not_committed.more, &tree.not_committed.stays),
            (0, &None)
        );

        let approving = approve_in(&place, &target, &tip, 10);
        assert!(approving.ok);
        let note = approving.note.unwrap();
        assert!(note.contains("approved as it is now"), "{note}");
        let approved = now_at(&place, &target).unwrap();
        assert!(approved.holds(), "{approved:?}");
        assert_eq!(approved.uncommitted, 1);
        assert!(!ToReview::of(Some(&approved)).waits, "it leaves To review");
        // Only the name git gives the content is kept, never the content.
        let (file, _) = place.find();
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(
            written.contains("lib.rs") && !written.contains("forgotten"),
            "{written}"
        );

        // The same file edited again: back, and it says which.
        std::fs::write(dir.path().join("lib.rs"), "one\nforgotten\nagain\n").unwrap();
        let again = now_at(&place, &target).unwrap();
        assert!(!again.holds());
        assert_eq!(
            ToReview::of(Some(&again)).why.as_deref(),
            Some("back in To review: lib.rs changed since you approved")
        );
        // As it was when it was approved: it holds again.
        std::fs::write(dir.path().join("lib.rs"), "one\nforgotten\n").unwrap();
        assert!(now_at(&place, &target).unwrap().holds());

        // A second file appears, untracked as git status shows it: back.
        std::fs::write(dir.path().join("notes.md"), "a note\n").unwrap();
        let second = now_at(&place, &target).unwrap();
        assert_eq!(
            ToReview::of(Some(&second)).why.as_deref(),
            Some("back in To review: 1 more file edited and not committed")
        );
        std::fs::remove_file(dir.path().join("notes.md")).unwrap();
        // A file git ignores does not count.
        std::fs::write(dir.path().join(".git/info/exclude"), "*.log\n").unwrap();
        std::fs::write(dir.path().join("run.log"), "noise\n").unwrap();
        assert!(now_at(&place, &target).unwrap().holds());

        // The edit is given up: it is no longer what was approved either.
        git(dir.path(), &["checkout", "-q", "--", "lib.rs"]);
        let gone = now_at(&place, &target).unwrap();
        assert_eq!(
            ToReview::of(Some(&gone)).why.as_deref(),
            Some("back in To review: lib.rs is no longer edited")
        );

        // The agent commits the file: the commit moved, as it always said.
        std::fs::write(dir.path().join("lib.rs"), "one\nforgotten\n").unwrap();
        git(dir.path(), &["commit", "-q", "-am", "the forgotten file"]);
        let committed = ToReview::of(now_at(&place, &target).as_ref()).why.unwrap();
        let short = &tip[..7];
        assert_eq!(
            committed,
            format!(
                "back in To review: 1 commit since you approved {short}, lib.rs is no longer \
                 edited"
            )
        );
    }

    /// What volee cannot keep is said before the choice, and the work stays.
    #[test]
    fn a_state_that_cannot_be_kept_is_said_beforehand_and_the_work_stays() {
        let (dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let tip = target.tip().unwrap();
        for at in 0..=MOST_FILES {
            std::fs::write(dir.path().join(format!("draft-{at}.txt")), "x\n").unwrap();
        }
        let mut tree = ChangeTree::default();
        read_into(&place, &target, &mut tree);
        let stays = tree.not_committed.stays.clone().unwrap();
        assert_eq!(
            stays,
            "Approved now, this work stays in To review: 51 files are edited and not committed, \
             more than volee keeps (50)."
        );
        assert_eq!(tree.not_committed.count(), 51);
        let approving = approve_in(&place, &target, &tip, 10);
        assert!(approving.ok);
        let note = approving.note.unwrap();
        assert!(note.contains("This work stays in To review"), "{note}");
        let approved = now_at(&place, &target).unwrap();
        assert!(!approved.holds());
        assert!(ToReview::of(Some(&approved)).waits);

        // A worktree git cannot read: a doubt, said beforehand too.
        let broken = Target {
            cwd: state.path().to_owned(),
            ..target.clone()
        };
        let said = not_committed(&GitCli::new(), &broken);
        assert!(
            said.stays.as_ref().unwrap().contains("git did not say"),
            "{said:?}"
        );
    }

    /// An approval written before volee kept that state still loads, and
    /// reads as it did: anything not committed makes the work wait.
    #[test]
    fn an_approval_of_before_still_loads_and_waits_on_any_file_not_committed() {
        let (dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let tip = target.tip().unwrap();
        assert!(approve_in(&place, &target, &tip, 10).ok);
        let (file, _) = place.find();
        let mut json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        json["approval"].as_object_mut().unwrap().remove("beside");
        std::fs::write(&file, serde_json::to_vec(&json).unwrap()).unwrap();
        let old = now_at(&place, &target).unwrap();
        assert!(old.approval.beside.is_none() && old.holds());
        std::fs::write(dir.path().join("lib.rs"), "one\nedited\n").unwrap();
        let short = &tip[..7];
        assert_eq!(
            ToReview::of(now_at(&place, &target).as_ref()).why,
            Some(format!(
                "back in To review: 1 file edited and not committed: not in what you approved \
                 ({short})"
            ))
        );
    }

    #[test]
    fn a_file_edited_and_not_committed_is_said() {
        let (dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        std::fs::write(dir.path().join("new.rs"), "edited\n").unwrap();
        let approving = approve_in(&place, &target, &target.tip().unwrap(), 10);
        assert!(approving.ok);
        let note = approving.note.unwrap();
        assert!(note.contains("2 of 2 files were not read"), "{note}");
        assert!(
            note.contains("1 file is edited and not committed: approved as it is now"),
            "{note}"
        );
    }

    /// A volee of 0.33.0 reads the file with an approval in it, and writes
    /// it back: its `Kept` has no such field, so it lands in what it keeps
    /// beside. The same holds here for what a newer volee adds.
    #[test]
    fn what_a_newer_volee_wrote_in_the_approval_is_kept() {
        let (_dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let tip = target.tip().unwrap();
        assert!(approve_in(&place, &target, &tip, 10).ok);
        let (file, _) = place.find();
        let mut json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        json["approval"]["later"] = serde_json::json!("kept");
        json["newer"] = serde_json::json!(7);
        std::fs::write(&file, serde_json::to_vec(&json).unwrap()).unwrap();

        assert!(approve_in(&place, &target, &tip, 20).ok);
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(json["approval"]["later"], "kept");
        assert_eq!(json["approval"]["at"], 20);
        assert_eq!(json["newer"], 7);
    }
}
