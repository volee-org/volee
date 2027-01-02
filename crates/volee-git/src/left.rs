//! The work that is left in a branch, read to hand it over to another mission
//! (ADR 0085): how many commits a tip has that other branches lack, how many
//! of those another branch holds already, and whether bringing a branch into
//! it would conflict. No ref, no index and no file of a worktree moves. One
//! thing is written: [`conflicts`] asks `git merge-tree --write-tree`, which
//! leaves loose objects that nothing refers to in the object store, for git
//! to prune by itself.

use std::path::Path;

use crate::{GitError, ask};

fn failed(args: &[&str], code: Option<i32>, said: &str) -> GitError {
    GitError::Failed {
        command: format!("git {}", args.join(" ")),
        code,
        stderr: said.to_owned(),
    }
}

fn exists(repo: &Path, revision: &str) -> Result<bool, GitError> {
    let commit = format!("{revision}^{{commit}}");
    let (code, _) = ask(repo, &["rev-parse", "--verify", "--quiet", &commit])?;
    Ok(code == Some(0))
}

/// How many commits `tip` has that none of `lacking` has. A name of `lacking`
/// that is no commit here (a branch `origin` does not have) is left out; with
/// none left, every commit of `tip` counts.
///
/// # Errors
///
/// When git does not answer, or `tip` is no commit.
pub fn beyond(repo: &Path, tip: &str, lacking: &[&str]) -> Result<u32, GitError> {
    let mut args = vec!["rev-list".to_owned(), "--count".to_owned(), tip.to_owned()];
    for name in lacking {
        if exists(repo, name)? {
            args.push(format!("^{name}"));
        }
    }
    args.push("--".to_owned());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, said) = ask(repo, &args)?;
    match (code, said.parse::<u32>()) {
        (Some(0), Ok(count)) => Ok(count),
        _ => Err(failed(&args, code, &said)),
    }
}

/// How many of the commits `tip` has beyond `lacking` are in `other` already:
/// what `other` took of that work, by a merge or because it started from it.
/// The same commits, never the same changes written again.
///
/// # Errors
///
/// When git does not answer, or one of the two is no commit.
pub fn held_by(repo: &Path, tip: &str, other: &str, lacking: &[&str]) -> Result<u32, GitError> {
    let args = ["merge-base", tip, other];
    let (code, fork) = ask(repo, &args)?;
    match code {
        Some(0) if !fork.is_empty() => beyond(repo, &fork, lacking),
        // They have no commit in common.
        Some(1) => Ok(0),
        _ => Err(failed(&args, code, &fork)),
    }
}

/// A commit, as [`made`] lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// Its whole id.
    pub id: String,
    /// When its author made it, in seconds since the Unix epoch: writing it again
    /// does not change that.
    pub at: i64,
    /// Its first line.
    pub subject: String,
}

/// The commits that one of `tips` has and none of `lacking` has, the oldest first. A
/// name of either that is no commit here is left out.
///
/// # Errors
///
/// When git does not answer.
pub fn made(repo: &Path, tips: &[&str], lacking: &[&str]) -> Result<Vec<Made>, GitError> {
    let mut args = ["log", "--no-show-signature", "--reverse", "--topo-order"]
        .map(str::to_owned)
        .to_vec();
    args.push("--format=%H %at %s".to_owned());
    let options = args.len();
    for name in tips {
        if exists(repo, name)? {
            args.push((*name).to_owned());
        }
    }
    if args.len() == options {
        return Ok(Vec::new());
    }
    for name in lacking {
        if exists(repo, name)? {
            args.push(format!("^{name}"));
        }
    }
    args.push("--".to_owned());
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, said) = ask(repo, &args)?;
    if code != Some(0) {
        return Err(failed(&args, code, &said));
    }
    let read = |line: &str| {
        let mut parts = line.splitn(3, ' ');
        Some(Made {
            id: parts.next()?.to_owned(),
            at: parts.next()?.parse().ok()?,
            subject: parts.next().unwrap_or_default().to_owned(),
        })
    };
    Ok(said.lines().filter_map(read).collect())
}

/// The files that conflict when `theirs` is merged into `ours`, as `git merge`
/// would find them; none when it merges cleanly. Nothing is merged: git writes
/// the result as loose objects nothing refers to, which it prunes by itself.
///
/// # Errors
///
/// When git does not answer, or is too old to say (before 2.38).
pub fn conflicts(repo: &Path, ours: &str, theirs: &str) -> Result<Vec<String>, GitError> {
    let args = [
        "merge-tree",
        "--write-tree",
        "--no-messages",
        "--name-only",
        ours,
        theirs,
    ];
    let (code, said) = ask(repo, &args)?;
    match code {
        Some(0) => Ok(Vec::new()),
        // The first line is the tree, the others the files in conflict.
        Some(1) => {
            let mut files: Vec<String> = said.lines().skip(1).map(str::to_owned).collect();
            files.retain(|file| !file.is_empty());
            files.dedup();
            if files.is_empty() {
                return Err(failed(&args, code, &said));
            }
            Ok(files)
        }
        _ => Err(failed(&args, code, &said)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `main` with one file, to branch from.
    struct Bench(tempfile::TempDir);

    impl Bench {
        fn new() -> Self {
            let bench = Self(tempfile::tempdir().unwrap());
            bench.git(&["init", "-q", "-b", "main"]);
            bench.save("lib.rs", "one\ntwo\nthree\n", "start");
            bench
        }

        fn repo(&self) -> &Path {
            self.0.path()
        }

        fn git(&self, args: &[&str]) {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(self.0.path())
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
        }

        fn save(&self, file: &str, text: &str, message: &str) {
            std::fs::write(self.0.path().join(file), text).unwrap();
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", message]);
        }

        fn refs(&self) -> String {
            let args = ["for-each-ref", "--format=%(refname) %(objectname)"];
            ask(self.repo(), &args).unwrap().1
        }
    }

    #[test]
    fn the_commits_a_tip_has_beyond_its_bases_are_counted() {
        let bench = Bench::new();
        bench.git(&["switch", "-q", "-c", "mission/one"]);
        bench.save("a.rs", "a\n", "first");
        bench.save("b.rs", "b\n", "second");
        let repo = bench.repo();
        assert_eq!(beyond(repo, "mission/one", &["main"]).unwrap(), 2);
        assert_eq!(beyond(repo, "main", &["mission/one"]).unwrap(), 0);
        // A copy on origin that is not there is left out, not taken for empty.
        let lacking = ["main", "refs/remotes/origin/main"];
        assert_eq!(beyond(repo, "mission/one", &lacking).unwrap(), 2);
        // The base moved on a copy of origin: what it has there is delivered.
        bench.git(&["update-ref", "refs/remotes/origin/main", "mission/one~1"]);
        assert_eq!(beyond(repo, "mission/one", &lacking).unwrap(), 1);
        assert!(beyond(repo, "no-such-branch", &["main"]).is_err());
        let list = made(repo, &["mission/one", "gone"], &["main", "nobody"]).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|one| one.id.len() == 40 && one.at > 0));
        assert_eq!(made(repo, &["gone"], &["main"]).unwrap(), []);
    }

    #[test]
    fn another_branch_holds_part_of_the_work_only_by_the_same_commits() {
        let bench = Bench::new();
        bench.git(&["switch", "-q", "-c", "mission/one"]);
        bench.save("a.rs", "a\n", "first");
        // Started from the work of the first, after its first commit.
        bench.git(&["switch", "-q", "-c", "mission/two"]);
        bench.save("c.rs", "c\n", "its own");
        bench.git(&["switch", "-q", "mission/one"]);
        bench.save("b.rs", "b\n", "second");
        // Left main, and wrote the same change again: not the same commit.
        bench.git(&["switch", "-q", "-c", "mission/three", "main"]);
        bench.save("a.rs", "a\n", "first, again");
        let repo = bench.repo();
        let base = ["main"];
        assert_eq!(
            held_by(repo, "mission/one", "mission/two", &base).unwrap(),
            1
        );
        assert_eq!(
            held_by(repo, "mission/one", "mission/three", &base).unwrap(),
            0
        );
        assert_eq!(held_by(repo, "mission/one", "main", &base).unwrap(), 0);
        // Nothing in common at all is none, and no error.
        bench.git(&["switch", "-q", "--orphan", "alone"]);
        bench.save("z.rs", "z\n", "alone");
        assert_eq!(held_by(repo, "mission/one", "alone", &base).unwrap(), 0);
    }

    #[test]
    fn a_merge_that_would_conflict_names_its_files_and_writes_nothing() {
        let bench = Bench::new();
        bench.git(&["switch", "-q", "-c", "mission/one"]);
        bench.save("lib.rs", "one\nTWO\nthree\n", "shout");
        bench.save("a.rs", "a\n", "more");
        bench.git(&["switch", "-q", "-c", "mission/two", "main"]);
        bench.save("lib.rs", "one\ndeux\nthree\n", "translate");
        bench.git(&["switch", "-q", "-c", "mission/three", "main"]);
        bench.save("c.rs", "c\n", "apart");
        let repo = bench.repo();
        let before = bench.refs();
        assert_eq!(
            conflicts(repo, "mission/one", "mission/two").unwrap(),
            ["lib.rs"]
        );
        assert_eq!(
            conflicts(repo, "mission/one", "mission/three").unwrap(),
            Vec::<String>::new()
        );
        assert!(conflicts(repo, "mission/one", "no-such-branch").is_err());
        // No branch moved, and nothing is staged or changed in the checkout.
        assert_eq!(bench.refs(), before);
        let status = ask(repo, &["status", "--porcelain"]).unwrap().1;
        assert_eq!(status, "");
    }
}
