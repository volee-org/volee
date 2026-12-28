//! The birds screen: every agent is a small, slightly robotic bird in a tree at night.
//!
//! - `flock`: who is there, as the screen is told; `oak`: the tree, and where it seats everybody.
//! - `scene`: what happens, tick by tick, without a pixel; `show`: what is still to be seen of it.
//! - `talk`: whose words are on screen, and for how long.
//! - `paint`, `look`, one module per plumage and `brood`, the nests: the drawings.
//! - `names` and `frames`: the words, and where they go; `backdrop`: the tree, kept painted.
//! - `painter` and `canvas`: from the scene to characters.
//! - [`demo`]: invented agents, for the trials and the guide.
#![allow(
    // Drawing on a grid goes from numbers to pixels and back; every value is a few hundred.
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    // Coordinates are x, y, u, k; the names of a drawing are short on purpose.
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::unreadable_literal,
    clippy::float_cmp
)]

mod backdrop;
mod brood;
mod canvas;
mod chick;
pub mod demo;
mod flock;
mod frames;
mod look;
mod mini;
mod names;
mod nightingale;
mod oak;
mod paint;
mod painter;
mod pompon;
mod portrait;
mod scene;
mod show;
mod swallow;
mod talk;

pub(crate) use canvas::Canvas;
pub use canvas::Cell;
pub use flock::{Dress, Fate, Flock, Little, Member, Mission, State, Worker};
pub use look::Plumage;
pub(crate) use look::{Rank, Size};
pub use paint::{Fineness, Ink};
pub(crate) use paint::{hue, mix as blend, ramp};
pub use painter::{Line, Painter};
pub(crate) use portrait::portrait;
pub(crate) use scene::sides;
pub use scene::{Scene, Story, TICKS, Way};
pub(crate) use talk::{KEPT, reading};
