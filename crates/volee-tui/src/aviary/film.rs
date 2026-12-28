//! The film: what the birds did while nobody looked, in half a minute. Only
//! what the daemon stored is played (`film.read`), and quiet hours go by fast:
//! the clock on the bottom line says how fast.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, NaiveDateTime, Timelike as _};
use volee_proto::film::{Actor, Film, Moment, What};
use volee_proto::ui::Place;

use super::flock::{self, Perched, Slots};
use crate::birds::{Dress, Fate, Flock, Little, Member, Scene, State, Story, reading};
use crate::trunk::Kept;

/// How long the film is, in ticks.
pub(super) const LENGTH: i32 = 300;
/// How many ticks the last birds have at most to land once it is over.
const CREDITS: i32 = 300;
/// No gap between two moments takes more than this part of the film.
const PAUSE: f64 = 24.;
/// A caption stays this long before one that matters no more.
const READ: i32 = 12;

const HOUR: i64 = 60 * 60 * 1_000;

/// How far back the film goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Since {
    /// The last time a window of volee was closed.
    #[default]
    LastHere,
    /// This many hours.
    Hours(i64),
}

/// The lengths the keys go through.
const HOURS: [i64; 4] = [1, 8, 24, 7 * 24];

impl Since {
    /// Where the film starts.
    pub(super) fn start(self, now: i64, seen: Option<i64>) -> i64 {
        match (self, seen) {
            (Self::LastHere, Some(seen)) => seen.min(now),
            (Self::LastHere, None) => now - 24 * HOUR,
            (Self::Hours(hours), _) => now - hours * HOUR,
        }
    }

    /// The next length up or down.
    pub(super) fn step(self, longer: bool, now: i64, seen: Option<i64>) -> Self {
        let span = now - self.start(now, seen);
        let next = if longer {
            HOURS.into_iter().find(|h| h * HOUR > span)
        } else {
            HOURS.into_iter().rev().find(|h| h * HOUR < span)
        };
        next.map_or(self, Self::Hours)
    }

    pub(super) fn words(self, seen: Option<i64>) -> String {
        match self {
            Self::LastHere if seen.is_some() => "since you were last here".to_owned(),
            Self::LastHere | Self::Hours(24) => "the last day".to_owned(),
            Self::Hours(1) => "the last hour".to_owned(),
            Self::Hours(hours) if hours > 24 => format!("the last {} days", hours / 24),
            Self::Hours(hours) => format!("the last {hours} hours"),
        }
    }
}

/// A film as read, with what the clock of this machine says of its moments.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reel {
    /// What the daemon answered.
    pub film: Film,
    /// Seconds to add to UTC for each moment, then for the end.
    pub shifts: Vec<i32>,
}

/// One agent, as the film goes.
#[derive(Clone, Debug)]
struct Part {
    actor: Actor,
    state: Option<State>,
    commits: u32,
    /// The subagents that run, and since when.
    launched: Vec<Little>,
}

/// A film being played.
#[derive(Clone, Debug)]
pub(crate) struct Player {
    reel: Reel,
    /// The tick of each moment.
    ticks: Vec<i32>,
    /// Ticks and the time they stand for, both growing.
    clock: Vec<(f64, i64)>,
    parts: BTreeMap<String, Part>,
    /// The turns that ended with a work that is still to read.
    eggs: BTreeSet<usize>,
    /// The moments with a bubble: there is time to read each one.
    loud: BTreeSet<usize>,
    slots: Slots,
    /// What the agents wear, by session.
    worn: BTreeMap<String, Dress>,
    /// What the missions that were renamed are called now, by key.
    called: BTreeMap<String, String>,
    /// The sides the missions have in the Tree.
    pub(super) sides: Kept,
    pub(super) tick: i32,
    credits: i32,
    /// The first moment that is not played yet.
    next: usize,
    /// The moment the bottom line tells, and since when.
    told: Option<(usize, i32)>,
    pub(super) playing: bool,
}

/// How much a moment matters on the bottom line; `None` when it only shows
/// in the tree.
fn weight(what: &What, egg: bool) -> Option<u8> {
    match what {
        What::Commit { .. } => Some(1),
        What::Message { .. } => Some(2),
        What::Waiting { .. } => Some(3),
        What::Resting if egg => Some(4),
        What::Failed | What::Merged { .. } => Some(4),
        What::Closed { .. } => Some(5),
        _ => None,
    }
}

/// The words that show in a bubble, chosen so that each can be read before the next: what was asked
/// to the person, what a lead wrote or was told, then the last word of each worker to its
/// coordinator. The other messages fly, and the bottom line says them.
fn loud(film: &Film, ticks: &[i32]) -> BTreeSet<usize> {
    let places: BTreeMap<&str, Place> = film
        .actors
        .iter()
        .map(|a| (a.session_id.as_str(), a.place))
        .collect();
    let place = |id: &str| places.get(id).copied();
    let mut last: BTreeMap<&str, usize> = BTreeMap::new();
    for (n, moment) in film.moments.iter().enumerate() {
        if let What::Message { to, .. } = &moment.what
            && place(to) == Some(Place::Mission)
        {
            last.insert(&moment.session_id, n);
        }
    }
    let mut wanted: Vec<(u8, usize, i32)> = Vec::new();
    for (n, moment) in film.moments.iter().enumerate() {
        let from = moment.session_id.as_str();
        let (rank, words) = match &moment.what {
            // The line of a closed mission is said by its V, whatever else is.
            What::Closed { words, .. } if !words.is_empty() => (0, words),
            What::Waiting { words } if !words.is_empty() => (1, words),
            What::Message { to, words, .. } => {
                let lead = [place(from), place(to)].contains(&Some(Place::Lead));
                match (lead, last.get(from) == Some(&n)) {
                    (true, _) => (2, words),
                    (false, true) => (3, words),
                    _ => continue,
                }
            }
            _ => continue,
        };
        wanted.push((rank, n, reading(words)));
    }
    wanted.sort_by_key(|(rank, n, _)| (*rank, *n));
    let mut taken: Vec<(i32, i32)> = Vec::new();
    let mut loud = BTreeSet::new();
    for (rank, n, long) in wanted {
        // The V forms first.
        let start = ticks[n] + if rank == 0 { 24 } else { 0 };
        let end = start + long + 3;
        if rank == 0 || taken.iter().all(|(a, b)| end <= *a || start >= *b) {
            taken.push((start, end));
            loud.insert(n);
        }
    }
    loud
}

impl Player {
    /// The film, or `None` when there is nothing to show. `finished` is who has
    /// a finished work to read now: its last turn made it.
    pub(super) fn new(reel: Reel, finished: &BTreeSet<String>) -> Option<Self> {
        if reel.film.moments.is_empty() {
            return None;
        }
        let film = &reel.film;
        let mut last: BTreeMap<&str, usize> = BTreeMap::new();
        for (n, moment) in film.moments.iter().enumerate() {
            if state_of(&moment.what).is_some() {
                last.insert(&moment.session_id, n);
            }
        }
        let eggs = last
            .into_iter()
            .filter(|(id, n)| finished.contains(*id) && film.moments[*n].what == What::Resting)
            .map(|(_, n)| n)
            .collect();
        let (ticks, clock) = axis(film);
        let mut player = Self {
            loud: loud(film, &ticks),
            ticks,
            clock,
            parts: BTreeMap::new(),
            eggs,
            slots: Slots::default(),
            worn: BTreeMap::new(),
            called: BTreeMap::new(),
            sides: Kept::default(),
            tick: 0,
            credits: 0,
            next: 0,
            told: None,
            playing: true,
            reel,
        };
        player.rewind();
        Some(player)
    }

    /// The feathers of who is still there; the others have those of their place.
    pub(super) fn wear(&mut self, worn: BTreeMap<String, Dress>) {
        self.worn = worn;
    }

    /// The names of the missions now, as the other views write them; whether one changed.
    pub(super) fn call(&mut self, shown: impl Fn(&str) -> String) -> bool {
        let film = &self.reel.film;
        let of = film.actors.iter().filter_map(|a| a.mission.as_ref());
        let closed = film.moments.iter().filter_map(|m| match &m.what {
            What::Closed { mission, .. } => Some(mission),
            _ => None,
        });
        let keys: BTreeSet<&String> = of.chain(closed).collect();
        let called = keys.into_iter().map(|key| (key.clone(), shown(key)));
        let called: BTreeMap<_, _> = called.filter(|(key, name)| key != name).collect();
        let changed = self.called != called;
        self.called = called;
        changed
    }

    /// Back to the start.
    pub(super) fn rewind(&mut self) {
        let part = |actor: &Actor| Part {
            state: actor.at_first.as_ref().and_then(state_of).flatten(),
            commits: 0,
            launched: Vec::new(),
            actor: actor.clone(),
        };
        let actors = self.reel.film.actors.iter();
        self.parts = actors.map(|a| (a.session_id.clone(), part(a))).collect();
        (self.tick, self.credits, self.next, self.told) = (0, 0, 0, None);
    }

    /// Who is there at this moment of the film.
    pub(super) fn flock(&mut self) -> Flock {
        let there = self.parts.values().filter_map(|part| {
            let id = &part.actor.session_id;
            Some(Perched {
                member: Member {
                    id: id.clone(),
                    name: self.name(id).to_owned(),
                    state: part.state?,
                    words: None,
                    commits: part.commits,
                    dress: self.worn.get(id).copied(),
                },
                place: part.actor.place,
                parent: part.actor.parent.clone(),
                mission: part.actor.mission.clone(),
                whole: false,
                launched: part.launched.clone(),
            })
        });
        let there = there.collect();
        let mut flock = flock::seated(there, &mut self.slots, |mission| {
            mission_name(&self.called, mission).to_owned()
        });
        flock::on_their_sides(&mut flock, &self.sides);
        flock
    }

    /// The missions the film closed, and those it is still to close.
    pub(super) fn story(&self) -> Story {
        let mut story = Story::default();
        for (n, moment) in self.reel.film.moments.iter().enumerate() {
            if let What::Closed { mission, .. } = &moment.what {
                let part = if n < self.next {
                    &mut story.closed
                } else {
                    &mut story.later
                };
                part.push(mission.clone());
            }
        }
        story
    }

    /// One tick: what happened meanwhile, then the birds move.
    pub(super) fn step(&mut self, scene: &mut Scene) {
        if self.tick < LENGTH {
            self.tick += 1;
            self.catch_up(scene);
        } else {
            self.credits += 1;
            if self.credits >= CREDITS || !scene.in_the_air() {
                self.playing = false;
            }
        }
        scene.dawn(self.dawn());
        scene.at(self.at());
        scene.tick();
    }

    fn catch_up(&mut self, scene: &mut Scene) {
        let from = self.next;
        while self.next < self.ticks.len() && self.ticks[self.next] <= self.tick {
            self.play(self.next, Some(scene));
            self.next += 1;
        }
        if self.next > from {
            self.settle(scene);
        }
    }

    fn settle(&mut self, scene: &mut Scene) {
        scene.update(self.flock());
    }

    /// One moment, in the parts and, when it is shown, in the scene.
    fn play(&mut self, n: usize, scene: Option<&mut Scene>) {
        let Moment {
            at,
            session_id,
            what,
        } = self.reel.film.moments[n].clone();
        let egg = self.eggs.contains(&n);
        // Where the person stopped, everything is said.
        let loud = !self.playing || self.loud.contains(&n);
        if let Some(new) = weight(&what, egg) {
            let kept = self.told.is_some_and(|(old, since)| {
                let old = &self.reel.film.moments[old].what;
                self.tick - since < READ && weight(old, true) > Some(new)
            });
            if !kept {
                self.told = Some((n, self.tick));
            }
        }
        self.untell(n, &session_id, &what);
        if let What::Closed { mission, words } = &what {
            if let Some(scene) = scene {
                scene.leave(mission, words);
            }
            for part in self.parts.values_mut() {
                if part.actor.mission.as_ref() == Some(mission) {
                    part.state = None;
                    part.launched.clear();
                }
            }
            return;
        }
        let Some(part) = self.parts.get_mut(&session_id) else {
            return;
        };
        match what {
            What::Commit { .. } => part.commits += 1,
            What::Launched { id, kind } => part.launched.push(Little {
                id,
                name: kind,
                fate: Fate::Running,
                since: Some(at),
            }),
            What::Landed { id } => part.launched.retain(|l| l.id != id),
            What::Message { id, to, words } => {
                // Too many at once and they would still fly long after.
                if let Some(scene) = scene
                    && (loud || scene.post_is_free())
                {
                    let text = loud.then_some(words.as_str());
                    scene.mail(Some(&id), &session_id, &to, text);
                }
            }
            What::Merged { .. } => part.state = Some(State::Published),
            _ => {
                if let (What::Waiting { words }, true, Some(scene)) = (&what, loud, scene) {
                    scene.asked(&session_id, words);
                }
                if let Some(state) = state_of(&what) {
                    part.state = if egg { Some(State::Finished) } else { state };
                }
                if part.state.is_none() {
                    part.launched.clear();
                }
            }
        }
    }

    /// The bottom line does not say an agent failed, waits or finished once it
    /// does something else.
    fn untell(&mut self, n: usize, session: &str, what: &What) {
        let Some((old, _)) = self.told.filter(|(old, _)| *old != n) else {
            return;
        };
        let told = &self.reel.film.moments[old];
        if told.session_id == session
            && state_of(&told.what).is_some()
            && state_of(what).is_some_and(|state| Some(state) != state_of(&told.what))
        {
            self.told = Some((n, self.tick));
        }
    }

    /// The next moment worth a stop, or the one before.
    fn stop(&self, forward: bool) -> Option<usize> {
        let count = self.ticks.len();
        let is_stop =
            |n: &usize| weight(&self.reel.film.moments[*n].what, self.eggs.contains(n)).is_some();
        let at = self.told.map(|(n, _)| n);
        if forward {
            (at.map_or(0, |n| n + 1)..count).find(is_stop)
        } else {
            (0..at.unwrap_or(0)).rev().find(is_stop)
        }
    }

    /// Goes to the next moment or back to the one before, and holds there.
    /// `scene` makes the picture of a flock at that moment.
    pub(super) fn seek(
        &mut self,
        forward: bool,
        scene: impl FnOnce(Flock, &Story) -> Option<Scene>,
    ) -> Option<Scene> {
        self.playing = false;
        let to = self.stop(forward)?;
        self.rewind();
        self.tick = self.ticks[to];
        for n in 0..to {
            self.play(n, None);
        }
        self.next = to;
        let story = self.story();
        let mut scene = scene(self.flock(), &story)?;
        scene.dawn(self.dawn());
        scene.at(self.at());
        self.told = None;
        self.play(to, Some(&mut scene));
        self.told = Some((to, self.tick));
        self.next = to + 1;
        self.settle(&mut scene);
        // The letter is on its way; anything else is already done: the tree is the one of then.
        let letter = matches!(self.reel.film.moments[to].what, What::Message { .. });
        if !letter {
            scene.finish();
        }
        for _ in 0..if letter { 16 } else { 4 } {
            scene.tick();
        }
        Some(scene)
    }

    /// The moment the bottom line tells.
    pub(super) fn moment(&self) -> Option<&Moment> {
        self.told.map(|(n, _)| &self.reel.film.moments[n])
    }

    fn name(&self, session: &str) -> &str {
        let Some(Part { actor, .. }) = self.parts.get(session) else {
            return "";
        };
        // The line of a coordinator has the new name of its mission, in every view.
        let mission = actor.mission.as_ref();
        let led = mission.filter(|_| actor.place == Place::Mission);
        led.and_then(|m| self.called.get(m)).unwrap_or(&actor.name)
    }

    /// That moment, in words.
    pub(super) fn caption(&self) -> Option<String> {
        let (n, _) = self.told?;
        let Moment {
            session_id, what, ..
        } = &self.reel.film.moments[n];
        let name = self.name(session_id);
        Some(match what {
            What::Commit { words } => format!("{name} committed: {words}"),
            What::Message { to, words, .. } => format!("{name} to {}: {words}", self.name(to)),
            What::Waiting { words } => format!("{name} waited for you: {words}"),
            What::Failed => format!("{name} failed"),
            What::Merged { .. } => format!("{name}: its work was merged"),
            What::Closed { mission, words } => {
                let closed = format!("{} was closed", mission_name(&self.called, mission));
                match words.as_str() {
                    "" => closed,
                    words => format!("{closed}: {words}"),
                }
            }
            What::Working => format!("{name} went back to work"),
            What::Resting if !self.eggs.contains(&n) => format!("{name} rests"),
            What::Left => format!("{name} left"),
            _ => format!("{name} finished: to read"),
        })
    }

    /// The time the film is at.
    fn at(&self) -> i64 {
        let tick = f64::from(self.tick);
        let after = self.clock.partition_point(|(t, _)| *t < tick);
        let Some(&(t1, w1)) = self.clock.get(after) else {
            return self.reel.film.until;
        };
        let Some(&(t0, w0)) = after.checked_sub(1).and_then(|n| self.clock.get(n)) else {
            return w1;
        };
        let part = (tick - t0) / (t1 - t0).max(f64::EPSILON);
        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let gone = ((w1 - w0) as f64 * part) as i64;
        w0 + gone
    }

    fn local(&self) -> Option<NaiveDateTime> {
        let shift = self.reel.shifts.get(self.next).or(self.reel.shifts.last());
        let at = self.at() + i64::from(shift.copied().unwrap_or(0)) * 1_000;
        DateTime::from_timestamp_millis(at).map(|t| t.naive_utc())
    }

    /// `24 Dec 05:01`, on the clock of this machine.
    pub(super) fn time(&self) -> String {
        self.local()
            .map_or_else(String::new, |t| t.format("%-d %b %H:%M").to_string())
    }

    /// How light the sky is at that hour, in eighths.
    fn dawn(&self) -> u8 {
        let Some(at) = self.local() else {
            return 0;
        };
        let minutes = at.hour() * 60 + at.minute();
        let light = match minutes {
            0..300 | 1_290.. => 0,
            300..480 => (minutes - 300) * 8 / 180,
            480..1_110 => 8,
            _ => (1_290 - minutes) * 8 / 180,
        };
        u8::try_from(light).unwrap_or(8)
    }

    /// `━━━━●───────`: how much of it was played.
    pub(super) fn bar(&self) -> String {
        const WIDE: usize = 12;
        let at = usize::try_from(self.tick * 11 / LENGTH).unwrap_or(0);
        (0..WIDE)
            .map(|n| match n.cmp(&at) {
                std::cmp::Ordering::Less => '━',
                std::cmp::Ordering::Equal => '●',
                std::cmp::Ordering::Greater => '─',
            })
            .collect()
    }

    /// Whether the last tick was played.
    pub(super) fn is_over(&self) -> bool {
        self.tick >= LENGTH && !self.playing
    }
}

/// What people call the mission `key` now.
fn mission_name<'a>(called: &'a BTreeMap<String, String>, key: &'a str) -> &'a str {
    called.get(key).map_or(key, String::as_str)
}

/// What a bird shows from this moment on: `Some(None)` when it leaves.
#[allow(clippy::option_option)] // Nothing said is not the same as gone.
fn state_of(what: &What) -> Option<Option<State>> {
    Some(match what {
        What::Here => Some(State::Awake),
        What::Working => Some(State::Working),
        What::Waiting { .. } => Some(State::Waiting),
        What::Resting => Some(State::Resting),
        What::Failed => Some(State::Blocked),
        What::Left => None,
        _ => return None,
    })
}

/// The tick of each moment, and the time each tick stands for. A long quiet
/// time is cut short, whatever its length.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)] // Ticks and hours.
fn axis(film: &Film) -> (Vec<i32>, Vec<(f64, i64)>) {
    let mut times = vec![film.since];
    times.extend(film.moments.iter().map(|m| m.at.max(film.since)));
    times.push(film.until.max(times.last().copied().unwrap_or(0)));
    let gaps: Vec<f64> = times.windows(2).map(|w| (w[1] - w[0]) as f64).collect();
    // A failure or a call lasts long enough on screen to be read, however soon it
    // ended; together they take half of the film at most.
    let read = |what: &What| matches!(what, What::Failed | What::Waiting { .. });
    let calls = film.moments.iter().filter(|m| read(&m.what)).count();
    let hold = (f64::from(LENGTH) / 2. / calls.max(1) as f64).min(f64::from(READ + 1));
    let left = f64::from(LENGTH) - hold * calls as f64;
    let span: f64 = gaps.iter().sum();
    let most = span / PAUSE;
    let whole = gaps.iter().map(|g| g.min(most)).sum::<f64>().max(1.);
    let mut at = 0.;
    let mut clock = vec![(0., film.since)];
    for (n, (gap, time)) in gaps.iter().zip(&times[1..]).enumerate() {
        // The gap before a moment is the one after the moment before it.
        let before = n.checked_sub(1).and_then(|n| film.moments.get(n));
        if before.is_some_and(|m| read(&m.what)) {
            at += hold;
        }
        at += gap.min(most) / whole * left;
        clock.push((at, *time));
    }
    let ticks = clock[1..clock.len() - 1]
        .iter()
        .map(|(t, _)| (t.ceil() as i32).clamp(1, LENGTH))
        .collect();
    (ticks, clock)
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: i64 = 1_800_000_000_000;

    fn actor(id: &str, place: Place, mission: Option<&str>, at_first: Option<What>) -> Actor {
        Actor {
            session_id: id.to_owned(),
            name: id.to_owned(),
            place,
            parent: None,
            mission: mission.map(str::to_owned),
            at_first,
        }
    }

    fn moment(minutes: i64, id: &str, what: What) -> Moment {
        Moment {
            at: START + minutes * 60_000,
            session_id: id.to_owned(),
            what,
        }
    }

    fn words(text: &str) -> String {
        text.to_owned()
    }

    fn reel() -> Reel {
        let film = Film {
            since: START,
            until: START + 9 * HOUR,
            actors: vec![
                actor("chief", Place::Mission, Some("m"), Some(What::Resting)),
                actor("api", Place::Worker, Some("m"), None),
                actor("own", Place::Own, None, Some(What::Working)),
            ],
            moments: vec![
                moment(10, "api", What::Here),
                moment(11, "api", What::Working),
                moment(
                    20,
                    "api",
                    What::Commit {
                        words: words("feat: a"),
                    },
                ),
                moment(
                    30,
                    "api",
                    What::Waiting {
                        words: words("Which?"),
                    },
                ),
                moment(200, "api", What::Working),
                moment(210, "own", What::Resting),
                moment(
                    220,
                    "api",
                    What::Message {
                        id: words("m1"),
                        to: words("chief"),
                        words: words("Done."),
                    },
                ),
                moment(
                    230,
                    "api",
                    What::Merged {
                        words: words("merged"),
                    },
                ),
                moment(
                    300,
                    "chief",
                    What::Closed {
                        mission: words("m"),
                        words: words("Shipped."),
                    },
                ),
            ],
            days: 14,
        };
        Reel {
            film,
            shifts: vec![0; 10],
        }
    }

    fn player() -> Player {
        let finished = [words("own")].into_iter().collect();
        Player::new(reel(), &finished).expect("a film")
    }

    fn scene(flock: Flock) -> Option<Scene> {
        Scene::new(120, 40, flock)
    }

    fn ids(player: &mut Player) -> Vec<(String, State)> {
        let flock = player.flock();
        let chiefs = flock.missions.iter().filter_map(|m| m.coordinator.clone());
        let workers = flock.missions.iter().flat_map(|m| &m.workers);
        let all = chiefs.chain(workers.map(|w| w.member.clone()));
        let mut all: Vec<_> = all.map(|m| (m.id, m.state)).collect();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    }

    #[test]
    fn it_lasts_half_a_minute_whatever_the_time_and_tells_every_moment() {
        let mut player = player();
        let mut scene = scene(player.flock()).expect("a scene");
        let mut told = Vec::new();
        let mut clock = Vec::new();
        while player.playing {
            player.step(&mut scene);
            clock.push(player.at());
            if let Some(caption) = player.caption()
                && told.last() != Some(&caption)
            {
                told.push(caption);
            }
        }
        assert!(clock.is_sorted());
        // Then the last birds land: here a mission closed at the very end, once its eggs opened.
        assert!((300..=400).contains(&clock.len()), "{}", clock.len());
        assert_eq!(player.at(), START + 9 * HOUR);
        assert_eq!(
            told,
            [
                "api committed: feat: a",
                "api waited for you: Which?",
                "api went back to work",
                "own finished: to read",
                "api to chief: Done.",
                "api: its work was merged",
                "m was closed: Shipped.",
            ]
        );
        assert_eq!(ids(&mut player), [(words("own"), State::Finished)]);
        assert!(player.is_over());
    }

    #[test]
    fn nobody_is_left_in_the_air_at_the_end() {
        let mut reel = reel();
        let last = reel.film.until - 60_000;
        for (n, words) in ["One.", "Two.", "Three."].into_iter().enumerate() {
            reel.film.moments.push(Moment {
                at: last,
                session_id: "own".to_owned(),
                what: What::Message {
                    id: format!("late{n}"),
                    to: "chief".to_owned(),
                    words: words.to_owned(),
                },
            });
        }
        // The chief stays this time.
        reel.film.moments.remove(8);
        let mut player = Player::new(reel, &BTreeSet::new()).expect("a film");
        let mut scene = scene(player.flock()).expect("a scene");
        while player.playing {
            player.step(&mut scene);
        }
        assert!(!scene.in_the_air());
    }

    /// Each bubble of a film is on screen long enough to be read, and they are the ones that matter.
    #[test]
    fn a_bubble_of_the_film_can_be_read_and_the_others_only_fly() {
        let mut busy = reel();
        let lead = actor("lead", Place::Lead, None, Some(What::Resting));
        busy.film.actors.push(lead);
        busy.film.moments.pop();
        for n in 0..40i64 {
            let (from, to) = [("api", "chief"), ("chief", "api"), ("chief", "lead")]
                [usize::try_from(n % 3).expect("small")];
            let what = What::Message {
                id: format!("x{n}"),
                to: words(to),
                words: format!("{to} hears number {n}, with a few words more."),
            };
            busy.film.moments.push(moment(240 + n * 7, from, what));
        }
        busy.shifts = vec![0; busy.film.moments.len() + 1];
        for reel in [busy, reel(), crate::demo::night(START)] {
            // The last words of a mission go when its birds take off, once they are read.
            let farewell = |m: &Moment| match &m.what {
                What::Closed { words, .. } => Some(words.clone()),
                _ => None,
            };
            let farewells: Vec<String> = reel.film.moments.iter().filter_map(farewell).collect();
            let mut player = Player::new(reel, &BTreeSet::new()).expect("a film");
            let mut scene = scene(player.flock()).expect("a scene");
            let mut said: Vec<(String, i32)> = Vec::new();
            while player.playing {
                player.step(&mut scene);
                if let Some(now) = scene.said() {
                    match said.last_mut() {
                        Some((text, ticks)) if text == now.text => *ticks += 1,
                        _ => said.push((now.text.to_owned(), 1)),
                    }
                }
            }
            assert_ne!(said, []);
            for (text, ticks) in said {
                let least = if farewells.contains(&text) {
                    (reading(&text) - 40).max(20)
                } else {
                    60
                };
                assert!(ticks >= least, "{ticks} ticks for {text}");
                assert!(!text.starts_with("api hears"), "{text}");
            }
        }
    }

    #[test]
    fn what_is_told_is_what_is_drawn_tick_by_tick() {
        for reel in [crate::demo::night(START), reel()] {
            let mut player = Player::new(reel, &BTreeSet::new()).expect("a film");
            let mut scene = scene(player.flock()).expect("a scene");
            let mut failed = 0;
            while player.playing {
                player.step(&mut scene);
                let Some(moment) = player.moment() else {
                    continue;
                };
                let Some(state) = state_of(&moment.what).flatten() else {
                    continue;
                };
                failed += i32::from(state == State::Blocked);
                let drawn = player.parts[&moment.session_id].state;
                assert!(
                    drawn == Some(state) || drawn == Some(State::Finished),
                    "tick {}: {:?}, drawn {drawn:?}",
                    player.tick,
                    player.caption()
                );
            }
            assert!(
                failed == 0 || failed >= READ,
                "{failed} ticks to read a failure"
            );
        }
    }

    #[test]
    fn a_quiet_night_does_not_eat_the_film() {
        let (ticks, _) = axis(&reel().film);
        // Two hours and fifty minutes of waiting, out of nine hours.
        assert!(ticks[4] - ticks[3] < 60 + READ, "{ticks:?}");
        assert!(ticks.is_sorted() && ticks[8] <= LENGTH);
    }

    #[test]
    fn it_goes_from_moment_to_moment_both_ways_and_holds() {
        let mut player = player();
        let scene = |flock, _: &Story| scene(flock);
        assert!(player.seek(true, scene).is_some());
        assert_eq!(player.caption().as_deref(), Some("api committed: feat: a"));
        player.seek(true, scene);
        assert!(!player.playing);
        let api = (words("api"), State::Waiting);
        assert!(ids(&mut player).contains(&api));
        player.seek(false, scene);
        assert!(ids(&mut player).contains(&(words("api"), State::Working)));
        assert!(player.seek(false, scene).is_none(), "nothing before");
        for _ in 0..5 {
            player.seek(true, scene);
        }
        assert_eq!(player.caption().as_deref(), Some("m was closed: Shipped."));
        assert_eq!(ids(&mut player).len(), 1);
        assert!(player.seek(true, scene).is_none(), "nothing after");
    }

    /// Who seeks wants to see that moment: the tree is already the one of then, both ways.
    #[test]
    fn a_jump_leads_to_the_tree_of_then_without_playing_it() {
        let mut player = player();
        let mut now = scene(player.flock()).expect("a scene");
        for forward in [true, false] {
            loop {
                let from = now.clone();
                let Some(there) = player.seek(forward, |flock, story| from.jump(flock, story))
                else {
                    break;
                };
                assert!(!there.is_playing(), "{:?}", player.caption());
                now = there;
            }
            let cut = now.shape().lines().any(|l| l.starts_with("cut "));
            assert_eq!(cut, forward, "the mission leaves its cut when it closes");
        }
    }

    /// A mission renamed while the film plays has its new name at once, whoever says it.
    #[test]
    fn a_mission_has_its_new_name_in_the_film() {
        let mut player = Player::new(reel(), &BTreeSet::new()).expect("a film");
        let before = player.flock();
        assert!(
            !player.call(str::to_owned),
            "it has the one it was opened with"
        );
        assert!(player.call(|key| key.replace('m', "harbor")));
        assert!(!player.call(|key| key.replace('m', "harbor")));
        let after = player.flock();
        let of = |flock: &Flock| -> Vec<(String, String)> {
            let all = flock.missions.iter();
            all.map(|m| (m.id.clone(), m.name.clone())).collect()
        };
        assert!(of(&before).contains(&("m".to_owned(), "m".to_owned())));
        assert!(of(&after).contains(&("m".to_owned(), "harbor".to_owned())));
        let last = player.reel.film.moments.len() - 1;
        player.told = Some((last, 0));
        let said = player.caption();
        assert_eq!(said.as_deref(), Some("harbor was closed: Shipped."));
        assert_eq!(player.name("chief"), "harbor");
        assert_eq!(player.name("api"), "api");
        // A second coordinator has that name too, on its bird as in words.
        let mut reel = reel();
        reel.film.actors.push(actor(
            "chief-2",
            Place::Mission,
            Some("m"),
            Some(What::Resting),
        ));
        let mut player = Player::new(reel, &BTreeSet::new()).expect("a film");
        player.call(|key| key.replace('m', "harbor"));
        let flock = player.flock();
        let mut birds = flock.missions.iter().flat_map(|m| {
            let workers = m.workers.iter().map(|w| &w.member);
            m.coordinator.iter().chain(workers)
        });
        let second = birds.find(|b| b.id == "chief-2").expect("a bird");
        assert_eq!(
            (&*second.name, player.name("chief-2")),
            ("harbor", "harbor")
        );
    }

    /// One goes back to before a mission began: it is not there, and it left no cut.
    #[test]
    fn a_mission_that_has_yet_to_begin_left_no_cut() {
        let mut reel = reel();
        reel.film.actors[0].at_first = None;
        // It is not closed in this film.
        reel.film.moments.pop();
        reel.film.moments.insert(0, moment(5, "chief", What::Here));
        let asks = What::Waiting {
            words: words("Now?"),
        };
        reel.film.moments.insert(0, moment(2, "own", asks));
        reel.shifts = vec![0; reel.film.moments.len() + 1];
        let mut player = Player::new(reel, &BTreeSet::new()).expect("a film");
        let mut now = scene(player.flock()).expect("a scene");
        let mut fewest = usize::MAX;
        for forward in [true, false] {
            loop {
                let from = now.clone();
                let there = player.seek(forward, |flock, story| from.jump(flock, story));
                let Some(there) = there else { break };
                now = there;
                fewest = fewest.min(ids(&mut player).len());
                assert!(!now.shape().contains("\ncut "), "{:?}", player.caption());
            }
        }
        assert_eq!(fewest, 1, "it went back to before the mission");
    }

    #[test]
    fn the_sky_follows_the_hour() {
        let mut player = player();
        // 1 800 000 000 is 08:00 in UTC.
        assert_eq!(player.time(), "15 Jan 08:00");
        assert_eq!(player.dawn(), 8);
        player.reel.shifts = vec![-6 * 3_600; 10];
        assert_eq!((player.time().as_str(), player.dawn()), ("15 Jan 02:00", 0));
    }

    #[test]
    fn nothing_that_happened_is_no_film() {
        let empty = Reel::default();
        assert!(Player::new(empty, &BTreeSet::new()).is_none());
    }

    #[test]
    fn the_lengths_go_up_and_down_from_where_it_is() {
        let (now, seen) = (START, Some(START - 3 * HOUR));
        let since = Since::LastHere;
        assert_eq!(since.start(now, seen), START - 3 * HOUR);
        assert_eq!(since.step(true, now, seen), Since::Hours(8));
        assert_eq!(since.step(false, now, seen), Since::Hours(1));
        assert_eq!(Since::Hours(168).step(true, now, seen), Since::Hours(168));
        assert_eq!(since.start(now, None), START - 24 * HOUR);
    }
}
