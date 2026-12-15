//! Durable storage of volee (ADR 0003): one SQLite database, [`Store`], with
//! the hook events Claude Code posted, the journal of actions, reviews,
//! caches, launch records and the questions agents asked.
//!
//! This crate performs no network IO and knows nothing about harnesses.

mod actions;
mod branches;
mod error;
mod hooks;
mod launches;
mod migrations;
mod questions;
mod reviews;
mod risk;
mod store;

pub use actions::{JournalEntry, NewJournalEntry};
pub use branches::CachedPullRequest;
pub use error::StoreError;
pub use hooks::{HookEvent, HookFilter, NewHookEvent};
pub use launches::ClosedMission;
pub use questions::{Asker, Question};
pub use reviews::{NewFinding, NewReview, StoredReview, status as review_status};
pub use store::{Store, refuse_earlier};
