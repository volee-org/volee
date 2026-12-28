//! What the agents wrote to one another, as « Between agents » shows it
//! ([`crate::messages`]): asked of the daemon only while something shows it.

use std::collections::HashSet;

use chrono::DateTime;
use volee_proto::between::{AgentMessage, AgentMessages, DEFAULT_LIMIT, Delivery};

use crate::act::{Call, Mode};
use crate::app::{App, Effect};
use crate::drawer::Drawer;
use crate::messages::steps::{Filter, Node};

/// The shortest time between two reads.
pub(crate) const PACE_MS: i64 = 2_000;

/// A page as read, with what the clock of this machine says of each message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// What the daemon answered.
    pub said: AgentMessages,
    /// Seconds to add to UTC for each message, then for now.
    pub shifts: Vec<i32>,
}

/// The state of the tab.
#[derive(Clone, Debug, Default)]
#[allow(clippy::struct_excessive_bools)] // They do not go together.
pub(crate) struct Talk {
    /// Whether the tab is the one shown.
    pub(crate) on: bool,
    /// The last page read.
    pub(crate) page: Option<Page>,
    /// Why there is none, or no newer one.
    pub(crate) why: Option<String>,
    /// What is under the cursor: the newest step until something is chosen.
    pub(crate) at: Option<Node>,
    /// The steps and the reports that are unfolded.
    pub(crate) open: HashSet<String>,
    /// The only messages shown.
    pub(crate) filter: Option<Filter>,
    /// The line under the cursor in the list of the filters, while it is open.
    pub(crate) picking: Option<usize>,
    /// How far the story is scrolled.
    pub(crate) skip: usize,
    /// The conversation on screen went to the message it was opened on.
    pub(crate) found: bool,
    /// The conversation writes to its other agent.
    pub(crate) other: bool,
    /// A read is on its way.
    asked: bool,
    read_at: i64,
    /// Something moved since the last read.
    stale: bool,
}

impl Page {
    fn local(&self, at: i64, place: usize) -> Option<chrono::NaiveDateTime> {
        let shift = self.shifts.get(place).copied().unwrap_or(0);
        DateTime::from_timestamp_millis(at + i64::from(shift) * 1000).map(|t| t.naive_utc())
    }

    /// `05:01`, on the clock of this machine.
    pub(crate) fn time(&self, place: usize) -> String {
        let at = self.said.messages.get(place).map_or(0, |m| m.at);
        self.local(at, place)
            .map_or_else(String::new, |t| t.format("%H:%M").to_string())
    }

    /// `24 Dec`.
    pub(crate) fn day(&self, place: usize) -> String {
        let at = self.said.messages.get(place).map_or(0, |m| m.at);
        self.local(at, place)
            .map_or_else(String::new, |t| t.format("%-d %b").to_string())
    }

    /// The day `at` was, on the clock this machine has now.
    pub(crate) fn day_at(&self, at: i64) -> String {
        self.local(at, self.said.messages.len())
            .map_or_else(String::new, |t| t.format("%-d %b").to_string())
    }

    pub(crate) fn today(&self, now: i64) -> String {
        self.day_at(now)
    }

    /// The time `at` was, on the clock this machine has now.
    pub(crate) fn clock(&self, at: i64) -> String {
        self.local(at, self.said.messages.len())
            .map_or_else(String::new, |t| t.format("%H:%M").to_string())
    }
}

/// What is known of the delivery, for the window of a message.
pub(crate) fn delivery(message: &AgentMessage) -> &'static str {
    match (message.state, message.by_volee) {
        (Delivery::Delivered, true) => "a report of volee, delivered",
        (Delivery::Delivered, false) => "delivered",
        (Delivery::Failed, true) => "a report of volee, not delivered",
        (Delivery::Failed, false) => "not delivered",
        (Delivery::Sent, true) => "a report of volee, on its way",
        (Delivery::Sent, false) => "sent; nothing says whether it arrived",
    }
}

/// The window of the message at `place`.
pub(crate) fn whole(page: &Page, place: usize) -> Mode {
    Mode::Message {
        message: Box::new(page.said.messages[place].clone()),
        when: format!("{} {}", page.day(place), page.time(place)),
    }
}

impl App {
    /// Whether « Between agents » is on screen.
    pub(crate) fn talking(&self) -> bool {
        self.drawn(Drawer::Messages) && self.talk.on
    }

    /// Shows one tab of Messages or the other.
    pub(crate) fn turn_to(&mut self, between: bool) -> Option<Effect> {
        if self.talk.on == between {
            return None;
        }
        self.talk.on = between;
        if !between {
            return self.entered();
        }
        self.talk.stale = true;
        self.talk.read_at = 0;
        self.next_read()
    }

    /// Something moved in the daemon: the tab may be behind.
    pub(crate) fn talk_is_old(&mut self) {
        self.talk.stale = true;
    }

    /// The read to ask for now, if one is due: only while the tab is open,
    /// one at a time, and never two within two seconds.
    pub fn next_read(&mut self) -> Option<Effect> {
        let due = (self.talking() || self.birds_shown())
            && self.talk.stale
            && !self.talk.asked
            && self.now - self.talk.read_at >= PACE_MS;
        due.then(|| {
            self.talk.asked = true;
            self.talk.stale = false;
            self.talk.read_at = self.now;
            Effect::Call(Call::Between(DEFAULT_LIMIT))
        })
    }

    /// Whether a read waits for its turn, so that the screen wakes for it.
    pub(crate) fn read_waits(&self) -> bool {
        // The demo answers at once: nothing waits there.
        self.demo.is_none()
            && (self.talking() || self.birds_shown())
            && self.talk.stale
            && !self.talk.asked
    }

    /// The daemon answered.
    pub(crate) fn talked(&mut self, read: Result<Page, String>) {
        self.talk.asked = false;
        match read {
            Ok(page) => {
                self.talk.why = None;
                self.talk.page = Some(page);
            }
            Err(why) => self.talk.why = Some(why),
        }
    }

    /// The message `id` that the film shows, read by itself: it may be older
    /// than those of the tab.
    pub(crate) fn message_read(&mut self, id: &str, read: Result<Page, String>) {
        self.act.busy = None;
        // The person went elsewhere meanwhile.
        if !self.birds_shown() || self.act.mode != Mode::None {
            return;
        }
        match read {
            Ok(page) => match page.said.messages.iter().position(|m| m.id == id) {
                Some(place) => {
                    self.act.scroll = 0;
                    self.act.mode = whole(&page, place);
                }
                None => self.say("volee no longer has this message".to_owned()),
            },
            Err(why) => self.say(why),
        }
    }
}

#[cfg(test)]
#[path = "talk/tests.rs"]
mod tests;
