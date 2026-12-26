//! The nest: one twig per commit, a bowl that fills from the bottom up.

use super::look::Size;
use super::paint::{CLEAR, Fineness, Grid, WOOD, hash, round};

/// How many twigs a nest can show: more commits do not change it.
pub(crate) fn full(size: Size) -> i32 {
    if size.small() { 10 } else { 18 }
}

/// How high `brood`, an egg or a hatchling, is over the wood in this nest, at most `deep`: on the
/// twigs there are under the middle of it, and on the wood when there is none.
pub(crate) fn seat(nest: &Grid, brood: &Grid, deep: f64) -> f64 {
    let painted = |g: &Grid, x: i32, y: i32| g.px[(y * g.w + x) as usize] != CLEAR;
    let middle = nest.ax - nest.k..nest.ax + nest.k;
    let top = (0..nest.ay).find(|y| middle.clone().any(|x| painted(nest, x, *y)));
    let twigs = top.map_or(0, |y| nest.ay - y);
    // A drawing may end over its anchor.
    let mut rows = (0..brood.h).rev();
    let low = rows.find(|y| (0..brood.w).any(|x| painted(brood, x, *y)));
    let under = low.map_or(0, |y| (y + 1 - brood.ay).min(0));
    (f64::from(twigs + under) / nest.kf()).min(deep)
}

/// A nest of `twigs`; `seed` gives each agent a nest of its own.
pub(crate) fn draw(fine: Fineness, size: Size, twigs: i32, seed: i32) -> Grid {
    let mini = size.0 < 50;
    let (w, h) = if mini {
        (7, 2)
    } else if size.tiny() {
        (9, 3)
    } else if size.small() {
        (11, 4)
    } else {
        (round(15. * size.u().max(1.)) as i32, 6)
    };
    let (wf, hf) = (f64::from(w), f64::from(h));
    let mut g = Grid::new(fine, w + 10, h + 12, (w + 10) >> 1, h + 6, 1);
    let full = full(size);
    let n = twigs.clamp(0, full);
    for i in 0..n {
        let row = (i * h / full).min(h - 1);
        let r = f64::from(row);
        let curve = (1. - ((hf - 1. - r) / (hf + 1.)).powi(2) * 0.82).sqrt();
        let half = round(wf / 2. * curve * (0.72 + 0.28 * r / (hf - 1.)));
        let a = hash(seed * 31 + i);
        let k = f64::from(i % 3);
        let x0 = -half + (k * half * 0.62).floor();
        let slope = if a < 0.34 {
            -1.
        } else if a < 0.67 {
            0.
        } else {
            1.
        };
        let y = -1. - r;
        let x1 = half.min(x0 + round(half * 0.95).max(4.));
        let rise = if i > 2 { slope * -0.6 } else { 0. };
        g.line(x0, y, x1, y + rise, |t| {
            WOOD[1 + ((a * 7. + t * 2.2) % 3.).floor() as usize]
        });
        if a > 0.52 && !mini {
            let (e, s) = if i % 3 < 1 {
                (-half - 1., -1.)
            } else {
                (half + 1., 1.)
            };
            g.dot(e, y - 1., WOOD[2]);
            g.dot(e + s, y - 2., WOOD[4]);
        }
    }
    let share = f64::from(n) / f64::from(full);
    if share > 0.55 {
        let mut x = 1 - (w >> 1);
        while x < w >> 1 {
            if hash(seed + x + 99) < share * 0.8 {
                let y = -1. - (share * hf).floor().min(hf - 1.);
                g.dot(f64::from(x), y, WOOD[4]);
            }
            x += 2;
        }
    }
    g.outline(0x1a1220);
    g
}
