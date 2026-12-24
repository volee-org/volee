//! From the scene to the characters of the screen.

use std::collections::HashMap;
use std::rc::Rc;

use ratatui::layout::Rect;

use super::canvas::{Canvas, Cell};
use super::flock::State;
use super::look::{self, Look, Plumage, Rank, Size};
use super::paint::{Fineness, Grid, Ink, WHITE, WOOD, hue, mix, round};
use super::scene::{Bird, Brood, Bubble, Flight, Posture, Scene};
use super::{hatch, nest, sky};
use unicode_width::{UnicodeWidthChar as _, UnicodeWidthStr as _};

const BAR: Ink = 0x181825;
/// The ground of the name the keys are on.
const PICKED: Ink = 0xf5e0dc;

/// What the bottom line says. The counts come from who opens the screen: the birds never count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    /// The name of the screen, in the corner; the birds' when there is none.
    pub head: Option<String>,
    /// On the left, when no question needs the place.
    pub said: String,
    /// On the right, the most urgent first.
    pub counts: Vec<(String, Ink)>,
    /// What waits for the person, on a red ground, before the counts.
    pub badge: Option<String>,
}

/// Draws a scene, and keeps every drawing it made: a bird is painted once for each of its looks.
#[derive(Debug, Clone)]
pub struct Painter {
    /// Where each bird was last drawn, in characters.
    places: Vec<(Rect, String)>,
    /// Where words were written, in characters.
    texts: Vec<Rect>,
    /// Where the badge was: its first column and its width.
    badge: Option<(u16, u16)>,
    plumage: Plumage,
    fine: Fineness,
    canvas: Option<Canvas>,
    /// What the scenery was painted for.
    painted: Option<(super::layout::Plan, u8)>,
    birds: HashMap<Look, Rc<Grid>>,
    nests: HashMap<(Size, i32, i32), Rc<Grid>>,
    eggs: HashMap<(Size, Ink, bool), Rc<Grid>>,
    hatchlings: HashMap<(Size, Ink, i32), Rc<Grid>>,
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
            places: Vec::new(),
            texts: Vec::new(),
            badge: None,
            plumage,
            fine,
            canvas: None,
            painted: None,
            birds: HashMap::new(),
            nests: HashMap::new(),
            eggs: HashMap::new(),
            hatchlings: HashMap::new(),
            letter: Rc::new(look::letter(fine)),
        }
    }

    /// Change the plumage.
    pub fn set_plumage(&mut self, plumage: Plumage) {
        self.plumage = plumage;
        self.birds.clear();
    }

    /// Where each bird that can be chosen was last drawn, with its name under it.
    pub(crate) fn places(&self) -> &[(Rect, String)] {
        &self.places
    }

    /// Where words were last written: the names, the bubbles and the bottom line.
    pub(crate) fn texts(&self) -> &[Rect] {
        &self.texts
    }

    /// Where the badge was last drawn: its first column and its width.
    pub(crate) fn badge(&self) -> Option<(u16, u16)> {
        self.badge
    }

    /// The characters of the scene as it is now, row by row.
    pub fn frame(&mut self, scene: &Scene, line: &Line) -> Vec<Cell> {
        let mut canvas = match self.canvas.take() {
            Some(mut c)
                if self
                    .painted
                    .as_ref()
                    .is_some_and(|(plan, light)| *plan == scene.plan && *light == scene.light) =>
            {
                c.clear();
                c
            }
            _ => {
                let base = sky::paint(&scene.plan, self.fine, f64::from(scene.light) / 8.);
                self.painted = Some((scene.plan.clone(), scene.light));
                Canvas::new(self.fine, scene.plan.w, scene.plan.h / 2, base.px)
            }
        };
        let shown = self.shown(scene);
        let labels = labels(scene);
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
            mark(&mut canvas, scene, &labels, s);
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
        // A bubble hides nobody: with no free place, its words go to the bottom line.
        let mut untold: Vec<&Shown> = Vec::new();
        let mut bubbles = Vec::new();
        let mut kept = kept(scene, &shown, &labels);
        // The selected one first: its words are those the person wants.
        let mut speakers: Vec<&Shown> = shown.iter().collect();
        speakers.sort_by_key(|s| scene.selected.as_deref() != Some(&scene.birds[s.index].id));
        for s in speakers {
            if let Some(words) = &scene.birds[s.index].bubble {
                match balloon(scene, words, s, &kept) {
                    Some(b) => {
                        kept.push((b.left - 1, b.top - 2, b.left + b.w + 1, b.top + b.h + 2));
                        bubbles.push((s, words, b));
                    }
                    None => untold.push(s),
                }
            }
        }
        // Names come after the wings: a name never disappears.
        names(&mut canvas, scene, &labels);
        let area = |x: i32, y: i32, w: i32, h: i32| {
            let at = |v: i32| v.max(0) as u16;
            Rect::new(at(x), at(y), at(w), at(h))
        };
        self.texts.clear();
        let name = |l: &Label<'_>| area(l.x, l.row, l.text.width() as i32, 1);
        self.texts.extend(labels.iter().map(name));
        self.texts.push(area(0, canvas.rows - 1, canvas.cols, 1));
        for (s, words, b) in bubbles {
            let lines = b.lines.len() as i32;
            self.texts.push(area(b.left + 2, b.top / 2, b.w - 4, lines));
            bubble(&mut canvas, scene, words, s, &b);
        }
        self.badge = bottom(&mut canvas, scene, line, &untold);
        self.places = places(scene, &shown, &labels);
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
        match b.brood(now) {
            Brood::Nothing => {}
            Brood::Hatched(age) => {
                let hop = (4..200).contains(&age) && (now >> 2) % 5 == 0;
                let dir = if (now >> 5) % 2 == 1 { 1 } else { -1 };
                let chick = self
                    .hatchlings
                    .entry((size, b.coat, dir))
                    .or_insert_with(|| Rc::new(hatch::draw(fine, size, b.coat, dir)));
                let deep = if size.0 < 50 {
                    1.
                } else if small {
                    2.
                } else {
                    4.
                };
                canvas.blit(chick, x, y - deep - f64::from(hop));
                if age < 9 {
                    // The other half of the shell jumps away.
                    let a = f64::from(age);
                    let (x, y) = (x + a * 0.7, y - 9. - a * 1.6 + a * a * 0.26);
                    canvas.blit(&look::shell(fine, size), x, y);
                }
            }
            Brood::Egg { cracked } => {
                let shake = cracked && now % 4 < 2;
                let egg = self
                    .eggs
                    .entry((size, b.coat, cracked))
                    .or_insert_with(|| Rc::new(look::egg(fine, size, b.coat, cracked)));
                canvas.blit(egg, x + f64::from(shake), y - if small { 2. } else { 4. });
                glint(canvas, now + b.phase, x, y, small);
            }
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

/// What floats over a bird: the z of a sleeper, the mark of one that is stuck. Over it or not at
/// all: among the names of the branch above, it would belong to nobody.
fn mark(canvas: &mut Canvas, scene: &Scene, labels: &[Label<'_>], s: &Shown) {
    let b = &scene.birds[s.index];
    let (x, y) = (s.posture.at.0, b.home.map_or(0., |h| h.1) + s.grid.top);
    let small = s.posture.look.size.small();
    let dir = f64::from(s.posture.look.dir);
    let fine = f64::from(canvas.fine.grain());
    let (rows, step, x, y, ink): (&[&str], f64, f64, f64, Ink) = match b.state {
        State::Resting => {
            let q = (scene.now + b.phase).rem_euclid(30);
            if q >= 24 {
                return;
            }
            if small {
                // Fine pixels: at this size a bigger one hides the neighbour.
                let rows = &["####", "..#.", ".#..", "####"];
                (
                    rows,
                    1. / fine,
                    x + dir,
                    y - 4. - f64::from(q >> 3),
                    hue::LAVENDER,
                )
            } else {
                let rows = &["###", "..#", ".#.", "###"];
                let x = round(x + dir * (1. + f64::from(q) / 8.));
                (rows, 1., x, y - 6. - f64::from(q >> 2), hue::LAVENDER)
            }
        }
        State::Blocked if scene.now % 12 < 7 => {
            if small {
                (
                    &["#", "#", ".", "#"],
                    1.,
                    round(x - dir),
                    round(y - 5.),
                    hue::PEACH,
                )
            } else {
                (
                    &["##", "##", "..", "##"],
                    1.,
                    round(x - dir),
                    round(y - 9.),
                    hue::PEACH,
                )
            }
        }
        _ => return,
    };
    let (w, h) = (rows[0].len() as f64 * step, rows.len() as f64 * step);
    let named = labels.iter().any(|l| {
        let (left, top) = (f64::from(l.x), f64::from(l.row * 2));
        left < x + w && left + l.text.width() as f64 > x && top < y + h && top + 2. > y
    });
    if named || y < 0. || x < 1. || x + w > f64::from(scene.plan.w) - 1. {
        return;
    }
    for (j, row) in rows.iter().enumerate() {
        for (i, _) in row.chars().enumerate().filter(|(_, c)| *c == '#') {
            let (x, y) = (x + i as f64 * step, y + j as f64 * step);
            if step < 1. {
                canvas.pixel(x, y, ink);
            } else {
                canvas.dot(x, y, ink);
            }
        }
    }
}

/// `text` in at most `most` columns.
fn shorten(text: &str, most: usize) -> String {
    if text.width() <= most {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 1;
    for c in text.chars() {
        used += c.width().unwrap_or(0);
        if used > most {
            break;
        }
        out.push(c);
    }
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
        // Two names of one branch that start alike are told apart by their ends.
        let alike = |o: &&Bird| {
            let start = |b: &Bird| b.name.chars().take(most - 1).collect::<String>();
            o.mission == b.mission && o.name != b.name && start(o) == start(b)
        };
        let cut = b.name.width() > most;
        let text = if cut && scene.birds.iter().any(|o| alike(&o)) {
            ends(&b.name, most)
        } else {
            shorten(&b.name, most)
        };
        let n = text.width() as i32;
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

/// The start and the end of `name` in `most` characters.
fn ends(name: &str, most: usize) -> String {
    let mut end = String::new();
    for c in name.chars().rev() {
        if end.width() + c.width().unwrap_or(0) > (most - 1).div_ceil(2) {
            break;
        }
        end.insert(0, c);
    }
    let start = shorten(name, most - end.width());
    start + &end
}

/// Write the names, each in the colour of what its bird needs. Who waits for the person is on a red
/// ground: it is seen first, whatever the size of the birds.
fn names(canvas: &mut Canvas, scene: &Scene, labels: &[Label<'_>]) {
    for l in labels {
        let b = l.bird;
        let ink = match (b.rank, b.state) {
            (_, State::Waiting) => hue::RED,
            (_, State::Finished) => hue::YELLOW,
            (_, State::Blocked) => hue::PEACH,
            (Rank::Coordinator, _) => b.scarf.unwrap_or(hue::SOFT),
            (Rank::Chick, _) | (_, State::Resting) => hue::FAINT,
            _ => hue::SOFT,
        };
        let picked = scene.selected.as_deref() == Some(b.id.as_str());
        match (picked, b.state) {
            (true, _) => canvas.text(l.x, l.row, &l.text, BAR, Some(PICKED)),
            (_, State::Waiting) => canvas.text(l.x, l.row, &l.text, BAR, Some(ink)),
            _ => canvas.text(l.x, l.row, &l.text, ink, None),
        }
    }
}

/// `text` cut between words into lines of `most` characters; the last one says when there is more.
fn wrap(text: &str, most: usize, lines: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split_whitespace() {
        let word = shorten(word, most);
        let last = out.len() - 1;
        let n = out[last].width();
        if n == 0 {
            out[last] = word;
        } else if n + 1 + word.width() <= most {
            out[last].push(' ');
            out[last].push_str(&word);
        } else {
            out.push(word);
        }
    }
    if out.len() > lines {
        out.truncate(lines);
        let last = &mut out[lines - 1];
        while last.width() + 1 > most {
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

/// What must stay in sight, birds then names: left, top, right, bottom.
fn kept(scene: &Scene, shown: &[Shown], labels: &[Label<'_>]) -> Vec<(i32, i32, i32, i32)> {
    let mut kept: Vec<_> = shown
        .iter()
        .map(|o| {
            let (x, y) = still(&scene.birds[o.index], o);
            let half = 8. * o.posture.look.size.u();
            let head = (o.grid.top + 1.).max(-22. * o.posture.look.size.u());
            let at = |v: f64| round(v) as i32;
            (at(x - half), at(y + head), at(x + half), at(y))
        })
        .collect();
    kept.extend(
        labels
            .iter()
            .map(|l| (l.x, l.row * 2, l.x + l.text.width() as i32, l.row * 2 + 2)),
    );
    kept
}

/// The same, in characters, for a click.
fn places(scene: &Scene, shown: &[Shown], labels: &[Label<'_>]) -> Vec<(Rect, String)> {
    let window = Rect::new(0, 0, scene.plan.w as u16, (scene.plan.h / 2) as u16 - 1);
    let birds = shown.iter().map(|s| &scene.birds[s.index]);
    birds
        .chain(labels.iter().map(|l| l.bird))
        .zip(kept(scene, shown, labels))
        .filter(|(b, _)| b.rank != Rank::Chick)
        .map(|(b, (left, top, right, bottom))| {
            let at = |v: i32| v.max(0) as u16;
            let (x, y) = (at(left), at(top) / 2);
            let area = Rect::new(x, y, at(right) - x, at(bottom).div_ceil(2) - y);
            (area.intersection(window), b.id.clone())
        })
        .collect()
}

/// A free place for a bubble, near its bird: it hides neither a bird nor a name. `None` when there
/// is no such place.
fn balloon(
    scene: &Scene,
    words: &Bubble,
    s: &Shown,
    kept: &[(i32, i32, i32, i32)],
) -> Option<Balloon> {
    let (wide, high) = (scene.plan.w, scene.plan.h - 2);
    let widths: &[usize] = if wide < 100 {
        &[34, 22, 16]
    } else {
        &[28, 20, 16]
    };
    let (x, y) = still(&scene.birds[s.index], s);
    let u = s.posture.look.size.u();
    let free = |left: i32, top: i32, right: i32, bottom: i32| {
        kept.iter()
            .all(|k| left >= k.2 || right <= k.0 || top >= k.3 || bottom <= k.1)
    };
    let foot = round(x) as i32;
    let head = round(y + s.grid.top.max(-20. * u)) as i32 - 1;
    let level = round(y - 8. * u) as i32;
    let reach = 11. * u + 2.;
    let mut best: Option<(i32, Balloon)> = None;
    let mut offer = |cost: i32, balloon: Balloon| {
        if best.as_ref().is_none_or(|(c, _)| cost < *c) {
            best = Some((cost, balloon));
        }
    };
    for (n, &most) in widths.iter().enumerate() {
        let lines = wrap(&words.text, most, 2 + n);
        let w = lines.iter().map(|l| l.width()).max().unwrap_or(0) as i32 + 4;
        let h = lines.len() as i32 * 2 + 2;
        let make = |left, top, tail| Balloon {
            lines: lines.clone(),
            left,
            top,
            w,
            h,
            tail,
        };
        // Over it, near or far: a thread then links the two.
        for top in (2..=head - h).rev().step_by(1).filter(|t| t & 1 == 0) {
            let bottom = top + h;
            if !free(foot, bottom, foot + 1, head) {
                break;
            }
            for left in (foot - w + 3).max(1)..=(foot - 2).min(wide - w - 1) {
                if free(left, top - 1, left + w, bottom) {
                    let aside = (left + w / 2 - foot).abs();
                    offer(
                        aside + (head - bottom) * 3 + n as i32 * 8,
                        make(left, top, Tail::Under),
                    );
                }
            }
        }
        // At its side.
        for left in [round(x - reach) as i32 - w, round(x + reach) as i32] {
            let top = (level - lines.len() as i32).max(2) & !1;
            if left >= 1
                && left + w < wide
                && top + h <= high
                && free(left, top - 1, left + w, top + h)
            {
                offer(20 + n as i32 * 8, make(left, top, Tail::Beside));
            }
        }
    }
    best.map(|(_, b)| b)
}

fn bubble(canvas: &mut Canvas, scene: &Scene, words: &Bubble, s: &Shown, balloon: &Balloon) {
    let Balloon {
        lines,
        left,
        top,
        w,
        h,
        tail,
    } = balloon;
    let (left, top, w, h) = (*left, *top, *w, *h);
    let b = &scene.birds[s.index];
    let (x, y) = still(b, s);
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
            let head = round(y + s.grid.top) as i32 - 1;
            for y in (up + h + 3..head).step_by(2) {
                dot(foot, y, edge);
            }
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
        let n = l.width() as i32;
        canvas.text(left + 2, top / 2 + i as i32, l, ink, Some(back));
        // The line is a block: nothing of the drawing shows between two words.
        for q in n..w - 4 {
            canvas.text(left + 2 + q, top / 2 + i as i32, " ", ink, Some(back));
        }
    }
}

/// The bottom line: a question that had no room over its bird, or what the line says, and what
/// needs the person.
fn bottom(
    canvas: &mut Canvas,
    scene: &Scene,
    line: &Line,
    untold: &[&Shown],
) -> Option<(u16, u16)> {
    let (row, wide) = (canvas.rows - 1, canvas.cols);
    for x in 0..wide {
        canvas.text(x, row, " ", hue::SOFT, Some(BAR));
    }
    let head = line.head.as_deref().unwrap_or(" BIRDS ");
    canvas.text(0, row, head, BAR, Some(hue::MAUVE));
    let mut right = wide - 1;
    for (words, ink) in line.counts.iter().rev() {
        right -= words.width() as i32 + 2;
        canvas.text(right, row, words, *ink, Some(BAR));
    }
    let badge = line.badge.as_ref().map(|words| {
        let wide = words.width() as i32;
        right -= wide + 2;
        canvas.text(right, row, words, BAR, Some(hue::RED));
        (right.max(0) as u16, wide as u16)
    });
    let bird = |s: &&&Shown| &scene.birds[s.index];
    let picked = scene.selected.as_deref();
    let told = match picked {
        Some(id) => untold.iter().find(|s| scene.birds[s.index].id == id),
        // Who waits first, then who speaks.
        None => untold
            .iter()
            .min_by_key(|s| scene.birds[s.index].state != State::Waiting),
    };
    // The line of a film is its clock's.
    let told = told.filter(|_| line.head.is_none());
    let told = told.and_then(|s| {
        let b = bird(&s);
        let words = b.bubble.as_ref()?;
        let ink = if words.call { hue::RED } else { hue::SOFT };
        Some((format!("{}: {}", b.name, words.text), ink))
    });
    let (said, ink) = told.unwrap_or_else(|| (line.said.clone(), hue::SOFT));
    let room = usize::try_from(right - 10).unwrap_or(0);
    canvas.text(8, row, &shorten(&said, room), ink, Some(BAR));
    badge
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::birds::demo::{STORY, crowd, line, small_flock, story};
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
            let cells = Painter::new(Plumage::Swallow, fine).frame(&scene, &line(&scene));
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
            let cells = kept.frame(&scene, &line(&scene));
            if t % 47 == 0 {
                let fresh =
                    Painter::new(Plumage::Swallow, Fineness::Octant).frame(&scene, &line(&scene));
                assert!(cells == fresh, "something was left behind at {t}");
            }
        }
    }

    #[test]
    fn a_still_tree_paints_the_same_cells() {
        let mut scene = Scene::new(80, 24, Flock::default()).expect("a tree");
        let mut painter = Painter::new(Plumage::Swallow, Fineness::Octant);
        let before = painter.frame(&scene, &line(&scene));
        for _ in 0..50 {
            scene.tick();
        }
        assert_eq!(painter.frame(&scene, &line(&scene)), before);
    }

    /// Every name is readable, whoever speaks: a bubble never hides one.
    #[test]
    fn a_question_is_read_whole_without_hiding_anybody() {
        for (cols, rows_) in [(80, 24), (100, 30), (190, 50)] {
            for flock in [small_flock(), crowd()] {
                let ids: Vec<String> = flock
                    .missions
                    .iter()
                    .flat_map(|m| m.workers.iter().map(|w| w.member.id.clone()))
                    .collect();
                for id in ids {
                    let mut flock = flock.clone();
                    let all = flock.missions.iter_mut().flat_map(|m| &mut m.workers);
                    for w in all.filter(|w| w.member.id == id) {
                        w.member.state = State::Waiting;
                    }
                    let mut scene = Scene::new(cols, rows_, flock).expect("a tree");
                    let mut painter = Painter::new(Plumage::Swallow, Fineness::Octant);
                    let quiet = labels(&scene).len();
                    scene.say(&id, "Which index?", 0);
                    let cells = painter.frame(&scene, &line(&scene));
                    let text = rows(&cells, usize::from(cols)).join("\n");
                    assert!(text.contains("Which index?"), "{id} at {cols}: {text}");
                    let read = labels(&scene)
                        .iter()
                        .filter(|l| {
                            let start: String = l.text.chars().take(2).collect();
                            let at = (l.row * scene.plan.w + l.x) as usize;
                            let there: String = cells[at..at + 2].iter().map(|c| c.ch).collect();
                            there == start
                        })
                        .count();
                    assert_eq!(read, quiet, "{id} at {cols}: a name is hidden\n{text}");
                }
            }
        }
    }

    #[test]
    fn who_waits_has_a_red_name() {
        for fine in [Fineness::Half, Fineness::Octant] {
            let mut flock = crowd();
            flock.missions[2].workers[1].member.state = State::Waiting;
            let scene = Scene::new(80, 24, flock).expect("a tree");
            let cells = Painter::new(Plumage::Swallow, fine).frame(&scene, &line(&scene));
            let red = cells
                .iter()
                .filter(|c| c.bg == hue::RED && c.ch.is_alphabetic());
            assert!(red.count() >= 4);
        }
    }

    #[test]
    fn what_is_merged_is_not_to_read() {
        let mut flock = small_flock();
        let scene = Scene::new(80, 24, flock.clone()).expect("a tree");
        assert!(line(&scene).counts.iter().any(|(s, _)| s == "1 to read"));
        flock.missions[0].workers[1].member.state = State::Published;
        let scene = Scene::new(80, 24, flock).expect("a tree");
        assert!(
            !line(&scene)
                .counts
                .iter()
                .any(|(s, _)| s.contains("to read"))
        );
    }

    #[test]
    fn wide_characters_take_two_columns() {
        let mut flock = small_flock();
        flock.missions[0].workers[0].member.name = "检索服务的测试任务".into();
        let scene = Scene::new(190, 50, flock).expect("a tree");
        let mut painter = Painter::new(Plumage::Swallow, Fineness::Octant);
        let cells = painter.frame(&scene, &line(&scene));
        let at = cells.iter().position(|c| c.ch == '检').expect("the name");
        assert_eq!((cells[at + 1].ch, cells[at + 2].ch), ('\0', '索'));
        assert_eq!(shorten("检索服务", 5), "检索…");
    }

    #[test]
    fn long_words_are_cut_and_say_so() {
        assert_eq!(wrap("one two three", 7, 2), ["one two", "three"]);
        assert_eq!(wrap("one two three four", 7, 2), ["one two", "three…"]);
        assert_eq!(wrap("incomprehensible", 6, 1), ["incom…"]);
    }

    #[test]
    fn a_long_name_can_keep_its_end() {
        assert_eq!(ends("refunds-api", 6), "re…api");
        assert_eq!(ends("refunds-web", 6), "re…web");
        assert!(ends("検索サービス", 6).width() <= 6);
    }
}
