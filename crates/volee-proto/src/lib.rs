//! The protocol between the volee daemon and its clients.
//!
//! The daemon listens on a Unix socket readable only by the current user.
//! Clients send JSON-RPC 2.0 requests, one JSON object per line, and receive
//! responses and notifications the same way (ADR 0002). Line-delimited
//! JSON-RPC is easy to speak from any language and from `nc -U`.
//!
//! - [`rpc`]: the JSON-RPC envelopes and error codes.
//! - [`methods`]: every method, with its parameter and result types.
//! - [`paths`]: where the socket, the database and the logs live.
//! - [`client`]: an async client for the interface, the CLI and the MCP
//!   server.
//! - [`questions`]: what an agent asks the person with `ask_human`.
//! - [`change`]: a change read as a pull request: its tree, the diff of a file.
//! - [`explain`]: the explanation of a change, and what asking it costs.
//! - [`said`]: what volee itself says inside an explanation, in the person's language.
//! - [`conversation`]: the last messages of a conversation, read when asked.
//! - [`ui`]: the snapshot an interface draws, and where an agent runs.
//! - [`history`]: what is kept of a closed mission.
//! - [`plumage`]: the colour of each agent, the same everywhere.
//! - [`records`]: what volee remembers of the sessions it launched.
//! - [`settings`]: the settings of volee, listed and changed.
//! - [`waits`]: who waits for the person without a question volee holds.
//! - [`web`]: the one check of a web address an agent gives.
//! - [`work`]: what a mission has to do, and the version it prepares.
//! - [`blocking`]: a minimal synchronous client for hook commands, which must
//!   start and answer in milliseconds.

pub mod above;
pub mod act;
pub mod again;
pub mod anomaly;
pub mod between;
pub mod blocking;
pub mod change;
pub mod client;
pub mod conversation;
pub mod disk;
pub mod explain;
pub mod film;
pub mod fresh;
pub mod grow;
pub mod hand;
pub mod history;
pub mod language;
pub mod letters;
pub mod limit;
pub mod methods;
pub mod mission;
pub mod notice;
pub mod output;
pub mod paths;
pub mod plumage;
pub mod practice;
pub mod prepare;
pub mod questions;
pub mod records;
pub mod report;
pub mod reread;
pub mod roles;
pub mod rpc;
pub mod said;
pub mod settings;
pub mod share;
pub mod split;
pub mod subject;
pub mod trees;
pub mod tune;
pub mod ui;
pub mod usage;
pub mod waits;
pub mod web;
pub mod weight;
pub mod work;

pub use paths::command_name;

/// The protocol version. A client and a daemon with different versions
/// refuse to talk to each other with a clear message.
pub const PROTOCOL_VERSION: u32 = 2;
