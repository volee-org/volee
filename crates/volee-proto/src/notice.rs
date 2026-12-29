//! The notice of a role: what a session is told, once, when the person gives
//! it one. It waits for the session's next turn and rides on the answer to
//! its next hook (`additionalContext`); volee never types it and never wakes a
//! session to deliver it (ADR 0025).

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::Method;

/// Where a notice is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoticeState {
    /// It waits for the session's next turn.
    Waiting,
    /// A hook answer carried it.
    Delivered,
    /// It waited more than 24 hours, or the session cannot take it.
    NotDelivered,
}

/// A notice as the interface shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeView {
    /// Where it is.
    pub state: NoticeState,
    /// The words the session gets, signed `from volee`.
    pub text: String,
    /// When it was made.
    pub created_at: i64,
    /// The hook that carried it, once delivered.
    #[serde(default)]
    pub hook: Option<String>,
}

impl NoticeView {
    /// One line for the row and the panel.
    #[must_use]
    pub fn words(&self) -> String {
        match (&self.state, &self.hook) {
            (NoticeState::Waiting, _) => {
                "role not told yet: it goes with the session's next turn".to_owned()
            }
            (NoticeState::Delivered, Some(hook)) => format!("role told (hook {hook})"),
            (NoticeState::Delivered, None) => "role told".to_owned(),
            (NoticeState::NotDelivered, _) => "role not delivered".to_owned(),
        }
    }
}

/// Tells the session its role now: the person triggers its turn.
#[derive(Debug, Clone, Copy)]
pub struct RolesTell;

impl Method for RolesTell {
    const NAME: &'static str = "roles.tell";
    type Params = TellParams;
    type Output = Acted;
}

/// Parameters of [`RolesTell`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TellParams {
    /// The session id.
    pub session_id: String,
}

/// The most characters of the text of a role that a notice carries (ADR 0078):
/// the added context of a hook is not a brief.
pub const ROLE_TOLD_MAX: usize = 8_000;

/// The line that opens the text of a role in a notice: it is there once.
pub const ROLE_TEXT: &str = "YOUR ROLE, IN FULL (said once)";

/// Adds the text of its role to the notice that waits for a session the person
/// named (ADR 0078): once per naming, at its next hook, never as a message.
#[derive(Debug, Clone, Copy)]
pub struct RolesInstruct;

impl Method for RolesInstruct {
    const NAME: &'static str = "roles.instruct";
    type Params = InstructParams;
    type Output = Acted;
}

/// Parameters of [`RolesInstruct`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructParams {
    /// The session id.
    pub session_id: String,
    /// The text of its role, at most [`ROLE_TOLD_MAX`] characters.
    pub text: String,
}
