//! The Messages screen (ADR 0069): « For you », a box with every request whole
//! and its answers, and « Between agents », the story of what they wrote.
//!
//! - `items`: the lines of « For you » and what each asks.
//! - `effect`: what allowing a command does, when volee is certain of it.
//! - `spans`: lines of text in several colours, and what a click on them does.
//! - `header`: the two tabs and the answer just given.
//! - `for_you`: the drawing.
//! - `steps`: the story of the work, cut into steps.
//! - `story`: « Between agents », its keys and its drawing.
//! - `bubbles`: a message beside the portrait of its writer.
//! - `conversation`: all that two agents wrote to each other, in a window.
//!
//! An answer given here leaves three seconds later, so that `u` takes it back.
//! Meanwhile the agent waits, and the screen says so. A refusal leaves at once.

mod bubbles;
pub(crate) mod conversation;
mod effect;
pub(crate) mod for_you;
pub(crate) mod header;
mod items;
#[cfg(test)]
pub(crate) mod night;
#[cfg(test)]
pub(crate) mod night_talk;
pub(crate) mod spans;
pub(crate) mod steps;
pub(crate) mod story;

use std::collections::VecDeque;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use volee_proto::act::{Acted, Decision};
use volee_proto::waits::Lapsed;

use crate::act::{Call, Form, Mode, asked};
use crate::app::{App, Connection, Effect};
use crate::can::{Do, UNREACHABLE};
use crate::drawer::Drawer;
use crate::live::ViewMode;
pub(crate) use items::SETTLED;
use items::{Go, Item, Kind};

/// How long an answer can be taken back.
pub(crate) const UNDO_MS: i64 = 3_000;
/// A request that ends sooner than this is answered at once.
const LEAST_LEFT_MS: i64 = UNDO_MS + 2_000;
/// How long the screen says what was done.
const SAID_MS: i64 = 5_000;

/// The lines `ctrl-d` and `ctrl-u` go through a long request by.
const SCROLLED: usize = 4;
/// How long the state of an agent may still say that it asks, after its request
/// was answered.
const SETTLES_MS: i64 = 2_000;

/// An answer that did not leave yet.
#[derive(Clone, Debug, PartialEq)]
struct Answer {
    id: String,
    session: String,
    decision: Decision,
    /// When it leaves.
    due: i64,
    /// `u` takes it back.
    undo: bool,
}

/// A request answered here.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Gone {
    id: String,
    session: String,
    /// Until when its session is left out, once the request is gone.
    until: Option<i64>,
    /// When an answer to it had been lost, as known when this one was given.
    lost: Option<i64>,
}

/// What was just done, in one line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Said {
    /// The agent, by its session and by its name.
    pub(crate) session: String,
    pub(crate) name: String,
    pub(crate) words: String,
    at: i64,
}

/// What a click does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Click {
    /// The tab « Between agents », or the other one.
    Tab(bool),
    /// Takes the last answer back.
    Undo,
    /// The answer at this place, of the request with this session.
    Choice(String, usize),
    /// Writes an answer.
    Reply(String),
    /// Folds what was settled, or unfolds it.
    Settled,
    /// A step or a message of the story.
    Node(steps::Node),
    /// The list of the filters.
    Pick,
    /// Shows only this.
    Only(Option<steps::Filter>),
    /// Writes to an agent of the conversation.
    Write,
    /// What is behind a window.
    Nothing,
}

/// The state of « For you ».
#[derive(Clone, Debug, Default)]
// Independent facts of the screen.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Inbox {
    answers: VecDeque<Answer>,
    gone: Vec<Gone>,
    said: Option<Said>,
    /// What was settled is unfolded.
    pub(crate) unfolded: bool,
    /// Nothing waited and nothing was to read, the last time.
    empty: bool,
    /// How far the request on screen is scrolled, and which one it is.
    pub(crate) scroll: usize,
    pub(crate) scrolled: Option<String>,
    /// The person's last key moved the cursor: what is there is what they chose.
    walked: bool,
    pub(crate) hits: Vec<(Rect, Click)>,
    /// A banner has the first line under the header: the tabs are one lower.
    pub(crate) low: bool,
}

/// When the answer to the question `id` was found not to have arrived.
fn lost_at(lapsed: &[Lapsed], id: &str) -> Option<i64> {
    let late = lapsed.iter().find(|late| late.card.id == id)?;
    late.lost.as_ref().map(|lost| lost.at)
}

impl Inbox {
    /// Whether the request `id` was answered here.
    pub(crate) fn answered(&self, id: &str) -> bool {
        self.gone.iter().any(|gone| gone.id == id)
    }
}

impl App {
    /// Whether « For you » is what the screen shows.
    pub(crate) fn on_the_inbox(&self) -> bool {
        self.drawn(Drawer::Messages)
            && !self.talk.on
            && self.live.is_none()
            && self.asks.is_none()
            && self.popup.is_none()
    }

    /// Whether the line of `session` left with the answer given here.
    pub(crate) fn just_settled(&self, session: &str) -> bool {
        self.inbox.gone.iter().any(|gone| gone.session == session)
            && self.inbox_card(session).is_none()
    }

    /// The lines the arrows walk: the requests, what is to read, and what was
    /// settled.
    pub(crate) fn inbox_lines(&self) -> Vec<String> {
        let mut ids = self.messages();
        ids.push(SETTLED.to_owned());
        if self.inbox.unfolded {
            ids.extend(self.settled().iter().map(|l| format!("{SETTLED}{}", l.id)));
        }
        ids
    }

    /// The request on screen.
    pub(crate) fn inbox_item(&self) -> Option<Item> {
        let session = self.selected.as_deref()?;
        self.messages()
            .iter()
            .any(|id| id == session)
            .then(|| self.item(session))?
    }

    /// Keeps the cursor on a line of the screen, and away from its own lines
    /// elsewhere.
    pub(crate) fn settle_inbox(&mut self) {
        self.follow_answers();
        let on_settled = self
            .selected
            .as_deref()
            .is_some_and(|id| id.starts_with(SETTLED));
        if !self.on_the_inbox() {
            // Left there, it would move by itself later, under the keys of what
            // is on screen.
            if on_settled && (!self.drawn(Drawer::Messages) || self.talk.on) {
                self.selected = self.urgent().first().map(|a| a.session_id.clone());
            }
            return;
        }
        if self.act.mode != Mode::None {
            return;
        }
        let lines = self.inbox_lines();
        let first = lines.first().cloned();
        let on_a_line = self.selected.as_ref().is_some_and(|id| lines.contains(id));
        // What arrives comes under a cursor that rested on nothing.
        let empty = lines.first().is_some_and(|id| id == SETTLED);
        let arrived = std::mem::replace(&mut self.inbox.empty, empty) && !empty;
        if !on_a_line || on_settled && arrived && !self.inbox.unfolded {
            self.selected = first;
        }
        if self.inbox.scrolled != self.selected {
            self.inbox.scrolled.clone_from(&self.selected);
            self.inbox.scroll = 0;
        }
    }

    /// Notes what a snapshot says of the requests answered here.
    pub(crate) fn follow_answers(&mut self) {
        let now = self.now;
        if self.inbox.gone.is_empty() && self.inbox.answers.is_empty() {
            return;
        }
        let held: Vec<String> = self
            .snapshot
            .decisions
            .iter()
            .chain(self.snapshot.lapsed.iter().map(|late| &late.card))
            .map(|card| card.id.clone())
            .collect();
        // Answered in the terminal, or its time ran out, before this left.
        let answers = std::mem::take(&mut self.inbox.answers);
        let (kept, lost): (VecDeque<Answer>, VecDeque<Answer>) = answers
            .into_iter()
            .partition(|answer| held.contains(&answer.id));
        self.inbox.answers = kept;
        for answer in lost {
            self.inbox.said = None;
            let why = "Your answer was not sent: the request was gone first.".to_owned();
            match self.unsent_text(&answer.id) {
                Some(text) => self.give_back("not sent".to_owned(), vec![why], text),
                None => self.mention(why),
            }
        }
        let waiting: Vec<String> = self.inbox.answers.iter().map(|a| a.id.clone()).collect();
        // The answer was taken, then did not arrive: the question is asked again.
        let lapsed = &self.snapshot.lapsed;
        self.inbox.gone.retain(|gone| {
            let lost = lost_at(lapsed, &gone.id);
            lost.is_none() || lost == gone.lost || waiting.contains(&gone.id)
        });
        for gone in &mut self.inbox.gone {
            if !held.contains(&gone.id) && !waiting.contains(&gone.id) {
                gone.until.get_or_insert(now + SETTLES_MS);
            }
        }
        self.inbox
            .gone
            .retain(|gone| gone.until.is_none_or(|until| until > now));
    }

    /// Gives `decision` to the request `id`: at once for a refusal, and three
    /// seconds later for what can be taken back.
    pub(crate) fn give(&mut self, id: String, decision: Decision) -> Option<Effect> {
        let cards = self.snapshot.decisions.iter();
        let late = self.snapshot.lapsed.iter().map(|late| &late.card);
        let Some(card) = cards.chain(late).find(|card| card.id == id) else {
            return Some(Effect::Call(Call::Decide(id, decision)));
        };
        let words = match &decision {
            Decision::Allow { suggestion: None } => "allowed, this time only".to_owned(),
            Decision::Allow { .. } => "allowed, and not asked again".to_owned(),
            Decision::Deny { .. } => "denied".to_owned(),
            Decision::Terminal => "its terminal asks".to_owned(),
            Decision::Answer { answers } => {
                let given: Vec<&str> = answers.values().map(String::as_str).collect();
                crate::act::draw::honest(&given.join(", ")).replace('\n', " ")
            }
        };
        let left = card.expires_at - self.now;
        let undo = matches!(decision, Decision::Allow { .. } | Decision::Answer { .. })
            && (card.expires_at <= 0 || left > LEAST_LEFT_MS || !self.is_held(&id));
        let session = card.session_id.clone();
        let name = match self.agent(&session) {
            Some(agent) => self.title(agent),
            None => card.asked_by.clone().unwrap_or_default(),
        };
        // Only the last answer can be taken back.
        let now = self.now;
        for answer in &mut self.inbox.answers {
            answer.due = answer.due.min(now);
            answer.undo = false;
        }
        let at = self.messages().iter().position(|line| *line == session);
        self.inbox.answers.push_back(Answer {
            id: id.clone(),
            session: session.clone(),
            decision,
            due: if undo { now + UNDO_MS } else { now },
            undo,
        });
        let lost = lost_at(&self.snapshot.lapsed, &id);
        self.inbox.gone.push(Gone {
            lost,
            id,
            session: session.clone(),
            until: None,
        });
        self.inbox.said = Some(Said {
            session: session.clone(),
            name,
            words,
            at: now,
        });
        self.select_next(&session, at);
        self.answer_due()
    }

    fn is_held(&self, id: &str) -> bool {
        self.snapshot.decisions.iter().any(|card| card.id == id)
    }

    /// The line after the one that was answered: the next that waits, else the
    /// first that waits, else what is to read.
    fn select_next(&mut self, session: &str, at: Option<usize>) {
        let lines = self.messages();
        if lines.iter().any(|line| line == session) {
            // It asks something else already.
            return;
        }
        let waits = |line: &&String| self.item(line).is_some_and(|item| item.waits());
        let next = lines
            .iter()
            .skip(at.unwrap_or(0))
            .find(waits)
            .or_else(|| lines.iter().find(waits))
            .or_else(|| lines.first());
        self.selected = Some(next.cloned().unwrap_or_else(|| SETTLED.to_owned()));
    }

    /// The answer whose time came, if one did. Away from the screen that says
    /// it can be taken back, none waits.
    pub fn answer_due(&mut self) -> Option<Effect> {
        let first = self.inbox.answers.front()?;
        if first.due > self.now && self.drawn(Drawer::Messages) {
            return None;
        }
        self.answer_left()
    }

    /// The oldest answer that did not leave, whatever its time: before the
    /// interface quits.
    pub fn answer_left(&mut self) -> Option<Effect> {
        let answer = self.inbox.answers.pop_front()?;
        Some(Effect::Call(Call::Decide(answer.id, answer.decision)))
    }

    /// Before a program takes the terminal, and with it this loop: what waits
    /// to leave does now, since nothing would send it until that program ends.
    pub(crate) fn step_aside<T>(
        &mut self,
        mut send: impl FnMut(&Call),
        run: impl FnOnce() -> T,
    ) -> T {
        while let Some(left) = self.answer_left() {
            if let Some(Effect::Call(call)) = self.played(Some(left)) {
                send(&call);
            }
        }
        run()
    }

    /// What the daemon said of the answer to `id`: a refused one is asked again.
    pub(crate) fn answer_said(&mut self, id: &str, acted: &Acted) {
        if !acted.ok {
            self.inbox.gone.retain(|gone| gone.id != id);
            self.inbox.said = None;
        }
    }

    /// Whether the last answer can still be taken back.
    pub(crate) fn can_undo(&self) -> bool {
        let last = self.inbox.answers.back();
        last.is_some_and(|answer| answer.undo && answer.due > self.now)
    }

    /// `u`: the last answer did not leave, and does not.
    pub(crate) fn undo(&mut self) {
        if !self.can_undo() {
            self.note = Some("No answer can be taken back now.".to_owned());
            return;
        }
        let Some(answer) = self.inbox.answers.pop_back() else {
            return;
        };
        self.inbox.gone.retain(|gone| gone.id != answer.id);
        let name = self
            .agent(&answer.session)
            .map_or_else(String::new, |agent| self.title(agent));
        self.inbox.said = Some(Said {
            session: answer.session.clone(),
            name,
            words: "taken back, nothing was sent".to_owned(),
            at: self.now,
        });
        let text = self.unsent_text(&answer.id);
        self.selected = Some(answer.session);
        self.arm();
        if let Some(text) = text {
            let why = "You took your answer back: it was not sent.".to_owned();
            self.give_back("taken back".to_owned(), vec![why], text);
        }
    }

    /// What was just done, while it is news.
    pub(crate) fn said(&self) -> Option<&Said> {
        let said = self.inbox.said.as_ref()?;
        (self.now - said.at < SAID_MS).then_some(said)
    }

    /// How often the screen moves by itself while an answer waits to leave.
    pub(crate) fn inbox_pace(&self) -> Option<u64> {
        if !self.inbox.answers.is_empty() {
            return Some(200);
        }
        if self.inbox.gone.iter().any(|gone| gone.until.is_some()) {
            return Some(500);
        }
        let shown = self.on_the_inbox() || self.talking();
        (shown && self.said().is_some()).then_some(1_000)
    }

    /// A key of « For you »; `None` when the rest of the interface takes it.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn inbox_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        let typing = self.act.form.as_ref().is_some_and(|f| f.typing.is_some());
        let plain = (key.modifiers - KeyModifiers::SHIFT).is_empty();
        if !self.drawn(Drawer::Messages) || self.act.mode != Mode::None || typing || !plain {
            return None;
        }
        if self.talk.picking.is_some() && self.talk.on {
            return self.story_key(key);
        }
        // `J` opens the Journal, here as everywhere.
        if key.modifiers.contains(KeyModifiers::CONTROL) && self.on_the_inbox() {
            match key.code {
                KeyCode::Char('d') => self.inbox.scroll += SCROLLED,
                KeyCode::Char('u') => {
                    self.inbox.scroll = self.inbox.scroll.saturating_sub(SCROLLED);
                }
                _ => return None,
            }
            return Some(None);
        }
        match key.code {
            KeyCode::Left | KeyCode::Char('h') => return Some(self.turn_to(false)),
            KeyCode::Right | KeyCode::Char('l') => return Some(self.turn_to(true)),
            KeyCode::Tab | KeyCode::BackTab => return Some(self.turn_to(!self.talk.on)),
            KeyCode::Char('u') => {
                self.undo();
                return Some(None);
            }
            _ if self.talk.on => return self.story_key(key),
            KeyCode::Esc | KeyCode::Char('q') => {
                self.close_drawer();
                self.settle_inbox();
                return Some(None);
            }
            _ => {}
        }
        if !self.on_the_inbox() {
            return None;
        }
        let walks = matches!(
            key.code,
            KeyCode::Up | KeyCode::Down | KeyCode::Char('j' | 'k')
        );
        let walked = std::mem::replace(&mut self.inbox.walked, walks);
        if key.code == KeyCode::Enter && self.selected.as_deref() == Some(SETTLED) {
            self.inbox.unfolded = !self.inbox.unfolded;
            return Some(None);
        }
        match key.code {
            KeyCode::Char('i') => {
                let effect = self.reply_in_words();
                self.hold_unless_it_writes();
                return Some(effect);
            }
            KeyCode::Char(c @ '1'..='9') => {
                let item = self.inbox_item().filter(|item| !item.choices.is_empty())?;
                let digit = usize::from(c as u8 - b'0');
                let Some(at) = digit.checked_sub(item.first) else {
                    let agent = self.agent(&item.session);
                    let lost = agent.is_some_and(|agent| agent.doubt.is_some());
                    self.say(if lost {
                        "volee does not know where it went on: no conversation to open.".to_owned()
                    } else {
                        "It ended: it has no conversation to open.".to_owned()
                    });
                    self.hold_the_sentence();
                    return Some(None);
                };
                return Some(self.choose(&item, at));
            }
            KeyCode::Enter => {
                let item = self.inbox_item()?;
                if !item
                    .choices
                    .iter()
                    .any(|choice| choice.ticked == Some(true))
                {
                    // What is there was just drawn: `↵` was for what was there
                    // before, and does not open the agent.
                    let early = !walked && !self.armed(&item.subject());
                    return early.then(|| {
                        self.dropped("key");
                        self.hold_what_follows();
                        None
                    });
                }
                return Some(self.send_ticked(&item));
            }
            _ => return None,
        }
        Some(None)
    }

    /// The keys of the bottom line in `width` columns: only those that do
    /// something now, the least useful ones left out first.
    pub(crate) fn message_keys(&self, width: u16) -> Option<String> {
        let free = self.drawn(Drawer::Messages)
            && self.act.mode == Mode::None
            && self.overlay.is_none()
            && !self.filtering
            && self.setup.is_none();
        if !free {
            return None;
        }
        // The first ones are the last to go.
        let mut keys: Vec<(u8, String)> = Vec::new();
        let mut key = |rank: u8, words: &str| keys.push((rank, words.to_owned()));
        if self.can_undo() {
            key(0, "u undo");
        }
        if self.talk.on {
            match self.node() {
                Some(steps::Node::Message(_)) => key(1, "↵ conversation"),
                Some(steps::Node::Step(id)) if !self.talk.open.contains(&id) => {
                    key(1, "↵ unfold");
                }
                Some(_) => key(1, "↵ fold"),
                None => {}
            }
            if let Some(party) = self.story_writer() {
                key(3, &format!("i write to {}", bubbles::flat(&party.name)));
            }
            key(6, "h for you");
        } else {
            let item = self.inbox_item();
            if let Some(item) = &item {
                let verb = if item.waits() { "answer" } else { "choose" };
                let from = item.first;
                match item.choices.len().min(9) {
                    0 => {}
                    1 if item.choices[0].go == Go::Open => key(1, &format!("{from} open")),
                    1 => key(1, &format!("{from} {verb}")),
                    n => key(1, &format!("{from}-{} {verb}", from + n - 1)),
                }
                if item.takes_words() {
                    key(3, "i write");
                }
            }
            if self.selected.as_deref() == Some(SETTLED) {
                let fold = if self.inbox.unfolded {
                    "↵ fold"
                } else {
                    "↵ show"
                };
                key(2, fold);
            } else if item.is_some_and(|i| i.choices.iter().any(|c| c.ticked == Some(true))) {
                key(2, "↵ send");
            } else if self.can_press(Do::View).is_ok() {
                key(4, "↵ view");
            }
            key(7, "l between agents");
        }
        key(8, &format!("{} menu", crate::gestures::MENU.label()));
        key(5, "? help");
        let filtered = self.talk.on && self.talk.filter.is_some();
        key(9, if filtered { "q show all" } else { "q tree" });
        let line = |keys: &[(u8, String)]| {
            let words: Vec<&str> = keys.iter().map(|(_, words)| words.as_str()).collect();
            words.join("   ")
        };
        while keys.len() > 1 && line(&keys).chars().count() > usize::from(width) {
            let least = keys.iter().map(|(rank, _)| *rank).max()?;
            keys.retain(|(rank, _)| *rank != least);
        }
        Some(line(&keys))
    }

    /// What a click at `at` does; `None` when it is on nothing of this screen.
    pub(crate) fn inbox_hit(&self, at: Position) -> Option<Click> {
        let free = self.act.mode == Mode::None || self.conversing();
        if !self.drawn(Drawer::Messages) || !free || self.overlay.is_some() {
            return None;
        }
        let mut hits = self.inbox.hits.iter().rev();
        hits.find(|(area, _)| area.contains(at))
            .map(|(_, click)| click.clone())
    }

    /// Does what was clicked, as it was when the button went down.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn inbox_click(&mut self, click: Click) -> Option<Option<Effect>> {
        Some(match click {
            Click::Tab(between) => self.turn_to(between),
            Click::Undo => {
                self.undo();
                None
            }
            Click::Node(node) => {
                self.node_click(node);
                None
            }
            Click::Pick => self.story_key(KeyCode::Char('f').into()).flatten(),
            Click::Only(filter) => {
                self.filter_story(filter);
                None
            }
            Click::Write => {
                let effect = self.conversation_key(KeyCode::Char('i').into()).flatten();
                // It may have closed since the button went down.
                self.hold_unless_it_writes();
                effect
            }
            Click::Nothing => {
                self.talk.picking = None;
                None
            }
            Click::Settled => {
                self.selected = Some(SETTLED.to_owned());
                self.inbox.unfolded = !self.inbox.unfolded;
                None
            }
            Click::Choice(session, n) => {
                // Drawn for a request that is no longer the one on screen.
                let Some(item) = self.inbox_item().filter(|item| item.session == session) else {
                    self.say("That line is no longer there.".to_owned());
                    self.hold_the_sentence();
                    return Some(None);
                };
                self.choose(&item, n)
            }
            Click::Reply(session) => {
                let there = |item: &Item| item.session == session;
                let effect = if self.inbox_item().as_ref().is_some_and(there) {
                    self.reply_in_words()
                } else {
                    self.say("That line is no longer there.".to_owned());
                    None
                };
                self.hold_unless_it_writes();
                effect
            }
        })
    }

    /// The wheel over Messages; `false` when it moves what it moves elsewhere.
    pub(crate) fn wheel(&mut self, down: bool) -> bool {
        if !self.talking() || self.overlay.is_some() {
            return false;
        }
        let key = if down { KeyCode::Down } else { KeyCode::Up };
        if self.conversing() {
            for _ in 0..3 {
                self.act_key(key.into());
            }
        } else if self.act.mode == Mode::None {
            self.story_key(key.into());
        }
        true
    }

    /// Opens the window that writes to `session`; what is open comes back after
    /// it.
    pub(crate) fn write_to_agent(&mut self, session: &str) {
        let Some(agent) = self.agent(session) else {
            return;
        };
        if let Err(why) = self.can_write(agent) {
            self.say(why);
            return;
        }
        let back = Box::new(std::mem::take(&mut self.act.mode));
        let session = session.to_owned();
        self.act.mode = Mode::Write { session, back };
    }

    /// Whether the request of `item` may be answered by a key now: it has been
    /// under the cursor for a moment, and it is whole on screen.
    fn may_answer(&mut self, item: &Item) -> bool {
        if matches!(self.connection, Connection::Offline(_)) {
            self.say(UNREACHABLE.to_owned());
            return false;
        }
        if !self.armed(&item.subject()) {
            self.dropped("key");
            return false;
        }
        if item.card.is_some() && self.act.whole != item.card {
            self.say("Read it to its end first: ctrl-d goes down.".to_owned());
            return false;
        }
        true
    }

    /// The answer at the place `n` of the request on screen.
    fn choose(&mut self, item: &Item, n: usize) -> Option<Effect> {
        let Some(choice) = item.choices.get(n) else {
            let last = item.first + item.choices.len() - 1;
            self.say(format!(
                "Its last answer is {last}: q goes back to the tree."
            ));
            return None;
        };
        // The digit may be meant for the line that was there.
        if !self.armed(&item.subject()) {
            self.dropped("key");
            if choice.go == Go::Open {
                self.hold_what_follows();
            }
            return None;
        }
        match choice.go {
            Go::Read => return self.open_selected()?,
            Go::Merge => return self.act_key(KeyCode::Char('m').into())?,
            Go::Fix => return self.act_key(KeyCode::Char('f').into())?,
            Go::Open => return self.open_it(ViewMode::Normal),
            _ => {}
        }
        if !self.may_answer(item) {
            return None;
        }
        match choice.go {
            Go::NotWaiting(since) => {
                return Some(Effect::Call(Call::NotWaiting(item.session.clone(), since)));
            }
            Go::Option(at) if choice.ticked.is_some() => {
                self.tick(item, at);
                return None;
            }
            Go::Option(at) => {
                let card = self.inbox_card(&item.session)?.clone();
                let questions = asked(&card);
                let form = self.form_of(&card.id);
                let label = questions.get(form.step)?.options.get(at)?.0.clone();
                return self.answered(&card, &questions, form, label);
            }
            _ => {}
        }
        let id = item.card.clone()?;
        let suggestion = self
            .inbox_card(&item.session)
            .and_then(|card| card.suggestions.first())
            .map(|rule| rule.index);
        let decision = match choice.go {
            Go::Allow => Decision::Allow { suggestion: None },
            Go::Always => Decision::Allow { suggestion },
            _ => Decision::Deny { message: None },
        };
        self.decide(id, decision)
    }

    /// The conversation of the selection, or what it has instead: to read it, or
    /// to write there (ADR 0064).
    fn open_it(&mut self, mode: ViewMode) -> Option<Effect> {
        if self
            .selected_agent()
            .is_some_and(|a| a.preparation.is_some())
            && let Some(done) = self.open_selected()
        {
            self.hold_the_sentence();
            return done;
        }
        if let Err(why) = self.can_press(Do::View) {
            self.say(why);
            self.hold_the_sentence();
            return None;
        }
        let session = self.selected_agent()?.session_id.clone();
        match mode {
            ViewMode::Normal => self.view_agent(session, mode),
            ViewMode::Insert => self.write_to(session),
        }
    }

    /// The answers given so far to the question `id`.
    fn form_of(&self, id: &str) -> Form {
        let form = self.act.form.clone().filter(|form| form.id == id);
        form.unwrap_or_else(|| Form {
            id: id.to_owned(),
            ..Form::default()
        })
    }

    /// What was answered already to the part `step` of the question `id`, when
    /// that answer did not arrive.
    pub(crate) fn typed_before(&self, id: &str, step: usize) -> String {
        let mut late = self.snapshot.lapsed.iter();
        let typed = late.find(|late| late.card.id == id).and_then(|late| {
            let questions = asked(&late.card);
            late.typed.get(&questions.get(step)?.question).cloned()
        });
        typed.unwrap_or_default()
    }

    fn tick(&mut self, item: &Item, at: usize) {
        let Some(card) = &item.card else {
            return;
        };
        let mut form = self.form_of(card);
        if !form.ticked.remove(&at) {
            form.ticked.insert(at);
        }
        self.act.form = Some(form);
    }

    /// `↵` once something is ticked: sends it.
    fn send_ticked(&mut self, item: &Item) -> Option<Effect> {
        if !self.may_answer(item) {
            return None;
        }
        let card = self.inbox_card(&item.session)?.clone();
        let questions = asked(&card);
        let form = self.form_of(&card.id);
        let options = &questions.get(form.step)?.options;
        let labels = form.ticked.iter().filter_map(|at| options.get(*at));
        let answer: Vec<&str> = labels.map(|(label, _)| label.as_str()).collect();
        let answer = answer.join(", ");
        self.answered(&card, &questions, form, answer)
    }

    /// `i`: an answer in the person's own words, in the way the request takes
    /// it.
    fn reply_in_words(&mut self) -> Option<Effect> {
        let Some(item) = self.inbox_item() else {
            self.say("Nothing here waits for an answer.".to_owned());
            return None;
        };
        match (item.kind, &item.card) {
            (Kind::Question | Kind::Lapsed, Some(id)) => {
                if !self.may_answer(&item) {
                    return None;
                }
                let mut form = self.form_of(id);
                form.typing = Some(self.typed_before(id, form.step));
                form.extended_at = self.now;
                let extends = item.ends.is_some();
                self.act.form = Some(form);
                self.act.mode = Mode::Request(id.clone());
                extends.then(|| Effect::Call(Call::Extend(id.clone())))
            }
            (Kind::Permission, Some(id)) => {
                if !self.may_answer(&item) {
                    return None;
                }
                self.act.mode = Mode::Reason {
                    id: id.clone(),
                    text: String::new(),
                };
                None
            }
            (Kind::Elsewhere | Kind::Failed | Kind::Unstarted, _) => self.open_it(ViewMode::Insert),
            _ => {
                self.open_write();
                None
            }
        }
    }
}

#[cfg(test)]
mod story_tests;
#[cfg(test)]
mod tests;
