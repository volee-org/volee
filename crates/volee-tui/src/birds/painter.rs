//! From the scene to the characters of the screen.

use std::collections::HashMap;
use std::rc::Rc;

use super::canvas::{Canvas, Cell};
use super::flock::State;
use super::look::{self, Look, Plumage, Rank, Size};
use super::paint::{Fineness, Grid, Ink, WHITE, WOOD, hue, mix, round};
use super::scene::{Bird, Bubble, Flight, Posture, Scene};
use super::{nest, sky};

const BAR: Ink = 0x181825;

/// Draws a scene, and keeps every drawing it made: a bird is painted once for each of its looks.
#[derive(Debug)]
pub struct Painter {
    plumage: Plumage,
    fine: Fineness,
    canvas: Option<Canvas>,
    /// What the scenery was painted for.
    painted: Option<super::layout::Plan>,
    birds: HashMap<Look, Rc<Grid>>,
    nests: HashMap<(Size, i32, i32), Rc<Grid>>,
    eggs: HashMap<(Size, Ink, bool), Rc<Grid>>,
    /// The envelope.
    letter: Rc<Grid>,
}

/// Drawings kept before they are all forgotten.
const KEPT: usize = 1500;

struct Shown {
    index: usize,
    posture: Posture,
    grid: Rc<Grid>,
}

impl Painter {
    /// A painter for one plumage, on a terminal of this fineness.
    pub fn new(plumage: Plumage, fine: Fineness) -> Self {
        Self {
            plumage,
            fine,
            canvas: None,
            painted: None,
            birds: HashMap::new(),
            nests: HashMap::new(),
            eggs: HashMap::new(),
            letter: Rc::new(look::letter(fine)),
        }
    }

    /// Change the plumage.
    pub fn set_plumage(&mut self, plumage: Plumage) {
        self.plumage = plumage;
        self.birds.clear();
    }

    /// The characters of the scene as it is now, row by row.
    pub fn frame(&mut self, scene: &Scene) -> Vec<Cell> {
        let mut canvas = match self.canvas.take() {
            Some(mut c) if self.painted.as_ref() == Some(&scene.plan) => {
                c.clear();
                c
            }
            _ => {
                let base = sky::paint(&scene.plan, self.fine, 0.);
                self.painted = Some(scene.plan.clone());
                Canvas::new(self.fine, scene.plan.w, scene.plan.h / 2, base.px)
            }
        };
        let shown = self.shown(scene);
        self.lights(&mut canvas, scene, &shown);
        let beside = scene.plan.nest > 0.;
        if beside {
            for b in &scene.birds {
                self.nest(&mut canvas, scene, b);
            }
        }
        for s in shown.iter().filter(|s| !s.posture.look.air) {
            canvas.blit(&s.grid, s.posture.at.0, s.posture.at.1);
            if !beside {
                self.nest(&mut canvas, scene, &scene.birds[s.index]);
            }
            mark(&mut canvas, scene, &scene.birds[s.index], s);
        }
        if !beside {
            for b in scene.birds.iter().filter(|b| b.flight.is_some()) {
                self.nest(&mut canvas, scene, b);
            }
        }
        for p in &scene.papers {
            canvas.dot(p.at.0, p.at.1, p.ink);
        }
        let mut air: Vec<&Shown> = shown.iter().filter(|s| s.posture.look.air).collect();
        air.sort_by_key(|s| scene.birds[s.index].rank == Rank::Lead);
        for s in air {
            let (x, y) = s.posture.at;
            canvas.blit(&s.grid, x, y);
            if s.posture.letter {
                let ahead = f64::from(s.posture.look.dir) * (s.grid.beak.0 + 3.);
                canvas.blit(&self.letter, x + ahead, y + s.grid.beak.1 + 2.);
            }
        }
        // Names come after the wings: a name never disappears.
        names(&mut canvas, scene);
        for s in &shown {
            if let Some(b) = &scene.birds[s.index].bubble {
                bubble(&mut canvas, scene, b, s, &shown);
            }
        }
        bottom(&mut canvas, scene);
        let cells = canvas.cells().collect();
        self.canvas = Some(canvas);
        cells
    }

    fn shown(&mut self, scene: &Scene) -> Vec<Shown> {
        if self.birds.len() > KEPT {
            self.birds.clear();
        }
        let mut out = Vec::new();
        for (index, b) in scene.birds.iter().enumerate() {
            if let Some(posture) = scene.posture(b, self.plumage) {
                let grid = self.bird(&posture.look);
                out.push(Shown {
                    index,
                    posture,
                    grid,
                });
            }
        }
        out
    }

    fn bird(&mut self, look: &Look) -> Rc<Grid> {
        let (plumage, fine) = (self.plumage, self.fine);
        let key = *look;
        Rc::clone(
            self.birds
                .entry(key)
                .or_insert_with(|| Rc::new(look::draw(plumage, look, fine))),
        )
    }

    /// The light of each state on the wood, under the bird: it reads across the whole tree, even
    /// when the bird is a few characters wide.
    fn lights(&self, canvas: &mut Canvas, scene: &Scene, shown: &[Shown]) {
        let k = f64::from(self.fine.grain());
        for s in shown {
            let b = &scene.birds[s.index];
            let (Some((x, _)), Some(m)) = (b.home, b.mission) else {
                continue;
            };
            if b.flight.is_some() || b.rank == Rank::Chick || b.state == State::Awake {
                continue;
            }
            // Calling, it blinks; asleep, it is only a glimmer.
            if b.state == State::Waiting && scene.now % 8 >= 6 {
                continue;
            }
            let lamp = b.state.lamp();
            let branch = &scene.plan.branches[scene.plan.missions[m].0];
            let half = (9. * s.posture.look.size.u()).max(4.);
            let dim = if b.state == State::Resting { 0.55 } else { 0. };
            let x = s.posture.at.0.midpoint(x);
            let n = (half * k) as i32;
            for i in -n..n {
                let at = x + (f64::from(i) + 0.5) / k;
                let top = branch.top((at - scene.plan.crown.0).abs(), k);
                let edge = f64::from(i.abs()) / f64::from(n);
                for j in 0..2 * self.fine.grain() {
                    // Full in the middle, a checkerboard further, then nothing.
                    let odd = (i + j) & 1 == 1;
                    if edge > 0.55 && odd || edge > 0.8 && i & 2 == 0 {
                        continue;
                    }
                    let deep = f64::from(j) / (2. * k);
                    let c = mix(lamp, WOOD[1], (dim + deep * 0.45).min(0.8));
                    canvas.pixel(at, top + f64::from(j) / k, c);
                }
            }
        }
    }

    fn nest(&mut self, canvas: &mut Canvas, scene: &Scene, b: &Bird) {
        let Some((x, y)) = scene.nest(b) else { return };
        let size = scene.plan.sizes.worker;
        let fine = self.fine;
        let small = size.small();
        let now = scene.now;
        if let Some(since) = b.hatched {
            let age = now - since;
            let hop = age >= 4 && (now >> 2) % 5 == 0;
            let chick = self.bird(&scene.hatchling(b));
            canvas.blit(&chick, x, y - if small { 2. } else { 5. } - f64::from(hop));
            if age < 9 {
                let a = f64::from(age);
                canvas.blit(
                    &look::shell(fine, size),
                    x + a * 0.7,
                    y - 9. - a * 1.6 + a * a * 0.26,
                );
            }
        } else if b.state == State::Finished || b.cracked {
            let shake = b.cracked && now % 4 < 2;
            let egg = Rc::clone(
                self.eggs
                    .entry((size, b.coat, b.cracked))
                    .or_insert_with(|| Rc::new(look::egg(fine, size, b.coat, b.cracked))),
            );
            canvas.blit(&egg, x + f64::from(shake), y - if small { 2. } else { 4. });
            glint(canvas, now + b.phase, x, y, small);
        }
        let twigs = b.twigs.min(nest::full(size));
        let key = (size, twigs, b.phase + 3);
        if self.nests.len() > KEPT {
            self.nests.clear();
        }
        let g = self
            .nests
            .entry(key)
            .or_insert_with(|| Rc::new(nest::draw(fine, size, twigs, key.2)));
        canvas.blit(g, x, y);
    }
}

/// A spark on an egg nobody has read.
fn glint(canvas: &mut Canvas, beat: i32, x: f64, y: f64, small: bool) {
    let beat = beat.rem_euclid(24);
    if beat >= 3 {
        return;
    }
    let (x, y) = if small {
        (x + 3., y - 6.)
    } else {
        (x + 4., y - 10.)
    };
    canvas.dot(x, y, WHITE);
    if beat == 1 {
        for (i, j) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
            canvas.dot(x + i, y + j, hue::YELLOW);
        }
    }
}

/// What floats over a bird: the z of a sleeper, the mark of one that is stuck.
fn mark(canvas: &mut Canvas, scene: &Scene, b: &Bird, s: &Shown) {
    let (x, y) = (s.posture.at.0, b.home.map_or(0., |h| h.1) + s.grid.top);
    let small = s.posture.look.size.small();
    let dir = f64::from(s.posture.look.dir);
    match b.state {
        State::Resting => {
            let q = (scene.now + b.phase).rem_euclid(30);
            if q >= 24 {
                return;
            }
            if small {
                // Fine pixels: at this size a bigger one hides the neighbour.
                let step = 1. / f64::from(canvas.fine.grain());
                let (x, y) = (
                    x + dir * (3. + f64::from(q) / 10.),
                    y - 2. - f64::from(q >> 3),
                );
                for (j, row) in ["####", "..#.", ".#..", "####"].iter().enumerate() {
                    for (i, _) in row.chars().enumerate().filter(|(_, c)| *c == '#') {
                        canvas.pixel(x + i as f64 * step, y + j as f64 * step, hue::LAVENDER);
                    }
                }
                return;
            }
            let rows: &[&str] = if q < 9 {
                &["##", ".#", "##"]
            } else {
                &["###", "..#", ".#.", "###"]
            };
            let (x, y) = (
                round(x + dir * (4. + f64::from(q) / 8.)),
                y - 4. - f64::from(q >> 2),
            );
            for (j, row) in rows.iter().enumerate() {
                for (i, c) in row.chars().enumerate() {
                    if c == '#' {
                        canvas.dot(x + i as f64, y + j as f64, hue::LAVENDER);
                    }
                }
            }
        }
        State::Blocked if scene.now % 12 < 7 => {
            let y = y - if small { 5. } else { 9. };
            for j in [0., 1., 3.] {
                canvas.dot(x - dir, y + j, hue::PEACH);
                if !small {
                    canvas.dot(x - dir + 1., y + j, hue::PEACH);
                }
            }
        }
        _ => {}
    }
}

/// `text` in at most `most` characters.
fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(most.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// The name of a bird, where it is written.
struct Label<'a> {
    bird: &'a Bird,
    text: String,
    x: i32,
    row: i32,
}

/// The names, under the wood.
fn labels(scene: &Scene) -> Vec<Label<'_>> {
    let mut out: Vec<Label<'_>> = Vec::new();
    for b in &scene.birds {
        let (Some((x, _)), Some(m)) = (b.home, b.mission) else {
            continue;
        };
        let branch = &scene.plan.branches[scene.plan.missions[m].0];
        let row = scene.plan.name_line(branch) / 2;
        let beside = scene.plan.nest > 0. && b.rank == Rank::Worker;
        let x = x + if beside { 5. * branch.side } else { 0. };
        let mut most = scene.plan.name_width;
        if b.rank == Rank::Chick {
            // Between its neighbours, or not at all: five letters say nothing.
            let near = scene
                .birds
                .iter()
                .filter(|o| o.mission == b.mission && o.id != b.id)
                .filter_map(|o| o.home)
                .map(|h| (h.0 - x).abs())
                .fold(f64::MAX, f64::min);
            most = most.min((near - 1.).clamp(0., 40.) as usize);
            if most < 8 {
                continue;
            }
        }
        let text = shorten(&b.name, most);
        let n = text.chars().count() as i32;
        let x = (round(x - f64::from(n) / 2.) as i32).clamp(0, (scene.plan.w - n).max(0));
        out.push(Label {
            bird: b,
            text,
            x,
            row,
        });
    }
    out
}

/// Write the names, each in the colour of what its bird needs.
fn names(canvas: &mut Canvas, scene: &Scene) {
    for l in labels(scene) {
        let b = l.bird;
        let ink = match (b.rank, b.state) {
            (_, State::Waiting) => hue::RED,
            (_, State::Finished) => hue::YELLOW,
            (_, State::Blocked) => hue::PEACH,
            (Rank::Coordinator, _) => b.scarf.unwrap_or(hue::SOFT),
            (Rank::Chick, _) | (_, State::Resting) => hue::FAINT,
            _ => hue::SOFT,
        };
        if scene.selected.as_deref() == Some(b.id.as_str()) {
            canvas.text(l.x, l.row, &l.text, BAR, Some(ink));
        } else {
            canvas.text(l.x, l.row, &l.text, ink, None);
        }
    }
}

/// `text` cut between words into lines of `most` characters; the last one says when there is more.
fn wrap(text: &str, most: usize, lines: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split_whitespace() {
        let word = shorten(word, most);
        let last = out.len() - 1;
        let n = out[last].chars().count();
        if n == 0 {
            out[last] = word;
        } else if n + 1 + word.chars().count() <= most {
            out[last].push(' ');
            out[last].push_str(&word);
        } else {
            out.push(word);
        }
    }
    if out.len() > lines {
        out.truncate(lines);
        let last = &mut out[lines - 1];
        while last.chars().count() + 1 > most {
            last.pop();
        }
        last.push('…');
    }
    out
}

/// Where the tail of a bubble is.
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum Tail {
    /// The bubble is over the bird.
    Under,
    /// It is under the bird.
    Over,
    /// It is on its left or on its right.
    Beside,
}

/// A bubble that found its place.
struct Balloon {
    lines: Vec<String>,
    left: i32,
    top: i32,
    w: i32,
    h: i32,
    tail: Tail,
}

/// Where a bird is when nothing beats, bobs or hops: a bubble that follows a wing cannot be read.
fn still(b: &Bird, s: &Shown) -> (f64, f64) {
    match b.flight {
        Some(Flight::Hover { at, .. }) => at,
        None => b.home.unwrap_or(s.posture.at),
        Some(_) => s.posture.at,
    }
}

/// Put a bubble where it hides the fewest birds.
fn balloon(scene: &Scene, words: &Bubble, s: &Shown, shown: &[Shown]) -> Option<Balloon> {
    let (wide, high) = (scene.plan.w, scene.plan.h - 2);
    let widths: &[usize] = if wide < 100 {
        &[34, 22, 16]
    } else {
        &[28, 20, 16]
    };
    let (x, y) = still(&scene.birds[s.index], s);
    let u = s.posture.look.size.u();
    let bodies: Vec<(f64, f64, f64)> = shown
        .iter()
        .map(|o| {
            let (x, y) = still(&scene.birds[o.index], o);
            (x, y, o.posture.look.size.u())
        })
        .collect();
    let names = labels(scene);
    let picked = scene.selected.as_deref() == Some(scene.birds[s.index].id.as_str());
    let text = if words.old && !picked {
        "?"
    } else {
        &words.text
    };
    let mut best: Option<(f64, Balloon)> = None;
    for (n, &most) in widths.iter().enumerate() {
        let lines = wrap(text, most, 2 + n);
        let w = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as i32 + 4;
        let h = lines.len() as i32 * 2 + 2;
        let along = (round(x - f64::from(w) / 2.) as i32).clamp(1, (wide - w - 1).max(1));
        let over = round(y - 17. * u) as i32 - h - 2;
        let level = round(y - 8. * u) as i32 - lines.len() as i32;
        let reach = 13. * u + 3.;
        for (order, (left, top, tail)) in [
            (along, over, Tail::Under),
            (round(x - reach) as i32 - w, level, Tail::Beside),
            (round(x + reach) as i32, level, Tail::Beside),
            (along, round(y) as i32 + 5, Tail::Over),
        ]
        .into_iter()
        .enumerate()
        {
            // Text needs a whole row: the first of two steps.
            let top = (top - (top & 1)).max(2);
            if left < 1 || left + w >= wide || top + h > high {
                continue;
            }
            let hidden: f64 = bodies
                .iter()
                .map(|&(bx, by, bu)| {
                    let across = (f64::from(left + w).min(bx + 9. * bu)
                        - f64::from(left).max(bx - 9. * bu))
                    .max(0.);
                    let down = (f64::from(top + h).min(by) - f64::from(top - 1).max(by - 15. * bu))
                        .max(0.);
                    // A small bird counts as much as a big one.
                    across * down / (bu * bu)
                })
                .sum();
            let covered = names
                .iter()
                .filter(|n| {
                    let end = n.x + n.text.chars().count() as i32;
                    let row = n.row * 2;
                    n.x < left + w && end > left && row < top + h && row + 2 > top - 1
                })
                .count() as f64;
            let cost = hidden + covered * 40. + n as f64 * 12. + order as f64 * 4.;
            if best.as_ref().is_none_or(|(c, _)| cost < *c) {
                let lines = lines.clone();
                best = Some((
                    cost,
                    Balloon {
                        lines,
                        left,
                        top,
                        w,
                        h,
                        tail,
                    },
                ));
            }
        }
    }
    best.map(|(_, b)| b)
}

fn bubble(canvas: &mut Canvas, scene: &Scene, words: &Bubble, s: &Shown, shown: &[Shown]) {
    let Some(Balloon {
        lines,
        left,
        top,
        w,
        h,
        tail,
    }) = balloon(scene, words, s, shown)
    else {
        return;
    };
    let b = &scene.birds[s.index];
    let (x, _) = still(b, s);
    let (back, ink, edge) = if words.call {
        (0x4a1f33, 0xffe3ea, hue::RED)
    } else {
        (0xf6ecec, 0x231c38, b.coat)
    };
    let up = top - 1;
    let mut dot = |x: i32, y: i32, c: Ink| canvas.dot(f64::from(x), f64::from(y), c);
    for j in 0..h {
        for i in 0..w {
            let (sides, ends) = (i == 0 || i == w - 1, j == 0 || j == h - 1);
            if !(sides && ends) {
                dot(left + i, up + j, if sides || ends { edge } else { back });
            }
        }
    }
    for i in 1..w {
        dot(left + i, up + h, 0x0e0c18);
    }
    let foot = (round(x) as i32).clamp(left + 2, left + w - 3);
    match tail {
        Tail::Under => {
            for i in -1..=1 {
                dot(foot + i, up + h - 1, back);
            }
            dot(foot - 1, up + h, edge);
            dot(foot, up + h, back);
            dot(foot + 1, up + h, edge);
            dot(foot, up + h + 1, edge);
        }
        Tail::Over => {
            dot(foot, up, back);
            dot(foot, up - 1, edge);
        }
        Tail::Beside => {
            let (side, end) = if f64::from(left) > x {
                (-1, left)
            } else {
                (1, left + w - 1)
            };
            let mid = top + lines.len() as i32;
            dot(end, mid, back);
            dot(end + side, mid, edge);
        }
    }
    canvas.unwrite(left, up.div_euclid(2), w, (h + 1) / 2 + 1);
    for (i, l) in lines.iter().enumerate() {
        let n = l.chars().count() as i32;
        canvas.text(left + 2, top / 2 + i as i32, l, ink, Some(back));
        // The line is a block: nothing of the drawing shows between two words.
        for q in n..w - 4 {
            canvas.text(left + 2 + q, top / 2 + i as i32, " ", ink, Some(back));
        }
    }
}

/// The bottom line: who is selected, and what needs the person.
fn bottom(canvas: &mut Canvas, scene: &Scene) {
    let (row, wide) = (canvas.rows - 1, canvas.cols);
    for x in 0..wide {
        canvas.text(x, row, " ", hue::SOFT, Some(BAR));
    }
    canvas.text(0, row, " BIRDS ", BAR, Some(hue::MAUVE));
    let mut right = wide - 1;
    let counts = [
        (State::Blocked, "blocked", hue::PEACH),
        (State::Finished, "to read", hue::YELLOW),
        (State::Waiting, "waiting", hue::RED),
    ];
    for (state, words, ink) in counts {
        let n = scene.birds.iter().filter(|b| b.state == state).count();
        if n > 0 {
            let s = format!("{n} {words}");
            right -= s.chars().count() as i32 + 2;
            canvas.text(right, row, &s, ink, Some(BAR));
        }
    }
    let picked = scene
        .birds
        .iter()
        .find(|b| scene.selected.as_deref() == Some(b.id.as_str()));
    let left = picked.map_or_else(
        || {
            let unseen = scene.birds.iter().filter(|b| b.home.is_none()).count();
            let n = scene.birds.len();
            if unseen > 0 {
                format!("{n} agents, {unseen} out of sight")
            } else {
                format!("{n} agents")
            }
        },
        |b| format!("{}  {}", b.name, b.state.words()),
    );
    let room = usize::try_from(right - 10).unwrap_or(0);
    canvas.text(8, row, &shorten(&left, room), hue::SOFT, Some(BAR));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::birds::demo::{STORY, crowd, small_flock, story};
    use crate::birds::flock::Flock;

    fn rows(cells: &[Cell], cols: usize) -> Vec<String> {
        cells
            .chunks(cols)
            .map(|r| r.iter().map(|c| c.ch).collect())
            .collect()
    }

    #[test]
    fn every_name_can_be_read_at_80x24_with_thirty_birds() {
        for fine in [Fineness::Half, Fineness::Octant] {
            let scene = Scene::new(80, 24, crowd()).expect("a tree");
            let cells = Painter::new(Plumage::Swallow, fine).frame(&scene);
            assert_eq!(cells.len(), 80 * 24);
            let text = rows(&cells, 80).join("\n");
            for m in &crowd().missions {
                for w in &m.workers {
                    let start: String = w.member.name.chars().take(4).collect();
                    assert!(text.contains(&start), "{start} is missing\n{text}");
                }
            }
            assert!(text.contains("30 agents"));
        }
    }

    #[test]
    fn a_frame_after_others_is_the_frame_from_nothing() {
        let mut flock = small_flock();
        let mut scene = Scene::new(100, 30, flock.clone()).expect("a tree");
        let mut kept = Painter::new(Plumage::Swallow, Fineness::Octant);
        for t in 0..STORY {
            story(&mut scene, &mut flock, t);
            scene.tick();
            let cells = kept.frame(&scene);
            if t % 47 == 0 {
                let fresh = Painter::new(Plumage::Swallow, Fineness::Octant).frame(&scene);
                assert!(cells == fresh, "something was left behind at {t}");
            }
        }
    }

    #[test]
    fn a_still_tree_paints_the_same_cells() {
        let mut scene = Scene::new(80, 24, Flock::default()).expect("a tree");
        let mut painter = Painter::new(Plumage::Swallow, Fineness::Octant);
        let before = painter.frame(&scene);
        for _ in 0..50 {
            scene.tick();
        }
        assert_eq!(painter.frame(&scene), before);
    }

    #[test]
    fn a_question_is_shown_in_full_then_leaves_its_mark() {
        let mut flock = small_flock();
        flock.missions[1].workers[0].member.state = State::Waiting;
        let mut scene = Scene::new(190, 50, flock).expect("a tree");
        scene.say("search/index", "Which index?", 0);
        let mut painter = Painter::new(Plumage::Swallow, Fineness::Octant);
        let mut shown = |s: &Scene| {
            rows(&painter.frame(s), 190)
                .join("\n")
                .contains("Which index?")
        };
        assert!(shown(&scene));
        for _ in 0..120 {
            scene.tick();
        }
        assert!(!shown(&scene));
        scene.select(Some("search/index"));
        assert!(
            shown(&scene),
            "the whole question comes back with the keys on it"
        );
    }

    #[test]
    fn long_words_are_cut_and_say_so() {
        assert_eq!(wrap("one two three", 7, 2), ["one two", "three"]);
        assert_eq!(wrap("one two three four", 7, 2), ["one two", "three…"]);
        assert_eq!(wrap("incomprehensible", 6, 1), ["incom…"]);
    }
}
