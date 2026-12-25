//! Two workers of a mission who change the same file are told before the
//! conflict (ADR 0050): both, once per file, and nobody is woken for it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use volee_git::GitCli;
use volee_proto::records::{LaunchRecord, Seat};
use volee_store::{NewJournalEntry, Store};

use crate::asides::{self, Aside};

/// What was said already, beside the database.
const FILE: &str = "mission-overlaps.json";

/// The tools that may write a file. A shell command often does (`sed -i`, a
/// formatter): git says what changed once it ends.
const WRITERS: [&str; 5] = ["Edit", "MultiEdit", "Write", "NotebookEdit", "Bash"];

/// The most files named in one message.
const NAMED: usize = 8;

/// One look at a time, and who waits for one: a second look of the same
/// session, started before the first began, would find the same. A session is
/// known with the directory its words wait in.
static ONE: Mutex<()> = Mutex::new(());
static WAITING: Mutex<BTreeSet<(PathBuf, String)>> = Mutex::new(BTreeSet::new());

/// Whether a hook may mean that files changed.
pub(crate) fn may_have_written(event: &str, tool: Option<&str>) -> bool {
    event == "Stop" || (event == "PostToolUse" && tool.is_some_and(|t| WRITERS.contains(&t)))
}

/// The files two workers were told that both change. `pair` is in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Told {
    branch: String,
    pair: (String, String),
    files: BTreeSet<String>,
}

/// A worker, as a look needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Worker {
    session: String,
    name: String,
    folder: PathBuf,
}

/// The worker of `session`, and those who share its branch in its repository.
fn sharing(launches: &[LaunchRecord], session: &str) -> Option<(Seat, Worker, Vec<Worker>)> {
    let worker = |record: &LaunchRecord| {
        Some(Worker {
            session: record.session_id.clone()?,
            name: record.name.clone(),
            folder: record.seat.as_ref()?.folder.clone(),
        })
    };
    let at_work = |record: &&LaunchRecord| record.done_at.is_none() && record.seat.is_some();
    let own = launches
        .iter()
        .rev()
        .filter(at_work)
        .find(|record| record.session_id.as_deref() == Some(session))?;
    let seat = own.seat.clone()?;
    let others = launches
        .iter()
        .filter(at_work)
        .filter(|record| record.id != own.id)
        .filter(|record| {
            record
                .seat
                .as_ref()
                .is_some_and(|s| s.mission_folder == seat.mission_folder)
        })
        .filter_map(worker)
        .collect();
    Some((seat, worker(own)?, others))
}

/// Whether both have the very same file, or neither has it.
fn identical(one: &Path, two: &Path, file: &str) -> bool {
    match (std::fs::read(one.join(file)), std::fs::read(two.join(file))) {
        (Ok(one), Ok(two)) => one == two,
        (Err(one), Err(two)) => one.kind() == two.kind(),
        _ => false,
    }
}

fn words(other: &str, files: &BTreeSet<String>) -> String {
    let mut named: Vec<&str> = files.iter().take(NAMED).map(String::as_str).collect();
    let more = files.len().saturating_sub(NAMED);
    let last = format!("and {more} more");
    if more > 0 {
        named.push(&last);
    }
    format!(
        "you and {other} both change {}, and one of you has not delivered it yet. Before you go \
         on with it, agree by message (SendMessage) on who changes what; whoever delivers second \
         settles the conflict. If you do not agree, your coordinator decides.",
        named.join(", ")
    )
}

/// What a look found to say: a pair, and all the files both change now.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Found {
    one: Worker,
    two: Worker,
    files: BTreeSet<String>,
}

/// What a look found: a pair for each file nobody spoke of yet, and the pairs
/// that have nothing in common any more.
#[derive(Debug, Default)]
struct Compared {
    found: Vec<Found>,
    over: Vec<(Worker, Worker)>,
}

/// Compares the worker of `session` with the others, and keeps in `told` what
/// is still true.
fn look(
    git: &GitCli,
    launches: &[LaunchRecord],
    session: &str,
    told: &mut Vec<Told>,
) -> Result<Compared, String> {
    let Some((seat, own, others)) = sharing(launches, session) else {
        return Ok(Compared::default());
    };
    if others.is_empty() {
        return Ok(Compared::default());
    }
    let changed = |worker: &Worker| {
        git.undelivered(&worker.folder, &seat.branch)
            .map_err(|error| format!("{}: {error}", worker.folder.display()))
    };
    let mine = changed(&own)?;
    let mut compared = Compared::default();
    for other in others {
        // Its worktree is not made yet, or gone.
        if !other.folder.is_dir() {
            continue;
        }
        let common: BTreeSet<String> = if mine.is_empty() {
            BTreeSet::new()
        } else {
            changed(&other)?.intersection(&mine).cloned().collect()
        };
        let mut pair = (own.session.clone(), other.session.clone());
        if pair.0 > pair.1 {
            pair = (pair.1, pair.0);
        }
        let before = told
            .iter()
            .position(|t| t.pair == pair && t.branch == seat.branch)
            .map(|at| told.remove(at).files);
        let differ: BTreeSet<String> = common
            .iter()
            .filter(|file| !identical(&own.folder, &other.folder, file))
            .cloned()
            .collect();
        let known = before.clone().unwrap_or_default();
        if !differ.is_subset(&known) {
            compared.found.push(Found {
                one: own.clone(),
                two: other.clone(),
                files: differ.clone(),
            });
        }
        // One made the same as the other's is still theirs to deliver.
        let files: BTreeSet<String> = known
            .intersection(&common)
            .chain(differ.iter())
            .cloned()
            .collect();
        if !files.is_empty() {
            told.push(Told {
                branch: seat.branch.clone(),
                pair,
                files,
            });
        } else if before.is_some() {
            compared.over.push((own.clone(), other));
        }
    }
    Ok(compared)
}

fn read(path: &Path) -> Vec<Told> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// What `session` and `other` say to each other, so that newer words take the
/// place of those nobody read.
fn about(other: &Worker) -> String {
    format!("overlap {}", other.session)
}

/// The open launches of the workers that have a place in a mission.
pub(crate) fn seated(store: &Store) -> Vec<LaunchRecord> {
    store
        .open_launches()
        .unwrap_or_default()
        .iter()
        .filter(|body| body.contains("\"seat\":"))
        .filter_map(|body| serde_json::from_str(body).ok())
        .collect()
}

/// Looks at what the worker of `session` changes, and tells it and the others.
/// `dir` is where the words wait. The lines for the Journal.
pub(crate) fn check(launches: &[LaunchRecord], dir: &Path, session: &str, at: i64) -> Vec<Said> {
    let one = (dir.to_owned(), session.to_owned());
    if !WAITING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(one.clone())
    {
        return Vec::new();
    }
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    WAITING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&one);
    let path = dir.join(FILE);
    let before = read(&path);
    let mut told = before.clone();
    let compared = match look(&GitCli::new(), launches, session, &mut told) {
        Ok(compared) => compared,
        Err(error) => {
            tracing::warn!(%error, "cannot compare what the workers change");
            return Vec::new();
        }
    };
    if told != before {
        let text = serde_json::to_string(&told).map_err(std::io::Error::other);
        if let Err(error) = text.and_then(|text| std::fs::write(&path, text)) {
            // Not said when it would be said again at each write.
            tracing::warn!(%error, "cannot note what the workers were told");
            return Vec::new();
        }
    }
    let words_file = dir.join(asides::FILE);
    for (one, two) in compared.over {
        asides::withdraw(&words_file, &one.session, &about(&two));
        asides::withdraw(&words_file, &two.session, &about(&one));
    }
    let mut said = Vec::new();
    for Found { one, two, files } in compared.found {
        for (to, other) in [(&one, &two), (&two, &one)] {
            asides::put(
                &words_file,
                Aside {
                    session: to.session.clone(),
                    text: words(&other.name, &files),
                    at,
                    about: Some(about(other)),
                },
            );
        }
        let files: Vec<&str> = files.iter().map(String::as_str).take(NAMED).collect();
        said.push(Said {
            folder: one.folder,
            message: format!(
                "{} and {} both change {}: told at their next hook",
                one.name,
                two.name,
                files.join(", ")
            ),
        });
    }
    said
}

/// A line of the Journal.
pub(crate) struct Said {
    folder: PathBuf,
    message: String,
}

impl Said {
    pub(crate) fn note(&self, actions: &crate::actions::Actions, at: i64) {
        actions.note(&NewJournalEntry {
            at,
            repo: &self.folder.to_string_lossy(),
            branch: "",
            tip: "",
            kind: "same file",
            ok: true,
            automatic: true,
            message: &self.message,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use volee_proto::ui::Place;

    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        #![allow(clippy::unwrap_used)]
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
    }

    /// Two workers on `mission/m`: `one` in its worktree, `two` beside it.
    fn world() -> (tempfile::TempDir, Vec<LaunchRecord>, PathBuf, PathBuf) {
        #![allow(clippy::unwrap_used)]
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let repo = root.join("alpha");
        fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        fs::write(repo.join("a.rs"), "a\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-qm", "a"]);
        let (first, second) = (root.join("m"), root.join("two"));
        for (folder, branch, from) in [
            (&first, "mission/m", "main"),
            (&second, "worktree-two", "mission/m"),
        ] {
            let folder = folder.to_str().unwrap();
            git(
                &repo,
                &["worktree", "add", "-q", "-b", branch, folder, from],
            );
        }
        let store = Store::open(&root.join("volee.db")).unwrap();
        for (name, folder) in [("one", &first), ("two", &second)] {
            let record = LaunchRecord {
                id: name.to_owned(),
                kind: Place::Worker,
                name: name.to_owned(),
                session_id: Some(format!("s-{name}")),
                mission: Some("m".to_owned()),
                seat: Some(Seat {
                    branch: "mission/m".to_owned(),
                    mission_folder: first.clone(),
                    folder: folder.clone(),
                    own: name == "two",
                    given_at: 0,
                }),
                ..LaunchRecord::default()
            };
            let body = serde_json::to_string(&record).unwrap();
            store.put_launch(name, &body, 1).unwrap();
        }
        (dir, seated(&store), first, second)
    }

    #[test]
    fn both_are_told_once_per_file_until_one_delivers_it() {
        let (dir, launches, first, second) = world();
        let dir = dir.path();
        let words = |session: &str| {
            asides::take(&dir.join(asides::FILE), session, "PreToolUse", 2).unwrap_or_default()
        };
        fs::write(first.join("a.rs"), "one\n").unwrap();
        assert!(check(&launches, dir, "s-one", 1).is_empty());
        fs::write(second.join("a.rs"), "two\n").unwrap();
        let said = check(&launches, dir, "s-two", 1);
        assert_eq!(said.len(), 1);
        assert!(words("s-one").contains("you and two both change a.rs,"));
        assert!(words("s-two").contains("you and one both change a.rs,"));
        // Not at each write, on either side.
        fs::write(first.join("a.rs"), "one more\n").unwrap();
        assert!(check(&launches, dir, "s-one", 1).is_empty());
        assert!(check(&launches, dir, "s-two", 1).is_empty());
        // Another file is another matter; committed or not, tracked or not.
        for folder in [&first, &second] {
            fs::write(folder.join("new.rs"), folder.to_str().unwrap()).unwrap();
        }
        git(&second, &["add", "."]);
        git(&second, &["commit", "-qm", "two"]);
        assert_eq!(check(&launches, dir, "s-one", 1).len(), 1);
        assert!(words("s-two").contains("a.rs, new.rs,"));
        assert_ne!(words("s-one"), "");
        // The first commits, so delivers: nothing is common any more. Then the
        // same file again is said again.
        git(&first, &["add", "."]);
        git(&first, &["commit", "-qm", "one"]);
        assert!(check(&launches, dir, "s-one", 1).is_empty());
        fs::write(first.join("a.rs"), "again\n").unwrap();
        assert_eq!(check(&launches, dir, "s-one", 1).len(), 1);
    }

    #[test]
    fn the_same_change_on_both_sides_says_nothing() {
        let (dir, launches, first, second) = world();
        for folder in [&first, &second] {
            fs::write(folder.join("a.rs"), "same\n").unwrap();
        }
        assert!(check(&launches, dir.path(), "s-two", 1).is_empty());
        fs::write(second.join("a.rs"), "other\n").unwrap();
        assert_eq!(check(&launches, dir.path(), "s-two", 1).len(), 1);
    }

    /// The same session name elsewhere is another one: the tests of this module
    /// run together in one process.
    #[test]
    fn a_look_that_waits_elsewhere_holds_nobody_here() {
        let (dir, launches, first, second) = world();
        fs::write(first.join("a.rs"), "one\n").unwrap();
        fs::write(second.join("a.rs"), "two\n").unwrap();
        let elsewhere = (PathBuf::from("/elsewhere"), "s-two".to_owned());
        WAITING.lock().unwrap().insert(elsewhere);
        assert_eq!(check(&launches, dir.path(), "s-two", 1).len(), 1);
    }

    #[test]
    fn words_that_are_no_longer_true_are_not_said() {
        let (dir, launches, first, second) = world();
        let dir = dir.path();
        fs::write(first.join("a.rs"), "one\n").unwrap();
        fs::write(second.join("a.rs"), "two\n").unwrap();
        assert_eq!(check(&launches, dir, "s-two", 1).len(), 1);
        fs::write(second.join("a.rs"), "a\n").unwrap();
        assert!(check(&launches, dir, "s-two", 1).is_empty());
        for session in ["s-one", "s-two"] {
            let path = dir.join(asides::FILE);
            assert_eq!(asides::take(&path, session, "PreToolUse", 2), None);
        }
    }

    #[test]
    fn an_agent_without_a_mission_or_alone_is_never_compared() {
        let (dir, launches, _, second) = world();
        fs::write(second.join("a.rs"), "two\n").unwrap();
        assert!(check(&launches, dir.path(), "s-nobody", 1).is_empty());
        assert!(may_have_written("PostToolUse", Some("Edit")));
        assert!(may_have_written("Stop", None));
        assert!(!may_have_written("PreToolUse", Some("Edit")));
        // Seen in a journey: a worker that edits with `sed -i`, then delivers.
        assert!(may_have_written("PostToolUse", Some("Bash")));
        assert!(!may_have_written("PostToolUse", Some("Read")));
    }
}
