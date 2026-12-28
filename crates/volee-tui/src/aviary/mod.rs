//! The birds' screen: every agent as a bird in a tree, opened with `b` and
//! never by itself (ADR 0054).
//!
//! [`crate::birds`] draws and moves; this module says who is there and what
//! happened, from the same snapshot and the same statuses as the other views.
//! Nothing here runs while the screen is not shown, and what is drawn is a
//! fact the daemon told: a bird never invents one.

mod film;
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

use volee_proto::film::What;
use volee_proto::ui::Place;

use crate::app::{App, Connection, Effect, Overlay, Status};
use crate::birds::{Fineness, Ink, KEPT, Line, Painter, Plumage, Scene, TICKS, Way, hue};
use crate::live::is;

pub use film::Reel;
pub(crate) use flock::Slots;
pub use terminal::{Pixels, Terminal};

/// How old a message may be when it is first seen and still fly: an older one
/// is not news, it is in Messages.
const NEWS_MS: i64 = 10_000;
/// The most ticks one drawing catches up with. What happened while nobody
/// looked is not played again.
const CATCH_UP: i64 = 20;
/// The same for the words, when nothing moves.
const STILL: i64 = 600;
/// The file that says when a window of volee was last there.
const SEEN: &str = "seen";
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
    /// When a window of volee was last there, before this one.
    pub(crate) seen: Option<i64>,
    since: film::Since,
    film: Option<film::Player>,
    slots: Slots,
    /// The messages already seen, by id; `None` until a first page.
    heard: Option<HashSet<String>>,
    /// The bird the person chose here, by a key or a click: what it says stays.
    chosen: Option<String>,
    /// The missions already closed when last looked at.
    closed: Option<BTreeSet<String>>,
}

/// A message nobody saw yet.
struct News {
    id: String,
    from: String,
    to: String,
    text: String,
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
    /// Draws the birds in `plumage`, those on screen too: it was chosen elsewhere.
    pub(crate) fn wear(&mut self, plumage: Plumage) {
        self.taste.plumage = plumage;
        if let Some(stage) = &mut self.stage {
            stage.painter.set_plumage(plumage);
        }
    }

    /// What to draw with; `None` is the list in words.
    pub(crate) fn fineness(&self) -> Option<Fineness> {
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
        // They come when nobody touches anything: a choice left under them is
        // one of a while ago.
        self.let_go();
        self.talk_is_old();
        self.next_read()
    }

    /// Closes it and forgets what it drew: nothing is left to run.
    pub(crate) fn close_birds(&mut self) {
        self.aviary.on = false;
        self.aviary.stage = None;
        self.aviary.film = None;
        self.aviary.since = film::Since::default();
        self.aviary.slots = Slots::default();
        self.aviary.chosen = None;
    }

    /// Whether the birds are what the person looks at.
    pub(crate) fn birds_shown(&self) -> bool {
        self.aviary.on && self.live.is_none() && self.setup.is_none()
    }

    /// A key of the screen, once no window is over it.
    pub(crate) fn aviary_key(&mut self, key: KeyEvent) -> Option<Effect> {
        // A message opened from the film.
        if matches!(self.act.mode, crate::act::Mode::Message { .. }) {
            return self.act_key(key).flatten();
        }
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
        if self.aviary.film.is_some()
            && let Some(done) = self.film_key(key.code)
        {
            return done;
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
                    return self.view_agent(id, crate::live::ViewMode::Normal);
                }
                Err(why) => {
                    self.say(why);
                    self.hold_the_sentence();
                }
            },
            KeyCode::Char('i') => match self.can_press(crate::can::Do::View) {
                Ok(()) => {
                    let id = self.selected_agent()?.session_id.clone();
                    return self.write_to(id);
                }
                Err(why) => {
                    self.say(why);
                    // What follows was for the agent, however slowly it is typed.
                    self.hold_the_sentence();
                }
            },
            KeyCode::Char('n' | 'N') if self.asks_waiting().is_empty() => {
                self.say("nothing waits for you".to_owned());
            }
            KeyCode::Char('n' | 'N') => self.open_asks(),
            KeyCode::Char('m') => return self.whole_message(),
            KeyCode::Char('p') => return self.go_there(),
            KeyCode::Char('r') => return self.ask_film(),
            KeyCode::Char('+' | '=' | '-') => return self.length_key(key.code),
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
            self.aviary.chosen.clone_from(&self.selected);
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
            self.aviary.chosen.clone_from(&self.selected);
        }
    }

    /// Opens the message the bubble shows, else the last one of the chosen bird.
    fn whole_message(&mut self) -> Option<Effect> {
        let shown = self.aviary.stage.as_ref();
        let shown = shown.and_then(|s| s.scene.message_said().map(str::to_owned));
        let chosen = self.selected.as_ref();
        let last = || {
            let of = |p: &volee_proto::between::Party| p.session_id.as_ref() == chosen;
            let messages = &self.talk.page.as_ref()?.said.messages;
            let own = messages.iter().filter(|m| of(&m.from) || of(&m.to));
            own.max_by_key(|m| m.at).map(|m| m.id.clone())
        };
        let Some(id) = shown.or_else(last) else {
            self.say("no message of this bird: all of them are in Messages (3)".to_owned());
            return None;
        };
        self.act.busy = Some("reading the message…");
        Some(Effect::Call(crate::act::Call::Message(id)))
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
    fn birds_said(&self, wide: bool) -> String {
        if let Connection::Offline(_) = self.connection {
            return "daemon unreachable: this is the last picture".to_owned();
        }
        if self.saver.shown() {
            return "any key brings volee back".to_owned();
        }
        if let Some(words) = self.dropped_words().or_else(|| self.note.clone()) {
            return words;
        }
        if let Some(player) = &self.aviary.film {
            return Self::film_said(player, wide, &self.aviary.since.words(self.aviary.seen));
        }
        let Some(agent) = self.selected_agent().filter(|a| self.perches(a)) else {
            return "arrows choose a bird   r film   ? keys   esc back".to_owned();
        };
        let mut said = self.title(agent);
        let whole = self.mission_shown(agent).is_some();
        let mission = self.mission_named(agent);
        if !whole && !mission.is_empty() && mission != said {
            said = format!("{said} · {mission}");
        }
        // Who leads it, when no mission says it: the lead of a coordinator, or of a worker alone.
        let above = self.above(agent);
        let above = above.as_deref().and_then(|id| self.agent(id));
        if let Some(lead) = above.filter(|a| a.place == Place::Lead && self.perches(a)) {
            said = format!("{said} · under {}", Self::name(lead));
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
    fn news(&mut self) -> Vec<News> {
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
                let text = m.text.chars().take(KEPT).collect();
                let id = m.id.clone();
                Some(News { id, from, to, text })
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

    /// The stage of a film: it goes on by itself, whatever happens meanwhile.
    fn film_stage(
        &mut self,
        size: (u16, u16),
        fine: Fineness,
        player: &mut film::Player,
    ) -> Option<Stage> {
        let beat = self.now * i64::from(TICKS) / 1_000;
        let mut stage = match self.aviary.stage.take() {
            Some(mut stage) if stage.fine == fine => {
                if stage.size != size && !stage.scene.resize(size.0, size.1) {
                    return None;
                }
                stage.size = size;
                stage
            }
            _ => Stage {
                scene: Scene::new(size.0, size.1, player.flock())?,
                painter: Painter::new(self.aviary.taste.plumage, fine),
                size,
                fine,
                beat,
            },
        };
        for _ in 0..(beat - stage.beat).clamp(0, CATCH_UP) {
            if player.playing {
                player.step(&mut stage.scene);
            }
        }
        let on = player.moment().map(|m| m.session_id.as_str());
        stage.scene.select(on);
        stage.beat = beat;
        Some(stage)
    }

    /// Brings the scene to now: who is there, what happened, the time spent.
    fn stage(&mut self, size: (u16, u16), fine: Fineness) -> Option<Stage> {
        if let Some(mut player) = self.aviary.film.take() {
            let stage = self.film_stage(size, fine, &mut player);
            self.aviary.film = Some(player);
            return stage;
        }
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
                for m in news {
                    stage.scene.mail(Some(&m.id), &m.from, &m.to, Some(&m.text));
                }
                stage
            }
            old => {
                let mut scene = Scene::new(size.0, size.1, flock)?;
                let mut painter = None;
                if let Some(old) = old.filter(|s| s.fine == fine) {
                    painter = Some(old.painter);
                    // Nobody flies, and what is said is still said long enough.
                    scene.hear(old.scene);
                    let gone = (beat - old.beat).clamp(0, STILL);
                    scene.read_on(u32::try_from(gone).unwrap_or(0));
                }
                let some = !news.is_empty();
                for m in news {
                    scene.tell(Some(&m.id), &m.from, Some(&m.to), &m.text);
                }
                if some && !moves {
                    scene.read_on(1);
                }
                Stage {
                    scene,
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
        let chosen = self.selected.is_some() && self.selected == self.aviary.chosen;
        stage.scene.hold(chosen);
        if moves {
            for _ in 0..(beat - stage.beat).clamp(0, CATCH_UP) {
                stage.scene.tick();
            }
        }
        stage.beat = beat;
        Some(stage)
    }
}

/// The keys and the words of the film.
impl App {
    /// Asks the daemon for the film.
    fn ask_film(&mut self) -> Option<Effect> {
        if self.aviary.fineness().is_none() {
            self.say("no film in words: it needs a terminal with true color".to_owned());
            return None;
        }
        let since = self.aviary.since;
        self.say(format!("reading {}…", since.words(self.aviary.seen)));
        let start = since.start(self.now, self.aviary.seen);
        Some(Effect::Call(crate::act::Call::Film(start)))
    }

    /// The daemon answered.
    pub(crate) fn filmed(&mut self, read: Result<Reel, String>) {
        if !self.aviary.on {
            return;
        }
        let reel = match read {
            Ok(reel) => reel,
            Err(why) => return self.say(why),
        };
        let finished = self.snapshot.agents.iter();
        let finished = finished
            .filter(|a| self.own_status(a) == Status::Finished)
            .map(|a| a.session_id.clone())
            .collect();
        let Some(mut player) = film::Player::new(reel, &finished) else {
            let since = self.aviary.since.words(self.aviary.seen);
            self.aviary.film = None;
            self.aviary.stage = None;
            return self.say(format!("nothing happened {since}   + longer   r again"));
        };
        self.note = None;
        // A still screen stays still: the arrows go through it.
        player.playing = self.animates();
        self.aviary.film = Some(player);
        self.aviary.stage = None;
    }

    /// Leaves the film: the birds are where they are now.
    fn end_film(&mut self) {
        self.aviary.film = None;
        self.aviary.stage = None;
        self.aviary.heard = None;
        self.aviary.closed = None;
    }

    /// A key of the film; `None` leaves it to the birds.
    #[allow(clippy::option_option)] // Taken, and maybe something to do.
    fn film_key(&mut self, code: KeyCode) -> Option<Option<Effect>> {
        let moves = self.animates();
        let player = self.aviary.film.as_mut()?;
        match code {
            KeyCode::Esc | KeyCode::Char('q') => self.end_film(),
            KeyCode::Char(' ') if !moves => {
                self.say("animations are off: ← → go through the film".to_owned());
            }
            KeyCode::Char(' ') if player.is_over() => {
                player.rewind();
                player.playing = true;
                self.aviary.stage = None;
            }
            KeyCode::Char(' ') => player.playing = !player.playing,
            KeyCode::Left | KeyCode::Char('h') => self.seek(false),
            KeyCode::Right | KeyCode::Char('l') => self.seek(true),
            KeyCode::Char('0') => {
                player.rewind();
                player.playing = moves;
                self.aviary.stage = None;
            }
            KeyCode::Enter => return Some(self.open_moment()),
            _ => return self.length_key(code).map(Some),
        }
        Some(None)
    }

    /// `+` and `-`: a longer film, or a shorter one.
    fn length_key(&mut self, code: KeyCode) -> Option<Effect> {
        let longer = match code {
            KeyCode::Char('+' | '=') => true,
            KeyCode::Char('-') => false,
            _ => return None,
        };
        let since = self.aviary.since;
        self.aviary.since = since.step(longer, self.now, self.aviary.seen);
        self.ask_film()
    }

    fn seek(&mut self, forward: bool) {
        let Some(stage) = &mut self.aviary.stage else {
            return;
        };
        let Some(player) = &mut self.aviary.film else {
            return;
        };
        let (w, h) = stage.size;
        match player.seek(forward, |flock| Scene::new(w, h, flock)) {
            Some(scene) => stage.scene = scene,
            None => self.say(if forward {
                "nothing more happened".to_owned()
            } else {
                "nothing happened before".to_owned()
            }),
        }
    }

    /// Opens what the moment is about: the message, the agent, the journal.
    fn open_moment(&mut self) -> Option<Effect> {
        let player = self.aviary.film.as_mut()?;
        player.playing = false;
        let Some(moment) = player.moment().cloned() else {
            self.say("nothing happened yet".to_owned());
            return None;
        };
        match moment.what {
            What::Message { id, .. } => {
                self.act.busy = Some("reading the message…");
                return Some(Effect::Call(crate::act::Call::Message(id)));
            }
            _ if self.agent(&moment.session_id).is_some() => {
                self.selected = Some(moment.session_id);
                self.help_scroll = 0;
                self.overlay = Some(Overlay::Card);
            }
            _ => self.say("this agent is not there any more".to_owned()),
        }
        None
    }

    fn film_said(player: &film::Player, wide: bool, since: &str) -> String {
        let mark = if player.playing { "▶" } else { "‖" };
        let time = player.time();
        // Room for the words: the day can be told apart by the sky.
        let time = if wide {
            &time[..]
        } else {
            time.rsplit(' ').next().unwrap_or_default()
        };
        let words = if player.is_over() {
            "the end   0 again   + longer   esc now".to_owned()
        } else {
            player
                .caption()
                .unwrap_or_else(|| format!("{since}   space pause   ← → moments   ↵ open"))
        };
        format!("{mark} {time}  {words}")
    }
}

/// Reads the film, with the clock of this machine.
pub(crate) fn read_film(
    socket: &std::path::Path,
    since: i64,
    patience: std::time::Duration,
) -> Result<Reel, String> {
    use volee_proto::blocking::call;
    let params = volee_proto::film::FilmParams { since };
    let film = call::<volee_proto::film::FilmRead>(socket, params, patience)
        .map_err(|error| error.to_string())?;
    let times = film.moments.iter().map(|m| m.at).chain([film.until]);
    let shifts = times.map(crate::run::shift).collect();
    Ok(Reel { film, shifts })
}

/// When a window of volee was last there, from a file beside `view`.
pub(crate) fn seen(view: &std::path::Path, now: i64) -> Option<i64> {
    let file = view.with_file_name(SEEN);
    let seen = std::fs::read_to_string(file).ok()?.trim().parse().ok()?;
    (seen < now).then_some(seen)
}

/// Notes that this window was there until now.
pub(crate) fn leave(view: &std::path::Path, now: i64) -> std::io::Result<()> {
    if let Some(dir) = view.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(view.with_file_name(SEEN), format!("{now}\n"))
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
    let wide = area.width >= 100;
    let mut counts = match &app.aviary.film {
        Some(player) if wide => vec![(player.bar(), hue::SOFT)],
        Some(_) => Vec::new(),
        None => app.birds_counts(),
    };
    // Nobody is lost: who has no bird, or no place for it, is counted.
    let missing = match app.aviary.film {
        Some(_) => stage.scene.unseated(),
        None => stage.scene.unseated() + app.grounded(),
    };
    if missing > 0 {
        counts.push((format!("+{missing} in All"), hue::PEACH));
    }
    let missed = stage.scene.missed();
    if missed > 0 {
        counts.push((format!("+{missed} in Messages"), hue::SOFT));
    }
    let line = Line {
        head: app.aviary.film.as_ref().map(|_| " FILM ".to_owned()),
        said: app.birds_said(wide),
        counts,
        badge: (waiting > 0 && app.asks.is_none())
            .then(|| format!(" ● {waiting} FOR YOU · {} ", app.asks_opener())),
        whole: "m whole message".to_owned(),
        // Only a question that waits now has its key: one of the film is over.
        answer: if waiting > 0 && app.aviary.film.is_none() {
            format!("{} answer", app.asks_opener())
        } else {
            String::new()
        },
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
    let runs = match &app.aviary.film {
        Some(player) => player.playing,
        None => app.animates() && !stage.scene.is_still(),
    };
    if app.aviary.film.is_none() && !app.animates() && stage.scene.message_said().is_some() {
        // Nothing moves: only the end of a message is awaited.
        app.moving(1);
    }
    if runs {
        let fast = stage.scene.is_lively() || app.aviary.film.is_some();
        app.moving(if fast { FAST } else { SLOW });
    }
    app.aviary.stage = Some(stage);
    over(app, buffer);
}

/// The requests opened with their key, then any other window.
fn over(app: &mut App, buffer: &mut Buffer) {
    let area = buffer.area;
    let body = Rect::new(area.x, area.y, area.width, area.height - 1);
    crate::asks::draw(app, buffer, body);
    if matches!(app.act.mode, crate::act::Mode::Message { .. }) {
        crate::act::draw::overlay(app, buffer, area);
    }
    if app.overlay.is_some() {
        crate::draw::windows::overlay(app, buffer, area);
    }
}

#[cfg(test)]
mod tests;
