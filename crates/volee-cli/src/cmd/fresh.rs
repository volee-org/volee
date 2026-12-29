//! `volee note` and `volee fresh`: the notes a lead keeps, and the fresh
//! conversation of a lead that has grown heavy (ADR 0080). The daemon checks
//! who calls: only a lead writes its own notes, and only the person gives a lead
//! a fresh conversation or sends it back to the earlier one.

use anyhow::{Result, bail};
use volee_proto::fresh::{FreshBack, FreshNote, FreshReplace, LeadParams, NoteParams};
use volee_proto::mission::{agents_named, display_name, each_named};
use volee_proto::ui::{Place, UiAgent};

use crate::connect::{connect_or_start, snapshot};
use crate::text::printable;

fn by() -> Option<String> {
    std::env::var("CLAUDE_CODE_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty())
}

/// `volee note "<words>"`: the lead that runs it adds to its own notes.
pub(crate) async fn note(words: &[String]) -> Result<()> {
    let params = NoteParams {
        words: words.join(" "),
        by: by(),
    };
    let acted = connect_or_start().await?.call::<FreshNote>(params).await?;
    if !acted.ok {
        bail!("{}", printable(&acted.message));
    }
    println!("{}", printable(&acted.message));
    Ok(())
}

/// `volee fresh <lead> [--back]`.
pub(crate) async fn run(lead: &str, back: bool) -> Result<()> {
    let snapshot = snapshot().await?;
    let mut found = agents_named(&snapshot.agents, lead);
    found.retain(|agent| agent.place == Place::Lead);
    if found.iter().any(|agent| agent.alive) {
        found.retain(|agent| agent.alive);
    }
    let agent: &UiAgent = match found[..] {
        [one] => one,
        [] => bail!("volee sees no lead called {}", printable(lead)),
        _ => bail!(
            "several leads are called {}: give the start of the session id of one: {}",
            printable(lead),
            printable(&each_named(&found))
        ),
    };
    let params = LeadParams {
        session_id: agent.session_id.clone(),
        by: by(),
    };
    let client = connect_or_start().await?;
    let acted = if back {
        client.call::<FreshBack>(params).await?
    } else {
        client.call::<FreshReplace>(params).await?
    };
    if !acted.ok {
        bail!("{}: {}", display_name(agent), printable(&acted.message));
    }
    println!("{}", printable(&acted.message));
    Ok(())
}
