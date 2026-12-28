//! From pixels to characters: two colours for each, chosen to change the drawing least.

use ratatui::symbols::pixel::OCTANTS;
use unicode_width::UnicodeWidthChar as _;

use super::paint::{CLEAR, DARK, Fineness, Grid, Ink, WHITE, round};

/// One character of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// The character; `\0` for the second half of a wide one.
    pub ch: char,
    /// Its colour.
    pub fg: Ink,
    /// The colour behind it.
    pub bg: Ink,
}

/// What a frame is painted on. Only the characters something was painted over are computed again.
#[derive(Debug, Clone)]
pub(crate) struct Canvas {
    pub(crate) cols: i32,
    pub(crate) rows: i32,
    pub(crate) fine: Fineness,
    k: i32,
    /// The scenery, and its characters.
    base: Vec<Ink>,
    base_cells: Vec<Cell>,
    px: Vec<Ink>,
    touched: Vec<bool>,
    text: Vec<Option<Cell>>,
}

impl Canvas {
    pub(crate) fn new(fine: Fineness, cols: i32, rows: i32, base: Vec<Ink>) -> Self {
        let n = (cols * rows) as usize;
        let mut c = Self {
            cols,
            rows,
            fine,
            k: fine.grain(),
            px: base.clone(),
            base,
            base_cells: Vec::new(),
            touched: vec![false; n],
            text: vec![None; n],
        };
        c.base_cells = (0..n as i32)
            .map(|i| c.reduce(i % cols, i / cols))
            .collect();
        c
    }

    /// Back to the bare scenery.
    pub(crate) fn clear(&mut self) {
        self.px.copy_from_slice(&self.base);
        self.touched.fill(false);
        self.text.fill(None);
    }

    /// The scenery itself changes: these pixels take these colours, for good.
    pub(crate) fn repaint(&mut self, pixels: impl IntoIterator<Item = (u32, Ink)>) {
        let wide = self.cols * self.k;
        let mut changed: Vec<usize> = Vec::new();
        self.clear();
        for (i, ink) in pixels {
            (self.base[i as usize], self.px[i as usize]) = (ink, ink);
            let (x, y) = (i as i32 % wide, i as i32 / wide);
            let cell = (y / (2 * self.k) * self.cols + x / self.k) as usize;
            if !self.touched[cell] {
                self.touched[cell] = true;
                changed.push(cell);
            }
        }
        for cell in changed {
            let i = cell as i32;
            self.base_cells[cell] = self.reduce(i % self.cols, i / self.cols);
            self.touched[cell] = false;
        }
    }

    /// The colour of the scenery at this pixel.
    pub(crate) fn behind(&self, x: i32, y: i32) -> Ink {
        let inside = x < self.cols * self.k && y < self.rows * 2 * self.k && x >= 0 && y >= 0;
        if inside {
            self.base[(y * self.cols * self.k + x) as usize]
        } else {
            DARK
        }
    }

    pub(crate) fn put(&mut self, x: i32, y: i32, c: Ink) {
        if x < 0 || y < 0 || x >= self.cols * self.k || y >= self.rows * 2 * self.k {
            return;
        }
        self.px[(y * self.cols * self.k + x) as usize] = c;
        let cell = y / (2 * self.k) * self.cols + x / self.k;
        self.touched[cell as usize] = true;
    }

    /// The pixels something was painted on, whatever its colour.
    #[cfg(test)]
    pub(crate) fn painted(&self) -> Vec<(i32, i32)> {
        let k = self.k;
        let cells = self.touched.iter().enumerate().filter(|(_, t)| **t);
        cells
            .flat_map(|(i, _)| {
                let (x, y) = (i as i32 % self.cols * k, i as i32 / self.cols * 2 * k);
                (0..2 * k * k).map(move |q| (x + q % k, y + q / k))
            })
            .filter(|&(x, y)| {
                let at = (y * self.cols * k + x) as usize;
                self.px[at] != self.base[at]
            })
            .collect()
    }

    /// One step, square.
    pub(crate) fn dot(&mut self, x: f64, y: f64, c: Ink) {
        let (x, y) = (round(x) as i32 * self.k, round(y) as i32 * self.k);
        for j in 0..self.k {
            for i in 0..self.k {
                self.put(x + i, y + j, c);
            }
        }
    }

    /// One pixel, in fractions of a step.
    pub(crate) fn pixel(&mut self, x: f64, y: f64, c: Ink) {
        let k = f64::from(self.k);
        self.put((x * k).floor() as i32, (y * k).floor() as i32, c);
    }

    /// Put a drawing with its anchor on `x`, `y`.
    pub(crate) fn blit(&mut self, g: &Grid, x: f64, y: f64) {
        let k = f64::from(self.k);
        let (x, y) = (round(x * k) as i32 - g.ax, round(y * k) as i32 - g.ay);
        for (q, &c) in g.px.iter().enumerate() {
            if c != CLEAR {
                self.put(x + q as i32 % g.w, y + q as i32 / g.w, c);
            }
        }
    }

    /// Write on one row. With no background, the scenery shows behind, never a wing.
    pub(crate) fn text(&mut self, x: i32, row: i32, s: &str, fg: Ink, bg: Option<Ink>) {
        let mut x = x;
        for ch in s.chars() {
            let wide = ch.width().unwrap_or(0) as i32;
            let at = x;
            x += wide;
            // What takes no room, or half of a character at the edge, is not written.
            if wide == 0 || at < 0 || x > self.cols || row < 0 || row >= self.rows {
                continue;
            }
            if bg.is_none() && ch == ' ' {
                continue;
            }
            for q in 0..wide {
                let i = (row * self.cols + at + q) as usize;
                let bg = bg.unwrap_or(self.base_cells[i].bg);
                let ch = if q == 0 { ch } else { '\0' };
                self.text[i] = Some(Cell { ch, fg, bg });
            }
        }
    }

    /// The characters of the frame, row by row.
    pub(crate) fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        (0..self.text.len()).map(|i| {
            if let Some(c) = self.text[i] {
                c
            } else if self.touched[i] {
                self.reduce(i as i32 % self.cols, i as i32 / self.cols)
            } else {
                self.base_cells[i]
            }
        })
    }

    /// Eight pixels, or two, as one character and two colours.
    fn reduce(&self, col: i32, row: i32) -> Cell {
        let w = self.cols * self.k;
        let (x, y) = (col * self.k, row * 2 * self.k);
        let at = |i: i32, j: i32| self.px[((y + j) * w + x + i) as usize];
        if self.fine == Fineness::Half {
            let (up, down) = (at(0, 0), at(0, 1));
            return if up == down {
                Cell {
                    ch: ' ',
                    fg: up,
                    bg: up,
                }
            } else {
                Cell {
                    ch: '▀',
                    fg: up,
                    bg: down,
                }
            };
        }
        let mut block = [0; 8];
        for (q, c) in block.iter_mut().enumerate() {
            *c = at(q as i32 & 1, q as i32 >> 1);
        }
        let (a, b) = two_colours(&block);
        let mask = block
            .iter()
            .enumerate()
            .filter(|(_, c)| distance(**c, a) > distance(**c, b))
            .fold(0usize, |m, (q, _)| m | 1 << q);
        // The colour that covers most is the background.
        if mask.count_ones() > 4 {
            Cell {
                ch: OCTANTS[mask ^ 255],
                fg: a,
                bg: b,
            }
        } else {
            Cell {
                ch: OCTANTS[mask],
                fg: if mask == 0 { a } else { b },
                bg: a,
            }
        }
    }
}

fn distance(a: Ink, b: Ink) -> u32 {
    let d = |s: u32| ((a >> s) & 255).abs_diff((b >> s) & 255).pow(2);
    3 * d(16) + 5 * d(8) + 2 * d(0)
}

/// The pair of its own colours that changes eight pixels least; eyes weigh more than feathers.
fn two_colours(block: &[Ink; 8]) -> (Ink, Ink) {
    let mut seen = [0; 8];
    let mut n = 0;
    for &c in block {
        if !seen[..n].contains(&c) {
            seen[n] = c;
            n += 1;
        }
    }
    if n < 3 {
        return (seen[0], seen[n - 1]);
    }
    let mut best = (u32::MAX, seen[0], seen[1]);
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (seen[i], seen[j]);
            let cost = block.iter().fold(0u32, |sum, &c| {
                let weight = if c == DARK || c == WHITE { 4 } else { 1 };
                sum.saturating_add(distance(c, a).min(distance(c, b)) * weight)
            });
            if cost < best.0 {
                best = (cost, a, b);
            }
        }
    }
    (best.1, best.2)
}
