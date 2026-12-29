//! Integration tests of `GitCli` against real temporary repositories.
//!
//! Each test builds the repositories it needs in its own sandbox (see
//! [`fixture`]); a bare repository plays `origin`, so pushes and fetches
//! never leave the machine.

mod fixture;

mod base;
mod checks;
mod delivery;
mod errors;
mod forge;
mod hostile;
mod merge;
mod mission;
mod origin;
mod repo_info;
mod tree;
mod worktrees;
