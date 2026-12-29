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
//! - [`sides`]: the side of every mission, from one start to the next.

pub(crate) mod lines;
mod links;
mod plan;
pub(crate) mod sides;
mod walk;

#[cfg(test)]
mod tests;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub(crate) use plan::{branches, plan};
pub(crate) use walk::Way;

/// A cell of the canvas: column, then row. The canvas is as wide as the view and
/// as tall as [`Plan::height`].
pub(crate) type Point = (i32, i32);

/// Which side of the trunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Side {
    Left,
    Right,
}

impl Side {
    /// As the oak of the birds says it: -1 on the left, 1 on the right.
    pub(crate) fn sign(self) -> i32 {
        match self {
            Self::Left => -1,
            Self::Right => 1,
        }
    }

    fn from_sign(sign: i32) -> Self {
        if sign < 0 { Self::Left } else { Self::Right }
    }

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
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Kept {
    pub(crate) left: Vec<String>,
    pub(crate) right: Vec<String>,
    /// Where the sessions on their own are.
    pub(crate) alone: Option<Side>,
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

/// Why some cards are set apart from those that hang from the trunk: nothing
/// links them, and without a word it reads as a link that is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Apart {
    /// Missions nobody leads.
    NoLead,
    /// Sessions nothing is above.
    Alone,
}

impl Apart {
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::NoLead => "Without a lead",
            Self::Alone => "On their own",
        }
    }
}

/// The quiet line over the cards that are set apart, on its own row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Heading {
    pub(crate) what: Apart,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
}

/// Where everything goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan<'a> {
    /// What is said over the cards nothing links, each over the first of them.
    pub(crate) headings: Vec<Heading>,
    /// The crown, then the left side and the right one, each from the top.
    pub(crate) slots: Vec<Slot<'a>>,
    /// The cells of the trunk, and those that join several leads to it, row by
    /// row. The links pass on them.
    pub(crate) trunk: Vec<Point>,
    /// The rows it takes: more than the view has when it is to be scrolled.
    pub(crate) height: i32,
    /// The height of every slot.
    pub(crate) high: i32,
}

impl<'a> Plan<'a> {
    /// The slot that shows an agent: its own, or the one of its coordinator when
    /// the team is reduced.
    pub(crate) fn slot(&self, id: &str) -> Option<&Slot<'a>> {
        let own = self.slots.iter().find(|s| s.id == id);
        own.or_else(|| self.slots.iter().find(|s| s.hides.contains(&id)))
    }

    /// The slot, then those above it, the nearest first.
    fn up<'s>(&'s self, slot: &'s Slot<'a>) -> impl Iterator<Item = &'s Slot<'a>> {
        let above = |slot: &&'s Slot<'a>| self.slot(slot.above?);
        // A loop in the records cannot hang the interface.
        std::iter::successors(Some(slot), above).take(8)
    }

    /// Who to light when `id` is selected and several leads share the trunk, on which
    /// nothing else says whose mission is whose: all that is under a lead, or the way
    /// from an agent up to its lead. Nobody under one lead, nor for who has none.
    pub(crate) fn lineage(&self, id: &str) -> HashSet<&'a str> {
        let crown = |slot: &&Slot| slot.side.is_none();
        let Some(chosen) = self.slot(id) else {
            return HashSet::new();
        };
        if self.slots.iter().filter(crown).count() < 2 {
            return HashSet::new();
        }
        if chosen.side.is_none() {
            let under = self.slots.iter();
            let under = under.filter(|slot| self.up(slot).any(|above| above.id == chosen.id));
            return under.map(|slot| slot.id).collect();
        }
        if !self.up(chosen).any(|slot| slot.side.is_none()) {
            return HashSet::new();
        }
        self.up(chosen).map(|slot| slot.id).collect()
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
