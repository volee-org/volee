//! One module per subcommand.

pub(crate) use volee_proto::command_name as name;

pub(crate) mod agent;
pub(crate) mod agents;
pub(crate) mod config;
pub(crate) mod daemon;
pub(crate) mod doctor;
pub(crate) mod events;
pub(crate) mod hook;
pub(crate) mod launch;

pub(crate) mod login;
pub(crate) mod ls;
pub(crate) mod mcp;
pub(crate) mod mission;
pub(crate) mod msg;
pub(crate) mod repos;
pub(crate) mod setup;
pub(crate) mod setup_host;
pub(crate) mod summary;
pub(crate) mod theme;
pub(crate) mod tidy;
pub(crate) mod tui;
pub(crate) mod ui;
