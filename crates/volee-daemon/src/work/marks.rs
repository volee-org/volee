//! `change.mark`: the person marks a file of a change read, or takes that
//! mark away (ADR 0086, point 4). A mark is the two contents that were
//! read: it holds while the file still has both, and falls by itself when
//! the agent commits something else, or edits the file without committing.
//!
//! Only the person marks: it is their reading, as a fix request is theirs.
//! An agent is refused, and so is a caller volee cannot tell from one.
//!
//! The marks live in the file of the branch ([`super::kept`]), not in the
//! database.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use volee_core::change::{ChangeTree, Contents, Mark};
use volee_core::time::Timestamp;
use volee_git::GitCli;
use volee_proto::change::{MARKS_NOT_READ, MarkParams, Marked, TreeParams};

use super::kept::{self, Found, Open, Place};
use crate::acts::{caller_of, one_shown, services};
use crate::delegation::{Caller, person_only};
use crate::error::DaemonError;
use crate::review::Target;
use crate::server::Shared;
use crate::support::blocking;

/// When the files of branches that are over are looked for next, in
/// milliseconds: once when the first mark is written, then once a day.
static NEXT_SWEEP: AtomicI64 = AtomicI64::new(0);

/// How long between two looks: a day, in milliseconds.
const SWEEP_EVERY: i64 = 24 * 60 * 60 * 1000;

/// The longest path a mark is kept for.
const MOST_PATH: usize = 4096;

/// Whether `caller` may mark a file read: the person, and nobody else.
pub(crate) fn may_mark(caller: &Caller) -> Result<(), String> {
    person_only(caller, "marks a file read: it is their reading")
}

/// Where the reading of the branch of `target` is kept: in volee's state,
/// which is the folder of its database. Nowhere without one.
pub(crate) fn place(shared: &Arc<Shared>, target: &Target) -> Option<Place> {
    let database = services(shared).ok()?.database?;
    Some(Place::of(
        database.parent()?,
        &target.repo_root,
        &target.branch,
    ))
}

/// Says in `tree` which files the person marked read, and counts them. A
/// file of marks that cannot be read is said in the notes of the tree and
/// left where it is: nothing is written here.
pub(crate) fn read_into(place: &Place, tree: &mut ChangeTree) {
    match place.find() {
        (_, Found::Nothing) => {}
        (_, Found::Read(kept)) => apply(tree, &kept.marks()),
        // The path first: a screen cuts the end of a long line.
        (file, Found::Unreadable(why)) => tree.notes.push(format!(
            "{MARKS_NOT_READ}{} (kept as it is; moved beside itself at your next mark): {why}",
            file.display()
        )),
    }
}

/// Sets `read` on the files whose mark holds, and the count of the tree:
/// the files read among those that are not folded.
pub(crate) fn apply(tree: &mut ChangeTree, marks: &[Mark]) {
    let by_path: HashMap<&str, &Mark> = marks
        .iter()
        .map(|mark| (mark.path.as_str(), mark))
        .collect();
    let mut read = 0_u32;
    for file in &mut tree.files {
        file.read = by_path
            .get(file.path.as_str())
            .is_some_and(|mark| mark.holds(file));
        if file.read && !file.group.folded() {
            read = read.saturating_add(1);
        }
    }
    tree.counts.read = read;
}

/// `change.mark`.
pub(crate) async fn mark(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: MarkParams,
) -> Result<Marked, DaemonError> {
    let caller = caller_of(shared, peer, None).await.0;
    if let Err(why) = may_mark(&caller) {
        return Ok(refused(why));
    }
    let agent = one_shown(&services(shared)?.agents, &params.session_id).await?;
    let Some(target) = Target::of(&agent) else {
        return Ok(refused(
            "this agent has no branch with a known base: there is no change to read",
        ));
    };
    let Some(place) = place(shared, &target) else {
        return Ok(refused(
            "volee has no state folder here (no database): a mark cannot be kept",
        ));
    };
    let now = shared.now();
    blocking(move || {
        let marked = mark_in(&place, &target, &params, now);
        if marked.ok {
            sweep_when_due(&place, now);
        }
        marked
    })
    .await
}

fn refused(why: impl Into<String>) -> Marked {
    Marked {
        ok: false,
        read: 0,
        note: Some(why.into()),
    }
}

/// An object name as git writes one.
fn object(name: Option<&str>) -> bool {
    name.is_none_or(|name| {
        (40..=64).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

/// Keeps the mark `params` asks for, or takes it away, and counts the files
/// of the change that are read now.
pub(super) fn mark_in(place: &Place, target: &Target, params: &MarkParams, now: i64) -> Marked {
    if params.path.is_empty() || params.path.len() > MOST_PATH {
        return refused("`path` is the path of a file of the change");
    }
    let Contents { old, new } = &params.contents;
    if !object(old.as_deref()) || !object(new.as_deref()) || (old.is_none() && new.is_none()) {
        return refused("`contents` are the two contents of the file, as the tree gives them");
    }
    let writing = kept::writing();
    let Open {
        file,
        mut kept,
        note,
    } = match place.open(now) {
        Ok(open) => open,
        Err(why) => return refused(why),
    };
    if params.read {
        let mark = Mark {
            path: params.path.clone(),
            contents: params.contents.clone(),
            at: Timestamp::from_millis(now),
        };
        if let Err(why) = kept.mark(&mark) {
            return refused(why);
        }
    } else {
        kept.unmark(&params.path);
    }
    kept.base = Some(target.base.clone());
    if let Err(error) = place.write(&file, &mut kept, now) {
        return refused(format!("the mark could not be written: {error}"));
    }
    drop(writing);
    Marked {
        ok: true,
        read: read_now(target, &kept.marks()),
        note,
    }
}

/// How many files of the change of `target` are read, with `marks`. Zero
/// when git cannot say: the tree, read next, says why.
fn read_now(target: &Target, marks: &[Mark]) -> u32 {
    let params = TreeParams {
        uncounted: true,
        ..TreeParams::default()
    };
    match super::change::read_tree(&GitCli::new(), target, &params) {
        Ok(mut tree) => {
            apply(&mut tree, marks);
            tree.counts.read
        }
        Err(error) => {
            tracing::debug!(%error, "the files read could not be counted");
            0
        }
    }
}

/// Looks, once a day at most, for the files of branches that are over.
fn sweep_when_due(place: &Place, now: i64) {
    let due = NEXT_SWEEP.load(Ordering::Relaxed);
    if now < due
        || NEXT_SWEEP
            .compare_exchange(
                due,
                now.saturating_add(SWEEP_EVERY),
                Ordering::Relaxed,
                Ordering::Relaxed,
            )
            .is_err()
    {
        return;
    }
    let writing = kept::writing();
    for file in kept::sweep(place.folder(), now, kept::proven_over) {
        tracing::info!(file = %file.display(), "the reading of a branch that is over was removed");
    }
    drop(writing);
}

/// The folder a test reads.
#[cfg(test)]
fn folder_of(state: &std::path::Path) -> std::path::PathBuf {
    state.join(kept::FOLDER)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use volee_core::change::FileChange;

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

    /// A repository where `feat/x` changes a file, adds one and a lock file.
    fn work() -> (tempfile::TempDir, Target) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        git(path, &["init", "-q", "-b", "main"]);
        std::fs::write(path.join("lib.rs"), "one\ntwo\n").unwrap();
        std::fs::write(path.join("Cargo.lock"), "a\n").unwrap();
        git(path, &["add", "-A"]);
        git(path, &["commit", "-q", "-m", "start"]);
        git(path, &["checkout", "-q", "-b", "feat/x"]);
        std::fs::write(path.join("lib.rs"), "one\n2\n").unwrap();
        std::fs::write(path.join("new.rs"), "new\n").unwrap();
        std::fs::write(path.join("Cargo.lock"), "b\n").unwrap();
        git(path, &["add", "-A"]);
        git(path, &["commit", "-q", "-m", "work"]);
        let target = Target {
            repo_name: "shop".to_owned(),
            repo_root: path.to_owned(),
            cwd: path.to_owned(),
            branch: "feat/x".to_owned(),
            base: "main".to_owned(),
            guessed: false,
        };
        (dir, target)
    }

    fn tree(target: &Target, place: &Place) -> ChangeTree {
        let mut tree =
            super::super::change::read_tree(&GitCli::new(), target, &TreeParams::default())
                .unwrap();
        read_into(place, &mut tree);
        tree
    }

    fn file<'a>(tree: &'a ChangeTree, path: &str) -> &'a FileChange {
        tree.files.iter().find(|file| file.path == path).unwrap()
    }

    fn asks(tree: &ChangeTree, path: &str, read: bool) -> MarkParams {
        MarkParams {
            session_id: "s".to_owned(),
            path: path.to_owned(),
            contents: file(tree, path).contents(),
            read,
        }
    }

    #[test]
    fn only_the_person_marks_a_file_read() {
        assert_eq!(may_mark(&Caller::Person), Ok(()));
        let agent = may_mark(&Caller::Agent("worker".to_owned())).unwrap_err();
        assert!(
            agent.contains("only the person marks a file read"),
            "{agent}"
        );
        let unknown = may_mark(&Caller::Unknown(Doubt::Unread)).unwrap_err();
        assert!(unknown.contains("cannot tell who asks"), "{unknown}");
    }

    /// One file is changed at a time ([`kept::writing`]) and written whole
    /// beside itself: two interfaces that mark, or one that marks while the
    /// other writes a remark, lose nothing.
    #[test]
    fn what_is_written_at_the_same_moment_is_all_kept() {
        let (_dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let before = tree(&target, &place);
        std::thread::scope(|scope| {
            for path in ["lib.rs", "new.rs"] {
                let asked = asks(&before, path, true);
                let (place, target) = (&place, &target);
                scope.spawn(move || {
                    for now in 0..8 {
                        assert!(mark_in(place, target, &asked, now).ok);
                    }
                });
            }
            scope.spawn(|| {
                for now in 0..8 {
                    let _writing = kept::writing();
                    let mut open = place.open(now).unwrap();
                    let anchor = volee_core::change::Anchor::Change;
                    open.kept
                        .remark(None, &anchor, "a word", None, now)
                        .unwrap();
                    place.write(&open.file, &mut open.kept, now).unwrap();
                }
            });
        });
        let (_, Found::Read(kept)) = place.find() else {
            panic!("the file of the branch is read");
        };
        let mut paths: Vec<String> = kept.marks().into_iter().map(|mark| mark.path).collect();
        paths.sort();
        assert_eq!(paths, ["lib.rs", "new.rs"]);
        assert_eq!(kept.remarks().len(), 8);
    }

    #[test]
    fn a_file_marked_read_stays_read_until_it_changes() {
        let (dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let before = tree(&target, &place);
        assert_eq!(before.counts.read, 0);
        assert!(!folder_of(state.path()).exists(), "reading keeps nothing");

        let marked = mark_in(&place, &target, &asks(&before, "lib.rs", true), 10);
        assert_eq!(
            (marked.ok, marked.read, marked.note.clone()),
            (true, 1, None)
        );
        let marked = mark_in(&place, &target, &asks(&before, "new.rs", true), 11);
        assert_eq!((marked.ok, marked.read), (true, 2));

        // Read again, as a window that is closed and opened does.
        let again = tree(&target, &place);
        assert!(file(&again, "lib.rs").read && file(&again, "new.rs").read);
        assert_eq!(again.counts.read, 2);

        // The agent commits something else in one of them: that mark falls.
        std::fs::write(dir.path().join("lib.rs"), "one\n3\n").unwrap();
        git(dir.path(), &["commit", "-q", "-am", "more"]);
        let after = tree(&target, &place);
        assert!(!file(&after, "lib.rs").read, "it changed");
        assert!(file(&after, "new.rs").read, "it did not");
        assert_eq!(after.counts.read, 1);

        // Edited and not committed: not read either, and read again once undone.
        std::fs::write(dir.path().join("new.rs"), "edited\n").unwrap();
        assert!(!file(&tree(&target, &place), "new.rs").read);
        std::fs::write(dir.path().join("new.rs"), "new\n").unwrap();
        assert!(file(&tree(&target, &place), "new.rs").read);

        // The mark is taken away.
        let marked = mark_in(&place, &target, &asks(&after, "new.rs", false), 12);
        assert_eq!((marked.ok, marked.read), (true, 0));
        assert_eq!(tree(&target, &place).counts.read, 0);
    }

    #[test]
    fn a_folded_file_that_is_read_is_not_in_the_count() {
        let (_dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let before = tree(&target, &place);
        let marked = mark_in(&place, &target, &asks(&before, "Cargo.lock", true), 10);
        assert_eq!((marked.ok, marked.read), (true, 0));
        let after = tree(&target, &place);
        assert!(file(&after, "Cargo.lock").read);
        assert_eq!(after.counts.read, 0);
    }

    #[test]
    fn what_is_asked_is_checked_before_anything_is_written() {
        let (_dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let before = tree(&target, &place);
        let mut no_path = asks(&before, "lib.rs", true);
        no_path.path.clear();
        let mut not_an_object = asks(&before, "lib.rs", true);
        not_an_object.contents.new = Some("HEAD".to_owned());
        let mut nothing = asks(&before, "lib.rs", true);
        nothing.contents = Contents::default();
        for asked in [no_path, not_an_object, nothing] {
            let marked = mark_in(&place, &target, &asked, 10);
            assert!(!marked.ok && marked.note.is_some(), "{asked:?}");
        }
        assert!(!folder_of(state.path()).exists());
    }

    #[test]
    fn marks_that_cannot_be_read_are_said_then_set_aside_and_never_written_over() {
        let (_dir, target) = work();
        let state = tempfile::tempdir().unwrap();
        let place = Place::of(state.path(), &target.repo_root, &target.branch);
        let (at, _) = place.find();
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, "what was there").unwrap();

        // The window opens without marks and says where the file is.
        let opened = tree(&target, &place);
        assert_eq!(opened.counts.read, 0);
        let said = opened.notes.join(" ");
        assert!(said.starts_with(MARKS_NOT_READ), "{said}");
        assert!(said.contains(&at.display().to_string()), "{said}");
        assert_eq!(std::fs::read_to_string(&at).unwrap(), "what was there");

        // The first mark moves it beside itself, and says where.
        let marked = mark_in(&place, &target, &asks(&opened, "lib.rs", true), 55);
        assert!(marked.ok);
        assert_eq!(marked.read, 1);
        let aside = at.with_file_name(format!(
            "{}.unreadable-55",
            at.file_name().unwrap().to_string_lossy()
        ));
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), "what was there");
        let note = marked.note.unwrap();
        assert!(note.contains(&aside.display().to_string()), "{note}");
        assert!(tree(&target, &place).notes.is_empty());
    }
}
