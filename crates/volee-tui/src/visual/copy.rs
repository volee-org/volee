//! From what is lit to what was written (ADR 0073, point 9).
//!
//! Where the source is known, a line of it selected whole is copied as it was
//! written, signs included, and a part of one gives its words, joined again
//! where the screen cut them. A block of code alone gives the code.

use std::ops::Range;

use super::text::Source;
use super::{Place, Visual};
use crate::select::map::Joint;

/// Rows of a page that are copied as one: a line of the source, or a block of
/// code with its signs.
#[derive(Clone, Debug)]
struct Unit {
    kind: What,
    /// In the page.
    rows: Range<usize>,
    /// In the source.
    lines: Range<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Line,
    Blank,
    /// Code, after so many rows that name its language.
    Code(usize),
}

impl Visual {
    /// The text to copy. Empty when there is nothing but blanks.
    pub(crate) fn copied(&self) -> String {
        let Some((from, to)) = self.said() else {
            return String::new();
        };
        let mut out = String::new();
        let mut row = from.row;
        while row <= to.row {
            let source = self.text.source(row);
            let same = |row: &usize| self.text.source(*row) == source;
            let end = (row..=to.row).take_while(same).last().unwrap_or(row);
            let start = if row == from.row {
                from
            } else {
                Place { row, at: 0 }
            };
            let stop = if end == to.row {
                to
            } else {
                self.text.end_of(end)
            };
            if row > from.row {
                out.push('\n');
            }
            match source {
                None => out.push_str(&self.shown(start, stop)),
                Some(source) => {
                    let alone = (row, end) == (from.row, to.row);
                    let text = self.written(source, start, stop, alone);
                    // The end of a text among others is not one of what is
                    // copied; a page alone is its source, to the last byte.
                    let all = self.text.sources.len() == 1
                        && self.text.sources[source].page.rows.len() == self.text.len();
                    out.push_str(if all {
                        &text
                    } else {
                        text.trim_end_matches('\n')
                    });
                }
            }
            row = end + 1;
        }
        out
    }

    /// The selection without the empty rows at its ends.
    fn said(&self) -> Option<(Place, Place)> {
        let (from, to) = self.ends();
        let mut said = (from.row..=to.row).filter(|row| self.text.characters(*row) > 0);
        let first = said.next()?;
        let last = said.next_back().unwrap_or(first);
        let from = if first == from.row {
            from
        } else {
            Place { row: first, at: 0 }
        };
        let to = if last == to.row {
            to
        } else {
            self.text.end_of(last)
        };
        Some((from, to))
    }

    /// The characters `row` has between two places.
    fn part(&self, row: usize, from: Place, to: Place) -> Vec<super::text::Character<'_>> {
        let mut characters = self.text.line(row).characters;
        if row == to.row {
            characters.truncate(to.at + 1);
        }
        if row == from.row {
            characters.drain(..from.at.min(characters.len()));
        }
        characters
    }

    /// Rows as they are on screen, joined where the screen cut them.
    fn shown(&self, from: Place, to: Place) -> String {
        let mut out = String::new();
        let mut joint = None;
        for row in from.row..=to.row {
            let part = self.part(row, from, to);
            let text: String = part.iter().map(|c| c.text.as_ref()).collect();
            let text = if matches!(joint, Some(Joint::Space | Joint::Cut)) {
                text.trim_start()
            } else {
                &text
            };
            joint = self.text.joint(row).filter(|_| row < to.row);
            out.push_str(if joint == Some(Joint::Exact) {
                text
            } else {
                text.trim_end()
            });
            match joint {
                Some(Joint::Space) => out.push(' '),
                None if row < to.row => out.push('\n'),
                Some(Joint::Cut | Joint::Exact) | None => {}
            }
        }
        out
    }

    /// What was written there. `alone` when nothing else is copied.
    fn written(&self, source: usize, from: Place, to: Place, alone: bool) -> String {
        let source = &self.text.sources[source];
        let lines = Lines::new(&source.text);
        let units = self.units(source, &lines);
        let of = |place: Place| {
            let row = place.row - source.first;
            units.partition_point(|unit| unit.rows.end <= row)
        };
        let (first, last) = (of(from), of(to));
        let (Some(head), Some(tail)) = (units.get(first), units.get(last)) else {
            return self.words(source, from, to);
        };
        if let What::Code(named) = head.kind
            && first == last
            && alone
        {
            return self.code(source, head, named, from, to);
        }
        let head_whole = self.starts(source, head) >= from;
        let tail_whole = self.stops(source, tail) <= to;
        if first == last && !(head_whole && tail_whole) {
            return self.words(source, from, to);
        }
        let silent = |units: &[Unit]| {
            let mut rows = units.iter().flat_map(|unit| unit.rows.clone());
            rows.all(|row| self.text.characters(source.first + row) == 0)
        };
        if head_whole && tail_whole && silent(&units[..first]) && silent(&units[last + 1..]) {
            return source.page.source(&source.text, 0..source.text.len());
        }
        let mut parts = Vec::new();
        if !head_whole {
            let end = source.first + head.rows.end - 1;
            let words = self.words(source, from, self.text.end_of(end));
            // Only the line under the head of a table: nothing is said there.
            parts.extend((!words.is_empty()).then_some(words));
        }
        let start = if head_whole {
            head.lines.start
        } else {
            head.lines.end
        };
        let end = if tail_whole {
            tail.lines.end
        } else {
            tail.lines.start
        };
        if start < end {
            let range = lines.start(start)..lines.end(end - 1);
            let text = source.page.source(&source.text, range);
            // One line has no margin to keep: it is under no other.
            parts.push(if start + 1 == end && parts.is_empty() && tail_whole {
                text.trim_start().to_owned()
            } else {
                text
            });
        }
        if !tail_whole {
            let start = Place {
                row: source.first + tail.rows.start,
                at: 0,
            };
            parts.push(self.words(source, start, to));
        }
        parts.join("\n")
    }

    /// A block of code, or a part of it, without what names its language.
    fn code(&self, source: &Source, unit: &Unit, named: usize, from: Place, to: Place) -> String {
        let row = source.first + unit.rows.start + named;
        if to.row < row {
            return self.words(source, from, to);
        }
        // What stands before its bar is the item it is in.
        let at = self.text.line(row).code.unwrap_or(0);
        self.words(source, from.max(Place { row, at }), to)
    }

    /// The first place of `unit`, and the last: a drawn line says nothing.
    fn starts(&self, source: &Source, unit: &Unit) -> Place {
        let mut rows = unit.rows.clone().map(|row| row + source.first);
        let row = rows.find(|row| self.text.characters(*row) > 0);
        Place {
            row: row.unwrap_or(source.first + unit.rows.start),
            at: 0,
        }
    }

    fn stops(&self, source: &Source, unit: &Unit) -> Place {
        let mut rows = unit.rows.clone().map(|row| row + source.first).rev();
        let row = rows.find(|row| {
            let line = self.text.line(*row);
            line.characters.iter().any(|c| !c.at.is_empty())
        });
        self.text
            .end_of(row.unwrap_or(source.first + unit.rows.end - 1))
    }

    /// The words between two places, without the signs, the frames and the
    /// margins, a line cut to fit in one piece.
    fn words(&self, source: &Source, from: Place, to: Place) -> String {
        let mut out = String::new();
        let mut started = false;
        // Where the source was left, and what was written of it last.
        let mut left = 0;
        let mut last = 0..0;
        for row in from.row..=to.row {
            let part = self.part(row, from, to);
            let said = part.iter().find(|c| !c.at.is_empty());
            // The line under the head of a table.
            if said.is_none() && part.iter().any(|c| c.text == "─") {
                continue;
            }
            if started {
                match self.text.joint(row - 1) {
                    None => {
                        out.truncate(out.trim_end_matches(' ').len());
                        out.push('\n');
                    }
                    // The blank of a tab that was cut is still the tab's.
                    Some(Joint::Space)
                        if said.is_none_or(|c| c.at.start != left && c.at != last) =>
                    {
                        out.push(' ');
                    }
                    Some(_) => {}
                }
            }
            started = true;
            let mut aside = String::new();
            for character in &part {
                if character.at.is_empty() {
                    aside.push_str(&character.text);
                    continue;
                }
                out.push_str(&between(&aside));
                aside.clear();
                let written = &source.text[character.at.clone()];
                let several = written.chars().nth(1).is_some();
                if written == "\t" || several && written != character.text {
                    // Shown another way: written once, however many it takes.
                    if last != character.at {
                        out.push_str(written);
                    }
                } else {
                    out.push_str(&character.text);
                }
                last = character.at.clone();
                left = character.at.end;
            }
            out.push_str(between(&aside).trim_end());
        }
        out.truncate(out.trim_end_matches(' ').len());
        out
    }

    /// The rows of `source`, by what they are copied as.
    fn units(&self, source: &Source, lines: &Lines<'_>) -> Vec<Unit> {
        let mut units: Vec<Unit> = Vec::new();
        let mut before = None;
        for (row, shown) in source.page.rows.iter().enumerate() {
            let goes_on = before.is_some();
            before = shown.joint;
            let line = self.text.line(source.first + row);
            let said = line.characters.iter().filter(|c| !c.at.is_empty());
            let at = said.fold(None, |at: Option<Range<usize>>, c| {
                let at = at.unwrap_or(c.at.clone());
                Some(at.start.min(c.at.start)..at.end.max(c.at.end))
            });
            let at = at.map(|at| lines.of(at.start)..lines.of(at.end - 1) + 1);
            let is_code = line.code.is_some();
            let blank = line.characters.is_empty() && !is_code;
            if let Some(unit) = units.last_mut() {
                let same = match (&at, unit.kind) {
                    _ if goes_on => true,
                    // An empty line of code, or a drawn line.
                    (None, What::Code(_)) => is_code,
                    (None, What::Line) => !blank && !is_code,
                    (Some(at), What::Code(_)) => {
                        let next = unit.lines.end + unit.empty_at_end(self, source);
                        is_code && (unit.lines.is_empty() || at.start == next)
                    }
                    (Some(at), What::Line) => !is_code && at.start < unit.lines.end,
                    (_, What::Blank) => false,
                };
                if same {
                    unit.rows.end = row + 1;
                    if let Some(at) = at {
                        if unit.lines.is_empty() {
                            unit.lines.start = at.start;
                        }
                        unit.lines.end = unit.lines.end.max(at.end);
                    }
                    if let What::Code(named) = &mut unit.kind
                        && !is_code
                        && unit.rows.len() == *named + 1
                    {
                        *named += 1;
                    }
                    continue;
                }
            }
            let known = at.clone().unwrap_or(0..0);
            let kind = if is_code {
                What::Code(0)
            } else if blank {
                What::Blank
            } else if at.is_some_and(|at| opens(lines.text(at.start))) {
                What::Code(1)
            } else {
                What::Line
            };
            units.push(Unit {
                kind,
                rows: row..row + 1,
                lines: known,
            });
        }
        for unit in &mut units {
            unit.around(self, source, lines);
        }
        units
    }
}

impl Unit {
    /// How many rows with nothing on them it ends with.
    fn empty_at_end(&self, visual: &Visual, source: &Source) -> usize {
        let empty = |row: &usize| visual.text.characters(source.first + row) == 0;
        self.rows.clone().rev().take_while(empty).count()
    }

    /// Takes in the signs around a block of code, which no row shows.
    fn around(&mut self, visual: &Visual, source: &Source, lines: &Lines<'_>) {
        let What::Code(named) = self.kind else {
            return;
        };
        if self.lines.is_empty() {
            return;
        }
        let empty = |row: &usize| visual.text.characters(source.first + row) == 0;
        // In an item, the first row already shows the line of the signs.
        let row = source.first + self.rows.start;
        if named == 0 && visual.text.line(row).code == Some(0) {
            let before = self.rows.clone().take_while(empty).count() + 1;
            if let Some(line) = self.lines.start.checked_sub(before)
                && opens(lines.text(line))
            {
                self.lines.start = line;
            }
        }
        let after = self.lines.end + self.empty_at_end(visual, source);
        if after < lines.count() && closes(lines.text(after)) {
            self.lines.end = after + 1;
        }
    }
}

/// What stands between two words, as it is copied: the bar of a table is a
/// sign, the blanks that line it up are not.
fn between(aside: &str) -> String {
    let bars = aside.matches('│').count();
    if bars == 0 {
        aside.to_owned()
    } else {
        " |".repeat(bars) + " "
    }
}

/// Whether a block of code starts on `line`.
fn opens(line: &str) -> bool {
    let line = line.trim_start_matches([' ', '\t', '>']);
    let item = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let item = item
        .strip_prefix(['-', '*', '+', '.', ')'])
        .filter(|rest| rest.starts_with(' '))
        .map_or(line, str::trim_start);
    let item = ["[ ] ", "[x] ", "[X] "]
        .iter()
        .find_map(|done| item.strip_prefix(done))
        .unwrap_or(item);
    let signs = |sign: char| item.len() - item.trim_start_matches(sign).len();
    signs('~') >= 3 || signs('`') >= 3 && !item.trim_start_matches('`').contains('`')
}

/// Whether a block of code ends with `line`.
fn closes(line: &str) -> bool {
    let line = line.trim_start_matches([' ', '\t', '>']).trim_end();
    line.len() >= 3
        && ['`', '~']
            .iter()
            .any(|sign| line.chars().all(|c| c == *sign))
}

/// The lines of a source.
struct Lines<'a> {
    source: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn new(source: &'a str) -> Self {
        let after = source.match_indices('\n').map(|(at, _)| at + 1);
        Self {
            source,
            starts: std::iter::once(0).chain(after).collect(),
        }
    }

    fn count(&self) -> usize {
        self.starts.len()
    }

    /// The line the byte `at` is in.
    fn of(&self, at: usize) -> usize {
        self.starts.partition_point(|start| *start <= at) - 1
    }

    fn start(&self, line: usize) -> usize {
        self.starts[line]
    }

    /// Where the words of `line` end.
    fn end(&self, line: usize) -> usize {
        self.start(line) + self.text(line).len()
    }

    fn text(&self, line: usize) -> &'a str {
        let end = self.starts.get(line + 1).copied();
        self.source[self.starts[line]..end.unwrap_or(self.source.len())].trim_end()
    }
}
