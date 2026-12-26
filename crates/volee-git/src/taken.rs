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
pub(crate) const OWN_MAX: usize = 500;

/// How many commits of the others are read, the newest first. Their patches are
/// not: this is cheap.
const THEIRS_MAX: usize = 5_000;

/// A longer diff is not counted, in bytes.
const DIFF_MAX: usize = 32 * 1024 * 1024;

/// Who wrote a commit, when to the second, and its subject.
type Mark = Vec<u8>;

#[derive(Clone, Debug)]
pub(crate) struct Commit {
    id: String,
    /// When this very commit was made, in seconds: a copy keeps the mark, and is
    /// made later.
    made: i64,
    pub(crate) parents: Vec<String>,
    mark: Mark,
}

/// The commits of a branch that its bases do not have.
#[derive(Clone, Debug)]
pub struct Carried {
    repo: PathBuf,
    /// Where it left all its bases.
    fork: String,
    /// Where it left the last of them: what is its own is counted from there.
    start: String,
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
        Some(Self {
            repo: repo.to_owned(),
            fork: word(repo, &fork)?,
            start: start_of(repo, bases, tip)?,
            own,
        })
    }

    /// Which of `heads`, whole commit ids, took it over, as positions: together they
    /// have every one of its commits. `None` when one of the commits is in none
    /// of them, or when git does not answer.
    #[must_use]
    pub fn by(&self, heads: &[&str]) -> Option<Vec<usize>> {
        let among = self.among(heads)?;
        let mut left: HashSet<&str> = self.own.iter().map(|own| own.id.as_str()).collect();
        let mut who = Vec::new();
        for at in 0..heads.len() {
            let missing = among.left_by(at)?;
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

    /// The commits of `heads`, whole ids, to say what each of them has. `None` when one
    /// of the commits is in none of them, or when git does not answer.
    #[must_use]
    pub fn among<'a>(&'a self, heads: &'a [&'a str]) -> Option<Among<'a>> {
        if heads.is_empty() {
            return None;
        }
        // Read for all at once: most of the time nobody took it.
        let theirs = self.since(heads)?;
        if !self.left(&theirs).is_empty() {
            return None;
        }
        // Cut, it does not say which commits are in which head.
        let cut = theirs.len() >= THEIRS_MAX;
        Some(Among {
            carried: self,
            heads,
            theirs: (!cut).then_some(theirs),
        })
    }

    /// What the work left at `tip`, to be looked for in other commits. Read
    /// once: it takes several calls to git. `None` when git does not say, or
    /// when nothing is left of it, which cannot be found.
    #[must_use]
    pub fn content(&self, tip: &str) -> Option<Content> {
        let files: HashSet<Vec<u8>> = differ(&self.repo, &self.start, tip)?.into_keys().collect();
        if files.is_empty() {
            return None;
        }
        let kept: HashSet<Vec<u8>> = added(&self.repo, &self.start, tip)?.into_iter().collect();
        let tree = states(&self.repo, tip)?;
        let mut commits = changes(&self.repo, &self.own)?;
        let patch = patch_of_each(&self.repo, &self.own, MergePatch::SinceFirst)?;
        for edit in edits(&patch) {
            // One header for each commit comes before its edits.
            let commit = commits.get_mut(edit.commit.checked_sub(1)?)?;
            let kept = kept.contains(edit.line);
            if edit.added {
                commit.rewritten |= !kept;
                if kept {
                    commit.added.push(edit.line.to_vec());
                }
            } else if !commit.merge && !kept {
                let line = (edit.file.to_vec(), edit.line.to_vec());
                commit.removed.push(line);
            }
        }
        for commit in &mut commits {
            // What the work itself took back is not looked for.
            commit
                .files
                .retain(|file| tree.get(&file.path) != file.before.as_ref());
        }
        Some(Content {
            repo: self.repo.clone(),
            start: self.start.clone(),
            tip: tip.to_owned(),
            files,
            tree,
            commits,
        })
    }

    /// The commits of `heads` since the branch left: what was carried came
    /// after. One reading gives the history and the copies.
    fn since(&self, heads: &[&str]) -> Option<Vec<Commit>> {
        let mut range = heads.to_vec();
        range.extend(["--not", &self.fork]);
        commits(&self.repo, THEIRS_MAX, &range)
    }

    /// The commits that `theirs` neither have nor carried.
    fn left<'c>(&self, theirs: impl IntoIterator<Item = &'c Commit>) -> HashSet<&str> {
        let own: HashSet<&str> = self.own.iter().map(|own| own.id.as_str()).collect();
        let mut copies: HashMap<&Mark, Vec<i64>> = HashMap::new();
        let mut there: HashSet<&str> = HashSet::new();
        for commit in theirs {
            // Its own commit there is no copy of another one.
            if own.contains(commit.id.as_str()) {
                there.insert(&commit.id);
            } else {
                copies.entry(&commit.mark).or_default().push(commit.made);
            }
        }
        self.own
            .iter()
            .filter(|own| !there.contains(own.id.as_str()))
            .filter(|own| {
                // Two that look the same need a copy each. One made before is
                // what this commit was copied from: it took nothing over.
                let copy = copies.get_mut(&own.mark).and_then(|copies| {
                    let at = copies.iter().position(|made| *made >= own.made)?;
                    Some(copies.swap_remove(at))
                });
                copy.is_none()
            })
            .map(|own| own.id.as_str())
            .collect()
    }
}

/// The commits that some heads have since a branch left, read once.
#[derive(Clone, Debug)]
pub struct Among<'a> {
    carried: &'a Carried,
    heads: &'a [&'a str],
    /// `None` when there are too many: each head is then read on its own.
    theirs: Option<Vec<Commit>>,
}

impl Among<'_> {
    /// Whether the head at this position has every commit alone. `false` when
    /// git does not answer.
    #[must_use]
    pub fn has_all(&self, at: usize) -> bool {
        self.left_by(at).is_some_and(|left| left.is_empty())
    }

    /// The commits that the head at this position neither has nor carried.
    fn left_by(&self, at: usize) -> Option<HashSet<&str>> {
        let head = *self.heads.get(at)?;
        let Some(theirs) = &self.theirs else {
            return Some(self.carried.left(&self.carried.since(&[head])?));
        };
        let known: HashMap<&str, &Commit> =
            theirs.iter().map(|one| (one.id.as_str(), one)).collect();
        let mut reached = HashSet::new();
        let mut next = vec![head];
        while let Some(id) = next.pop() {
            // One that is not known is from before the branch left.
            if let Some(commit) = known.get(id)
                && reached.insert(id)
            {
                next.extend(commit.parents.iter().map(String::as_str));
            }
        }
        let has = theirs
            .iter()
            .filter(|one| reached.contains(one.id.as_str()));
        Some(self.carried.left(has))
    }
}

/// The mode and the object of a file.
type State = String;

/// A file that a commit changed.
#[derive(Clone, Debug)]
pub(crate) struct Changed {
    pub(crate) path: Vec<u8>,
    /// `None` when there was no such file.
    before: Option<State>,
    after: Option<State>,
}

/// What one commit of a work did, as far as the work kept it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Own {
    /// A merge brings the work of others: only its lines are looked for.
    merge: bool,
    pub(crate) files: Vec<Changed>,
    /// The lines it added.
    added: Vec<Vec<u8>>,
    /// The lines it removed, with their file as the patch names it.
    removed: Vec<(Vec<u8>, Vec<u8>)>,
    /// Whether the work wrote again some of the lines it added.
    rewritten: bool,
}

/// What a work changed.
#[derive(Clone, Debug)]
pub struct Content {
    repo: PathBuf,
    start: String,
    tip: String,
    files: HashSet<Vec<u8>>,
    /// Every file, as the work left it.
    tree: HashMap<Vec<u8>, State>,
    commits: Vec<Own>,
}

/// Another commit, seen from a work.
struct Seen<'a> {
    tree: &'a HashMap<Vec<u8>, State>,
    /// The files that are not as the work left them.
    since: HashMap<Vec<u8>, Option<State>>,
    /// The lines it has and that were not there when the work started.
    lines: HashSet<Vec<u8>>,
    /// The lines each file has and that the work did not leave there.
    back: HashSet<(Vec<u8>, Vec<u8>)>,
}

impl Content {
    /// Whether `tree`, a commit, still has the work: each of its commits is
    /// there. One file says nothing, whoever took the work over may have
    /// written it again. `false` in doubt: git does not say, or nothing tells
    /// whether a commit is there.
    #[must_use]
    pub fn is_in(&self, tree: &str) -> bool {
        self.found_in(tree).unwrap_or(false)
    }

    fn found_in(&self, tree: &str) -> Option<bool> {
        let since = differ(&self.repo, &self.tip, tree)?;
        // Each file and so each commit is as it was left.
        if !self.files.iter().any(|file| since.contains_key(file)) {
            return Some(true);
        }
        let lines = added(&self.repo, &self.start, tree)?.into_iter().collect();
        let patch = patch_between(&self.repo, &self.tip, tree, &[])?;
        let back = edits(&patch)
            .filter(|edit| edit.added)
            .map(|edit| (edit.file.to_vec(), edit.line.to_vec()))
            .collect();
        let seen = Seen {
            tree: &self.tree,
            since,
            lines,
            back,
        };
        Some(self.commits.iter().all(|commit| commit.is_in(&seen)))
    }
}

impl Seen<'_> {
    fn state(&self, path: &[u8]) -> Option<&State> {
        match self.since.get(path) {
            Some(state) => state.as_ref(),
            None => self.tree.get(path),
        }
    }
}

impl Own {
    fn is_in(&self, seen: &Seen) -> bool {
        let found = self.added.iter().filter(|line| seen.lines.contains(*line));
        if found.count() * 2 < self.added.len() {
            return false;
        }
        if self.merge || self.files.is_empty() {
            return true;
        }
        // All its files are as they were before it: it was undone, unless what
        // it wrote in a new file is in another one now.
        let moved = !self.added.is_empty() && self.files.iter().any(|file| file.before.is_none());
        let undone = |file: &Changed| seen.state(&file.path) == file.before.as_ref();
        if !moved && self.files.iter().all(undone) {
            return false;
        }
        // Half of what it removed is back: in its file or, when one of its files
        // has another name since, in any.
        let gone = |file: &Changed| file.after.is_some() && seen.state(&file.path).is_none();
        let renamed = self.files.iter().any(gone);
        let anywhere: HashSet<&[u8]> = if renamed {
            seen.back.iter().map(|(_, line)| line.as_slice()).collect()
        } else {
            HashSet::new()
        };
        let is_back = |line: &&(Vec<u8>, Vec<u8>)| {
            seen.back.contains(*line) || anywhere.contains(line.1.as_slice())
        };
        let back = self.removed.iter().filter(is_back);
        if !self.removed.is_empty() && back.count() * 2 >= self.removed.len() {
            return false;
        }
        if !self.added.is_empty() || !self.removed.is_empty() {
            return true;
        }
        // No line tells: each file must, by its mode or as a whole.
        self.files.iter().all(|file| {
            let now = seen.state(&file.path);
            let mode =
                |state: Option<&State>| state.and_then(|s| s.split(' ').next().map(str::to_owned));
            let as_left = now == seen.tree.get(&file.path) || now == file.after.as_ref();
            let (before, after) = (mode(file.before.as_ref()), mode(file.after.as_ref()));
            let changed_mode = before.is_some() && after.is_some() && before != after;
            as_left || self.rewritten || (changed_mode && mode(now) == after)
        })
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

/// Where `tip` left its bases last: work that started from a release which is
/// not in the default branch does not count what that release did.
fn start_of(repo: &Path, bases: &[&str], tip: &str) -> Option<String> {
    let left = |base: &&str| word(repo, &["merge-base", base, tip]);
    let left = bases.iter().map(left).collect::<Option<Vec<_>>>()?;
    let mut last = vec!["merge-base", "--independent"];
    last.extend(left.iter().map(String::as_str));
    word(repo, &last)
}

/// The first line git answers.
fn word(repo: &Path, args: &[&str]) -> Option<String> {
    let out = String::from_utf8(git(repo, args)?).ok()?;
    out.lines().next().map(|line| line.trim().to_owned())
}

/// The files that differ between two commits, as they are in the second.
fn differ(repo: &Path, from: &str, to: &str) -> Option<HashMap<Vec<u8>, Option<State>>> {
    let mut args = vec!["diff"];
    args.extend(RAW);
    args.extend(["--end-of-options", from, to, "--"]);
    let out = git(repo, &args)?;
    let mut files = HashMap::new();
    let mut parts = out.split(|b| *b == 0);
    while let Some(part) = parts.next() {
        if !part.is_empty() {
            let file = changed(part, parts.next()?)?;
            files.insert(file.path, file.after);
        }
    }
    Some(files)
}

/// Every file of a commit.
fn states(repo: &Path, commit: &str) -> Option<HashMap<Vec<u8>, State>> {
    let args = ["ls-tree", "-r", "-z", "--full-tree", commit];
    let out = git(repo, &args)?;
    let files = out.split(|b| *b == 0).filter(|entry| !entry.is_empty());
    files
        .map(|entry| {
            let tab = entry.iter().position(|b| *b == b'\t')?;
            let mut words = std::str::from_utf8(&entry[..tab]).ok()?.split(' ');
            let (mode, _, id) = (words.next()?, words.next()?, words.next()?);
            Some((entry[tab + 1..].to_vec(), format!("{mode} {id}")))
        })
        .collect()
}

/// What each of `own` changed in the files, without its lines.
pub(crate) fn changes(repo: &Path, own: &[Commit]) -> Option<Vec<Own>> {
    let mut args = vec!["log", "--no-walk=unsorted", "--no-diff-merges", "--root"];
    args.extend(["--no-show-signature", "--no-notes", "--format=%H %P"]);
    args.extend(RAW);
    args.extend(own.iter().map(|commit| commit.id.as_str()));
    args.push("--");
    let out = git(repo, &args)?;
    let mut all: Vec<Own> = Vec::with_capacity(own.len());
    let mut parts = out.split(|b| *b == 0);
    while let Some(part) = parts.next() {
        let part = part.trim_ascii_start();
        if part.starts_with(b":") {
            let file = changed(part, parts.next()?)?;
            all.last_mut()?.files.push(file);
        } else if !part.is_empty() {
            let parents = part.split(|b| *b == b' ').skip(1);
            all.push(Own {
                merge: parents.count() > 1,
                ..Own::default()
            });
        }
    }
    (all.len() == own.len()).then_some(all)
}

/// One file of a raw diff.
fn changed(entry: &[u8], path: &[u8]) -> Option<Changed> {
    let entry = std::str::from_utf8(entry).ok()?.strip_prefix(':')?;
    let mut words = entry.split(' ');
    let (from, to) = (words.next()?, words.next()?);
    let (before, after) = (words.next()?, words.next()?);
    let state = |mode: &str, id: &str| (mode != "000000").then(|| format!("{mode} {id}"));
    Some(Changed {
        path: path.to_vec(),
        before: state(from, before),
        after: state(to, after),
    })
}

/// The lines `to` has more than `from`, without the space around them. Short
/// ones say nothing and are left out.
fn added(repo: &Path, from: &str, to: &str) -> Option<Vec<Vec<u8>>> {
    let out = patch_between(repo, from, to, &[])?;
    let lines = edits(&out).filter(|edit| edit.added);
    Some(lines.map(|edit| edit.line.to_vec()).collect())
}

/// The patch of `files`, of all of them when it is empty.
pub(crate) fn patch_between(repo: &Path, from: &str, to: &str, files: &[&str]) -> Option<Vec<u8>> {
    let files: Vec<_> = files.iter().map(|f| format!(":(top,literal){f}")).collect();
    let mut args = vec!["diff"];
    args.extend(PATCH);
    args.extend(["--end-of-options", from, to, "--"]);
    args.extend(files.iter().map(String::as_str));
    patch(repo, &args)
}

/// What is shown of a merge.
#[derive(Clone, Copy, Debug)]
pub(crate) enum MergePatch {
    /// What it changed since its first parent: what it brought too.
    SinceFirst,
    /// Only what differs from what git would have merged.
    ItsOwn,
}

/// What each of `own` changed, after a line that starts with a zero.
pub(crate) fn patch_of_each(repo: &Path, own: &[Commit], merges: MergePatch) -> Option<Vec<u8>> {
    let mut args = vec![
        "log",
        "--no-walk=unsorted",
        match merges {
            MergePatch::SinceFirst => "--diff-merges=first-parent",
            MergePatch::ItsOwn => "--diff-merges=remerge",
        },
        "--root",
        "-p",
    ];
    args.extend(["--no-show-signature", "--no-notes", "--format=%x00%H"]);
    args.extend(PATCH);
    args.extend(own.iter().map(|commit| commit.id.as_str()));
    args.push("--");
    patch(repo, &args)
}

/// How a patch is asked for, whatever the person's settings are.
const PATCH: [&str; 9] = [
    "--unified=0",
    "--inter-hunk-context=0",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-renames",
    "--ignore-submodules=all",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

/// How the files that changed are asked for.
const RAW: [&str; 5] = [
    "--raw",
    "--no-abbrev",
    "-z",
    "--no-renames",
    "--ignore-submodules=none",
];

/// A line that a patch adds or removes.
pub(crate) struct Edit<'a> {
    /// How many commits were announced before it.
    pub(crate) commit: usize,
    /// The file, as patches name it: a rare name is quoted, always the same way.
    pub(crate) file: &'a [u8],
    pub(crate) added: bool,
    /// Without the space around it.
    pub(crate) line: &'a [u8],
}

/// The lines of a patch without context, but for the short ones.
pub(crate) fn edits(patch: &[u8]) -> impl Iterator<Item = Edit<'_>> {
    let mut commit = 0;
    let (mut from, mut to): (&[u8], &[u8]) = (b"", b"");
    // What is left of the hunk: a line of it may look like a header.
    let (mut less, mut more) = (0_usize, 0_usize);
    patch.split(|b| *b == b'\n').filter_map(move |line| {
        let (added, line) = match line.split_first()? {
            (b'-', rest) if less > 0 => {
                less -= 1;
                (false, rest)
            }
            (b'+', rest) if more > 0 => {
                more -= 1;
                (true, rest)
            }
            (0, _) => {
                commit += 1;
                return None;
            }
            _ => {
                if let Some(name) = line.strip_prefix(b"--- ") {
                    from = unprefixed(name, b"a/");
                } else if let Some(name) = line.strip_prefix(b"+++ ") {
                    to = unprefixed(name, b"b/");
                } else if let Some(sizes) = line.strip_prefix(b"@@ -") {
                    (less, more) = hunk(sizes).unwrap_or_default();
                }
                return None;
            }
        };
        let line = line.trim_ascii();
        (line.len() > 3).then_some(Edit {
            commit,
            file: if added { to } else { from },
            added,
            line,
        })
    })
}

/// The name of a file in the header of a patch, the same on both sides.
fn unprefixed<'a>(name: &'a [u8], prefix: &[u8]) -> &'a [u8] {
    let quoted = name.strip_prefix(b"\"").unwrap_or(name);
    quoted.strip_prefix(prefix).unwrap_or(name)
}

/// How many lines a hunk removes and adds, from `1,2 +3,4 @@`.
fn hunk(sizes: &[u8]) -> Option<(usize, usize)> {
    let mut words = sizes.split(|b| *b == b' ');
    let mut size = || {
        let word = std::str::from_utf8(words.next()?).ok()?;
        word.split_once(',')
            .map_or(Some(1), |(_, size)| size.parse().ok())
    };
    Some((size()?, size()?))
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
pub(crate) fn commits(repo: &Path, most: usize, range: &[&str]) -> Option<Vec<Commit>> {
    let limit = format!("--max-count={most}");
    let mut args = vec![
        "log",
        "-z",
        &limit,
        "--ignore-missing",
        "--no-show-signature",
        "--no-notes",
        "--no-color",
        "--format=%H %ct %P%x1f%an%x1f%ae%x1f%at%x1f%s",
    ];
    args.extend(range);
    args.push("--");
    let out = git(repo, &args)?;
    let found = out.split(|b| *b == 0).filter(|entry| !entry.is_empty());
    found
        .map(|entry| {
            let end = entry.iter().position(|b| *b == 0x1f)?;
            let words = std::str::from_utf8(&entry[..end]).ok()?;
            let mut words = words.split_whitespace().map(str::to_owned);
            Some(Commit {
                id: words.next()?,
                made: words.next()?.parse().ok()?,
                parents: words.collect(),
                mark: entry[end + 1..].to_vec(),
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

        fn ids(&self, names: &[&str]) -> Vec<&'static str> {
            let id = |name: &&str| &*self.git(&["rev-parse", name]).leak();
            names.iter().map(id).collect()
        }

        fn by(&self, heads: &[&str]) -> Option<Vec<usize>> {
            Carried::of(self.0.path(), &["main"], "work")?.by(&self.ids(heads))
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
            carried.by(&bench.ids(&[head]))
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
                carried.by(&bench.ids(&[tree])).is_some(),
                carried.content("work").is_some_and(|c| c.is_in(tree)),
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
            carried.content("work").is_some_and(|c| c.is_in("next"))
        };
        assert!(is_in());
        bench.commit("start", "start\n", "revert: put it back", 41);
        assert!(!is_in());
    }

    impl Bench {
        fn write(&self, file: &str, text: &str) {
            std::fs::write(self.0.path().join(file), text).unwrap();
        }

        fn save(&self, subject: &str) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", subject]);
        }

        /// Whether `tree` has the work of `work`, whose commits it carried.
        fn has(&self, bases: &[&str], tree: &str) -> bool {
            let carried = Carried::of(self.0.path(), bases, "work").unwrap();
            assert!(carried.by(&self.ids(&[tree])).is_some(), "it looks carried");
            carried.content("work").is_some_and(|c| c.is_in(tree))
        }

        /// `work` with a file of ten lines, then `change` in another commit;
        /// and `next`, which carried both.
        fn carried_after(change: impl Fn(&Self)) -> Self {
            let bench = Self::new();
            bench.commit("before", &ten("old"), "chore: before", 5);
            bench.git(&["switch", "-q", "-C", "work", "main"]);
            bench.commit("f", &ten("new"), "feat: f", 6);
            change(&bench);
            bench.git(&["add", "-A"]);
            bench.run(&["commit", "-q", "-m", "fix: change"], 7);
            bench.git(&["switch", "-q", "-c", "next", "main"]);
            bench.git(&["cherry-pick", "work~1", "work"]);
            bench
        }
    }

    type Change<'a> = &'a dyn Fn(&Bench);

    fn ten(word: &str) -> String {
        use std::fmt::Write as _;
        (0..10).fold(String::new(), |mut text, n| {
            writeln!(text, "a {word} line {n}").unwrap();
            text
        })
    }

    /// One file written again, or left out, says nothing of the commits.
    #[test]
    fn a_large_work_is_there_though_one_of_its_files_is_not() {
        let bench = Bench::carried_after(|bench| {
            bench.write("g", &ten("more"));
            bench.write("setting", "version one\n");
            bench.write("cache", "\0\u{1}\u{2}");
        });
        assert!(bench.has(&["main"], "next"));
        bench.write("setting", "version two\n");
        bench.git(&["rm", "-q", "-f", "cache"]);
        bench.save("chore: release");
        assert!(bench.has(&["main"], "next"));
        // Not when a whole commit is gone.
        bench.git(&["rm", "-q", "-f", "g", "setting"]);
        bench.save("revert: change");
        assert!(!bench.has(&["main"], "next"));
    }

    /// `main` took the release as one commit: its files are not of the work.
    #[test]
    fn what_a_work_started_from_is_not_counted_as_its_own() {
        let bench = Bench::new();
        bench.git(&["switch", "-q", "-c", "release"]);
        bench.commit("theirs", &ten("released"), "feat: theirs", 5);
        bench.write("start", "started again\n");
        bench.save("feat: start again");
        bench.git(&["switch", "-q", "-C", "work"]);
        bench.commit("mine", &ten("own"), "feat: mine", 6);
        // One line, that the release has too.
        bench.commit("small", "a released line 3\n", "feat: small", 7);
        bench.git(&["switch", "-q", "main"]);
        bench.git(&["merge", "-q", "--squash", "release"]);
        bench.save("Release (#1)");
        bench.write("theirs", "all of it went\n");
        bench.write("start", "and again\n");
        bench.save("feat: go on");
        bench.git(&["switch", "-q", "-c", "next"]);
        bench.git(&["cherry-pick", "work~1", "work"]);
        assert!(bench.has(&["release", "main"], "next"));
        // The line of the release does not stand for that of the work.
        bench.git(&["revert", "--no-edit", "HEAD"]);
        bench.write("theirs", &ten("released"));
        bench.save("feat: theirs is back");
        assert!(!bench.has(&["release", "main"], "next"));
    }

    /// No added line says that these are gone: a removal, a mode, an image.
    #[test]
    fn a_commit_that_added_no_line_and_was_undone_took_nothing_over() {
        use std::os::unix::fs::PermissionsExt as _;
        let less = |word: &str| ten(word).replace(&format!("a {word} line 3\n"), "");
        let executable = |bench: &Bench, file: &str| {
            let path = bench.0.path().join(file);
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let changes: [(&str, Change); 7] = [
            ("lines of its own", &|bench| bench.write("f", &less("new"))),
            ("lines of others", &|bench| {
                bench.write("before", &less("old"));
            }),
            ("a mode of its own", &|bench| executable(bench, "f")),
            ("a mode", &|bench| executable(bench, "before")),
            ("an image", &|bench| {
                bench.write("image", "\0\u{1}\u{2}");
            }),
            ("a file", &|bench| {
                std::fs::remove_file(bench.0.path().join("start")).unwrap();
            }),
            ("a short line", &|bench| bench.write("short", "1\n")),
        ];
        for (what, change) in changes {
            let bench = Bench::carried_after(change);
            assert!(bench.has(&["main"], "next"), "{what}");
            bench.commit("other", "another line\n", "feat: other", 40);
            assert!(bench.has(&["main"], "next"), "{what}, and more");
            // Its file went on, where that still says something.
            if !["an image", "a file", "a short line"].contains(&what) {
                for file in ["f", "before"] {
                    let text = std::fs::read_to_string(bench.0.path().join(file)).unwrap();
                    bench.write(file, &format!("{text}and it goes on\n"));
                }
                bench.save("feat: go on");
                assert!(bench.has(&["main"], "next"), "{what}, and its file went on");
            }
            bench.git(&["revert", "--no-edit", ":/fix: change"]);
            assert!(!bench.has(&["main"], "next"), "{what}, undone");
        }
    }

    /// The name under which its lines came back is not the one they left.
    #[test]
    fn a_removal_undone_in_a_file_that_was_then_renamed_took_nothing_over() {
        let less = ten("old").replace("a old line 3\n", "");
        let bench = Bench::carried_after(|bench| bench.write("before", &less));
        bench.git(&["mv", "before", "after"]);
        bench.save("refactor: rename");
        assert!(bench.has(&["main"], "next"), "still removed");
        bench.write("after", &ten("old"));
        bench.save("fix: put it back");
        assert!(!bench.has(&["main"], "next"));
    }

    /// What the work itself wrote again, or took back, is not looked for.
    #[test]
    fn a_commit_that_the_work_went_over_again_is_not_missed() {
        let bench = Bench::carried_after(|bench| bench.write("f", &ten("last")));
        assert!(bench.has(&["main"], "next"));
        bench.write("f", &format!("{}and more\n", ten("last")));
        bench.save("feat: go on");
        assert!(bench.has(&["main"], "next"));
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

    /// They are read once for all: what one of them has is not said of another.
    #[test]
    fn each_branch_is_told_from_the_others() {
        let bench = Bench::new();
        bench.git(&["switch", "-q", "-c", "copied"]);
        bench.git(&["cherry-pick", "work~1", "work"]);
        bench.git(&["branch", "half", "copied~1"]);
        bench.git(&["switch", "-q", "-c", "other", "main"]);
        bench.commit("other", "other\n", "feat: other", 40);
        bench.git(&["switch", "-q", "-c", "merged"]);
        bench.git(&["merge", "-q", "--no-ff", "-m", "take both", "copied"]);
        let heads = bench.ids(&["other", "half", "merged", "work", "copied"]);
        let carried = Carried::of(bench.0.path(), &["main"], "work").unwrap();
        let among = carried.among(&heads).unwrap();
        // Read on its own, each says the same.
        let alone = Among {
            theirs: None,
            ..among.clone()
        };
        for among in [&among, &alone] {
            let all: Vec<bool> = (0..6).map(|at| among.has_all(at)).collect();
            assert_eq!(all, [false, false, true, true, true, false]);
        }
        assert!(carried.among(&heads[..2]).is_none());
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
