//! `launched.output` and `launched.tails`: what a command an agent launched writes
//! (ADR 0074). The daemon reads it when an interface asks, keeps it nowhere and never
//! logs it: it may hold a secret.
//!
//! The client names what it asks for by the session of the agent and the id volee
//! already lists it under, never by a path.

use serde::{Deserialize, Serialize};

use crate::methods::Method;

/// The most bytes read when a window opens: the end of the file.
pub const FIRST_BYTES: u64 = 256 * 1024;

/// The most commands of one [`LaunchedTails`].
pub const MAX_TAILS: usize = 24;

/// The most lines of each of them.
pub const MAX_TAIL_LINES: usize = 3;

/// The bytes read at the end of each file for [`LaunchedTails`].
pub const TAIL_BYTES: u64 = 4 * 1024;

/// Where a reading stopped. The daemon keeps nothing: the client gives it back as it
/// got it, to be told what is new.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// How many bytes of the file are done with.
    pub at: u64,
    /// Which file that was: another one is read again from its end.
    pub file: String,
    /// It stopped inside a line too long to be given whole.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_line: bool,
}

/// Parameters of [`LaunchedOutput`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputParams {
    /// The Claude Code session of the agent that launched it.
    pub session: String,
    /// The id of what it launched, as the snapshot lists it.
    pub id: String,
    /// Where the last answer stopped. Absent the first time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Place>,
}

/// One line of an output, without any control character.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// What it says.
    pub text: String,
    /// It was longer than what is kept of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}

/// Why there is no output to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoOutput {
    /// volee does not list it, or no longer.
    Unlisted,
    /// A subagent writes no output: it has a task.
    Subagent,
    /// A monitor writes to the agent only: its last line is all there is.
    Monitor,
    /// It was told to write nowhere.
    ThrownAway,
    /// It writes to another program, not to a file.
    Pipe,
    /// It writes to a file that was removed since.
    Removed,
    /// It writes to something that is not a file, such as a terminal.
    NotAFile,
    /// What is at this path is not a plain file of the user volee runs as, or the path
    /// is not one Claude Code gave for it.
    Refused,
    /// The file is no longer there: Claude Code removes that of a command the agent
    /// waited for when it ends.
    Gone,
    /// Nothing said where it writes: the event that started it gave no path.
    NoPath,
    /// The system did not say what this process writes to, or the process is gone.
    Unknown,
    /// The file could not be read.
    Unreadable,
    /// A reason a newer daemon tells apart.
    #[serde(other)]
    Other,
}

/// What is known of the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reading {
    /// It was read: the lines are what it wrote.
    #[default]
    Text,
    /// It was read and is not text: no line is given.
    NotText,
}

/// What one [`LaunchedOutput`] answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Output {
    /// The whole command, when it is a command, a monitor or a program. It may hold a
    /// secret: it is shown to the person in this window only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Why nothing could be read. Then the rest says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub none: Option<NoOutput>,
    /// Whether the process that writes was seen running, when a process is what volee
    /// knows it by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs: Option<bool>,
    /// What the file is.
    #[serde(default)]
    pub reading: Reading,
    /// The file is not the one of `from`, or got shorter: it was read again from its
    /// end, and what the client had is of another time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// The lines that are finished since `from`, the oldest first.
    #[serde(default)]
    pub lines: Vec<Line>,
    /// The line that is not finished, as it is now. It takes the place of the one of
    /// the answer before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Line>,
    /// How many bytes of the start of the file were left out, when it was read from
    /// its end.
    #[serde(default)]
    pub left_out: u64,
    /// When the file was last written, in milliseconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote_at: Option<i64>,
    /// There is more to read at once: ask again without waiting.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
    /// Where this reading stopped: the `from` of the next request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<Place>,
    /// The code Claude Code said the command ended with, in a line it adds after what
    /// the command wrote: that line is not among `lines`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exited: Option<i32>,
    /// The text is what Claude Code gave the agent when the command ended, read from
    /// the event volee stored: the file itself is gone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
}

/// Reads what a command writes, from where the last answer stopped. Only an open
/// interface of the person is answered.
#[derive(Debug, Clone, Copy)]
pub struct LaunchedOutput;

impl Method for LaunchedOutput {
    const NAME: &'static str = "launched.output";
    type Params = OutputParams;
    type Output = Output;
}

/// One command of a [`LaunchedTails`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Which {
    /// The Claude Code session of the agent that launched it.
    pub session: String,
    /// The id of what it launched.
    pub id: String,
}

/// Parameters of [`LaunchedTails`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TailsParams {
    /// The commands, [`MAX_TAILS`] at most: the others are not answered.
    pub items: Vec<Which>,
    /// How many lines of each, [`MAX_TAIL_LINES`] at most.
    pub lines: usize,
}

/// The last lines of one command.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TailOf {
    /// The session, as asked.
    pub session: String,
    /// The id, as asked.
    pub id: String,
    /// Its last lines that say something, the oldest first.
    #[serde(default)]
    pub lines: Vec<Line>,
    /// When it last wrote, in milliseconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote_at: Option<i64>,
    /// Why there is no line, when nothing could be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub none: Option<NoOutput>,
}

/// What one [`LaunchedTails`] answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tails {
    /// One per command asked, in the same order.
    pub items: Vec<TailOf>,
}

/// Reads the last lines of several commands at once, for the cards of the zoom. Only
/// an open interface of the person is answered.
#[derive(Debug, Clone, Copy)]
pub struct LaunchedTails;

impl Method for LaunchedTails {
    const NAME: &'static str = "launched.tails";
    type Params = TailsParams;
    type Output = Tails;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shortest_request_and_a_reason_of_a_newer_daemon_are_read() {
        let params: OutputParams = serde_json::from_str(r#"{"session": "s", "id": "b1"}"#).unwrap();
        assert_eq!(params.from, None);
        let output: Output = serde_json::from_str(r#"{"none": "a-new-reason"}"#).unwrap();
        assert_eq!(output.none, Some(NoOutput::Other));
        assert_eq!(output.reading, Reading::Text);
    }

    #[test]
    fn a_place_comes_back_as_it_was_given() {
        let place = Place {
            at: 12,
            file: "1:2".to_owned(),
            in_line: true,
        };
        let wire = serde_json::to_string(&place).unwrap();
        assert_eq!(serde_json::from_str::<Place>(&wire).unwrap(), place);
    }
}
