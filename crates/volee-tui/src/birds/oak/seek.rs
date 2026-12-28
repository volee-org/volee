//! The largest tree that seats everybody: the only search. It is made for a full redraw, for each
//! mission that comes (would the birds be much larger?), and at each change while teams are folded
//! (may they open?): never for a frame.

use std::cell::{Cell, OnceCell};
use std::collections::HashSet;

use super::gauge::{Gauge, sizes};

/// One bough to place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Team {
    /// Its place in the list that was asked for.
    pub(super) index: usize,
    pub(super) workers: usize,
    /// Whether a coordinator sits at its start.
    pub(super) headed: bool,
    pub(super) folded: bool,
}

impl Team {
    /// Where the coordinator stands and where the first worker does, from the trunk.
    fn reach(&self, g: &Gauge) -> (f64, f64) {
        let dc = if self.folded {
            (g.half + g.back_c).max(15. * g.ul + g.back_c)
        } else if self.headed {
            g.half + g.back_c
        } else {
            g.half + 4. * g.uc
        };
        let front = if self.folded { g.end_c + 1. } else { g.front_c };
        let d1 = if self.headed || self.folded {
            dc + front + g.gap() + g.tail
        } else {
            // Nothing holds the workers away from the trunk but the crown above them, and the name
            // of the group.
            (dc + g.gap()).max(15. * g.ul).max(g.half + 13.) + g.tail
        };
        (dc, d1)
    }

    /// Its workers in rows of at most `p`.
    fn rows(&self, p: usize) -> Vec<usize> {
        if self.folded {
            vec![0]
        } else {
            rows(self.workers, p)
        }
    }

    /// The width it takes from the trunk with these rows.
    fn width(&self, rows: &[usize], g: &Gauge) -> f64 {
        let (dc, d1) = self.reach(g);
        let widest = rows.iter().copied().max().unwrap_or(0);
        let own = if self.folded {
            dc + g.end_c + 5. * g.uc + 2.
        } else {
            dc + 9. * g.uc
        };
        if widest == 0 {
            return own;
        }
        own.max(d1 + (widest - 1) as f64 * g.pace() + g.end + g.margin())
    }
}

/// From a row of `r` workers down to the next one.
fn pitch(r: usize, g: &Gauge) -> f64 {
    let loose = (g.u * 2.).min(2.);
    let own = match r {
        0 => g.name + 1.2 - loose,
        1 => g.name + 2.6,
        _ => g.drop + 1.6 + g.u,
    };
    own + g.tall + loose
}

/// How far apart the coordinators of two boughs of a side are, at least.
fn apart(g: &Gauge) -> f64 {
    if g.tiny { 12. } else { 19.5 * g.uc + 4.5 }
}

/// One bough placed. Distances are counted from the trunk, outwards.
#[derive(Debug, Clone)]
pub(super) struct Placed {
    pub(super) team: Team,
    /// Where the coordinator stands, and the first worker.
    pub(super) dc: f64,
    pub(super) d1: f64,
    pub(super) yc: f64,
    /// How many workers, and the height of their feet.
    pub(super) rows: Vec<(usize, f64)>,
}

/// One side of the trunk.
#[derive(Debug, Clone, Default)]
pub(super) struct Stack {
    pub(super) out: Vec<Placed>,
    /// The width it takes.
    pub(super) need: f64,
    /// The height that is left.
    pub(super) slack: f64,
}

/// The tree that was found.
#[derive(Debug)]
pub(super) struct Found {
    pub(super) gauge: Gauge,
    /// On the left, then on the right.
    pub(super) sides: [Stack; 2],
}

/// Workers in rows of at most `p`, as even as can be.
fn rows(n: usize, p: usize) -> Vec<usize> {
    let r = n.div_ceil(p).max(1);
    let mut left = n;
    (0..r)
        .map(|k| {
            let c = left.div_ceil(r - k);
            left -= c;
            c
        })
        .collect()
}

/// A mission is one bough, on one side. The largest is seated first, and each goes to the side with
/// fewer birds. `kept` gives the side and the height of those that were there.
pub(super) fn share(teams: &[Team], kept: impl Fn(usize) -> Option<(i32, f64)>) -> [Vec<Team>; 2] {
    let mut sides = [Vec::new(), Vec::new()];
    let mut there: Vec<(Team, i32, f64)> = teams
        .iter()
        .filter_map(|t| kept(t.index).map(|(s, y)| (*t, s, y)))
        .collect();
    there.sort_by(|a, b| a.2.total_cmp(&b.2));
    for (t, s, _) in there {
        sides[usize::from(s > 0)].push(t);
    }
    let mut new: Vec<Team> = teams
        .iter()
        .filter(|t| kept(t.index).is_none())
        .copied()
        .collect();
    new.sort_by_key(|t| std::cmp::Reverse(t.workers));
    let weight = |side: &[Team]| side.iter().map(|t| 1 + t.workers).sum::<usize>();
    let mut turn = 1;
    for t in new {
        let (left, right) = (weight(&sides[0]), weight(&sides[1]));
        let s = match right.cmp(&left) {
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Greater => 0,
            std::cmp::Ordering::Equal => turn,
        };
        sides[s].push(t);
        turn = 1 - s;
    }
    sides
}

/// One side, packed from the top: the lowest heights that work, and the slack that is left.
pub(super) fn stack(teams: &[Team], p: usize, g: &Gauge, h: f64) -> Option<Stack> {
    let (floor, crown) = (h - 5., g.crown());
    let mut out: Vec<Placed> = Vec::with_capacity(teams.len());
    let (mut y, mut before, mut need) = (g.tall + 1., -99., 0f64);
    for &t in teams {
        let rs = t.rows(p);
        let widest = rs.iter().copied().max().unwrap_or(0);
        let (dc, d1) = t.reach(g);
        need = need.max(t.width(&rs, g));
        let ceiling = if !t.headed && !t.folded {
            // The bough passes under the name of the lead.
            crown + 4.4 * g.ul + 5.
        } else if g.under(dc - g.back_c) {
            crown + if g.tiny { 9. } else { 17.5 * g.uc + 4. }
        } else {
            0.
        }
        .max(before + apart(g));
        // Under a crown wider than one lead, the rows start below it.
        if g.leads > 1 && widest > 0 && g.under(d1 - g.tail) {
            y = y.max(crown + 3. + g.tall);
        }
        let ys: Vec<f64> = rs
            .iter()
            .map(|&r| {
                let v = y;
                y += pitch(r, g);
                v
            })
            .collect();
        let (first, last) = (ys[0], ys[ys.len() - 1]);
        let aim = f64::midpoint(first, last)
            + if ys.len() > 1 {
                1.
            } else if g.tiny {
                0.5
            } else {
                3.5 * g.u
            };
        let f = (ceiling - aim).max(0.);
        y += f;
        let yc = aim + f;
        before = yc;
        let far = |v: f64| (v + f - yc).abs() > 15. + 13. * g.u;
        if yc > floor - if t.folded { 1. } else { 3. }
            || last + f > floor
            || !t.folded && ys.iter().any(|&v| far(v))
        {
            return None;
        }
        out.push(Placed {
            team: t,
            dc,
            d1,
            yc,
            rows: rs.into_iter().zip(ys).map(|(r, v)| (r, v + f)).collect(),
        });
    }
    let last = out.last()?;
    let folded = last.team.folded;
    let end = last
        .rows
        .iter()
        .map(|&(r, y)| {
            y + match (folded, r) {
                (true, _) => 0.,
                (false, 0 | 1) => (g.name - 2.2).max(0.),
                _ => g.drop + 3. * g.u - 1.5,
            }
        })
        .fold(last.yc + if folded { 1. } else { 5.8 * g.u + 2. }, f64::max);
    (end <= floor).then_some(Stack {
        out,
        need,
        slack: floor - end,
    })
}

/// What one side does with its slack: the first bough comes down by the one, and each of the others
/// by the other more.
type Slack = (f64, f64);

/// Where the slack goes: the births of the boughs take turns up the trunk, and the tree fills its
/// height. Says how good it is.
fn alternate(a: &mut Stack, b: &mut Stack, h: f64, u: f64) -> f64 {
    let tries = |q: &Stack| {
        let n = q.out.len();
        let mut l = Vec::with_capacity(63);
        for i in 0..=8 {
            let s0 = q.slack * f64::from(i) / 8.;
            for j in 0..=if n > 1 { 6 } else { 0 } {
                let e = if n > 1 {
                    ((q.slack - s0) / (n - 1) as f64).min(30. * u) * f64::from(j) / 6.
                } else {
                    0.
                };
                l.push((s0, e));
            }
        }
        l
    };
    let (ea, eb) = (tries(a), tries(b));
    let heights = |q: &Stack| q.out.iter().map(|p| p.yc).collect::<Vec<_>>();
    let (ya, yb) = (heights(a), heights(b));
    let total = ya.len() + yb.len();
    let uneven = ya.len().abs_diff(yb.len()) as f64;
    let good = (10. * u).max((h * 0.6 / total as f64).min(14.));
    let mut best = None::<(f64, Slack, Slack)>;
    for &sa in &ea {
        for &sb in &eb {
            // Both sides are in order: they are read together, from the top.
            let at =
                |ys: &[f64], (s, e): (f64, f64), i: usize| ys.get(i).map(|y| y + s + e * i as f64);
            let (mut i, mut j) = (0, 0);
            let (mut same, mut gap) = (0., 1e9f64);
            let (mut first, mut last): (f64, Option<(f64, bool)>) = (0., None);
            while i + j < total {
                let (p, q) = (at(&ya, sa, i), at(&yb, sb, j));
                let left = match (p, q) {
                    (Some(p), Some(q)) => p <= q,
                    (p, _) => p.is_some(),
                };
                let y = if left { p } else { q }.unwrap_or_default();
                if left {
                    i += 1;
                } else {
                    j += 1;
                }
                if let Some((before, side)) = last {
                    if side == left {
                        same += 1.;
                    }
                    gap = gap.min(y - before);
                } else {
                    first = y;
                }
                last = Some((y, left));
            }
            let low = last.map_or(0., |l| l.0);
            let spread = (h - 6. - low - h * 0.2).abs() / h;
            let note = -(same - uneven + 1.).max(0.) * 2. + (gap / good).min(1.) * 2.
                - spread * 1.6
                - first / h * 0.6;
            if best.is_none_or(|b| note > b.0) {
                best = Some((note, sa, sb));
            }
        }
    }
    let Some((note, sa, sb)) = best else {
        return 0.;
    };
    for (q, (s0, e)) in [(a, sa), (b, sb)] {
        for (i, p) in q.out.iter_mut().enumerate() {
            let d = s0 + e * i as f64;
            p.yc += d;
            for r in &mut p.rows {
                r.1 += d;
            }
        }
    }
    note
}

/// The largest birds with which every bough fits, and the best place for each.
pub(super) fn seek(
    w: f64,
    h: f64,
    leads: u32,
    teams: &[Team],
    kept: impl Fn(usize) -> Option<(i32, f64)>,
) -> Option<Found> {
    let folded = teams.iter().any(|t| t.folded);
    let sides = share(teams, kept);
    gauges(w, h, folded, leads).find_map(|g| fill(w, h, g, &sides))
}

/// Every size with which the crown leaves room for the boughs, from the largest.
fn gauges(w: f64, h: f64, folded: bool, leads: u32) -> impl Iterator<Item = Gauge> {
    sizes()
        .map(move |u| Gauge::new(w, u, folded, leads))
        .filter(move |g| g.crown() <= h * 0.5)
}

/// How many workers a row of this side may have.
fn widths(side: &[Team]) -> std::ops::RangeInclusive<usize> {
    let most = |t: &Team| if t.folded { 1 } else { t.workers.max(1) };
    1..=side.iter().map(most).max().unwrap_or(0)
}

/// The best tree of this size with these two sides, each in this order from the top.
fn fill(w: f64, h: f64, g: Gauge, sides: &[Vec<Team>; 2]) -> Option<Found> {
    if sides.iter().all(Vec::is_empty) {
        return Some(Found {
            gauge: g,
            sides: [Stack::default(), Stack::default()],
        });
    }
    let [left, right] = [&sides[0], &sides[1]].map(|side| {
        if side.is_empty() {
            return vec![Stack::default()];
        }
        widths(side)
            .filter_map(|p| stack(side, p, &g, h))
            .filter(|s| s.need <= w / 2. - 0.5)
            .collect()
    });
    let mut best: Option<(f64, [Stack; 2])> = None;
    for a in &left {
        for b in &right {
            let (mut a, mut b) = (a.clone(), b.clone());
            let note = alternate(&mut a, &mut b, h, g.u)
                - (a.need - b.need).abs() / w * 3.
                - (w - a.need - b.need) / w * 0.8;
            if best.as_ref().is_none_or(|x| note > x.0) {
                best = Some((note, [a, b]));
            }
        }
    }
    best.map(|(_, sides)| Found { gauge: g, sides })
}

/// How many missions that come are tried together on both sides, how many boughs of a side in any
/// order, and how many tries that makes at most: a few milliseconds.
const COME: usize = 3;
const ORDERS: usize = 5;
const TRIES: usize = 12_000;

/// How many workers a row may have for these teams to have a chance on one side, whatever their
/// order: it settles most sizes without trying the orders one by one.
fn chances(side: &[Team], g: &Gauge, w: f64, h: f64) -> Vec<usize> {
    let floor = h - 5.;
    if side.len().saturating_sub(1) as f64 * apart(g) > floor {
        return Vec::new();
    }
    let may = |p: &usize| {
        let (mut all, mut most) = (0f64, 0f64);
        for t in side {
            let rows = t.rows(*p);
            if t.width(&rows, g) > w / 2. - 0.5 {
                return false;
            }
            for r in rows {
                all += pitch(r, g);
                most = most.max(pitch(r, g));
            }
        }
        // Nothing comes under the last row.
        g.tall + 1. + all - most <= floor
    };
    widths(side).filter(may).collect()
}

/// `there` with each of `more` put anywhere among them; two teams alike make one order.
fn orders(there: &[Team], more: &[Team]) -> Vec<Vec<Team>> {
    let mut all = vec![there.to_vec()];
    for &t in more {
        let mut seen = HashSet::new();
        let mut next = Vec::new();
        for order in &all {
            for i in 0..=order.len() {
                let mut o = order.clone();
                o.insert(i, t);
                if seen.insert(o.iter().map(|t| (t.headed, t.workers)).collect::<Vec<_>>()) {
                    next.push(o);
                }
            }
        }
        all = next;
    }
    all
}

/// The largest tree where nobody who was there changes side, when the first try of [`seek`] does not
/// fit: whoever comes goes to either side, at any height. Those who were there stay in their order,
/// from the top, unless only another order fits. When too many come to be
/// tried together, each is placed in turn, the largest first, and is there for the next one.
pub(super) fn keep(
    w: f64,
    h: f64,
    leads: u32,
    teams: &[Team],
    kept: impl Fn(usize) -> Option<(i32, f64)>,
) -> Option<Found> {
    let mut seated: [Vec<(Team, f64)>; 2] = Default::default();
    let mut come = Vec::new();
    for &t in teams {
        match kept(t.index) {
            Some((s, y)) => seated[usize::from(s > 0)].push((t, y)),
            None => come.push(t),
        }
    }
    let mut there = seated.map(|mut side| {
        side.sort_by(|a, b| a.1.total_cmp(&b.1));
        side.into_iter().map(|(t, _)| t).collect::<Vec<_>>()
    });
    if come.len() <= COME {
        let left = Cell::new(TRIES);
        let found = place(w, h, leads, &there, &come, &left);
        if found.is_some() || left.get() > 0 {
            return found;
        }
    }
    come.sort_by_key(|t| std::cmp::Reverse(t.workers));
    let mut last = None;
    for t in &come {
        let left = Cell::new(TRIES / come.len());
        let found = place(w, h, leads, &there, &[*t], &left)?;
        there = [0, 1].map(|s| found.sides[s].out.iter().map(|p| p.team).collect());
        last = Some(found);
    }
    last
}

/// The largest tree with `there` on their sides and `come` on either, as long as there are tries left.
fn place(
    w: f64,
    h: f64,
    leads: u32,
    there: &[Vec<Team>; 2],
    come: &[Team],
    left: &Cell<usize>,
) -> Option<Found> {
    let weight = |side: &[Team]| side.iter().map(|t| 1 + t.workers).sum::<usize>();
    // Who is on each side, those who were there first.
    let mut shares: Vec<[Vec<Team>; 2]> = (0..1usize << come.len())
        .map(|on_right| {
            [0, 1].map(|s| {
                let mut side = there[s].clone();
                let mine = |(i, _): &(usize, &Team)| (on_right >> i & 1) == s;
                side.extend(come.iter().enumerate().filter(mine).map(|(_, t)| *t));
                side
            })
        })
        .collect();
    // At the same size, the most even tree.
    shares.sort_by_key(|sides| weight(&sides[0]).abs_diff(weight(&sides[1])));
    // The first order that fits.
    let free = |g: &Gauge, tries: &[Vec<Team>], rows: &[usize]| {
        let fits = |o: &&Vec<Team>| {
            let fits = |p: &usize| {
                left.set(left.get().saturating_sub(1));
                left.get() > 0 && stack(o, *p, g, h).is_some_and(|s| s.need <= w / 2. - 0.5)
            };
            o.is_empty() || rows.iter().any(fits)
        };
        tries.iter().find(fits).cloned()
    };
    [false, true].into_iter().find_map(|any| {
        // The second time, only the sides that have other orders to try.
        let shuffled = |s: usize, side: &[Team]| any && side.len() <= ORDERS && there[s].len() > 1;
        let of = |s: usize, side: &[Team]| {
            let all = if shuffled(s, side) {
                orders(&[], side)
            } else {
                orders(&there[s], &side[there[s].len()..])
            };
            left.set(left.get().saturating_sub(all.len()));
            all
        };
        let made: Vec<[OnceCell<Vec<Vec<Team>>>; 2]> =
            shares.iter().map(|_| Default::default()).collect();
        gauges(w, h, false, leads).find_map(|g| {
            shares.iter().zip(&made).find_map(|(sides, made)| {
                if left.get() == 0 || any && !(0..2).any(|s| shuffled(s, &sides[s])) {
                    return None;
                }
                let rows = [0, 1].map(|s| chances(&sides[s], &g, w, h));
                if (0..2).any(|s| rows[s].is_empty() && !sides[s].is_empty()) {
                    return None;
                }
                // The side with fewer boughs first: it has fewer orders, and often settles it.
                let first = usize::from(sides[1].len() < sides[0].len());
                let find = |s: usize| free(&g, made[s].get_or_init(|| of(s, &sides[s])), &rows[s]);
                let (a, b) = (find(first)?, find(1 - first)?);
                fill(w, h, g, &if first == 0 { [a, b] } else { [b, a] })
            })
        })
    })
}
