//! Reports to the parent (ADR 0030): what the agent above a worker or a
//! coordinator hears when it finishes, fails or asks, and whether it arrived.

use serde::{Deserialize, Serialize};

use crate::methods::Method;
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
    /// volee holds those that wait (ADR 0079, 5.3), and how. `None` when nothing
    /// is held: they leave as soon as they can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<Held>,
}

/// Why volee holds the reports of a parent instead of waking it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HeldWhy {
    /// They ask it nothing and its cache is cold: a wake would write its whole
    /// conversation again.
    Cold,
    /// They ask it nothing, its cache could not be read and its conversation is
    /// heavy.
    Unknown,
    /// They ask it nothing and its cache is warm: they wait for the ones that
    /// follow, and go together.
    Grouped,
}

/// Reports that volee holds for one parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// When they leave by themselves, in milliseconds since the Unix epoch.
    /// `None`: with the next turn of the parent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    pub why: HeldWhy,
}

impl Held {
    /// Why, and until when, at `now`.
    #[must_use]
    pub fn words(&self, now: i64) -> String {
        let why = match self.why {
            HeldWhy::Cold => "it asks nothing and the cache of its parent is cold",
            HeldWhy::Unknown => {
                "it asks nothing, and the cache of its heavy parent could not be read"
            }
            HeldWhy::Grouped => "it asks nothing, and goes with the ones that follow",
        };
        match self.until {
            Some(until) => {
                let minutes = ((until - now).max(0) + 59_999) / 60_000;
                format!("{why}; it leaves in {minutes} min at the latest")
            }
            None => format!("{why}; it goes with the next turn of its parent"),
        }
    }
}

/// Sends now the reports volee holds for one agent (ADR 0079, 5.3): the person
/// decides that they are worth a wake. Nothing is sent twice: they leave as any
/// report does, once.
#[derive(Debug, Clone, Copy)]
pub struct ReportsSendNow;

impl Method for ReportsSendNow {
    const NAME: &'static str = "reports.send_now";
    type Params = SendNowParams;
    type Output = SendNow;
}

/// Parameters of [`ReportsSendNow`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendNowParams {
    /// The agent the reports are for: its session id, the start of it, or its
    /// name.
    pub agent: String,
}

/// What [`ReportsSendNow`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendNow {
    /// How many reports were freed.
    pub reports: usize,
    /// One line for the person.
    pub message: String,
}

impl ReportView {
    /// One line for the panel.
    #[must_use]
    pub fn words(&self) -> String {
        if let (NoticeState::Waiting, Some(held)) = (&self.state, &self.held) {
            let how = match held.until {
                Some(_) => "it leaves with the next ones",
                None => "it goes with the next turn",
            };
            return format!("report held ({how}): {}", self.summary);
        }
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
            held: None,
        };
        assert_eq!(view.words(), "report waits: api finished");
        view.held = Some(Held {
            until: None,
            why: HeldWhy::Cold,
        });
        assert_eq!(
            view.words(),
            "report held (it goes with the next turn): api finished"
        );
        let held = Held {
            until: Some(90_000),
            why: HeldWhy::Grouped,
        };
        assert!(held.words(0).ends_with("it leaves in 2 min at the latest"));
        view.held = None;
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
