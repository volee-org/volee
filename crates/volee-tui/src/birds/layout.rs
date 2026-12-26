//! Where everybody sits: a tree for any window, from 80x24 up, never wider than the window.
//!
//! It reads from the top: the leads on the trunk, each coordinator where the bough of its mission
//! is born, and lower, on a twig of its own, each of its workers. Who has nobody above sits on a
//! plain bough, under the missions.
//!
//! Lengths are in steps: one character wide, half a character high.

use super::look::Size;
use super::paint::round;

/// Who sits on a bough, from the trunk to the tip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seat {
    Coordinator,
    Worker,
    Chick,
}

/// Who shares a bough: a mission, or sessions with nobody above them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Group {
    pub(crate) seats: Vec<Seat>,
    /// It is a mission: its workers hang under its bough, coordinator there or not.
    pub(crate) led: bool,
    /// Which lead it answers to.
    pub(crate) lead: Option<usize>,
}

/// The size of each rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sizes {
    pub(crate) lead: Size,
    pub(crate) coordinator: Size,
    pub(crate) worker: Size,
    pub(crate) chick: Size,
}

/// A piece of wood somebody can sit on: a bough of the trunk, or what grows from one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bough {
    /// 1 to the right of the trunk, -1 to the left.
    pub(crate) side: f64,
    pub(crate) y: f64,
    /// Where its flat part starts and ends, from the trunk.
    pub(crate) from: f64,
    pub(crate) len: f64,
    /// How far from the trunk it has done climbing: nobody sits lower than its wood.
    pub(crate) climb: f64,
    /// Where it leaves the bough above it: how far from the trunk, and how high. `None` for a
    /// bough of the trunk.
    pub(crate) stem: Option<(f64, f64)>,
    /// How thick it is where it starts.
    pub(crate) wood: f64,
    /// Leaves grow behind it, this far under its wood.
    pub(crate) leaves: Option<f64>,
    /// The bough of the trunk it belongs to, then its level under it.
    pub(crate) level: (usize, usize),
}

impl Bough {
    /// The top of the wood, `s` steps from the trunk, on a grid of `k` pixels per step.
    pub(crate) fn top(&self, s: f64, k: f64) -> f64 {
        let wave = (s * 0.11 + self.y).sin() * 0.55;
        let y = if self.stem.is_some() {
            self.y + wave * 0.6
        } else {
            let bend = 7. * (1. - s / self.climb).max(0.).powi(2);
            self.y + bend - s / self.len * 2. + wave
        };
        round(k * y) / k
    }
}

/// What the scenery needs to know of the room there is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Scenery {
    /// Centre, radius, and the radius around it without stars.
    pub(crate) moon: (f64, f64, f64, f64),
    /// How far the leaves are above the bough, how wide and how high a clump is.
    pub(crate) leaves: (f64, f64, f64),
}

/// A place: a bough, and how far from the trunk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    pub(crate) bough: usize,
    pub(crate) s: f64,
}

/// A place, or nobody can see it.
pub(crate) type Place = Option<Spot>;

/// The tree for one window and one flock.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Plan {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) sizes: Sizes,
    /// Where the lead stands: the top of the trunk.
    pub(crate) crown: (f64, f64),
    pub(crate) boughs: Vec<Bough>,
    /// How far from a worker its nest is; 0: the bird sits in it.
    pub(crate) nest: f64,
    /// Names are this many steps under the wood.
    pub(crate) name: f64,
    /// From the trunk to a coordinator, and from a worker to the next.
    pub(crate) first: f64,
    pub(crate) step: f64,
    pub(crate) scenery: Scenery,
    /// For each group, the place of each of its seats.
    pub(crate) groups: Vec<Vec<Place>>,
    /// For each group, where its coordinator sits or would.
    pub(crate) heads: Vec<Place>,
}

impl Plan {
    /// The first of the two steps of the line of names of a bough.
    pub(crate) fn name_line(&self, b: &Bough) -> i32 {
        let y = (b.y + self.name) as i32;
        y + (y & 1)
    }

    /// The feet of who sits there.
    pub(crate) fn at(&self, spot: Spot) -> (f64, f64) {
        let b = &self.boughs[spot.bough];
        (self.crown.0 + b.side * spot.s, b.top(spot.s, 1.))
    }

    /// Whether everybody has a place.
    pub(crate) fn is_whole(&self) -> bool {
        self.groups.iter().flatten().all(Option::is_some)
    }
}

/// Everything that goes with one size of birds, tightest acceptable values.
struct Tier {
    lead: u16,
    coordinator: u16,
    worker: u16,
    chick: u16,
    nest: f64,
    /// From the trunk to the coordinator, to the first worker, between workers, to a chick.
    first: f64,
    gap: f64,
    step: f64,
    chick_step: f64,
    /// What a tip needs past the last bird.
    tip: f64,
    /// The feet of the lead, the first bough under them, the workers under their coordinator, one
    /// row of workers under another.
    crown: f64,
    under: f64,
    drop: f64,
    row: f64,
    name: f64,
    wood: f64,
    leaves: (f64, f64),
}

const TIERS: [Tier; 6] = [
    Tier {
        lead: 150,
        coordinator: 120,
        worker: 100,
        chick: 100,
        nest: 13.,
        first: 20.,
        gap: 23.,
        step: 28.,
        chick_step: 14.,
        tip: 22.,
        crown: 32.,
        under: 14.,
        drop: 12.,
        row: 30.,
        name: 6.,
        wood: 4.6,
        leaves: (1., 1.),
    },
    Tier {
        lead: 125,
        coordinator: 100,
        worker: 90,
        chick: 100,
        nest: 12.,
        first: 18.,
        gap: 20.,
        step: 25.,
        chick_step: 13.,
        tip: 21.,
        crown: 27.,
        under: 12.,
        drop: 11.,
        row: 27.,
        name: 6.,
        wood: 4.2,
        leaves: (1., 1.),
    },
    Tier {
        lead: 105,
        coordinator: 86,
        worker: 74,
        chick: 100,
        nest: 0.,
        first: 15.,
        gap: 16.,
        step: 17.,
        chick_step: 12.,
        tip: 9.,
        crown: 22.,
        under: 9.,
        drop: 8.,
        row: 22.,
        name: 5.,
        wood: 3.4,
        leaves: (0.8, 0.85),
    },
    Tier {
        lead: 88,
        coordinator: 74,
        worker: 68,
        chick: 60,
        nest: 0.,
        first: 13.,
        gap: 14.,
        step: 15.,
        chick_step: 9.,
        tip: 8.,
        crown: 19.,
        under: 8.,
        drop: 7.,
        row: 19.,
        name: 3.,
        wood: 3.4,
        leaves: (0.8, 0.9),
    },
    Tier {
        lead: 74,
        coordinator: 65,
        worker: 60,
        chick: 60,
        nest: 0.,
        first: 9.,
        gap: 11.,
        step: 12.,
        chick_step: 6.,
        tip: 7.,
        crown: 15.,
        under: 5.,
        drop: 6.,
        row: 16.,
        name: 2.,
        wood: 2.8,
        leaves: (0.8, 1.),
    },
    Tier {
        lead: 60,
        coordinator: 52,
        worker: 40,
        chick: 40,
        nest: 0.,
        first: 7.,
        gap: 7.,
        step: 7.,
        chick_step: 5.,
        tip: 4.,
        crown: 12.,
        under: 2.,
        drop: 4.,
        row: 12.,
        name: 2.,
        wood: 2.2,
        leaves: (0.8, 0.8),
    },
];

/// The line at the bottom of the screen.
const FOOTER: f64 = 2.;
/// The smallest window the tree is drawn in, in characters.
pub(crate) const SMALLEST: (u16, u16) = (80, 24);
/// The most rows of workers under one coordinator.
const ROWS: usize = 3;

/// One bough of the trunk, before it is drawn.
#[derive(Debug, Clone)]
struct Limb {
    /// The groups on it: one, until there is no bough left.
    members: Vec<usize>,
    /// How many rows its workers take.
    rows: usize,
}

/// The boughs on the left of the trunk, then on its right, from the top.
type Sides = [Vec<Limb>; 2];

/// Plan the tree for a window of `cols` by `rows` characters, under `leads` leads. `None` when it
/// is too small for any drawing: the caller shows a list.
pub(crate) fn plan(cols: u16, rows: u16, leads: usize, groups: &[Group]) -> Option<Plan> {
    if cols < SMALLEST.0 || rows < SMALLEST.1 {
        return None;
    }
    let (w, h) = (f64::from(cols), f64::from(rows) * 2.);
    let room = |t: &Tier| h - FOOTER - top(t, leads);
    for t in &TIERS {
        // Two leads are just over the first two coordinators: they need to be seen.
        let apart = if leads > 1 { round(t.crown * 0.3) } else { 0. };
        // Missions stay on the side of their lead, as long as it costs nobody its size.
        for own in [true, false] {
            for &trunk in trunks(leads, groups.len()) {
                let long = lengths(w, trunk);
                let Some(sides) = split(t, long, groups, own && leads == 2) else {
                    continue;
                };
                if sides
                    .iter()
                    .all(|side| depth(t, side, groups) + apart <= room(t))
                {
                    return Some(arrange(t, w, h, trunk, (leads, apart), &sides, groups));
                }
            }
        }
    }
    let t = &TIERS[TIERS.len() - 1];
    let sides = crowded(t, room(t), lengths(w, 0.5), groups);
    Some(arrange(t, w, h, 0.5, (leads, 0.), &sides, groups))
}

/// Where the trunk may stand, the best first. It moves aside to give a long bough its room.
fn trunks(leads: usize, groups: usize) -> &'static [f64] {
    match (leads, groups) {
        (2.., _) => &[0.5],
        // The only bough goes to the right.
        (_, 1) => &[0.3, 0.2],
        _ => &[0.5, 0.4, 0.6, 0.32, 0.68],
    }
}

/// How long the boughs of each side can be.
fn lengths(w: f64, trunk: f64) -> [f64; 2] {
    let x = round(w * trunk);
    [x - 1., w - x - 1.]
}

/// The feet of the lead, or the top of the trunk when there is none.
fn top(t: &Tier, leads: usize) -> f64 {
    if leads == 0 {
        round(t.crown * 0.3) * 2.
    } else {
        t.crown
    }
}

/// Where each group goes: the side with the most room left, missions first. `None` when a group is
/// too wide for this size.
fn split(t: &Tier, long: [f64; 2], groups: &[Group], own: bool) -> Option<Sides> {
    let mut sides: Sides = [Vec::new(), Vec::new()];
    let mut used = [0; 2];
    let missions = (0..groups.len()).filter(|&g| groups[g].led);
    let others = (0..groups.len()).filter(|&g| !groups[g].led);
    for g in missions.chain(others) {
        let free = if groups.len() == 1 {
            1
        } else {
            usize::from(used[1] < used[0])
        };
        let side = groups[g].lead.filter(|_| own).map_or(free, |l| l.min(1));
        let rows = (1..=ROWS).find(|&r| width(t, &[g], r, groups) <= long[side])?;
        used[side] += rows;
        let members = vec![g];
        sides[side].push(Limb { members, rows });
    }
    Some(sides)
}

/// The smallest size is still too big: every row that holds in the window is used, then missions
/// share boughs, and who has no place is counted.
fn crowded(t: &Tier, room: f64, long: [f64; 2], groups: &[Group]) -> Sides {
    let holds = |limbs: &[Limb]| {
        let sides = pack(limbs);
        let deep = |side: &Vec<Limb>| depth(t, side, groups) > room;
        (!sides.iter().any(deep)).then_some(sides)
    };
    let seats = |l: &Limb| {
        l.members
            .iter()
            .map(|&g| groups[g].seats.len())
            .sum::<usize>()
    };
    let share = |most: usize| {
        let mut limbs: Vec<Limb> = Vec::new();
        for g in 0..groups.len() {
            if limbs.len() < most {
                let members = vec![g];
                limbs.push(Limb { members, rows: 1 });
            } else if let Some(limb) = limbs.iter_mut().min_by_key(|l| seats(l)) {
                limb.members.push(g);
            }
        }
        limbs
    };
    let mut most = groups.len();
    // One bough on each side always holds.
    while most > 2 && holds(&share(most)).is_none() {
        most -= 1;
    }
    let mut limbs = share(most);
    let short = |l: &Limb| width(t, &l.members, l.rows, groups) - long[0].min(long[1]);
    loop {
        let mut longest: Vec<usize> = (0..limbs.len())
            .filter(|&n| limbs[n].members.len() == 1 && limbs[n].rows < ROWS)
            .filter(|&n| short(&limbs[n]) > 0.)
            .collect();
        longest.sort_by(|&a, &b| short(&limbs[b]).total_cmp(&short(&limbs[a])));
        let more = longest.into_iter().find(|&n| {
            let mut tried = limbs.clone();
            tried[n].rows += 1;
            holds(&tried).is_some()
        });
        match more {
            Some(n) => limbs[n].rows += 1,
            None => return pack(&limbs),
        }
    }
}

/// The boughs on both sides of the trunk, the deepest first: two rows would not hold where one is
/// left.
fn pack(limbs: &[Limb]) -> Sides {
    let mut limbs = limbs.to_vec();
    limbs.sort_by_key(|l| std::cmp::Reverse(l.rows));
    let mut sides: Sides = [Vec::new(), Vec::new()];
    let mut used = [0; 2];
    for limb in limbs {
        let side = usize::from(used[1] < used[0]);
        used[side] += limb.rows;
        sides[side].push(limb);
    }
    sides
}

/// Whether the first birds of a bough are lower than it, on twigs.
fn hangs(limb: &Limb, groups: &[Group]) -> bool {
    groups[limb.members[0]].led
}

/// The height each bough starts at under the first one, and what is under it all.
fn stack(limbs: &[Limb], groups: &[Group], drop: f64, row: f64) -> (Vec<f64>, f64) {
    let mut y = 0.;
    let mut out = Vec::new();
    let mut last = 0.;
    for (n, limb) in limbs.iter().enumerate() {
        // Who has nobody above starts at the trunk, so under the twigs of the bough above.
        let headless = !groups[limb.members[0]].seats.contains(&Seat::Coordinator);
        if n > 0 && headless && hangs(&limbs[n - 1], groups) {
            y += drop;
        }
        out.push(y);
        last = y + (limb.rows - 1) as f64 * row;
        if limb.members.iter().any(|&g| groups[g].led) {
            last += drop;
        }
        y += limb.rows as f64 * row;
    }
    (out, last)
}

/// What a side takes under the feet of the lead.
fn depth(t: &Tier, limbs: &[Limb], groups: &[Group]) -> f64 {
    t.under + stack(limbs, groups, t.drop, t.row).1 + t.name + 2.
}

/// A seat, once it has a place: its row, how far from the trunk.
type Tight = (usize, f64);

/// Where the birds of a bough sit when they are as close as this size allows.
fn tight(t: &Tier, members: &[usize], rows: usize, groups: &[Group]) -> Vec<Tight> {
    let seats = || members.iter().flat_map(|&g| &groups[g].seats);
    let workers = seats().filter(|s| **s == Seat::Worker).count();
    let each = workers.div_ceil(rows).max(1);
    let mut out = Vec::new();
    let mut s = t.first;
    let mut before: Option<Seat> = None;
    let (mut row, mut seated, mut start) = (0, 0, t.first);
    let headless = members
        .first()
        .is_some_and(|&g| groups[g].led && groups[g].seats.first() != Some(&Seat::Coordinator));
    for &seat in seats() {
        s += match (before, seat) {
            // The place of the coordinator that is not there stays empty.
            (None, _) => {
                if headless {
                    t.gap
                } else {
                    0.
                }
            }
            (Some(Seat::Coordinator), Seat::Worker) => t.gap,
            (_, Seat::Chick) => {
                t.chick_step
                    + if before == Some(Seat::Worker) {
                        t.nest
                    } else {
                        0.
                    }
            }
            _ => t.step,
        };
        if seat == Seat::Worker {
            if seated == 0 {
                start = s;
            } else if seated % each == 0 {
                (row, s) = (row + 1, start);
            }
            seated += 1;
        }
        before = Some(seat);
        out.push((row, s));
    }
    out
}

/// How far from the trunk a bough goes with its birds.
fn width(t: &Tier, members: &[usize], rows: usize, groups: &[Group]) -> f64 {
    let seats = members.iter().flat_map(|&g| &groups[g].seats);
    tight(t, members, rows, groups)
        .iter()
        .zip(seats)
        .map(|((_, s), &seat)| s + tip(t, seat))
        .fold(0., f64::max)
}

/// What a bird needs between itself and the end of its bough: a worker has its nest there.
fn tip(t: &Tier, seat: Seat) -> f64 {
    match seat {
        Seat::Chick => t.tip.min(9. * Size(t.chick).u()),
        Seat::Coordinator => t.tip.min(10. * Size(t.coordinator).u()),
        Seat::Worker => t.tip,
    }
}

/// What is left of the window goes to the sky, to the levels, then between the boughs.
struct Air {
    crown: f64,
    under: f64,
    drop: f64,
    row: f64,
}

fn air(t: &Tier, h: f64, (leads, apart): (usize, f64), sides: &Sides, groups: &[Group]) -> Air {
    let deepest = |drop, row| {
        let last = |side: &Vec<Limb>| stack(side, groups, drop, row).1;
        sides.iter().map(last).fold(0., f64::max)
    };
    let base = top(t, leads) + apart + t.under + t.name + 2.;
    let mut spare = (h - FOOTER - base - deepest(t.drop, t.row)).max(0.);
    let sky = (spare * 0.3).min(t.crown * 0.4).floor();
    spare -= sky;
    let grow = |spare: f64, most: f64, cost: &dyn Fn(f64) -> f64| {
        let mut more = 0.;
        while more + 1. <= most && cost(more + 1.) <= spare {
            more += 1.;
        }
        more
    };
    let still = deepest(t.drop, t.row);
    let drop = t.drop
        + grow(spare * 0.6, 9. * Size(t.worker).u(), &|d| {
            deepest(t.drop + d, t.row) - still
        });
    spare -= deepest(drop, t.row) - still;
    let still = deepest(drop, t.row);
    let row = t.row
        + grow(spare * 0.7, t.row * 0.35, &|r| {
            deepest(drop, t.row + r) - still
        });
    spare -= deepest(drop, row) - still;
    let under = (spare * 0.5).min(t.under * 0.7).floor();
    Air {
        crown: top(t, leads) + sky + ((spare - under) * 0.4).floor(),
        under: t.under + apart + under,
        drop,
        row,
    }
}

fn arrange(
    t: &Tier,
    w: f64,
    h: f64,
    trunk: f64,
    leads: (usize, f64),
    sides: &Sides,
    groups: &[Group],
) -> Plan {
    let air = air(t, h, leads, sides, groups);
    let long = lengths(w, trunk);
    let crown = (round(w * trunk), air.crown);
    let mut plan = Plan {
        w: w as i32,
        h: h as i32,
        sizes: Sizes {
            lead: Size(t.lead),
            coordinator: Size(t.coordinator),
            worker: Size(t.worker),
            chick: Size(t.chick),
        },
        crown,
        boughs: Vec::new(),
        nest: t.nest,
        name: t.name,
        first: t.first,
        step: t.step,
        scenery: Scenery {
            moon: moon(w, crown.1),
            leaves: (t.leaves.0, if w < 100. { 1.15 } else { 1. }, t.leaves.1),
        },
        groups: vec![Vec::new(); groups.len()],
        heads: vec![None; groups.len()],
    };
    let mut grove = Grove {
        t,
        air: &air,
        groups,
        limbs: 0,
    };
    for (n, limbs) in sides.iter().enumerate() {
        let side = if n == 0 { -1. } else { 1. };
        // The two sides of a tree are never level.
        let tilt = if side > 0. && t.worker >= 74 { 2. } else { 0. };
        let (tops, _) = stack(limbs, groups, air.drop, air.row);
        for (limb, y) in limbs.iter().zip(tops) {
            let y = crown.1 + air.under + y - tilt;
            grove.grow(&mut plan, limb, side, y, long[n]);
        }
    }
    plan
}

/// The boughs of a tree being planned.
struct Grove<'a> {
    t: &'a Tier,
    air: &'a Air,
    groups: &'a [Group],
    limbs: usize,
}

impl Grove<'_> {
    /// One bough of the trunk, its twigs, and who sits on them.
    fn grow(&mut self, plan: &mut Plan, limb: &Limb, side: f64, y: f64, long: f64) {
        let (t, groups) = (self.t, self.groups);
        let u = Size(t.worker).u();
        let level = self.limbs;
        self.limbs += 1;
        let need = width(t, &limb.members, limb.rows, groups);
        // Birds spread along the bough, but a mission stays a group.
        let stretch = ((long - t.first - t.tip) / (need - t.first - t.tip).max(1.)).clamp(1., 1.3);
        let spread = |s: f64| round(t.first + (s - t.first) * stretch);
        let seats: Vec<(usize, Seat)> = limb
            .members
            .iter()
            .flat_map(|&g| groups[g].seats.iter().map(move |&s| (g, s)))
            .collect();
        let tight = tight(t, &limb.members, limb.rows, groups);
        let end = tight.iter().map(|(_, s)| spread(*s)).fold(0., f64::max);
        let main = plan.boughs.len();
        let bough = Bough {
            side,
            y,
            from: 0.,
            len: long,
            climb: t.first.min(15.),
            stem: None,
            wood: t.wood,
            leaves: Some(0.),
            level: (level, 0),
        };
        plan.boughs.push(bough);
        // The bough each row of twigs grows from.
        let mut holders = vec![main];
        let hangs = |g: usize| groups[g].led;
        for row in 1..limb.rows {
            holders.push(plan.boughs.len());
            let y = y + self.air.row * row as f64;
            let led = hangs(limb.members[0]);
            plan.boughs.push(Bough {
                y,
                from: if led { t.first } else { 0. },
                len: end.min(long),
                stem: led.then_some((t.first * 0.6, y - self.air.row + 1.)),
                wood: t.wood * 0.8,
                level: (level, row),
                ..bough
            });
        }
        let mut twig = main;
        let mut reach = vec![0f64; limb.rows];
        let mut odd = 0;
        for (&(g, seat), (row, s)) in seats.iter().zip(tight) {
            let s = spread(s);
            let fits = s + tip(t, seat) <= long + 0.5;
            let holder = holders[row];
            if seat == Seat::Worker && hangs(g) && fits {
                let base = plan.boughs[holder];
                // One twig out of two is a little higher.
                let up = if self.air.drop >= 8. && odd % 2 == 1 {
                    2.
                } else {
                    0.
                };
                odd += 1;
                twig = plan.boughs.len();
                let from = s - 8. * u;
                let root = (from - 7. * u).max(t.first * 0.6);
                plan.boughs.push(Bough {
                    y: base.y + self.air.drop - up,
                    from,
                    len: s + t.nest + 9. * u,
                    stem: Some((root, base.top(root, 1.) + 1.)),
                    wood: (t.wood * 0.6).max(1.6),
                    leaves: None,
                    level: (level, row),
                    ..bough
                });
                reach[row] = reach[row].max(from);
            } else if seat != Seat::Chick {
                twig = holder;
            }
            let spot = Spot { bough: twig, s };
            if seat == Seat::Chick && fits {
                let b = &mut plan.boughs[twig];
                b.len = b.len.max(s + 6. * Size(t.chick).u());
            }
            if twig == holder {
                reach[row] = reach[row].max(s + tip(t, seat));
            }
            plan.groups[g].push(fits.then_some(spot));
            if seat == Seat::Coordinator {
                plan.heads[g] = fits.then_some(spot);
            }
        }
        for &g in &limb.members {
            if hangs(g) && groups[g].seats.first() != Some(&Seat::Coordinator) {
                plan.heads[g] = Some(Spot {
                    bough: main,
                    s: t.first,
                });
            }
        }
        self.trim(plan, limb, &holders, &reach, long);
    }

    /// The wood stops where nobody needs it.
    fn trim(&self, plan: &mut Plan, limb: &Limb, holders: &[usize], reach: &[f64], long: f64) {
        let t = self.t;
        let u = Size(t.worker).u();
        let hangs = |g: usize| self.groups[g].led;
        for (row, &b) in holders.iter().enumerate() {
            let hung = hangs(limb.members[0]);
            plan.boughs[b].len = (reach[row] + 5. * u).clamp(t.first + 8. * u, long);
            plan.boughs[b].leaves = Some(if hung { self.air.drop } else { 0. });
        }
    }
}

fn moon(w: f64, crown: f64) -> (f64, f64, f64, f64) {
    if w >= 150. && crown >= 22. {
        (27. * w / 190., 17., 8.6, 11.)
    } else {
        (8. * w / 80., 6., 3.9, 6.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mission(workers: usize, chicks: usize) -> Group {
        let mut seats = vec![Seat::Coordinator];
        for _ in 0..workers {
            seats.push(Seat::Worker);
            seats.extend(vec![Seat::Chick; chicks]);
        }
        Group {
            seats,
            led: true,
            lead: Some(0),
        }
    }

    fn flock(missions: usize, workers: usize, chicks: usize) -> Vec<Group> {
        vec![mission(workers, chicks); missions]
    }

    fn seated(p: &Plan) -> usize {
        p.groups.iter().flatten().flatten().count()
    }

    #[test]
    fn a_window_that_is_too_small_has_no_tree() {
        assert!(plan(79, 24, 1, &flock(1, 1, 0)).is_none());
        assert!(plan(80, 23, 1, &flock(1, 1, 0)).is_none());
        assert!(plan(80, 24, 1, &[]).is_some());
    }

    #[test]
    fn thirty_birds_all_sit_at_80x24() {
        let p = plan(80, 24, 1, &flock(6, 4, 0)).expect("a plan");
        assert_eq!(seated(&p), 30);
        assert!(p.is_whole());
    }

    #[test]
    fn a_dozen_birds_are_not_the_smallest_at_80x24() {
        let mut groups = flock(3, 2, 0);
        groups.push(mission(1, 2));
        let p = plan(80, 24, 1, &groups).expect("a plan");
        assert_eq!(p.sizes.worker, Size(60));
    }

    #[test]
    fn a_few_birds_are_as_big_as_they_can_be_in_a_large_window() {
        let p = plan(190, 50, 1, &flock(2, 2, 0)).expect("a plan");
        assert_eq!(p.sizes.worker, Size(100));
        let crowd = plan(190, 50, 1, &flock(6, 4, 0)).expect("a plan");
        assert!(crowd.sizes.worker < Size(100));
    }

    #[test]
    fn a_coordinator_is_above_each_of_its_workers_and_under_the_lead() {
        for (cols, rows) in [(80, 24), (120, 40), (190, 50)] {
            for (missions, workers) in [(1, 1), (1, 4), (3, 3), (5, 3), (6, 4), (1, 8)] {
                let groups = flock(missions, workers, 0);
                let p = plan(cols, rows, 1, &groups).expect("a plan");
                assert!(p.is_whole(), "{cols} {missions} {workers}");
                for places in &p.groups {
                    let feet: Vec<f64> = places.iter().flatten().map(|s| p.at(*s).1).collect();
                    assert!(feet[0] > p.crown.1, "{cols} {missions} {workers}");
                    for worker in &feet[1..] {
                        assert!(*worker >= feet[0] + 3., "{cols} {missions} {feet:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn each_of_two_leads_has_its_missions_on_its_side() {
        let mut groups = flock(4, 2, 0);
        groups[1].lead = Some(1);
        groups[3].lead = Some(1);
        let p = plan(120, 40, 2, &groups).expect("a plan");
        let side = |n: usize| p.boughs[p.groups[n][0].expect("a place").bough].side;
        assert_eq!([side(0), side(2)], [-1., -1.]);
        assert_eq!([side(1), side(3)], [1., 1.]);
    }

    #[test]
    fn everybody_stays_in_the_window_whatever_their_number() {
        for (cols, rows) in [(80, 24), (100, 30), (130, 40), (190, 50), (300, 80)] {
            for missions in 0..14 {
                for workers in 0..9 {
                    for chicks in 0..3 {
                        for leads in 0..3 {
                            let mut groups = flock(missions, workers, chicks);
                            if chicks == 1 {
                                groups.push(Group {
                                    seats: vec![Seat::Worker; workers],
                                    ..Group::default()
                                });
                            }
                            let p = plan(cols, rows, leads, &groups).expect("a plan");
                            for spot in p.groups.iter().flatten().flatten() {
                                let (x, y) = p.at(*spot);
                                assert!(x > 2. && x < f64::from(cols) - 2., "{cols} {x}");
                                assert!(y > 4. && y <= f64::from(rows) * 2. - 4., "{rows} {y}");
                                let name = p.name_line(&p.boughs[spot.bough]) / 2;
                                assert!(name < i32::from(rows) - 1, "a name on the bottom line");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn birds_of_a_bough_never_share_a_place() {
        let p = plan(80, 24, 1, &flock(9, 3, 1)).expect("a plan");
        let spots = p.groups.iter().flatten().flatten();
        let mut all: Vec<(usize, i32)> = spots.map(|s| (s.bough, s.s as i32)).collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n);
    }
}
