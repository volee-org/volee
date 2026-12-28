//! What a build or a package manager makes again, in a worktree: what may be
//! removed to give the disk its room back (ADR 0053).
//!
//! The folder must be ignored by git, hold nothing git tracks, carry a known
//! name, sit beside what makes it again, and be a folder itself, not a link to
//! one. [`crate::sensitive`] judges what goes with a worktree by the same rule.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::{GitCli, GitError};

/// Folders only their tool writes in.
const ALWAYS: &[&str] = &[
    ".next",
    ".nuxt",
    ".turbo",
    ".parcel-cache",
    ".svelte-kit",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
];

/// Folders whose name is not enough: one of these files must be beside them.
const BESIDE: &[(&str, &[&str])] = &[
    ("target", &["Cargo.toml", "pom.xml"]),
    ("node_modules", &["package.json"]),
    (".venv", &["pyproject.toml", "requirements.txt"]),
    ("dist", &["package.json", "pyproject.toml"]),
    (
        "build",
        &["package.json", "build.gradle", "build.gradle.kts"],
    ),
    (
        ".gradle",
        &[
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
        ],
    ),
];

/// Whether `name` is one a build gives its folders. The name proves nothing.
pub(crate) fn named_as_a_build(name: &str) -> bool {
    ALWAYS.contains(&name) || BESIDE.iter().any(|(known, _)| *known == name)
}

/// Whether `path` is a file, and not a link to one: a link says nothing of the
/// folder it is in.
pub(crate) fn is_sign(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file())
}

/// Whether `path`, relative to `dir`, is a folder a tool makes again: its name
/// and what is beside it say so, or only its tool writes there.
pub(crate) fn known(dir: &Path, path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let mut at = dir.to_owned();
    for part in path.components() {
        let Component::Normal(part) = part else {
            return false;
        };
        at.push(part);
        if !fs::symlink_metadata(&at).is_ok_and(|meta| meta.is_dir()) {
            return false;
        }
    }
    let parent = at.parent().unwrap_or(dir);
    ALWAYS.contains(&name)
        || BESIDE.iter().any(|(known, beside)| {
            *known == name && beside.iter().any(|file| is_sign(&parent.join(file)))
        })
}

/// The build folder a cargo configuration of `dir` names, when one does.
fn cargo_target(dir: &Path) -> Option<PathBuf> {
    [".cargo/config.toml", ".cargo/config"]
        .iter()
        .find_map(|file| {
            let text = fs::read_to_string(dir.join(file)).ok()?;
            text.lines().find_map(|line| {
                let (name, value) = line.split_once('=')?;
                let name = name.trim();
                if name != "target-dir" && name != "build.target-dir" && name != "CARGO_TARGET_DIR"
                {
                    return None;
                }
                let value = value.split('#').next()?.trim().trim_matches(['"', '\'']);
                Some(dir.join(value))
            })
        })
}

/// The folders others use although they are elsewhere: those the build links
/// and the cargo configurations of `places` point at, and `named` (the
/// `CARGO_TARGET_DIR` volee knows of). Real paths.
#[must_use]
pub fn used_from_elsewhere(places: &[PathBuf], named: &[PathBuf]) -> Vec<PathBuf> {
    let links = places.iter().flat_map(|place| {
        ALWAYS
            .iter()
            .copied()
            .chain(BESIDE.iter().map(|(name, _)| *name))
            .map(|name| place.join(name))
            .filter(|path| fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink()))
            .collect::<Vec<_>>()
    });
    links
        .chain(places.iter().filter_map(|place| cargo_target(place)))
        .chain(named.iter().cloned())
        .filter_map(|path| path.canonicalize().ok())
        .collect()
}

/// How many entries of a worktree are looked at for links.
const LOOKED_AT: usize = 200_000;

/// The folders the links of the worktree `dir` point at, wherever they are in
/// it but in a build or in another repository inside it. Real paths.
///
/// # Errors
///
/// When a folder is not read, or when there is too much to look at: what is
/// linked is then not known.
pub fn linked_folders(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut left = LOOKED_AT;
    let mut stack = vec![dir.to_owned()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next)? {
            let entry = entry?;
            left = left
                .checked_sub(1)
                .ok_or_else(|| io::Error::other("it holds too many files"))?;
            let (kind, path) = (entry.file_type()?, entry.path());
            if kind.is_symlink() {
                found.extend(path.canonicalize().ok().filter(|real| real.is_dir()));
            } else if kind.is_dir() {
                let name = entry.file_name();
                let build = name.to_str().is_some_and(named_as_a_build);
                if !build && name != ".git" && !path.join(".git").exists() {
                    stack.push(path);
                }
            }
        }
    }
    Ok(found)
}

/// The repositories somewhere in `dir`: what they hold may be nowhere else. Links
/// are not followed, and none is looked for inside another.
///
/// # Errors
///
/// When a folder is not read: what it holds is then not known.
pub fn repositories_in(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(next) = stack.pop() {
        let (mut names, mut folders) = (Vec::new(), Vec::new());
        for entry in fs::read_dir(&next)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                folders.push(entry.path());
            }
            names.push(entry.file_name());
        }
        let has = |name: &str| names.iter().any(|one| one == name);
        // A bare one has no `.git`.
        if has(".git") || (has("HEAD") && has("objects") && has("refs")) {
            found.push(next);
        } else {
            stack.extend(folders);
        }
    }
    found.sort();
    Ok(found)
}

/// Whether a repository is somewhere in `dir`.
///
/// # Errors
///
/// When a folder is not read: what it holds is then not known.
pub fn holds_repository(dir: &Path) -> io::Result<bool> {
    repositories_in(dir).map(|found| !found.is_empty())
}

impl GitCli {
    /// The folders of the worktree `dir` that a tool makes again, relative to
    /// it. `used` are the folders someone uses from elsewhere: neither they, nor
    /// what holds them or is in them, are listed.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn builds(&self, dir: &Path, used: &[PathBuf]) -> Result<Vec<String>, GitError> {
        let listed = self
            .git(dir)
            .args([
                "ls-files",
                "--others",
                "--ignored",
                "--exclude-standard",
                "--directory",
                "-z",
            ])
            .stdout()?;
        let mut found: Vec<String> = listed
            .split(|byte| *byte == 0)
            .filter_map(|name| std::str::from_utf8(name).ok())
            .filter(|name| name.ends_with('/') && known(dir, Path::new(name)))
            .filter(|name| {
                dir.join(name).canonicalize().is_ok_and(|real| {
                    !used
                        .iter()
                        .any(|used| used.starts_with(&real) || real.starts_with(used))
                })
            })
            .map(|name| name.trim_end_matches('/').to_owned())
            .collect();
        found.sort();
        Ok(found)
    }

    /// Removes the folder `path` of the worktree `dir`, when it is still one of
    /// [`GitCli::builds`] and git tracks nothing in it. Never follows a link.
    ///
    /// # Errors
    ///
    /// When git does not answer, when the folder is not one that may go, and
    /// when the system does not remove it.
    pub fn remove_build(&self, dir: &Path, path: &str, used: &[PathBuf]) -> Result<(), GitError> {
        let failed = |source: io::Error| GitError::Io {
            action: "remove",
            path: dir.join(path),
            source,
        };
        let tracked = self
            .git(dir)
            .args(["ls-files", "-z", "--", path])
            .stdout()?;
        if !tracked.is_empty() || !self.builds(dir, used)?.iter().any(|build| build == path) {
            return Err(failed(io::Error::other(
                "it is not a folder a build makes again and nobody else uses",
            )));
        }
        if holds_repository(&dir.join(path)).map_err(failed)? {
            return Err(failed(io::Error::other("it holds a git repository")));
        }
        fs::remove_dir_all(dir.join(path)).map_err(failed)
    }
}

#[cfg(test)]
mod tests;
