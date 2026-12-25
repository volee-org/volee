//! « Between agents », the second tab of Messages: what the agents wrote to
//! one another. Read only, and asked of the daemon only while it is open.

use chrono::DateTime;
use volee_proto::between::{AgentMessage, AgentMessages, DEFAULT_LIMIT, Delivery};

use crate::act::{Call, Mode};
use crate::app::{App, Effect, View, Zone};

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
pub(crate) struct Talk {
    /// Whether the tab is the one shown.
    pub(crate) on: bool,
    /// The last page read.
    pub(crate) page: Option<Page>,
    /// Why there is none, or no newer one.
    pub(crate) why: Option<String>,
    /// The message under the cursor.
    at: Option<String>,
    /// A read is on its way.
    asked: bool,
    read_at: i64,
    /// Something moved since the last read.
    stale: bool,
}

/// A line of the tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    /// A thread: a mission, or what is outside of them.
    Thread(String),
    /// The day of the messages under it.
    Day(String),
    /// The message at this place of the page.
    Message(usize),
}

/// The name of the thread of what belongs to no mission.
const OUTSIDE: &str = "outside a mission";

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

    /// The threads, the one that spoke last first and what is outside a
    /// mission at the end; in each, the oldest message first. A day is said
    /// when it is not `now`'s, or when it follows another.
    pub(crate) fn rows(&self, now: i64) -> Vec<Row> {
        let messages = &self.said.messages;
        let mut threads: Vec<(Option<&str>, Vec<usize>)> = Vec::new();
        for (place, message) in messages.iter().enumerate() {
            let mission = message.mission.as_deref();
            match threads.iter_mut().find(|(name, _)| *name == mission) {
                Some((_, places)) => places.push(place),
                None => threads.push((mission, vec![place])),
            }
        }
        // The last place is the newest: the page is in time order.
        threads.sort_by_key(|(name, places)| {
            (name.is_none(), std::cmp::Reverse(places.last().copied()))
        });
        let today = self
            .local(now, messages.len())
            .map_or_else(String::new, |t| t.format("%-d %b").to_string());
        let mut rows = Vec::new();
        for (name, places) in threads {
            rows.push(Row::Thread(name.unwrap_or(OUTSIDE).to_owned()));
            let mut day = today.clone();
            for place in places {
                let its = self.day(place);
                if its != day {
                    rows.push(Row::Day(if its == today {
                        "today".to_owned()
                    } else {
                        its.clone()
                    }));
                    day = its;
                }
                rows.push(Row::Message(place));
            }
        }
        rows
    }
}

/// The first line of a message that says something.
pub(crate) fn first_line(message: &AgentMessage) -> &str {
    let mut lines = message.text.lines().map(str::trim);
    lines.find(|line| !line.is_empty()).unwrap_or_default()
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
fn whole(page: &Page, place: usize) -> Mode {
    Mode::Message {
        message: Box::new(page.said.messages[place].clone()),
        when: format!("{} {}", page.day(place), page.time(place)),
    }
}

impl App {
    /// Whether « Between agents » is on screen.
    pub(crate) fn talking(&self) -> bool {
        self.view == View::Messages && self.talk.on
    }

    /// Whether the keys are those of « Between agents ».
    pub(crate) fn on_the_talk(&self) -> bool {
        self.talking() && self.zone == Zone::View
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

    /// The messages in the order of the screen.
    fn walked_talk(&self) -> Vec<usize> {
        let Some(page) = &self.talk.page else {
            return Vec::new();
        };
        let rows = page.rows(self.now).into_iter();
        rows.filter_map(|row| match row {
            Row::Message(place) => Some(place),
            _ => None,
        })
        .collect()
    }

    /// The message under the cursor: the one chosen, else the newest of the
    /// first thread.
    pub(crate) fn talk_at(&self) -> Option<usize> {
        let messages = &self.talk.page.as_ref()?.said.messages;
        let chosen = self.talk.at.as_ref();
        messages
            .iter()
            .position(|m| Some(&m.id) == chosen)
            .or_else(|| {
                let missions = messages.iter().rposition(|m| m.mission.is_some());
                missions.or_else(|| messages.len().checked_sub(1))
            })
    }

    /// Moves the cursor of the tab.
    pub(crate) fn talk_step(&mut self, by: isize) {
        let places = self.walked_talk();
        let Some(last) = places.len().checked_sub(1) else {
            return;
        };
        let at = self.talk_at();
        let row = places.iter().position(|p| Some(*p) == at).unwrap_or(0);
        let to = places[row.saturating_add_signed(by).min(last)];
        if let Some(id) = self.talk_id(to) {
            self.talk_choose(id);
        }
    }

    /// The message on the row `place`.
    pub(crate) fn talk_id(&self, place: usize) -> Option<String> {
        let message = self.talk.page.as_ref()?.said.messages.get(place)?;
        Some(message.id.clone())
    }

    /// Puts the cursor on a message, if it is still there.
    pub(crate) fn talk_choose(&mut self, id: String) {
        let page = self.talk.page.as_ref();
        if page.is_some_and(|page| page.said.messages.iter().any(|m| m.id == id)) {
            self.talk.at = Some(id);
        }
    }

    /// `↵`: the whole of the message, kept as it is while it is read.
    pub(crate) fn open_talk(&mut self) {
        if let Some(place) = self.talk_at()
            && let Some(page) = &self.talk.page
        {
            let mode = whole(page, place);
            self.act.scroll = 0;
            self.act.mode = mode;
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
