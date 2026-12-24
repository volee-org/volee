//! What removing a worktree could lose that a clean `git status` does not show
//! (ADR 0028, layer 3): the one rule of closing a mission, of the Worktrees
//! view and of the daemon, which applies it right before it removes. A worktree can look clean and hold files git ignores
//! that nothing else keeps: a lab, a database, notes. `git worktree remove`
//! deletes them without a word. So volee reads them first and says what, how
//! many and where, and keeps the worktree unless the person consents to that
//! worktree by name. A "yes, close the mission" is not that consent.
//!
//! Build outputs git ignores on purpose (`target`, `node_modules`, the pages of
//! mdBook beside their `book.toml`...) are not
//! sensitive: they come back with a build.

use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use crate::GitCli;
use crate::command::Runner;

/// Directories and files that a build or a tool makes again: not sensitive.
const REBUILDABLE: &[&str] = &[
    "target",
    "node_modules",
    "dist",
    "build",
    "out",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    ".parcel-cache",
    ".svelte-kit",
    ".gradle",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".venv",
    "venv",
    "coverage",
    ".DS_Store",
];

/// How many entries are visited when measuring one ignored path.
const VISIT_LIMIT: u64 = 200_000;

/// What git ignores at one path, and how much of it there is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ignored {
    /// The path, relative to the worktree; a folder ends with `/`.
    pub path: String,
    /// How many files it holds (1 for a file).
    pub files: u64,
    /// Their size in bytes.
    pub bytes: u64,
    /// The measure stopped at the limit: there is at least this much.
    pub capped: bool,
}

/// What a worktree holds that would be lost with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sensitive {
    /// Commits of the branch the base does not have.
    pub ahead: u32,
    /// Tracked files with changes not committed.
    pub modified: usize,
    /// Files git does not track and does not ignore (first few).
    pub untracked: Vec<String>,
    /// How many untracked files there are in all.
    pub untracked_total: usize,
    /// What git ignores, other than what a build makes again.
    pub ignored: Vec<Ignored>,
    /// git did not answer: what is ignored is unknown, not empty.
    pub unread: bool,
}

impl Sensitive {
    /// Why the worktree stays although it looks clean: what the person would
    /// lose with it, said so that they can decide. `None` when nothing git
    /// ignores would be lost.
    #[must_use]
    pub fn lost_words(&self) -> Option<String> {
        if self.unread {
            return Some("volee could not read what git ignores in it".to_owned());
        }
        (!self.ignored.is_empty()).then(|| {
            format!(
                "it holds files git ignores and nothing else keeps, which removing it would \
                 lose: {}",
                self.ignored_words()
            )
        })
    }

    /// What the person would lose that no commit holds, in words: empty when
    /// there is nothing to say.
    #[must_use]
    pub fn ignored_words(&self) -> String {
        let parts: Vec<String> = self
            .ignored
            .iter()
            .map(|i| {
                let more = if i.capped { "at least " } else { "" };
                let files = if i.files == 1 {
                    "1 file".to_owned()
                } else {
                    format!("{more}{} files", i.files)
                };
                format!("{} ({files}, {}{})", i.path, more_size(i), human(i.bytes))
            })
            .collect();
        parts.join(", ")
    }

    /// What the uncommitted state is, in words, for the reason a worktree
    /// stays.
    #[must_use]
    pub fn changes_words(&self) -> String {
        let mut parts = Vec::new();
        if self.modified > 0 {
            parts.push(format!("{} modified", self.modified));
        }
        if self.untracked_total > 0 {
            let shown = self.untracked.join(", ");
            let rest = self.untracked_total.saturating_sub(self.untracked.len());
            let more = if rest > 0 {
                format!(", and {rest} more")
            } else {
                String::new()
            };
            parts.push(format!(
                "{} untracked ({shown}{more})",
                self.untracked_total
            ));
        }
        parts.join(", ")
    }
}

fn more_size(ignored: &Ignored) -> &'static str {
    if ignored.capped { "at least " } else { "" }
}

/// A size, as a person reads it.
#[must_use]
pub fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    #[allow(clippy::cast_precision_loss)] // A size read by a person.
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// What git answers in `dir`; `None` also when it does not in time.
fn git(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    Runner::git(PathBuf::from("git"), NonZeroUsize::MIN)
        .request(dir, GitCli::DEFAULT_TIMEOUT)
        .args(args)
        .stdout()
        .ok()
}

/// Whether the path is what mdBook builds from the `book.toml` beside it:
/// `book`, or the folder its `build-dir` names.
fn built_by_mdbook(dir: &Path, path: &str) -> bool {
    let output = dir.join(path);
    let (Some(parent), Some(name)) = (output.parent(), output.file_name()) else {
        return false;
    };
    let Ok(settings) = fs::read_to_string(parent.join("book.toml")) else {
        return false;
    };
    let configured = settings.lines().find_map(|line| {
        let value = line.trim().strip_prefix("build-dir")?.trim_start();
        let value = value.strip_prefix('=')?.trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        value[1..].split(quote).next()
    });
    name == configured.unwrap_or("book")
}

/// Whether the path is something a build makes again: its last name is a known
/// one.
fn rebuildable(path: &str) -> bool {
    let name = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path);
    REBUILDABLE.contains(&name) || Path::new(name).extension().is_some_and(|e| e == "pyc")
}

/// Counts the files under `path` and their size, stopping at the limit.
fn measure(path: &Path) -> (u64, u64, bool) {
    let (mut files, mut bytes, mut visited) = (0, 0, 0);
    let mut stack = vec![path.to_owned()];
    while let Some(next) = stack.pop() {
        let Ok(meta) = fs::symlink_metadata(&next) else {
            continue;
        };
        visited += 1;
        if visited > VISIT_LIMIT {
            return (files, bytes, true);
        }
        if meta.is_dir() {
            if let Ok(entries) = fs::read_dir(&next) {
                stack.extend(entries.flatten().map(|e| e.path()));
            }
        } else {
            files += 1;
            bytes += meta.len();
        }
    }
    (files, bytes, false)
}

/// Reads what the worktree at `dir` holds that would be lost with it. `base`
/// is the branch the work is compared with; without one only the files are
/// read. A count that cannot be read is left out: the Worktrees rule is still
/// what decides.
#[must_use]
pub fn inspect(dir: &Path, base: Option<&str>) -> Sensitive {
    let mut found = Sensitive::default();
    // The remote's copy too: the local base is often behind it.
    let remote = base
        .map(|base| format!("refs/remotes/origin/{base}"))
        .filter(|name| git(dir, &["rev-parse", "--quiet", "--verify", name]).is_some());
    let without = |name: &str| format!("^{name}");
    let mut count = vec![
        "rev-list".to_owned(),
        "--count".to_owned(),
        "HEAD".to_owned(),
    ];
    count.extend(base.map(without));
    count.extend(remote.as_deref().map(without));
    let count: Vec<&str> = count.iter().map(String::as_str).collect();
    if base.is_some()
        && let Some(out) = git(dir, &count)
    {
        found.ahead = String::from_utf8_lossy(&out).trim().parse().unwrap_or(0);
    }
    if let Some(out) = git(dir, &["status", "--porcelain=v1", "-z"]) {
        for entry in out.split(|b| *b == 0).filter(|e| e.len() > 3) {
            let path = String::from_utf8_lossy(&entry[3..]).into_owned();
            if entry.starts_with(b"??") {
                found.untracked_total += 1;
                if found.untracked.len() < 3 {
                    found.untracked.push(path);
                }
            } else if !entry.starts_with(b"!!") {
                found.modified += 1;
            }
        }
    }
    let listed = git(
        dir,
        &[
            "ls-files",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
            "-z",
        ],
    );
    found.unread = listed.is_none();
    for path in listed
        .iter()
        .flat_map(|out| out.split(|b| *b == 0))
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .filter(|p| !rebuildable(p) && !built_by_mdbook(dir, p))
    {
        let (files, bytes, capped) = measure(&dir.join(&path));
        found.ignored.push(Ignored {
            path,
            files,
            bytes,
            capped,
        });
    }
    found
}

#[cfg(test)]
mod tests;
