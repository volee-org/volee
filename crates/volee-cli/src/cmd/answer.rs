//! `volee answer`: answers the question an agent asked with its question tool,
//! held in volee (ADR 0031). From a shell it is the person's answer; from an
//! agent it counts only when that agent is the lead above the one that asks,
//! and the person let it. The daemon checks both. Never a permission.

use anyhow::{Result, bail};
use volee_proto::act::{AnswerAgent, AnswerParams};

use crate::connect::connect_or_start;
use crate::text::printable;

pub(crate) async fn run(
    agent: String,
    question: Option<String>,
    answers: Vec<String>,
) -> Result<()> {
    let client = connect_or_start().await?;
    let acted = client
        .call::<AnswerAgent>(AnswerParams {
            agent: agent.clone(),
            question,
            answers,
            by: std::env::var("CLAUDE_CODE_SESSION_ID")
                .ok()
                .filter(|id| !id.is_empty()),
        })
        .await?;
    if !acted.ok {
        bail!("{}", printable(&acted.message));
    }
    println!(
        "The question of {} is {}.",
        printable(&agent),
        printable(&acted.message)
    );
    Ok(())
}
