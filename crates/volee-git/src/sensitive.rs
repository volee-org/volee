//! What removing a worktree could lose that a clean `git status` does not show
//! (ADR 0028, layer 3): the one rule of closing a mission, of the Worktrees
//! view and of the daemon, which applies it right before it removes. A worktree can look clean and hold files git ignores
//! that nothing else keeps: a lab, a database, notes. `git worktree remove`
//! deletes them without a word. So volee reads them first and says what, how
//! many and where, and keeps the worktree unless the person consents to that
//! worktree by name. A "yes, close the mission" is not that consent.
//!
//! What a build makes again (`target`, `node_modules`, the pages of mdBook...) is
//! not sensitive. A name does not prove it: anyone may fill an `out/` by hand.
//! The rule is the one of [`crate::builds`], with a few signs of its own below.
//! A file kept by hand in a folder that passes goes with it, unsaid.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::num::NonZeroUsize;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::GitCli;
use crate::builds;
use crate::command::{Completed, Runner};

/// The mark some tools leave in the cache they write (<https://bford.info/cachedir>).
const CACHE: &str = "CACHEDIR.TAG";

/// Folders that go with a worktree too, by a file beside them or by one that only
/// their tool writes in them. [`crate::builds`] does not list them: they are light,
/// or nothing says that they can be made again just as they were.
const SIGNED: &[(&str, &[&str], &[&str])] = &[
    ("target", &["build.sbt"], &[CACHE]),
    (
        "node_modules",
        &[],
        &[
            ".package-lock.json",
            ".modules.yaml",
            ".yarn-integrity",
            ".yarn-state.yml",
        ],
    ),
    (
        "build",
        &["pyproject.toml", "setup.py"],
        &["CMakeCache.txt"],
    ),
    ("dist", &["setup.py"], &[]),
    (
        "out",
        &[
            "next.config.js",
            "next.config.mjs",
            "next.config.ts",
            "foundry.toml",
        ],
        &[],
    ),
    (
        "coverage",
        &[
            "jest.config.js",
            "jest.config.cjs",
            "jest.config.mjs",
            "jest.config.ts",
            "vitest.config.js",
            "vitest.config.mjs",
            "vitest.config.mts",
            "vitest.config.ts",
            ".c8rc.json",
            ".nycrc",
            ".nycrc.json",
        ],
        &["coverage-final.json", "lcov.info"],
    ),
    (
        ".cache",
        &["gatsby-config.js", "gatsby-config.ts"],
        &[CACHE],
    ),
    (".venv", &[], &["pyvenv.cfg"]),
    ("venv", &[], &["pyvenv.cfg"]),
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
    /// git did not answer: what it holds is unknown, not empty.
    pub unread: bool,
    /// Folders that could not be read: what they hold is unknown, not empty.
    pub closed: Vec<String>,
}

impl Sensitive {
    /// Why the worktree stays although it looks clean: what the person would
    /// lose with it, said so that they can decide. `None` when nothing git
    /// ignores would be lost.
    #[must_use]
    pub fn lost_words(&self) -> Option<String> {
        if let Some(why) = self.unknown() {
            return Some(why);
        }
        (!self.ignored.is_empty()).then(|| {
            format!(
                "it holds files git ignores and nothing else keeps, which removing it would \
                 lose: {}",
                self.ignored_words()
            )
        })
    }

    /// Why what it holds is not known: nobody can agree to lose that. git would
    /// also remove what is around a folder it cannot open, then stop halfway.
    #[must_use]
    pub fn unknown(&self) -> Option<String> {
        if self.unread {
            return Some("git did not say what it holds that no commit keeps".to_owned());
        }
        (!self.closed.is_empty()).then(|| {
            format!(
                "volee could not read {} in it, so what it holds is not known",
                self.closed.join(", ")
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

/// What git answers in `dir`, and the folders it says it could not open; `None`
/// also when it does not answer in time.
fn ask(dir: &Path, args: &[&str]) -> Option<(Vec<u8>, Vec<String>)> {
    let done = Runner::git(PathBuf::from("git"), NonZeroUsize::MIN)
        .request(dir, GitCli::DEFAULT_TIMEOUT)
        .args(args)
        .run()
        .and_then(Completed::success)
        .ok()?;
    let closed = String::from_utf8_lossy(&done.stderr)
        .lines()
        .filter_map(|line| line.strip_prefix("warning: could not open directory '"))
        .filter_map(|line| Some(line.rsplit_once("': ")?.0.to_owned()))
        .collect();
    Some((done.stdout, closed))
}

/// What git answers in `dir`.
fn git(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    ask(dir, args).map(|(said, _)| said)
}

/// Whether the path is what mdBook builds from the `book.toml` beside it:
/// `book`, or the folder its `build-dir` names.
fn built_by_mdbook(dir: &Path, path: &Path) -> bool {
    let output = dir.join(path);
    let (Some(parent), Some(name)) = (output.parent(), output.file_name()) else {
        return false;
    };
    let settings = parent.join("book.toml");
    let Some(settings) = (builds::is_sign(&settings))
        .then(|| fs::read_to_string(settings).ok())
        .flatten()
    else {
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

/// Whether losing the ignored `path` loses nothing: a tool makes it again, and
/// says so by more than its name.
fn made_again(dir: &Path, path: &Path) -> bool {
    let at = dir.join(path);
    let (Some(parent), Some(name)) = (at.parent(), at.file_name().and_then(|n| n.to_str())) else {
        return false;
    };
    // Without the last `/` git writes, which would follow a link.
    let at = parent.join(name);
    let Ok(meta) = fs::symlink_metadata(&at) else {
        return false;
    };
    let signs = SIGNED.iter().find(|(known, ..)| *known == name);
    if meta.is_symlink() {
        // Only the link goes, never what it points at: there is nothing to lose.
        return signs.is_some() || builds::named_as_a_build(name) || built_by_mdbook(dir, path);
    }
    if !meta.is_dir() {
        return name == ".DS_Store" || at.extension().is_some_and(|e| e == "pyc");
    }
    let signed = signs.is_some_and(|(_, beside, inside)| {
        beside
            .iter()
            .any(|file| builds::is_sign(&parent.join(file)))
            || inside.iter().any(|file| builds::is_sign(&at.join(file)))
    });
    signed || builds::known(dir, path) || built_by_mdbook(dir, path)
}

/// What of the ignored paths would be lost, and what could not be read.
#[derive(Debug, Default)]
struct Lost {
    paths: Vec<PathBuf>,
    closed: Vec<PathBuf>,
}

/// What of the ignored `paths`, sorted, no tool makes again, and whether that is
/// all of them. git may give a folder that holds nothing else whole, then what is
/// in it: a folder is said once, and by its parts when a build is one of them.
fn would_go(dir: &Path, paths: &[&[u8]]) -> (Lost, bool) {
    let (mut lost, mut all) = (Lost::default(), true);
    let mut left = paths;
    while let Some((bytes, after)) = left.split_first() {
        let within = |other: &&&[u8]| bytes.ends_with(b"/") && other.starts_with(bytes);
        let (inside, rest) = after.split_at(after.iter().take_while(within).count());
        left = rest;
        // The bytes git gave: a name that is not text is one all the same.
        let path = Path::new(OsStr::from_bytes(bytes));
        if made_again(dir, path) {
            all = false;
            // No build makes a repository again, nor what was not pushed from it.
            if bytes.ends_with(b"/") {
                let at = dir.join(path);
                match builds::repositories_in(&at) {
                    Ok(found) => lost.paths.extend(found.iter().map(|one| {
                        let one = one.strip_prefix(dir).unwrap_or(one);
                        one.join("")
                    })),
                    Err(_) => lost.closed.push(at),
                }
            }
            continue;
        }
        let (parts, whole) = would_go(dir, inside);
        if whole {
            lost.paths.push(path.to_owned());
        } else {
            lost.paths.extend(parts.paths);
            all = false;
        }
        lost.closed.extend(parts.closed);
    }
    (lost, all)
}

/// How much is somewhere, and what could not be read there.
#[derive(Default)]
struct Measure {
    files: u64,
    bytes: u64,
    capped: bool,
    closed: Vec<PathBuf>,
}

/// Counts the files under `path` and their size, stopping at the limit. A link is
/// counted as itself, never followed. What is not found is not read either: git
/// said that it is there.
fn measure(path: &Path) -> Measure {
    let mut found = Measure::default();
    let mut visited = 0;
    let mut stack = vec![path.to_owned()];
    while let Some(next) = stack.pop() {
        visited += 1;
        if visited > VISIT_LIMIT {
            found.capped = true;
            return found;
        }
        match fs::symlink_metadata(&next) {
            Ok(meta) if meta.is_dir() => {
                let inside = fs::read_dir(&next).and_then(|all| {
                    all.map(|one| Ok(one?.path()))
                        .collect::<io::Result<Vec<_>>>()
                });
                match inside {
                    Ok(inside) => stack.extend(inside),
                    Err(_) => found.closed.push(next),
                }
            }
            Ok(meta) => {
                found.files += 1;
                found.bytes += meta.len();
            }
            Err(_) => found.closed.push(next),
        }
    }
    found
}

/// Judges the ignored paths git `listed` in `dir`.
fn read_ignored(dir: &Path, listed: &[u8], found: &mut Sensitive) {
    let mut paths: Vec<&[u8]> = (listed.split(|b| *b == 0))
        .filter(|path| !path.is_empty())
        .collect();
    paths.sort_unstable();
    let (lost, _) = would_go(dir, &paths);
    let mut closed = lost.closed;
    for path in lost.paths {
        // Without the last `/`, which would follow a link.
        let mut at = dir.join(&path);
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
            at = dir.join(parent).join(name);
        }
        let there = measure(&at);
        if !there.closed.is_empty() {
            closed.extend(there.closed);
            continue;
        }
        // Empty folders: read whole, and nothing there.
        if there.files == 0 && !there.capped {
            continue;
        }
        found.ignored.push(Ignored {
            path: path.to_string_lossy().into_owned(),
            files: there.files,
            bytes: there.bytes,
            capped: there.capped,
        });
    }
    found.closed.extend(closed.iter().map(|at| {
        let folder = fs::symlink_metadata(at).is_ok_and(|meta| meta.is_dir());
        let at = at.strip_prefix(dir).unwrap_or(at).to_string_lossy();
        let at = at.trim_end_matches('/');
        format!("{at}{}", if folder { "/" } else { "" })
    }));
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
    let status = git(dir, &["status", "--porcelain=v1", "-z"]);
    found.unread = status.is_none();
    if let Some(out) = status {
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
    let listed = ask(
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
    let Some((listed, closed)) = listed else {
        found.unread = true;
        return found;
    };
    found.closed = closed;
    read_ignored(dir, &listed, &mut found);
    found
}

#[cfg(test)]
mod tests;
