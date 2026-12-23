//! Reports to the parent (ADR 0030): what the agent above a worker or a
//! coordinator hears when it finishes, fails or asks, and whether it arrived.

use serde::{Deserialize, Serialize};

use crate::notice::NoticeState;

/// The newest reports made for one parent, as the interface shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportView {
    /// Where the newest one is.
    pub state: NoticeState,
    /// One line: who, and what happened.
    pub summary: String,
    /// When the newest one was made, in milliseconds since the Unix epoch.
    pub created_at: i64,
    /// How it arrived: `hook PreToolUse`, `socket` or `resume`.
    #[serde(default)]
    pub via: Option<String>,
    /// Why it has not arrived yet, or never will.
    #[serde(default)]
    pub why: Option<String>,
    /// How many reports wait for this parent now.
    #[serde(default)]
    pub waiting: usize,
}

impl ReportView {
    /// One line for the panel.
    #[must_use]
    pub fn words(&self) -> String {
        match (&self.state, &self.via, &self.why) {
            (NoticeState::Waiting, _, Some(why)) => {
                format!("report waits ({}): {why}", self.summary)
            }
            (NoticeState::Waiting, _, None) => format!("report waits: {}", self.summary),
            (NoticeState::Delivered, Some(via), _) => {
                format!("report delivered ({via}): {}", self.summary)
            }
            (NoticeState::Delivered, None, _) => format!("report delivered: {}", self.summary),
            (NoticeState::NotDelivered, _, Some(why)) => {
                format!("report NOT delivered ({why}): {}", self.summary)
            }
            (NoticeState::NotDelivered, _, None) => {
                format!("report NOT delivered: {}", self.summary)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_says_where_the_report_is() {
        let mut view = ReportView {
            state: NoticeState::Waiting,
            summary: "api finished".to_owned(),
            created_at: 1,
            via: None,
            why: None,
            waiting: 1,
        };
        assert_eq!(view.words(), "report waits: api finished");
        view.state = NoticeState::Delivered;
        view.via = Some("socket".to_owned());
        assert_eq!(view.words(), "report delivered (socket): api finished");
        view.state = NoticeState::NotDelivered;
        view.why = Some("its session is gone".to_owned());
        assert!(
            view.words()
                .starts_with("report NOT delivered (its session is gone)")
        );
    }
}
