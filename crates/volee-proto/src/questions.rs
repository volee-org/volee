//! What an agent asks the person, and their answer: a question with `ask_human`,
//! which it cannot go on without, or an opinion with `ask_feedback`, while it goes
//! on (ADR 0072).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::act::Acted;
use crate::methods::{Empty, Method};

/// Who asks: the same name, harness and directory is the same agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asker {
    /// The name the agent joined with.
    pub name: String,
    /// The harness it runs in, such as `codex`.
    pub harness: String,
    /// The directory it works in.
    pub cwd: PathBuf,
}

/// Parameters of [`Ask`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskParams {
    /// Who asks.
    pub asker: Asker,
    /// The question.
    pub question: String,
    /// The answers it offers: from [`MIN_OPTIONS`] to [`MAX_OPTIONS`].
    pub options: Vec<String>,
}

/// The fewest answers a question offers.
pub const MIN_OPTIONS: usize = 2;

/// The most answers a question offers.
pub const MAX_OPTIONS: usize = 6;

/// The result of [`Ask`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// The question's number.
    pub id: i64,
}

/// Shows a question to the person among their decisions.
#[derive(Debug, Clone, Copy)]
pub struct Ask;

impl Method for Ask {
    const NAME: &'static str = "questions.ask";
    type Params = AskParams;
    type Output = Asked;
}

/// One answer the person gave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answered {
    /// The question's number.
    pub id: i64,
    /// The question.
    pub question: String,
    /// The person's answer.
    pub answer: String,
    /// What the agent showed with it, when it asked for an opinion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// The subject the agent gave to it, when it asked for an opinion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// How to take it: [`NOT_A_PERMISSION`] for an opinion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The answers the asker has not read yet; reading marks them read.
#[derive(Debug, Clone, Copy)]
pub struct Answers;

impl Method for Answers {
    const NAME: &'static str = "questions.answers";
    type Params = Asker;
    type Output = Vec<Answered>;
}

// ---- an opinion --------------------------------------------------------------

/// What every method of this part starts with.
pub const FEEDBACK: &str = "feedback.";

/// The longest text of an opinion asked for, in characters.
pub const MAX_FEEDBACK: usize = 400;

/// The longest subject, in characters.
pub const MAX_ABOUT: usize = 60;

/// The longest address shown, in bytes: what a browser is given at most (ADR
/// 0048).
pub const MAX_LOOK: usize = 4_096;

/// How many subjects an agent has open at most.
pub const MAX_OPEN_FEEDBACK: usize = 3;

/// The longest answer, in characters: it goes in one message with what was asked
/// and shown, and [`crate::letters::MAX_LETTER`] is for the whole.
pub const MAX_FEEDBACK_ANSWER: usize = 15_000;

/// What goes with every answer to an opinion asked for.
pub const NOT_A_PERMISSION: &str = "This is an opinion on what you showed, not a permission: \
what you may not do without a yes (a push, a release, a deletion, a cost) you still ask, with \
your question tool or ask_human.";

/// What an agent is told of an opinion it may ask for `with` a command or a tool: the
/// same sentence wherever it is told how to ask.
#[must_use]
pub fn when_you_show(with: &str) -> String {
    format!(
        "What you show the person, hoping for a word while you go on, goes with {with}: it stops \
         nothing, their answer comes later, and it is never a permission."
    )
}

/// The command an agent types for it, `volee` being how volee is called.
#[must_use]
pub fn feedback_command(volee: &str) -> String {
    format!("`{volee} feedback \"<what you would like to know>\" --look <address or file>`")
}

/// Parameters of [`AskFeedback`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackParams {
    /// Who asks. A file to look at is found from its directory. An empty name is that
    /// of the agent whose process calls, which volee must list.
    pub asker: Asker,
    /// What it asks: from 1 to [`MAX_FEEDBACK`] characters.
    pub text: String,
    /// What to look at: an address, `http` or `https`, or a file that exists.
    #[serde(default)]
    pub look: Option<String>,
    /// The answers it offers: none, or from [`MIN_OPTIONS`] to [`MAX_OPTIONS`].
    #[serde(default)]
    pub answers: Vec<String>,
    /// Its subject: asked again on the same one, it replaces it.
    #[serde(default)]
    pub about: Option<String>,
}

/// An agent would like the person's opinion, and goes on.
#[derive(Debug, Clone, Copy)]
pub struct AskFeedback;

impl Method for AskFeedback {
    const NAME: &'static str = "feedback.ask";
    type Params = FeedbackParams;
    type Output = Acted;
}

/// Parameters of [`WithdrawFeedback`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WithdrawParams {
    /// Who asked.
    pub asker: Asker,
    /// On which subject. None: the one with no subject, or the only one open.
    #[serde(default)]
    pub about: Option<String>,
}

/// An agent takes back what it asked for.
#[derive(Debug, Clone, Copy)]
pub struct WithdrawFeedback;

impl Method for WithdrawFeedback {
    const NAME: &'static str = "feedback.withdraw";
    type Params = WithdrawParams;
    type Output = Acted;
}

/// Parameters of [`SetFeedbackAside`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackRef {
    /// The number of what was read.
    pub id: i64,
}

/// The person leaves it without an answer: nothing is sent.
#[derive(Debug, Clone, Copy)]
pub struct SetFeedbackAside;

impl Method for SetFeedbackAside {
    const NAME: &'static str = "feedback.set_aside";
    type Params = FeedbackRef;
    type Output = Acted;
}

/// Parameters of [`AnswerFeedback`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackAnswer {
    /// The number of what was read: another one is not answered (ADR 0057).
    pub id: i64,
    /// The person's words, or one of the answers it offers.
    pub answer: String,
}

/// The person says what they think. Nobody does it for them.
#[derive(Debug, Clone, Copy)]
pub struct AnswerFeedback;

impl Method for AnswerFeedback {
    const NAME: &'static str = "feedback.answer";
    type Params = FeedbackAnswer;
    type Output = Acted;
}

/// An opinion an agent asked for, and has not got yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackCard {
    /// Its number.
    pub id: i64,
    /// The session of its agent, when volee knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// The name its agent gave.
    pub asked_by: String,
    /// What it asks.
    pub text: String,
    /// What to look at: an address (`http://` or `https://`), or the absolute path
    /// of a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// The answers it offers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<String>,
    /// Its subject.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// Since when, in milliseconds since the Unix epoch.
    pub since: i64,
    /// How the last words of the person about it were lost, when they were: it
    /// waits for others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<crate::waits::Lost>,
    /// The answer that was lost or taken back, for the person to send it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typed: Option<String>,
}

/// The opinions asked for and still open, oldest first.
#[derive(Debug, Clone, Copy)]
pub struct OpenFeedback;

impl Method for OpenFeedback {
    const NAME: &'static str = "feedback.list";
    type Params = Empty;
    type Output = Vec<FeedbackCard>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_method_about_an_opinion_starts_alike_and_no_other() {
        for name in [
            AskFeedback::NAME,
            WithdrawFeedback::NAME,
            SetFeedbackAside::NAME,
            AnswerFeedback::NAME,
            OpenFeedback::NAME,
        ] {
            assert!(name.starts_with(FEEDBACK), "{name}");
        }
        assert!(!Ask::NAME.starts_with(FEEDBACK));
        assert!(!Answers::NAME.starts_with(FEEDBACK));
    }

    #[test]
    fn an_answer_to_a_question_reads_as_before() {
        let before = r#"{"id":1,"question":"Ship it?","answer":"yes"}"#;
        let read: Answered = serde_json::from_str(before).unwrap();
        assert_eq!((&read.look, &read.about, &read.note), (&None, &None, &None));
        assert_eq!(serde_json::to_string(&read).unwrap(), before);
    }
}
