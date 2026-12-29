//! A lead that has grown heavy is given a fresh conversation (ADR 0080,
//! proposed): same name, same place, same links, with a handover volee writes
//! from what it stores. Nothing is lost, or nothing is replaced.
//!
//! [`when`] says whether and when, on facts that were read; [`values`] holds
//! the sizes and the one line a quality trial changes; [`handover`] writes what
//! the fresh lead starts from.

// Judged here, read and done in the parts that follow.
#![allow(dead_code)]

pub(crate) mod count;
pub(crate) mod handover;
pub(crate) mod steps;
pub(crate) mod values;
pub(crate) mod when;
