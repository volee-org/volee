//! A lead that has grown heavy and its fresh conversation (ADR 0080): what the
//! line of the lead says, and the three things that are asked of the daemon.

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::Method;
use crate::weight::tokens;

/// What every method here starts with.
pub const PREFIX: &str = "fresh.";

/// **The one line a quality trial changes.** Nobody proved yet that a fresh lead
/// works as well as the one it replaces: until a trial has, a lead is replaced
/// only on the person's yes, and "volee looks after it" stays an advice.
pub const ONLY_ON_A_YES: bool = true;

/// Why, in the one sentence a settings window says beside the practice
/// `heavy_session` while [`ONLY_ON_A_YES`] holds.
pub const WHY_ONLY_ON_A_YES: &str = "volee asks before it gives a lead a fresh conversation, even when it looks after the \
     rest: nobody has proven yet that a fresh lead works as well as the one it replaces";

/// Where a lead stands with a fresh conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum State {
    /// It is heavy and every condition holds: one yes gives it a fresh one.
    Ready {
        /// The size of its conversation.
        tokens: u64,
        /// Its cache is cold: nothing warm is left behind.
        #[serde(default)]
        cold: bool,
        /// Its notes are older than the person's last word: on the yes volee
        /// asks it for them first, which is one more turn of that size.
        #[serde(default)]
        note: bool,
    },
    /// It is heavy, and is not replaced.
    Refused {
        /// The sentence.
        why: String,
    },
    /// The person said yes: it is being done, or waits for its moment.
    Making,
    /// It goes on in a fresh conversation.
    Fresh {
        /// The session of its earlier conversation, stopped and readable.
        earlier: String,
        /// The size of that conversation: what going back reads again.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tokens: Option<u64>,
        /// Whether it read its handover.
        #[serde(default)]
        read: bool,
        /// Claude Code no longer keeps the earlier conversation: no way back.
        #[serde(default)]
        gone: bool,
    },
    /// It was asked, and not done.
    Failed {
        /// Why.
        why: String,
    },
}

/// The state of a lead, and since when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fresh {
    #[serde(flatten)]
    pub state: State,
    /// In milliseconds since the Unix epoch.
    pub since: i64,
}

impl Fresh {
    /// The one quiet line, for the lead called `name`.
    #[must_use]
    pub fn line(&self, name: &str) -> String {
        match &self.state {
            State::Ready {
                tokens: size,
                cold,
                note,
            } => {
                let cache = if *cold { ", its cache is cold" } else { "" };
                let first = if *note {
                    ", after one turn that writes its notes"
                } else {
                    ""
                };
                format!(
                    "{name} is heavy ({}{cache}): a fresh conversation is ready, on your yes{first}",
                    tokens(*size)
                )
            }
            State::Refused { why } | State::Failed { why } => format!("{name}: {why}"),
            State::Making => format!("{name} is getting a fresh conversation"),
            State::Fresh { read, gone, .. } => {
                let unread = if *read {
                    ""
                } else {
                    ", and has not read its handover yet"
                };
                let back = if *gone {
                    ": Claude Code no longer keeps the earlier one"
                } else {
                    ""
                };
                format!(
                    "{name} goes on in a fresh conversation (its earlier one was heavy){unread}{back}"
                )
            }
        }
    }

    /// Whether one key gives it a fresh conversation now.
    #[must_use]
    pub fn can_be_replaced(&self) -> bool {
        matches!(self.state, State::Ready { .. })
    }

    /// Whether one key goes back to its earlier conversation, and what that
    /// costs, in words to read before the yes.
    #[must_use]
    pub fn way_back(&self) -> Option<String> {
        let State::Fresh {
            tokens: size,
            gone: false,
            ..
        } = &self.state
        else {
            return None;
        };
        Some(match size {
            Some(size) => format!(
                "its earlier conversation is {}, read again in full at its next turn",
                tokens(*size)
            ),
            None => "its earlier conversation is read again in full at its next turn".to_owned(),
        })
    }
}

/// A lead, by its session, and who asks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadParams {
    /// The session of the lead.
    pub session_id: String,
    /// The session of the agent that asks, as it says; absent for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// The person's yes: the lead gets a fresh conversation, when every condition
/// holds. Only the person asks it.
#[derive(Debug, Clone, Copy)]
pub struct FreshReplace;

impl Method for FreshReplace {
    const NAME: &'static str = "fresh.replace";
    type Params = LeadParams;
    type Output = Acted;
}

/// The key back: the lead goes on in its earlier conversation again.
#[derive(Debug, Clone, Copy)]
pub struct FreshBack;

impl Method for FreshBack {
    const NAME: &'static str = "fresh.back";
    type Params = LeadParams;
    type Output = Acted;
}

/// What a lead keeps in its notes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteParams {
    /// Its words. They are written in its notes and nowhere else.
    pub words: String,
    /// The session of the lead, as it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// A lead adds to its own notes. Only a lead asks it, for itself.
#[derive(Debug, Clone, Copy)]
pub struct FreshNote;

impl Method for FreshNote {
    const NAME: &'static str = "fresh.note";
    type Params = NoteParams;
    type Output = Acted;
}

/// The next action of a worker whose conversation is heavy, that an open interface
/// starts with a fresh agent (ADR 0094, point 3): the daemon starts none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Next {
    /// The mission.
    pub mission: String,
    /// The number of the action.
    pub action: u32,
    /// Since when it waits for that: the same action offered again is another one.
    pub since: i64,
}

/// An interface takes that launch: the daemon judges again that nothing would be
/// lost, and answers with the agent to launch. For one interface, and the person's.
#[derive(Debug, Clone, Copy)]
pub struct FreshNext;

impl Method for FreshNext {
    const NAME: &'static str = "fresh.next";
    type Params = Next;
    type Output = crate::work::Answer;
}

/// Parameters of [`FreshNextBack`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextBackParams {
    /// The mission.
    pub mission: String,
    /// The number of the action.
    pub action: u32,
    /// Why no fresh agent does it, for the Journal.
    pub why: String,
    /// The agent this client runs in, when one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// The fresh agent did not start: the action goes to the agent that is there, and
/// volee does not try a fresh one for it again.
#[derive(Debug, Clone, Copy)]
pub struct FreshNextBack;

impl Method for FreshNextBack {
    const NAME: &'static str = "fresh.next_back";
    type Params = NextBackParams;
    type Output = crate::work::Answer;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(state: State) -> Fresh {
        Fresh { state, since: 0 }
    }

    #[test]
    fn one_quiet_line_says_it() {
        let went = fresh(State::Fresh {
            earlier: "old".to_owned(),
            tokens: Some(260_000),
            read: true,
            gone: false,
        });
        assert_eq!(
            went.line("chief"),
            "chief goes on in a fresh conversation (its earlier one was heavy)"
        );
        assert_eq!(
            went.way_back().as_deref(),
            Some("its earlier conversation is 260k, read again in full at its next turn")
        );
        let unread = fresh(State::Fresh {
            earlier: "o".to_owned(),
            tokens: None,
            read: false,
            gone: true,
        });
        assert_eq!(
            unread.line("chief"),
            "chief goes on in a fresh conversation (its earlier one was heavy), and has not read \
             its handover yet: Claude Code no longer keeps the earlier one"
        );
        assert_eq!(unread.way_back(), None);
        let ready = fresh(State::Ready {
            tokens: 300_000,
            cold: true,
            note: false,
        });
        let noted = fresh(State::Ready {
            tokens: 300_000,
            cold: false,
            note: true,
        });
        assert_eq!(
            noted.line("chief"),
            "chief is heavy (300k): a fresh conversation is ready, on your yes, after one turn \
             that writes its notes"
        );
        assert_eq!(
            ready.line("chief"),
            "chief is heavy (300k, its cache is cold): a fresh conversation is ready, on your yes"
        );
        assert!(ready.can_be_replaced() && ready.way_back().is_none());
    }

    #[test]
    fn the_state_is_one_word_on_the_wire() {
        let text = serde_json::to_string(&fresh(State::Making)).unwrap();
        assert_eq!(text, r#"{"state":"making","since":0}"#);
        let back: Fresh =
            serde_json::from_str(r#"{"state":"ready","tokens":5,"since":2}"#).unwrap();
        assert_eq!(
            back,
            Fresh {
                state: State::Ready {
                    tokens: 5,
                    cold: false,
                    note: false,
                },
                since: 2
            }
        );
    }
}
