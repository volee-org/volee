//! `ask_human`: a question an agent asks the person, and their answer.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::methods::Method;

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
}

/// The answers the asker has not read yet; reading marks them read.
#[derive(Debug, Clone, Copy)]
pub struct Answers;

impl Method for Answers {
    const NAME: &'static str = "questions.answers";
    type Params = Asker;
    type Output = Vec<Answered>;
}
