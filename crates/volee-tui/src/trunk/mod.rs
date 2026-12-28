//! Where every card of the Tree goes when it hangs from a trunk: the leads on
//! top, the trunk in the middle, one branch per mission on one side of it, the
//! agents of the mission at its end.
//!
//! One [`Plan`] is read by the drawing, the arrows, the dots on the links and the
//! scrolling, so they cannot disagree. It knows nothing of the application: it
//! is made of who is there and of the size of the view, never of what an agent
//! does, so nobody moves when a program starts or a turn ends.
//!
//! - [`plan()`]: the slots, and which teams are reduced when room is short.
//! - `links`: the cells between two cards.
//! - [`Plan::walk`]: where an arrow goes.
//! - [`lines`]: what a card says in the rows of its slot.

pub(crate) mod lines;
mod links;
mod plan;
mod walk;

#[cfg(test)]
mod tests;

pub(crate) use plan::plan;
pub(crate) use walk::Way;

/// A cell of the canvas: column, then row. The canvas is as wide as the view and
/// as tall as [`Plan::height`].
pub(crate) type Point = (i32, i32);

/// Which side of the trunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

impl Side {
    pub(crate) fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Who is there. Agents are known by their id, which nobody shares.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Who<'a> {
    /// Side by side on the crown, in this order.
    pub(crate) leads: Vec<&'a str>,
    /// One branch each.
    pub(crate) teams: Vec<Team<'a>>,
    /// The sessions on their own: a branch without a link, the last of its side.
    pub(crate) alone: Vec<&'a str>,
}

/// A mission, or the workers a lead has without one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Team<'a> {
    /// What it is known by from one plan to the next.
    pub(crate) key: &'a str,
    /// The lead it hangs from; without one on the crown, nothing links it.
    pub(crate) lead: Option<&'a str>,
    /// Without one, the workers hang from the trunk themselves.
    pub(crate) coordinator: Option<&'a str>,
    pub(crate) workers: Vec<&'a str>,
    /// Since when it may be reduced to its coordinator: the smaller, the longer
    /// ago. `None` when it may not, which the caller decides: when someone in it
    /// works, waits for the person, asked for an opinion or left something to read.
    pub(crate) rest: Option<i64>,
}

/// The side of every team and its order there, from the top, to be given to the
/// next plan: whoever is in it stays on that side.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) left: Vec<String>,
    pub(crate) right: Vec<String>,
    /// Where the sessions on their own are.
    pub(crate) alone: Option<Side>,
}

impl Kept {
    /// The sides to remember once `now` was drawn. A team that is not there but
    /// still `known`, behind a filter for one, keeps its side and its rank.
    pub(crate) fn after(&self, now: &Self, known: impl Fn(&str) -> bool) -> Self {
        let side = |before: &[String], here: &[String]| {
            let there = |key: &&String| here.contains(key) || known(key);
            let mut keys: Vec<String> = before.iter().filter(there).cloned().collect();
            let new = here.iter().filter(|key| !before.contains(key));
            keys.extend(new.cloned());
            keys
        };
        Self {
            left: side(&self.left, &now.left),
            right: side(&self.right, &now.right),
            alone: now.alone.or(self.alone),
        }
    }
}

/// The place of one agent. Its card is at the top of it, and what it runs under
/// the card, inside the slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slot<'a> {
    pub(crate) id: &'a str,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// `None` on the crown.
    pub(crate) side: Option<Side>,
    /// Who is above it on screen.
    pub(crate) above: Option<&'a str>,
    /// The cells from who is above it to this card, both cards left out, in this
    /// order. One after the other they touch, but where the link passes behind
    /// the cards of the same row. Empty when nobody is above it.
    pub(crate) link: Vec<Point>,
    /// The workers this coordinator stands for: its team is reduced when there
    /// are any, and they have no slot.
    pub(crate) hides: Vec<&'a str>,
    /// Which branch it is on: 0 for the crown.
    branch: usize,
    /// Nothing is between it and the trunk.
    first: bool,
}

impl Slot<'_> {
    pub(crate) fn reduced(&self) -> bool {
        !self.hides.is_empty()
    }

    pub(crate) fn bottom(&self) -> i32 {
        self.y + self.height
    }

    pub(crate) fn right(&self) -> i32 {
        self.x + self.width
    }

    /// Twice its middle, to stay in whole numbers.
    fn middle(&self) -> (i32, i32) {
        (2 * self.x + self.width, 2 * self.y + self.height)
    }
}

/// Where everything goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan<'a> {
    /// The crown, then the left side and the right one, each from the top.
    pub(crate) slots: Vec<Slot<'a>>,
    /// The cells of the trunk, and those that join several leads to it, row by
    /// row. The links pass on them.
    pub(crate) trunk: Vec<Point>,
    /// The rows it takes: more than the view has when it is to be scrolled.
    pub(crate) height: i32,
    /// The height of every slot.
    pub(crate) high: i32,
    pub(crate) kept: Kept,
}

impl<'a> Plan<'a> {
    /// The slot that shows an agent: its own, or the one of its coordinator when
    /// the team is reduced.
    pub(crate) fn slot(&self, id: &str) -> Option<&Slot<'a>> {
        let own = self.slots.iter().find(|s| s.id == id);
        own.or_else(|| self.slots.iter().find(|s| s.hides.contains(&id)))
    }

    /// Everybody, in the order of the drawing: the crown, the left side, the
    /// right one. Those without a slot come after their coordinator.
    pub(crate) fn everybody(&self) -> impl Iterator<Item = &'a str> + '_ {
        let of = |slot: &'_ Slot<'a>| {
            let hides = slot.hides.clone();
            std::iter::once(slot.id).chain(hides)
        };
        self.slots.iter().flat_map(of)
    }
}
