//! Whether a launch is under way (ADR 0061): from the moment it is asked for,
//! the preparation of its project included, until its agent is seen or it is
//! sure that none comes. The one place that says so. A launch is known by its
//! id: two may have one name.

use std::sync::{Arc, PoisonError};

use volee_proto::methods::Empty;
use volee_proto::prepare::Preparation;
use volee_proto::records::{CloseParams, LaunchRecord};
use volee_proto::ui::{MayBe, Place, Snapshot, UiAgent};
use volee_proto::work::Step;

use super::{begin, is_open, not_closing, record_of};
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
        let said = launch.as_said();
        let session = said.session_id.as_deref();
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
        // What the person said may be newer than this snapshot.
        let is_said = |agent: &UiAgent| self.store.is_linked_session(&agent.session_id);
        let running = || self.snapshot.agents.iter().filter(|agent| agent.alive);
        let mut may_be = running()
            .filter(|agent| !is_said(agent))
            .filter_map(|agent| {
                let mut its = agent.may_be.iter().flat_map(MayBe::all);
                Some((agent, its.find(|its| its.launch == launch.id)?))
            });
        let short = |session: &str| session.chars().take(8).collect::<String>();
        if let Some((agent, its)) = may_be.next() {
            let session = short(&agent.session_id);
            let how = if its.went_from.is_some() {
                "may be where it went on"
            } else if said.is_of(&agent.session_id) {
                "was named as its own"
            } else {
                "has its name and its folder"
            };
            return Ok(Some(format!(
                "may run: the session {session} {how}, and nothing proves that it is that \
                 one. The person says what it is with L in volee, or to nothing, then this can be done again"
            )));
        }
        let first = launch.first_turn.as_ref().map(|first| &first.session);
        let read = |agent: &&UiAgent| Some(&agent.session_id) == first && !is_said(agent);
        if let Some(agent) = running().find(read) {
            return Ok(Some(format!(
                "runs: the session {} read its task. The person says what it is with L in volee, \
                 or to nothing, then this can be done again",
                short(&agent.session_id)
            )));
        }
        let Some(pid) = runs(launch)? else {
            return Ok(None);
        };
        if let Some(agent) = running().find(|agent| agent.pid == Some(pid)) {
            // It is something else once the person said so.
            return Ok((!is_said(agent)).then(|| {
                format!(
                    "runs (pid {pid}), in the session {}. The person says what it is with L in \
                     volee, or to nothing, then this can be done again",
                    short(&agent.session_id)
                )
            }));
        }
        Ok(Some(format!(
            "runs (pid {pid}), and Claude Code does not list it yet: look at its terminal, where \
             it may ask something"
        )))
    }
}

/// Whether the agent of `launch` is, or was just, in the list. The card of one
/// whose project is prepared stands for an agent that is not there yet.
pub(super) fn is_seen(snapshot: &Snapshot, launch: &LaunchRecord) -> bool {
    snapshot.agents.iter().any(|agent| {
        agent.preparation.is_none()
            && match &launch.session_id {
                Some(session) => agent.session_id == *session,
                None => agent.launch.as_ref() == Some(&launch.id),
            }
    })
}

/// The process of the agent of `launch`, by the words only its command has. A session in
/// the background has none: only its hooks tell it ([`super::door`]).
fn runs(launch: &LaunchRecord) -> Result<Option<u32>, String> {
    let commands = volee_mux::process::commands();
    let commands = commands.ok_or(
            "the running programs could not be read: the machine did not answer in 3 seconds. Nothing was changed: ask again")?;
    Ok(commands
        .into_iter()
        .find(|(_, command)| is_of(command, &launch.id))
        .map(|(pid, _)| pid))
}

/// Whether `command` starts the agent of the launch `id`: its session has that
/// id, or its settings are in a file of that name.
fn is_of(command: &str, id: &str) -> bool {
    has_settings_of(command, id) || option(command, "session-id").any(|session| session == id)
}

/// Whether `command` was started with the settings of the launch `id` alone.
pub(crate) fn has_settings_of(command: &str, id: &str) -> bool {
    let own = format!("-{id}.json");
    option(command, "settings").any(|file| file.ends_with(&own))
}

/// What `command` gives the option `--name`. The system writes the words of a program
/// in one line, where a folder may have spaces. What comes after ` -- ` is what the
/// agent was told, not how it was started.
fn option<'a>(command: &'a str, name: &str) -> impl Iterator<Item = &'a str> {
    let command = command.split(" -- ").next().unwrap_or_default();
    let of = move |option: &'a str| option.strip_prefix(name)?.strip_prefix(' ');
    command.split(" --").skip(1).filter_map(of).map(str::trim)
}

/// Whether the agent of `launch` may still do what it was launched for: nobody does an
/// action twice (ADR 0061). The number of that action when the agent was believed lost
/// and nobody took it since: it takes it back. One that names no action starts as ever.
fn may_do(launch: &LaunchRecord, launches: &[LaunchRecord]) -> Result<Option<u32>, String> {
    let of = launch.mission.as_deref();
    let Some(mission) = of
        .filter(|_| launch.kind == Place::Worker)
        .and_then(|name| record_of(launches, name))
    else {
        return Ok(None);
    };
    let mut actions = mission.actions.iter();
    let Some(action) = actions.find(|a| Some(a.id) == launch.action) else {
        tracing::info!(
            launch = launch.id,
            action = launch.action,
            "an agent starts, and its mission does not have its action"
        );
        return Ok(None);
    };
    let cited = format!(
        "action {} of the mission {}",
        action.id,
        of.unwrap_or_default()
    );
    if action.state == Step::Done {
        return Err(format!("{cited} is done already"));
    }
    // One it was said to go to has it too.
    let has = action.agent.as_ref().or(action.named.as_ref());
    if let Some(other) = has.filter(|id| **id != launch.id) {
        let other = launches.iter().find(|l| l.id == *other);
        let other = other.map_or("another agent", |l| l.name.as_str());
        return Err(format!(
            "{cited} is {other}'s now, since this one did not come in time"
        ));
    }
    let lost = action.state == Step::Next && !action.on_its_way();
    Ok(lost.then_some(action.id))
}

/// `launch.starts`: asked by a client right before it starts the agent.
/// Refused when nobody waits for that agent any more: its mission is closed or
/// closes, it was released, its action is another agent's or done, or it runs already.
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
        if let Some(id) = may_do(launch, &launches)?
            && let Some(mission) = launch
                .mission
                .as_deref()
                .and_then(|name| record_of(&launches, name))
        {
            store.rewrite(&mission.id, |record| {
                let mut actions = record.actions.iter();
                let by = actions.find(|a| a.id == id);
                let by = by.map(|a| a.started_by.clone().unwrap_or_else(|| a.by.clone()));
                begin(record, id, &params.id, by.unwrap_or_default(), now);
            })?;
        }
        store.rewrite(&params.id, |launch| launch.starts_at = Some(now))
    });
    done.await?.map_err(DaemonError::InvalidParams)?;
    Ok(Empty {})
}

#[cfg(test)]
mod tests {
    use volee_proto::work::Action;

    use super::*;

    /// The launch "a", made for the action 2 of the mission "cart", and "api" beside it.
    fn asks(action: Option<u32>, of: Action) -> Result<Option<u32>, String> {
        let worker = |id: &str| LaunchRecord {
            id: id.to_owned(),
            name: id.to_owned(),
            kind: Place::Worker,
            mission: Some("cart".to_owned()),
            action,
            ..LaunchRecord::default()
        };
        let mission = LaunchRecord {
            id: "m".to_owned(),
            kind: Place::Mission,
            mission: Some("cart".to_owned()),
            actions: vec![Action { id: 2, ..of }],
            ..LaunchRecord::default()
        };
        may_do(&worker("a"), &[mission, worker("a"), worker("api")])
    }

    #[test]
    fn an_agent_whose_action_went_to_another_is_not_started() {
        let of = |id: &str| Some(id.to_owned());
        let another = "action 2 of the mission cart is api's now";
        for state in [Step::Next, Step::Doing] {
            let agent = of("api");
            let given = Action {
                state,
                agent,
                ..Action::default()
            };
            let why = asks(Some(2), given).unwrap_err();
            assert!(why.starts_with(another), "{why}");
        }
        // It waits for that one, which was said to get it.
        let named = Action {
            named: of("api"),
            ..Action::default()
        };
        let why = asks(Some(2), named).unwrap_err();
        assert!(why.starts_with(another), "{why}");
        let done = Action {
            state: Step::Done,
            agent: of("a"),
            ..Action::default()
        };
        let why = asks(Some(2), done).unwrap_err();
        assert!(why.ends_with("is done already"), "{why}");
        // Its launch is closed, and it has no name any more.
        let gone = Action {
            agent: of("gone"),
            ..Action::default()
        };
        let why = asks(Some(2), gone).unwrap_err();
        assert!(why.contains("another agent's now"), "{why}");
    }

    #[test]
    fn an_agent_believed_lost_starts_while_nobody_took_its_action() {
        let its = |missed: Option<&str>| Action {
            agent: Some("a".to_owned()),
            missed: missed.map(str::to_owned),
            ..Action::default()
        };
        assert_eq!(asks(Some(2), its(None)), Ok(None), "it is on its way");
        assert_eq!(asks(Some(2), its(Some("lost"))), Ok(Some(2)));
        // Asked for again, and the place of the next one is not taken.
        assert_eq!(asks(Some(2), Action::default()), Ok(Some(2)));
        // It got it, and is started again.
        let doing = Action {
            state: Step::Doing,
            ..its(None)
        };
        assert_eq!(asks(Some(2), doing), Ok(None));
    }

    #[test]
    fn a_launch_with_no_number_starts_as_before() {
        let api = || Action {
            agent: Some("api".to_owned()),
            ..Action::default()
        };
        assert_eq!(asks(None, api()), Ok(None), "an older volee wrote none");
        assert_eq!(asks(Some(7), api()), Ok(None), "it was dropped");
    }

    #[test]
    fn the_command_of_an_agent_names_its_launch() {
        let id = "0c1d";
        assert!(is_of("claude -w cart --session-id 0c1d -- Do it", id));
        assert!(is_of("claude --settings /b/cart-0c1d.json --bg", id));
        assert!(is_of(
            "claude --settings /my own folder/cart-0c1d.json -- Do it",
            id
        ));
        // Whoever speaks of it is not it.
        assert!(!is_of("volee release 0c1d", id));
        assert!(!is_of("claude --resume 0c1d", id));
        assert!(!is_of("claude --session-id 0c1de", id));
        assert!(!is_of("claude --settings /b/a.json --name x-0c1d.json", id));
        assert!(!is_of("claude -- Read --settings /b/cart-0c1d.json", id));
        assert!(!is_of("claude", id));
    }
}
