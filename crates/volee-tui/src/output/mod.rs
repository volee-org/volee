//! The window of what an agent launched, and what the one chosen writes, live
//! (ADR 0074).
//!
//! The daemon is asked only while the window is open, about the one command it
//! shows, twice a second. Nothing here stops a command nor writes to it: there
//! is no key for it.

mod draw;
mod select;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use ratatui::crossterm::event::KeyCode;
use volee_proto::output::{
    Line, MAX_TAIL_LINES, MAX_TAILS, NoOutput, Output, OutputParams, Place, TailOf, Tails,
    TailsParams, Which,
};
use volee_proto::ui::{Drone, DroneSource, UiAgent};

use crate::act::Call;
use crate::app::{App, Effect, Overlay};
use crate::drawer::Shape;
use crate::launched;

pub(crate) use draw::draw;

/// The shortest time between two readings of what runs.
pub(crate) const PACE_MS: i64 = 500;
/// The same for what has ended or cannot be read: little changes there.
const SLOW_MS: i64 = 2_000;
/// The most lines kept of one output: the oldest go first.
const KEPT: usize = 20_000;

/// The shortest time between two readings of the last lines, for the zoom.
const TAILS_MS: i64 = 1_000;

/// The last lines of what runs under the cards of the zoom.
#[derive(Clone, Debug, Default)]
pub(crate) struct Last {
    /// By the session of the agent and the id of what it launched.
    said: HashMap<(String, String), TailOf>,
    asked: bool,
    read_at: i64,
    /// The daemon does not know the request: it is not asked again.
    unknown: bool,
}

/// What the window shows.
#[derive(Clone, Debug, Default)]
pub(crate) struct Shown {
    /// The agent whose launches are listed.
    pub(crate) session: String,
    /// The one chosen among them.
    pub(crate) id: String,
    /// Its lines, as far as they were read.
    lines: Vec<Line>,
    /// The line that is not finished.
    open: Option<Line>,
    /// How many lines left the top of `lines`.
    dropped: usize,
    /// The last answer, without its lines.
    said: Option<Output>,
    /// Why the daemon did not answer.
    why: Option<String>,
    next: Option<Place>,
    asked: bool,
    read_at: i64,
    more: bool,
    /// The first line shown, counted from the first one read, once the person
    /// went up: nothing moves then.
    top: Option<usize>,
    /// How many lines there were when they went up.
    seen: usize,
    /// The first line and the height of the text, as last drawn.
    view: (usize, usize),
    /// The columns of the text, as last drawn.
    wide: usize,
    /// What was just copied, said under the text until the next key.
    copied: Option<String>,
    /// The selection being made with the keys of ADR 0073.
    selecting: Option<select::Selecting>,
}

impl Shown {
    fn of(session: &str, id: &str) -> Self {
        Self {
            session: session.to_owned(),
            id: id.to_owned(),
            ..Self::default()
        }
    }

    /// Every line read so far, the unfinished one last.
    fn rows(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter().chain(&self.open)
    }

    /// How many lines were read, those that left included.
    fn count(&self) -> usize {
        self.dropped + self.lines.len() + usize::from(self.open.is_some())
    }

    /// How many lines arrived since the person went up.
    fn arrived(&self) -> usize {
        self.top
            .map_or(0, |_| self.count().saturating_sub(self.seen))
    }

    fn takes(&mut self, mut read: Output) {
        if read.again {
            self.lines.clear();
            (self.dropped, self.top) = (0, None);
        }
        self.lines.append(&mut read.lines);
        self.open = read.open.take();
        let over = self.lines.len().saturating_sub(KEPT);
        self.lines.drain(..over);
        self.dropped += over;
        self.more = read.more;
        if read.none.is_none() {
            self.next = read.next.take();
        }
        // Said once, with the line it was read in.
        let before = self.said.as_ref().filter(|_| !read.again);
        read.exited = read.exited.or(before.and_then(|said| said.exited));
        self.said = Some(read);
    }

    /// Goes `by` lines up or down. At the end, the text follows again.
    fn scroll(&mut self, by: isize) {
        let (first, height) = self.view;
        let at = self.top.unwrap_or(first);
        let to = at.saturating_add_signed(by).max(self.dropped);
        if self.top.is_none() {
            self.seen = self.count();
        }
        // The last screen of it: there is no further down.
        let last = self.count().saturating_sub(height.max(1));
        self.top = (by < 0 || to < last).then_some(to.min(last));
    }
}

/// What `agent` launched, in the order of the window: what failed and the agent
/// has not taken up, what runs, then what has ended, the newest first.
pub(crate) fn listed(agent: &UiAgent) -> Vec<&Drone> {
    let rank = |drone: &Drone| match drone.ended_at {
        Some(_) if drone.stays && launched::failed(drone) => 0,
        None => 1,
        Some(_) => 2,
    };
    let mut all: Vec<&Drone> = agent.drones.iter().collect();
    all.sort_by_key(|drone| {
        let newest_first = drone.ended_at.map_or(drone.started_at, |end| -end);
        (rank(drone), newest_first)
    });
    all
}

/// Why nothing can be read, in words. `runs`: whether the process was seen.
pub(crate) fn no_output(why: NoOutput, runs: Option<bool>, drone: Option<&Drone>) -> Vec<String> {
    let last = drone.and_then(|drone| drone.last.as_deref());
    let mut said = match why {
        NoOutput::Unlisted => vec!["volee no longer lists it.".to_owned()],
        NoOutput::Subagent => vec![
            "A subagent writes no output: it has a task.".to_owned(),
            "o opens the conversation of its agent.".to_owned(),
        ],
        NoOutput::Monitor => vec![
            "A monitor writes to its agent only: volee cannot read it.".to_owned(),
            last.map_or_else(
                || "It brought no line to the agent yet.".to_owned(),
                |last| format!("The last line it brought: {last}"),
            ),
        ],
        NoOutput::ThrownAway => {
            vec!["It was told to write nowhere: what it writes is thrown away.".to_owned()]
        }
        NoOutput::Pipe => {
            vec!["It writes to another program, not to a file: volee cannot read it.".to_owned()]
        }
        NoOutput::Removed => {
            vec!["It writes to a file that was removed: volee cannot read it.".to_owned()]
        }
        NoOutput::NotAFile => {
            vec!["It writes to a terminal or a socket, not to a file.".to_owned()]
        }
        NoOutput::Refused => vec![
            "volee does not read this file: it is not a plain file of yours,".to_owned(),
            "or not the one Claude Code gave for this command.".to_owned(),
        ],
        NoOutput::Gone => vec![
            "Its output is gone: Claude Code removes it when the command ends.".to_owned(),
            "What the agent read of it is in the conversation: o.".to_owned(),
        ],
        NoOutput::NoPath => vec!["Nothing said where it writes.".to_owned()],
        NoOutput::Unknown if runs == Some(false) => {
            vec!["Its process is gone: nothing says where it wrote.".to_owned()]
        }
        NoOutput::Unknown => {
            vec!["The system does not say what its process writes to.".to_owned()]
        }
        NoOutput::Unreadable => vec!["The file could not be read.".to_owned()],
        NoOutput::Other => vec!["volee cannot read what it writes.".to_owned()],
    };
    if runs == Some(true) {
        said.push("The program does run: its process is there.".to_owned());
    }
    said
}

/// A short time, with its seconds under a minute.
fn short(millis: i64) -> String {
    match millis.max(0) / 1000 {
        seconds @ 0..=59 => format!("{seconds} s"),
        _ => crate::draw::age(millis),
    }
}

/// How it stands, in plain words, with how long. Never "done" when nothing said
/// how it ended.
pub(crate) fn state(now: i64, drone: &Drone) -> String {
    let Some(ended) = drone.ended_at else {
        return format!("runs, for {}", short(now - drone.started_at));
    };
    let ago = short(now - ended);
    match launched::end(drone) {
        Some((how, _)) if how == "ended" => format!("ended {ago} ago, volee does not know how"),
        Some((how, _)) => format!("{how}, {ago} ago"),
        None => format!("ended {ago} ago"),
    }
}

/// When it last wrote: a fact, never a guess that it hangs.
pub(crate) fn wrote(now: i64, wrote_at: Option<i64>, running: bool) -> Option<String> {
    let quiet = now - wrote_at?;
    Some(if !running {
        format!("last wrote {} ago", short(quiet))
    } else if quiet < 60_000 {
        format!("last line {} ago", short(quiet))
    } else {
        format!("nothing written for {}", short(quiet))
    })
}

impl App {
    /// The agent of the window, while the snapshot has it.
    fn output_agent(&self) -> Option<&UiAgent> {
        self.agent(&self.output.session)
    }

    /// The one the window shows, while its agent lists it.
    pub(crate) fn output_drone(&self) -> Option<&Drone> {
        let agent = self.output_agent()?;
        agent.drones.iter().find(|d| d.id == self.output.id)
    }

    /// `O`: opens the window of what the agent here launched, on `id` or on what
    /// most needs to be seen. An agent that launched nothing: says so.
    pub(crate) fn open_output(&mut self, id: Option<&str>) -> Option<Effect> {
        let agent = match self.agent_here() {
            Ok(agent) => agent,
            Err(why) => {
                self.say(why);
                return None;
            }
        };
        let all = listed(agent);
        let asked = id.and_then(|id| all.iter().find(|drone| drone.id == id));
        let Some(first) = asked.or(all.first()) else {
            let name = volee_proto::mission::display_name(agent);
            self.say(format!(
                "{name} launched nothing: there is no output to show."
            ));
            return None;
        };
        *self.output = Shown::of(&agent.session_id, &first.id);
        self.overlay = Some(Overlay::Output);
        self.next_output()
    }

    /// Shows the next one of the list, or the one before.
    fn output_turn(&mut self, by: isize) -> Option<Effect> {
        let agent = self.output_agent()?;
        let all = listed(agent);
        let at = all.iter().position(|d| d.id == self.output.id).unwrap_or(0);
        let count = isize::try_from(all.len()).ok().filter(|count| *count > 0)?;
        let to = (isize::try_from(at).ok()? + by).rem_euclid(count);
        let id = all[usize::try_from(to).ok()?].id.clone();
        if id != self.output.id {
            let session = self.output.session.clone();
            *self.output = Shown::of(&session, &id);
        }
        self.next_output()
    }

    /// A key in the window. Nothing here reaches the command.
    pub(crate) fn output_key(&mut self, code: KeyCode, ctrl: bool) -> Option<Effect> {
        self.output.copied = None;
        if self.output.selecting.is_some() {
            return self.output_selecting_key(code, ctrl);
        }
        let page = isize::try_from(self.output.view.1.max(2) - 1).unwrap_or(1);
        match code {
            KeyCode::Esc | KeyCode::Char('q') => {
                // What was under the window is as it was left.
                self.overlay = None;
                *self.output = Shown::default();
            }
            KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => return self.output_turn(1),
            KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => {
                return self.output_turn(-1);
            }
            KeyCode::Up | KeyCode::Char('k') => self.output.scroll(-1),
            KeyCode::Down | KeyCode::Char('j') => self.output.scroll(1),
            KeyCode::PageUp | KeyCode::Char('u') => self.output.scroll(-page),
            KeyCode::PageDown | KeyCode::Char('d' | ' ') => self.output.scroll(page),
            KeyCode::Char('g') | KeyCode::Home => {
                self.output.scroll(-1);
                self.output.top = Some(self.output.dropped);
            }
            KeyCode::Char('G') | KeyCode::End => self.output.top = None,
            KeyCode::Char('v') => self.output_select(crate::visual::Kind::Characters),
            KeyCode::Char('V') => self.output_select(crate::visual::Kind::Lines),
            KeyCode::Char('o') | KeyCode::Enter => {
                let session = self.output.session.clone();
                self.overlay = None;
                *self.output = Shown::default();
                return self.view_agent(session, crate::live::ViewMode::Normal);
            }
            _ => {}
        }
        None
    }

    fn output_open(&self) -> bool {
        self.overlay == Some(Overlay::Output)
    }

    /// How long to wait between two readings of the one shown.
    fn output_pace(&self) -> i64 {
        let quiet = self
            .output
            .said
            .as_ref()
            .is_some_and(|said| said.none.is_some());
        let over = self
            .output_drone()
            .is_none_or(|drone| drone.ended_at.is_some());
        if self.output.why.is_some() || quiet || over {
            SLOW_MS
        } else {
            PACE_MS
        }
    }

    /// The reading to ask for now, if one is due: only while the window is
    /// open, and one at a time.
    pub fn next_output(&mut self) -> Option<Effect> {
        let due = self.output_open()
            && !self.output.asked
            && (self.output.more || self.now - self.output.read_at >= self.output_pace());
        due.then(|| {
            self.output.asked = true;
            self.output.read_at = self.now;
            Effect::Call(Call::Output(OutputParams {
                session: self.output.session.clone(),
                id: self.output.id.clone(),
                from: self.output.next.clone(),
            }))
        })
    }

    /// How often the screen wakes for the window, while it is open.
    pub(crate) fn output_wakes(&self) -> Option<u64> {
        // The demo answers at once: nothing waits there.
        (self.demo.is_none() && self.output_open()).then_some(250)
    }

    /// The daemon answered about `id` of `session`.
    pub(crate) fn output_read(&mut self, session: &str, id: &str, read: Result<Output, String>) {
        // The person chose another one meanwhile, or closed the window.
        if session != self.output.session || id != self.output.id {
            return;
        }
        self.output.asked = false;
        match read {
            Ok(read) => {
                self.output.why = None;
                self.output.takes(read);
            }
            Err(why) => self.output.why = Some(why),
        }
    }
}

impl App {
    /// The commands and programs whose last lines the zoom can show now: those that
    /// run under the agent zoomed on and under its agents, while the tree is in sight.
    fn tails_wanted(&self) -> Vec<Which> {
        let seen = self.uncovered(Shape::Tree) && self.overlay.is_none() && self.live.is_none();
        let on = self.zoom.on.last().filter(|_| seen);
        let Some(on) = on.and_then(|on| self.agent(on)) else {
            return Vec::new();
        };
        let agents = crate::tree::zoomed(self, on).into_iter();
        let all = agents.flat_map(|agent| {
            let reads = |drone: &&Drone| {
                drone.ended_at.is_none()
                    && matches!(drone.source, DroneSource::Command | DroneSource::Program)
            };
            agent.drones.iter().filter(reads).map(|drone| Which {
                session: agent.session_id.clone(),
                id: drone.id.clone(),
            })
        });
        all.take(MAX_TAILS).collect()
    }

    /// The reading of the last lines to ask for now: once a second, one at a time,
    /// and never when the zoom is closed or covered.
    pub fn next_tails(&mut self) -> Option<Effect> {
        let items = self.tails_wanted();
        if items.is_empty() {
            self.last.said.clear();
            return None;
        }
        let due =
            !self.last.unknown && !self.last.asked && self.now - self.last.read_at >= TAILS_MS;
        due.then(|| {
            self.last.asked = true;
            self.last.read_at = self.now;
            Effect::Call(Call::Tails(TailsParams {
                items,
                lines: MAX_TAIL_LINES,
            }))
        })
    }

    /// How often the screen wakes for the last lines, while the zoom shows some.
    pub(crate) fn tails_wake(&self) -> Option<u64> {
        let waits = self.demo.is_none() && !self.last.unknown && !self.tails_wanted().is_empty();
        waits.then_some(1_000)
    }

    /// The daemon answered. One that does not know the request is not asked again.
    pub(crate) fn tails_read(&mut self, read: Result<Tails, String>) {
        self.last.asked = false;
        if let Ok(read) = read {
            let by_id = |tail: TailOf| ((tail.session.clone(), tail.id.clone()), tail);
            self.last.said = read.items.into_iter().map(by_id).collect();
        } else {
            self.last.unknown = true;
            self.last.said.clear();
        }
    }

    /// The last lines of what the agent of `session` launched under `id`, when the
    /// zoom has them.
    pub(crate) fn tail_of(&self, session: &str, id: &str) -> Option<&TailOf> {
        let tail = self.last.said.get(&(session.to_owned(), id.to_owned()))?;
        (!tail.lines.is_empty()).then_some(tail)
    }
}

/// What is said after the state of a command about where its text comes from: when it
/// last wrote, or that it is what Claude Code gave the agent, and the code Claude Code
/// said it ended with.
pub(crate) fn source(now: i64, said: &Output, running: bool) -> Vec<String> {
    let mut parts = Vec::new();
    if said.told {
        parts.push("what Claude Code gave its agent when it ended".to_owned());
    } else {
        parts.extend(wrote(now, said.wrote_at, running));
    }
    if let Some(code) = said.exited {
        parts.push(format!("Claude Code says: exited with code {code}"));
    }
    parts
}

/// What marks, among what a click hits, a line about something an agent launched.
const LINE: &str = "\u{1f}launched\u{1f}";

/// What a click on a line about `id`, launched by the agent of `session`, hits.
pub(crate) fn line_id(session: &str, id: &str) -> String {
    format!("{LINE}{session}\u{1f}{id}")
}

/// The session and the id a click hit, when it hit such a line.
pub(crate) fn line_of(hit: &str) -> Option<(&str, &str)> {
    hit.strip_prefix(LINE)?.split_once('\u{1f}')
}
