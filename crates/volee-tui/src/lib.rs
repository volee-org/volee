//! The terminal interface of volee: a client of the daemon that shows every
//! agent and what needs the person. It reads an agent's screen and types into
//! it only in the live view, while that view is open (ADR 0017).
//!
//! - [`app`]: the state and what keys and clicks do to it, without any IO.
//! - [`draw`]: the screen as a function of that state.
//! - [`theme`]: the colors, chosen with `space u t`.
//! - [`see`]: finding an agent's terminal and saying where it is.
//! - `live`: the live view of an agent inside volee.
//! - `markdown`: what agents write, laid out as it is meant to be read.
//! - `teach` and `demo`: what a new user is shown, and an invented machine.
//! - [`launch`]: starting a worker, a mission or a lead, proposing a command.
//! - [`setup`]: the first run and the list of repositories.
//! - [`run()`]: the terminal, the daemon connection and the loop.
//!
//! The loop is asleep until a key, a resize or a snapshot arrives, and writes
//! to the terminal only when the screen differs from the one before. Only
//! while something on screen is animated does it also wake for the next frame.

// A key is `None` (not one of these), or taken, with or without an effect.
#[allow(clippy::option_option, clippy::single_match_else)]
pub mod act;
pub mod again;
pub mod app;
mod asks;
pub mod aviary;
pub mod birds;
mod can;
mod chime;
pub mod close;
mod demo;
pub mod draw;
pub mod drawer;
mod end;
mod focus;
mod gestures;
mod hear;
pub mod idle;
pub mod kept;
mod layout;
mod leader;
pub mod link;

pub use end::Target as EndTarget;
pub mod launch;
mod leaving;
pub mod list;
mod live;
// The screens are moved to it one by one.
#[cfg_attr(not(test), expect(dead_code, reason = "no screen uses it yet"))]
mod markdown;
mod messages;
mod missions;
mod motion;
mod picker;
mod popup;
mod portrait;
mod prepare;
pub mod release;
mod rows;
mod run;
mod saver;
pub mod see;
mod select;
mod settings;
pub mod setup;
mod sift;
pub mod stale;
mod talk;
mod teach;
pub mod terminal;
pub mod theme;
mod tree;
// The cards of the new Tree, its arrows, its dots and its scrolling will read it.
#[allow(dead_code, unused_imports)]
mod trunk;
// VISUAL will use it: in the conversation, a message, a report, a diff and the
// journal (ADR 0073).
#[allow(dead_code, unused_imports)]
mod visual;
mod write;
mod zoom;

mod confirm;
#[cfg(test)]
mod fixture;
mod guard;
#[cfg(test)]
mod left_tests;
#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod shell_tests;

pub use chime::Setup as SoundSetup;
pub use leaving::{Closed, Unconfirmed};
pub use run::{Options, RunError, demo, run};
pub use setup::{AgentLink, Launched, RoleChoice, SetupHost};
pub use terminal::{Attach, claude_there};
