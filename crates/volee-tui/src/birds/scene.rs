//! What happens in the tree: who is where, who flies, who speaks. No pixel here: the painter reads
//! this, and tests run it without a terminal.
//!
//! Time is counted in ticks, ten a second. Nothing moves that is not told by [`Scene::update`],
//! [`Scene::message`] or [`Scene::publish`]; a working bird weaves because its agent works.

use std::collections::VecDeque;

use super::flock::{Flock, Member, State, chief, coat};
use super::layout::{Place, Plan, Seat, plan};
use super::look::{Eye, LAMP_FLYING, Look, Plumage, Pose, Rank, Size};
use super::paint::{Ink, hash, hue, mix, round};

type P = (f64, f64);

/// Ticks in a second.
pub const TICKS: u32 = 10;
/// The characters that tell most names apart.
const NAMES: usize = 11;
/// The most chicks beside one bird: more would only say "many".
const CHICKS: usize = 4;
/// How many letters fly at once: more would be a crowd nobody can follow.
const LETTERS: usize = 3;
/// How long a letter waits for its writer or its reader to be on a branch.
const PATIENCE: i32 = 300;
/// The egg cracks, then opens.
const CRACKS: i32 = 14;
const OPENS: i32 = 26;
/// The V is formed, goes, and is gone.
const FORMED: i32 = 24;
const GOES: i32 = 56;
const GONE: i32 = 106;

/// One bird.
#[derive(Debug, Clone)]
pub(crate) struct Bird {
    pub(crate) id: String,
    /// What is written under it.
    pub(crate) name: String,
    pub(crate) rank: Rank,
    pub(crate) state: State,
    pub(crate) coat: Ink,
    pub(crate) scarf: Option<Ink>,
    pub(crate) mission: Option<usize>,
    pub(crate) twigs: i32,
    /// Its feet. `None`: no room for it on its branch.
    pub(crate) home: Option<P>,
    /// The side of the trunk it is on.
    side: i32,
    /// Where it looks when nothing calls it.
    faces: i32,
    /// Its own rhythm, so that birds do not move as one.
    pub(crate) phase: i32,
    pub(crate) flight: Option<Flight>,
    pub(crate) bubble: Option<Bubble>,
    /// It turns to another bird until then.
    turned: Option<(i32, i32)>,
    /// It hops until then.
    cheers: i32,
    /// When its egg began to hatch.
    hatching: Option<i32>,
    /// It left the list while it was flying off: it goes with the V.
    gone: bool,
}

/// Words over a bird.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bubble {
    pub(crate) text: String,
    /// Said to the person: red.
    pub(crate) call: bool,
    until: i32,
}

/// A bird in the air.
#[derive(Debug, Clone)]
pub(crate) enum Flight {
    /// With an envelope, to another bird.
    Carry {
        from: P,
        to: P,
        t: i32,
        n: i32,
        reader: String,
        text: String,
    },
    /// Beside the reader, while it speaks.
    Hover { at: P, until: i32 },
    /// Back to its branch.
    Home { from: P, t: i32, n: i32 },
    /// In the V of its mission; the `rank`th, from the head.
    Formation { from: P, t: i32, rank: usize },
}

/// Where a bird is now, and how it is drawn there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Posture {
    pub(crate) at: P,
    pub(crate) look: Look,
    pub(crate) letter: bool,
}

/// A piece of confetti.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Paper {
    pub(crate) at: P,
    speed: P,
    pub(crate) ink: Ink,
    age: i32,
}

/// A mission is over: its birds leave in a V.
#[derive(Debug, Clone)]
struct Party {
    t: i32,
    birds: usize,
    words: String,
}

/// A message whose birds are not free yet.
#[derive(Debug, Clone)]
struct Letter {
    from: String,
    to: String,
    text: String,
    until: i32,
}

/// A way to go from a bird to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// To the branch above, or the lead.
    Up,
    /// To the branch below.
    Down,
    /// Along the branches.
    Left,
    /// Along the branches.
    Right,
}

/// The tree and everybody in it.
#[derive(Debug, Clone)]
pub struct Scene {
    /// How light the sky is, in eighths.
    pub(crate) light: u8,
    /// How many chicks a bird keeps beside it at most.
    chicks: usize,
    pub(crate) plan: Plan,
    pub(crate) birds: Vec<Bird>,
    pub(crate) now: i32,
    pub(crate) papers: Vec<Paper>,
    party: Option<Party>,
    letters: VecDeque<Letter>,
    flock: Flock,
    /// The bird the keys are on.
    pub(crate) selected: Option<String>,
}

impl Scene {
    /// The scene for a window. `None` when it is too small to draw a tree.
    pub fn new(cols: u16, rows: u16, flock: Flock) -> Option<Self> {
        let (plan, chicks) = roomy(cols, rows, &flock)?;
        let mut scene = Self {
            plan,
            light: 0,
            chicks,
            birds: Vec::new(),
            now: 0,
            papers: Vec::new(),
            party: None,
            letters: VecDeque::new(),
            flock,
            selected: None,
        };
        scene.settle();
        Some(scene)
    }

    /// The window changed: everybody finds a place again. False when it is now too small.
    pub fn resize(&mut self, cols: u16, rows: u16) -> bool {
        let Some((plan, chicks)) = roomy(cols, rows, &self.flock) else {
            return false;
        };
        (self.plan, self.chicks) = (plan, chicks);
        self.settle();
        true
    }

    /// The agents as they are now. A bird that stays keeps its place in the air and its rhythm.
    pub fn update(&mut self, flock: Flock) {
        if flock == self.flock {
            return;
        }
        if seats(&flock, usize::MAX) != seats(&self.flock, usize::MAX) {
            let (cols, rows) = (self.plan.w as u16, (self.plan.h / 2) as u16);
            if let Some((plan, chicks)) = roomy(cols, rows, &flock) {
                (self.plan, self.chicks) = (plan, chicks);
            }
        }
        self.flock = flock;
        self.settle();
    }

    /// How many agents have no place: the tree is full.
    pub fn unseated(&self) -> usize {
        let agents = self.birds.iter().filter(|b| b.rank != Rank::Chick);
        agents.filter(|b| b.home.is_none() && !b.gone).count()
    }

    /// How light the sky is, from 0, deep night, to 8. In steps: each one draws the sky anew.
    pub fn dawn(&mut self, light: u8) {
        self.light = light.min(8);
    }

    /// Whether a message sent now would leave at once.
    pub fn post_is_free(&self) -> bool {
        self.letters.is_empty()
    }

    /// Put the keys on a bird, or on none.
    pub fn select(&mut self, id: Option<&str>) {
        self.selected = id.map(str::to_owned);
    }

    /// Whether something moves that is not a bird at its work: more frames are worth it.
    pub fn is_lively(&self) -> bool {
        self.party.is_some()
            || !self.papers.is_empty()
            || !self.letters.is_empty()
            || self.birds.iter().any(|b| {
                let hatching = b
                    .hatching
                    .is_some_and(|since| self.now - since < OPENS + 40);
                b.flight.is_some() || b.state == State::Waiting || hatching
            })
    }

    /// Whether a bird or a letter is still on its way.
    pub fn in_the_air(&self) -> bool {
        self.party.is_some()
            || !self.letters.is_empty()
            || self.birds.iter().any(|b| b.flight.is_some())
    }

    /// Whether anything moves at all.
    pub fn is_still(&self) -> bool {
        !self.is_lively()
            && self
                .birds
                .iter()
                .all(|b| matches!(b.state, State::Awake | State::Published) && b.bubble.is_none())
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.birds.iter().position(|b| b.id == id)
    }

    /// Seat everybody again, keeping what each bird was doing.
    fn settle(&mut self) {
        let mut before = std::mem::take(&mut self.birds);
        let mut out = Vec::new();
        let flock = std::mem::take(&mut self.flock);
        let crown = self.plan.crown;
        let room = f64::from(self.plan.w - 16) / flock.leads.len().max(1) as f64;
        let spread = (16. * self.plan.sizes.lead.u()).min(room);
        let middle = (flock.leads.len() as f64 - 1.) / 2.;
        for (i, m) in flock.leads.iter().enumerate() {
            let x = crown.0 + (i as f64 - middle) * spread;
            let mut b = Bird::new(m, Rank::Lead, hue::MAUVE, Some((x, crown.1)), -1);
            b.faces = if i % 2 == 0 { -1 } else { 1 };
            out.push(b);
        }
        for (n, mission) in flock.missions.iter().enumerate() {
            let (branch, places) = self.plan.missions[n].clone();
            let side = self.plan.branches[branch].side as i32;
            let mut places = places.into_iter();
            let mut seat = |m: &Member, rank, ink, plan: &Plan| {
                let home = places
                    .next()
                    .and_then(|p: Place| p)
                    .map(|s| plan.on(branch, s));
                let mut b = Bird::new(m, rank, ink, home, side);
                b.mission = Some(n);
                b
            };
            let (coat_of_chief, scarf) = chief(mission.slot);
            if let Some(c) = &mission.coordinator {
                let mut b = seat(c, Rank::Coordinator, coat_of_chief, &self.plan);
                b.name = clean(&mission.name);
                b.scarf = Some(scarf);
                out.push(b);
                for (q, c) in mission.launched.iter().take(self.chicks).enumerate() {
                    let mut b = seat(c, Rank::Chick, coat_of_chief, &self.plan);
                    b.faces = if q % 2 == 0 { side } else { -side };
                    out.push(b);
                }
            }
            for w in &mission.workers {
                let ink = coat(mission.slot, w.slot);
                out.push(seat(&w.member, Rank::Worker, ink, &self.plan));
                for (q, c) in w.launched.iter().take(self.chicks).enumerate() {
                    let mut b = seat(c, Rank::Chick, ink, &self.plan);
                    b.faces = if q % 2 == 0 { side } else { -side };
                    out.push(b);
                }
            }
        }
        for b in &mut out {
            if let Some(i) = before.iter().position(|o| o.id == b.id) {
                b.keep(before.swap_remove(i), self.now);
            }
        }
        self.flock = flock;
        for mut b in before {
            if matches!(b.flight, Some(Flight::Formation { .. })) {
                b.gone = true;
                b.mission = None;
                out.push(b);
            }
        }
        self.birds = out;
    }

    /// A message: the bird flies to the other with an envelope, then a bubble shows `text`.
    ///
    /// It waits for both to be on their branch.
    pub fn message(&mut self, from: &str, to: &str, text: &str) {
        self.letters.push_back(Letter {
            from: from.to_owned(),
            to: to.to_owned(),
            text: clean(text),
            until: self.now + PATIENCE,
        });
    }

    /// The letters whose birds are both there leave.
    fn post(&mut self) {
        let flying =
            |b: &&Bird| matches!(b.flight, Some(Flight::Carry { .. } | Flight::Hover { .. }));
        let mut room = LETTERS.saturating_sub(self.birds.iter().filter(flying).count());
        for letter in std::mem::take(&mut self.letters) {
            let known = self.find(&letter.from).zip(self.find(&letter.to));
            let Some((a, b)) = known.filter(|(a, b)| a != b && letter.until > self.now) else {
                continue;
            };
            let (writer, reader) = (&self.birds[a], &self.birds[b]);
            if writer.home.is_none() || reader.home.is_none() {
                continue;
            }
            if room == 0 || writer.flight.is_some() || reader.flight.is_some() {
                self.letters.push_back(letter);
                continue;
            }
            room -= 1;
            self.send(a, b, letter);
        }
    }

    fn send(&mut self, a: usize, b: usize, letter: Letter) {
        let (writer, reader) = (&self.birds[a], &self.birds[b]);
        let (Some((ax, ay)), Some((bx, by))) = (writer.home, reader.home) else {
            return;
        };
        let s = if ax >= bx { 1. } else { -1. };
        let (ua, ub) = (self.size(writer.rank).u(), self.size(reader.rank).u());
        let near = (ax - bx).abs() < 13. * ub + 14. * ua;
        let (dx, dy) = if near {
            (9. * ub + 8. * ua, 11.)
        } else {
            (13. * ub + 10. * ua, 7.)
        };
        let edge = 12. * ua;
        let x = (bx + s * dx).clamp(edge, f64::from(self.plan.w) - edge);
        let y = (by - dy * ub).max(17. * ua);
        let n = trip((ax, ay), (x, y));
        self.birds[a].bubble = None;
        self.birds[a].flight = Some(Flight::Carry {
            from: (ax, ay),
            to: (x, y),
            t: 0,
            n,
            reader: letter.to,
            text: letter.text,
        });
    }

    /// Words over a bird, for `ticks`.
    pub fn say(&mut self, id: &str, text: &str, ticks: u32) {
        if let Some(i) = self.find(id) {
            let call = self.birds[i].state == State::Waiting;
            let until = if call {
                i32::MAX
            } else {
                self.now + ticks as i32
            };
            self.birds[i].bubble = Some(Bubble {
                text: clean(text),
                call,
                until,
            });
        }
    }

    /// The question or the permission a bird waits with; it stays until it is answered.
    pub fn call(&mut self, id: &str, text: &str) {
        let Some(i) = self.find(id) else {
            return;
        };
        let text = clean(text);
        let b = &mut self.birds[i];
        let same = b.bubble.as_ref().is_some_and(|w| w.call && w.text == text);
        if b.state == State::Waiting && !same {
            b.bubble = Some(Bubble {
                text,
                call: true,
                until: i32::MAX,
            });
        }
    }

    /// The bird the keys go to from another one. Chicks are not chosen: they have no terminal.
    pub fn toward(&self, from: &str, way: Way) -> Option<String> {
        let there = |b: &&Bird| b.rank != Rank::Chick && b.home.is_some() && !b.gone;
        let start = self.birds.iter().filter(there).find(|b| b.id == from);
        let Some((x, y)) = start.and_then(|b| b.home) else {
            return self.birds.iter().find(there).map(|b| b.id.clone());
        };
        let far = |b: &&Bird| {
            let (bx, by) = b.home?;
            let (dx, dy) = (bx - x, by - y);
            // Two branches are at least 8 steps apart, the wood of one bends by less.
            let (ahead, aside) = match way {
                Way::Up => (-dy - 7., dx.abs() * 0.4),
                Way::Down => (dy - 7., dx.abs() * 0.4),
                Way::Left => (-dx, dy.abs() * 4.),
                Way::Right => (dx, dy.abs() * 4.),
            };
            (ahead > 0.).then_some(ahead + aside)
        };
        self.birds
            .iter()
            .filter(there)
            .filter_map(|b| Some((far(&b)?, b)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, b)| b.id.clone())
    }

    /// A mission is over: its birds fly off in a V. Those the next updates no longer list never
    /// come back; the others do.
    pub fn leave(&mut self, mission: &str, words: &str) {
        let Some(m) = self.flock.missions.iter().position(|m| m.name == mission) else {
            return;
        };
        let mut birds: Vec<usize> = (0..self.birds.len())
            .filter(|&i| {
                let b = &self.birds[i];
                b.rank != Rank::Chick && b.home.is_some() && b.mission == Some(m)
            })
            .collect();
        birds.sort_by_key(|&i| self.birds[i].rank != Rank::Coordinator);
        if birds.is_empty() {
            return;
        }
        // Two missions that end together leave together.
        let first = self.party.as_ref().map_or(0, |p| p.birds);
        for (n, &i) in birds.iter().enumerate() {
            let rank = first + n;
            let b = &mut self.birds[i];
            b.bubble = None;
            b.flight = b.home.map(|from| Flight::Formation { from, t: 0, rank });
        }
        let party = self.party.get_or_insert_with(|| Party {
            t: 0,
            birds: 0,
            words: clean(words),
        });
        party.birds += birds.len();
        party.t = party.t.min(FORMED);
    }

    /// One tenth of a second.
    pub fn tick(&mut self) {
        self.now += 1;
        let now = self.now;
        self.post();
        let mut arrived = Vec::new();
        for (i, b) in self.birds.iter_mut().enumerate() {
            if b.bubble.as_ref().is_some_and(|w| w.until <= now) {
                b.bubble = None;
            }
            match &mut b.flight {
                Some(Flight::Carry { t, n, .. }) => {
                    *t += 1;
                    if t >= n {
                        arrived.push(i);
                    }
                }
                Some(Flight::Hover { at, until }) if *until <= now => {
                    let from = *at;
                    b.flight = b.home.map(|to| Flight::Home {
                        from,
                        t: 0,
                        n: trip(from, to),
                    });
                }
                Some(Flight::Home { t, n, .. }) => {
                    *t += 1;
                    if t >= n {
                        b.flight = None;
                    }
                }
                Some(Flight::Formation { t, .. }) => *t += 1,
                Some(Flight::Hover { .. }) | None => {}
            }
        }
        for i in arrived {
            self.deliver(i);
        }
        self.celebrate();
        self.papers.retain_mut(|p| {
            p.at.0 += p.speed.0;
            p.at.1 += p.speed.1;
            p.speed.1 += 0.28;
            p.age += 1;
            p.age < 16
        });
    }

    fn deliver(&mut self, i: usize) {
        let Some(Flight::Carry {
            to, reader, text, ..
        }) = self.birds[i].flight.take()
        else {
            return;
        };
        let until = self.now + 50;
        self.birds[i].flight = Some(Flight::Hover { at: to, until });
        self.birds[i].bubble = Some(Bubble {
            text,
            call: false,
            until: until - 2,
        });
        if let Some(r) = self.find(&reader).map(|r| &mut self.birds[r]) {
            let toward = if r.home.is_some_and(|(x, _)| x <= to.0) {
                1
            } else {
                -1
            };
            r.turned = Some((until, toward));
            r.cheers = until - 10;
            self.birds[i].turned = Some((until, -toward));
        } else {
            let toward = if to.0 < self.plan.crown.0 { 1 } else { -1 };
            self.birds[i].turned = Some((until, toward));
        }
    }

    /// The eggs that open and the V that goes.
    fn celebrate(&mut self) {
        let now = self.now;
        for i in 0..self.birds.len() {
            let b = &self.birds[i];
            if b.hatching.is_some_and(|since| now - since == OPENS)
                && let Some((x, y)) = self.nest(b)
            {
                let inks = [hue::YELLOW, hue::PINK, hue::TEAL, hue::PEACH, b.coat];
                for q in 0..7 {
                    let seed = i as i32 * 9 + q;
                    self.papers.push(Paper {
                        at: (x, y - 5.),
                        speed: ((hash(seed) - 0.5) * 2.6, -1.2 - hash(seed + 71) * 1.6),
                        ink: inks[q as usize % inks.len()],
                        age: 0,
                    });
                }
                self.birds[i].cheers = now + 40;
            }
        }
        let Some(mut party) = self.party.take() else {
            return;
        };
        party.t += 1;
        let t = party.t;
        if t == FORMED && !party.words.is_empty() {
            let head = |b: &&mut Bird| matches!(b.flight, Some(Flight::Formation { rank: 0, .. }));
            if let Some(b) = self.birds.iter_mut().find(head) {
                b.bubble = Some(Bubble {
                    text: party.words.clone(),
                    call: false,
                    until: now + GOES - FORMED,
                });
            }
        }
        if t < GONE {
            self.party = Some(party);
            return;
        }
        self.birds.retain(|b| !b.gone);
        for b in &mut self.birds {
            if let (Some(Flight::Formation { rank, .. }), Some(home)) = (&b.flight, b.home) {
                let rank = *rank as i32;
                let from = (-20. - f64::from(rank) * 5., home.1 - 14.);
                b.flight = Some(Flight::Home {
                    from,
                    t: -rank,
                    n: 24,
                });
            }
        }
    }

    pub(crate) fn size(&self, rank: Rank) -> Size {
        let s = &self.plan.sizes;
        match rank {
            Rank::Lead => s.lead,
            Rank::Coordinator => s.coordinator,
            Rank::Worker => s.worker,
            Rank::Chick => s.chick,
        }
    }

    /// The middle of the nest of a worker, on the wood.
    pub(crate) fn nest(&self, b: &Bird) -> Option<P> {
        let (home, mission) = (b.home?, b.mission?);
        if b.rank != Rank::Worker {
            return None;
        }
        let branch = &self.plan.branches[self.plan.missions[mission].0];
        // With no room beside the bird, the nest is under it; an egg pushes them apart.
        let away = if self.plan.nest > 0. {
            self.plan.nest
        } else if b.has_egg() {
            if self.plan.sizes.worker.0 < 50 {
                2.
            } else {
                4.
            }
        } else {
            0.
        };
        let x = home.0 + away * branch.side;
        Some((x, branch.top((x - self.plan.crown.0).abs(), 1.)))
    }

    /// Where a bird is and how it stands. `None`: it is out of the picture.
    pub(crate) fn posture(&self, b: &Bird, plumage: Plumage) -> Option<Posture> {
        let home = b.home?;
        let look = self.look(b, plumage);
        let Some(flight) = &b.flight else {
            return Some(Posture {
                at: self.perched(b, home, &look),
                look,
                letter: false,
            });
        };
        let u = look.size.u();
        let mut look = Look {
            coat: b.coat,
            pose: [
                Pose::Up,
                Pose::Up,
                Pose::Mid,
                Pose::Down,
                Pose::Down,
                Pose::Mid,
            ][(self.now + b.phase).rem_euclid(6) as usize],
            eye: Eye::Open,
            lamp: LAMP_FLYING,
            beat: (self.now >> 1) % 2,
            air: true,
            twig: false,
            ruffled: false,
            ..look
        };
        let mut letter = false;
        let at = match *flight {
            Flight::Carry { from, to, t, n, .. } => {
                letter = true;
                look.dir = if to.0 >= from.0 { 1 } else { -1 };
                arc(from, to, t, n)
            }
            Flight::Hover { at, .. } => {
                look.eye = Eye::Happy;
                look.dir = b.turned.map_or(look.dir, |(_, d)| d);
                (at.0, at.1 + round((f64::from(self.now) * 0.5).sin()))
            }
            Flight::Home { from, t, n } => {
                look.dir = if home.0 >= from.0 { 1 } else { -1 };
                arc(from, home, t, n)
            }
            // The V left with its party: who has not come back is gone.
            Flight::Formation { .. } if self.party.is_none() => return None,
            Flight::Formation { from, t, rank } => {
                look.eye = Eye::Happy;
                look.dir = 1;
                let t = t - (rank.div_ceil(2) as f64 * 1.6) as i32;
                if t < 0 {
                    return Some(Posture {
                        at: from,
                        look: self.look(b, plumage),
                        letter,
                    });
                }
                let to = self.in_the_v(rank);
                let k = ease(f64::from(t) / 26.);
                (
                    lerp(from.0, to.0, k),
                    lerp(from.1, to.1, k) - (k * std::f64::consts::PI).sin() * 6.,
                )
            }
        };
        if at.0 > f64::from(self.plan.w) + 30. {
            return None;
        }
        let ceiling = if matches!(flight, Flight::Hover { .. } | Flight::Carry { .. }) {
            15.
        } else {
            9.
        };
        Some(Posture {
            at: (at.0, at.1.max(ceiling * u)),
            look,
            letter,
        })
    }

    /// The place of the `rank`th bird of the V, in the sky on the right of the lead, where nobody
    /// sits. It holds a moment, then goes faster and faster.
    fn in_the_v(&self, rank: usize) -> P {
        let (t, birds) = self.party.as_ref().map_or((0, 1), |p| (p.t, p.birds));
        let u = self.plan.sizes.worker.u();
        let w = f64::from(self.plan.w);
        let branches = self.plan.branches.iter().map(|b| b.y);
        let floor = branches.fold(self.plan.crown.1 + 10., f64::min) - 14. * u;
        let rows = (birds / 2).max(1) as f64;
        let gone = f64::from(t - GOES).max(0.);
        let head = w - 13. * u + gone.powf(1.6) * w / 420.;
        let start = self.plan.crown.0 + 16. * self.plan.sizes.lead.u();
        // A long V would leave the sky: its arms close up.
        let step = (15. * u + 1.).min((w - 13. * u - start).max(rows) / rows);
        let top = 18. * u;
        let open = (7. * u + 0.4).min((floor - top).max(rows) / (2. * rows));
        let row = rank.div_ceil(2) as f64;
        let side = if rank % 2 == 1 { -1. } else { 1. };
        (
            head - row * step,
            top + rows * open + side * row * open - gone * 0.1,
        )
    }

    /// The feet of a perched bird: in its nest it stands higher, with the hops of its state.
    fn perched(&self, b: &Bird, home: P, look: &Look) -> P {
        let mut y = home.1 + f64::from(self.hop(b));
        let mut x = home.0;
        if self.plan.nest == 0. && b.rank == Rank::Worker {
            if b.has_egg() {
                x -= f64::from(b.side) * if look.size.0 < 50 { 2. } else { 4. };
            } else if look.size.0 < 50 {
                // The smallest drawings are made character by character: on whole rows only.
                y = ((y - 1.) / 2.).floor() * 2.;
            } else {
                let deep = if b.twigs > 4 { 2. } else { 1. };
                y -= deep + if look.size.tiny() { 0. } else { 1. };
            }
        }
        (x, y)
    }

    fn hop(&self, b: &Bird) -> i32 {
        let beat = (self.now + b.phase).rem_euclid(40);
        if b.cheers > self.now && b.state != State::Waiting {
            return if self.now % 6 < 2 { -1 } else { 0 };
        }
        if b.state == State::Finished && (beat == 3 || beat == 4) {
            -2
        } else {
            0
        }
    }

    /// How a perched bird shows its state: the posture first, then the light, then the colour.
    pub(crate) fn look(&self, b: &Bird, plumage: Plumage) -> Look {
        let now = self.now;
        let beat = (now + b.phase).rem_euclid(40);
        let blink = (now + b.phase * 3).rem_euclid(47) < 2;
        let swallow = plumage == Plumage::Swallow && b.rank != Rank::Chick;
        let mut o = Look {
            size: self.size(b.rank),
            coat: b.coat,
            pose: Pose::Sit,
            eye: if blink { Eye::Closed } else { Eye::Open },
            lamp: b.state.lamp(),
            rank: b.rank,
            scarf: b.scarf,
            dir: b
                .turned
                .filter(|(until, _)| *until > now)
                .map_or(b.faces, |(_, d)| d),
            beat: 0,
            air: false,
            twig: false,
            ruffled: false,
        };
        match b.state {
            State::Awake | State::Published => {}
            State::Working => {
                o.beat = (now >> 1) % 4;
                o.twig = beat < 18;
                let down = (14..18).contains(&beat) || (22..25).contains(&beat);
                o.pose = if down {
                    Pose::Peck
                } else if swallow {
                    // Never upright: a working swallow leans over its nest.
                    Pose::Reach
                } else {
                    Pose::Sit
                };
            }
            State::Resting => {
                o.pose = Pose::Sleep;
                o.eye = Eye::Closed;
                if swallow {
                    o.coat = mix(b.coat, 0x565a92, 0.5);
                }
            }
            State::Waiting => {
                o.pose = if (now >> 1) % 2 == 1 {
                    Pose::Up
                } else {
                    Pose::Down
                };
                o.eye = Eye::Wide;
                o.coat = hue::RED;
            }
            State::Finished => {
                if beat < 26 {
                    o.eye = Eye::Happy;
                }
                if swallow {
                    o.pose = Pose::Proud;
                }
            }
            State::Blocked => {
                o.ruffled = true;
                o.beat = (now >> 2) % 3;
                o.eye = Eye::Cross;
                if swallow {
                    o.pose = Pose::Low;
                    o.coat = mix(b.coat, 0x7f8198, 0.6);
                }
            }
        }
        if b.rank == Rank::Chick && b.state != State::Resting {
            o.beat = ((now + b.phase) >> 2) % 4;
        }
        if b.rank == Rank::Coordinator && o.beat == 0 {
            o.beat = i32::from((now + b.phase).rem_euclid(30) < 4);
        }
        if b.cheers > now && b.state != State::Waiting {
            o.eye = Eye::Happy;
        }
        if plumage != Plumage::Swallow && o.pose == Pose::Reach {
            o.pose = Pose::Sit;
        }
        o
    }
}

/// What is in a nest beside its twigs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Brood {
    Nothing,
    Egg {
        cracked: bool,
    },
    /// Open for this many ticks.
    Hatched(i32),
}

impl Bird {
    fn new(m: &Member, rank: Rank, coat: Ink, home: Option<P>, side: i32) -> Self {
        let seed =
            m.id.bytes()
                .fold(7i32, |n, c| n.wrapping_mul(31).wrapping_add(i32::from(c)));
        Self {
            id: m.id.clone(),
            name: clean(&m.name),
            rank,
            state: m.state,
            coat,
            scarf: None,
            mission: None,
            twigs: i32::try_from(m.commits).unwrap_or(i32::MAX),
            home,
            side,
            faces: side,
            phase: (hash(seed) * 40.) as i32,
            flight: None,
            bubble: None,
            turned: None,
            cheers: 0,
            // Merged before this screen looked: it hatched long ago.
            hatching: (m.state == State::Published).then_some(-1_000),
            gone: false,
        }
    }

    /// Whether something in the nest pushes it aside.
    fn has_egg(&self) -> bool {
        matches!(self.state, State::Finished | State::Published)
    }

    /// What its nest holds, `now`.
    pub(crate) fn brood(&self, now: i32) -> Brood {
        match (self.state, self.hatching) {
            (State::Published, Some(since)) => match now - since {
                age if age >= OPENS => Brood::Hatched(age - OPENS),
                age => Brood::Egg {
                    cracked: age >= CRACKS,
                },
            },
            (State::Finished, _) => Brood::Egg { cracked: false },
            _ => Brood::Nothing,
        }
    }

    /// Take from the same bird, a moment before, what it was doing.
    fn keep(&mut self, old: Self, now: i32) {
        self.flight = old.flight;
        self.turned = old.turned;
        self.cheers = old.cheers;
        if self.state == State::Published {
            // Its commits are in the base now: it still made this nest.
            self.twigs = self.twigs.max(old.twigs);
            self.hatching = if old.state == State::Published {
                old.hatching
            } else {
                Some(now)
            };
        }
        // A question goes away with its answer.
        let answered = old.state == State::Waiting && self.state != State::Waiting;
        self.bubble = old.bubble.filter(|_| !answered);
        if answered {
            self.cheers = now + 30;
        }
    }
}

/// The tree for a flock, and how many chicks each bird keeps beside it: an agent comes before what
/// it launched. As many as leave a place to every agent, and to its name if it can be.
fn roomy(cols: u16, rows: u16, flock: &Flock) -> Option<(Plan, usize)> {
    let mut whole = None;
    for chicks in (0..=CHICKS).rev() {
        let seats = seats(flock, chicks);
        let plan = plan(cols, rows, &seats)?;
        let all = plan
            .missions
            .iter()
            .flat_map(|(_, s)| s)
            .all(Option::is_some);
        if all && plan.name_width >= NAMES {
            return Some((plan, chicks));
        }
        if whole.is_none() && (all || chicks == 0) {
            whole = Some((plan, chicks));
        }
    }
    whole
}

/// The seats of each branch, in the order the birds are made.
fn seats(flock: &Flock, chicks: usize) -> Vec<Vec<Seat>> {
    flock
        .missions
        .iter()
        .map(|m| {
            let mut out: Vec<Seat> = m.coordinator.iter().map(|_| Seat::Coordinator).collect();
            if m.coordinator.is_some() {
                out.extend(m.launched.iter().take(chicks).map(|_| Seat::Chick));
            }
            for w in &m.workers {
                out.push(Seat::Worker);
                out.extend(w.launched.iter().take(chicks).map(|_| Seat::Chick));
            }
            out
        })
        .collect()
}

/// `text` on one line, with nothing a terminal would obey: it was written by an agent.
fn clean(text: &str) -> String {
    let plain = |c: char| if c.is_control() { ' ' } else { c };
    let text: String = text.chars().map(plain).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How long a flight lasts.
fn trip(a: P, b: P) -> i32 {
    round(8. + (a.0 - b.0).hypot(a.1 - b.1) * 0.22) as i32
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    if t < 0.5 {
        2. * t * t
    } else {
        1. - (2. - 2. * t).powi(2) / 2.
    }
}

/// A point of a flight: it rises, then comes down.
fn arc(from: P, to: P, t: i32, n: i32) -> P {
    let k = ease(f64::from(t) / f64::from(n.max(1)));
    let high = ((to.0 - from.0).abs() * 0.22 + 3.).min(14.);
    (
        lerp(from.0, to.0, k),
        lerp(from.1, to.1, k) - (k * std::f64::consts::PI).sin() * high,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::birds::demo::{STORY, crowd, small_flock, story};

    fn scene() -> Scene {
        Scene::new(190, 50, small_flock()).expect("a tree")
    }

    fn bird<'a>(s: &'a Scene, id: &str) -> &'a Bird {
        s.birds.iter().find(|b| b.id == id).expect("a bird")
    }

    fn run(s: &mut Scene, ticks: i32) {
        for _ in 0..ticks {
            s.tick();
        }
    }

    #[test]
    fn a_message_is_carried_read_and_the_bird_comes_home() {
        let mut s = scene();
        let id = "basket/basket-api";
        s.message(id, "coord-basket", "Ready.");
        s.tick();
        let p = s.posture(bird(&s, id), Plumage::Swallow).expect("in sight");
        assert!(p.letter && p.look.air);
        assert!(
            bird(&s, id).bubble.is_none(),
            "nothing is said before it arrives"
        );
        run(&mut s, 40);
        assert_eq!(
            bird(&s, id).bubble.as_ref().map(|b| b.text.as_str()),
            Some("Ready.")
        );
        run(&mut s, 120);
        let b = bird(&s, id);
        assert!(b.flight.is_none() && b.bubble.is_none());
    }

    #[test]
    fn nobody_moves_when_nothing_happens() {
        let mut flock = small_flock();
        for m in &mut flock.missions {
            for w in &mut m.workers {
                w.member.state = State::Awake;
                w.launched.clear();
            }
        }
        let mut s = Scene::new(190, 50, flock).expect("a tree");
        run(&mut s, 200);
        assert!(s.is_still() && !s.is_lively());
    }

    #[test]
    fn an_update_in_the_middle_of_a_flight_does_not_stop_it() {
        let mut s = scene();
        s.message("search/index", "lead", "Done.");
        run(&mut s, 5);
        let mut flock = small_flock();
        flock.missions[0].workers.remove(0);
        s.update(flock);
        assert!(bird(&s, "search/index").flight.is_some());
        assert!(s.birds.iter().all(|b| b.id != "basket/basket-api"));
        run(&mut s, 200);
        assert!(bird(&s, "search/index").flight.is_none());
    }

    #[test]
    fn a_message_to_somebody_unknown_moves_nobody() {
        let mut s = scene();
        s.message("search/index", "nobody", "Hello?");
        s.message("search/index", "search/index", "Hello?");
        s.tick();
        assert!(s.birds.iter().all(|b| b.flight.is_none()));
    }

    #[test]
    fn a_question_stays_until_it_is_answered() {
        let mut s = scene();
        let id = "search/index";
        let mut flock = small_flock();
        flock.missions[1].workers[0].member.state = State::Waiting;
        s.update(flock);
        s.say(id, "Which one?", 0);
        run(&mut s, 1000);
        assert!(bird(&s, id).bubble.as_ref().expect("still asked").call);
        s.update(small_flock());
        assert!(bird(&s, id).bubble.is_none());
    }

    #[test]
    fn merged_work_hatches_once_and_stays_hatched() {
        let mut s = scene();
        let id = "basket/basket-tests";
        assert_eq!(bird(&s, id).brood(s.now), Brood::Egg { cracked: false });
        let mut flock = small_flock();
        flock.missions[0].workers[1].member.state = State::Published;
        s.update(flock.clone());
        assert_eq!(bird(&s, id).brood(s.now), Brood::Egg { cracked: false });
        run(&mut s, CRACKS);
        assert_eq!(bird(&s, id).brood(s.now), Brood::Egg { cracked: true });
        run(&mut s, 200);
        flock.missions[1].workers[0].member.commits += 1;
        s.update(flock.clone());
        assert!(matches!(bird(&s, id).brood(s.now), Brood::Hatched(n) if n > 100));
        // Merged before the screen opened: nothing hatches again.
        let late = Scene::new(190, 50, flock).expect("a tree");
        assert!(matches!(bird(&late, id).brood(0), Brood::Hatched(n) if n > 100));
    }

    #[test]
    fn a_closed_mission_flies_off_in_the_sky_even_once_it_left_the_list() {
        for (cols, rows) in [(80, 24), (100, 30), (190, 50)] {
            let mut s = Scene::new(cols, rows, small_flock()).expect("a tree");
            s.leave("basket", "Closed.");
            s.tick();
            let mut flock = small_flock();
            flock.missions.remove(0);
            s.update(flock);
            run(&mut s, 40);
            let sitting: Vec<P> = s
                .birds
                .iter()
                .filter(|b| b.flight.is_none())
                .filter_map(|b| b.home)
                .collect();
            let flying: Vec<P> = s
                .birds
                .iter()
                .filter(|b| b.flight.is_some())
                .filter_map(|b| s.posture(b, Plumage::Swallow))
                .map(|p| p.at)
                .collect();
            assert_eq!(flying.len(), 3);
            for (x, y) in flying {
                let near = |h: &&P| (h.0 - x).abs() < 6. && h.1 > y - 2. && h.1 - y < 6.;
                assert!(x > s.plan.crown.0, "{cols}x{rows}: over the lead");
                assert!(
                    sitting.iter().find(near).is_none(),
                    "{cols}x{rows}: over a bird"
                );
            }
            run(&mut s, 200);
            assert_eq!(s.birds.len(), 11);
            assert!(s.birds.iter().all(|b| b.flight.is_none()));
        }
    }

    #[test]
    fn a_mission_that_is_still_listed_comes_back() {
        let mut s = scene();
        s.leave("basket", "");
        run(&mut s, 200);
        assert_eq!(s.birds.len(), 14);
        assert!(s.birds.iter().all(|b| b.flight.is_none()));
    }

    #[test]
    fn letters_wait_for_their_birds_and_for_one_another() {
        let mut s = scene();
        s.message("basket/basket-api", "coord-basket", "One.");
        s.message("basket/basket-api", "coord-basket", "Two.");
        for id in [
            "search/index",
            "search/filters",
            "sign-in/sessions",
            "docs/guide",
        ] {
            s.message(id, "lead", "Done.");
        }
        let mut said = std::collections::BTreeSet::new();
        for _ in 0..PATIENCE {
            s.tick();
            let up = s.birds.iter().filter(|b| b.flight.is_some()).count();
            assert!(up <= LETTERS + 3, "{up} in the air");
            said.extend(
                s.birds
                    .iter()
                    .filter_map(|b| Some(b.bubble.as_ref()?.text.clone())),
            );
        }
        assert!(said.contains("One.") && said.contains("Two.") && said.contains("Done."));
    }

    #[test]
    fn a_reader_who_leaves_during_the_flight_does_not_stop_the_letter() {
        let mut s = scene();
        s.message("basket/basket-api", "basket/basket-tests", "Look.");
        run(&mut s, 3);
        let mut flock = small_flock();
        flock.missions[0].workers.remove(1);
        s.update(flock);
        assert!(s.resize(80, 24));
        run(&mut s, 200);
        assert!(bird(&s, "basket/basket-api").flight.is_none());
    }

    #[test]
    fn what_agents_write_cannot_drive_the_terminal() {
        let mut s = scene();
        s.say("search/index", "a\x1b[2Jb\n\tc", 10);
        let said = &bird(&s, "search/index").bubble.as_ref().expect("said").text;
        assert_eq!(said, "a [2Jb c");
    }

    #[test]
    fn the_whole_story_plays_at_every_size() {
        for (cols, rows) in [(80, 24), (100, 30), (190, 50)] {
            for start in [small_flock(), crowd()] {
                let mut flock = start;
                let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
                for t in 0..STORY * 2 {
                    story(&mut s, &mut flock, t % STORY);
                    s.tick();
                    for b in &s.birds {
                        let _ = s.posture(b, Plumage::Swallow);
                    }
                }
                assert!(s.birds.iter().all(|b| b.home.is_some()), "{cols}x{rows}");
            }
        }
    }
}
