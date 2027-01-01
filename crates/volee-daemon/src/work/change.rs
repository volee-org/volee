//! `change.tree` and `change.file`: the change of an agent's branch as a pull
//! request shows it (ADR 0086). The tree of its files in reading order, and
//! the diff of one of them, read from git when asked. Nothing is kept: two
//! commits name a change, and the same two give the same answer.

use std::sync::Arc;

use volee_core::change::Limits;
use volee_core::reading::Tables;
use volee_git::change::{FileQuery, TreeQuery};
use volee_git::{GitCli, GitError};
use volee_proto::change::{ChangeTree, FileDiff, FileParams, Parts, PartsParams, TreeParams};

use crate::acts::{one_shown, services};
use crate::error::DaemonError;
use crate::review::Target;
use crate::server::Shared;
use crate::support::blocking;

/// The branch whose change is read, for the agent of `session`.
async fn target(shared: &Arc<Shared>, session: &str) -> Result<Target, DaemonError> {
    let agent = one_shown(&services(shared)?.agents, session).await?;
    Target::of(&agent).ok_or_else(|| {
        DaemonError::NotFound(
            "this agent has no branch with a known base: there is no change to read".to_owned(),
        )
    })
}

/// `change.tree`.
pub(crate) async fn tree(
    shared: &Arc<Shared>,
    params: TreeParams,
) -> Result<ChangeTree, DaemonError> {
    let target = target(shared, &params.session_id).await?;
    let marks = super::marks::place(shared, &target);
    blocking(move || {
        let mut tree = read_tree(&GitCli::new(), &target, &params)?;
        // What the person marked read is kept beside the database (ADR 0086).
        if let Some(marks) = &marks {
            super::marks::read_into(marks, &mut tree);
            super::approval::read_into(marks, &target, &mut tree);
        }
        Ok(tree)
    })
    .await?
}

/// `change.file`.
pub(crate) async fn file(
    shared: &Arc<Shared>,
    params: FileParams,
) -> Result<FileDiff, DaemonError> {
    let target = target(shared, &params.session_id).await?;
    blocking(move || read_file(&GitCli::new(), &target, &params)).await?
}

/// `change.parts`.
pub(crate) async fn parts(shared: &Arc<Shared>, params: PartsParams) -> Result<Parts, DaemonError> {
    let target = target(shared, &params.session_id).await?;
    blocking(move || read_parts(&GitCli::new(), &target, &params)).await?
}

/// A commit a client names: the whole name git gave, never a revision to
/// work out.
fn commit<'a>(what: &str, name: Option<&'a str>) -> Result<Option<&'a str>, DaemonError> {
    match name {
        Some(name)
            if (40..=64).contains(&name.len())
                && name.bytes().all(|byte| byte.is_ascii_hexdigit()) =>
        {
            Ok(Some(name))
        }
        Some(_) => Err(DaemonError::InvalidParams(format!(
            "`{what}` must be the whole name of a commit, as the tree gives it"
        ))),
        None => Ok(None),
    }
}

/// The commit the branch points at.
fn tip(target: &Target) -> Result<String, DaemonError> {
    target.tip().ok_or_else(|| {
        DaemonError::NotFound(format!(
            "the branch {} is not in {}",
            target.branch,
            target.cwd.display()
        ))
    })
}

fn unread(error: &GitError) -> DaemonError {
    match error {
        GitError::UnknownRevision { revision } => {
            DaemonError::NotFound(format!("git knows no commit named {revision}"))
        }
        other => DaemonError::Unavailable(format!("git could not read the change: {other}")),
    }
}

pub(super) fn read_tree(
    git: &GitCli,
    target: &Target,
    params: &TreeParams,
) -> Result<ChangeTree, DaemonError> {
    let since = commit("since", params.since.as_deref())?;
    let to = match commit("to", params.to.as_deref())? {
        Some(to) => to.to_owned(),
        None => tip(target)?,
    };
    let query = TreeQuery {
        base: &target.base,
        to: &to,
        since,
        worktree: true,
        counts: !params.uncounted,
    };
    git.change_tree(&target.cwd, &query, &Tables::default(), Limits::default())
        .map_err(|error| unread(&error))
}

fn read_file(git: &GitCli, target: &Target, params: &FileParams) -> Result<FileDiff, DaemonError> {
    if params.path.is_empty() {
        return Err(DaemonError::InvalidParams(
            "`path` is the path of a file of the change".to_owned(),
        ));
    }
    let limits = Limits::default();
    let to = match commit("to", params.to.as_deref())? {
        Some(to) => to.to_owned(),
        None => tip(target)?,
    };
    let from = match commit("from", params.from.as_deref())? {
        Some(from) => from.to_owned(),
        None => git
            .change_start(&target.cwd, &target.base, &to)
            .map_err(|error| unread(&error))?,
    };
    let query = FileQuery {
        from: &from,
        to: &to,
        path: &params.path,
        offset: params.offset,
        lines: match params.lines {
            None => Some(limits.lines_per_file),
            Some(0) => None,
            Some(lines) => Some(lines),
        },
        context: params.context,
    };
    git.change_file(&target.cwd, &query, &Tables::default(), limits)
        .map_err(|error| unread(&error))?
        .ok_or_else(|| {
            DaemonError::NotFound(format!(
                "{} is not in the change of {}",
                params.path, target.branch
            ))
        })
}

pub(crate) fn read_parts(
    git: &GitCli,
    target: &Target,
    params: &PartsParams,
) -> Result<Parts, DaemonError> {
    let to = match commit("to", params.to.as_deref())? {
        Some(to) => to.to_owned(),
        None => tip(target)?,
    };
    let from = commit("from", params.from.as_deref())?;
    // The files and their counts, then what the manifests say at both ends.
    let query = TreeQuery {
        base: &target.base,
        to: &to,
        since: from,
        worktree: false,
        counts: true,
    };
    let tree = git
        .change_tree(&target.cwd, &query, &Tables::default(), Limits::default())
        .map_err(|error| unread(&error))?;
    git.change_parts(&target.cwd, &tree.from, &tree.to, &tree.files)
        .map_err(|error| unread(&error))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use volee_core::change::{Group, Status};

    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(dir)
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
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// A repository where `feat/x` changes two files of `main`.
    fn work() -> (tempfile::TempDir, Target) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        git(path, &["init", "-q", "-b", "main"]);
        std::fs::write(path.join("lib.rs"), "one\ntwo\n").unwrap();
        git(path, &["add", "-A"]);
        git(path, &["commit", "-q", "-m", "start"]);
        git(path, &["checkout", "-q", "-b", "feat/x"]);
        std::fs::write(path.join("lib.rs"), "one\n2\n").unwrap();
        std::fs::create_dir(path.join("tests")).unwrap();
        let many: Vec<String> = (0..50).map(|n| format!("fn t{n}() {{}}")).collect();
        std::fs::write(path.join("tests/it.rs"), many.join("\n") + "\n").unwrap();
        git(path, &["add", "-A"]);
        git(path, &["commit", "-q", "-m", "work"]);
        let target = Target {
            repo_name: "bench".to_owned(),
            repo_root: path.to_owned(),
            cwd: path.to_owned(),
            branch: "feat/x".to_owned(),
            base: "main".to_owned(),
            guessed: false,
        };
        (dir, target)
    }

    /// git without the configuration of the person.
    fn cli() -> GitCli {
        GitCli::new()
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
    }

    fn params(path: &str) -> FileParams {
        FileParams {
            session_id: "s".to_owned(),
            path: path.to_owned(),
            ..FileParams::default()
        }
    }

    #[test]
    fn the_tree_and_a_file_are_read_at_the_tip_of_the_branch() {
        let (_dir, target) = work();
        let cli = cli();
        let tree = read_tree(&cli, &target, &TreeParams::default()).unwrap();
        let seen: Vec<(Group, &str, Status)> = tree
            .files
            .iter()
            .map(|file| (file.group, file.path.as_str(), file.status))
            .collect();
        assert_eq!(
            seen,
            [
                (Group::Tests, "tests/it.rs", Status::Added),
                (Group::Code, "lib.rs", Status::Modified)
            ]
        );
        assert_eq!(tree.to, git(&target.cwd, &["rev-parse", "feat/x"]));
        assert_eq!((tree.counts.added, tree.counts.removed), (51, 1));

        let diff = read_file(&cli, &target, &params("lib.rs")).unwrap();
        assert_eq!(
            (diff.from.as_str(), diff.to.as_str()),
            (&*tree.from, &*tree.to)
        );
        assert_eq!(diff.lines, 3);

        // The limit of the caller, then everything.
        let mut cut = params("tests/it.rs");
        cut.lines = Some(20);
        let diff = read_file(&cli, &target, &cut).unwrap();
        assert_eq!(
            diff.rest.map(|rest| (rest.offset, rest.lines)),
            Some((20, 30))
        );
        cut.lines = Some(0);
        assert_eq!(read_file(&cli, &target, &cut).unwrap().rest, None);

        let uncounted = TreeParams {
            uncounted: true,
            ..TreeParams::default()
        };
        assert!(read_tree(&cli, &target, &uncounted).unwrap().uncounted);
    }

    #[test]
    fn a_repository_without_manifests_has_no_parts() {
        let (_dir, target) = work();
        let parts = read_parts(&cli(), &target, &PartsParams::default()).unwrap();
        assert!(parts.parts.is_empty() && !parts.worth_drawing());
        assert_eq!((parts.declared, parts.outside), (0, 2));
        assert_eq!(parts.to, git(&target.cwd, &["rev-parse", "feat/x"]));
    }

    #[test]
    fn what_is_not_there_is_said_and_a_revision_is_never_worked_out() {
        let (_dir, target) = work();
        let cli = cli();
        let missing = read_file(&cli, &target, &params("nowhere.rs")).unwrap_err();
        assert!(matches!(&missing, DaemonError::NotFound(why) if why.contains("feat/x")));

        let mut named = params("lib.rs");
        named.from = Some("main".to_owned());
        let refused = read_file(&cli, &target, &named).unwrap_err();
        assert!(matches!(refused, DaemonError::InvalidParams(_)));
        let since = TreeParams {
            since: Some("--output=/tmp/x".to_owned()),
            ..TreeParams::default()
        };
        assert!(matches!(
            read_tree(&cli, &target, &since).unwrap_err(),
            DaemonError::InvalidParams(_)
        ));
        let gone = TreeParams {
            since: Some("0".repeat(40)),
            ..TreeParams::default()
        };
        assert!(matches!(
            read_tree(&cli, &target, &gone).unwrap_err(),
            DaemonError::NotFound(_)
        ));

        let elsewhere = Target {
            branch: "feat/gone".to_owned(),
            ..target
        };
        assert!(matches!(
            read_tree(&cli, &elsewhere, &TreeParams::default()).unwrap_err(),
            DaemonError::NotFound(_)
        ));
    }
}
