//! Whether somebody took the commits of a branch over (ADR 0058): each of them
//! is in the history of another branch, or was carried there, by a cherry-pick
//! or a rebase, which keep its author, its date and its subject.
//!
//! A commit that looks carried may have been undone since, or be another one
//! with the same mark: the content is looked for too ([`Content::is_in`]).
//! Even then it says who went on with the work, never that the result is the
//! same. Nothing is deleted on it.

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

/// With more files changed since, a work is not looked for.
const FILES_MAX: usize = 200;

/// A longer diff is not counted, in bytes.
const DIFF_MAX: usize = 32 * 1024 * 1024;

/// Who wrote a commit, when to the second, and its subject.
type Mark = Vec<u8>;

#[derive(Clone, Debug)]
struct Commit {
    id: String,
    /// When this very commit was made, in seconds: a copy keeps the mark, and is
    /// made later.
    made: i64,
    mark: Mark,
}

/// The commits of a branch that its bases do not have.
#[derive(Clone, Debug)]
pub struct Carried {
    repo: PathBuf,
    /// Where it left its bases.
    fork: String,
    own: Vec<Commit>,
}

impl Carried {
    /// The commits of `tip` that none of `bases` has. `None` when there is none,
    /// or too many, or when git does not answer.
    #[must_use]
    pub fn of(repo: &Path, bases: &[&str], tip: &str) -> Option<Self> {
        let mut range = vec![tip, "--not"];
        range.extend(bases);
        let own = commits(repo, OWN_MAX + 1, &range)?;
        if own.is_empty() || own.len() > OWN_MAX {
            return None;
        }
        let mut fork = vec!["merge-base", "--octopus", tip];
        fork.extend(bases);
        let fork = String::from_utf8(git(repo, &fork)?).ok()?;
        Some(Self {
            repo: repo.to_owned(),
            fork: fork.trim().to_owned(),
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
        let mut left: HashSet<&str> = self.own.iter().map(|own| own.id.as_str()).collect();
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

    /// What the work left at `tip`, to be looked for in other commits. Read
    /// once: it takes several calls to git. `None` when git does not say, or
    /// when nothing is left of it, which cannot be found.
    #[must_use]
    pub fn content(&self, tip: &str) -> Option<Content> {
        let files = names(&self.repo, &self.fork, tip)?;
        if files.is_empty() {
            return None;
        }
        let kept: HashSet<Vec<u8>> = added(&self.repo, &self.fork, tip, None)?
            .into_iter()
            .collect();
        // Another commit with the mark of a small one hides among the rest.
        let mut commits = added_by_each(&self.repo, &self.own)?;
        for lines in &mut commits {
            lines.retain(|line| kept.contains(line));
        }
        Some(Content {
            repo: self.repo.clone(),
            fork: self.fork.clone(),
            tip: tip.to_owned(),
            files,
            commits,
            lines: HashMap::new(),
        })
    }

    /// The commits that none of `heads` has nor carried.
    fn left_by(&self, heads: &[&str]) -> Option<HashSet<&str>> {
        // Since the branch left: what was carried came after. One reading gives
        // the history and the copies.
        let mut range = heads.to_vec();
        range.extend(["--not", &self.fork]);
        let mut theirs: HashMap<Mark, Vec<i64>> = HashMap::new();
        let mut there: HashSet<String> = HashSet::new();
        for commit in commits(&self.repo, THEIRS_MAX, &range)? {
            // Its own commit there is no copy of another one.
            if self.own.iter().any(|own| own.id == commit.id) {
                there.insert(commit.id);
            } else {
                theirs.entry(commit.mark).or_default().push(commit.made);
            }
        }
        let left = self
            .own
            .iter()
            .filter(|own| !there.contains(&own.id))
            .filter(|own| {
                // Two that look the same need a copy each. One made before is
                // what this commit was copied from: it took nothing over.
                let copies = theirs.get_mut(&own.mark);
                let copy = copies.and_then(|copies| {
                    let at = copies.iter().position(|made| *made >= own.made)?;
                    Some(copies.swap_remove(at))
                });
                copy.is_none()
            })
            .map(|own| own.id.as_str())
            .collect();
        Some(left)
    }
}

/// What a work changed.
#[derive(Clone, Debug)]
pub struct Content {
    repo: PathBuf,
    fork: String,
    tip: String,
    files: HashSet<String>,
    /// The lines each of its commits added, among those the work itself kept.
    commits: Vec<Vec<Vec<u8>>>,
    /// The lines it added to a file, once they were asked for.
    lines: HashMap<String, Vec<Vec<u8>>>,
}

impl Content {
    /// Whether `tree`, a commit, still has the work: each file it changed is
    /// there as it left it, or with half of the lines it added; and so are the
    /// lines of each of its commits. `false` in doubt: git does not say, or a
    /// file changed since has no line to look for.
    #[must_use]
    pub fn is_in(&mut self, tree: &str) -> bool {
        self.found_in(tree).unwrap_or(false)
    }

    fn found_in(&mut self, tree: &str) -> Option<bool> {
        let since = names(&self.repo, &self.tip, tree)?;
        let differ: Vec<&String> = self.files.intersection(&since).collect();
        // Each file and so each commit is as it was left.
        if differ.is_empty() {
            return Some(true);
        }
        if differ.len() > FILES_MAX {
            return None;
        }
        let there: HashSet<Vec<u8>> = added(&self.repo, &self.fork, tree, None)?
            .into_iter()
            .collect();
        let half = |lines: &[Vec<u8>]| {
            let found = lines.iter().filter(|line| there.contains(*line)).count();
            found * 2 >= lines.len()
        };
        if !self.commits.iter().all(|lines| half(lines)) {
            return Some(false);
        }
        for file in differ {
            if !self.lines.contains_key(file) {
                let lines = added(&self.repo, &self.fork, &self.tip, Some(file))?;
                self.lines.insert(file.clone(), lines);
            }
            let lines = &self.lines[file];
            if lines.is_empty() || !half(lines) {
                return Some(false);
            }
        }
        Some(true)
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
    let own = added(repo, fork, tip, None)?;
    if own.is_empty() {
        return None;
    }
    let theirs: HashSet<Vec<u8>> = added(repo, fork, into, None)?.into_iter().collect();
    let found = own.iter().filter(|line| theirs.contains(*line)).count();
    u8::try_from(found * 100 / own.len()).ok()
}

/// The files that differ between two commits.
fn names(repo: &Path, from: &str, to: &str) -> Option<HashSet<String>> {
    let args = [
        "diff",
        "--name-only",
        "-z",
        "--no-renames",
        "--ignore-submodules=none",
        "--end-of-options",
        from,
        to,
        "--",
    ];
    let out = String::from_utf8(git(repo, &args)?).ok()?;
    let names = out.split('\0').filter(|name| !name.is_empty());
    Some(names.map(str::to_owned).collect())
}

/// The lines `to` has more than `from`, in one `file` or all, without the space
/// around them. Short ones say nothing and are left out.
fn added(repo: &Path, from: &str, to: &str, file: Option<&str>) -> Option<Vec<Vec<u8>>> {
    let only = file.map(|file| format!(":(top,literal){file}"));
    let mut args = vec!["diff"];
    args.extend(PATCH);
    args.extend(["--end-of-options", from, to, "--"]);
    args.extend(only.as_deref());
    let out = patch(repo, &args)?;
    Some(out.split(|b| *b == b'\n').filter_map(plus).collect())
}

/// The lines each of `own` added to its first parent, as [`added`] says them.
fn added_by_each(repo: &Path, own: &[Commit]) -> Option<Vec<Vec<Vec<u8>>>> {
    let mut args = vec![
        "log",
        "--no-walk=unsorted",
        "--diff-merges=first-parent",
        "-p",
    ];
    args.extend(["--no-show-signature", "--no-notes", "--format=%x00%H"]);
    args.extend(PATCH);
    args.extend(own.iter().map(|commit| commit.id.as_str()));
    args.push("--");
    let out = patch(repo, &args)?;
    let mut all: Vec<Vec<Vec<u8>>> = Vec::with_capacity(own.len());
    for line in out.split(|b| *b == b'\n') {
        // No line of a patch starts with a zero.
        if line.starts_with(&[0]) {
            all.push(Vec::new());
        } else if let (Some(lines), Some(line)) = (all.last_mut(), plus(line)) {
            lines.push(line);
        }
    }
    (all.len() == own.len()).then_some(all)
}

/// How a patch is asked for, whatever the person's settings are.
const PATCH: [&str; 6] = [
    "--unified=0",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-renames",
    "--ignore-submodules=all",
];

/// The line this line of a patch adds.
fn plus(line: &[u8]) -> Option<Vec<u8>> {
    let line = line.strip_prefix(b"+")?;
    let line = (!line.starts_with(b"++ ")).then(|| line.trim_ascii())?;
    (line.len() > 3).then(|| line.to_vec())
}

fn patch(repo: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let ended = Runner::git(PathBuf::from("git"), NonZeroUsize::MIN)
        .request(repo, GitCli::DEFAULT_TIMEOUT)
        .args(args)
        .max_stdout(DIFF_MAX)
        .run()
        .ok()?;
    (ended.code == Some(0) && !ended.truncated).then_some(ended.stdout)
}

/// The commits of `range` with their marks, the newest first.
fn commits(repo: &Path, most: usize, range: &[&str]) -> Option<Vec<Commit>> {
    let limit = format!("--max-count={most}");
    let mut args = vec![
        "log",
        "-z",
        &limit,
        "--ignore-missing",
        "--no-show-signature",
        "--no-notes",
        "--no-color",
        "--format=%H %ct %an%x1f%ae%x1f%at%x1f%s",
    ];
    args.extend(range);
    args.push("--");
    let out = git(repo, &args)?;
    let found = out.split(|b| *b == 0).filter(|entry| !entry.is_empty());
    found
        .map(|entry| {
            let mut parts = entry.splitn(3, |b| *b == b' ');
            let mut word = || String::from_utf8(parts.next()?.to_vec()).ok();
            Some(Commit {
                id: word()?,
                made: word()?.parse().ok()?,
                mark: parts.next()?.to_vec(),
            })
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
                .env("GIT_AUTHOR_DATE", &when)
                .env("GIT_COMMITTER_DATE", &when)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        }

        /// Later than every commit made with `commit`.
        fn git(&self, args: &[&str]) -> String {
            self.run(args, 59)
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

    /// The mark is the same both ways, the time is not.
    #[test]
    fn what_a_work_was_copied_from_did_not_take_it_over() {
        let bench = Bench::new();
        bench.git(&["switch", "-q", "-c", "later"]);
        bench.run(&["cherry-pick", "work~1", "work"], 30);
        let by = |tip: &str, head: &str| {
            let carried = Carried::of(bench.0.path(), &["main"], tip).unwrap();
            carried.by(&[head])
        };
        assert_eq!(by("work", "later"), Some(vec![0]));
        assert_eq!(by("later", "work"), None);
    }

    /// What says that it was carried is one thing, that it is still there
    /// another: a copy may be undone, and a mark be that of another commit.
    #[test]
    fn a_work_is_in_a_branch_only_while_its_content_is() {
        let bench = Bench::new();
        let is_in = |tree: &str| {
            let carried = Carried::of(bench.0.path(), &["main"], "work").unwrap();
            (
                carried.by(&[tree]).is_some(),
                carried.content("work").is_some_and(|mut c| c.is_in(tree)),
            )
        };
        assert!(is_in("work").1);
        assert!(!is_in("main").1);
        bench.git(&["switch", "-q", "-c", "next"]);
        bench.git(&["cherry-pick", "work~1", "work"]);
        bench.commit("other", "another line\n", "feat: other", 40);
        assert_eq!(is_in("next"), (true, true));
        // Moved, and written on.
        bench.git(&["mv", "a", "moved"]);
        bench.commit("moved", "first line\n}\nand more\n", "feat: go on", 41);
        assert_eq!(is_in("next"), (true, true));
        // One of the two is undone.
        bench.git(&["rm", "-q", "b"]);
        bench.git(&["commit", "-q", "-m", "revert: b"]);
        assert_eq!(is_in("next"), (true, false));
        // The marks of its commits, on something else.
        bench.git(&["switch", "-q", "main"]);
        bench.git(&["switch", "-q", "-c", "same"]);
        bench.commit("x", "unrelated line\n", "feat: a", 2);
        bench.commit("y", "unrelated too\n", "feat: b", 3);
        assert_eq!(is_in("same"), (true, false));
        // One such commit among real ones, in a file they share.
        bench.git(&["switch", "-q", "work"]);
        bench.commit("b", "second line\nlate line\n", "feat: late", 4);
        bench.git(&["switch", "-q", "main"]);
        bench.git(&["switch", "-q", "-c", "mixed"]);
        bench.git(&["cherry-pick", "work~2", "work~1"]);
        bench.commit("z", "nothing of it\n", "feat: late", 4);
        assert_eq!(is_in("mixed"), (true, false));
    }

    /// Only removing something leaves no line to look for.
    #[test]
    fn a_removal_is_in_a_branch_while_the_file_stays_away() {
        let bench = Bench::new();
        bench.git(&["switch", "-q", "work"]);
        bench.git(&["rm", "-q", "start"]);
        bench.git(&["commit", "-q", "-m", "chore: remove"]);
        bench.git(&["switch", "-q", "-c", "next"]);
        bench.commit("other", "another line\n", "feat: other", 40);
        let is_in = || {
            let carried = Carried::of(bench.0.path(), &["main"], "work").unwrap();
            carried.content("work").is_some_and(|mut c| c.is_in("next"))
        };
        assert!(is_in());
        bench.commit("start", "start\n", "revert: put it back", 41);
        assert!(!is_in());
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
