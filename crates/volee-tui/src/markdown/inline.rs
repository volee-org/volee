//! The signs inside a paragraph: code, bold, italic, struck, links.

use std::collections::HashMap;
use std::ops::Range;

use unicode_width::UnicodeWidthChar;

use super::copy::Mark;
use super::{Look, Say, clean};

/// How many signs may wait for their partner: the oldest is then taken as it
/// is, so that no text takes long to read.
const WAITING: usize = 32;
/// The longest address of a link, in bytes.
const LONGEST: usize = 2_048;

/// The lines of a paragraph put end to end, and where each comes from.
struct Joined {
    text: String,
    /// Where a line starts here, and in the source.
    starts: Vec<(usize, usize)>,
}

impl Joined {
    fn new(source: &str, lines: &[Range<usize>]) -> Self {
        let mut text = String::new();
        let mut starts = Vec::with_capacity(lines.len());
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                text.push('\n');
            }
            starts.push((text.len(), line.start));
            text.push_str(&source[line.clone()]);
        }
        Self { text, starts }
    }

    /// `range`, which stays on one line, in the source.
    fn source(&self, range: &Range<usize>) -> Range<usize> {
        let after = self
            .starts
            .partition_point(|(here, _)| *here <= range.start);
        let (here, there) = self.starts[after.saturating_sub(1)];
        let start = there + range.start - here;
        start..start + range.len()
    }

    /// The same for what may go on over several lines.
    fn around(&self, from: &Range<usize>, to: &Range<usize>) -> Range<usize> {
        self.source(from).start..self.source(to).end
    }
}

/// A part of the paragraph.
struct Token {
    at: Range<usize>,
    kind: Kind,
    /// What starts (1) and ends (-1) here.
    turns: Vec<(Look, i32)>,
}

enum Kind {
    Text(Look),
    /// Not shown.
    Sign,
    /// Shown, but not said by the text.
    Aside(&'static str),
}

/// A sign that may open something.
struct Open {
    token: usize,
    sign: u8,
    len: usize,
}

struct Link {
    /// Where its words end.
    close: usize,
    open: Range<usize>,
    address: Range<usize>,
    end: usize,
    /// Whether its words are its address.
    same: bool,
}

struct Parser<'a> {
    joined: &'a Joined,
    s: &'a str,
    tokens: Vec<Token>,
    waiting: Vec<Open>,
    links: Vec<Link>,
    cell: bool,
    marks: &'a mut Vec<Mark>,
    /// The backquotes that open code at a byte, and those that close it.
    code: HashMap<usize, (usize, Range<usize>)>,
    /// The `]` of each `[`.
    closes: HashMap<usize, usize>,
}

/// The words of `lines`, one list per line, without their signs.
/// In the cell of a table, `\|` is a bar.
pub(super) fn parse(
    source: &str,
    lines: &[Range<usize>],
    cell: bool,
    marks: &mut Vec<Mark>,
) -> Vec<Vec<Say>> {
    let joined = Joined::new(source, lines);
    let code = code(&joined.text);
    let closes = brackets(&joined.text, &code);
    let mut parser = Parser {
        joined: &joined,
        s: &joined.text,
        tokens: Vec::new(),
        waiting: Vec::new(),
        links: Vec::new(),
        cell,
        marks,
        code,
        closes,
    };
    parser.read();
    let tokens = parser.tokens;
    said(&joined, &tokens)
}

/// One list of words per line.
fn said(joined: &Joined, tokens: &[Token]) -> Vec<Vec<Say>> {
    let mut lines = vec![Vec::new()];
    let looks = [Look::BOLD, Look::ITALIC, Look::STRUCK, Look::LINK];
    let mut depth = [0_i32; 4];
    for token in tokens {
        for (look, turn) in &token.turns {
            if let Some(at) = looks.iter().position(|l| l == look) {
                depth[at] += turn;
            }
        }
        let own = match token.kind {
            Kind::Sign => continue,
            Kind::Aside(text) => {
                if let Some(line) = lines.last_mut() {
                    line.push(Say::aside(text));
                }
                continue;
            }
            Kind::Text(look) => look,
        };
        let look = looks
            .iter()
            .zip(depth)
            .filter(|(_, depth)| *depth > 0)
            .fold(own, |all, (look, _)| all.and(*look));
        let mut from = token.at.start;
        for (index, part) in joined.text[token.at.clone()].split('\n').enumerate() {
            if index > 0 {
                lines.push(Vec::new());
            }
            if let Some(line) = lines.last_mut() {
                say(line, joined, from..from + part.len(), look);
            }
            from += part.len() + 1;
        }
    }
    lines
}

fn say(line: &mut Vec<Say>, joined: &Joined, range: Range<usize>, look: Look) {
    let base = range.start;
    clean::runs(&joined.text[range], |at, written| {
        let here = base + at.start..base + at.end;
        let at = joined.source(&here);
        match (written, line.last_mut()) {
            (Some(text), _) => line.push(Say { text, at, look }),
            // One run with the words before it, when nothing is between.
            (None, Some(last))
                if last.look == look
                    && last.at.end == at.start
                    && last.text.len() == last.at.len() =>
            {
                last.text.push_str(&joined.text[here]);
                last.at.end = at.end;
            }
            (None, _) => line.push(Say {
                text: joined.text[here].to_owned(),
                at,
                look,
            }),
        }
    });
}

/// The code of `s`: as many backquotes on both sides, at most one line apart.
/// By where the first are: their number, and those that close.
fn code(s: &str) -> HashMap<usize, (usize, Range<usize>)> {
    let bytes = s.as_bytes();
    let mut runs: Vec<Range<usize>> = Vec::new();
    let mut lines = Vec::new();
    let mut line = 0;
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'`' {
            let end = at + bytes[at..].iter().take_while(|b| **b == b'`').count();
            runs.push(at..end);
            lines.push(line);
            at = end;
        } else {
            line += usize::from(bytes[at] == b'\n');
            at += 1;
        }
    }
    // The next run of the same length, from the end.
    let mut next = vec![None; runs.len()];
    let mut seen: HashMap<usize, usize> = HashMap::new();
    for index in (0..runs.len()).rev() {
        next[index] = seen.insert(runs[index].len(), index);
    }
    let mut found = HashMap::new();
    let mut index = 0;
    while index < runs.len() {
        match next[index] {
            Some(close) if lines[close] - lines[index] <= 1 => {
                let open = &runs[index];
                found.insert(open.start, (open.len(), runs[close].clone()));
                index = close + 1;
            }
            _ => index += 1,
        }
    }
    found
}

/// The `]` that closes each `[`, code left aside.
fn brackets(s: &str, code: &HashMap<usize, (usize, Range<usize>)>) -> HashMap<usize, usize> {
    let mut closes = HashMap::new();
    if !s.contains("](") {
        return closes;
    }
    let bytes = s.as_bytes();
    let mut open = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'`' => {
                if let Some((_, close)) = code.get(&at) {
                    at = close.end;
                    continue;
                }
            }
            b'[' => open.push(at),
            b']' => {
                if let Some(start) = open.pop() {
                    closes.insert(start, at);
                }
            }
            _ => {}
        }
        at += 1;
    }
    closes
}

fn wide(c: char) -> bool {
    c.width() == Some(2)
}

/// Whether a sign may open after `c`. A slash, a letter or a digit says that
/// it is a part of a name or of a sum.
fn may_open_after(c: Option<char>) -> bool {
    c.is_none_or(|c| {
        c.is_whitespace() || "([{<>\"'*_~|:;,!?=+-«“‘„’…\u{2013}\u{2014}·•→".contains(c) || wide(c)
    })
}

/// Whether `sign`, `len` times, may open before `c`: not a glob.
fn may_open_before(sign: u8, len: usize, c: Option<char>) -> bool {
    c.is_some_and(|c| {
        if c.is_whitespace() || char::from(sign) == c {
            return false;
        }
        let dot = c == '.' && (sign != b'*' || len > 1);
        c.is_alphanumeric() || !c.is_ascii() || dot || "\"'([{`*_~$\\<#@&+-".contains(c)
    })
}

impl Parser<'_> {
    fn push(&mut self, at: Range<usize>, kind: Kind) -> usize {
        if let (Kind::Text(look), Some(last)) = (&kind, self.tokens.last_mut())
            && let Kind::Text(before) = last.kind
            && before == *look
            && last.at.end == at.start
            && last.turns.is_empty()
        {
            last.at.end = at.end;
        } else {
            self.tokens.push(Token {
                at,
                kind,
                turns: Vec::new(),
            });
        }
        self.tokens.len() - 1
    }

    /// A token nothing is added to: it may become a sign.
    fn alone(&mut self, at: Range<usize>, kind: Kind) -> usize {
        self.tokens.push(Token {
            at,
            kind,
            turns: Vec::new(),
        });
        self.tokens.len() - 1
    }

    fn text(&mut self, at: Range<usize>) {
        // What follows a sign that waits must not be a part of it.
        let waits = self
            .waiting
            .last()
            .is_some_and(|open| open.token + 1 == self.tokens.len());
        if waits {
            self.alone(at, Kind::Text(Look::PLAIN));
        } else {
            self.push(at, Kind::Text(Look::PLAIN));
        }
    }

    fn read(&mut self) {
        let s = self.s;
        let bytes = s.as_bytes();
        let mut at = 0;
        let mut plain = 0;
        while at < bytes.len() {
            let byte = bytes[at];
            let special = matches!(byte, b'\\' | b'`' | b'*' | b'_' | b'~' | b'[' | b']' | b'!')
                || matches!(byte, b'<' | b'h');
            if !special {
                at += 1;
                continue;
            }
            // Where what is here ends, once what is before it is written.
            let end = match byte {
                b'\\' => self.escape(plain, at),
                b'`' => self.quoted(plain, at),
                b'*' | b'_' | b'~' => self.sign(plain, at),
                b'[' | b'!' => self.link(plain, at),
                b']' => self.words_end(plain, at),
                _ => self.address(plain, at),
            };
            if let Some(end) = end {
                at = end;
                plain = end;
            } else if matches!(byte, b'`' | b'*' | b'_' | b'~') {
                at += bytes[at..].iter().take_while(|b| **b == byte).count();
            } else {
                at += 1;
            }
        }
        self.before(plain, bytes.len());
    }

    fn before(&mut self, from: usize, to: usize) {
        if from < to {
            self.text(from..to);
        }
    }

    /// `\*`: the star itself. Before anything else, a backslash is one.
    fn escape(&mut self, plain: usize, at: usize) -> Option<usize> {
        let next = *self.s.as_bytes().get(at + 1)?;
        if !(b"*_`~".contains(&next) || self.cell && next == b'|') {
            return None;
        }
        self.before(plain, at);
        self.alone(at..at + 1, Kind::Sign);
        self.alone(at + 1..at + 2, Kind::Text(Look::PLAIN));
        let sign = self.joined.source(&(at..at + 1));
        let inner = sign.end..sign.end + 1;
        self.marks.push(Mark {
            outer: sign.start..inner.end,
            inner,
            signs: vec![sign],
        });
        Some(at + 2)
    }

    fn quoted(&mut self, plain: usize, at: usize) -> Option<usize> {
        let (len, close) = self.code.get(&at)?.clone();
        let mut inside = at + len..close.start;
        let text = &self.s[inside.clone()];
        // "`` `a` ``": the spaces are there for the backquotes.
        if text.starts_with(' ') && text.ends_with(' ') && !text.trim().is_empty() {
            inside = inside.start + 1..inside.end - 1;
        }
        self.before(plain, at);
        let (open, shut) = (at..inside.start, inside.end..close.end);
        self.alone(open.clone(), Kind::Sign);
        // The bar of a table is written `\|` in code too.
        while let Some(found) = self.s[inside.clone()].find("\\|").filter(|_| self.cell) {
            let bar = inside.start + found;
            self.alone(inside.start..bar, Kind::Text(Look::CODE));
            self.alone(bar..bar + 1, Kind::Sign);
            self.alone(bar + 1..bar + 2, Kind::Text(Look::CODE));
            inside.start = bar + 2;
        }
        self.alone(inside, Kind::Text(Look::CODE));
        self.alone(shut.clone(), Kind::Sign);
        self.mark(&open, &shut);
        Some(close.end)
    }

    fn mark(&mut self, open: &Range<usize>, shut: &Range<usize>) {
        let signs = vec![self.joined.source(open), self.joined.source(shut)];
        self.marks.push(Mark {
            outer: self.joined.around(open, shut),
            inner: signs[0].end..signs[1].start,
            signs,
        });
    }

    /// Stars, underscores or tildes: they close what waits, or may open.
    fn sign(&mut self, plain: usize, at: usize) -> Option<usize> {
        let s = self.s;
        let sign = s.as_bytes()[at];
        let len = s.as_bytes()[at..]
            .iter()
            .take_while(|b| **b == sign)
            .count();
        let known = match sign {
            b'*' => len <= 3,
            b'_' => len <= 2,
            _ => len == 2,
        };
        if !known {
            return None;
        }
        let end = at + len;
        let before = s[..at].chars().next_back();
        let after = s[end..].chars().next();
        let closes = before.is_some_and(|c| !c.is_whitespace() && (c != '/' || len > 1))
            && after.is_none_or(|c| !c.is_alphanumeric() || wide(c));
        if closes && let Some(opens) = self.partners(sign, len, at) {
            self.before(plain, at);
            self.close(&opens, at);
            return Some(end);
        }
        if !may_open_after(before) || !may_open_before(sign, len, after) {
            return None;
        }
        self.before(plain, at);
        // Three stars are bold, then italic inside.
        let parts: &[usize] = if len == 3 { &[2, 1] } else { &[len][..] };
        let mut from = at;
        for len in parts {
            let token = self.alone(from..from + len, Kind::Text(Look::PLAIN));
            from += len;
            if self.waiting.len() == WAITING {
                self.waiting.remove(0);
            }
            self.waiting.push(Open {
                token,
                sign,
                len: *len,
            });
        }
        Some(end)
    }

    /// Which of the signs that wait the `len` signs at `at` close, the nearest
    /// first; `None` when they are not exactly that many.
    fn partners(&mut self, sign: u8, len: usize, at: usize) -> Option<Vec<usize>> {
        let mut left = len;
        let mut upto = self.waiting.len();
        let mut found = Vec::new();
        while left > 0 {
            upto = self.waiting[..upto]
                .iter()
                .rposition(|open| open.sign == sign && open.len <= left)?;
            left -= self.waiting[upto].len;
            found.push(upto);
        }
        // `__init__` is a name: two underscores need several words.
        let inside = self.tokens[self.waiting[found[0]].token].at.end..at;
        if sign == b'_' && len == 2 && !self.s[inside].contains(char::is_whitespace) {
            self.waiting.truncate(found[0]);
            return None;
        }
        Some(found)
    }

    fn close(&mut self, opens: &[usize], at: usize) {
        let mut from = at;
        for index in opens {
            let Open { token, sign, len } = &self.waiting[*index];
            let (token, len) = (*token, *len);
            let look = match (sign, len) {
                (b'~', _) => Look::STRUCK,
                (_, 1) => Look::ITALIC,
                _ => Look::BOLD,
            };
            let shut = from..from + len;
            from += len;
            let open = self.tokens[token].at.clone();
            self.tokens[token].kind = Kind::Sign;
            self.tokens[token].turns.push((look, 1));
            let end = self.alone(shut.clone(), Kind::Sign);
            self.tokens[end].turns.push((look, -1));
            self.mark(&open, &shut);
        }
        if let Some(first) = opens.last() {
            self.waiting.truncate(*first);
        }
    }

    /// `[words](address)`, or a picture, which has a `!` before.
    fn link(&mut self, plain: usize, at: usize) -> Option<usize> {
        let s = self.s;
        let start = at + usize::from(s.as_bytes()[at] == b'!');
        let close = *self.closes.get(&start)?;
        let inside = close + 2;
        if s.as_bytes().get(close + 1) != Some(&b'(')
            // `table[index](x.y)` is code.
            || s[..at].chars().next_back().is_some_and(char::is_alphanumeric)
        {
            return None;
        }
        let mut depth = 1;
        let mut end = None;
        for (index, byte) in s[inside..].bytes().take(LONGEST).enumerate() {
            match byte {
                b'(' => depth += 1,
                b')' => depth -= 1,
                b'\n' => break,
                _ => {}
            }
            if depth == 0 {
                end = Some(inside + index);
                break;
            }
        }
        let address = inside..end?;
        let said = &s[address.clone()];
        let (first, title) = said.split_once(' ').unwrap_or((said, "\""));
        let leads = first.contains(['/', '.', ':']) || first.starts_with('#');
        if !leads || !title.starts_with(['"', '\'']) {
            return None;
        }
        let words = &s[start + 1..close];
        let same = words == said || said.strip_prefix("mailto:") == Some(words);
        self.before(plain, at);
        let token = self.alone(at..start + 1, Kind::Sign);
        self.tokens[token].turns.push((Look::LINK, 1));
        self.links.push(Link {
            close,
            open: at..start + 1,
            end: address.end + 1,
            address,
            same,
        });
        Some(start + 1)
    }

    /// The `]` of a link: its address comes after its words, always.
    fn words_end(&mut self, plain: usize, at: usize) -> Option<usize> {
        if self.links.last()?.close != at {
            return None;
        }
        let link = self.links.pop()?;
        self.before(plain, at);
        let token = self.alone(at..link.address.start, Kind::Sign);
        self.tokens[token].turns.push((Look::LINK, -1));
        let shut = link.address.end..link.end;
        let middle = at..link.address.start;
        if link.same {
            self.alone(link.address.clone(), Kind::Sign);
            self.mark(&link.open, &(at..link.end));
        } else {
            let bare = link.open.end == at;
            if !bare {
                self.alone(at..at, Kind::Aside(" ("));
            }
            self.alone(link.address.clone(), Kind::Text(Look::ASIDE));
            if !bare {
                self.alone(at..at, Kind::Aside(")"));
            }
            let signs = [&link.open, &middle, &shut].map(|sign| self.joined.source(sign));
            self.marks.push(Mark {
                outer: self.joined.around(&link.open, &shut),
                inner: signs[0].end..signs[2].start,
                signs: signs.to_vec(),
            });
        }
        self.alone(shut, Kind::Sign);
        Some(link.end)
    }

    /// A bare address, or one between `<` and `>`: its underscores are its own.
    fn address(&mut self, plain: usize, at: usize) -> Option<usize> {
        let s = self.s;
        let start = at + usize::from(s.as_bytes()[at] == b'<');
        let rest = &s[start..];
        if !(rest.starts_with("https://") || rest.starts_with("http://"))
            || s[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
        {
            return None;
        }
        let stop = |c: char| c.is_whitespace() || c.is_control() || "<>`\"*|".contains(c);
        let mut end = start + rest.find(stop).unwrap_or(rest.len());
        if start > at {
            if s.as_bytes().get(end) != Some(&b'>') {
                return None;
            }
            self.before(plain, at);
            self.alone(at..start, Kind::Sign);
            self.alone(start..end, Kind::Text(Look::LINK));
            self.alone(end..end + 1, Kind::Sign);
            self.mark(&(at..start), &(end..end + 1));
            return Some(end + 1);
        }
        let count = |end: usize, what: u8| s[start..end].bytes().filter(|b| *b == what).count();
        // What closes the sentence or the bracket around it. A run of brackets
        // is counted once, so that it takes no time.
        let open = [count(end, b'('), count(end, b'[')];
        let mut shut = [count(end, b')'), count(end, b']')];
        while let Some(last) = s[start..end].bytes().next_back() {
            let which = usize::from(last == b']');
            match last {
                b'.' | b',' | b':' | b';' | b'!' | b'?' | b'\'' | b'_' | b'~' => {}
                b')' | b']' if shut[which] > open[which] => shut[which] -= 1,
                _ => break,
            }
            end -= 1;
        }
        // Inside the words of a link, its `]` is not a part of the address.
        if let Some(link) = self.links.last() {
            end = end.min(link.close);
        }
        self.before(plain, at);
        self.alone(start..end, Kind::Text(Look::LINK));
        Some(end)
    }
}
