//! The answers of the person that did not leave yet, and what became of those
//! that did.
//!
//! An answer leaves [`UNDO_MS`] after the person sent it. Until then `u` takes it
//! back from any screen, the last one first; the agent waits, and the screen says
//! so. Another answer or another screen makes none of them leave: leaving volee
//! does, or giving the terminal to another program. A request that would end
//! before gets its answer at once.

use std::collections::VecDeque;

use volee_proto::act::{Acted, Decision};
use volee_proto::questions::{FeedbackAnswer, FeedbackCard};
use volee_proto::waits::Lapsed;

use super::items::{Item, Kind, opinion_line};
use crate::act::Call;
use crate::act::draw::honest;
use crate::app::{App, Effect};
use crate::drawer::Drawer;

/// How long an answer can be taken back.
pub(crate) const UNDO_MS: i64 = 5_000;
/// A request that ends sooner than this is answered at once: the answer has to
/// arrive before the end, not to leave before it.
const LEAST_LEFT_MS: i64 = UNDO_MS + 2_000;
/// How long the state of an agent may still say that it asks, after its request
/// was answered.
const SETTLES_MS: i64 = 2_000;
/// How long the line of an answer that arrived stays in the list.
const KEPT_MS: i64 = 10 * 60_000;
/// How many of them stay.
const KEPT: usize = 5;

/// What leaves.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Leaves {
    /// The answer to a request the agent waits on.
    Decision(Decision),
    /// What the person thinks, for an agent that went on without it (ADR 0072).
    Opinion(i64, String),
}

/// An answer that did not leave yet.
#[derive(Clone, Debug, PartialEq)]
struct Answer {
    /// The request it answers.
    id: String,
    what: Leaves,
    /// When it leaves.
    due: i64,
    /// Whether `u` takes it back: not one that leaves at once.
    undo: bool,
}

/// A request answered here.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Gone {
    id: String,
    line: String,
    /// Until when its line is left out, once the request is gone.
    until: Option<i64>,
    /// When an answer to it had been lost, as known when this one was given.
    lost: Option<i64>,
}

/// How far an answer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// It leaves then.
    Waits(i64),
    /// It left, and nothing says yet that it arrived.
    Left,
    /// The daemon took it.
    Arrived(i64),
    /// The person set the request aside: nothing was sent.
    Aside(i64),
}

/// An answer of the person, for what the screen says of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Given {
    /// The request.
    pub(super) id: String,
    /// The line of the list it was on.
    pub(crate) line: String,
    /// Its agent; empty when an opinion does not say which one asks.
    pub(crate) session: String,
    pub(crate) name: String,
    pub(crate) kind: Kind,
    /// The answer, in words.
    pub(crate) words: String,
    pub(crate) way: Way,
}

/// The answers given on this screen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Outbox {
    answers: VecDeque<Answer>,
    gone: Vec<Gone>,
    /// The last ones, the newest last.
    given: VecDeque<Given>,
}

/// When the answer to the request `id`, a question or an opinion, was found not to
/// have arrived.
fn lost_at(lapsed: &[Lapsed], opinions: &[FeedbackCard], id: &str) -> Option<i64> {
    let late = lapsed.iter().find(|late| late.card.id == id);
    let opinion = || opinions.iter().find(|card| opinion_line(card) == id);
    let lost = late.map_or_else(|| opinion()?.lost.as_ref(), |late| late.lost.as_ref());
    lost.map(|lost| lost.at)
}

impl Outbox {
    /// Whether the request `id` was answered here.
    pub(crate) fn answered(&self, id: &str) -> bool {
        self.gone.iter().any(|gone| gone.id == id)
    }

    /// Whether a request that was on `line` was answered here.
    pub(super) fn left(&self, line: &str) -> bool {
        self.gone.iter().any(|gone| gone.line == line)
    }

    /// What became of the answer to the request `id`.
    pub(crate) fn given(&self, id: &str) -> Option<&Given> {
        self.given.iter().rev().find(|given| given.id == id)
    }

    /// The last answers, the newest first.
    pub(crate) fn last(&self) -> impl Iterator<Item = &Given> {
        self.given.iter().rev()
    }

    fn given_mut(&mut self, id: &str) -> Option<&mut Given> {
        self.given.iter_mut().rev().find(|given| given.id == id)
    }

    fn forget(&mut self, id: &str) {
        self.gone.retain(|gone| gone.id != id);
        self.given.retain(|given| given.id != id);
    }

    /// The last answer that can still be taken back, by its place.
    fn undoable(&self, now: i64) -> Option<usize> {
        self.answers
            .iter()
            .rposition(|answer| answer.undo && answer.due > now)
    }
}

impl App {
    /// Whether the answer to `item` leaves as soon as it is sent: its request
    /// would end within the time an answer can be taken back.
    pub(super) fn leaves_at_once(&self, item: &Item) -> bool {
        item.ends
            .is_some_and(|ends| ends - self.now <= LEAST_LEFT_MS)
    }

    /// Sends `what` for `item`, which the screen says in `words`: it leaves in a
    /// moment, or at once when its request is about to end.
    pub(super) fn post(&mut self, item: &Item, what: Leaves, words: &str) -> Option<Effect> {
        let undo = !self.leaves_at_once(item);
        let due = if undo { self.now + UNDO_MS } else { self.now };
        self.inbox.out.answers.push_back(Answer {
            id: item.subject(),
            what,
            due,
            undo,
        });
        self.leave_out(item);
        self.note_given(item, words, Way::Waits(due));
        self.answer_due()
    }

    /// Its line leaves the list, before the daemon says that it did.
    pub(super) fn leave_out(&mut self, item: &Item) {
        let id = item.subject();
        self.inbox.out.gone.push(Gone {
            lost: lost_at(&self.snapshot.lapsed, &self.opinions, &id),
            id,
            line: item.line.clone(),
            until: None,
        });
    }

    /// Notes what became of `item`, for the screen.
    pub(super) fn note_given(&mut self, item: &Item, words: &str, way: Way) {
        let id = item.subject();
        self.inbox.out.given.retain(|given| given.id != id);
        self.inbox.out.given.push_back(Given {
            id,
            line: item.line.clone(),
            session: item.session.clone(),
            name: item.name.clone(),
            kind: item.kind,
            words: honest(words).replace('\n', " "),
            way,
        });
        while self.inbox.out.given.len() > KEPT {
            self.inbox.out.given.pop_front();
        }
    }

    /// The answer whose time came, if one did, whatever is on screen.
    pub fn answer_due(&mut self) -> Option<Effect> {
        let now = self.now;
        let at = self.inbox.out.answers.iter().position(|a| a.due <= now)?;
        self.leave(at)
    }

    /// The oldest answer that did not leave, whatever its time: before the
    /// interface quits.
    pub fn answer_left(&mut self) -> Option<Effect> {
        self.leave(0)
    }

    fn leave(&mut self, at: usize) -> Option<Effect> {
        let answer = self.inbox.out.answers.remove(at)?;
        if let Some(given) = self.inbox.out.given_mut(&answer.id) {
            given.way = Way::Left;
        }
        Some(Effect::Call(match answer.what {
            Leaves::Decision(decision) => Call::Decide(answer.id, decision),
            Leaves::Opinion(id, answer) => Call::Opinion(FeedbackAnswer { id, answer }),
        }))
    }

    /// Before a program takes the terminal, and with it this loop: what waits
    /// to leave does now, since nothing would send it until that program ends.
    pub(crate) fn step_aside<T>(
        &mut self,
        mut send: impl FnMut(&Self, &Call),
        run: impl FnOnce() -> T,
    ) -> T {
        for call in self.last_answers() {
            send(self, &call);
        }
        run()
    }

    /// Every answer that waits, to send now: the interface leaves, or gives the
    /// terminal away. The demo answers its own: nothing invented reaches the
    /// daemon, where an opinion of the same number may be a real one.
    pub(crate) fn last_answers(&mut self) -> Vec<Call> {
        let mut calls = Vec::new();
        while let Some(left) = self.answer_left() {
            if let Some(Effect::Call(call)) = self.played(Some(left)) {
                calls.push(call);
            }
        }
        calls
    }

    /// What the daemon said of the answer to `id`: a refused one is asked again,
    /// with what was chosen.
    pub(crate) fn answer_said(&mut self, id: &str, acted: &Acted) {
        if !acted.ok {
            self.inbox.out.forget(id);
            self.turned_down(id);
            return;
        }
        let now = self.now;
        if let Some(given) = self.inbox.out.given_mut(id)
            && !matches!(given.way, Way::Aside(_))
        {
            given.way = Way::Arrived(now);
        }
        self.inbox.picks.remove(id);
    }

    /// Whether an answer can still be taken back.
    pub(crate) fn can_undo(&self) -> bool {
        self.inbox.out.undoable(self.now).is_some()
    }

    /// The agent of the answer `u` would take back, and in how many seconds it
    /// leaves.
    pub(crate) fn leaving(&self) -> Option<(String, i64)> {
        let at = self.inbox.out.undoable(self.now)?;
        let answer = &self.inbox.out.answers[at];
        let given = self.inbox.out.given(&answer.id)?;
        Some((given.name.clone(), seconds(answer.due - self.now)))
    }

    /// How many answers wait to leave.
    pub(crate) fn on_their_way(&self) -> usize {
        self.inbox.out.answers.len()
    }

    /// `u`: the last answer that did not leave does not. Its request is there
    /// again with what was chosen, and nothing was sent.
    pub(crate) fn undo(&mut self) {
        let at = self.inbox.out.undoable(self.now);
        let answer = at.and_then(|at| self.inbox.out.answers.remove(at));
        let Some(answer) = answer else {
            let words = "No answer waits to leave: one that left is not taken back.";
            self.say(words.to_owned());
            return;
        };
        let given = self.inbox.out.given(&answer.id).cloned();
        self.inbox.out.forget(&answer.id);
        self.came_back(&answer.id);
        if let Some(pick) = self.inbox.picks.get_mut(&answer.id) {
            pick.left = false;
        }
        let Some(given) = given else {
            return;
        };
        self.back_to_request(&given.line);
        // It is not shown over the conversation of the agent that asks it.
        let shown = self.line_here() == Some(given.line.as_str());
        let there = if shown {
            " Your choice is still there."
        } else {
            ""
        };
        self.mention(format!(
            "Taken back: nothing left for {}.{there}",
            given.name
        ));
    }

    /// Notes what a snapshot says of the requests answered here.
    pub(crate) fn follow_answers(&mut self) {
        let now = self.now;
        self.inbox.out.given.retain(|given| match given.way {
            Way::Arrived(at) | Way::Aside(at) => now - at < KEPT_MS,
            Way::Waits(_) | Way::Left => true,
        });
        // One that is asked for again, long after its answer left: nothing says any
        // more that it arrived.
        for line in self.opinions.iter().map(opinion_line) {
            if !self.inbox.out.answered(&line) {
                self.inbox.out.given.retain(|given| given.id != line);
            }
        }
        if self.inbox.out.gone.is_empty() && self.inbox.out.answers.is_empty() {
            return;
        }
        let held: Vec<String> = self
            .snapshot
            .decisions
            .iter()
            .chain(self.snapshot.lapsed.iter().map(|late| &late.card))
            .map(|card| card.id.clone())
            .chain(self.opinions.iter().map(opinion_line))
            .collect();
        // Answered in the terminal, or its time ran out, before this left.
        let answers = std::mem::take(&mut self.inbox.out.answers);
        let (kept, lost): (VecDeque<Answer>, VecDeque<Answer>) = answers
            .into_iter()
            .partition(|answer| held.contains(&answer.id));
        self.inbox.out.answers = kept;
        for answer in lost {
            let given = self.inbox.out.given(&answer.id).cloned();
            self.inbox.out.forget(&answer.id);
            let pick = self.inbox.picks.remove(&answer.id);
            let to = given.map(|given| format!(" to {}", given.name));
            let why = format!(
                "Your answer{} was not sent: the request was gone first.",
                to.unwrap_or_default()
            );
            match pick.and_then(|pick| pick.written()) {
                Some(text) => self.give_back("not sent".to_owned(), vec![why], text),
                None => self.mention(why),
            }
        }
        let waiting: Vec<String> = self
            .inbox
            .out
            .answers
            .iter()
            .map(|a| a.id.clone())
            .collect();
        // The answer was taken, then did not arrive: the question is asked again.
        let (lapsed, opinions) = (&self.snapshot.lapsed, &self.opinions);
        let mut again = Vec::new();
        self.inbox.out.gone.retain(|gone| {
            let lost = lost_at(lapsed, opinions, &gone.id);
            let stays = lost.is_none() || lost == gone.lost || waiting.contains(&gone.id);
            if !stays {
                again.push(gone.id.clone());
            }
            stays
        });
        for id in again {
            self.inbox.out.forget(&id);
        }
        for gone in &mut self.inbox.out.gone {
            if !held.contains(&gone.id) && !waiting.contains(&gone.id) {
                gone.until.get_or_insert(now + SETTLES_MS);
            }
        }
        self.inbox
            .out
            .gone
            .retain(|gone| gone.until.is_none_or(|until| until > now));
    }

    /// How often the screen moves by itself while an answer waits to leave.
    pub(super) fn outbox_pace(&self) -> Option<u64> {
        if !self.inbox.out.answers.is_empty() {
            if self.drawn(Drawer::Messages) || self.asks.is_some() || self.live.is_some() {
                return Some(200);
            }
            // The last line only counts the seconds: once each, and when one leaves.
            let answers = self.inbox.out.answers.iter();
            let left = answers.map(|answer| (answer.due - self.now).max(1));
            let next = left.map(|left| (left - 1) % 1_000 + 1).min();
            return next.and_then(|ms| u64::try_from(ms).ok());
        }
        if self.inbox.out.gone.iter().any(|gone| gone.until.is_some()) {
            return Some(500);
        }
        // The bird of an answer that just arrived is glad for a moment.
        let shown = self.drawn(Drawer::Messages) || self.asks.is_some();
        (shown && !self.inbox.out.given.is_empty()).then_some(1_000)
    }
}

/// The seconds left before an answer leaves, the last one said to its end.
pub(super) fn seconds(ms: i64) -> i64 {
    (ms.max(0) + 999) / 1_000
}
