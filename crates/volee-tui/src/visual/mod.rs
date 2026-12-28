//! Text selected from the keyboard, with the keys of Vim (ADR 0073).
//!
//! No IO, no drawing and no clipboard: whoever shows a text gives its rows,
//! hands the keys over and draws what is lit.
//!
//! - [`Text`]: the rows, frozen, each with its source when volee has it.
//! - [`Visual`]: where the selection starts, where the cursor is, what is lit.
//! - `moves` and `find`: where a key takes the cursor.
//! - `copy`: from what is lit to what was written.
//!
//! A character is what a terminal shows as one: an accent goes with its letter,
//! a wide character or a tab counts once, and the cursor is never inside one.

mod copy;
mod find;
mod moves;
#[cfg(test)]
mod tests;
mod text;

use std::ops::Range;

pub(crate) use find::Found;
pub(crate) use moves::Move;
pub(crate) use text::Text;

/// A character of the text: its row, then its place in that row. An empty row
/// has one place, 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    pub(crate) row: usize,
    pub(crate) at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Characters,
    Lines,
}

/// One end of the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct End {
    place: Place,
    /// The column that going up and down comes back to, once it did.
    column: Option<usize>,
}

/// How much is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Count {
    pub(crate) lines: usize,
    pub(crate) characters: usize,
}

/// A selection being made.
#[derive(Clone, Debug)]
pub(crate) struct Visual {
    text: Text,
    /// The first and the last row the cursor may go to.
    first: usize,
    last: usize,
    kind: Kind,
    anchor: End,
    cursor: End,
    word: Option<String>,
}

impl Visual {
    /// Begins at the start of `row`, and never leaves the rows of `within`.
    /// `None` when there is no row to select.
    pub(crate) fn new(text: Text, within: Range<usize>, row: usize, kind: Kind) -> Option<Self> {
        let last = within.end.min(text.len()).checked_sub(1)?;
        let first = within.start;
        if first > last {
            return None;
        }
        let end = End {
            place: Place {
                row: row.clamp(first, last),
                at: 0,
            },
            column: None,
        };
        Some(Self {
            text,
            first,
            last,
            kind,
            anchor: end,
            cursor: end,
            word: None,
        })
    }

    pub(crate) fn text(&self) -> &Text {
        &self.text
    }

    pub(crate) fn kind(&self) -> Kind {
        self.kind
    }

    /// `v` and `V`: the other kind, or, when it is already this one, a
    /// selection that starts from the cursor.
    pub(crate) fn select(&mut self, kind: Kind) {
        if self.kind == kind {
            self.anchor = self.cursor;
        }
        self.kind = kind;
    }

    /// `o`: the cursor goes to the other end.
    pub(crate) fn swap(&mut self) {
        std::mem::swap(&mut self.anchor, &mut self.cursor);
    }

    pub(crate) fn cursor(&self) -> Place {
        self.cursor.place
    }

    /// The columns the cursor covers in its row, two for a wide character.
    pub(crate) fn cursor_columns(&self) -> Range<usize> {
        let line = self.text.line(self.cursor.place.row);
        line.columns(self.cursor.place.at)
    }

    /// The columns of `row` that are selected: one at least when the row is, an
    /// empty one included.
    pub(crate) fn lit(&self, row: usize) -> Option<Range<usize>> {
        let (from, to) = self.ends();
        if !(from.row..=to.row).contains(&row) {
            return None;
        }
        let line = self.text.line(row);
        let start = if row == from.row { from.at } else { 0 };
        let end = if row == to.row {
            to.at
        } else {
            line.last_place()
        };
        Some(line.columns(start).start..line.columns(end).end)
    }

    pub(crate) fn count(&self) -> Count {
        let (from, to) = self.ends();
        let characters = (from.row..=to.row)
            .map(|row| {
                let all = self.text.characters(row);
                let end = if row == to.row {
                    all.min(to.at + 1)
                } else {
                    all
                };
                end - if row == from.row { from.at } else { 0 }
            })
            .sum();
        Count {
            lines: to.row - from.row + 1,
            characters,
        }
    }

    /// The first and the last character selected.
    fn ends(&self) -> (Place, Place) {
        let (anchor, cursor) = (self.anchor.place, self.cursor.place);
        let (from, to) = (anchor.min(cursor), anchor.max(cursor));
        match self.kind {
            Kind::Characters => (from, to),
            Kind::Lines => (
                Place {
                    row: from.row,
                    at: 0,
                },
                self.text.end_of(to.row),
            ),
        }
    }
}
