//! What happens in the tree: who is where, who flies, who speaks. No pixel here: the painter reads
//! this, and tests run it without a terminal.
//!
//! Time is counted in ticks, ten a second. Nothing moves that is not told by [`Scene::update`],
//! [`Scene::message`] or [`Scene::publish`]; a working bird weaves because its agent works.

use super::flock::{Flock, Member, State, chief, coat};
use super::layout::{Place, Plan, Seat, plan};
use super::look::{Eye, LAMP_FLYING, Look, Plumage, Pose, Rank, Size};
use super::paint::{Ink, WHITE, hash, hue, mix, round};

type P = (f64, f64);

/// Ticks in a second.
pub const TICKS: u32 = 10;
/// How long a whole question is shown over a bird that is not selected.
const ASKED: i32 = 100;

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
    pub(crate) hatched: Option<i32>,
    pub(crate) cracked: bool,
}

/// Words over a bird.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bubble {
    pub(crate) text: String,
    /// Said to the person: red.
    pub(crate) call: bool,
    /// A question said a while ago: only its mark stays, not to hide the others for ever.
    pub(crate) old: bool,
    since: i32,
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
        reader: usize,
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

/// A version is out: the eggs hatch, then the birds leave.
#[derive(Debug, Clone)]
struct Party {
    t: i32,
    birds: Vec<usize>,
    words: String,
    returns: bool,
}

/// The tree and everybody in it.
#[derive(Debug)]
pub struct Scene {
    pub(crate) plan: Plan,
    pub(crate) birds: Vec<Bird>,
    pub(crate) now: i32,
    pub(crate) papers: Vec<Paper>,
    party: Option<Party>,
    flock: Flock,
    /// The bird the keys are on.
    pub(crate) selected: Option<String>,
}

impl Scene {
    /// The scene for a window. `None` when it is too small to draw a tree.
    pub fn new(cols: u16, rows: u16, flock: Flock) -> Option<Self> {
        let plan = plan(cols, rows, &seats(&flock))?;
        let mut scene = Self {
            plan,
            birds: Vec::new(),
            now: 0,
            papers: Vec::new(),
            party: None,
            flock,
            selected: None,
        };
        scene.settle();
        Some(scene)
    }

    /// The window changed: everybody finds a place again. False when it is now too small.
    pub fn resize(&mut self, cols: u16, rows: u16) -> bool {
        let Some(plan) = plan(cols, rows, &seats(&self.flock)) else {
            return false;
        };
        self.plan = plan;
        self.settle();
        true
    }

    /// The agents as they are now. A bird that stays keeps its place in the air and its rhythm.
    pub fn update(&mut self, flock: Flock) {
        if flock == self.flock {
            return;
        }
        if seats(&flock) != seats(&self.flock) {
            let (cols, rows) = (self.plan.w as u16, (self.plan.h / 2) as u16);
            if let Some(plan) = plan(cols, rows, &seats(&flock)) {
                self.plan = plan;
            }
        }
        self.flock = flock;
        self.settle();
    }

    /// Put the keys on a bird, or on none.
    pub fn select(&mut self, id: Option<&str>) {
        self.selected = id.map(str::to_owned);
    }

    /// Whether something moves that is not a bird at its work: more frames are worth it.
    pub fn is_lively(&self) -> bool {
        self.party.is_some()
            || !self.papers.is_empty()
            || self
                .birds
                .iter()
                .any(|b| b.flight.is_some() || b.state == State::Waiting)
    }

    /// Whether anything moves at all.
    pub fn is_still(&self) -> bool {
        !self.is_lively()
            && self
                .birds
                .iter()
                .all(|b| b.state == State::Awake && b.bubble.is_none())
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.birds.iter().position(|b| b.id == id)
    }

    /// Seat everybody again, keeping what each bird was doing.
    fn settle(&mut self) {
        let mut before = std::mem::take(&mut self.birds);
        let mut out = Vec::new();
        let flock = std::mem::take(&mut self.flock);
        let (crown, spread) = (self.plan.crown, 16. * self.plan.sizes.lead.u());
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
            let (coat_of_chief, scarf) = chief(n);
            if let Some(c) = &mission.coordinator {
                let mut b = seat(c, Rank::Coordinator, coat_of_chief, &self.plan);
                b.name.clone_from(&mission.name);
                b.scarf = Some(scarf);
                out.push(b);
            }
            for (j, w) in mission.workers.iter().enumerate() {
                let ink = coat(n, j);
                out.push(seat(&w.member, Rank::Worker, ink, &self.plan));
                for (q, c) in w.launched.iter().enumerate() {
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
        // Who reads a letter is told by its place in the list, which has just changed.
        for b in &mut out {
            if let Some(Flight::Carry { reader, .. }) = &mut b.flight {
                *reader = usize::MAX;
            }
        }
        self.birds = out;
    }

    /// A message: the bird flies to the other with an envelope, then a bubble shows `text`.
    pub fn message(&mut self, from: &str, to: &str, text: &str) {
        let (Some(a), Some(b)) = (self.find(from), self.find(to)) else {
            return;
        };
        let (writer, reader) = (&self.birds[a], &self.birds[b]);
        let (Some((ax, ay)), Some((bx, by))) = (writer.home, reader.home) else {
            return;
        };
        if a == b || writer.flight.is_some() || reader.flight.is_some() {
            return;
        }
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
            reader: b,
            text: text.to_owned(),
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
                text: text.to_owned(),
                old: false,
                since: self.now,
                call,
                until,
            });
        }
    }

    /// A version is out: the eggs of a mission hatch and it flies off in a V. With no mission, it
    /// is everybody, behind the lead. They come back only when `returns`.
    pub fn publish(&mut self, mission: Option<usize>, words: &str, returns: bool) {
        let mut birds: Vec<usize> = (0..self.birds.len())
            .filter(|&i| {
                let b = &self.birds[i];
                b.rank != Rank::Chick
                    && b.home.is_some()
                    && b.flight.is_none()
                    && mission.is_none_or(|m| b.mission == Some(m))
            })
            .collect();
        birds.sort_by_key(|&i| match self.birds[i].rank {
            Rank::Lead => 0,
            Rank::Coordinator => 1,
            _ => 2,
        });
        if !birds.is_empty() {
            self.party = Some(Party {
                t: 0,
                birds,
                words: words.to_owned(),
                returns,
            });
        }
    }

    /// One tenth of a second.
    pub fn tick(&mut self) {
        self.now += 1;
        let now = self.now;
        let mut arrived = Vec::new();
        for (i, b) in self.birds.iter_mut().enumerate() {
            if let Some(w) = &mut b.bubble {
                w.old = w.call && now - w.since > ASKED;
                if w.until <= now {
                    b.bubble = None;
                }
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
            old: false,
            since: self.now,
            call: false,
            until: until - 2,
        });
        if let Some(r) = self.birds.get_mut(reader) {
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

    /// The steps of a publication: cracks, hatchlings, words, the V, the way back.
    fn celebrate(&mut self) {
        let Some(mut party) = self.party.take() else {
            return;
        };
        party.t += 1;
        let (t, now) = (party.t, self.now);
        for (n, &i) in party.birds.iter().enumerate() {
            let n = n as i32;
            let nest = self.birds.get(i).and_then(|b| self.nest(b));
            let Some(b) = self.birds.get_mut(i) else {
                continue;
            };
            if b.rank == Rank::Worker {
                b.cracked |= t == 14 + n % 4;
                if t == 26 + (n * 3) % 9 {
                    b.hatched = Some(now);
                    b.cheers = now + 200;
                    let (x, y) = nest.unwrap_or_default();
                    for q in 0..7 {
                        let speed = ((hash(n * 9 + q) - 0.5) * 2.6, -1.2 - hash(n + q * 7) * 1.6);
                        let inks = [hue::YELLOW, hue::PINK, hue::TEAL, hue::PEACH, b.coat];
                        let ink = inks[q as usize % inks.len()];
                        self.papers.push(Paper {
                            at: (x, y - 5.),
                            speed,
                            ink,
                            age: 0,
                        });
                    }
                }
            }
            if t == 36 && n == 0 {
                let text = party.words.clone();
                b.bubble = Some(Bubble {
                    text,
                    old: false,
                    since: now,
                    call: false,
                    until: now + 24,
                });
            }
            if t == 62 {
                b.bubble = None;
                b.flight = b.home.map(|from| Flight::Formation {
                    from,
                    t: 0,
                    rank: n as usize,
                });
            }
            if t == 168 {
                b.hatched = None;
                b.cracked = false;
                if party.returns {
                    let y = b.home.map_or(0., |h| h.1 - 14.);
                    let from = (-20. - f64::from(n) * 5., y);
                    b.flight = Some(Flight::Home { from, t: -n, n: 24 });
                }
            }
        }
        if t < 226 {
            self.party = Some(party);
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
        } else if b.state == State::Finished {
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

    /// The place of the `rank`th bird of the V, whose head goes faster and faster to the right.
    fn in_the_v(&self, rank: usize) -> P {
        let t = self.party.as_ref().map_or(0, |p| p.t - 62);
        let (w, h) = (f64::from(self.plan.w), f64::from(self.plan.h));
        let gone = f64::from(t - 46).max(0.);
        let head = (
            w * 0.7 + gone.powf(1.6) * w / 420.,
            h * 0.53 - gone * 0.2 * h / 100.,
        );
        let row = rank.div_ceil(2) as f64;
        let side = if rank % 2 == 1 { -1. } else { 1. };
        let u = self.plan.sizes.worker.u();
        let first = if rank == 0 {
            0.
        } else {
            7. * self.plan.sizes.lead.u()
        };
        // A long V would leave the window: its arms close up.
        let step = (15. * u + 1.).min(w * 0.62 / (self.birds.len() as f64 / 2.).max(1.));
        (
            head.0 - row * step - first,
            head.1 + side * row * (7. * u + 0.4) + 6. * u,
        )
    }

    /// The feet of a perched bird: in its nest it stands higher, with the hops of its state.
    fn perched(&self, b: &Bird, home: P, look: &Look) -> P {
        let mut y = home.1 + f64::from(self.hop(b));
        let mut x = home.0;
        if self.plan.nest == 0. && b.rank == Rank::Worker {
            if b.state == State::Finished {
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
            State::Awake => {}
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

    /// The hatchling of a bird whose egg opened.
    pub(crate) fn hatchling(&self, b: &Bird) -> Look {
        Look {
            size: Size(self.plan.sizes.chick.0.max(60)),
            coat: mix(b.coat, WHITE, 0.2),
            pose: Pose::Sit,
            eye: Eye::Open,
            lamp: State::Finished.lamp(),
            rank: Rank::Chick,
            scarf: None,
            dir: if (self.now >> 4) % 2 == 1 { 1 } else { -1 },
            beat: (self.now >> 1) % 4,
            air: false,
            twig: false,
            ruffled: false,
        }
    }
}

impl Bird {
    fn new(m: &Member, rank: Rank, coat: Ink, home: Option<P>, side: i32) -> Self {
        let seed =
            m.id.bytes()
                .fold(7i32, |n, c| n.wrapping_mul(31).wrapping_add(i32::from(c)));
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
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
            hatched: None,
            cracked: false,
        }
    }

    /// Take from the same bird, a moment before, what it was doing.
    fn keep(&mut self, old: Self, now: i32) {
        self.flight = old.flight;
        self.turned = old.turned;
        self.cheers = old.cheers;
        self.cracked = old.cracked;
        self.hatched = old.hatched;
        // A question goes away with its answer.
        let answered = old.state == State::Waiting && self.state != State::Waiting;
        self.bubble = old.bubble.filter(|_| !answered);
        if answered {
            self.cheers = now + 30;
        }
    }
}

/// The seats of each branch, in the order the birds are made.
fn seats(flock: &Flock) -> Vec<Vec<Seat>> {
    flock
        .missions
        .iter()
        .map(|m| {
            let mut out: Vec<Seat> = m.coordinator.iter().map(|_| Seat::Coordinator).collect();
            for w in &m.workers {
                out.push(Seat::Worker);
                out.extend(w.launched.iter().map(|_| Seat::Chick));
            }
            out
        })
        .collect()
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
        let said = bird(&s, id).bubble.clone().expect("still asked");
        assert!(said.call && said.old);
        s.update(small_flock());
        assert!(bird(&s, id).bubble.is_none());
    }

    #[test]
    fn a_published_mission_leaves_and_stays_away() {
        let mut s = scene();
        s.publish(Some(0), "Out.", false);
        run(&mut s, 30);
        assert!(bird(&s, "basket/basket-api").hatched.is_some());
        run(&mut s, 200);
        let gone = |id| s.posture(bird(&s, id), Plumage::Swallow).is_none();
        assert!(gone("basket/basket-api") && gone("coord-basket"));
        assert!(!gone("search/index") && !gone("lead"));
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
