//! Where the keys of Vim take the cursor.

use super::{End, Place, Text, Visual};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    Left,
    Down,
    Up,
    Right,
    /// `w`, `b` and `e`.
    NextWord,
    WordBefore,
    EndOfWord,
    /// `0` and `$`.
    StartOfRow,
    EndOfRow,
    /// `{` and `}`.
    BlockBefore,
    NextBlock,
    /// `g` and `G`: the first and the last character of all.
    Top,
    Bottom,
    /// `ctrl+u` and `ctrl+d`.
    HalfUp,
    HalfDown,
}

impl Move {
    /// The move of a key, `ctrl` held or not.
    pub(crate) fn of(key: char, ctrl: bool) -> Option<Self> {
        Some(match (key, ctrl) {
            ('u', true) => Self::HalfUp,
            ('d', true) => Self::HalfDown,
            (_, true) => return None,
            ('h', _) => Self::Left,
            ('j', _) => Self::Down,
            ('k', _) => Self::Up,
            ('l', _) => Self::Right,
            ('w', _) => Self::NextWord,
            ('b', _) => Self::WordBefore,
            ('e', _) => Self::EndOfWord,
            ('0', _) => Self::StartOfRow,
            ('$', _) => Self::EndOfRow,
            ('{', _) => Self::BlockBefore,
            ('}', _) => Self::NextBlock,
            ('g', _) => Self::Top,
            ('G', _) => Self::Bottom,
            _ => return None,
        })
    }
}

impl Visual {
    /// Moves the cursor, in a view of `height` rows. `false` when it is where
    /// it was: there is no further.
    pub(crate) fn go(&mut self, to: Move, height: usize) -> bool {
        let from = self.cursor.place;
        let half = (height / 2).max(1);
        let row = from.row;
        match to {
            Move::Down => self.rows_to(row.saturating_add(1)),
            Move::Up => self.rows_to(row.saturating_sub(1)),
            Move::HalfDown => self.rows_to(row.saturating_add(half)),
            Move::HalfUp => self.rows_to(row.saturating_sub(half)),
            Move::EndOfRow => {
                self.cursor = End {
                    place: self.text.end_of(row),
                    // As in Vim: the end of every row it then goes to.
                    column: Some(usize::MAX),
                };
            }
            _ => {
                let place = self.place(to);
                self.put(place);
            }
        }
        self.cursor.place != from
    }

    pub(super) fn put(&mut self, place: Place) {
        self.cursor = End {
            place,
            column: None,
        };
    }

    fn rows_to(&mut self, row: usize) {
        let from = self.cursor.place;
        let column = self
            .cursor
            .column
            .unwrap_or_else(|| self.text.line(from.row).columns(from.at).start);
        let row = row.clamp(self.first, self.last);
        let at = self.text.line(row).under(column);
        self.cursor = End {
            place: Place { row, at },
            column: Some(column),
        };
    }

    /// Where a move that keeps no column ends.
    fn place(&self, to: Move) -> Place {
        let Place { row, at } = self.cursor.place;
        let mut walk = Walk::new(self);
        match to {
            Move::Left => Place {
                row,
                at: at.saturating_sub(1),
            },
            Move::Right => Place {
                row,
                at: (at + 1).min(self.text.end_of(row).at),
            },
            Move::NextWord => {
                walk.next_word();
                walk.place
            }
            Move::WordBefore => {
                walk.word_before();
                walk.place
            }
            Move::EndOfWord => {
                walk.end_of_word();
                walk.place
            }
            Move::BlockBefore => self.block(row, false),
            Move::NextBlock => self.block(row, true),
            Move::Top => Place {
                row: self.first,
                at: 0,
            },
            Move::Bottom => self.text.end_of(self.last),
            Move::StartOfRow
            | Move::EndOfRow
            | Move::Down
            | Move::Up
            | Move::HalfDown
            | Move::HalfUp => Place { row, at: 0 },
        }
    }

    /// The next empty row after some that are not, or the end of all.
    fn block(&self, mut row: usize, down: bool) -> Place {
        let empty = |row| self.text.characters(row) == 0;
        let mut words = !empty(row);
        loop {
            if down && row >= self.last {
                return self.text.end_of(self.last);
            }
            if !down && row <= self.first {
                return Place {
                    row: self.first,
                    at: 0,
                };
            }
            row = if down { row + 1 } else { row - 1 };
            if !empty(row) {
                words = true;
            } else if words {
                return Place { row, at: 0 };
            }
        }
    }
}

/// What a character is to `w`, `b` and `e`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Blank,
    Word,
    Sign,
    /// A row with nothing on it: a word of its own.
    Empty,
}

/// Goes from one character to the next, over the rows.
struct Walk<'a> {
    text: &'a Text,
    first: usize,
    last: usize,
    place: Place,
    /// Of the row it is in.
    classes: Vec<Class>,
}

impl<'a> Walk<'a> {
    fn new(visual: &'a Visual) -> Self {
        let place = visual.cursor.place;
        Self {
            text: &visual.text,
            first: visual.first,
            last: visual.last,
            place,
            classes: classes(&visual.text, place.row),
        }
    }

    fn here(&self) -> Class {
        self.classes[self.place.at]
    }

    /// One character on: whether a word ends between the two, whatever they
    /// are. `None` at the end of all.
    fn forward(&mut self) -> Option<bool> {
        if self.place.at + 1 < self.classes.len() {
            self.place.at += 1;
            return Some(false);
        }
        let row = self.place.row;
        if row >= self.last {
            return None;
        }
        self.classes = classes(self.text, row + 1);
        self.place = Place {
            row: row + 1,
            at: 0,
        };
        Some(!self.text.glued(row))
    }

    fn back(&mut self) -> Option<bool> {
        if self.place.at > 0 {
            self.place.at -= 1;
            return Some(false);
        }
        let row = self.place.row.checked_sub(1)?;
        if row < self.first {
            return None;
        }
        self.classes = classes(self.text, row);
        self.place = Place {
            row,
            at: self.classes.len() - 1,
        };
        Some(!self.text.glued(row))
    }

    fn next_word(&mut self) {
        let mut word = self.here();
        while let Some(ends) = self.forward() {
            let here = self.here();
            let new = ends || here != word;
            if here == Class::Empty || new && here != Class::Blank {
                break;
            }
            word = here;
        }
    }

    fn end_of_word(&mut self) {
        loop {
            if self.forward().is_none() {
                return;
            }
            if !matches!(self.here(), Class::Blank | Class::Empty) {
                break;
            }
        }
        self.while_same(Self::forward);
    }

    fn word_before(&mut self) {
        loop {
            if self.back().is_none() {
                return;
            }
            match self.here() {
                Class::Blank => {}
                Class::Empty => return,
                Class::Word | Class::Sign => break,
            }
        }
        self.while_same(Self::back);
    }

    /// Goes on to the last character of the word it is in.
    fn while_same(&mut self, step: fn(&mut Self) -> Option<bool>) {
        let word = self.here();
        loop {
            let before = self.place;
            match step(self) {
                Some(false) if self.here() == word => {}
                None => return,
                Some(_) => {
                    if before.row != self.place.row {
                        self.classes = classes(self.text, before.row);
                    }
                    self.place = before;
                    return;
                }
            }
        }
    }
}

/// One per place of `row`, so at least one.
fn classes(text: &Text, row: usize) -> Vec<Class> {
    let line = text.line(row);
    if line.characters.is_empty() {
        return vec![Class::Empty];
    }
    line.characters
        .iter()
        .map(|character| match character.text.chars().next() {
            Some(c) if c.is_alphanumeric() || c == '_' => Class::Word,
            Some(c) if !c.is_whitespace() => Class::Sign,
            _ => Class::Blank,
        })
        .collect()
}
