//! Where a view is in the history of its pane.
//!
//! For a pane whose lines the terminal kept, the view is so many rows above
//! the end ([`Place`]). What the agent prints meanwhile pushes rows into the
//! history: the view stays on the rows that are being read, found again by
//! what they say, since a full history also loses rows at its top.
//!
//! For a program that moves in its own history, all there is to know is how
//! many turns of the wheel it was sent ([`Wheel`]).

use crate::screen::Cell;

/// How many rows of history an emulator of ours keeps for a pane of `columns`:
/// 24 MB of cells at most, and 5,000 rows at 200 columns.
pub(crate) fn kept(columns: u16) -> usize {
    (1_000_000 / usize::from(columns.max(1))).clamp(1, 10_000)
}

/// The rows of history a view showed last, and how many there were in all.
struct Anchor {
    above: usize,
    rows: Vec<Vec<Cell>>,
}

/// Where a view is in the rows a terminal kept.
#[derive(Default)]
pub(crate) struct Place {
    /// Rows above the end, at the last frame.
    offset: usize,
    /// What the person asked for since, up being positive.
    moved: i64,
    anchor: Option<Anchor>,
}

impl Place {
    pub(crate) fn scroll(&mut self, up: bool, lines: u16) {
        let lines = i64::from(lines);
        self.moved = self.moved.saturating_add(if up { lines } else { -lines });
    }

    pub(crate) fn follow(&mut self) {
        *self = Self::default();
    }

    /// Whether the view follows the end, and no move is waiting.
    pub(crate) fn at_the_end(&self) -> bool {
        self.offset == 0 && self.moved <= 0
    }

    /// Where the rows shown last should be now that the history has `above`
    /// rows, if it only grew.
    pub(crate) fn guess(&self, above: usize) -> usize {
        let Some(anchor) = &self.anchor else {
            return self.offset.min(above);
        };
        (self.offset + above.saturating_sub(anchor.above)).min(above)
    }

    /// Where the view goes from `found`, the place of the rows shown last.
    pub(crate) fn target(&self, found: usize, above: usize) -> usize {
        let to = i64::try_from(found)
            .unwrap_or(i64::MAX)
            .saturating_add(self.moved);
        usize::try_from(to.max(0)).unwrap_or(above).min(above)
    }

    /// Whether the rows shown last are `offset` rows above the end. `same`
    /// compares the row of that index in the history, 0 being the oldest.
    pub(crate) fn is_at(
        &self,
        offset: usize,
        above: usize,
        same: &dyn Fn(usize, &[Cell]) -> bool,
    ) -> bool {
        let Some(anchor) = &self.anchor else {
            return true;
        };
        // All of them must still be in the history.
        if offset > above || anchor.rows.len() > offset {
            return false;
        }
        anchor
            .rows
            .iter()
            .enumerate()
            .all(|(n, row)| same(above - offset + n, row))
    }

    /// Finds the rows shown last, the nearest to the guess; the guess when they
    /// are gone.
    pub(crate) fn find(&self, above: usize, same: &dyn Fn(usize, &[Cell]) -> bool) -> usize {
        let guess = self.guess(above);
        for away in 0..=above {
            // Older first: what is printed pushes rows that way.
            for offset in [guess.checked_add(away), guess.checked_sub(away)] {
                if let Some(offset) = offset
                    && offset <= above
                    && self.is_at(offset, above, same)
                {
                    return offset;
                }
            }
        }
        guess
    }

    /// The view now shows what is `offset` rows above the end: `rows`, of which
    /// the ones still on the live screen are not kept, since they may change.
    pub(crate) fn shown<'a>(
        &mut self,
        offset: usize,
        above: usize,
        rows: impl Iterator<Item = &'a [Cell]>,
    ) {
        self.offset = offset;
        self.moved = 0;
        self.anchor = (offset > 0).then(|| Anchor {
            above,
            rows: rows.take(offset).map(<[Cell]>::to_vec).collect(),
        });
    }
}

/// Turns of the wheel sent to a program that moves in its own history.
#[derive(Default)]
pub(crate) struct Wheel(u32);

/// How many lines one turn of the wheel is worth, as in most programs.
const LINES: u16 = 3;
/// More turns than what went up, on the way back: more was printed since, and
/// a turn too many does nothing at the end.
const MARGIN: u32 = 10;
/// The most turns sent at once.
const MOST: u32 = 300;

impl Wheel {
    /// The turns for a move of `lines`.
    pub(crate) fn turns(&mut self, up: bool, lines: u16) -> u32 {
        let turns = u32::from(lines.div_ceil(LINES));
        self.turned(up, turns);
        turns
    }

    /// Counts turns, also the ones the person made with the mouse.
    pub(crate) fn turned(&mut self, up: bool, turns: u32) {
        self.0 = if up {
            self.0.saturating_add(turns)
        } else {
            self.0.saturating_sub(turns)
        };
    }

    /// The turns down that bring the program back to its end; none when it was
    /// never moved. As far as volee can: the program does not say where it is.
    pub(crate) fn back(&mut self) -> u32 {
        match std::mem::take(&mut self.0) {
            0 => 0,
            up => up.saturating_add(MARGIN).min(MOST),
        }
    }

    /// Where the wheel turns: over the conversation, which is above the prompt.
    pub(crate) fn cell(columns: u16, rows: u16) -> (u16, u16) {
        (columns / 2, rows / 3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(text: &str) -> Vec<Cell> {
        text.chars()
            .map(|c| Cell {
                text: c.to_string(),
                ..Cell::default()
            })
            .collect()
    }

    fn rows(from: usize, to: usize) -> Vec<Vec<Cell>> {
        (from..to).map(|n| row(&format!("row {n}"))).collect()
    }

    /// Settles `place` in `history` with a screen of 3 rows; what is on top.
    fn settle(place: &mut Place, history: &[Vec<Cell>]) -> usize {
        let above = history.len();
        let found = place.find(above, &|n, row| history[n] == row);
        let offset = place.target(found, above);
        let top = above - offset;
        place.shown(
            offset,
            above,
            history[top..].iter().take(3).map(Vec::as_slice),
        );
        offset
    }

    #[test]
    fn what_is_printed_does_not_move_what_is_read() {
        let mut place = Place::default();
        place.scroll(true, 5);
        assert_eq!(settle(&mut place, &rows(0, 20)), 5);
        assert_eq!(settle(&mut place, &rows(0, 27)), 12);
        // The history is full: it loses rows at its top as it gains some.
        assert_eq!(settle(&mut place, &rows(10, 30)), 15);
        // A move counts from what is read.
        place.scroll(false, 2);
        assert_eq!(settle(&mut place, &rows(10, 34)), 17);
    }

    #[test]
    fn a_move_stops_at_both_ends() {
        let mut place = Place::default();
        place.scroll(true, 500);
        assert_eq!(settle(&mut place, &rows(0, 20)), 20);
        place.scroll(false, 1);
        assert_eq!(settle(&mut place, &rows(0, 20)), 19);
        place.scroll(false, 500);
        assert_eq!(settle(&mut place, &rows(0, 20)), 0);
        assert!(place.at_the_end());
        // The end is followed: more rows change nothing.
        assert_eq!(settle(&mut place, &rows(0, 40)), 0);
    }

    #[test]
    fn a_cleared_history_leaves_the_view_at_the_end() {
        let mut place = Place::default();
        place.scroll(true, 5);
        settle(&mut place, &rows(0, 20));
        assert_eq!(settle(&mut place, &[]), 0);
    }

    #[test]
    fn a_program_is_turned_back_as_far_as_it_went() {
        let mut wheel = Wheel::default();
        assert_eq!(wheel.back(), 0);
        assert_eq!(wheel.turns(true, 1), 1);
        assert_eq!(wheel.turns(true, 20), 7);
        assert_eq!(wheel.turns(false, 1), 1);
        assert_eq!(wheel.back(), 7 + MARGIN);
        assert_eq!(wheel.back(), 0);
    }

    #[test]
    fn the_history_kept_is_bounded_in_cells() {
        assert_eq!(kept(200), 5_000);
        assert_eq!(kept(80), 10_000);
        assert_eq!(kept(0), 10_000);
    }
}
