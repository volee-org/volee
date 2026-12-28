//! What the person writes to an agent that is no longer there.
//!
//! In INSERT the agent may go away in the middle of a sentence. Nothing tells
//! when the person sees it, so no letter is a command again until they leave by
//! a key nobody types in a text: what they write is kept in sight instead, to
//! be copied (ADR 0064).

use std::fmt;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::{LiveView, Phase};
use crate::app::App;
use crate::draw::{put, windows};
use crate::select::map;
use crate::theme::{self, bold, fg};

/// The most characters kept: more than a person writes without looking.
const MOST: usize = 20_000;

/// The lines a turn of the wheel moves.
pub(super) const TURN: usize = 3;

/// The fewest lines the text has in its window.
const LEAST: u16 = 3;

/// A text typed and pasted for an agent, that it did not get. It lives as long
/// as its view, and nothing writes it anywhere: a log has its length.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Unsent {
    text: String,
    /// There was more than is kept.
    cut: bool,
    /// The agent was reached: what was typed before this went to it.
    rest: bool,
    /// How many lines the person went back up.
    up: usize,
}

impl fmt::Debug for Unsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unsent")
            .field("characters", &self.text.chars().count())
            .field("cut", &self.cut)
            .finish_non_exhaustive()
    }
}

impl Unsent {
    /// What is typed once the agent has what came before.
    pub(super) fn of_the_rest() -> Self {
        Self {
            rest: true,
            ..Self::default()
        }
    }

    /// Adds what `key` writes, if it writes something.
    pub(super) fn key(&mut self, key: KeyEvent) {
        let chord = KeyModifiers::CONTROL | KeyModifiers::ALT;
        let held = key.modifiers.intersection(chord);
        // Both together are one key of some keyboards.
        let plain = held.is_empty() || held == chord;
        match key.code {
            KeyCode::Enter => self.add("\n"),
            KeyCode::Char('j') if held == KeyModifiers::CONTROL => self.add("\n"),
            KeyCode::Char(c) if plain => self.add(c.encode_utf8(&mut [0; 4])),
            KeyCode::Tab => self.add("\t"),
            // What it takes back is known only while all is here.
            KeyCode::Backspace if held.is_empty() && !self.cut => {
                self.text.pop();
                self.up = 0;
            }
            _ => {}
        }
    }

    /// Adds `text`, up to what is kept: never the end without the middle.
    pub(super) fn add(&mut self, text: &str) {
        self.up = 0;
        if self.cut {
            return;
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let room = MOST - self.text.chars().count();
        self.cut = text.chars().count() > room;
        self.text.extend(text.chars().take(room));
    }

    /// Moves in the lines, when not all of them are in sight.
    pub(super) fn turn(&mut self, up: bool, lines: usize) {
        self.up = if up {
            self.up.saturating_add(lines)
        } else {
            self.up.saturating_sub(lines)
        };
    }

    pub(super) fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}

/// `text` in rows of `width` columns, every blank kept: a row that goes on
/// ends with the mark that puts it back in one piece when it is copied.
fn rows(text: &str, width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let line = line
            .replace('\t', "    ")
            .replace(|c: char| c.is_control(), " ");
        // One of the text's own would join what is not one line.
        let mut rest = line.trim_end_matches([map::SPACE, map::CUT]);
        loop {
            // Of the whole, as it is drawn: a character may widen the one
            // before it, `❤️` for one.
            let ends = rest.char_indices().map(|(at, c)| at + c.len_utf8());
            let mut fits = 0;
            for end in ends {
                if rest[..end].width() > width {
                    break;
                }
                fits = end;
            }
            if fits == rest.len() {
                rows.push(rest.to_owned());
                break;
            }
            // A row takes one character at least.
            let mut inside = rest.char_indices().map(|(at, _)| at);
            let first = inside.find(|at| *at > 0 && parts(rest, *at));
            let first = first.unwrap_or(rest.len());
            let end = (first..=fits).rev().find(|at| parts(rest, *at));
            let end = end.unwrap_or(first);
            if end == rest.len() {
                rows.push(rest.to_owned());
                break;
            }
            let (row, mark, next) = split(rest, end);
            rows.push(format!("{row}{mark}"));
            rest = next;
        }
    }
    rows
}

/// Whether `line` can be cut at `at`: between two characters, and not inside
/// one made of several.
fn parts(line: &str, at: usize) -> bool {
    const JOINER: char = '\u{200d}';
    line.is_char_boundary(at)
        && !line[..at].ends_with(JOINER)
        && line[at..]
            .chars()
            .next()
            .is_none_or(|c| c.width() != Some(0))
}

/// Cuts `line` at `end` or before it: at a blank between two words, which the
/// mark stands for, else between two characters that are no blanks.
fn split(line: &str, end: usize) -> (&str, char, &str) {
    let blank = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let ends = |at: usize| !blank(line[..at].chars().next_back());
    let starts = |at: usize| !blank(line[at..].chars().next());
    let cuts = || line.char_indices().map(|(at, _)| at).rev();
    let space = cuts()
        .skip_while(|at| *at > end)
        .find(|at| *at > 0 && line[*at..].starts_with(' ') && ends(*at) && starts(at + 1));
    if let Some(at) = space {
        return (&line[..at], map::SPACE, &line[at + 1..]);
    }
    let inside = cuts()
        .skip_while(|at| *at > end)
        .find(|at| *at > 0 && ends(*at) && starts(*at) && parts(line, *at));
    let at = inside.unwrap_or(end);
    (&line[..at], map::CUT, &line[at..])
}

impl App {
    /// A key once the agent went away under the person's fingers: text, but for
    /// `esc` and the back key.
    pub(super) fn unsent_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Esc {
            self.leave_view(key);
            return;
        }
        // The key that opens what waits is in no text.
        if self.opens_asks(key) {
            self.open_asks();
            return;
        }
        let page = usize::from(self.half_a_view());
        let Some(view) = &mut self.live else {
            return;
        };
        match key.code {
            KeyCode::Up => view.text.turn(true, 1),
            KeyCode::Down => view.text.turn(false, 1),
            KeyCode::PageUp => view.text.turn(true, page),
            KeyCode::PageDown => view.text.turn(false, page),
            _ => view.text.key(key),
        }
    }

    /// How the agent of `view` is opened again once the view is closed, when it
    /// can be.
    pub(super) fn opens_again(&self, view: &LiveView, most: usize) -> Option<String> {
        // Where there is no view, `↵` would only say so again.
        if self.setup.is_some() || matches!(view.phase, Phase::Elsewhere(_)) {
            return None;
        }
        let session = view.goes_on.as_deref().unwrap_or(view.agent_session());
        let resumes = self.snapshot.again.iter();
        if resumes
            .filter(|one| one.possible())
            .any(|one| one.session_id == session)
        {
            return Some("A resumes it".to_owned());
        }
        let agent = self.agent(session)?;
        (agent.alive || agent.background).then(|| {
            if self.selected.as_deref() == Some(session) {
                "↵ opens it again".to_owned()
            } else {
                format!("↵ on {} opens it again", crate::draw::fit(&view.name, most))
            }
        })
    }
}

/// What the window says over the text: the title, and why.
fn title(view: &LiveView) -> Option<(&'static str, &str)> {
    Some(match &view.phase {
        Phase::Left(why) => ("the agent left the pane", why),
        Phase::Gone(why) if view.own => ("the program ended", why),
        Phase::Gone(why) => ("the pane is gone", why),
        Phase::Unreachable(why) => ("cannot read this pane", why),
        Phase::Elsewhere(why) => ("no view of this agent", why),
        Phase::Opening | Phase::Live => return None,
    })
}

/// What it says under the text: what is missing of it.
fn missing(text: &Unsent, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    if text.cut {
        lines.push(format!(
            "Cut: only the first {MOST} characters are kept, nothing after them."
        ));
    }
    if text.rest {
        lines.extend(windows::wrap(
            "What you typed just before it went may be lost too: volee cannot tell.",
            width,
        ));
    }
    lines
}

/// Writes `lines` from the row `y`, above the last row of `inside`; returns
/// the row after them.
fn write(buffer: &mut Buffer, inside: Rect, y: u16, lines: &[String], style: Style) -> u16 {
    let ys = y..inside.bottom().saturating_sub(1);
    for (line, y) in lines.iter().zip(ys) {
        let columns = inside.width.saturating_sub(4);
        put(buffer, inside.x + 2, y, columns, line, style);
    }
    y.saturating_add(count(lines))
}

fn count(lines: &[String]) -> u16 {
    u16::try_from(lines.len()).unwrap_or(u16::MAX)
}

/// The window of a text whose agent went away: why, and the text.
pub(super) fn draw(view: &mut LiveView, buffer: &mut Buffer, body: Rect) {
    let Some((title, why)) = title(view) else {
        return;
    };
    let width = body.width.saturating_sub(4).min(76);
    let inner = usize::from(width.saturating_sub(6));
    let text = rows(&view.text.text, inner);
    let written = !view.text.is_empty();
    let mut above = windows::wrap(why, inner);
    let below = missing(&view.text, inner);
    // A blank line, what the text is, and the keys. The reason gives way
    // before the text does.
    let fixed = count(&below).saturating_add(3);
    let most = body.height.saturating_sub(4);
    let least = LEAST.min(count(&text));
    above.truncate(usize::from(most.saturating_sub(fixed + least)));
    let fixed = fixed + count(&above);
    let asked = fixed.saturating_add(count(&text).max(LEAST));
    let inside = windows::window(buffer, body, width, asked, title);
    windows::foot(
        buffer,
        inside,
        if written {
            "esc closes, and this text goes with it"
        } else {
            "esc closes"
        },
    );
    let height = inside.height.saturating_sub(fixed);
    let hidden = text.len().saturating_sub(usize::from(height));
    view.text.up = view.text.up.min(hidden);
    let first = hidden - view.text.up;
    let says = if hidden > 0 {
        let below = view.text.up;
        format!("Not sent, select it to copy it:   {first} lines above, {below} below   ↑ ↓")
    } else if written {
        "Not sent, select it to copy it:".to_owned()
    } else {
        "What you type now is not sent: it stays here.".to_owned()
    };
    let y = write(buffer, inside, inside.y, &above, fg(theme::TEXT));
    let y = write(buffer, inside, y + 1, &[says], bold(theme::YELLOW));
    write(buffer, inside, y + height, &below, fg(theme::DIM));
    let columns = inside.width.saturating_sub(4);
    let room = Rect::new(inside.x + 2, y, columns, height);
    // A panel of its own: a selection takes the text and nothing else.
    if written && height > 0 {
        map::bare(room);
    }
    for (words, y) in text[first..].iter().zip(room.y..room.bottom()) {
        put(buffer, room.x, y, columns, words, fg(theme::TEXT));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows as they are, and the text they are again once put together.
    fn cut(text: &str, width: usize) -> (Vec<String>, String) {
        let rows = rows(text, width);
        let whole: String = rows
            .iter()
            .map(|row| match map::unmarked(row) {
                (row, Some(map::Joint::Space)) => format!("{row} "),
                (row, Some(_)) => row.to_owned(),
                (row, None) => format!("{row}\n"),
            })
            .collect();
        let shown = rows.iter().map(|r| map::unmarked(r).0.to_owned());
        (shown.collect(), whole.trim_end_matches('\n').to_owned())
    }

    #[test]
    fn a_text_is_cut_in_rows_that_are_one_again() {
        for text in [
            "",
            "short",
            "a line that is longer than the row it has",
            "    indented, and  two blanks  here and   there, as it was pasted",
            "0123456789012345678901234567890",
            "漢字漢字漢字漢字漢字 漢字漢字",
            "one\n\ntwo",
            "❤️❤️❤️ ❤️❤️❤️❤️❤️❤️❤️ a❤️b❤️c❤️ 👩‍👩‍👧👩‍👩‍👧 e\u{301}te\u{301}e\u{301}te\u{301}",
        ] {
            for width in [3, 4, 5, 9, 12, 40] {
                let (rows, whole) = cut(text, width);
                assert_eq!(whole, text, "{width}: {rows:?}");
                let fits = |row: &String| row.width() <= width;
                assert!(rows.iter().all(fits), "{width}: {rows:?}");
            }
        }
        // It ends, in no room at all too, and with nothing but blanks.
        for width in [0, 1, 3] {
            assert!(rows("a 漢 b", width).len() >= 3);
            assert!(rows(&" ".repeat(20), width).len() > 5);
        }
    }

    #[test]
    fn only_so_much_is_kept_and_never_the_end_without_the_middle() {
        let mut unsent = Unsent::default();
        unsent.add(&"é".repeat(MOST - 2));
        unsent.add("abcd");
        assert!(unsent.cut);
        assert!(unsent.text.ends_with("éab"));
        assert_eq!(unsent.text.chars().count(), MOST);
        unsent.add("later");
        unsent.key(KeyCode::Backspace.into());
        unsent.key(KeyCode::Char('x').into());
        assert!(unsent.text.ends_with("éab"));
        // Exactly full is not cut.
        let mut unsent = Unsent::default();
        unsent.add(&"a".repeat(MOST));
        assert!(!unsent.cut);
    }

    #[test]
    fn a_log_never_has_the_text() {
        let mut unsent = Unsent::default();
        unsent.add("my secret");
        let said = format!("{unsent:?}");
        assert!(!said.contains("secret") && said.contains('9'), "{said}");
    }
}
