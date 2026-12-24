//! The birds' screen: every agent as a bird in a tree, opened with `b` and
//! never by itself (ADR 0054).
//!
//! [`crate::birds`] draws and moves; this module says who is there and what
//! happened, from the same snapshot and the same statuses as the other views.
//! Nothing here runs while the screen is not shown, and what is drawn is a
//! fact the daemon told: a bird never invents one.

mod flock;
mod terminal;
mod text;

use std::collections::{BTreeMap, BTreeSet, HashSet};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use ratatui::style::Color;

use crate::app::{App, Connection, Effect, Overlay, Status};
use crate::birds::{Fineness, Ink, Line, Painter, Plumage, Scene, TICKS, Way, hue};
use crate::live::is;

pub(crate) use flock::Slots;
pub use terminal::{Pixels, Terminal};

/// How old a message may be when it is first seen and still fly: an older one
/// is not news, it is in Messages.
const NEWS_MS: i64 = 10_000;
/// The most ticks one drawing catches up with. What happened while nobody
/// looked is not played again.
const CATCH_UP: i64 = 20;
/// Frames per second while a bird flies, calls or hatches.
const FAST: u8 = 10;
/// Frames per second while the birds only work or sleep.
const SLOW: u8 = 5;

/// What is remembered from one start to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taste {
    /// The feathers.
    pub plumage: Plumage,
    /// What the birds are drawn with.
    pub pixels: Pixels,
}

/// The state of the screen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Aviary {
    /// Whether it is open.
    pub(crate) on: bool,
    pub(crate) taste: Taste,
    /// What the terminal can draw.
    pub(crate) terminal: Terminal,
    stage: Option<Stage>,
    slots: Slots,
    /// The messages already seen, by id; `None` until a first page.
    heard: Option<HashSet<String>>,
    /// The missions already closed when last looked at.
    closed: Option<BTreeSet<String>>,
}

/// The scene on screen, for one window.
#[derive(Clone, Debug)]
struct Stage {
    scene: Scene,
    painter: Painter,
    size: (u16, u16),
    fine: Fineness,
    /// The tick of the wall clock the scene is at.
    beat: i64,
}

impl Aviary {
    /// What to draw with; `None` is the list in words.
    fn fineness(&self) -> Option<Fineness> {
        match self.taste.pixels {
            Pixels::Octants => Some(Fineness::Octant),
            Pixels::Text => None,
            Pixels::Auto if !self.terminal.colors => None,
            Pixels::Auto if self.terminal.octants => Some(Fineness::Octant),
            Pixels::Auto | Pixels::Half => Some(Fineness::Half),
        }
    }
}

/// A drawing color as the terminal takes it.
fn rgb(ink: Ink) -> Color {
    let [_, r, g, b] = ink.to_be_bytes();
    Color::Rgb(r, g, b)
}

impl App {
    /// Opens the birds' screen.
    pub(crate) fn open_birds(&mut self) -> Option<Effect> {
        self.aviary.on = true;
        self.aviary.heard = None;
        self.aviary.closed = None;
        self.talk_is_old();
        self.next_read()
    }

    /// Closes it and forgets what it drew: nothing is left to run.
    fn close_birds(&mut self) {
        self.aviary.on = false;
        self.aviary.stage = None;
        self.aviary.slots = Slots::default();
    }

    /// Whether the birds are what the person looks at.
    pub(crate) fn birds_shown(&self) -> bool {
        self.aviary.on && self.live.is_none() && self.setup.is_none()
    }

    /// A key of the screen, once no window is over it.
    pub(crate) fn aviary_key(&mut self, key: KeyEvent) -> Option<Effect> {
        if self.opens_asks(key) {
            self.open_asks();
            return None;
        }
        if is(self.back_key(), key) {
            self.close_birds();
            return None;
        }
        if !(key.modifiers - KeyModifiers::SHIFT).is_empty() {
            return None;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'b') => self.close_birds(),
            KeyCode::Up | KeyCode::Char('k') => self.fly_to(Way::Up),
            KeyCode::Down | KeyCode::Char('j') => self.fly_to(Way::Down),
            KeyCode::Left | KeyCode::Char('h') => self.fly_to(Way::Left),
            KeyCode::Right | KeyCode::Char('l') => self.fly_to(Way::Right),
            KeyCode::Enter => match self.can_press(crate::can::Do::View) {
                Ok(()) => {
                    let id = self.selected_agent()?.session_id.clone();
                    return self.view_agent(id);
                }
                Err(why) => self.say(why),
            },
            KeyCode::Char('p') => return self.go_there(),
            KeyCode::Char('f') => {
                self.aviary.taste.plumage = self.aviary.taste.plumage.next();
                let plumage = self.aviary.taste.plumage;
                if let Some(stage) = &mut self.aviary.stage {
                    stage.painter.set_plumage(plumage);
                }
                self.say(format!("feathers: {}", plumage.name()));
                return Some(Effect::KeepBirds(self.aviary.taste));
            }
            KeyCode::Char('x') => {
                self.aviary.taste.pixels = self.aviary.taste.pixels.next();
                self.aviary.stage = None;
                self.say(format!("drawn with: {}", self.aviary.taste.pixels.words()));
                return Some(Effect::KeepBirds(self.aviary.taste));
            }
            KeyCode::Char('?') => {
                self.help_scroll = 0;
                self.overlay = Some(Overlay::Help);
            }
            _ => {}
        }
        None
    }

    /// Selects the nearest bird that way; in the list, the line above or below.
    fn fly_to(&mut self, way: Way) {
        let from = self.selected.clone().unwrap_or_default();
        let next = if let Some(stage) = &self.aviary.stage {
            stage.scene.toward(&from, way)
        } else {
            let ids = text::ids(self);
            let at = ids.iter().position(|id| *id == from);
            let to = match (at, way) {
                (None, _) => 0,
                (Some(at), Way::Up | Way::Left) => at.saturating_sub(1),
                (Some(at), Way::Down | Way::Right) => at + 1,
            };
            ids.get(to).cloned()
        };
        if next.is_some() {
            self.selected = next;
        }
    }

    /// A click selects a bird or opens the badge.
    pub(crate) fn aviary_mouse(&mut self, mouse: MouseEvent) {
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) || self.overlay.is_some() {
            return;
        }
        let at = Position::new(mouse.column, mouse.row);
        if self.watch.at.is_some_and(|badge| badge.contains(at)) {
            self.open_asks();
        } else if let Some((_, id)) = self.hits.iter().rev().find(|(r, _)| r.contains(at)) {
            self.selected = Some(id.clone());
        }
    }

    /// What waits and what is to read, as every view counts it.
    fn birds_counts(&self) -> Vec<(String, Ink)> {
        let (waiting, to_read) = self.counts();
        let badge = self.asks_waiting().len();
        let mut counts = Vec::new();
        // The badge beside it already says it.
        if waiting > 0 && waiting != badge {
            let verb = if waiting == 1 { "waits" } else { "wait" };
            counts.push((format!("{waiting} {verb}"), hue::RED));
        }
        if to_read > 0 {
            counts.push((format!("{to_read} to read"), hue::YELLOW));
        }
        counts
    }

    /// The left of the bottom line: what was just said, else the selection.
    fn birds_said(&self) -> String {
        if let Connection::Offline(_) = self.connection {
            return "daemon unreachable: this is the last picture".to_owned();
        }
        if let Some(words) = self.dropped_words().or_else(|| self.note.clone()) {
            return words;
        }
        let Some(agent) = self.selected_agent().filter(|a| self.perches(a)) else {
            return "arrows choose a bird   ? keys   esc back".to_owned();
        };
        let mut said = Self::name(agent);
        if let Some(mission) = agent.mission.as_ref().filter(|m| **m != said) {
            said = format!("{said} · {mission}");
        }
        said = format!("{said} · {}", self.status(agent).words());
        let launched = crate::tree::drones(self, agent)
            .iter()
            .filter(|i| agent.drones[**i].ended_at.is_none())
            .count();
        if launched > 0 {
            said = format!("{said} · {launched} launched");
        }
        if self.own_status(agent) == Status::Working
            && let Some(doing) = &agent.doing
        {
            said = format!("{said} · {doing}");
        }
        said
    }

    /// The question or the permission an agent waits with, in one line.
    fn asked(&self) -> BTreeMap<String, String> {
        let waiting = self.snapshot.agents.iter().filter(|a| {
            let status = self.own_status(a);
            status.waits_for_you() && status != Status::Failed
        });
        waiting
            .filter_map(|a| {
                let card = self.decision(&a.session_id).map(|card| &card.summary);
                let words = card.or(a.waiting_for.as_ref()).filter(|w| !w.is_empty())?;
                Some((a.session_id.clone(), words.clone()))
            })
            .collect()
    }

    /// The messages of the last page nobody saw fly yet.
    fn news(&mut self) -> Vec<(String, String, String)> {
        let Some(page) = &self.talk.page else {
            return Vec::new();
        };
        let messages = &page.said.messages;
        let ids: HashSet<String> = messages.iter().map(|m| m.id.clone()).collect();
        let heard = self.aviary.heard.replace(ids).unwrap_or_default();
        messages
            .iter()
            .filter(|m| !heard.contains(&m.id) && (0..NEWS_MS).contains(&(self.now - m.at)))
            // One that did not arrive carried nothing.
            .filter(|m| m.state != volee_proto::between::Delivery::Failed)
            .filter_map(|m| {
                let (from, to) = (m.from.session_id.clone()?, m.to.session_id.clone()?);
                Some((from, to, crate::talk::first_line(m).to_owned()))
            })
            .collect()
    }

    /// The missions closed since the last look, with the line left.
    fn just_closed(&mut self) -> Vec<(String, String)> {
        let closed = |m: &&volee_proto::ui::MissionCard| m.closed_on.is_some();
        let cards = self.snapshot.missions.iter().filter(closed);
        let now: BTreeSet<String> = cards.clone().map(|m| m.name.clone()).collect();
        let new = match &self.aviary.closed {
            Some(before) => cards
                .filter(|m| !before.contains(&m.name))
                .map(|m| (m.name.clone(), m.summary.clone().unwrap_or_default()))
                .collect(),
            None => Vec::new(),
        };
        self.aviary.closed = Some(now);
        new
    }

    /// Brings the scene to now: who is there, what happened, the time spent.
    fn stage(&mut self, size: (u16, u16), fine: Fineness) -> Option<Stage> {
        let mut slots = std::mem::take(&mut self.aviary.slots);
        let flock = flock::of(self, &mut slots);
        self.aviary.slots = slots;
        let beat = self.now * i64::from(TICKS) / 1_000;
        let left = self.just_closed();
        let news = self.news();
        let moves = self.animates();
        let mut stage = match self.aviary.stage.take() {
            // With no animation, the picture is made again from the facts:
            // an egg is hatched or not, and nobody is halfway.
            Some(mut stage) if stage.fine == fine && moves => {
                if stage.size != size && !stage.scene.resize(size.0, size.1) {
                    return None;
                }
                stage.size = size;
                // They leave before the list forgets them.
                for (mission, words) in left {
                    stage.scene.leave(&mission, &words);
                }
                stage.scene.update(flock);
                for (from, to, text) in news {
                    stage.scene.message(&from, &to, &text);
                }
                stage
            }
            old => {
                let painter = old.filter(|s| s.fine == fine).map(|s| s.painter);
                Stage {
                    scene: Scene::new(size.0, size.1, flock)?,
                    painter: painter
                        .unwrap_or_else(|| Painter::new(self.aviary.taste.plumage, fine)),
                    size,
                    fine,
                    beat,
                }
            }
        };
        for (id, words) in self.asked() {
            stage.scene.call(&id, &words);
        }
        stage.scene.select(self.selected.as_deref());
        if moves {
            for _ in 0..(beat - stage.beat).clamp(0, CATCH_UP) {
                stage.scene.tick();
            }
        }
        stage.beat = beat;
        Some(stage)
    }
}

/// Draws the screen over everything but a window.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer) {
    app.watch_asks();
    app.watch.at = None;
    let area = buffer.area;
    let drawn = app
        .aviary
        .fineness()
        .and_then(|fine| app.stage((area.width, area.height), fine));
    let Some(mut stage) = drawn else {
        app.aviary.stage = None;
        text::draw(app, buffer);
        over(app, buffer);
        return;
    };
    let waiting = app.asks_waiting().len();
    let mut counts = app.birds_counts();
    let unseated = stage.scene.unseated();
    if unseated > 0 {
        counts.push((format!("+{unseated} in All"), hue::PEACH));
    }
    let line = Line {
        said: app.birds_said(),
        counts,
        badge: (waiting > 0 && app.asks.is_none())
            .then(|| format!(" ● {waiting} FOR YOU · {} ", app.requests_key())),
    };
    let cells = stage.painter.frame(&stage.scene, &line);
    for (cell, at) in cells.iter().zip(area.positions()) {
        let target = &mut buffer[at];
        // The second half of a wide character is the terminal's to write.
        target.set_char(if cell.ch == '\0' { ' ' } else { cell.ch });
        target.set_fg(rgb(cell.fg)).set_bg(rgb(cell.bg));
    }
    let row = area.bottom() - 1;
    app.watch.at = stage.painter.badge().map(|(x, w)| Rect::new(x, row, w, 1));
    app.hits = stage.painter.places().to_vec();
    for words in stage.painter.texts() {
        crate::select::map::bare(words.intersection(area));
    }
    if app.animates() && !stage.scene.is_still() {
        app.moving(if stage.scene.is_lively() { FAST } else { SLOW });
    }
    app.aviary.stage = Some(stage);
    over(app, buffer);
}

/// The requests opened with their key, then any other window.
fn over(app: &mut App, buffer: &mut Buffer) {
    let area = buffer.area;
    let body = Rect::new(area.x, area.y, area.width, area.height - 1);
    crate::asks::draw(app, buffer, body);
    if app.overlay.is_some() {
        crate::draw::windows::overlay(app, buffer, area);
    }
}

#[cfg(test)]
mod tests;
