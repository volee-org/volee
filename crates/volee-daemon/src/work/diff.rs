//! The files a branch changes against its base, counted and ordered
//! by what a reader should look at first.

// Style lints that cost more than they give in this parsing code.
#![allow(
    clippy::assert_is_empty,
    clippy::format_push_string,
    clippy::items_after_statements,
    clippy::struct_field_names,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::case_sensitive_file_extension_comparisons
)]

use std::path::Path;
use std::process::Command;

use serde::Serialize;

/// What `git diff` may print before volee stops reading it.
const MAX_OUTPUT: usize = 12_000_000;

/// How a file changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Status {
    Added,
    Modified,
    Deleted,
    Renamed,
}

/// What a file is for, which decides how soon a reader should see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Category {
    Source,
    Test,
    Docs,
    Config,
    /// A lock file: never read, collapsed.
    Lock,
    /// Generated or built output: collapsed.
    Generated,
}

/// One file of the diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileDiff {
    pub(crate) path: String,
    pub(crate) status: Status,
    pub(crate) insertions: u32,
    pub(crate) deletions: u32,
    pub(crate) category: Category,
}

/// The output of `git <args>` in `cwd`, trimmed, when it succeeds.
fn git_line(cwd: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|line| !line.is_empty())
}

/// What the diff is taken against: `base...branch` (the merge base, so only
/// what the branch changed), and, when `cwd` has the branch checked out, the
/// merge base itself, so that what the working tree holds on top of the
/// commits (a file the person saved in their editor) shows too.
fn revisions(cwd: &Path, base: &str, branch: &str) -> String {
    let on_branch = git_line(cwd, &["symbolic-ref", "--short", "HEAD"]).as_deref() == Some(branch);
    if on_branch && let Some(merge_base) = git_line(cwd, &["merge-base", base, "HEAD"]) {
        return merge_base;
    }
    format!("{base}...{branch}")
}

/// Runs the diff of `branch` against `base` in `cwd`: what the branch
/// changed, plus uncommitted changes to tracked files when it is checked out
/// there.
pub(crate) fn run(cwd: &Path, base: &str, branch: &str) -> Result<Vec<FileDiff>, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args([
            "-c",
            "core.quotepath=off",
            "diff",
        ])
        // git's own way to compare two files and to show one.
        .args(volee_git::OWN_DRIVER)
        .args(["--no-color", "-M", "--end-of-options"])
        .arg(revisions(cwd, base, branch))
        .output()
        .map_err(|error| format!("git could not run: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git diff failed: {}", stderr.trim()));
    }
    let bytes = &output.stdout[..output.stdout.len().min(MAX_OUTPUT)];
    Ok(split(&String::from_utf8_lossy(bytes)))
}

/// Splits a unified diff per file and sorts the files for reading.
pub(crate) fn split(unified: &str) -> Vec<FileDiff> {
    let mut chunks: Vec<Vec<&str>> = Vec::new();
    for line in unified.lines() {
        if line.starts_with("diff --git ") {
            chunks.push(vec![line]);
        } else if let Some(chunk) = chunks.last_mut() {
            chunk.push(line);
        }
    }
    let mut files: Vec<FileDiff> = chunks.iter().map(|chunk| file_of(chunk)).collect();
    files.sort_by(|a, b| {
        a.category
            .cmp(&b.category)
            .then((b.insertions + b.deletions).cmp(&(a.insertions + a.deletions)))
            .then_with(|| a.path.cmp(&b.path))
    });
    files
}

fn file_of(chunk: &[&str]) -> FileDiff {
    let header = chunk.first().copied().unwrap_or_default();
    let mut old_path = None;
    let mut new_path = None;
    let mut status = Status::Modified;
    let (mut insertions, mut deletions) = (0, 0);
    let mut in_hunk = false;
    for line in chunk.iter().skip(1) {
        if in_hunk {
            match line.as_bytes().first() {
                Some(b'+') => insertions += 1,
                Some(b'-') => deletions += 1,
                _ => {}
            }
            continue;
        }
        if line.starts_with("@@") {
            in_hunk = true;
        } else if line.starts_with("new file mode") {
            status = Status::Added;
        } else if line.starts_with("deleted file mode") {
            status = Status::Deleted;
        } else if let Some(from) = line.strip_prefix("rename from ") {
            status = Status::Renamed;
            old_path = Some(from.to_owned());
        } else if let Some(to) = line.strip_prefix("rename to ") {
            new_path = Some(to.to_owned());
        } else if let Some(path) = line.strip_prefix("+++ b/") {
            new_path = Some(path.to_owned());
        } else if let Some(path) = line.strip_prefix("--- a/") {
            old_path.get_or_insert_with(|| path.to_owned());
        }
    }
    let path = new_path
        .or_else(|| {
            // A deleted file has no `+++ b/` line.
            (status == Status::Deleted)
                .then(|| old_path.clone())
                .flatten()
        })
        .or_else(|| header_path(header))
        .unwrap_or_else(|| "(unknown)".to_owned());
    FileDiff {
        category: categorize(&path),
        path,
        status,
        insertions,
        deletions,
    }
}

/// The path out of `diff --git a/x b/x`, for a change with no `+++` line
/// (a mode change, a binary file).
fn header_path(header: &str) -> Option<String> {
    let rest = header.strip_prefix("diff --git a/")?;
    let (_, new) = rest.rsplit_once(" b/")?;
    Some(new.to_owned())
}

/// What a path is for.
pub(crate) fn categorize(path: &str) -> Category {
    let lower = path.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    const LOCKS: [&str; 12] = [
        "cargo.lock",
        "package-lock.json",
        "bun.lock",
        "bun.lockb",
        "yarn.lock",
        "pnpm-lock.yaml",
        "poetry.lock",
        "gemfile.lock",
        "composer.lock",
        "go.sum",
        "flake.lock",
        "uv.lock",
    ];
    if LOCKS.contains(&name) || name.ends_with(".lock") {
        return Category::Lock;
    }
    let generated_dir = lower.split('/').any(|part| {
        matches!(
            part,
            "dist" | "build" | "generated" | "node_modules" | "target"
        )
    });
    if generated_dir
        || name.contains(".min.")
        || name.ends_with(".map")
        || name.ends_with(".pb.go")
        || name.ends_with(".generated.ts")
    {
        return Category::Generated;
    }
    let in_test_dir = lower.split('/').any(|part| {
        matches!(
            part,
            "test" | "tests" | "__tests__" | "spec" | "specs" | "journeys"
        )
    });
    if in_test_dir
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains("_test.")
        || name.starts_with("test_")
        || name.ends_with(".snap")
    {
        return Category::Test;
    }
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    if matches!(extension, Some("md" | "mdx" | "txt" | "rst" | "adoc"))
        || lower.starts_with("docs/")
        || name.starts_with("license")
    {
        return Category::Docs;
    }
    if matches!(
        extension,
        Some("toml" | "yaml" | "yml" | "json" | "ini" | "cfg" | "env" | "lua")
    ) && !lower.starts_with("src/")
        || name.starts_with('.')
        || matches!(name, "justfile" | "makefile" | "dockerfile")
    {
        return Category::Config;
    }
    Category::Source
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "diff --git a/Cargo.lock b/Cargo.lock\n\
index 1..2 100644\n--- a/Cargo.lock\n+++ b/Cargo.lock\n@@ -1,2 +1,3 @@\n a\n+b\n+c\n d\n\
diff --git a/tests/api.rs b/tests/api.rs\nnew file mode 100644\nindex 0..1\n--- /dev/null\n+++ b/tests/api.rs\n@@ -0,0 +1,2 @@\n+fn t() {}\n+fn u() {}\n\
diff --git a/src/lib.rs b/src/lib.rs\nindex 3..4 100644\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,3 +1,3 @@\n-old\n+new\n--- not a header, a removed line\n keep\n\
diff --git a/src/gone.rs b/src/gone.rs\ndeleted file mode 100644\nindex 5..0\n--- a/src/gone.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-bye\n\
diff --git a/old.md b/new.md\nsimilarity index 90%\nrename from old.md\nrename to new.md\n\
diff --git a/img.png b/img.png\nnew file mode 100644\nBinary files /dev/null and b/img.png differ\n";

    #[test]
    fn files_are_split_counted_and_ordered_for_reading() {
        let diff = split(SAMPLE);
        let order: Vec<&str> = diff.iter().map(|f| f.path.as_str()).collect();
        // Source first (largest change first), then tests, docs, locks last.
        assert_eq!(
            order,
            [
                "src/lib.rs",
                "src/gone.rs",
                "img.png",
                "tests/api.rs",
                "new.md",
                "Cargo.lock"
            ]
        );
    }

    #[test]
    fn counts_and_statuses_are_right() {
        let diff = split(SAMPLE);
        let get = |path: &str| diff.iter().find(|f| f.path == path).unwrap();
        let lib = get("src/lib.rs");
        assert_eq!(
            (lib.insertions, lib.deletions),
            (1, 2),
            "a removed '--' line counts"
        );
        assert_eq!(lib.status, Status::Modified);
        assert_eq!(get("tests/api.rs").status, Status::Added);
        assert_eq!(get("tests/api.rs").insertions, 2);
        assert_eq!(get("src/gone.rs").status, Status::Deleted);
        assert_eq!(get("new.md").status, Status::Renamed);
        assert_eq!(get("Cargo.lock").category, Category::Lock);
    }

    #[test]
    fn categories_follow_the_path() {
        assert_eq!(categorize("src/main.rs"), Category::Source);
        assert_eq!(categorize("ui/src/App.svelte"), Category::Source);
        assert_eq!(categorize("ui/tests/ui.test.ts"), Category::Test);
        assert_eq!(categorize("crates/x/src/a_test.rs"), Category::Test);
        assert_eq!(categorize("README.md"), Category::Docs);
        assert_eq!(categorize("docs/src/adr/0001.md"), Category::Docs);
        assert_eq!(categorize("Cargo.toml"), Category::Config);
        assert_eq!(categorize(".github/workflows/ci.yml"), Category::Config);
        assert_eq!(categorize("ui/package-lock.json"), Category::Lock);
        assert_eq!(categorize("ui/dist/app.js"), Category::Generated);
        assert_eq!(categorize("static/app.min.js"), Category::Generated);
    }

    fn run_git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    #[test]
    fn a_file_saved_in_the_checked_out_worktree_shows_in_the_diff() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().canonicalize().unwrap();
        run_git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-q", "-m", "init"]);
        run_git(&repo, &["switch", "-q", "-c", "feat"]);
        std::fs::write(repo.join("b.txt"), "two\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-q", "-m", "add b"]);
        let committed = run(&repo, "main", "feat").unwrap();
        assert_eq!(committed.len(), 1);
        assert_eq!(committed[0].insertions, 1);
        // The person saves a line in their editor: tracked, not committed.
        std::fs::write(repo.join("b.txt"), "two\nthree\n").unwrap();
        let saved = run(&repo, "main", "feat").unwrap();
        assert_eq!(saved[0].insertions, 2, "the saved line shows");
        // From another checkout (the branch is not checked out here) only commits count.
        run_git(&repo, &["stash", "-q"]);
        run_git(&repo, &["switch", "-q", "main"]);
        std::fs::write(repo.join("a.txt"), "dirty\n").unwrap();
        let elsewhere = run(&repo, "main", "feat").unwrap();
        assert_eq!(elsewhere.len(), 1);
        assert_eq!(elsewhere[0].path, "b.txt");
        assert_eq!(elsewhere[0].insertions, 1);
    }

    /// The repository names a program to compare two files and another to show
    /// one, each leaving a file when it runs: the diff is read without them.
    #[test]
    fn the_diff_is_read_with_gits_own_driver() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (repo, marks) = (root.join("repo"), root.join("marks"));
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::create_dir_all(&marks).unwrap();
        let program = |name: &str, then: &str| {
            let path = root.join(name);
            let mark = marks.join(name);
            let script = format!("#!/bin/sh\n: > '{}'\n{then}\n", mark.display());
            std::fs::write(&path, script).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path.display().to_string()
        };
        let ran = || {
            let mut names: Vec<String> = std::fs::read_dir(&marks)
                .unwrap()
                .map(|entry| entry.unwrap())
                .map(|entry| {
                    std::fs::remove_file(entry.path()).unwrap();
                    entry.file_name().to_string_lossy().into_owned()
                })
                .collect();
            names.sort();
            names
        };
        run_git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join(".gitattributes"), "*.txt diff=made\n").unwrap();
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        run_git(&repo, &["add", "."]);
        run_git(&repo, &["commit", "-q", "-m", "init"]);
        run_git(&repo, &["switch", "-q", "-c", "feat"]);
        std::fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap();
        run_git(&repo, &["commit", "-q", "-am", "two"]);
        std::fs::write(repo.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        let compare = program("compare", "exit 0");
        let show = program("show", "cat \"$1\"");
        run_git(&repo, &["config", "diff.external", &compare]);
        run_git(&repo, &["config", "diff.made.textconv", &show]);

        // Asked plainly, git runs what the repository names.
        run_git(&repo, &["--no-pager", "diff", "--output=/dev/null"]);
        run_git(
            &repo,
            &["--no-pager", "log", "-p", "-1", "--output=/dev/null"],
        );
        assert!(!ran().is_empty(), "the repository is set as the test says");

        let files = run(&repo, "main", "feat").unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].insertions, 2);
        assert_eq!(ran(), Vec::<String>::new());
    }

    #[test]
    fn an_empty_diff_has_no_files() {
        assert!(split("").is_empty());
        assert!(split("garbage\nlines\n").is_empty());
    }
}
