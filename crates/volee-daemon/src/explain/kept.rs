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

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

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

impl Files {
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
}
