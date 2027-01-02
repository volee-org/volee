//! Messages (ADR 0069): « For you », where the person answers, and « Between
//! agents », the story of what they wrote to each other.
//!
//! - `items`: the lines of « For you » and what each asks.
//! - `pick`: what the person chose, and did not send yet.
//! - `answer`: how they choose and send; the same over a conversation.
//! - `outbox`: the answers that did not leave yet, and what became of others.
//! - `effect`: what allowing a command does, when volee is certain of it.
//! - `spans`: lines of text in several colours, and what a click on them does.
//! - `header`: the two parts of the window.
//! - `for_you`: the list, beside or over the request.
//! - `request`: one request, whole, with its answers.
//! - `steps`: the story of the work, cut into steps.
//! - `story`: « Between agents », its keys and its drawing.
//! - `bubbles`: a message beside the portrait of its writer.
//! - `conversation`: all that two agents wrote to each other.
//!
//! Choosing is not sending: `Enter` sends, and the answer leaves five seconds
//! later, so that `u` takes it back (ADR 0071).

mod answer;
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
pub(crate) mod outbox;
mod pick;
pub(crate) mod request;
pub(crate) mod spans;
pub(crate) mod steps;
pub(crate) mod story;
pub(crate) mod summary;

use std::collections::{BTreeMap, BTreeSet};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};

use crate::act::Mode;
use crate::app::{App, Effect};
use crate::drawer::Drawer;
pub(crate) use answer::READ_MS;
pub(crate) use items::Kind;
pub(crate) use items::{ANOTHER, beside_line, in_common, opinion_numbered, unanswered_above};
use items::{Chosen, Go, Item};
use outbox::Outbox;
#[cfg(test)]
pub(crate) use outbox::UNDO_MS;
use pick::Pick;

/// What a click does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Click {
    /// « Between agents », or the other part.
    Tab(bool),
    /// Takes the last answer back.
    Undo,
    /// Chooses the answer at this place, of the request on this line.
    Choice(String, usize),
    /// Goes to the question at this place, of the request on this line.
    Part(String, usize),
    /// Writes an answer to the request on this line.
    Reply(String),
    /// Sends what is chosen for the request on this line.
    Send(String),
    /// Goes on after an answer.
    Next,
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

/// The request in front of the person, as it was last read.
#[derive(Clone, Debug)]
struct Asked {
    item: Item,
    /// The mission of its agent, while it is open.
    mission: Option<String>,
}

/// The state of « For you », and of the requests over a conversation.
#[derive(Clone, Debug, Default)]
// Independent facts of the screen.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Inbox {
    /// The answers given.
    out: Outbox,
    /// What is chosen for each request, by its subject.
    picks: BTreeMap<String, Pick>,
    /// The request just answered, which is still on screen, and its place in the
    /// list.
    flown: Option<String>,
    place: usize,
    /// The line they were on when the window closed, and who was selected in the
    /// tree: they come back to it, unless they chose another agent there.
    was_on: Option<(String, Option<String>)>,
    /// What the person acted on, a session or a mission: a window says what
    /// comes of it.
    mine: Vec<String>,
    /// The request that volee itself just did what was chosen for: it leaves the
    /// list for that, and nobody else answered it.
    done: Option<String>,
    /// What the person has in front of them: the request, and its page.
    asked: Option<Asked>,
    page: Option<String>,
    /// How far it is scrolled, and the parts of its text that were on screen.
    scroll: usize,
    seen: BTreeSet<usize>,
    /// All of them were.
    read: bool,
    /// What is chosen moved: it is brought in sight.
    follow: bool,
    /// It is longer than its room, as last drawn.
    long: bool,
    /// Whether the last messages of the agent are shown: as the person asked,
    /// and as last drawn.
    /// The whole request of the finished work is shown, in place of its three
    /// parts: `v`.
    whole: bool,
    context: Option<bool>,
    context_drawn: bool,
    /// They are there in the place of the request.
    covered: bool,
    pub(crate) hits: Vec<(Rect, Click)>,
}

impl Inbox {
    /// What is on screen is to be read again before it takes an answer.
    pub(crate) fn read_again(&mut self) {
        self.page = None;
        self.flown = None;
    }
}

impl App {
    /// Whether one of the two windows of what is for the person is open: what
    /// waits for an answer (Messages), or the finished work (To review).
    pub(crate) fn inbox_drawn(&self) -> bool {
        matches!(self.drawer(), Some(Drawer::Messages | Drawer::ToReview))
    }

    /// Whether that window shows its lines, and not what agents told each other.
    pub(crate) fn on_the_lines(&self) -> bool {
        self.inbox_drawn() && !self.talking()
    }

    /// Whether « For you », or To review, is what the screen shows.
    pub(crate) fn on_the_inbox(&self) -> bool {
        self.on_the_lines() && self.live.is_none() && self.asks.is_none() && self.popup.is_none()
    }

    /// Whether the line of `session` left with the answer given here.
    pub(crate) fn just_settled(&self, session: &str) -> bool {
        self.inbox.out.left(session) && self.inbox_card(session).is_none()
    }

    /// Whether the request `id` was answered here, and its answer is not proven to
    /// have been lost.
    pub(crate) fn answered_here(&self, id: &str) -> bool {
        self.inbox.out.answered(id)
    }

    /// The lines of the window on screen: the finished work in To review, and
    /// everywhere else what Messages has.
    pub(crate) fn requests(&self) -> Vec<String> {
        if self.drawn(Drawer::ToReview) {
            self.to_review()
        } else {
            self.to_answer()
        }
    }

    /// What waits for an answer and what is only to read, each in its order.
    fn sorted(&self) -> (Vec<String>, Vec<String>) {
        let mut waits = Vec::new();
        let mut to_read = Vec::new();
        let mut above = Vec::new();
        for line in self.messages() {
            match self.item(&line) {
                Some(item) if item.waits() => waits.push(line),
                Some(item) if item.kind == Kind::AsksAbove => above.push(line),
                Some(_) => to_read.push(line),
                None => {}
            }
        }
        waits.extend(self.besides());
        waits.extend(self.unassigned());
        let opinions = self.opinions.iter().map(items::opinion_line);
        waits.extend(opinions.filter(|line| !self.inbox.out.answered(line)));
        waits.append(&mut above);
        (waits, to_read)
    }

    /// The lines of Messages, in the order `n` goes: what waits for the person,
    /// the launches that do, the actions nobody has, what they are asked an opinion on, what an agent
    /// above was asked. Each is the session of its agent, but for an action and
    /// an opinion, which have a line of their own.
    pub(crate) fn to_answer(&self) -> Vec<String> {
        self.sorted().0
    }

    /// The lines of To review: the finished work, which holds nobody up. Each is
    /// the session of its agent.
    pub(crate) fn to_review(&self) -> Vec<String> {
        self.sorted().1
    }

    /// The window that has `line`: To review for a finished work, Messages for
    /// the rest, and for what is in neither.
    pub(crate) fn window_of(&self, line: &str) -> Drawer {
        let asked = self.to_answer();
        let finished = self.to_review();
        let has = |lines: &[String]| lines.iter().any(|one| one == line);
        if !has(&asked) && has(&finished) {
            Drawer::ToReview
        } else {
            Drawer::Messages
        }
    }

    /// The line of `id`: itself, or that of the action its mission has nobody for,
    /// or of the opinion its agent asks for.
    pub(crate) fn inbox_line(&self, id: &str) -> Option<String> {
        let lines = self.requests();
        if lines.iter().any(|line| line == id) {
            return Some(id.to_owned());
        }
        let of = |line: &&String| self.whose_line(line).as_deref() == Some(id);
        lines.iter().find(of).cloned()
    }

    /// The session of the agent whose line this is; itself, but for an opinion and
    /// for an action, which is on the line of its mission.
    pub(crate) fn whose_line(&self, line: &str) -> Option<String> {
        if let Some((card, _)) = self.action_on(line) {
            let mission = self.line_or_coordinator_of(&card.name)?;
            return Some(mission.session_id.clone());
        }
        if let Some(waiting) = self.waiting_on(line) {
            return waiting.by.session.clone();
        }
        match self.opinion_on(line) {
            Some(card) => card.session_id.clone(),
            None => Some(line.to_owned()),
        }
    }

    /// Keeps the cursor on a line of the screen, and notes what is in front of
    /// the person.
    pub(crate) fn settle_inbox(&mut self) {
        self.follow_answers();
        // Over it, the birds choose among all of them.
        let here = self.on_the_inbox() && !self.aviary.on;
        if here && self.act.mode == Mode::None && self.flown().is_none() {
            let lines = self.requests();
            let on_a_line = self.selected.as_ref().is_some_and(|id| lines.contains(id));
            if let Some(first) = lines.into_iter().next().filter(|_| !on_a_line) {
                self.selected = Some(first);
            }
        }
        // The person went elsewhere: coming back there is coming to what is asked.
        if self.flown().is_none() {
            self.inbox.flown = None;
        }
        let item = self.inbox_item();
        let page = item.as_ref().map(Item::page);
        self.inbox.asked = item.map(|item| {
            let mission = self.agent(&item.session).and_then(|a| a.mission.clone());
            let mission = mission.filter(|name| self.mission_is_open(name));
            Asked { item, mission }
        });
        if self.inbox.page != page {
            self.inbox.page = page;
            self.inbox.scroll = 0;
            self.inbox.seen.clear();
            self.inbox.read = false;
            // Another request is there to be read itself.
            self.inbox.context = self.inbox.context.filter(|shown| !shown);
        }
    }

    /// The page in front of the person: another one is read before it takes an
    /// answer.
    pub(crate) fn page_here(&self) -> Option<String> {
        self.inbox_item().map(|item| item.page())
    }

    /// How often the screen moves by itself: while an answer waits to leave, or
    /// while a held request counts down.
    pub(crate) fn inbox_pace(&self) -> Option<u64> {
        let item = self.inbox_item();
        // It says that it can be answered as soon as it can.
        let fresh = item
            .as_ref()
            .is_some_and(|item| !self.armed_for(&item.page(), READ_MS));
        let counts = item.and_then(|item| item.ends).map(|_| 1_000);
        let mut paces = [fresh.then_some(100), self.outbox_pace(), counts].into_iter();
        paces.by_ref().flatten().min()
    }

    /// A key of Messages; `None` when the rest of the interface takes it.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn inbox_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        if !self.inbox_drawn() || self.act.mode != Mode::None {
            return None;
        }
        let plain = (key.modifiers - KeyModifiers::SHIFT).is_empty();
        if self.talking() {
            if self.talk.picking.is_none()
                && plain
                && matches!(key.code, KeyCode::Tab | KeyCode::BackTab)
            {
                return Some(self.turn_to(false));
            }
            return self.story_key(key);
        }
        if !self.on_the_inbox() {
            return None;
        }
        match key.code {
            // To review has one part.
            KeyCode::Tab | KeyCode::BackTab if plain && self.drawn(Drawer::ToReview) => {
                return Some(None);
            }
            KeyCode::Tab | KeyCode::BackTab if plain => return Some(self.turn_to(true)),
            KeyCode::Esc | KeyCode::Char('q') if plain => {
                self.close_drawer();
                self.settle_inbox();
                return Some(None);
            }
            _ => {}
        }
        if let Some(done) = self.box_key(key) {
            return Some(done);
        }
        // With nothing in front of the person, there is nothing to choose.
        let chooses = matches!(
            key.code,
            KeyCode::Up | KeyCode::Down | KeyCode::Enter | KeyCode::Char('j' | 'k' | '1'..='9')
        );
        if plain && self.inbox_item().is_none() {
            let nothing = if self.drawn(Drawer::ToReview) {
                "Nothing here is to review."
            } else {
                "Nothing here waits for an answer."
            };
            if chooses {
                self.say(nothing.to_owned());
                return Some(None);
            }
            if key.code == KeyCode::Char('i') {
                self.say(nothing.to_owned());
                self.hold_the_sentence();
                return Some(None);
            }
        }
        None
    }

    /// The keys of the bottom border in `width` columns: only those that do
    /// something now, the least useful ones left out first.
    pub(crate) fn message_keys(&self, width: u16) -> Option<String> {
        let free =
            self.inbox_drawn() && self.overlay.is_none() && !self.filtering && self.setup.is_none();
        if !free {
            return None;
        }
        if self.conversing() {
            return Some(fitted(self.conversation_keys(), width));
        }
        if self.talking() {
            return Some(fitted(self.story_keys(), width));
        }
        let mut keys = self.box_keys();
        // Every key of a finished work stays on its line: where the words do
        // not fit, shorter ones for the same letters.
        let long = |keys: &[(u8, String)]| {
            let words: usize = keys
                .iter()
                .map(|(_, words)| words.chars().count() + 3)
                .sum();
            words > usize::from(width) + 3
        };
        if self.drawn(Drawer::ToReview) && long(&keys) {
            for (_, words) in &mut keys {
                let short = match words.as_str() {
                    "↵ read the change" => "↵ read",
                    "f ask for a fix" => "f fix",
                    "o its conversation" => "o talk",
                    "v the request" => "v request",
                    "a the explanation" => "a explain",
                    "↑↓ next work" => "↑↓ next",
                    "ctrl-d ctrl-u scroll" => "ctrl-d/u",
                    _ => continue,
                };
                short.clone_into(words);
            }
        }
        // To review has one part: `tab` does nothing there.
        if self.act.mode == Mode::None && !self.drawn(Drawer::ToReview) {
            keys.push((9, "tab between agents".to_owned()));
        }
        Some(fitted(keys, width))
    }

    /// The keys of the request in front of the person, each with its rank: the
    /// first ones are the last to go.
    #[allow(clippy::too_many_lines)] // One list of keys per kind of line, read in one place.
    pub(crate) fn box_keys(&self) -> Vec<(u8, String)> {
        let mut keys: Vec<(u8, String)> = Vec::new();
        let mut key = |rank: u8, words: &str| keys.push((rank, words.to_owned()));
        if matches!(self.act.mode, Mode::Words(_)) {
            let kept = self.inbox_item().is_some_and(|item| item.tabs.len() > 1);
            key(
                0,
                if kept {
                    "↵ keep your answer"
                } else {
                    "↵ send your answer"
                },
            );
            key(1, "esc back to the answers, your words stay");
            key(2, "ctrl-u clear");
            return keys;
        }
        if self.act.mode != Mode::None {
            return keys;
        }
        let over = self.asks.is_some();
        if self.flown().is_some() {
            key(0, "↵ go on");
            if self.can_undo() {
                key(1, "u undo");
            }
            key(4, "o its conversation");
            return keys;
        }
        let Some(item) = self.inbox_item() else {
            if self.can_undo() {
                key(1, "u undo");
            }
            return keys;
        };
        // A finished work has no list of choices: one line of keys, each with
        // the meaning it has in the review window.
        if self.drawn(Drawer::ToReview)
            && item.kind == Kind::ToRead
            && self.has_parts(&item.session)
        {
            if self.inbox.whole {
                key(0, "v back to the three parts");
                key(1, "y copy");
            } else {
                key(0, "↵ read the change");
                key(1, "m merge");
                key(1, "f ask for a fix");
                key(2, "z later");
                key(2, "x seen");
                key(3, "i write");
                key(4, "o its conversation");
                key(3, "v the request");
                key(4, "a the explanation");
            }
            if self.can_undo() {
                key(2, "u undo");
            }
            if self.inbox.long {
                key(5, "ctrl-d ctrl-u scroll");
            }
            if self.requests().len() > 1 {
                key(5, "↑↓ next work");
            }
            return keys;
        }
        if item.recap() {
            key(0, "↵ send");
            key(1, "h go back");
        } else {
            let many = item.choices.len().min(9);
            let from = item.first;
            let review = self.drawn(Drawer::ToReview);
            match many {
                0 => {}
                1 => key(1, &format!("{from} choose")),
                _ if review => key(1, &format!("{from}-{} choose", from + many - 1)),
                _ => key(1, &format!("↑↓ {from}-{} choose", from + many - 1)),
            }
            if review && self.requests().len() > 1 {
                key(2, "↑↓ next work");
            }
            if item.several() {
                key(3, "space tick");
            }
            if item.chosen() != Chosen::Nothing {
                key(0, &format!("↵ {}", self.verb(&item)));
            } else if review && item.kind == Kind::ToRead {
                key(0, "↵ changes");
            }
            // The first `m` opens the work, the next one asks: as from choice 1.
            if review && item.delta.is_some() && self.can_press(crate::can::Do::Merge).is_ok() {
                key(3, "m merge");
            }
            if item.tabs.len() > 1 {
                key(4, "h l questions");
            }
            if item.takes_words() {
                key(2, "i write");
            }
        }
        if self.can_undo() {
            key(1, "u undo");
        }
        if self.inbox.long {
            key(2, "ctrl-d ctrl-u scroll");
        }
        if item.look.is_some() {
            key(3, "e see what it shows");
        }
        // An action has no conversation, and is not set aside.
        let agent = self.agent(&item.session);
        let agent = agent.filter(|_| item.kind != Kind::Unassigned);
        if item.kind == Kind::Opinion {
            key(3, "x set aside");
        } else if item.kind != Kind::Beside
            && agent.is_some_and(|agent| self.may_set_aside(agent).is_some())
        {
            key(5, "x it does not wait for me");
        }
        if item.kind == Kind::ToRead && item.delta.is_some() && !over {
            key(5, "d changes");
        }
        if !over && self.context_of(&item).is_some() {
            key(6, "c context");
        }
        // In To review the arrows go to the next work, and `n` to who waits.
        if !self.drawn(Drawer::ToReview) && self.lines_here().len() > 1 {
            key(4, "n next, it comes back");
        }
        if agent.is_some_and(Self::has_a_screen) {
            key(7, "o its conversation");
        }
        keys
    }

    /// What `Enter` does with what is chosen for `item`.
    fn verb(&self, item: &Item) -> &'static str {
        match item.chosen() {
            Chosen::One(at) => match item.choices[at].go {
                Go::Read | Go::Open | Go::Release => return "open",
                Go::Later => return "keep for later",
                Go::Seen => return "put away",
                Go::NotWaiting(_) => return "set aside",
                Go::Resume => return "tell it",
                Go::Launch => return "launch",
                Go::Give => return "give it",
                Go::Drop => return "drop it",
                Go::Join(_) => return "join",
                Go::Beside => return "open it beside",
                _ => {}
            },
            Chosen::All => return "send",
            _ => {}
        }
        if item.tabs.len() > 1 {
            "keep"
        } else if self.leaves_at_once(item) {
            "send now"
        } else {
            "send"
        }
    }

    /// What a click at `at` does; `None` when it is on nothing of this screen.
    pub(crate) fn inbox_hit(&self, at: Position) -> Option<Click> {
        let free = matches!(self.act.mode, Mode::None | Mode::Words(_)) || self.conversing();
        let shown = self.inbox_drawn() || self.asks.is_some();
        if !shown || !free || self.overlay.is_some() {
            return None;
        }
        let mut hits = self.inbox.hits.iter().rev();
        hits.find(|(area, _)| area.contains(at))
            .map(|(_, click)| click.clone())
    }

    /// The request on `line`, when it is still the one in front of the person.
    fn still_on(&mut self, line: &str) -> Option<Item> {
        let item = self.inbox_item().filter(|item| item.line == line);
        if item.is_none() {
            self.say("That line is no longer there.".to_owned());
            self.hold_the_sentence();
        }
        item
    }

    /// Does what was clicked, as it was when the button went down.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn inbox_click(&mut self, click: Click) -> Option<Option<Effect>> {
        Some(match click {
            Click::Tab(between) => {
                self.leave_the_field();
                self.turn_to(between)
            }
            Click::Undo => {
                self.undo();
                None
            }
            Click::Node(node) => {
                self.node_click(node);
                None
            }
            Click::Pick => self.story_key(KeyCode::Char('/').into()).flatten(),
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
            Click::Choice(line, at) => {
                if let Some(item) = self.still_on(&line) {
                    self.choose(&item, at);
                }
                None
            }
            Click::Part(line, step) => {
                if let Some(item) = self.still_on(&line) {
                    self.part_at(&item, step);
                }
                None
            }
            Click::Reply(line) => {
                if self.still_on(&line).is_none() {
                    return Some(None);
                }
                self.leave_the_field();
                self.box_key(KeyCode::Char('i').into()).flatten()
            }
            Click::Send(line) => {
                let Some(item) = self.still_on(&line) else {
                    return Some(None);
                };
                self.leave_the_field();
                // As it is with what was just written.
                let item = self.inbox_item().unwrap_or(item);
                self.send(&item)
            }
            Click::Next => self.box_key(KeyCode::Enter.into()).flatten(),
        })
    }

    /// The wheel over Messages; `false` when it moves what it moves elsewhere.
    pub(crate) fn wheel(&mut self, down: bool) -> bool {
        if self.overlay.is_some() {
            return false;
        }
        if self.answers_here() {
            self.turn_text(down);
            return true;
        }
        if !self.talking() {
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
}

/// `keys` on one line of `width` columns: those of the highest rank go first.
pub(crate) fn fitted(mut keys: Vec<(u8, String)>, width: u16) -> String {
    let line = |keys: &[(u8, String)]| {
        let words: Vec<&str> = keys.iter().map(|(_, words)| words.as_str()).collect();
        words.join("   ")
    };
    while keys.len() > 1 && line(&keys).chars().count() > usize::from(width) {
        let least = keys.iter().map(|(rank, _)| *rank).max().unwrap_or(0);
        // The last one of that rank.
        if let Some(at) = keys.iter().rposition(|(rank, _)| *rank == least) {
            keys.remove(at);
        }
    }
    line(&keys)
}

#[cfg(test)]
pub(crate) mod beside_tests;
#[cfg(test)]
pub(crate) mod finished_tests;
#[cfg(test)]
mod gone_tests;
#[cfg(test)]
mod story_tests;
#[cfg(test)]
mod tests;
