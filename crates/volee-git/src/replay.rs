//! Whether the commits of a branch were replayed, unchanged, among those of
//! another (ADR 0035): a cherry-pick or a rebase leaves other commits with the
//! same changes, and a squash of those hides them from history.

use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use crate::GitCli;
use crate::command::Runner;

/// More commits than this on either side are not compared.
const COMMITS_MAX: usize = 500;

/// The changes of a branch, to look for among the commits of others.
#[derive(Clone, Debug)]
pub struct Replay {
    repo: PathBuf,
    tip: String,
    own: Vec<Vec<u8>>,
}

impl Replay {
    /// The changes of the commits of `tip` that `base` does not have. `None`
    /// when they cannot be compared one by one: there is none, one is a merge
    /// or changes nothing (it may be there for its message), or git did not
    /// answer.
    #[must_use]
    pub fn of(repo: &Path, base: &str, tip: &str) -> Option<Self> {
        let own = changes(repo, &format!("{base}..{tip}"))?
            .into_iter()
            .map(|change| change.diff.filter(|_| !change.merge))
            .collect::<Option<Vec<_>>>()?;
        (!own.is_empty()).then(|| Self {
            repo: repo.to_owned(),
            tip: tip.to_owned(),
            own,
        })
    }

    /// Whether each of them is, to the byte, the change of a commit of `head`:
    /// the same files, the same lines around it, the same spaces. Only its
    /// place in the file may differ, so each of them needs a commit of its own
    /// there: two that add the same line to two like blocks look the same.
    /// `git cherry` is not enough of a proof to delete a branch: it ignores
    /// spaces, and says nothing of a merge.
    ///
    /// And `head` still has all of it: merging the branch there changes
    /// nothing. What was replayed then taken back, in whole or in part, is
    /// not in it; what was changed again at the same place conflicts, and is
    /// not sure.
    #[must_use]
    pub fn is_in(&self, head: &str) -> bool {
        // Asked first: reading the changes of `head` costs far more, and most
        // heads fail here.
        if !self.adds_nothing_to(head) {
            return false;
        }
        let taken = || {
            let fork = git(&self.repo, &["merge-base", head, &self.tip])?;
            let fork = String::from_utf8(fork).ok()?;
            changes(&self.repo, &format!("{}..{head}", fork.trim()))
        };
        let mut left: HashMap<Vec<u8>, usize> = HashMap::new();
        for diff in taken().into_iter().flatten().filter_map(|c| c.diff) {
            *left.entry(diff).or_default() += 1;
        }
        self.own.iter().all(|diff| {
            let commits = left.get_mut(diff).filter(|commits| **commits > 0);
            commits.map(|commits| *commits -= 1).is_some()
        })
    }

    /// Whether merging the branch into `head` would leave its files as they
    /// are. No when they conflict, or when git cannot say.
    fn adds_nothing_to(&self, head: &str) -> bool {
        let merged = git(
            &self.repo,
            &[
                "merge-tree",
                "--write-tree",
                "--no-messages",
                head,
                &self.tip,
            ],
        );
        let now = git(&self.repo, &["rev-parse", &format!("{head}^{{tree}}")]);
        merged.is_some() && merged == now
    }
}

/// Whether nothing of what the branch of `tip` did since it left `base` is
/// left in `head`, which has that commit in its history: undoing the branch
/// there would change nothing. A file moved or removed there is a change made
/// on top of its work. `None` when git cannot say.
#[must_use]
pub fn all_taken_back(repo: &Path, base: &str, tip: &str, head: &str) -> Option<bool> {
    Some(undone(repo, base, tip, head)?.undoing.is_empty())
}

type Files = HashSet<Vec<u8>>;

/// What undoing a branch in a commit that has it would do.
pub(crate) struct Undone {
    /// Where the branch left its base.
    pub(crate) fork: String,
    /// The files the branch changed.
    pub(crate) own: Files,
    /// The files that undoing it would change, those in conflict too.
    pub(crate) undoing: Files,
    /// The files changed again since at the same place.
    pub(crate) conflicts: Files,
}

/// What undoing in `head` what the branch of `tip` did since it left `base`
/// would do.
pub(crate) fn undone(repo: &Path, base: &str, tip: &str, head: &str) -> Option<Undone> {
    let fork = String::from_utf8(git(repo, &["merge-base", base, tip])?).ok()?;
    let fork = fork.trim();
    let undo = format!("--merge-base={tip}");
    let args = [
        "merge-tree",
        "--write-tree",
        "--no-messages",
        "--name-only",
        "-z",
        &undo,
        head,
        fork,
    ];
    let undone = Runner::git(PathBuf::from("git"), NonZeroUsize::MIN)
        .request(repo, GitCli::DEFAULT_TIMEOUT)
        .args(args)
        .run()
        .ok()
        // 1 is a conflict: a file changed again.
        .filter(|ended| matches!(ended.code, Some(0 | 1)))?;
    // The tree, then the files in conflict, which may be left there as they
    // were in `head`.
    let mut said = undone.stdout.split(|b| *b == 0);
    let tree = std::str::from_utf8(said.next()?).ok()?;
    let files = |from: &str, to: &str| -> Option<Files> {
        let args = [
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--end-of-options",
            from,
            to,
            "--",
        ];
        let names = git(repo, &args)?;
        let names = names.split(|b| *b == 0).filter(|name| !name.is_empty());
        Some(names.map(<[u8]>::to_vec).collect())
    };
    let mut undoing = files(head, tree)?;
    let conflicts = said.filter(|name| !name.is_empty()).map(<[u8]>::to_vec);
    let conflicts: Files = conflicts.collect();
    undoing.extend(conflicts.iter().cloned());
    Some(Undone {
        fork: fork.to_owned(),
        own: files(fork, tip)?,
        undoing,
        conflicts,
    })
}

/// What a commit changes.
struct Change {
    merge: bool,
    /// Without the places in the files; `None` when it changes nothing.
    diff: Option<Vec<u8>>,
}

fn changes(repo: &Path, range: &str) -> Option<Vec<Change>> {
    let limit = format!("--max-count={}", COMMITS_MAX + 1);
    let out = git(
        repo,
        &[
            "log",
            &limit,
            // A line of a diff never starts with a NUL.
            "--format=%x00%P",
            "--patch",
            "--binary",
            "--full-index",
            "--no-color",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--no-show-signature",
            "--no-notes",
            "--ignore-submodules=none",
            "--end-of-options",
            range,
            "--",
        ],
    )?;
    let mut found: Vec<Change> = Vec::new();
    for line in out.split_inclusive(|b| *b == b'\n') {
        if let Some(parents) = line.strip_prefix(b"\0") {
            found.push(Change {
                merge: parents.contains(&b' '),
                diff: None,
            });
            continue;
        }
        let change = found.last_mut()?;
        if line == b"\n" && change.diff.is_none() {
            continue;
        }
        let diff = change.diff.get_or_insert_default();
        if line.starts_with(b"@@ ") {
            diff.extend_from_slice(b"@@\n");
        } else if !line.starts_with(b"index ") {
            diff.extend_from_slice(line);
        }
    }
    (found.len() <= COMMITS_MAX).then_some(found)
}

/// What git answers in `repo`; `None` also when it does not in time.
fn git(repo: &Path, args: &[&str]) -> Option<Vec<u8>> {
    Runner::git(PathBuf::from("git"), NonZeroUsize::MIN)
        .request(repo, GitCli::DEFAULT_TIMEOUT)
        .args(args)
        .stdout()
        .ok()
}
