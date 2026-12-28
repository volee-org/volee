//! What a layout looks like: limbs, tufts of leaves, seats and names.

use std::collections::HashMap;

use super::super::paint::Ink;
use super::gauge::even;
use super::layout::{Leafy, Moon, Part, Perch, Row};
use super::{Group, Layout, Who};

/// Who a bird is in the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// On the crown.
    Lead,
    /// At the start of its bough.
    Coordinator,
    /// On a perch.
    Worker,
}

/// Where a nest rests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Nest {
    /// The middle of its bottom.
    pub(crate) x: f64,
    /// The wood under it.
    pub(crate) y: f64,
    /// The size to draw it at. A coordinator that is not
    /// folded has a small one, at its feet: draw it only when there is something in it.
    pub(crate) size: f64,
    /// The bird sits in it; otherwise it stands beside.
    pub(crate) inside: bool,
}

/// Where somebody is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Seat {
    /// The feet.
    pub(crate) x: f64,
    /// The wood under the feet.
    pub(crate) y: f64,
    /// 1 looks to the right, -1 to the left: always away from the trunk.
    pub(crate) dir: i32,
    /// The size of the bird, `u` in the prototype.
    pub(crate) size: f64,
    pub(crate) role: Role,
    /// Its nest; none for a lead.
    pub(crate) nest: Option<Nest>,
    /// No room for a bird: this worker is one of the little ones of the nest of its group. The
    /// rest of the seat is that nest and its coordinator.
    pub(crate) folded: bool,
}

/// Where a name goes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Name {
    /// Whose it is: a member, or a group without a coordinator, whose own name hangs there.
    pub(crate) id: String,
    /// The middle of the name, in columns.
    pub(crate) x: f64,
    /// The line of characters.
    pub(crate) row: i32,
    /// The most columns it may take.
    pub(crate) most: i32,
    /// Written on dark wood, as on a plate.
    pub(crate) plate: bool,
    /// Placed first when two names meet: leads and coordinators.
    pub(crate) first: bool,
}

/// A limb: a line of points with half its thickness, from what carries it to its tip.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Limb {
    pub(super) parent: Option<usize>,
    pub(super) points: Vec<[f64; 3]>,
    /// How much wider it is where it starts.
    pub(super) flare: f64,
    pub(super) trunk: bool,
    pub(super) root: bool,
    /// Whose it is, in [`Plan::owners`].
    pub(super) owner: usize,
    /// What its bark is drawn from.
    pub(super) seed: i32,
}

/// Leaves, on the limb that holds them.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Tuft {
    pub(super) on: usize,
    pub(super) at: (f64, f64),
    pub(super) r: (f64, f64),
    pub(super) seed: i32,
    /// Behind, in the shade.
    pub(super) dim: bool,
    pub(super) owner: usize,
}

/// A scarf, tied on the limb where it passes `x`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ribbon {
    pub(super) on: usize,
    pub(super) x: f64,
    pub(super) colour: Ink,
    pub(super) u: f64,
}

/// A cut that shows, with its radius and its length.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Stump {
    pub(super) y: f64,
    pub(super) side: i32,
    pub(super) age: u32,
    pub(super) r: f64,
    pub(super) long: f64,
}

/// The whole tree, ready to be painted.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Plan {
    /// The window, in steps.
    pub(crate) w: i32,
    pub(crate) h: i32,
    /// The size of a worker.
    pub(crate) size: f64,
    /// The size of a lead.
    pub(crate) lead_size: f64,
    /// Every team is folded in the nest of its coordinator.
    pub(crate) folded: bool,
    pub(crate) moon: Moon,
    /// Where everybody is, by id.
    pub(crate) seats: HashMap<String, Seat>,
    /// The names, leads and coordinators first.
    pub(crate) names: Vec<Name>,
    /// Who found no place at all: to count, in words.
    pub(crate) outside: Vec<String>,
    /// Half the trunk.
    pub(super) half: f64,
    pub(super) limbs: Vec<Limb>,
    pub(super) tufts: Vec<Tuft>,
    pub(super) ribbons: Vec<Ribbon>,
    pub(super) stumps: Vec<Stump>,
    /// The groups wood and leaves belong to; the first one is nobody, for the trunk.
    pub(super) owners: Vec<String>,
    /// Where each bough starts: its feet, and the side it grows to.
    buds: HashMap<String, (f64, f64, i32)>,
    /// By step of the window: 1 where wood is, 2 where a scarf is.
    solid: Vec<u8>,
}

type At = (f64, f64);

/// A point of a limb: its half thickness is given, or runs from one known point to the next.
#[derive(Clone, Copy)]
struct Pt(f64, f64, Option<f64>);

fn pt(x: f64, y: f64) -> Pt {
    Pt(x, y, None)
}

fn thick(x: f64, y: f64, r: f64) -> Pt {
    Pt(x, y, Some(r))
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// How many points stand for the curve between two given ones.
const FINE: usize = 10;

/// A smooth line through the points.
fn curve(p: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let last = p.len() - 1;
    let mut out = Vec::with_capacity(last * FINE + 1);
    for i in 0..last {
        let (a, b, c, d) = (p[i.max(1) - 1], p[i], p[i + 1], p[(i + 2).min(last)]);
        for k in 0..FINE {
            let t = k as f64 / FINE as f64;
            let f = |q: usize| {
                0.5 * (2. * b[q]
                    + (c[q] - a[q]) * t
                    + (2. * a[q] - 5. * b[q] + 4. * c[q] - d[q]) * t * t
                    + (3. * b[q] - a[q] - 3. * c[q] + d[q]) * t * t * t)
            };
            out.push([f(0), f(1), f(2).max(b[2].min(c[2])).min(b[2].max(c[2]))]);
        }
    }
    out.push(p[last]);
    out
}

/// What builds a plan: bark and leaves draw their noise from what they belong to, not from their
/// rank, so that a bough keeps its look when others go.
struct Grower {
    plan: Plan,
    /// The key of what grows, and how many things grew under it.
    key: String,
    keyed: String,
    rank: i32,
    owner: usize,
}

impl Grower {
    fn own(&mut self, group: &str) {
        group.clone_into(&mut self.key);
        self.owner = if group.is_empty() {
            0
        } else {
            self.plan.owners.push(group.to_owned());
            self.plan.owners.len() - 1
        };
    }

    fn seed(&mut self, n: usize) -> i32 {
        if self.key.is_empty() {
            return n as i32;
        }
        if self.keyed == self.key {
            self.rank += 1;
        } else {
            self.rank = 0;
            self.keyed.clone_from(&self.key);
        }
        let h = self
            .key
            .encode_utf16()
            .fold(7i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)));
        (h.unsigned_abs() % 9973) as i32 + self.rank * 17
    }

    fn limb(&mut self, parent: Option<usize>, pts: &[Pt], r0: f64, r1: f64, flare: f64) -> usize {
        let n = pts.len() - 1;
        let mut p = pts.to_vec();
        // It starts on the axis of what carries it: nothing floats.
        if let Some(on) = parent {
            let far = |q: &[f64; 3]| (q[0] - p[0].0).hypot(q[1] - p[0].1);
            let near =
                self.plan.limbs[on]
                    .points
                    .iter()
                    .fold(None, |best: Option<(f64, [f64; 3])>, q| match best {
                        Some(b) if far(q) >= b.0 => Some(b),
                        _ => Some((far(q), *q)),
                    });
            if let Some((_, q)) = near {
                (p[0].0, p[0].1) = (q[0], q[1]);
                p[0].2 = p[0].2.or(Some(r0.min(q[2] * 0.95)));
            }
        }
        p[0].2 = p[0].2.or(Some(r0));
        p[n].2 = p[n].2.or(Some(r1));
        let mut before = p[0].2.unwrap_or(r0);
        let mut points = Vec::with_capacity(p.len());
        for i in 0..=n {
            let r = p[i].2.unwrap_or_else(|| {
                let (steps, next) = (i + 1..=n)
                    .find_map(|j| p[j].2.map(|r| (j - i, r)))
                    .unwrap_or((1, r1));
                lerp(before, next, 1. / (steps + 1) as f64)
            });
            before = r;
            points.push([p[i].0, p[i].1, r.max(0.5)]);
        }
        let seed = self.seed(self.plan.limbs.len());
        self.plan.limbs.push(Limb {
            parent,
            points: curve(&points),
            flare,
            trunk: false,
            root: false,
            owner: self.owner,
            seed,
        });
        self.plan.limbs.len() - 1
    }

    fn tuft(&mut self, on: usize, at: At, r: At, dim: bool) {
        let seed = self.seed(self.plan.tufts.len()) * 37 + 5;
        self.plan.tufts.push(Tuft {
            on,
            at,
            r,
            seed,
            dim,
            owner: self.owner,
        });
    }

    /// The trunk and its roots, then the crown.
    fn stem(&mut self, l: &Layout, who: &Who) -> usize {
        let g = &l.gauge;
        let (h, xt, hw, ul, yl) = (f64::from(l.h), l.trunk(), g.half, g.ul, g.crown());
        let ground = h - 3.;
        let sway = |i: f64| (i * 1.9 + 1.).sin() * hw * 0.22;
        let trunk = self.limb(
            None,
            &[
                pt(xt + sway(0.), h + 2.),
                pt(xt + sway(1.), lerp(h, yl, 0.25)),
                pt(xt + sway(2.), lerp(h, yl, 0.5)),
                pt(xt + sway(3.) * 0.6, lerp(h, yl, 0.78)),
                pt(xt, yl + 2.4 * ul),
            ],
            hw * 1.25,
            (2.5 * ul).max(1.3),
            hw * 0.75,
        );
        self.plan.limbs[trunk].trunk = true;
        for (s, long, q) in [
            (-1., 2.7, 0.62),
            (1., 2.9, 0.66),
            (-1., 1.9, 0.4),
            (1., 1.8, 0.36),
        ] {
            let root = self.limb(
                Some(trunk),
                &[
                    pt(xt + sway(0.) + s * hw * 0.7, ground - hw * 1.3),
                    pt(xt + s * hw * 1.45, ground - hw * 0.15),
                    pt(xt + s * hw * long * 0.8, ground + 1.),
                    pt(xt + s * hw * long, ground + 2.4),
                ],
                hw * q,
                0.8,
                0.,
            );
            self.plan.limbs[root].root = true;
        }
        self.crown(l, who, trunk);
        trunk
    }

    /// The leads, two arms that leave under their feet, and the leaves around them.
    fn crown(&mut self, l: &Layout, who: &Who, trunk: usize) {
        let g = &l.gauge;
        let (xt, ul, yl, spread) = (l.trunk(), g.ul, g.crown(), g.spread());
        for (i, id) in who.leads.iter().take(g.leads as usize).enumerate() {
            let x = xt - spread + i as f64 * g.apart;
            self.plan.seats.insert(
                id.clone(),
                Seat {
                    x,
                    y: yl,
                    dir: if g.leads > 1 && x > xt { 1 } else { -1 },
                    size: ul,
                    role: Role::Lead,
                    nest: None,
                    folded: false,
                },
            );
            self.plan.names.push(Name {
                id: id.clone(),
                x,
                row: (even(yl + 4.4 * ul) / 2.) as i32,
                most: if g.leads > 1 {
                    14.min(g.apart as i32 - 1)
                } else {
                    14
                },
                plate: true,
                first: true,
            });
        }
        for s in [-1., 1.] {
            let e = if s < 0. { 0. } else { 1.4 };
            let x = |d: f64| xt + s * d;
            let out = |d: f64| xt + s * (d * ul + spread);
            let mut pts = vec![pt(xt, yl + 6. * ul), pt(x(4.5 * ul), yl + 2.1 * ul)];
            // Under the feet of each lead of this side, and lower between two of them.
            let feet: Vec<f64> = (0..g.leads)
                .map(|i| f64::from(i) * g.apart - spread)
                .filter(|d| *d > 1.)
                .collect();
            for (i, &d) in feet.iter().enumerate() {
                let r = (2. - 0.7 * d / spread) * ul;
                if i > 0 || d >= g.apart {
                    pts.push(thick(x(d - g.apart / 2.), yl + r + 1.1 * ul, r));
                }
                pts.push(thick(x(d), yl + r + 0.1 * ul, r));
            }
            pts.extend([
                pt(out(10.), yl + (1.3 - e * 0.3) * ul),
                pt(out(15.5), yl - (3.5 - e) * ul),
                pt(out(18.5), yl - (10. + e) * ul),
            ]);
            let arm = self.limb(Some(trunk), &pts, 2.1 * ul, 0.7, 0.);
            let tip = self.limb(
                Some(arm),
                &[
                    pt(out(10.5), yl + 1.2 * ul),
                    pt(out(15.), yl + 0.6 * ul),
                    pt(out(21.), yl - 1.6 * ul),
                ],
                0.9 * ul,
                0.5,
                0.,
            );
            self.tuft(arm, (out(16.5), yl - 9.5 * ul), (9.5 * ul, 7.5 * ul), false);
            self.tuft(tip, (out(20.), yl - 2. * ul), (7.5 * ul, 4.6 * ul), true);
            self.tuft(arm, (out(9.), yl - 15. * ul), (9.5 * ul, 6. * ul), true);
        }
        for i in 0..g.leads {
            let x = xt - spread + f64::from(i) * g.apart;
            self.tuft(trunk, (x, yl - 14. * ul), (11. * ul, 7.5 * ul), true);
            self.tuft(trunk, (x, yl - 4. * ul), (12. * ul, 7. * ul), true);
        }
    }

    /// A bough of leaves on a bare stretch of trunk.
    fn leafy(&mut self, d: &Leafy, xt: f64, trunk: usize) {
        let (l, y, u) = (d.long, d.y, d.u);
        let x = |q: f64| xt + f64::from(d.side) * l * q;
        let a = self.limb(
            Some(trunk),
            &[
                pt(xt, y + 9. * u),
                pt(x(0.2), y + 4.5 * u),
                pt(x(0.5), y + 1.5 * u),
                pt(x(0.78), y + 0.8 * u),
                pt(x(1.), y - 3. * u),
            ],
            2.3 * u,
            0.5,
            1.4 * u,
        );
        let b = self.limb(
            Some(a),
            &[
                pt(x(0.42), y + 2. * u),
                pt(x(0.6), y - 3.5 * u),
                pt(x(0.72), y - 8. * u),
            ],
            u,
            0.45,
            0.4,
        );
        let c = self.limb(
            Some(a),
            &[
                pt(x(0.6), y + 1.4 * u),
                pt(x(0.75), y + 5. * u),
                pt(x(0.88), y + 6.5 * u),
            ],
            0.8 * u,
            0.45,
            0.3,
        );
        self.tuft(a, (x(0.95), y - 2.5 * u), (l * 0.2 + 2., 5.5 * u), false);
        self.tuft(b, (x(0.7), y - 7.5 * u), (l * 0.22 + 2., 5.5 * u), false);
        self.tuft(c, (x(0.84), y + 6. * u), (l * 0.17 + 2., 4. * u), true);
        self.tuft(a, (x(0.52), y + u), (l * 0.24, 4.6 * u), true);
    }

    fn tie(&mut self, colour: Option<Ink>, on: usize, x: f64, u: f64) {
        self.plan.ribbons.extend(colour.map(|colour| Ribbon {
            on,
            x,
            colour,
            u: u.max(0.6),
        }));
    }

    /// Who leads the bough and its name, or the name of the group; the little ones of a folded one.
    fn head(&mut self, l: &Layout, p: &Part, group: &Group) {
        let g = &l.gauge;
        let (uc, hw, rb, yc, dc) = (g.uc, g.half, g.wood(), p.yc, p.dc);
        let x = |d: f64| l.trunk() + f64::from(p.side) * d;
        // The lowest one is written on its own wood rather than lost under the window.
        let row = ((even(yc + 2. * rb + 0.5) / 2.) as i32).min(l.h / 2 - 1);
        let nest_c = Nest {
            x: x(dc + g.nest_c),
            y: yc + 0.5,
            size: g.un,
            inside: g.inside_c,
        };
        let coordinator = Seat {
            x: x(dc),
            y: yc,
            dir: p.side,
            size: uc,
            role: Role::Coordinator,
            nest: Some(if l.folded {
                nest_c
            } else {
                // What it launched, at its feet, before its first worker.
                Nest {
                    x: x(dc + if g.tiny { 4. } else { 8.5 * uc }),
                    y: yc + 0.5,
                    size: if g.tiny { 0.42 } else { (uc * 0.5).max(0.5) },
                    inside: false,
                }
            }),
            folded: false,
        };
        if let Some(id) = &group.coordinator {
            self.plan.seats.insert(id.clone(), coordinator);
            self.plan.names.push(Name {
                id: id.clone(),
                x: x(dc),
                row,
                most: (2. * (dc - hw) - 1.) as i32,
                plate: false,
                first: true,
            });
        } else {
            let (at, room) = if p.headed {
                (dc, 2. * (dc - hw))
            } else {
                let end = p.d1 - g.tail;
                (f64::midpoint(hw, end), end - hw)
            };
            self.plan.names.push(Name {
                id: p.id.clone(),
                x: x(at),
                row,
                most: (room - 1.) as i32,
                plate: false,
                first: true,
            });
        }
        if l.folded {
            for id in &group.workers {
                let seat = Seat {
                    folded: true,
                    ..coordinator
                };
                self.plan.seats.insert(id.clone(), seat);
            }
        }
    }

    /// One mission: its bough, its forks, and who sits there.
    fn bough(&mut self, l: &Layout, p: &Part, group: Option<&Group>, trunk: usize) {
        let g = &l.gauge;
        let (u, uc, hw, rb, xt) = (g.u, g.uc, g.half, g.wood(), l.trunk());
        let s = f64::from(p.side);
        let x = |d: f64| xt + s * d;
        let (yc, dc, birth) = (p.yc, p.dc, l.birth(p));
        self.own(&p.id);
        self.plan
            .buds
            .insert(p.id.clone(), (xt + s * (hw + 0.5), birth, p.side));
        if let Some(group) = group {
            self.head(l, p, group);
        }
        let mut base = vec![pt(xt, birth + 3. * u), pt(x(hw * 0.9), birth)];
        if p.headed {
            base.extend([
                thick(x(dc - 7. * uc), yc + rb + 1.6 * u, rb * 1.1),
                thick(x(dc), yc + rb, rb),
            ]);
        } else {
            base.push(thick(x(dc), yc + rb + 1.2 * u, rb * 0.9));
        }
        let knot = x(hw + (dc - hw) * 0.3);
        // The layout remembers the scarf of a mission that has just left.
        let scarf = group.map_or(p.ribbon, |g| g.ribbon);
        if l.folded {
            base.extend([
                thick(x(dc + g.nest_c), yc + rb * 0.8, rb * 0.8),
                thick(x(dc + g.end_c), yc + rb * 0.5, rb * 0.55),
                pt(x(dc + g.end_c + 4. * uc), yc - 2. * uc),
            ]);
            let q = self.limb(Some(trunk), &base, 3.6 * u, 0.5, 2.2 * u);
            self.tie(scarf, q, knot, u);
            let tip = (x(dc + g.end_c + 3. * uc), yc - uc);
            self.tuft(q, tip, (7. * uc, 5. * uc), false);
            self.tuft(q, (x(dc - uc), yc + 1.5 * u), (13. * uc, 5.5 * uc), true);
            return;
        }
        if p.headed {
            base.push(thick(x(dc + 5. * uc), yc + rb, rb * 0.92));
        }
        let mut mother = trunk;
        let central = p.rows.iter().filter(|r| r.central);
        for r in central.chain(p.rows.iter().filter(|r| !r.central)) {
            let Some(limb) = self.row(l, p, r, &base, trunk, mother) else {
                continue;
            };
            if r.central {
                mother = limb;
                self.tie(scarf, limb, knot, u);
            }
            self.perches(l, p, r, group, limb);
        }
        if p.headed {
            self.tuft(
                mother,
                (x(dc - uc), yc + 1.5 * u),
                (13. * uc, 5.5 * uc),
                true,
            );
            if p.taken().next().is_some() {
                self.tuft(mother, (x(p.fork + 2. * u), yc - u), (8. * u, 6. * u), true);
            }
        } else {
            self.tuft(
                mother,
                (x(hw + 5. * u), yc + 3. * u),
                (7. * u, 5. * u),
                true,
            );
        }
    }

    /// The wood of a row, up to its last perch that somebody has.
    fn row(
        &mut self,
        l: &Layout,
        p: &Part,
        r: &Row,
        base: &[Pt],
        trunk: usize,
        mother: usize,
    ) -> Option<usize> {
        let g = &l.gauge;
        let (u, uc, rb, rr) = (g.u, g.uc, g.wood(), twig(g.u));
        let x = |d: f64| l.trunk() + f64::from(p.side) * d;
        let own: Vec<&Perch> = r.perches.iter().filter(|q| !q.added).collect();
        let more = r.perches.iter().any(|q| q.added && q.id.is_some());
        let last = own.iter().rposition(|q| q.id.is_some() || more);
        if last.is_none() && !r.central {
            return None;
        }
        let mut pts = Vec::new();
        for (j, q) in own.iter().enumerate().take(last.map_or(0, |n| n + 1)) {
            let y = q.y;
            if q.last {
                let up = if q.alone { 1.6 * u } else { g.drop * 0.5 };
                pts.extend([
                    pt(x(q.x - 9. * u), y + up + rr),
                    thick(x(q.x - u), y + rr, rr),
                    thick(x(q.x + g.nest), y + rr, rr),
                    thick(x(q.x + g.end + 1.), y + rr - 0.4, rr * 0.8),
                    pt(x(q.x + g.end + 4. * u), y - 1.8 * u),
                ]);
            } else {
                pts.extend([
                    thick(x(q.x - 5. * u), y + g.drop + rr, rr * 1.35),
                    thick(x(q.x + g.nest), y + g.drop + rr, rr * 1.2),
                ]);
                if Some(j) == last {
                    pts.push(thick(
                        x(q.x + g.end + 1.5 * u),
                        y + g.drop + rr - 1.4 * u,
                        0.5,
                    ));
                }
            }
        }
        Some(if r.central {
            let all: Vec<Pt> = base.iter().copied().chain(pts).collect();
            self.limb(Some(trunk), &all, 3.6 * u, 0.5, 2.2 * u)
        } else {
            let turn = if r.y > p.yc { 3.2 } else { -1. };
            let mut all = vec![
                pt(x(p.dc + uc), p.yc + rb + 0.4),
                pt(x(p.fork - uc), p.yc + rb + turn * u),
            ];
            all.extend(pts);
            self.limb(Some(mother), &all, 1.9 * u, 0.5, 0.7 * u)
        })
    }

    /// The twigs of a row, their leaves, and who sits there.
    fn perches(&mut self, l: &Layout, p: &Part, r: &Row, group: Option<&Group>, limb: usize) {
        let g = &l.gauge;
        let (u, rr) = (g.u, twig(g.u));
        let x = |d: f64| l.trunk() + f64::from(p.side) * d;
        let mut end = r.perches.iter().find(|q| q.last);
        for q in &r.perches {
            let Some(id) = &q.id else { continue };
            let y = q.y;
            self.key = format!("{}:{id}", p.id);
            if group.is_some_and(|g| g.workers.contains(id)) {
                let nest = Nest {
                    x: x(q.x + g.nest),
                    y: y + 0.5,
                    size: u,
                    inside: g.inside,
                };
                self.plan.seats.insert(
                    id.clone(),
                    Seat {
                        x: x(q.x),
                        y,
                        dir: p.side,
                        size: u,
                        role: Role::Worker,
                        nest: Some(nest),
                        folded: false,
                    },
                );
                self.plan.names.push(Name {
                    id: id.clone(),
                    x: x(q.x + g.nest * 0.55),
                    row: (even(y + g.name) / 2.) as i32,
                    most: (p.pace + p.ease - 1.5) as i32,
                    plate: false,
                    first: false,
                });
            }
            let mut on = limb;
            if q.added {
                let mut pts = Vec::new();
                if let Some(e) = end {
                    let up = if e.alone { 1.6 * u } else { g.drop * 0.5 };
                    pts.extend([
                        pt(x(e.x - 9. * u), e.y + up + rr),
                        pt(x(e.x - 3. * u), e.y + g.drop + rr),
                        pt(x(e.x + g.nest), e.y + g.drop + rr),
                    ]);
                }
                pts.extend([
                    pt(x(q.x - 9. * u), y + g.drop * 0.6 + rr),
                    thick(x(q.x - u), y + rr, rr),
                    thick(x(q.x + g.nest), y + rr, rr),
                    thick(x(q.x + g.end + 1.), y + rr - 0.4, rr * 0.8),
                    pt(x(q.x + g.end + 4. * u), y - 1.8 * u),
                ]);
                on = self.limb(Some(limb), &pts, 1.3 * u, 0.5, 0.5 * u);
                end = Some(q);
            } else if !q.last {
                let pts = [
                    pt(x(q.x - 13. * u), y + g.drop + rr),
                    pt(x(q.x - 8. * u), y + g.drop * 0.55 + rr),
                    thick(x(q.x - 3. * u), y + rr, rr),
                    thick(x(q.x + g.nest), y + rr, rr),
                    thick(x(q.x + g.end), y + rr - 0.5, rr * 0.8),
                    pt(x(q.x + g.end + 2.5 * u), y - 1.5 * u),
                ];
                on = self.limb(Some(limb), &pts, 1.1 * u, 0.45, 0.5 * u);
            }
            let (out, rx, ry) = if q.last || q.added {
                (3., 7., 4.6)
            } else {
                (1.5, 4.5, 3.)
            };
            let tip = (x(q.x + g.end + out * u), y - 0.5 * u);
            self.tuft(on, tip, (rx * u, ry * u), false);
            self.key.clone_from(&p.id);
        }
    }
}

/// Half the wood under a worker.
fn twig(u: f64) -> f64 {
    (1.15 * u).max(0.7)
}

impl Plan {
    /// The drawing of a layout. Somebody the layout seats and `who` does not have leaves its perch
    /// empty.
    pub(crate) fn new(layout: &Layout, who: &Who) -> Self {
        let g = &layout.gauge;
        let mut grower = Grower {
            plan: Self {
                w: layout.w,
                h: layout.h,
                size: g.u,
                lead_size: g.ul,
                folded: layout.folded,
                moon: layout.moon,
                seats: HashMap::new(),
                names: Vec::new(),
                outside: Vec::new(),
                half: g.half,
                limbs: Vec::new(),
                tufts: Vec::new(),
                ribbons: Vec::new(),
                stumps: Vec::new(),
                owners: vec![String::new()],
                buds: HashMap::new(),
                solid: Vec::new(),
            },
            key: String::new(),
            keyed: String::new(),
            rank: 0,
            owner: 0,
        };
        let trunk = grower.stem(layout, who);
        for p in &layout.parts {
            let group = who.groups.iter().find(|q| q.id == p.id);
            grower.bough(layout, p, group, trunk);
        }
        for d in &layout.leafy {
            grower.own(&d.key);
            grower.leafy(d, layout.trunk(), trunk);
        }
        let mut plan = grower.plan;
        for c in layout.cuts.iter().filter(|c| layout.shows(c)) {
            let (r, long) = g.stump(layout.folded, c.age);
            plan.stumps.push(Stump {
                y: c.y,
                side: c.side,
                age: c.age,
                r,
                long,
            });
        }
        let members = who
            .groups
            .iter()
            .flat_map(|g| g.coordinator.iter().chain(&g.workers));
        plan.outside = who
            .leads
            .iter()
            .chain(members)
            .filter(|id| !plan.seats.contains_key(*id))
            .cloned()
            .collect();
        plan.names.sort_by_key(|n| !n.first);
        plan.solid = plan.carve();
        plan
    }

    /// Where wood and scarves are, as they are painted.
    fn carve(&self) -> Vec<u8> {
        let (cols, rows) = (self.w, self.h);
        let mut solid = vec![0; (cols * rows).max(0) as usize];
        let mut fill = |what: u8, x: (f64, f64), y: (f64, f64)| {
            // What is out of the window is nowhere.
            let seen = |v: (f64, f64), most: i32| {
                (v.0.floor() as i32).max(0)..(v.1.floor() as i32 + 1).min(most)
            };
            for row in seen(y, rows) {
                for col in seen(x, cols) {
                    solid[(row * cols + col) as usize] = what;
                }
            }
        };
        for limb in &self.limbs {
            let reach = if limb.trunk { 9. } else { 3.5 + limb.flare };
            let mut along = 0.;
            for q in limb.points.windows(2) {
                let ([ax, ay, ra], [bx, by, rb]) = (q[0], q[1]);
                let long = (bx - ax).hypot(by - ay);
                let steps = long.ceil().max(1.);
                let mut n = 0.;
                while n <= steps {
                    let t = n / steps;
                    let flare = limb.flare * (-(along + long * t) / reach).exp();
                    let r = lerp(ra, rb, t) + flare + 0.3;
                    let (x, y) = (lerp(ax, bx, t), lerp(ay, by, t));
                    fill(1, (x - r * 0.7, x + r * 0.7), (y - r * 0.7, y + r * 0.7));
                    fill(1, (x, x), (y - r, y + r));
                    fill(1, (x - r, x + r), (y, y));
                    n += 1.;
                }
                along += long;
            }
        }
        for r in &self.ribbons {
            let points = &self.limbs[r.on].points;
            let near =
                |a: &&[f64; 3], b: &&[f64; 3]| (a[0] - r.x).abs().total_cmp(&(b[0] - r.x).abs());
            if let Some([x, y, thick]) = points.iter().min_by(near) {
                // Its band, then the two ends that hang.
                let wide = 1.7 * r.u + 2.5;
                fill(
                    2,
                    (x - wide, x + wide),
                    (y - thick, y + thick + 3. * r.u + 1.),
                );
            }
        }
        solid
    }

    /// How badly these characters are placed: 1 for each on wood, more on a scarf. Then how many touch some
    /// at all.
    pub(crate) fn on_wood(&self, x: i32, row: i32, wide: i32) -> (usize, usize) {
        let at = |x: i32, y: i32| {
            let at = usize::try_from(y * self.w + x).ok();
            at.and_then(|at| self.solid.get(at)).copied().unwrap_or(0)
        };
        let cols = x.max(0)..(x + wide).min(self.w);
        let both = cols.map(|x| (at(x, row * 2), at(x, row * 2 + 1)));
        both.fold((0, 0), |(all, some), (up, low)| {
            let bad = match (up.min(low), up.max(low)) {
                (0, _) => 0,
                (_, 2) => 4,
                _ => 1,
            };
            (all + bad, some + usize::from(up.max(low) > 0))
        })
    }

    /// Where the bud of a new bough shows: its feet, and the side it grows to.
    pub(crate) fn bud(&self, group: &str) -> Option<(f64, f64, i32)> {
        self.buds.get(group).copied()
    }
}
