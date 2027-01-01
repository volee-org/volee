//! The tree of a change, as the lines of a column: the groups in reading
//! order with their folders and files, the generated and lock files folded
//! under one title, or every file by its path when the plain tree is asked.
//!
//! Nothing here reads git: the daemon gave the files, their group and their
//! counts (`change.tree`), and this only lays them out.

use std::collections::BTreeSet;

use volee_proto::change::{ChangeTree, FileChange, Group};

use crate::draw::Counts;

/// Where the cursor of the tree stops.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// A file, by its place among the files the daemon gave.
    File(usize),
    /// A folder whose files are hidden, by its key.
    Folder(String),
}

/// One line of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    /// The room between two groups.
    Blank,
    /// The title of a group, and what is said after it.
    Title { title: String, count: String },
    /// A folder, with what is under it.
    Folder {
        key: String,
        path: String,
        folded: bool,
        files: u32,
        added: u32,
        removed: u32,
    },
    /// A file. `whole`: its whole path is written, no folder is above it.
    File { at: usize, whole: bool },
}

impl Row {
    /// Where the cursor stops on this line, when it does.
    pub(crate) fn stop(&self) -> Option<Stop> {
        match self {
            Self::File { at, .. } => Some(Stop::File(*at)),
            Self::Folder {
                key, folded: true, ..
            } => Some(Stop::Folder(key.clone())),
            _ => None,
        }
    }
}

/// Which folders hide their files: all of them or none, as the daemon said,
/// but those the person turned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Folds {
    /// Every folder starts folded: the change has many files.
    pub(crate) all: bool,
    turned: BTreeSet<String>,
}

impl Folds {
    pub(crate) fn folded(&self, key: &str) -> bool {
        self.all != self.turned.contains(key)
    }

    /// Folds what was open, opens what was folded.
    pub(crate) fn turn(&mut self, key: &str) {
        if !self.turned.remove(key) {
            self.turned.insert(key.to_owned());
        }
    }
}

/// The key of a folder: the same path under two titles is two folders.
fn key(under: &str, folder: &str) -> String {
    format!("{under}\u{1f}{folder}")
}

/// The key of the folder `file` is shown under, in this tree.
pub(crate) fn folder_of(file: &FileChange, plain: bool) -> Option<String> {
    if file.folder().is_empty() || (!plain && file.group.folded()) {
        return None;
    }
    let under = if plain { "" } else { file.group.title() };
    Some(key(under, file.folder()))
}

/// The files of `of`, which follow each other by path, under their folders.
fn folders(rows: &mut Vec<Row>, tree: &ChangeTree, of: &[usize], under: &str, folds: &Folds) {
    let mut from = 0;
    while from < of.len() {
        let folder = tree.files[of[from]].folder();
        let same = |at: &usize| tree.files[*at].folder() == folder;
        let to = from + of[from..].iter().take_while(|at| same(at)).count();
        let inside = &of[from..to];
        from = to;
        if folder.is_empty() {
            let files = inside.iter().map(|at| Row::File {
                at: *at,
                whole: false,
            });
            rows.extend(files);
            continue;
        }
        let key = key(under, folder);
        let shut = folds.folded(&key);
        let sum = |count: fn(&FileChange) -> Option<u32>| {
            let all = inside.iter().map(|at| count(&tree.files[*at]).unwrap_or(0));
            all.fold(0_u32, u32::saturating_add)
        };
        rows.push(Row::Folder {
            key,
            path: folder.to_owned(),
            folded: shut,
            files: u32::try_from(inside.len()).unwrap_or(u32::MAX),
            added: sum(|file| file.added),
            removed: sum(|file| file.removed),
        });
        if !shut {
            let files = inside.iter().map(|at| Row::File {
                at: *at,
                whole: false,
            });
            rows.extend(files);
        }
    }
}

/// Every group a file can be in, in reading order, the unknown one last
/// among those that are read.
fn groups() -> impl Iterator<Item = Group> {
    let read = Group::ALL.into_iter().filter(|group| !group.folded());
    let folded = Group::ALL.into_iter().filter(|group| group.folded());
    read.chain([Group::Unknown]).chain(folded)
}

/// The files of `tree` by their path.
fn by_path(tree: &ChangeTree) -> Vec<usize> {
    let mut order: Vec<usize> = (0..tree.files.len()).collect();
    order.sort_by(|a, b| tree.files[*a].path.cmp(&tree.files[*b].path));
    order
}

/// The lines of the tree: in reading order, or every file by its path when
/// `plain`.
pub(crate) fn rows(tree: &ChangeTree, plain: bool, folds: &Folds) -> Vec<Row> {
    let mut rows = Vec::new();
    if plain {
        folders(&mut rows, tree, &by_path(tree), "", folds);
        return rows;
    }
    let mut folded: Vec<usize> = Vec::new();
    let mut kinds: Vec<&str> = Vec::new();
    for group in groups() {
        let of: Vec<usize> = (0..tree.files.len())
            .filter(|at| tree.files[*at].group == group)
            .collect();
        if of.is_empty() {
            continue;
        }
        if group.folded() {
            kinds.push(match group {
                Group::Lock => "lock",
                _ => "generated",
            });
            folded.extend(of);
            continue;
        }
        if !rows.is_empty() {
            rows.push(Row::Blank);
        }
        rows.push(Row::Title {
            title: group.title().to_uppercase(),
            count: of.len().to_string(),
        });
        folders(&mut rows, tree, &of, group.title(), folds);
    }
    if !folded.is_empty() {
        if !rows.is_empty() {
            rows.push(Row::Blank);
        }
        rows.push(Row::Title {
            title: "FOLDED".to_owned(),
            count: format!("{} · {}", folded.len(), kinds.join(", ")),
        });
        rows.extend(folded.into_iter().map(|at| Row::File { at, whole: true }));
    }
    rows
}

/// The files that are read, in the order of the tree: what `tab` walks
/// through. The folded ones are reached from the tree.
pub(crate) fn reading(tree: &ChangeTree, plain: bool) -> Vec<usize> {
    let read = |at: &usize| !tree.files[*at].group.folded();
    if plain {
        return by_path(tree).into_iter().filter(read).collect();
    }
    let in_order = groups()
        .flat_map(|group| (0..tree.files.len()).filter(move |at| tree.files[*at].group == group));
    in_order.filter(read).collect()
}

/// How a file is named on its line: its name, or its whole path, and where
/// it came from when it moved.
pub(crate) fn name(file: &FileChange, whole: bool) -> String {
    let now = if whole { &file.path } else { file.name() };
    let Some(old) = &file.old_path else {
        return now.to_owned();
    };
    let old_folder = old.rsplit_once('/').map_or("", |(folder, _)| folder);
    let was = if old_folder == file.folder() && !whole {
        old.rsplit_once('/').map_or(old.as_str(), |(_, name)| name)
    } else {
        old.as_str()
    };
    format!("{was} → {now}")
}

/// The lines added and removed, as a tree writes them: `+12 −2`, `−57`,
/// `bin` for what git reads as binary, nothing when nobody counted.
pub(crate) fn counts(added: Option<u32>, removed: Option<u32>, binary: bool) -> (String, String) {
    if binary {
        return ("bin".to_owned(), String::new());
    }
    let plus = added.filter(|count| *count > 0);
    let minus = removed.filter(|count| *count > 0);
    let counts = Counts::new(plus.unwrap_or(0), minus.unwrap_or(0));
    (
        plus.map_or_else(String::new, |_| counts.plus()),
        minus.map_or_else(String::new, |_| counts.minus()),
    )
}
