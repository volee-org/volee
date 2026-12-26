//! `film.read`: what the agents did during a time that is over, from what the
//! daemon already stores. Read when the person asks for the film of the birds
//! (ADR 0054), and never part of a snapshot.

use serde::{Deserialize, Serialize};

use crate::methods::Method;
use crate::ui::Place;

/// The most moments that come back: of a longer time, the newest.
pub const MAX_MOMENTS: usize = 6_000;

/// The longest words of a moment, in characters, messages apart.
pub const MAX_WORDS: usize = 200;

/// The most characters of a message: enough for a bubble that can be read.
pub const MAX_SAID: usize = 400;

/// Parameters of [`FilmRead`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilmParams {
    /// The start, in milliseconds since the Unix epoch. It ends now.
    pub since: i64,
}

/// A session the film shows, still there or not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Actor {
    /// Its Claude Code session.
    pub session_id: String,
    /// The name the views show.
    pub name: String,
    /// Lead, mission, worker or on its own.
    pub place: Place,
    /// The session above it.
    pub parent: Option<String>,
    /// Its mission.
    pub mission: Option<String>,
    /// What it was doing when the film starts; `None` when it was not there.
    pub at_first: Option<What>,
}

/// What happened to a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "kebab-case")]
pub enum What {
    /// It is there, and nothing more is known.
    Here,
    /// A turn started, or goes on.
    Working,
    /// It asked the person something.
    Waiting {
        /// The question, or the tool and what it was about to do.
        words: String,
    },
    /// Its turn ended.
    Resting,
    /// Its turn ended in an error.
    Failed,
    /// The session ended.
    Left,
    /// git said that it made a commit.
    Commit {
        /// The subject of the commit.
        words: String,
    },
    /// A subagent started.
    Launched {
        /// The subagent.
        id: String,
        /// Its kind.
        kind: String,
    },
    /// A subagent ended.
    Landed {
        /// The subagent.
        id: String,
    },
    /// It wrote to another agent.
    Message {
        /// The message, as `messages.between` names it.
        id: String,
        /// The session it is for.
        to: String,
        /// Its start, on one line, [`MAX_SAID`] characters at most; its first line from a
        /// daemon before 0.24.2.
        words: String,
    },
    /// volee merged its work.
    Merged {
        /// The line of the journal.
        words: String,
    },
    /// Its mission was closed; the session is one of the mission.
    Closed {
        /// The mission.
        mission: String,
        /// The line the person left.
        words: String,
    },
    /// Something a newer daemon knows.
    #[serde(other)]
    Unknown,
}

/// A moment of the film.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
    /// The session it happened to.
    pub session_id: String,
    /// What.
    #[serde(flatten)]
    pub what: What,
}

/// The result of [`FilmRead`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Film {
    /// Where it really starts: later than asked when there was too much.
    pub since: i64,
    /// Where it ends.
    pub until: i64,
    /// Who plays.
    pub actors: Vec<Actor>,
    /// What happened, the oldest first.
    pub moments: Vec<Moment>,
    /// How many days events are kept (`history.days`); 0 for ever.
    pub days: u32,
}

/// What happened since a moment, for the film of the birds.
#[derive(Debug, Clone, Copy)]
pub struct FilmRead;

impl Method for FilmRead {
    const NAME: &'static str = "film.read";
    type Params = FilmParams;
    type Output = Film;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_reads_as_agreed_and_a_newer_one_is_unknown() {
        let text = r#"{"at":5,"session_id":"s","what":"waiting","words":"Which?"}"#;
        let moment: Moment = serde_json::from_str(text).unwrap();
        let words = "Which?".to_owned();
        assert_eq!(moment.what, What::Waiting { words });
        assert_eq!(serde_json::to_string(&moment).unwrap(), text);
        let newer = r#"{"at":5,"session_id":"s","what":"dancing","steps":3}"#;
        let moment: Moment = serde_json::from_str(newer).unwrap();
        assert_eq!(moment.what, What::Unknown);
    }
}
