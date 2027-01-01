//! Where explanations are kept (ADR 0092): in the folder `explanations` of
//! volee's state, one file per branch, named by the repository and the
//! branch, with the explanation of each of its last commits. Beside them,
//! what the sessions of this machine cost, and which works finished while
//! nothing was written ahead of time.
//!
//! The database is not touched and its schema does not change: a volee
//! older than this one never opens this folder, and going back to it loses
//! nothing else. Each file is written whole, beside itself, then renamed,
//! and is for the person alone. A file that cannot be read counts as empty:
//! what it held can be asked again.
//!
//! The file of a branch is removed once git proves that the branch is gone
//! from its repository, or that everything it holds is in its base:
//! [`KEPT_FOR`] after it was last written, or at once when more than
//! [`MOST_BRANCHES`] files are kept. The file of a work that was not
//! delivered is never removed: its explanation would have to be paid again.

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use volee_proto::explain::{Ask, Explanation};

/// The folder of these files, in volee's state.
pub(crate) const FOLDER: &str = "explanations";

/// How many commits of one branch keep their explanation.
const COMMITS_KEPT: usize = 6;

/// How many sessions are remembered for the estimate.
const FIGURES_KEPT: usize = 90;

/// How many works that finished unexplained are remembered.
const PASSED_KEPT: usize = 500;

/// How long the file of a branch that is gone or merged is kept after it
/// was last written: thirty days, as the marks of its reading are.
pub(crate) const KEPT_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Above this many branches, the files of those that are proven over do not
/// wait [`KEPT_FOR`].
pub(crate) const MOST_BRANCHES: usize = 200;

/// The files are looked over once a day at most.
const SWEEP_EVERY: u64 = 24 * 60 * 60;

/// When the next look is due, in seconds since the Unix epoch.
static NEXT_SWEEP: AtomicU64 = AtomicU64::new(0);

/// The files of this folder that are not the explanations of a branch.
const NOT_A_BRANCH: [&str; 2] = ["figures.json", "passed.json"];

/// A larger file is not one volee wrote: it is not read.
const MOST_BYTES: u64 = 4 * 1024 * 1024;

/// The explanation of one commit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Entry {
    /// The commit.
    pub(crate) tip: String,
    /// The branch it goes into.
    pub(crate) base: String,
    /// What was asked.
    pub(crate) ask: Ask,
    /// What was written, as it was checked then.
    pub(crate) explanation: Explanation,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct OfBranch {
    root: String,
    name: String,
    #[serde(default)]
    entries: Vec<Entry>,
}

/// What one session cost, for the estimate of the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Figure {
    pub(crate) ask: Ask,
    pub(crate) diff_bytes: u64,
    pub(crate) seconds: u32,
    pub(crate) read_tokens: u64,
    pub(crate) written_tokens: u64,
}

/// The files of the explanations.
#[derive(Clone, Debug)]
pub(crate) struct Files {
    folder: PathBuf,
}

fn name_of(root: &str, branch: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in root.bytes().chain([0]).chain(branch.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}.json")
}

/// Whether git proves that `branch` is gone from the repository at `root`,
/// or that everything it holds is in `base`. No proof when the repository
/// cannot be read: the file is then kept.
pub(crate) fn proven_over(root: &str, branch: &str, base: Option<&str>) -> bool {
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["-c", "core.fsmonitor=false"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok()
            .and_then(|status| status.code())
    };
    // The repository answers: without it, a missing branch proves nothing.
    if git(&["rev-parse", "--git-dir"]) != Some(0) {
        return false;
    }
    let branch = format!("refs/heads/{branch}");
    match git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        "--end-of-options",
        &branch,
    ]) {
        // git says there is no such branch.
        Some(1) => return true,
        Some(0) => {}
        _ => return false,
    }
    let Some(base) = base.filter(|base| !base.is_empty() && !base.starts_with('-')) else {
        return false;
    };
    git(&["merge-base", "--is-ancestor", &branch, base]) == Some(0)
}

impl Files {
    /// Removes the files of the branches that are over: `proven` right
    /// before, and last written [`KEPT_FOR`] ago or more, or of any age while
    /// more than [`MOST_BRANCHES`] are kept (the oldest first). Gives the
    /// files it removed. A file it cannot read is left where it is.
    pub(crate) fn sweep(
        &self,
        now: SystemTime,
        proven: impl Fn(&str, &str, Option<&str>) -> bool,
    ) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let mut branches: Vec<(SystemTime, PathBuf)> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name();
                let name = name.to_str()?;
                let json = Path::new(name).extension().and_then(|end| end.to_str()) == Some("json");
                let ours = json && !name.starts_with('.') && !NOT_A_BRANCH.contains(&name);
                let written = entry.metadata().ok()?.modified().ok()?;
                ours.then(|| (written, entry.path()))
            })
            .collect();
        branches.sort();
        let mut left = branches.len();
        let mut removed = Vec::new();
        for (written, file) in branches {
            let old = now.duration_since(written).is_ok_and(|age| age >= KEPT_FOR);
            if !old && left <= MOST_BRANCHES {
                continue;
            }
            let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let kept: OfBranch = self.read(name);
            if kept.root.is_empty() || kept.name.is_empty() {
                continue;
            }
            let base = kept.entries.last().map(|entry| entry.base.as_str());
            if !proven(&kept.root, &kept.name, base) {
                continue;
            }
            match fs::remove_file(&file) {
                Ok(()) => {
                    left -= 1;
                    removed.push(file);
                }
                Err(error) => {
                    tracing::warn!(%error, "the explanations of a branch that is over were not removed");
                }
            }
        }
        removed
    }

    /// Looks, once a day at most, for the files of branches that are over.
    pub(crate) fn sweep_when_due(&self) {
        let now = SystemTime::now();
        let seconds = now
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let due = NEXT_SWEEP.load(Ordering::Relaxed);
        if seconds < due
            || NEXT_SWEEP
                .compare_exchange(
                    due,
                    seconds.saturating_add(SWEEP_EVERY),
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                )
                .is_err()
        {
            return;
        }
        for file in self.sweep(now, proven_over) {
            tracing::info!(file = %file.display(), "the explanations of a branch that is over were removed");
        }
    }

    /// The files in `state`, the folder of volee's database.
    pub(crate) fn in_state(state: &Path) -> Self {
        Self {
            folder: state.join(FOLDER),
        }
    }

    fn read<T: for<'de> Deserialize<'de> + Default>(&self, name: &str) -> T {
        let file = self.folder.join(name);
        let small = fs::metadata(&file).is_ok_and(|about| about.len() <= MOST_BYTES);
        if !small {
            return T::default();
        }
        fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn write<T: Serialize>(&self, name: &str, value: &T) -> Result<(), String> {
        let said = |error: std::io::Error| format!("cannot keep {name}: {error}");
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.folder)
            .map_err(said)?;
        let text = serde_json::to_string(value).map_err(|error| error.to_string())?;
        let beside = self.folder.join(format!(".{name}.{}", std::process::id()));
        let written = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&beside)
            .and_then(|mut file| {
                file.write_all(text.as_bytes())?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&beside, self.folder.join(name)));
        if written.is_err() {
            let _ = fs::remove_file(&beside);
        }
        written.map_err(said)
    }

    /// The explanations kept of `branch`, the newest last.
    pub(crate) fn of(&self, root: &str, branch: &str) -> Vec<Entry> {
        let kept: OfBranch = self.read(&name_of(root, branch));
        // Another branch whose name gives the same file name: not this one.
        if kept.root == root && kept.name == branch {
            kept.entries
        } else {
            Vec::new()
        }
    }

    /// Keeps `entry` in place of the one of the same commit.
    pub(crate) fn keep(&self, root: &str, branch: &str, entry: Entry) -> Result<(), String> {
        let mut entries = self.of(root, branch);
        entries.retain(|known| known.tip != entry.tip);
        entries.push(entry);
        let old = entries.len().saturating_sub(COMMITS_KEPT);
        entries.drain(..old);
        let kept = OfBranch {
            root: root.to_owned(),
            name: branch.to_owned(),
            entries,
        };
        self.write(&name_of(root, branch), &kept)
    }

    /// What the sessions of this machine cost, the newest last.
    pub(crate) fn figures(&self) -> Vec<Figure> {
        self.read("figures.json")
    }

    /// Remembers what one more session cost.
    pub(crate) fn measured(&self, figure: Figure) -> Result<(), String> {
        let mut figures = self.figures();
        figures.push(figure);
        let old = figures.len().saturating_sub(FIGURES_KEPT);
        figures.drain(..old);
        self.write("figures.json", &figures)
    }

    /// The works that finished while nothing was written ahead of time, as
    /// repository, branch and commit.
    pub(crate) fn passed(&self) -> Vec<[String; 3]> {
        self.read("passed.json")
    }

    /// Keeps them, the newest.
    pub(crate) fn keep_passed(&self, passed: &mut Vec<[String; 3]>) -> Result<(), String> {
        let old = passed.len().saturating_sub(PASSED_KEPT);
        passed.drain(..old);
        self.write("passed.json", passed)
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    fn entry(tip: &str) -> Entry {
        Entry {
            tip: tip.to_owned(),
            base: "main".to_owned(),
            ask: Ask::Explain,
            explanation: Explanation {
                what: format!("what {tip} does"),
                ..Explanation::default()
            },
        }
    }

    #[test]
    fn an_explanation_is_kept_per_commit_for_the_person_alone() {
        let state = tempfile::tempdir().unwrap();
        let files = Files::in_state(state.path());
        assert_eq!(files.of("/r", "b"), []);
        files.keep("/r", "b", entry("aaa")).unwrap();
        files.keep("/r", "b", entry("bbb")).unwrap();
        files.keep("/r", "other", entry("ccc")).unwrap();
        let mut again = entry("aaa");
        again.explanation.what = "written again".to_owned();
        files.keep("/r", "b", again).unwrap();
        let kept = Files::in_state(state.path()).of("/r", "b");
        let tips: Vec<&str> = kept.iter().map(|entry| entry.tip.as_str()).collect();
        assert_eq!(tips, ["bbb", "aaa"], "one per commit, the newest last");
        assert_eq!(kept[1].explanation.what, "written again");

        let folder = state.path().join(FOLDER);
        assert_eq!(
            fs::metadata(&folder).unwrap().permissions().mode() & 0o777,
            0o700
        );
        for file in fs::read_dir(&folder).unwrap() {
            let file = file.unwrap();
            assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
            assert!(!file.file_name().to_string_lossy().starts_with('.'));
        }
    }

    #[test]
    fn only_the_last_commits_are_kept_and_a_broken_file_is_empty() {
        let state = tempfile::tempdir().unwrap();
        let files = Files::in_state(state.path());
        for number in 0..9 {
            files
                .keep("/r", "b", entry(&format!("tip{number}")))
                .unwrap();
        }
        let kept = files.of("/r", "b");
        assert_eq!(kept.len(), COMMITS_KEPT);
        assert_eq!(kept[0].tip, "tip3");
        fs::write(
            state.path().join(FOLDER).join(name_of("/r", "b")),
            "{ broken",
        )
        .unwrap();
        assert_eq!(files.of("/r", "b"), []);
        files.keep("/r", "b", entry("new")).unwrap();
        assert_eq!(files.of("/r", "b").len(), 1);
    }

    #[test]
    fn the_figures_and_the_works_left_alone_are_remembered() {
        let state = tempfile::tempdir().unwrap();
        let files = Files::in_state(state.path());
        assert!(files.figures().is_empty() && files.passed().is_empty());
        let figure = Figure {
            ask: Ask::Both,
            diff_bytes: 19_000,
            seconds: 41,
            read_tokens: 227_427,
            written_tokens: 8807,
        };
        files.measured(figure).unwrap();
        assert_eq!(files.figures(), [figure]);
        let mut passed = vec![["/r".to_owned(), "b".to_owned(), "tip".to_owned()]];
        files.keep_passed(&mut passed).unwrap();
        assert_eq!(files.passed(), passed);
    }

    fn files_left(state: &Path) -> usize {
        fs::read_dir(state.join(FOLDER)).unwrap().count()
    }

    #[test]
    fn the_file_of_a_branch_that_is_over_is_removed_after_the_delay_and_only_on_a_proof() {
        let state = tempfile::tempdir().unwrap();
        let files = Files::in_state(state.path());
        files.keep("/r", "merged", entry("aaa")).unwrap();
        files.keep("/r", "open", entry("bbb")).unwrap();
        files
            .measured(Figure {
                ask: Ask::Both,
                diff_bytes: 1,
                seconds: 1,
                read_tokens: 1,
                written_tokens: 1,
            })
            .unwrap();
        let over = |_: &str, branch: &str, base: Option<&str>| {
            assert_eq!(base, Some("main"));
            branch == "merged"
        };
        // Young: nothing goes, even what is proven over.
        assert_eq!(files.sweep(SystemTime::now(), over), Vec::<PathBuf>::new());
        let later = SystemTime::now() + KEPT_FOR + Duration::from_secs(60);
        // Old, and no proof: nothing goes.
        assert_eq!(files.sweep(later, |_, _, _| false), Vec::<PathBuf>::new());
        let removed = files.sweep(later, over);
        assert_eq!(removed.len(), 1);
        assert_eq!(files.of("/r", "merged"), []);
        assert_eq!(
            files.of("/r", "open").len(),
            1,
            "a work not delivered is kept"
        );
        assert_eq!(files.figures().len(), 1, "the figures are not a branch");
        // A file volee cannot read is left where it is.
        fs::write(state.path().join(FOLDER).join("0000.json"), "{ broken").unwrap();
        assert_eq!(
            files.sweep(later, |_, _, _| true).len(),
            1,
            "the open one, proven now"
        );
        assert_eq!(
            files_left(state.path()),
            2,
            "the figures and the broken file"
        );
    }

    #[test]
    fn above_the_most_the_branches_proven_over_do_not_wait() {
        let state = tempfile::tempdir().unwrap();
        let files = Files::in_state(state.path());
        for number in 0..MOST_BRANCHES + 3 {
            files
                .keep("/r", &format!("b{number}"), entry("aaa"))
                .unwrap();
        }
        // Not one is proven over: not one goes, whatever the count.
        assert_eq!(files.sweep(SystemTime::now(), |_, _, _| false).len(), 0);
        let removed = files.sweep(SystemTime::now(), |_, _, _| true);
        assert_eq!(removed.len(), 3, "down to the most, and no further");
        assert_eq!(files_left(state.path()), MOST_BRANCHES);
    }

    #[test]
    fn git_proves_a_branch_gone_or_merged_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        let git = |args: &[&str]| {
            let done = Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap();
            assert!(done.success(), "git {args:?}");
        };
        assert!(!proven_over(root, "work", Some("main")), "no repository");
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-q", "--allow-empty", "-m", "init"]);
        assert!(proven_over(root, "gone", Some("main")), "no such branch");
        git(&["switch", "-q", "-c", "work"]);
        assert!(
            proven_over(root, "work", Some("main")),
            "nothing of its own"
        );
        git(&["commit", "-q", "--allow-empty", "-m", "work"]);
        assert!(!proven_over(root, "work", Some("main")), "not delivered");
        assert!(!proven_over(root, "work", None), "no base, no proof");
        assert!(!proven_over(root, "work", Some("--all")));
        git(&["switch", "-q", "main"]);
        git(&["merge", "-q", "--ff-only", "work"]);
        assert!(proven_over(root, "work", Some("main")), "in its base");
    }
}
