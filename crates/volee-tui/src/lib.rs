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
mod fresh;
mod gestures;
mod hear;
mod held;
pub mod idle;
pub mod kept;
mod launched;
mod layout;
mod leader;
pub mod link;

pub use end::Target as EndTarget;
mod language;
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
mod output;
mod picker;
mod popup;
mod portrait;
mod prepare;
pub mod release;
mod review;
mod rows;
mod run;
mod saver;
pub mod see;
mod select;
mod settings;
pub mod setup;
mod sift;
pub mod stale;
mod tabs;
mod talk;
mod teach;
pub mod terminal;
pub mod theme;
mod tree;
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
mod rail_tests;
#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod shell_tests;

pub use chime::Setup as SoundSetup;
pub use leaving::{Closed, Unconfirmed};
pub use run::{Options, RunError, demo, run};
pub use setup::{AgentLink, Launched, RoleChoice, SetupHost};
pub use terminal::{Attach, claude_there};

#[cfg(test)]
mod profile_tests {
    /// This crate is tested a little optimized (`profile.dev.package.volee-tui`
    /// in the workspace): that must cost no check.
    #[test]
    fn the_tests_keep_debug_assertions_and_overflow_checks() {
        assert!(std::hint::black_box(cfg!(debug_assertions)));
        let most = std::hint::black_box(u8::MAX);
        let overflow = std::panic::catch_unwind(|| most + std::hint::black_box(1));
        assert!(overflow.is_err(), "an overflow must panic in the tests");
    }
}
