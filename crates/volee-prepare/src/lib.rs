//! Preparing the worktree of a new agent (ADR 0053): what to run in it, what
//! the person agreed to, the bounded run, and what is free on the disk.
//!
//! Nothing here decides alone. The person agrees to a [`Recipe`], project by
//! project; right before a run, what the folder holds is read again and
//! compared with it ([`Recipe::changed`]), so that a commit cannot change
//! what runs without a new yes.

mod files;
mod guess;
mod json;
mod names;
mod recipe;
mod run;
mod space;

pub use guess::{guess, run_no_script, shares_its_files, with_scripts};
pub use names::SETTINGS;
pub use recipe::{Recipe, Script, Seen, digest, read};
pub use run::{Ended, Limits, Stop, clean_environment, end_group, run};
pub use space::{Space, Weight, space, weigh};
