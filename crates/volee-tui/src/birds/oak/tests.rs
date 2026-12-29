//! The tree against the prototype it comes from, then against what it promises.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::super::paint::Fineness;
use super::gauge::{Gauge, sizes};
use super::layout::Cut;
use super::seek::{Team, stack};
use super::*;

/// What the prototype drew: the layouts of its flocks at four sizes, then a mission closed, then a
/// new one.
#[derive(Deserialize)]
struct Scene {
    #[serde(rename = "scene")]
    name: String,
    cols: u16,
    rows: u16,
    steps: Vec<Drawn>,
}

#[derive(Deserialize)]
struct Drawn {
    groups: Vec<(String, u32, Vec<String>)>,
    u: f64,
    folded: bool,
    cuts: Vec<(f64, i32, u32, String)>,
    seats: BTreeMap<String, (f64, f64)>,
    names: BTreeMap<String, (f64, i32, i32)>,
    /// How many, then the sum of each number: a point that moves is seen.
    wood: (usize, f64, f64, f64),
    leaves: (usize, f64, f64, f64, f64, f64),
}

fn prototype() -> Vec<Scene> {
    serde_json::from_str(include_str!("fixtures/prototype.json")).expect("the fixture")
}

impl Drawn {
    fn who(&self) -> Who {
        Who {
            leads: vec!["lead".into()],
            groups: self
                .groups
                .iter()
                .map(|(id, ribbon, workers)| Group {
                    id: id.clone(),
                    // The prototype gives the mission and its coordinator one name.
                    coordinator: Some(id.clone()),
                    workers: workers.clone(),
                    ribbon: Some(*ribbon),
                    side: None,
                })
                .collect(),
        }
    }

    fn cuts(&self) -> Vec<Cut> {
        self.cuts
            .iter()
            .map(|(y, side, age, of)| Cut {
                y: *y,
                side: *side,
                age: *age,
                of: of.clone(),
            })
            .collect()
    }

    fn compare(&self, at: &str, l: &Layout) {
        let close = |a: f64, b: f64, by: f64| (a - b).abs() <= by;
        let plan = Plan::new(l, &self.who());
        assert_eq!(l.folded, self.folded, "{at}: folded");
        assert!(close(plan.size, self.u, 0.006), "{at}: size {}", plan.size);
        for (id, (x, y)) in &self.seats {
            let s = plan
                .seats
                .get(id)
                .unwrap_or_else(|| panic!("{at}: {id} has no seat"));
            assert!(
                close(s.x, *x, 0.02) && close(s.y, *y, 0.02),
                "{at}: {id} at {:.2} {:.2}, not {x} {y}",
                s.x,
                s.y
            );
        }
        for n in &plan.names {
            let (x, y, most) = self.names[&n.id];
            assert!(
                close(n.x, x, 0.02) && (n.row * 2, n.most) == (y, most),
                "{at}: the name of {}: {n:?}, not {x} {y} {most}",
                n.id
            );
        }
        assert_eq!(plan.names.len(), self.names.len(), "{at}: names");
        let cuts: Vec<_> = l
            .cuts
            .iter()
            .map(|c| (c.side, c.age, c.of.clone()))
            .collect();
        let there: Vec<_> = self.cuts.iter().map(|c| (c.1, c.2, c.3.clone())).collect();
        assert_eq!(cuts, there, "{at}: cuts");
        for (a, b) in l.cuts.iter().zip(&self.cuts) {
            assert!(
                close(a.y, b.0, 0.02),
                "{at}: cut of {} at {}, not {}",
                a.of,
                a.y,
                b.0
            );
        }
        let points = || plan.limbs.iter().flat_map(|b| &b.points);
        let sum = |i: usize| points().map(|p| p[i]).sum::<f64>();
        let (n, x, y, r) = self.wood;
        assert_eq!(plan.limbs.len(), n, "{at}: limbs");
        assert!(
            close(sum(0), x, 1.) && close(sum(1), y, 1.) && close(sum(2), r, 1.),
            "{at}: wood {:.1} {:.1} {:.1}, not {x} {y} {r}",
            sum(0),
            sum(1),
            sum(2)
        );
        let sum = |f: fn(&plan::Tuft) -> f64| plan.tufts.iter().map(f).sum::<f64>();
        let (n, x, y, rx, ry, seeds) = self.leaves;
        assert_eq!(plan.tufts.len(), n, "{at}: tufts");
        assert!(
            close(sum(|t| t.at.0), x, 0.5)
                && close(sum(|t| t.at.1), y, 0.5)
                && close(sum(|t| t.r.0), rx, 0.5)
                && close(sum(|t| t.r.1), ry, 0.5),
            "{at}: leaves"
        );
        assert_eq!(
            sum(|t| f64::from(t.seed)),
            seeds,
            "{at}: the noise of the leaves"
        );
    }
}

#[test]
fn a_tree_is_the_one_of_the_prototype() {
    let mut wrong = Vec::new();
    for s in prototype() {
        let mut l = None::<Layout>;
        for (i, step) in s.steps.iter().enumerate() {
            let at = format!("{} {}x{} step {i}", s.name, s.cols, s.rows);
            let next = if let Some(l) = &l {
                let steps = l.follow(&step.who());
                steps
                    .last()
                    .map_or_else(|| l.clone(), |s| s.layout().clone())
            } else {
                let mut l = Layout::grow(s.cols, s.rows, &step.who(), None).expect(&at);
                l.cuts = step.cuts();
                l
            };
            // The prototype drew everything again here, and two missions changed sides: a new one
            // now takes the place of the one that left.
            if i == 2 && next.folded && s.name == "thirty" {
                let ids = |l: &Layout| -> Vec<_> {
                    let parts = l.parts.iter();
                    parts.map(|p| (p.id.clone(), p.side, p.yc)).collect()
                };
                let was = l.as_ref().map(ids).unwrap_or_default();
                assert_eq!(ids(&next)[..was.len()], was, "{at}");
                l = Some(next);
                continue;
            }
            let test = std::panic::AssertUnwindSafe(|| step.compare(&at, &next));
            if let Err(e) = std::panic::catch_unwind(test) {
                wrong.push(e.downcast_ref::<String>().cloned().unwrap_or_default());
            }
            l = Some(next);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Flocks the prototype never had.
fn flock(leads: usize, groups: &[(bool, usize)]) -> Who {
    Who {
        leads: (0..leads).map(|i| format!("lead-{i}")).collect(),
        groups: groups
            .iter()
            .enumerate()
            .map(|(i, &(headed, n))| Group {
                id: format!("mission {i}"),
                coordinator: headed.then(|| format!("coord-{i}")),
                workers: (0..n).map(|j| format!("w-{i}-{j}")).collect(),
                ribbon: headed.then_some(0x00f5_c2e7),
                side: None,
            })
            .collect(),
    }
}

const WINDOWS: [(u16, u16); 7] = [
    (80, 23),
    (100, 29),
    (120, 39),
    (160, 45),
    (190, 49),
    (254, 77),
    (320, 90),
];

fn flocks() -> Vec<Who> {
    vec![
        Who::default(),
        flock(1, &[]),
        flock(0, &[(true, 3), (true, 2)]),
        flock(2, &[(true, 3), (true, 1), (false, 2)]),
        flock(4, &[(true, 2)]),
        flock(9, &[(true, 2), (true, 2)]),
        flock(1, &[(false, 1)]),
        flock(0, &[(false, 7)]),
        flock(1, &[(false, 4), (true, 3), (true, 0), (true, 6)]),
        flock(1, &[(true, 12)]),
        flock(3, &[(true, 5), (true, 5), (true, 5), (false, 5)]),
        flock(1, &[(true, 4); 9]),
        flock(1, &[(true, 1); 20]),
        flock(1, &[(false, 40)]),
    ]
}

/// What holds for any tree.
fn check(l: &Layout, who: &Who, at: &str) {
    let plan = Plan::new(l, who);
    let members = who.groups.iter().flat_map(|g| {
        let c = g.coordinator.iter();
        c.chain(&g.workers)
    });
    for id in who.leads.iter().chain(members) {
        assert!(
            plan.seats.contains_key(id) != plan.outside.contains(id),
            "{at}: {id} is neither seated nor counted, or both"
        );
    }
    let (w, h) = (f64::from(l.w), f64::from(l.h));
    for (id, s) in &plan.seats {
        let (back, front) = if s.size <= 0.45 {
            (4., 4.)
        } else {
            (9. * s.size, 8. * s.size)
        };
        let (a, b) = if s.dir > 0 {
            (back, front)
        } else {
            (front, back)
        };
        assert!(
            s.x - a >= -0.5 && s.x + b <= w + 0.5 && s.y - 11. * s.size >= 0. && s.y <= h - 3.,
            "{at}: {id} is outside of the window: {s:?}"
        );
    }
    let mut seats: Vec<_> = plan.seats.iter().filter(|(_, s)| !s.folded).collect();
    seats.sort_by_key(|(id, _)| (*id).clone());
    for (i, (a, s)) in seats.iter().enumerate() {
        for (b, t) in &seats[i + 1..] {
            let near = s.size.min(t.size).max(0.45);
            assert!(
                (s.x - t.x).abs() >= 9. * near || (s.y - t.y).abs() >= 8. * near,
                "{at}: {a} and {b} are on one place: {s:?} {t:?}"
            );
        }
    }
    for n in &plan.names {
        assert!((0..l.h / 2).contains(&n.row), "{at}: {n:?} is outside");
        assert!(n.most >= 5, "{at}: no room for {n:?}");
    }
    for c in l.cuts.iter().filter(|c| l.shows(c)) {
        let r = l.gauge.stump(l.folded, c.age).0;
        for (id, s) in &plan.seats {
            let half = f64::from(l.w) / 2.;
            let touches = s.role != Role::Lead
                && (s.x > half) == (c.side > 0)
                && (s.x - half).abs() - 8. * s.size < l.gauge.half + r
                && s.y > c.y - r
                && s.y - 10. * s.size < c.y + r * 0.5;
            assert!(!touches, "{at}: a cut over {id}");
        }
    }
    assert_eq!(
        Layout::read(&l.write()).as_ref(),
        Some(l),
        "{at}: read back"
    );
}

#[test]
fn everybody_is_seated_or_counted_and_stays_in_the_window() {
    for (cols, rows) in WINDOWS {
        for (i, who) in flocks().iter().enumerate() {
            let at = format!("flock {i} in {cols}x{rows}");
            let l = Layout::grow(cols, rows, who, None).expect(&at);
            check(&l, who, &at);
        }
    }
}

#[test]
fn a_mission_keeps_its_place_when_others_come_and_go() {
    for (cols, rows) in WINDOWS {
        let mut who = flock(1, &[(true, 2), (true, 3), (true, 1), (false, 2)]);
        let mut l = Layout::grow(cols, rows, &who, None).expect("a tree");
        let (mut redrawn, mut crossed) = (0, 0);
        for turn in 0..60usize {
            match turn % 6 {
                0 => drop(who.groups.remove(turn % who.groups.len())),
                1 | 4 => who.groups.push(Group {
                    id: format!("new {turn}"),
                    coordinator: Some(format!("coord new {turn}")),
                    workers: (0..turn % 4).map(|j| format!("n-{turn}-{j}")).collect(),
                    ribbon: None,
                    side: None,
                }),
                2 | 5 => {
                    let n = who.groups.len();
                    who.groups[turn * 7 % n]
                        .workers
                        .push(format!("late-{turn}"));
                }
                _ => {
                    let g = who.groups.iter_mut().find(|g| g.workers.len() > 1);
                    if let Some(g) = g {
                        g.workers.remove(0);
                    }
                    if who.groups.len() > 5 {
                        who.groups.remove(0);
                    }
                }
            }
            for s in l.follow(&who) {
                let to = s.layout().clone();
                for p in &l.parts {
                    let Some(q) = to.parts.iter().find(|q| q.id == p.id) else {
                        continue;
                    };
                    if matches!(s, Step::Again { .. }) {
                        crossed += usize::from(p.side != q.side);
                        redrawn += 1;
                    } else {
                        assert_eq!((p.side, p.yc, p.dc), (q.side, q.yc, q.dc));
                        for a in p.taken() {
                            let b = q.taken().find(|b| b.id == a.id);
                            assert!(b.is_none_or(|b| (a.x, a.y) == (b.x, b.y)));
                        }
                    }
                }
                l = to;
            }
            check(&l, &who, &format!("{cols}x{rows} turn {turn}"));
            assert_eq!(l.follow(&who), [], "{cols}x{rows} turn {turn}: it settles");
        }
        println!("{cols}x{rows}: {redrawn} boughs in full redraws, {crossed} changed side");
        assert!(
            crossed * 10 <= redrawn,
            "{cols}x{rows}: {crossed} of {redrawn} changed side"
        );
    }
}

/// More missions than places: when one leaves, its place goes to one that was only counted.
#[test]
fn the_place_of_a_closed_mission_goes_to_one_that_had_none() {
    let mut taken = 0;
    for (cols, rows) in WINDOWS {
        for n in [8, 12, 20, 30, 40] {
            let who = flock(1, &vec![(true, 2); n]);
            let l = Layout::grow(cols, rows, &who, None).expect("a tree");
            let (seats, waits) = (l.parts.len(), n - l.parts.len());
            if waits == 0 {
                continue;
            }
            for gone in l.parts.iter().map(|p| p.id.clone()) {
                let at = format!("{n} missions in {cols}x{rows}, {gone} leaves");
                let mut who = who.clone();
                who.groups.retain(|g| g.id != gone);
                let steps = l.follow(&who);
                let to = steps.last().expect(&at).layout();
                check(to, &who, &at);
                assert!(
                    to.parts.len() >= seats,
                    "{at}: a place is empty, {waits} wait"
                );
                assert!(!crossed(&l, to), "{at}: a mission changed side");
                assert_eq!(to.follow(&who), [], "{at}: it settles");
                taken += 1;
            }
        }
    }
    assert!(taken > 50, "only {taken} places were left");
}

/// Whether `who` fits, unfolded, in this window with those of `l` on their side: either side for the
/// others, every size, every order (on a side of more than five boughs, those that were there stay in
/// theirs). It shares nothing with the search but `stack`.
fn fits_on_their_sides(l: &Layout, (cols, rows): (u16, u16), who: &Who) -> bool {
    struct Side {
        teams: Vec<(Team, Option<f64>)>,
        ordered: bool,
    }
    impl Side {
        /// Bough after bough from the top: what does not fit alone does not fit with more under it.
        fn fits(&self, w: f64, h: f64, g: &Gauge) -> bool {
            let most = self.teams.iter().map(|t| t.0.workers).max().unwrap_or(0);
            self.teams.is_empty()
                || (1..=most.max(1))
                    .any(|p| self.under(&mut Vec::new(), &mut Vec::new(), p, w, h, g))
        }
        fn under(
            &self,
            order: &mut Vec<Team>,
            used: &mut Vec<usize>,
            p: usize,
            w: f64,
            h: f64,
            g: &Gauge,
        ) -> bool {
            if order.len() == self.teams.len() {
                return true;
            }
            (0..self.teams.len()).any(|i| {
                let (team, y) = self.teams[i];
                let above = |j: usize| self.teams[j].1.is_some_and(|z| y.is_some_and(|y| z < y));
                if used.contains(&i)
                    || self.ordered && (0..self.teams.len()).any(|j| above(j) && !used.contains(&j))
                {
                    return false;
                }
                order.push(team);
                used.push(i);
                let ok = stack(order, p, g, h).is_some_and(|s| s.need <= w / 2. - 0.5)
                    && self.under(order, used, p, w, h, g);
                order.pop();
                used.pop();
                ok
            })
        }
    }
    let (w, h) = (f64::from(cols), f64::from(rows) * 2.);
    let mut sides = [Vec::new(), Vec::new()];
    let mut come = Vec::new();
    for (index, g) in who.groups.iter().enumerate() {
        let team = Team {
            index,
            workers: g.workers.len(),
            headed: g.coordinator.is_some(),
            folded: false,
        };
        match l.parts.iter().find(|p| p.id == g.id) {
            Some(p) => sides[usize::from(p.side > 0)].push((team, Some(p.yc))),
            None => come.push(team),
        }
    }
    (0..1usize << come.len()).any(|on_right| {
        let mut sides = sides.clone();
        for (i, t) in come.iter().enumerate() {
            sides[on_right >> i & 1].push((*t, None));
        }
        let sides = sides.map(|teams| Side {
            ordered: teams.len() > 5,
            teams,
        });
        sizes().any(|u| {
            let g = Gauge::new(w, u, false, who.leads.len() as u32);
            g.crown() <= h * 0.5 && sides.iter().all(|s| s.fits(w, h, &g))
        })
    })
}

/// Whether a mission of both trees is on the other side.
fn crossed(from: &Layout, to: &Layout) -> bool {
    from.parts
        .iter()
        .any(|p| to.parts.iter().any(|q| q.id == p.id && q.side != p.side))
}

/// The side a mission has on the other screens comes before the rule, and nobody folds for it.
#[test]
fn a_mission_is_on_the_side_it_is_told_as_long_as_there_is_room() {
    let on = |l: &Layout, id: &str| l.parts.iter().find(|p| p.id == id).map(|p| p.side);
    let mut who = flock(1, &[(true, 2), (true, 1), (true, 1)]);
    for group in &mut who.groups {
        group.side = Some(-1);
    }
    let wide = Layout::grow(190, 49, &who, None).unwrap();
    assert!(
        wide.parts.iter().all(|p| p.side == -1),
        "{:?}",
        wide.sides()
    );
    // The one that comes too, though the other side is empty.
    let mut more = who.clone();
    more.groups.push(Group {
        id: "comes".into(),
        side: Some(-1),
        ..who.groups[2].clone()
    });
    more.groups[3].coordinator = Some("coord-comes".into());
    more.groups[3].workers = vec!["w-comes".into()];
    let steps = wide.follow(&more);
    let grown = steps.last().expect("it comes").layout();
    assert_eq!(on(grown, "comes"), Some(-1));
    // Without room for all of them there, some go to the other side of this tree alone, and they
    // are back when there is room again.
    let small = Layout::grow(80, 23, &more, Some(grown)).unwrap();
    assert!(
        small.parts.iter().any(|p| p.side == 1),
        "{:?}",
        small.sides()
    );
    let again = Layout::grow(190, 49, &more, Some(&small)).unwrap();
    assert!(
        again.parts.iter().all(|p| p.side == -1),
        "{:?}",
        again.sides()
    );
}

/// Seen in the real binary at 190x50: a mission of twelve came, and one that was there went to the
/// other side of the trunk, while everybody had a place without that.
#[test]
fn a_mission_of_twelve_makes_nobody_change_side() {
    let mission = |id: &str, n: usize| Group {
        id: id.into(),
        coordinator: Some(format!("{id}-coord")),
        workers: (0..n).map(|i| format!("{id}-{i}")).collect(),
        ribbon: Some(0),
        side: None,
    };
    let mut who = flock(1, &[(false, 1)]);
    who.groups.splice(
        0..0,
        [("basket", 3), ("search", 2), ("login", 2), ("docs", 1)].map(|(id, n)| mission(id, n)),
    );
    let mut l = Layout::grow(190, 49, &who, None).unwrap();
    let mut play = |who: &Who| {
        for s in l.follow(who) {
            l = s.layout().clone();
        }
        l.clone()
    };
    who.groups.retain(|g| g.id != "search");
    play(&who);
    who.groups.push(mission("payment", 1));
    play(&who);
    who.groups.retain(|g| g.id != "payment");
    let docs = who.groups.iter_mut().find(|g| g.id == "docs").unwrap();
    docs.workers.push("docs-late".into());
    let before = play(&who);
    let side = |l: &Layout, id: &str| l.parts.iter().find(|p| p.id == id).unwrap().side;
    assert_eq!(side(&before, "docs"), side(&before, "basket"), "as it was");
    who.groups.push(mission("crowd", 12));
    let after = play(&who);
    check(&after, &who, "twelve more");
    assert!(!after.folded);
    for p in &before.parts {
        assert_eq!(p.side, side(&after, &p.id), "{} changed side", p.id);
    }
}

/// `n` boughs of one to four workers, never twice the same flock.
fn some_boughs(seed: usize, n: usize) -> Vec<(bool, usize)> {
    (0..n)
        .map(|i| (!(seed + i).is_multiple_of(5), 1 + (seed * 7 + i * 5) % 4))
        .collect()
}

#[test]
fn a_mission_changes_side_only_when_everybody_would_fold() {
    let (mut again, mut moved, mut folded, mut long) = (0, 0, 0, 0);
    for (cols, rows) in [(120, 39), (190, 49), (254, 77), (320, 90)] {
        for seed in 0..60usize {
            // Two to thirteen boughs, then one to three that come, small or large.
            let mut groups = some_boughs(seed, 2 + seed % 12);
            let before = flock(1, &groups);
            groups.extend((0..=seed / 12 % 3).map(|i| (true, 1 + (seed + i * 4) * 5 % 13)));
            let who = flock(1, &groups);
            let l = Layout::grow(cols, rows, &before, None).unwrap();
            if l.folded {
                continue;
            }
            let at = format!("{cols}x{rows} {groups:?}");
            for s in l.follow(&who) {
                let to = s.layout();
                if !matches!(s, Step::Again { .. }) {
                    continue;
                }
                again += 1;
                let on = |s: i32| to.parts.iter().filter(|p| p.side == s).count();
                long += usize::from(on(1).max(on(-1)) > 5);
                check(to, &who, &at);
                let crossed = crossed(&l, to);
                moved += usize::from(crossed);
                folded += usize::from(to.folded);
                assert!(
                    !(crossed || to.folded) || !fits_on_their_sides(&l, (cols, rows), &who),
                    "{at}: everybody had a place on its side (moved {crossed}, folded {})",
                    to.folded
                );
            }
        }
    }
    println!(
        "{again} full redraws, {moved} with a change of side, {folded} folded, {long} with a side \
         of more than five"
    );
    assert!(again > 50 && moved > 0 && folded > 0 && long > 5);
}

#[test]
fn another_window_moves_no_mission_unless_everybody_would_fold() {
    let (mut tried, mut moved, mut folded) = (0, 0, 0);
    for (cols, rows) in WINDOWS {
        for (to_cols, to_rows) in WINDOWS {
            for seed in 0..24usize {
                let groups = some_boughs(seed, 2 + seed % 12);
                let who = flock(1, &groups);
                let l = Layout::grow(cols, rows, &who, None).unwrap();
                let to = Layout::grow(to_cols, to_rows, &who, Some(&l)).unwrap();
                let at = format!("{cols}x{rows} to {to_cols}x{to_rows} {groups:?}");
                check(&to, &who, &at);
                // The others are counted: they have no side to keep.
                if l.parts.len() < who.groups.len() {
                    continue;
                }
                tried += 1;
                let crossed = crossed(&l, &to);
                moved += usize::from(crossed);
                folded += usize::from(to.folded);
                assert!(
                    !(crossed || to.folded) || !fits_on_their_sides(&l, (to_cols, to_rows), &who),
                    "{at}: everybody had a place on its side (moved {crossed}, folded {})",
                    to.folded
                );
            }
        }
    }
    println!("{tried} other windows, {moved} with a change of side, {folded} folded");
    assert!(tried > 500);
}

/// Yesterday's tree, and what started since.
#[test]
fn many_missions_that_come_at_once_move_nobody_when_there_is_room() {
    let mut kept = 0;
    for (cols, rows) in [(120, 39), (190, 49), (254, 77), (320, 90)] {
        for seed in 0..48usize {
            let mut groups = some_boughs(seed, 1 + seed % 6);
            let l = Layout::grow(cols, rows, &flock(1, &groups), None).unwrap();
            groups.extend((0..4 + seed % 2).map(|i| (true, 1 + (seed + i * 3) * 5 % 6)));
            let who = flock(1, &groups);
            if l.folded {
                continue;
            }
            let at = format!("{cols}x{rows} {groups:?}");
            let to = l.follow(&who).last().unwrap().layout().clone();
            check(&to, &who, &at);
            if to.folded || crossed(&l, &to) {
                let fits = fits_on_their_sides(&l, (cols, rows), &who);
                assert!(!fits, "{at}: everybody had a place on its side");
            } else {
                kept += 1;
            }
        }
    }
    assert!(kept > 50, "only {kept} trees had room");
}

#[test]
fn a_damaged_shape_is_not_read() {
    let text = Layout::grow(120, 39, &flock(1, &[(true, 3), (false, 2)]), None)
        .expect("a tree")
        .write();
    assert!(Layout::read(&text).is_some());
    assert!(Layout::read("").is_none());
    assert!(Layout::read(&text.replace("oak-1", "oak-0")).is_none());
    assert!(Layout::read(&text[..text.len() / 2]).is_none(), "cut short");
    assert!(Layout::read(&text.replace("perch ", "perch NaN ")).is_none());
    assert!(Layout::read(&text.replace("perch ", "perch 9000 ")).is_none());
    // One more line, before the end.
    let with = |line: &str| Layout::read(&text.replace("\nend", &format!("\n{line}\nend")));
    assert!(with("cut 1 60 3 \"a\"").is_some());
    assert!(with("cut 1 60 4294967295 \"a\"").is_none());
    assert!(with("leaves 1 40 20 1 \"nu1a\"").is_some());
    assert!(
        with("leaves 1 40 20 9000 \"nu1a\"").is_none(),
        "leaves for a giant"
    );
    assert!(with("leaves 1 40 9000 1 \"nu1a\"").is_none());
    let mut bough = text.lines().skip_while(|l| !l.starts_with("bough"));
    let twice: Vec<&str> = bough.by_ref().take(3).collect();
    assert!(with(&twice.join("\n")).is_none(), "a bough in two places");
}

#[test]
fn only_a_closed_mission_leaves_a_cut() {
    let mut who = flock(1, &[(true, 2), (true, 1), (false, 2)]);
    let l = Layout::grow(120, 39, &who, None).expect("a tree");
    let end = |l: &Layout, who: &Who| l.follow(who).last().expect("a step").layout().clone();
    who.groups.remove(2);
    let l = end(&l, &who);
    assert!(l.cuts.is_empty(), "sessions on their own are no mission");
    let id = who.groups.remove(1).id;
    let l = end(&l, &who);
    assert_eq!(l.cuts.len(), 1);
    assert_eq!((l.cuts[0].age, &l.cuts[0].of), (0, &id));
}

#[test]
fn a_large_folded_team_takes_no_more_room_than_a_small_one() {
    let seated = |sizes: &[(bool, usize)]| {
        let l = Layout::grow(80, 23, &flock(1, sizes), None).expect("a tree");
        assert!(l.folded);
        l.parts.len()
    };
    let mut sizes = [(true, 2); 12];
    let all_alike = seated(&sizes);
    sizes[0].1 = 30;
    assert_eq!(seated(&sizes), all_alike);
}

#[test]
fn many_missions_that_close_at_once_do_not_make_anybody_wait() {
    for (n, ticks) in [(1, 14), (2, 19), (4, 29), (40, 29)] {
        let groups: Vec<String> = (0..n).map(|i| format!("m{i}")).collect();
        let to = Layout::grow(80, 23, &Who::default(), None).expect("a tree");
        let step = Step::Close { groups, to };
        assert_eq!(step.ticks(), ticks, "{n} missions");
        assert_eq!(step.delays().values().max(), Some(&(ticks - 14)));
    }
}

#[test]
fn a_change_ends_on_the_new_drawing_and_moves_each_pixel_once() {
    for fine in [Fineness::Half, Fineness::Octant] {
        let mut who = flock(1, &[(true, 2), (true, 3), (true, 1)]);
        let mut l = Layout::grow(120, 39, &who, None).expect("a tree");
        let mut seen = Vec::new();
        for turn in 0..5 {
            let was = who.clone();
            match turn {
                0 => drop(who.groups.remove(1)),
                1 => who
                    .groups
                    .push(flock(0, &[(false, 0), (true, 2)]).groups.remove(1)),
                2 => who.groups[0].workers.push("late".into()),
                3 => drop(who.groups[0].workers.remove(0)),
                _ => who.groups.clear(),
            }
            let mut from = Drawing::new(&Plan::new(&l, &was), fine, 0., None);
            for step in l.follow(&who) {
                seen.push(std::mem::discriminant(&step));
                let plan = Plan::new(step.layout(), &who);
                let to = Drawing::new(&plan, fine, 0., Some(&from));
                let mut change = Change::new(&from, &to, &step);
                let mut px = from.px.clone();
                let mut moved = vec![false; px.len()];
                let mut ticks = 0;
                while !change.is_over() {
                    for &(k, c) in change.tick() {
                        assert!(!std::mem::replace(&mut moved[k as usize], true));
                        px[k as usize] = c;
                    }
                    ticks += 1;
                }
                assert_eq!(ticks, step.ticks() + 1);
                assert!(px == to.px, "turn {turn}: the end is the new drawing");
                // A key ends it at once, from anywhere.
                let mut change = Change::new(&from, &to, &step);
                let mut px = from.px.clone();
                for _ in 0..5 {
                    change.tick().iter().for_each(|&(k, c)| px[k as usize] = c);
                }
                change.finish().for_each(|(k, c)| px[k as usize] = c);
                assert!(px == to.px && change.is_over());
                from = to;
                l = step.layout().clone();
            }
            check(&l, &who, "a change");
        }
        seen.dedup();
        assert!(seen.len() >= 5, "closed, opened, joined, left and dressed");
    }
}

#[test]
fn wood_goes_back_from_its_tip() {
    let mut who = flock(1, &[(true, 2)]);
    let l = Layout::grow(120, 39, &who, None).expect("a tree");
    let from = Drawing::new(&Plan::new(&l, &who), Fineness::Octant, 0., None);
    who.groups.clear();
    let steps = l.follow(&who);
    let step = &steps[0];
    assert!(matches!(step, Step::Close { .. }), "{step:?}");
    let to = Drawing::new(&Plan::new(step.layout(), &who), Fineness::Octant, 0., None);
    let mut change = Change::new(&from, &to, step);
    let mut far = Vec::new();
    while !change.is_over() {
        let wood = change
            .tick()
            .iter()
            .filter(|p| from.wood.limb[p.0 as usize] >= 0);
        far.extend(wood.map(|p| (f64::from(p.0 as i32 % from.w) - f64::from(from.w) / 2.).abs()));
    }
    let n = far.len() / 4;
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    assert!(mean(&far[..n]) > mean(&far[far.len() - n..]) * 2.);
}

/// `cargo test --release ... oak::tests::cost -- --ignored --nocapture`
#[test]
#[ignore = "measures, in release"]
fn cost() {
    let time = |what: &str, n: u32, f: &mut dyn FnMut()| {
        let mut ms: Vec<f64> = (0..n * 3)
            .map(|_| {
                let t = std::time::Instant::now();
                f();
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        ms.sort_by(f64::total_cmp);
        println!(
            "{what}: {:.2} ms, at worst {:.2} ms",
            ms[ms.len() / 2],
            ms[ms.len() - 1]
        );
    };
    for s in prototype().iter().filter(|s| s.name == "thirty") {
        let at = format!("{}x{}", s.cols, s.rows);
        let who = s.steps[0].who();
        let l = Layout::grow(s.cols, s.rows, &who, None).unwrap();
        time(&format!("{at} grow"), 10, &mut || {
            Layout::grow(s.cols, s.rows, &who, None).unwrap();
        });
        time(&format!("{at} grow, sides kept"), 10, &mut || {
            Layout::grow(s.cols, s.rows, &who, Some(&l)).unwrap();
        });
        let same = |f: &dyn Fn(&mut Who)| {
            let mut w = who.clone();
            f(&mut w);
            w
        };
        let left = same(&|w| drop(w.groups.remove(0)));
        let quit = same(&|w| drop(w.groups[1].workers.remove(1)));
        let more = same(&|w| w.groups[1].workers.push("late".into()));
        let new = same(&|w| w.groups.push(flock(0, &[(true, 2)]).groups.remove(0)));
        let bare = l.follow(&left).last().unwrap().layout().clone();
        let back = same(&|w| {
            w.groups.remove(0);
            w.groups.push(flock(0, &[(true, 2)]).groups.remove(0));
        });
        for (what, l, w) in [
            ("nothing", &l, &who),
            ("a mission closes", &l, &left),
            ("a worker leaves", &l, &quit),
            ("a worker comes", &l, &more),
            ("a mission more", &l, &new),
            ("a mission in a free place", &bare, &back),
        ] {
            let steps = l.follow(w);
            let kinds: Vec<_> = steps.iter().map(|s| format!("{s:?}")).collect();
            let kinds: Vec<_> = kinds.iter().map(|k| k.split(' ').next().unwrap()).collect();
            time(&format!("{at} follow, {what} {kinds:?}"), 10, &mut || {
                drop(l.follow(w));
            });
        }
        let plan = Plan::new(&l, &who);
        time(&format!("{at} plan"), 10, &mut || drop(Plan::new(&l, &who)));
        for fine in [Fineness::Half, Fineness::Octant] {
            let d = Drawing::new(&plan, fine, 0., None);
            time(&format!("{at} paint {fine:?}"), 10, &mut || {
                drop(Drawing::new(&plan, fine, 0., None));
            });
            time(&format!("{at} paint {fine:?}, same sky"), 10, &mut || {
                drop(Drawing::new(&plan, fine, 0., Some(&d)));
            });
            let steps = l.follow(&left);
            let to = Drawing::new(&Plan::new(steps[0].layout(), &left), fine, 0., Some(&d));
            time(&format!("{at} change {fine:?}"), 10, &mut || {
                drop(Change::new(&d, &to, &steps[0]));
            });
        }
    }
}

/// `cargo test --release ... oak::tests::odd_flocks_cost -- --ignored --nocapture`
#[test]
#[ignore = "measures, in release"]
fn odd_flocks_cost() {
    for (cols, rows) in [(80, 23), (190, 49), (254, 77)] {
        for (what, groups) in [
            ("forty missions", vec![(true, 3); 40]),
            ("twenty missions", vec![(true, 4); 20]),
            ("one of thirty", vec![(true, 30)]),
            ("two of thirty", vec![(true, 30), (true, 30)]),
            ("sixty alone", vec![(false, 60)]),
        ] {
            let mut who = flock(1, &groups);
            let t = std::time::Instant::now();
            let l = Layout::grow(cols, rows, &who, None).unwrap();
            let grown = t.elapsed();
            who.groups.push(Group {
                id: "one more".into(),
                coordinator: Some("its head".into()),
                workers: vec!["its worker".into()],
                ribbon: Some(0),
                side: None,
            });
            let t = std::time::Instant::now();
            let steps = l.follow(&who);
            let more = t.elapsed();
            println!(
                "{cols}x{rows} {what}: grow {grown:.1?}, one more {more:.1?}, {} steps, folded {}",
                steps.len(),
                l.folded
            );
        }
    }
}

/// The case of the review: five boughs on each side, then three missions, one of twelve.
#[test]
#[ignore = "measures, in release"]
fn ten_boughs_and_three_more_cost() {
    for (cols, rows) in [(190, 49), (254, 77), (320, 90)] {
        for workers in [3, 5, 7, 9] {
            let ten = vec![(true, workers); 10];
            let l = Layout::grow(cols, rows, &flock(1, &ten), None).unwrap();
            let who = flock(1, &[&ten[..], &[(true, 12), (true, 7), (true, 2)]].concat());
            let t = std::time::Instant::now();
            let steps = l.follow(&who);
            let took = t.elapsed();
            let to = steps.last().map_or(&l, Step::layout);
            println!(
                "{cols}x{rows}, ten of {workers}: folded {} then {}: {took:.1?}",
                l.folded, to.folded
            );
        }
    }
}

/// Missions that come at once to a tree nearly full: the longest searches there are.
/// `cargo test --release ... oak::tests::full_tree_cost -- --ignored --nocapture`
#[test]
#[ignore = "measures, in release"]
fn full_tree_cost() {
    use std::time::{Duration, Instant};
    for (cols, rows) in [(120, 39), (190, 49), (254, 77), (320, 90)] {
        for more in 1..=6usize {
            let mut worst = [
                (Duration::ZERO, String::new()),
                (Duration::ZERO, String::new()),
            ];
            let mut keep = |i: usize, took: Duration, what: String| {
                if took > worst[i].0 {
                    worst[i] = (took, what);
                }
            };
            for n in 1..=14usize {
                for seed in 0..10usize {
                    let before = some_boughs(seed, n);
                    let l = Layout::grow(cols, rows, &flock(1, &before), None).unwrap();
                    let come = (0..more).map(|i| (true, if i == 0 { 12 } else { 1 + seed % 4 }));
                    let mut who = flock(1, &before.iter().copied().chain(come).collect::<Vec<_>>());
                    let t = Instant::now();
                    let steps = l.follow(&who);
                    let took = t.elapsed();
                    let to = steps.last().map_or(&l, Step::layout).clone();
                    let what = format!("{n} there, seed {seed}, folded {}", to.folded);
                    keep(0, took, what.clone());
                    // Then somebody comes, and the teams may open.
                    who.groups[0].workers.push("late".into());
                    let t = Instant::now();
                    drop(to.follow(&who));
                    keep(1, t.elapsed(), what);
                }
            }
            println!(
                "{cols}x{rows}, {more} at once: at worst {:.1?} ({}), the change after it {:.1?} ({})",
                worst[0].0, worst[0].1, worst[1].0, worst[1].1
            );
        }
    }
}

/// `OAK_DUMP=dir cargo test ... oak::tests::dump -- --ignored`: the drawings as PPM, to look at.
#[test]
#[ignore = "writes pictures, to look at"]
fn dump() {
    let Some(dir) = std::env::var_os("OAK_DUMP").map(std::path::PathBuf::from) else {
        return;
    };
    let write = |name: &str, d: &Drawing| {
        let mut out = format!("P6 {} {} 255\n", d.w, d.h).into_bytes();
        out.extend(
            d.px.iter()
                .flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]),
        );
        std::fs::write(dir.join(format!("{name}.ppm")), out).unwrap();
    };
    for s in prototype() {
        let mut l = Layout::grow(s.cols, s.rows, &s.steps[0].who(), None).unwrap();
        l.cuts = s.steps[0].cuts();
        let plan = Plan::new(&l, &s.steps[0].who());
        for (f, fine) in [("half", Fineness::Half), ("fine", Fineness::Octant)] {
            let d = Drawing::new(&plan, fine, 0., None);
            write(&format!("{}_{}_{f}", s.name, s.cols), &d);
        }
    }
    for (cols, rows) in [(80, 23), (190, 49)] {
        for (i, who) in flocks().iter().enumerate() {
            let l = Layout::grow(cols, rows, who, None).unwrap();
            let d = Drawing::new(&Plan::new(&l, who), Fineness::Octant, 0., None);
            write(&format!("flock_{i}_{cols}"), &d);
        }
    }
}
