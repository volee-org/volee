//! The raw output of a command, made into lines that are safe to draw.
//!
//! The colours and the other terminal codes are taken out, a line rewritten
//! with a carriage return shows its last state, and no control character is
//! left: one that means nothing here is shown by a sign.
//!
//! Nothing is kept from one reading to the next. A line that is not finished is
//! given apart and read again from its start the next time, so a character or a
//! terminal code cut by the end of a reading is whole in the next one. This
//! holds because no code goes past the end of its line here, nor past a
//! carriage return: each of them is a place to start from.

/// How much is made of one reading. Bytes come from a program nobody knows, and
/// a few of them can ask for a lot of text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    /// The characters kept of a line.
    pub(crate) columns: usize,
    /// The lines of one reading.
    pub(crate) lines: usize,
    /// The characters of one reading, give or take a line.
    pub(crate) text: usize,
    /// The bytes of a line that is not finished, read again each time. A longer
    /// one starts from its last carriage return, or is cut there.
    pub(crate) open: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            columns: 4_096,
            lines: 5_000,
            text: 512 * 1024,
            open: 64 * 1024,
        }
    }
}

/// Where the first byte of a reading is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Start {
    /// At the start of a line.
    #[default]
    Line,
    /// In a line too long to be read whole, already given: what is left of it
    /// is passed over.
    InLine,
}

/// One line, without any control character.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) text: String,
    /// It was longer than what is kept of it.
    pub(crate) cut: bool,
}

/// What a reading gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cleaned {
    /// The lines that are finished.
    pub(crate) lines: Vec<Line>,
    /// The one that is not, as it is now. The next reading gives it again.
    pub(crate) open: Option<Line>,
    /// How many bytes are done with. The next reading starts after them.
    pub(crate) taken: usize,
    /// Where that is.
    pub(crate) next: Start,
    /// A limit stopped it before the end: there is more to read at once.
    pub(crate) more: bool,
}

/// Cleans `bytes`. When there are more of them than `limits.open`, some are
/// always done with: who reads that many never stays at the same place.
pub(crate) fn clean(bytes: &[u8], start: Start, limits: Limits) -> Cleaned {
    let mut done = Cleaned::default();
    if start == Start::InLine {
        match rest_of_line(bytes) {
            Rest::EndsAt(at) => done.taken = at,
            Rest::GoesOn(at) => {
                done.taken = at;
                done.next = Start::InLine;
                return done;
            }
        }
    }
    let mut text = 0;
    while let Some(length) = bytes[done.taken..].iter().position(|b| *b == b'\n') {
        if done.lines.len() >= limits.lines || text >= limits.text {
            done.more = true;
            return done;
        }
        let line = draw(&bytes[done.taken..done.taken + length], limits.columns);
        text += line.text.chars().count();
        done.lines.push(line);
        done.taken += length + 1;
    }
    if bytes.len() - done.taken > limits.open {
        // The last byte may be the first half of a line end.
        let before_last = &bytes[done.taken..bytes.len() - 1];
        if let Some(at) = before_last.iter().rposition(|b| *b == b'\r') {
            done.taken += at + 1;
        }
    }
    let rest = &bytes[done.taken..];
    if rest.len() > limits.open {
        let line = draw(rest, limits.columns);
        done.lines.push(Line { cut: true, ..line });
        done.taken = bytes.len() - usize::from(rest.ends_with(b"\r"));
        done.next = Start::InLine;
    } else if !rest.is_empty() {
        done.open = Some(draw(whole_characters(rest), limits.columns));
    }
    done
}

/// How many of `bytes`, the end of a file, to pass over so that what follows
/// starts with a line and gives no more lines than a reading does. `from_start`
/// says that they are the whole file.
pub(crate) fn pass_over(bytes: &[u8], from_start: bool, limits: Limits) -> usize {
    let first = if from_start {
        0
    } else {
        let after = |end: u8| bytes.iter().position(|b| *b == end).map(|at| at + 1);
        // With neither, the middle of a line is better than nothing.
        after(b'\n').or_else(|| after(b'\r')).unwrap_or_else(|| {
            let inside = |b: &&u8| (0x80..0xC0).contains(*b);
            bytes.iter().take(3).take_while(inside).count()
        })
    };
    let mut ends = (first..bytes.len()).rev().filter(|at| bytes[*at] == b'\n');
    ends.nth(limits.lines).map_or(first, |at| at + 1)
}

/// Whether `bytes` read as text: a quarter of them at most are not. An old
/// encoding of a language with accents still does, a program or an archive does
/// not.
pub(crate) fn is_text(bytes: &[u8]) -> bool {
    let bytes = whole_characters(bytes);
    let odd: usize = bytes
        .utf8_chunks()
        .map(|chunk| {
            let strange = |c: &char| {
                c.is_ascii_control()
                    && !matches!(c, '\n' | '\r' | '\t' | '\x07' | '\x08' | '\x0C' | '\x1B')
            };
            chunk.valid().chars().filter(strange).count() + chunk.invalid().len()
        })
        .sum();
    odd * 4 <= bytes.len()
}

enum Rest {
    /// What follows starts a line.
    EndsAt(usize),
    /// The line goes on after this.
    GoesOn(usize),
}

/// Where the line that `bytes` are in the middle of ends. A carriage return
/// starts it again, which is a line to show, unless it is half of a line end.
fn rest_of_line(bytes: &[u8]) -> Rest {
    let Some(at) = bytes.iter().position(|b| matches!(b, b'\n' | b'\r')) else {
        return Rest::GoesOn(bytes.len());
    };
    match (bytes[at], bytes.get(at + 1)) {
        (b'\r', None) => Rest::GoesOn(at),
        (b'\r', Some(b'\n')) => Rest::EndsAt(at + 2),
        _ => Rest::EndsAt(at + 1),
    }
}

/// `bytes` without the character that their end cuts, when it does.
fn whole_characters(bytes: &[u8]) -> &[u8] {
    let near = bytes.len().saturating_sub(3);
    let Some(at) = (near..bytes.len()).rev().find(|at| bytes[*at] >= 0xC0) else {
        return bytes;
    };
    match std::str::from_utf8(&bytes[at..]) {
        Err(error) if error.error_len().is_none() => &bytes[..at],
        _ => bytes,
    }
}

/// A line as a terminal would leave it, with a cursor that goes back and forth.
#[derive(Debug, Default)]
struct Row {
    cells: Vec<char>,
    cursor: usize,
    columns: usize,
    cut: bool,
}

impl Row {
    fn put(&mut self, c: char) {
        if self.cursor < self.columns {
            if self.cells.len() <= self.cursor {
                self.cells.resize(self.cursor + 1, ' ');
            }
            self.cells[self.cursor] = c;
        } else {
            self.cut = true;
        }
        self.cursor = self.cursor.saturating_add(1);
    }

    fn put_all(&mut self, text: &str) {
        text.chars().for_each(|c| self.put(c));
    }

    /// `ESC [ K`: to the end of the line, to its start, or all of it.
    fn erase(&mut self, what: usize) {
        match what {
            0 => {
                self.cells.truncate(self.cursor);
                // What was past the limit is gone too, unless the cursor is.
                self.cut &= self.cursor > self.columns;
            }
            1 => {
                let to = self.cells.len().min(self.cursor.saturating_add(1));
                self.cells[..to].fill(' ');
            }
            2 => {
                self.cells.clear();
                self.cut = false;
            }
            _ => {}
        }
    }

    /// Does what a code that ends with `last` asks, when it is about this line.
    fn obey(&mut self, last: char, number: Option<usize>) {
        let times = number.unwrap_or(1).max(1);
        match last {
            'K' => self.erase(number.unwrap_or(0)),
            'G' => self.cursor = times - 1,
            'C' => self.cursor = self.cursor.saturating_add(times),
            'D' => self.cursor = self.cursor.saturating_sub(times),
            _ => {}
        }
    }
}

/// Draws one line, given without its end.
fn draw(bytes: &[u8], columns: usize) -> Line {
    let text = String::from_utf8_lossy(bytes);
    let mut row = Row {
        columns,
        ..Row::default()
    };
    let mut rest = text.as_ref();
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '\x1B' => rest = code(rest, &mut row),
            '\r' => row.cursor = 0,
            '\x08' => row.cursor = row.cursor.saturating_sub(1),
            '\t' => row.cursor = (row.cursor / 8 + 1).saturating_mul(8),
            '\0'..='\x1F' => row.put(sign(c)),
            '\x7F' => row.put('\u{2421}'),
            _ if is_hidden(c) => row.put_all(&format!("<{:02x}>", u32::from(c))),
            _ => row.put(c),
        }
    }
    Line {
        text: row.cells.into_iter().collect(),
        cut: row.cut,
    }
}

/// The picture Unicode has for a control character of ASCII.
fn sign(c: char) -> char {
    char::from_u32(0x2400 + u32::from(c)).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// What a terminal may obey beyond ASCII, and what changes the order or the lines
/// of a text without being seen.
fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{80}'..='\u{9F}'
            | '\u{61C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// Reads the terminal code that starts after an escape, and gives what follows.
/// One that the line ends in the middle of is dropped whole.
fn code<'a>(text: &'a str, row: &mut Row) -> &'a str {
    let Some(kind) = text.chars().next() else {
        return text;
    };
    match kind {
        '[' => control(&text[1..], row),
        ']' | 'P' | 'X' | '^' | '_' => string(&text[1..]),
        ' '..='/' => {
            // `ESC ( B` and its like: which characters are used.
            let after = text.trim_start_matches(|c: char| (' '..='/').contains(&c));
            match after.chars().next() {
                Some('0'..='~') => &after[1..],
                _ => after,
            }
        }
        '0'..='~' => &text[1..],
        _ => {
            row.put(sign('\x1B'));
            text
        }
    }
}

/// `ESC [`, numbers, and a letter that says what to do.
fn control<'a>(text: &'a str, row: &mut Row) -> &'a str {
    let after = text.trim_start_matches(|c: char| ('0'..='?').contains(&c));
    let numbers = &text[..text.len() - after.len()];
    let last = after.trim_start_matches(|c: char| (' '..='/').contains(&c));
    let plain = last.len() == after.len();
    match last.chars().next() {
        Some(c @ '@'..='~') => {
            // `ESC [ ? ...` and what has signs in its middle are other codes.
            if plain && !numbers.starts_with(['<', '=', '>', '?']) {
                let first = numbers.split([';', ':']).next().unwrap_or_default();
                // A number too long to be one is as far as it goes.
                let number = (!first.is_empty()).then(|| first.parse().unwrap_or(usize::MAX));
                row.obey(c, number);
            }
            &last[1..]
        }
        // Not a code: what follows is text.
        _ => last,
    }
}

/// A title, a link, a picture: all that goes to the end of the code, which a
/// carriage return ends too.
fn string(text: &str) -> &str {
    let ends = |c: char| matches!(c, '\x07' | '\x18' | '\x1A' | '\x1B' | '\u{9C}' | '\r');
    let Some(at) = text.find(ends) else {
        return "";
    };
    let end = &text[at..];
    if let Some(after) = end.strip_prefix("\x1B\\") {
        return after;
    }
    // These start something of their own.
    if end.starts_with(['\x1B', '\r']) {
        return end;
    }
    let mut chars = end.chars();
    chars.next();
    chars.as_str()
}

#[cfg(test)]
mod tests;
