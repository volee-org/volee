//! What is written over the tree, in a frame: the words of somebody, or what the chosen bird does.
//! Each is put where it hides the least.

use unicode_width::UnicodeWidthStr as _;

use super::canvas::Canvas;
use super::flock::State;
use super::look::Rank;
use super::names::{Label, shorten};
use super::paint::{Ink, hue, mix, round};
use super::painter::Line;
use super::scene::{Bird, Fact, P, Said, Scene};
use super::talk::fold;

/// The place of a frame, in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Nook {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

/// The colours of a frame.
struct Skin {
    ink: Ink,
    edge: Ink,
    back: Ink,
}

impl Nook {
    /// Where `w` by `h` characters hide the least, near `near`: never who is in `keep` if it can
    /// be, then who waits for the person, then the others. `pull` is how much being near counts.
    /// `None`: not without covering `card`, or who is in `keep` while there is one.
    fn find(
        scene: &Scene,
        (w, h): (i32, i32),
        near: P,
        keep: &[&str],
        pull: f64,
        card: Option<Self>,
    ) -> Option<Self> {
        // Who is folded is in the nest of its coordinator.
        let keep: Vec<&str> = keep.iter().filter_map(|id| scene.voice(id)).collect();
        let (cols, rows) = (scene.plan.w, scene.rows());
        let in_the_way: Vec<_> = scene
            .birds
            .iter()
            .filter(|b| b.in_sight())
            .filter_map(|b| {
                let ((x, y), u) = (scene.flyer_at(b)?, b.size.u().max(0.5));
                let (mut from, mut to) = (x - 9. * u, x + 9. * u);
                if let Some(den) = b.nest.filter(|_| b.rank == Rank::Worker) {
                    from = from.min(den.at.0 - 11. * u);
                    to = to.max(den.at.0 + 11. * u);
                }
                let weight = if keep.contains(&b.id.as_str()) {
                    14.
                } else if b.state == State::Waiting {
                    6.
                } else {
                    3.
                };
                Some((from, y / 2. - 8.5 * u, to, y / 2. + 3., weight))
            })
            .collect();
        let (wide, high) = (f64::from(w), f64::from(h));
        let cost = |left: i32, top: i32| {
            let (l, t) = (f64::from(left), f64::from(top));
            let aside = (l + wide / 2. - near.0).abs();
            let away = (aside - wide / 2.).max(0.) * 0.45
                + (t + high / 2. - near.1 / 2.).abs() * 0.9
                + aside * 0.1;
            let hidden = |k: &(f64, f64, f64, f64, f64)| {
                ((l + wide).min(k.2) - l.max(k.0)).max(0.)
                    * ((t + high).min(k.3) - t.max(k.1)).max(0.)
                    * k.4
            };
            away * pull + in_the_way.iter().map(hidden).sum::<f64>()
        };
        let blocked = |left: i32, top: i32| {
            let Some(card) = card else { return false };
            let (l, t) = (f64::from(left), f64::from(top));
            let over = |k: &(f64, f64, f64, f64, f64)| {
                k.4 > 10. && l < k.2 && l + wide > k.0 && t < k.3 && t + high > k.1
            };
            card.meets(&Self { left, top, w, h }) || in_the_way.iter().any(over)
        };
        let mut best = None;
        let mut least = f64::MAX;
        for top in 0..=(rows - h).max(0) {
            for left in (1..=(cols - w - 1).max(1)).step_by(2) {
                let cost = cost(left, top);
                if cost < least && !blocked(left, top) {
                    (least, best) = (cost, Some(Self { left, top, w, h }));
                }
            }
        }
        best
    }

    /// Whether they share a character.
    pub(crate) fn meets(&self, other: &Self) -> bool {
        self.left < other.left + other.w
            && other.left < self.left + self.w
            && self.top < other.top + other.h
            && other.top < self.top + self.h
    }

    /// Whether it covers part of a name.
    pub(crate) fn hides(&self, l: &Label<'_>) -> bool {
        (self.top..self.top + self.h).contains(&l.row)
            && l.x < self.left + self.w
            && l.x + l.wide() > self.left
    }

    /// Whether this character is in it.
    pub(crate) fn holds(&self, col: i32, row: i32) -> bool {
        (self.left..self.left + self.w).contains(&col)
            && (self.top..self.top + self.h).contains(&row)
    }

    /// Its first or its last line: a corner, words, a rule, words, a corner.
    fn rule(&self, canvas: &mut Canvas, skin: &Skin, row: i32, parts: (&str, &str, &str, &str)) {
        let (start, title, end, close) = parts;
        let (left, w, back) = (self.left, self.w, Some(skin.back));
        let used = 4 + (title.width() + end.width()) as i32;
        canvas.text(left, row, start, skin.edge, back);
        canvas.text(left + 2, row, title, skin.ink, back);
        let from = left + 2 + title.width() as i32;
        let line = "─".repeat((w - used).max(0) as usize);
        canvas.text(from, row, &line, skin.edge, back);
        canvas.text(from + w - used, row, end, skin.ink, back);
        canvas.text(left + w - 2, row, close, skin.edge, back);
    }

    /// Its tail, towards who speaks, and dots when that bird is further.
    fn tail(&self, canvas: &mut Canvas, (x, y): (f64, f64), ink: Ink) {
        let (l, r) = (f64::from(self.left), f64::from(self.left + self.w));
        let (high, low) = (f64::from(self.top * 2), f64::from((self.top + self.h) * 2));
        self.thread(canvas, (x, y - 6.), ink);
        if x > l + 2. && x < r - 3. {
            let (wide, thin) = if y - 9. >= low - 4. {
                (low, low + 1.)
            } else {
                (high - 1., high - 2.)
            };
            for i in [-1., 0., 1.] {
                canvas.dot(x + i, wide, ink);
            }
            canvas.dot(x, thin, ink);
        } else {
            let (side, edge) = if x < l { (-1., l - 1.) } else { (1., r) };
            let y = round((y - 9.).clamp(high + 2., (low - 4.).max(high + 2.)));
            for j in [0., 1., 2.] {
                canvas.dot(edge, y + j, ink);
            }
            canvas.dot(edge + side, y + 1., ink);
        }
    }

    /// Dots from the frame to its bird, when it could not be right beside it.
    fn thread(&self, canvas: &mut Canvas, (x, y): P, ink: Ink) {
        let ax = x.clamp(f64::from(self.left), f64::from(self.left + self.w));
        let ay = y.clamp(f64::from(self.top * 2), f64::from((self.top + self.h) * 2));
        let long = (x - ax).hypot(y - ay);
        if long < 9. {
            return;
        }
        let mut i = 1.;
        while i < long - 5. {
            canvas.dot(ax + (x - ax) * i / long, ay + (y - ay) * i / long, ink);
            i += 3.;
        }
    }
}

/// The ground of a question, and of a message.
const CALL: Ink = 0x4a1f33;
const PAPER: Ink = 0xf6ecec;

/// The words of somebody. One at a time, so it can be large.
#[derive(Debug, Clone)]
pub(crate) struct Bubble {
    lines: Vec<String>,
    /// More was said than what it shows.
    cut: bool,
    pub(crate) at: Nook,
}

impl Bubble {
    /// A narrow window gives it all its width, where it hides the least. `None`: there is no room
    /// for it beside `card`, what the bird the person chose does.
    pub(crate) fn new(scene: &Scene, said: &Said<'_>, card: Option<Nook>) -> Option<Self> {
        let (cols, rows) = (scene.plan.w, scene.rows());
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
        let find = |id: &str| scene.birds.iter().find(|b| b.id == id);
        let at = |b: Option<&Bird>| b.and_then(|b| scene.flyer_at(b));
        let speaker = find(said.speaker);
        let u = speaker.map_or(1., |b| b.size.u());
        let middle = (f64::from(scene.plan.w) / 2., 0.);
        let (x, y) = at(speaker).unwrap_or(middle);
        let (near, pull) = match said.reader.and_then(|id| at(find(id))) {
            Some((bx, by)) => ((x.midpoint(bx), by - 34. * u), 4.),
            None if said.call => ((x, y - 26. * u), 5.),
            None => ((x, y - 34. * u), 4.),
        };
        let mut keep = vec![said.speaker];
        keep.extend(said.reader);
        keep.extend(scene.selected.as_deref());
        let size = (w, lines.len() as i32 + 2);
        let at = Nook::find(scene, size, near, &keep, pull, card)?;
        Some(Self { lines, cut, at })
    }

    /// Its tail, under every frame.
    pub(crate) fn point(&self, canvas: &mut Canvas, scene: &Scene, said: &Said<'_>) {
        let bird = scene.birds.iter().find(|b| b.id == said.speaker);
        if let Some((x, y)) = bird.and_then(|b| scene.flyer_at(b)) {
            let back = if said.call { CALL } else { PAPER };
            self.at.tail(canvas, (round(x), y), back);
        }
    }

    pub(crate) fn draw(&self, canvas: &mut Canvas, scene: &Scene, said: &Said<'_>, line: &Line) {
        let Nook { left, top, w, h } = self.at;
        let bird = scene.birds.iter().find(|b| b.id == said.speaker);
        let (back, ink, edge) = if said.call {
            (CALL, 0xffe3ea, hue::RED)
        } else {
            let coat = bird.map_or(hue::MAUVE, |b| b.coat);
            (PAPER, 0x231c38, mix(coat, 0x231c38, 0.4))
        };
        let waits = match said.more {
            0 => String::new(),
            more => format!(" +{more} "),
        };
        let room = (w - 6) as usize - waits.width();
        let title = format!(" {} ", shorten(said.head, room));
        let skin = Skin { ink, edge, back };
        self.at
            .rule(canvas, &skin, top, ("╭─", &title, &waits, "─╮"));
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
        self.at
            .rule(canvas, &skin, top + h - 1, ("╰─", "", &key, "─╯"));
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

/// What the chosen bird does.
#[derive(Debug, Clone)]
pub(crate) struct Panel {
    title: String,
    under: String,
    facts: Vec<Fact>,
    pub(crate) at: Nook,
}

/// The edge of the card, and its dots.
const EDGE: Ink = 0xb98d56;

/// The columns kept for how long something runs: the frame does not move with the time.
const LONG: usize = 6;

impl Panel {
    /// `None`: there is nothing to say about it.
    pub(crate) fn new(scene: &Scene, b: &Bird) -> Option<Self> {
        let most = if scene.rows() < 30 { 4 } else { 8 };
        let mut facts = scene.facts(b, most);
        if facts.is_empty() {
            return None;
        }
        let widest = (scene.plan.w as usize / 2).clamp(30, 56);
        for f in &mut facts {
            let note = if f.note.is_empty() {
                0
            } else {
                f.note.width().max(LONG) + 3
            };
            f.what = shorten(&f.what, widest - 6 - note);
        }
        let wide = |f: &Fact| {
            let note = if f.note.is_empty() {
                0
            } else {
                f.note.width().max(LONG) + 3
            };
            f.what.width() + note
        };
        let title = shorten(&b.name, widest - 8);
        let under = match b.mission.filter(|_| b.rank == Rank::Worker) {
            Some(n) => shorten(&scene.missions()[n].name, widest - 6),
            None => String::new(),
        };
        let w = facts.iter().map(wide).max().unwrap_or(0) + 6;
        let w = w.max(title.width() + 8).max(under.width() + 6) as i32;
        let (x, y) = scene.flyer_at(b)?;
        let x = b.nest.map_or(x, |den| (den.at.0 * 2. + x) / 3.);
        let h = facts.len() as i32 + 2;
        // Who waits is seen beside it, even when there is no room for its words.
        let mut keep = vec![&*b.id];
        keep.extend(scene.waiting());
        let at = Nook::find(scene, (w, h), (x, y + 2.), &keep, 4.5, None)?;
        Some(Self {
            title,
            under,
            facts,
            at,
        })
    }

    /// The dots to its nest, under every frame.
    pub(crate) fn point(&self, canvas: &mut Canvas, b: &Bird) {
        if let Some(den) = b.nest {
            let y = den.at.1 - 6. * b.size.u();
            self.at.thread(canvas, (den.at.0, y), EDGE);
        }
    }

    pub(crate) fn draw(&self, canvas: &mut Canvas) {
        let skin = Skin {
            ink: 0xf5e0dc,
            edge: EDGE,
            back: 0x221c2e,
        };
        let Nook { left, top, w, h } = self.at;
        let title = format!(" {} ", self.title);
        self.at.rule(canvas, &skin, top, ("╭─", &title, "", "─╮"));
        let back = Some(skin.back);
        for (row, f) in (top + 1..).zip(&self.facts) {
            canvas.text(
                left,
                row,
                &format!("│{}", " ".repeat((w - 2) as usize)),
                skin.edge,
                back,
            );
            canvas.text(left + w - 1, row, "│", skin.edge, back);
            canvas.text(left + 2, row, &f.mark.to_string(), f.ink, back);
            canvas.text(left + 4, row, &f.what, hue::TEXT, back);
            if !f.note.is_empty() {
                let x = left + 4 + f.what.width() as i32;
                canvas.text(x, row, " · ", hue::FAINT, back);
                canvas.text(x + 3, row, &f.note, hue::SOFT, back);
            }
        }
        let under = if self.under.is_empty() {
            String::new()
        } else {
            format!(" {} ", self.under)
        };
        self.at
            .rule(canvas, &skin, top + h - 1, ("╰─", "", &under, "─╯"));
    }
}
