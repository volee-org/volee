//! What is behind the tree: the sky, the moon and the hills. It is painted once for a window.

use super::super::paint::{Fineness, Ink, hash, mix, round};
use super::layout::Moon;

const BAYER: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
/// Flat bands of the sky, from the top to the hills.
const BANDS: i32 = 13;

/// Where they are on the disc, and their size, against its radius.
const CRATERS: [(f64, f64, f64); 9] = [
    (-0.3, 0.15, 0.2),
    (0.25, -0.35, 0.15),
    (0.3, 0.4, 0.24),
    (-0.15, -0.5, 0.1),
    (-0.55, -0.2, 0.08),
    (0.05, 0.05, 0.09),
    (-0.05, 0.62, 0.1),
    (0.62, 0.02, 0.09),
    (-0.6, 0.45, 0.07),
];

/// The night without its tree.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Night {
    pub(super) w: i32,
    pub(super) h: i32,
    pub(super) fine: Fineness,
    pub(super) dawn: f64,
    pub(super) moon: Moon,
    pub(super) px: Vec<Ink>,
    /// The bright stars, in steps.
    pub(super) stars: Vec<(i32, i32)>,
}

struct Easel {
    px: Vec<Ink>,
    k: i32,
    w: i32,
    h: i32,
    /// The size in steps, then against the 190 columns the scene was drawn for.
    cols: f64,
    high: f64,
    wide: f64,
    dawn: f64,
    sky: [Ink; 3],
    stars: Vec<(i32, i32)>,
}

impl Night {
    /// `w` and `h` in steps.
    pub(super) fn new(w: i32, h: i32, fine: Fineness, dawn: f64, moon: Moon) -> Self {
        let k = fine.grain();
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
            px: vec![0; (w * k * h * k) as usize],
            k,
            w: w * k,
            h: h * k,
            cols: f64::from(w),
            high: f64::from(h),
            wide: (f64::from(w) / 190.).min(1.25),
            dawn,
            sky,
            stars: Vec::new(),
        };
        e.sky();
        e.stars(moon);
        e.moon(moon);
        e.hills();
        Self {
            w: e.w,
            h: e.h,
            fine,
            dawn,
            moon,
            px: e.px,
            stars: e.stars,
        }
    }
}

impl Easel {
    fn put(&mut self, x: i32, y: i32, c: Ink) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    fn step(&mut self, x: i32, y: i32, c: Ink) {
        for j in 0..self.k {
            for i in 0..self.k {
                self.put(x * self.k + i, y * self.k + j, c);
            }
        }
    }

    fn kf(&self) -> f64 {
        f64::from(self.k)
    }

    /// Where the hills begin.
    fn horizon(&self) -> f64 {
        round(self.high * 0.8)
    }

    fn band(&self, i: i32) -> Ink {
        let q = f64::from(i) / f64::from(BANDS - 1);
        if q < 0.55 {
            mix(self.sky[0], self.sky[1], q / 0.55)
        } else {
            mix(self.sky[1], self.sky[2], (q - 0.55) / 0.45)
        }
    }

    fn band_at(&self, y: f64) -> Ink {
        self.band(((y / self.horizon() * f64::from(BANDS)) as i32).min(BANDS - 1))
    }

    fn sky(&mut self) {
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

    fn stars(&mut self, moon: Moon) {
        let (horizon, area) = (self.horizon(), self.cols * self.high);
        for i in 0..(area * 0.0045).ceil() as i32 {
            let x = hash(i * 7 + 1) * self.cols;
            let y = hash(i * 13 + 5).powf(1.3) * horizon * 0.74;
            let b = hash(i + 900);
            if (x - moon.x).hypot(y - moon.y) < moon.r * 1.7 {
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
            if b > 0.8 {
                self.step(sx, sy, c);
                if self.dawn < 0.6 {
                    self.stars.push((sx, sy));
                }
            } else {
                self.put(sx * self.k, sy * self.k, c);
            }
            if b > 0.93 && self.dawn < 0.6 {
                let halo = mix(c, self.band(1), if self.k > 1 { 0.6 } else { 0.72 });
                for q in 0..self.k {
                    for (i, j) in [(self.k, q), (-1, q), (q, self.k), (q, -1)] {
                        self.put(sx * self.k + i, sy * self.k + j, halo);
                    }
                }
            }
        }
        // Dust, too fine for half blocks.
        if self.k > 1 {
            for i in 0..(area * 0.005).ceil() as i32 {
                let y = hash(i * 17 + 3).powf(1.2) * horizon * 1.4;
                let faint = if i % 3 == 0 { 0x7f86c0 } else { 0x4b4e80 };
                let c = mix(faint, self.band_at(y / 2.), self.dawn * 0.9);
                self.put((hash(i * 5 + 77) * f64::from(self.w)) as i32, y as i32, c);
            }
        }
    }

    /// The disc, its shade, its craters, and two flat haloes.
    fn moon(&mut self, moon: Moon) {
        let (mx, my, r) = (
            moon.x + self.dawn * 16. * self.wide,
            moon.y + self.dawn * 5. * self.wide,
            moon.r,
        );
        let craters = if self.k > 1 {
            &CRATERS[..]
        } else {
            &CRATERS[..4]
        };
        let end = (((my + r * 3.) * self.kf()) as i32).min(self.h);
        for y in 0..end {
            for x in 0..self.w {
                let dx = (f64::from(x) + 0.5) / self.kf() - mx;
                let dy = (f64::from(y) + 0.5) / self.kf() - my;
                let d = dx.hypot(dy);
                let q = (y * self.w + x) as usize;
                if d < r {
                    let check = match (self.k, (x + y) & 1) {
                        (1, _) => 0.,
                        (_, 1) => 0.035,
                        _ => -0.035,
                    };
                    let s = (dx + r * 0.28).hypot(dy + r * 0.22) / r + check;
                    let mut c = if s < 0.82 {
                        0xfff4dc
                    } else if s < 1.02 {
                        0xf1dfc9
                    } else {
                        0xcdb9c4
                    };
                    if craters
                        .iter()
                        .any(|&(a, b, size)| (dx - a * r).hypot(dy - b * r) < size * r)
                    {
                        c = if s < 0.82 { 0xe3cfc4 } else { 0xbfa9b8 };
                    }
                    self.px[q] = mix(c, self.sky[1], self.dawn * 0.55);
                } else if d < r * 1.9 {
                    let share = if d < r * 1.4 { 0.15 } else { 0.06 };
                    self.px[q] = mix(self.px[q], 0xcbb8ff, share * (1. - self.dawn));
                }
            }
        }
    }

    /// Three ranges, the far ones closest to the sky.
    fn hills(&mut self) {
        let ranges = [
            (0.70, 5., 0.035, 1., 0.42),
            (0.79, 4., 0.055, 4., 0.68),
            (0.90, 3., 0.04, 9., 0.9),
        ];
        let grain = if self.k > 1 { 1.1 } else { 2.2 };
        for (i, (base, high, wave, shift, dark)) in (0..).zip(ranges) {
            let ground = mix(0x14132a, 0x2c2550, self.dawn * 0.8);
            let c = mix(self.sky[2], ground, dark);
            let ridge = mix(c, self.sky[2], 0.22);
            for px in 0..self.w {
                let x = f64::from(px) / self.kf() / self.wide;
                let n = (x / grain) as i32;
                let tree = if i < 2 && hash(n + i * 500) > 0.45 {
                    hash(n * 3 + i) * 3. * self.wide
                } else {
                    0.
                };
                let y0 = round(
                    self.kf()
                        * (self.high * base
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
}
