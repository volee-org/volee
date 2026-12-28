//! The arrows, which follow the drawing.

use super::{Plan, Side, Slot};

/// Where an arrow points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    Up,
    Down,
    Left,
    Right,
}

/// The nearest to `from`: in columns, or in rows. The first of those as near.
fn nearest<'p, 'a>(
    from: &Slot,
    rows: bool,
    among: impl Iterator<Item = &'p Slot<'a>>,
) -> Option<&'p Slot<'a>> {
    among.min_by_key(|s| {
        let ((x, y), (ax, ay)) = (s.middle(), from.middle());
        if rows {
            (y.abs_diff(ay), x.abs_diff(ax))
        } else {
            (x.abs_diff(ax), y.abs_diff(ay))
        }
    })
}

impl<'a> Plan<'a> {
    /// Who an arrow goes to from `id`: `None` when it leads nowhere. Up and down
    /// go row by row along a side, and between a side and the crown; left and
    /// right go along a branch, through its coordinator, and across the trunk.
    pub(crate) fn walk(&self, id: &str, way: Way) -> Option<&'a str> {
        let from = self.slot(id)?;
        let to = match (from.side, way) {
            (None, Way::Up | Way::Down) => self.along_crown(from, way == Way::Down),
            (None, Way::Left) => self.off_crown(from, Side::Left),
            (None, Way::Right) => self.off_crown(from, Side::Right),
            (Some(side), Way::Up | Way::Down) => self.along(from, side, way == Way::Down),
            (Some(side), Way::Left | Way::Right) => {
                let outwards = (side == Side::Left) == (way == Way::Left);
                if outwards {
                    self.out(from, side)
                } else {
                    self.back(from, side)
                }
            }
        };
        to.map(|s| s.id)
    }

    /// The first cards of the branches, those that touch the trunk.
    fn firsts(&self, side: Side) -> impl Iterator<Item = &Slot<'a>> + Clone {
        let on = move |s: &&Slot| s.side == Some(side) && s.first;
        self.slots.iter().filter(on)
    }

    /// The next row of `among` over or under a slot, and there the nearest.
    fn next_row<'p>(
        from: &Slot,
        down: bool,
        among: impl Iterator<Item = &'p Slot<'a>> + Clone,
    ) -> Option<&'p Slot<'a>>
    where
        'a: 'p,
    {
        let beyond = among.filter(|s| if down { s.y > from.y } else { s.y < from.y });
        let rows = beyond.clone().map(|s| s.y);
        let y = if down { rows.min() } else { rows.max() }?;
        nearest(from, false, beyond.filter(|s| s.y == y))
    }

    fn along_crown(&self, from: &Slot, down: bool) -> Option<&Slot<'a>> {
        let crown = self.slots.iter().filter(|s| s.side.is_none());
        Self::next_row(from, down, crown).or_else(|| {
            // Of two as near, the right one: the first side to be filled.
            let firsts = self.firsts(Side::Right).chain(self.firsts(Side::Left));
            let top = firsts.clone().map(|s| s.y).min().filter(|_| down)?;
            let apart = |s: &&Slot| (s.x - from.right()).max(from.x - s.right()).max(0);
            firsts.filter(|s| s.y == top).min_by_key(apart)
        })
    }

    fn off_crown(&self, from: &Slot, side: Side) -> Option<&Slot<'a>> {
        let row = self.slots.iter();
        let row = row.filter(|s| s.side.is_none() && s.y == from.y && beyond(from, s, side));
        nearest(from, false, row).or_else(|| self.firsts(side).min_by_key(|s| s.y))
    }

    fn along(&self, from: &Slot, side: Side, down: bool) -> Option<&Slot<'a>> {
        let same = self.slots.iter().filter(|s| s.side == Some(side));
        let next = Self::next_row(from, down, same);
        if next.is_some() || down {
            return next;
        }
        // Over the first row, the lead of the branch, else the nearest one.
        let chief = from.above.and_then(|id| self.slot(id));
        let lead = chief.map(|s| s.above.and_then(|id| self.slot(id)).unwrap_or(s));
        lead.filter(|s| s.side.is_none()).or_else(|| {
            let crown = self.slots.iter().filter(|s| s.side.is_none());
            Self::next_row(from, false, crown)
        })
    }

    /// Away from the trunk: the next card of the row, or the first worker under
    /// its coordinator.
    fn out(&self, from: &Slot, side: Side) -> Option<&Slot<'a>> {
        let branch = self.slots.iter().filter(|s| s.branch == from.branch);
        let row = branch.clone().filter(|s| s.y == from.y);
        let next = nearest(from, false, row.filter(|s| beyond(from, s, side)));
        next.or_else(|| {
            let mut under = branch.filter(|s| !s.first && !beside(from, s));
            under.next().filter(|_| from.first)
        })
    }

    /// Towards the trunk: the card before, the coordinator, then the nearest
    /// branch on the other side.
    fn back(&self, from: &Slot, side: Side) -> Option<&Slot<'a>> {
        let row = self.slots.iter();
        let row = row.filter(|s| s.branch == from.branch && s.y == from.y);
        let before = nearest(from, false, row.filter(|s| beyond(from, s, side.other())));
        before.or_else(|| {
            if from.first {
                nearest(from, true, self.firsts(side.other()))
            } else {
                from.above.and_then(|id| self.slot(id))
            }
        })
    }
}

/// Whether `other` is wholly past `from` on this side.
fn beyond(from: &Slot, other: &Slot, side: Side) -> bool {
    match side {
        Side::Left => other.right() <= from.x,
        Side::Right => other.x >= from.right(),
    }
}

/// Whether two slots share no column.
fn beside(from: &Slot, other: &Slot) -> bool {
    beyond(from, other, Side::Left) || beyond(from, other, Side::Right)
}
