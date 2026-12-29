//! `conversation.tail`: the last messages of an agent, read from its transcript when the
//! person asks for them, kept nowhere and never logged (ADR 0012).

use std::path::PathBuf;
use std::sync::Arc;

use volee_proto::conversation::{DEFAULT_LIMIT, MAX_LIMIT, Tail, TailParams};

use crate::delegation::{Caller, person_only};
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;
use crate::transcript::{self, Unavailable};

/// Whether who calls may read a conversation. Only an open interface of the person: an
/// agent would read there what another one was told, and a command could be one's.
/// `interface`: the process that calls has one open, as the daemon sees it.
fn may_read(caller: &Caller, interface: bool) -> Result<(), String> {
    person_only(
        caller,
        "reads the conversation of an agent, in volee's interface",
    )?;
    if interface {
        Ok(())
    } else {
        Err("refused: a conversation is read in volee's interface, never by a command".to_owned())
    }
}

fn nothing(why: impl Into<String>) -> Tail {
    Tail {
        why: Some(why.into()),
        ..Tail::default()
    }
}

/// Answers `conversation.tail`.
pub(crate) async fn tail(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: TailParams,
) -> Result<Tail, DaemonError> {
    let caller = crate::acts::caller_of(shared, peer, None).await.0;
    let ui = shared.ui.get();
    if let Err(why) = may_read(&caller, ui.is_some_and(|ui| ui.is_open_in(peer))) {
        return Ok(nothing(why));
    }
    let Some((projects, cwd)) = ui.and_then(|ui| ui.conversation_of(&params.session_id)) else {
        return Ok(nothing("no agent that volee shows has this conversation"));
    };
    let limit = params.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let read = blocking(move || {
        let path =
            transcript::locate(&projects, &cwd, &params.session_id).ok_or(Unavailable::NotFound)?;
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        transcript::tail(&path, limit, params.agent_only)
    });
    Ok(read.await?.unwrap_or_else(|why| nothing(why.to_string())))
}

impl super::Ui {
    /// Where the conversation of `session` is written: the folder of the projects, and
    /// the one it works in. `None` when no agent of the newest snapshot has it.
    fn conversation_of(&self, session: &str) -> Option<(PathBuf, PathBuf)> {
        let projects = self.sources.files.projects.clone()?;
        let snapshot = self.newest()?;
        let agent = snapshot.agents.iter().find(|a| a.session_id == session)?;
        Some((projects, agent.cwd.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delegation::Doubt;

    #[test]
    fn only_an_open_interface_of_the_person_reads_a_conversation() {
        let agent = Caller::Agent("s".to_owned());
        assert_eq!(may_read(&Caller::Person, true), Ok(()));
        // An agent that opened an interface is still an agent.
        for (caller, interface) in [
            (&agent, true),
            (&agent, false),
            (&Caller::Unknown(Doubt::Unread), true),
            (&Caller::Person, false),
        ] {
            let why = may_read(caller, interface).unwrap_err();
            assert!(why.starts_with("refused"), "{why}");
        }
    }
}
