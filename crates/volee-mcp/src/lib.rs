//! The MCP server through which an agent of any harness asks the person a
//! question (ADR 0008), or what they think while it goes on (ADR 0072).
//!
//! `volee mcp --join <name>` serves it over stdio. The tools are
//! harness-neutral:
//!
//! | Tool | Purpose |
//! | --- | --- |
//! | `ask_human` | Ask the person a question with the answers to choose from. |
//! | `ask_feedback` | Ask what the person thinks of something, and go on. |
//! | `withdraw_feedback` | Take that back. |
//! | `read_answers` | Read the answers not read yet. |

mod server;

pub use server::VoleeMcp;

/// The argument types of the tools, for callers that invoke tools directly.
pub mod tools {
    pub use crate::server::{AskArgs, FeedbackArgs, WithdrawArgs};
}
