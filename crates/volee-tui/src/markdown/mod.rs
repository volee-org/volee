//! Text written in Markdown, as it is meant to be read: agents write their
//! messages, questions and results that way.
//!
//! - [`page`]: the whole text in rows, for a window or a panel.
//! - [`line`]: on one row, for a card or a list; [`plain`] is its words.
//! - [`Page::source`]: the text as it was written, for what is copied.
//!
//! No IO, and no doubt settled against the writer: a sign disappears only when
//! it has a partner and is where a sign goes. Everything else stays as it was
//! typed: `src/*.rs`, `snake_case`, `__init__`, a backquote alone. This is why
//! the parser is our own: `CommonMark` gives a meaning to every text, and takes
//! the stars out of `src/*.rs, lib/*.rs`.
//!
//! The text is data, from an agent: a character that would hide something or
//! speak to the terminal is written out, and a link always shows its address.

mod blocks;
mod clean;
mod copy;
mod inline;
mod layout;
#[cfg(test)]
mod tests;

use std::ops::Range;

use ratatui::style::{Modifier, Style};

use crate::theme::{self, fg, mix};

pub(crate) use copy::Mark;

/// Some words in one style, and the bytes of the source they come from: none
/// for what the text does not say, such as the bar of a quote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub(crate) text: String,
    pub(crate) style: Style,
    pub(crate) at: Range<usize>,
}

/// One row of the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) pieces: Vec<Piece>,
    /// How it goes on under itself, when it was cut to fit.
    pub(crate) joint: Option<char>,
}

impl Row {
    /// What to write, with the mark of no width that ends a row cut to fit.
    pub(crate) fn spans(&self) -> Vec<(String, Style)> {
        let mut spans: Vec<_> = self
            .pieces
            .iter()
            .map(|piece| (piece.text.clone(), piece.style))
            .collect();
        if let (Some(joint), Some((text, _))) = (self.joint, spans.last_mut()) {
            text.push(joint);
        }
        spans
    }
}

/// A text laid out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Page {
    pub(crate) rows: Vec<Row>,
    marks: Vec<Mark>,
}

/// `text` in rows of at most `width` columns, plain words in `base`.
pub(crate) fn page(text: &str, width: usize, base: Style) -> Page {
    layout::page(text, width.max(1), base)
}

/// `text` on one row of at most `width` columns, cut with `…` between two
/// words. Only what fits is read.
pub(crate) fn line(text: &str, width: usize, base: Style) -> Vec<(String, Style)> {
    layout::line(text, width, base)
}

/// The words of `text` on one row, without the signs.
pub(crate) fn plain(text: &str) -> String {
    line(text, usize::MAX, Style::new())
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

/// What the signs around some words say of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Look(u8);

impl Look {
    const PLAIN: Self = Self(0);
    const BOLD: Self = Self(1);
    const ITALIC: Self = Self(1 << 1);
    const STRUCK: Self = Self(1 << 2);
    const CODE: Self = Self(1 << 3);
    /// The words of a link, or a bare address.
    const LINK: Self = Self(1 << 4);
    /// What stands beside the words: an address, a bullet, a frame.
    const ASIDE: Self = Self(1 << 5);
    const TITLE: Self = Self(1 << 6);
    /// A block of code has no ground of its own: its bar says it.
    const BLOCK: Self = Self(1 << 7);

    fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    fn style(self, base: Style) -> Style {
        let own = base.fg.unwrap_or_else(|| theme::TEXT.into());
        let mut style = base;
        if self.has(Self::TITLE) {
            style = style.patch(fg(theme::MAUVE)).add_modifier(Modifier::BOLD);
        }
        if self.has(Self::LINK) {
            style = style.fg(mix(own, theme::BLUE, 0.7));
        }
        // Not every terminal draws the line through struck words.
        if self.has(Self::ASIDE) || self.has(Self::STRUCK) {
            style = style.fg(mix(own, theme::BASE, 0.3));
        }
        if self.has(Self::CODE) {
            // Half the color around it: code in a dim line stays dim.
            style = style.fg(mix(own, theme::PEACH, 0.5));
            if !self.has(Self::BLOCK) {
                style = style.bg(mix(theme::BASE, theme::TEXT, 0.1));
            }
        }
        for (look, modifier) in [
            (Self::BOLD, Modifier::BOLD),
            (Self::ITALIC, Modifier::ITALIC),
            (Self::STRUCK, Modifier::CROSSED_OUT),
        ] {
            if self.has(look) {
                style = style.add_modifier(modifier);
            }
        }
        style
    }
}

/// Some words before they have a place: `text` is what is shown of the bytes
/// `at`. When both have the same length, they are the same text.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Say {
    text: String,
    at: Range<usize>,
    look: Look,
}

impl Say {
    /// Something the text does not say.
    fn aside(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            at: 0..0,
            look: Look::ASIDE,
        }
    }
}
