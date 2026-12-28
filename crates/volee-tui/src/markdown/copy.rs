//! From what is on screen back to what was written.

use std::ops::Range;

use super::{Page, clean};

/// Something the signs make: the bytes of all of it, of its words, and of
/// each sign that is not on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mark {
    pub(super) outer: Range<usize>,
    pub(super) inner: Range<usize>,
    pub(super) signs: Vec<Range<usize>>,
}

impl Page {
    /// What `text`, laid out as this page, says from one byte to another: its
    /// source, with the signs of what is there whole. A command taken alone
    /// comes without its backquotes, and half a bold part without its stars.
    pub(crate) fn source(&self, text: &str, range: Range<usize>) -> String {
        let Range { mut start, mut end } = range;
        let mut marks: Vec<&Mark> = self
            .marks
            .iter()
            .filter(|mark| mark.outer.start < end && start < mark.outer.end)
            .collect();
        // The inner ones first: they may complete the one around them.
        marks.sort_by_key(|mark| mark.outer.len());
        let mut left_out: Vec<Range<usize>> = Vec::new();
        for mark in marks {
            let whole = start <= mark.inner.start && mark.inner.end <= end;
            let alone = mark.inner.start <= start && end <= mark.inner.end;
            if whole && !alone {
                start = start.min(mark.outer.start);
                end = end.max(mark.outer.end);
            } else {
                left_out.extend(mark.signs.iter().cloned());
            }
        }
        left_out.sort_by_key(|sign| sign.start);
        let mut out = String::new();
        let mut from = start;
        for sign in left_out {
            if sign.end <= from || sign.start >= end {
                continue;
            }
            out.push_str(text.get(from..sign.start.max(from)).unwrap_or_default());
            from = sign.end;
        }
        out.push_str(text.get(from..end.max(from)).unwrap_or_default());
        clean::safe(&out)
    }
}
