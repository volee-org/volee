//! What two agents wrote to each other, in the place of the story: one bubble
//! under the other, with what the person wrote to them. `esc` goes back.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use volee_proto::between::{AgentMessage, Party};
use volee_proto::letters::Letter;

use super::Click;
use super::bubbles::{self, Row, Shown, bubble, flat, from_you, report};
use super::spans::{cut, soft, span, width, write, write_right};
use super::steps::same;
use crate::act::Mode;
use crate::app::{App, Effect};
use crate::talk::Page;
use crate::theme::{self, badge, bold, fg};

/// The widest a conversation gets.
const WIDEST: u16 = 112;
/// The lines `ctrl-d` and `ctrl-u` move by.
const TURN: u16 = 10;

/// One thing said in a conversation.
enum Said<'a> {
    /// The message at this place of the page, or one that left it.
    Message(&'a AgentMessage, Option<usize>),
    Letter(&'a Letter),
}

impl Said<'_> {
    fn at(&self) -> i64 {
        match self {
            Self::Message(message, _) => message.at,
            Self::Letter(letter) => letter.created_at,
        }
    }
}

impl App {
    /// Opens the conversation of the message `id`, on it.
    pub(crate) fn open_conversation(&mut self, id: &str) {
        let Some(page) = &self.talk.page else {
            return;
        };
        let place = page.said.messages.iter().position(|m| m.id == id);
        if let Some(place) = place {
            let mode = crate::talk::whole(page, place);
            self.act.scroll = 0;
            self.act.mode = mode;
            self.talk.found = false;
            self.talk.other = false;
        }
    }

    /// Whether the window of a message is a conversation: the film of the
    /// birds opens its messages alone.
    pub(crate) fn conversing(&self) -> bool {
        self.talking() && matches!(self.act.mode, Mode::Message { .. })
    }

    /// Who the conversation writes to, and who else it could.
    fn readers(&self) -> Vec<&Party> {
        let Mode::Message { message, .. } = &self.act.mode else {
            return Vec::new();
        };
        let both = [&message.from, &message.to];
        let known = |party: &&Party| {
            let id = party.session_id.as_deref();
            id.is_some_and(|id| self.agent(id).is_some())
        };
        let mut known: Vec<&Party> = both.into_iter().filter(known).collect();
        if self.talk.other {
            known.reverse();
        }
        known
    }

    /// A key of a conversation; `None` for one that any window of text takes.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn conversation_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        if !self.conversing() {
            return None;
        }
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('d') if control => {
                self.act.scroll = self.act.scroll.saturating_add(TURN);
            }
            KeyCode::Char('u') if control => {
                self.act.scroll = self.act.scroll.saturating_sub(TURN);
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.close();
                return Some(self.turn_to(false));
            }
            _ if !key.modifiers.is_empty() => return None,
            KeyCode::Char('i') => {
                match self.readers().first().and_then(|p| p.session_id.clone()) {
                    Some(session) => self.write_to_agent(&session),
                    None => self.say("Neither of them is listed: volee cannot write.".into()),
                }
                self.hold_unless_it_writes();
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l') => {
                self.talk.other = !self.talk.other && self.readers().len() > 1;
            }
            _ => return None,
        }
        Some(None)
    }

    /// The keys of a conversation, each with its rank.
    pub(crate) fn conversation_keys(&self) -> Vec<(u8, String)> {
        let mut keys = vec![
            (1, "↑↓ scroll".to_owned()),
            (3, "ctrl-d ctrl-u faster".to_owned()),
        ];
        let readers = self.readers();
        if let Some(party) = readers.first() {
            keys.push((1, format!("i write to {}", cut(&flat(&party.name), 24))));
        }
        if let Some(other) = readers.get(1) {
            let words = format!("h l to {} instead", cut(&flat(&other.name), 24));
            keys.push((2, words));
        }
        if self.can_undo() {
            keys.push((1, "u undo".to_owned()));
        }
        keys.push((0, "esc back to the story".to_owned()));
        keys
    }
}

/// When something was said, with its day when it is another one.
fn when(day: &str, today: &str, time: &str) -> String {
    if day == today {
        time.to_owned()
    } else {
        format!("{day} {time}")
    }
}

/// All the lines, and the first one of `message`.
fn lines_of(app: &App, page: &Page, message: &AgentMessage, width: u16) -> (Vec<Row>, usize) {
    let (a, b) = (&message.from, &message.to);
    let between = |m: &AgentMessage| {
        (same(&m.from, a) && same(&m.to, b)) || (same(&m.from, b) && same(&m.to, a))
    };
    let places = page.said.messages.iter().enumerate();
    let mut said: Vec<Said> = places
        .filter(|(_, m)| between(m))
        .map(|(place, m)| Said::Message(m, Some(place)))
        .collect();
    if !page.said.messages.iter().any(|m| m.id == message.id) {
        said.push(Said::Message(message, None));
    }
    let letters = [a, b].into_iter().filter_map(|party| {
        let agent = app.agent(party.session_id.as_deref()?)?;
        agent.letter.as_ref().filter(|letter| letter.from.is_none())
    });
    said.extend(letters.map(Said::Letter));
    said.sort_by_key(Said::at);
    let today = page.today(app.now);
    let mut rows = Vec::new();
    let mut found = 0;
    for one in said {
        let shown = Shown {
            from: 0,
            to: width,
            on: matches!(one, Said::Message(m, _) if m.id == message.id),
            most: usize::MAX,
        };
        if shown.on {
            found = rows.len();
        }
        rows.extend(match one {
            Said::Letter(letter) => {
                let at = letter.created_at;
                let at = when(&page.day_at(at), &today, &page.clock(at));
                from_you(app, letter, &at, shown)
            }
            Said::Message(m, _) if m.by_volee => report(m, shown),
            Said::Message(m, Some(place)) => {
                let at = when(&page.day(place), &today, &page.time(place));
                bubble(app, m, &at, shown)
            }
            Said::Message(m, None) => bubble(
                app,
                m,
                &when(&page.day_at(m.at), &today, &page.clock(m.at)),
                shown,
            ),
        });
        rows.push(Row::default());
    }
    rows.pop();
    (rows, found)
}

/// Draws the conversation of `message` in `area`.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect, message: &AgentMessage) {
    if area.height < 5 || area.width < 12 {
        return;
    }
    let page = app.talk.page.clone().unwrap_or_default();
    let wide = area.width.min(WIDEST);
    let area = Rect {
        x: area.x + (area.width - wide) / 2,
        width: wide,
        ..area
    };
    crate::select::map::bare(area);
    let back = [
        span("esc", bold(theme::LAVENDER)),
        span(" the story", fg(theme::DIM)),
    ];
    let used = u16::try_from(width(&back) + 2).unwrap_or(u16::MAX);
    let title = format!("{} ⇄ {}", flat(&message.from.name), flat(&message.to.name));
    let title = cut(&title, usize::from(wide.saturating_sub(used)));
    let title = [span(title, bold(theme::TEXT))];
    write(buffer, area.x, area.y, area.right() - used, &title);
    write_right(buffer, area.right(), area.y, &back);
    let above = if area.height > 12 { 2 } else { 1 };
    let text = Rect {
        y: area.y + above,
        height: area.height - above - 2,
        ..area
    };
    let (lines, found) = lines_of(app, &page, message, text.width - 1);
    let last = lines.len().saturating_sub(text.height.into());
    let skip = if app.talk.found {
        usize::from(app.act.scroll)
    } else {
        found.saturating_sub(1)
    };
    let skip = skip.min(last);
    app.talk.found = true;
    // Scrolled past the end, the next `k` moves at once.
    app.act.scroll = u16::try_from(skip).unwrap_or(u16::MAX);
    let tabs = app.inbox.hits.len();
    bubbles::draw(app, buffer, text, &lines, skip);
    // A click on a bubble does nothing: they are all open.
    app.inbox.hits.truncate(tabs);
    let rule = text.bottom();
    for x in area.left()..area.right() {
        buffer[(x, rule)]
            .set_symbol("─")
            .set_style(fg(theme::FAINT));
    }
    let strip = Rect::new(text.x, rule + 1, text.width, 1);
    let reader = app.readers().first().map(|party| Party::clone(party));
    let words = match &reader {
        Some(party) => vec![
            span(" i ", badge(theme::LAVENDER)),
            span("  Write to ", soft()),
            span(flat(&party.name), bold(bubbles::color(app, party))),
        ],
        None => vec![span("Neither of them is listed any more.", fg(theme::DIM))],
    };
    write(buffer, strip.x, strip.y, strip.right(), &words);
    if reader.is_some() {
        app.inbox.hits.push((strip, Click::Write));
    }
}
