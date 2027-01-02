//! A lead that has grown heavy is given a fresh conversation (ADR 0080,
//! proposed): same name, same place, same links, with a handover volee writes
//! from what it stores. Nothing is lost, or nothing is replaced.
//!
//! [`when`] says whether and when, on facts that were read; [`values`] holds
//! the sizes and the one line a quality trial changes; [`handover`] writes what
//! the fresh lead starts from.
//!
//! [`worker`] says the same of a worker (ADR 0094, point 3): it is never replaced,
//! its next action goes to a fresh agent once nothing of it would be lost.

pub(crate) mod count;
pub(crate) mod facts;
pub(crate) mod handover;
pub(crate) mod kept;
pub(crate) mod next;
pub(crate) mod service;
pub(crate) mod steps;
pub(crate) mod values;
pub(crate) mod when;
pub(crate) mod worker;
