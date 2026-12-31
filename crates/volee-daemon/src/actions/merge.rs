//! Merging a finished change: the daemon merges, with delivery evidence (ADR
//! 0006) and by the repository's method (ADR 0013).
//!
//! - A repository whose `origin` is on a forge: the pull request at the tip
//!   of the branch, through the forge client (`gh`); a draft is marked ready,
//!   the method is the repository's `merge` setting, else the first one it
//!   allows.
//! - Any other repository: a merge commit of the branch into the base branch
//!   in the main checkout, which must have the base checked out and be clean.
//!
//! A merge that is refused changes nothing and says why. One that failed on
//! the way is said apart ([`NotMerged::Unconfirmed`]): something may have
//! changed. A merge that went through is checked afterwards: git (or the
//! forge) must show the tip in the base. The branch is never deleted.

use volee_core::delivery::{ChecksState, PrState, PullRequest};
use volee_git::{BranchHead, DeliveryQuery, Forge, Git, GitError, MergeMethod, MergeRefusal};

use crate::review::Target;

/// What a merge did, in words for the journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Merged {
    /// One sentence: what was merged and the evidence.
    pub(crate) message: String,
}

/// Why a merge does not go once the branch moved.
pub(crate) const MOVED: &str = "the branch moved since it was read, read it again";

/// How a merge is asked for.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Ask {
    /// Refuse a pull request whose checks did not pass, or are not known, whatever
    /// the forge would accept.
    pub(crate) checks_passed: bool,
    /// Wait for checks that pass to have been read twice: nobody looks at this merge.
    pub(crate) checks_twice: bool,
    /// Check, and merge nothing.
    pub(crate) dry_run: bool,
}

/// Why a merge is not reported as done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NotMerged {
    /// Refused, and nothing changed.
    Refused(String),
    /// Not now, and nothing changed: the checks are not over, or not known yet.
    Waits(String),
    /// The same, for checks that pass and are read once more before the merge.
    Soon(String),
    /// Something was done, or may have been: only looking tells.
    Unconfirmed(String),
}

impl std::fmt::Display for NotMerged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Self::Refused(why) | Self::Waits(why) | Self::Soon(why) | Self::Unconfirmed(why)) =
            self;
        f.write_str(why)
    }
}

impl From<String> for NotMerged {
    fn from(why: String) -> Self {
        Self::Refused(why)
    }
}

/// Merges `target`'s branch into its base, at `tip`: what was read, and nothing that came
/// since. Blocking (git, the forge).
pub(crate) fn merge(
    git: &dyn Git,
    forge: Option<&dyn Forge>,
    method: Option<MergeMethod>,
    target: &Target,
    tip: &str,
    ask: Ask,
) -> Result<Merged, NotMerged> {
    let would = |where_: &str| Merged {
        message: format!(
            "Would merge {} into {}{where_}.",
            target.branch, target.base
        ),
    };
    let now = target
        .tip()
        .ok_or_else(|| "the branch has no commit to merge".to_owned())?;
    if now != tip {
        return Err(NotMerged::Refused(MOVED.to_owned()));
    }
    let short = &tip[..tip.len().min(7)];
    let origin = git
        .origin(&target.repo_root)
        .map_err(|error| error.to_string())?;
    let Some(slug) = origin else {
        if ask.dry_run {
            return Ok(would(
                " in the main checkout, which must have it checked out and be clean",
            ));
        }
        return local(git, target, tip, short);
    };
    let forge = forge.ok_or_else(|| {
        "volee has no forge client to merge with (the GitHub CLI, signed in)".to_owned()
    })?;
    let head = BranchHead {
        branch: &target.branch,
        origin: Some(&slug),
        tip,
    };
    let pull_request = forge
        .pull_request(&target.repo_root, &head)
        .map_err(|error| error.to_string())?
        .filter(|pr| matches!(pr.state, PrState::Open | PrState::Draft))
        .ok_or_else(|| {
            format!(
                "{} has no open pull request at its tip {short}: push the branch and open one",
                target.branch
            )
        })?;
    may_merge(&pull_request, target, ask)?;
    if ask.dry_run {
        return Ok(would(&format!(
            " on the forge (pull request #{})",
            pull_request.number
        )));
    }
    let done = forge.merge(&target.repo_root, &pull_request, method);
    // The evidence, also after an error: what the forge says now.
    let after = forge.pull_request(&target.repo_root, &head);
    let number = pull_request.number;
    match (done, after) {
        (done, Ok(Some(pr))) if pr.state == PrState::Merged => {
            let how = done.map_or_else(|_| String::new(), |used| format!("{}, ", used.name()));
            Ok(Merged {
                message: format!(
                    "Merged {} into {} on the forge ({how}pull request #{}). Evidence: the forge says it is merged.",
                    target.branch, target.base, pr.number
                ),
            })
        }
        (Ok(_), Ok(_)) => Err(NotMerged::Unconfirmed(format!(
            "the forge accepted the merge of #{number} but does not show it merged yet (it may \
             wait in a merge queue): check the pull request"
        ))),
        (Ok(_), Err(error)) => Err(NotMerged::Unconfirmed(format!(
            "the forge accepted the merge of #{number}, but cannot confirm it: {error}"
        ))),
        (Err(why), Ok(Some(pr))) if pr.state == pull_request.state => {
            Err(NotMerged::Refused(why.to_string()))
        }
        (Err(why), Ok(Some(pr)))
            if (pull_request.state, pr.state) == (PrState::Draft, PrState::Open) =>
        {
            Err(NotMerged::Unconfirmed(format!(
                "the draft #{number} was marked ready for review, then the merge failed: {why}"
            )))
        }
        (Err(why), _) => Err(NotMerged::Unconfirmed(format!(
            "{why}; the forge does not say what became of #{number}: check the pull request"
        ))),
    }
}

/// Whether this pull request is what was asked for: into the base that was
/// announced, and for a lead or a rule with checks that pass.
fn may_merge(pull_request: &PullRequest, target: &Target, ask: Ask) -> Result<(), NotMerged> {
    let number = pull_request.number;
    match pull_request.base.as_deref() {
        Some(base) if base == target.base => {}
        Some(base) => {
            return Err(format!(
                "the pull request #{number} goes into {base}, not into {}: change its base on \
                 the forge, or the base of this repository in config.lua",
                target.base
            )
            .into());
        }
        None => {
            return Err(format!(
                "the forge does not say which branch the pull request #{number} goes into"
            )
            .into());
        }
    }
    if !ask.checks_passed {
        return Ok(());
    }
    let checks = format!("the checks of the pull request #{number}");
    match pull_request.checks {
        ChecksState::PassingOnce if ask.checks_twice => Err(NotMerged::Soon(format!(
            "{checks} pass: volee reads them once more in a minute, and merges if nothing changed"
        ))),
        ChecksState::None | ChecksState::PassingOnce | ChecksState::Passing => Ok(()),
        ChecksState::Failing => Err(NotMerged::Refused(format!("{checks} fail"))),
        ChecksState::Unread => Err(NotMerged::Refused(format!(
            "{checks} could not be read, which does not mean that there are none"
        ))),
        ChecksState::Pending => Err(NotMerged::Waits(format!("{checks} still run"))),
        ChecksState::Unknown => Err(NotMerged::Waits(format!(
            "{checks} are not known yet: none is listed, and its commit is new there. Ask again \
             in two minutes"
        ))),
    }
}

fn local(git: &dyn Git, target: &Target, tip: &str, short: &str) -> Result<Merged, NotMerged> {
    // The local branch by its full name: `origin`'s copy does not move here.
    let base = format!("refs/heads/{}", target.base);
    let base_tip = || {
        git.branch_tip(&target.repo_root, &target.base)
            .ok()
            .flatten()
    };
    let before = base_tip();
    let commit = git
        .merge(&target.repo_root, &target.branch, tip, &target.base)
        .map_err(|error| match error {
            // Never "check it out there first" for a base volee made up.
            GitError::MergeRefused {
                reason: MergeRefusal::NotOnBase { base, .. },
                ..
            } if target.guessed => {
                NotMerged::Refused(guessed_base_refusal(&target.repo_name, &base))
            }
            GitError::MergeRefused {
                reason: MergeRefusal::Unfinished { .. },
                ..
            } => NotMerged::Unconfirmed(error.to_string()),
            // What the person can do comes first: a line cuts the end.
            GitError::MergeRefused {
                reason: reason @ MergeRefusal::Conflict { .. },
                ..
            } if before.is_some() && base_tip() == before => NotMerged::Refused(reason.to_string()),
            error if before.is_some() && base_tip() == before => {
                NotMerged::Refused(error.to_string())
            }
            error => NotMerged::Unconfirmed(format!(
                "{error}; {} moved meanwhile: check the repository",
                target.base
            )),
        })?;
    let report = git
        .delivery(
            &target.cwd,
            &DeliveryQuery {
                branch: &target.branch,
                base: &base,
                unmerged_tip: Some(tip),
            },
        )
        .map_err(|error| {
            NotMerged::Unconfirmed(format!("merged, but the evidence cannot be read: {error}"))
        })?;
    if !report.delivery.merged_into_base {
        return Err(NotMerged::Unconfirmed(format!(
            "git made the merge commit {} but the tip {short} is not in {}: check the repository",
            &commit[..commit.len().min(7)],
            target.base
        )));
    }
    Ok(Merged {
        message: format!(
            "Merged {} into {} locally (merge commit {}). Evidence: its tip {short} is part of {}.",
            target.branch,
            target.base,
            &commit[..commit.len().min(7)],
            target.base
        ),
    })
}

/// What a refused merge says when the base is only a guess.
pub(crate) fn guessed_base_refusal(repo: &str, base: &str) -> String {
    format!(
        "nothing says which branch this work goes into ({base} is only volee's guess). Set it in \
         config.lua, then restart the daemon: repos = {{ [\"{repo}\"] = {{ path = \"...\", \
         base = \"...\" }} }}"
    )
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::Mutex;

    use volee_git::{ForgeStatus, GitCli};

    use super::*;

    fn run(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .current_dir(dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }

    /// A repository on `main` with a worktree on `feat` holding one commit.
    fn fixture() -> (tempfile::TempDir, Target) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let repo = root.join("alpha");
        std::fs::create_dir_all(&repo).unwrap();
        run(&repo, &["init", "-q", "-b", "main"]);
        // The merge commit made by GitCli needs an identity: not every machine has one.
        run(&repo, &["config", "user.name", "t"]);
        run(&repo, &["config", "user.email", "t@t"]);
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        run(&repo, &["add", "."]);
        run(&repo, &["commit", "-q", "-m", "init"]);
        let tree = root.join("alpha-feat");
        run(
            &repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "feat",
                tree.to_str().unwrap(),
            ],
        );
        std::fs::write(tree.join("b.txt"), "two\n").unwrap();
        run(&tree, &["add", "."]);
        run(&tree, &["commit", "-q", "-m", "feat: add b"]);
        let target = Target {
            repo_name: "alpha".into(),
            repo_root: repo,
            cwd: tree,
            branch: "feat".into(),
            base: "main".into(),
            guessed: false,
        };
        (dir, target)
    }

    /// At the commit the branch is at.
    fn merge(
        git: &dyn Git,
        forge: Option<&dyn Forge>,
        method: Option<MergeMethod>,
        target: &Target,
        ask: Ask,
    ) -> Result<Merged, NotMerged> {
        let tip = target.tip().unwrap_or_default();
        super::merge(git, forge, method, target, &tip, ask)
    }

    #[test]
    fn a_commit_nobody_read_is_not_merged() {
        let (_dir, target) = fixture();
        let read = target.tip().unwrap();
        run(
            &target.cwd,
            &["commit", "-q", "--allow-empty", "-m", "one more"],
        );
        let forge = FakeForge::new(PrState::Open);
        let try_it = |forge| {
            let git = GitCli::new();
            super::merge(&git, forge, None, &target, &read, Ask::default()).unwrap_err()
        };
        assert_eq!(try_it(None), NotMerged::Refused(MOVED.to_owned()));
        assert!(!target.repo_root.join("b.txt").exists());
        with_origin(&target);
        assert_eq!(try_it(Some(&forge)), NotMerged::Refused(MOVED.to_owned()));
        assert!(forge.merges.lock().unwrap().is_empty());
    }

    #[test]
    fn a_repository_without_a_remote_merges_locally_with_evidence() {
        let (_dir, target) = fixture();
        let merged = merge(&GitCli::new(), None, None, &target, Ask::default()).unwrap();
        assert!(merged.message.contains("locally"), "{}", merged.message);
        assert!(merged.message.contains("Evidence"));
        assert!(
            target.repo_root.join("b.txt").is_file(),
            "the base has the work"
        );
        let log = Command::new("git")
            .current_dir(&target.repo_root)
            .args(["branch", "--list", "feat"])
            .output()
            .unwrap();
        assert!(!log.stdout.is_empty(), "the branch is kept");
    }

    #[test]
    fn a_failed_local_merge_changes_nothing_and_says_why() {
        let (_dir, target) = fixture();
        // An uncommitted change in the main checkout: volee does not merge over it.
        std::fs::write(target.repo_root.join("a.txt"), "dirty\n").unwrap();
        let before = Command::new("git")
            .current_dir(&target.repo_root)
            .args(["rev-parse", "main"])
            .output()
            .unwrap()
            .stdout;
        let error = merge(&GitCli::new(), None, None, &target, Ask::default()).unwrap_err();
        assert!(error.to_string().contains("uncommitted"), "{error}");
        let after = Command::new("git")
            .current_dir(&target.repo_root)
            .args(["rev-parse", "main"])
            .output()
            .unwrap()
            .stdout;
        assert_eq!(before, after, "main did not move");
        assert!(!target.repo_root.join("b.txt").exists());
        assert_eq!(
            std::fs::read_to_string(target.repo_root.join("a.txt")).unwrap(),
            "dirty\n",
            "the person's change is untouched"
        );
    }

    #[test]
    fn a_conflict_is_said_first_with_its_files() {
        let (_dir, target) = fixture();
        // The base got the same file, another way.
        std::fs::write(target.repo_root.join("b.txt"), "another way\n").unwrap();
        run(&target.repo_root, &["add", "b.txt"]);
        run(&target.repo_root, &["commit", "-qm", "the same file"]);
        let error = merge(&GitCli::new(), None, None, &target, Ask::default()).unwrap_err();
        assert!(matches!(error, NotMerged::Refused(_)), "{error:?}");
        let said = error.to_string();
        assert!(said.starts_with("a conflict in b.txt, "), "{said}");
        // What git ran is kept, after it: the Journal shows the whole line.
        assert!(said.contains("merge --no-ff"), "{said}");
    }

    /// A forge with one pull request, which a merge turns merged.
    struct FakeForge {
        state: Mutex<PrState>,
        checks: ChecksState,
        merges: Mutex<Vec<(PathBuf, Option<MergeMethod>)>>,
        refuse: bool,
        silent: bool,
        base: &'static str,
        /// Marks a draft ready, then fails.
        half: bool,
    }

    impl FakeForge {
        fn new(state: PrState) -> Self {
            Self {
                state: Mutex::new(state),
                checks: ChecksState::Passing,
                merges: Mutex::new(Vec::new()),
                refuse: false,
                silent: false,
                base: "main",
                half: false,
            }
        }
    }

    impl Forge for FakeForge {
        fn status(&self) -> ForgeStatus {
            ForgeStatus {
                program: "fake".into(),
                available: true,
                version: None,
                detail: None,
            }
        }
        fn pull_request(
            &self,
            _repo: &Path,
            head: &BranchHead<'_>,
        ) -> Result<Option<PullRequest>, GitError> {
            Ok(Some(PullRequest {
                number: 7,
                url: "https://github.com/acme/alpha/pull/7".into(),
                state: *self.state.lock().unwrap(),
                checks: self.checks,
                head: Some(head.tip.to_owned()),
                base: Some(self.base.to_owned()),
            }))
        }
        fn merged(&self, _repo: &Path) -> Result<Vec<volee_git::MergedPullRequest>, GitError> {
            Ok(Vec::new())
        }

        fn merge(
            &self,
            repo: &Path,
            _pull_request: &PullRequest,
            method: Option<MergeMethod>,
        ) -> Result<MergeMethod, GitError> {
            if self.half {
                *self.state.lock().unwrap() = PrState::Open;
            }
            if self.refuse || self.half {
                return Err(GitError::Failed {
                    command: "gh pr merge".into(),
                    code: Some(1),
                    stderr: "required checks are failing".into(),
                });
            }
            self.merges
                .lock()
                .unwrap()
                .push((repo.to_path_buf(), method));
            if !self.silent {
                *self.state.lock().unwrap() = PrState::Merged;
            }
            Ok(method.unwrap_or(MergeMethod::Merge))
        }
    }

    fn with_origin(target: &Target) {
        run(
            &target.repo_root,
            &["remote", "add", "origin", "git@github.com:acme/alpha.git"],
        );
    }

    #[test]
    fn a_repository_on_a_forge_merges_its_pull_request_with_the_repository_method() {
        let (_dir, target) = fixture();
        with_origin(&target);
        let forge = FakeForge::new(PrState::Draft);
        let merged = merge(
            &GitCli::new(),
            Some(&forge),
            Some(MergeMethod::Squash),
            &target,
            Ask::default(),
        )
        .unwrap();
        assert!(merged.message.contains("squash"), "{}", merged.message);
        assert!(merged.message.contains("#7"));
        let calls = forge.merges.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, Some(MergeMethod::Squash));
    }

    #[test]
    fn a_lead_merges_no_pull_request_whose_checks_fail_or_still_run() {
        let (_dir, target) = fixture();
        with_origin(&target);
        let lead = Ask {
            checks_passed: true,
            ..Ask::default()
        };
        let mut forge = FakeForge::new(PrState::Open);
        for (checks, says) in [
            (ChecksState::Failing, "#7 fail"),
            (ChecksState::Pending, "#7 still run"),
        ] {
            forge.checks = checks;
            let error = merge(&GitCli::new(), Some(&forge), None, &target, lead).unwrap_err();
            assert!(error.to_string().contains(says), "{error}");
        }
        forge.checks = ChecksState::Passing;
        let dry = Ask {
            dry_run: true,
            ..lead
        };
        let would = merge(&GitCli::new(), Some(&forge), None, &target, dry).unwrap();
        assert!(
            would.message.starts_with("Would merge"),
            "{}",
            would.message
        );
        assert!(forge.merges.lock().unwrap().is_empty());
        merge(&GitCli::new(), Some(&forge), None, &target, lead).unwrap();
        assert_eq!(forge.merges.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_forge_that_refuses_leaves_everything_as_it_was() {
        let (_dir, target) = fixture();
        with_origin(&target);
        let mut forge = FakeForge::new(PrState::Open);
        forge.refuse = true;
        let error = merge(&GitCli::new(), Some(&forge), None, &target, Ask::default()).unwrap_err();
        assert!(
            error.to_string().contains("required checks are failing"),
            "{error}"
        );
        assert_eq!(*forge.state.lock().unwrap(), PrState::Open);
    }

    #[test]
    fn a_merge_the_forge_does_not_show_is_not_reported_as_done() {
        let (_dir, target) = fixture();
        with_origin(&target);
        let mut forge = FakeForge::new(PrState::Open);
        forge.silent = true;
        let error = merge(&GitCli::new(), Some(&forge), None, &target, Ask::default()).unwrap_err();
        assert!(
            error.to_string().contains("does not show it merged"),
            "{error}"
        );
    }

    #[test]
    fn a_pull_request_into_another_base_is_never_merged() {
        let (_dir, target) = fixture();
        with_origin(&target);
        let mut forge = FakeForge::new(PrState::Open);
        forge.base = "develop";
        for ask in [
            Ask::default(),
            Ask {
                dry_run: true,
                ..Ask::default()
            },
        ] {
            let error = merge(&GitCli::new(), Some(&forge), None, &target, ask).unwrap_err();
            assert_eq!(
                error,
                NotMerged::Refused(
                    "the pull request #7 goes into develop, not into main: change its base on the \
                     forge, or the base of this repository in config.lua"
                        .to_owned()
                )
            );
        }
        assert!(forge.merges.lock().unwrap().is_empty());
    }

    #[test]
    fn a_failure_after_something_changed_is_not_a_refusal() {
        let (_dir, target) = fixture();
        with_origin(&target);
        let ask = |forge: &FakeForge| {
            merge(&GitCli::new(), Some(forge), None, &target, Ask::default()).unwrap_err()
        };
        // Refused outright: nothing changed.
        let mut forge = FakeForge::new(PrState::Draft);
        forge.refuse = true;
        assert!(matches!(ask(&forge), NotMerged::Refused(_)));
        // The draft was marked ready, then the merge failed.
        let mut forge = FakeForge::new(PrState::Draft);
        forge.half = true;
        let NotMerged::Unconfirmed(why) = ask(&forge) else {
            panic!("the draft is ready now");
        };
        assert!(why.contains("ready for review"), "{why}");
        // Accepted, not merged: a merge queue.
        let mut forge = FakeForge::new(PrState::Open);
        forge.silent = true;
        assert!(matches!(ask(&forge), NotMerged::Unconfirmed(_)));
    }

    /// An `origin` that is a path has no forge, and its copy of the base does
    /// not move with a local merge.
    #[test]
    fn a_local_merge_is_judged_on_the_local_base() {
        let (dir, target) = fixture();
        let bare = dir.path().join("origin.git");
        run(dir.path(), &["init", "-q", "--bare", "origin.git"]);
        run(
            &target.repo_root,
            &["remote", "add", "origin", bare.to_str().unwrap()],
        );
        run(&target.repo_root, &["push", "-q", "origin", "main"]);
        let merged = merge(&GitCli::new(), None, None, &target, Ask::default()).unwrap();
        assert!(merged.message.contains("Evidence"), "{}", merged.message);
    }

    #[test]
    fn no_pull_request_and_no_forge_are_said() {
        let (_dir, target) = fixture();
        with_origin(&target);
        let error = merge(&GitCli::new(), None, None, &target, Ask::default()).unwrap_err();
        assert!(error.to_string().contains("no forge client"), "{error}");
        let forge = FakeForge::new(PrState::Merged);
        let error = merge(&GitCli::new(), Some(&forge), None, &target, Ask::default()).unwrap_err();
        assert!(
            error.to_string().contains("no open pull request"),
            "{error}"
        );
    }
}
