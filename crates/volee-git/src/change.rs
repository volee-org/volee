//! A change read as a pull request is read (ADR 0086): the tree of the files
//! between two commits, and the diff of one of them.
//!
//! The tree is one `git diff` (`--raw` and `--numstat` together): every file
//! with how it changed, its two contents, its modes and its counts. Then one
//! `git check-attr` per few hundred files says which ones `.gitattributes`
//! marks generated, read at the commit and not in the worktree. The diff of a
//! file is read when it is asked, and cut where the caller says.
//!
//! Nothing here writes, and the worktree is never read for the change itself:
//! the change is of commits. With [`TreeQuery::worktree`], one `git status`
//! says which files differ there, so that an edit that is in no commit is said.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use volee_core::change::{
    ChangeTree, FileChange, FileDiff, Hunk, Kind, Limits, Line, LineKind, ModeChange, Rest, Status,
};
use volee_core::reading::{self, GENERATED_ATTRIBUTES, Marked, Tables};
use volee_core::words;

use crate::command::Completed;
use crate::error::GitError;
use crate::{GitCli, parse::ParseError};

/// How many paths one `git check-attr` is asked about.
const ATTRIBUTES_AT_ONCE: usize = 400;

/// What the tree of a change is asked with.
#[derive(Clone, Copy, Debug)]
pub struct TreeQuery<'a> {
    /// The branch the work goes into, as it is named.
    pub base: &'a str,
    /// The commit, or the branch, the change ends at.
    pub to: &'a str,
    /// A commit already read: the change is then only what came after it.
    pub since: Option<&'a str>,
    /// Also say which files differ in the worktree at `dir`, when it is at
    /// the commit the change ends at.
    pub worktree: bool,
    /// Count the lines added and removed in each file. It is most of the
    /// time a large change takes: without it the tree comes ten times
    /// sooner, and says that it is not counted.
    pub counts: bool,
}

/// What the diff of one file is asked with.
#[derive(Clone, Copy, Debug)]
pub struct FileQuery<'a> {
    /// The commit the diff starts from, as the tree gave it.
    pub from: &'a str,
    /// The commit it ends at, as the tree gave it.
    pub to: &'a str,
    /// The path of the file, as the tree gave it.
    pub path: &'a str,
    /// The first line to give, counted over the lines of every hunk.
    pub offset: u32,
    /// How many lines to give at most; `None` for all of them.
    pub lines: Option<u32>,
    /// Lines shown around each change; `None` for git's own.
    pub context: Option<u32>,
}

impl GitCli {
    /// The commit a change of `to` against `base` starts from: their merge
    /// base.
    ///
    /// # Errors
    ///
    /// When git does not answer, or when the two share no history.
    pub fn change_start(&self, dir: &Path, base: &str, to: &str) -> Result<String, GitError> {
        self.merge_base(dir, base, to)?
            .ok_or_else(|| GitError::UnknownRevision {
                revision: format!("{base} (no history in common with {to})"),
            })
    }

    /// How many commits `to` has after `from`: 0 when they are the same one.
    /// `None` when `from` is not in the history of `to`, or is a commit git
    /// does not know any more.
    ///
    /// # Errors
    ///
    /// When git does not answer, or does not know `to`.
    pub fn commits_after(&self, dir: &Path, from: &str, to: &str) -> Result<Option<u32>, GitError> {
        if from == to {
            return Ok(Some(0));
        }
        if self.commit_of(dir, from)?.is_none() || !self.is_ancestor(dir, from, to)? {
            return Ok(None);
        }
        self.count_commits(dir, to, Some(from)).map(Some)
    }

    /// The tree of a change: its files in reading order, each with its group
    /// and its counts.
    ///
    /// # Errors
    ///
    /// When git does not answer, or names no commit for the base or the end.
    pub fn change_tree(
        &self,
        dir: &Path,
        query: &TreeQuery<'_>,
        tables: &Tables,
        limits: Limits,
    ) -> Result<ChangeTree, GitError> {
        let to = self
            .commit_of(dir, query.to)?
            .ok_or_else(|| GitError::UnknownRevision {
                revision: query.to.to_owned(),
            })?;
        let from = match query.since {
            Some(since) => {
                self.commit_of(dir, since)?
                    .ok_or_else(|| GitError::UnknownRevision {
                        revision: since.to_owned(),
                    })?
            }
            None => self.change_start(dir, query.base, &to)?,
        };
        let listed = self
            .git(dir)
            .args(["diff", "--raw", "-z", "--no-abbrev", "-M"])
            .args(query.counts.then_some("--numstat"))
            .args(["--no-ext-diff", "--no-textconv", "--no-color"])
            .args(["--end-of-options", &from, &to])
            .run()?
            .success()?;
        let mut notes = warnings(&listed);
        let mut files = listed.parse(entries)?;
        let most = limits.files as usize;
        let left_out = files.len().saturating_sub(most);
        if left_out > 0 {
            files.truncate(most);
            notes.push(format!(
                "{left_out} files are not listed: volee lists {most} at most"
            ));
        }
        let marked = self.generated(dir, &to, files.iter().map(|file| file.path.as_str()))?;
        for file in &mut files {
            let marked = marked.get(&file.path).copied().unwrap_or_default();
            (file.group, file.reason) = tables.group_of(&file.path, marked);
        }
        let mut uncommitted = Vec::new();
        if query.worktree {
            match self.differs(dir, &to) {
                Ok(Some(edited)) => {
                    let mut left: BTreeSet<String> = edited;
                    for file in &mut files {
                        file.edited = left.remove(&file.path);
                    }
                    uncommitted = left.into_iter().collect();
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::debug!(%error, "the worktree could not be compared");
                    notes.push("volee could not read what is edited in the worktree".to_owned());
                }
            }
        }
        let (files, groups, mut counts) = reading::arrange(files);
        counts.edited += u32::try_from(uncommitted.len()).unwrap_or(u32::MAX);
        Ok(ChangeTree {
            base: query.base.to_owned(),
            from,
            to,
            since: query.since.is_some(),
            uncounted: !query.counts,
            folders_folded: files.len() > limits.files_unfolded as usize,
            files,
            groups,
            counts,
            left_out: u32::try_from(left_out).unwrap_or(u32::MAX),
            notes,
            uncommitted,
            limits,
            // What the person approved is not git's to say.
            approved: None,
            // Nor whether an approval could keep what is not committed.
            not_committed: volee_core::change::NotCommitted::default(),
        })
    }

    /// The diff of one file of a change, from the line `query.offset` on and
    /// for `query.lines` lines at most. `None` when that file is not in the
    /// change.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn change_file(
        &self,
        dir: &Path,
        query: &FileQuery<'_>,
        tables: &Tables,
        limits: Limits,
    ) -> Result<Option<FileDiff>, GitError> {
        // The whole change again, without its counts: only that way does git
        // look for the file this one was renamed from.
        let listed = self
            .git(dir)
            .args(["diff", "--raw", "-z", "--no-abbrev", "-M", "--no-color"])
            .args(["--end-of-options", query.from, query.to])
            .run()?
            .success()?;
        let found = listed.parse(entries)?;
        let Some(mut file) = found.into_iter().find(|file| file.path == query.path) else {
            return Ok(None);
        };
        let marked = self.generated(dir, query.to, std::iter::once(file.path.as_str()))?;
        let marked = marked.get(&file.path).copied().unwrap_or_default();
        (file.group, file.reason) = tables.group_of(&file.path, marked);

        let context = query.context.map(|lines| format!("-U{lines}"));
        // The path is a name, never a pattern.
        let patch = self
            .git(dir)
            .args(["--literal-pathspecs", "diff", "--no-color", "-M"])
            .args(["--no-ext-diff", "--no-textconv"])
            .args(context.as_deref())
            .args(["--end-of-options", query.from, query.to, "--"])
            .args(file.old_path.as_deref())
            .arg(&file.path)
            .max_stdout(limits.diff_bytes as usize)
            .run()?
            .success()?;
        let mut read = patch_of(&patch.stdout, patch.truncated);
        let mut notes = Vec::new();
        if read.binary {
            file.binary = true;
            notes.push("a binary file: there are no lines to show".to_owned());
        }
        file.added = (!file.binary).then_some(read.added);
        file.removed = (!file.binary).then_some(read.removed);
        if let Some(mode) = &file.mode {
            let only = if read.hunks.is_empty() && !read.binary {
                "only its mode changed"
            } else {
                "its mode changed"
            };
            notes.push(format!("{only}: {} to {}", mode.old, mode.new));
        }
        if matches!(file.status, Status::Renamed | Status::Copied)
            && read.hunks.is_empty()
            && !read.binary
            && let Some(old) = &file.old_path
        {
            let how = if file.status == Status::Copied {
                "copied"
            } else {
                "moved"
            };
            notes.push(format!("{how} from {old}, the content is the same"));
        }
        if patch.truncated {
            notes.push(format!(
                "the diff is larger than {} MB: volee stops reading there",
                limits.diff_bytes / (1024 * 1024)
            ));
        }
        for line in read.hunks.iter_mut().flat_map(|hunk| &mut hunk.lines) {
            clip(line, limits.line_bytes as usize);
        }
        let lines = read.lines();
        let (hunks, rest) = part(read.hunks, query.offset, query.lines);
        Ok(Some(FileDiff {
            file,
            from: query.from.to_owned(),
            to: query.to.to_owned(),
            hunks,
            offset: query.offset.min(lines),
            lines,
            rest,
            notes,
            findings: Vec::new(),
            remarks: Vec::new(),
        }))
    }

    /// What `.gitattributes`, as it is at the commit `at`, says of each path
    /// for the attributes that mark a generated file. Paths it says nothing
    /// of are left out.
    fn generated<'a>(
        &self,
        dir: &Path,
        at: &str,
        paths: impl Iterator<Item = &'a str>,
    ) -> Result<BTreeMap<String, Marked>, GitError> {
        let paths: Vec<&str> = paths.collect();
        let mut marked = BTreeMap::new();
        for some in paths.chunks(ATTRIBUTES_AT_ONCE) {
            let source = format!("--source={at}");
            let answered = self
                .git(dir)
                .args(["check-attr", "-z", &source])
                .args(GENERATED_ATTRIBUTES)
                .arg("--")
                .args(some)
                .run()?
                .success()?;
            let mut fields = answered.stdout.split(|byte| *byte == 0);
            while let (Some(path), Some(attribute), Some(value)) =
                (fields.next(), fields.next(), fields.next())
            {
                let known = GENERATED_ATTRIBUTES
                    .iter()
                    .find(|known| known.as_bytes() == attribute);
                let says = match (known, value) {
                    (Some(known), b"set" | b"true") => Marked::Generated(known),
                    (Some(_), b"unset" | b"false") => Marked::NotGenerated,
                    _ => continue,
                };
                let path = String::from_utf8_lossy(path).into_owned();
                // One attribute that says generated wins over one that says not.
                let entry = marked.entry(path).or_insert(says);
                if matches!(says, Marked::Generated(_)) && *entry == Marked::NotGenerated {
                    *entry = says;
                }
            }
        }
        Ok(marked)
    }

    /// The paths that differ in the worktree at `dir` from the commit it is
    /// at: changed, removed, or new and not ignored. `None` when that
    /// worktree is not at the commit `at`: it then says nothing of the change.
    fn differs(&self, dir: &Path, at: &str) -> Result<Option<BTreeSet<String>>, GitError> {
        let status = self
            .git(dir)
            .args(["status", "--porcelain=v2", "--branch", "-z"])
            .arg("--untracked-files=all")
            .run()?
            .success()?;
        Ok(edited(&status.stdout, at))
    }
}

/// What git warned about and a reader should know.
fn warnings(completed: &Completed) -> Vec<String> {
    String::from_utf8_lossy(&completed.stderr)
        .lines()
        .filter_map(|line| line.strip_prefix("warning: "))
        .map(str::to_owned)
        .collect()
}

/// An object name, or `None` for the one git writes for "nothing".
fn object(name: &str) -> Option<String> {
    (!name.bytes().all(|byte| byte == b'0')).then(|| name.to_owned())
}

/// The files of `git diff --raw [--numstat] -z`, in git's order.
fn entries(output: &[u8]) -> Result<Vec<FileChange>, ParseError> {
    let short = || ParseError::new("the list of files stops in the middle of one");
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    // A path is never empty: an empty one is the end of the output.
    let named = |bytes: Option<&[u8]>| match bytes {
        Some(path) if !path.is_empty() => Ok(text(path)),
        _ => Err(short()),
    };
    let mut files: Vec<FileChange> = Vec::new();
    let mut counts: BTreeMap<String, (Option<u32>, Option<u32>)> = BTreeMap::new();
    let mut fields = output.split(|byte| *byte == 0);
    while let Some(field) = fields.next() {
        if field.is_empty() {
            continue;
        }
        if let Some(raw) = field.strip_prefix(b":") {
            // `<old mode> <new mode> <old object> <new object> <status>[score]`.
            let raw = text(raw);
            let mut parts = raw.split(' ');
            let (Some(old_mode), Some(new_mode), Some(old), Some(new), Some(how)) = (
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
            ) else {
                return Err(ParseError::new(format!("unexpected file line: {raw}")));
            };
            let status = match how.as_bytes().first() {
                Some(b'A') => Status::Added,
                Some(b'M') => Status::Modified,
                Some(b'D') => Status::Deleted,
                Some(b'R') => Status::Renamed,
                Some(b'C') => Status::Copied,
                Some(b'T') => Status::TypeChanged,
                _ => Status::Unknown,
            };
            let first = named(fields.next())?;
            let moved = matches!(status, Status::Renamed | Status::Copied);
            let (path, old_path) = if moved {
                (named(fields.next())?, Some(first))
            } else {
                (first, None)
            };
            let there = |mode: &str| mode != "000000";
            let kind_of = if there(new_mode) { new_mode } else { old_mode };
            files.push(FileChange {
                path,
                old_path,
                status,
                similarity: moved.then(|| how[1..].parse().ok()).flatten(),
                kind: Kind::of_mode(kind_of).unwrap_or(Kind::Unknown),
                mode: (there(old_mode) && there(new_mode) && old_mode != new_mode).then(|| {
                    ModeChange {
                        old: old_mode.to_owned(),
                        new: new_mode.to_owned(),
                    }
                }),
                old_object: there(old_mode).then(|| object(old)).flatten(),
                new_object: there(new_mode).then(|| object(new)).flatten(),
                ..FileChange::default()
            });
            continue;
        }
        // `<added>\t<removed>\t<path>`, or `<added>\t<removed>\t` then the
        // two paths of a rename.
        let mut parts = field.splitn(3, |byte| *byte == b'\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(ParseError::new(format!(
                "unexpected count line: {}",
                text(field)
            )));
        };
        let counted = if path.is_empty() {
            fields.next().ok_or_else(short)?;
            named(fields.next())?
        } else {
            text(path)
        };
        let number = |bytes: &[u8]| std::str::from_utf8(bytes).ok()?.parse::<u32>().ok();
        counts.insert(counted, (number(added), number(removed)));
    }
    for file in &mut files {
        if let Some((added, removed)) = counts.remove(&file.path) {
            (file.added, file.removed) = (added, removed);
            // git writes `-` for both when it reads the file as binary.
            file.binary = added.is_none() && removed.is_none();
        }
    }
    Ok(files)
}

/// The paths `git status --porcelain=v2 --branch -z` says differ, when the
/// worktree is at the commit `at`.
fn edited(status: &[u8], at: &str) -> Option<BTreeSet<String>> {
    let mut paths = BTreeSet::new();
    let mut here = false;
    let mut fields = status.split(|byte| *byte == 0);
    while let Some(field) = fields.next() {
        let field = String::from_utf8_lossy(field);
        if let Some(commit) = field.strip_prefix("# branch.oid ") {
            here = commit == at;
            continue;
        }
        // The path comes after a fixed number of words.
        let before = match field.as_bytes().first() {
            Some(b'1') => 8,
            Some(b'2') => {
                // The path it was renamed from follows: not a file of its own.
                fields.next();
                9
            }
            Some(b'u') => 10,
            Some(b'?') => 1,
            _ => continue,
        };
        if let Some(path) = field.splitn(before + 1, ' ').nth(before) {
            paths.insert(path.to_owned());
        }
    }
    here.then_some(paths)
}

/// What the patch of one file holds.
#[derive(Debug, Default, PartialEq, Eq)]
struct Patch {
    hunks: Vec<Hunk>,
    added: u32,
    removed: u32,
    binary: bool,
}

impl Patch {
    /// How many lines its hunks have together.
    fn lines(&self) -> u32 {
        let lines = self
            .hunks
            .iter()
            .map(|hunk| hunk.lines.len())
            .sum::<usize>();
        u32::try_from(lines).unwrap_or(u32::MAX)
    }
}

/// `@@ -1,2 +3,4 @@ section`: the two starts, the two lengths, the section.
fn header(line: &str) -> Option<Hunk> {
    let rest = line.strip_prefix("@@ -")?;
    let (ranges, section) = rest.split_once(" @@")?;
    let (old, new) = ranges.split_once(" +")?;
    let range = |text: &str| -> Option<(u32, u32)> {
        match text.split_once(',') {
            Some((start, lines)) => Some((start.parse().ok()?, lines.parse().ok()?)),
            None => Some((text.parse().ok()?, 1)),
        }
    };
    let (old_start, old_lines) = range(old)?;
    let (new_start, new_lines) = range(new)?;
    let section = section.trim();
    Some(Hunk {
        old_start,
        old_lines,
        new_start,
        new_lines,
        section: (!section.is_empty()).then(|| section.to_owned()),
        lines: Vec::new(),
        continued: false,
    })
}

/// Reads the patch `git diff` prints for one file. With `cut`, the output
/// stops in the middle of a line, which is dropped.
fn patch_of(output: &[u8], cut: bool) -> Patch {
    let mut patch = Patch::default();
    let mut lines: Vec<&[u8]> = output.split(|byte| *byte == b'\n').collect();
    // What follows the last end of line: nothing, or half a line.
    if cut || lines.last().is_some_and(|last| last.is_empty()) {
        lines.pop();
    }
    // What is left to read of the hunk, on each side.
    let (mut old_left, mut new_left) = (0u32, 0u32);
    let (mut old_at, mut new_at) = (0u32, 0u32);
    for line in lines {
        if old_left == 0 && new_left == 0 {
            if line.starts_with(b"@@ -")
                && let Some(hunk) = header(&String::from_utf8_lossy(line))
            {
                (old_left, new_left) = (hunk.old_lines, hunk.new_lines);
                (old_at, new_at) = (hunk.old_start, hunk.new_start);
                patch.hunks.push(hunk);
            } else if line.starts_with(b"Binary files ") || line == b"GIT binary patch" {
                patch.binary = true;
            } else if line.starts_with(b"\\")
                && let Some(last) = patch
                    .hunks
                    .last_mut()
                    .and_then(|hunk| hunk.lines.last_mut())
            {
                last.no_newline = true;
            }
            continue;
        }
        let Some(hunk) = patch.hunks.last_mut() else {
            continue;
        };
        let (sign, text) = line.split_first().map_or((b' ', line), |(s, t)| (*s, t));
        let text = String::from_utf8_lossy(text).into_owned();
        match sign {
            b'+' => {
                hunk.lines.push(Line {
                    kind: LineKind::Added,
                    new: Some(new_at),
                    text,
                    ..Line::default()
                });
                new_at += 1;
                new_left = new_left.saturating_sub(1);
                patch.added += 1;
            }
            b'-' => {
                hunk.lines.push(Line {
                    kind: LineKind::Removed,
                    old: Some(old_at),
                    text,
                    ..Line::default()
                });
                old_at += 1;
                old_left = old_left.saturating_sub(1);
                patch.removed += 1;
            }
            b'\\' => {
                if let Some(last) = hunk.lines.last_mut() {
                    last.no_newline = true;
                }
            }
            _ => {
                hunk.lines.push(Line {
                    kind: LineKind::Context,
                    old: Some(old_at),
                    new: Some(new_at),
                    text,
                    ..Line::default()
                });
                old_at += 1;
                new_at += 1;
                old_left = old_left.saturating_sub(1);
                new_left = new_left.saturating_sub(1);
            }
        }
    }
    for hunk in &mut patch.hunks {
        face(hunk);
    }
    patch
}

/// Says which line each changed line faces, block by block: a run of
/// removed lines followed by added ones is paired once
/// ([`words::pair`]), and the words that changed are marked in the lines the
/// pairing says to compare. What is shown side by side and what is marked
/// come from that one pairing.
fn face(hunk: &mut Hunk) {
    let lines = &mut hunk.lines;
    let mut at = 0;
    while at < lines.len() {
        let run = |from: usize, kind: LineKind| {
            lines[from..]
                .iter()
                .take_while(|line| line.kind == kind)
                .count()
        };
        let removed = run(at, LineKind::Removed);
        let added = run(at + removed, LineKind::Added);
        let texts = |from: usize, count: usize| -> Vec<&str> {
            lines[from..from + count]
                .iter()
                .map(|line| line.text.as_str())
                .collect()
        };
        let pairs = words::pair(&texts(at, removed), &texts(at + removed, added));
        for pair in pairs {
            let (old, new) = (at + pair.old, at + removed + pair.new);
            lines[old].facing = lines[new].new;
            lines[new].facing = lines[old].old;
            let longest = lines[old].text.len().max(lines[new].text.len());
            if pair.compare && longest <= words::MOST_BYTES {
                let (was, is) = words::changed(&lines[old].text, &lines[new].text);
                (lines[old].changed, lines[new].changed) = (was, is);
            }
        }
        at += (removed + added).max(1);
    }
}

/// Cuts the text of `line` at `most` bytes, on a character.
fn clip(line: &mut Line, most: usize) {
    if line.text.len() <= most {
        return;
    }
    let mut end = most;
    while !line.text.is_char_boundary(end) {
        end -= 1;
    }
    line.clipped = u32::try_from(line.text.len() - end).unwrap_or(u32::MAX);
    line.text.truncate(end);
    // What is marked stays inside what is left.
    let end = u32::try_from(end).unwrap_or(u32::MAX);
    line.changed.retain_mut(|span| {
        span.end = span.end.min(end);
        span.start < span.end
    });
}

/// The lines from `offset` on, `most` of them at most, in their hunks, and
/// what is left after them.
fn part(hunks: Vec<Hunk>, offset: u32, most: Option<u32>) -> (Vec<Hunk>, Option<Rest>) {
    let (offset, most) = (
        offset as usize,
        most.map_or(usize::MAX, |most| most as usize),
    );
    let total: usize = hunks.iter().map(|hunk| hunk.lines.len()).sum();
    let end = offset.saturating_add(most).min(total);
    let mut kept = Vec::new();
    let mut at = 0;
    for mut hunk in hunks {
        let (start, after) = (at, at + hunk.lines.len());
        at = after;
        if after <= offset || start >= end {
            continue;
        }
        let (first, last) = (offset.saturating_sub(start), end.min(after) - start);
        hunk.continued = first > 0;
        hunk.lines.truncate(last);
        hunk.lines.drain(..first);
        kept.push(hunk);
    }
    let rest = (end < total).then(|| Rest {
        offset: u32::try_from(end).unwrap_or(u32::MAX),
        lines: u32::try_from(total - end).unwrap_or(u32::MAX),
    });
    (kept, rest)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;
    use std::process::Command;

    use volee_core::change::Group;

    use super::*;

    /// A repository in a temporary folder, with a `main` branch.
    struct Bench(tempfile::TempDir);

    impl Bench {
        fn new() -> Self {
            let bench = Self(tempfile::tempdir().unwrap());
            bench.git(&["init", "-q", "-b", "main"]);
            bench
        }

        fn path(&self) -> &Path {
            self.0.path()
        }

        fn git(&self, args: &[&str]) -> String {
            let output = Command::new("git")
                .current_dir(self.path())
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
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
            assert!(
                output.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        }

        fn write(&self, file: &str, content: impl AsRef<[u8]>) {
            let path = self.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }

        fn commit(&self, subject: &str) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", subject]);
        }

        fn cli() -> GitCli {
            GitCli::new()
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
        }

        fn tree(&self, worktree: bool) -> ChangeTree {
            let query = TreeQuery {
                base: "main",
                to: "work",
                since: None,
                worktree,
                counts: true,
            };
            Self::cli()
                .change_tree(self.path(), &query, &Tables::default(), Limits::default())
                .unwrap()
        }

        fn file(&self, tree: &ChangeTree, path: &str, offset: u32, lines: Option<u32>) -> FileDiff {
            let query = FileQuery {
                from: &tree.from,
                to: &tree.to,
                path,
                offset,
                lines,
                context: None,
            };
            Self::cli()
                .change_file(self.path(), &query, &Tables::default(), Limits::default())
                .unwrap()
                .unwrap()
        }
    }

    /// What a test reads of one line.
    type Seen<'a> = (LineKind, Option<u32>, Option<u32>, &'a str, Option<u32>);

    fn numbered(lines: u32) -> String {
        let lines: Vec<String> = (1..=lines).map(|n| format!("line {n}")).collect();
        lines.join("\n") + "\n"
    }

    /// A change with every kind of file in it.
    fn every_kind() -> Bench {
        let bench = Bench::new();
        bench.write("src/lib.rs", numbered(30));
        bench.write("src/gone.rs", "bye\n");
        bench.write("src/old_name.rs", numbered(20));
        bench.write("run.sh", "#!/bin/sh\n");
        bench.write("logo.png", [0u8, 159, 146, 150, 0, 1]);
        bench.write("Cargo.lock", "a\n");
        bench.write("docs/guide.md", "# Guide\n");
        bench.write(
            ".gitattributes",
            "src/schema.rs linguist-generated\nbuild/** -linguist-generated\n",
        );
        bench.commit("start");
        bench.git(&["checkout", "-q", "-b", "work"]);
        bench.write(
            "src/lib.rs",
            numbered(30).replace("line 15\n", "line fifteen\nand more\n"),
        );
        std::fs::remove_file(bench.path().join("src/gone.rs")).unwrap();
        bench.git(&["mv", "src/old_name.rs", "src/new_name.rs"]);
        let script = bench.path().join("run.sh");
        std::fs::set_permissions(script, std::fs::Permissions::from_mode(0o755)).unwrap();
        bench.write("logo.png", [0u8, 159, 146, 150, 0, 2, 3]);
        bench.write("Cargo.lock", "a\nb\nc\n");
        bench.write("tests/api.rs", "#[test]\nfn works() {}\n");
        bench.write("src/schema.rs", "// generated\n");
        bench.write("build/tool.rs", "fn main() {}\n");
        bench.write("db/migrations/0001.sql", "create table a (id int);\n");
        bench.write("Cargo.toml", "[package]\n");
        bench.commit("the work");
        bench
    }

    #[test]
    fn the_tree_has_every_kind_of_change_in_reading_order() {
        let bench = every_kind();
        let tree = bench.tree(false);
        let seen: Vec<(Group, &str, Status)> = tree
            .files
            .iter()
            .map(|file| (file.group, file.path.as_str(), file.status))
            .collect();
        assert_eq!(
            seen,
            [
                (Group::Tests, "tests/api.rs", Status::Added),
                (Group::Interfaces, "db/migrations/0001.sql", Status::Added),
                (Group::Code, "build/tool.rs", Status::Added),
                (Group::Code, "logo.png", Status::Modified),
                (Group::Code, "run.sh", Status::Modified),
                (Group::Code, "src/gone.rs", Status::Deleted),
                (Group::Code, "src/lib.rs", Status::Modified),
                (Group::Code, "src/new_name.rs", Status::Renamed),
                (Group::Configuration, "Cargo.toml", Status::Added),
                (Group::Lock, "Cargo.lock", Status::Modified),
                (Group::Generated, "src/schema.rs", Status::Added),
            ]
        );
        let get = |path: &str| tree.files.iter().find(|file| file.path == path).unwrap();

        let renamed = get("src/new_name.rs");
        assert_eq!(renamed.old_path.as_deref(), Some("src/old_name.rs"));
        assert_eq!(renamed.similarity, Some(100));
        assert_eq!((renamed.added, renamed.removed), (Some(0), Some(0)));
        assert_eq!(renamed.old_object, renamed.new_object);

        let binary = get("logo.png");
        assert!(binary.binary);
        assert_eq!((binary.added, binary.removed), (None, None));

        let mode = get("run.sh");
        assert_eq!(
            mode.mode,
            Some(ModeChange {
                old: "100644".to_owned(),
                new: "100755".to_owned()
            })
        );
        assert_eq!(mode.kind, Kind::Executable);

        let gone = get("src/gone.rs");
        assert!(gone.old_object.is_some() && gone.new_object.is_none());
        assert_eq!((gone.added, gone.removed), (Some(0), Some(1)));
        let new = get("tests/api.rs");
        assert!(new.old_object.is_none() && new.new_object.is_some());
        assert_eq!(new.reason.as_deref(), Some("in a folder named tests"));

        assert_eq!(get("src/lib.rs").lines(), 3);
        assert_eq!(
            get("src/schema.rs").reason.as_deref(),
            Some("linguist-generated in .gitattributes")
        );
        assert_eq!(get("Cargo.lock").reason.as_deref(), Some("lock file"));

        assert_eq!(tree.counts.files, 11);
        assert_eq!(tree.counts.folded, 2);
        assert_eq!(tree.counts.binary, 1);
        assert_eq!((tree.counts.added, tree.counts.removed), (10, 2));
        let folded: Vec<Group> = tree
            .groups
            .iter()
            .filter(|group| group.folded)
            .map(|group| group.group)
            .collect();
        assert_eq!(folded, [Group::Lock, Group::Generated]);
        assert_eq!(tree.from, bench.git(&["rev-parse", "main"]));
        assert_eq!(tree.to, bench.git(&["rev-parse", "work"]));
        assert!(!tree.folders_folded && tree.left_out == 0 && !tree.since);
    }

    #[test]
    fn the_diff_of_a_file_has_its_lines_and_their_numbers() {
        let bench = every_kind();
        let tree = bench.tree(false);
        let diff = bench.file(&tree, "src/lib.rs", 0, None);
        assert_eq!(diff.hunks.len(), 1);
        let hunk = &diff.hunks[0];
        assert_eq!(
            (
                hunk.old_start,
                hunk.old_lines,
                hunk.new_start,
                hunk.new_lines
            ),
            (12, 7, 12, 8)
        );
        let changed: Vec<Seen<'_>> = hunk
            .lines
            .iter()
            .filter(|line| line.kind != LineKind::Context)
            .map(|l| (l.kind, l.old, l.new, l.text.as_str(), l.facing))
            .collect();
        assert_eq!(
            changed,
            [
                (LineKind::Removed, Some(15), None, "line 15", Some(15)),
                (LineKind::Added, None, Some(15), "line fifteen", Some(15)),
                (LineKind::Added, None, Some(16), "and more", None),
            ]
        );
        let after = hunk.lines.last().unwrap();
        assert_eq!((after.old, after.new), (Some(18), Some(19)));
        assert_eq!((diff.lines, diff.rest), (9, None));
        assert_eq!((diff.file.added, diff.file.removed), (Some(2), Some(1)));
        assert_eq!(diff.file.group, Group::Code);
    }

    #[test]
    fn what_has_no_lines_says_why() {
        let bench = every_kind();
        let tree = bench.tree(false);
        let binary = bench.file(&tree, "logo.png", 0, None);
        assert!(binary.hunks.is_empty() && binary.file.binary);
        assert_eq!(binary.notes, ["a binary file: there are no lines to show"]);
        let mode = bench.file(&tree, "run.sh", 0, None);
        assert_eq!(mode.notes, ["only its mode changed: 100644 to 100755"]);
        let moved = bench.file(&tree, "src/new_name.rs", 0, None);
        assert_eq!(moved.file.status, Status::Renamed);
        assert_eq!(
            moved.notes,
            ["moved from src/old_name.rs, the content is the same"]
        );
        let gone = bench.file(&tree, "src/gone.rs", 0, None);
        assert_eq!(gone.hunks[0].lines[0].kind, LineKind::Removed);
        let query = FileQuery {
            from: &tree.from,
            to: &tree.to,
            path: "src/not_there.rs",
            offset: 0,
            lines: None,
            context: None,
        };
        let none = Bench::cli()
            .change_file(bench.path(), &query, &Tables::default(), Limits::default())
            .unwrap();
        assert_eq!(none, None);
    }

    #[test]
    fn a_renamed_file_that_changed_shows_its_change() {
        let bench = Bench::new();
        bench.write("a.rs", numbered(40));
        bench.commit("start");
        bench.git(&["checkout", "-q", "-b", "work"]);
        bench.git(&["mv", "a.rs", "b.rs"]);
        bench.write("b.rs", numbered(40).replace("line 7\n", "seven\n"));
        bench.commit("move and change");
        let tree = bench.tree(false);
        assert_eq!(
            tree.files.len(),
            1,
            "one rename, not a file gone and one new"
        );
        let diff = bench.file(&tree, "b.rs", 0, None);
        assert_eq!(diff.file.old_path.as_deref(), Some("a.rs"));
        assert_eq!((diff.file.added, diff.file.removed), (Some(1), Some(1)));
        assert!(diff.file.similarity.is_some_and(|alike| alike < 100));
    }

    #[test]
    fn a_long_diff_is_cut_and_the_rest_is_loaded() {
        let bench = Bench::new();
        bench.write("keep.rs", "a\n");
        bench.commit("start");
        bench.git(&["checkout", "-q", "-b", "work"]);
        bench.write("big.rs", numbered(1000));
        bench.commit("a large file");
        let tree = bench.tree(false);

        let first = bench.file(&tree, "big.rs", 0, Some(400));
        assert_eq!(first.lines, 1000);
        assert_eq!(first.hunks[0].lines.len(), 400);
        assert!(!first.hunks[0].continued);
        assert_eq!(
            first.rest,
            Some(Rest {
                offset: 400,
                lines: 600
            })
        );
        assert_eq!(first.file.added, Some(1000), "the counts are of the whole");

        let second = bench.file(&tree, "big.rs", 400, Some(400));
        assert!(second.hunks[0].continued);
        assert_eq!(second.hunks[0].lines[0].new, Some(401));
        assert_eq!(second.rest.map(|rest| rest.offset), Some(800));

        let last = bench.file(&tree, "big.rs", 800, Some(400));
        assert_eq!(last.hunks[0].lines.len(), 200);
        assert_eq!(last.hunks[0].lines[199].text, "line 1000");
        assert_eq!(last.rest, None);

        let past = bench.file(&tree, "big.rs", 5000, Some(400));
        assert!(past.hunks.is_empty() && past.rest.is_none());
        assert_eq!(past.offset, 1000);
    }

    #[test]
    fn only_what_came_after_a_commit_already_read() {
        let bench = Bench::new();
        bench.write("a.rs", "a\n");
        bench.commit("start");
        bench.git(&["checkout", "-q", "-b", "work"]);
        bench.write("a.rs", "a\nb\n");
        bench.write("b.rs", "b\n");
        bench.commit("first");
        let read = bench.git(&["rev-parse", "HEAD"]);
        bench.write("b.rs", "b\nfixed\n");
        bench.commit("the fix");
        let query = TreeQuery {
            base: "main",
            to: "work",
            since: Some(&read),
            worktree: false,
            counts: true,
        };
        let tree = Bench::cli()
            .change_tree(bench.path(), &query, &Tables::default(), Limits::default())
            .unwrap();
        assert!(tree.since);
        assert_eq!(tree.from, read);
        let paths: Vec<&str> = tree.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["b.rs"]);
        assert_eq!(bench.tree(false).files.len(), 2);
    }

    #[test]
    fn a_file_edited_in_the_worktree_is_said() {
        let bench = Bench::new();
        bench.write("a.rs", "a\n");
        bench.write("c.rs", "c\n");
        bench.commit("start");
        bench.git(&["checkout", "-q", "-b", "work"]);
        bench.write("a.rs", "a\nb\n");
        bench.write("b.rs", "b\n");
        bench.commit("the work");
        assert_eq!(bench.tree(true).counts.edited, 0);

        bench.write("a.rs", "a\nb\nsaved in an editor\n");
        bench.write("c.rs", "c\ntoo\n");
        bench.write("new one.rs", "new\n");
        let tree = bench.tree(true);
        let edited: Vec<&str> = tree
            .files
            .iter()
            .filter(|file| file.edited)
            .map(|file| file.path.as_str())
            .collect();
        assert_eq!(edited, ["a.rs"]);
        assert_eq!(tree.uncommitted, ["c.rs", "new one.rs"]);
        assert_eq!(tree.counts.edited, 3);
        assert_eq!(tree.counts.added, 2, "the change is of commits");

        // Elsewhere, the worktree says nothing of this change.
        bench.git(&["stash", "-q", "-u"]);
        bench.git(&["checkout", "-q", "main"]);
        assert_eq!(bench.tree(true).counts.edited, 0);
    }

    #[test]
    fn a_tree_without_its_counts_says_so() {
        let bench = every_kind();
        let query = TreeQuery {
            base: "main",
            to: "work",
            since: None,
            worktree: false,
            counts: false,
        };
        let tree = Bench::cli()
            .change_tree(bench.path(), &query, &Tables::default(), Limits::default())
            .unwrap();
        assert!(tree.uncounted);
        assert_eq!(tree.counts.files, 11);
        assert!(tree.files.iter().all(|file| file.added.is_none()));
        assert_eq!(tree.files[0].path, "tests/api.rs", "the order is the same");
        assert!(!bench.tree(false).uncounted);
    }

    #[test]
    fn more_files_than_the_limits() {
        let bench = Bench::new();
        bench.write("keep.rs", "a\n");
        bench.commit("start");
        bench.git(&["checkout", "-q", "-b", "work"]);
        for n in 0..12 {
            bench.write(&format!("src/f{n:02}.rs"), "x\n");
        }
        bench.commit("many");
        let query = TreeQuery {
            base: "main",
            to: "work",
            since: None,
            worktree: false,
            counts: true,
        };
        let limits = Limits {
            files_unfolded: 5,
            files: 10,
            ..Limits::default()
        };
        let tree = Bench::cli()
            .change_tree(bench.path(), &query, &Tables::default(), limits)
            .unwrap();
        assert!(tree.folders_folded);
        assert_eq!((tree.files.len(), tree.left_out), (10, 2));
        assert_eq!(
            tree.notes,
            ["2 files are not listed: volee lists 10 at most"]
        );
    }

    #[test]
    fn a_base_or_an_end_that_is_not_there_is_an_error() {
        let bench = Bench::new();
        bench.write("a.rs", "a\n");
        bench.commit("start");
        let query = TreeQuery {
            base: "main",
            to: "nowhere",
            since: None,
            worktree: false,
            counts: true,
        };
        let error = Bench::cli()
            .change_tree(bench.path(), &query, &Tables::default(), Limits::default())
            .unwrap_err();
        assert!(matches!(error, GitError::UnknownRevision { .. }), "{error}");
    }

    /// The measure the limits of ADR 0086 are set from. Not a test: it
    /// prints times, and is run by hand.
    ///
    /// `cargo test -p volee-git --release -- --ignored --nocapture measure`
    #[test]
    #[ignore = "a measure, run by hand"]
    fn measure_a_large_change() {
        use std::time::Instant;

        let bench = Bench::new();
        let body = |seed: u32| {
            let lines: Vec<String> = (0..200)
                .map(|n| format!("    let value_{n} = compute({seed}, {n}); // {seed}"))
                .collect();
            lines.join("\n") + "\n"
        };
        for n in 0..3000u32 {
            bench.write(
                &format!("crates/part{:02}/src/file{n:04}.rs", n % 40),
                body(n),
            );
        }
        bench.write("big/old.rs", numbered(10_000));
        bench.commit("start");
        bench.git(&["checkout", "-q", "-b", "work"]);
        for n in 0..1000u32 {
            let text = body(n)
                .replace("value_7 ", "changed_7 ")
                .replace("value_90 ", "other_90 ");
            bench.write(&format!("crates/part{:02}/src/file{n:04}.rs", n % 40), text);
        }
        bench.write("big/new.rs", numbered(10_000));
        bench.write("big/old.rs", numbered(10_000).replace("line ", "row "));
        bench.commit("a thousand files");

        let timed = |what: &str, run: &mut dyn FnMut() -> usize| {
            let mut times: Vec<std::time::Duration> = (0..7)
                .map(|_| {
                    let start = Instant::now();
                    let size = run();
                    std::hint::black_box(size);
                    start.elapsed()
                })
                .collect();
            times.sort_unstable();
            let size = run();
            println!(
                "{what:<46} median {:>7.1} ms  min {:>7.1}  max {:>7.1}  ({size})",
                times[3].as_secs_f64() * 1000.0,
                times[0].as_secs_f64() * 1000.0,
                times[6].as_secs_f64() * 1000.0
            );
        };
        let json = |value: &dyn erased_size::Sized| value.bytes();
        let tree = bench.tree(false);
        println!("files in the change: {}", tree.files.len());
        timed("tree, 1002 files", &mut || json(&bench.tree(false)));
        timed("tree, 1002 files, not counted", &mut || {
            let query = TreeQuery {
                base: "main",
                to: "work",
                since: None,
                worktree: false,
                counts: false,
            };
            let cli = Bench::cli();
            json(
                &cli.change_tree(bench.path(), &query, &Tables::default(), Limits::default())
                    .unwrap(),
            )
        });
        timed("tree, 1002 files, with the worktree", &mut || {
            json(&bench.tree(true))
        });
        timed("one small file, whole", &mut || {
            json(&bench.file(&tree, "crates/part00/src/file0000.rs", 0, None))
        });
        for lines in [400, 2000, 5000] {
            timed(
                &format!("new file of 10000 lines, first {lines}"),
                &mut || json(&bench.file(&tree, "big/new.rs", 0, Some(lines))),
            );
        }
        timed("new file of 10000 lines, whole", &mut || {
            json(&bench.file(&tree, "big/new.rs", 0, None))
        });
        timed(
            "file rewritten, 20000 lines of diff, first 2000",
            &mut || json(&bench.file(&tree, "big/old.rs", 0, Some(2000))),
        );
        timed("file rewritten, 20000 lines of diff, whole", &mut || {
            json(&bench.file(&tree, "big/old.rs", 0, None))
        });
        let raw = |args: &[&str]| {
            let start = Instant::now();
            let out = bench.git(args);
            println!(
                "git {:<42} {:>7.1} ms  ({} bytes)",
                args[..args.len().min(3)].join(" "),
                start.elapsed().as_secs_f64() * 1000.0,
                out.len()
            );
        };
        raw(&["diff", "--raw", "-z", "-M", "main", "work"]);
        raw(&["diff", "--raw", "--numstat", "-z", "-M", "main", "work"]);
        raw(&["diff", "-M", "main", "work"]);
        raw(&["diff", "main", "work", "--", "big/new.rs"]);
        raw(&["status", "--porcelain=v2", "--branch", "-z"]);
    }

    /// What pairing the lines of one block costs, by the size of the block:
    /// what [`words::MOST_LINE_PAIRS`] is set from. Run by hand.
    ///
    /// `cargo test -p volee-git --release -- --ignored --nocapture measure`
    #[test]
    #[ignore = "a measure, run by hand"]
    fn measure_the_pairing_of_a_block() {
        for size in [100usize, 300, 500, 1000, 2000] {
            let line = |n: usize, how: &str| format!("    let value_{n} = compute({n}, {how});");
            let old: Vec<String> = (0..size).map(|n| line(n, "old")).collect();
            let new: Vec<String> = (0..size).map(|n| line(n, "new, more")).collect();
            let old: Vec<&str> = old.iter().map(String::as_str).collect();
            let new: Vec<&str> = new.iter().map(String::as_str).collect();
            let mut times: Vec<std::time::Duration> = (0..5)
                .map(|_| {
                    let start = std::time::Instant::now();
                    std::hint::black_box(words::pair(&old, &new).len());
                    start.elapsed()
                })
                .collect();
            times.sort_unstable();
            println!(
                "pairing a block of {size} lines against {size}: median {:.1} ms",
                times[2].as_secs_f64() * 1000.0
            );
        }
    }

    /// The size of a value once written as JSON, as the socket carries it.
    mod erased_size {
        pub(super) trait Sized {
            fn bytes(&self) -> usize;
        }

        impl<T: serde::Serialize> Sized for T {
            fn bytes(&self) -> usize {
                serde_json::to_vec(self).map_or(0, |bytes| bytes.len())
            }
        }
    }

    #[test]
    fn a_patch_is_read_line_by_line() {
        let patch = b"diff --git a/a b/a\nindex 1..2 100644\n--- a/a\n+++ b/a\n\
@@ -1,3 +1,3 @@ fn main() {\n keep\n-old\n--- looks like a header\n+new\n+++ too\n\
@@ -10 +10 @@\n-last\n\\ No newline at end of file\n+last, changed\n\\ No newline at end of file\n";
        let read = patch_of(patch, false);
        assert_eq!((read.added, read.removed, read.binary), (3, 3, false));
        assert_eq!(read.hunks.len(), 2);
        assert_eq!(read.hunks[0].section.as_deref(), Some("fn main() {"));
        let texts: Vec<&str> = read.hunks[0]
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect();
        assert_eq!(
            texts,
            ["keep", "old", "-- looks like a header", "new", "++ too"]
        );
        let second = &read.hunks[1];
        assert_eq!((second.old_start, second.old_lines), (10, 1));
        assert!(second.lines.iter().all(|line| line.no_newline));
        assert_eq!(second.lines[0].facing, Some(10));

        let cut = patch_of(b"@@ -0,0 +1,3 @@\n+one\n+two\n+hal", true);
        assert_eq!(cut.added, 2, "half a line is not a line");
    }

    #[test]
    fn the_words_that_changed_are_marked_in_the_lines_that_face_each_other() {
        let bench = Bench::new();
        bench.write(
            "a.rs",
            "fn main() {\n    let total = count(items);\n    old();\n}\n",
        );
        bench.commit("start");
        bench.git(&["checkout", "-q", "-b", "work"]);
        bench.write(
            "a.rs",
            "fn main() {\n    let total = count_all(items);\n    something_else\n    more\n}\n",
        );
        bench.commit("work");
        let diff = bench.file(&bench.tree(false), "a.rs", 0, None);
        let lines = &diff.hunks[0].lines;
        let marked = |line: &Line| -> Vec<String> {
            let part = |span: &volee_core::change::Span| {
                line.text[span.start as usize..span.end as usize].to_owned()
            };
            line.changed.iter().map(part).collect()
        };
        let of = |text: &str| lines.iter().find(|line| line.text.contains(text)).unwrap();
        assert_eq!(marked(of("count(")), ["count"]);
        assert_eq!(marked(of("count_all(")), ["count_all"]);
        // They face each other and share nothing: not marked.
        assert!(of("old()").facing.is_some());
        assert!(marked(of("old()")).is_empty() && marked(of("something_else")).is_empty());
        // A line that faces none.
        assert!(of("more").facing.is_none() && of("more").changed.is_empty());
    }

    #[test]
    fn a_line_added_in_the_middle_of_a_block_faces_nothing() {
        let bench = Bench::new();
        bench.write("a.py", "one = load(1)\ntwo = load(2)\nthree = load(3)\n");
        bench.commit("start");
        bench.git(&["checkout", "-q", "-b", "work"]);
        bench.write(
            "a.py",
            "one = load(1, strict)\ncheck(one)\ntwo = load(2, strict)\nthree = load(3, strict)\n",
        );
        bench.commit("work");
        let diff = bench.file(&bench.tree(false), "a.py", 0, None);
        let lines = &diff.hunks[0].lines;
        let of = |text: &str| lines.iter().find(|line| line.text == text).unwrap();
        assert_eq!(of("two = load(2)").facing, Some(3));
        assert_eq!(of("two = load(2, strict)").facing, Some(2));
        assert_eq!(of("three = load(3, strict)").facing, Some(3));
        assert_eq!(of("check(one)").facing, None);
        let marked = &of("two = load(2, strict)").changed;
        assert_eq!(marked.len(), 1, "only what was added to that line");
    }

    #[test]
    fn a_long_line_is_cut_on_a_character() {
        let mut line = Line {
            text: "aé".repeat(10),
            ..Line::default()
        };
        line.changed = vec![
            volee_core::change::Span { start: 1, end: 3 },
            volee_core::change::Span { start: 6, end: 12 },
            volee_core::change::Span { start: 20, end: 24 },
        ];
        clip(&mut line, 8);
        assert_eq!(line.text, "aéaéa");
        assert_eq!(line.clipped, 23);
        let kept: Vec<(u32, u32)> = line.changed.iter().map(|s| (s.start, s.end)).collect();
        assert_eq!(kept, [(1, 3), (6, 7)]);
    }

    #[test]
    fn the_files_of_git_are_read_with_their_counts() {
        let zeros = "0".repeat(40);
        let (a, b) = ("1".repeat(40), "2".repeat(40));
        let raw = format!(
            ":100644 100644 {a} {b} M\0a b.rs\0:100644 100644 {a} {b} R087\0old.rs\0new.rs\0\
             :000000 120000 {zeros} {b} A\0link\0:160000 160000 {a} {b} M\0sub\0\
             3\t1\ta b.rs\x002\t0\t\0old.rs\0new.rs\x001\t0\tlink\x001\t1\tsub\0"
        );
        let files = entries(raw.as_bytes()).unwrap();
        assert_eq!(files.len(), 4);
        assert_eq!((files[0].added, files[0].removed), (Some(3), Some(1)));
        assert_eq!(files[1].similarity, Some(87));
        assert_eq!(files[1].old_path.as_deref(), Some("old.rs"));
        assert_eq!(files[1].added, Some(2));
        assert_eq!(files[2].kind, Kind::Link);
        assert_eq!(files[2].old_object, None);
        assert_eq!(files[3].kind, Kind::Submodule);
        assert!(entries(b":100644 100644 a b M\0").is_err());
    }
}
