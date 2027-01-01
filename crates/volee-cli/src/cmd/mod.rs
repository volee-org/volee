//! One module per subcommand.

pub(crate) use volee_proto::command_name as name;

pub(crate) mod agent_hooks;
pub(crate) mod agents;
pub(crate) mod anomalies;
pub(crate) mod answer;
pub(crate) mod config;
pub(crate) mod daemon;
pub(crate) mod doctor;
pub(crate) mod events;
pub(crate) mod explain;
pub(crate) mod feedback;
pub(crate) mod fresh;
pub(crate) mod hook;
pub(crate) mod instructions;
pub(crate) mod language;
pub(crate) mod launch;
pub(crate) mod lead_acts;
pub(crate) mod link;
pub(crate) mod login;
pub(crate) mod ls;
pub(crate) mod mcp;
pub(crate) mod mission;
pub(crate) mod practice;
pub(crate) mod prepare;
pub(crate) mod repos;
pub(crate) mod resume;
pub(crate) mod review;
pub(crate) mod settings;
pub(crate) mod setup;
pub(crate) mod setup_host;
pub(crate) mod sound;
pub(crate) mod tell;
pub(crate) mod theme;
pub(crate) mod tui;
pub(crate) mod tune;
pub(crate) mod work;
