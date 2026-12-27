//! From the scene to the characters of the screen.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::rc::Rc;

use ratatui::layout::Rect;

use super::canvas::{Canvas, Cell};
use super::flock::State;
use super::look::{self, Look, Plumage, Rank, Size};
use super::paint::{Fineness, Grid, Ink, WHITE, WOOD, hue, mix, round};
use super::scene::{Bird, Brood, Flight, Posture, Said, Scene};
use super::talk::fold;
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
    /// In the frame of a bubble: how to read a message whole, how to answer a question.
    pub whole: String,
    pub answer: String,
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
    /// Where the bubble is, and for which words: it is looked for once.
    bubble: Option<(u64, Bubble)>,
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
            bubble: None,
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
        let mut labels = labels(scene);
        let said = scene.said();
        let bubble = said.map(|said| self.bubble(scene, &said));
        // A name half hidden cannot be read: it is not there.
        labels.retain(|l| bubble.as_ref().is_none_or(|b| !b.hides(l)));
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
        if let Some((said, b)) = said.zip(bubble) {
            self.texts.push(area(b.left, b.top, b.w, b.h));
            b.draw(&mut canvas, scene, &said, line);
        }
        self.badge = bottom(&mut canvas, line);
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

    /// The bubble for these words. Birds that fly do not move it.
    fn bubble(&mut self, scene: &Scene, said: &Said<'_>) -> Bubble {
        let mut hasher = DefaultHasher::new();
        let still = (said.speaker, said.reader, said.head, said.text, said.call);
        (
            still,
            scene.settled,
            scene.parting(),
            scene.plan.w,
            scene.plan.h,
        )
            .hash(&mut hasher);
        // Who is chosen has its name in the way.
        scene.selected.hash(&mut hasher);
        let key = hasher.finish();
        match &self.bubble {
            Some((old, bubble)) if *old == key => bubble.clone(),
            _ => {
                let bubble = Bubble::new(scene, said);
                self.bubble = Some((key, bubble.clone()));
                bubble
            }
        }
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
            let (Some((x, _)), Some(spot)) = (b.home, b.spot) else {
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
            let bough = &scene.plan.boughs[spot.bough];
            let half = (9. * s.posture.look.size.u()).max(4.);
            let dim = if b.state == State::Resting { 0.55 } else { 0. };
            let x = s.posture.at.0.midpoint(x);
            let n = (half * k) as i32;
            for i in -n..n {
                let at = x + (f64::from(i) + 0.5) / k;
                let top = bough.top((at - scene.plan.crown.0).abs(), k);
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
        let twigs = b.twigs.min(nest::full(size));
        let key = (size, twigs, b.phase + 3);
        if self.nests.len() > KEPT {
            self.nests.clear();
        }
        let g = Rc::clone(
            self.nests
                .entry(key)
                .or_insert_with(|| Rc::new(nest::draw(fine, size, twigs, key.2))),
        );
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
                canvas.blit(chick, x, y - nest::seat(&g, chick, deep) - f64::from(hop));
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
                let deep = if small { 2. } else { 4. };
                let up = nest::seat(&g, egg, deep);
                canvas.blit(egg, x + f64::from(shake), y - up);
                glint(canvas, now + b.phase, x, y + deep - up, small);
            }
        }
        canvas.blit(&g, x, y);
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

/// A name, where it is written.
struct Label<'a> {
    /// `None`: the mission of a coordinator that is not there.
    bird: Option<&'a Bird>,
    text: String,
    ink: Ink,
    x: i32,
    row: i32,
}

/// The most characters of a name.
const NAME: usize = 24;
/// A longer name is cut, but never under this: less would say nothing.
const LEAST: usize = 12;

/// A name that looks for its place.
struct Tag<'a> {
    bird: Option<&'a Bird>,
    /// Its whole name, then without what its mission already says; for a mission, then shorter.
    names: Vec<String>,
    /// It says which mission this is: never cut, and the worker beside it leaves it its place.
    sign: bool,
    mission: Option<usize>,
    ink: Ink,
    /// Where its middle would be, and what it cannot go over.
    x: f64,
    from: f64,
    to: f64,
    row: i32,
}

/// The names, under the wood of each bird. A name can be read or it is not there: the bottom line
/// says the one of the bird chosen, in full.
fn labels(scene: &Scene) -> Vec<Label<'_>> {
    let mut tags = tags(scene);
    // Who is chosen, then who needs the person, then the ranks; a short name before a long one,
    // which would take the place of two.
    tags.sort_by_key(|t| {
        let picked = t
            .bird
            .is_some_and(|b| scene.selected.as_ref() == Some(&b.id));
        let calls = t.bird.is_some_and(|b| b.state == State::Waiting);
        let rank = t.bird.map_or(1, |b| match b.rank {
            Rank::Lead => 0,
            Rank::Coordinator => 1,
            Rank::Worker => 2,
            Rank::Chick => 3,
        });
        (!picked, !calls, rank, t.names[1].width())
    });
    // One mission says its names one way: whole, or all without what they share.
    let whole: Vec<Label<'_>> = place(scene, &tags, |_| 0);
    let missing: Vec<usize> = tags
        .iter()
        .filter(|t| !whole.iter().any(|l| l.is(t)))
        .filter_map(|t| t.mission)
        .collect();
    if missing.is_empty() {
        return whole;
    }
    place(scene, &tags, |t| {
        usize::from(t.mission.is_some_and(|m| missing.contains(&m)))
    })
}

fn tags(scene: &Scene) -> Vec<Tag<'_>> {
    let plan = &scene.plan;
    let wide = f64::from(plan.w);
    let mut tags = Vec::new();
    let near = plan.boughs.iter().filter(|b| b.stem.is_none());
    let near = near.map(|b| b.y).fold(f64::MAX, f64::min);
    let leads = scene.birds.iter().filter(|b| b.rank == Rank::Lead);
    let homes: Vec<(&Bird, f64)> = leads.filter_map(|b| Some((b, b.home?.0))).collect();
    let u = plan.sizes.lead.u();
    for (n, (b, x)) in homes.iter().enumerate() {
        let (from, to, y) = if homes.len() > 1 {
            // Coordinators are close under them: the first and the last have the sky beside them.
            let y = plan.crown.1 - 8. * u;
            match n {
                0 => (0., x - 13. * u, y),
                _ if n + 1 == homes.len() => (x + 13. * u, wide, y),
                _ => continue,
            }
        } else {
            // On the trunk, between the coordinators of the first boughs.
            let free = if near - plan.crown.1 > 22. * plan.sizes.coordinator.u() {
                wide
            } else {
                plan.first - 5. * plan.sizes.coordinator.u()
            };
            let (from, to) = (plan.crown.0 - free, plan.crown.0 + free);
            (from.max(0.), to.min(wide), plan.crown.1 + 3.)
        };
        tags.push(Tag {
            bird: Some(b),
            names: vec![b.name.clone(), b.name.clone()],
            sign: false,
            mission: None,
            ink: name_ink(b),
            x: x.clamp(from, to.max(from)),
            from,
            to,
            row: y as i32 / 2,
        });
    }
    let missions: Vec<&super::flock::Mission> = scene.missions().collect();
    let sign = |tag: &mut Tag<'_>, mission: usize| {
        let mut names = scene.signs[mission].clone();
        if names.len() == 1 {
            names.push(names[0].clone());
        }
        (tag.names, tag.sign, tag.mission) = (names, true, Some(mission));
    };
    for b in &scene.birds {
        let (Some((x, _)), Some(spot), true) = (b.home, b.spot, says_something(&b.name)) else {
            continue;
        };
        let bough = &plan.boughs[spot.bough];
        let beside = plan.nest > 0. && b.rank == Rank::Worker;
        let x = x + if beside { 5. * bough.side } else { 0. };
        let mut tag = tag(plan, Some(b), &b.name, name_ink(b), x, bough);
        tag.names[1].clone_from(&b.short);
        tag.mission = b.mission;
        if let (Rank::Coordinator, Some(mission)) = (b.rank, b.mission) {
            sign(&mut tag, mission);
        }
        tags.push(tag);
    }
    // A mission without its coordinator still has its name, where the bough is born.
    for (n, (mission, head)) in missions.iter().zip(&plan.heads).enumerate() {
        if let (None, Some(spot)) = (&mission.coordinator, head) {
            let bough = &plan.boughs[spot.bough];
            let ink = super::flock::chief(mission.slot).1;
            let x = plan.at(*spot).0;
            let mut tag = tag(plan, None, &mission.name, ink, x, bough);
            sign(&mut tag, n);
            tags.push(tag);
        }
    }
    tags
}

/// Each name in turn, where it hides no other.
fn place<'a>(scene: &Scene, tags: &[Tag<'a>], form: impl Fn(&Tag<'a>) -> usize) -> Vec<Label<'a>> {
    let mut out: Vec<Label<'a>> = Vec::new();
    for t in tags {
        let form = form(t);
        let name = &t.names[form];
        let span = |l: &Label<'_>| (l.x - 1, l.x + l.text.width() as i32 + 1);
        let taken: Vec<(i32, i32)> = out.iter().filter(|l| l.row == t.row).map(span).collect();
        let (low, high) = (
            t.from.ceil() as i32,
            (t.to.floor() as i32).min(scene.plan.w),
        );
        let fits = |text: &str, low: i32, high: i32, aside: i32| {
            let n = text.width() as i32;
            let x = round(t.x - f64::from(n) / 2.) as i32;
            // The name of a lead is on the trunk, wherever its bird stands.
            let x = if t.bird.is_some_and(|b| b.rank == Rank::Lead) {
                x.min(high - n).max(low)
            } else {
                x
            };
            // A little aside is still under its bird.
            (0..=aside).flat_map(|d| [x - d, x + d]).find(|&x| {
                x >= low && x + n <= high && taken.iter().all(|k| x >= k.1 || x + n <= k.0)
            })
        };
        let limit = NAME.min((high - low).max(0) as usize);
        let found = if t.sign {
            // Over the first worker too, whose name then leaves; and shorter if it must be.
            let step = scene.plan.step as i32;
            let wide = if t.x < scene.plan.crown.0 {
                (low - step, high)
            } else {
                (low, high + step)
            };
            let names = t.names[form..]
                .iter()
                .take(if form == 0 { 1 } else { usize::MAX });
            names.filter(|name| name.width() <= NAME).find_map(|name| {
                let near = fits(name, low, high, 6);
                let over = || {
                    let (low, high) = (wide.0.max(0), wide.1.min(scene.plan.w));
                    fits(name, low, high, 12).filter(|_| form > 0)
                };
                near.or_else(over).map(|x| (name.clone(), x))
            })
        } else if name.width() <= limit {
            fits(name, low, high, 3).map(|x| (name.clone(), x))
        } else {
            (LEAST..=limit).rev().find_map(|most| {
                let text = ends(name, most);
                fits(&text, low, high, 3).map(|x| (text, x))
            })
        };
        // Two names cut into the same one would lie.
        let found =
            found.filter(|(text, _)| !out.iter().any(|l| l.text == *text && *text != *name));
        if let Some((text, x)) = found {
            out.push(Label {
                bird: t.bird,
                text,
                ink: t.ink,
                x,
                row: t.row,
            });
        }
    }
    out
}

impl Label<'_> {
    fn is(&self, tag: &Tag<'_>) -> bool {
        match (self.bird, tag.bird) {
            (Some(a), Some(b)) => a.id == b.id,
            (None, None) => self.row == tag.row && tag.names.contains(&self.text),
            _ => false,
        }
    }
}

/// A name with no letter and no digit, as `_`, is written under no bird.
fn says_something(name: &str) -> bool {
    name.chars().any(char::is_alphanumeric)
}

fn tag<'a>(
    plan: &super::layout::Plan,
    bird: Option<&'a Bird>,
    name: &str,
    ink: Ink,
    x: f64,
    bough: &super::layout::Bough,
) -> Tag<'a> {
    let mut tag = Tag {
        bird,
        names: vec![name.to_owned(), name.to_owned()],
        sign: false,
        mission: None,
        ink,
        x,
        from: 0.,
        to: f64::from(plan.w),
        row: plan.name_line(bough) / 2,
    };
    // At the birth of a bough: neither over the other side nor over the first worker.
    if bough.stem.is_none() && bird.is_none_or(|b| b.rank == Rank::Coordinator) {
        let near = plan.crown.0;
        let twigs = plan
            .boughs
            .iter()
            .filter(|b| b.level == bough.level && b.stem.is_some());
        let first = twigs.map(|b| b.from).fold(f64::from(plan.w), f64::min);
        let far = plan.crown.0 + bough.side * first;
        tag.from = near.min(far).max(0.);
        tag.to = near.max(far).min(f64::from(plan.w));
    }
    tag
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

/// The colour of what a bird needs.
fn name_ink(b: &Bird) -> Ink {
    match (b.rank, b.state) {
        (_, State::Waiting) => hue::RED,
        (_, State::Finished) => hue::YELLOW,
        (_, State::Blocked) => hue::PEACH,
        (Rank::Coordinator, _) => b.scarf.unwrap_or(hue::SOFT),
        (Rank::Chick, _) | (_, State::Resting) => hue::FAINT,
        _ => hue::SOFT,
    }
}

/// Write the names. Who waits for the person is on a red ground: it is seen first, whatever the
/// size of the birds.
fn names(canvas: &mut Canvas, scene: &Scene, labels: &[Label<'_>]) {
    for l in labels {
        let state = l.bird.map(|b| b.state);
        let picked = l
            .bird
            .is_some_and(|b| scene.selected.as_ref() == Some(&b.id));
        let (ink, ground) = match (picked, state) {
            (true, _) => (BAR, Some(PICKED)),
            (_, Some(State::Waiting)) => (BAR, Some(l.ink)),
            _ => (l.ink, None),
        };
        canvas.text(l.x, l.row, &l.text, ink, ground);
    }
}

/// The words of somebody, in a frame over the tree. One at a time, so it can be large.
#[derive(Debug, Clone)]
struct Bubble {
    lines: Vec<String>,
    /// More was said than what it shows.
    cut: bool,
    /// In characters.
    left: i32,
    top: i32,
    w: i32,
    h: i32,
}

impl Bubble {
    /// Where it hides the least: never who speaks nor who listens if it can be, then who waits for
    /// the person, then the others. A narrow window gives it all its width, at the top or lower.
    fn new(scene: &Scene, said: &Said<'_>) -> Self {
        let (cols, rows) = (scene.plan.w, scene.plan.h / 2 - 1);
        let band = cols < 100;
        let most = if band {
            cols - 6
        } else {
            (cols / 3).clamp(44, 60)
        };
        let lines = if rows < 30 { 3 } else { 5 };
        let (lines, cut) = fold(said.text, most as usize, lines);
        let widest = lines.iter().map(|l| l.width()).max().unwrap_or(0);
        // The frame has words too: who speaks, how many wait, the key.
        let w = if band {
            cols - 2
        } else {
            (widest.max(said.head.width() + 14).max(26) as i32 + 4).min(most + 4)
        };
        let h = lines.len() as i32 + 2;
        let mut in_the_way = Vec::new();
        for b in &scene.birds {
            let Some((x, y)) = b.home else { continue };
            let u = scene.size(b.rank).u();
            let to = said.reader == Some(&b.id);
            let weight = if to || said.speaker == b.id || scene.selected.as_ref() == Some(&b.id) {
                12.
            } else if b.state == State::Waiting {
                6.
            } else {
                1.
            };
            // The bird, then its nest and its name under it.
            let low = y / 2. + 3.;
            in_the_way.push((x - 9. * u, y / 2. - 9. * u, x + 9. * u, low, weight));
        }
        // A V needs its sky.
        if scene.parting() {
            let sky = scene.plan.crown.1 / 2. + 2.;
            in_the_way.push((scene.plan.crown.0, 0., f64::from(cols), sky, 6.));
        }
        let speaker = scene.birds.iter().find(|b| b.id == said.speaker);
        let (x, y) = speaker.and_then(|b| b.home).unwrap_or(scene.plan.crown);
        let cost = |left: i32, top: i32| {
            let (l, t) = (f64::from(left), f64::from(top));
            let (r, b) = (l + f64::from(w), t + f64::from(h));
            let hidden: f64 = in_the_way
                .iter()
                .map(|k| {
                    (r.min(k.2) - l.max(k.0)).max(0.) * (b.min(k.3) - t.max(k.1)).max(0.) * k.4
                })
                .sum();
            // Not far from who speaks.
            let aside = (l.midpoint(r) - x).abs() / 2.;
            hidden + aside + (t.midpoint(b) - y / 2. + 4.).abs()
        };
        let lefts = if band {
            1..=1
        } else {
            1..=(cols - w - 1).max(1)
        };
        let mut best = (f64::MAX, 1, 0);
        for top in 0..=(rows - h).max(0) {
            for left in lefts.clone().step_by(3) {
                let cost = cost(left, top);
                if cost < best.0 {
                    best = (cost, left, top);
                }
            }
        }
        Self {
            lines,
            cut,
            left: best.1,
            top: best.2,
            w,
            h,
        }
    }

    fn hides(&self, l: &Label<'_>) -> bool {
        let right = l.x + l.text.width() as i32;
        (self.top..self.top + self.h).contains(&l.row)
            && l.x < self.left + self.w
            && right > self.left
    }

    fn draw(&self, canvas: &mut Canvas, scene: &Scene, said: &Said<'_>, line: &Line) {
        let (left, top, w) = (self.left, self.top, self.w);
        let bird = scene.birds.iter().find(|b| b.id == said.speaker);
        let (back, ink, edge) = if said.call {
            (0x4a1f33, 0xffe3ea, hue::RED)
        } else {
            let coat = bird.map_or(hue::MAUVE, |b| b.coat);
            (0xf6ecec, 0x231c38, mix(coat, 0x231c38, 0.4))
        };
        // Its tail, when who speaks is right over it or right under it.
        if let Some((x, y)) = bird.and_then(|b| b.home) {
            let foot = round(x);
            let (high, low) = (f64::from(top * 2), f64::from((top + self.h) * 2));
            let inside = foot > f64::from(left + 2) && foot < f64::from(left + w - 3);
            let tail = if y >= low {
                Some([low, low + 1.])
            } else if y <= high {
                Some([high - 1., high - 2.])
            } else {
                None
            };
            if let Some([wide, thin]) = tail.filter(|_| inside) {
                for i in -1..=1 {
                    canvas.dot(foot + f64::from(i), wide, back);
                }
                canvas.dot(foot, thin, back);
            }
        }
        let rule = |n: i32| "─".repeat(n.max(0) as usize);
        let mut frame = |row: i32, start: &str, title: &str, end: &str, close: &str| {
            let used = 4 + (title.width() + end.width()) as i32;
            canvas.text(left, row, start, edge, Some(back));
            canvas.text(left + 2, row, title, ink, Some(back));
            let from = left + 2 + title.width() as i32;
            canvas.text(from, row, &rule(w - used), edge, Some(back));
            canvas.text(from + w - used, row, end, ink, Some(back));
            canvas.text(left + w - 2, row, close, edge, Some(back));
        };
        let waits = match said.more {
            0 => String::new(),
            more => format!(" +{more} "),
        };
        let room = (w - 6) as usize - waits.width();
        let title = format!(" {} ", shorten(said.head, room));
        frame(top, "╭─", &title, &waits, "─╮");
        let key = if said.call && said.id.is_none() {
            &line.answer
        } else if said.id.is_some() && self.cut {
            &line.whole
        } else {
            ""
        };
        let key = if key.is_empty() {
            String::new()
        } else {
            format!(" {key} ")
        };
        frame(top + self.h - 1, "╰─", "", &key, "─╯");
        for (row, l) in (top + 1..).zip(&self.lines) {
            canvas.text(left, row, "│ ", edge, Some(back));
            canvas.text(left + 2, row, l, ink, Some(back));
            // The line is a block: nothing of the drawing shows after the last word.
            let rest = " ".repeat((w - 4) as usize - l.width().min((w - 4) as usize));
            canvas.text(left + 2 + l.width() as i32, row, &rest, ink, Some(back));
            canvas.text(left + w - 2, row, " │", edge, Some(back));
        }
    }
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
    let birds = shown.iter().map(|s| Some(&scene.birds[s.index]));
    birds
        .chain(labels.iter().map(|l| l.bird))
        .zip(kept(scene, shown, labels))
        .filter_map(|(b, area)| Some((b.filter(|b| b.rank != Rank::Chick)?, area)))
        .map(|(b, (left, top, right, bottom))| {
            let at = |v: i32| v.max(0) as u16;
            let (x, y) = (at(left), at(top) / 2);
            let area = Rect::new(x, y, at(right) - x, at(bottom).div_ceil(2) - y);
            (area.intersection(window), b.id.clone())
        })
        .collect()
}

/// The bottom line: what it says, and what needs the person.
fn bottom(canvas: &mut Canvas, line: &Line) -> Option<(u16, u16)> {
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
    let room = usize::try_from(right - 10).unwrap_or(0);
    canvas.text(8, row, &shorten(&line.said, room), hue::SOFT, Some(BAR));
    badge
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::birds::demo::{STORY, crowd, line, long_names, small_flock, story};
    use crate::birds::flock::Flock;
    use crate::birds::paint::CLEAR;

    fn rows(cells: &[Cell], cols: usize) -> Vec<String> {
        cells
            .chunks(cols)
            .map(|r| r.iter().map(|c| c.ch).collect())
            .collect()
    }

    /// What is in a nest touches the twigs or the wood, however few commits made it, and it is not
    /// buried under them.
    #[test]
    fn an_egg_never_floats_over_its_nest() {
        let painted = |g: &Grid, x: i32, y: i32| {
            let (x, y) = (g.ax + x, g.ay + y);
            let inside = (0..g.w).contains(&x) && (0..g.h).contains(&y);
            inside && g.px[(y * g.w + x) as usize] != CLEAR
        };
        let check = |fine, size: Size, twigs, seed| {
            let nest = nest::draw(fine, size, twigs, seed);
            let deep = if size.small() { 2. } else { 4. };
            for (what, brood) in [
                ("egg", look::egg(fine, size, hue::BLUE, false)),
                ("chick", hatch::draw(fine, size, hue::BLUE, 1)),
            ] {
                let up = (nest::seat(&nest, &brood, deep) * nest.kf()) as i32;
                let wide = || -brood.ax..brood.w - brood.ax;
                let row = |y: &i32| wide().any(|x| painted(&brood, x, *y));
                let low = (-brood.ay..brood.h - brood.ay).rev().find(row);
                let low = low.expect("a drawing");
                // The row right under it, from the top of the wood.
                let under = low + 1 - up;
                let held = |x: i32| painted(&nest, x, under) || painted(&nest, x, under - 1);
                assert!(
                    under >= 0 || wide().any(|x| painted(&brood, x, low) && held(x)),
                    "{what} {fine:?} {size:?}, {twigs} twigs, seed {seed}: {under}"
                );
            }
        };
        for fine in [Fineness::Half, Fineness::Octant] {
            for size in [100, 90, 74, 68, 60, 40].map(Size) {
                for twigs in 0..=nest::full(size) {
                    for seed in 3..43 {
                        check(fine, size, twigs, seed);
                    }
                }
            }
        }
    }

    /// A name can be read or it is not there: never a stump, never two that look the same.
    #[test]
    fn a_name_is_readable_or_absent_and_most_are_there() {
        for (cols, rows_, flock, least) in [
            (80, 24, crowd(), 25),
            (80, 24, long_names(6), 20),
            (120, 40, crowd(), 30),
            (120, 40, long_names(6), 29),
            (190, 50, long_names(6), 30),
        ] {
            let scene = Scene::new(cols, rows_, flock).expect("a tree");
            let labels = labels(&scene);
            assert!(labels.len() >= least, "{} at {cols}", labels.len());
            let mut said = Vec::new();
            for l in &labels {
                let b = l.bird.expect("its bird");
                let whole = l.text == b.name || l.text == b.short;
                assert!(whole || l.text.width() >= LEAST, "{}", l.text);
                said.push((b.mission, l.text.clone()));
            }
            said.sort();
            let many = said.len();
            said.dedup();
            assert_eq!(said.len(), many);
            let cells =
                Painter::new(Plumage::Swallow, Fineness::Octant).frame(&scene, &line(&scene));
            let text = rows(&cells, usize::from(cols)).join("\n");
            for l in &labels {
                assert!(text.contains(&l.text), "{} is hidden\n{text}", l.text);
            }
        }
    }

    /// The name of the coordinator says which mission this is: it goes before those of the workers.
    #[test]
    fn every_mission_is_named_and_none_is_cut() {
        for (cols, rows_) in [(80, 24), (100, 30), (120, 40), (190, 50)] {
            for mut flock in [
                crowd(),
                long_names(6),
                long_names(3),
                super::super::demo::missions(5),
            ] {
                for wordy in [false, true] {
                    if wordy {
                        flock.missions[0].name = "authentication-rework-0-24-2".to_owned();
                    }
                    let scene = Scene::new(cols, rows_, flock.clone()).expect("a tree");
                    let labels = labels(&scene);
                    let mut said: Vec<&str> = Vec::new();
                    for (n, mission) in flock.missions.iter().enumerate() {
                        let own = |l: &&Label<'_>| {
                            l.bird.is_some_and(|b| {
                                b.rank == Rank::Coordinator && b.mission == Some(n)
                            })
                        };
                        let all: Vec<&str> = labels.iter().map(|l| &*l.text).collect();
                        let own = labels.iter().find(own);
                        let own =
                            own.unwrap_or_else(|| panic!("{} at {cols}: {all:?}", mission.name));
                        assert!(!own.text.contains('…'), "{}", own.text);
                        assert!(!said.contains(&&*own.text), "{}", own.text);
                        said.push(&own.text);
                    }
                }
            }
        }
    }

    #[test]
    fn a_name_says_once_what_its_mission_says() {
        let scene = Scene::new(80, 24, long_names(3)).expect("a tree");
        let labels = labels(&scene);
        let garde = |l: &&Label<'_>| l.text.starts_with("garde");
        assert_eq!(labels.iter().find(garde).map(|l| &*l.text), Some("garde"));
        let scene = Scene::new(80, 24, long_names(1)).expect("a tree");
        assert!(
            self::labels(&scene)
                .iter()
                .any(|l| l.text == "garde-0-24-2")
        );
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

    const LONG: &str = "La requête est prête : j'ai ajouté l'index et mesuré, voir \
        https://github.com/volee-org/volee/pull/205/files#diff-0123456789abcdef0123456789abcdef01234567 \
        pour le détail.\n\nReste l'anticonstitutionnellement long cas des noms, que je reprends \
        demain avec les captures, puis la relecture de la page et de tout le reste.";

    /// The words in the bubble, row by row, without its frame.
    fn bubble_of(text: &[String]) -> Vec<String> {
        let inside = text.iter().filter_map(|row| {
            let (_, after) = row.split_once("│ ")?;
            Some(after.split_once(" │")?.0.trim_end().to_owned())
        });
        inside.collect()
    }

    /// Several lines cut between words, who speaks to whom, and no name cut by the frame.
    #[test]
    fn a_long_message_can_be_read_at_every_size() {
        for (cols, rows_, least) in [(80, 24, 3), (120, 40, 5), (190, 50, 5)] {
            for flock in [small_flock(), crowd()] {
                let mut scene = Scene::new(cols, rows_, flock.clone()).expect("a tree");
                for m in &flock.missions {
                    let chief = m.coordinator.as_ref().expect("a coordinator");
                    for w in m.workers.iter().step_by(3) {
                        let (from, to) = (&w.member.id, &chief.id);
                        scene.hear(Scene::new(cols, rows_, flock.clone()).expect("a tree"));
                        scene.tell(Some("m1"), from, Some(to), LONG);
                        scene.read_on(1);
                        let mut line = line(&scene);
                        line.whole = "m whole message".to_owned();
                        let cells =
                            Painter::new(Plumage::Swallow, Fineness::Octant).frame(&scene, &line);
                        let text = rows(&cells, usize::from(cols));
                        let all = text.join("\n");
                        let said = bubble_of(&text);
                        assert_eq!(said.len(), least, "{from} at {cols}\n{all}");
                        assert!(said[0].starts_with("La requête est prête"), "{all}");
                        assert!(said[least - 1].ends_with('…'), "{all}");
                        let head = format!("{} → {}", w.member.name, m.name);
                        assert!(all.contains(&head), "{head}\n{all}");
                        assert!(all.contains("m whole message"), "{all}");
                        // Who speaks and who listens are in sight.
                        let b = Bubble::new(&scene, &scene.said().expect("said"));
                        for id in [from, to] {
                            let b2 = scene.birds.iter().find(|b| b.id == *id).expect("a bird");
                            let (x, y) = b2.home.expect("a place");
                            let (x, y) = (x as i32, (y / 2.) as i32 - 1);
                            let over = (b.left..b.left + b.w).contains(&x)
                                && (b.top..b.top + b.h).contains(&y);
                            assert!(!over, "{id} is hidden at {cols}\n{all}");
                        }
                        let seen = labels(&scene).into_iter().filter(|l| !b.hides(l));
                        for l in seen {
                            assert!(all.contains(&l.text), "{} is cut\n{all}", l.text);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn one_bubble_says_how_many_wait_and_a_question_how_to_answer() {
        let mut flock = small_flock();
        flock.missions[1].workers[0].member.state = State::Waiting;
        let mut scene = Scene::new(80, 24, flock).expect("a tree");
        scene.call("search/index", "Which index?");
        let mut line = line(&scene);
        line.answer = "f2 answer".to_owned();
        let mut painter = Painter::new(Plumage::Swallow, Fineness::Half);
        let mut seen = |scene: &Scene| rows(&painter.frame(scene, &line), 80).join("\n");
        let text = seen(&scene);
        assert!(
            text.contains("Which index?") && text.contains("f2 answer"),
            "{text}"
        );
        for _ in 0..3 {
            scene.message("basket/basket-api", "coord-basket", "Ready.");
        }
        scene.tick();
        let text = seen(&scene);
        assert!(text.contains("Ready.") && text.contains("+2"), "{text}");
        assert!(!text.contains("Which index?"), "one at a time\n{text}");
        // The bird the person chose comes first.
        scene.select(Some("search/index"));
        scene.hold(true);
        assert!(seen(&scene).contains("Which index?"));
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
    fn a_long_name_can_keep_its_end() {
        assert_eq!(ends("refunds-api", 6), "re…api");
        assert_eq!(ends("refunds-web", 6), "re…web");
        assert!(ends("検索サービス", 6).width() <= 6);
    }

    #[test]
    fn a_name_that_says_nothing_is_not_written() {
        let mut flock = small_flock();
        let written = |flock: Flock| {
            let scene = Scene::new(190, 50, flock).expect("a tree");
            let tags = tags(&scene);
            tags.into_iter().filter_map(|t| t.bird).count()
        };
        let all = written(flock.clone());
        "_".clone_into(&mut flock.missions[0].workers[0].member.name);
        assert_eq!(written(flock.clone()), all - 1);
        "7".clone_into(&mut flock.missions[0].workers[0].member.name);
        assert_eq!(written(flock), all);
    }
}
