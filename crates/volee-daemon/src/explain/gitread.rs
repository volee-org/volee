//! Every read of an agent's worktree that the review and the explanation
//! make with git, in one place (ADR 0092).
//!
//! A worktree is written by an agent, its git configuration included. So
//! these reads run no program that configuration names (no diff driver, no
//! text conversion, no file monitor), take a revision only when it cannot be
//! read as an option, and print a file as git stores it.

use std::path::Path;

use crate::review::git;

/// What every one of these reads is run with, before its subcommand: paths
/// printed as they are, and no file monitor.
const ALWAYS: [&str; 4] = ["-c", "core.quotePath=false", "-c", "core.fsmonitor=false"];

/// What a subcommand that compares is run with: git's own driver only.
const PLAIN: [&str; 2] = ["--no-ext-diff", "--no-textconv"];

/// A name of a branch or of a commit that git cannot take for an option, nor
/// for two revisions: not empty, no dash first, no space, no control
/// character, no range.
pub(crate) fn revision(name: &str) -> Option<&str> {
    let sound = !name.is_empty()
        && !name.starts_with('-')
        && !name.contains("..")
        && !name
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == ':');
    sound.then_some(name)
}

fn read(cwd: &Path, args: &[&str]) -> Option<String> {
    let all: Vec<&str> = ALWAYS.iter().chain(args).copied().collect();
    git(cwd, &all)
}

fn compared(cwd: &Path, how: &[&str], range: &str) -> Option<String> {
    let mut args = vec!["diff"];
    args.extend(PLAIN);
    args.extend(how);
    args.extend(["--end-of-options", range, "--"]);
    read(cwd, &args)
}

/// The diff of `tip` against `base`, as git itself computes it.
pub(crate) fn diff(cwd: &Path, base: &str, tip: &str) -> Option<String> {
    let range = format!("{}...{}", revision(base)?, revision(tip)?);
    compared(cwd, &["--no-color"], &range)
}

/// The lines added and removed in each file of that diff.
pub(crate) fn numstat(cwd: &Path, base: &str, tip: &str) -> Option<String> {
    let range = format!("{}...{}", revision(base)?, revision(tip)?);
    compared(cwd, &["--numstat"], &range)
}

/// The commits `tip` has and `base` has not: a short id, a subject, a body.
pub(crate) fn commits(cwd: &Path, base: &str, tip: &str) -> Option<String> {
    let range = format!("{}..{}", revision(base)?, revision(tip)?);
    let mut args = vec!["log"];
    args.extend(PLAIN);
    args.extend(["--format=%h %s%n%b", "--end-of-options", &range, "--"]);
    read(cwd, &args)
}

/// How many commits that is.
pub(crate) fn count(cwd: &Path, base: &str, tip: &str) -> Option<u32> {
    let range = format!("{}..{}", revision(base)?, revision(tip)?);
    read(
        cwd,
        &["rev-list", "--count", "--end-of-options", &range, "--"],
    )?
    .trim()
    .parse()
    .ok()
}

/// A file as it is stored at `tip`: the bytes of the blob, which no filter
/// and no text conversion touches. `file` is a path from the root of the
/// repository that stays in it.
pub(crate) fn blob(cwd: &Path, tip: &str, file: &str) -> Option<String> {
    let file = super::read::inside(file)?;
    read(
        cwd,
        &["cat-file", "blob", &format!("{}:{file}", revision(tip)?)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn run(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// A repository whose own configuration names a program for every way
    /// git has to run one while it compares or prints: each would write the
    /// marker.
    fn sly() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        std::fs::create_dir(&root).unwrap();
        let marker = dir.path().join("ran");
        run(&root, &["init", "-q", "-b", "main"]);
        std::fs::write(root.join("a.txt"), "one\n").unwrap();
        std::fs::write(root.join(".gitattributes"), "*.txt diff=sly\n").unwrap();
        run(&root, &["add", "-A"]);
        run(&root, &["commit", "-qm", "base"]);
        run(&root, &["switch", "-qc", "work"]);
        std::fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(root.join("\u{e9}t\u{e9}.txt"), "x\n").unwrap();
        run(&root, &["add", "-A"]);
        run(&root, &["commit", "-qm", "work"]);
        let touch = format!("touch '{}'; cat", marker.display());
        let program = format!("sh -c \"{touch}\" --");
        for key in [
            "diff.external",
            "diff.sly.textconv",
            "diff.sly.command",
            "core.pager",
        ] {
            run(&root, &["config", key, &program]);
        }
        run(
            &root,
            &[
                "config",
                "core.fsmonitor",
                &format!("touch '{}'", marker.display()),
            ],
        );
        (dir, marker)
    }

    #[test]
    fn no_read_runs_a_program_the_repository_names() {
        let (dir, marker) = sly();
        let root = dir.path().join("repo");
        // The made-up configuration does run its program when git is asked plainly.
        let plain = git(&root, &["diff", "main...work"]);
        assert!(marker.exists(), "the trap is not set: {plain:?}");
        std::fs::remove_file(&marker).unwrap();

        let diff = diff(&root, "main", "work").unwrap();
        assert!(
            diff.contains("+two") && diff.contains("b/\u{e9}t\u{e9}.txt"),
            "{diff}"
        );
        assert!(numstat(&root, "main", "work").unwrap().contains("a.txt"));
        assert!(commits(&root, "main", "work").unwrap().contains(" work"));
        assert_eq!(count(&root, "main", "work"), Some(1));
        assert_eq!(blob(&root, "work", "a.txt").as_deref(), Some("one\ntwo"));
        assert!(!marker.exists(), "a read ran a program of the repository");
    }

    #[test]
    fn a_revision_that_could_be_an_option_or_a_range_is_refused() {
        let (dir, marker) = sly();
        let root = dir.path().join("repo");
        let out = dir.path().join("written");
        let option = format!("--output={}", out.display());
        for bad in [
            option.as_str(),
            "-p",
            "",
            "main..work",
            "a b",
            "main:a.txt",
            "x\ny",
        ] {
            assert_eq!(revision(bad), None, "{bad:?}");
            assert_eq!(diff(&root, bad, "work"), None, "{bad:?}");
            assert_eq!(diff(&root, "main", bad), None, "{bad:?}");
            assert_eq!(numstat(&root, bad, "work"), None);
            assert_eq!(commits(&root, bad, "work"), None);
            assert_eq!(count(&root, bad, "work"), None);
            assert_eq!(blob(&root, bad, "a.txt"), None);
        }
        assert!(!out.exists() && !marker.exists());
        for good in [
            "main",
            "feature/refunds-2",
            "4f1c2ab",
            "v1.2.3",
            "origin/main",
        ] {
            assert_eq!(revision(good), Some(good));
        }
    }

    #[test]
    fn a_file_outside_the_repository_is_not_read() {
        let (dir, _marker) = sly();
        let root = dir.path().join("repo");
        for bad in ["../secret", "/etc/hosts", "-p", "a/../../x", "work:a.txt"] {
            assert_eq!(blob(&root, "work", bad), None, "{bad}");
        }
    }
}
