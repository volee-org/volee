//! What volee says of the readings an act rests on (ADR 0075): every sentence is
//! written here, so that the daemon, the interface and the command line never differ.

use serde::{Deserialize, Serialize};

/// git does not say what the work of an agent is now. What is shown of it is of
/// before: no act of volee rests on it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitSilence {
    /// The name of the repository.
    pub repo: String,
    /// When git was asked what it did not say, in milliseconds since the Unix epoch.
    pub since: i64,
    /// git did answer, and it was an error.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fails: bool,
    /// Whether the last numbers it gave are shown. Otherwise it was never read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub known: bool,
}

impl GitSilence {
    /// For whoever has a line to say it in; `clock` is [`Self::since`] as the person
    /// reads the time: `git has not answered in shop since 14:32`.
    #[must_use]
    pub fn sentence(&self, clock: &str) -> String {
        let what = if self.fails {
            "git has failed"
        } else {
            "git has not answered"
        };
        let never = if self.known {
            ""
        } else {
            ": its work was never read"
        };
        format!("{what} in {} since {clock}{never}", self.repo)
    }

    /// For a narrow place.
    #[must_use]
    pub fn short(&self) -> &'static str {
        match (self.fails, self.known) {
            (true, _) => "git fails",
            (false, true) => "git silent",
            (false, false) => "never read",
        }
    }

    /// One for each repository of `all`, the one that has lasted longest first: what
    /// the top of the screen says.
    #[must_use]
    pub fn by_repository<'a>(all: impl IntoIterator<Item = &'a Self>) -> Vec<&'a Self> {
        let mut found: Vec<&Self> = Vec::new();
        for one in all {
            match found.iter_mut().find(|known| known.repo == one.repo) {
                Some(known) if one.since < known.since => *known = one,
                Some(_) => {}
                None => found.push(one),
            }
        }
        found.sort_by_key(|one| one.since);
        found
    }
}

/// What the screen of a work and a report say of it while git is silent there.
pub const NOT_READ: &str = "git could not read its work: what it changed is not known";

#[cfg(test)]
mod tests {
    use super::*;

    fn silent(repo: &str, since: i64) -> GitSilence {
        GitSilence {
            repo: repo.to_owned(),
            since,
            fails: false,
            known: true,
        }
    }

    #[test]
    fn every_sentence_is_read() {
        let one = silent("shop", 1);
        let said = "git has not answered in shop since 14:32";
        assert_eq!((&*one.sentence("14:32"), one.short()), (said, "git silent"));
        let never = GitSilence {
            known: false,
            ..one.clone()
        };
        assert_eq!(
            never.sentence("14:32"),
            format!("{said}: its work was never read")
        );
        assert_eq!(never.short(), "never read");
        let fails = GitSilence { fails: true, ..one };
        let said = "git has failed in shop since 14:32";
        assert_eq!(
            (&*fails.sentence("14:32"), fails.short()),
            (said, "git fails")
        );
    }

    #[test]
    fn a_repository_is_named_once_and_the_longest_silence_first() {
        let all = [silent("shop", 5), silent("docs", 3), silent("shop", 2)];
        let found = GitSilence::by_repository(&all);
        let found: Vec<_> = found.iter().map(|one| (&*one.repo, one.since)).collect();
        assert_eq!(found, [("shop", 2), ("docs", 3)]);
    }

    /// An older daemon says nothing of it, and an older interface reads the rest.
    #[test]
    fn an_agent_without_it_is_read_as_before() {
        let agent = crate::ui::UiAgent::default();
        let sent = serde_json::to_value(&agent).unwrap();
        assert!(sent.get("git_silence").is_none());
        let read: crate::ui::UiAgent = serde_json::from_value(sent).unwrap();
        assert_eq!(read, agent);
    }
}
