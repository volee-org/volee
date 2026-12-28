//! From the parts of a text to rows of a width, or to one row.

use std::ops::Range;

use ratatui::style::Style;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::blocks::{Block, Blocks, Cells, Kind, Side};
use super::copy::Mark;
use super::{Look, Page, Piece, Row, Say, clean, inline};
use crate::select::map;

/// Under this many columns, a column of a table does not wrap: the table
/// folds instead, one line per cell.
const NARROWEST: usize = 12;
const BETWEEN: &str = " │ ";

pub(super) fn page(text: &str, width: usize, base: Style) -> Page {
    let mut out = Out {
        source: text,
        base,
        width,
        page: Page::default(),
    };
    for block in Blocks::new(text) {
        out.block(&block);
    }
    let blank = |row: &Row| row.pieces.is_empty();
    while out.page.rows.last().is_some_and(blank) {
        out.page.rows.pop();
    }
    out.page
}

/// What is written before the words of a block: on its first row, and on the
/// others.
struct Before {
    first: Vec<Say>,
    others: Vec<Say>,
}

impl Before {
    fn width(&self) -> usize {
        wide(&self.others).max(wide(&self.first))
    }

    /// The same with `more` after it on every row.
    fn with(&self, more: &Say) -> Self {
        let after = |says: &[Say]| says.iter().chain([more]).cloned().collect();
        Self {
            first: after(&self.first),
            others: after(&self.others),
        }
    }

    /// Once the first row is written.
    fn once_said(&mut self) {
        self.first.clone_from(&self.others);
    }
}

fn wide(says: &[Say]) -> usize {
    says.iter().map(|say| say.text.width()).sum()
}

fn blanks(count: usize) -> Say {
    Say::aside(" ".repeat(count))
}

fn all_as(says: &mut [Say], look: Look) {
    for say in says {
        say.look = say.look.and(look);
    }
}

struct Out<'a> {
    source: &'a str,
    base: Style,
    width: usize,
    page: Page,
}

impl Out<'_> {
    fn block(&mut self, block: &Block) {
        // However deep the text is, half of the room stays for its words.
        let bars = block.quotes.min(self.width / 4);
        let indent = block.indent.min((self.width / 2).saturating_sub(2 * bars));
        let mut others = vec![Say::aside("▎ "); bars];
        let mut first = others.clone();
        if let Some(marker) = &block.marker {
            first.push(blanks(indent.saturating_sub(marker.shown.width())));
            first.push(Say {
                text: marker.shown.clone(),
                at: marker.at.clone(),
                look: Look::ASIDE,
            });
        } else {
            first.push(blanks(indent));
        }
        others.push(blanks(indent));
        let mut before = Before { first, others };
        self.quote(block);
        match &block.kind {
            Kind::Blank => {
                if self.page.rows.is_empty() {
                    return;
                }
                let says = if bars > 0 { before.first } else { Vec::new() };
                self.row(says, None);
            }
            Kind::Text(lines) => {
                let words: Vec<_> = lines.iter().map(|(words, _)| words.clone()).collect();
                let said = inline::parse(self.source, &words, false, &mut self.page.marks);
                for (says, (_, lead)) in said.iter().zip(lines) {
                    let lead = (*lead).min(self.width / 2);
                    self.wrap(&before.with(&blanks(lead)), says);
                    before.once_said();
                }
            }
            Kind::Title { words, signs } => {
                self.page.marks.push(Mark {
                    outer: signs[0].start..signs[signs.len() - 1].end.max(words.end),
                    inner: words.clone(),
                    signs: signs.clone(),
                });
                let mut says = self.inline(words, false);
                all_as(&mut says, Look::TITLE);
                self.wrap(&before, &says);
            }
            Kind::Code { info, lines, signs } => self.code(before, info, lines, signs),
            Kind::Table { head, sides, rows } => self.table(before, head, sides, rows),
            Kind::Rule(at) => {
                let room = self.width.saturating_sub(before.width()).max(1);
                let mut says = before.first;
                says.push(Say {
                    text: "─".repeat(room),
                    at: at.clone(),
                    look: Look::ASIDE,
                });
                self.row(says, None);
            }
        }
    }

    /// Notes the signs of the quote around `block`.
    fn quote(&mut self, block: &Block) {
        let Some(first) = block.quote_signs.first() else {
            return;
        };
        let end = match &block.kind {
            Kind::Blank => first.end,
            Kind::Text(lines) => lines.last().map_or(first.end, |(words, _)| words.end),
            Kind::Title { words, signs } => {
                signs.last().map_or(words.end, |s| s.end.max(words.end))
            }
            Kind::Code { lines, signs, .. } => {
                let lines = lines.last().map_or(first.end, |line| line.end);
                signs.last().map_or(lines, |sign| sign.end.max(lines))
            }
            Kind::Table { head, rows, .. } => {
                let last = rows.last().unwrap_or(head).last();
                last.map_or(first.end, |cell| cell.end)
            }
            Kind::Rule(at) => at.end,
        };
        self.page.marks.push(Mark {
            outer: first.start..end,
            inner: first.end..end,
            signs: block.quote_signs.clone(),
        });
    }

    fn inline(&mut self, words: &Range<usize>, cell: bool) -> Vec<Say> {
        let words = std::slice::from_ref(words);
        inline::parse(self.source, words, cell, &mut self.page.marks)
            .pop()
            .unwrap_or_default()
    }

    fn code(
        &mut self,
        mut before: Before,
        info: &Range<usize>,
        lines: &[Range<usize>],
        signs: &[Range<usize>],
    ) {
        if !info.is_empty() {
            let mut says = as_it_is(self.source, info);
            all_as(&mut says, Look::ASIDE);
            self.wrap(&before, &says);
            before.once_said();
        } else if lines.is_empty() {
            // Nothing in it: the item it is alone in still has its marker.
            self.row(before.first.clone(), None);
        }
        let narrow = self.width < before.width() + 4;
        let bar = Say::aside(if narrow { "" } else { "│ " });
        for line in lines {
            let mut says = as_it_is(self.source, line);
            all_as(&mut says, Look::CODE.and(Look::BLOCK));
            let mut place = before.with(&bar);
            // What is cut goes on under its own first word.
            let words = &self.source[line.clone()];
            let far = words.len() - words.trim_start_matches(' ').len();
            place.others.push(blanks(far.min(self.width / 3)));
            self.wrap(&place, &says);
            before.once_said();
        }
        let (Some(first), Some(last)) = (signs.first(), signs.last()) else {
            return;
        };
        let inner = lines.first().map_or(first.end..first.end, |line| {
            let start = if info.is_empty() {
                line.start
            } else {
                info.start
            };
            start..lines[lines.len() - 1].end
        });
        self.page.marks.push(Mark {
            outer: first.start..last.end.max(inner.end),
            inner,
            signs: signs.to_vec(),
        });
    }

    fn table(&mut self, before: Before, head: &Cells, sides: &[Side], rows: &[Cells]) {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0).max(head.len());
        let mut said: Vec<Vec<Vec<Say>>> = Vec::with_capacity(rows.len() + 1);
        for (index, cells) in std::iter::once(head).chain(rows).enumerate() {
            let mut row = Vec::with_capacity(columns);
            for cell in cells {
                let mut says = self.inline(cell, true);
                if index == 0 {
                    all_as(&mut says, Look::BOLD);
                }
                row.push(says);
            }
            said.push(row);
        }
        let room = self.width.saturating_sub(before.width());
        let mut widths = vec![0; columns];
        for row in &said {
            for (width, cell) in widths.iter_mut().zip(row) {
                *width = wide(cell).max(*width);
            }
        }
        let between = BETWEEN.width() * columns.saturating_sub(1);
        if shrink(&mut widths, room.saturating_sub(between)) {
            self.grid(before, &said, &widths, sides);
        } else {
            self.fold(&before, &said);
        }
    }

    fn grid(
        &mut self,
        mut before: Before,
        said: &[Vec<Vec<Say>>],
        widths: &[usize],
        sides: &[Side],
    ) {
        let none = Vec::new();
        for (index, row) in said.iter().enumerate() {
            let cells: Vec<Vec<Vec<Say>>> = widths
                .iter()
                .enumerate()
                .map(|(at, width)| {
                    cut(row.get(at).unwrap_or(&none), [*width; 2])
                        .into_iter()
                        .map(|(says, _)| says)
                        .collect()
                })
                .collect();
            let height = cells.iter().map(Vec::len).max().unwrap_or(0);
            for y in 0..height {
                let mut says = before.first.clone();
                for (at, (cell, width)) in cells.iter().zip(widths).enumerate() {
                    if at > 0 {
                        says.push(Say::aside(BETWEEN));
                    }
                    let words = cell.get(y).unwrap_or(&none);
                    let free = width.saturating_sub(wide(words));
                    let left = match sides.get(at).copied().unwrap_or_default() {
                        Side::Left => 0,
                        Side::Middle => free / 2,
                        Side::Right => free,
                    };
                    says.push(blanks(left));
                    says.extend(words.iter().cloned());
                    if at + 1 < widths.len() {
                        says.push(blanks(free - left));
                    }
                }
                self.row(says, None);
                before.once_said();
            }
            if index == 0 {
                let line: Vec<String> = widths.iter().map(|width| "─".repeat(*width)).collect();
                let mut says = before.first.clone();
                says.push(Say::aside(line.join("─┼─")));
                self.row(says, None);
            }
        }
    }

    /// One line per cell, the name of its column before it.
    fn fold(&mut self, before: &Before, said: &[Vec<Vec<Say>>]) {
        let (head, rows) = said.split_at(1);
        let mut before = Before {
            first: before.first.clone(),
            others: before.others.clone(),
        };
        if rows.is_empty() {
            for cell in &head[0] {
                self.wrap(&before, cell);
                before.once_said();
            }
        }
        let none = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let mut start = true;
            // The first row names every column, an empty cell or not.
            let most = row.len().max(if index == 0 { head[0].len() } else { 0 });
            for at in 0..most {
                let cell = row.get(at).unwrap_or(&none);
                if cell.is_empty() && index > 0 {
                    continue;
                }
                let mut says = Vec::new();
                if let Some(name) = head[0].get(at).filter(|name| !name.is_empty()) {
                    // On the other rows it is said again: copied from none.
                    says.extend(name.iter().map(|say| Say {
                        at: if index == 0 { say.at.clone() } else { 0..0 },
                        ..say.clone()
                    }));
                    says.push(Say::aside(": "));
                }
                says.extend(cell.iter().cloned());
                let under = blanks(2.min(self.width / 4));
                let mut place = before.with(&under);
                if start {
                    place.first.clone_from(&before.first);
                }
                self.wrap(&place, &says);
                before.once_said();
                start = false;
            }
        }
    }

    fn wrap(&mut self, before: &Before, says: &[Say]) {
        let room = |start: &[Say]| self.width.saturating_sub(wide(start)).max(1);
        let rooms = [room(&before.first), room(&before.others)];
        for (index, (words, joint)) in cut(says, rooms).into_iter().enumerate() {
            let start = if index == 0 {
                &before.first
            } else {
                &before.others
            };
            self.row(start.iter().cloned().chain(words).collect(), joint);
        }
    }

    fn row(&mut self, says: Vec<Say>, joint: Option<char>) {
        let mut pieces: Vec<Piece> = says
            .into_iter()
            .filter(|say| !say.text.is_empty())
            .map(|say| Piece {
                style: say.look.style(self.base),
                text: say.text,
                at: say.at,
            })
            .collect();
        // Blanks at the end say nothing.
        while joint.is_none()
            && let Some(last) = pieces.last_mut().filter(|piece| piece.at.is_empty())
        {
            last.text.truncate(last.text.trim_end().len());
            if !last.text.is_empty() {
                break;
            }
            pieces.pop();
        }
        self.page.rows.push(Row { pieces, joint });
    }
}

/// `range` of the source, where no sign means anything.
fn as_it_is(source: &str, range: &Range<usize>) -> Vec<Say> {
    let mut says = Vec::new();
    clean::runs(&source[range.clone()], |at, written| {
        let at = range.start + at.start..range.start + at.end;
        says.push(Say {
            text: written.unwrap_or_else(|| source[at.clone()].to_owned()),
            at,
            look: Look::PLAIN,
        });
    });
    says
}

/// Takes columns from the widest until all fit in `room`; `false` when one
/// would be too narrow to be read.
fn shrink(widths: &mut [usize], room: usize) -> bool {
    let least: usize = widths.iter().map(|w| (*w).min(NARROWEST)).sum();
    if least > room {
        return false;
    }
    for width in widths.iter_mut() {
        *width = (*width).min(room);
    }
    let mut total: usize = widths.iter().sum();
    while total > room {
        let Some(widest) = widths.iter_mut().max() else {
            break;
        };
        *widest -= 1;
        total -= 1;
    }
    true
}

/// One character as it is read, and where it is.
struct Glyph {
    say: usize,
    from: usize,
    to: usize,
    wide: usize,
    blank: bool,
}

fn glyphs(says: &[Say]) -> Vec<Glyph> {
    let mut all = Vec::with_capacity(says.iter().map(|say| say.text.len()).sum());
    for (index, say) in says.iter().enumerate() {
        let mut one = |from: usize, text: &str| {
            all.push(Glyph {
                say: index,
                from,
                to: from + text.len(),
                wide: if text.len() == 1 { 1 } else { text.width() },
                blank: text == " ",
            });
        };
        if say.text.is_ascii() {
            for from in 0..say.text.len() {
                one(from, &say.text[from..=from]);
            }
        } else {
            for (from, text) in say.text.grapheme_indices(true) {
                one(from, text);
            }
        }
    }
    all
}

/// The words `glyphs` are, in as few parts as their looks allow.
fn joined(says: &[Say], glyphs: &[Glyph]) -> Vec<Say> {
    let mut parts: Vec<Say> = Vec::new();
    let mut rest = glyphs;
    while let Some(first) = rest.first() {
        let count = rest.iter().take_while(|g| g.say == first.say).count();
        let say = &says[first.say];
        let (from, to) = (first.from, rest[count - 1].to);
        let same = say.text.len() == say.at.len();
        parts.push(Say {
            text: say.text[from..to].to_owned(),
            at: if same {
                say.at.start + from..say.at.start + to
            } else {
                say.at.clone()
            },
            look: say.look,
        });
        rest = &rest[count..];
    }
    parts
}

/// `says` in lines, the first and the others of so many columns, at blanks where possible, each with the
/// mark that says how it goes on.
fn cut(says: &[Say], rooms: [usize; 2]) -> Vec<(Vec<Say>, Option<char>)> {
    if wide(says) <= rooms[0] {
        return vec![(says.to_vec(), None)];
    }
    let glyphs = glyphs(says);
    let mut lines = Vec::new();
    let mut start = 0;
    while start < glyphs.len() {
        let room = rooms[usize::from(start > 0)];
        let mut used = 0;
        let mut end = start;
        let mut blank = None;
        let mut words = false;
        while let Some(glyph) = glyphs.get(end)
            && used + glyph.wide <= room
        {
            // The blanks a line starts with go with its words.
            if !glyph.blank {
                words = true;
            } else if words {
                blank = Some(end);
            }
            used += glyph.wide;
            end += 1;
        }
        let (stop, next, joint) = match (glyphs.get(end), blank) {
            (None, _) => (end, end, None),
            (Some(glyph), _) if glyph.blank => (end, end + 1, Some(map::SPACE)),
            (Some(_), Some(blank)) => (blank, blank + 1, Some(map::SPACE)),
            _ => {
                // Wider than the room: it is there all the same.
                let end = end.max(start + 1);
                (end, end, Some(map::CUT))
            }
        };
        let joint = joint.filter(|_| next < glyphs.len());
        lines.push((joined(says, &glyphs[start..stop]), joint));
        start = next;
    }
    lines
}

/// What stands between two parts put on one row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Then {
    Nothing,
    Blank,
    Dot,
}

pub(super) fn line(text: &str, width: usize, base: Style) -> Vec<(String, Style)> {
    let mut says: Vec<Say> = Vec::new();
    let mut used = 0;
    let mut then = Then::Nothing;
    let mut marks = Vec::new();
    for block in Blocks::new(text) {
        if used > width {
            break;
        }
        marks.clear();
        let mut parts: Vec<Vec<Say>> = Vec::new();
        let mut inside = Then::Blank;
        let mut after = Then::Blank;
        match &block.kind {
            Kind::Blank | Kind::Rule(_) => continue,
            Kind::Text(lines) => {
                let words: Vec<_> = lines.iter().map(|(words, _)| words.clone()).collect();
                parts = inline::parse(text, &words, false, &mut marks);
                if block.marker.is_some() {
                    after = Then::Dot;
                }
            }
            Kind::Title { words, .. } => {
                let words = std::slice::from_ref(words);
                parts = inline::parse(text, words, false, &mut marks);
                after = Then::Dot;
            }
            Kind::Code { lines, .. } => {
                for line in lines.iter().take(width) {
                    let mut says = as_it_is(text, line);
                    all_as(&mut says, Look::CODE);
                    parts.push(says);
                }
            }
            Kind::Table { head, rows, .. } => {
                for cell in std::iter::once(head).chain(rows).flatten().take(width) {
                    let cell = std::slice::from_ref(cell);
                    parts.extend(inline::parse(text, cell, true, &mut marks));
                }
                inside = Then::Dot;
                after = Then::Dot;
            }
        }
        parts.retain(|part| !part.is_empty());
        if let Some(marker) = &block.marker {
            if then == Then::Blank {
                then = Then::Dot;
            }
            // A number and a box say something, a bullet does not.
            if marker.shown != "• " {
                let marker = Say::aside(marker.shown.clone());
                match parts.first_mut() {
                    Some(first) => first.insert(0, marker),
                    None => parts.push(vec![marker]),
                }
            }
        }
        for part in parts {
            match then {
                Then::Nothing => {}
                Then::Blank => says.push(Say::aside(" ")),
                Then::Dot => says.push(Say::aside(" · ")),
            }
            used += wide(&part) + 1;
            says.extend(part);
            then = inside;
            if used > width {
                break;
            }
        }
        then = after;
    }
    shorten(says, width)
        .into_iter()
        .map(|say| (say.text, say.look.style(base)))
        .collect()
}

/// `says` in at most `width` columns, cut between two words, or inside one
/// when it is alone.
fn shorten(says: Vec<Say>, width: usize) -> Vec<Say> {
    if wide(&says) <= width {
        return says;
    }
    if width == 0 {
        return Vec::new();
    }
    let glyphs = glyphs(&says);
    let mut used = 0;
    let mut end = 0;
    let mut blank = 0;
    for (index, glyph) in glyphs.iter().enumerate() {
        if glyph.blank {
            blank = index;
        }
        if used + glyph.wide > width - 1 {
            break;
        }
        used += glyph.wide;
        end = index + 1;
    }
    let end = if blank > end * 3 / 10 { blank } else { end };
    let mut said = joined(&says, &glyphs[..end]);
    // No comma, and no point, before what says that it goes on.
    while let Some(last) = said.last_mut() {
        let kept = last
            .text
            .trim_end_matches([' ', ':', ';', ',', '(', '.', '·']);
        last.text.truncate(kept.len());
        if !last.text.is_empty() {
            break;
        }
        said.pop();
    }
    said.push(Say {
        look: Look::PLAIN,
        ..Say::aside("…")
    });
    said
}
