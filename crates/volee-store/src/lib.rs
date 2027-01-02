//! Durable storage of volee (ADR 0002): one SQLite database, [`Store`], with
//! the hook events Claude Code posted, the journal of actions, reviews,
//! caches, launch records and the questions agents asked.
//!
//! This crate performs no network IO and knows nothing about harnesses.

mod actions;
mod branches;
mod checks;
mod descriptions;
mod error;
mod history;
mod hooks;
mod kept;
mod launches;
mod letters;
mod migrations;
mod notes;
#[cfg(test)]
mod plans;
mod plumages;
mod preparations;
mod questions;
mod reviews;
mod risk;
mod store;
mod usage;
mod went_on;

pub use actions::{Delivery, JournalEntry, NewJournalEntry};
pub use branches::CachedPullRequest;
pub use checks::CheckRun;
pub use descriptions::StoredDescription;
pub use error::StoreError;
pub use history::{OldEvents, StoredDigest};
pub use hooks::{HookEvent, HookFilter, NewHookEvent};
pub use launches::ClosedMission;
pub use letters::{LetterState, NewLetter, StoredLetter};
pub use plumages::StoredPlumage;
pub use questions::{Answer, Asker, Asking, Ended, Feedback, NewFeedback, Question};
pub use reviews::{NewFinding, NewReview, StoredReview, status as review_status};
pub use store::{Store, refuse_earlier};
pub use usage::{OfEffort, UsageFile, UsageReached, UsageRequest};
pub use went_on::WentOn;
