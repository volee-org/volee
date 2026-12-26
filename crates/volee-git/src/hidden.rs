//! What removing a worktree would lose and that git calls clean (ADR 0028): a
//! change git was told not to look at, and a commit no branch has. Read only
//! when a removal is judged.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::num::NonZeroUsize;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::GitCli;
use crate::command::Runner;

/// How many files are hashed by one command.
const AT_ONCE: usize = 200;

/// Why the worktree at `dir` stays although git calls it clean, with what gets
/// it back. `None` when it hides nothing.
#[must_use]
pub fn hidden(dir: &Path) -> Option<String> {
    let unread = || Some("volee could not read what git does not show in it".to_owned());
    let (Some(files), Some(commits)) = (unlooked(dir), left(dir)) else {
        return unread();
    };
    if let Some(first) = files.first() {
        let more = match files.len() - 1 {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        return Some(format!(
            "git was told not to look at {first}{more} (assume-unchanged or skip-worktree), and \
             removing it would lose what changed there. To see it: git update-index \
             --no-assume-unchanged --no-skip-worktree <file>"
        ));
    }
    let (id, subject) = commits.first()?;
    let more = match commits.len() - 1 {
        0 => String::new(),
        n => format!(" (and {n} more like it)"),
    };
    Some(format!(
        "the commit {id} \"{subject}\"{more} was made there on no branch, and nothing would hold \
         it any more. To keep it: git branch <name> {id}"
    ))
}

/// The files git was told not to look at and that are not as the index says. One
/// that is not there loses nothing: that is what a sparse checkout does.
fn unlooked(dir: &Path) -> Option<Vec<String>> {
    let listed = git(dir, &["ls-files", "-v", "-s", "-z"])?;
    let mut changed = Vec::new();
    let mut to_hash: Vec<(&[u8], &[u8])> = Vec::new();
    for entry in listed.split(|b| *b == 0).filter(|entry| !entry.is_empty()) {
        // `h 100644 <object> 0<tab><path>`: small when assumed unchanged.
        let tag = entry[0];
        if !tag.is_ascii_lowercase() && tag != b'S' {
            continue;
        }
        let tab = entry.iter().position(|b| *b == b'\t')?;
        let (head, path) = (&entry[..tab], &entry[tab + 1..]);
        let object = head.split(|b| *b == b' ').nth(2)?;
        match dir.join(OsStr::from_bytes(path)).symlink_metadata() {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return None,
            Ok(meta) if meta.is_file() => to_hash.push((path, object)),
            // A submodule that was not fetched is an empty folder.
            Ok(meta) if meta.is_dir() => {
                let mut inside = std::fs::read_dir(dir.join(OsStr::from_bytes(path))).ok()?;
                if inside.next().is_some() {
                    changed.push(path);
                }
            }
            // A link: rare enough not to be compared.
            Ok(_) => changed.push(path),
        }
    }
    for some in to_hash.chunks(AT_ONCE) {
        let mut args: Vec<&OsStr> = vec![OsStr::new("hash-object"), OsStr::new("--")];
        args.extend(some.iter().map(|(path, _)| OsStr::from_bytes(path)));
        let now = git(dir, &args)?;
        let now: Vec<&[u8]> = now
            .split(|b| *b == b'\n')
            .filter(|id| !id.is_empty())
            .collect();
        if now.len() != some.len() {
            return None;
        }
        let pairs = some.iter().zip(now);
        changed.extend(
            pairs
                .filter(|((_, was), now)| was != now)
                .map(|((path, _), _)| *path),
        );
    }
    let names = changed.into_iter();
    Some(
        names
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect(),
    )
}

/// The commits this worktree was at, on no branch, when it went elsewhere, and
/// that no branch, tag or remote branch has. git then writes the whole commit id
/// in the log of `HEAD`, which goes with the worktree. What an amend or a rebase
/// leaves behind is not written that way.
fn left(dir: &Path) -> Option<Vec<(String, String)>> {
    let log = git(
        dir,
        &["log", "--walk-reflogs", "--format=%gs", "HEAD", "--"],
    )?;
    let log = String::from_utf8_lossy(&log);
    let ids: BTreeSet<&str> = log
        .lines()
        .filter_map(|line| line.strip_prefix("checkout: moving from "))
        .filter_map(|line| line.split(' ').next())
        .filter(|from| from.len() >= 40 && from.bytes().all(|b| b.is_ascii_hexdigit()))
        .collect();
    if ids.is_empty() {
        return Some(Vec::new());
    }
    let mut args = vec![
        "log",
        "--ignore-missing",
        "--no-show-signature",
        "--no-color",
    ];
    args.push("--format=%H %h %s");
    args.extend(&ids);
    args.extend(["--not", "--branches", "--tags", "--remotes", "--"]);
    let out = git(dir, &args)?;
    let found = String::from_utf8_lossy(&out);
    let found = found.lines().filter_map(|line| {
        let (id, rest) = line.split_once(' ')?;
        let (short, subject) = rest.split_once(' ').unwrap_or((rest, ""));
        ids.contains(id)
            .then(|| (short.to_owned(), subject.to_owned()))
    });
    Some(found.collect())
}

fn git<S: AsRef<OsStr>>(dir: &Path, args: &[S]) -> Option<Vec<u8>> {
    Runner::git(PathBuf::from("git"), NonZeroUsize::MIN)
        .request(dir, GitCli::DEFAULT_TIMEOUT)
        .args(args)
        .stdout()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// A worktree on the branch `work`, with two files.
    fn worktree() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let (root, tree) = (dir.path().join("shop"), dir.path().join("work"));
        std::fs::create_dir_all(root.join("sub")).unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
        std::fs::write(root.join("a.txt"), "a\n").unwrap();
        std::fs::write(root.join("sub/b é.txt"), "b\n").unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "first"]);
        let path = tree.to_str().unwrap();
        git(&root, &["worktree", "add", "-q", "-b", "work", path]);
        (dir, tree)
    }

    fn commit(tree: &Path, message: &str) {
        git(tree, &["commit", "-q", "--allow-empty", "-m", message]);
    }

    #[test]
    fn a_change_git_was_told_not_to_look_at_is_seen() {
        for flag in ["--assume-unchanged", "--skip-worktree"] {
            let (_dir, tree) = worktree();
            for file in ["a.txt", "sub/b é.txt"] {
                git(&tree, &["update-index", flag, file]);
            }
            assert_eq!(hidden(&tree), None, "{flag}, and nothing changed");
            std::fs::write(tree.join("sub/b é.txt"), "only here\n").unwrap();
            assert_eq!(git(&tree, &["status", "--porcelain"]), "");
            let why = hidden(&tree).unwrap();
            assert!(why.contains("not to look at sub/b é.txt (assume"), "{why}");
        }
    }

    #[test]
    fn a_sparse_checkout_hides_nothing() {
        let (_dir, tree) = worktree();
        git(&tree, &["sparse-checkout", "set", "--no-cone", "/a.txt"]);
        assert!(!tree.join("sub").exists());
        assert_eq!(hidden(&tree), None);
    }

    #[test]
    fn a_commit_made_on_no_branch_is_seen_until_something_holds_it() {
        let (_dir, tree) = worktree();
        git(&tree, &["switch", "-q", "--detach"]);
        git(&tree, &["switch", "-q", "work"]);
        assert_eq!(hidden(&tree), None, "only looked");
        git(&tree, &["switch", "-q", "--detach"]);
        commit(&tree, "alone");
        git(&tree, &["switch", "-q", "work"]);
        let why = hidden(&tree).unwrap();
        assert!(
            why.contains("\"alone\" was made there on no branch"),
            "{why}"
        );
        let id = why.rsplit(' ').next().unwrap();
        git(&tree, &["branch", "kept", id]);
        assert_eq!(hidden(&tree), None);
    }

    #[test]
    fn what_an_amend_or_a_rebase_leaves_behind_is_no_loss() {
        let (dir, tree) = worktree();
        commit(&tree, "one");
        commit(&tree, "two");
        git(
            &tree,
            &["commit", "-q", "--allow-empty", "--amend", "-m", "2"],
        );
        commit(&dir.path().join("shop"), "on main");
        git(
            &tree,
            &["rebase", "-q", "--keep-empty", "--force-rebase", "main"],
        );
        git(&tree, &["reset", "-q", "--hard", "HEAD~1"]);
        assert_eq!(hidden(&tree), None);
    }
}
