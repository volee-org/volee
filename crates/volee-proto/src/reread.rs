//! What volee says of the readings an act rests on (ADR 0075): every sentence is
//! written here, so that the daemon, the interface and the command line never differ.

use std::path::PathBuf;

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
    /// The folder it was asked about: that of a worker, maybe, on the work of its
    /// mission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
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

/// Why a merge the rules allow does not go: what volee read again right before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// Files nobody committed, in the worktree of this agent.
    Files {
        /// Its name.
        agent: String,
        /// How many.
        count: usize,
    },
    /// This agent works.
    Works {
        /// Its name.
        agent: String,
    },
    /// This agent waits for an answer of the person.
    Asks {
        /// Its name.
        agent: String,
    },
    /// The reading failed.
    Unread {
        /// The name of the agent the work is of.
        agent: String,
        /// What failed.
        why: String,
    },
}

/// What the kinds of [`Held::kind`] start with. None is an attempt to merge.
pub const HELD: &str = "held-";

/// What no line of volee's own shows more of.
const LONGEST: usize = 120;

impl Held {
    /// What the Journal files it under: one line for each kind and commit.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Files { .. } => "held-files",
            Self::Works { .. } => "held-work",
            Self::Asks { .. } => "held-asks",
            Self::Unread { .. } => "held-unread",
        }
    }

    /// The line of the Journal. No name of a file is in it: whoever wrote the
    /// repository chose them.
    #[must_use]
    pub fn journal(&self) -> String {
        const NOT: &str = "Not merged automatically, nothing changed";
        match self {
            Self::Files { agent, count } => {
                let it = if *count == 1 { "it" } else { "them" };
                format!(
                    "{NOT}: {} not committed in the worktree of {}. Commit, ignore or remove \
                     {it}: volee looks again.",
                    files(*count),
                    one_line(agent)
                )
            }
            Self::Works { agent } => format!(
                "{NOT}: {} is working. volee looks again when it stops.",
                one_line(agent)
            ),
            Self::Asks { agent } => format!(
                "{NOT}: {} waits for an answer. volee looks again once it has one.",
                one_line(agent)
            ),
            Self::Unread { agent, why } => format!(
                "{NOT}: the work of {} could not be read again ({}). volee tries again.",
                one_line(agent),
                one_line(why)
            ),
        }
    }

    /// What the screen of the work says first, in what was left open.
    #[must_use]
    pub fn left_open(&self) -> String {
        const NOT: &str = "Not merged automatically";
        match self {
            Self::Files { agent, count } => format!(
                "{NOT}: {} not committed in the worktree of {}.",
                files(*count),
                one_line(agent)
            ),
            Self::Works { agent } => format!("{NOT}: {} is working.", one_line(agent)),
            Self::Asks { agent } => format!("{NOT}: {} waits for an answer.", one_line(agent)),
            Self::Unread { why, .. } => format!(
                "{NOT}: this work could not be read again ({}).",
                one_line(why)
            ),
        }
    }
}

fn files(count: usize) -> String {
    match count {
        1 => "1 file is".to_owned(),
        count => format!("{count} files are"),
    }
}

/// The first line of `text`, without control characters, and cut with a mark.
fn one_line(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default();
    let mut shown: String = line
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(LONGEST + 1)
        .collect();
    if shown.chars().count() > LONGEST {
        shown = shown.chars().take(LONGEST - 1).collect();
        shown.push('…');
    }
    shown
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
            folder: None,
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
    fn every_reason_a_merge_is_held_is_read() {
        let agent = || "billing".to_owned();
        let files = |count| Held::Files {
            agent: agent(),
            count,
        };
        assert_eq!(
            files(3).journal(),
            "Not merged automatically, nothing changed: 3 files are not committed in the \
             worktree of billing. Commit, ignore or remove them: volee looks again."
        );
        assert_eq!(
            files(1).journal(),
            "Not merged automatically, nothing changed: 1 file is not committed in the \
             worktree of billing. Commit, ignore or remove it: volee looks again."
        );
        assert_eq!(
            files(3).left_open(),
            "Not merged automatically: 3 files are not committed in the worktree of billing."
        );
        let works = Held::Works { agent: agent() };
        assert_eq!(
            works.journal(),
            "Not merged automatically, nothing changed: billing is working. volee looks again \
             when it stops."
        );
        assert_eq!(
            works.left_open(),
            "Not merged automatically: billing is working."
        );
        let asks = Held::Asks { agent: agent() };
        assert_eq!(
            asks.journal(),
            "Not merged automatically, nothing changed: billing waits for an answer. volee \
             looks again once it has one."
        );
        assert_eq!(
            asks.left_open(),
            "Not merged automatically: billing waits for an answer."
        );
        let unread = Held::Unread {
            agent: agent(),
            why: "git did not finish".to_owned(),
        };
        assert_eq!(
            unread.journal(),
            "Not merged automatically, nothing changed: the work of billing could not be read \
             again (git did not finish). volee tries again."
        );
        assert_eq!(
            unread.left_open(),
            "Not merged automatically: this work could not be read again (git did not finish)."
        );
        for held in [files(3), works, asks, unread] {
            assert!(held.kind().starts_with(HELD));
        }
    }

    #[test]
    fn what_git_says_is_cut_to_one_line_without_control_characters() {
        assert_eq!(
            one_line("fatal: \u{1b}[31mno\nhint: more"),
            "fatal:  [31mno"
        );
        let long = one_line(&"é".repeat(500));
        assert_eq!(long.chars().count(), LONGEST);
        assert!(long.ends_with('…'));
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
