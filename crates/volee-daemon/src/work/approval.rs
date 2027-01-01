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

use volee_core::change::{Approval, Approved, ChangeTree};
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

/// Where the branch of `target`, at `tip`, is against `approval`. Nothing
/// when git cannot say: nothing false is then said of it, and the work waits.
fn against(git: &GitCli, target: &Target, approval: Approval, tip: &str) -> Option<Approved> {
    match git.commits_after(&target.cwd, &approval.commit, tip) {
        Ok(since) => Some(Approved { approval, since }),
        Err(error) => {
            tracing::debug!(%error, branch = %target.branch, "an approval could not be compared");
            None
        }
    }
}

/// What the person approved of the branch of `target`, and where the branch
/// is now against it. Nothing is written.
pub(crate) fn read(git: &GitCli, place: &Place, target: &Target) -> Option<Approved> {
    let (_, Found::Read(kept)) = place.find() else {
        return None;
    };
    let approval = kept.approval()?;
    against(git, target, approval, &target.tip()?)
}

/// Says in `tree` what was approved of its branch.
pub(crate) fn read_into(place: &Place, target: &Target, tree: &mut ChangeTree) {
    tree.approved = read(&GitCli::new(), place, target);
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
        agent.approved = target.and_then(|target| {
            let place = super::marks::place(shared, &target)?;
            read(&git, &place, &target)
        });
        agent.to_review = Some(ToReview::of(agent.approved.as_ref()));
    }
}

fn refused(why: impl Into<String>) -> Approving {
    Approving {
        ok: false,
        approved: None,
        note: Some(why.into()),
    }
}

/// The agent, its branch and where its reading is kept, for `caller`.
async fn asked(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    session: &str,
) -> Result<Result<(Target, Place), Approving>, DaemonError> {
    let caller = caller_of(shared, peer, None).await.0;
    if let Err(why) = may_approve(&caller) {
        return Ok(Err(refused(why)));
    }
    let agent = one_shown(&services(shared)?.agents, session).await?;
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
    let (target, place) = match asked(shared, peer, &params.session_id).await? {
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
    let (_, place) = match asked(shared, peer, &params.session_id).await? {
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
    let approval = Approval {
        commit: tip.to_owned(),
        at: Timestamp::from_millis(now),
        read: tree.counts.read,
        files: u32::try_from(to_read).unwrap_or(u32::MAX),
    };
    if let Err(why) = kept.approve(&approval) {
        return refused(why);
    }
    kept.base = Some(target.base.clone());
    if let Err(error) = place.write(&file, &mut kept, now) {
        return refused(format!("the approval could not be written: {error}"));
    }
    drop(writing);
    let approved = Approved {
        approval,
        since: Some(0),
    };
    // Counted with the paths that are in no commit of the change.
    let not_committed = tree.counts.edited;
    let mut said: Vec<String> = note.into_iter().collect();
    said.extend(approved.unread());
    match not_committed {
        0 => {}
        1 => said.push("1 file is edited and not committed: it is not in what you approved".into()),
        n => said.push(format!(
            "{n} files are edited and not committed: they are not in what you approved"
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
        read(&GitCli::new(), place, target)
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
            note.contains("1 file is edited and not committed"),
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
