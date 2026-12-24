use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::PermissionsExt;

use volee_core::delivery::ChecksState;
use volee_git::{ForgeStatus, GitCli, MergeMethod, MergedPullRequest};

use super::*;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A repository with an `origin`, and one worktree with a commit of its own
/// for each of `branches`.
fn repository(branches: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap().join("shop");
    std::fs::create_dir(&root).unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["commit", "-q", "--allow-empty", "-m", "first"]);
    git(
        &root,
        &["remote", "add", "origin", "https://github.com/o/shop.git"],
    );
    for branch in branches {
        let tree = tree(&root, branch);
        let path = tree.to_str().unwrap();
        git(&root, &["worktree", "add", "-q", "-b", branch, path]);
        std::fs::write(tree.join(branch), "work").unwrap();
        git(&tree, &["add", "."]);
        git(&tree, &["commit", "-q", "-m", branch]);
    }
    (dir, root)
}

fn tree(root: &Path, branch: &str) -> PathBuf {
    root.parent().unwrap().join(branch)
}

fn facts(root: &Path) -> Facts {
    Facts {
        repos: BTreeMap::from([(root.to_owned(), Some("main".to_owned()))]),
        live: Vec::new(),
        merged: BTreeSet::new(),
        made: Vec::new(),
    }
}

/// Knows one pull request, and counts what it is asked.
#[derive(Default)]
struct Counting {
    lists: bool,
    fails: bool,
    merged: Option<PullRequest>,
    listed: AtomicUsize,
    asked: AtomicUsize,
}

impl Forge for Counting {
    fn status(&self) -> ForgeStatus {
        unreachable!("not asked")
    }
    fn pull_request(
        &self,
        _: &Path,
        head: &BranchHead<'_>,
    ) -> Result<Option<PullRequest>, GitError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let is = |pr: &PullRequest| pr.head.as_deref() == Some(head.tip);
        Ok(self.merged.clone().filter(is))
    }
    fn pull_requests(&self, _: &Path) -> Result<Option<PullRequests>, GitError> {
        self.listed.fetch_add(1, Ordering::SeqCst);
        if self.fails {
            return Err(GitError::UnknownRevision {
                revision: "no network".to_owned(),
            });
        }
        // An empty list that goes back to the first pull request.
        Ok(self.lists.then(PullRequests::none))
    }
    fn merged(&self, _: &Path) -> Result<Vec<MergedPullRequest>, GitError> {
        unreachable!("only for a worktree volee created")
    }
    fn merge(
        &self,
        _: &Path,
        _: &PullRequest,
        _: Option<MergeMethod>,
    ) -> Result<MergeMethod, GitError> {
        unreachable!("not asked")
    }
}

fn row<'a>(list: &'a WorktreeList, branch: &str) -> &'a WorktreeRow {
    let is = |row: &&WorktreeRow| row.branch.as_deref() == Some(branch);
    list.rows.iter().find(is).unwrap()
}

#[test]
fn the_forge_is_asked_once_for_a_repository_and_not_once_for_each_worktree() {
    let (_dir, root) = repository(&["a", "b", "c", "d"]);
    let facts = facts(&root);
    let read = |forge: &Counting| worktree_rows(&GitCli::new(), Some(forge), &facts, None);
    let count = |forge: &Counting| {
        let of = |count: &AtomicUsize| count.load(Ordering::SeqCst);
        (of(&forge.listed), of(&forge.asked))
    };
    let lists = Counting {
        lists: true,
        ..Counting::default()
    };
    let list = read(&lists);
    assert_eq!(count(&lists), (1, 0));
    assert_eq!(list.rows.len(), 5);
    assert!(list.rows.iter().all(|row| !row.unread), "{list:?}");
    // One that does not answer is not asked again for every branch.
    let fails = Counting {
        fails: true,
        ..Counting::default()
    };
    assert_eq!(read(&fails).rows.len(), 5);
    assert_eq!(count(&fails), (1, 0));

    // One that cannot list, or a list too short to say: branch by branch.
    let merged = Counting {
        merged: Some(PullRequest {
            number: 7,
            url: String::new(),
            state: PrState::Merged,
            checks: ChecksState::None,
            head: Some(git(&root, &["rev-parse", "b"])),
            base: Some("main".to_owned()),
        }),
        ..Counting::default()
    };
    let list = read(&merged);
    assert_eq!(count(&merged), (1, 4));
    let b = row(&list, "b");
    assert_eq!(b.pull_request, Some(7));
    assert_eq!(b.delivered.as_deref(), Some("pull request #7 is merged"));
    assert_eq!(b.kept_because, None);
    let a = row(&list, "a").kept_because.as_deref();
    assert_eq!(a, Some("no proof that its work landed"));
    // The one about to be removed is read alone: only its branch is asked.
    let alone = Counting {
        lists: true,
        ..Counting::default()
    };
    let only = tree(&root, "b");
    let list = worktree_rows(&GitCli::new(), Some(&alone), &facts, Some(&only));
    assert_eq!((list.rows.len(), count(&alone)), (1, (0, 1)));
}

/// `git` as a script that does something else for some commands.
fn odd_git(dir: &Path, odd: &str) -> PathBuf {
    let path = dir.join("odd-git");
    let script = format!("#!/bin/sh\n{odd}\nexec git \"$@\"\n");
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// What is uncommitted is not known: that is not "nothing is uncommitted".
#[test]
fn a_worktree_git_could_not_read_stays_even_when_its_work_landed() {
    let (dir, root) = repository(&["a"]);
    git(&root, &["merge", "-q", "--no-ff", "--no-edit", "a"]);
    let sane = worktree_rows(&GitCli::new(), None, &facts(&root), None);
    assert_eq!(row(&sane, "a").kept_because, None);
    let program = odd_git(
        dir.path(),
        "case \"$*\" in *status*) echo broken >&2; exit 3;; esac",
    );
    let list = worktree_rows(&GitCli::with_program(program), None, &facts(&root), None);
    let why = row(&list, "a").kept_because.as_deref().unwrap();
    assert!(why.starts_with("git could not read it"), "{why}");
    assert!(list.errors.iter().any(|e| e.contains("broken")), "{list:?}");
}

/// A disk that does not answer costs one wait, not one for each worktree.
#[test]
fn a_repository_whose_git_hangs_does_not_hold_the_list_for_each_row() {
    let names: Vec<String> = (0..24).map(|n| format!("w{n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (dir, root) = repository(&names);
    let log = dir.path().join("hung");
    let program = odd_git(
        dir.path(),
        &format!(
            "case \"$*\" in *status*) echo x >> '{}'; exec sleep 30;; esac",
            log.display()
        ),
    );
    let cli = GitCli::with_program(program).timeout(Duration::from_secs(2));
    let list = worktree_rows(&cli, None, &facts(&root), None);
    let hung = std::fs::read_to_string(&log).unwrap().lines().count();
    assert!(hung <= AT_ONCE, "{hung} waits");
    assert_eq!(list.rows.len(), 25);
    let kept = |row: &WorktreeRow| row.kept_because.is_some();
    assert!(list.rows.iter().all(kept), "{list:?}");
}

#[test]
fn a_row_keeps_what_was_said_of_it_until_it_is_read_again_unless_it_moved() {
    let (_dir, root) = repository(&["still", "moved", "gone"]);
    git(&root, &["merge", "-q", "--no-ff", "--no-edit", "still"]);
    git(&root, &["merge", "-q", "--no-ff", "--no-edit", "moved"]);
    let (cli, facts) = (GitCli::new(), facts(&root));
    let reading = Reading {
        git: &cli,
        forge: None,
        facts: &facts,
        only: None,
        pulls: &|_| Arc::new(Pulls::all()),
        occupants: None,
    };
    let table = Mutex::new(Table::default());
    reading.run(&table);
    let before = lock(&table).list.clone();
    let goes = |list: &WorktreeList, branch: &str| row(list, branch).kept_because.is_none();
    assert!(goes(&before, "still") && goes(&before, "moved"));
    assert!(before.rows.iter().all(|row| !row.unread));

    let moved = tree(&root, "moved");
    git(&moved, &["commit", "-q", "--allow-empty", "-m", "more"]);
    let gone = tree(&root, "gone");
    git(
        &root,
        &["worktree", "remove", "--force", gone.to_str().unwrap()],
    );
    let repos = reading.repositories();
    lock(&table).begin(&repos);
    reading.list(&repos[0], &table);
    let listed = lock(&table).list.clone();
    assert_eq!(listed.rows.len(), 3);
    assert!(listed.rows.iter().all(|row| row.unread));
    // Shown as it was, and said to be unread; the one that moved is not.
    assert!(goes(&listed, "still"));
    let why = row(&listed, "moved").kept_because.as_deref();
    assert_eq!(why, Some(UNREAD));
    reading.run(&table);
    let after = lock(&table).list.clone();
    let whole = |list: &WorktreeList| list.rows.iter().all(|row| !row.unread);
    assert!(whole(&after) && goes(&after, "still") && !goes(&after, "moved"));
}

#[test]
fn one_reading_at_a_time_and_another_when_something_moved_meanwhile() {
    let board = Board::default();
    assert!(board.start(false), "never read: whoever looks starts it");
    assert!(!board.start(false) && !board.start(true));
    assert!(board.known().reading);
    assert!(board.end(), "asked again meanwhile");
    assert!(!board.end());
    assert!(!board.known().reading);
    assert!(!board.start(false), "looking reads nothing again");
    assert!(board.start(true));
}
