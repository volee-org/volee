//! How the person answers: the request in front of them, its keys, and what
//! `Enter` sends. The same on « For you » and over a conversation.
//!
//! A digit or an arrow chooses, `Enter` sends, and `Enter` with nothing chosen
//! sends nothing (ADR 0071). A request that just came takes no key for a moment,
//! and no answer before its text was on screen to the end.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_proto::act::Decision;
use volee_proto::subject::AnswerParams;
use volee_proto::ui::{DecisionCard, DecisionKind, UiAgent};
use volee_proto::work::{Answer, Change};

use super::Asked;
use super::items::{Chosen, Go, Item, Kind, answer_to, verdict};
use super::outbox::{Given, Leaves, Way};
use super::pick::Part;
use crate::act::{Call, GUARD_MS, Mode, asked};
use crate::app::{App, Connection, Effect};
use crate::can::{Do, UNREACHABLE};
use crate::drawer::Drawer;
use crate::live::ViewMode;
use crate::select::text::checked;

/// How long a request is on screen before a key chooses or sends anything: the
/// one that follows an answer comes under the same fingers.
pub(crate) const READ_MS: i64 = 700;
/// The lines `ctrl-d` and `ctrl-u` move by.
const TURN: usize = 4;
/// The files a browser or a viewer shows better than an editor.
const SHOWN: [&str; 9] = [
    "png", "jpg", "jpeg", "gif", "webp", "svg", "pdf", "html", "htm",
];

impl App {
    /// Whether requests are answered on this screen now: never under a view that
    /// takes their place (finished work, a result), where nobody reads them.
    pub(crate) fn answers_here(&self) -> bool {
        let free = matches!(self.act.mode, Mode::None | Mode::Words(_));
        free && (self.asks.is_some() || self.on_the_inbox())
    }

    /// The line in front of the person: over a conversation, or on « For you ».
    pub(super) fn line_here(&self) -> Option<&str> {
        match &self.asks {
            Some(asks) => asks.line(),
            None if self.on_the_inbox() => self.selected.as_deref(),
            None => None,
        }
    }

    /// The lines the person goes through here.
    pub(super) fn lines_here(&self) -> Vec<String> {
        if self.asks.is_some() {
            self.asks_lines()
        } else {
            self.requests()
        }
    }

    pub(crate) fn come_to(&mut self, line: Option<String>) {
        self.inbox.flown = None;
        match &mut self.asks {
            Some(asks) => asks.turn_to(line),
            None => {
                if line.is_some() {
                    self.selected = line;
                }
            }
        }
        self.arm();
    }

    /// The answer just given, while it is still what the screen shows.
    pub(crate) fn flown(&self) -> Option<&Given> {
        let given = self.inbox.out.given(self.inbox.flown.as_deref()?)?;
        (Some(given.line.as_str()) == self.line_here()).then_some(given)
    }

    /// The request in front of the person.
    pub(crate) fn inbox_item(&self) -> Option<Item> {
        if self.flown().is_some() {
            return None;
        }
        let line = self.line_here()?;
        let there = self.lines_here().iter().any(|other| other == line);
        there.then(|| self.item(line))?
    }

    /// The card volee answers for `item`.
    fn held_card(&self, item: &Item) -> Option<&DecisionCard> {
        let id = item.card.as_deref()?;
        let late = self.snapshot.lapsed.iter().map(|late| &late.card);
        let mut cards = self.snapshot.decisions.iter().chain(late);
        cards.find(|card| card.id == id)
    }

    fn part_of(&mut self, item: &Item) -> &mut Part {
        let pick = self.inbox.picks.entry(item.subject()).or_default();
        pick.part_mut(item.step)
    }

    /// Whether `item` was in front of the person for a moment: what comes under
    /// their fingers takes none of the keys that were for the one before.
    fn was_there(&mut self, item: &Item) -> bool {
        let there = self.armed_for(&item.page(), READ_MS);
        if !there {
            self.dropped("key");
        }
        there
    }

    /// Whether an answer may be given to `item` now.
    fn may_answer(&mut self, item: &Item) -> bool {
        if matches!(self.connection, Connection::Offline(_)) {
            self.say(UNREACHABLE.to_owned());
            // What follows may be words for it, and no key of what comes next.
            self.hold_the_sentence();
            return false;
        }
        if !self.was_there(item) {
            return false;
        }
        if item.card.is_some() && !self.inbox.read {
            self.say("Read it to its end first: ctrl-d goes down.".to_owned());
            return false;
        }
        true
    }

    /// A key on the request in front of the person; `None` when it is not one.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn box_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('d') if control => self.turn_text(true),
            KeyCode::Char('u') if control => self.turn_text(false),
            _ if !(key.modifiers - KeyModifiers::SHIFT).is_empty() => return None,
            KeyCode::PageDown => self.turn_text(true),
            KeyCode::PageUp => self.turn_text(false),
            KeyCode::Char('u') => {
                let writes = !self.can_undo();
                self.undo();
                if writes {
                    self.hold_the_sentence();
                }
            }
            _ if self.flown().is_some() => return self.flown_key(key),
            code => {
                let item = self.inbox_item()?;
                return self.item_key(&item, code);
            }
        }
        Some(None)
    }

    /// Moves what is asked, when it is longer than its room.
    pub(super) fn turn_text(&mut self, down: bool) {
        self.inbox.scroll = if down {
            self.inbox.scroll.saturating_add(TURN)
        } else {
            self.inbox.scroll.saturating_sub(TURN)
        };
    }

    #[allow(clippy::option_option)] // As every key handler here.
    fn flown_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        match key.code {
            KeyCode::Enter => match self.after_answer() {
                None if self.asks.is_some() => self.close_asks(key),
                next => self.come_to(next),
            },
            KeyCode::Char('o') => {
                let session = self.flown()?.session.clone();
                return Some(self.converse(&session, ViewMode::Normal));
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Char('j' | 'k' | 'i' | '1'..='9') => {
                self.say("It is answered: ↵ goes on, u takes it back while it waits.".to_owned());
                self.hold_unless_it_writes();
            }
            _ => return None,
        }
        Some(None)
    }

    /// The line after the one that was answered: the next that waits, else the
    /// first that waits, else what is left.
    pub(crate) fn after_answer(&self) -> Option<String> {
        let lines = self.lines_here();
        let waits = |line: &&String| self.item(line).is_some_and(|item| item.waits());
        let next = lines
            .iter()
            .skip(self.inbox.place)
            .find(waits)
            .or_else(|| lines.iter().find(waits));
        // In To review nothing waits: the work after this one, then the first.
        let here = |line: &String| Some(line) == self.selected.as_ref();
        let after = lines.iter().position(here).and_then(|at| lines.get(at + 1));
        let after = after.filter(|_| self.drawn(Drawer::ToReview));
        next.or(after).or_else(|| lines.first()).cloned()
    }

    /// The line after the one in front of the person, or the one before: where the
    /// list ends it stays.
    fn step_line(&mut self, forward: bool) {
        let lines = self.requests();
        let here = |line: &String| Some(line) == self.selected.as_ref();
        let next = match (lines.iter().position(here), forward) {
            (Some(at), true) => at + 1,
            (Some(at), false) => at.saturating_sub(1),
            (None, _) => 0,
        };
        if let Some(line) = lines.get(next) {
            self.come_to(Some(line.clone()));
        }
    }

    #[allow(clippy::option_option)] // As every key handler here.
    fn item_key(&mut self, item: &Item, code: KeyCode) -> Option<Option<Effect>> {
        let answers = matches!(
            code,
            KeyCode::Up
                | KeyCode::Down
                | KeyCode::Enter
                | KeyCode::Char('j' | 'k' | 'i' | 'y' | 'a' | 't' | '1'..='9')
        );
        if self.inbox.covered && answers {
            // Nobody chooses among answers that are not on screen.
            self.inbox.context = None;
            self.inbox.covered = false;
            self.say("Here is the request again.".to_owned());
            return Some(None);
        }
        let review = self.drawn(Drawer::ToReview);
        let parts = review && item.kind == Kind::ToRead && self.has_parts(&item.session);
        if let Some(done) = parts.then(|| self.finished_key(item, code)).flatten() {
            return Some(done);
        }
        match code {
            // In To review the arrows walk the finished work.
            KeyCode::Up | KeyCode::Char('k') if review => {
                self.inbox.whole = false;
                self.step_line(false);
                return Some(self.read_summary());
            }
            KeyCode::Down | KeyCode::Char('j') if review => {
                self.inbox.whole = false;
                self.step_line(true);
                return Some(self.read_summary());
            }
            KeyCode::Up | KeyCode::Char('k') => self.step_choice(item, false),
            KeyCode::Down | KeyCode::Char('j') => self.step_choice(item, true),
            KeyCode::Char(c @ '1'..='9') => self.digit(item, usize::from(c as u8 - b'0')),
            KeyCode::Char(' ') if item.several() => match item.at {
                Some(at) => self.choose(item, at),
                None => self.say("No answer is under the cursor: ↓ goes to the first.".to_owned()),
            },
            KeyCode::Enter => return Some(self.send(item)),
            KeyCode::Left | KeyCode::Char('h') => self.turn_part(item, false),
            KeyCode::Right | KeyCode::Char('l') => self.turn_part(item, true),
            KeyCode::Char('i') if matches!(item.kind, Kind::Unassigned | Kind::Beside) => {
                self.say(item.not_aside().to_owned());
                self.hold_the_sentence();
            }
            KeyCode::Char('i') => {
                if self.asks.is_some() && !self.on_its_own() {
                    self.drop_the_word(KeyCode::Char('i').into());
                    return Some(None);
                }
                let effect = self.words_for(item);
                self.hold_unless_it_writes();
                return Some(effect);
            }
            KeyCode::Char('o' | 'e') if !self.armed_for(&item.page(), GUARD_MS) => {
                self.dropped("key");
                self.hold_the_sentence();
            }
            KeyCode::Char('o' | 'x') if item.kind == Kind::Unassigned => {
                self.say(item.not_aside().to_owned());
            }
            KeyCode::Char('x') if item.kind == Kind::Beside => {
                self.say(item.not_aside().to_owned());
            }
            KeyCode::Char('o') => {
                let session = item.session.clone();
                return Some(self.converse(&session, ViewMode::Normal));
            }
            KeyCode::Char('x') if self.asks.is_some() && !self.on_its_own() => {
                self.drop_the_word(KeyCode::Char('x').into());
            }
            KeyCode::Char('x') => return Some(self.set_aside(item)),
            KeyCode::Char('e') if item.look.is_some() => return Some(self.look_at(item)),
            // Not the folder of its agent, as elsewhere: nothing here says so.
            KeyCode::Char(c @ ('e' | 'E')) if item.kind == Kind::Opinion => {
                self.say(if item.look.is_some() {
                    format!("{c} opens nothing here: e opens what it shows.")
                } else {
                    format!("{c} opens nothing here: this opinion comes with nothing to look at.")
                });
                self.hold_the_sentence();
            }
            KeyCode::Char('c') if self.asks.is_none() => {
                if self.context_of(item).is_some() {
                    let shown = self.inbox.context_drawn;
                    self.inbox.context = Some(!shown);
                } else {
                    let words = "volee has none of its last messages: o opens its conversation.";
                    self.say(words.to_owned());
                }
            }
            // The letters of before 0.30 choose, and send nothing.
            KeyCode::Char(c @ ('y' | 'a' | 't')) => self.letter(item, c),
            KeyCode::Char('r') if item.kind == Kind::Permission => {
                self.say("i denies it, and says why in your own words.".to_owned());
                self.hold_the_sentence();
            }
            _ => return None,
        }
        Some(None)
    }

    fn letter(&mut self, item: &Item, c: char) {
        let go = match c {
            'y' => Go::Allow,
            'a' => Go::Always,
            _ => Go::Terminal,
        };
        if let Some(at) = item.choices.iter().position(|choice| choice.go == go) {
            self.choose(item, at);
        } else if go == Go::Always && item.kind == Kind::Permission {
            self.say("Claude Code suggests no rule here: 1 allows it once.".to_owned());
        } else {
            let words = format!("{c} answers nothing here: a digit or ↓ chooses, ↵ sends.");
            self.say(words);
        }
    }

    fn digit(&mut self, item: &Item, digit: usize) {
        if item.choices.is_empty() {
            self.say(if item.recap() {
                "Your answers are all there: h changes one, ↵ sends them.".to_owned()
            } else {
                "It offers no answer: i writes yours.".to_owned()
            });
            return;
        }
        let Some(at) = digit.checked_sub(item.first) else {
            let agent = self.agent(&item.session);
            let lost = agent.is_some_and(|agent| agent.doubt.is_some());
            self.say(if lost {
                "volee does not know where it went on: no conversation to open.".to_owned()
            } else {
                "It ended: it has no conversation to open.".to_owned()
            });
            self.hold_the_sentence();
            return;
        };
        if at >= item.choices.len() {
            let last = item.first + item.choices.len() - 1;
            self.say(format!(
                "There is no answer {digit}: the last one is {last}."
            ));
            return;
        }
        self.choose(item, at);
    }

    /// Chooses the answer at `at`, or ticks it. Nothing leaves.
    pub(super) fn choose(&mut self, item: &Item, at: usize) {
        let Some(choice) = item.choices.get(at) else {
            return;
        };
        if !self.was_there(item) {
            return;
        }
        self.leave_the_field();
        let several = choice.ticked.is_some();
        self.part_of(item).choose(at, several);
        self.inbox.follow = true;
    }

    fn step_choice(&mut self, item: &Item, down: bool) {
        let many = item.choices.len();
        if many == 0 {
            self.say(if item.recap() {
                "Your answers are all there: h changes one, ↵ sends them.".to_owned()
            } else {
                "It offers no answer: i writes yours.".to_owned()
            });
            return;
        }
        if self.was_there(item) {
            self.part_of(item).step(down, many, item.several());
            self.inbox.follow = true;
        }
    }

    /// Goes to the question before this one or after it.
    pub(super) fn turn_part(&mut self, item: &Item, forward: bool) {
        let many = item.tabs.len();
        if many < 2 {
            self.say("There is one question here.".to_owned());
            return;
        }
        let pick = self.inbox.picks.entry(item.subject()).or_default();
        let before = pick.step;
        pick.turn(forward, many);
        if forward && pick.step == before && before + 1 == many {
            let words = "Answer this one first: ↵ keeps it and goes on.";
            self.say(words.to_owned());
        }
    }

    /// Shows the question at `step`, once it can be.
    pub(super) fn part_at(&mut self, item: &Item, step: usize) {
        if step < item.tabs.len() {
            self.leave_the_field();
            let pick = self.inbox.picks.entry(item.subject()).or_default();
            pick.step = step;
        }
    }

    /// The keys of a finished work in To review, which has no list of choices:
    /// one letter each, with the meaning it has in the review window (the
    /// table of docs/src/content/docs/reference/keys.md). None for a key that means here
    /// what it means on every request: the arrows, `↵`, `i`, `o`, `m`, `f`.
    #[allow(clippy::option_option)] // As every key handler here.
    fn finished_key(&mut self, item: &Item, code: KeyCode) -> Option<Option<Effect>> {
        match code {
            KeyCode::Char('v') => {
                self.inbox.whole = !self.inbox.whole;
                self.inbox.scroll = 0;
                if self.inbox.whole && self.request_of(&item.session).is_none() {
                    self.inbox.whole = false;
                    self.say(
                        "volee has no request for this agent: o opens its conversation.".to_owned(),
                    );
                }
            }
            KeyCode::Esc if self.inbox.whole => self.inbox.whole = false,
            // The request as it was written, for another window.
            KeyCode::Char('y') if self.inbox.whole => {
                let whole = self
                    .request_of(&item.session)
                    .map(|told| told.whole.clone())?;
                return Some(Some(Effect::Copy(whole)));
            }
            KeyCode::Char('x') => {
                self.inbox.whole = false;
                self.saw(item);
                return Some(self.read_summary());
            }
            KeyCode::Char('z') => {
                self.inbox.whole = false;
                let next = self.after_answer();
                self.come_to(next);
                self.mention(format!("Kept for later: {} stays in To review.", item.name));
                return Some(self.read_summary());
            }
            // The explanation is read where the change is: in the review window.
            KeyCode::Char('a') => {
                return Some(self.open_review_explained(&item.session.clone()));
            }
            KeyCode::Char('1'..='9') => {
                let words = "The digits are gone here: ↵ reads the change, m merges, f asks for a \
                             fix, z later, x seen.";
                self.say(words.to_owned());
                self.hold_the_sentence();
            }
            KeyCode::Char('c') => {
                let words = "c is a remark, where a change is read: v shows the request here, o \
                             its conversation.";
                self.say(words.to_owned());
                self.hold_the_sentence();
            }
            _ => return None,
        }
        Some(None)
    }

    /// `Enter`: sends what is chosen, or does it when it is volee that does.
    pub(super) fn send(&mut self, item: &Item) -> Option<Effect> {
        if !self.was_there(item) {
            self.hold_what_follows();
            return None;
        }
        let at = match item.chosen() {
            // On a finished work, with nothing chosen: its change, to read.
            Chosen::Nothing if item.kind == Kind::ToRead && self.drawn(Drawer::ToReview) => {
                return self.open_review(&item.session.clone());
            }
            Chosen::Nothing => {
                let words = if item.several() {
                    "Tick an answer first: space or a digit. ↵ alone sends nothing."
                } else if item.choices.is_empty() {
                    "It has no answer yet: i writes yours."
                } else {
                    "Nothing is chosen: ↓ or a digit first. ↵ alone sends nothing."
                };
                self.say(words.to_owned());
                return None;
            }
            Chosen::One(at) => at,
            _ => return self.answers(item),
        };
        match item.choices[at].go {
            Go::Read => self.open_selected().flatten(),
            Go::Open => self.converse(&item.session.clone(), ViewMode::Normal),
            Go::Later => {
                let next = self.after_answer();
                self.come_to(next);
                self.mention(format!("Kept for later: {} stays in To review.", item.name));
                None
            }
            Go::Seen => {
                self.saw(item);
                None
            }
            Go::NotWaiting(_) => self.set_aside(item),
            Go::Resume => {
                self.inbox.done = Some(item.subject());
                self.tell_to_go_on(&item.session)
            }
            go @ (Go::Join(_) | Go::Beside | Go::Drop) if item.kind == Kind::Beside => {
                self.on_waiting(item, go)
            }
            go @ (Go::Launch | Go::Give | Go::Drop | Go::Release) => self.on_action(item, go),
            _ => self.answers(item),
        }
    }

    /// The person saw the finished work of `item`: it leaves the list.
    fn saw(&mut self, item: &Item) {
        let lines = self.lines_here();
        let at = lines.iter().position(|line| *line == item.line);
        self.inbox.place = at.unwrap_or(0);
        if !self.see(&item.session) {
            self.say(format!("{} has no finished work now.", item.name));
            return;
        }
        let next = self.after_answer();
        self.come_to(next);
        self.mention(format!(
            "Seen: {} left this list. W has its worktree while its work is not in its base.",
            item.name
        ));
    }

    /// Asks the daemon for what was chosen for an action nobody has. It says who does
    /// it, or why not: whoever was free may not be any more.
    fn on_action(&mut self, item: &Item, go: Go) -> Option<Effect> {
        let (card, action) = self.action_on(&item.line)?;
        let (mission, id) = (card.name.clone(), action.id);
        if matches!(self.connection, Connection::Offline(_)) {
            self.say(UNREACHABLE.to_owned());
            return None;
        }
        if go == Go::Release {
            match self.can(Do::Release) {
                Ok(()) => self.confirm_release(&mission),
                Err(why) => self.say(why),
            }
            return None;
        }
        let (what, busy) = if go == Go::Drop {
            (Change::Drop { id }, "dropping the action…")
        } else {
            let what = Change::Start {
                id,
                // What was named for it before stays.
                model: None,
                effort: None,
                now: go == Go::Launch,
                untested: false,
            };
            (what, "starting the action…")
        };
        let asked = self.act_on(&mission, what, busy);
        if asked.is_some() {
            self.inbox.done = Some(item.subject());
        }
        asked
    }

    /// Does what was chosen for a launch that waits: the daemon joins it or drops it,
    /// and to open it is a launch, which this client makes (ADR 0015).
    fn on_waiting(&mut self, item: &Item, go: Go) -> Option<Effect> {
        if matches!(self.connection, Connection::Offline(_)) {
            self.say(UNREACHABLE.to_owned());
            return None;
        }
        let waiting = self.waiting_on(&item.line)?.clone();
        if self.act.asking {
            self.say("Your last request is on its way: its answer comes first.".to_owned());
            return None;
        }
        let join = match go {
            Go::Join(at) => Some(waiting.beside.get(at)?.name.clone()),
            _ => None,
        };
        self.act.asking = true;
        self.act.busy = Some(match go {
            Go::Beside => "opening its mission…",
            Go::Join(_) => "joining it…",
            _ => "dropping it…",
        });
        self.inbox.done = Some(item.subject());
        if go == Go::Beside {
            return Some(Effect::Beside(Box::new(waiting)));
        }
        Some(Effect::Call(Call::Beside(AnswerParams {
            id: waiting.id,
            join,
            pick: None,
            by: None,
        })))
    }

    /// What became of a launch that waited: the agent its action needs is started.
    pub(crate) fn beside_said(&mut self, answer: Answer) -> Option<Effect> {
        self.act.busy = None;
        self.act.asking = false;
        if answer.ok {
            self.mention(answer.message);
            return answer.launch.map(Effect::ForAction);
        }
        // Once it is gone, it is no error: somebody else answered, or its mission
        // closed, and the line says so as it leaves.
        self.inbox.done = None;
        self.told("the launch that waited", &answer.message);
        None
    }

    /// Sends the answer to `item`, or keeps it when other questions are asked
    /// with it.
    fn answers(&mut self, item: &Item) -> Option<Effect> {
        if !self.may_answer(item) {
            return None;
        }
        if item.kind == Kind::Opinion {
            let card = self.opinion_on(&item.line)?;
            // The answer it offers, as the agent wrote it.
            let words = match item.chosen() {
                Chosen::One(at) => card.answers.get(at)?.clone(),
                Chosen::Words(words) => words,
                _ => return None,
            };
            let what = Leaves::Opinion(card.id, words);
            return self.fly(item, what);
        }
        let card = self.held_card(item)?.clone();
        let decision = match (card.kind, item.chosen()) {
            (_, Chosen::One(at)) if item.choices[at].go == Go::Terminal => Decision::Terminal,
            (DecisionKind::Permission, Chosen::One(at)) => verdict(item.choices[at].go, &card)?,
            (DecisionKind::Permission, Chosen::Words(words)) => Decision::Deny {
                message: Some(words),
            },
            (DecisionKind::Permission, _) => return None,
            (DecisionKind::Question, _) => {
                let questions = asked(&card);
                // Before the next question comes: its words are not chosen.
                self.leave_the_field();
                let pick = self.inbox.picks.get_mut(&card.id)?;
                if questions.len() > 1 && !item.recap() {
                    pick.keep(questions.len());
                    self.arm();
                    return None;
                }
                let mut answers = std::collections::BTreeMap::new();
                for (step, question) in questions.iter().enumerate() {
                    let Some(answer) = answer_to(question, pick, step) else {
                        pick.step = step;
                        self.say("This question has no answer yet.".to_owned());
                        return None;
                    };
                    answers.insert(question.question.clone(), answer);
                }
                Decision::Answer { answers }
            }
        };
        self.fly(item, Leaves::Decision(decision))
    }

    /// The answer leaves in a moment. The screen stays on it: the person sees
    /// what they sent, and can take it back.
    fn fly(&mut self, item: &Item, what: Leaves) -> Option<Effect> {
        self.leave_the_field();
        let lines = self.lines_here();
        let at = lines.iter().position(|line| *line == item.line);
        self.inbox.place = at.unwrap_or(0);
        self.inbox.flown = Some(item.subject());
        self.post(item, what, &item.said())
    }

    /// Whether `x` puts `item` away.
    pub(crate) fn can_aside(&self, item: &Item) -> bool {
        if matches!(item.kind, Kind::Unassigned | Kind::Beside) {
            return false;
        }
        let agent = self.agent(&item.session);
        item.kind == Kind::Opinion || agent.is_some_and(|agent| self.may_set_aside(agent).is_some())
    }

    /// `x`: an opinion that will get no answer, or a wait that is none.
    pub(super) fn set_aside(&mut self, item: &Item) -> Option<Effect> {
        if matches!(self.connection, Connection::Offline(_)) {
            self.say(UNREACHABLE.to_owned());
            return None;
        }
        if !self.was_there(item) {
            return None;
        }
        if let Some(card) = self.opinion_on(&item.line) {
            let id = card.id;
            let lines = self.lines_here();
            let at = lines.iter().position(|line| *line == item.line);
            self.inbox.place = at.unwrap_or(0);
            self.leave_out(item);
            self.note_given(item, "", Way::Aside(self.now));
            let next = self.after_answer();
            self.come_to(next);
            self.mention(format!(
                "Set aside. Nothing is sent to {}, which goes on.",
                item.name
            ));
            return Some(Effect::Call(Call::OpinionAside(id)));
        }
        let agent = self.agent(&item.session);
        let Some(since) = agent.and_then(|agent| self.may_set_aside(agent)) else {
            self.say(item.not_aside().to_owned());
            return None;
        };
        self.inbox.done = Some(item.subject());
        Some(self.not_waiting(item.session.clone(), since))
    }

    /// `e`: what the agent shows with its request.
    fn look_at(&mut self, item: &Item) -> Option<Effect> {
        let look = self.opinion_on(&item.line)?.look.clone()?;
        // It comes from an agent: checked again here, where it opens (ADR 0048).
        if look.contains("://") {
            return match checked(&look) {
                Ok(address) => Some(Effect::Look(address)),
                Err(why) => {
                    self.say(format!("Not opened: {why}."));
                    None
                }
            };
        }
        let path = std::path::Path::new(&look);
        if !path.is_absolute() {
            self.say(
                "Not opened: this is neither a web address nor the whole path of a file.".into(),
            );
            return None;
        }
        let kind = path.extension().and_then(|kind| kind.to_str());
        let kind = kind.map(str::to_ascii_lowercase);
        if kind.is_some_and(|kind| SHOWN.contains(&kind.as_str())) {
            return Some(Effect::Look(look));
        }
        if let Err(why) = self.an_editor() {
            self.say(why);
            return None;
        }
        // Any other file is read, never run.
        let dir = path.parent().map(std::path::Path::to_path_buf);
        let file = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        self.edit(None, dir, file, 1)
    }

    /// What the agent of `item` said last, as volee read it.
    pub(super) fn context_of(&self, item: &Item) -> Option<String> {
        if matches!(item.kind, Kind::Unassigned | Kind::Beside) {
            return None;
        }
        let said = self.agent(&item.session)?.last_said.as_ref()?;
        (!said.trim().is_empty()).then(|| said.clone())
    }

    /// The conversation of `session`, or what it has instead: to read it, or to
    /// write there (ADR 0064).
    fn converse(&mut self, session: &str, mode: ViewMode) -> Option<Effect> {
        let Some(agent) = self.agent(session) else {
            self.say("Its agent is not in the list: there is no conversation to open.".to_owned());
            self.hold_the_sentence();
            return None;
        };
        let on_it = self.selected.as_deref() == Some(session);
        if self.asks.is_none() && on_it {
            if agent.preparation.is_some()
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
        } else if !Self::has_a_screen(agent) {
            let words = format!("{} has ended: it has no screen.", Self::name(agent));
            self.say(words);
            self.hold_the_sentence();
            return None;
        }
        self.over_to(session.to_owned(), mode)
    }

    /// `i`: an answer in the person's own words, in the way the request takes
    /// it.
    fn words_for(&mut self, item: &Item) -> Option<Effect> {
        let here = item.card.is_some() || item.kind == Kind::Opinion;
        if !here {
            return match item.kind {
                Kind::InWords { .. } | Kind::AsksAbove | Kind::Interrupted | Kind::ToRead
                    if self.asks.is_none() =>
                {
                    self.open_write();
                    None
                }
                _ => self.converse(&item.session.clone(), ViewMode::Insert),
            };
        }
        if item.recap() {
            self.say("h goes back to a question, to change its answer.".to_owned());
            return None;
        }
        if !item.takes_words() {
            self.say(crate::act::ONLY_ITS_ANSWERS.to_owned());
            self.hold_the_sentence();
            return None;
        }
        if !self.may_answer(item) {
            return None;
        }
        let before = match &item.card {
            Some(id) if item.words.is_empty() => self.typed_before(id, item.step),
            None if item.words.is_empty() => {
                let lost = self.opinion_on(&item.line);
                lost.and_then(|card| card.typed.clone()).unwrap_or_default()
            }
            _ => item.words.clone(),
        };
        self.part_of(item).write(before);
        self.act.mode = Mode::Words(item.subject());
        self.inbox.follow = true;
        self.wait_for_the_words()
    }

    /// While the person writes an answer, the hold of its question is extended.
    pub(crate) fn wait_for_the_words(&mut self) -> Option<Effect> {
        let Mode::Words(id) = &self.act.mode else {
            return None;
        };
        let id = id.clone();
        let held = self.snapshot.decisions.iter().find(|card| card.id == id)?;
        if held.kind != DecisionKind::Question || held.expires_at == 0 {
            return None;
        }
        let now = self.now;
        let pick = self.inbox.picks.get_mut(&id)?;
        (now - pick.extended_at >= crate::act::EXTEND_EVERY_MS).then(|| {
            pick.extended_at = now;
            Effect::Call(Call::Extend(id))
        })
    }

    /// The words being written for the request `id`.
    pub(crate) fn words_of(&mut self, id: &str) -> Option<&mut String> {
        let pick = self.inbox.picks.get_mut(id)?;
        Some(&mut pick.here().words)
    }

    /// Leaves the field: what was written stays, and is what `Enter` sends.
    pub(crate) fn leave_the_field(&mut self) {
        let Mode::Words(id) = &self.act.mode else {
            return;
        };
        if let Some(pick) = self.inbox.picks.get_mut(id) {
            let part = pick.here();
            part.own = !part.words.trim().is_empty();
        }
        self.act.mode = Mode::None;
    }

    /// `Enter` in the field: the words are the answer.
    pub(crate) fn send_words(&mut self) -> Option<Effect> {
        let item = self.inbox_item()?;
        if item.words.trim().is_empty() {
            self.say("Nothing is written yet: esc goes back to the answers.".to_owned());
            return None;
        }
        self.answers(&item)
    }

    /// What was answered already to the part `step` of the question `id`, when
    /// that answer did not arrive.
    fn typed_before(&self, id: &str, step: usize) -> String {
        let mut late = self.snapshot.lapsed.iter();
        let typed = late.find(|late| late.card.id == id).and_then(|late| {
            let questions = asked(&late.card);
            late.typed.get(&questions.get(step)?.question).cloned()
        });
        typed.unwrap_or_default()
    }

    /// The request `id` came back, refused or taken back: what was chosen for it
    /// is there.
    pub(super) fn came_back(&mut self, id: &str) {
        if self.inbox.flown.as_deref() == Some(id) {
            self.inbox.flown = None;
        }
    }

    /// The request `id` is asked again, its answer refused. What was chosen for
    /// it is there, unless the person closed the window since.
    pub(super) fn turned_down(&mut self, id: &str) {
        self.came_back(id);
        if let Some(pick) = self.inbox.picks.get_mut(id)
            && pick.left
        {
            pick.let_go();
        }
    }

    /// Whether the person has the requests open: in Messages, on either of its
    /// tabs, or over a conversation. What takes the place of the window counts
    /// as closing it: a conversation, a finished work, a result, the
    /// birds.
    fn has_the_requests(&self) -> bool {
        let covered = self.live.is_some() || self.aviary.on;
        let place = !covered && !matches!(self.act.mode, Mode::Work(_) | Mode::Next(_));
        self.asks.is_some() || self.inbox_drawn() && place
    }

    /// To call before the window closes, or gives its place to another one.
    pub(crate) fn note_the_line(&mut self) {
        if self.on_the_lines() {
            let under = self.drawers.selected_under().map(str::to_owned);
            self.inbox.was_on = self.selected.clone().map(|line| (line, under));
        }
    }

    /// To call when the window opened: the line the person was on, while it asks
    /// something and the tree is as they left it.
    pub(crate) fn back_on_the_line(&mut self) {
        let Some((line, under)) = self.inbox.was_on.take() else {
            return;
        };
        if self.drawers.selected_under() == under.as_deref() && self.requests().contains(&line) {
            self.selected = Some(line);
        }
    }

    /// Forgets the choices that were not sent, once the window is closed,
    /// however it was (ADR 0071). An answer on its way keeps its own, for `u`.
    /// Called around each key and each click, and as the birds come: a window that closes and opens
    /// again between two drawings forgets them too.
    pub(crate) fn let_go(&mut self) {
        if self.inbox.picks.is_empty() || self.has_the_requests() {
            return;
        }
        self.leave_the_field();
        let out = &self.inbox.out;
        for (id, pick) in &mut self.inbox.picks {
            if out.given(id).is_some() {
                pick.left = true;
            } else {
                pick.let_go();
            }
        }
    }

    /// Shows the request on `line` again.
    pub(super) fn back_to_request(&mut self, line: &str) {
        let covered = self.live.is_some() || self.aviary.on;
        if covered && self.asks.is_none() {
            if !self.asks_lines().iter().any(|other| other == line) {
                return;
            }
            self.open_asks();
        }
        if self.asks.is_none() {
            // It reads nothing: what it shows is known already.
            let _ = self.go_to(line);
        }
        self.come_to(Some(line.to_owned()));
    }

    /// What a snapshot takes away: the request in front of the person, and those
    /// they had begun to answer. It is said, and what they wrote is given back.
    pub(crate) fn settle_picks(&mut self) {
        let here = self.inbox.asked.clone();
        if here.is_none() && self.inbox.picks.is_empty() {
            return;
        }
        let late = self.snapshot.lapsed.iter().map(|late| &late.card);
        let cards = self.snapshot.decisions.iter().chain(late);
        let mut there: Vec<String> = cards.map(|card| card.id.clone()).collect();
        there.extend(self.opinions.iter().map(super::items::opinion_line));
        let lines = self.requests();
        let items = lines.iter().filter_map(|line| self.item(line));
        there.extend(items.map(|item| item.subject()));
        let gone = |id: &String| !there.contains(id) && !self.inbox.out.answered(id);
        let mut left: Vec<String> = self.inbox.picks.keys().cloned().collect();
        let on = here.as_ref().map(|here| here.item.subject());
        left.extend(on.filter(|id| !self.inbox.picks.contains_key(id)));
        left.retain(|id| gone(id) && self.inbox.out.given(id).is_none());
        for id in left {
            let pick = self.inbox.picks.remove(&id);
            // What was asked for it has its own words, and something was sent.
            if self.inbox.done.as_ref() == Some(&id) {
                self.inbox.done = None;
                continue;
            }
            let written = pick.and_then(|pick| pick.written());
            let writing = matches!(&self.act.mode, Mode::Words(on) if *on == id);
            if writing {
                self.act.mode = Mode::None;
            }
            let shown = here.as_ref().filter(|here| here.item.subject() == id);
            let words = match shown {
                // Only a request that volee holds is answered, here or elsewhere.
                Some(here) if here.item.kind == Kind::Beside => Some(
                    "That launch waits for you no more: it was answered elsewhere, or a mission \
                     it was beside is closed."
                        .to_owned(),
                ),
                Some(here) if !here.item.held() => self.what_became(here),
                _ => Some(format!(
                    "That request is gone: it was {}. Nothing was sent.",
                    self.how_it_went(&id)
                )),
            };
            match (written, words) {
                // The letters that are on their way go on in it.
                (Some(text), words) if writing => {
                    self.keep_text("gone", words.into_iter().collect(), text);
                }
                (Some(text), words) => {
                    self.give_back("gone".to_owned(), words.into_iter().collect(), text);
                }
                (None, Some(words)) if shown.is_some() => match &mut self.asks {
                    Some(asks) => asks.tell(words),
                    None => self.mention(words),
                },
                _ => {}
            }
        }
        // Once its line left, what comes on it next is not of that act.
        let lines = self.requests();
        self.inbox.mine.retain(|one| {
            let of = |a: &UiAgent| a.session_id == *one || a.mission.as_ref() == Some(one);
            let mut agents = self.snapshot.agents.iter();
            agents.any(|a| of(a) && lines.contains(&a.session_id))
        });
    }

    /// The person acts on `one`, a session or a mission, and a window will say
    /// what came of it.
    pub(crate) fn acts_on(&mut self, one: &str) {
        self.inbox.mine.push(one.to_owned());
    }

    /// The act of the person was refused: what comes next is by somebody else.
    pub(crate) fn acted_on_nothing(&mut self) {
        self.inbox.mine.clear();
    }

    pub(super) fn mission_is_open(&self, name: &str) -> bool {
        let mut missions = self.snapshot.missions.iter();
        missions.any(|card| card.name == name && card.closed_on.is_none())
    }

    /// Whether volee says that it was closed: one it no longer sends may be open.
    fn mission_closed(&self, name: &str) -> bool {
        let mut missions = self.snapshot.missions.iter();
        missions.any(|card| card.name == name) && !self.mission_is_open(name)
    }

    /// What the snapshot says of a line that asked for no answer, now that it left
    /// or changed; `None` when the window of the person's own act says it.
    fn what_became(&self, here: &Asked) -> Option<String> {
        let (item, name) = (&here.item, &here.item.name);
        let mission = here.mission.as_ref();
        let mut mine = self.inbox.mine.iter();
        if mine.any(|one| *one == item.session || Some(one) == mission) {
            return None;
        }
        if self.requests().contains(&item.line) {
            return Some(format!("What {name} has for you changed: read it again."));
        }
        let agent = self.agent(&item.session);
        let merged = agent.filter(|a| {
            // A finished work with a change can be merged: `m`, on its line.
            let offered = item.kind == Kind::ToRead && item.delta.is_some();
            offered && a.merged_commit.is_some() && a.changes.is_some_and(|c| c.merged)
        });
        let why = if let Some(agent) = merged {
            let into = crate::draw::merged_into(agent);
            into.map_or_else(|| "merged".to_owned(), |base| format!("merged into {base}"))
        } else if mission.is_some_and(|name| self.mission_closed(name)) {
            "its mission is closed".to_owned()
        } else if let Some(agent) = agent {
            let status = self.own_status(agent);
            if status.waits_for_you() || status.is_to_read() {
                return Some(format!("{name} left this list."));
            }
            // Approved elsewhere than in the window that says so itself.
            let approved = agent.to_review.as_ref().is_some_and(|review| !review.waits);
            if approved && item.kind == Kind::ToRead {
                return Some(format!(
                    "{name} left this list: you approved it as it is now."
                ));
            }
            self.words(agent, status)
        } else {
            "volee lists it no more".to_owned()
        };
        Some(format!("{name} left this list: {why}."))
    }

    fn how_it_went(&self, id: &str) -> String {
        let mut settled = self.snapshot.settled.iter().rev();
        settled.find(|settled| settled.id == id).map_or_else(
            || "answered elsewhere, or volee holds it no more".to_owned(),
            |settled| settled.how.clone(),
        )
    }
}
