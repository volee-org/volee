//! What waits for the person while they are in an agent's view: the red badge
//! of the bottom line, and the window its key opens over the conversation. What
//! it shows and its keys are those of Messages (`messages::answer`); here is
//! what is about being over something else.
//!
//! The window never opens by itself and never closes by itself: only the
//! person's own keys do, so a key meant for the agent never answers a
//! request, and one meant for a request never reaches the agent. The keys that
//! follow the closing at once are dropped: they were meant for the window.

use std::collections::{BTreeMap, BTreeSet};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use unicode_width::UnicodeWidthStr;
use volee_core::chord::{Chord, ChordKey};
use volee_proto::ui::DecisionKind;

use crate::act::{Act, Kept, Mode};
use crate::app::{App, Effect, Overlay, Status};
use crate::draw::{put, windows};
use crate::live::{LiveView, ViewMode, is};
use crate::messages::{fitted, for_you, outbox::Way, request};
use crate::theme::{self, fg};

/// How long the name of who just asked stays beside the badge.
const NEWS_MS: i64 = 6_000;
/// How long after the window closed a key is still taken for one of its own.
const LATE_MS: i64 = 300;
/// How long after the last request left its key still opens the window, which
/// says so: what is typed next was meant for it.
const LINGER_MS: i64 = 2_000;

/// How long an agent whose request was just answered may still be said to ask:
/// what Claude Code lists of it is older than the answer.
const ANSWERED_MS: i64 = 5_000;

/// One request that waits for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    /// The held request, or who asks when volee does not hold it.
    id: String,
    session: String,
    name: String,
    /// `question`, `permission`, or that it waits for the person.
    what: &'static str,
}

#[cfg(test)]
impl Ask {
    pub(crate) fn is_of(&self, session: &str) -> bool {
        self.session == session
    }
}

/// The window, while it is open.
#[derive(Clone, Debug, Default)]
pub(crate) struct Asks {
    /// The line of the request in it, as in Messages.
    on: Option<String>,
    /// What the keys acted on before, given back at the end.
    kept: Kept,
    /// Why a request left, or why a key did nothing.
    said: Option<String>,
    /// The lines it had last: it does not shrink under the person's eyes.
    rows: u16,
}

impl Asks {
    /// The line of the request in it.
    pub(crate) fn line(&self) -> Option<&str> {
        self.on.as_deref()
    }

    /// Shows the request on `line`.
    pub(crate) fn turn_to(&mut self, line: Option<String>) {
        self.on = line;
    }

    /// Says `words` in it, until the next key.
    pub(crate) fn tell(&mut self, words: String) {
        self.said = Some(words);
    }
}

/// What the badge remembers from one snapshot to the next.
#[derive(Clone, Debug, Default)]
pub(crate) struct Watch {
    /// The requests already seen in this view.
    known: Option<BTreeSet<String>>,
    /// Who has a held request, and whose has just left, until when.
    held: BTreeSet<String>,
    answered: BTreeMap<String, i64>,
    /// Who asked last, and until when it is said.
    news: Option<(String, i64)>,
    /// When something last waited.
    waited: Option<i64>,
    /// When the window closed, and whether by a key that only leaves.
    closed: Option<(i64, bool)>,
    /// Where the badge is, for a click.
    pub(crate) at: Option<Rect>,
}

impl App {
    /// What the screen says to press to open the window: the chord the person
    /// set, else `n`, after the key that leaves INSERT where that is needed.
    /// Empty where no key does.
    pub(crate) fn asks_opener(&self) -> String {
        let chosen = self.act.settings.requests.parse::<Chord>().ok();
        if let Some(chord) = chosen.filter(|chord| chord.ctrl || chord.alt) {
            return chord.to_string();
        }
        if self.live.as_ref().is_some_and(LiveView::bereft) {
            // Every letter is text there.
            String::new()
        } else if self.live.as_ref().is_some_and(LiveView::typing) {
            format!("{} n", self.back_key())
        } else {
            "n".to_owned()
        }
    }

    /// The key that opens the window in one press, in INSERT too: the chord
    /// the person set. Without one it is the function key of before 0.27,
    /// shown nowhere, for this version still.
    pub(crate) fn requests_key(&self) -> Chord {
        self.act.settings.requests.parse().unwrap_or_else(|_| {
            let f = |n| Chord {
                ctrl: false,
                alt: false,
                key: ChordKey::F(n),
            };
            // `f2`, unless it already leaves the view.
            if self.back_key() == f(2) { f(3) } else { f(2) }
        })
    }

    /// The session in front of the person on a screen that covers the views,
    /// where the badge says what waits: an agent's, or none among the birds.
    fn in_front(&self) -> Option<&str> {
        match &self.live {
            Some(view) => Some(view.agent_session()),
            None => self.aviary.on.then_some(""),
        }
    }

    /// The questions and permissions that wait for the person while they are
    /// in a view, the oldest first: not those of the agent in front of them,
    /// nor a question its lead has first (ADR 0031).
    pub(crate) fn asks_waiting(&self) -> Vec<Ask> {
        let Some(front) = self.in_front() else {
            return Vec::new();
        };
        if self.setup.is_some() {
            return Vec::new();
        }
        let lead_has = |id: &str| {
            let until = self.snapshot.lead_first.get(id);
            until.is_some_and(|until| *until > self.now)
        };
        let held = self
            .cards()
            .filter(|card| card.session_id != front && !lead_has(&card.id))
            .filter(|card| !self.answered_here(&card.id))
            .map(|card| Ask {
                id: card.id.clone(),
                session: card.session_id.clone(),
                name: self.agent(&card.session_id).map_or_else(
                    || {
                        let short = || card.session_id.chars().take(8).collect();
                        card.asked_by.clone().unwrap_or_else(short)
                    },
                    Self::name,
                ),
                what: match card.kind {
                    DecisionKind::Question => "question",
                    DecisionKind::Permission => "permission",
                },
            });
        // Those volee does not hold are asked in the agent's own terminal.
        let elsewhere = self.snapshot.agents.iter().filter_map(|agent| {
            if !(agent.alive || agent.waits_for_person.is_some())
                || agent.session_id == front
                || self.decision(&agent.session_id).is_some()
                || self.just_answered(&agent.session_id)
            {
                return None;
            }
            let what = match self.own_status(agent) {
                Status::Question => "question",
                Status::Permission => "permission",
                Status::InWords { declared: false } => "seems to wait for you",
                Status::Interrupted => "interrupted",
                // Nothing volee can show, for the last one, but the person is
                // waited for there.
                Status::InWords { declared: true } | Status::Waiting => "waits for you",
                _ => return None,
            };
            Some(Ask {
                id: agent.session_id.clone(),
                session: agent.session_id.clone(),
                name: Self::name(agent),
                what,
            })
        });
        // A launch that waits holds nobody: it is on a line of its own, also when who
        // launched it is in front.
        let launches = self.snapshot.beside.iter().map(|waiting| {
            let line = crate::messages::beside_line(waiting.id);
            Ask {
                id: line.clone(),
                session: line,
                name: waiting.by.spoken(),
                what: "another subject?",
            }
        });
        held.chain(elsewhere).chain(launches).collect()
    }

    /// The lines of the window: those of what waits, then the opinions, as in
    /// Messages.
    pub(crate) fn asks_lines(&self) -> Vec<String> {
        let Some(front) = self.in_front() else {
            return Vec::new();
        };
        let mut lines: Vec<String> = Vec::new();
        for ask in self.asks_waiting() {
            if !lines.contains(&ask.session) && self.item(&ask.session).is_some() {
                lines.push(ask.session);
            }
        }
        let opinions = self
            .opinions
            .iter()
            .filter(|card| card.session_id.as_deref() != Some(front) || front.is_empty());
        let opinions = opinions.map(|card| crate::messages::opinion_numbered(card.id));
        lines.extend(opinions.filter(|line| !self.answered_here(line)));
        lines
    }

    fn just_answered(&self, session: &str) -> bool {
        let until = self.watch.answered.get(session);
        until.is_some_and(|until| *until > self.now)
    }

    /// Notes what arrived and what left since the last look. Called at each
    /// snapshot and each drawing.
    pub(crate) fn watch_asks(&mut self) {
        if self.in_front().is_none() {
            let closed = self.watch.closed;
            self.watch = Watch {
                closed,
                ..Watch::default()
            };
            return;
        }
        let held: BTreeSet<String> = self.cards().map(|c| c.session_id.clone()).collect();
        let until = self.now + ANSWERED_MS;
        let left = self.watch.held.difference(&held);
        let left: Vec<_> = left.map(|session| (session.clone(), until)).collect();
        self.watch.answered.extend(left);
        self.watch.answered.retain(|_, until| *until > self.now);
        self.watch.held = held;
        let waiting = self.asks_waiting();
        if !waiting.is_empty() {
            self.watch.waited = Some(self.now);
        }
        if let Some(known) = &self.watch.known
            && let Some(ask) = waiting.iter().rev().find(|ask| !known.contains(&ask.id))
        {
            let words = format!("{}: {}", ask.name, ask.what);
            self.watch.news = Some((words, self.now + NEWS_MS));
        }
        if waiting.is_empty() || self.watch.news.as_ref().is_some_and(|n| n.1 <= self.now) {
            self.watch.news = None;
        }
        self.watch.known = Some(waiting.iter().map(|ask| ask.id.clone()).collect());
        // The line under the cursor left: another took its place, and a key on
        // its way was not meant for it.
        if self.asks.is_some() && self.flown().is_none() {
            let lines = self.asks_lines();
            if let Some(asks) = &mut self.asks
                && !lines.iter().any(|line| Some(line) == asks.on.as_ref())
            {
                asks.on = lines.into_iter().next();
                self.arm();
            }
        }
    }

    /// Who just asked, for a few seconds.
    pub(crate) fn asks_news(&self) -> Option<&str> {
        self.watch.news.as_ref().map(|news| news.0.as_str())
    }

    /// Whether the badge changes with time alone.
    pub(crate) fn asks_move(&self) -> bool {
        self.in_front().is_some()
            && (self.watch.news.is_some()
                || !self.watch.answered.is_empty()
                || self
                    .snapshot
                    .lead_first
                    .values()
                    .any(|until| *until > self.now))
    }

    /// Whether `key` opens the window now: only while the badge is shown, or
    /// just was.
    pub(crate) fn opens_asks(&self, key: KeyEvent) -> bool {
        is(self.requests_key(), key)
            && (!self.asks_lines().is_empty()
                || self
                    .watch
                    .waited
                    .is_some_and(|at| self.now - at < LINGER_MS))
    }

    pub(crate) fn open_asks(&mut self) {
        // `n` may be the first letter of a word that has a `y`.
        self.hold_the_rest();
        let on = self.asks_lines().into_iter().next();
        let kept = self.act.put_aside();
        self.asks = Some(Asks {
            on,
            kept,
            ..Asks::default()
        });
        // It may have been the selection under the view for a while: here nobody
        // read it yet.
        self.inbox.read_again();
        self.act.armed = None;
        self.arm();
    }

    /// Back to the agent, by `key`: its keys are its own again in a moment.
    pub(crate) fn close_asks(&mut self, key: KeyEvent) {
        if let Some(asks) = self.asks.take() {
            self.act.take_back(asks.kept);
        }
        self.watch.closed = Some((self.now, self.only_leaves(key)));
    }

    /// Whether `key` does nothing but leave the window: no text has it.
    fn only_leaves(&self, key: KeyEvent) -> bool {
        key.code == KeyCode::Esc || is(self.back_key(), key)
    }

    /// Whether `key`, or a paste, still belongs to the window that just closed.
    /// Once the person left it on purpose, what they write is for the agent,
    /// from the first letter; the same key again would interrupt or leave it.
    pub(crate) fn late_for_the_asks(&self, key: Option<KeyEvent>) -> bool {
        self.watch.closed.is_some_and(|(at, left)| {
            let writes = left
                && self.live.as_ref().is_some_and(|v| v.typing() || v.bereft())
                && !key.is_some_and(|key| self.only_leaves(key));
            (0..LATE_MS).contains(&(self.now - at)) && !writes
        })
    }

    /// A key while the window is open. None of them reaches the agent.
    pub(crate) fn asks_key(&mut self, key: KeyEvent) -> Option<Effect> {
        if is(self.back_key(), key) || is(self.requests_key(), key) {
            // Only `esc` closes a text that was kept.
            if matches!(self.act.mode, Mode::Gone { .. }) {
                return None;
            }
            self.close_asks(key);
            // Its own key says that the window is over: what follows, however
            // fast, is for the agent.
            if is(self.requests_key(), key) {
                self.watch.closed = None;
            }
            return None;
        }
        self.asks.as_mut()?.said = None;
        // What was said by itself stays in the bottom line.
        let heard = self.note.take();
        let effect = if matches!(self.act.mode, Mode::None) {
            self.asks_key_on_it(key)
        } else {
            let dead = matches!(self.act.mode, Mode::Gone { .. });
            // `p` and `?` would leave for another place.
            if !self.act.typing() && matches!(key.code, KeyCode::Char('p' | '?')) {
                self.note = heard;
                return None;
            }
            let effect = self.act_key(key).flatten();
            // The text was given back, and nothing else waits.
            let over = dead && matches!(self.act.mode, Mode::None);
            if over && self.asks_lines().is_empty() && self.flown().is_none() {
                self.close_asks(key);
            }
            effect
        };
        // What a key says is said in this window, while it is open.
        let said = match self.overlay.take() {
            Some(Overlay::Told(report)) => Some(report.lines.join(" ")),
            other => {
                self.overlay = other;
                None
            }
        };
        if let Some(asks) = &mut self.asks {
            if let Some(said) = said.or_else(|| self.note.take()) {
                asks.said = Some(said);
            }
            self.note = heard;
        } else if let Some(said) = said {
            self.mention(said);
        } else if self.note.is_none() {
            self.note = heard;
        }
        effect
    }

    /// A key on the request in the window. Any other than those of Messages does
    /// nothing: here they are not those of the tree.
    fn asks_key_on_it(&mut self, key: KeyEvent) -> Option<Effect> {
        let plain = (key.modifiers - KeyModifiers::SHIFT).is_empty();
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'M') if plain => {
                self.close_asks(key);
                None
            }
            KeyCode::Char('u') if plain && self.can_undo() => {
                self.undo();
                None
            }
            KeyCode::Char('n') if plain => self.beside_asks(true),
            KeyCode::Char('N') if plain => self.beside_asks(false),
            code => {
                let done = self.box_key(key);
                if done.is_none() && plain && matches!(code, KeyCode::Char(_)) {
                    // The first letter of a sentence for the agent under it.
                    self.hold_the_sentence();
                }
                done.flatten()
            }
        }
    }

    /// The next request of the window, or the one before.
    fn beside_asks(&mut self, forward: bool) -> Option<Effect> {
        let lines = self.asks_lines();
        let Some(last) = lines.len().checked_sub(1) else {
            self.say("Nothing else waits for you.".to_owned());
            self.hold_the_sentence();
            return None;
        };
        let on = self.asks.as_ref().and_then(Asks::line);
        let at = lines.iter().position(|line| Some(line.as_str()) == on);
        if last == 0 && at.is_some() {
            self.say("It is the only one left.".to_owned());
            self.hold_the_sentence();
            return None;
        }
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % (last + 1),
            (Some(0) | None, false) => last,
            (Some(at), false) => at - 1,
            (None, true) => 0,
        };
        self.come_to(lines.get(next).cloned());
        None
    }

    /// Goes to the conversation of `session`, in the place of the one under the
    /// window when there is one.
    pub(crate) fn over_to(&mut self, session: String, mode: ViewMode) -> Option<Effect> {
        if self.asks.is_some() {
            if self
                .agent(&session)
                .is_some_and(|a| a.preparation.is_some())
            {
                // It has no conversation yet: its window opens over this one.
                self.open_preparation(&session);
                self.hold_the_sentence();
                return None;
            }
            if !self.text_in_the_way() {
                self.close_asks(KeyCode::Enter.into());
            }
        }
        let opened = if mode == ViewMode::Insert {
            self.write_to(session)
        } else {
            self.view_agent(session, mode)
        };
        if opened.is_some() {
            // What is typed next, however fast, is for the agent just opened.
            self.watch.closed = None;
        }
        opened
    }

    /// The wheel and the clicks are those of the window, and of nothing under
    /// it.
    pub(crate) fn asks_mouse(&mut self, mouse: MouseEvent) -> Option<Effect> {
        match mouse.kind {
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                self.wheel(mouse.kind == MouseEventKind::ScrollDown);
                None
            }
            MouseEventKind::Down(MouseButton::Left) => {
                let click = self.inbox_hit(Position::new(mouse.column, mouse.row))?;
                self.inbox_click(click).flatten()
            }
            _ => None,
        }
    }
}

/// The widest and the highest the window gets, its frame included.
const WIDEST: u16 = 124;
const HIGHEST: u16 = 28;

/// Draws the window over `body`.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, body: Rect) {
    if app.asks.is_none() {
        return;
    }
    if !matches!(app.act.mode, Mode::None | Mode::Words(_)) {
        crate::act::draw::overlay(app, buffer, body);
        return;
    }
    app.arm();
    let to = app
        .live
        .as_ref()
        .map_or_else(|| "the birds".to_owned(), |view| view.name.clone());
    // All of the body when it is long: a window leaves a line on each side.
    let around = Rect::new(
        body.x,
        body.y.saturating_sub(1),
        body.width,
        body.height + 2,
    );
    let around = around.intersection(buffer.area);
    let width = body.width.min(WIDEST);
    let several = app.asks_lines().len() > 1;
    let said = app.asks.as_ref().and_then(|asks| asks.said.clone());
    // The frame has two columns, and the text two more on each side.
    let wide = width.saturating_sub(6);
    // The list, what was said, an empty line and the keys.
    let more = u16::from(several) * 2 + u16::from(said.is_some()) * 2 + 2;
    let needed = request::rows(app, wide).unwrap_or(1).saturating_add(more);
    let most = around.height.min(HIGHEST).saturating_sub(2);
    let before = app.asks.as_ref().map_or(0, |asks| asks.rows);
    let rows = needed.max(before).min(most);
    if let Some(asks) = &mut app.asks {
        asks.rows = rows;
    }
    let inside = windows::window(buffer, around, width, rows, &title(app));
    let foot = keys(app, &to, usize::from(inside.width.saturating_sub(4)));
    windows::foot(buffer, inside, &foot);
    let mut area = Rect::new(
        inside.x + 2,
        inside.y,
        inside.width.saturating_sub(4),
        inside.height.saturating_sub(1),
    );
    if several && area.height > 6 {
        for_you::line_of_the_list(app, buffer, Rect { height: 1, ..area });
        area.y += 2;
        area.height -= 2;
    }
    if let Some(said) = &said
        && area.height > 6
    {
        put(buffer, area.x, area.y, area.width, said, fg(theme::YELLOW));
        area.y += 2;
        area.height -= 2;
    }
    if !request::draw(app, buffer, area) {
        let words = "Nothing waits for you any more.";
        put(buffer, area.x, area.y, area.width, words, fg(theme::TEXT));
    }
}

fn title(app: &App) -> String {
    if let Some(given) = app.flown() {
        let name = &given.name;
        return match given.way {
            Way::Waits(_) | Way::Left => format!("Your answer to {name} leaves"),
            Way::Arrived(_) => format!("{name} has your answer"),
            Way::Aside(_) => format!("{name} goes on without an answer"),
        };
    }
    match app.inbox_item() {
        Some(item) if item.kind == crate::messages::Kind::Beside => {
            crate::messages::ANOTHER.to_owned()
        }
        Some(item) if !item.waits() => format!("What {} shows you", item.name),
        Some(item) => format!("What {} asks you", item.name),
        None => "FOR YOU".to_owned(),
    }
}

/// The keys of the window on `width` columns; the name of where `esc` goes back
/// to is left out first.
fn keys(app: &App, to: &str, width: usize) -> String {
    if matches!(app.act.mode, Mode::Words(_)) {
        return fitted(app.box_keys(), u16::try_from(width).unwrap_or(u16::MAX));
    }
    let end = format!("esc back to {to}");
    let end = if end.width() * 3 > width {
        "esc back".to_owned()
    } else {
        end
    };
    let mut keys = app.box_keys();
    // The last thing said, and the last to go.
    keys.push((0, end));
    fitted(keys, u16::try_from(width).unwrap_or(u16::MAX))
}

impl Act {
    /// Whether a line of text is being typed.
    pub(crate) fn typing(&self) -> bool {
        matches!(self.mode, Mode::Words(_) | Mode::Gone { .. })
    }
}

#[cfg(test)]
mod tests;
