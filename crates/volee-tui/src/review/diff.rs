//! The diff of one file, as the lines of a column: one column where removed
//! and added lines follow each other, or two where the old and the new face
//! each other.
//!
//! The daemon gave the hunks, the line each line faces and the words that
//! changed (`change.file`); this only lays them out, and counts the changes.

use volee_proto::change::{FileDiff, Hunk, Line, LineKind};

/// A line of the diff, by its hunk and its place in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct At {
    pub(crate) hunk: usize,
    pub(crate) line: usize,
}

/// One line of the column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    /// The first line of a hunk: where it is in both files.
    Hunk(usize),
    /// One line of the diff, in one column.
    Line { at: At, change: Option<usize> },
    /// The old line and the new one, facing each other.
    Pair {
        old: Option<At>,
        new: Option<At>,
        change: Option<usize>,
    },
    /// Why there are no lines, or not all of them, in volee's words.
    Note(String),
    /// The diff was cut here: how many lines are left to load.
    Rest(u32),
}

impl Row {
    /// The line of the diff this row shows: the old one when it shows two,
    /// which comes first in one column.
    pub(crate) fn at(&self) -> Option<At> {
        match self {
            Self::Line { at, .. } => Some(*at),
            Self::Pair { old, new, .. } => old.or(*new),
            _ => None,
        }
    }

    /// Whether it shows the line `at`.
    fn shows(&self, at: At) -> bool {
        match self {
            Self::Line { at: own, .. } => *own == at,
            Self::Pair { old, new, .. } => *old == Some(at) || *new == Some(at),
            _ => false,
        }
    }
}

/// The rows of a diff, and where each of its changes starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rows {
    pub(crate) rows: Vec<Row>,
    /// The first row of each change. A change is a run of lines added or
    /// removed with nothing unchanged between them.
    pub(crate) changes: Vec<usize>,
}

impl Rows {
    /// The row that shows the line `at`.
    pub(crate) fn find(&self, at: At) -> Option<usize> {
        self.rows.iter().position(|row| row.shows(at))
    }

    /// The change the row `at` is in or after, counted from 1; 0 above the
    /// first one.
    pub(crate) fn change_at(&self, at: usize) -> usize {
        self.changes.iter().filter(|start| **start <= at).count()
    }
}

/// What a hunk says of itself, as git writes it.
pub(crate) fn heading(hunk: &Hunk) -> String {
    let section = hunk.section.as_deref().unwrap_or_default();
    let space = if section.is_empty() { "" } else { " " };
    format!(
        "@@ -{},{} +{},{} @@{space}{section}",
        hunk.old_start, hunk.old_lines, hunk.new_start, hunk.new_lines
    )
}

/// The rows every diff starts and ends with.
fn around(diff: &FileDiff, mut rows: Rows) -> Rows {
    let mut all: Vec<Row> = diff.notes.iter().cloned().map(Row::Note).collect();
    if diff.hunks.is_empty() && all.is_empty() {
        all.push(Row::Note("No line of this file changed.".to_owned()));
    }
    for start in &mut rows.changes {
        *start += all.len();
    }
    all.append(&mut rows.rows);
    if let Some(rest) = diff.rest {
        all.push(Row::Rest(rest.lines));
    }
    Rows {
        rows: all,
        changes: rows.changes,
    }
}

/// The diff in one column.
pub(crate) fn unified(diff: &FileDiff) -> Rows {
    let mut out = Rows::default();
    for (hunk, lines) in diff.hunks.iter().enumerate() {
        if !lines.continued {
            out.rows.push(Row::Hunk(hunk));
        }
        let mut inside = false;
        for (line, of) in lines.lines.iter().enumerate() {
            let changed = matches!(of.kind, LineKind::Added | LineKind::Removed);
            if changed && !inside {
                out.changes.push(out.rows.len());
            }
            inside = changed;
            out.rows.push(Row::Line {
                at: At { hunk, line },
                change: changed.then(|| out.changes.len() - 1),
            });
        }
    }
    around(diff, out)
}

/// The rows of one change, the old lines on the left and the new ones on the
/// right: a removed line faces the added line the daemon said it faces, and
/// one that faces nothing has an empty side.
fn facing(hunk: usize, lines: &[Line], from: usize, to: usize, change: usize) -> Vec<Row> {
    let at = |line: usize| At { hunk, line };
    let removed: Vec<usize> = (from..to)
        .filter(|line| lines[*line].kind == LineKind::Removed)
        .collect();
    let added: Vec<usize> = (from..to)
        .filter(|line| lines[*line].kind != LineKind::Removed)
        .collect();
    let change = Some(change);
    let compared = (from..to).any(|line| lines[line].facing.is_some());
    let mut rows = Vec::new();
    if !compared {
        // Nobody said which faces which: the first with the first.
        for place in 0..removed.len().max(added.len()) {
            rows.push(Row::Pair {
                old: removed.get(place).copied().map(at),
                new: added.get(place).copied().map(at),
                change,
            });
        }
        return rows;
    }
    let mut next = 0;
    for old in removed {
        let faced = lines[old].facing.and_then(|number| {
            (next..added.len()).find(|place| lines[added[*place]].new == Some(number))
        });
        let Some(faced) = faced else {
            rows.push(Row::Pair {
                old: Some(at(old)),
                new: None,
                change,
            });
            continue;
        };
        for alone in &added[next..faced] {
            rows.push(Row::Pair {
                old: None,
                new: Some(at(*alone)),
                change,
            });
        }
        rows.push(Row::Pair {
            old: Some(at(old)),
            new: Some(at(added[faced])),
            change,
        });
        next = faced + 1;
    }
    for alone in &added[next..] {
        rows.push(Row::Pair {
            old: None,
            new: Some(at(*alone)),
            change,
        });
    }
    rows
}

/// The diff in two columns: the old on the left, the new on the right.
pub(crate) fn side_by_side(diff: &FileDiff) -> Rows {
    let mut out = Rows::default();
    for (hunk, of) in diff.hunks.iter().enumerate() {
        if !of.continued {
            out.rows.push(Row::Hunk(hunk));
        }
        let lines = &of.lines;
        let changed = |line: usize| matches!(lines[line].kind, LineKind::Added | LineKind::Removed);
        let mut line = 0;
        while line < lines.len() {
            if !changed(line) {
                let both = Some(At { hunk, line });
                out.rows.push(Row::Pair {
                    old: both,
                    new: both,
                    change: None,
                });
                line += 1;
                continue;
            }
            let to = (line..lines.len())
                .find(|at| !changed(*at))
                .unwrap_or(lines.len());
            out.changes.push(out.rows.len());
            let change = out.changes.len() - 1;
            out.rows.extend(facing(hunk, lines, line, to, change));
            line = to;
        }
    }
    around(diff, out)
}

/// Joins the part of a diff that was asked after its first lines.
pub(crate) fn join(diff: &mut FileDiff, more: FileDiff) {
    for hunk in more.hunks {
        match diff.hunks.last_mut() {
            Some(last) if hunk.continued => last.lines.extend(hunk.lines),
            _ => diff.hunks.push(hunk),
        }
    }
    diff.rest = more.rest;
    for note in more.notes {
        if !diff.notes.contains(&note) {
            diff.notes.push(note);
        }
    }
}

/// How many digits the numbers of its lines take, three at least.
pub(crate) fn digits(diff: &FileDiff) -> usize {
    let last = |hunk: &Hunk| {
        let old = hunk.old_start.saturating_add(hunk.old_lines);
        old.max(hunk.new_start.saturating_add(hunk.new_lines))
    };
    let most = diff.hunks.iter().map(last).max().unwrap_or(0);
    most.to_string().len().max(3)
}

/// How many columns a tab goes to.
const TAB: usize = 4;

/// Whether the byte `at` of a line is in a word that changed.
pub(crate) fn changed_at(line: &Line, at: u32) -> bool {
    line.changed
        .iter()
        .any(|span| span.start <= at && at < span.end)
}

/// The text of a line cut wherever `mark` changes, which says something of
/// each byte (whether it is in a word that changed, what kind of code it is):
/// each piece with what it says of it. Tabs become spaces up to the next stop,
/// and what a terminal would obey becomes a space.
pub(crate) fn pieces_by<T: PartialEq>(line: &Line, mark: impl Fn(u32) -> T) -> Vec<(String, T)> {
    let mut pieces: Vec<(String, T)> = Vec::new();
    let mut column = 0;
    for (byte, character) in line.text.char_indices() {
        let byte = u32::try_from(byte).unwrap_or(u32::MAX);
        let changed = mark(byte);
        if pieces.last().is_none_or(|(_, was)| *was != changed) {
            pieces.push((String::new(), changed));
        }
        let Some((piece, _)) = pieces.last_mut() else {
            continue;
        };
        if character == '\t' {
            let to = (column / TAB + 1) * TAB;
            piece.extend(std::iter::repeat_n(' ', to - column));
            column = to;
        } else if character.is_control() {
            piece.push(' ');
            column += 1;
        } else {
            piece.push(character);
            column += unicode_width::UnicodeWidthChar::width(character).unwrap_or(0);
        }
    }
    pieces
}

/// What is said after a line that is not whole.
pub(crate) fn after(line: &Line) -> Option<String> {
    match (line.clipped, line.no_newline) {
        (0, false) => None,
        (0, true) => Some("no end of line".to_owned()),
        (cut, _) => Some(format!("{cut} more bytes not shown")),
    }
}
