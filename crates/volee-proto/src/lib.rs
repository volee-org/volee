//! The protocol between the volee daemon and its clients.
//!
//! The daemon listens on a Unix socket readable only by the current user.
//! Clients send JSON-RPC 2.0 requests, one JSON object per line, and receive
//! responses and notifications the same way (ADR 0003). Line-delimited
//! JSON-RPC is easy to speak from any language and from `nc -U`.
//!
//! - [`rpc`]: the JSON-RPC envelopes and error codes.
//! - [`methods`]: every method, with its parameter and result types.
//! - [`paths`]: where the socket, the database and the logs live.
//! - [`client`]: an async client for the interface, the CLI and the MCP
//!   server.
//! - [`replica`]: the daemon's events as a gap-free feed, and a registry
//!   kept up to date from it.
//! - [`ui`]: the snapshot an interface draws, and where an agent runs.
//! - [`records`]: what volee remembers of the sessions it launched.
//! - [`blocking`]: a minimal synchronous client for hook commands, which must
//!   start and answer in milliseconds.

pub mod act;
pub mod blocking;
pub mod client;
pub mod methods;
pub mod paths;
pub mod records;
pub mod replica;
pub mod rpc;
pub mod ui;

pub use paths::command_name;

/// The protocol version. A client and a daemon with different versions
/// refuse to talk to each other with a clear message.
pub const PROTOCOL_VERSION: u32 = 1;
