//! Where every bough and every perch is, once and for all.

use std::collections::HashMap;

use super::super::paint::Ink;
use super::gauge::{Gauge, even};
use super::seek::{Placed, Team, keep, seek, stack};
use super::{Group, Who};

/// What a closed mission left on the trunk.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cut {
    pub(crate) y: f64,
    /// 1 on the right, -1 on the left.
    pub(crate) side: i32,
    /// 0 for the last one, pale with its rings; 1 brown; 2 and more, a knot.
    pub(crate) age: u32,
    /// The group that was there.
    pub(crate) of: String,
}

/// The moon, in steps: no bough grows over it when it can go elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Moon {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) r: f64,
}

/// Why the whole tree is drawn again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Why {
    /// No place left for who comes.
    Full,
    /// It was small, and a mission starts: there is room, everything grows.
    Grows,
    /// Teams were folded for want of room, and everybody fits again.
    Opens,
    /// The crown is not as wide: more leads, or fewer.
    Crown,
}

/// One thing that happens to the tree. They are played in order, each to its own layout.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Step {
    /// Boughs go back into the trunk, which keeps their cuts.
    Close { groups: Vec<String>, to: Layout },
    /// Some workers left: their twigs go, their boughs stay.
    Leave { ids: Vec<String>, to: Layout },
    /// A bough of leaves goes, to make room.
    Clear { to: Layout },
    /// Leaves grow where the trunk is bare.
    Dress { to: Layout },
    /// Boughs grow for new missions. `from_cut`: those that start from an old cut.
    Open {
        groups: Vec<String>,
        from_cut: Vec<String>,
        to: Layout,
    },
    /// Workers join a bough that is there. The tree may not change: they took an empty perch.
    Join { ids: Vec<String>, to: Layout },
    /// Everything moves at once: a [`super::Wave`] from the trunk.
    Again { why: Why, to: Layout },
}

impl Step {
    /// The tree once it is done.
    pub(crate) fn layout(&self) -> &Layout {
        match self {
            Self::Close { to, .. }
            | Self::Leave { to, .. }
            | Self::Clear { to }
            | Self::Dress { to }
            | Self::Open { to, .. }
            | Self::Join { to, .. }
            | Self::Again { to, .. } => to,
        }
    }

    fn layout_mut(&mut self) -> &mut Layout {
        match self {
            Self::Close { to, .. }
            | Self::Leave { to, .. }
            | Self::Clear { to }
            | Self::Dress { to }
            | Self::Open { to, .. }
            | Self::Join { to, .. }
            | Self::Again { to, .. } => to,
        }
    }

    /// Whether wood grows, rather than goes. Meaningless for [`Step::Again`].
    pub(crate) fn grows(&self) -> bool {
        matches!(
            self,
            Self::Open { .. } | Self::Join { .. } | Self::Dress { .. }
        )
    }

    /// Ticks from the first pixel that changes to the last.
    pub(crate) fn ticks(&self) -> u32 {
        match self {
            Self::Close { groups, .. } => {
                let n = groups.len() as u32;
                14 + stagger(n.saturating_sub(1), n)
            }
            Self::Leave { .. } => 13,
            Self::Clear { .. } => 10,
            Self::Dress { .. } => 9,
            Self::Open { .. } | Self::Join { .. } => 20,
            Self::Again { .. } => 16,
        }
    }

    /// Ticks for the wood alone, from the trunk to its tip.
    pub(crate) fn reach(&self) -> u32 {
        match self {
            Self::Close { .. } => 9,
            Self::Leave { .. } | Self::Join { .. } => 7,
            Self::Clear { .. } | Self::Dress { .. } | Self::Again { .. } => 6,
            Self::Open { .. } => 13,
        }
    }

    /// Ticks before a bough moves, by group: several do not move at once.
    pub(crate) fn delays(&self) -> HashMap<String, u32> {
        match self {
            Self::Close { groups, .. } => {
                let n = groups.len() as u32;
                let late = (0..n).map(|i| stagger(i, n));
                groups.iter().cloned().zip(late).collect()
            }
            Self::Open { groups, .. } => groups.iter().map(|g| (g.clone(), 4)).collect(),
            _ => HashMap::new(),
        }
    }
}

/// Ticks before the bough `i` of `n` goes: five after the one before, and less when they are many, so
/// that nobody waits long for the last one.
fn stagger(i: u32, n: u32) -> u32 {
    i * 15 / n.saturating_sub(1).max(3)
}

/// A perch, for one worker.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Perch {
    /// Who has it; nobody once it left.
    pub(super) id: Option<String>,
    pub(super) x: f64,
    pub(super) y: f64,
    /// The last of its row when it was drawn: the wood ends there.
    pub(super) last: bool,
    /// The only one of its row.
    pub(super) alone: bool,
    /// Added at the end of its row later.
    pub(super) added: bool,
}

/// A row of perches.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Row {
    pub(super) y: f64,
    /// It carries on the bough; the others fork from it.
    pub(super) central: bool,
    pub(super) perches: Vec<Perch>,
}

/// One bough. Distances are counted from the trunk, outwards.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Part {
    pub(super) id: String,
    /// 1 on the right, -1 on the left.
    pub(super) side: i32,
    /// Where the coordinator stands, where forks start, where the first worker stands.
    pub(super) yc: f64,
    pub(super) dc: f64,
    pub(super) fork: f64,
    pub(super) d1: f64,
    /// How much a row is spread, and the distance between two perches without it.
    pub(super) ease: f64,
    pub(super) pace: f64,
    /// There is room for a coordinator.
    pub(super) headed: bool,
    pub(super) ribbon: Option<Ink>,
    pub(super) rows: Vec<Row>,
}

impl Part {
    /// The perches somebody has.
    pub(super) fn taken(&self) -> impl Iterator<Item = &Perch> {
        self.rows
            .iter()
            .flat_map(|r| &r.perches)
            .filter(|q| q.id.is_some())
    }

    fn has(&self, id: &str) -> bool {
        self.taken().any(|q| q.id.as_deref() == Some(id))
    }
}

/// A bough of leaves, where the trunk is bare.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Leafy {
    pub(super) side: i32,
    pub(super) y: f64,
    pub(super) long: f64,
    pub(super) u: f64,
    /// What its bark is drawn from.
    pub(super) key: String,
}

/// The shape of the tree, frozen: it changes only by [`Layout::follow`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Layout {
    /// The window, in steps: `cols`, and twice `rows`.
    pub(crate) w: i32,
    pub(crate) h: i32,
    /// Every team is folded in the nest of its coordinator, for want of room.
    pub(crate) folded: bool,
    pub(crate) moon: Moon,
    /// The traces of closed missions, the oldest first.
    pub(crate) cuts: Vec<Cut>,
    pub(super) gauge: Gauge,
    pub(super) parts: Vec<Part>,
    pub(super) leafy: Vec<Leafy>,
}

/// The room something takes: two distances from the trunk, two heights, and whether it is the wood
/// at the start of a bough.
#[derive(Debug, Clone, Copy)]
struct Room {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
    base: bool,
}

impl Room {
    const fn new(x0: f64, x1: f64, y0: f64, y1: f64) -> Self {
        Self {
            x0,
            x1,
            y0,
            y1,
            base: false,
        }
    }

    fn meets(&self, o: &Self) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }
}

impl Leafy {
    fn room(&self) -> Room {
        Room::new(
            0.,
            self.long + 4.,
            self.y - 13. * self.u,
            self.y + 11. * self.u,
        )
    }
}

fn sf(side: i32) -> f64 {
    f64::from(side)
}

/// Groups with somebody in them.
fn boughs(who: &Who) -> impl Iterator<Item = &Group> {
    who.groups
        .iter()
        .filter(|g| g.coordinator.is_some() || !g.workers.is_empty())
}

fn team(index: usize, g: &Group, folded: bool) -> Team {
    Team {
        index,
        // Folded, every team takes the same room.
        workers: if folded { 0 } else { g.workers.len() },
        headed: g.coordinator.is_some(),
        folded,
    }
}

/// Which missions keep their side when everything is placed again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sides {
    /// All of them, or the teams fold.
    Firm,
    /// As many as can be without folding, whatever the size of the birds.
    Least,
    /// The same, when it is known that it cannot be all of them.
    Fewer,
}

/// Lower than any bough: the height of one that comes, before it is placed.
const BELOW: f64 = 1e6;
/// How many cuts the trunk keeps.
const CUTS: usize = 5;
/// The age at which the bark has closed over one.
pub(super) const OLDEST: u32 = 4;

impl Layout {
    /// A tree from nothing, for a window of `cols` by `rows` characters, the bottom line not
    /// counted. `before` is the tree there was, of any size: missions keep their side and the
    /// trunk its cuts. `None` when the window is too small for a tree.
    pub(crate) fn grow(cols: u16, rows: u16, who: &Who, before: Option<&Self>) -> Option<Self> {
        let (w, h) = (i32::from(cols), i32::from(rows) * 2);
        let mut l = Self::order(w, h, who, before, Sides::Least)?;
        if let Some(b) = before {
            let scale = f64::from(h) / f64::from(b.h);
            let cuts = b.cuts.iter().map(|c| Cut {
                y: c.y * scale,
                ..c.clone()
            });
            l.place_cuts(cuts.collect());
        }
        Some(l)
    }

    /// Every bough placed again, without a cut.
    fn order(w: i32, h: i32, who: &Who, before: Option<&Self>, sides: Sides) -> Option<Self> {
        let groups: Vec<&Group> = boughs(who).collect();
        let leads = who.leads.len() as u32;
        let (wf, hf) = (f64::from(w), f64::from(h));
        // Who changes side first when somebody has to: from the heavier side, the smallest bough.
        let mut there: Vec<&Part> = before.iter().flat_map(|b| &b.parts).collect();
        there.retain(|p| groups.iter().any(|g| g.id == p.id));
        let loosen = |folded: bool| -> Vec<&str> {
            let weigh = |p: &Part| {
                let g = groups.iter().find(|g| g.id == p.id && !folded);
                1 + g.map_or(0, |g| g.workers.len())
            };
            let mut loose = Vec::new();
            let mut left = there.clone();
            while !left.is_empty() {
                let of = |s: i32| -> usize {
                    left.iter().filter(|p| p.side == s).map(|p| weigh(p)).sum()
                };
                let side = if of(1) > of(-1) { 1 } else { -1 };
                let next = (0..left.len())
                    .filter(|&i| left[i].side == side)
                    .min_by_key(|&i| weigh(left[i]));
                loose.push(left.remove(next.unwrap_or(0)).id.as_str());
            }
            loose
        };
        let loose = [loosen(false), loosen(true)];
        let everybody = there.len();
        // The side a bough has on every screen, at its height when it was on that one. Whoever comes
        // goes under those of the side, the largest first.
        let shared = |i: usize| {
            let g = groups[i];
            let was = there.iter().find(|p| p.id == g.id);
            let side = g.side.or(was.map(|p| p.side))?;
            let at = was.filter(|p| p.side == side).map(|p| p.yc);
            Some((side, at.unwrap_or(BELOW - g.workers.len() as f64)))
        };
        // `moved`: how many change side; none: all are on the side they have on every screen.
        let look = |n: usize, folded: bool, moved: Option<usize>| {
            // Two boughs of a side are twelve steps apart at least: no need to try every size.
            if n as f64 > 2. * (hf / 12. + 1.) {
                return None;
            }
            let loose = &loose[usize::from(folded)];
            let teams: Vec<Team> = groups[..n]
                .iter()
                .enumerate()
                .map(|(i, g)| team(i, g, folded))
                .collect();
            let kept = |i: usize| {
                let Some(moved) = moved else {
                    return shared(i);
                };
                let p = there.iter().find(|p| p.id == groups[i].id)?;
                (!loose[..moved].contains(&&*p.id)).then_some((p.side, p.yc))
            };
            let found = seek(wf, hf, leads, &teams, kept);
            // Before anybody changes side, whoever comes tries every place.
            let first = moved.is_none() || moved == Some(0) && everybody > 0;
            if found.is_none() && first && !folded {
                return keep(wf, hf, leads, &teams, kept);
            }
            found
        };
        let all = groups.len();
        let least = |n: usize, folded: bool, from| {
            (from..=everybody).find_map(|m| look(n, folded, Some(m)))
        };
        // When it does not fit, the sides of this tree are its own: the other screens do not move.
        let told = groups.iter().any(|g| g.side.is_some());
        let as_told = || told.then(|| look(all, false, None)).flatten();
        let found = match sides {
            Sides::Firm => as_told().or_else(|| look(all, false, Some(0))),
            Sides::Least => as_told().or_else(|| least(all, false, 0)),
            Sides::Fewer => least(all, false, 1),
        };
        let folded = found.is_none();
        // Too many even folded: the first ones have a place, the others are counted.
        // Folded teams are all alike, so as many fit as when each may take either side.
        let found = found.or_else(|| {
            let n = (0..=all)
                .rev()
                .find(|&n| look(n, true, Some(everybody)).is_some())?;
            let as_told = told.then(|| look(n, true, None)).flatten();
            as_told.or_else(|| least(n, true, 0))
        })?;
        let mut l = Self {
            w,
            h,
            folded: folded && !groups.is_empty(),
            moon: Moon::default(),
            cuts: Vec::new(),
            gauge: found.gauge,
            parts: Vec::new(),
            leafy: Vec::new(),
        };
        for (side, s) in [(-1, &found.sides[0]), (1, &found.sides[1])] {
            for p in &s.out {
                let part = l.freeze(p, side, groups[p.team.index]);
                l.parts.push(part);
            }
        }
        l.dress(false);
        l.moon = match before {
            Some(b) if (b.w, b.h) == (w, h) && l.clear_of(b.moon.x, b.moon.r) > b.moon.r * 0.6 => {
                b.moon
            }
            _ => l.hang_moon(),
        };
        Some(l)
    }

    /// Half the window: what a side has.
    pub(super) fn trunk(&self) -> f64 {
        f64::from(self.w) / 2.
    }

    fn freeze(&self, p: &Placed, side: i32, group: &Group) -> Part {
        let g = &self.gauge;
        let (u, pace, rb) = (g.u, g.pace(), g.wood());
        let widest = p.rows.iter().map(|r| r.0).max().unwrap_or(0).max(1) as f64;
        let free = self.trunk() - (p.d1 + (widest - 1.) * pace + g.end + 5. * u + 2.);
        let ease = (free / (widest + 0.3) * 0.6).clamp(0., 11. * u);
        let yc = even(p.yc + 2. * rb) - 2. * rb - 0.6;
        let headed = p.team.headed || p.team.folded;
        let dc = p.dc + if headed { (ease * 0.4).min(4.) } else { 0. };
        let d1 = p.d1 + dc - p.dc;
        let mut central = 0;
        for (i, r) in p.rows.iter().enumerate() {
            if (r.1 - yc).abs() < (p.rows[central].1 - yc).abs() {
                central = i;
            }
        }
        let mut ids = group.workers.iter();
        let rows = p.rows.iter().enumerate().map(|(i, &(k, y))| Row {
            y,
            central: i == central,
            perches: ids
                .by_ref()
                .take(k)
                .enumerate()
                .map(|(j, id)| {
                    let up = if k > 1 {
                        [0., 2.6, 0.6, 3., 1.][j % 5] * u
                    } else {
                        0.
                    };
                    Perch {
                        id: Some(id.clone()),
                        x: d1 + ease * (j as f64 + 0.3) + j as f64 * pace,
                        y: even(y - up + g.name - 1.) - g.name,
                        last: j + 1 == k,
                        alone: k == 1,
                        added: false,
                    }
                })
                .collect(),
        });
        Part {
            id: group.id.clone(),
            side,
            yc,
            dc,
            fork: dc + if headed { g.front_c } else { 2. * g.uc },
            d1,
            ease,
            pace,
            headed,
            ribbon: group.ribbon,
            rows: rows.collect(),
        }
    }

    /// Where the bough leaves the trunk.
    pub(super) fn birth(&self, p: &Part) -> f64 {
        (p.yc + 7. * self.gauge.uc + 2.).min(f64::from(self.h) - 7.)
    }

    /// The room a bough and its birds take.
    fn rooms(&self, p: &Part) -> Vec<Room> {
        let g = &self.gauge;
        let (u, uc, rb) = (g.u, g.uc, g.wood());
        let mut b = Vec::with_capacity(4 + p.rows.len() * 4);
        b.push(Room {
            base: true,
            ..Room::new(0., p.dc, p.yc + rb, self.birth(p) + 5. * u)
        });
        if p.headed {
            b.push(Room::new(
                p.dc - g.back_c + 1.,
                p.dc + 9. * uc,
                p.yc - 17.5 * uc,
                p.yc + 2. * rb + 3.5,
            ));
        } else {
            // The name of the group, under the wood.
            b.push(Room::new(
                g.half,
                p.d1 - g.tail,
                p.yc - 1.,
                p.yc + 2. * rb + 3.5,
            ));
        }
        if self.folded {
            b.push(Room::new(
                p.dc,
                p.dc + g.end_c + 5. * uc,
                p.yc - 13. * uc,
                p.yc + 2. * rb + 1.,
            ));
        }
        for r in &p.rows {
            let mut first = None;
            for q in r.perches.iter().filter(|q| q.id.is_some()) {
                first.get_or_insert(q.x);
                let low = if q.alone {
                    g.name + 1.8
                } else {
                    g.drop + 2.5 * u
                };
                b.push(Room::new(
                    q.x - g.tail,
                    q.x + g.end + 2. * u,
                    q.y - g.tall,
                    q.y + low,
                ));
            }
            if let Some(x) = first {
                b.push(Room::new(p.fork, x, p.yc.min(r.y), p.yc.max(r.y) + g.drop));
            }
        }
        b
    }

    /// Whether this bough fits among the others, in the window, under the leads.
    fn fits(&self, p: &Part) -> bool {
        let g = &self.gauge;
        let (u, ul, trunk, crown) = (g.u, g.ul, self.trunk(), g.crown());
        let floor = f64::from(self.h) - 5.;
        if p.yc + if self.folded { 1. } else { 5.8 * u + 2. } > floor {
            return false;
        }
        for q in p.taken() {
            let low = if q.alone {
                (g.name - 2.2).max(0.)
            } else {
                g.drop + 3. * u - 1.5
            };
            if q.x + g.end + g.margin() > trunk - 0.5 || q.y < g.tall || q.y + low > floor {
                return false;
            }
        }
        if p.dc + 9. * g.uc > trunk || self.birth(p) < crown + 9. * ul {
            return false;
        }
        let rooms = self.rooms(p);
        // Folded boughs are packed closer than the room they take: a full redraw sets them this
        // far apart, less two steps for the lines of text, so the place of one that left is enough.
        let near = if self.folded { 1. } else { 0. };
        let bad = |b: &Room| {
            b.y0 < 0. && !b.base
                || b.x0 < g.wide() && b.y0 < crown + if b.base { 5. * ul - near } else { 3. }
        };
        let apart = if g.tiny { 10. } else { 19.5 * g.uc + 2.5 };
        !rooms.iter().any(bad)
            && !self
                .parts
                .iter()
                .filter(|q| q.id != p.id && q.side == p.side)
                .any(|q| {
                    if self.folded {
                        return (q.yc - p.yc).abs() < apart;
                    }
                    self.rooms(q)
                        .iter()
                        .any(|a| rooms.iter().any(|b| a.meets(b)))
                })
    }

    /// Whether a bough that was read back stays in the window.
    pub(super) fn is_inside(&self, p: &Part) -> bool {
        let (w, h) = (self.trunk(), f64::from(self.h));
        let on = |x: f64, y: f64| (0. ..=w).contains(&x) && (0. ..=h).contains(&y);
        on(p.dc, p.yc) && p.taken().all(|q| on(q.x, q.y))
    }

    /// How good a place is. A new mission likes to start from an old cut.
    fn worth(&self, p: &Part) -> f64 {
        let (h, y0) = (f64::from(self.h), self.birth(p));
        let mut births: Vec<(f64, i32)> =
            self.parts.iter().map(|q| (self.birth(q), q.side)).collect();
        births.sort_by(|a, b| a.0.total_cmp(&b.0));
        let same = births.windows(2).filter(|t| t[0].1 == t[1].1).count() as f64;
        let near = self
            .parts
            .iter()
            .filter(|q| q.id != p.id)
            .map(|q| (self.birth(q) - y0).abs())
            .fold(1e9, f64::min);
        let right = births.iter().filter(|b| b.1 > 0).count();
        let uneven = (2 * right).abs_diff(births.len()) as f64;
        let rooms = self.rooms(p);
        let m = self.moon;
        let on_moon = m.r > 0.
            && rooms.iter().any(|b| {
                let (a, c) = (
                    self.trunk() + sf(p.side) * b.x0,
                    self.trunk() + sf(p.side) * b.x1,
                );
                let x = m.x.max(a.min(c)).min(a.max(c));
                let y = m.y.max(b.y0).min(b.y1);
                (x - m.x).hypot(y - m.y) < m.r * 1.1
            });
        let on_leaves = self
            .leafy
            .iter()
            .any(|d| d.side == p.side && rooms.iter().any(|b| b.meets(&d.room())));
        -(p.yc / h - 0.55).abs() * 1.6 - (same - uneven + 1.).max(0.) * 1.5
            + (near / (16. * self.gauge.u)).min(1.4) * 1.6
            - if on_moon { 2.5 } else { 0. }
            + if self.on_cut(p).is_some() { 1.6 } else { 0. }
            - if on_leaves { 1.6 } else { 0. }
    }

    /// The old cut this bough starts from.
    pub(super) fn on_cut(&self, p: &Part) -> Option<&Cut> {
        let y = self.birth(p);
        self.cuts
            .iter()
            .find(|c| c.side == p.side && (c.y - y).abs() < 1.2)
    }

    /// The best of every place where a new bough could go.
    fn find_place(&self, group: &Group, sides: &[i32]) -> Option<Part> {
        let g = &self.gauge;
        let t = team(0, group, self.folded);
        let most = if self.folded { 1 } else { t.workers.max(1) };
        let mut best: Option<(f64, Part)> = None;
        let mut trial = self.clone();
        for p in 1..=most {
            let Some(e) = stack(&[t], p, g, f64::from(self.h)) else {
                continue;
            };
            if e.need > self.trunk() - 0.5 {
                continue;
            }
            let from = &e.out[0];
            let mut downs: Vec<f64> = (0..=(e.slack / 1.5) as i32)
                .map(|i| f64::from(i) * 1.5)
                .collect();
            downs.extend(
                self.cuts
                    .iter()
                    .map(|c| c.y - (from.yc + 7. * g.uc + 2.))
                    .filter(|d| (0. ..=e.slack).contains(d)),
            );
            for &side in sides {
                for d in &downs {
                    let mut q = from.clone();
                    q.yc += d;
                    for r in &mut q.rows {
                        r.1 += d;
                    }
                    let part = self.freeze(&q, side, group);
                    if !self.fits(&part) {
                        continue;
                    }
                    trial.parts.push(part);
                    let v = trial.worth(&trial.parts[trial.parts.len() - 1])
                        - (p as f64 - 2.).abs() * 0.1;
                    let part = trial.parts.pop();
                    if let Some(part) = part
                        && best.as_ref().is_none_or(|b| v > b.0)
                    {
                        best = Some((v, part));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// One more worker for a mission: a perch left empty, the end of a row or a new fork, always on
    /// the bough of its team.
    fn find_perch(&self, group: &str, id: &str) -> Option<Self> {
        let g = &self.gauge;
        let u = g.u;
        let i = self.parts.iter().position(|p| p.id == group)?;
        let p = &self.parts[i];
        let mut best: Option<(f64, Self)> = None;
        let mut trial = self.clone();
        let mut see = |rows: Vec<Row>, bonus: f64| {
            trial.parts[i].rows = rows;
            if trial.fits(&trial.parts[i]) {
                let v = trial.worth(&trial.parts[i]) + bonus;
                if best.as_ref().is_none_or(|b| v > b.0) {
                    best = Some((v, trial.clone()));
                }
            }
        };
        for (j, r) in p.rows.iter().enumerate() {
            for (k, _) in r.perches.iter().enumerate().filter(|q| q.1.id.is_none()) {
                let mut rows = p.rows.clone();
                rows[j].perches[k].id = Some(id.to_owned());
                see(rows, 1.);
            }
            if let Some(d) = r.perches.last().filter(|d| d.id.is_some()) {
                let mut rows = p.rows.clone();
                let z = &mut rows[j].perches;
                if let Some(a) = z.last_mut() {
                    a.alone = false;
                }
                let step = if z.len() % 2 == 1 { -2.4 } else { 1.6 };
                z.push(Perch {
                    id: Some(id.to_owned()),
                    x: d.x + p.pace + p.ease.min(5. * u),
                    y: even(d.y + step * u + g.name - 1.) - g.name,
                    last: false,
                    alone: false,
                    added: true,
                });
                see(rows, 0.5);
            }
        }
        let far = 15. + 13. * u;
        let mut e = -far;
        while e <= far {
            let y = p.yc + e;
            if p.rows.iter().all(|r| (r.y - y).abs() > g.tall + g.name) {
                let mut rows = p.rows.clone();
                rows.push(Row {
                    y,
                    central: false,
                    perches: vec![Perch {
                        id: Some(id.to_owned()),
                        x: p.d1 + p.ease * 0.3,
                        y: even(y + g.name - 1.) - g.name,
                        last: true,
                        alone: true,
                        added: false,
                    }],
                });
                let q = Part { rows, ..p.clone() };
                // The new perch, and the wood that leads to it, against the rest of the bough.
                let rooms: Vec<Room> = self.rooms(&q).into_iter().filter(|b| !b.base).collect();
                let n = rooms.len();
                let perch = rooms[n - 2];
                if !rooms[..n - 2]
                    .iter()
                    .any(|b| b.x0 != q.fork && b.meets(&perch))
                {
                    see(q.rows, 0.6 - e.abs() / 90.);
                }
            }
            e += 2.;
        }
        best.map(|b| b.1)
    }

    /// Whether a cut shows: it does only where it touches no bough, no bird and no name.
    pub(super) fn shows(&self, c: &Cut) -> bool {
        let g = &self.gauge;
        let (r, l) = g.stump(self.folded, c.age);
        let u = if self.folded { g.uc } else { g.u };
        if c.y - r < g.crown() + 5. * g.ul + 2. || c.y + r > f64::from(self.h) - 4. {
            return false;
        }
        let long = if c.age > 1 { 0. } else { l * 0.93 + r * 0.6 };
        let b = Room::new(0., g.half + long, c.y - r - l * 0.4 - 0.5, c.y + r * 0.8);
        let on_bough = |a: &Room| {
            if a.base {
                a.meets(&b)
            } else {
                Room::new(a.x0 + 2. * u, a.x1, a.y0 + u, a.y1).meets(&b)
            }
        };
        !self
            .parts
            .iter()
            .any(|p| p.side == c.side && self.rooms(p).iter().any(on_bough))
            && !self.leafy.iter().any(|d| {
                d.side == c.side
                    && Room::new(0., d.long * 0.32, d.y + d.u, d.y + 12. * d.u).meets(&b)
            })
    }

    /// The whole tree took another shape: each trace goes to the nearest bare bark, on its side if
    /// it can.
    pub(super) fn place_cuts(&mut self, mut cuts: Vec<Cut>) {
        self.cuts.clear();
        cuts.sort_by_key(|c| c.age);
        let r = self.gauge.stump(self.folded, 0).0;
        for c in cuts {
            let away = |l: &Self, q: &Cut| {
                l.cuts
                    .iter()
                    .all(|m| (m.y - q.y).abs() >= r * if m.side == q.side { 2.6 } else { 1.2 } + 1.)
            };
            let place = (0..self.h).find_map(|d| {
                let d = f64::from(d);
                [(c.side, d), (c.side, -d), (-c.side, d), (-c.side, -d)]
                    .into_iter()
                    .map(|(side, e)| Cut {
                        side,
                        y: c.y + e,
                        ..c.clone()
                    })
                    .find(|q| self.shows(q) && away(self, q))
            });
            self.cuts.extend(place);
        }
        self.cuts.sort_by_key(|c| std::cmp::Reverse(c.age));
    }

    /// A bough of leaves does not grow over a cut, nor through another; without room it does not
    /// grow.
    fn settle(&self, d: &Leafy) -> Option<Leafy> {
        let (h, top) = (f64::from(self.h), self.gauge.crown() + 12. * self.gauge.ul);
        for old in [9, 1, 0] {
            for e in 0..26 {
                for y in [d.y - f64::from(e), d.y + f64::from(e)] {
                    if y >= h - 11. || y <= top {
                        continue;
                    }
                    let d = Leafy { y, ..d.clone() };
                    let room = d.room();
                    let bare = Self {
                        parts: Vec::new(),
                        cuts: Vec::new(),
                        leafy: vec![d],
                        ..*self
                    };
                    let free = self
                        .cuts
                        .iter()
                        .all(|c| c.side != bare.leafy[0].side || c.age > old || bare.shows(c))
                        && self
                            .leafy
                            .iter()
                            .all(|q| q.side != bare.leafy[0].side || !q.room().meets(&room));
                    if free {
                        return bare.leafy.into_iter().next();
                    }
                }
            }
        }
        None
    }

    /// Bare stretches of trunk keep a bough of leaves; it gives way when somebody comes.
    fn dress(&mut self, again: bool) {
        let (h, crown, u) = (f64::from(self.h), self.gauge.crown(), self.gauge.u);
        let trunk = self.trunk();
        if again {
            let rooms: Vec<(i32, Vec<Room>)> =
                self.parts.iter().map(|p| (p.side, self.rooms(p))).collect();
            self.leafy.retain(|d| {
                !rooms
                    .iter()
                    .any(|(s, r)| *s == d.side && r.iter().any(|b| b.meets(&d.room())))
            });
        }
        for side in [-1, 1] {
            let low = self
                .parts
                .iter()
                .filter(|p| p.side == side)
                .flat_map(|p| {
                    let rows = p.rows.iter();
                    rows.filter(|r| r.perches.iter().any(|q| q.id.is_some()))
                        .map(|r| r.y)
                        .chain([p.yc])
                })
                .reduce(f64::max);
            let there = |l: &Self| l.leafy.iter().any(|d| d.side == side);
            let Some(low) = low else {
                if there(self) || trunk < 15. {
                    continue;
                }
                let long = (trunk - 6.).min(58. * u.max(0.6));
                for (y, long, u, key) in [
                    (0.3, long, u.min(1.25), 'a'),
                    (0.68, long * 0.72, u.min(1.1), 'b'),
                ] {
                    let d = self.settle(&Leafy {
                        side,
                        y: crown + (h - crown) * y,
                        long,
                        u,
                        key: format!("nu{side}{key}"),
                    });
                    self.leafy.extend(d);
                }
                continue;
            };
            if again
                || self.leafy.iter().any(|d| d.side == side && d.y > low)
                || h - low <= 26. + 7. * u
                || trunk <= 24.
            {
                continue;
            }
            let share = if side > 0 { 0.56 } else { 0.48 };
            let d = self.settle(&Leafy {
                side,
                y: (h - 13.).min(low + (h - low) * share),
                long: (trunk - 5.).min(30. * u.max(0.7)),
                u,
                key: format!("nu{side}c"),
            });
            self.leafy.extend(d);
        }
    }

    /// How far a moon at `x` is from the nearest bird.
    fn clear_of(&self, x: f64, r: f64) -> f64 {
        let g = &self.gauge;
        let trunk = self.trunk();
        let (crown, spread) = (g.crown(), g.spread());
        let mut birds: Vec<(f64, f64, f64)> = (0..g.leads)
            .map(|i| (trunk - spread + f64::from(i) * g.apart, crown, g.ul))
            .collect();
        for p in &self.parts {
            birds.push((trunk + sf(p.side) * p.dc, p.yc, g.uc));
            birds.extend(p.taken().map(|q| (trunk + sf(p.side) * q.x, q.y, g.u)));
        }
        birds
            .iter()
            .map(|&(bx, by, u)| (bx - x).hypot(by - 8. * u - (r * 2. + 2.)) - 12. * u)
            .fold((x - trunk).abs() - 24. * g.ul - spread, f64::min)
    }

    /// The moon goes where nobody sits.
    fn hang_moon(&self) -> Moon {
        let w = f64::from(self.w);
        let mut r = (f64::from(self.h) * 0.086).clamp(3.6, 11.);
        let mut x = w * 0.1;
        for _ in 0..4 {
            let mut best = -1e9;
            let mut at = r * 1.6 + 1.;
            while at < w - r * 1.6 {
                let v =
                    (r * 3.2).min(self.clear_of(at, r)) - ((at / w - 0.5).abs() - 0.38).abs() * 8.;
                if v > best {
                    (best, x) = (v, at);
                }
                at += 2.;
            }
            if best > r * 1.1 || r < 3.4 {
                break;
            }
            r *= 0.78;
        }
        Moon {
            x,
            y: r * 2. + 1.,
            r,
        }
    }

    /// Boughs go; each closed mission leaves one cut, and the older ones age. Sessions on their own
    /// come and go: they are no mission, they have no ribbon, and leave no trace.
    fn close(&mut self, ids: &[String]) {
        let new: Vec<Cut> = self
            .parts
            .iter()
            .filter(|p| ids.contains(&p.id) && p.ribbon.is_some())
            .map(|p| Cut {
                y: self.birth(p),
                side: p.side,
                age: 0,
                of: p.id.clone(),
            })
            .collect();
        if !new.is_empty() {
            for c in &mut self.cuts {
                c.age += 1;
            }
            self.cuts.retain(|c| c.age < OLDEST);
        }
        self.cuts.extend(new);
        self.parts.retain(|p| !ids.contains(&p.id));
        let old = self.cuts.len().saturating_sub(CUTS);
        self.cuts.drain(..old);
    }

    /// Some perches go; the boughs stay.
    fn vacate(&mut self, gone: impl Fn(&str, &str) -> bool) {
        for p in &mut self.parts {
            for r in &mut p.rows {
                for q in &mut r.perches {
                    if q.id.as_deref().is_some_and(|id| gone(&p.id, id)) {
                        q.id = None;
                    }
                }
                while r.perches.last().is_some_and(|q| q.added && q.id.is_none()) {
                    r.perches.pop();
                }
            }
        }
    }

    /// The side of every bough, from the top.
    pub(crate) fn sides(&self) -> Vec<(i32, String)> {
        let mut parts: Vec<&Part> = self.parts.iter().collect();
        parts.sort_by(|a, b| a.yc.total_cmp(&b.yc));
        parts.iter().map(|p| (p.side, p.id.clone())).collect()
    }

    /// The side with fewer birds, or both.
    fn lighter(&self) -> &'static [i32] {
        let count = |s: i32| -> usize {
            let side = self.parts.iter().filter(|p| p.side == s);
            side.map(|p| 1 + p.taken().count()).sum()
        };
        match count(1).cmp(&count(-1)) {
            std::cmp::Ordering::Less => &[1],
            std::cmp::Ordering::Greater => &[-1],
            std::cmp::Ordering::Equal => &[1, -1],
        }
    }

    /// Whether somebody of `who` has no place here.
    fn lacks(&self, who: &Who) -> bool {
        boughs(who).any(|g| {
            self.parts
                .iter()
                .find(|p| p.id == g.id)
                .is_none_or(|p| !self.folded && g.workers.iter().any(|w| !p.has(w)))
        })
    }

    /// The smallest change that seats `who`, as steps to play in order. The last one ends on the
    /// tree to keep; none: the tree does not change. To call when `who` changes, not at each frame.
    pub(crate) fn follow(&self, who: &Who) -> Vec<Step> {
        let mut steps = Vec::new();
        let mut now = self.clone();
        let group = |id: &str| boughs(who).find(|g| g.id == id);
        for p in &mut now.parts {
            p.ribbon = group(&p.id).map_or(p.ribbon, |g| g.ribbon);
        }
        // Who left. A bough without room for the coordinator that comes is taken for a new one.
        let gone: Vec<String> = now
            .parts
            .iter()
            .filter(|p| group(&p.id).is_none())
            .map(|p| p.id.clone())
            .collect();
        if !gone.is_empty() {
            now.close(&gone);
            steps.push(Step::Close {
                groups: gone,
                to: now.clone(),
            });
        }
        let gone =
            |part: &str, id: &str| group(part).is_none_or(|g| !g.workers.iter().any(|w| w == id));
        let left: Vec<String> = now
            .parts
            .iter()
            .flat_map(|p| p.taken().map(|q| (&p.id, q.id.clone().unwrap_or_default())))
            .filter(|(p, id)| gone(p, id))
            .map(|(_, id)| id)
            .collect();
        if !left.is_empty() {
            now.vacate(gone);
            steps.push(Step::Leave {
                ids: left,
                to: now.clone(),
            });
        }
        // The whole tree again: teams that open, or a crown for another number of leads.
        let again = |why: Why, from: &Self, sides: Sides| {
            let mut l = Self::order(self.w, self.h, who, Some(from), sides)?;
            l.place_cuts(from.cuts.clone());
            Some(Step::Again { why, to: l })
        };
        let leads = Gauge::new(
            f64::from(self.w),
            now.gauge.u,
            now.folded,
            who.leads.len() as u32,
        );
        if leads.leads != now.gauge.leads {
            steps.extend(again(Why::Crown, &now, Sides::Least));
            return steps;
        }
        if now.folded
            && let Some(step) = again(Why::Opens, &now, Sides::Firm)
            && !step.layout().folded
        {
            steps.push(step);
            return steps;
        }
        // Folded teams that cannot open without a change of side: it was just tried.
        let sides = if now.folded {
            Sides::Fewer
        } else {
            Sides::Least
        };
        let bare = now.clone();
        if !steps.is_empty() {
            now.dress(true);
            let shown: Vec<bool> = now.cuts.iter().map(|c| now.shows(c)).collect();
            let mut shown = shown.into_iter();
            now.cuts.retain(|_| shown.next().unwrap_or(false));
        }
        if !now.lacks(who) && !now.headless(who) {
            if now.leafy.len() > bare.leafy.len() {
                steps.push(Step::Dress { to: now });
            } else if let Some(last) = steps.last_mut() {
                *last.layout_mut() = now;
            }
            return steps;
        }
        // Who comes: leaves do not grow only to go.
        now.leafy = bare.leafy;
        match now.seat(who, sides, &mut steps) {
            Ok(()) => steps,
            Err((why, ideal)) => {
                // A mission that has its place does not change side for one that comes, unless
                // everybody would have to fold.
                let step = match ideal {
                    Some(mut l) => {
                        l.place_cuts(now.cuts.clone());
                        Some(Step::Again { why, to: *l })
                    }
                    None => again(why, &now, sides),
                };
                let Some(step) = step else {
                    return steps;
                };
                // Nobody more would have a place: the others are counted, and nothing moves.
                if !(now.folded && step.layout().seats() <= now.seats()) {
                    steps.push(step);
                }
                steps
            }
        }
    }

    /// Whether a coordinator came to a bough that has no room for one.
    fn headless(&self, who: &Who) -> bool {
        self.parts
            .iter()
            .any(|p| !p.headed && boughs(who).any(|g| g.id == p.id && g.coordinator.is_some()))
    }

    /// How good a tree is for who wants a place: nobody folded, then how many boughs.
    fn seats(&self) -> (bool, usize) {
        (!self.folded, self.parts.len())
    }

    /// Seat who comes without moving anybody. When it cannot be, why, and the whole tree placed again
    /// if it is known.
    fn seat(
        &mut self,
        who: &Who,
        sides: Sides,
        steps: &mut Vec<Step>,
    ) -> Result<(), (Why, Option<Box<Self>>)> {
        if self.headless(who) {
            return Err((Why::Full, None));
        }
        let new: Vec<&Group> = boughs(who)
            .filter(|g| self.parts.iter().all(|p| p.id != g.id))
            .collect();
        let mut joined = Vec::new();
        let before = self.clone();
        if !self.folded {
            for g in boughs(who) {
                for w in &g.workers {
                    let Some(p) = self.parts.iter().find(|p| p.id == g.id) else {
                        break;
                    };
                    if !p.has(w) {
                        *self = self.find_perch(&g.id, w).ok_or((Why::Full, None))?;
                        joined.push(w.clone());
                    }
                }
            }
        }
        if !joined.is_empty() {
            before.make_room(self, steps);
            steps.push(Step::Join {
                ids: joined,
                to: self.clone(),
            });
        }
        if new.is_empty() {
            return Ok(());
        }
        let ideal = Self::order(self.w, self.h, who, Some(self), sides).map(Box::new);
        let larger = |i: &Self| i.folded == self.folded && i.gauge.u > self.gauge.u * 1.4;
        if ideal.as_deref().is_some_and(larger) {
            return Err((Why::Grows, ideal));
        }
        let before = self.clone();
        let (mut groups, mut from_cut) = (Vec::new(), Vec::new());
        for g in &new {
            let on: &[i32] = match &g.side {
                Some(side) => std::slice::from_ref(side),
                None => self.lighter(),
            };
            let Some(p) = self.find_place(g, on) else {
                // Folded, those who found a place take it, and the others are counted, unless the
                // whole tree placed again would seat more of them.
                let best = ideal.as_ref().is_none_or(|i| i.seats() <= self.seats());
                if self.folded && !groups.is_empty() && best {
                    break;
                }
                *self = before;
                return Err((Why::Full, ideal));
            };
            if self.on_cut(&p).is_some() {
                from_cut.push(g.id.clone());
            }
            groups.push(g.id.clone());
            self.parts.push(p);
        }
        before.make_room(self, steps);
        steps.push(Step::Open {
            groups,
            from_cut,
            to: self.clone(),
        });
        Ok(())
    }

    /// Leaves go first when a bough needs their place.
    fn make_room(&self, to: &mut Self, steps: &mut Vec<Step>) {
        to.dress(true);
        to.leafy.retain(|d| self.leafy.contains(d));
        if to.leafy.len() < self.leafy.len() {
            steps.push(Step::Clear {
                to: Self {
                    leafy: to.leafy.clone(),
                    ..self.clone()
                },
            });
        }
        let seen: Vec<Cut> = to.cuts.iter().filter(|c| to.shows(c)).cloned().collect();
        to.cuts = seen;
    }
}
