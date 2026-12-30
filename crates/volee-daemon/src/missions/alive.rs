//! Which agents live, read from the machine now (ADR 0061): the view of the
//! daemon is seconds old, and an agent that was just started again is in no
//! list yet. Asked right before a worktree is removed, and right before a
//! mission is said to be closed.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use volee_harness::Harness;
use volee_proto::mission::{display_name, parts};
use volee_proto::ui::Place;

use super::Launches;
use crate::server::Shared;

/// What starts an agent, and may go on once it ended.
const SHELLS: [&str; 8] = ["sh", "bash", "zsh", "fish", "dash", "nu", "tmux", "login"];

/// What the machine says of its sessions.
pub(crate) struct Alive {
    /// Those Claude Code lists as living, and their program.
    listed: HashMap<String, Option<u32>>,
    /// The command of each running program.
    commands: HashMap<u32, String>,
}

impl Alive {
    /// Reads it. Blocking: Claude Code takes a moment to answer. The programs
    /// are read last: they show an agent before Claude Code does.
    pub(crate) fn read(harness: Option<&dyn Harness>) -> Result<Self, String> {
        let listed = harness.map(Harness::list).transpose();
        let listed = listed.map_err(|error| format!("cannot list sessions: {error}"))?;
        let sessions = listed.map(|listed| listed.sessions).unwrap_or_default();
        let living = sessions.into_iter().filter(|session| session.alive);
        Ok(Self {
            listed: living.map(|s| (s.key.id.clone(), s.pid)).collect(),
            commands: volee_mux::process::commands()
                .ok_or(
            "the running programs could not be read: the machine did not answer in 3 seconds. Nothing was changed: ask again")?,
        })
    }

    /// Whether `session` runs. One that Claude Code still lists while its
    /// program is gone does not.
    pub(crate) fn has(&self, session: &str) -> bool {
        let listed = self.listed.get(session);
        listed.is_some_and(|pid| pid.is_none_or(|pid| self.commands.contains_key(&pid)))
            || self
                .commands
                .values()
                .any(|command| starts(command, session))
    }
}

/// Whether `command` is an agent with the session `id`, new or taken up again.
fn starts(command: &str, id: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    let program = words.first().and_then(|word| word.rsplit('/').next());
    program.is_some_and(|name| !SHELLS.contains(&name.trim_start_matches('-')))
        && words
            .windows(2)
            .any(|two| ["--session-id", "--resume", "-r"].contains(&two[0]) && two[1] == id)
}

/// What reads the sessions of Claude Code, when it is there.
pub(crate) fn harness(shared: &Shared) -> Option<Arc<dyn Harness>> {
    shared.agents.as_ref().map(|agents| agents.harness())
}

/// Why `mission` cannot be closed by whoever knows of the agents `known` only:
/// another one of it lives. It would run on, in no mission. One that a link put
/// elsewhere since its launch is not of it any more; one that the snapshot does
/// not show, or shows with no place, still is.
pub(crate) fn another_lives(
    all: &Launches<'_>,
    mission: &str,
    known: &[String],
    alive: &Alive,
) -> Result<Option<String>, String> {
    let launches = all.store.open()?;
    let there = parts(all.snapshot, mission).into_iter();
    let there = there
        .filter(|agent| agent.place != Place::Lead)
        .map(|agent| (agent.session_id.as_str(), display_name(agent)));
    let elsewhere = |session: &str| {
        let mut agents = all.snapshot.agents.iter();
        agents.any(|a| {
            a.session_id == session
                && a.role_source.is_some()
                && ![&a.mission, &a.left_by].contains(&&Some(mission.to_owned()))
        })
    };
    let given = launches
        .iter()
        .filter(|l| l.mission.as_deref() == Some(mission) && !l.no_session)
        .filter_map(|l| Some((l.session_id.as_deref()?, l.name.clone())))
        .filter(|(session, _)| !elsewhere(session));
    Ok(there
        .chain(given)
        .find(|(session, _)| !known.iter().any(|k| k == session) && alive.has(session))
        .map(|(session, name)| runs_there(session, &name, alive)))
}

/// Why the agent `name` keeps its mission open. A program that Claude Code does not
/// list under `session` may be starting, or run another conversation since.
fn runs_there(session: &str, name: &str, alive: &Alive) -> String {
    if alive.listed.contains_key(session) {
        return format!(
            "{name} runs in it, and this close was not to stop it: it came, or was started \
             again, meanwhile. Close it again."
        );
    }
    let short: String = session.chars().take(8).collect();
    format!(
        "{name} runs in it, as far as volee can tell: the program it was started in runs, and \
         Claude Code does not list {name} there. If it was just started, close the mission again \
         in a moment. If that program has another conversation now, end it, or say that {name} is \
         of this mission no more: `volee link {short} alone`."
    )
}

/// The agent that lives in `folder`, by name.
pub(crate) fn lives_in(all: &Launches<'_>, folder: &Path, alive: &Alive) -> Option<String> {
    let inside = |path: &Path| crate::acts::inside_dir(path, folder);
    let launches = all.store.open().unwrap_or_default();
    let mut agents = all.snapshot.agents.iter();
    let agent = agents
        .find(|a| !a.place_guessed && inside(a.folder()) && alive.has(&a.session_id))
        .map(display_name);
    agent.or_else(|| {
        let mut launches = launches.into_iter();
        let its = launches.find(|l| {
            l.seat.as_ref().is_some_and(|seat| inside(&seat.folder))
                && l.session_id.as_deref().is_some_and(|id| alive.has(id))
        });
        its.map(|launch| launch.name)
    })
}

/// The agents whose place is in `folder`, by session and name, running or not.
pub(crate) fn agents_of(all: &Launches<'_>, folder: &Path) -> Vec<(String, String)> {
    let inside = |path: &Path| crate::acts::inside_dir(path, folder);
    let shown = all.snapshot.agents.iter().filter(|a| inside(a.folder()));
    let mut agents: Vec<_> = shown
        .map(|a| (a.session_id.clone(), display_name(a)))
        .collect();
    for launch in all.store.open().unwrap_or_default() {
        let its = launch.seat.is_some_and(|seat| inside(&seat.folder));
        if let Some(session) = launch.session_id.filter(|_| its)
            && !agents.iter().any(|(known, _)| *known == session)
        {
            agents.push((session, launch.name));
        }
    }
    agents
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_is_known_by_its_command_and_a_shell_that_started_it_is_none() {
        for command in [
            "claude --session-id s1 --name cart",
            "/opt/bin/claude --name cart --resume s1",
            "/usr/bin/python3 /x/claude --bg --resume s1 go on",
        ] {
            assert!(starts(command, "s1"), "{command}");
            assert!(!starts(command, "s2"), "{command}");
        }
        for command in [
            "/bin/zsh -lc cd /shop && claude --session-id s1",
            "-fish -c claude --resume s1",
            "claude attach s1",
            "",
        ] {
            assert!(!starts(command, "s1"), "{command}");
        }
    }

    /// The person went on with something else in its program, and linked that
    /// `alone`: closing again would say the same for ever.
    #[test]
    fn a_program_with_another_conversation_says_how_to_close_all_the_same() {
        let alive = Alive {
            listed: [("other".to_owned(), Some(7)), ("kept".to_owned(), Some(8))].into(),
            commands: [
                (7, "claude --session-id 0664e71a-6ca4".to_owned()),
                (8, "claude".to_owned()),
            ]
            .into(),
        };
        assert!(alive.has("0664e71a-6ca4"));
        let said = runs_there("0664e71a-6ca4", "cart", &alive);
        assert!(said.contains("end it, or say"), "{said}");
        assert!(said.contains("`volee link 0664e71a alone`"), "{said}");
        let said = runs_there("kept", "cart", &alive);
        assert!(said.contains("cart runs in it"), "{said}");
    }

    #[test]
    fn one_still_listed_whose_program_is_gone_does_not_live() {
        let alive = Alive {
            listed: [("gone".to_owned(), Some(7)), ("kept".to_owned(), Some(8))].into(),
            commands: [(8, "claude".to_owned())].into(),
        };
        assert!(!alive.has("gone"));
        assert!(alive.has("kept"));
    }
}
