//! The scenery: the night, the hills and the tree. It does not move, so it is painted once for a
//! window and kept.

use super::layout::{Bough, Plan};
use super::paint::{Fineness, Ink, hash, mix, round};

/// The painted scenery, one colour per pixel.
#[derive(Debug, Clone)]
pub(crate) struct Backdrop {
    pub(crate) px: Vec<Ink>,
}

const BAYER: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
/// Flat bands of the sky, from the top to the hills.
const BANDS: i32 = 13;

struct Easel<'a> {
    plan: &'a Plan,
    px: Vec<Ink>,
    /// Pixels per step, then the size in pixels.
    k: i32,
    w: i32,
    h: i32,
    /// How wide the window is, against the 190 columns the scene was drawn for.
    wide: f64,
    dawn: f64,
    sky: [Ink; 3],
}

/// Paint the scenery. `dawn` goes from 0, deep night, to 1.
pub(crate) fn paint(plan: &Plan, fine: Fineness, dawn: f64) -> Backdrop {
    let k = fine.grain();
    let (w, h) = (plan.w * k, plan.h * k);
    let sky = if dawn < 0.5 {
        let t = dawn * 2.;
        [
            mix(0x11121f, 0x1d1d3d, t),
            mix(0x1d1d38, 0x3b3160, t),
            mix(0x3d3769, 0x86587f, t),
        ]
    } else {
        let t = dawn * 2. - 1.;
        [
            mix(0x1d1d3d, 0x33406f, t),
            mix(0x3b3160, 0x75578f, t),
            mix(0x86587f, 0xe89a86, t),
        ]
    };
    let mut e = Easel {
        plan,
        px: vec![0; (w * h) as usize],
        k,
        w,
        h,
        wide: f64::from(plan.w) / 190.,
        dawn,
        sky,
    };
    e.night();
    e.stars();
    e.moon();
    e.hills();
    e.foliage();
    e.trunk();
    e.branches();
    e.perch();
    e.leaves();
    Backdrop { px: e.px }
}

impl Easel<'_> {
    fn put(&mut self, x: i32, y: i32, c: Ink) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    fn fine(&self) -> bool {
        self.k > 1
    }

    fn kf(&self) -> f64 {
        f64::from(self.k)
    }

    fn step(&mut self, x: i32, y: i32, c: Ink) {
        for j in 0..self.k {
            for i in 0..self.k {
                self.put(x * self.k + i, y * self.k + j, c);
            }
        }
    }

    /// Where the hills begin.
    fn horizon(&self) -> f64 {
        round(f64::from(self.plan.h) * 0.8)
    }

    fn band(&self, i: i32) -> Ink {
        let q = f64::from(i) / f64::from(BANDS - 1);
        if q < 0.55 {
            mix(self.sky[0], self.sky[1], q / 0.55)
        } else {
            mix(self.sky[1], self.sky[2], (q - 0.55) / 0.45)
        }
    }

    /// The band behind a height.
    fn band_at(&self, y: f64) -> Ink {
        self.band(((y / self.horizon() * f64::from(BANDS)) as i32).min(BANDS - 1))
    }

    fn checker(&self, x: i32, y: i32) -> f64 {
        match (self.fine(), (x + y) & 1) {
            (false, _) => 0.,
            (true, 1) => 0.07,
            _ => -0.07,
        }
    }

    fn night(&mut self) {
        let horizon = self.horizon();
        for y in 0..self.h {
            let v = (f64::from(y) / self.kf() / horizon).min(0.999) * f64::from(BANDS - 1);
            let f = v.fract();
            let edge = if f > 0.72 { (f - 0.72) / 0.28 } else { 0. };
            let (low, high) = (self.band(v as i32), self.band(v as i32 + 1));
            for x in 0..self.w {
                let turn = edge * 16. > f64::from(BAYER[((y & 3) * 4 + (x & 3)) as usize]);
                self.px[(y * self.w + x) as usize] = if turn { high } else { low };
            }
        }
    }

    /// No star behind a line of names.
    fn on_names(&self, y: f64) -> bool {
        self.plan.boughs.iter().any(|b| {
            let l = f64::from(self.plan.name_line(b));
            y > l - 2. && y < l + 3.
        })
    }

    fn stars(&mut self) {
        let (w, horizon) = (f64::from(self.plan.w), self.horizon());
        let (mx, my, _, clear) = self.plan.scenery.moon;
        for i in 0..(w * 0.42).ceil() as i32 {
            let x = hash(i * 7 + 1) * w;
            let y = hash(i * 13 + 5).powf(1.3) * horizon * 0.72;
            let b = hash(i + 900);
            if self.on_names(y) || (x - mx).hypot(y - my) < clear {
                continue;
            }
            let bright = if b > 0.8 {
                0xfff1d6
            } else if b > 0.4 {
                0xa9b4e8
            } else {
                0x5e6196
            };
            let c = mix(bright, self.band_at(y), self.dawn * 0.9);
            let (sx, sy) = (x as i32, y as i32);
            let (px, py) = (sx * self.k, sy * self.k);
            if b > 0.8 {
                self.step(sx, sy, c);
            } else {
                self.put(px, py, c);
            }
            if b > 0.93 && self.dawn < 0.6 {
                self.glow(sx, sy, c);
            }
        }
        if self.fine() {
            for i in 0..(w * 0.5).ceil() as i32 {
                let y = hash(i * 17 + 3).powf(1.2) * horizon * 0.7;
                if !self.on_names(y) {
                    let faint = if i % 3 == 0 { 0x7f86c0 } else { 0x4b4e80 };
                    let c = mix(faint, self.band_at(y), self.dawn * 0.9);
                    let x = (hash(i * 5 + 77) * f64::from(self.w)) as i32;
                    self.put(x, (y * self.kf()) as i32, c);
                }
            }
        }
    }

    /// Four faint pixels around the brightest stars.
    fn glow(&mut self, x: i32, y: i32, c: Ink) {
        if self.fine() {
            let c = mix(c, self.band(1), 0.6);
            for q in 0..self.k {
                for (i, j) in [(self.k, q), (-1, q), (q, self.k), (q, -1)] {
                    self.put(x * self.k + i, y * self.k + j, c);
                }
            }
        } else {
            let c = mix(c, self.band(1), 0.72);
            for (i, j) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                self.step(x + i, y + j, c);
            }
        }
    }

    /// The disc, its shade, its craters, and two flat haloes.
    fn moon(&mut self) {
        let (x0, y0, r, _) = self.plan.scenery.moon;
        let (mx, my) = (
            x0 + self.dawn * 16. * self.wide,
            y0 + self.dawn * 5. * self.wide,
        );
        let mut craters = vec![
            (-0.3, 0.15, 0.2),
            (0.25, -0.35, 0.15),
            (0.3, 0.4, 0.24),
            (-0.15, -0.5, 0.1),
        ];
        let detailed = self.fine() && r > 6.;
        if detailed {
            craters.extend([
                (-0.55, -0.2, 0.08),
                (0.05, 0.05, 0.09),
                (-0.05, 0.62, 0.1),
                (0.62, 0.02, 0.09),
                (-0.6, 0.45, 0.07),
            ]);
        }
        for y in 0..self.h {
            for x in 0..self.w {
                let dx = (f64::from(x) + 0.5) / self.kf() - mx;
                let dy = (f64::from(y) + 0.5) / self.kf() - my;
                let d = dx.hypot(dy);
                let q = (y * self.w + x) as usize;
                if d < r {
                    let s = (dx + r * 0.28).hypot(dy + r * 0.22) / r + self.checker(x, y) * 0.5;
                    let mut c = if s < 0.82 {
                        0xfff4dc
                    } else if s < 1.02 {
                        0xf1dfc9
                    } else {
                        0xcdb9c4
                    };
                    for &(a, b, size) in &craters {
                        let (cx, cy) = (dx - a * r, dy - b * r);
                        let e = cx.hypot(cy);
                        if e < size * r {
                            c = if s < 0.82 { 0xe3cfc4 } else { 0xbfa9b8 };
                        } else if detailed && size > 0.12 && e < size * r + 0.5 && cx + cy > 0.6 {
                            c = if s < 1.02 { 0xfffbf0 } else { 0xe6d5cf };
                        }
                    }
                    self.px[q] = mix(c, self.sky[1], self.dawn * 0.55);
                } else if d < r * 2.1 {
                    let share = if d < r * 1.45 { 0.15 } else { 0.06 };
                    self.px[q] = mix(self.px[q], 0xcbb8ff, share * (1. - self.dawn));
                }
            }
        }
    }

    /// Three ranges, the far ones closest to the sky.
    fn hills(&mut self) {
        let h = f64::from(self.plan.h);
        let grain = if self.fine() { 1.1 } else { 2.2 };
        let ranges = [
            (0.70, 5., 0.035, 1., 0.42),
            (0.79, 4., 0.055, 4., 0.68),
            (0.89, 3., 0.04, 9., 0.9),
        ];
        for (i, (base, high, wave, shift, dark)) in ranges.into_iter().enumerate() {
            let ground = mix(0x14132a, 0x2c2550, self.dawn * 0.8);
            let c = mix(self.sky[2], ground, dark);
            let ridge = mix(c, self.sky[2], 0.22);
            for px in 0..self.w {
                let x = f64::from(px) / self.kf() / self.wide;
                let n = (x / grain) as i32;
                let i = i as i32;
                let tree = if i < 2 && hash(n + i * 500) > 0.45 {
                    hash(n * 3 + i) * 3. * self.wide
                } else {
                    0.
                };
                let y0 = round(
                    self.kf()
                        * (h * base
                            + (x * wave + shift).sin() * high * self.wide
                            + (x * wave * 2.7 + shift * 2.).sin() * high * 0.4 * self.wide
                            - tree),
                ) as i32;
                for y in y0..self.h {
                    self.put(px, y, if y == y0 { ridge } else { c });
                }
            }
        }
    }

    /// The four greens of the leaves, from the shade to the light.
    fn green(&self, i: i32) -> Ink {
        let (night, day) = [
            (0x10181f, 0x1c2438),
            (0x16232b, 0x253148),
            (0x1d3236, 0x334857),
            (0x2b4a47, 0x4d6a69),
        ][i.clamp(0, 3) as usize];
        mix(night, day, self.dawn)
    }

    /// The five browns of the bark.
    fn bark(&self) -> [Ink; 5] {
        [
            (0x1b1420, 0x33253c),
            (0x33242f, 0x4d3848),
            (0x4f3a40, 0x6d5058),
            (0x7a5b50, 0x9a7468),
            (0xa88468, 0xd0a184),
        ]
        .map(|(a, b)| mix(a, b, self.dawn * 0.7))
    }

    fn clump(&mut self, (cx, cy): (f64, f64), (rx, ry): (f64, f64), seed: i32, dim: i32) {
        let (k, s) = (self.kf(), f64::from(seed));
        let mut y = (cy - ry - 2.).floor() as i32 * self.k;
        while f64::from(y) <= (cy + ry + 2.) * k {
            let mut x = (cx - rx - 2.).floor() as i32 * self.k;
            while f64::from(x) <= (cx + rx + 2.) * k {
                let e = ((f64::from(x) + 0.5) / k - cx) / rx;
                let f = ((f64::from(y) + 0.5) / k - cy) / ry;
                let a = f.atan2(e);
                let edge = 0.86
                    + 0.13 * (a * 5. + s).sin()
                    + 0.1 * (a * 11. + s * 3.).sin()
                    + if self.fine() {
                        0.05 * (a * 27. + s).sin()
                    } else {
                        0.
                    };
                if e.hypot(f) <= edge {
                    let leaf = hash(((x + (y >> 1)) >> 1) * 91 + (y >> 1) * 517 + seed);
                    let v = -e * 0.45 - f * 0.8 + (leaf - 0.5) * 0.8;
                    let tone = if v > 0.72 {
                        3
                    } else if v > 0.18 {
                        2
                    } else {
                        i32::from(v > -0.42)
                    };
                    let c = self.green(tone - dim);
                    self.put(x, y, c);
                }
                x += 1;
            }
            y += 1;
        }
    }

    fn foliage(&mut self) {
        let plan = self.plan;
        let u = plan.sizes.worker.u().max(0.6);
        let (lift, wide, high) = plan.scenery.leaves;
        for b in &plan.boughs {
            let Some(low) = b.leaves else { continue };
            // Behind the birds of the bough, halfway to its twigs when it has some.
            for (q, i) in [(0.85, 0), (0.7, 1), (0.5, 2), (0.27, 3)] {
                let s = b.len * q;
                if s < b.from {
                    continue;
                }
                let y = b.top(s, 1.) + low * 0.6 - if i % 2 == 1 { 9. } else { 5. } * u * lift;
                let rx = 15. * self.wide * if i == 0 { 1.05 - 0.3 } else { 1.05 } * wide;
                let ry = if i % 2 == 1 { 8. } else { 7. } * u * high;
                let seed = b.y as i32 + i * 9;
                self.clump((plan.crown.0 + b.side * s, y), (rx, ry), seed, 1);
            }
        }
        let ((tx, ly), r) = (plan.crown, plan.sizes.lead.u() * 11.);
        self.clump((tx - r * 1.1, ly - r * 0.3), (r * 1.15, r * 0.85), 3, 0);
        self.clump((tx + r * 1.15, ly - r * 0.2), (r * 1.1, r * 0.8), 8, 0);
        self.clump((tx, ly - r * 1.1), (r * 1.35, r * 0.85), 5, 1);
        self.clump((tx, ly + r * 0.2), (r * 1.6, r * 0.5), 6, 1);
    }

    fn trunk(&mut self) {
        let bark = self.bark();
        let ((tx, ly), h) = (self.plan.crown, f64::from(self.plan.h));
        for py in ly as i32 * self.k..self.h {
            let y = f64::from(py) / self.kf();
            let q = (y - ly) / (h - ly);
            let roots = if q > 0.86 {
                (q - 0.86) * 26. * self.wide
            } else {
                0.
            };
            let half = (2.6 + (6.4 - 2.6) * q) * (0.35 + 0.65 * self.wide) + roots;
            let mid = tx + (y * 0.06).sin() * 1.2 * self.wide;
            let mut x = ((mid - half) * self.kf()).floor() as i32;
            while f64::from(x) < (mid + half) * self.kf() {
                let e = ((f64::from(x) + 0.5) / self.kf() - mid) / half + self.checker(x, py);
                let g = hash(x * 31 + ((py + x * 3) >> 3) * 77);
                let tone = if e < -0.78 {
                    3
                } else if e < -0.1 {
                    if g > 0.72 { 3 } else { 2 }
                } else if e < 0.5 {
                    if g > 0.75 { 2 } else { 1 }
                } else {
                    usize::from(g > 0.8)
                };
                self.put(x, py, bark[tone]);
                x += 1;
            }
        }
    }

    /// The colour of the wood, `j` pixels under its top of `thick`.
    fn grain(&self, x: i32, j: i32, thick: i32) -> usize {
        let g = hash(if self.fine() { x >> 1 } else { x } * 17 + j * 5);
        let z = f64::from(j) / f64::from(thick);
        if j == 0 {
            if g > 0.3 { 4 } else { 3 }
        } else if j == thick - 1 {
            0
        } else if !self.fine() {
            if g > 0.6 { 2 } else { 1 }
        } else if j == 1 {
            3
        } else if z < 0.45 {
            if g > 0.5 { 2 } else { 1 }
        } else if z > 0.75 {
            usize::from(g > 0.6)
        } else if g > 0.75 {
            2
        } else {
            1
        }
    }

    fn branches(&mut self) {
        let plan = self.plan;
        let bark = self.bark();
        // The twigs first: they come from behind the wood they grow on.
        for b in plan.boughs.iter().rev() {
            if let Some(root) = b.stem {
                self.stem(b, root);
            }
            for n in (b.from * self.kf()) as i32..=(b.len * self.kf()) as i32 {
                let s = f64::from(n) / self.kf();
                let x = if b.side > 0. {
                    round((plan.crown.0 + s) * self.kf()) as i32
                } else {
                    round((plan.crown.0 - s) * self.kf()) as i32 - 1
                };
                let y = round(b.top(s, self.kf()) * self.kf()) as i32;
                let slim = b.wood + (1.4 - b.wood) * ((s - b.from) / (b.len - b.from)).max(0.);
                let fork = if b.stem.is_some() {
                    0.
                } else {
                    (1. - s / 9.).max(0.) * 3. * self.wide
                };
                let thick = (round(self.kf() * (slim + fork)) as i32).max(self.k);
                for j in 0..thick {
                    let tone = self.grain(x, j, thick);
                    self.put(x, y + j, bark[tone]);
                }
            }
        }
    }

    /// A twig leaves the wood above it: it falls, then turns to its flat part.
    fn stem(&mut self, b: &Bough, (s0, y0): (f64, f64)) {
        let bark = self.bark();
        let (s1, y1) = (b.from, b.top(b.from, self.kf()));
        let half = b.wood * 0.5 * self.kf();
        let long = ((s1 - s0).abs() + (y1 - y0).abs()) * self.kf() * 2.;
        for n in 0..=long as i32 {
            let t = f64::from(n) / long;
            // It falls first, then goes out.
            let (p, q, r) = ((1. - t) * (1. - t), 2. * t * (1. - t), t * t);
            let corner = s0 + (s1 - s0) * 0.3;
            let s = p * s0 + q * corner + r * s1;
            let y = (p * y0 + (q + r) * y1) * self.kf() + half;
            let x = (self.plan.crown.0 + b.side * s) * self.kf();
            for j in (-half).floor() as i32..=half.ceil() as i32 {
                for i in (-half).floor() as i32..=half.ceil() as i32 {
                    let (dx, dy) = (f64::from(i) + 0.5, f64::from(j) + 0.5);
                    if dx.hypot(dy) <= half {
                        let edge = (dx + dy) / half;
                        let tone = if edge < -0.7 {
                            3
                        } else if edge < 0.3 {
                            2
                        } else {
                            usize::from(edge < 0.9)
                        };
                        self.put((x + dx) as i32, (y + dy) as i32, bark[tone]);
                    }
                }
            }
        }
    }

    /// Where the lead stands: the cut top of the trunk.
    fn perch(&mut self) {
        let bark = self.bark();
        let (k, wide, (tx, ly)) = (self.k, self.wide, self.plan.crown);
        let end = (8. * wide + 4.) * self.kf();
        for i in (-end).ceil() as i32..=(end + self.kf() - 1.).floor() as i32 {
            let s = f64::from(i) / self.kf();
            let a = (if self.fine() { s - 0.25 } else { s }).abs();
            let x = (tx * self.kf() + f64::from(i)).floor() as i32;
            let y = (ly as i32 - i32::from(a > 6. * wide + 2.)) * k;
            let g = if self.fine() { hash(x >> 1) } else { 0. };
            for j in 0..k {
                self.put(x, y + j, bark[if j > 0 { 3 } else { 4 }]);
                self.put(x, y + k + j, bark[if g > 0.7 { 1 } else { 2 }]);
                if a < 7. * wide {
                    self.put(x, y + 2 * k + j, bark[usize::from(j == 0)]);
                }
            }
        }
    }

    /// A few lit leaves on the wood.
    fn leaves(&mut self) {
        let plan = self.plan;
        let (dark, mid, light) = (self.green(1), self.green(2), self.green(3));
        for b in &plan.boughs {
            for i in 0..if b.leaves.is_some() { 4 } else { 1 } * self.k {
                let seed = b.y as i32 + b.from as i32 * 7 + i * 3;
                let s = b.from + (b.len - b.from) * (0.3 + hash(seed) * 0.68);
                let x = ((plan.crown.0 + b.side * s) * self.kf()).floor() as i32;
                let y = round((b.top(s, self.kf()) + 2.) * self.kf()) as i32;
                self.put(x, y, light);
                self.put(x + 1, y + 1, mid);
                self.put(x, y + 1, mid);
                if self.fine() {
                    self.put(x + 1, y, light);
                    self.put(x + 1, y + 2, dark);
                    self.put(x + 2, y + 1, mid);
                }
            }
        }
    }
}
