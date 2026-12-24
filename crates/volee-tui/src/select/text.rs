//! What the cells of a panel say: the text of a selection, the word or the
//! line under the pointer, the web address there.

use std::fmt::Write as _;

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use unicode_width::UnicodeWidthStr;

use super::map::{Joint, Map, Panel};

/// A screen as it was drawn.
#[derive(Clone, Debug)]
pub(super) struct Picture {
    pub(super) buffer: Buffer,
    pub(super) map: Map,
}

/// Where a selection stays: the inside of a panel, or the words written in
/// its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Region {
    pub(super) panel: Panel,
    pub(super) area: Rect,
}

/// The first and the last cell of a selection, in reading order.
pub(super) type Range = (Position, Position);

/// One character of a line, and where it is; nowhere for the blank where a
/// line was cut.
struct Glyph<'a> {
    text: &'a str,
    at: Option<Position>,
}

const FRAME: &str = "─━│┃╭╮╰╯┏┓┗┛";

/// The order in which cells are read.
pub(super) fn before(a: Position, b: Position) -> bool {
    (a.y, a.x) < (b.y, b.x)
}

impl Picture {
    fn symbol(&self, at: Position) -> &str {
        self.buffer.cell(at).map_or(" ", |cell| cell.symbol())
    }

    /// Whether the cell is the second half of the character before it.
    fn half(&self, area: Rect, at: Position) -> bool {
        at.x > area.x && self.symbol(Position::new(at.x - 1, at.y)).width() == 2
    }

    /// What is selectable around `at`.
    pub(super) fn region(&self, at: Position) -> Option<Region> {
        let panel = self.map.top(at)?;
        if panel.inner.contains(at) {
            let area = panel.inner;
            return Some(Region { panel, area });
        }
        // In the frame: a title or a hint written on it.
        let words = |x: u16| {
            let at = Position::new(x, at.y);
            panel.outer.contains(at)
                && self.map.top(at) == Some(panel)
                && !FRAME.contains(self.symbol(at))
        };
        if !words(at.x) {
            return None;
        }
        let first = (panel.outer.x..=at.x).rev().take_while(|x| words(*x));
        let last = (at.x..panel.outer.right()).take_while(|x| words(*x));
        let (first, last) = (first.last()?, last.last()?);
        let area = Rect::new(first, at.y, last - first + 1, 1);
        Some(Region { panel, area })
    }

    /// The text of a cell of `region`; `None` when it is not its own.
    fn own(&self, region: Region, at: Position) -> Option<&str> {
        let own = self.map.top(at) == Some(region.panel) && !self.map.marked(at);
        own.then(|| self.symbol(at))
    }

    fn joint(&self, region: Region, y: u16) -> Option<Joint> {
        (region.area == region.panel.inner)
            .then(|| self.map.joint(region.panel, y))
            .flatten()
    }

    /// The characters of the row `y`, from its first to its last that is not
    /// blank; all of them when it is one with the next.
    fn row(&self, region: Region, y: u16) -> Vec<Glyph<'_>> {
        let area = region.area;
        let mut glyphs: Vec<Glyph<'_>> = (area.x..area.right())
            .map(|x| Position::new(x, y))
            .filter(|at| !self.half(area, *at))
            .map(|at| Glyph {
                text: self.own(region, at).unwrap_or(" "),
                at: Some(at),
            })
            .collect();
        let blank = |glyph: &Glyph<'_>| glyph.text.trim().is_empty();
        let exact = |y: u16| self.joint(region, y) == Some(Joint::Exact);
        if !exact(y) {
            let end = glyphs.iter().rposition(|g| !blank(g)).map_or(0, |i| i + 1);
            glyphs.truncate(end);
        }
        if y == area.y || !exact(y - 1) {
            let start = glyphs.iter().position(|g| !blank(g));
            glyphs.drain(..start.unwrap_or(0));
        }
        glyphs
    }

    /// The whole line the row `y` is a part of.
    fn line(&self, region: Region, y: u16) -> Vec<Glyph<'_>> {
        let area = region.area;
        let mut first = y;
        while first > area.y && self.joint(region, first - 1).is_some() {
            first -= 1;
        }
        let mut glyphs = Vec::new();
        for y in first..area.bottom() {
            glyphs.extend(self.row(region, y));
            match self.joint(region, y) {
                Some(Joint::Space) => glyphs.push(Glyph {
                    text: " ",
                    at: None,
                }),
                Some(Joint::Cut | Joint::Exact) => {}
                None => break,
            }
        }
        glyphs
    }

    /// `at`, on the first half of its character.
    pub(super) fn whole(&self, region: Region, at: Position) -> Position {
        if self.half(region.area, at) {
            Position::new(at.x - 1, at.y)
        } else {
            at
        }
    }

    /// The line under `at`.
    pub(super) fn line_at(&self, region: Region, at: Position) -> Option<Range> {
        let line = self.line(region, at.y);
        let mut places = line.iter().filter_map(|glyph| glyph.at);
        let first = places.next()?;
        Some((first, places.next_back().unwrap_or(first)))
    }

    /// The word under `at`: a path or a branch is one, a web address too.
    pub(super) fn word_at(&self, region: Region, at: Position) -> Option<Range> {
        let line = self.line(region, at.y);
        let at = self.whole(region, at);
        let here = line.iter().position(|glyph| glyph.at == Some(at))?;
        // A blank is no word, nor is a drawn line.
        let text = line[here].text;
        if text.trim().is_empty() || text.starts_with(|c| ('\u{2500}'..='\u{259f}').contains(&c)) {
            return None;
        }
        let (start, end) = address(&line, here).unwrap_or_else(|| {
            let part = |glyph: &Glyph<'_>| glyph.at.is_some() && in_word(glyph.text);
            if !part(&line[here]) {
                return (here, here);
            }
            let before = line[..here].iter().rev().take_while(|g| part(g)).count();
            let mut end = here + line[here..].iter().take_while(|g| part(g)).count() - 1;
            // The end of a sentence is not the end of its last word.
            while end > here && ".,:;!?".contains(line[end].text) {
                end -= 1;
            }
            (here - before, end)
        });
        line[start].at.zip(line[end].at)
    }

    /// The web address under `at`, as it is written, and whether it may go on
    /// out of sight.
    pub(super) fn address_at(&self, region: Region, at: Position) -> Option<(String, bool)> {
        let line = self.line(region, at.y);
        let at = self.whole(region, at);
        let here = line.iter().position(|glyph| glyph.at == Some(at))?;
        let (start, end) = address(&line, here)?;
        let text = line[start..=end].iter().map(|glyph| glyph.text).collect();
        let last = line[end].at?;
        let wide = u16::try_from(line[end].text.width()).unwrap_or(1);
        let next = Position::new(last.x + wide, last.y);
        let shortened = line.get(end + 1).is_some_and(|glyph| glyph.text == "…");
        let edge = next.x >= region.area.right() || self.map.marked(next);
        let over = end + 1 == line.len() && edge;
        Some((text, shortened || over))
    }

    /// The text from the first to the last cell of `range`, as one pastes it:
    /// no blank at the end of a line, and a line cut to fit in one piece.
    pub(super) fn text(&self, region: Region, range: Range) -> String {
        let (from, to) = range;
        let area = region.area;
        let mut text = String::new();
        let mut joined = None;
        for y in from.y..=to.y {
            let left = if y == from.y { from.x } else { area.x };
            let right = if y == to.y { to.x } else { area.right() - 1 };
            let row: String = (left..=right)
                .map(|x| Position::new(x, y))
                .filter(|at| !self.half(area, *at))
                .map(|at| self.own(region, at).unwrap_or(" "))
                .collect();
            let row = match joined {
                Some(Joint::Space | Joint::Cut) => row.trim_start(),
                _ => &row,
            };
            joined = self.joint(region, y).filter(|_| y < to.y);
            text.push_str(if joined == Some(Joint::Exact) {
                row
            } else {
                row.trim_end()
            });
            match joined {
                Some(Joint::Space) => text.push(' '),
                Some(Joint::Cut | Joint::Exact) => {}
                None => text.push('\n'),
            }
        }
        text.trim_matches('\n').trim_end().to_owned()
    }

    /// The cells of `range` that go with its text, both halves of a wide
    /// character included.
    pub(super) fn cells(&self, region: Region, range: Range) -> Vec<Position> {
        let (from, to) = range;
        let area = region.area;
        let mut cells = Vec::new();
        for y in from.y..=to.y {
            let left = if y == from.y { from.x } else { area.x };
            let right = if y == to.y { to.x } else { area.right() - 1 };
            let mut row: Vec<Position> = (left..=right).map(|x| Position::new(x, y)).collect();
            if self.symbol(Position::new(right, y)).width() == 2 && right + 1 < area.right() {
                row.push(Position::new(right + 1, y));
            }
            let said = |at: &Position| {
                self.half(area, *at)
                    || self
                        .own(region, *at)
                        .is_some_and(|text| !text.trim().is_empty())
            };
            if self.joint(region, y) != Some(Joint::Exact) {
                let end = row.iter().rposition(said).map_or(0, |i| i + 1);
                row.truncate(end);
            }
            cells.extend(row.into_iter().filter(|at| self.own(region, *at).is_some()));
        }
        cells
    }
}

fn in_word(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || "_-./~:@%+=#?&$*!,;\\".contains(c))
}

/// What an address is made of. Anything else ends it, an invisible character
/// included: what opens is what is seen.
fn in_address(text: &str) -> bool {
    let mut chars = text.chars();
    let one = chars
        .next()
        .is_some_and(|c| c.is_alphanumeric() || "-._~:/?#[]@!$&'()*+,;=%".contains(c));
    one && chars.next().is_none()
}

/// The first and the last character of the web address `here` is in.
fn address(line: &[Glyph<'_>], here: usize) -> Option<(usize, usize)> {
    let reads = |from: usize, word: &str| {
        word.chars().enumerate().all(|(i, c)| {
            line.get(from + i).is_some_and(|g| {
                let mut chars = g.text.chars();
                chars.next().is_some_and(|d| d.eq_ignore_ascii_case(&c)) && chars.next().is_none()
            })
        })
    };
    let starts = |at: usize| reads(at, "https://") || reads(at, "http://");
    let mut from = 0;
    while from <= here {
        if !starts(from) {
            from += 1;
            continue;
        }
        let run = line[from..].iter().take_while(|g| in_address(g.text));
        let mut end = from + run.count() - 1;
        // What closes the sentence, the quote or the bracket around it.
        let count =
            |end: usize, what: &str| line[from..=end].iter().filter(|g| g.text == what).count();
        while match line[end].text {
            "." | "," | ":" | ";" | "!" | "?" | "'" | "*" => true,
            ")" => count(end, ")") > count(end, "("),
            "]" => count(end, "]") > count(end, "["),
            _ => false,
        } {
            end -= 1;
        }
        if here <= end {
            return Some((from, end));
        }
        from = end + 1;
    }
    None
}

/// `text` as a web address safe to hand to a browser, or why it is not one.
/// It comes from an agent: only `http` and `https`, a plain host, nothing
/// that hides where it leads.
pub(super) fn checked(text: &str) -> Result<String, &'static str> {
    let (scheme, rest) = text.split_once("://").ok_or("not a web address")?;
    if !["http", "https"]
        .iter()
        .any(|s| scheme.eq_ignore_ascii_case(s))
    {
        return Err("not a web address");
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    if host.contains('@') {
        return Err("this address hides a name before its host: not opened");
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || "-._:[]".contains(c);
    if !host.chars().any(|c| c.is_ascii_alphanumeric()) || !host.chars().all(plain) {
        return Err("the host of this address is not plain letters: not opened");
    }
    let mut safe = format!("{}://{host}", scheme.to_ascii_lowercase());
    for c in path.chars() {
        if c.is_ascii_graphic() {
            safe.push(c);
        } else {
            let mut bytes = [0; 4];
            for byte in c.encode_utf8(&mut bytes).bytes() {
                let _ = write!(safe, "%{byte:02X}");
            }
        }
    }
    if safe.len() > 4_096 {
        return Err("this address is too long: not opened");
    }
    Ok(safe)
}
