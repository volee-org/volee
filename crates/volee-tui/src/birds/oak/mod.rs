//! The great oak: one trunk in the middle of the window, one bough for each mission.
//!
//! What to call, in order:
//!
//! 1. [`Who`]: who is there, by id. Built from the flock.
//! 2. [`Layout`]: where every bough and every perch is, frozen. [`Layout::grow`] draws one from
//!    nothing; [`Layout::follow`] makes the smallest change to the one there is, and says which
//!    steps lead to it. It is kept from one run to the next ([`Layout::write`], [`Layout::read`]).
//! 3. [`Plan`]: the wood, the leaves, the seats and the names of a layout.
//! 4. [`Drawing`]: the pixels of a plan. Painted once and kept, never at each frame.
//! 5. [`Change`]: from one drawing to the next, tick by tick.
//!
//! Lengths are in steps: the width of a character, and half its height; `y` goes down.

mod change;
mod drawing;
mod gauge;
mod layout;
mod night;
mod plan;
mod saved;
mod seek;

pub(crate) use change::{Change, Wave};
pub(crate) use drawing::Drawing;
pub(crate) use layout::{Layout, Step};
pub(crate) use plan::{Name, Plan, Role, Seat};

use super::paint::Ink;

/// One bough: a mission, or the sessions nobody leads.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Group {
    /// What tells it from every other bough, from one run to the next. Its bark is drawn from it.
    pub(crate) id: String,
    /// The coordinator, by id. Without one the bough only holds its workers.
    pub(crate) coordinator: Option<String>,
    /// The workers, by id, in their order.
    pub(crate) workers: Vec<String>,
    /// The scarf tied where the bough leaves the trunk; none for sessions on their own.
    pub(crate) ribbon: Option<Ink>,
    /// The side it has on every screen, -1 or 1. Without one, that of the tree before, or the one with
    /// fewer birds.
    pub(crate) side: Option<i32>,
}

/// Everybody the tree has to seat. Ids are all different, coordinators and workers alike.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Who {
    /// On the crown, side by side.
    pub(crate) leads: Vec<String>,
    /// The boughs.
    pub(crate) groups: Vec<Group>,
}

#[cfg(test)]
mod tests;
