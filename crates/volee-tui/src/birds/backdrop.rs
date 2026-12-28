//! What is behind the birds: the tree, painted once and kept, and how it goes from one shape to the
//! next while they move.

use unicode_width::UnicodeWidthChar as _;

use super::canvas::{Canvas, Cell};
use super::frames::Nook;
use super::names::Label;
use super::oak::{Change, Drawing, Plan, Step, Wave};
use super::paint::{Fineness, Ink, WHITE, mix};
use super::scene::Scene;

/// Under a name on the trunk.
pub(crate) const PLATE: Ink = 0x1b1420;
/// Under a name among the leaves.
const SHADE: Ink = 0x101a22;
/// Under a name where all is too light to read on.
const NIGHT: Ink = 0x2b2a4a;
/// Under the bottom line, before it is written.
const BAR: Ink = 0x181825;

/// The tree as it is on screen.
#[derive(Debug, Clone)]
pub(crate) struct Backdrop {
    pub(crate) canvas: Canvas,
    /// The whole drawing of `plan`: while it changes, the canvas is still on its way to it.
    pub(crate) drawing: Drawing,
    plan: Plan,
    light: u8,
    /// The number of the change, and how many of its ticks were painted.
    change: Option<(u32, Change, u32)>,
    /// The number of the change, the frame before it, and how the new one spreads over it.
    wave: Option<(u32, Vec<Cell>, Wave)>,
    /// The last frame.
    cells: Vec<Cell>,
    /// Which of its characters were names, and what is behind each.
    names: Vec<(usize, Ink)>,
}

impl Backdrop {
    /// The one there was, brought to the tree of now, or a new one.
    pub(crate) fn follow(old: Option<Self>, scene: &Scene, fine: Fineness) -> Self {
        let turn = scene.turn();
        let fits = |b: &Self| {
            let known = b.plan == scene.plan || turn.is_some_and(|t| t.from == b.plan);
            b.light == scene.light && known
        };
        let Some(mut back) = old.filter(fits) else {
            return Self::new(scene, fine);
        };
        let running = turn.filter(|t| back.change.as_ref().is_some_and(|c| c.0 == t.n));
        if running.is_none() {
            back.finish();
        }
        if back
            .wave
            .as_ref()
            .is_some_and(|w| turn.is_none_or(|t| t.n != w.0))
        {
            back.wave = None;
        }
        if let Some(turn) = turn.filter(|_| back.plan != scene.plan) {
            let dawn = f64::from(scene.light) / 8.;
            let next = Drawing::new(&scene.plan, fine, dawn, Some(&back.drawing));
            if matches!(turn.step, Step::Again { .. }) {
                let wave = Wave {
                    trunk: next.trunk,
                    cols: scene.plan.w,
                    ticks: turn.step.ticks().saturating_sub(2).max(1),
                };
                back.canvas = canvas(&next, scene);
                // The names of before say nothing any more.
                let mut cells = std::mem::take(&mut back.cells);
                for (i, ink) in back.names.drain(..) {
                    if let Some(cell) = cells.get_mut(i) {
                        (cell.ch, cell.fg, cell.bg) = (' ', ink, ink);
                    }
                }
                back.wave = Some((turn.n, cells, wave));
            } else {
                let change = Change::new(&back.drawing, &next, &turn.step);
                back.change = Some((turn.n, change, 0));
            }
            back.drawing = next;
            back.plan = scene.plan.clone();
        }
        if let Some((turn, (_, change, done))) = turn.zip(back.change.as_mut()) {
            while *done <= turn.t {
                back.canvas.repaint(change.tick().iter().copied());
                *done += 1;
            }
        }
        back.canvas.clear();
        back
    }

    fn new(scene: &Scene, fine: Fineness) -> Self {
        let drawing = Drawing::new(&scene.plan, fine, f64::from(scene.light) / 8., None);
        Self {
            canvas: canvas(&drawing, scene),
            drawing,
            plan: scene.plan.clone(),
            light: scene.light,
            change: None,
            wave: None,
            cells: Vec::new(),
            names: Vec::new(),
        }
    }

    /// What is left of a change, at once.
    fn finish(&mut self) {
        if let Some((_, mut change, _)) = self.change.take() {
            self.canvas.repaint(change.finish());
        }
    }

    /// The characters of the frame. While everything moves at once, what the wave has not reached
    /// is still the frame before; the names, the words in a frame and the bottom line are always
    /// those of now.
    pub(crate) fn cells(
        &mut self,
        scene: &Scene,
        labels: &[Label<'_>],
        nooks: &[Nook],
    ) -> Vec<Cell> {
        let mut cells: Vec<Cell> = self.canvas.cells().collect();
        self.names.clear();
        for l in labels {
            for col in l.x..l.x + l.wide() {
                let at = (l.row * self.canvas.cols + col) as usize;
                let ink = ground(&self.canvas, &self.drawing, col, l.row);
                self.names.push((at, ink));
            }
        }
        if let Some(((_, old, wave), turn)) = self.wave.as_ref().zip(scene.turn()) {
            let cols = self.canvas.cols;
            let named = |(at, _): &(usize, Ink)| Some((*at, *cells.get(*at)?));
            let named: Vec<(usize, Cell)> = self.names.iter().filter_map(named).collect();
            for (i, (cell, old)) in cells.iter_mut().zip(old).enumerate() {
                let (col, row) = (i as i32 % cols, i as i32 / cols);
                let now = row == self.canvas.rows - 1 || nooks.iter().any(|n| n.holds(col, row));
                if !now && !wave.passed(col, row, turn.t) {
                    *cell = *old;
                }
            }
            for (at, cell) in named {
                cells[at] = cell;
            }
            whole(&mut cells, cols as usize);
        }
        self.cells.clone_from(&cells);
        cells
    }
}

/// Half of a wide character cannot stay alone.
fn whole(cells: &mut [Cell], cols: usize) {
    for row in cells.chunks_mut(cols) {
        for i in 0..row.len() {
            let wide = |c: &Cell| c.ch.width() == Some(2);
            let before = i.checked_sub(1).map(|n| row[n]);
            if row[i].ch == '\0' && !before.is_some_and(|c| wide(&c))
                || wide(&row[i]) && row.get(i + 1).is_none_or(|c| c.ch != '\0')
            {
                row[i].ch = ' ';
            }
        }
    }
}

/// The drawing, with a line under it for the words.
fn canvas(drawing: &Drawing, scene: &Scene) -> Canvas {
    let (cols, rows) = (scene.plan.w, scene.rows() + 1);
    let k = drawing.fine.grain();
    let mut px = drawing.px.clone();
    px.resize((cols * k * rows * 2 * k) as usize, BAR);
    Canvas::new(drawing.fine, cols, rows, px)
}

/// Two stars twinkle while somebody works; none shines against a name.
pub(crate) fn sky(canvas: &mut Canvas, drawing: &Drawing, scene: &Scene, labels: &[Label<'_>]) {
    let k = drawing.fine.grain();
    let near = |x: i32, y: i32| {
        let on = |l: &Label<'_>| l.row == y / 2 && (l.x - 1..=l.x + l.wide()).contains(&x);
        labels.iter().any(on)
    };
    for &(x, y) in &drawing.stars {
        if near(x, y) && drawing.is_sky(x * k, y * k) {
            // The night beside it.
            let beside = |x: i32| drawing.px.get((y * k * drawing.w + x * k) as usize);
            if let Some(night) = beside(if x > 1 { x - 2 } else { x + 2 }) {
                canvas.dot(f64::from(x), f64::from(y), *night);
            }
        }
    }
    let stars = drawing.stars.len() as i32;
    if stars == 0 || scene.is_still() || scene.now % 14 >= 6 {
        return;
    }
    for i in 0..2 {
        let (x, y) = drawing.stars[((scene.now / 14 * 5 + i * 7) % stars) as usize];
        if drawing.is_sky(x * k, y * k) && !near(x, y) {
            canvas.dot(f64::from(x), f64::from(y), WHITE);
        }
    }
}

/// How much a letter has to differ from what is behind it, as a ratio of their light.
pub(crate) const READABLE: f64 = 3.;

/// How far apart the light of two colours is: 1 when it is the same, 21 from black to white.
pub(crate) fn contrast(a: Ink, b: Ink) -> f64 {
    let light = |c: Ink| {
        let part = |shift: u32| (f64::from(c >> shift & 255) / 255.).powi(2);
        0.21 * part(16) + 0.72 * part(8) + 0.07 * part(0) + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// What is behind a letter, darker where it could not be read: on the scarf of its own mission, on
/// light wood.
pub(crate) fn under(ink: Ink, ground: Ink) -> Ink {
    (0..=8)
        .map(|n| mix(ground, PLATE, f64::from(n) / 8.))
        .find(|c| contrast(ink, *c) >= READABLE)
        .unwrap_or(PLATE)
}

/// One colour under a letter: the darkest that counts, never a star.
pub(crate) fn ground(canvas: &Canvas, drawing: &Drawing, col: i32, row: i32) -> Ink {
    let k = drawing.fine.grain();
    let mut seen: Vec<(Ink, usize)> = Vec::new();
    let mut leaves = 0;
    for q in 0..2 * k * k {
        let (x, y) = (col * k + q % k, row * 2 * k + q / k);
        leaves += i32::from(drawing.is_leaf(x, y));
        let ink = canvas.behind(x, y);
        match seen.iter_mut().find(|(c, _)| *c == ink) {
            Some((_, n)) => *n += 1,
            None => seen.push((ink, 1)),
        }
    }
    if leaves > k * k - 1 {
        return SHADE;
    }
    let light = |c: Ink| (c >> 16) * 3 + (c >> 8 & 255) * 5 + (c & 255);
    let least = if k == 2 { 2 } else { 1 };
    let ink = seen
        .iter()
        .filter(|(_, n)| *n >= least)
        .map(|(c, _)| *c)
        .min_by_key(|c| light(*c))
        .unwrap_or(seen[0].0);
    if light(ink) > 1_000 { NIGHT } else { ink }
}
