//! Messages written in volee for an agent (ADR 0051): sent without opening
//! its conversation, never typed into a terminal, and followed until a fact
//! proves that the agent has it, or that it does not.

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::Method;

/// The longest message, in characters.
pub const MAX_LETTER: usize = 20_000;

/// Where a message is. Only a fact makes it `arrived`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LetterState {
    /// volee holds it: nothing reached the session yet.
    Waiting,
    /// The agent has it: a hook or its transcript shows it.
    Arrived,
    /// The agent does not have it.
    NotArrived,
    /// It was handed to the session; nothing proves yet that the agent has it.
    #[default]
    #[serde(other)]
    Sent,
}

/// A message, as the interface and the command show it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Letter {
    /// Its number.
    pub id: i64,
    /// The session it is for.
    pub session_id: String,
    /// The name that session had.
    pub to: String,
    /// The agent that wrote it, by name. None: the person.
    #[serde(default)]
    pub from: Option<String>,
    /// The words.
    pub text: String,
    /// Where it is.
    pub state: LetterState,
    /// When it was written, in milliseconds since the Unix epoch.
    pub created_at: i64,
    /// When it arrived, or was known not to.
    #[serde(default)]
    pub settled_at: Option<i64>,
    /// How it went, or what proves that it arrived.
    #[serde(default)]
    pub via: Option<String>,
    /// Why it waits, or did not arrive.
    #[serde(default)]
    pub why: Option<String>,
}

impl Letter {
    /// Where it is, in words: `arrived (its prompt hook)`.
    #[must_use]
    pub fn words(&self) -> String {
        let (state, more) = match self.state {
            LetterState::Waiting => ("waits", self.why.as_deref()),
            LetterState::Sent => (
                "handed over, no proof yet that it arrived",
                self.why.as_deref(),
            ),
            LetterState::Arrived => {
                return self
                    .via
                    .as_deref()
                    .map_or_else(|| "arrived".to_owned(), |via| format!("arrived ({via})"));
            }
            LetterState::NotArrived => ("NOT arrived", self.why.as_deref()),
        };
        more.map_or_else(|| state.to_owned(), |why| format!("{state}: {why}"))
    }

    /// Whether nothing more is expected of it.
    #[must_use]
    pub fn settled(&self) -> bool {
        matches!(self.state, LetterState::Arrived | LetterState::NotArrived)
    }
}

/// Writes to an agent or to a mission. The daemon says who writes: from a
/// process under an agent, the message is that agent's, never the person's.
#[derive(Debug, Clone, Copy)]
pub struct LettersSend;

impl Method for LettersSend {
    const NAME: &'static str = "letters.send";
    type Params = SendLetter;
    type Output = LetterSent;
}

/// Parameters of [`LettersSend`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendLetter {
    /// Who it is for: a name, a session id or its start, a mission's name or
    /// `mission:<name>` (its coordinator).
    pub to: String,
    /// The words.
    pub text: String,
    /// What the client calls this message: asked again with the same key, it
    /// is still one message.
    pub key: String,
    /// The Claude Code session the client runs in, when it says one.
    #[serde(default)]
    pub by: Option<String>,
}

/// The result of [`LettersSend`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LetterSent {
    /// The message volee now holds. None: it was refused, and nothing is kept.
    pub letter: Option<Letter>,
    /// Why it was refused.
    #[serde(default)]
    pub refused: Option<String>,
}

/// The messages written, the newest first.
#[derive(Debug, Clone, Copy)]
pub struct LettersList;

impl Method for LettersList {
    const NAME: &'static str = "letters.list";
    type Params = ListLetters;
    type Output = Vec<Letter>;
}

/// Parameters of [`LettersList`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListLetters {
    /// Only this message.
    pub id: Option<i64>,
    /// Only those for this session.
    pub session_id: Option<String>,
    /// At most this many; 50 when absent.
    pub limit: Option<u32>,
}

/// Takes back a message volee still holds.
#[derive(Debug, Clone, Copy)]
pub struct LettersTakeBack;

impl Method for LettersTakeBack {
    const NAME: &'static str = "letters.take_back";
    type Params = LetterRef;
    type Output = Acted;
}

/// Parameters of [`LettersTakeBack`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LetterRef {
    /// The message's number.
    pub id: i64,
    /// The Claude Code session the client runs in, when it says one.
    #[serde(default)]
    pub by: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_says_what_is_known_and_no_more() {
        let mut letter = Letter {
            state: LetterState::Waiting,
            why: Some("it asks you something".to_owned()),
            ..Letter::default()
        };
        assert_eq!(letter.words(), "waits: it asks you something");
        letter.state = LetterState::Sent;
        letter.why = None;
        assert_eq!(letter.words(), "handed over, no proof yet that it arrived");
        assert!(!letter.settled());
        letter.state = LetterState::Arrived;
        letter.via = Some("its prompt hook".to_owned());
        assert_eq!(letter.words(), "arrived (its prompt hook)");
        letter.state = LetterState::NotArrived;
        letter.why = Some("its session ended".to_owned());
        assert_eq!(letter.words(), "NOT arrived: its session ended");
    }

    #[test]
    fn a_state_of_a_newer_volee_is_read_as_not_proven() {
        let state: LetterState = serde_json::from_str("\"read\"").unwrap();
        assert_eq!(state, LetterState::Sent);
    }
}
