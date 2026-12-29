//! What moves on screen: cards that unfold, messages that
//! travel along the links, the border of what waits for you that pulses, and
//! an agent at work that spins.
//!
//! The time is an input: every phase is a function of [`App::now`], so a frame
//! drawn twice at the same instant is the same frame. No timer runs on its own:
//! each drawing says how soon the next one would differ ([`App::frame`]), and
//! a screen with nothing moving says nothing.

use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};

use ratatui::style::Color;
use volee_proto::ui::UiAgent;

use crate::app::{App, Connection, Status};
use crate::theme;

/// Steps per second of what turns for as long as an agent works or waits: the
/// spinner and the dots on the links move one step each, so a faster clock
/// would draw the same frame twice.
pub(crate) const STEADY_FPS: u8 = 12;
/// Frames per second while something happens once: a card unfolding, a message
/// on its way.
pub(crate) const FAST_FPS: u8 = 24;

/// How long a link takes to grow to a new card.
pub(crate) const EDGE_MS: i64 = 900;
/// How long the border of a new card takes to draw itself.
pub(crate) const REVEAL_MS: i64 = 700;
/// How long a message takes to travel.
pub(crate) const PACKET_MS: i64 = 1_200;
/// How long finished work pulses when it arrives; it then keeps a still mark.
const ARRIVAL_MS: i64 = 4_000;
/// The columns of the activity curve of a card.
const SPARK: usize = 21;
/// A message older than this is not replayed when it is first seen.
const STALE_SEND_MS: i64 = 5_000;

const SPIN: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const BLOCKS: [&str; 2] = ["▃", "█"];

/// What a travelling message says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    /// An agent waits for the person.
    Asks,
    /// Its request was answered.
    Answered,
    /// It stopped with commits to read.
    Finished,
    /// It failed.
    Failed,
    /// Its turn ended.
    Rested,
    /// It sent a message to another agent.
    Message,
}

impl Said {
    pub(crate) fn color(self) -> Color {
        match self {
            Self::Asks | Self::Failed => theme::RED.into(),
            Self::Answered => theme::PEACH.into(),
            Self::Finished => theme::GREEN.into(),
            Self::Rested => theme::DIM.into(),
            Self::Message => theme::BLUE.into(),
        }
    }
}

/// One message on its way between two agents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Packet {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) said: Said,
    pub(crate) at: i64,
}

/// What was known of an agent at the last snapshot.
#[derive(Clone, Debug)]
struct Before {
    status: Status,
    /// Whether git had said where it works.
    read: bool,
    doing: Option<String>,
    sent_at: i64,
}

/// What the animations remember from one snapshot to the next.
#[derive(Clone, Debug, Default)]
pub(crate) struct Motion {
    before: HashMap<String, Before>,
    /// Whether a first snapshot was taken: what it held did not just appear.
    started: bool,
    /// When each new session appeared.
    born: HashMap<String, i64>,
    pub(crate) packets: Vec<Packet>,
    /// When finished work arrived, while it still pulses.
    arrived: HashMap<String, i64>,
    /// Finished work the person opened: it stops calling.
    read: HashSet<String>,
    /// One column a second per working agent: whether it did something new.
    sparks: HashMap<String, VecDeque<bool>>,
    sampled: i64,
    moved: HashSet<String>,
    /// The frames per second the last drawing asked for, 0 for none.
    wanted: Cell<u8>,
}

/// How many steps a pulse has from its lowest shade to the full color.
pub(crate) const SHADES: u8 = 5;
/// How much of the color is left at the lowest one.
const FLOOR: f32 = 0.35;
/// The same on the frame of a card: lower, the red of who waits would be taken
/// for the faint frame of a pink or a mauve agent.
const FRAME_FLOOR: f32 = 0.75;
/// The same on a light ground, where red and the faint color are closer in
/// brightness: with the other floor, the pulse can hardly be seen.
const LIGHT_FRAME_FLOOR: f32 = 0.55;

/// How much of the color a card's frame keeps at the lowest shade of its pulse.
pub(crate) fn frame_floor() -> f32 {
    if theme::on_light() {
        LIGHT_FRAME_FLOOR
    } else {
        FRAME_FLOOR
    }
}

/// A shade of a pulse that goes down to `floor`, `at` being 0 for the lowest and
/// 1 for `color` itself.
pub(crate) fn shade(color: Color, floor: f32, at: f32) -> Color {
    theme::mix(theme::FAINT, color, floor + (1.0 - floor) * at)
}

impl App {
    /// Whether anything may move: asked for, and the picture is a live one.
    pub(crate) fn animates(&self) -> bool {
        self.act.settings.animations && self.connection == Connection::Online
    }

    /// The last drawing showed something that will look different `fps` times
    /// a second.
    pub(crate) fn moving(&self, fps: u8) {
        self.motion.wanted.set(self.motion.wanted.get().max(fps));
    }

    /// Forgets what the drawing before asked for.
    pub(crate) fn still(&self) {
        self.motion.wanted.set(0);
    }

    /// How long until the next frame differs; `None` when nothing moves, and
    /// then no timer is needed at all.
    pub fn frame(&self) -> Option<u64> {
        let fps = i64::from(self.motion.wanted.get());
        if fps == 0 {
            return None;
        }
        // Aligned on the steps, so that none is skipped or drawn twice.
        let next = self.now * fps / 1_000 + 1;
        let at = (next * 1_000 + fps - 1) / fps;
        u64::try_from(at - self.now)
            .ok()
            .map(|ms| self.saver.slowed(ms.max(1)))
    }

    /// The spinner of an agent at work, or `still` when nothing moves.
    pub(crate) fn spinner<'a>(&self, still: &'a str) -> &'a str {
        if !self.animates() {
            return still;
        }
        self.moving(STEADY_FPS);
        SPIN[usize::try_from(self.beat() % 10).unwrap_or(0)]
    }

    /// The count of steps of the steady clock.
    pub(crate) fn beat(&self) -> i64 {
        self.now.max(0) * i64::from(STEADY_FPS) / 1_000
    }

    /// `color` breathing from faint to full over `period` milliseconds, in a
    /// few shades so that little is written.
    pub(crate) fn pulse(&self, color: Color, period: i64) -> Color {
        self.breath(color, FLOOR, period)
    }

    fn breath(&self, color: Color, floor: f32, period: i64) -> Color {
        if !self.animates() {
            return color;
        }
        self.moving(STEADY_FPS);
        #[allow(clippy::cast_precision_loss)] // Under `period`.
        let phase = self.now.rem_euclid(period) as f32 / period as f32;
        let wave = 0.5 - 0.5 * (phase * std::f32::consts::TAU).cos();
        let at = (wave * f32::from(SHADES)).round() / f32::from(SHADES);
        shade(color, floor, at)
    }

    /// The color that calls the person to `agent`, when it does: red while it
    /// waits or is stopped on an error, green while its finished work is
    /// unread, pulsing only when it has just arrived.
    pub(crate) fn call_of(&self, agent: &UiAgent, status: Status) -> Option<Color> {
        self.call(agent, status, FLOOR)
    }

    /// The same for the frame of its card, among the faint frames of the others.
    pub(crate) fn call_on_frame(&self, agent: &UiAgent, status: Status) -> Option<Color> {
        self.call(agent, status, frame_floor())
    }

    fn call(&self, agent: &UiAgent, status: Status, floor: f32) -> Option<Color> {
        if status.waits_for_you() {
            Some(self.breath(theme::RED.into(), floor, 1_000))
        } else if status == Status::Result {
            Some(theme::GREEN.into())
        } else if status == Status::Finished
            && self.animates()
            && !self.motion.read.contains(&agent.session_id)
        {
            let arriving = self
                .motion
                .arrived
                .get(&agent.session_id)
                .is_some_and(|at| self.now - at < ARRIVAL_MS);
            Some(if arriving {
                self.breath(theme::GREEN.into(), floor, 2_000)
            } else {
                theme::GREEN.into()
            })
        } else {
            None
        }
    }

    /// The person opened the finished work of `session`.
    pub(crate) fn mark_read(&mut self, session: &str) {
        self.motion.read.insert(session.to_owned());
    }

    /// Whether the person opened the finished work of `session`: its frame no
    /// longer calls them.
    pub(crate) fn was_opened(&self, session: &str) -> bool {
        self.motion.read.contains(session)
    }

    /// How long ago `session` appeared, when that was just now.
    pub(crate) fn age_of(&self, session: &str) -> Option<i64> {
        let born = self.motion.born.get(session)?;
        let age = self.now - born;
        (self.animates() && (0..EDGE_MS + REVEAL_MS).contains(&age)).then_some(age)
    }

    /// The activity of the last seconds of `session`, oldest first.
    pub(crate) fn activity(&self, session: &str) -> String {
        let Some(samples) = self.motion.sparks.get(session) else {
            return String::new();
        };
        let curve: String = samples.iter().map(|m| BLOCKS[usize::from(*m)]).collect();
        format!("{}{curve}", " ".repeat(SPARK.saturating_sub(samples.len())))
    }

    /// Adds a column to the curve of each working agent, once a second.
    pub(crate) fn sample(&mut self) {
        let second = self.now / 1_000;
        if !self.animates() || second == self.motion.sampled {
            return;
        }
        self.motion.sampled = second;
        for (session, before) in &self.motion.before {
            if before.status != Status::Working {
                continue;
            }
            let samples = self.motion.sparks.entry(session.clone()).or_default();
            samples.push_back(self.motion.moved.contains(session));
            while samples.len() > SPARK {
                samples.pop_front();
            }
        }
        self.motion.moved.clear();
    }

    /// Compares a new snapshot with the one before: what appeared, and what
    /// was said to whom.
    pub(crate) fn observe(&mut self) {
        let now = self.now;
        let started = self.motion.started;
        let mut before = HashMap::new();
        let mut packets = Vec::new();
        for agent in &self.snapshot.agents {
            let session = &agent.session_id;
            let status = self.own_status(agent);
            let parent = agent.parent.as_ref();
            let previous = self.motion.before.get(session);
            let mut say = |from: &str, to: &str, said| {
                packets.push(Packet {
                    from: from.to_owned(),
                    to: to.to_owned(),
                    said,
                    at: now,
                });
            };
            if started && previous.is_none() {
                self.motion.born.insert(session.clone(), now);
            }
            // Work already finished when the interface starts did not arrive,
            // nor did what a daemon that just started had not read from git.
            let unread = previous.is_some_and(|p| !p.read && agent.repo.is_some());
            if started
                && !unread
                && status == Status::Finished
                && previous.is_none_or(|p| p.status != Status::Finished)
            {
                self.motion.arrived.insert(session.clone(), now);
            }
            if let (Some(previous), Some(parent)) = (previous, parent) {
                let was = previous.status;
                if status == Status::Failed && was != Status::Failed {
                    say(session, parent, Said::Failed);
                } else if status.waits_for_you() && !was.waits_for_you() {
                    say(session, parent, Said::Asks);
                } else if was.waits_for_you() && status == Status::Working {
                    say(parent, session, Said::Answered);
                } else if status != was {
                    match status {
                        Status::Finished if !unread => say(session, parent, Said::Finished),
                        Status::Result => say(session, parent, Said::Finished),
                        Status::Idle | Status::Merged if was == Status::Working => {
                            say(session, parent, Said::Rested);
                        }
                        _ => {}
                    }
                }
            }
            let seen = previous.map_or(0, |p| p.sent_at);
            for sent in &agent.sent {
                if started
                    && sent.at > seen
                    && now - sent.at < STALE_SEND_MS
                    && let Some(to) = self.addressed(&sent.to)
                {
                    say(session, &to, Said::Message);
                }
            }
            if previous.is_some_and(|p| p.doing != agent.doing) {
                self.motion.moved.insert(session.clone());
            }
            // Working again: what it finishes next is unread again.
            if status == Status::Working {
                self.motion.read.remove(session);
            }
            before.insert(
                session.clone(),
                Before {
                    status,
                    read: agent.repo.is_some(),
                    doing: agent.doing.clone(),
                    sent_at: agent.sent.iter().map(|s| s.at).max().unwrap_or(seen),
                },
            );
        }
        self.motion.before = before;
        self.motion.started = true;
        self.motion.packets.retain(|p| now - p.at < PACKET_MS);
        self.motion.packets.extend(packets);
        self.motion.arrived.retain(|_, at| now - *at < ARRIVAL_MS);
        self.motion
            .born
            .retain(|_, born| now - *born < EDGE_MS + REVEAL_MS);
        let known = &self.motion.before;
        self.motion
            .sparks
            .retain(|session, _| known.contains_key(session));
    }

    /// The session an agent meant by `to`: its id, its name or the mission it
    /// leads.
    pub(crate) fn addressed(&self, to: &str) -> Option<String> {
        let agents = &self.snapshot.agents;
        agents
            .iter()
            .find(|a| a.session_id == to || a.name.as_deref() == Some(to))
            .or_else(|| {
                agents.iter().find(|a| {
                    a.place == volee_proto::ui::Place::Mission && a.mission.as_deref() == Some(to)
                })
            })
            .map(|a| a.session_id.clone())
    }
}

#[cfg(test)]
mod tests;
