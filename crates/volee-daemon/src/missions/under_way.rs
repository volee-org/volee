//! Whether a launch is under way (ADR 0061): from the moment it is asked for,
//! the preparation of its project included, until its agent is seen or it is
//! sure that none comes. The one place that says so. A launch is known by its
//! id: two may have one name.

use std::sync::{Arc, PoisonError};

use volee_proto::methods::Empty;
use volee_proto::prepare::Preparation;
use volee_proto::records::{CloseParams, LaunchRecord};
use volee_proto::ui::{Place, Snapshot};

use super::{is_open, not_closing};
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// How long an agent that is started may take to be seen. After that it is
/// looked for among the running programs.
pub(crate) const STARTS_MS: i64 = 2 * 60_000;

/// What says where the launches are.
pub(crate) struct Launches<'a> {
    pub(crate) store: &'a LaunchStore,
    pub(crate) snapshot: &'a Snapshot,
    pub(crate) preparations: &'a [Preparation],
}

/// The preparations of now, for [`Launches`].
pub(crate) fn preparations(shared: &Shared) -> Vec<Preparation> {
    let all = shared.preparations.get();
    all.map(|all| all.views()).unwrap_or_default()
}

impl Launches<'_> {
    /// Why the agent of `launch` may still come, or runs unseen, in words that
    /// follow its name. `None`: it was seen, or none comes unless the client
    /// asks again ([`starts`]).
    pub(crate) fn why(&self, launch: &LaunchRecord) -> Result<Option<String>, String> {
        let no_agent = launch.kind == Place::Mission && launch.no_session;
        let session = launch.session_id.as_deref();
        if no_agent
            || launch.done_at.is_some()
            || is_seen(self.snapshot, launch)
            || session.is_some_and(|session| self.store.has_left(session))
        {
            return Ok(None);
        }
        let view = self.preparations.iter().find(|v| v.launch == launch.id);
        if view.is_some_and(|view| view.phase.goes_on()) {
            return Ok(Some(format!(
                "is being launched: its project is prepared first. Wait, or stop that: volee \
                 prepare stop {}",
                launch.name
            )));
        }
        let Some(opened) = self.store.opened_at(&launch.id)? else {
            return Ok(None);
        };
        let started = launch.starts_at.unwrap_or(opened).max(opened);
        // It did not start, and waits for the person.
        let failed = view.is_some_and(|v| v.phase.needs_the_person() && v.since >= started);
        // Once its project is ready, what waited for that starts it.
        let since = view.map_or(started, |view| started.max(view.since));
        if !failed && crate::acts::now_ms() - since < STARTS_MS {
            return Ok(Some(
                "is being launched: its agent is not seen yet. Try again in a moment".to_owned(),
            ));
        }
        // One of its name runs, and nothing says whether it is the one.
        let mut may_be = self.snapshot.agents.iter().filter(|agent| {
            let its = agent.may_be.as_ref();
            agent.alive && its.is_some_and(|its| its.launch == launch.id)
        });
        if let Some(agent) = may_be.next() {
            let session: String = agent.session_id.chars().take(8).collect();
            let its = agent.may_be.as_ref();
            let how = if its.is_some_and(|its| its.went_from.is_some()) {
                "may be where it went on"
            } else {
                "has its name and its folder"
            };
            return Ok(Some(format!(
                "may run: the session {session} {how}, and nothing proves that it is that \
                 one. The person says what it is with L in volee, or to nothing, then this can be done again"
            )));
        }
        Ok(runs(launch)?.map(|pid| {
            format!(
                "runs (pid {pid}), and Claude Code does not list it yet: look at its terminal, \
                 where it may ask something"
            )
        }))
    }
}

/// Whether the agent of `launch` is, or was just, in the list. The card of one
/// whose project is prepared stands for an agent that is not there yet.
fn is_seen(snapshot: &Snapshot, launch: &LaunchRecord) -> bool {
    snapshot.agents.iter().any(|agent| {
        agent.preparation.is_none()
            && match &launch.session_id {
                Some(session) => agent.session_id == *session,
                None => agent.launch.as_ref() == Some(&launch.id),
            }
    })
}

/// The process of the agent of `launch`, by the words only its command has.
fn runs(launch: &LaunchRecord) -> Result<Option<u32>, String> {
    let commands = volee_mux::process::commands();
    let commands = commands.ok_or("the running programs could not be read")?;
    Ok(commands
        .into_iter()
        .find(|(_, command)| is_of(command, &launch.id))
        .map(|(pid, _)| pid))
}

/// Whether `command` starts the agent of the launch `id`: its session has that
/// id, or its settings are in a file of that name.
fn is_of(command: &str, id: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    words.windows(2).any(|two| match two[0] {
        "--session-id" => two[1] == id,
        "--settings" => two[1].ends_with(&format!("-{id}.json")),
        _ => false,
    })
}

/// `launch.starts`: asked by a client right before it starts the agent.
/// Refused when nobody waits for that agent any more: its mission is closed or
/// closes, it was released, or it runs already.
pub(crate) async fn starts(
    shared: &Arc<Shared>,
    params: CloseParams,
) -> Result<Empty, DaemonError> {
    let store = crate::ui::launch_store(shared)?;
    let done = blocking(move || {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open()?;
        let Some(launch) = launches.iter().find(|l| l.id == params.id) else {
            return Err("it was given up, or its mission was closed".to_owned());
        };
        if launch.done_at.is_some() {
            return Err(format!("{} was released", launch.name));
        }
        if let Some(mission) = &launch.mission {
            not_closing(&store, mission)?;
            if !is_open(&store, &launches, mission) {
                return Err(format!("the mission {mission} was closed"));
            }
        }
        if let Some(pid) = runs(launch)? {
            return Err(format!("its agent runs already (pid {pid})"));
        }
        let now = crate::acts::now_ms();
        store.rewrite(&params.id, |launch| launch.starts_at = Some(now))
    });
    done.await?.map_err(DaemonError::InvalidParams)?;
    Ok(Empty {})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_of_an_agent_names_its_launch() {
        let id = "0c1d";
        assert!(is_of("claude -w cart --session-id 0c1d -- Do it", id));
        assert!(is_of("claude --settings /b/cart-0c1d.json --bg", id));
        // Whoever speaks of it is not it.
        assert!(!is_of("volee release 0c1d", id));
        assert!(!is_of("claude --resume 0c1d", id));
        assert!(!is_of("claude --session-id 0c1de", id));
    }
}
