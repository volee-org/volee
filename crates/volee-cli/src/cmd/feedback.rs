//! `volee feedback`: an agent shows the person something and goes on (ADR 0072).

use anyhow::{Context, Result};
use volee_proto::questions::{
    AskFeedback, Asker, FeedbackParams, WithdrawFeedback, WithdrawParams,
};

use super::lead_acts::said;
use crate::connect::connect_or_start;

/// Asks for an opinion, or with no `text` takes back what was asked. The daemon
/// reads who asks from the process, and gives the name.
pub(crate) async fn run(
    text: Option<String>,
    look: Option<String>,
    answers: Vec<String>,
    about: Option<String>,
) -> Result<()> {
    let asker = Asker {
        name: String::new(),
        harness: "claude-code".to_owned(),
        cwd: std::env::current_dir().context("cannot read the current directory")?,
    };
    let client = connect_or_start().await?;
    let done = if let Some(text) = text {
        let params = FeedbackParams {
            asker,
            text,
            look,
            answers,
            about,
        };
        client.call::<AskFeedback>(params).await?
    } else {
        let params = WithdrawParams { asker, about };
        client.call::<WithdrawFeedback>(params).await?
    };
    said(done.ok, &done.message)
}
