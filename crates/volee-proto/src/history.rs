//! What is kept of a closed mission, for the page History of an interface: one
//! line per mission, and its whole result when the person opens it.
//!
//! It is written once, when the mission is closed, from what the daemon knew
//! then. A mission closed by an earlier volee has none of it: its name, its day
//! and its line are all that is known.

use serde::{Deserialize, Serialize};

use crate::methods::Method;

/// All that is kept of one closed mission: what an interface reads when the
/// person opens its line. The snapshot has only [`Closed::line`] of each.
#[derive(Debug, Clone, Copy)]
pub struct MissionPast;

impl Method for MissionPast {
    const NAME: &'static str = "missions.past";
    type Params = PastParams;
    type Output = Closed;
}

/// Parameters of [`MissionPast`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastParams {
    /// The name it was opened with.
    pub name: String,
    /// When it was closed: two missions may have had one name.
    pub closed_at: i64,
}

/// What a mission was when it was closed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    /// The names of the repositories it worked in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repos: Vec<String>,
    /// The version it prepared, without the `v`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Where its work can be read: a release, a pull request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// The agents that worked for it, by name, its coordinator first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by: Vec<String>,
    /// The agent that closed it; `None` for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_by: Option<String>,
    /// What whoever closed it said was done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// Its actions, in order, with what came of each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<Done>,
    /// The agents it left with work nothing proved to be in its base, by name:
    /// they are in Worktrees until the person decides.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<String>,
}

/// Where a part of the work of a mission can be read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// What it is, in a few letters: `v0.31.0`, `#234`.
    pub label: String,
    /// Its address, when the remote of the repository gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// One action of a closed mission.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Done {
    /// What was wanted, in one line.
    pub goal: String,
    /// What came of it, in the words of who said it is done. `None`: nobody
    /// said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// Who said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

impl Closed {
    /// The release or the first pull request, for one line: `v0.31.0`, `#234`.
    /// Else the version it prepared, which never went out.
    #[must_use]
    pub fn mark(&self) -> Option<&str> {
        let link = self.links.first().map(|link| link.label.as_str());
        link.or(self.version.as_deref())
    }

    /// What one line of History needs, without what only the opened mission
    /// shows: the snapshot carries fifty of them at each change.
    #[must_use]
    pub fn line(&self) -> Self {
        Self {
            report: None,
            actions: Vec::new(),
            ..self.clone()
        }
    }

    /// The first address there is, to copy.
    #[must_use]
    pub fn address(&self) -> Option<&str> {
        self.links.iter().find_map(|link| link.url.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_one_is_sent_as_nothing_and_read_from_nothing() {
        let none = Closed::default();
        assert_eq!(serde_json::to_string(&none).unwrap(), "{}");
        assert_eq!(serde_json::from_str::<Closed>("{}").unwrap(), none);
    }

    #[test]
    fn the_line_has_the_first_link_and_the_first_address() {
        let link = |label: &str, url: Option<&str>| Link {
            label: label.to_owned(),
            url: url.map(str::to_owned),
        };
        let closed = Closed {
            links: vec![
                link("v1.2.0", None),
                link("#7", Some("https://e.org/pull/7")),
            ],
            ..Closed::default()
        };
        assert_eq!(closed.mark(), Some("v1.2.0"));
        assert_eq!(closed.address(), Some("https://e.org/pull/7"));
        let prepared = Closed {
            version: Some("1.3.0".to_owned()),
            ..Closed::default()
        };
        assert_eq!(prepared.mark(), Some("1.3.0"));
    }

    #[test]
    fn a_line_leaves_out_what_only_the_opened_mission_shows() {
        let closed = Closed {
            repos: vec!["shop".to_owned()],
            report: Some("All of it.".to_owned()),
            actions: vec![Done::default()],
            ..Closed::default()
        };
        let line = closed.line();
        assert_eq!((line.report, line.actions.len()), (None, 0));
        assert_eq!(line.repos, closed.repos);
    }
}
