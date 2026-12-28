//! What waits for the person while they are in an agent's view: the red badge
//! of the bottom line, and the window its key opens over the conversation.
//!
//! The window never opens by itself and never closes by itself: only the
//! person's own keys do, so a key meant for the agent never answers a
//! request, and one meant for a request never reaches the agent. The keys that
//! follow the closing at once are dropped: they were meant for the window.

use std::collections::{BTreeMap, BTreeSet};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;
use volee_core::chord::{Chord, ChordKey};
use volee_proto::prepare::CARD_PREFIX;
use volee_proto::ui::DecisionKind;

use crate::act::{Act, Call, GUARD_MS, Kept, Mode};
use crate::app::{App, Effect, Overlay, Status};
use crate::draw::{age, put, windows};
use crate::live::{LiveView, ViewMode, is};
use crate::theme::{self, bold, fg};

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
    summary: String,
    since: Option<i64>,
    /// Whether it can be answered here.
    held: bool,
    /// Since when it waits, when `x` sets that aside.
    aside: Option<i64>,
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
    /// The line the arrows are on.
    on: Option<String>,
    /// It opened on the only request, with no list before it.
    direct: bool,
    /// What the keys acted on before, given back at the end.
    kept: Kept,
    /// Why a request left, or why a key did nothing.
    said: Option<String>,
    /// When the list last changed under the person's fingers.
    changed: Option<i64>,
    /// The reason written from the list, for a request nobody opened yet.
    words: Option<Words>,
}

/// A reason written before its request was read.
#[derive(Clone, Debug)]
struct Words {
    id: String,
    /// What was typed, while the request itself is on screen.
    text: String,
    /// The whole request was on screen, above the field.
    seen: bool,
}

impl Asks {
    /// The line the arrows are on.
    pub(crate) fn line(&self) -> Option<&String> {
        self.on.as_ref()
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
                summary: card.summary.clone(),
                since: Some(card.created_at),
                held: true,
                aside: self
                    .agent(&card.session_id)
                    .and_then(|agent| self.may_set_aside(agent)),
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
            let elsewhere = || {
                let there = "asked in its own terminal: ↵ opens it";
                let mut lapsed = self.snapshot.lapsed.iter();
                let asked = lapsed.find(|l| l.card.session_id == agent.session_id);
                asked.map_or_else(
                    || there.to_owned(),
                    |lapsed| format!("{} ({there})", lapsed.card.summary),
                )
            };
            let (what, summary) = match self.own_status(agent) {
                Status::Question => ("question", elsewhere()),
                Status::Permission => ("permission", elsewhere()),
                Status::InWords { declared } => {
                    let what = if declared {
                        "waits for you"
                    } else {
                        "seems to wait for you"
                    };
                    let why = agent.waits_for_person.as_ref();
                    (what, why.map(|w| w.why.clone()).unwrap_or_default())
                }
                // Nothing volee can show, but the person is waited for there.
                Status::Waiting => {
                    let what = agent.waiting_for.as_deref().unwrap_or("something");
                    let there = format!("{what}, in its own terminal: ↵ opens it");
                    ("waits for you", there)
                }
                _ => return None,
            };
            Some(Ask {
                id: agent.session_id.clone(),
                session: agent.session_id.clone(),
                name: Self::name(agent),
                what,
                summary,
                since: agent
                    .waits_for_person
                    .as_ref()
                    .map_or(agent.since, |w| Some(w.since)),
                held: false,
                aside: self.may_set_aside(agent),
            })
        });
        held.chain(elsewhere).collect()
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
        if let Some(asks) = &mut self.asks
            && !waiting.iter().any(|ask| Some(&ask.id) == asks.on.as_ref())
        {
            asks.on = waiting.first().map(|ask| ask.id.clone());
            asks.changed = Some(self.now);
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
            && (!self.asks_waiting().is_empty()
                || self
                    .watch
                    .waited
                    .is_some_and(|at| self.now - at < LINGER_MS))
    }

    pub(crate) fn open_asks(&mut self) {
        // `n` may be the first letter of a word that has a `y`.
        self.hold_the_rest();
        let waiting = self.asks_waiting();
        let kept = self.act.put_aside();
        self.asks = Some(Asks {
            on: waiting.first().map(|ask| ask.id.clone()),
            direct: waiting.len() == 1,
            kept,
            ..Asks::default()
        });
        if let [only] = waiting.as_slice()
            && only.held
        {
            self.open_ask(&only.id);
        }
    }

    /// Opens one request. It may have been the selection under the view for a
    /// while: here nobody read it yet.
    fn open_ask(&mut self, id: &str) {
        self.open_card(id);
        self.act.whole = None;
        self.act.armed = None;
        self.arm();
    }

    /// Back to the agent, by `key`: its keys are its own again in a moment.
    fn close_asks(&mut self, key: KeyEvent) {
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

    /// The open request left without an answer of this window: the window
    /// stays, says how, and no key reaches the agent.
    pub(crate) fn ask_is_gone(&mut self, how: &str) -> bool {
        let Some(asks) = &mut self.asks else {
            return false;
        };
        asks.said = Some(format!("That request is gone: it was {how}."));
        asks.direct = false;
        asks.changed = Some(self.now);
        true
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
        if matches!(self.act.mode, Mode::None) {
            return self.asks_list_key(key);
        }
        let dead = matches!(self.act.mode, Mode::Gone { .. });
        let typing = self.act.typing();
        // `p` and `?` would leave for another place.
        if !typing && matches!(key.code, KeyCode::Char('p' | '?')) {
            return None;
        }
        let back = !typing && matches!(key.code, KeyCode::Esc | KeyCode::Char('q'));
        let effect = self.act_key(key).flatten();
        // What it says is said in this window.
        let said = match self.overlay.take() {
            Some(Overlay::Told(report)) => Some(report.lines.join(" ")),
            other => {
                self.overlay = other;
                self.note.take()
            }
        };
        // A request has no room for it: the bottom line says it.
        if let Some(said) = said
            .clone()
            .filter(|_| !matches!(self.act.mode, Mode::None))
        {
            self.mention(said);
        }
        if let Some(asks) = &mut self.asks {
            asks.said = said;
        }
        let opened = matches!(effect, Some(Effect::View(_) | Effect::Terminal(..)));
        let listed = if dead {
            !self.asks_waiting().is_empty()
        } else {
            back && self.asks.as_ref().is_some_and(|asks| !asks.direct)
        };
        if opened {
            // What it says of the one before is read under the new one.
            self.note = self.asks.as_mut().and_then(|asks| asks.said.take());
            self.close_asks(key);
            // What is typed next, however fast, is for the agent just opened.
            self.watch.closed = None;
        } else if matches!(self.act.mode, Mode::None) && !listed {
            self.close_asks(key);
        }
        effect
    }

    fn asks_list_key(&mut self, key: KeyEvent) -> Option<Effect> {
        if !(key.modifiers - KeyModifiers::SHIFT).is_empty() {
            return None;
        }
        let waiting = self.asks_waiting();
        let now = self.now;
        let alone = self.on_its_own();
        let asks = self.asks.as_mut()?;
        let at = waiting
            .iter()
            .position(|ask| Some(&ask.id) == asks.on.as_ref())
            .unwrap_or(0);
        let last = waiting.len().saturating_sub(1);
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                asks.on = waiting.get(at.saturating_sub(1)).map(|a| a.id.clone());
            }
            KeyCode::Down | KeyCode::Char('j') => {
                asks.on = waiting.get((at + 1).min(last)).map(|a| a.id.clone());
            }
            KeyCode::Esc | KeyCode::Char('q') => self.close_asks(key),
            KeyCode::Enter | KeyCode::Char('o') => {
                let recent = asks.changed.is_some_and(|at| now - at < GUARD_MS);
                let Some(ask) = waiting.get(at).filter(|_| !recent) else {
                    // What follows was for one that is not there, or just came.
                    self.dropped("key");
                    self.hold_what_follows();
                    return None;
                };
                if ask.held {
                    self.open_ask(&ask.id);
                } else {
                    let session = ask.session.clone();
                    if !self.text_in_the_way() {
                        self.close_asks(key);
                    }
                    let opened = self.view_agent(session, ViewMode::Normal);
                    if opened.is_some() {
                        self.watch.closed = None;
                    } else if let Some(asks) = &mut self.asks {
                        asks.said = self.note.take();
                    }
                    return opened;
                }
            }
            KeyCode::Char('i') => {
                let recent = asks.changed.is_some_and(|at| now - at < GUARD_MS);
                let ask = waiting.get(at).filter(|_| !recent);
                let Some(ask) = ask else {
                    // The words were for one that is not there, or just came.
                    self.dropped("key");
                    self.hold_what_follows();
                    return None;
                };
                if ask.held {
                    if alone {
                        return self.words_from_the_list(&ask.id);
                    }
                    self.drop_the_word(key);
                    return None;
                }
                let session = ask.session.clone();
                if alone && !self.text_in_the_way() {
                    self.close_asks(key);
                }
                let opened = self.write_to(session);
                if opened.is_some() {
                    self.watch.closed = None;
                } else if let Some(asks) = &mut self.asks {
                    asks.said = self.note.take();
                }
                return opened;
            }
            // A letter of a word sets nothing aside.
            KeyCode::Char('x') if !alone => self.drop_the_word(key),
            KeyCode::Char('x') => {
                if asks.changed.is_some_and(|at| now - at < GUARD_MS) {
                    return None;
                }
                let ask = waiting.get(at)?;
                let Some(since) = ask.aside else {
                    let why = "Only a guess, or what an ended session asked, is set aside: this \
                               one is there for your answer.";
                    asks.said = Some(why.to_owned());
                    return None;
                };
                let call = Call::NotWaiting(ask.session.clone(), since);
                return Some(Effect::Call(call));
            }
            _ => {}
        }
        None
    }

    /// `i` on a request volee holds: the field for the person's own words, as in
    /// Messages. When it takes none, that is said, and what follows is held: the
    /// `o` of a sentence would open the request, and its `a` allow it always.
    fn words_from_the_list(&mut self, id: &str) -> Option<Effect> {
        self.open_ask(id);
        match self.words_for_it() {
            Ok(effect) => {
                if let Some(asks) = &mut self.asks {
                    asks.words = Some(Words {
                        id: id.to_owned(),
                        text: String::new(),
                        seen: false,
                    });
                }
                effect
            }
            Err(why) => {
                if !why.is_empty() {
                    self.close();
                    if let Some(asks) = &mut self.asks {
                        asks.said = Some(why);
                    }
                }
                self.hold_the_sentence();
                None
            }
        }
    }

    fn words_of(&mut self, id: &str) -> Option<&mut Words> {
        let words = self.asks.as_mut()?.words.as_mut()?;
        (words.id == id).then_some(words)
    }

    /// Whether the reason being written is for a request that was not opened:
    /// it is then drawn above the field.
    pub(crate) fn written_unread(&self, id: &str) -> bool {
        let words = self.asks.as_ref().and_then(|asks| asks.words.as_ref());
        words.is_some_and(|words| words.id == id)
    }

    /// Notes that the request `id` was whole on screen above its field.
    pub(crate) fn read_above(&mut self, id: &str) {
        if let Some(words) = self.words_of(id) {
            words.seen = true;
        }
    }

    /// Whether `text`, a reason for the request `id`, has to wait: as in
    /// Messages, nobody answers what was not whole on screen for a moment. The
    /// request opens, and `r` there gives the text back.
    pub(crate) fn read_first(&mut self, id: &str, text: &str) -> bool {
        let armed = self.armed(id);
        let Some(seen) = self.words_of(id).map(|words| words.seen) else {
            return false;
        };
        if !armed {
            self.dropped("key");
        } else if !seen {
            self.keep_words(id, text);
            self.act.mode = Mode::Request(id.to_owned());
            self.arm();
            self.say("Read it to its end first: j goes down, r has your words.".to_owned());
            self.hold_the_sentence();
        }
        !armed || !seen
    }

    /// Keeps a reason written before its request was read, which shows now.
    pub(crate) fn keep_words(&mut self, id: &str, text: &str) {
        let Some(words) = self.words_of(id) else {
            return;
        };
        text.clone_into(&mut words.text);
        if !words.seen {
            self.act.whole = None;
            self.act.armed = None;
        }
    }

    /// The reason kept for the request `id`, now that it was read.
    pub(crate) fn take_words(&mut self, id: &str) -> String {
        if !self.written_unread(id) {
            return String::new();
        }
        let words = self.asks.as_mut().and_then(|asks| asks.words.take());
        words.map(|words| words.text).unwrap_or_default()
    }

    /// The wheel moves the window's list or text, and nothing under it.
    pub(crate) fn asks_mouse(&mut self, mouse: MouseEvent) {
        let code = match mouse.kind {
            MouseEventKind::ScrollUp => KeyCode::Up,
            MouseEventKind::ScrollDown => KeyCode::Down,
            _ => return,
        };
        if !self.act.typing() {
            self.asks_key(KeyEvent::new(code, KeyModifiers::NONE));
        }
    }
}

/// Draws the window over `body`.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, body: Rect) {
    if app.asks.is_none() {
        return;
    }
    if matches!(app.act.mode, Mode::None) {
        list(app, buffer, body);
    } else {
        crate::act::draw::overlay(app, buffer, body);
    }
}

fn list(app: &App, buffer: &mut Buffer, body: Rect) {
    let Some(asks) = &app.asks else {
        return;
    };
    let waiting = app.asks_waiting();
    let rows = u16::try_from(waiting.len().max(1) * 2).unwrap_or(u16::MAX);
    let said = u16::from(asks.said.is_some()) * 2;
    let width = body.width.saturating_sub(4).min(96);
    let to = app
        .live
        .as_ref()
        .map_or("the birds", |view| view.name.as_str());
    let foot = if waiting.is_empty() {
        format!("esc back to {to}")
    } else {
        let on = waiting.iter().find(|ask| Some(&ask.id) == asks.on.as_ref());
        let on = on.or(waiting.first());
        let write = match on {
            // What prepares a project takes no words.
            Some(ask) if ask.id.starts_with(CARD_PREFIX) => "",
            _ => "   i write",
        };
        let aside = match on {
            Some(ask) if ask.aside.is_some() => "   x it does not wait for me",
            _ => "",
        };
        let keys = format!("↑↓ choose   ↵ open{write}{aside}   esc back");
        let whole = format!("{keys} to {to}");
        // The name goes first where all of it does not fit.
        let room = usize::from(width.saturating_sub(4));
        if whole.width() > room { keys } else { whole }
    };
    let title = format!("FOR YOU · {}", waiting.len());
    let rows = rows.saturating_add(2 + said);
    // All of the body when it is long: a window leaves a line on each side.
    let around = Rect::new(
        body.x,
        body.y.saturating_sub(1),
        body.width,
        body.height + 2,
    );
    let around = around.intersection(buffer.area);
    let inside = windows::window(buffer, around, width, rows, &title);
    windows::foot(buffer, inside, &foot);
    let wide = inside.width.saturating_sub(4);
    let mut y = inside.y;
    if let Some(said) = &asks.said {
        put(buffer, inside.x + 2, y, wide, said, fg(theme::YELLOW));
        y += 2;
    }
    if waiting.is_empty() {
        let words = "Nothing waits for you any more.";
        put(buffer, inside.x + 2, y, wide, words, fg(theme::TEXT));
        return;
    }
    let shown = usize::from(inside.bottom().saturating_sub(y + 1) / 2).max(1);
    let on = waiting
        .iter()
        .position(|ask| Some(&ask.id) == asks.on.as_ref())
        .unwrap_or(0);
    for (index, ask) in waiting
        .iter()
        .enumerate()
        .skip((on + 1).saturating_sub(shown))
        .take(shown)
    {
        let (mark, style) = if index == on {
            ("▸", bold(theme::LAVENDER))
        } else {
            (" ", fg(theme::TEXT))
        };
        let x = put(
            buffer,
            inside.x + 2,
            y,
            wide,
            &format!("{mark} {}", ask.name),
            style,
        );
        let since = ask.since.map(|at| age(app.now - at)).unwrap_or_default();
        put(
            buffer,
            x,
            y,
            (inside.right() - 2).saturating_sub(x),
            &format!("   {}   {since}", ask.what),
            fg(theme::RED),
        );
        put(
            buffer,
            inside.x + 4,
            y + 1,
            wide.saturating_sub(2),
            &ask.summary,
            fg(theme::DIM),
        );
        y += 2;
    }
}

impl Act {
    /// Whether a line of text is being typed.
    pub(crate) fn typing(&self) -> bool {
        matches!(self.mode, Mode::Reason { .. } | Mode::Gone { .. })
            || self.form.as_ref().is_some_and(|form| form.typing.is_some())
    }
}

#[cfg(test)]
mod tests;
