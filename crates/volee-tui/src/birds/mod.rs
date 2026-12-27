//! The birds screen: every agent is a small, slightly robotic bird in a tree at night.
//!
//! - `flock`: who is there, as the screen is told; `layout`: where everybody sits.
//! - `scene`: what happens, tick by tick, without a pixel.
//! - `talk`: whose words are on screen, and for how long.
//! - `paint`, `look`, one module per plumage, `nest` and `sky`: the drawings.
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

mod canvas;
mod chick;
pub mod demo;
mod flock;
mod hatch;
mod layout;
mod look;
mod mini;
mod nest;
mod nightingale;
mod paint;
mod painter;
mod pompon;
mod portrait;
mod scene;
mod sky;
mod swallow;
mod talk;

pub(crate) use canvas::Canvas;
pub use canvas::Cell;
pub use flock::{Flock, Member, Mission, State, Worker};
pub use look::Plumage;
pub(crate) use look::{Rank, Size};
pub use paint::{Fineness, Ink};
pub(crate) use paint::{hue, mix as blend, ramp};
pub use painter::{Line, Painter};
pub(crate) use portrait::{Dress, portrait};
pub use scene::{Scene, TICKS, Way};
pub(crate) use talk::{KEPT, reading};
