//! The interface the daemon uses to read a harness.

use std::fmt;

use volee_core::harness::HarnessKind;
use volee_core::reconcile::Listing;

use crate::error::HarnessError;
use crate::version::Version;

/// An installed harness that volee can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    /// The installed version.
    pub version: Version,
}

/// A coding harness, as the daemon sees it. volee only observes it: it never
/// starts, stops or types into a session through it.
///
/// Every method blocks until the harness's command finishes (each one has a
/// timeout). Implementations are shared between threads.
pub trait Harness: fmt::Debug + Send + Sync {
    /// Which harness this is.
    fn kind(&self) -> HarnessKind;

    /// Checks the installed harness and reports what it supports, or why it
    /// cannot be used (not installed, too old).
    fn capabilities(&self) -> Result<Capabilities, HarnessError>;

    /// Every session the harness knows on this machine, with its state
    /// mapped to volee's.
    fn list(&self) -> Result<Listing, HarnessError>;
}
