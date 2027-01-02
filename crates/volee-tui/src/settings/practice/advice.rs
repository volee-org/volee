//! An advice, in the interface (ADR 0079, section 4): one part of the row of
//! notices, and the window `!` opens from any agent, with its three answers.
//!
//! The daemon chose it and decides everything: this only shows it, and carries
//! the answer. "yes" acts at once: an advice only ever offers what the practice
//! would do by itself.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;
use volee_core::practice::{Scope, Subject, find};
use volee_proto::practice::{Advice, Answer, AnswerParams};

use super::super::draw::paragraph;
use super::Ask;
use crate::app::{App, Effect, Overlay};
use crate::draw::windows::{keys, open_at};
use crate::theme::{self, bold, fg};

/// The key that opens the advice, said on its line.
pub(crate) const KEY: char = '!';

/// The fewest columns of "why" worth showing.
const WHY_AT_LEAST: usize = 12;

fn cut(words: &str, width: usize) -> String {
    if words.width() <= width {
        return words.to_owned();
    }
    let mut out = String::new();
    for ch in words.chars() {
        if out.width() + 1 >= width {
            break;
        }
        out.push(ch);
    }
    format!("{}…", out.trim_end())
}

/// The advice in `room` columns: what was seen, with its number, always; why,
/// as far as there is room; and the key. The why is shortened first.
pub(crate) fn line(advice: &Advice, room: usize) -> String {
    let head = format!("advice: {}", advice.seen);
    let key = format!(" · {KEY} answers");
    let left = room.saturating_sub(head.width() + key.width() + 3);
    if left < WHY_AT_LEAST {
        return format!("{head}{key}");
    }
    format!("{head} · {}{key}", cut(&advice.why, left))
}

/// Where "always" applies, in words.
fn scope(scope: &Scope) -> String {
    match scope {
        Scope::All => "everything".to_owned(),
        Scope::Project(name) => format!("the project {name}"),
        Scope::Mission(name) => format!("the mission {name}"),
    }
}

/// What kind of subject a refusal is counted for.
fn subject(subject: &Subject) -> &'static str {
    match subject {
        Subject::Agent(_) => "this agent",
        Subject::Project(_) => "this project",
        Subject::Account => "your account",
        Subject::Mission(_) => "this mission",
    }
}

impl App {
    /// `!`: opens the advice that is said, whatever agent is selected.
    pub(crate) fn open_advice(&mut self) {
        match &self.snapshot.practice.advice {
            Some(advice) => self.overlay = Some(Overlay::Advice(advice.clone())),
            None => self.say("no advice is said now".to_owned()),
        }
    }

    /// The keys of the window.
    pub(crate) fn advice_key(&mut self, advice: Box<Advice>, code: KeyCode) -> Option<Effect> {
        let answer = match code {
            KeyCode::Char('y') if advice.yes.is_some() => Answer::Yes,
            KeyCode::Char('n') => Answer::NotNow,
            KeyCode::Char('a') => Answer::Always,
            KeyCode::Esc | KeyCode::Char('q') => {
                self.overlay = None;
                return None;
            }
            _ => {
                self.overlay = Some(Overlay::Advice(advice));
                return None;
            }
        };
        self.overlay = None;
        self.note = Some(match answer {
            Answer::Yes => "advice: yes. The Journal says what was done".to_owned(),
            Answer::NotNow => {
                "advice: not now. A second \"not now\" for the same subject ends it".to_owned()
            }
            Answer::Always => format!(
                "advice: always, for {}. The settings (,) change it",
                scope(&advice.always)
            ),
        });
        // It is answered: it leaves the row before the next snapshot says so.
        self.snapshot.practice.advice = None;
        let params = AnswerParams {
            id: advice.id.clone(),
            answer,
        };
        Some(Effect::Practice(match advice.does.clone() {
            Some(does) if answer != Answer::NotNow => Ask::Does(params, does),
            _ => Ask::Answer(params),
        }))
    }
}

/// The window, over `area`.
pub(crate) fn draw(advice: &Advice, buffer: &mut Buffer, area: Rect) {
    let width = 76.min(area.width.saturating_sub(2));
    let height = 15.min(area.height.saturating_sub(2));
    let at = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    let inside = open_at(buffer, at, " advice ");
    if inside.width < 24 || inside.height < 8 {
        return;
    }
    let mut room = Rect::new(
        inside.x + 2,
        inside.y + 1,
        inside.width - 4,
        inside.height.saturating_sub(3),
    );
    let mut say = |words: &str, style, gap: u16| {
        let took = paragraph(buffer, room, words, 2, style) + gap;
        let took = took.min(room.height);
        room.y += took;
        room.height -= took;
    };
    let name = find(&advice.practice).map_or(advice.practice.as_str(), |practice| practice.name);
    say(&format!("About {}", advice.about), bold(theme::LAVENDER), 0);
    say(&format!("practice: {name}"), fg(theme::FAINT), 1);
    say(&format!("Seen: {}.", advice.seen), fg(theme::TEXT), 0);
    say(&format!("Why: {}.", advice.why), fg(theme::TEXT), 1);
    let place = scope(&advice.always);
    match &advice.yes {
        Some(does) => say(&format!("y  yes: volee {does}."), fg(theme::DIM), 0),
        None => say(
            "Nothing is left to do for this one: it already happened.",
            fg(theme::DIM),
            0,
        ),
    }
    say(
        &format!("a  always: volee looks after it by itself, for {place}."),
        fg(theme::DIM),
        0,
    );
    say(
        &format!(
            "n  not now: a second one for {} ends this advice.",
            subject(&advice.subject)
        ),
        fg(theme::DIM),
        0,
    );
    let y = inside.bottom() - 1;
    let words = if advice.yes.is_some() {
        "y yes   n not now   a always   esc later"
    } else {
        "a always   n not now   esc later"
    };
    keys(buffer, inside.x + 2, y, inside.width - 4, words);
}
