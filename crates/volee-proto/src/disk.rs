//! The disk the worktrees are on (ADR 0053): what is free, what each worktree
//! weighs, and the builds the person may remove.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::{Empty, Method};

/// What is free and what the listed worktrees weigh, as far as it is known.
#[derive(Debug, Clone, Copy)]
pub struct DiskRead;

impl Method for DiskRead {
    const NAME: &'static str = "disk.read";
    type Params = Empty;
    type Output = DiskView;
}

/// Removes builds of one worktree. Refused to anyone but the person.
#[derive(Debug, Clone, Copy)]
pub struct DiskClean;

impl Method for DiskClean {
    const NAME: &'static str = "disk.clean";
    type Params = CleanParams;
    type Output = Acted;
}

/// The result of [`DiskRead`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskView {
    /// The bytes that are free, on the fullest disk a worktree is on.
    pub free: Option<u64>,
    /// Less is free than the person wants.
    pub low: bool,
    /// The worktrees that were weighed.
    pub trees: Vec<TreeWeight>,
    /// Others are still to weigh: ask again for more.
    pub weighing: bool,
}

/// What a worktree weighs. Clones and links are counted whole: removing it
/// gives back this at most.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeWeight {
    /// The worktree.
    pub path: PathBuf,
    /// Its files, in bytes.
    pub bytes: u64,
    /// The count stopped at a limit: there is more.
    pub capped: bool,
    /// What can be removed because a tool makes it again. Empty for a main
    /// checkout.
    pub builds: Vec<Build>,
}

/// A folder a tool makes again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    /// Where, relative to the worktree.
    pub folder: String,
    /// Its files, in bytes.
    pub bytes: u64,
    /// The count stopped at a limit: there is more.
    pub capped: bool,
}

/// Parameters of [`DiskClean`]: what the person read, and nothing else.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanParams {
    /// The repository's main checkout.
    pub repo: PathBuf,
    /// The worktree.
    pub path: PathBuf,
    /// The folders to remove, relative to it.
    pub folders: Vec<String>,
}
