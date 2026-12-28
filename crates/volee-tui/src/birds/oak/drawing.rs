//! The pixels of a plan: the night, the hills and the tree.

use std::sync::Arc;

use super::super::paint::{Fineness, Ink, hash, mix, ramp, round};
use super::Plan;
use super::night::Night;
use super::plan::{Limb, Ribbon, Stump, Tuft};

/// The browns of the bark, from the shade to the light, at night and by day.
const BARK: [(Ink, Ink); 6] = [
    (0x1b1420, 0x33253c),
    (0x33242f, 0x4d3848),
    (0x4f3a40, 0x6d5058),
    (0x7a5b50, 0x9a7468),
    (0xa88468, 0xd0a184),
    (0xc9a27c, 0xe8c4a0),
];
/// The greens of the leaves.
const GREEN: [(Ink, Ink); 6] = [
    (0x101a22, 0x1c2438),
    (0x182b31, 0x253148),
    (0x213d3e, 0x334857),
    (0x315650, 0x4d6a69),
    (0x4b7767, 0x6d8f86),
    (0x7ba286, 0xa3c4a2),
];
/// The pale wood of a fresh cut.
const HEART: [Ink; 4] = [0x8a5f3f, 0xc08d58, 0xe9c78f, 0xf6e2b6];

/// No limb, no tuft.
pub(super) const NONE: i16 = -1;

/// What a change needs to know of the wood and the leaves.
#[derive(Debug, Clone, Default)]
pub(super) struct Wood {
    /// The limb each pixel is part of, how near its axis, and how far from the trunk along it.
    pub(super) limb: Vec<i16>,
    pub(super) near: Vec<f32>,
    pub(super) along: Vec<f32>,
    /// The tuft that was painted last there, and the ribbon, counted from 1.
    pub(super) tuft: Vec<i16>,
    pub(super) ribbon: Vec<u16>,
    /// Whether leaves show there.
    leaf: Vec<bool>,
    /// By limb: whose it is.
    pub(super) limbs: Vec<usize>,
    /// By tuft: whose it is, and how far from the trunk it hangs.
    pub(super) tufts: Vec<(usize, f32)>,
    /// By ribbon: whose it is.
    pub(super) ribbons: Vec<usize>,
    pub(super) owners: Vec<String>,
}

/// A painted plan.
#[derive(Debug, Clone)]
pub(crate) struct Drawing {
    /// Its size in pixels.
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) fine: Fineness,
    /// The backdrop, one colour per pixel, row by row.
    pub(crate) px: Vec<Ink>,
    /// The bright stars, in steps: they may twinkle where [`Drawing::is_sky`].
    pub(crate) stars: Vec<(i32, i32)>,
    /// The middle of the trunk, in columns: where a [`super::Wave`] starts.
    pub(crate) trunk: f64,
    pub(super) wood: Wood,
    night: Arc<Night>,
}

impl Drawing {
    /// Paint a plan. `dawn` goes from 0, deep night, to 1. With `before`, a drawing of the same
    /// window, the sky is taken from it.
    pub(crate) fn new(plan: &Plan, fine: Fineness, dawn: f64, before: Option<&Self>) -> Self {
        let k = fine.grain();
        let (w, h) = (plan.w * k, plan.h * k);
        let night = before
            .map(|b| &b.night)
            .filter(|n| (n.w, n.h, n.fine, n.dawn, n.moon) == (w, h, fine, dawn, plan.moon))
            .map_or_else(
                || Arc::new(Night::new(plan.w, plan.h, fine, dawn, plan.moon)),
                Arc::clone,
            );
        let n = (w * h) as usize;
        let mut b = Brush {
            plan,
            k,
            kf: f64::from(k),
            w,
            h,
            px: night.px.clone(),
            tone: vec![0; n],
            bark: BARK.map(|(a, b)| mix(a, b, dawn * 0.7)),
            green: GREEN.map(|(a, b)| mix(a, b, dawn)),
            wood: Wood {
                limb: vec![NONE; n],
                near: vec![9.; n],
                along: vec![0.; n],
                tuft: vec![NONE; n],
                ribbon: vec![0; n],
                leaf: vec![false; n],
                limbs: plan.limbs.iter().map(|b| b.owner).collect(),
                tufts: Vec::new(),
                ribbons: plan
                    .ribbons
                    .iter()
                    .map(|r| plan.limbs[r.on].owner)
                    .collect(),
                owners: plan.owners.clone(),
            },
        };
        let mut order: Vec<usize> = (0..plan.tufts.len()).collect();
        order.sort_by_key(|&i| !plan.tufts[i].dim);
        for i in order {
            b.tuft(i, &plan.tufts[i]);
        }
        let bases = b.limbs();
        b.light();
        for s in &plan.stumps {
            b.stump(s);
        }
        b.sprigs();
        for (i, r) in (1..).zip(&plan.ribbons) {
            b.ribbon(i, r);
        }
        let tufts = plan.tufts.iter().map(|t| {
            let (base, len) = &bases[t.on];
            let points = &plan.limbs[t.on].points;
            let far = |i: usize| (points[i][0] - t.at.0).hypot(points[i][1] - t.at.1);
            let near = (0..points.len()).min_by(|&a, &b| far(a).total_cmp(&far(b)));
            (t.owner, (base + len[near.unwrap_or(0)]) as f32)
        });
        b.wood.tufts = tufts.collect();
        Self {
            w,
            h,
            fine,
            px: b.px,
            stars: night.stars.clone(),
            trunk: f64::from(plan.w) / 2.,
            wood: b.wood,
            night,
        }
    }

    fn at(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    /// Whether this pixel is wood: the light of a lamp falls on it.
    pub(crate) fn is_wood(&self, x: i32, y: i32) -> bool {
        self.at(x, y).is_some_and(|q| self.wood.limb[q] != NONE)
    }

    /// Whether this pixel is a scarf.
    #[cfg(test)]
    pub(crate) fn is_scarf(&self, x: i32, y: i32) -> bool {
        self.at(x, y).is_some_and(|q| self.wood.ribbon[q] != 0)
    }

    /// Whether this pixel is leaves.
    pub(crate) fn is_leaf(&self, x: i32, y: i32) -> bool {
        self.at(x, y)
            .is_some_and(|q| self.wood.limb[q] == NONE && self.wood.leaf[q])
    }

    /// Whether nothing of the tree is on this pixel.
    pub(crate) fn is_sky(&self, x: i32, y: i32) -> bool {
        !self.is_wood(x, y) && !self.is_leaf(x, y)
    }
}

struct Brush<'a> {
    plan: &'a Plan,
    /// Pixels per step, then the size in pixels.
    k: i32,
    kf: f64,
    w: i32,
    h: i32,
    px: Vec<Ink>,
    /// The tone of the bark, before the light falls on it.
    tone: Vec<u8>,
    bark: [Ink; 6],
    green: [Ink; 6],
    wood: Wood,
}

/// The tone of the trunk, `e` from its left edge to its right one, `g` a noise.
fn trunk_tone(e: f64, g: f64) -> u8 {
    let pick = |over: f64, a: u8, b: u8| if g > over { a } else { b };
    if e < -0.72 {
        pick(0.3, 4, 3)
    } else if e < -0.35 {
        pick(0.62, 3, 2)
    } else if e < 0.25 {
        if g > 0.78 { 3 } else { pick(0.25, 2, 1) }
    } else if e < 0.62 {
        pick(0.7, 2, 1)
    } else {
        pick(0.82, 1, 0)
    }
}

/// The tone of a limb, `v` from its lower side to its upper one.
fn limb_tone(v: f64, g: f64) -> u8 {
    let pick = |over: f64, a: u8, b: u8| if g > over { a } else { b };
    if v > 0.7 {
        pick(0.35, 4, 3)
    } else if v > 0.3 {
        if g > 0.8 { 4 } else { pick(0.3, 3, 2) }
    } else if v > -0.25 {
        pick(0.82, 3, 2)
    } else if v > -0.62 {
        pick(0.75, 2, 1)
    } else {
        pick(0.85, 1, 0)
    }
}

impl Brush<'_> {
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    fn put(&mut self, x: i32, y: i32, c: Ink) {
        if let Some(q) = self.at(x, y) {
            self.px[q] = c;
        }
    }

    /// The middle of a pixel, in steps.
    fn mid(&self, x: i32) -> f64 {
        (f64::from(x) + 0.5) / self.kf
    }

    /// The pixels from `a` to `b`, in steps, inside of a side of `n`.
    fn span(&self, a: f64, b: f64, n: i32) -> std::ops::RangeInclusive<i32> {
        ((a * self.kf).floor() as i32).max(0)..=((b * self.kf).floor() as i32).min(n - 1)
    }

    fn leaf(&mut self, tuft: usize, x: i32, y: i32, tone: usize) {
        if let Some(q) = self.at(x, y) {
            self.px[q] = self.green[tone];
            self.wood.leaf[q] = true;
            self.wood.tuft[q] = tuft as i16;
        }
    }

    /// A dark cloud, then leaves of a few pixels, lit from the upper left.
    fn tuft(&mut self, index: usize, t: &Tuft) {
        let ((x, y), (rx, ry), sd) = (t.at, t.r, t.seed);
        let lobes: [(f64, f64, f64); 9] = std::array::from_fn(|i| {
            let i = i as i32;
            let a = f64::from(i) / 9. * std::f64::consts::TAU + hash(sd + i) * 0.5;
            let q = 0.55 + hash(sd * 3 + i) * 0.12;
            (
                x + a.cos() * rx * q,
                y + a.sin() * ry * q,
                (rx.min(ry) * (0.48 + hash(sd + i * 9) * 0.22)).powi(2),
            )
        });
        let inside = |a: f64, b: f64| {
            let (e, g) = ((a - x) / rx, (b - y) / ry);
            e * e + g * g < 0.5
                || lobes
                    .iter()
                    .any(|&(p, q, r)| (a - p) * (a - p) + (b - q) * (b - q) < r)
        };
        for py in self.span(y - ry * 1.3, y + ry * 1.3, self.h) {
            for px in self.span(x - rx * 1.3, x + rx * 1.3, self.w) {
                if inside(self.mid(px), self.mid(py)) {
                    self.leaf(index, px, py, 0);
                }
            }
        }
        let n = round(rx * ry * 1.15) as i32;
        let mut leaves: Vec<(f64, f64, i32)> = (0..n)
            .map(|i| {
                (
                    hash(sd * 11 + i * 2) * 2. - 1.,
                    hash(sd * 17 + i * 2 + 1) * 2. - 1.,
                    i,
                )
            })
            .collect();
        leaves.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (e, g, i) in leaves {
            let (a, b) = (x + e * rx * 1.12, y + g * ry * 1.12);
            if !inside(a, b) {
                continue;
            }
            let v = -e * 0.4 - g * 0.75 + (hash(sd + i * 7) - 0.5) * 0.7 + 0.12;
            let tone: usize = if v > 0.85 {
                5
            } else if v > 0.5 {
                4
            } else if v > 0.1 {
                3
            } else if v > -0.35 {
                2
            } else {
                1
            };
            let tone = tone.saturating_sub(if t.dim { 2 } else { 0 }).max(1);
            let (a, b) = (round(a * self.kf) as i32, round(b * self.kf) as i32);
            let side = if hash(sd + i) > 0.5 { 1 } else { -1 };
            if self.k == 1 {
                // One pixel is a whole leaf: its shade would hide the others.
                self.leaf(index, a, b, tone);
                if hash(i + sd * 5) > 0.7 {
                    self.leaf(index, a + side, b, tone);
                }
                continue;
            }
            self.leaf(index, a, b, tone);
            self.leaf(index, a + side, b, tone);
            self.leaf(index, a + side.min(0), b + 1, tone - 1);
            if hash(i + sd * 5) > 0.5 {
                self.leaf(index, a + side * 2, b - 1, tone);
            }
        }
    }

    /// Every limb, and for each how far from the trunk it starts and the length to each point.
    fn limbs(&mut self) -> Vec<(f64, Vec<f64>)> {
        let mut bases: Vec<(f64, Vec<f64>)> = Vec::with_capacity(self.plan.limbs.len());
        let plan = self.plan;
        for (n, b) in plan.limbs.iter().enumerate() {
            let p = &b.points;
            let mut len = vec![0.];
            for q in p.windows(2) {
                len.push(len[len.len() - 1] + (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1]));
            }
            let parent = b.parent.map(|i| &plan.limbs[i]);
            let base = match b.parent {
                Some(i) if !plan.limbs[i].trunk => {
                    let far = |q: &[f64; 3]| (q[0] - p[0][0]).hypot(q[1] - p[0][1]);
                    let points = &plan.limbs[i].points;
                    let near = (0..points.len())
                        .min_by(|&a, &b| far(&points[a]).total_cmp(&far(&points[b])));
                    bases[i].0 + bases[i].1[near.unwrap_or(0)]
                }
                _ => 0.,
            };
            // Wood hides under what carries it where it starts.
            let sunk = match parent {
                None => None,
                Some(q) if q.trunk => Some(plan.half * 1.5),
                Some(_) => Some(2.),
            };
            self.limb(n as i16, b, base, &len, sunk);
            bases.push((base, len));
        }
        bases
    }

    fn limb(&mut self, n: i16, b: &Limb, base: f64, len: &[f64], sunk: Option<f64>) {
        let reach = if b.trunk { 9. } else { 3.5 + b.flare };
        let flare = |s: f64| b.flare * (-s / reach).exp();
        for (i, q) in b.points.windows(2).enumerate() {
            let ([ax, ay, ra], [bx, by, rz]) = (q[0], q[1]);
            let l = if len[i + 1] > len[i] {
                len[i + 1] - len[i]
            } else {
                1e-6
            };
            let most = ra.max(rz) + flare(len[i]) + 0.5;
            let (tx, ty) = ((bx - ax) / l, (by - ay) / l);
            for py in self.span(ay.min(by) - most, ay.max(by) + most, self.h) {
                for px in self.span(ax.min(bx) - most, ax.max(bx) + most, self.w) {
                    let (x, y) = (self.mid(px) - ax, self.mid(py) - ay);
                    let t = ((x * tx + y * ty) / l).clamp(0., 1.);
                    let (dx, dy) = (x - (bx - ax) * t, y - (by - ay) * t);
                    // Nothing is thicker than `most`: most pixels stop here.
                    let d2 = dx * dx + dy * dy;
                    if d2 > most * most {
                        continue;
                    }
                    let s = len[i] + t * l;
                    let r = ra + (rz - ra) * t + flare(s);
                    let part = d2.sqrt() / r;
                    let d = part + sunk.map_or(0., |k| (1. - s / k).max(0.) * 0.6);
                    let k = (py * self.w + px) as usize;
                    if part > 1. || d >= f64::from(self.wood.near[k]) {
                        continue;
                    }
                    self.wood.near[k] = d as f32;
                    self.wood.limb[k] = n;
                    self.wood.along[k] = (base + s) as f32;
                    // Long streaks that follow the limb, light from the upper left.
                    let c = round((-dx * ty + dy * tx) * 2.);
                    let streak = ((s * 2. + c * 3.) / if b.trunk { 9. } else { 6. }).floor();
                    let g = hash(
                        (c as i32 + 90) * 31 + (streak as i32 + 500) * 77 + b.seed.wrapping_mul(13),
                    );
                    self.tone[k] = if b.trunk {
                        let q = trunk_tone(dx / r, g);
                        if r < 3. && q == 4 && g > 0.8 { 3 } else { q }
                    } else {
                        let v = -(dx * 0.5 + dy * 0.85) / r;
                        if r >= 1. {
                            limb_tone(v, g)
                        } else if v > 0.1 {
                            4
                        } else if v > -0.45 {
                            3
                        } else {
                            1
                        }
                    };
                }
            }
        }
    }

    /// A line of light on what faces the sky, darkness under a joint.
    fn light(&mut self) {
        for y in 0..self.h {
            for x in 0..self.w {
                let k = (y * self.w + x) as usize;
                let on = self.wood.limb[k];
                if on == NONE {
                    continue;
                }
                let above = if y == 0 {
                    NONE
                } else {
                    self.wood.limb[k - self.w as usize]
                };
                let trunk = |n: i16| self.plan.limbs[n as usize].trunk;
                let mut q = self.tone[k];
                if !trunk(on) && above == NONE {
                    q = q.max(if hash(x >> 1) > 0.25 { 4 } else { 3 });
                } else if above != NONE
                    && above != on
                    && !trunk(above)
                    && trunk(on)
                    && self.wood.near[k] > 0.5
                {
                    q = 0;
                }
                self.px[k] = self.bark[usize::from(q)];
            }
        }
    }

    fn on_trunk(&self, k: usize) -> bool {
        let n = self.wood.limb[k];
        n != NONE && self.plan.limbs[n as usize].trunk
    }

    /// A closed mission leaves its bough cut short: pale wood and its rings. One closing later it is
    /// shorter and brown; then the bark closes over a knot.
    fn stump(&mut self, c: &Stump) {
        let (r, l, s) = (c.r, c.long, c.side);
        let (kf, side) = (self.kf, f64::from(s));
        let y0 = round(c.y * kf) as i32;
        let half = f64::from(self.plan.w) / 2.;
        let mut x = round(half * kf) as i32;
        while self.at(x + s, y0).is_some_and(|k| self.on_trunk(k)) {
            x += s;
        }
        if c.age > 1 {
            let old = c.age > 2;
            let (a, b) = if old {
                (r * 0.95, r * 1.3)
            } else {
                (r * 1.3, r * 1.8)
            };
            // The ellipse is as large on any grid.
            let (a, b) = (a * kf / 2., b * kf / 2.);
            let x0 = round((half * kf + f64::from(x) * 1.4) / 2.4) as i32;
            for dy in -(b.ceil() as i32)..=b.ceil() as i32 {
                for dx in -(a.ceil() as i32)..=a.ceil() as i32 {
                    let d = (f64::from(dx) / a).hypot(f64::from(dy) / b);
                    let Some(k) = self.at(x0 + dx, y0 + dy) else {
                        continue;
                    };
                    if d > 1. || !self.on_trunk(k) {
                        continue;
                    }
                    let tone = if old {
                        if d < 0.45 {
                            1
                        } else if d < 0.8 {
                            2
                        } else {
                            3
                        }
                    } else if d < 0.28 {
                        0
                    } else if d < 0.52 {
                        3
                    } else if d < 0.74 {
                        1
                    } else if dy * 2 + dx * s < 0 {
                        4
                    } else {
                        3
                    };
                    self.px[k] = self.bark[tone];
                }
            }
            return;
        }
        let trunk = self.plan.limbs.iter().position(|b| b.trunk).unwrap_or(0) as i16;
        let (ax, ay) = (side * 0.93, -0.37);
        let (cx, cy) = (f64::from(x) / kf + ax * l, c.y + ay * l);
        let (face, reach) = (r * 0.62, r + l + 3.);
        for py in self.span(cy - reach, cy + reach + 2., self.h) {
            for px in self.span(cx - reach, cx + reach, self.w) {
                let (dx, dy) = (self.mid(px) - cx, self.mid(py) - cy);
                let t = dx * ax + dy * ay;
                let v = -dx * ay * side + dy * ax * side;
                let d = (t / face).hypot(v / r);
                let ink = if d <= 1. {
                    self.heart(d, v, r, c.age)
                } else if t < 0. && t > -l - 1.6 {
                    let g = r * (1. + 0.28 * (-t / (l + 1.6)).clamp(0., 1.).powi(2));
                    if v.abs() >= g {
                        continue;
                    }
                    self.bark[if v < -g * 0.55 {
                        4
                    } else if v < g * 0.15 {
                        3
                    } else if v < g * 0.7 {
                        2
                    } else {
                        1
                    }]
                } else {
                    continue;
                };
                let k = (py * self.w + px) as usize;
                let on = self.wood.limb[k];
                if on != NONE && !self.on_trunk(k) && !self.plan.limbs[on as usize].root {
                    continue;
                }
                self.px[k] = ink;
                if on == NONE {
                    self.wood.limb[k] = trunk;
                }
                self.wood.leaf[k] = false;
                self.wood.tuft[k] = NONE;
            }
        }
    }

    /// The pale face of a cut, `d` from its middle.
    fn heart(&self, d: f64, v: f64, r: f64, age: u32) -> Ink {
        let rim = 1. - 0.55 / r;
        let c = if d > rim {
            return self.bark[if v < 0. { 4 } else { 2 }];
        } else if r < 2.1 || self.k == 1 && r < 3.4 {
            // Too small for rings: a dark heart in pale wood.
            HEART[if d < 0.3 { 1 } else { 3 }]
        } else if d > rim * 0.8 {
            HEART[3]
        } else if d > rim * 0.58 {
            HEART[1]
        } else if d > rim * 0.27 {
            HEART[2]
        } else {
            HEART[0]
        };
        if age > 0 {
            mix(c, self.bark[2], 0.42)
        } else {
            c
        }
    }

    /// A few leaves in front, on the wood itself.
    fn sprigs(&mut self) {
        let plan = self.plan;
        for b in plan.limbs.iter().filter(|b| !b.trunk && !b.root) {
            for q in 0..3 {
                let at =
                    (0.35 + hash(b.seed.wrapping_mul(7) + q) * 0.6) * (b.points.len() - 1) as f64;
                let p = b.points[at as usize];
                let x = round(p[0] * self.kf) as i32;
                let y = round(p[1] * self.kf) as i32 + self.k - 1;
                if self.at(x, y).is_none_or(|k| self.wood.limb[k] == NONE) {
                    continue;
                }
                let marks: &[(i32, i32, usize)] = if self.k == 1 {
                    &[(0, 0, 5), (1, 0, 3)]
                } else {
                    &[
                        (0, 0, 5),
                        (1, 0, 4),
                        (1, 1, 3),
                        (0, 1, 3),
                        (2, 1, 2),
                        (1, 2, 2),
                    ]
                };
                for &(i, j, tone) in marks {
                    self.put(x + i, y + j, self.green[tone]);
                }
            }
        }
    }

    fn tie(&mut self, index: u16, x: i32, y: i32, c: Ink) {
        if let Some(q) = self.at(x, y) {
            self.px[q] = c;
            self.wood.ribbon[q] = index;
        }
    }

    /// The scarf of the coordinator, tied where the bough of its team leaves the trunk.
    fn ribbon(&mut self, index: u16, r: &Ribbon) {
        let p = &self.plan.limbs[r.on].points;
        let far = |i: usize| (p[i][0] - r.x).abs();
        let q = (1..p.len() - 1)
            .min_by(|&a, &b| far(a).total_cmp(&far(b)))
            .unwrap_or(1);
        let [x, y, thick] = p[q];
        let (tx, ty) = (p[q + 1][0] - p[q - 1][0], p[q + 1][1] - p[q - 1][1]);
        let len = tx.hypot(ty).max(1e-6);
        let tones = ramp(r.colour);
        let (long, reach) = (1.7 * r.u, thick + 3. * r.u + 1.7 * r.u);
        let mut low: Option<(i32, i32)> = None;
        for py in self.span(y - reach, y + reach, self.h) {
            for px in self.span(x - reach, x + reach, self.w) {
                let k = (py * self.w + px) as usize;
                if self.wood.limb[k] != r.on as i16 {
                    continue;
                }
                let (dx, dy) = (self.mid(px) - x, self.mid(py) - y);
                let a = (dx * tx + dy * ty) / len;
                let b = (dy * tx - dx * ty) / len * if tx < 0. { -1. } else { 1. };
                if a.abs() > long {
                    continue;
                }
                let tone = if a.abs() > long - 0.5 && self.k > 1 {
                    1
                } else if b < -thick * 0.3 {
                    4
                } else if b < thick * 0.4 {
                    3
                } else {
                    2
                };
                self.tie(index, px, py, tones[tone]);
                if low.is_none_or(|l| py > l.1) {
                    low = Some((px, py));
                }
            }
        }
        let Some((bx, by)) = low.filter(|l| l.1 > 0) else {
            return;
        };
        // Two ends that hang.
        let hang = if r.u < 0.7 {
            2
        } else {
            round(5.5 * r.u * self.kf / 2.) as i32
        };
        for (side, less) in [(-1., 0), (1., self.k)] {
            for j in 0..hang - less {
                let wide = self.k + i32::from(f64::from(j) > f64::from(hang) * 0.5 && r.u > 0.8);
                for i in 0..wide {
                    let px = round(
                        f64::from(bx) + side * (1. + f64::from(j) * 0.35) + f64::from(i) - 0.5,
                    ) as i32;
                    let tone = match (j, i) {
                        (0, _) => 1,
                        (_, 0) => 3,
                        _ => 2,
                    };
                    self.tie(index, px, by + j, tones[tone]);
                    if let Some(q) = self.at(px, by + j) {
                        self.wood.leaf[q] = false;
                    }
                }
            }
        }
    }
}
