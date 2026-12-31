//! A change read as a pull request is read (ADR 0086): the tree of the files
//! an agent's branch changes and the diff of one of them. The types are those
//! of [`volee_core::change`], which git fills and an interface draws.
//!
//! The methods are called `change.*`: `review.*` is the AI pre-review of ADR
//! 0011, an opinion, and this is the change itself. A daemon older than these
//! methods answers that it does not know them, and its client says so.

use serde::{Deserialize, Serialize};

pub use volee_core::change::{
    Anchor, Answer, ChangeTree, Contents, Counts, FileChange, FileDiff, Folder, Group, GroupCount,
    Hunk, Kind, Limits, Line, LineKind, LineNow, Mark, ModeChange, Origin, Placed, Remark,
    RemarkState, Rest, Said, Side, Span, Status, folders,
};

pub use volee_core::parts::{Link, LinkChange, Part, PartKind, Parts};

use crate::methods::Method;

/// Parameters of [`Tree`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The commit that was read last: only what changed after it is given.
    /// Absent, the whole branch against its base.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// The commit to read the change at, when the caller already read the
    /// tip; absent, the tip of the branch now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Do not count the lines of each file: the tree of a large change
    /// then comes about ten times sooner, and says it is not counted. The
    /// counts are asked again, without this.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncounted: bool,
}

/// Parameters of [`File`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The path of the file, as the tree gives it.
    pub path: String,
    /// The commit the diff starts from, as the tree gave it: the same two
    /// commits give the same lines, whatever the agent commits meanwhile.
    /// Absent, the merge base with the base branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The commit the diff ends at, as the tree gave it. Absent, the tip of
    /// the branch now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The first line to send, counted over the lines of every hunk: the
    /// `offset` of the [`Rest`] of the part before. 0 for the start.
    #[serde(default)]
    pub offset: u32,
    /// How many lines to send at most; absent, the daemon's own limit
    /// ([`Limits::lines_per_file`]). 0 asks for all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<u32>,
    /// Lines shown around each change; absent, git's own (3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<u32>,
}

/// The tree of the change of an agent's branch: every file, in reading
/// order, with its group and its counts. One reading of git.
#[derive(Debug, Clone, Copy)]
pub struct Tree;

impl Method for Tree {
    const NAME: &'static str = "change.tree";
    type Params = TreeParams;
    type Output = ChangeTree;
}

/// The diff of one file of that change, line by line, cut at a named limit
/// with what to ask for the rest.
#[derive(Debug, Clone, Copy)]
pub struct File;

impl Method for File {
    const NAME: &'static str = "change.file";
    type Params = FileParams;
    type Output = FileDiff;
}

/// How the note of a tree starts when the marks of its branch could not be
/// read: an interface drops that note once a mark was kept, since the file
/// was then moved out of the way.
pub const MARKS_NOT_READ: &str = "marks not read: ";

/// Parameters of [`MarkRead`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The path of the file, as the tree gives it.
    pub path: String,
    /// The two contents that were read, as the tree gives them: the mark
    /// holds while the file still has both.
    #[serde(default)]
    pub contents: Contents,
    /// Mark it read; `false` takes the mark away.
    pub read: bool,
}

/// What came of [`MarkRead`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marked {
    /// The mark was kept, or taken away, as asked.
    pub ok: bool,
    /// How many files of the change are read now, among those that are not
    /// folded: what [`Counts::read`] of its tree says.
    #[serde(default)]
    pub read: u32,
    /// What the person should know: why it was refused, or where a file of
    /// marks that could not be read was moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Marks a file of the change read, or takes that mark away (ADR 0086,
/// point 4). Only the person: it is their reading. The marks are kept by
/// repository and branch, on this machine, outside the database.
#[derive(Debug, Clone, Copy)]
pub struct MarkRead;

impl Method for MarkRead {
    const NAME: &'static str = "change.mark";
    type Params = MarkParams;
    type Output = Marked;
}

/// Parameters of [`TouchedParts`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartsParams {
    /// The session id of the agent whose work is read.
    pub session_id: String,
    /// The commit the change starts from, as the tree gave it. Absent, the
    /// merge base with the base branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The commit the change ends at, as the tree gave it. Absent, the tip
    /// of the branch now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// The parts of the repository a change touches, the links they declare and
/// the links the change adds or removes: facts from git and the manifests,
/// for a drawing (ADR 0086, point 9).
#[derive(Debug, Clone, Copy)]
pub struct TouchedParts;

impl Method for TouchedParts {
    const NAME: &'static str = "change.parts";
    type Params = PartsParams;
    type Output = Parts;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_from_an_older_client_are_read() {
        let tree: TreeParams = serde_json::from_str(r#"{"session_id":"s"}"#).unwrap();
        assert_eq!(tree.since, None);
        let file: FileParams =
            serde_json::from_str(r#"{"session_id":"s","path":"a.rs","later":true}"#).unwrap();
        assert_eq!((file.offset, file.lines), (0, None));
        assert_eq!(
            serde_json::to_string(&file).unwrap(),
            r#"{"session_id":"s","path":"a.rs","offset":0}"#
        );
    }

    #[test]
    fn the_methods_have_names_of_their_own() {
        assert_eq!(Tree::NAME, "change.tree");
        assert_eq!(MarkRead::NAME, "change.mark");
        assert_eq!(File::NAME, "change.file");
        assert_eq!(TouchedParts::NAME, "change.parts");
    }
}
