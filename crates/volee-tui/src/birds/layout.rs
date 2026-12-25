//! Where everybody sits: a tree for any window, from 80x24 up, never wider than the window.
//!
//! Lengths are in steps: one character wide, half a character high.

use super::look::Size;
use super::paint::round;

/// Who sits on a branch, from the trunk to the tip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seat {
    Coordinator,
    Worker,
    Chick,
}

/// The size of each rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sizes {
    pub(crate) lead: Size,
    pub(crate) coordinator: Size,
    pub(crate) worker: Size,
    pub(crate) chick: Size,
}

/// One branch of the tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Branch {
    /// 1 to the right of the trunk, -1 to the left.
    pub(crate) side: f64,
    pub(crate) y: f64,
    pub(crate) len: f64,
}

impl Branch {
    /// The top of the wood, `s` steps from the trunk, on a grid of `k` pixels per step.
    pub(crate) fn top(&self, s: f64, k: f64) -> f64 {
        let bend = 7. * (1. - s / 15.).max(0.).powi(2);
        round(k * (self.y + bend - s / self.len * 2. + (s * 0.11 + self.y).sin() * 0.55)) / k
    }
}

/// What the scenery needs to know of the room there is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Scenery {
    /// Centre, radius, and the radius around it without stars.
    pub(crate) moon: (f64, f64, f64, f64),
    /// How thick a branch is at the trunk.
    pub(crate) wood: f64,
    /// How far the leaves are above the branch, how wide and how high a clump is.
    pub(crate) leaves: (f64, f64, f64),
}

/// A place on a branch: how far from the trunk, or nobody can see it.
pub(crate) type Place = Option<f64>;

/// The tree for one window and one flock.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Plan {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) sizes: Sizes,
    /// Where the lead stands.
    pub(crate) crown: (f64, f64),
    pub(crate) branches: Vec<Branch>,
    /// How far from a worker its nest is; 0: the bird sits in it.
    pub(crate) nest: f64,
    /// Names are this many steps under the branch.
    pub(crate) name: f64,
    /// The most characters a name may take.
    pub(crate) name_width: usize,
    pub(crate) scenery: Scenery,
    /// For each mission: its branch, and the place of each of its seats.
    pub(crate) missions: Vec<(usize, Vec<Place>)>,
}

impl Plan {
    /// The first of the two steps of the line of names of a branch.
    pub(crate) fn name_line(&self, b: &Branch) -> i32 {
        let y = (b.y + self.name) as i32;
        y + (y & 1)
    }

    /// The point `s` steps along a branch.
    pub(crate) fn on(&self, branch: usize, s: f64) -> (f64, f64) {
        let b = &self.branches[branch];
        (self.crown.0 + b.side * s, b.top(s, 1.))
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
    /// The feet of the lead, the first branch under them, one branch under another.
    crown: f64,
    under: f64,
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
        under: 18.,
        row: 34.,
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
        under: 16.,
        row: 30.,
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
        gap: 17.,
        step: 17.,
        chick_step: 12.,
        tip: 9.,
        crown: 23.,
        under: 13.,
        row: 25.,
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
        gap: 15.,
        step: 15.,
        chick_step: 9.,
        tip: 8.,
        crown: 19.,
        under: 11.,
        row: 21.,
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
        first: 8.,
        gap: 12.,
        step: 12.,
        chick_step: 6.,
        tip: 5.,
        crown: 16.,
        under: 10.,
        row: 16.,
        name: 2.,
        wood: 3.4,
        leaves: (0.8, 1.),
    },
    Tier {
        lead: 60,
        coordinator: 40,
        worker: 40,
        chick: 40,
        nest: 0.,
        first: 7.,
        gap: 7.,
        step: 7.,
        chick_step: 5.,
        tip: 4.,
        crown: 12.,
        under: 6.,
        row: 12.,
        name: 2.,
        wood: 2.6,
        leaves: (0.8, 0.8),
    },
];

/// The line at the bottom of the screen.
const FOOTER: f64 = 2.;
/// The smallest window the tree is drawn in, in characters.
pub(crate) const SMALLEST: (u16, u16) = (80, 24);

/// Plan the tree for a window of `cols` by `rows` characters. `None` when it is too small for any
/// drawing: the caller shows a list.
pub(crate) fn plan(cols: u16, rows: u16, missions: &[Vec<Seat>]) -> Option<Plan> {
    if cols < SMALLEST.0 || rows < SMALLEST.1 {
        return None;
    }
    let (w, h) = (f64::from(cols), f64::from(rows) * 2.);
    let last = TIERS.len() - 1;
    let fits = |t: &Tier| {
        let shared = share(missions, usize::MAX);
        height(t, shared.len()) <= h - FOOTER
            && shared.iter().all(|b| width(t, b, missions) <= length(t, w))
    };
    let tier = TIERS.iter().position(fits).unwrap_or(last);
    let t = &TIERS[tier];
    // At the smallest size, missions share branches when there are too many of them.
    let levels = ((h - FOOTER - t.name - 2. - t.crown - t.under) / t.row)
        .floor()
        .max(0.) as usize
        + 1;
    let shared = share(missions, levels * 2);
    Some(arrange(t, w, h, &shared, missions))
}

/// Which missions sit on each branch: one each, until there is no branch left.
fn share(missions: &[Vec<Seat>], most: usize) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for m in 0..missions.len() {
        if out.len() < most {
            out.push(vec![m]);
        } else if let Some(b) = out
            .iter_mut()
            .min_by_key(|b| b.iter().map(|&q| missions[q].len()).sum::<usize>())
        {
            b.push(m);
        }
    }
    out
}

/// How long a branch is, from the trunk to the edge of the window.
fn length(t: &Tier, w: f64) -> f64 {
    w / 2. - if t.worker < 60 { 1. } else { 2. }
}

fn height(t: &Tier, branches: usize) -> f64 {
    let levels = branches.div_ceil(2).max(1) as f64;
    t.crown + t.under + (levels - 1.) * t.row + t.name + 2.
}

/// Where the birds of a branch sit when they are as close as this size allows.
fn tight(t: &Tier, branch: &[usize], missions: &[Vec<Seat>]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut s = t.first;
    let mut before: Option<Seat> = None;
    for &seat in branch.iter().flat_map(|&m| &missions[m]) {
        s += match (before, seat) {
            (None, _) => 0.,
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
        before = Some(seat);
        out.push(s);
    }
    out
}

fn width(t: &Tier, branch: &[usize], missions: &[Vec<Seat>]) -> f64 {
    let last = branch.iter().rev().find_map(|&m| missions[m].last());
    let tip = last.map_or(0., |&seat| tip(t, seat));
    tight(t, branch, missions).last().map_or(0., |s| s + tip)
}

/// What a bird needs between itself and the end of its branch: a worker has its nest there.
fn tip(t: &Tier, seat: Seat) -> f64 {
    match seat {
        Seat::Chick => t.tip.min(9. * Size(t.chick).u()),
        Seat::Coordinator | Seat::Worker => t.tip,
    }
}

fn arrange(t: &Tier, w: f64, h: f64, shared: &[Vec<usize>], missions: &[Vec<Seat>]) -> Plan {
    let spare = (h - FOOTER - height(t, shared.len())).max(0.);
    let levels = shared.len().div_ceil(2).max(1);
    // What is left goes to the sky, then between the branches.
    let sky = (spare * 0.4).min(t.crown * 0.5).floor();
    let row = t.row + ((spare - sky) / levels as f64).min(t.row * 0.5).floor();
    let under = t.under + ((spare - sky) / levels as f64).min(t.under * 0.7).floor();
    let left = h - FOOTER - (t.crown + sky + under + (levels as f64 - 1.) * row + t.name + 2.);
    let crown = (w / 2., t.crown + sky + (left * 0.5).max(0.).floor());
    let len = length(t, w);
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
        branches: Vec::new(),
        nest: t.nest,
        name: t.name,
        name_width: ((t.step - 1.) as usize).min(16),
        scenery: Scenery {
            moon: moon(w, crown.1),
            wood: t.wood,
            leaves: (t.leaves.0, if w < 100. { 1.15 } else { 1. }, t.leaves.1),
        },
        missions: vec![(0, Vec::new()); missions.len()],
    };
    let tilt = if t.worker >= 74 { 2. } else { 0. };
    for (b, members) in shared.iter().enumerate() {
        let side = if b % 2 == 0 { -1. } else { 1. };
        let y = crown.1 + under + (b / 2) as f64 * row - if side > 0. { tilt } else { 0. };
        plan.branches.push(Branch { side, y, len });
        let tight = tight(t, members, missions);
        let seats = members.iter().flat_map(|&m| &missions[m]);
        // Birds spread along the branch, but a mission stays a group.
        let need = width(t, members, missions);
        let end = seats.clone().last().map_or(0., |&seat| tip(t, seat));
        let stretch = if need > t.first + end {
            ((len - t.first - end) / (need - t.first - end)).clamp(1., 1.3)
        } else {
            1.
        };
        let mut at = tight.iter().zip(seats).map(|(s, &seat)| {
            let s = round(t.first + (s - t.first) * stretch);
            (s + tip(t, seat) <= len + 0.5).then_some(s)
        });
        for &m in members {
            plan.missions[m] = (b, at.by_ref().take(missions[m].len()).collect());
        }
    }
    plan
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

    fn flock(missions: usize, workers: usize, chicks: usize) -> Vec<Vec<Seat>> {
        let mut one = vec![Seat::Coordinator];
        for _ in 0..workers {
            one.push(Seat::Worker);
            one.extend(vec![Seat::Chick; chicks]);
        }
        vec![one; missions]
    }

    fn seated(p: &Plan) -> usize {
        p.missions.iter().flat_map(|(_, s)| s).flatten().count()
    }

    #[test]
    fn a_window_that_is_too_small_has_no_tree() {
        assert!(plan(79, 24, &flock(1, 1, 0)).is_none());
        assert!(plan(80, 23, &flock(1, 1, 0)).is_none());
        assert!(plan(80, 24, &[]).is_some());
    }

    #[test]
    fn thirty_birds_all_sit_at_80x24() {
        let p = plan(80, 24, &flock(6, 4, 0)).expect("a plan");
        assert_eq!(seated(&p), 30);
    }

    #[test]
    fn a_dozen_birds_are_not_the_smallest_at_80x24() {
        let mut seats = flock(3, 2, 0);
        seats.push(vec![
            Seat::Coordinator,
            Seat::Worker,
            Seat::Chick,
            Seat::Chick,
        ]);
        assert_eq!(plan(80, 24, &seats).expect("a plan").sizes.worker, Size(60));
    }

    #[test]
    fn a_few_birds_are_as_big_as_they_can_be_in_a_large_window() {
        let p = plan(190, 50, &flock(4, 2, 0)).expect("a plan");
        assert_eq!(p.sizes.worker, Size(100));
        assert!(plan(190, 50, &flock(6, 4, 0)).expect("a plan").sizes.worker < Size(100));
    }

    #[test]
    fn everybody_stays_in_the_window_whatever_their_number() {
        for (cols, rows) in [(80, 24), (100, 30), (130, 40), (190, 50), (300, 80)] {
            for missions in 0..14 {
                for workers in 0..7 {
                    for chicks in 0..3 {
                        let seats = flock(missions, workers, chicks);
                        let p = plan(cols, rows, &seats).expect("a plan");
                        for (branch, places) in &p.missions {
                            for s in places.iter().flatten() {
                                let (x, y) = p.on(*branch, *s);
                                assert!(x > 2. && x < f64::from(cols) - 2., "{cols} {x}");
                                assert!(y > 4. && y <= f64::from(rows) * 2. - 4., "{rows} {y}");
                            }
                            let name = p.name_line(&p.branches[*branch]) / 2;
                            assert!(name < i32::from(rows) - 1, "a name on the bottom line");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn birds_of_a_branch_never_share_a_place() {
        let p = plan(80, 24, &flock(9, 3, 1)).expect("a plan");
        let mut all: Vec<(usize, i32)> = p
            .missions
            .iter()
            .flat_map(|(b, s)| s.iter().flatten().map(|s| (*b, *s as i32)))
            .collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n);
    }
}
