//! Whether somebody took the commits of a branch over (ADR 0058): each of them
//! is in the history of another branch, or was carried there, by a cherry-pick
//! or a rebase, which keep its author, its date and its subject.
//!
//! It says who went on with the work, never that the result is the same: what
//! was carried may have been changed on the way. Nothing is deleted on it.

use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use crate::GitCli;
use crate::command::Runner;

/// A branch with more commits of its own is not compared.
const OWN_MAX: usize = 500;

/// How many commits of the others are read, the newest first. Their patches are
/// not: this is cheap.
const THEIRS_MAX: usize = 5_000;

/// A longer diff is not counted, in bytes.
const DIFF_MAX: usize = 32 * 1024 * 1024;

/// Who wrote a commit, when to the second, and its subject.
type Mark = Vec<u8>;

/// The commits of a branch that its bases do not have.
#[derive(Clone, Debug)]
pub struct Carried {
    repo: PathBuf,
    tip: String,
    bases: Vec<String>,
    own: Vec<(String, Mark)>,
}

impl Carried {
    /// The commits of `tip` that none of `bases` has. `None` when there is none,
    /// or too many, or when git does not answer.
    #[must_use]
    pub fn of(repo: &Path, bases: &[&str], tip: &str) -> Option<Self> {
        let mut range = vec![tip, "--not"];
        range.extend(bases);
        let own = commits(repo, OWN_MAX + 1, &range)?;
        (!own.is_empty() && own.len() <= OWN_MAX).then(|| Self {
            repo: repo.to_owned(),
            tip: tip.to_owned(),
            bases: bases.iter().map(|&base| base.to_owned()).collect(),
            own,
        })
    }

    /// Which of `heads` took it over, as positions in `heads`: together they
    /// have every one of its commits. `None` when one of the commits is in none
    /// of them, or when git does not answer.
    #[must_use]
    pub fn by(&self, heads: &[&str]) -> Option<Vec<usize>> {
        if heads.is_empty() {
            return None;
        }
        // Asked for all at once first: most of the time nobody took it.
        self.left_by(heads)?.is_empty().then_some(())?;
        let mut left: HashSet<&str> = self.own.iter().map(|(id, _)| id.as_str()).collect();
        let mut who = Vec::new();
        for (at, head) in heads.iter().enumerate() {
            let missing = self.left_by(&[head])?;
            let before = left.len();
            left.retain(|id| missing.contains(id));
            if left.len() < before {
                who.push(at);
            }
            if left.is_empty() {
                return Some(who);
            }
        }
        None
    }

    /// The commits that none of `heads` has nor carried.
    fn left_by(&self, heads: &[&str]) -> Option<HashSet<&str>> {
        let mut args = vec!["rev-list", "--ignore-missing", &self.tip, "--not"];
        args.extend(self.bases.iter().map(String::as_str));
        args.extend(heads);
        let out = git(&self.repo, &args)?;
        let out = String::from_utf8(out).ok()?;
        let missing: HashSet<&str> = out.lines().collect();
        if missing.is_empty() {
            return Some(HashSet::new());
        }
        // Since the branch left: what was carried came after.
        let mut fork = vec!["merge-base", "--octopus", &self.tip];
        fork.extend(self.bases.iter().map(String::as_str));
        let fork = String::from_utf8(git(&self.repo, &fork)?).ok()?;
        let mut range = heads.to_vec();
        range.extend(["--not", fork.trim()]);
        let mut theirs: HashMap<Mark, usize> = HashMap::new();
        for (id, mark) in commits(&self.repo, THEIRS_MAX, &range)? {
            // Its own commit there is no copy of another one.
            if !self.own.iter().any(|(own, _)| *own == id) {
                *theirs.entry(mark).or_default() += 1;
            }
        }
        let left = self
            .own
            .iter()
            .filter(|(id, _)| missing.contains(id.as_str()))
            .filter(|(_, mark)| {
                // Two that look the same need a copy each.
                let copies = theirs.get_mut(mark).filter(|copies| **copies > 0);
                copies.map(|copies| *copies -= 1).is_none()
            })
            .map(|(id, _)| id.as_str())
            .collect();
        Some(left)
    }
}

/// How many of the lines `tip` added since it left `base` are in what `into`
/// added since then, in percent. A hint for the person and no proof: a line may
/// be there for another reason, and one written again is not found. Short lines
/// (a brace, a blank) say nothing and are not counted. `None` when there is
/// nothing to count, or too much.
#[must_use]
pub fn lines_in(repo: &Path, base: &str, tip: &str, into: &str) -> Option<u8> {
    let fork = String::from_utf8(git(repo, &["merge-base", base, tip])?).ok()?;
    let fork = fork.trim();
    let own = added(repo, fork, tip)?;
    if own.is_empty() {
        return None;
    }
    let theirs: HashSet<Vec<u8>> = added(repo, fork, into)?.into_iter().collect();
    let found = own.iter().filter(|line| theirs.contains(*line)).count();
    u8::try_from(found * 100 / own.len()).ok()
}

/// The lines `to` has more than `from`, without the space around them.
fn added(repo: &Path, from: &str, to: &str) -> Option<Vec<Vec<u8>>> {
    let args = [
        "diff",
        "--unified=0",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--ignore-submodules=all",
        "--end-of-options",
        from,
        to,
        "--",
    ];
    let out = Runner::git(PathBuf::from("git"), NonZeroUsize::MIN)
        .request(repo, GitCli::DEFAULT_TIMEOUT)
        .args(args)
        .max_stdout(DIFF_MAX)
        .run()
        .ok()
        .filter(|ended| ended.code == Some(0) && !ended.truncated)?
        .stdout;
    let lines = out.split(|b| *b == b'\n').filter_map(|line| {
        let line = line.strip_prefix(b"+")?;
        let line = (!line.starts_with(b"++ ")).then(|| line.trim_ascii())?;
        (line.len() > 3).then(|| line.to_vec())
    });
    Some(lines.collect())
}

/// The commits of `range` with their marks, the newest first.
fn commits(repo: &Path, most: usize, range: &[&str]) -> Option<Vec<(String, Mark)>> {
    let limit = format!("--max-count={most}");
    let mut args = vec![
        "log",
        "-z",
        &limit,
        "--ignore-missing",
        "--no-show-signature",
        "--no-notes",
        "--no-color",
        "--format=%H %an%x1f%ae%x1f%at%x1f%s",
    ];
    args.extend(range);
    args.push("--");
    let out = git(repo, &args)?;
    let found = out.split(|b| *b == 0).filter(|entry| !entry.is_empty());
    found
        .map(|entry| {
            let space = entry.iter().position(|b| *b == b' ')?;
            let id = String::from_utf8(entry[..space].to_vec()).ok()?;
            Some((id, entry[space + 1..].to_vec()))
        })
        .collect()
}

/// What git answers in `repo`; `None` also when it does not in time.
fn git(repo: &Path, args: &[&str]) -> Option<Vec<u8>> {
    Runner::git(PathBuf::from("git"), NonZeroUsize::MIN)
        .request(repo, GitCli::DEFAULT_TIMEOUT)
        .args(args)
        .stdout()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Bench(tempfile::TempDir);

    impl Bench {
        /// `main`, and `work` with two commits of its own.
        fn new() -> Self {
            let bench = Self(tempfile::tempdir().unwrap());
            bench.git(&["init", "-q", "-b", "main"]);
            bench.commit("start", "start\n", "chore: start", 1);
            bench.git(&["switch", "-q", "-c", "work"]);
            bench.commit("a", "first line\n}\n", "feat: a", 2);
            bench.commit("b", "second line\n", "feat: b", 3);
            bench.git(&["switch", "-q", "main"]);
            bench
        }

        fn run(&self, args: &[&str], at: u32) -> String {
            let when = format!("2026-12-01T10:00:{at:02}Z");
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(self.0.path())
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .env("GIT_AUTHOR_DATE", when)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        }

        fn git(&self, args: &[&str]) -> String {
            self.run(args, 0)
        }

        fn commit(&self, file: &str, text: &str, subject: &str, at: u32) {
            std::fs::write(self.0.path().join(file), text).unwrap();
            self.git(&["add", "-A"]);
            self.run(&["commit", "-q", "-m", subject], at);
        }

        fn by(&self, heads: &[&str]) -> Option<Vec<usize>> {
            Carried::of(self.0.path(), &["main"], "work")?.by(heads)
        }
    }

    #[test]
    fn work_carried_and_changed_on_the_way_is_taken_over() {
        let bench = Bench::new();
        bench.git(&["switch", "-q", "-c", "next"]);
        bench.commit("other", "other\n", "feat: other", 9);
        bench.git(&["cherry-pick", "work~1"]);
        assert_eq!(bench.by(&["next"]), None, "one commit is missing");
        bench.git(&["cherry-pick", "work"]);
        std::fs::write(bench.0.path().join("b"), "written again\n").unwrap();
        bench.git(&["add", "-A"]);
        bench.git(&["commit", "-q", "--amend", "--no-edit"]);
        assert_eq!(bench.by(&["next"]), Some(vec![0]));
    }

    #[test]
    fn several_branches_may_have_it_together() {
        let bench = Bench::new();
        bench.git(&["branch", "one", "work~1"]);
        bench.git(&["branch", "nothing"]);
        bench.git(&["switch", "-q", "-c", "two"]);
        bench.git(&["cherry-pick", "work"]);
        assert_eq!(bench.by(&["nothing", "one"]), None);
        assert_eq!(bench.by(&["nothing", "one", "two"]), Some(vec![1, 2]));
        assert_eq!(bench.by(&["work", "two"]), Some(vec![0]));
        assert_eq!(bench.by(&[]), None);
    }

    #[test]
    fn the_same_subject_at_another_time_or_by_another_is_another_commit() {
        let bench = Bench::new();
        bench.git(&["switch", "-q", "-c", "next"]);
        bench.commit("a", "first line\n}\n", "feat: a", 40);
        bench.git(&["cherry-pick", "work"]);
        assert_eq!(bench.by(&["next"]), None);
        // One copy does not stand for two commits that look the same.
        bench.git(&["switch", "-q", "work"]);
        bench.commit("c", "third\n", "feat: b", 3);
        bench.git(&["switch", "-q", "main"]);
        bench.git(&["switch", "-q", "-c", "again"]);
        bench.git(&["cherry-pick", "work~2", "work~1"]);
        assert_eq!(bench.by(&["again"]), None);
    }

    #[test]
    fn a_branch_with_nothing_of_its_own_was_taken_by_nobody() {
        let bench = Bench::new();
        assert!(Carried::of(bench.0.path(), &["main"], "main").is_none());
        assert!(Carried::of(bench.0.path(), &["main"], "missing").is_none());
    }

    #[test]
    fn the_lines_of_a_work_are_looked_for_wherever_they_went() {
        let bench = Bench::new();
        let lines = |into: &str| lines_in(bench.0.path(), "main", "work", into);
        assert_eq!(lines("main"), Some(0));
        bench.commit("moved", "  first line\n}\nelse\n", "feat: again", 9);
        assert_eq!(lines("main"), Some(50));
        assert_eq!(lines_in(bench.0.path(), "work", "work", "main"), None);
    }
}
