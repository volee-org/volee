//! Lines of text in several colours.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use unicode_width::UnicodeWidthStr;

use super::Click;
use crate::draw::put;
use crate::draw::windows::wrap;
use crate::theme::{self, fg, mix};

/// Some words, in one style.
pub(crate) type Span = (String, Style);

pub(crate) fn span(text: impl Into<String>, style: Style) -> Span {
    (text.into(), style)
}

/// How many columns `spans` take.
pub(crate) fn width(spans: &[Span]) -> usize {
    spans.iter().map(|(text, _)| text.width()).sum()
}

/// A line of a request, before it is known where it goes.
#[derive(Clone, Debug, Default)]
pub(crate) struct Line {
    /// How far it is from the left.
    pub(crate) indent: u16,
    pub(crate) spans: Vec<Span>,
    /// On the right edge.
    pub(crate) right: Vec<Span>,
    pub(crate) ground: Option<Color>,
    /// The line of a portrait that is on this one.
    pub(crate) face: Option<(crate::portrait::Crop, u16)>,
    pub(crate) click: Option<Click>,
    /// Which part of a request it is: all of them are read before an answer.
    pub(crate) part: Option<usize>,
    /// The answer it belongs to.
    pub(crate) choice: Option<usize>,
}

impl Line {
    pub(crate) fn of(spans: Vec<Span>) -> Self {
        Self {
            spans,
            ..Self::default()
        }
    }
}

/// Writes `spans` from `x`, up to `end`; returns where it stopped.
pub(crate) fn write(buffer: &mut Buffer, x: u16, y: u16, end: u16, spans: &[Span]) -> u16 {
    let mut x = x;
    for (text, style) in spans {
        if x >= end {
            break;
        }
        x = put(buffer, x, y, end - x, text, *style);
    }
    x
}

/// Writes `spans` so that they end at `end`; returns where they start.
pub(crate) fn write_right(buffer: &mut Buffer, end: u16, y: u16, spans: &[Span]) -> u16 {
    let columns = u16::try_from(width(spans)).unwrap_or(u16::MAX);
    let x = end.saturating_sub(columns);
    write(buffer, x, y, end, spans);
    x
}

/// Gives `area` a ground.
pub(crate) fn fill(buffer: &mut Buffer, area: Rect, ground: Color) {
    let area = area.intersection(buffer.area);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            buffer[(x, y)].set_bg(ground);
        }
    }
}

/// The ground of what is a little apart.
pub(crate) fn low_ground() -> Color {
    mix(theme::BASE, theme::TEXT, 0.06)
}

/// The ground of the line under the cursor.
pub(crate) fn high_ground() -> Color {
    mix(theme::BASE, theme::TEXT, 0.16)
}

/// What is between plain text and what is said aside.
pub(crate) fn soft() -> Style {
    fg(mix(theme::TEXT, theme::BASE, 0.25))
}

/// `text` in lines of at most `width` columns.
pub(crate) fn lines(text: &str, width: usize) -> Vec<String> {
    wrap(text, width.max(1))
}

/// `text` in at most `width` columns, cut at the end of a sentence or of a part
/// of one, else between two words, never inside a word when there is another.
pub(crate) fn cut(text: &str, width: usize) -> String {
    let text = text.replace('\n', " ");
    if text.width() <= width {
        return text;
    }
    if width < 4 {
        return "…".to_owned();
    }
    let mut end = 0;
    let mut used = 0;
    for (at, c) in text.char_indices() {
        used += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used > width - 1 {
            break;
        }
        end = at + c.len_utf8();
    }
    let head = &text[..end];
    let half = head.len() * 11 / 20;
    let part = [". ", ": ", "; ", ", ", " ("]
        .iter()
        .filter_map(|mark| head.rfind(mark))
        .filter(|at| *at > half)
        .max();
    let word = head.rfind(' ').filter(|at| *at > head.len() * 3 / 10);
    let kept = part.or(word).map_or(head, |at| &head[..at]);
    let kept = kept.trim_end_matches([' ', ':', ';', ',', '(', '.']);
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_cut_where_it_breathes() {
        assert_eq!(cut("Short", 10), "Short");
        assert_eq!(
            cut("The tests pass, the review found nothing else", 24),
            "The tests pass…"
        );
        assert_eq!(cut("Publish the version now", 14), "Publish the…");
        assert_eq!(cut("Antidisestablishment", 8), "Antidis…");
        for width in 0..40 {
            let cut = cut("Éééé, ça tient: où que ce soit (même là) 日本語", width);
            assert!(cut.width() <= width.max(1), "{width}: {cut}");
        }
    }
}
