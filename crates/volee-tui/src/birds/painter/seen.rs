//! What is really on the tree, measured on the pixels each bird and each nest paint: for teams of
//! every size, nobody hangs in the air and nobody covers another.

use std::collections::{HashMap, HashSet};

use super::*;
use crate::birds::demo::crowd;
use crate::birds::flock::{Fate, Flock, Little, Worker};
use crate::birds::oak::Drawing as Tree;
use crate::birds::paint::CLEAR;

/// Where the mission that is looked at is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Among {
    Nobody,
    /// On the first bough, then on the first of the other side.
    First,
    Second,
}

/// A mission of `n` workers, each with little ones in its nest.
fn team(n: usize, led: bool, among: Among) -> Flock {
    let states = [
        State::Working,
        State::Resting,
        State::Working,
        State::Finished,
        State::Blocked,
        State::Waiting,
        State::Awake,
    ];
    let little = |of: &str, i: usize| Little {
        id: format!("{of}/{i}"),
        name: "Explore".to_owned(),
        fate: [Fate::Running, Fate::Ended, Fate::Failed][i % 3],
        since: None,
    };
    let few = |of: &str, n: usize| (0..n).map(|i| little(of, i)).collect::<Vec<_>>();
    let mut flock = crowd();
    let at = usize::from(among == Among::Second);
    let mut mission = flock.missions[at].clone();
    let one = mission.workers[0].clone();
    mission.workers = (0..n)
        .map(|i| {
            let mut w = Worker {
                slot: i,
                ..one.clone()
            };
            w.member.id = format!("one/{i}");
            w.member.name = format!("agent-{}", i + 1);
            w.member.state = states[i % states.len()];
            w.member.commits = 4 + i as u32 * 3;
            w.launched = few(&w.member.id, 1 + i % 4);
            w
        })
        .collect();
    // As people name them: the mission has a version, and one of its agents its name.
    mission.name = "world-0-30-0".to_owned();
    mission.workers[n - 1].member.name.clone_from(&mission.name);
    mission.launched = few("chief", 2);
    if !led {
        (mission.coordinator, mission.led) = (None, false);
        mission.launched.clear();
    }
    flock.missions[at] = mission;
    match among {
        Among::Nobody => flock.missions.truncate(1),
        _ => flock.missions.truncate(4),
    }
    for m in &mut flock.missions {
        for w in m.workers.iter_mut().filter(|w| w.launched.is_empty()) {
            w.launched = few(&w.member.id, 2);
        }
    }
    flock
}

/// Pixels, as the canvas has them.
type Px = Vec<(i32, i32)>;

/// What belongs to one bird on the tree.
struct Own<'a> {
    bird: &'a Bird,
    body: Px,
    nest: Px,
    /// Of the nest, what it holds, as far as it is seen over the straw.
    little: Px,
}

/// How far a nest may reach past its wood, in columns, and how much of its straw a tail may brush, in
/// square steps: less than anybody can see.
const LOOSE: (i32, i32) = (3, 5);
/// The same for the small nest at the feet of a coordinator, where its bough forks: what the
/// tightest trees have, and a little more: a rounding differs from one system to another.
const AT_THE_FORK: (i32, i32) = (7, 26);

/// How many letters of a name may be on wood, darkened behind them, where the tree is so tight that no
/// place is free, and how much of a crest may come over a name, in square steps.
const ON_WOOD: usize = 3;
const CREST: i32 = 2;

fn loose(b: &Bird) -> (i32, i32) {
    if b.rank == Rank::Coordinator {
        AT_THE_FORK
    } else {
        LOOSE
    }
}

/// The real drawing functions, on an empty canvas: whose pixels are whose.
fn owned<'a>(painter: &mut Painter, canvas: &mut Canvas, scene: &'a Scene) -> Vec<Own<'a>> {
    let nest = |painter: &mut Painter, canvas: &mut Canvas, b: &Bird, brood: Option<&Brood>| {
        canvas.clear();
        painter.nest(canvas, scene, b, brood);
        canvas.painted()
    };
    let mut out = Vec::new();
    for s in painter.shown(scene) {
        let bird = &scene.birds[s.index];
        canvas.clear();
        canvas.blit(&s.grid, s.posture.at.0, s.posture.at.1);
        let body = canvas.painted();
        let empty = s.brood.clone().map(|b| Brood {
            held: Vec::new(),
            more: 0,
            ..b
        });
        let bowl: HashSet<_> = nest(painter, canvas, bird, empty.as_ref())
            .into_iter()
            .collect();
        let nest = nest(painter, canvas, bird, s.brood.as_ref());
        let little = nest.iter().filter(|p| !bowl.contains(p)).copied().collect();
        out.push(Own {
            bird,
            body,
            nest,
            little,
        });
    }
    out
}

/// How many of these columns have no wood within a few steps of `foot`.
fn in_the_air(tree: &Tree, k: i32, cols: impl Iterator<Item = i32>, foot: f64) -> i32 {
    let foot = round(foot * f64::from(k)) as i32;
    let wood = |x: i32| (foot - 2 * k..foot + 5 * k).any(|y| tree.is_wood(x, y));
    let cols: HashSet<i32> = cols.collect();
    cols.into_iter().filter(|x| !wood(*x)).count() as i32
}

/// What is wrong with a name, for what the tree has behind its letters.
fn on_the_tree(tree: &Tree, l: &Label<'_>, k: i32) -> Vec<String> {
    let mut out = Vec::new();
    let behind = |x: i32| {
        let at = (0..2 * k * k).map(move |q| ((l.x + x) * k + q % k, l.row * 2 * k + q / k));
        let (wood, scarf) = at.fold((0, 0), |(w, s), (x, y)| {
            (
                w + i32::from(tree.is_wood(x, y)),
                s + i32::from(tree.is_scarf(x, y)),
            )
        });
        (wood + scarf > k * k, scarf > k * k)
    };
    let letters = l.text.chars().zip(0..).filter(|(c, _)| c.is_alphanumeric());
    let behind: Vec<_> = letters.map(|(_, x)| behind(x)).collect();
    let on = behind.iter().filter(|b| b.0).count();
    if on > ON_WOOD && !l.plate {
        out.push(format!("{on} letters of {} are on wood", l.text));
    }
    if behind.iter().any(|b| b.1) {
        out.push(format!("the name {} is on a scarf", l.text));
    }
    out
}

/// What is wrong in this tree, in words.
fn wrong(painter: &mut Painter, canvas: &mut Canvas, tree: &Tree, scene: &Scene) -> Vec<String> {
    let k = canvas.fine.grain();
    let all = owned(painter, canvas, scene);
    let mut out = Vec::new();
    for own in &all {
        let name = &own.bird.name;
        let edge = |p: &&(i32, i32)| p.0 == 0 || p.0 == canvas.cols * k - 1 || p.1 == 0;
        let cut = own.body.iter().chain(&own.nest).filter(edge).count();
        if cut > 0 {
            out.push(format!("{name} is cut by the window: {cut} pixels"));
        }
        if own.bird.rank == Rank::Lead {
            continue;
        }
        if let Some(den) = own.bird.nest {
            let bare = in_the_air(tree, k, own.nest.iter().map(|p| p.0), den.at.1);
            if bare > loose(own.bird).0 * k {
                out.push(format!("the nest of {name} passes its wood: {bare} pixels"));
            }
        }
        if let Some((x, y)) = own.bird.home {
            let at = |x: f64| round(x * f64::from(k)) as i32;
            if in_the_air(tree, k, at(x - 1.)..=at(x + 1.), y) > 0 {
                out.push(format!("{name} stands on nothing"));
            }
        }
    }
    let mut whose: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (n, own) in all.iter().enumerate() {
        let mine: HashSet<_> = own.body.iter().chain(&own.nest).collect();
        for at in mine {
            whose.entry(*at).or_default().push(n);
        }
    }
    for (n, own) in all.iter().enumerate() {
        let others = |part: &Px| {
            let mut met: HashMap<usize, i32> = HashMap::new();
            for other in part.iter().flat_map(|at| &whose[at]).filter(|o| **o != n) {
                *met.entry(*other).or_default() += 1;
            }
            met
        };
        for (what, part, most) in [
            ("nest", &own.nest, loose(own.bird).1 * k * k),
            ("little ones", &own.little, k * k),
        ] {
            for (other, many) in others(part) {
                // Two nests side by side: the one on the fork says how much.
                let most = if what == "nest" {
                    most.max(loose(all[other].bird).1 * k * k)
                } else {
                    most
                };
                if many > most {
                    let (name, other) = (&own.bird.name, &all[other].bird.name);
                    out.push(format!(
                        "{other} covers the {what} of {name}: {many} pixels"
                    ));
                }
            }
        }
        let bodies: HashSet<_> = own.body.iter().collect();
        for other in &all[..n] {
            if other.body.iter().any(|p| bodies.contains(p)) {
                let (name, other) = (&own.bird.name, &other.bird.name);
                out.push(format!("{name} and {other} cover each other"));
            }
        }
    }
    for l in labels(scene) {
        let (left, top) = (l.x * k, l.row * 2 * k);
        out.extend(on_the_tree(tree, &l, k));
        let under =
            (left..left + l.wide() * k).flat_map(|x| (top..top + 2 * k).map(move |y| (x, y)));
        let under = under.filter_map(|at| whose.get(&at)).flatten();
        let mut others: HashMap<&str, i32> = HashMap::new();
        for bird in under.map(|n| all[*n].bird) {
            if l.bird.is_none_or(|own| own.id != bird.id) {
                *others.entry(&bird.name).or_default() += 1;
            }
        }
        for (other, _) in others.iter().filter(|(_, n)| **n > CREST * k * k) {
            out.push(format!("the name {} is under {other}", l.text));
        }
    }
    out
}

/// Every size of team, alone, and on one side then on the other. Two finenesses are the same places: of
/// the slower one, the teams that fill a row, begin another or stand the closest.
fn looked_at(fine: Fineness, among: Among, n: usize) -> bool {
    match (fine, among) {
        (Fineness::Half, Among::Nobody) => true,
        (Fineness::Half, Among::First) => !n.is_multiple_of(2),
        (Fineness::Half, Among::Second) => n.is_multiple_of(2),
        (Fineness::Octant, Among::Nobody) => [2, 7, 10].contains(&n),
        (Fineness::Octant, _) => [2, 7].contains(&n),
    }
}

fn look(cols: u16, rows: u16) {
    let mut faults = Vec::new();
    for fine in [Fineness::Octant, Fineness::Half] {
        let mut painter = Painter::new(Plumage::Swallow, fine);
        let k = fine.grain();
        let size = i32::from(cols) * k * i32::from(rows) * 2 * k;
        let bare = vec![CLEAR; size as usize];
        let mut canvas = Canvas::new(fine, i32::from(cols), i32::from(rows), bare);
        let mut before: Option<Tree> = None;
        for among in [Among::Nobody, Among::First, Among::Second] {
            for led in [true, false] {
                for n in (1..=12).filter(|n| looked_at(fine, among, *n)) {
                    let mut scene = Scene::new(cols, rows, team(n, led, among)).expect("a tree");
                    let tree = Tree::new(&scene.plan, fine, 0., before.as_ref());
                    let mut seen: Vec<String> = Vec::new();
                    for _ in 0..2 {
                        seen.extend(wrong(&mut painter, &mut canvas, &tree, &scene));
                        for _ in 0..5 {
                            scene.tick();
                        }
                    }
                    seen.sort();
                    seen.dedup();
                    let who = if led { "led" } else { "nobody leads" };
                    let at = format!("{cols}x{rows} {fine:?} {n} {who}, among {among:?}");
                    faults.extend(seen.into_iter().map(|s| format!("{at}: {s}")));
                    before = Some(tree);
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn nobody_hangs_in_the_air_nor_covers_another_at_80x24() {
    look(80, 24);
}

#[test]
fn nobody_hangs_in_the_air_nor_covers_another_at_120x40() {
    look(120, 40);
}

#[test]
fn nobody_hangs_in_the_air_nor_covers_another_at_200x56() {
    look(200, 56);
}

#[test]
fn nobody_hangs_in_the_air_nor_covers_another_at_254x78() {
    look(254, 78);
}

#[test]
fn nobody_hangs_in_the_air_nor_covers_another_at_280x84() {
    look(280, 84);
}
