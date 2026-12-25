//! The files git ignores that the person wants in each new worktree: a
//! `.env.local`, a local setting (ADR 0053).
//!
//! They are named one by one, exactly. What belongs to production, a key or a
//! certificate is refused even when asked for, and so is what is reached
//! through a link or leaves the project. Only names are ever said, never what a
//! file holds, and a file that is already there is never replaced.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::{GitCli, GitError};

/// The ends of the names of keys and certificates.
const KEYS: &[&str] = &[
    "pem",
    "key",
    "p8",
    "p12",
    "pfx",
    "crt",
    "cer",
    "der",
    "csr",
    "jks",
    "keystore",
    "ppk",
    "asc",
    "gpg",
    "pgp",
    "kdbx",
    "mobileprovision",
    "keys",
    "ovpn",
];

/// Names that are keys whatever their end.
const KEY_NAMES: &[&str] = &[
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
    ".ssh",
    ".gnupg",
    ".aws",
    ".netrc",
    ".pgpass",
];

/// The other stages than development a `.env` file is made for.
const STAGES: &[&str] = &[
    "live",
    "staging",
    "stage",
    "stg",
    "prd",
    "uat",
    "qa",
    "preprd",
    "ppr",
    "pp",
    "canary",
    "release",
    "master",
    "main",
    "demo",
    "acc",
    "acceptance",
];

/// Why volee never copies the file `path`, relative to the project, into a
/// worktree: what is wrong with its name. `None` when nothing is.
#[must_use]
pub fn refused(path: &str) -> Option<&'static str> {
    if path.is_empty() || path.contains(['*', '?', '\0', '\n']) {
        return Some("it is not the exact name of a file");
    }
    let mut parts = Vec::new();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(name) => parts.push(name.to_string_lossy().to_lowercase()),
            Component::CurDir => {}
            _ => return Some("it leaves the project"),
        }
    }
    if parts.is_empty() {
        return Some("it is not the exact name of a file");
    }
    for name in &parts {
        if name == ".git" {
            return Some("it belongs to git");
        }
        if name.contains("prod") {
            return Some("it is for production");
        }
        if is_env(name)
            && name
                .split(['.', '-', '_'])
                .any(|word| STAGES.contains(&word))
        {
            return Some("it is not for development");
        }
        let end = name.rsplit_once('.').map(|(_, end)| end);
        if end.is_some_and(|end| KEYS.contains(&end))
            || KEY_NAMES.iter().any(|key| name == key)
            || [
                "id_rsa",
                "id_ed25519",
                "credential",
                "service-account",
                "serviceaccount",
            ]
            .iter()
            .any(|word| name.contains(word))
        {
            return Some("it is a key, a certificate or a credential");
        }
    }
    None
}

/// `.env.local`, `.envrc`, but also `staging.env`.
fn is_env(name: &str) -> bool {
    name.starts_with(".env") || name.rsplit_once('.').is_some_and(|(_, end)| end == "env")
}

/// What became of one name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Carried {
    /// It was copied.
    Copied,
    /// The worktree has one already: it is left alone.
    There,
    /// The main checkout has none.
    Missing,
    /// It was refused, and why.
    Refused(String),
}

/// Whether `path` is a file inside `root`, reached without any link.
pub(crate) fn plain_file(root: &Path, path: &Path) -> io::Result<bool> {
    let mut at = root.to_owned();
    let mut parts = path.components().peekable();
    while let Some(part) = parts.next() {
        at.push(part);
        let kind = fs::symlink_metadata(&at)?.file_type();
        let expected = if parts.peek().is_some() {
            kind.is_dir()
        } else {
            kind.is_file()
        };
        if !expected {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Makes the folders of `path` under `root`, never through a link.
pub(crate) fn folders(root: &Path, path: &Path) -> io::Result<bool> {
    let mut at = root.to_owned();
    for part in path.parent().into_iter().flat_map(Path::components) {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Ok(meta) if meta.is_dir() => {}
            Ok(_) => return Ok(false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(&at)?,
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

impl GitCli {
    /// Copies the files `names` of `checkout` into `worktree`, one by one, and
    /// says what became of each. Only what git ignores in the worktree is
    /// copied: a copy never shows as a change.
    ///
    /// # Errors
    ///
    /// When git does not answer or a file cannot be written.
    pub fn carry(
        &self,
        checkout: &Path,
        worktree: &Path,
        names: &[String],
    ) -> Result<Vec<(String, Carried)>, GitError> {
        names
            .iter()
            .map(|name| Ok((name.clone(), self.carry_one(checkout, worktree, name)?)))
            .collect()
    }

    fn carry_one(&self, checkout: &Path, worktree: &Path, name: &str) -> Result<Carried, GitError> {
        let no = |why: &str| Ok(Carried::Refused(why.to_owned()));
        if let Some(why) = refused(name) {
            return no(why);
        }
        let path: PathBuf = Path::new(name)
            .components()
            .filter(|part| matches!(part, Component::Normal(_)))
            .collect();
        let failed = |source: io::Error| GitError::Io {
            action: "copy",
            path: path.clone(),
            source,
        };
        match plain_file(checkout, &path) {
            Ok(true) => {}
            Ok(false) => return no("it is a link or a folder, or is reached through a link"),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Carried::Missing),
            Err(error) => return Err(failed(error)),
        }
        if fs::symlink_metadata(worktree.join(&path)).is_ok() {
            return Ok(Carried::There);
        }
        if !self.ignores(worktree, &path)? {
            return no("git does not ignore it: it would show as a change");
        }
        if !folders(worktree, &path).map_err(failed)? {
            return no("its folder is a link in the worktree");
        }
        copy_new(&checkout.join(&path), &worktree.join(&path)).map_err(failed)?;
        Ok(Carried::Copied)
    }

    fn ignores(&self, dir: &Path, path: &Path) -> Result<bool, GitError> {
        let done = self
            .git(dir)
            .args(["check-ignore", "--quiet", "--"])
            .arg(path)
            .run()?;
        Ok(done.code == Some(0))
    }

    /// The names of the files git ignores in `checkout` that look like local
    /// settings: what volee offers to copy. None of the refused ones.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn local_settings(&self, checkout: &Path) -> Result<Vec<String>, GitError> {
        let listed = self
            .git(checkout)
            .args([
                "ls-files",
                "--others",
                "--ignored",
                "--exclude-standard",
                "--directory",
                "-z",
            ])
            .stdout()?;
        let mut names: Vec<String> = listed
            .split(|byte| *byte == 0)
            .filter_map(|name| std::str::from_utf8(name).ok())
            .filter(|name| {
                let file = name.rsplit('/').next().unwrap_or(name);
                file.starts_with(".env") || file.contains(".local")
            })
            .filter(|name| refused(name).is_none())
            .filter(|name| plain_file(checkout, Path::new(name)).unwrap_or(false))
            .map(str::to_owned)
            .collect();
        names.sort();
        Ok(names)
    }

    /// Those of the files `names` that are in `dir` and that git does not track.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn untracked(&self, dir: &Path, names: &[&str]) -> Result<Vec<String>, GitError> {
        let listed = self
            .git(dir)
            .args(["ls-files", "--others", "-z", "--"])
            .args(names)
            .stdout()?;
        Ok(listed
            .split(|byte| *byte == 0)
            .filter(|name| !name.is_empty())
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect())
    }

    /// The files of the project in `dir`: those git tracks and, with `new`,
    /// those it does not know yet and does not ignore.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn project_files(&self, dir: &Path, new: bool) -> Result<Vec<String>, GitError> {
        let which: &[&str] = if new {
            &["--others", "--exclude-standard"]
        } else {
            &["--cached"]
        };
        let listed = self
            .git(dir)
            .arg("ls-files")
            .args(which)
            .arg("-z")
            .stdout()?;
        Ok(listed
            .split(|byte| *byte == 0)
            .filter(|name| !name.is_empty())
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect())
    }
}

/// Copies with the rights of the original. Fails when `to` came meanwhile.
pub(crate) fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = fs::File::open(from)?;
    let rights = source.metadata()?.permissions();
    let mut target = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    let done = target
        .set_permissions(rights)
        .and_then(|()| io::copy(&mut source, &mut target));
    if done.is_err() {
        // Half a file is worse than none, and this one is ours.
        let _ = fs::remove_file(to);
    }
    done.map(|_| ())
}

#[cfg(test)]
mod tests;
