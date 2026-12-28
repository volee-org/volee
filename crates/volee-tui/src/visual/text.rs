//! The rows a selection moves in, and the characters of each.

use std::borrow::Cow;
use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::Place;
use crate::markdown::{self, Page};
use crate::select::map::{self, Joint};

/// Rows as they are shown. Text that volee laid out keeps its source, so that
/// what is copied is what was written.
#[derive(Clone, Debug, Default)]
pub(crate) struct Text {
    pub(super) sources: Vec<Source>,
    rows: Vec<Row>,
}

/// A text in Markdown, and the page it was laid out in.
#[derive(Clone, Debug)]
pub(super) struct Source {
    pub(super) text: String,
    pub(super) page: Page,
    /// Where its first row is among all.
    pub(super) first: usize,
}

#[derive(Clone, Debug)]
struct Row {
    words: Words,
    joint: Option<Joint>,
}

#[derive(Clone, Debug)]
enum Words {
    /// As it is on screen: all there is to know.
    Plain(String),
    /// The row of a page: the source, then the row in it.
    Page(usize, usize),
}

/// One character of a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Character<'a> {
    pub(super) text: Cow<'a, str>,
    /// Its first column in the row, and how many it takes.
    pub(super) column: usize,
    pub(super) wide: usize,
    /// The bytes of the source it stands for: none for what the source does
    /// not say, or when there is no source.
    pub(super) at: Range<usize>,
}

/// What can be selected in a row: neither the bar of a quote or of a block of
/// code, nor the margin before the words.
#[derive(Clone, Debug, Default)]
pub(super) struct Line<'a> {
    pub(super) characters: Vec<Character<'a>>,
    /// The column of its first character, or where it would be.
    start: usize,
    /// The first character after the bar of a block of code, in one.
    pub(super) code: Option<usize>,
}

impl Text {
    /// Adds a row as it is on screen, and how it goes on under itself.
    pub(crate) fn plain(&mut self, text: &str, joint: Option<Joint>) {
        // The blanks at the end say nothing, unless the line goes through them.
        let text = if joint == Some(Joint::Exact) {
            text
        } else {
            text.trim_end()
        };
        self.rows.push(Row {
            words: Words::Plain(text.to_owned()),
            joint,
        });
    }

    /// Adds the rows of `page`, which is `text` laid out.
    pub(crate) fn page(&mut self, text: &str, page: Page) {
        let source = self.sources.len();
        let first = self.rows.len();
        self.rows
            .extend(page.rows.iter().enumerate().map(|(index, row)| Row {
                words: Words::Page(source, index),
                joint: row.joint.map(|joint| {
                    if joint == map::CUT {
                        Joint::Cut
                    } else {
                        Joint::Space
                    }
                }),
            }));
        self.sources.push(Source {
            text: text.to_owned(),
            page,
            first,
        });
    }

    pub(crate) fn len(&self) -> usize {
        self.rows.len()
    }

    /// How `row` goes on under itself.
    pub(super) fn joint(&self, row: usize) -> Option<Joint> {
        self.rows.get(row).and_then(|row| row.joint)
    }

    /// Whether a word may go on from `row` to the next one.
    pub(super) fn glued(&self, row: usize) -> bool {
        matches!(self.joint(row), Some(Joint::Cut | Joint::Exact))
    }

    /// The source `row` comes from.
    pub(super) fn source(&self, row: usize) -> Option<usize> {
        match self.rows.get(row)?.words {
            Words::Plain(_) => None,
            Words::Page(source, _) => Some(source),
        }
    }

    /// The last place of `row`.
    pub(super) fn end_of(&self, row: usize) -> Place {
        Place {
            row,
            at: self.characters(row).saturating_sub(1),
        }
    }

    /// How many characters `row` has.
    pub(super) fn characters(&self, row: usize) -> usize {
        match self.rows.get(row).map(|row| &row.words) {
            Some(Words::Plain(text)) if printable(text) => text.len(),
            _ => self.line(row).characters.len(),
        }
    }

    pub(super) fn line(&self, row: usize) -> Line<'_> {
        let mut line = Builder::default();
        match self.rows.get(row).map(|row| &row.words) {
            None => {}
            Some(Words::Plain(text)) => line.words(text, |_| 0..0),
            Some(Words::Page(source, row)) => {
                let source = &self.sources[*source];
                for piece in &source.page.rows[*row].pieces {
                    line.piece(piece, &source.text);
                }
            }
        }
        line.done()
    }
}

/// Whether every byte of `text` is one character of one column.
fn printable(text: &str) -> bool {
    text.bytes().all(|byte| (b' '..=b'~').contains(&byte))
}

impl Line<'_> {
    pub(super) fn last_place(&self) -> usize {
        self.characters.len().saturating_sub(1)
    }

    /// The columns of the character `at`; one column in an empty row.
    pub(super) fn columns(&self, at: usize) -> Range<usize> {
        self.characters
            .get(at)
            .map_or(self.start..self.start + 1, |c| c.column..c.column + c.wide)
    }

    /// The character over `column`, or the last one before it.
    pub(super) fn under(&self, column: usize) -> usize {
        self.characters
            .partition_point(|c| c.column <= column)
            .saturating_sub(1)
    }
}

#[derive(Default)]
struct Builder<'a> {
    line: Line<'a>,
    column: usize,
    /// An accent with no letter before it in the row: it goes with the next.
    before: String,
}

impl<'a> Builder<'a> {
    fn piece(&mut self, piece: &'a markdown::Piece, source: &str) {
        let text = piece.text.as_str();
        if piece.at.is_empty() {
            let margin =
                self.line.characters.is_empty() && text.chars().all(|c| matches!(c, ' ' | '▎'));
            let bar = text.starts_with('│');
            if margin || bar {
                self.column += text.width();
                if bar {
                    self.line.code = Some(self.line.characters.len());
                }
            } else {
                self.words(text, |_| 0..0);
            }
            return;
        }
        let written = source.get(piece.at.clone()).unwrap_or_default();
        if written == text {
            let start = piece.at.start;
            self.words(text, |at| start + at.start..start + at.end);
        } else if written.chars().nth(1).is_none() {
            // A tab, or something that hides: one character, however it shows.
            self.one(Cow::Borrowed(text), text.width(), piece.at.clone());
        } else {
            self.words(text, |_| piece.at.clone());
        }
    }

    fn words(&mut self, text: &'a str, at: impl Fn(Range<usize>) -> Range<usize>) {
        if printable(text) && self.before.is_empty() {
            for from in 0..text.len() {
                self.one(Cow::Borrowed(&text[from..=from]), 1, at(from..from + 1));
            }
            return;
        }
        for (from, own) in text.grapheme_indices(true) {
            self.one(Cow::Borrowed(own), own.width(), at(from..from + own.len()));
        }
    }

    fn one(&mut self, text: Cow<'a, str>, wide: usize, at: Range<usize>) {
        if wide == 0 {
            // It takes no column: it is a part of what is beside it.
            match self.line.characters.last_mut() {
                Some(last) => last.text.to_mut().push_str(&text),
                None => self.before.push_str(&text),
            }
            return;
        }
        let text = if self.before.is_empty() {
            text
        } else {
            Cow::Owned(std::mem::take(&mut self.before) + &text)
        };
        self.line.characters.push(Character {
            text,
            column: self.column,
            wide,
            at,
        });
        self.column += wide;
    }

    fn done(mut self) -> Line<'a> {
        self.line.start = self
            .line
            .characters
            .first()
            .map_or(self.column, |first| first.column);
        self.line
    }
}
