//! The volee daemon.
//!
//! One daemon per user observes Claude Code (hooks, `claude agents --json`,
//! transcripts, git), holds the decisions that wait for the person, and
//! serves them to its clients (the interface, the command line, the MCP
//! server) over a Unix socket with the protocol in [`volee_proto`].
//!
//! Start it with [`Daemon::run`]; build its dependencies with [`Config`].

mod actions;
mod acts;
mod again;
mod agents_view;
mod anomalies;
mod asides;
mod asked;
mod assess;
mod between;
mod by_itself;
mod by_repo;
mod calls;
mod chime;
mod clock;
mod decisions;
mod delegation;
mod describe;
mod digest;
mod disk;
mod error;
mod evidence;
// Asked by the socket and the settings from the next commit on.
#[allow(dead_code)]
mod explain;
mod film;
mod follow;
mod forge_ready;
mod fresh;
mod grow;
mod hand;
mod handlers;
mod history;
pub mod hook_server;
mod ignored;
mod landed;
mod launches;
mod lead_names;
mod letters;
mod missions;
mod notices;
mod notify;
mod output;
mod overlap;
mod pace;
mod places;
mod practice;
mod prepare;
mod project_acts;
mod proof;
mod questions;
mod reach;
mod release;
mod reports;
mod review;
mod rules;
mod said;
mod server;
mod services;
mod set_aside;
mod settings;
mod share;
mod support;
mod test_run;
mod transcript;
mod trees;
mod tune;
mod ui;
mod waits;
mod weight;
mod work;
mod worktrees;

pub use actions::FixSources;
pub use agents_view::AgentsViewConfig;
pub use chime::Chime;
pub use clock::{Clock, ManualClock, SystemClock};
pub use decisions::HoldSettings;
pub use error::DaemonError;
pub use evidence::EvidenceSources;
pub use hook_server::HookServerConfig;
pub use notify::Notifier;
pub use pace::Pace;
pub use server::{Config, Daemon, DaemonLock, LockHolder, lock_holder};
pub use ui::UiFiles;
