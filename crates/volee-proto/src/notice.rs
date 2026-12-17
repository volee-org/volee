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
