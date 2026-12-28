//! The cells between two cards. A link reaches a card on the second row of its
//! slot, which every card has inside its frame.

use std::collections::BTreeSet;

use super::plan::START;
use super::{Point, Side, Slot};

/// The trunk, and where each lead joins it.
pub(super) struct Trunk<'a> {
    /// Its column.
    pub(super) x: i32,
    /// Each lead, with the cell under it that its links start from.
    leads: Vec<(&'a str, Point)>,
}

impl<'a> Trunk<'a> {
    pub(super) fn of(x: i32, crown: &[Slot<'a>]) -> Self {
        let from = |lead: &Slot<'a>| {
            let over = (lead.x..lead.right()).contains(&x);
            let start = if over { x } else { lead.x + lead.width / 2 };
            (lead.id, (start, lead.bottom()))
        };
        Self {
            x,
            leads: crown.iter().map(from).collect(),
        }
    }

    pub(super) fn has(&self, lead: &str) -> bool {
        self.leads.iter().any(|(id, _)| *id == lead)
    }

    /// The cell at `distance` from the trunk.
    pub(super) fn at(&self, side: Side, distance: i32, y: i32) -> Point {
        match side {
            Side::Left => (self.x - distance, y),
            Side::Right => (self.x + distance, y),
        }
    }

    /// From a lead to the first card of a branch: across under the lead when it
    /// is not over the trunk, down the trunk, then out.
    pub(super) fn branch(&self, lead: Option<&str>, side: Side, y: i32) -> Vec<Point> {
        let known = self.leads.iter().find(|(id, _)| Some(*id) == lead);
        let Some(&(_, (from, top))) = known else {
            return Vec::new();
        };
        let step = (self.x - from).signum();
        let across = (0..(self.x - from).abs()).map(|i| (from + i * step, top));
        let down = (top..=y).map(|y| (self.x, y));
        let out = (1..START).map(|d| self.at(side, d, y));
        across.chain(down).chain(out).collect()
    }

    /// From a coordinator to the first worker of a row beside it: out from the
    /// row `y` at `edge`, down in the second cell, then out.
    pub(super) fn beside(&self, side: Side, edge: i32, y: i32, to: i32) -> Vec<Point> {
        let mut cells = vec![self.at(side, edge, y)];
        cells.extend((y..=to).map(|y| self.at(side, edge + 1, y)));
        cells.push(self.at(side, edge + 2, to));
        cells
    }

    /// From a coordinator to a worker under it, from the row `top` under its card.
    pub(super) fn under(&self, side: Side, top: i32, to: i32) -> Vec<Point> {
        let down = (top..=to).map(|y| self.at(side, START + 1, y));
        down.chain([self.at(side, START + 2, to)]).collect()
    }
}

/// The cells the links have before they leave the trunk, row by row.
pub(super) fn trunk(trunk: &Trunk, slots: &[Slot]) -> Vec<Point> {
    let mut cells = BTreeSet::new();
    for slot in slots.iter().filter(|s| s.first) {
        let before = slot.link.iter().rev().skip_while(|(x, _)| *x != trunk.x);
        cells.extend(before.map(|&(x, y)| (y, x)));
    }
    cells.into_iter().map(|(y, x)| (x, y)).collect()
}
