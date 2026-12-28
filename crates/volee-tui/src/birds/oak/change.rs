//! From one drawing to the next.

use super::super::paint::{Ink, hash, round};
use super::drawing::NONE;
use super::{Drawing, Step};

/// Each pixel that differs gets one moment, and changes once: wood goes back from its tip to the
/// trunk, or grows the other way; leaves fall before their wood goes, and open after it came.
#[derive(Debug, Clone, Default)]
pub(crate) struct Change {
    ticks: Vec<Vec<(u32, Ink)>>,
    at: usize,
}

/// Ticks between the first leaves that fall and the wood under them.
const FALL: f64 = 3.;

impl Change {
    /// What a step changes, pixel by pixel. Both drawings have the same window and fineness.
    pub(crate) fn new(from: &Drawing, to: &Drawing, step: &Step) -> Self {
        let (long, reach, grows) = (step.ticks(), f64::from(step.reach()), step.grows());
        let mut ticks = vec![Vec::new(); long as usize + 1];
        // The drawing that has what changes: the old one when wood goes, the new one when it grows.
        let wood = &if grows { to } else { from }.wood;
        let changed: Vec<usize> = (0..from.px.len().min(to.px.len()))
            .filter(|&k| from.px[k] != to.px[k])
            .collect();
        // For each bough, from where to where it changes.
        let mut spans = vec![None::<(f32, f32)>; wood.owners.len()];
        for &k in &changed {
            let Ok(limb) = usize::try_from(wood.limb[k]) else {
                continue;
            };
            let (owner, l) = (wood.limbs[limb], wood.along[k]);
            if owner != 0 {
                let (a, b) = spans[owner].unwrap_or((l, l));
                spans[owner] = Some((a.min(l), b.max(l)));
            }
        }
        let share = |owner: usize, l: f32| {
            spans[owner].map_or(0., |(a, b)| {
                let long = if b > a { b - a } else { 1. };
                f64::from(((l - a) / long).clamp(0., 1.))
            })
        };
        let delays = step.delays();
        let delays: Vec<f64> = wood
            .owners
            .iter()
            .map(|o| delays.get(o).copied().map_or(0., f64::from))
            .collect();
        for k in changed {
            let h = hash((k as i32).wrapping_mul(3).wrapping_add(1));
            let limb = usize::try_from(wood.limb[k]).ok();
            let owner = limb.map_or(0, |l| wood.limbs[l]);
            let near = f64::from(wood.near[k]) * 1.4;
            let t = if wood.ribbon[k] > 0 && limb.is_none() {
                let d = delays[wood.ribbons[usize::from(wood.ribbon[k]) - 1]];
                d + h * 2. + if grows { reach + 1. } else { 0. }
            } else if owner != 0 {
                let (d, l) = (delays[owner], share(owner, wood.along[k]));
                if grows {
                    d + reach * l + near
                } else {
                    d + FALL + reach * (1. - l) - near
                }
            } else if wood.tuft[k] != NONE {
                let (owner, at) = wood.tufts[wood.tuft[k] as usize];
                let (d, l) = (delays[owner], share(owner, at));
                if grows {
                    d + reach * l + 1. + h * 5.
                } else {
                    d + (FALL + reach * (1. - l) - 1.) * (0.25 + 0.75 * h)
                }
            } else if grows {
                4f64.min(f64::from(long))
            } else {
                f64::from(long) - 1.
            };
            let t = round(t).clamp(0., f64::from(long)) as usize;
            ticks[t].push((k as u32, to.px[k]));
        }
        Self { ticks, at: 0 }
    }

    /// The pixels of the next tick, with their colour; nothing once it is over.
    pub(crate) fn tick(&mut self) -> &[(u32, Ink)] {
        self.at += 1;
        self.ticks.get(self.at - 1).map_or(&[], Vec::as_slice)
    }

    /// All that is left, at once.
    pub(crate) fn finish(&mut self) -> impl Iterator<Item = (u32, Ink)> + '_ {
        let from = self.at.min(self.ticks.len());
        self.at = self.ticks.len();
        self.ticks[from..].iter().flatten().copied()
    }

    /// Whether every pixel has changed.
    #[cfg(test)]
    pub(super) fn is_over(&self) -> bool {
        self.at >= self.ticks.len()
    }
}

/// Everything moves at once: the new drawing, birds and names included, spreads from the trunk, and
/// each character changes once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Wave {
    /// The middle of the trunk, in columns.
    pub(crate) trunk: f64,
    /// The width of the window, in columns.
    pub(crate) cols: i32,
    /// How many ticks it takes.
    pub(crate) ticks: u32,
}

impl Wave {
    /// Whether this character already shows the new drawing at tick `t`.
    pub(crate) fn passed(&self, col: i32, row: i32, t: u32) -> bool {
        let reach = f64::from(t) / f64::from(self.ticks) * (f64::from(self.cols) / 2. + 8.);
        t >= self.ticks
            || (f64::from(col) - self.trunk).abs() + hash(row * self.cols + col) * 7. < reach
    }
}
