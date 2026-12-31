//! From the scene to the characters of the screen.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::rc::Rc;

use ratatui::layout::Rect;
use unicode_width::{UnicodeWidthChar as _, UnicodeWidthStr as _};

use super::backdrop::{self, Backdrop};
use super::brood::{self, Cut, Drawing, STRAW};
use super::canvas::{Canvas, Cell};
use super::flock::State;
use super::frames::{Bubble, Nook, Panel};
use super::look::{self, Look, Plumage, Pose, Rank, Size};
use super::names::{Label, labels, shorten};
use super::oak::Step;
use super::paint::{Fineness, Grid, Ink, WHITE, WOOD, hue, mix, round};
use super::scene::{Bird, Brood, Flight, Posture, Said, Scene, Stray};

const BAR: Ink = 0x181825;
/// The ground of the name the keys are on.
const PICKED: Ink = 0xf5e0dc;

/// What the bottom line says. The counts come from who opens the screen: the birds never count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    /// The name of the screen, in the corner; the birds' when there is none.
    pub head: Option<String>,
    /// On the left.
    pub said: String,
    /// That is only what the chosen bird does: who waits may take its place, when there is no room
    /// for its bubble.
    pub idle: bool,
    /// On the right, the most urgent first.
    pub counts: Vec<(String, Ink)>,
    /// What waits for the person, on a red ground, before the counts.
    pub badge: Option<String>,
    /// In the frame of a bubble: how to read a message whole, how to answer a question.
    pub whole: String,
    pub answer: String,
}

/// Draws a scene, and keeps every drawing it made: a bird is painted once for each of its looks,
/// and the tree once for each of its shapes.
#[derive(Debug, Clone)]
pub struct Painter {
    /// Where each bird was last drawn, in characters.
    places: Vec<(Rect, String)>,
    /// Where words were written, in characters.
    texts: Vec<Rect>,
    /// Where the badge was: its first column and its width.
    badge: Option<(u16, u16)>,
    /// Where the bubble is, and for which words: it is looked for once.
    bubble: Option<(u64, Option<Bubble>)>,
    /// The same for what the chosen bird does.
    panel: Option<(u64, Option<Panel>)>,
    plumage: Plumage,
    fine: Fineness,
    back: Option<Backdrop>,
    birds: HashMap<Look, Rc<Grid>>,
    nests: HashMap<Drawing, Rc<Grid>>,
    /// The envelope.
    letter: Rc<Grid>,
}

/// Drawings kept before they are all forgotten.
const KEPT: usize = 1500;

struct Shown {
    index: usize,
    posture: Posture,
    grid: Rc<Grid>,
    /// Its nest, and whether the bird sits in it.
    brood: Option<Brood>,
}

impl Painter {
    /// A painter for one plumage, on a terminal of this fineness.
    pub fn new(plumage: Plumage, fine: Fineness) -> Self {
        Self {
            places: Vec::new(),
            texts: Vec::new(),
            badge: None,
            bubble: None,
            panel: None,
            plumage,
            fine,
            back: None,
            birds: HashMap::new(),
            nests: HashMap::new(),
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

    /// Where words were last written: the names, the frames and the bottom line.
    pub(crate) fn texts(&self) -> &[Rect] {
        &self.texts
    }

    /// Where the badge was last drawn: its first column and its width.
    pub(crate) fn badge(&self) -> Option<(u16, u16)> {
        self.badge
    }

    /// The characters of the scene as it is now, row by row.
    pub fn frame(&mut self, scene: &Scene, line: &Line) -> Vec<Cell> {
        let mut back = Backdrop::follow(self.back.take(), scene, self.fine);
        let canvas = &mut back.canvas;
        let shown = self.shown(scene);
        let mut labels = labels(scene);
        let said = scene.said();
        let (bubble, panel) = self.frames(scene, said.as_ref());
        let nooks: Vec<Nook> = (bubble.iter().map(|b| b.at))
            .chain(panel.iter().map(|p| p.1.at))
            .collect();
        // A name half hidden cannot be read: it is not there.
        labels.retain(|l| !nooks.iter().any(|n| n.hides(l)));
        backdrop::sky(canvas, &back.drawing, scene, &labels);
        bud(canvas, scene);
        for s in shown.iter().filter(|s| !s.posture.look.air) {
            light(canvas, &back.drawing, scene, s);
        }
        let mut counts = Vec::new();
        for s in shown.iter().filter(|s| !s.posture.look.air) {
            let inside = s.brood.as_ref().is_some_and(|b| b.nest.sat_in);
            if !inside {
                counts.extend(self.nest(canvas, scene, &scene.birds[s.index], s.brood.as_ref()));
            }
            canvas.blit(&s.grid, s.posture.at.0, s.posture.at.1);
            if inside {
                counts.extend(self.nest(canvas, scene, &scene.birds[s.index], s.brood.as_ref()));
            }
            mark(canvas, scene, &labels, s);
        }
        for (b, brood) in scene.lone_nests() {
            counts.extend(self.nest(canvas, scene, b, Some(&brood)));
        }
        for s in shown.iter().filter(|s| s.posture.look.air) {
            counts.extend(self.nest(canvas, scene, &scene.birds[s.index], s.brood.as_ref()));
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
        for s in &scene.strays {
            let grid = self.bird(&stray(s, scene.now));
            canvas.blit(&grid, s.at.0, s.at.1);
        }
        for (x, row, words) in counts {
            canvas.text(x, row, &words, 0xfff3cf, Some(STRAW[0]));
        }
        // Names come after the wings: a name never disappears.
        names(canvas, &back.drawing, scene, &labels);
        let area = |x: i32, y: i32, w: i32, h: i32| {
            let at = |v: i32| v.max(0) as u16;
            Rect::new(at(x), at(y), at(w), at(h))
        };
        self.texts.clear();
        let name = |l: &Label<'_>| area(l.x, l.row, l.wide(), 1);
        self.texts.extend(labels.iter().map(name));
        self.texts.push(area(0, canvas.rows - 1, canvas.cols, 1));
        self.texts
            .extend(nooks.iter().map(|n| area(n.left, n.top, n.w, n.h)));
        let bubble = said.as_ref().zip(bubble);
        if let Some((said, b)) = &bubble {
            b.point(canvas, scene, said);
        }
        if let Some((b, panel)) = &panel {
            panel.point(canvas, b);
            panel.draw(canvas);
        }
        if let Some((said, b)) = &bubble {
            b.draw(canvas, scene, said, line);
        }
        // Who waits is said here when its bubble gave way.
        let unsaid = said.filter(|_| line.idle && bubble.is_none());
        let unsaid = unsaid.map(|s| {
            let words: Vec<&str> = s.text.split_whitespace().collect();
            format!("{} · {}", s.head, words.join(" "))
        });
        self.badge = bottom(canvas, line, unsaid.as_deref().unwrap_or(&line.said));
        self.places = places(scene, &shown, &labels);
        let cells = back.cells(scene, &labels, &nooks);
        self.back = Some(back);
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
                    brood: scene.brood(b),
                });
            }
        }
        out
    }

    /// The bubble, and what the bird the person chose does: both when neither covers the other.
    /// Else what they just chose comes before the question of another: a wait may last for hours.
    /// A message only takes its time, and the question of the chosen bird is what it does.
    fn frames<'a>(
        &mut self,
        scene: &'a Scene,
        said: Option<&Said<'_>>,
    ) -> (Option<Bubble>, Option<(&'a Bird, Panel)>) {
        let chosen = scene.chosen();
        let panel = chosen.and_then(|b| Some((b, self.panel(scene, b)?)));
        let Some(said) = said else {
            return (None, panel);
        };
        let Some((b, card)) = panel else {
            return (self.bubble(scene, said, None), None);
        };
        let bubble = self.bubble(scene, said, Some((b, card.at)));
        let room = bubble.as_ref().is_none_or(|b| !b.at.meets(&card.at));
        (bubble, room.then_some((b, card)))
    }

    /// The bubble for these words, beside `card`, that of this bird, or in its place. Birds that fly
    /// do not move it.
    fn bubble(
        &mut self,
        scene: &Scene,
        said: &Said<'_>,
        card: Option<(&Bird, Nook)>,
    ) -> Option<Bubble> {
        let still = (said.speaker, said.reader, said.head, said.text, said.call);
        let key = key(scene, &(still, card.map(|c| c.1)));
        match &self.bubble {
            Some((old, bubble)) if *old == key => bubble.clone(),
            _ => {
                let gives_way = card.is_some_and(|(b, _)| said.call && said.speaker != b.id);
                let beside = Bubble::new(scene, said, card.map(|c| c.1));
                let bubble = match beside {
                    None if !gives_way => Bubble::new(scene, said, None),
                    beside => beside,
                };
                self.bubble = Some((key, bubble.clone()));
                bubble
            }
        }
    }

    /// What the chosen bird does; its frame stays where it is while its size does.
    fn panel(&mut self, scene: &Scene, b: &Bird) -> Option<Panel> {
        let waiting: Vec<&str> = scene.waiting().collect();
        let mission = b.mission.map(|n| &scene.missions()[n].name);
        let facts = scene.facts(b, usize::MAX);
        let key = key(scene, &(&b.id, &b.name, mission, facts, waiting));
        match &self.panel {
            Some((old, panel)) if *old == key => panel.clone(),
            _ => {
                let panel = Panel::new(scene, b);
                self.panel = Some((key, panel.clone()));
                panel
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

    /// The nest of a bird, and how many more it holds than what it shows.
    fn nest(
        &mut self,
        canvas: &mut Canvas,
        scene: &Scene,
        b: &Bird,
        brood: Option<&Brood>,
    ) -> Option<(i32, i32, String)> {
        let Brood { nest, held, more } = brood?;
        if self.nests.len() > KEPT {
            self.nests.clear();
        }
        let turned = |z: usize| b.off(z) & 1 == 1;
        let (fine, now) = (self.fine, scene.now);
        let room = brood::room(nest.size);
        let small = room.cut == Cut::Small;
        let rim =
            f64::from(brood::Shape::of(fine, nest.size, nest.twigs).rim) / f64::from(fine.grain());
        let mut glints = Vec::new();
        for (z, (drawing, x, y)) in brood::lay(fine, nest, self.plumage, held, turned)
            .into_iter()
            .enumerate()
        {
            let grid = self
                .nests
                .entry(drawing)
                .or_insert_with(|| Rc::new(drawing.paint(fine)));
            let mut x = x;
            if let Drawing::Egg { cracked, .. } = drawing {
                // About to open, it shakes; to read, it shines.
                if cracked && now % 4 < 2 {
                    x += 1. / f64::from(fine.grain());
                }
                let (dx, dy) = match room.cut {
                    Cut::Large => (3., 5.),
                    Cut::Medium => (2., 5.),
                    Cut::Small => (2., 3.),
                };
                glints.push((now + b.off(z), x + dx, nest.at.1 - rim - dy));
            }
            canvas.blit(grid, x, y);
        }
        for (beat, x, y) in glints {
            glint(canvas, beat, x, y);
        }
        (*more > 0 && nest.grown >= 1.).then(|| {
            let words = format!("+{more}");
            let x = round(nest.at.0) as i32 - words.len() as i32 / 2;
            let up = if small { 1. } else { rim * 0.5 };
            (x, ((nest.at.1 - up) / 2.).floor() as i32, words)
        })
    }
}

/// What a frame depends on: its words, where everybody is, and who is chosen.
fn key(scene: &Scene, words: &impl std::hash::Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    (scene.settled, scene.plan.w, scene.plan.h, &scene.selected).hash(&mut hasher);
    hasher.finish()
}

/// A little one that ended, in the air.
fn stray(s: &Stray, now: i32) -> Look {
    Look {
        size: Size(100),
        coat: s.coat,
        pose: if now & 2 == 0 { Pose::Sit } else { Pose::Up },
        eye: look::Eye::Open,
        lamp: hue::GREEN,
        rank: Rank::Chick,
        scarf: None,
        cap: false,
        dir: s.dir,
        beat: 0,
        air: true,
        twig: false,
        ruffled: false,
    }
}

/// A bud on the bark, where a bough will come.
fn bud(canvas: &mut Canvas, scene: &Scene) {
    let Some(turn) = scene.turn().filter(|t| (1..=5).contains(&t.t)) else {
        return;
    };
    let Step::Open { groups, .. } = &turn.step else {
        return;
    };
    let few = turn.t.min(3) as usize;
    for (x, y, side) in groups.iter().filter_map(|g| scene.plan.bud(g)) {
        let side = f64::from(side);
        for (i, ink) in [0xa88468, 0x4b7767, 0x7ba286]
            .into_iter()
            .enumerate()
            .take(few)
        {
            canvas.dot(x + side * i as f64, y - i as f64, ink);
        }
        if few > 2 {
            canvas.dot(x + side * 2., y - 3., hue::GREEN);
            canvas.dot(x + side * 3., y - 2., hue::GREEN);
        }
    }
}

/// The light of each state on the wood, under the bird: it reads across the whole tree, even when
/// the bird is a few characters wide.
fn light(canvas: &mut Canvas, drawing: &super::oak::Drawing, scene: &Scene, s: &Shown) {
    let b = &scene.birds[s.index];
    let Some((home, y)) = b.home.filter(|_| b.state != State::Awake && !b.parting) else {
        return;
    };
    // Calling, it blinks; asleep, it is only a glimmer.
    if b.state == State::Waiting && scene.now % 8 > 5 {
        return;
    }
    let aside = b.nest.filter(|_| b.rank == Rank::Worker);
    let x = home + aside.map_or(0., |den| (den.at.0 - home) * 0.3);
    let k = canvas.fine.grain();
    let kf = f64::from(k);
    let half = round(6.5 * b.size.u() * kf) as i32;
    let dim = if b.state == State::Resting { 0.55 } else { 0.1 };
    let (x, y) = (round(x * kf) as i32, round(y * kf) as i32);
    let (up, down) = if k == 2 { (-1, 3) } else { (0, 2) };
    for i in -half..half {
        let edge = f64::from(i.abs()) / f64::from(half);
        for j in up..down {
            // Full in the middle, a checkerboard further, then nothing.
            if edge > 0.55 && (i + j) & 1 == 1 || edge > 0.8 && i & 2 != 0 {
                continue;
            }
            let (x, y) = (x + i, y + j);
            if drawing.is_wood(x, y) {
                let deep = (dim + f64::from(j - up) * 0.32 / kf).min(0.8);
                let ink = mix(b.state.lamp(), WOOD[1], deep);
                canvas.put(x, y, ink);
            }
        }
    }
}

/// A spark on an egg nobody has read.
fn glint(canvas: &mut Canvas, beat: i32, x: f64, y: f64) {
    let beat = beat.rem_euclid(24);
    if beat >= 3 {
        return;
    }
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
        // Somebody speaks to it.
        State::Resting if s.posture.look.pose != Pose::Sleep => return,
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
        left < x + w && left + f64::from(l.wide()) > x && top < y + h && top + 2. > y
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

/// Write the names. Who waits for the person is on a red ground: it is seen first, whatever the
/// size of the birds.
fn names(canvas: &mut Canvas, drawing: &super::oak::Drawing, scene: &Scene, labels: &[Label<'_>]) {
    for l in labels {
        let picked = l
            .bird
            .is_some_and(|b| scene.selected.as_ref() == Some(&b.id));
        let (ink, ground) = match l.bird {
            _ if picked => (BAR, Some(PICKED)),
            _ if l.calls => (BAR, Some(l.ink)),
            _ if l.plate => (l.ink, Some(backdrop::PLATE)),
            _ => (l.ink, None),
        };
        let mut x = l.x;
        for c in l.text.chars() {
            let ground = ground.unwrap_or_else(|| {
                backdrop::under(ink, backdrop::ground(canvas, drawing, x, l.row))
            });
            canvas.text(x, l.row, c.encode_utf8(&mut [0; 4]), ink, Some(ground));
            x += c.width().unwrap_or(0) as i32;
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
            .map(|l| (l.x, l.row * 2, l.x + l.wide(), l.row * 2 + 2)),
    );
    kept
}

/// The same, in characters, for a click.
fn places(scene: &Scene, shown: &[Shown], labels: &[Label<'_>]) -> Vec<(Rect, String)> {
    let window = Rect::new(0, 0, scene.plan.w as u16, scene.rows() as u16);
    let birds = shown.iter().map(|s| Some(&scene.birds[s.index]));
    let folded = scene.birds.iter().filter(|b| b.folded && !b.parting);
    birds
        .chain(labels.iter().map(|l| l.bird))
        .zip(kept(scene, shown, labels))
        .filter_map(|(b, area)| Some((b.filter(|b| !b.parting)?, area)))
        .map(|(b, (left, top, right, bottom))| {
            let at = |v: i32| v.max(0) as u16;
            let (x, y) = (at(left), at(top) / 2);
            let area = Rect::new(x, y, at(right) - x, at(bottom).div_ceil(2) - y);
            (area.intersection(window), b.id.clone())
        })
        .chain(folded.filter_map(|b| {
            // One of the little ones in the nest of its coordinator.
            let (x, y) = b.home?;
            let area = Rect::new((x - 1.).max(0.) as u16, (y / 2. - 2.).max(0.) as u16, 3, 2);
            Some((area.intersection(window), b.id.clone()))
        }))
        .collect()
}

/// The bottom line: what it says, and what needs the person.
fn bottom(canvas: &mut Canvas, line: &Line, said: &str) -> Option<(u16, u16)> {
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
    canvas.text(8, row, &shorten(said, room), hue::SOFT, Some(BAR));
    badge
}

#[cfg(test)]
mod seen;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::birds::demo::{STORY, crowd, line, long_names, small_flock, story};
    use crate::birds::flock::Flock;
    use crate::birds::names::LEAST;

    fn rows(cells: &[Cell], cols: usize) -> Vec<String> {
        cells
            .chunks(cols)
            .map(|r| r.iter().map(|c| c.ch).collect())
            .collect()
    }

    /// A name can be read or it is not there: never a stump, never two that look the same.
    #[test]
    fn a_name_is_readable_or_absent_and_most_are_there() {
        for (cols, rows_, flock, least) in [
            // The teams are folded: the lead and the coordinators.
            (80, 24, crowd(), 7),
            (80, 24, long_names(6), 7),
            (120, 40, crowd(), 7),
            (120, 40, long_names(3), 16),
            (190, 50, crowd(), 30),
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
    fn every_mission_is_named_and_only_a_very_long_name_is_cut() {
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
                        let cut = own.text.contains('…');
                        assert!(!cut || own.text.width() >= LEAST && wordy, "{}", own.text);
                        assert!(!said.contains(&&*own.text), "{}", own.text);
                        said.push(&own.text);
                    }
                }
            }
        }
    }

    /// The names of one team are all whole, or all without what the one of their mission says.
    #[test]
    fn a_name_says_once_what_its_mission_says() {
        let mut short = 0;
        for (cols, rows_) in [(80, 24), (100, 30), (120, 40), (190, 50)] {
            for n in 1..=6 {
                let scene = Scene::new(cols, rows_, long_names(n)).expect("a tree");
                for mission in 0..n {
                    let labels = labels(&scene);
                    let team = labels.iter().filter(|l| {
                        l.bird
                            .is_some_and(|b| b.mission == Some(mission) && b.rank == Rank::Worker)
                    });
                    let whole: Vec<bool> = team.map(|l| l.text.contains("-0-2")).collect();
                    assert!(whole.windows(2).all(|w| w[0] == w[1]), "{cols} {n}");
                    short += usize::from(whole.first() == Some(&false));
                }
            }
        }
        assert!(short > 0, "no window was narrow enough to see it");
    }

    /// The name of a mission nobody coordinates starts on its scarf, that of the last bird of a row on the
    /// wood that goes up to it: every letter is read, at night and at dawn.
    #[test]
    fn every_letter_of_a_name_can_be_read() {
        let mut on_dark = 0;
        for (cols, rows_) in [(80, 24), (120, 40), (200, 56), (280, 84)] {
            for (led, light) in [(true, 0), (false, 0), (false, 8)] {
                let mut flock = long_names(6);
                for m in flock.missions.iter_mut().filter(|_| !led) {
                    (m.coordinator, m.led) = (None, false);
                }
                let mut scene = Scene::new(cols, rows_, flock).expect("a tree");
                scene.light = light;
                for fine in [Fineness::Half, Fineness::Octant] {
                    let mut painter = Painter::new(Plumage::Swallow, fine);
                    let cells = painter.frame(&scene, &line(&scene));
                    let back = painter.back.as_ref().expect("what is behind");
                    for l in labels(&scene) {
                        for x in l.x..l.x + l.wide() {
                            let cell = cells[(l.row * i32::from(cols) + x) as usize];
                            let read = backdrop::contrast(cell.fg, cell.bg);
                            let what = format!("{} at {cols}, {fine:?}, {light}", l.text);
                            assert!(read >= backdrop::READABLE, "{what}: {read:.1}");
                            let bare = backdrop::ground(&back.canvas, &back.drawing, x, l.row);
                            on_dark += i32::from(cell.bg != bare && !l.calls && !l.plate);
                        }
                    }
                }
            }
        }
        assert_ne!(on_dark, 0, "no name was on its scarf");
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

    /// Everything moves at once when a second lead comes: its name and the others are read at once,
    /// where they will be, and those of before are no longer there.
    #[test]
    fn names_are_those_of_now_while_the_tree_is_drawn_again() {
        for fine in [Fineness::Half, Fineness::Octant] {
            let mut flock = small_flock();
            let mut scene = Scene::new(120, 40, flock.clone()).expect("a tree");
            let mut painter = Painter::new(Plumage::Swallow, fine);
            painter.frame(&scene, &line(&scene));
            let mut second = flock.leads[0].clone();
            (second.id, second.name) = ("night".to_owned(), "nocturne".to_owned());
            flock.leads.push(second);
            scene.update(flock);
            let mut frames = 0;
            for _ in 0..60 {
                scene.tick();
                let cells = painter.frame(&scene, &line(&scene));
                let again = |t: &super::super::show::Turn| matches!(t.step, Step::Again { .. });
                if !scene.turn().is_some_and(again) {
                    continue;
                }
                frames += 1;
                let text = rows(&cells, 120);
                for l in &labels(&scene) {
                    let row = text[l.row as usize].chars().skip(l.x as usize);
                    let there: String = row.take(l.text.chars().count()).collect();
                    assert_eq!(there, l.text, "frame {frames}");
                }
                let tree = text[..39].join("\n");
                assert_eq!(tree.matches("search").count(), 1, "{tree}");
                assert!(tree.contains("nocturne"));
            }
            assert!(frames > 5, "{frames} frames of it");
        }
    }

    /// A mission is called otherwise: the next frame says it, everywhere, and nothing else changes. What
    /// it was created as still closes it.
    #[test]
    fn a_new_name_is_read_at_once_and_moves_nothing() {
        for (cols, rows_) in [(80, 24), (120, 40), (190, 50)] {
            for name in ["shop", "invoice-0-29-0", "authentication-rework-0-29-0"] {
                let mut flock = small_flock();
                flock.missions[0].workers[0].member.name = "invoice-api".to_owned();
                let key = flock.missions[0].id.clone();
                let mut scene = Scene::new(cols, rows_, flock.clone()).expect("a tree");
                let mut painter = Painter::new(Plumage::Swallow, Fineness::Octant);
                scene.tell(None, "coord-basket", Some("lead"), "One more test.");
                scene.read_on(1);
                painter.frame(&scene, &line(&scene));
                let places = |s: &Scene| -> Vec<_> {
                    let all = s.birds.iter();
                    all.map(|b| (b.id.clone(), b.home, b.nest, b.absent))
                        .collect()
                };
                let (tree, before) = (scene.shape(), places(&scene));

                flock.missions[0].name = name.to_owned();
                scene.update(flock.clone());
                assert!(!scene.is_playing() && scene.turn().is_none());
                assert_eq!(scene.news(), None);
                assert_eq!(scene.shape(), tree);
                assert_eq!(places(&scene), before);
                assert!(scene.birds.iter().all(|b| b.flight.is_none()));
                assert_eq!(scene.said().expect("said").head, format!("{name} → lead"));
                let cells = painter.frame(&scene, &line(&scene));
                let text = rows(&cells, usize::from(cols)).join("\n");
                assert!(
                    !text.contains("basket\n") && !text.contains(" basket "),
                    "{text}"
                );
                let all = labels(&scene);
                let own = all
                    .iter()
                    .find(|l| l.bird.is_some_and(|b| b.id == "coord-basket"));
                let own = own.expect("its name");
                assert!(
                    name.starts_with(own.text.trim_end_matches('…')),
                    "{}",
                    own.text
                );
                let api = scene.birds.iter().find(|b| b.id.ends_with("basket-api"));
                let short = if name.starts_with("invoice") {
                    "api"
                } else {
                    "invoice-api"
                };
                assert_eq!(api.expect("a worker").short, short);

                scene.leave(&key, "");
                flock.missions.remove(0);
                scene.update(flock);
                scene.finish();
                assert!(scene.shape().contains("\ncut "), "it was closed");
                assert!(scene.shape().contains(&key) && !scene.shape().contains(name));
            }
        }
    }

    /// A click on a name chooses its bird, down to the last row of the tree.
    #[test]
    fn every_name_can_be_clicked() {
        for (cols, rows_) in [(80, 24), (120, 40), (190, 50)] {
            for flock in [small_flock(), crowd(), long_names(6)] {
                let scene = Scene::new(cols, rows_, flock).expect("a tree");
                let mut painter = Painter::new(Plumage::Swallow, Fineness::Octant);
                painter.frame(&scene, &line(&scene));
                for l in labels(&scene) {
                    let id = &l.bird.expect("its bird").id;
                    let at = ratatui::layout::Position::new(l.x as u16, l.row as u16);
                    let mut places = painter.places().iter();
                    let there = places.any(|(area, who)| who == id && area.contains(at));
                    assert!(there, "{} at {cols}x{rows_}, row {}", l.text, l.row);
                }
                let last = Rect::new(0, rows_ - 2, cols, 1);
                assert!(
                    painter
                        .places()
                        .iter()
                        .all(|(area, _)| area.bottom() <= last.bottom()),
                    "the bottom line is no bird"
                );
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
                for m in &flock.missions {
                    let chief = m.coordinator.as_ref().expect("a coordinator");
                    for w in m.workers.iter().step_by(3) {
                        let (from, to) = (&w.member.id, &chief.id);
                        let mut scene = Scene::new(cols, rows_, flock.clone()).expect("a tree");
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
                        let b = Bubble::new(&scene, &scene.said().expect("said"), None)
                            .expect("a place");
                        for id in [from, to] {
                            let b2 = scene.birds.iter().find(|b| b.id == *id).expect("a bird");
                            let (x, y) = b2.home.expect("a place");
                            let (x, y) = (x as i32, (y / 2.) as i32 - 1);
                            let over = b.at.holds(x, y);
                            assert!(!over, "{id} is hidden at {cols}\n{all}");
                        }
                        let seen = labels(&scene).into_iter().filter(|l| !b.at.hides(l));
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
        line.answer = "n answer".to_owned();
        let mut painter = Painter::new(Plumage::Swallow, Fineness::Half);
        let mut seen = |scene: &Scene| rows(&painter.frame(scene, &line), 80).join("\n");
        let text = seen(&scene);
        assert!(
            text.contains("Which index?") && text.contains("n answer"),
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

    const ASKED: &str = "Which index shall I keep?";

    /// Trees at three sizes, their teams folded or not, each with who may wait and which other
    /// bird is chosen.
    fn asked() -> Vec<(Scene, String, String)> {
        let mut out = Vec::new();
        for (cols, rows_) in [(80, 24), (120, 40), (254, 78)] {
            for flock in [small_flock(), crowd()] {
                let scene = Scene::new(cols, rows_, flock.clone()).expect("a tree");
                let ids: Vec<String> = (flock.missions.iter())
                    .filter_map(|m| Some(m.coordinator.as_ref()?.id.clone()))
                    .collect();
                for (n, m) in flock.missions.iter().enumerate() {
                    let waits = &m.workers[1 % m.workers.len()].member.id;
                    for (o, other) in ids.iter().enumerate() {
                        // In a small window each place counts; in a large one, its own coordinator
                        // and the next.
                        if cols == 80 || o == n || o == n + 1 {
                            out.push((scene.clone(), waits.clone(), other.clone()));
                        }
                    }
                }
            }
        }
        out
    }

    /// The flock of `scene` with `id` in this state, brought in as the daemon does.
    fn turns(scene: &mut Scene, id: &str, state: State) {
        let (cols, rows_) = (scene.plan.w, scene.plan.h);
        let mut flock = if scene.birds.len() > 20 {
            crowd()
        } else {
            small_flock()
        };
        let workers = flock.missions.iter_mut().flat_map(|m| &mut m.workers);
        for w in workers.filter(|w| w.member.id == id) {
            w.member.state = state;
        }
        scene.update(flock);
        assert_eq!((scene.plan.w, scene.plan.h), (cols, rows_));
        if state == State::Waiting {
            scene.call(id, ASKED);
        }
    }

    /// What a frame shows: the question in its bubble, the card, the bottom line.
    fn seen(painter: &mut Painter, scene: &Scene) -> (bool, bool, String, String) {
        let mut line = line(scene);
        line.answer = "answer it".to_owned();
        let cells = painter.frame(scene, &line);
        let text = rows(&cells, scene.plan.w as usize);
        let all = text.join("\n");
        let bubble = all.contains("answer it");
        let chosen = scene.selected.as_ref();
        let chosen = scene.birds.iter().find(|b| Some(&b.id) == chosen);
        let card = chosen.is_some_and(|b| all.contains(&format!("╭─ {} ─", b.name)));
        // Whole: neither covers the other.
        assert_eq!(all.matches('╭').count(), all.matches('╯').count(), "{all}");
        let frames = usize::from(bubble) + usize::from(card);
        assert_eq!(all.matches('╭').count(), frames, "{all}");
        let last = text.last().expect("a bottom line").clone();
        (bubble, card, last, all)
    }

    /// Whether who speaks for `id` has a red name. That of the chosen bird is lit: its card says it.
    fn is_red(painter: &mut Painter, scene: &Scene, id: &str) -> bool {
        let voice = scene.voice(id).expect("somebody");
        if scene.selected.as_deref() == Some(voice) {
            return true;
        }
        let labels = labels(scene);
        let label = labels
            .iter()
            .find(|l| l.bird.is_some_and(|b| b.id == voice));
        let l = label.expect("a name");
        let cells = painter.frame(scene, &line(scene));
        let from = (l.row * scene.plan.w + l.x) as usize;
        let name = &cells[from..from + l.wide() as usize];
        name.iter().all(|c| c.bg == hue::RED)
    }

    #[test]
    fn who_waits_speaks_as_long_as_the_person_chose_nobody() {
        for (mut scene, waits, other) in asked() {
            let mut painter = Painter::new(Plumage::Swallow, Fineness::Half);
            turns(&mut scene, &waits, State::Waiting);
            // Volee itself puts the keys on a bird: that is no choice.
            for on in [None, Some(&*other)] {
                scene.select(on);
                let (bubble, card, _, all) = seen(&mut painter, &scene);
                assert!(bubble && !card && all.contains(ASKED), "{waits}\n{all}");
            }
        }
    }

    #[test]
    fn the_card_of_the_chosen_bird_is_there_while_another_waits() {
        let (mut both, mut alone) = (0, 0);
        for (mut scene, waits, other) in asked() {
            let mut painter = Painter::new(Plumage::Swallow, Fineness::Half);
            turns(&mut scene, &waits, State::Waiting);
            scene.select(Some(&other));
            let before = seen(&mut painter, &scene);
            scene.hold(true);
            let (bubble, card, last, all) = seen(&mut painter, &scene);
            let what = format!("{waits}, {other}\n{all}");
            assert!(card, "{what}");
            if bubble {
                both += 1;
                assert!(all.contains(ASKED), "{what}");
            } else {
                alone += 1;
                // It is still said who waits, and why.
                assert!(last.contains(&ASKED[..12]), "{what}");
            }
            assert!(is_red(&mut painter, &scene, &waits), "{what}");
            // The birds did not move, and the bubble comes back with the end of the choice.
            scene.hold(false);
            assert_eq!(seen(&mut painter, &scene), before);
        }
        assert!(
            both > 0 && alone > 0,
            "{both} with both, {alone} with the card"
        );
    }

    #[test]
    fn a_wait_that_starts_while_a_card_is_open_is_seen_at_once() {
        for (mut scene, waits, other) in asked() {
            let mut painter = Painter::new(Plumage::Swallow, Fineness::Half);
            scene.select(Some(&other));
            scene.hold(true);
            assert!(seen(&mut painter, &scene).1, "{other} has a card");
            turns(&mut scene, &waits, State::Waiting);
            let (bubble, card, last, all) = seen(&mut painter, &scene);
            let what = format!("{waits}, {other}\n{all}");
            assert!(card && is_red(&mut painter, &scene, &waits), "{what}");
            assert!(last.contains("1 waiting"), "{what}");
            assert!(bubble || last.contains(&ASKED[..12]), "{what}");
        }
    }

    #[test]
    fn a_new_name_is_on_the_open_card_at_once() {
        let mut flock = small_flock();
        flock.missions[0].workers[0].launched = flock.missions[3].workers[0].launched.clone();
        let mut scene = Scene::new(190, 50, flock.clone()).expect("a tree");
        let mut painter = Painter::new(Plumage::Swallow, Fineness::Half);
        scene.select(Some("basket/basket-api"));
        scene.hold(true);
        let mut card = |scene: &Scene| rows(&painter.frame(scene, &line(scene)), 190).join("\n");
        assert!(card(&scene).contains("╭─ basket-api ─"));
        flock.missions[0].workers[0].member.name = "prices".to_owned();
        scene.update(flock.clone());
        assert!(card(&scene).contains("╭─ prices ─"));
        flock.missions[0].name = "shop".to_owned();
        scene.update(flock);
        assert!(card(&scene).contains("─ shop ─╯"));
    }

    #[test]
    fn who_waits_has_a_red_name() {
        // In a small tree the worker is in the nest of its coordinator, whose name says it.
        for (cols, rows_) in [(80, 24), (190, 50)] {
            for fine in [Fineness::Half, Fineness::Octant] {
                let mut flock = crowd();
                flock.missions[2].workers[1].member.state = State::Waiting;
                let scene = Scene::new(cols, rows_, flock).expect("a tree");
                let cells = Painter::new(Plumage::Swallow, fine).frame(&scene, &line(&scene));
                let red = cells
                    .iter()
                    .filter(|c| c.bg == hue::RED && c.ch.is_alphabetic());
                assert!(red.count() >= 4, "{cols} {fine:?}");
            }
        }
    }

    #[test]
    fn what_is_merged_is_not_to_read() {
        let mut flock = small_flock();
        let scene = Scene::new(80, 24, flock.clone()).expect("a tree");
        assert!(line(&scene).counts.iter().any(|(s, _)| s == "1 finished"));
        flock.missions[0].workers[1].member.state = State::Published;
        let scene = Scene::new(80, 24, flock).expect("a tree");
        assert!(
            !line(&scene)
                .counts
                .iter()
                .any(|(s, _)| s.contains("finished"))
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
    fn a_name_that_says_nothing_is_not_written() {
        let mut flock = small_flock();
        let written = |flock: Flock| {
            let scene = Scene::new(190, 50, flock).expect("a tree");
            let labels = labels(&scene);
            labels.into_iter().filter_map(|l| l.bird).count()
        };
        let all = written(flock.clone());
        "_".clone_into(&mut flock.missions[0].workers[0].member.name);
        assert_eq!(written(flock.clone()), all - 1);
        "7".clone_into(&mut flock.missions[0].workers[0].member.name);
        assert_eq!(written(flock), all);
    }
}
