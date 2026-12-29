//! `conversation.tail`: the last messages of an agent's conversation, as they were
//! written. The daemon reads them when an interface asks, keeps them nowhere and never
//! logs them: they may quote anything.

use serde::{Deserialize, Serialize};

use crate::methods::Method;

/// How many messages come back when the caller says nothing: what is shown beside a
/// request.
pub const DEFAULT_LIMIT: u32 = 5;

/// The most messages that come back.
pub const MAX_LIMIT: u32 = 200;

/// The longest text of a message, in characters.
pub const MAX_TEXT: usize = 20_000;

/// The most characters of all the messages together. The oldest go first.
pub const MAX_TOTAL: usize = 256 * 1024;

/// Parameters of [`ConversationTail`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TailParams {
    /// The Claude Code session id.
    pub session_id: String,
    /// How many messages at most, the newest ones: [`DEFAULT_LIMIT`] when absent, never
    /// more than [`MAX_LIMIT`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Only what the agent wrote, without what the person did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub agent_only: bool,
}

/// Who wrote a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Speaker {
    /// The agent.
    Agent,
    /// Whoever spoke to it as the person does.
    Person,
    /// Somebody a newer daemon tells apart.
    #[serde(other)]
    Other,
}

/// One message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    /// Who wrote it.
    pub by: Speaker,
    /// When, in milliseconds since the Unix epoch, when the conversation says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
    /// What it says, as Markdown, at most [`MAX_TEXT`] characters. The only control
    /// characters are the ends of lines and the tabs.
    pub text: String,
    /// Whether the end of the text is missing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

/// The end of a conversation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tail {
    /// The messages, the oldest first. Neither a tool call nor what the agent thought.
    pub messages: Vec<Message>,
    /// Older messages were left out, or may have been: only the end of the file is read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left_out: bool,
    /// Why there is nothing, in words, when the conversation could not be read. Without
    /// it, no message was written yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// Reads the last messages of a conversation. Only an open interface of the person is
/// answered: it gives no agent a way to read what another one says.
#[derive(Debug, Clone, Copy)]
pub struct ConversationTail;

impl Method for ConversationTail {
    const NAME: &'static str = "conversation.tail";
    type Params = TailParams;
    type Output = Tail;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortest_request_and_a_speaker_of_a_newer_daemon_are_read() {
        let params: TailParams = serde_json::from_str(r#"{"session_id": "s"}"#).unwrap();
        assert_eq!((params.limit, params.agent_only), (None, false));
        let tail: Tail =
            serde_json::from_str(r#"{"messages": [{"by": "hook", "text": "hello"}]}"#).unwrap();
        assert_eq!(tail.messages[0].by, Speaker::Other);
        assert!(!tail.left_out && !tail.messages[0].cut);
    }
}
