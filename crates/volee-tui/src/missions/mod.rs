//! Missions and their actions on screen (ADR 0061): what is said of them, read
//! from the snapshot, in one place for every view.

pub(crate) mod choice;
pub(crate) mod doer;
pub(crate) mod facts;
pub(crate) mod sheet;
pub(crate) mod window;

#[cfg(test)]
mod one_line;
#[cfg(test)]
mod tests;
