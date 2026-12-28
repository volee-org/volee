//! The parts of a text, one after the other: paragraphs, titles, items of a
//! list, code, tables, rules, with the quotes they are in.

use std::ops::Range;

/// The space between two bars of a table: where its words are.
pub(super) type Cells = Vec<Range<usize>>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Side {
    #[default]
    Left,
    Middle,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Its lines, each with the blanks before it.
    Text(Vec<(Range<usize>, usize)>),
    Title {
        words: Range<usize>,
        /// The `#` before, and after when there are some.
        signs: Vec<Range<usize>>,
    },
    Code {
        /// What is written after the backquotes that open it.
        info: Range<usize>,
        lines: Vec<Range<usize>>,
        /// What is not shown: the backquotes, the blanks before a line.
        signs: Vec<Range<usize>>,
    },
    Table {
        head: Cells,
        sides: Vec<Side>,
        rows: Vec<Cells>,
    },
    Rule(Range<usize>),
    Blank,
}

/// What starts an item of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Marker {
    pub(super) shown: String,
    pub(super) at: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Block {
    /// How many quotes it is in, and the signs that say it.
    pub(super) quotes: usize,
    pub(super) quote_signs: Vec<Range<usize>>,
    /// The item that starts here.
    pub(super) marker: Option<Marker>,
    /// How far it is from the left: the columns of the items it is in.
    pub(super) indent: usize,
    pub(super) kind: Kind,
}

/// An item that is not over.
struct Item {
    /// The column of its marker in the source.
    column: usize,
    /// Where its words start on screen.
    indent: usize,
}

/// A line of the source, without the quotes it is in.
#[derive(Clone)]
struct Line {
    quotes: usize,
    sign: Range<usize>,
    /// The columns of blanks before its words.
    indent: usize,
    words: Range<usize>,
    next: usize,
}

pub(super) struct Blocks<'a> {
    source: &'a str,
    at: usize,
    items: Vec<Item>,
    quotes: usize,
    /// Whether the line before was blank, or there was none.
    apart: bool,
}

impl<'a> Blocks<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            at: 0,
            items: Vec::new(),
            quotes: 0,
            apart: true,
        }
    }

    /// The line that starts at `at`, out of at most `most` quotes.
    fn line(&self, at: usize, most: usize) -> Option<Line> {
        if at >= self.source.len() {
            return None;
        }
        let rest = &self.source[at..];
        let (line, next) = rest.find('\n').map_or((rest, self.source.len()), |end| {
            (&rest[..end], at + end + 1)
        });
        let line = line.strip_suffix('\r').unwrap_or(line);
        let mut quotes = 0;
        let mut from = 0;
        while quotes < most {
            let after = line[from..].trim_start_matches(' ');
            if line[from..].len() - after.len() > 3 || !after.starts_with('>') {
                break;
            }
            from = line.len() - after.len() + 1;
            from += usize::from(line[from..].starts_with(' '));
            quotes += 1;
        }
        let words = line[from..].trim_start_matches([' ', '\t']);
        let start = line.len() - words.len();
        let blanks = line[from..start].bytes();
        Some(Line {
            quotes,
            sign: at..at + from,
            indent: blanks.map(|b| if b == b'\t' { 4 } else { 1 }).sum(),
            words: at + start..at + start + words.trim_end().len(),
            next,
        })
    }

    fn peek(&self) -> Option<Line> {
        self.line(self.at, usize::MAX)
    }

    fn words(&self, line: &Line) -> &'a str {
        &self.source[line.words.clone()]
    }

    /// The item a line at the column `indent` goes on in; closes the others.
    fn stay_in(&mut self, indent: usize) -> usize {
        while self.items.last().is_some_and(|i| indent < i.column + 2) {
            self.items.pop();
        }
        self.items.last().map_or(0, |item| item.indent)
    }

    /// Whether something other than words starts on `line`.
    fn starts(&self, line: &Line) -> bool {
        let words = self.words(line);
        words.is_empty()
            || fence(words).is_some()
            || title(words).is_some()
            || rule(words)
            || marker(words).is_some()
            || self.table_head(line).is_some()
    }

    fn table_head(&self, line: &Line) -> Option<(Vec<Side>, Line)> {
        if !self.words(line).contains('|') {
            return None;
        }
        let under = self.line(line.next, usize::MAX)?;
        let sides = (under.quotes == line.quotes)
            .then(|| sides(self.words(&under)))
            .flatten()?;
        let cells = cells(self.source, line.words.clone()).len();
        (sides.len() == cells).then_some((sides, under))
    }

    fn code(&mut self, line: &Line, sign: u8, len: usize, signs: &mut Vec<Range<usize>>) -> Kind {
        let info = line.words.start + len..line.words.end;
        let info = trimmed(self.source, info);
        let open = line.words.start..line.words.start + len;
        let mut hidden: Vec<_> = std::iter::once(open).collect();
        let mut lines = Vec::new();
        self.at = line.next;
        while let Some(inside) = self.line(self.at, line.quotes) {
            if inside.quotes < line.quotes {
                break;
            }
            self.at = inside.next;
            if !inside.sign.is_empty() {
                signs.push(inside.sign.clone());
            }
            let words = self.words(&inside);
            let run = words.bytes().take_while(|b| *b == sign).count();
            if run >= len && run == words.len() {
                hidden.push(inside.words);
                break;
            }
            // As far to the right as the code starts, not as the line does.
            let blanks = &self.source[inside.sign.end..inside.words.start];
            let mut left = line.indent;
            let mut from = inside.sign.end;
            for byte in blanks.bytes() {
                let wide = if byte == b'\t' { 4 } else { 1 };
                if left < wide {
                    break;
                }
                left -= wide;
                from += 1;
            }
            if from > inside.sign.end {
                hidden.push(inside.sign.end..from);
            }
            lines.push(from..inside.words.end.max(from));
        }
        Kind::Code {
            info,
            lines,
            signs: hidden,
        }
    }

    /// Code said by four blanks, after a blank line and out of a list.
    fn far_right(&mut self, line: &Line, signs: &mut Vec<Range<usize>>) -> Kind {
        let mut hidden = Vec::new();
        let mut lines = Vec::new();
        while let Some(inside) = self.peek() {
            let same = inside.quotes == line.quotes && inside.indent >= 4;
            if !same || inside.words.is_empty() {
                break;
            }
            let mut from = inside.sign.end;
            let mut left = 4;
            while left > 0 {
                left -= if self.source.as_bytes()[from] == b'\t' {
                    4.min(left)
                } else {
                    1
                };
                from += 1;
            }
            if !inside.sign.is_empty() && !lines.is_empty() {
                signs.push(inside.sign.clone());
            }
            hidden.push(inside.sign.end..from);
            lines.push(from..inside.words.end);
            self.at = inside.next;
        }
        Kind::Code {
            info: line.words.start..line.words.start,
            lines,
            signs: hidden,
        }
    }

    fn table(
        &mut self,
        line: &Line,
        sides: Vec<Side>,
        under: &Line,
        signs: &mut Vec<Range<usize>>,
    ) -> Kind {
        let head = cells(self.source, line.words.clone());
        let mut rows = Vec::new();
        self.at = under.next;
        while let Some(inside) = self.peek() {
            if inside.quotes != line.quotes || !self.words(&inside).contains('|') {
                break;
            }
            if !inside.sign.is_empty() {
                signs.push(inside.sign.clone());
            }
            rows.push(cells(self.source, inside.words.clone()));
            self.at = inside.next;
        }
        Kind::Table { head, sides, rows }
    }

    /// The lines that go on after `first`, which ends where `self.at` is.
    fn paragraph(
        &mut self,
        first: (Range<usize>, usize),
        quotes: usize,
        signs: &mut Vec<Range<usize>>,
    ) -> Kind {
        let mut lines = vec![first];
        while let Some(line) = self.peek() {
            let inside = self
                .items
                .last()
                .is_some_and(|i| line.indent < i.column + 2);
            if line.quotes != quotes || inside || self.starts(&line) {
                break;
            }
            if !line.sign.is_empty() {
                signs.push(line.sign.clone());
            }
            let before = if self.items.is_empty() {
                line.indent
            } else {
                0
            };
            lines.push((line.words.clone(), before));
            self.at = line.next;
        }
        Kind::Text(lines)
    }
}

impl Iterator for Blocks<'_> {
    type Item = Block;

    fn next(&mut self) -> Option<Block> {
        let mut line = self.peek()?;
        if line.quotes != self.quotes {
            self.items.clear();
            self.quotes = line.quotes;
            self.apart = true;
        }
        let quotes = line.quotes;
        let mut signs: Vec<Range<usize>> = Vec::new();
        if !line.sign.is_empty() {
            signs.push(line.sign.clone());
        }
        let block = |quote_signs, marker, indent, kind| {
            Some(Block {
                quotes,
                quote_signs,
                marker,
                indent,
                kind,
            })
        };
        if line.words.is_empty() {
            // Several blank lines say no more than one.
            while let Some(blank) = self.peek().filter(|l| l.words.is_empty()) {
                if blank.quotes != quotes {
                    break;
                }
                self.at = blank.next;
            }
            self.apart = true;
            return block(Vec::new(), None, 0, Kind::Blank);
        }
        let apart = std::mem::replace(&mut self.apart, false);
        let mut indent = self.stay_in(line.indent);
        if self.items.is_empty() && apart && line.indent >= 4 {
            let kind = self.far_right(&line, &mut signs);
            return block(signs, None, 0, kind);
        }
        let mut words = self.words(&line);
        if rule(words) {
            self.at = line.next;
            return block(signs, None, indent, Kind::Rule(line.words));
        }
        let mut mark = None;
        if let Some((shown, len)) = marker(words) {
            let at = line.words.start..line.words.start + len;
            let wide = unicode_width::UnicodeWidthStr::width(shown.as_str());
            self.items.push(Item {
                column: line.indent,
                indent: indent + wide,
            });
            indent += wide;
            line.words.start += len;
            line.indent += len;
            words = self.words(&line);
            mark = Some(Marker { shown, at });
        }
        let kind = if let Some((sign, len)) = fence(words) {
            self.code(&line, sign, len, &mut signs)
        } else if let Some((from, to)) = title(words) {
            self.at = line.next;
            let start = line.words.start;
            let words = start + from..start + to;
            let after = words.end..line.words.end;
            let hidden = [start..words.start, after]
                .into_iter()
                .filter(|sign| !sign.is_empty())
                .collect();
            Kind::Title {
                words,
                signs: hidden,
            }
        } else if let Some((sides, under)) = self.table_head(&line) {
            self.table(&line, sides, &under, &mut signs)
        } else {
            self.at = line.next;
            let before = if self.items.is_empty() {
                line.indent
            } else {
                0
            };
            self.paragraph((line.words, before), quotes, &mut signs)
        };
        block(signs, mark, indent, kind)
    }
}

fn trimmed(source: &str, range: Range<usize>) -> Range<usize> {
    let text = &source[range.clone()];
    let start = range.start + text.len() - text.trim_start().len();
    start..start + text.trim().len()
}

/// The sign of a block of code, and how many times it is there.
fn fence(words: &str) -> Option<(u8, usize)> {
    let sign = *words.as_bytes().first().filter(|b| b"`~".contains(b))?;
    let len = words.bytes().take_while(|b| *b == sign).count();
    (len >= 3 && !(sign == b'`' && words[len..].contains('`'))).then_some((sign, len))
}

/// Where the words of a title start and end.
fn title(words: &str) -> Option<(usize, usize)> {
    let len = words.bytes().take_while(|b| *b == b'#').count();
    if !(1..=6).contains(&len) || !words[len..].starts_with(' ') {
        return None;
    }
    let said = words[len..].trim_start();
    let from = words.len() - said.len();
    let bare = said.trim_end_matches('#');
    // "C#" is a name: signs at the end have a blank before them.
    let said = if bare.ends_with(' ') {
        bare.trim_end()
    } else {
        said
    };
    (!said.is_empty()).then_some((from, from + said.len()))
}

fn rule(words: &str) -> bool {
    let Some(sign) = words.bytes().next().filter(|b| b"-*_".contains(b)) else {
        return false;
    };
    words.bytes().all(|b| b == sign || b == b' ')
        && words.bytes().filter(|b| *b == sign).count() >= 3
}

/// What starts an item, as it is shown, and its length in the source.
fn marker(words: &str) -> Option<(String, usize)> {
    let bytes = words.as_bytes();
    let blanks = |from: usize| {
        let count = bytes[from..].iter().take_while(|b| **b == b' ').count();
        // Five blanks or more are a part of the words.
        (count > 0 && from + count < bytes.len()).then_some(if count > 4 { 1 } else { count })
    };
    let (mut shown, mut len) = match *bytes.first()? {
        b'-' | b'*' => ("• ".to_owned(), 1 + blanks(1)?),
        // It is a bullet, and it is what was added.
        b'+' => ("+ ".to_owned(), 1 + blanks(1)?),
        b'0'..=b'9' => {
            let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
            if digits > 9 || !matches!(bytes.get(digits), Some(b'.' | b')')) {
                return None;
            }
            (
                format!("{} ", &words[..=digits]),
                digits + 1 + blanks(digits + 1)?,
            )
        }
        _ => return None,
    };
    for (sign, done) in [("[ ] ", "☐ "), ("[x] ", "☑ "), ("[X] ", "☑ ")] {
        if words[len..].starts_with(sign) {
            shown = if bytes[0].is_ascii_digit() {
                shown + done
            } else {
                done.to_owned()
            };
            len += sign.len();
            break;
        }
    }
    Some((shown, len))
}

/// The line under the head of a table says on which side each column is.
fn sides(words: &str) -> Option<Vec<Side>> {
    if !words.contains('|') || !words.contains('-') {
        return None;
    }
    let inside = words.strip_prefix('|').unwrap_or(words);
    let inside = inside.strip_suffix('|').unwrap_or(inside);
    inside
        .split('|')
        .map(|cell| {
            let cell = cell.trim();
            let (left, right) = (cell.starts_with(':'), cell.ends_with(':'));
            let dashes = cell.trim_matches(':');
            let line = !dashes.is_empty() && dashes.bytes().all(|b| b == b'-');
            line.then_some(match (left, right) {
                (true, true) => Side::Middle,
                (false, true) => Side::Right,
                _ => Side::Left,
            })
        })
        .collect()
}

/// The cells of a row. A bar after a backslash, or in code, is in a cell.
fn cells(source: &str, range: Range<usize>) -> Cells {
    let text = &source[range.clone()];
    let bytes = text.as_bytes();
    let mut cells = Vec::new();
    let mut from = usize::from(text.starts_with('|'));
    let mut at = from;
    let mut closed = true;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1,
            b'`' if closed => {
                let len = bytes[at..].iter().take_while(|b| **b == b'`').count();
                let after = at + len;
                let shut = text[after..].find(&text[at..after]);
                // One left open says nothing of those after it.
                closed = shut.is_some();
                at = shut.map_or(after, |shut| after + shut + len) - 1;
            }
            b'|' => {
                cells.push(trimmed(source, range.start + from..range.start + at));
                from = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    if from < bytes.len() {
        cells.push(trimmed(source, range.start + from..range.end));
    }
    cells
}
