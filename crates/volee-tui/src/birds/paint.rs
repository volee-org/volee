//! The brush: colours, and a small grid of square pixels on which a bird is drawn.
//!
//! Coordinates are in *steps*: one step is the width of a character, and half its height. A grid
//! has one or two pixels per step on each side ([`Fineness`]). Colours are flat, always taken from
//! a short ramp; nothing is ever blended with what lies under it.

/// A colour, `0xRRGGBB`.
pub type Ink = u32;

/// A pixel nobody painted.
pub(crate) const CLEAR: Ink = u32::MAX;

/// How many pixels stand for one step, on each side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fineness {
    /// Half blocks: one pixel per step, for any terminal.
    Half,
    /// Octants: two pixels per step, for a terminal that draws them.
    Octant,
}

impl Fineness {
    /// Pixels per step.
    pub const fn grain(self) -> i32 {
        match self {
            Self::Half => 1,
            Self::Octant => 2,
        }
    }
}

/// The Catppuccin Mocha colours the scene uses, whatever the theme: the scene is a picture.
pub(crate) mod hue {
    use super::Ink;
    pub(crate) const RED: Ink = 0x00f3_8ba8;
    pub(crate) const PEACH: Ink = 0x00fa_b387;
    pub(crate) const YELLOW: Ink = 0x00f9_e2af;
    pub(crate) const GREEN: Ink = 0x00a6_e3a1;
    pub(crate) const TEAL: Ink = 0x0094_e2d5;
    pub(crate) const SKY: Ink = 0x0089_dceb;
    pub(crate) const BLUE: Ink = 0x0089_b4fa;
    pub(crate) const LAVENDER: Ink = 0x00b4_befe;
    pub(crate) const MAUVE: Ink = 0x00cb_a6f7;
    pub(crate) const PINK: Ink = 0x00f5_c2e7;
    pub(crate) const TEXT: Ink = 0x00cd_d6f4;
    pub(crate) const SOFT: Ink = 0x00ba_c2de;
    pub(crate) const FAINT: Ink = 0x0093_99b2;
}

pub(crate) const CREAM: Ramp = [0x4a3f58, 0x9d8ba6, 0xd3c0c8, 0xf5e6df, 0xffffff];
pub(crate) const GOLD: Ramp = [0x4d3427, 0x9a6540, 0xd89a57, 0xf9d58c, 0xfff3cf];
pub(crate) const STEEL: Ramp = [0x2b2d42, 0x565a78, 0x868cab, 0xb4bbd6, 0xe9eeff];
pub(crate) const WOOD: Ramp = [0x3a2a2e, 0x5f443c, 0x8a6349, 0xb98a5c, 0xdcb27a];
/// The darkest colour: eyes and thin outlines.
pub(crate) const DARK: Ink = 0x14101f;
pub(crate) const WHITE: Ink = 0xffffff;

/// Five tones, from the outline to the light.
pub(crate) type Ramp = [Ink; 5];

/// Half away from zero for positive numbers, half up for the others: the same everywhere on a grid.
pub(crate) fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `a` with a share `t` of `b`.
pub(crate) fn mix(a: Ink, b: Ink, t: f64) -> Ink {
    let part = |s: u32| {
        let (p, q) = (f64::from((a >> s) & 255), f64::from((b >> s) & 255));
        (round(p * (1. - t) + q * t) as Ink) << s
    };
    part(16) | part(8) | part(0)
}

/// Tones of a colour: shadows lean to violet, lights to the moon.
pub(crate) fn ramp(c: Ink) -> Ramp {
    [
        mix(c, 0x150d26, 0.8),
        mix(c, 0x35235f, 0.58),
        mix(c, 0x4b357c, 0.3),
        c,
        mix(c, 0xfffaf0, 0.55),
    ]
}

/// The same hue, deeper and more saturated: the back of a swallow.
pub(crate) fn deep_ramp(c: Ink) -> Ramp {
    let v = [16, 8, 0].map(|s| f64::from((c >> s) & 255));
    let m = (v[0] + v[1] + v[2]) / 3.;
    let q = v.map(|x| round((m + (x - m) * 1.75) * 0.86).clamp(0., 255.) as Ink);
    let k = q[0] << 16 | q[1] << 8 | q[2];
    [
        mix(k, 0x150d26, 0.78),
        mix(k, 0x2a1d58, 0.56),
        mix(k, 0x2f2a75, 0.3),
        k,
        mix(c, WHITE, 0.35),
    ]
}

/// A number between 0 and 1 that depends only on `n`: the scene has no other chance than this one.
pub(crate) fn hash(n: i32) -> f64 {
    let mut n = (n.cast_unsigned() ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b);
    n ^= n >> 13;
    n = n.wrapping_mul(0xc2b2_ae35);
    f64::from(n ^ (n >> 16)) / 4_294_967_296.
}

/// What an ellipse or a stroke is painted with.
#[derive(Clone, Copy)]
pub(crate) enum Tone {
    /// One colour.
    Flat(Ink),
    /// Lit from the upper left of the screen.
    Lit(Ramp),
}

/// How an ellipse is painted.
#[derive(Clone, Copy)]
pub(crate) struct Ell {
    /// Rotation, in radians.
    pub(crate) turn: f64,
    /// 2 is an ellipse; more is a rounded box.
    pub(crate) power: f64,
    /// More light, or less.
    pub(crate) bias: f64,
    /// Paint only over these parts; empty: anywhere.
    pub(crate) only: &'static [u8],
    /// Mark what is painted as this part; 0: leave the mark.
    pub(crate) part: u8,
}

impl Default for Ell {
    fn default() -> Self {
        Self {
            turn: 0.,
            power: 2.,
            bias: 0.,
            only: &[],
            part: 0,
        }
    }
}

type P = (f64, f64);

/// A drawing: pixels, and the point that rests on the branch.
#[derive(Debug, Clone)]
pub(crate) struct Grid {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) ax: i32,
    pub(crate) ay: i32,
    /// 1 when it looks to the right, -1 to the left.
    dir: i32,
    /// Pixels per step.
    pub(crate) k: i32,
    pub(crate) px: Vec<Ink>,
    part: Vec<u8>,
    /// The tip of the beak, in steps from the anchor, before mirroring.
    pub(crate) beak: P,
    /// The top of the head, in steps from the anchor.
    pub(crate) top: f64,
}

impl Grid {
    /// An empty grid of `w` by `h` steps, anchored at `ax`, `ay`.
    pub(crate) fn new(fine: Fineness, w: i32, h: i32, ax: i32, ay: i32, dir: i32) -> Self {
        let k = fine.grain();
        let n = (w * k * h * k) as usize;
        Self {
            w: w * k,
            h: h * k,
            ax: ax * k,
            ay: ay * k,
            dir,
            k,
            px: vec![CLEAR; n],
            part: vec![0; n],
            beak: (0., 0.),
            top: 0.,
        }
    }

    pub(crate) fn fine(&self) -> bool {
        self.k > 1
    }

    /// Pixels per step, as a number to compute with.
    pub(crate) fn kf(&self) -> f64 {
        f64::from(self.k)
    }

    /// The pixel `a`, `b` from the anchor, mirrored when the bird looks to the left.
    fn at(&self, a: i32, b: i32) -> Option<usize> {
        let i = if self.dir > 0 {
            self.ax + a
        } else {
            self.ax - 1 - a
        };
        let j = self.ay + b;
        (i >= 0 && j >= 0 && i < self.w && j < self.h).then(|| (j * self.w + i) as usize)
    }

    pub(crate) fn put(&mut self, a: i32, b: i32, c: Ink) {
        if let Some(q) = self.at(a, b) {
            self.px[q] = c;
        }
    }

    /// One step, square.
    pub(crate) fn dot(&mut self, a: f64, b: f64, c: Ink) {
        let (a, b) = (round(a) as i32 * self.k, round(b) as i32 * self.k);
        for j in 0..self.k {
            for i in 0..self.k {
                self.put(a + i, b + j, c);
            }
        }
    }

    /// One pixel, placed in fractions of a step.
    pub(crate) fn pixel(&mut self, a: f64, b: f64, c: Ink) {
        let (i, j) = (
            (a * self.kf()).floor() as i32,
            (b * self.kf()).floor() as i32,
        );
        self.put(i, j, c);
    }

    /// One pixel, only over what is painted, and only over these parts when some are named.
    pub(crate) fn pixel_on(&mut self, a: f64, b: f64, c: Ink, only: &[u8]) {
        let (i, j) = (
            (a * self.kf()).floor() as i32,
            (b * self.kf()).floor() as i32,
        );
        if let Some(q) = self.at(i, j)
            && self.px[q] != CLEAR
            && (only.is_empty() || only.contains(&self.part[q]))
        {
            self.px[q] = c;
        }
    }

    /// A line one pixel wide, over what is painted.
    pub(crate) fn hair(&mut self, from: P, to: P, c: Ink, only: &[u8]) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let n = (dx.abs().max(dy.abs()) * self.kf()).ceil().max(1.);
        for i in 0..=n as i32 {
            let t = f64::from(i) / n;
            self.pixel_on(from.0 + dx * t, from.1 + dy * t, c, only);
        }
    }

    /// Paint every pixel for which `inside` answers, with the colour `tint` gives it.
    pub(crate) fn fill<R>(
        &mut self,
        inside: impl Fn(f64, f64) -> Option<R>,
        tint: impl Fn(f64, f64, R) -> Ink,
        only: &[u8],
        part: u8,
    ) {
        let mut q = 0;
        for j in 0..self.h {
            for i in 0..self.w {
                q += 1;
                let q = q - 1;
                if !only.is_empty() && !only.contains(&self.part[q]) {
                    continue;
                }
                let x = f64::from(self.dir) * (f64::from(i - self.ax) + 0.5) / self.kf();
                let y = (f64::from(j - self.ay) + 0.5) / self.kf();
                if let Some(r) = inside(x, y) {
                    self.px[q] = tint(x, y, r);
                    if part > 0 {
                        self.part[q] = part;
                    }
                }
            }
        }
    }

    /// An ellipse, or a rounded box.
    pub(crate) fn ell(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, tone: Tone, o: Ell) {
        let (sa, ca) = o.turn.sin_cos();
        let (wide, k, dir) = (rx.max(ry), self.kf(), f64::from(self.dir));
        let squash = if o.turn == 0. { wide / ry } else { 1.25 };
        self.fill(
            |x, y| {
                let (dx, dy) = (x - cx, y - cy);
                let (e, f) = ((dx * ca + dy * sa) / rx, (-dx * sa + dy * ca) / ry);
                (e.abs().powf(o.power) + f.abs().powf(o.power) <= 1.)
                    .then(|| (dx / wide, dy / wide * squash))
            },
            |x, y, (nx, ny)| match tone {
                Tone::Flat(c) => c,
                Tone::Lit(r) => {
                    // On the fine grid, one row of checkerboard between two tones.
                    let odd = ((x * k).floor() as i64 + (y * k).floor() as i64) & 1 == 1;
                    let grain = match (k > 1., odd) {
                        (false, _) => 0.,
                        (true, true) => 0.05,
                        (true, false) => -0.05,
                    };
                    let v = -nx * dir * 0.5 - ny * 0.8 + o.bias + grain;
                    r[if v > 0.6 {
                        4
                    } else if v > -0.12 {
                        3
                    } else if v > -0.58 {
                        2
                    } else {
                        1
                    }]
                }
            },
            o.only,
            o.part,
        );
    }

    /// The pale cap of a head, an ellipse: what is painted above `y`. Its lowest
    /// line is in `edge`, when there is room for more than one.
    pub(crate) fn cap(&mut self, (cx, cy): P, (rx, ry): P, y: f64, edge: Ink) {
        let (k, dir) = (self.kf(), f64::from(self.dir));
        let inside = |a: f64, b: f64| ((a - cx) / rx).powi(2) + ((b - cy) / ry).powi(2) <= 1.05;
        for q in 0..self.px.len() {
            let (i, j) = (q as i32 % self.w, q as i32 / self.w);
            let a = dir * (f64::from(i - self.ax) + 0.5) / k;
            let b = (f64::from(j - self.ay) + 0.5) / k;
            if inside(a, b) && b < y && self.px[q] != CLEAR {
                let last = b + 1. / k >= y && inside(a, b - 1. / k);
                self.px[q] = if last { edge } else { CREAM[4] };
            }
        }
    }

    pub(crate) fn poly(&mut self, pts: &[P], tint: impl Fn(f64, f64) -> Ink) {
        self.fill(
            |x, y| {
                let mut s = false;
                let mut j = pts.len() - 1;
                for (i, &(a, b)) in pts.iter().enumerate() {
                    let (c, d) = pts[j];
                    if (b > y) != (d > y) && x < (c - a) * (y - b) / (d - b) + a {
                        s = !s;
                    }
                    j = i;
                }
                s.then_some(())
            },
            |x, y, ()| tint(x, y),
            &[],
            0,
        );
    }

    /// A stroke along a line, whose width goes from `w0` to `w1`. `tint` receives how far along the
    /// stroke the pixel is, and how far under its middle.
    pub(crate) fn brush(&mut self, pts: &[P], w0: f64, w1: f64, tint: impl Fn(f64, f64) -> Ink) {
        let mut len = vec![0.];
        for i in 1..pts.len() {
            let d = (pts[i].0 - pts[i - 1].0).hypot(pts[i].1 - pts[i - 1].1);
            len.push(len[i - 1] + d);
        }
        let whole = len[len.len() - 1];
        let tot = if whole == 0. { 1. } else { whole };
        self.fill(
            |x, y| {
                (1..pts.len()).find_map(|i| {
                    let ((a, b), (c, d)) = (pts[i - 1], pts[i]);
                    let l = len[i] - len[i - 1];
                    let l = if l == 0. { 1. } else { l };
                    let t = (((x - a) * (c - a) + (y - b) * (d - b)) / (l * l)).clamp(0., 1.);
                    let (px, py) = (a + (c - a) * t, b + (d - b) * t);
                    let along = (len[i - 1] + t * l) / tot;
                    ((x - px).hypot(y - py) <= f64::midpoint(w0, (w1 - w0) * along))
                        .then_some((along, y - py))
                })
            },
            |_, _, (along, under)| tint(along, under),
            &[],
            0,
        );
    }

    /// A line one step thick: light above, dark under it on the fine grid.
    pub(crate) fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, tint: impl Fn(f64) -> Ink) {
        let (x0, y0, x1, y1) = (round(x0), round(y0), round(x1), round(y1));
        let far = (x1 - x0).abs().max((y1 - y0).abs());
        let n = if far == 0. { 1. } else { far } * self.kf();
        for i in 0..=n as i32 {
            let t = f64::from(i) / n;
            let (x, y, c) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, tint(t));
            if self.fine() {
                let (a, b) = (round(x * self.kf()) as i32, round(y * self.kf()) as i32);
                for j in 0..self.k {
                    self.put(a, b + j, mix(c, 0x1a1220, 0.3 * f64::from(j)));
                }
            } else {
                self.dot(x, y, c);
            }
        }
    }

    /// A drawing made for one pixel per step, enlarged without a new colour on the fine grid
    /// (Scale2x). A character the map does not know is not painted.
    pub(crate) fn stamp(&mut self, a: f64, b: f64, rows: &[&str], map: &[(char, Ink)]) {
        let (a, b) = (round(a) as i32 * self.k, round(b) as i32 * self.k);
        let rows: Vec<Vec<char>> = rows.iter().map(|r| r.chars().collect()).collect();
        let wide = rows.iter().map(Vec::len).max().unwrap_or(0) as i32;
        let get = |i: i32, j: i32| {
            usize::try_from(j)
                .ok()
                .and_then(|j| rows.get(j))
                .and_then(|r| usize::try_from(i).ok().and_then(|i| r.get(i)))
                .copied()
                .unwrap_or(' ')
        };
        for j in 0..rows.len() as i32 {
            for i in 0..wide {
                let (up, left) = (get(i, j - 1), get(i - 1, j));
                let (right, down) = (get(i + 1, j), get(i, j + 1));
                let corner = self.fine() && up != down && left != right;
                for y in 0..self.k {
                    for x in 0..self.k {
                        let side = if x == 0 { left } else { right };
                        let edge = if y == 0 { up } else { down };
                        let ch = if corner && side == edge {
                            side
                        } else {
                            get(i, j)
                        };
                        if let Some(&(_, c)) = map.iter().find(|(q, _)| *q == ch) {
                            self.put(a + i * self.k + x, b + j * self.k + y, c);
                        }
                    }
                }
            }
        }
    }

    /// A drawing made for the fine grid, centred on `x`, `y`.
    pub(crate) fn punch<S: AsRef<str>>(&mut self, x: f64, y: f64, rows: &[S], map: &[(char, Ink)]) {
        let wide = rows
            .iter()
            .map(|r| r.as_ref().chars().count())
            .max()
            .unwrap_or(0);
        let x = round(x * self.kf() - wide as f64 / 2.) as i32;
        let y = round(y * self.kf() - rows.len() as f64 / 2.) as i32;
        for (j, r) in rows.iter().enumerate() {
            for (i, ch) in r.as_ref().chars().enumerate() {
                if let Some(&(_, c)) = map.iter().find(|(q, _)| *q == ch) {
                    self.put(x + i as i32, y + j as i32, c);
                }
            }
        }
    }

    /// Surround what is painted with one pixel of `c`.
    pub(crate) fn outline(&mut self, c: Ink) {
        let src = self.px.clone();
        let on = |i: i32, j: i32| {
            i >= 0 && j >= 0 && i < self.w && j < self.h && src[(j * self.w + i) as usize] != CLEAR
        };
        for j in 0..self.h {
            for i in 0..self.w {
                if !on(i, j) && (on(i - 1, j) || on(i + 1, j) || on(i, j - 1) || on(i, j + 1)) {
                    self.px[(j * self.w + i) as usize] = c;
                }
            }
        }
    }

    /// Feathers on end: spikes that leave the body, one pixel wide.
    pub(crate) fn ruffle(&mut self, r: &Ramp, cx: f64, cy: f64, u: f64, beat: i32) {
        let src = self.part.clone();
        let n = round(9. + 5. * u) as i32;
        for q in 0..n {
            let shake = f64::from((q * 7 + beat * 3) % 5 - 2) * 0.04;
            let a = std::f64::consts::PI * (-1.12 + 1.24 * f64::from(q) / f64::from(n - 1)) + shake;
            let (dy, dx) = a.sin_cos();
            let mut far = 14. * u;
            while far > 0. {
                let i = ((cx + dx * far) * self.kf()).floor() as i32;
                let j = ((cy + dy * far) * self.kf()).floor() as i32;
                if self.at(i, j).is_some_and(|p| src[p] == 1) {
                    break;
                }
                far -= 0.5;
            }
            if far <= 0. {
                continue;
            }
            let long = (1.4 + f64::from((q * 5 + beat) % 3) * 0.9) * u.max(0.8);
            let mut s = 0.;
            while s <= long {
                let c = r[if s > long - 1. { 4 } else { 3 }];
                self.pixel(cx + dx * (far + s), cy + dy * (far + s), c);
                s += 0.5 / self.kf();
            }
        }
    }

    /// Fine grid only: rows of small feathers on the back (part 1), flecks on the belly (part 2).
    pub(crate) fn plumage(&mut self, back: &Ramp, until: Option<f64>) {
        if !self.fine() {
            return;
        }
        let mut q = 0;
        for j in 0..self.h {
            for i in 0..self.w {
                q += 1;
                let q = q - 1;
                let a = if self.dir > 0 {
                    i - self.ax
                } else {
                    self.ax - 1 - i
                };
                if self.px[q] == CLEAR || until.is_some_and(|x| f64::from(a) / self.kf() >= x) {
                    continue;
                }
                let m = (a + 400 + ((j >> 1) & 1) * 3) % 6;
                match self.part[q] {
                    1 => {
                        let Some(t) = back.iter().position(|c| *c == self.px[q]) else {
                            continue;
                        };
                        if t < 1 {
                            continue;
                        }
                        if j & 1 == 0 && (m == 0 || m == 4) {
                            self.px[q] = back[t - 1];
                        } else if j & 1 == 1 && m == 2 && t < 4 {
                            self.px[q] = back[t + 1];
                        }
                    }
                    2 if j % 5 == 2 && (a + 400 + j) % 6 == 0 => {
                        if let Some(t) = CREAM.iter().position(|c| *c == self.px[q]) {
                            self.px[q] = CREAM[t.saturating_sub(1).max(1)];
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
