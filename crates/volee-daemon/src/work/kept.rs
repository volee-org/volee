//! What the person keeps of the reading of a branch (ADR 0086): the files
//! they marked read and their remarks. One file per branch, in the folder
//! `reviews` of volee's state, named by the repository and the branch and
//! never by a session: an agent that goes on in another conversation, or
//! one that is started again, finds the same reading.
//!
//! The file is written whole, beside itself, then renamed over the old one.
//! It is for the person alone (the folder and each file). What this version
//! does not understand in it is kept as it is and written back. A file that
//! cannot be read is never written over: it is set aside under another name
//! first, and the caller says where. A volee older than 0.33.0 never opens
//! this folder, and the database is not touched.
//!
//! A file whose branch is gone, or is in its base, is removed [`KEPT_FOR`]
//! after it was last written, never while a remark in it was not sent, and
//! only on a proof that is read right before.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write as _};
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use volee_core::change::{Anchor, Approval, Mark, Remark, RemarkState};
use volee_core::time::Timestamp;

/// The folder of these files, in volee's state.
pub(crate) const FOLDER: &str = "reviews";

/// How many files of one branch may be marked read: a mark is about 200
/// bytes, so the marks of a branch stay under a megabyte.
pub(crate) const MOST_MARKS: usize = 4096;

/// How many remarks one branch may hold, and how long one may be, in
/// characters: with the marks, the file stays far under [`MOST_BYTES`].
pub(crate) const MOST_REMARKS: usize = 500;
/// See [`MOST_REMARKS`].
pub(crate) const MOST_TEXT: usize = 4000;

/// One file is read, changed and written at a time: two interfaces that
/// write at once both keep what they wrote.
static WRITING: Mutex<()> = Mutex::new(());

/// Holds the files of every branch for one change. A change that panicked
/// left nothing half written (a file is written beside itself first), so
/// the next one goes on.
pub(crate) fn writing() -> MutexGuard<'static, ()> {
    WRITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A larger file is not one volee wrote: it is not read, and it is said.
pub(crate) const MOST_BYTES: u64 = 4 * 1024 * 1024;

/// How long the file of a branch that is gone or merged is kept after it
/// was last written: thirty days, in milliseconds.
pub(crate) const KEPT_FOR: i64 = 30 * 24 * 60 * 60 * 1000;

/// Two branches whose names give the same file name each get a file: this
/// many are tried.
const SLOTS: u32 = 8;

/// What is kept of the reading of one branch.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    /// The main checkout of the repository.
    pub(crate) root: String,
    /// The branch.
    pub(crate) branch: String,
    /// The branch it goes into, as it was known at the last write: what the
    /// proof of a merge is read against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) base: Option<String>,
    /// When it was last written, in milliseconds.
    #[serde(default)]
    pub(crate) written: i64,
    /// The files marked read. Each is kept as it was written: an entry this
    /// version does not understand is written back untouched.
    #[serde(default)]
    pub(crate) marks: Vec<Value>,
    /// The remarks, kept the same way.
    #[serde(default)]
    pub(crate) remarks: Vec<Value>,
    /// The commit the person approved (ADR 0089), kept the same way. A
    /// volee of 0.33.0 does not know it: it keeps it and writes it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) approval: Option<Value>,
    /// What a newer version wrote beside them.
    #[serde(flatten)]
    pub(crate) other: BTreeMap<String, Value>,
}

impl Kept {
    /// The marks this version understands.
    pub(crate) fn marks(&self) -> Vec<Mark> {
        self.marks
            .iter()
            .filter_map(|entry| serde_json::from_value(entry.clone()).ok())
            .collect()
    }

    /// Keeps `mark`, in place of the one of the same file. Refused, with
    /// the reason, when the branch already holds [`MOST_MARKS`].
    pub(crate) fn mark(&mut self, mark: &Mark) -> Result<(), String> {
        self.unmark(&mark.path);
        if self.marks.len() >= MOST_MARKS {
            return Err(format!(
                "this branch already has {MOST_MARKS} files marked read, the most volee keeps"
            ));
        }
        let entry = serde_json::to_value(mark).map_err(|error| error.to_string())?;
        self.marks.push(entry);
        Ok(())
    }

    /// Forgets the mark of `path`. An entry that is not understood stays.
    pub(crate) fn unmark(&mut self, path: &str) {
        self.marks.retain(|entry| {
            serde_json::from_value::<Mark>(entry.clone()).map_or(true, |mark| mark.path != path)
        });
    }

    /// What the person approved, when this version understands it.
    pub(crate) fn approval(&self) -> Option<Approval> {
        let approval: Approval = serde_json::from_value(self.approval.clone()?).ok()?;
        (!approval.commit.is_empty()).then_some(approval)
    }

    /// Keeps `approval` in place of the one before. What a newer volee
    /// wrote beside the fields this version knows stays.
    pub(crate) fn approve(&mut self, approval: &Approval) -> Result<(), String> {
        let new = serde_json::to_value(approval).map_err(|error| error.to_string())?;
        match (&mut self.approval, new) {
            (Some(Value::Object(old)), Value::Object(new)) => old.extend(new),
            (old, new) => *old = Some(new),
        }
        Ok(())
    }

    /// Forgets the approval, understood or not. Says whether there was one.
    pub(crate) fn unapprove(&mut self) -> bool {
        self.approval.take().is_some()
    }

    /// The remarks this version understands, by their number.
    pub(crate) fn remarks(&self) -> Vec<Remark> {
        let mut remarks: Vec<Remark> = self
            .remarks
            .iter()
            .filter_map(|entry| serde_json::from_value(entry.clone()).ok())
            .collect();
        remarks.sort_by_key(|remark| remark.number);
        remarks
    }

    /// The drafts: what the next fix request holds, by their number.
    pub(crate) fn drafts(&self) -> Vec<Remark> {
        let mut drafts = self.remarks();
        drafts.retain(|remark| remark.state == RemarkState::Draft);
        drafts
    }

    /// Where the entry of the remark `number` is.
    fn remark_at(&self, number: u32) -> Option<usize> {
        self.remarks.iter().position(|entry| {
            entry.get("number").and_then(Value::as_u64) == Some(u64::from(number))
        })
    }

    /// Writes `remark` at `at`, over what this version understands of the
    /// entry: what a newer volee wrote beside it stays.
    fn put_remark(&mut self, at: Option<usize>, remark: &Remark) -> Result<(), String> {
        let new = serde_json::to_value(remark).map_err(|error| error.to_string())?;
        match at.and_then(|at| self.remarks.get_mut(at)) {
            Some(Value::Object(old)) => {
                if let Value::Object(new) = new {
                    old.extend(new);
                }
            }
            Some(old) => *old = new,
            None => self.remarks.push(new),
        }
        Ok(())
    }

    /// Writes a draft. Without a `number` it is a new one, numbered after
    /// every remark the branch ever had; with one, the text of that draft
    /// is replaced, and an empty text removes it. A remark that was sent is
    /// not changed. Gives the number, or why nothing was written.
    pub(crate) fn remark(
        &mut self,
        number: Option<u32>,
        anchor: &Anchor,
        text: &str,
        commit: Option<&str>,
        now: i64,
    ) -> Result<u32, String> {
        let text = text.trim();
        if text.chars().count() > MOST_TEXT {
            return Err(format!(
                "a remark holds {MOST_TEXT} characters at most: say the rest in another one"
            ));
        }
        if let Some(number) = number {
            let (Some(at), Some(mut remark)) = (
                self.remark_at(number),
                self.remarks().into_iter().find(|r| r.number == number),
            ) else {
                return Err(format!("there is no remark {number} on this branch"));
            };
            if remark.state != RemarkState::Draft {
                return Err(format!(
                    "remark {number} was sent: it is not changed any more"
                ));
            }
            if text.is_empty() {
                self.remarks.remove(at);
                return Ok(number);
            }
            text.clone_into(&mut remark.text);
            self.put_remark(Some(at), &remark)?;
            return Ok(number);
        }
        if text.is_empty() {
            return Err("a remark with no word is not kept".to_owned());
        }
        if matches!(anchor, Anchor::Unknown) {
            return Err("a remark is on a line, a file or the whole change".to_owned());
        }
        if self.remarks.len() >= MOST_REMARKS {
            return Err(format!(
                "this branch already has {MOST_REMARKS} remarks, the most volee keeps"
            ));
        }
        // After every number that was ever given, understood or not: an agent
        // names a remark by its number.
        let last = self
            .remarks
            .iter()
            .filter_map(|entry| entry.get("number").and_then(Value::as_u64))
            .max()
            .unwrap_or(0);
        let number = u32::try_from(last).unwrap_or(u32::MAX).saturating_add(1);
        let remark = Remark {
            number,
            anchor: anchor.clone(),
            text: text.to_owned(),
            commit: commit.map(str::to_owned),
            written_at: Timestamp::from_millis(now),
            ..Remark::default()
        };
        self.put_remark(None, &remark)?;
        Ok(number)
    }

    /// Notes that the drafts `numbers` left in a fix request, at `now`.
    pub(crate) fn sent(&mut self, numbers: &[u32], now: i64) -> Result<(), String> {
        for mut remark in self.drafts() {
            if !numbers.contains(&remark.number) {
                continue;
            }
            remark.state = RemarkState::Sent;
            remark.sent_at.push(Timestamp::from_millis(now));
            let at = self.remark_at(remark.number);
            self.put_remark(at, &remark)?;
        }
        Ok(())
    }

    /// A remark that was not sent is in it. One that is not understood
    /// counts as one: in doubt the file is kept.
    pub(crate) fn holds_a_draft(&self) -> bool {
        self.remarks.iter().any(|entry| {
            serde_json::from_value::<Remark>(entry.clone())
                .map_or(true, |remark| remark.state == RemarkState::Draft)
        })
    }
}

/// What is at the place of a branch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Found {
    /// Nothing was kept yet.
    Nothing,
    /// What was kept.
    Read(Box<Kept>),
    /// A file is there and cannot be read: why.
    Unreadable(String),
}

/// Where the reading of one branch is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    folder: PathBuf,
    root: String,
    branch: String,
}

impl Place {
    /// The place of `branch` of the repository at `root`, in `state`.
    pub(crate) fn of(state: &Path, root: &Path, branch: &str) -> Self {
        Self {
            folder: state.join(FOLDER),
            root: root.to_string_lossy().into_owned(),
            branch: branch.to_owned(),
        }
    }

    /// The folder its file is in.
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }

    /// The file names tried for this branch, the first one first.
    fn slots(&self) -> impl Iterator<Item = PathBuf> + '_ {
        let name = name_of(&self.root, &self.branch);
        (1..=SLOTS).map(move |slot| {
            self.folder.join(if slot == 1 {
                format!("{name}.json")
            } else {
                format!("{name}-{slot}.json")
            })
        })
    }

    /// The file of this branch and what is in it. Nothing is written.
    pub(crate) fn find(&self) -> (PathBuf, Found) {
        let mut last = self.folder.join("none.json");
        for file in self.slots() {
            match read(&file) {
                Found::Read(kept) if kept.root != self.root || kept.branch != self.branch => {
                    // The file of another branch whose name gives the same one.
                    last = file;
                }
                found => return (file, found),
            }
        }
        let why = format!("{SLOTS} other branches already have a file of that name");
        (last, Found::Unreadable(why))
    }

    /// An empty reading of this branch.
    pub(crate) fn new_kept(&self) -> Kept {
        Kept {
            root: self.root.clone(),
            branch: self.branch.clone(),
            ..Kept::default()
        }
    }

    /// What is kept of this branch, to change it: nothing yet is an empty
    /// one. A file that cannot be read is moved beside itself first, never
    /// written over, and [`Open::note`] says where it went; when it cannot
    /// be moved either, nothing is opened and the reason is given. Call it
    /// under [`writing`].
    pub(crate) fn open(&self, now: i64) -> Result<Open, String> {
        let (file, found) = self.find();
        let mut note = None;
        let kept = match found {
            Found::Nothing => self.new_kept(),
            Found::Read(kept) => *kept,
            Found::Unreadable(why) => {
                if !file.exists() {
                    return Err(format!("volee cannot keep your reading here: {why}"));
                }
                match set_aside(&file, now) {
                    Ok(aside) => {
                        tracing::warn!(file = %aside.display(), %why, "a reading set aside: not readable");
                        note = Some(format!(
                            "Moved the marks that could not be read to {}: {why}",
                            aside.display()
                        ));
                        self.new_kept()
                    }
                    Err(error) => {
                        return Err(format!(
                            "what you kept of this branch cannot be read ({why}) and {} could \
                             not be moved out of the way ({error}): nothing was written over it",
                            file.display()
                        ));
                    }
                }
            }
        };
        Ok(Open { file, kept, note })
    }

    /// Writes `kept` at `file`, whole: beside it first, then over it. The
    /// folder and the file are for the person alone.
    pub(crate) fn write(&self, file: &Path, kept: &mut Kept, now: i64) -> io::Result<()> {
        kept.written = now;
        fs::create_dir_all(&self.folder)?;
        fs::set_permissions(&self.folder, fs::Permissions::from_mode(0o700))?;
        let text = serde_json::to_vec(kept).map_err(io::Error::other)?;
        let beside = file.with_extension("json.new");
        // A leftover of a write that was cut: it is ours, and it is not the file.
        match fs::remove_file(&beside) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut new = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&beside)?;
        new.write_all(&text)?;
        new.sync_all()?;
        fs::rename(&beside, file)
    }
}

/// What is kept of a branch, opened to be changed ([`Place::open`]).
#[derive(Debug)]
pub(crate) struct Open {
    /// Where it is written.
    pub(crate) file: PathBuf,
    /// What is kept.
    pub(crate) kept: Kept,
    /// Where a file that could not be read was moved.
    pub(crate) note: Option<String>,
}

/// The file name of a branch: sixteen hexadecimal digits of its repository
/// and its name (FNV-1a, 64 bits), written here so that it never changes
/// with a compiler or a library.
fn name_of(root: &str, branch: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in root.bytes().chain([0]).chain(branch.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// What is in `file`.
fn read(file: &Path) -> Found {
    let size = match fs::metadata(file) {
        Ok(known) => known.len(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Found::Nothing,
        Err(error) => return Found::Unreadable(error.to_string()),
    };
    if size > MOST_BYTES {
        return Found::Unreadable(format!(
            "it is {size} bytes, more than volee ever writes ({MOST_BYTES})"
        ));
    }
    match fs::read(file) {
        Ok(bytes) => match serde_json::from_slice::<Kept>(&bytes) {
            Ok(kept) => Found::Read(Box::new(kept)),
            Err(error) => Found::Unreadable(format!("it is not what volee writes: {error}")),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Found::Nothing,
        Err(error) => Found::Unreadable(error.to_string()),
    }
}

/// Moves a file that cannot be read out of the way, beside itself, and
/// gives its new path. It is renamed, never opened and never removed.
pub(crate) fn set_aside(file: &Path, now: i64) -> io::Result<PathBuf> {
    let mut name = file
        .file_name()
        .map(std::ffi::OsStr::to_os_string)
        .unwrap_or_default();
    name.push(format!(".unreadable-{now}"));
    let aside = file.with_file_name(name);
    fs::rename(file, &aside)?;
    Ok(aside)
}

/// Whether git proves that the branch of `kept` is gone from its
/// repository, or that everything it holds is in its base. No proof when
/// the repository cannot be read: the file is then kept.
pub(crate) fn proven_over(kept: &Kept) -> bool {
    let root = Path::new(&kept.root);
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(root)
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
    let branch = format!("refs/heads/{}", kept.branch);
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
    let Some(base) = kept.base.as_deref().filter(|base| !base.starts_with('-')) else {
        return false;
    };
    git(&["merge-base", "--is-ancestor", &branch, base]) == Some(0)
}

/// Removes the files of `folder` that are over: last written [`KEPT_FOR`]
/// ago or more, with no remark that was not sent, and `proven` right
/// before. Gives the files it removed.
pub(crate) fn sweep(folder: &Path, now: i64, proven: impl Fn(&Kept) -> bool) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut removed = Vec::new();
    for file in entries.flatten().map(|entry| entry.path()) {
        if file.extension().and_then(|end| end.to_str()) != Some("json") {
            continue;
        }
        let Found::Read(kept) = read(&file) else {
            continue;
        };
        let old = now.saturating_sub(kept.written) >= KEPT_FOR;
        if !old || kept.holds_a_draft() || !proven(&kept) {
            continue;
        }
        match fs::remove_file(&file) {
            Ok(()) => removed.push(file),
            Err(error) => tracing::warn!(%error, "a reading that is over was not removed"),
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use volee_core::change::Contents;
    use volee_core::time::Timestamp;

    use super::*;

    fn mark(path: &str, new: &str) -> Mark {
        Mark {
            path: path.to_owned(),
            contents: Contents {
                old: None,
                new: Some(new.to_owned()),
            },
            at: Timestamp::from_millis(5),
        }
    }

    fn place(state: &Path) -> Place {
        Place::of(state, Path::new("/repos/shop"), "feat/refunds")
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn what_is_written_is_read_back_and_is_for_the_person_alone() {
        let state = tempfile::tempdir().unwrap();
        let place = place(state.path());
        let (file, found) = place.find();
        assert_eq!(found, Found::Nothing);
        assert!(
            !state.path().join(FOLDER).exists(),
            "a reading writes nothing"
        );

        let mut kept = place.new_kept();
        kept.mark(&mark("src/a.rs", "1111")).unwrap();
        place.write(&file, &mut kept, 42).unwrap();

        assert_eq!(mode(&state.path().join(FOLDER)), 0o700);
        assert_eq!(mode(&file), 0o600);
        let (again, found) = place.find();
        assert_eq!(again, file);
        let Found::Read(read) = found else {
            panic!("the file is read back")
        };
        assert_eq!(read.written, 42);
        assert_eq!(read.marks(), vec![mark("src/a.rs", "1111")]);
        let names: Vec<String> = fs::read_dir(state.path().join(FOLDER))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 1, "nothing is left beside it: {names:?}");
    }

    #[test]
    fn a_mark_takes_the_place_of_the_one_of_the_same_file() {
        let mut kept = Kept::default();
        kept.mark(&mark("a", "1")).unwrap();
        kept.mark(&mark("b", "1")).unwrap();
        kept.mark(&mark("a", "2")).unwrap();
        assert_eq!(kept.marks(), vec![mark("b", "1"), mark("a", "2")]);
        kept.unmark("b");
        assert_eq!(kept.marks(), vec![mark("a", "2")]);
    }

    fn on_line(path: &str, line: u32) -> Anchor {
        Anchor::Line {
            path: path.to_owned(),
            side: volee_core::change::Side::New,
            line,
            last: None,
            quoted: "the line".to_owned(),
        }
    }

    #[test]
    fn a_remark_is_a_draft_until_it_is_sent_and_keeps_its_number() {
        let mut kept = Kept::default();
        let one = kept
            .remark(None, &on_line("a.rs", 3), " first ", Some("c0ffee"), 10)
            .unwrap();
        let two = kept
            .remark(None, &Anchor::Change, "second", None, 11)
            .unwrap();
        assert_eq!((one, two), (1, 2));
        let drafts = kept.drafts();
        assert_eq!(drafts.len(), 2);
        assert_eq!(drafts[0].text, "first");
        assert_eq!(drafts[0].commit.as_deref(), Some("c0ffee"));
        assert_eq!(drafts[0].written_at, Timestamp::from_millis(10));
        assert!(kept.holds_a_draft());

        // Its text is replaced, and an empty text removes it.
        assert_eq!(
            kept.remark(Some(1), &Anchor::Change, "first, said better", None, 12),
            Ok(1)
        );
        assert_eq!(kept.drafts()[0].text, "first, said better");
        assert_eq!(
            kept.drafts()[0].anchor,
            on_line("a.rs", 3),
            "its place stays"
        );
        assert_eq!(kept.remark(Some(2), &Anchor::Change, "  ", None, 13), Ok(2));
        assert_eq!(kept.remarks().len(), 1);

        // Sent: it is no draft, it is not changed, and its number is not given again.
        kept.sent(&[1], 20).unwrap();
        assert!(!kept.holds_a_draft());
        let sent = &kept.remarks()[0];
        assert_eq!(sent.state, RemarkState::Sent);
        assert_eq!(sent.sent_at, vec![Timestamp::from_millis(20)]);
        let why = kept
            .remark(Some(1), &Anchor::Change, "again", None, 21)
            .unwrap_err();
        assert!(why.contains("was sent"), "{why}");
        assert_eq!(kept.remark(None, &Anchor::Change, "third", None, 22), Ok(2));
    }

    #[test]
    fn what_is_not_a_remark_is_refused_with_the_reason() {
        let mut kept = Kept::default();
        for (number, anchor, text, why) in [
            (None, Anchor::Change, "   ", "no word"),
            (
                None,
                Anchor::Unknown,
                "x",
                "a line, a file or the whole change",
            ),
            (Some(7), Anchor::Change, "x", "no remark 7"),
        ] {
            let said = kept.remark(number, &anchor, text, None, 1).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
        let long = "x".repeat(MOST_TEXT + 1);
        let said = kept
            .remark(None, &Anchor::Change, &long, None, 1)
            .unwrap_err();
        assert!(said.contains("4000 characters"), "{said}");
        assert!(kept.remarks.is_empty());
        for _ in 0..MOST_REMARKS {
            kept.remark(None, &Anchor::Change, "x", None, 1).unwrap();
        }
        let said = kept
            .remark(None, &Anchor::Change, "x", None, 1)
            .unwrap_err();
        assert!(said.contains("500 remarks"), "{said}");
    }

    #[test]
    fn a_remark_a_newer_volee_wrote_keeps_what_this_one_does_not_know() {
        let mut kept = Kept {
            remarks: vec![
                serde_json::json!({"number": 1, "text": "x", "state": "draft", "mood": "kind"}),
                serde_json::json!({"number": 9, "what": "not a remark this version knows"}),
            ],
            ..Kept::default()
        };
        kept.remark(Some(1), &Anchor::Change, "y", None, 1).unwrap();
        assert_eq!(kept.remarks[0]["text"], "y");
        assert_eq!(kept.remarks[0]["mood"], "kind");
        // The number of the one it does not understand is not given again.
        assert_eq!(kept.remark(None, &Anchor::Change, "z", None, 1), Ok(10));
        kept.sent(&[1, 10], 5).unwrap();
        assert_eq!(kept.remarks[0]["mood"], "kind");
        assert_eq!(kept.remarks[0]["state"], "sent");
        assert_eq!(kept.remarks[1]["what"], "not a remark this version knows");
    }

    #[test]
    fn no_more_marks_than_the_most() {
        let mut kept = Kept::default();
        for at in 0..MOST_MARKS {
            kept.mark(&mark(&format!("f{at}"), "1")).unwrap();
        }
        let why = kept.mark(&mark("one more", "1")).unwrap_err();
        assert!(why.contains("4096"), "{why}");
        // The mark of a file that has one is still replaced.
        kept.mark(&mark("f0", "2")).unwrap();
    }

    #[test]
    fn what_a_newer_volee_wrote_is_written_back() {
        let state = tempfile::tempdir().unwrap();
        let place = place(state.path());
        let (file, _) = place.find();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let newer = serde_json::json!({
            "root": "/repos/shop",
            "branch": "feat/refunds",
            "marks": [
                {"path": "a", "contents": {"new": "1"}, "at": 1, "by": "a newer field"},
                {"folder": "a kind of mark this version does not know"},
            ],
            "remarks": [],
            "last_read": "abc",
        });
        fs::write(&file, newer.to_string()).unwrap();

        let (_, Found::Read(mut kept)) = place.find() else {
            panic!("it is read")
        };
        assert_eq!(kept.marks().len(), 1, "only the one it understands");
        kept.mark(&mark("b", "2")).unwrap();
        place.write(&file, &mut kept, 9).unwrap();

        let back: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(back["last_read"], "abc");
        assert_eq!(back["marks"][0]["by"], "a newer field");
        assert_eq!(
            back["marks"][1]["folder"],
            "a kind of mark this version does not know"
        );
        assert_eq!(back["marks"][2]["path"], "b");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_set_aside_and_never_written_over() {
        let state = tempfile::tempdir().unwrap();
        let place = place(state.path());
        let (file, _) = place.find();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "not json {").unwrap();

        let (found_at, found) = place.find();
        assert_eq!(found_at, file);
        let Found::Unreadable(why) = found else {
            panic!("it cannot be read")
        };
        assert!(why.contains("not what volee writes"), "{why}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "not json {");

        let aside = set_aside(&file, 77).unwrap();
        assert_eq!(aside.parent(), file.parent());
        assert!(aside.to_string_lossy().ends_with(".json.unreadable-77"));
        assert_eq!(fs::read_to_string(&aside).unwrap(), "not json {");
        assert_eq!(place.find(), (file, Found::Nothing));
    }

    #[test]
    fn two_branches_with_the_same_file_name_each_keep_theirs() {
        let state = tempfile::tempdir().unwrap();
        let place = place(state.path());
        let (first, _) = place.find();
        // Another branch sits at the first name.
        let other = Place::of(state.path(), Path::new("/repos/other"), "main");
        let mut theirs = other.new_kept();
        theirs.mark(&mark("theirs", "1")).unwrap();
        other.write(&first, &mut theirs, 1).unwrap();

        let (second, found) = place.find();
        assert_ne!(second, first);
        assert_eq!(found, Found::Nothing);
        let mut ours = place.new_kept();
        place.write(&second, &mut ours, 2).unwrap();
        let (_, Found::Read(read)) = place.find() else {
            panic!("ours is read")
        };
        assert_eq!(read.branch, "feat/refunds");
        let still: Kept = serde_json::from_slice(&fs::read(&first).unwrap()).unwrap();
        assert_eq!(still.marks(), vec![mark("theirs", "1")]);
    }

    #[test]
    fn the_name_of_a_file_never_changes() {
        assert_eq!(name_of("/repos/shop", "feat/refunds"), "c1bccd16cb2cd5fc");
        assert_ne!(
            name_of("/repos/shop", "main"),
            name_of("/repos/sho", "pmain")
        );
    }

    /// A file of `branch` last written at `written`, with `remarks`.
    fn old_file(state: &Path, branch: &str, written: i64, remarks: &Value) -> PathBuf {
        let place = Place::of(state, Path::new("/repos/shop"), branch);
        let (file, _) = place.find();
        let mut kept = place.new_kept();
        kept.remarks = remarks.as_array().cloned().unwrap_or_default();
        place.write(&file, &mut kept, written).unwrap();
        file
    }

    #[test]
    fn a_reading_that_is_over_is_removed_after_the_delay_and_only_on_a_proof() {
        let state = tempfile::tempdir().unwrap();
        let now = KEPT_FOR * 3;
        let none = serde_json::json!([]);
        let sent = serde_json::json!([{"number": 1, "text": "x", "state": "sent"}]);
        let draft = serde_json::json!([{"number": 1, "text": "x", "state": "draft"}]);
        let unknown = serde_json::json!([{"what": "a newer volee wrote this"}]);

        let over = old_file(state.path(), "over", now - KEPT_FOR, &none);
        let with_sent = old_file(state.path(), "sent", 0, &sent);
        let young = old_file(state.path(), "young", now - KEPT_FOR + 1, &none);
        let with_draft = old_file(state.path(), "draft", 0, &draft);
        let not_understood = old_file(state.path(), "unknown", 0, &unknown);
        let alive = old_file(state.path(), "alive", 0, &none);
        let folder = state.path().join(FOLDER);
        let unreadable = folder.join("broken.json");
        fs::write(&unreadable, "{").unwrap();

        let mut removed = sweep(&folder, now, |kept| kept.branch != "alive");
        removed.sort();
        let mut expected = vec![over.clone(), with_sent.clone()];
        expected.sort();
        assert_eq!(removed, expected);
        assert!(!over.exists() && !with_sent.exists());
        assert!(young.exists(), "the delay is not over");
        assert!(with_draft.exists(), "a remark that was not sent keeps it");
        assert!(not_understood.exists(), "in doubt it is kept");
        assert!(alive.exists(), "no proof, no removal");
        assert!(unreadable.exists(), "what cannot be read is never removed");
    }

    #[test]
    fn when_the_proof_cannot_be_read_nothing_is_removed() {
        let state = tempfile::tempdir().unwrap();
        let now = KEPT_FOR * 3;
        // Old, no remark: only the proof is missing. Its repository is not there.
        let gone = Place::of(
            state.path(),
            &state.path().join("no-such-repository"),
            "feat/x",
        );
        let (file, _) = gone.find();
        let mut kept = gone.new_kept();
        kept.base = Some("main".to_owned());
        gone.write(&file, &mut kept, 0).unwrap();
        // The same for a folder that is there and is not a repository.
        let plain = tempfile::tempdir().unwrap();
        let not_git = Place::of(state.path(), plain.path(), "feat/x");
        let (other, _) = not_git.find();
        let mut kept = not_git.new_kept();
        kept.base = Some("main".to_owned());
        not_git.write(&other, &mut kept, 0).unwrap();

        let removed = sweep(&state.path().join(FOLDER), now, proven_over);
        assert_eq!(removed, Vec::<PathBuf>::new());
        assert!(file.exists() && other.exists());
    }

    fn git(dir: &Path, args: &[&str]) {
        let output = Command::new("git")
            .current_dir(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t.invalid"])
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
    }

    #[test]
    fn git_proves_a_branch_gone_or_merged_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-q", "-b", "main"]);
        fs::write(root.join("a"), "1\n").unwrap();
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", "start"]);
        git(root, &["checkout", "-q", "-b", "feat/open"]);
        fs::write(root.join("a"), "2\n").unwrap();
        git(root, &["commit", "-q", "-am", "work"]);
        git(root, &["checkout", "-q", "main"]);
        git(root, &["branch", "-q", "feat/merged"]);

        let kept = |branch: &str, base: Option<&str>| Kept {
            root: root.to_string_lossy().into_owned(),
            branch: branch.to_owned(),
            base: base.map(str::to_owned),
            ..Kept::default()
        };
        assert!(proven_over(&kept("feat/gone", Some("main"))), "gone");
        assert!(proven_over(&kept("feat/gone", None)), "gone, no base known");
        assert!(proven_over(&kept("feat/merged", Some("main"))), "merged");
        assert!(!proven_over(&kept("feat/open", Some("main"))), "open");
        assert!(!proven_over(&kept("feat/merged", None)), "no base known");
        assert!(!proven_over(&kept("feat/open", Some("--all"))), "an option");
        let nowhere = Kept {
            root: root.join("not-there").to_string_lossy().into_owned(),
            ..kept("feat/gone", Some("main"))
        };
        assert!(!proven_over(&nowhere), "no repository proves nothing");
    }
}
