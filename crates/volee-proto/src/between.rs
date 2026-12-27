//! `messages.between`: what the agents wrote to one another, read when the
//! person asks for it and never part of a snapshot.

use serde::{Deserialize, Serialize};

use crate::methods::Method;

/// How many messages come back when the caller says nothing.
pub const DEFAULT_LIMIT: u32 = 200;

/// The most messages that come back.
pub const MAX_LIMIT: u32 = 1_000;

/// The longest summary of a message, in characters.
pub const MAX_SUMMARY: usize = 200;

/// The longest text of a message, in characters.
pub const MAX_TEXT: usize = 20_000;

/// Parameters of [`Between`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BetweenParams {
    /// How many messages at most, the newest ones: [`DEFAULT_LIMIT`] when
    /// absent, never more than [`MAX_LIMIT`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Only the message of this id, however old. A daemon that does not know
    /// this answers the newest ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// Who writes or receives a message.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Party {
    /// The name the list of agents shows, or what the sender wrote when no
    /// known agent answers to it.
    pub name: String,
    /// Its Claude Code session, when it is known.
    #[serde(default)]
    pub session_id: Option<String>,
}

/// What is known of the delivery of a message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Delivery {
    /// It arrived, and something proves it.
    Delivered,
    /// It did not arrive, and something proves it.
    Failed,
    /// It left; nothing says whether it arrived.
    #[default]
    #[serde(other)]
    Sent,
}

/// A message from an agent to another.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentMessage {
    /// The same at each reading.
    pub id: String,
    /// When it left, in milliseconds since the Unix epoch.
    pub at: i64,
    /// Who wrote it; for a report of volee, the agent it speaks of.
    pub from: Party,
    /// Who it is for.
    pub to: Party,
    /// The mission it belongs to, by the name shown. None outside missions.
    #[serde(default)]
    pub mission: Option<String>,
    /// The few words its writer gave it, on one line. None for a report of
    /// volee, a message without any, and a daemon that does not know this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// What it says, at most [`MAX_TEXT`] characters.
    pub text: String,
    /// Whether the end of the text is missing.
    #[serde(default)]
    pub cut: bool,
    /// Whether volee wrote and delivered it: a report to a parent (ADR 0030).
    #[serde(default)]
    pub by_volee: bool,
    /// What is known of its delivery.
    #[serde(default)]
    pub state: Delivery,
}

/// The result of [`Between`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentMessages {
    /// The messages, the oldest first.
    pub messages: Vec<AgentMessage>,
    /// Whether there are older ones that the limit left out.
    #[serde(default)]
    pub more: bool,
    /// How many days messages are kept (`history.days`); 0 for ever.
    #[serde(default)]
    pub days: u32,
}

/// The messages between agents, read from the events volee keeps.
#[derive(Debug, Clone, Copy)]
pub struct Between;

impl Method for Between {
    const NAME: &'static str = "messages.between";
    type Params = BetweenParams;
    type Output = AgentMessages;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_reads_as_agreed_and_a_newer_state_reads_as_sent() {
        let text = r#"{"messages":[{"id":"e12","at":5,"from":{"name":"api","session_id":"s"},
            "to":{"name":"coord"},"text":"Done.","by_volee":true,"state":"delivered"},
            {"id":"e13","at":6,"from":{"name":"a"},"to":{"name":"b"},"text":"?","state":"read"}],
            "more":true,"days":14}"#;
        let page: AgentMessages = serde_json::from_str(text).unwrap();
        assert!(page.more && page.messages[0].by_volee && !page.messages[0].cut);
        assert_eq!(page.messages[0].state, Delivery::Delivered);
        assert_eq!(page.messages[0].mission, None);
        assert_eq!(page.messages[0].summary, None);
        assert_eq!(page.messages[1].state, Delivery::Sent);
        let said = serde_json::to_value(&page).unwrap();
        assert_eq!(said["messages"][0]["state"], "delivered");
        assert_eq!(
            serde_json::to_string(&BetweenParams::default()).unwrap(),
            "{}"
        );
    }
}
