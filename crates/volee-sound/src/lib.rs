//! The sounds volee plays when an agent needs the person.
//!
//! Three pieces, none of which needs a terminal application:
//!
//! - [`Settings`]: what `config.lua` and `sound.json` say, merged. `config.lua`
//!   is written by a person and wins key by key; `sound.json` is the file
//!   volee keeps for what is chosen with `volee sound` or in the interface.
//! - [`Player`]: the program that makes the noise (`afplay` on macOS, `paplay`,
//!   `pw-play` or `canberra-gtk-play` elsewhere, or the person's own).
//! - [`play`]: starts the player without waiting for it. A machine without a
//!   player goes without sound; [`report`] says so for `volee doctor`.

mod catalog;
mod player;
mod report;
mod settings;

pub use catalog::{available, default_name, resolve_file};
pub use player::{PlayError, Player, play, play_with};
pub use report::report;
pub use settings::{
    DEFAULT_REMIND_AFTER, DEFAULT_VOLUME, FILE, Kind, Resolved, Settings, load_chosen,
    save_changes, under,
};

/// The terminal bell: the last resort of a terminal program (the command line,
/// the interface) when the machine has no player. The daemon has no terminal
/// and does not use it.
pub const BELL: &str = "\x07";
