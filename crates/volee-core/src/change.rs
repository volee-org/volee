//! A change read as a pull request is read (ADR 0086): the tree of the files a
//! branch changes, the diff of one of them line by line, what was read, and
//! what the person remarks on it.
//!
//! These are the types every part of the review shares: git fills them, the
//! daemon sends them, an interface draws them. They hold facts only, and no
//! screen.
//!
//! # Compatibility
//!
//! Every field added after the first version has a default, and every
//! enumeration reads a word it does not know as its `Unknown` value, so that
//! an older client reads what a newer daemon sends and the other way round.

use serde::{Deserialize, Serialize};

use crate::time::Timestamp;

/// How a file changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// The file is new.
    Added,
    /// Its content changed, or only its mode.
    #[default]
    Modified,
    /// The file is gone.
    Deleted,
    /// It moved, with or without a change of content.
    Renamed,
    /// It is a copy of another file.
    Copied,
    /// It became another kind of thing: a file became a link, a folder a
    /// submodule.
    TypeChanged,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

impl Status {
    /// The letter git and a forge show: `A`, `M`, `D`, `R`, `C`, `T`.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::Added => 'A',
            Self::Modified => 'M',
            Self::Deleted => 'D',
            Self::Renamed => 'R',
            Self::Copied => 'C',
            Self::TypeChanged => 'T',
            Self::Unknown => '?',
        }
    }
}

/// What a path is: read from the mode git keeps for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A file.
    #[default]
    File,
    /// A file that may be run.
    Executable,
    /// A symbolic link: its content is the path it points at.
    Link,
    /// Another repository, at one commit.
    Submodule,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

impl Kind {
    /// The kind a git mode stands for, such as `100644` or `120000`.
    #[must_use]
    pub fn of_mode(mode: &str) -> Option<Self> {
        match mode {
            "100644" | "100664" => Some(Self::File),
            "100755" => Some(Self::Executable),
            "120000" => Some(Self::Link),
            "160000" => Some(Self::Submodule),
            _ => None,
        }
    }

    /// The words that say it in a sentence.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::File => "a file",
            Self::Executable => "a file that may be run",
            Self::Link => "a link",
            Self::Submodule => "a submodule",
            Self::Unknown => "something else",
        }
    }
}

/// The group a file is read in. Their order is the reading order: what says
/// what the change must do comes first, what nobody reads comes last.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    /// Tests: what the change promises.
    Tests,
    /// Interfaces and data: schemas, migrations, API descriptions.
    Interfaces,
    /// The code.
    #[default]
    Code,
    /// What is written for people.
    Docs,
    /// Configuration.
    Configuration,
    /// Lock files: folded, counted apart.
    Lock,
    /// Generated files: folded, counted apart.
    Generated,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

impl Group {
    /// The groups, in reading order.
    pub const ALL: [Self; 7] = [
        Self::Tests,
        Self::Interfaces,
        Self::Code,
        Self::Docs,
        Self::Configuration,
        Self::Lock,
        Self::Generated,
    ];

    /// Its title in a tree.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Tests => "Tests",
            Self::Interfaces => "Interfaces and data",
            Self::Code => "Code",
            Self::Docs => "Documentation",
            Self::Configuration => "Configuration",
            Self::Lock => "Lock files",
            Self::Generated => "Generated",
            Self::Unknown => "Other",
        }
    }

    /// Whether its files start folded on one line: nobody reads them.
    #[must_use]
    pub const fn folded(self) -> bool {
        matches!(self, Self::Lock | Self::Generated)
    }
}

/// One file of a change: a line of the tree.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileChange {
    /// Its path now; for a deleted file, the path it had.
    pub path: String,
    /// The path it had before, when it was renamed or copied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_path: Option<String>,
    /// How it changed.
    pub status: Status,
    /// How alike the two contents are, in percent, for a rename or a copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity: Option<u8>,
    /// Lines added. `None` when git does not count lines for it (binary).
    #[serde(default)]
    pub added: Option<u32>,
    /// Lines removed. `None` when git does not count lines for it.
    #[serde(default)]
    pub removed: Option<u32>,
    /// git reads it as binary: there are no lines to show.
    #[serde(default)]
    pub binary: bool,
    /// What it is now (before, for a deleted file).
    #[serde(default)]
    pub kind: Kind,
    /// The mode it had and the one it has, when they differ and the file is
    /// neither new nor gone: `100644` then `100755`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<ModeChange>,
    /// The git object of its content before; `None` when it was not there.
    /// With [`new_object`](Self::new_object) it is what a read mark holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_object: Option<String>,
    /// The git object of its content after; `None` when it is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_object: Option<String>,
    /// The group it is read in.
    #[serde(default)]
    pub group: Group,
    /// Why it is in that group, when a rule put it there: `lock file`,
    /// `linguist-generated in .gitattributes`, `in a folder named tests`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// It differs in the worktree from what was committed: edited, not
    /// committed (ADR 0086, point 13).
    #[serde(default)]
    pub edited: bool,
    /// The person marked these two contents read.
    #[serde(default)]
    pub read: bool,
    /// How many remarks are open on it.
    #[serde(default)]
    pub remarks: u32,
    /// How many findings of the AI review name it.
    #[serde(default)]
    pub findings: u32,
}

impl FileChange {
    /// Lines added and removed together; nothing for a binary file.
    #[must_use]
    pub fn lines(&self) -> u32 {
        self.added
            .unwrap_or(0)
            .saturating_add(self.removed.unwrap_or(0))
    }

    /// The folder it is in, without a trailing slash; empty at the root.
    #[must_use]
    pub fn folder(&self) -> &str {
        self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    /// Its name, without its folder.
    #[must_use]
    pub fn name(&self) -> &str {
        self.path
            .rsplit_once('/')
            .map_or(self.path.as_str(), |(_, name)| name)
    }

    /// The pair of contents a read mark is about.
    #[must_use]
    pub fn contents(&self) -> Contents {
        Contents {
            old: self.old_object.clone(),
            new: self.new_object.clone(),
        }
    }
}

/// A mode that changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeChange {
    /// The mode before, as git writes it.
    pub old: String,
    /// The mode after.
    pub new: String,
}

/// What a group of the tree holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupCount {
    /// The group.
    pub group: Group,
    /// How many files.
    pub files: u32,
    /// Lines added in them.
    pub added: u32,
    /// Lines removed in them.
    pub removed: u32,
    /// It starts folded on one line.
    #[serde(default)]
    pub folded: bool,
}

/// The counts of a whole change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    /// Files changed, the folded ones included.
    pub files: u32,
    /// Lines added.
    pub added: u32,
    /// Lines removed.
    pub removed: u32,
    /// Files git reads as binary.
    #[serde(default)]
    pub binary: u32,
    /// Files in folded groups: counted apart, since nobody reads them.
    #[serde(default)]
    pub folded: u32,
    /// Files the person marked read, among those that are not folded.
    #[serde(default)]
    pub read: u32,
    /// Files edited in the worktree and not committed.
    #[serde(default)]
    pub edited: u32,
}

/// The limits a change was read with. They are named and sent, so that an
/// interface says them and never guesses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Lines of one file's diff loaded at once; the rest is asked for.
    pub lines_per_file: u32,
    /// Above this many files the folders of the tree start folded.
    pub files_unfolded: u32,
    /// Files listed at most; a larger change says how many are left out.
    pub files: u32,
    /// Bytes of one line kept; a longer line is cut and says by how much.
    pub line_bytes: u32,
    /// Bytes of one file's diff read from git at most.
    pub diff_bytes: u32,
}

impl Default for Limits {
    /// The values set for volee 0.33.0, from a measure on a change of a
    /// thousand files and a file of ten thousand lines (`measure_a_large_change`
    /// in `volee-git`). The time to read a diff does not depend on how many
    /// of its lines are sent (55 to 80 ms for 400 lines or for 20,000, on a
    /// loaded machine): what the limit of lines bounds is what crosses the
    /// socket and what an interface holds, about 46 bytes a line. A file of
    /// the tree is about 290 bytes, and counting its lines about 0.3 ms.
    fn default() -> Self {
        Self {
            lines_per_file: 2000,
            files_unfolded: 300,
            files: 5000,
            line_bytes: 4096,
            diff_bytes: 16 * 1024 * 1024,
        }
    }
}

/// The tree of a change: every file, in reading order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeTree {
    /// The branch the work goes into, as it was named.
    pub base: String,
    /// The commit the change starts from: the merge base, or the commit that
    /// was last read when only what changed since is asked.
    pub from: String,
    /// The commit the change ends at.
    pub to: String,
    /// The change is only what came after a commit already read, not the
    /// whole branch.
    #[serde(default)]
    pub since: bool,
    /// The lines were not counted: `added` and `removed` are absent in
    /// every file, and nothing says yet which ones are binary. The tree was
    /// asked that way, to come sooner.
    #[serde(default)]
    pub uncounted: bool,
    /// The files, by group in reading order, then by path.
    pub files: Vec<FileChange>,
    /// What each group holds, in reading order; empty groups are left out.
    #[serde(default)]
    pub groups: Vec<GroupCount>,
    /// The counts of the whole change.
    #[serde(default)]
    pub counts: Counts,
    /// The folders start folded: there are more files than
    /// [`Limits::files_unfolded`].
    #[serde(default)]
    pub folders_folded: bool,
    /// How many files were left out of `files`, above [`Limits::files`].
    #[serde(default)]
    pub left_out: u32,
    /// What git said and a reader should know, such as renames it did not
    /// look for because there were too many files.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The paths that differ in the worktree and are not in `files`: edited
    /// or new there, in no commit of the change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uncommitted: Vec<String>,
    /// The limits it was read with.
    #[serde(default)]
    pub limits: Limits,
    /// What the person approved of this branch, and where the branch is
    /// against it (ADR 0089). `None` when nothing was approved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved: Option<Approved>,
    /// What is edited and not committed there now, and whether a work
    /// approved now would leave To review: said before the choice.
    #[serde(default, skip_serializing_if = "NotCommitted::is_empty")]
    pub not_committed: NotCommitted,
}

/// One line of a diff.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// Whether it was added, removed or only shown around.
    pub kind: LineKind,
    /// Its number in the old file; `None` for an added line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<u32>,
    /// Its number in the new file; `None` for a removed line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<u32>,
    /// Its text, without the sign and without the end of line.
    pub text: String,
    /// The file ends here without an end of line.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_newline: bool,
    /// Bytes of the line left out of `text`, above [`Limits::line_bytes`].
    #[serde(default, skip_serializing_if = "is_zero")]
    pub clipped: u32,
    /// The parts of `text` that differ from the line it replaces or that
    /// replaces it: the words that changed ([`crate::words`]). Empty when
    /// it faces no line, when the two share no word, and when nobody
    /// compared.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<Span>,
    /// The line it faces when old and new are shown side by side: for a
    /// removed line, the number in the new file of the added line that
    /// replaces it; for an added line, the number in the old file of the
    /// line it replaces. `None` when it faces nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<u32>,
    /// It is in the worktree and in no commit.
    #[serde(default, skip_serializing_if = "is_false")]
    pub uncommitted: bool,
}

// serde gives a reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

// serde gives a reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// What a line of a diff is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LineKind {
    /// Unchanged, shown around a change.
    #[default]
    Context,
    /// Added.
    Added,
    /// Removed.
    Removed,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

impl LineKind {
    /// The sign a diff writes before the line.
    #[must_use]
    pub const fn sign(self) -> char {
        match self {
            Self::Added => '+',
            Self::Removed => '-',
            Self::Context | Self::Unknown => ' ',
        }
    }
}

/// A part of a line, in bytes of its text: `start` included, `end` not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    /// The first byte.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
}

/// One change of a file: lines that follow each other, with what surrounds
/// them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hunk {
    /// The first line it shows in the old file.
    pub old_start: u32,
    /// How many lines of the old file it covers.
    pub old_lines: u32,
    /// The first line it shows in the new file.
    pub new_start: u32,
    /// How many lines of the new file it covers.
    pub new_lines: u32,
    /// What git found the change to be in, such as a function's first line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Its lines: all of them, or those of the part that was asked.
    pub lines: Vec<Line>,
    /// Its first lines were in the part loaded before: these lines go on
    /// after them.
    #[serde(default, skip_serializing_if = "is_false")]
    pub continued: bool,
}

/// The rest of a diff that was cut: what to ask to have it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rest {
    /// The first line that was not sent, counted over the lines of every
    /// hunk: the `offset` to ask next.
    pub offset: u32,
    /// How many lines are left.
    pub lines: u32,
}

/// The diff of one file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiff {
    /// The file, as in the tree.
    pub file: FileChange,
    /// The commit the diff starts from.
    pub from: String,
    /// The commit it ends at.
    pub to: String,
    /// Its changes, in the order of the file.
    pub hunks: Vec<Hunk>,
    /// The first line sent, counted over the lines of every hunk.
    #[serde(default)]
    pub offset: u32,
    /// How many lines the whole diff has, over every hunk.
    #[serde(default)]
    pub lines: u32,
    /// What was not sent, when the diff was cut; `None` when this is its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<Rest>,
    /// Why there are no lines, or not all of them: a binary file, only a
    /// mode that changed, a diff larger than what volee reads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The findings of the AI review placed on this file (ADR 0086,
    /// point 7).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Placed>,
    /// The remarks on this file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remarks: Vec<Remark>,
}

/// Which side of a diff a line number is counted on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    /// The file as it was.
    Old,
    /// The file as it is.
    #[default]
    New,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

/// Where a remark or a finding applies.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "kebab-case")]
pub enum Anchor {
    /// The whole change.
    #[default]
    Change,
    /// One file.
    File {
        /// Its path.
        path: String,
    },
    /// One line of a file, or several that follow each other.
    Line {
        /// The path of the file.
        path: String,
        /// The side the numbers are counted on.
        #[serde(default)]
        side: Side,
        /// The line, or the first of several.
        line: u32,
        /// The last line, when there are several.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        last: Option<u32>,
        /// The text of the line when the remark was written: what proves
        /// later that the line is still there, moved or gone.
        #[serde(default)]
        quoted: String,
    },
    /// A place this version does not know.
    #[serde(other)]
    Unknown,
}

impl Anchor {
    /// The file it is about, when it is about one.
    #[must_use]
    pub fn path(&self) -> Option<&str> {
        match self {
            Self::File { path } | Self::Line { path, .. } => Some(path),
            Self::Change | Self::Unknown => None,
        }
    }
}

/// The two contents of a file a read mark is about: the mark holds while
/// both are the same (ADR 0086, point 4).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Contents {
    /// The git object of the content before; `None` when it was not there.
    #[serde(default)]
    pub old: Option<String>,
    /// The git object of the content after; `None` when it is gone.
    #[serde(default)]
    pub new: Option<String>,
}

/// A file the person marked read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    /// The path of the file.
    pub path: String,
    /// The two contents that were read.
    pub contents: Contents,
    /// When it was marked.
    #[serde(default)]
    pub at: Timestamp,
}

impl Mark {
    /// Whether `file` is still what was read.
    #[must_use]
    pub fn holds(&self, file: &FileChange) -> bool {
        self.path == file.path && self.contents == file.contents() && !file.edited
    }
}

/// What the person approved (ADR 0089): one commit of a branch, read and
/// found with nothing to report. It is kept with the reading of the branch.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    /// The commit that was approved: the tip the person read, whole.
    pub commit: String,
    /// When.
    #[serde(default)]
    pub at: Timestamp,
    /// How many files were marked read at that moment, among those that are
    /// not folded.
    #[serde(default)]
    pub read: u32,
    /// How many files there were to read at that moment, the folded ones
    /// left out.
    #[serde(default)]
    pub files: u32,
    /// What was edited and not committed at that moment, file by file: the
    /// person approved knowing it, and the work comes back when it is no
    /// longer that. Empty when nothing was. `None` when it was not kept: an
    /// approval of before volee kept it, or a state volee could not keep;
    /// anything not committed then makes the work wait, as it always did.
    #[serde(default)]
    pub beside: Option<Vec<Beside>>,
}

/// One file that was edited and not committed when a work was approved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beside {
    /// Its path from the top of the worktree.
    pub path: String,
    /// The name git gives its content; empty when the file was removed.
    #[serde(default)]
    pub content: String,
}

/// What is edited and not committed where an agent works, said before the
/// person approves its work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotCommitted {
    /// The first of these files, by their path.
    #[serde(default)]
    pub names: Vec<String>,
    /// How many more there are.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: u32,
    /// Why a work approved now would stay in To review, when it would:
    /// volee cannot keep this state, so it could not tell a later change.
    /// `None` when the work leaves To review once approved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stays: Option<String>,
}

impl NotCommitted {
    /// Nothing is edited beside the commits, and nothing is in doubt.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.more == 0 && self.stays.is_none()
    }

    /// How many files are edited and not committed.
    #[must_use]
    pub fn count(&self) -> u32 {
        u32::try_from(self.names.len())
            .unwrap_or(u32::MAX)
            .saturating_add(self.more)
    }

    /// One line: `app.py`, `app.py and notes.md`, `app.py, notes.md and 3
    /// more`. Empty when nothing is.
    #[must_use]
    pub fn says(&self) -> String {
        let names = self.names.join(", ");
        match (self.names.len(), self.more) {
            (_, 0) => match names.rsplit_once(", ") {
                Some((first, last)) => format!("{first} and {last}"),
                None => names,
            },
            (0, more) => format!("{more} files"),
            (_, more) => format!("{names} and {more} more"),
        }
    }
}

/// An approval, and where the branch is now against it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approved {
    /// What was approved.
    #[serde(flatten)]
    pub approval: Approval,
    /// How many commits the branch has after the approved one: 0 when the
    /// approved commit is its tip. `None` when the branch no longer holds
    /// that commit (its history was rewritten), when the branch is gone
    /// (`landed` says whether its work is in the base), or when git could
    /// not say (`doubt`).
    #[serde(default)]
    pub since: Option<u32>,
    /// How many files are edited and not committed where the agent works,
    /// now: they are not in what was approved, whenever they were edited.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub uncommitted: u32,
    /// What is edited and not committed is no longer what it was when the
    /// work was approved, and how: `app.py changed since you approved`.
    /// `None` when it is the same, or when nothing was kept of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved: Option<String>,
    /// The branch is gone and the approved commit is in its base: the work
    /// landed as it was approved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub landed: bool,
    /// Why volee cannot say where the branch is against the approved
    /// commit. A doubt never makes a work leave To review.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doubt: Option<String>,
}

impl Approved {
    /// The approval holds, and the work does not wait to be read: the
    /// approved commit is the tip of the branch and nothing is edited beside
    /// it, or the branch is gone with that commit in its base. Never in
    /// doubt.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.doubt.is_none() && (self.landed || (self.since == Some(0) && self.as_approved()))
    }

    /// What is edited and not committed is what the person approved with:
    /// the same files with the same content, or nothing where none was kept.
    fn as_approved(&self) -> bool {
        match self.approval.beside {
            Some(_) => self.moved.is_none(),
            None => self.uncommitted == 0,
        }
    }

    /// `1 file` or `3 files` edited and not committed now.
    fn edited(&self) -> Option<String> {
        match self.uncommitted {
            0 => None,
            1 => Some("1 file edited and not committed".to_owned()),
            n => Some(format!("{n} files edited and not committed")),
        }
    }

    /// Why the work waits to be read again, when it does: one line.
    #[must_use]
    pub fn waits_because(&self) -> Option<String> {
        if self.holds() {
            return None;
        }
        let short = self.short();
        if let Some(doubt) = &self.doubt {
            return Some(format!(
                "volee cannot say where the branch is against {short}, which you approved: {doubt}"
            ));
        }
        let mut why = match self.since {
            Some(0) => Vec::new(),
            Some(1) => vec![format!("1 commit since you approved {short}")],
            Some(n) => vec![format!("{n} commits since you approved {short}")],
            None => vec![format!(
                "the branch no longer holds {short}, which you approved"
            )],
        };
        if let Some(moved) = self
            .moved
            .as_ref()
            .filter(|_| self.approval.beside.is_some())
        {
            why.push(moved.clone());
        } else if self.approval.beside.is_some() {
            // What is not committed is as it was approved: the commits say why.
        } else if let Some(edited) = self.edited() {
            let tail = if why.is_empty() {
                format!(": not in what you approved ({short})")
            } else {
                String::new()
            };
            why.push(format!("{edited}{tail}"));
        }
        Some(why.join(", "))
    }

    /// The first seven characters of the approved commit.
    #[must_use]
    pub fn short(&self) -> &str {
        let commit = self.approval.commit.as_str();
        commit.get(..7).unwrap_or(commit)
    }

    /// One line, the same on every screen: `approved at 4f1c2ab`, or
    /// `approved at 4f1c2ab, 1 commit since`.
    #[must_use]
    pub fn says(&self) -> String {
        let short = self.short();
        if self.doubt.is_some() {
            return format!("approved at {short}, and volee cannot say where the branch is now");
        }
        if self.landed {
            return format!("approved at {short}, which is in the base");
        }
        let mut says = match self.since {
            Some(0) => format!("approved at {short}"),
            Some(1) => format!("approved at {short}, 1 commit since"),
            Some(n) => format!("approved at {short}, {n} commits since"),
            None => format!("approved at {short}, which the branch no longer holds"),
        };
        if let Some(edited) = self.edited() {
            says.push_str(", ");
            says.push_str(&edited);
        }
        says
    }

    /// What was not read when it was approved, when something was not:
    /// `2 of 5 files were not read`. Said, never blocking.
    #[must_use]
    pub fn unread(&self) -> Option<String> {
        let Approval { read, files, .. } = self.approval;
        let left = files.saturating_sub(read);
        match (left, files) {
            (0, _) => None,
            (1, 1) => Some("its 1 file was not read".to_owned()),
            (1, _) => Some(format!("1 of {files} files was not read")),
            _ => Some(format!("{left} of {files} files were not read")),
        }
    }
}

/// Where a remark is in its life.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RemarkState {
    /// Written, not sent: only the person sees it.
    #[default]
    Draft,
    /// Sent to the agent in a fix request, not answered yet.
    Sent,
    /// The agent answered: see [`Remark::answer`].
    Answered,
    /// The person closed it.
    Closed,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

/// What an agent says of a remark with `volee remark`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Said {
    /// It says it fixed it.
    #[default]
    Fixed,
    /// It refuses, with its reason.
    Refused,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

/// The answer of the agent to one remark.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// What it said.
    pub said: Said,
    /// Its reason, in its words.
    #[serde(default)]
    pub why: String,
    /// When it said it.
    #[serde(default)]
    pub at: Timestamp,
    /// The commit its branch was at when it answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// Who a remark comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// The person wrote it.
    #[default]
    Person,
    /// It was a finding of the AI review, which the person made theirs.
    Finding,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

/// A remark of the person on a change.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remark {
    /// Its number in this change, from 1: what the agent names it by.
    pub number: u32,
    /// Where it applies.
    #[serde(default)]
    pub anchor: Anchor,
    /// What the person wrote.
    pub text: String,
    /// Where it is in its life.
    #[serde(default)]
    pub state: RemarkState,
    /// Who it comes from.
    #[serde(default)]
    pub origin: Origin,
    /// The commit the change was at when it was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// When it was written.
    #[serde(default)]
    pub written_at: Timestamp,
    /// When it was sent, each time: it may be sent again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sent_at: Vec<Timestamp>,
    /// What the agent answered, when it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answer>,
    /// The one fact beside the answer: whether the lines it is on changed
    /// since it was sent. `None` when nobody compared, or when it is on no
    /// line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines_changed: Option<bool>,
    /// Where its line is now.
    #[serde(default)]
    pub line_now: LineNow,
}

/// What became of the line a remark was written on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LineNow {
    /// Nobody looked, or the remark is on no line.
    #[default]
    NotLooked,
    /// The quoted line is where it was.
    Same,
    /// The quoted line is still in the file, at another number.
    Moved,
    /// The quoted line is gone.
    Gone,
    /// A word this version does not know.
    #[serde(other)]
    Unknown,
}

/// A finding of the AI review, placed where it applies. It is an opinion,
/// and always said to be one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    /// Where it is shown: its line when the line is proven, else its file,
    /// else the whole change.
    pub anchor: Anchor,
    /// The line it named is proven: the file did not change since the
    /// review and the line is in the change.
    #[serde(default)]
    pub proven: bool,
    /// How serious it says it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<String>,
    /// What it says is wrong.
    pub summary: String,
}

/// A folder of the tree, with what is under it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    /// Its path, without a trailing slash; empty for the root.
    pub path: String,
    /// How many files are in it, folders under it included.
    pub files: u32,
    /// Lines added under it.
    pub added: u32,
    /// Lines removed under it.
    pub removed: u32,
}

/// The first folders of `files`, down to `depth` names, each with what is
/// under it, in the order they are met: what a tree shows when its folders
/// are folded. A file above that depth counts in the folder it is in.
#[must_use]
pub fn folders(files: &[&FileChange], depth: usize) -> Vec<Folder> {
    let mut found: Vec<Folder> = Vec::new();
    for file in files {
        let folder = file.folder();
        let end = folder
            .match_indices('/')
            .nth(depth.saturating_sub(1))
            .map_or(folder.len(), |(at, _)| at);
        let path = if depth == 0 { "" } else { &folder[..end] };
        let known = found.iter().position(|known| known.path == path);
        let at = known.unwrap_or_else(|| {
            found.push(Folder {
                path: path.to_owned(),
                ..Folder::default()
            });
            found.len() - 1
        });
        let into = &mut found[at];
        into.files += 1;
        into.added = into.added.saturating_add(file.added.unwrap_or(0));
        into.removed = into.removed.saturating_add(file.removed.unwrap_or(0));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, added: u32) -> FileChange {
        FileChange {
            path: path.to_owned(),
            added: Some(added),
            removed: Some(0),
            ..FileChange::default()
        }
    }

    #[test]
    fn an_older_reader_and_a_newer_writer_understand_each_other() {
        // What a first version would have sent: only the fields without a
        // default.
        let old = r#"{"path":"src/a.rs","status":"modified"}"#;
        let read: FileChange = serde_json::from_str(old).unwrap();
        assert_eq!(read.path, "src/a.rs");
        assert_eq!(read.group, Group::Code);
        assert!(!read.read && !read.edited && !read.binary);

        // A word and a field from a later version.
        let new = r#"{"path":"a","status":"split-in-two","group":"secrets","later":1}"#;
        let read: FileChange = serde_json::from_str(new).unwrap();
        assert_eq!(read.status, Status::Unknown);
        assert_eq!(read.group, Group::Unknown);

        let line: Line = serde_json::from_str(r#"{"kind":"moved","text":"x"}"#).unwrap();
        assert_eq!(line.kind, LineKind::Unknown);
        let anchor: Anchor = serde_json::from_str(r#"{"on":"symbol","name":"f"}"#).unwrap();
        assert_eq!(anchor, Anchor::Unknown);
        let tree: ChangeTree =
            serde_json::from_str(r#"{"base":"main","from":"a","to":"b","files":[]}"#).unwrap();
        assert_eq!(tree.limits, Limits::default());
    }

    #[test]
    fn a_line_is_small_on_the_wire() {
        let line = Line {
            kind: LineKind::Added,
            new: Some(3),
            text: "let a = 1;".to_owned(),
            ..Line::default()
        };
        assert_eq!(
            serde_json::to_string(&line).unwrap(),
            r#"{"kind":"added","new":3,"text":"let a = 1;"}"#
        );
    }

    #[test]
    fn an_anchor_says_where_it_is() {
        let anchor = Anchor::Line {
            path: "src/a.rs".to_owned(),
            side: Side::New,
            line: 12,
            last: None,
            quoted: "let a = 1;".to_owned(),
        };
        let text = serde_json::to_string(&anchor).unwrap();
        assert_eq!(
            text,
            r#"{"on":"line","path":"src/a.rs","side":"new","line":12,"quoted":"let a = 1;"}"#
        );
        assert_eq!(serde_json::from_str::<Anchor>(&text).unwrap(), anchor);
        assert_eq!(anchor.path(), Some("src/a.rs"));
        assert_eq!(
            serde_json::to_string(&Anchor::Change).unwrap(),
            r#"{"on":"change"}"#
        );
    }

    #[test]
    fn a_mark_holds_until_a_content_changes() {
        let mut changed = file("src/a.rs", 1);
        changed.old_object = Some("1".to_owned());
        changed.new_object = Some("2".to_owned());
        let mark = Mark {
            path: changed.path.clone(),
            contents: changed.contents(),
            at: Timestamp::default(),
        };
        assert!(mark.holds(&changed));
        let mut again = changed.clone();
        again.new_object = Some("3".to_owned());
        assert!(!mark.holds(&again));
        let mut edited = changed.clone();
        edited.edited = true;
        assert!(!mark.holds(&edited), "a file edited meanwhile is to read");
    }

    #[test]
    fn folders_are_counted_down_to_a_depth() {
        let files = [
            file("crates/a/src/x.rs", 1),
            file("crates/a/src/y.rs", 2),
            file("crates/b/z.rs", 4),
            file("README.md", 8),
        ];
        let files: Vec<&FileChange> = files.iter().collect();
        let two: Vec<(String, u32, u32)> = folders(&files, 2)
            .into_iter()
            .map(|folder| (folder.path, folder.files, folder.added))
            .collect();
        assert_eq!(
            two,
            [
                ("crates/a".to_owned(), 2, 3),
                ("crates/b".to_owned(), 1, 4),
                (String::new(), 1, 8)
            ]
        );
        assert_eq!(folders(&files, 1)[0].files, 3);
        assert_eq!(folders(&files, 0).len(), 1);
    }

    #[test]
    fn names_and_folders_are_read_from_the_path() {
        let deep = file("a/b/c.rs", 0);
        assert_eq!((deep.folder(), deep.name()), ("a/b", "c.rs"));
        let top = file("c.rs", 0);
        assert_eq!((top.folder(), top.name()), ("", "c.rs"));
        assert_eq!(Kind::of_mode("120000"), Some(Kind::Link));
        assert_eq!(Kind::of_mode("040000"), None);
        assert_eq!(Status::Renamed.letter(), 'R');
    }
}
