//! Who may answer a question held for the person (ADR 0031): the person, and,
//! when they turned it on (`lead = { answers = true }` in `config.lua`), the
//! lead above the agent that asks.
//!
//! Who calls is read from the machine, not from what the caller says: the
//! process at the other end of the socket, and its ancestors, against the
//! processes of the agents volee lists. What it says of itself
//! (`CLAUDE_CODE_SESSION_ID`) only counts when no ancestor is an agent. The
//! person is known by what the machine shows too, a terminal and no agent
//! above; in doubt, it is not them (ADR 0059).
//! Everything that decides is pure.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use volee_core::state::AgentState;
use volee_mux::process::Line;
use volee_proto::mission::display_name;
use volee_proto::notice::NoticeState;
use volee_proto::records::{EndingParams, LaunchRecord};
use volee_proto::ui::{DecisionCard, DecisionKind, Place, Snapshot, UiAgent};

/// What turns it on, as the person writes it.
pub(crate) const LINE: &str = "lead = { answers = true }";

/// How long a question is the lead's before it rings for the person: a wake a
/// minute at most, and the time of a turn. Half of its hold when that is
/// shorter: what nobody answers must ring while volee can still answer it.
const LEAD_FIRST_MS: i64 = 2 * 60_000;

type Stamp = Option<(SystemTime, u64)>;

/// The setting, read again each time the file changes. A file that does not
/// load leaves it off.
#[derive(Debug)]
pub(crate) struct Setting {
    file: PathBuf,
    home: PathBuf,
    seen: Mutex<Option<(Stamp, bool)>>,
}

impl Setting {
    pub(crate) fn new(file: PathBuf) -> Self {
        Self {
            file,
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default(),
            seen: Mutex::new(None),
        }
    }

    /// Whether the lead may answer for the person, now.
    pub(crate) fn on(&self) -> bool {
        let stamp = std::fs::metadata(&self.file)
            .ok()
            .and_then(|meta| Some((meta.modified().ok()?, meta.len())));
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((known, on)) = *seen
            && known == stamp
        {
            return on;
        }
        let on = match volee_config::Config::load(&self.file, &self.home) {
            Ok(config) => config.lead.answers,
            Err(error) => {
                tracing::warn!(%error, "the lead answers nothing while config.lua does not load");
                false
            }
        };
        *seen = Some((stamp, on));
        on
    }
}

/// Who is at the other end of the socket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Caller {
    /// No agent: the person, in the interface or in a shell of theirs.
    Person,
    /// The agent with this session id.
    Agent(String),
    /// It may be an agent, so it is not taken for the person.
    Unknown(Doubt),
}

/// Why volee cannot tell who calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Doubt {
    /// Its processes could not be read, or it ended before they were.
    Unread,
    /// It is an agent that volee does not list, or says it is.
    Unlisted,
    /// Nothing says it is an agent, and it has no terminal: what an agent runs
    /// in the background, once its parents are gone, looks just so.
    NoTerminal,
    /// It says it is a lead, and no process of that lead runs it. The id of a
    /// session is no secret.
    Unproven,
}

impl std::fmt::Display for Doubt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unread => "the running programs could not be read. Try again",
            Self::Unlisted => {
                "this comes from an agent it does not list. One just started, or resumed, is \
                 listed in a few seconds: wait, then try again"
            }
            Self::NoTerminal => {
                "this comes from a program with no terminal, as what an agent runs. The person \
                 runs it in a terminal of theirs"
            }
            Self::Unproven => {
                "this says it is a lead, and that lead's session does not run it. The lead runs \
                 the command itself, and does not detach it"
            }
        })
    }
}

/// Reads the caller from its `line`, `None` when it could not be read, and
/// from the session it `says` it is.
pub(crate) fn caller(snapshot: &Snapshot, line: Option<&Line>, says: Option<&str>) -> Caller {
    let running = |pid: &u32| {
        snapshot
            .agents
            .iter()
            .find(|agent| agent.alive && agent.pid == Some(*pid))
    };
    let mut pids = line.into_iter().flat_map(|line| &line.pids);
    if let Some(agent) = pids.find_map(running) {
        return Caller::Agent(agent.session_id.clone());
    }
    let unlisted = line.is_some_and(|line| line.agent);
    if let Some(id) = says {
        let known = snapshot.agents.iter().find(|a| a.session_id == id);
        return match known {
            // An agent runs this, and the one it names runs elsewhere. A lead
            // just resumed is here too, until it is listed again.
            Some(agent)
                if unlisted
                    && (agent.place == Place::Lead || agent.alive && agent.pid.is_some()) =>
            {
                Caller::Unknown(Doubt::Unlisted)
            }
            // The rights of a lead are the person's: a word does not give them.
            Some(agent) if agent.place == Place::Lead => Caller::Unknown(Doubt::Unproven),
            Some(agent) => Caller::Agent(agent.session_id.clone()),
            None => Caller::Unknown(Doubt::Unlisted),
        };
    }
    match line {
        None => Caller::Unknown(Doubt::Unread),
        Some(_) if unlisted => Caller::Unknown(Doubt::Unlisted),
        Some(line) if line.terminal || line.ssh => Caller::Person,
        Some(_) => Caller::Unknown(Doubt::NoTerminal),
    }
}

/// Refuses to anyone else what only the person does. `what` is the act.
pub(crate) fn person_only(caller: &Caller, what: &str) -> Result<(), String> {
    let why = match caller {
        Caller::Person => return Ok(()),
        Caller::Agent(_) => format!("refused: only the person {what}"),
        Caller::Unknown(doubt) => {
            format!("refused: only the person {what}, and volee cannot tell who asks: {doubt}")
        }
    };
    tracing::warn!(?caller, "not the person, as far as volee can tell");
    Err(why)
}

/// The agents above `session`, the nearest first.
pub(crate) fn above<'a>(snapshot: &'a Snapshot, session: &str) -> Vec<&'a UiAgent> {
    let find = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
    let mut line: Vec<&UiAgent> = Vec::new();
    let mut at = find(session);
    while let Some(parent) = at.and_then(|agent| agent.parent.as_deref()).and_then(find) {
        // Also ends a cycle.
        if parent.session_id == session || line.iter().any(|a| a.session_id == parent.session_id) {
            break;
        }
        line.push(parent);
        at = Some(parent);
    }
    line
}

/// The lead above `session`, at any depth.
pub(crate) fn lead_above<'a>(snapshot: &'a Snapshot, session: &str) -> Option<&'a UiAgent> {
    above(snapshot, session)
        .into_iter()
        .find(|agent| agent.place == Place::Lead)
}

/// When the question of `card` starts to call the person, with a sound or a
/// notification, if its lead has it first; `None` when it calls them at once:
/// a permission, a question addressed to them (`ask_human`), no lead above, or
/// a lead that will not hear of it now: it is stopped, volee could not reach
/// it, or the person's `reports` keep volee from telling it.
fn rings_at(
    snapshot: &Snapshot,
    card: &DecisionCard,
    reports: volee_config::Reports,
) -> Option<i64> {
    if !snapshot.lead_answers
        || !reports.enabled
        || card.kind != DecisionKind::Question
        || card.id.starts_with(crate::questions::CARD_PREFIX)
        || card.id.starts_with(volee_proto::prepare::CARD_PREFIX)
    {
        return None;
    }
    let lead = lead_above(snapshot, &card.session_id)?;
    let gone = !lead.alive || matches!(lead.state, Some(AgentState::Stopped | AgentState::Lost));
    let unreached = lead.report.as_ref().is_some_and(|report| {
        report.state == NoticeState::NotDelivered && report.created_at >= card.created_at
    });
    let rests = matches!(lead.state, Some(AgentState::Idle | AgentState::Done));
    if gone || unreached || rests && !reports.wake {
        return None;
    }
    let hold = card.expires_at.saturating_sub(card.created_at).max(0);
    Some(card.created_at + LEAD_FIRST_MS.min(hold / 2))
}

/// The questions a lead has first, and until when.
pub(crate) fn lead_first(
    snapshot: &Snapshot,
    reports: volee_config::Reports,
) -> BTreeMap<String, i64> {
    snapshot
        .decisions
        .iter()
        .filter_map(|card| Some((card.id.clone(), rings_at(snapshot, card, reports)?)))
        .collect()
}

/// `snapshot` with only the requests that call the person `now`, and when the
/// next one will if its lead does not answer it. The person sees them all in
/// For you: this is about what makes a noise.
pub(crate) fn calls_the_person(
    snapshot: &Snapshot,
    reports: volee_config::Reports,
    now: i64,
) -> (Snapshot, Option<i64>) {
    let mut calls = snapshot.clone();
    let mut next = None::<i64>;
    calls.decisions.retain(|card| {
        let later = rings_at(snapshot, card, reports).filter(|at| *at > now);
        if let Some(at) = later {
            next = Some(next.map_or(at, |n| n.min(at)));
        }
        later.is_none()
    });
    (calls, next)
}

/// Whether `caller` may answer the question of `child` for the person.
/// `Ok(None)`: it is the person. `Ok(Some(lead))`: the lead above it. `Err`
/// says why not, for the agent that tried.
pub(crate) fn may_answer<'a>(
    snapshot: &'a Snapshot,
    caller: &Caller,
    child: &str,
    on: bool,
) -> Result<Option<&'a UiAgent>, String> {
    let id = match caller {
        Caller::Person => return Ok(None),
        Caller::Unknown(doubt) => {
            return Err(format!(
                "refused: only the person, or the lead above the agent that asks, answers its \
                 question, and volee cannot tell who asks: {doubt}"
            ));
        }
        Caller::Agent(id) => id,
    };
    let find = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
    let name = |id: &str| find(id).map_or_else(|| id.to_owned(), display_name);
    let asks = name(child);
    let lead = lead_above(snapshot, child);
    if !on {
        return Err(format!(
            "refused: the question of {asks} is for the person, who has not let the lead answer \
             for them ({LINE} in config.lua). It stays in their For you, and in the terminal of \
             {asks}"
        ));
    }
    match lead {
        Some(lead) if lead.session_id == *id => Ok(Some(lead)),
        _ => {
            let who = find(id);
            let what = match who.map(|a| a.place) {
                Some(Place::Lead) => format!("{} is not the lead above {asks}", name(id)),
                Some(Place::Mission) => format!("{} is a coordinator", name(id)),
                Some(Place::Worker) => format!("{} is a worker", name(id)),
                _ => format!("{} is no lead", name(id)),
            };
            let above = lead.map_or_else(
                || "no lead is above it, so only the person does".to_owned(),
                |lead| format!("only its lead {} or the person does", display_name(lead)),
            );
            Err(format!(
                "refused: {what}. It cannot answer the question of {asks} for the person: {above}"
            ))
        }
    }
}

/// Whether `caller` may change the role of `session`: the role is what gives a
/// lead its rights (to answer, ADR 0031, to merge and to tidy, ADR 0036), so
/// only the person changes any, and a lead only those no other lead has.
pub(crate) fn may_link(snapshot: &Snapshot, caller: &Caller, session: &str) -> Result<(), String> {
    let id = match caller {
        Caller::Person => return Ok(()),
        Caller::Agent(id) => id,
        Caller::Unknown(doubt) => {
            return Err(format!(
                "refused: only the person or a lead changes a role, and volee cannot tell who \
                 asks: {doubt}"
            ));
        }
    };
    let is_lead = |a: &&UiAgent| a.session_id == *id && a.place == Place::Lead;
    if !snapshot.agents.iter().any(|a| is_lead(&a)) {
        return Err("refused: only the person or a lead changes a role".to_owned());
    }
    match lead_above(snapshot, session) {
        Some(lead) if lead.session_id != *id => Err(format!(
            "refused: that session is under the lead {}, and only the person moves it",
            display_name(lead)
        )),
        _ => Ok(()),
    }
}

/// Whether `agent` runs under the name of `launch`, where it was launched.
fn is_called(agent: &UiAgent, launch: &LaunchRecord) -> bool {
    agent.alive && agent.name.as_ref() == Some(&launch.name) && agent.cwd.starts_with(&launch.cwd)
}

/// The listed session a launch is of: by its id or, without one, by its name
/// where it was launched. The name of one that ended is free again.
fn session_of<'a>(snapshot: &'a Snapshot, launch: &LaunchRecord) -> Option<&'a UiAgent> {
    snapshot.agents.iter().find(|a| {
        launch
            .session_id
            .as_ref()
            .map_or_else(|| is_called(a, launch), |id| a.session_id == *id)
    })
}

/// Whether `caller` may write this launch, `known` being what was written
/// under its id. Launching is anyone's, an agent just started included: the
/// record comes before the session, then names it. Giving a role to a session
/// that is there, or another role to a launch, is [`may_link`]'s. A lead has
/// rights of its own: whoever volee cannot tell launches none.
pub(crate) fn may_put(
    snapshot: &Snapshot,
    caller: &Caller,
    launch: &LaunchRecord,
    known: Option<&LaunchRecord>,
) -> Result<(), String> {
    if *caller == Caller::Person {
        return Ok(());
    }
    if let Caller::Unknown(doubt) = caller
        && launch.kind == Place::Lead
    {
        return Err(format!(
            "refused: only the person, or an agent volee lists, launches a lead, and volee cannot \
             tell who asks: {doubt}"
        ));
    }
    if let Some(known) = known {
        let role = |l: &LaunchRecord| (l.kind, l.mission.clone(), l.parent.clone(), l.name.clone());
        let same = known.session_id.is_none() || known.session_id == launch.session_id;
        // The session it names is the new one: not who asks, nor one with a
        // place of its own, nor one of another name or elsewhere.
        let new = snapshot
            .agents
            .iter()
            .filter(|a| Some(&a.session_id) == launch.session_id.as_ref())
            .all(|a| {
                *caller != Caller::Agent(a.session_id.clone())
                    && (a.place == launch.kind || a.place == Place::Own && is_called(a, launch))
            });
        if same && new && role(known) == role(launch) {
            return Ok(());
        }
    }
    match (session_of(snapshot, launch), known) {
        (Some(agent), _) => may_link(snapshot, caller, &agent.session_id).map_err(|why| {
            if launch.session_id.is_some() {
                return why;
            }
            format!(
                "refused: a running session is already called {} there. Launch under another name",
                launch.name
            )
        }),
        (None, Some(_)) => Err("refused: only the person changes what was launched".to_owned()),
        (None, None) => Ok(()),
    }
}

/// Whether `caller` may forget this launch: who launched it, when its session
/// never came, else by the rule of [`may_close`].
pub(crate) fn may_forget(
    snapshot: &Snapshot,
    caller: &Caller,
    launch: &LaunchRecord,
) -> Result<(), String> {
    let session = session_of(snapshot, launch).map(|a| a.session_id.clone());
    let launched = match caller {
        Caller::Person => return Ok(()),
        Caller::Agent(id) => launch.parent.as_ref() == Some(id),
        // An agent that just started may launch already: its launch names a
        // session volee does not list. Never one of the person or of another.
        Caller::Unknown(_) => launch
            .parent
            .as_ref()
            .is_some_and(|id| !snapshot.agents.iter().any(|a| a.session_id == *id)),
    };
    if session.is_none() && launched {
        return Ok(());
    }
    let sessions: Vec<String> = session.into_iter().collect();
    let mission = launch.mission.as_deref();
    of_its_own(snapshot, caller, mission, &sessions, CLOSES)
}

/// Whether the lead `lead` may set aside work nothing proves (ADR 0058), done
/// by these `workers`: each a session, and who launched it when it is no longer
/// listed. Those under it or under nobody, never one another lead has, running
/// or not. The person passes before.
pub(crate) fn may_set_aside(
    snapshot: &Snapshot,
    lead: &UiAgent,
    workers: &[(String, Option<String>)],
) -> Result<(), String> {
    const KEY: &str = "The person can, in volee, with `s` in their Worktrees view";
    if workers.is_empty() {
        return Err(format!(
            "refused: volee knows no agent that worked in this worktree. {KEY}"
        ));
    }
    let find = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
    // The lead of an agent, or that agent when it is one.
    let lead_of = |id: &str| {
        find(id)
            .filter(|agent| agent.place == Place::Lead)
            .or_else(|| lead_above(snapshot, id))
    };
    let other = workers.iter().find_map(|(session, asked_by)| {
        let of = if find(session).is_some() {
            Some(session)
        } else {
            asked_by.as_ref()
        };
        of.and_then(|id| lead_of(id))
            .filter(|above| above.session_id != lead.session_id)
    });
    match other {
        Some(other) => Err(format!(
            "refused: this work is under the lead {}, not under {}. {KEY}",
            display_name(other),
            display_name(lead)
        )),
        None => Ok(()),
    }
}

/// Whether `caller` may decide for the person with the interface's own call:
/// a permission, or a question without the check of its role that
/// `decisions.answer` makes.
pub(crate) fn may_decide(caller: &Caller) -> Result<(), String> {
    person_only(
        caller,
        "decides here. A lead they let answer for them answers a question with `volee answer`",
    )
}

/// The lead that `caller` is, when it asks to do in the person's place what
/// they do with a key (ADR 0036). `Ok(None)`: it is the person. `what` is the
/// act, for the refusal of any other agent.
pub(crate) fn acting_lead<'a>(
    snapshot: &'a Snapshot,
    caller: &Caller,
    what: &str,
) -> Result<Option<&'a UiAgent>, String> {
    let id = match caller {
        Caller::Person => return Ok(None),
        Caller::Unknown(doubt) => {
            return Err(format!(
                "refused: only the person, or a lead they asked, {what}, and volee cannot tell \
                 who asks: {doubt}"
            ));
        }
        Caller::Agent(id) => id,
    };
    let who = snapshot.agents.iter().find(|a| a.session_id == *id);
    match who {
        Some(lead) if lead.place == Place::Lead => Ok(Some(lead)),
        Some(agent) => {
            let name = display_name(agent);
            let place = match agent.place {
                Place::Mission => "a coordinator",
                Place::Worker => "a worker",
                _ => "no lead",
            };
            Err(format!(
                "refused: {name} is {place}. Only the person, or a lead they asked, {what}"
            ))
        }
        None => Err(format!(
            "refused: only the person, or a lead they asked, {what}"
        )),
    }
}

/// Whether `session` is under the lead `lead`, at any depth. A session no
/// longer listed is where `asked_by`, who launched it, is.
pub(crate) fn is_under(
    snapshot: &Snapshot,
    lead: &str,
    session: &str,
    asked_by: Option<&str>,
) -> bool {
    let is_lead = |found: Option<&UiAgent>| found.is_some_and(|a| a.session_id == lead);
    if snapshot.agents.iter().any(|a| a.session_id == session) {
        return is_lead(lead_above(snapshot, session));
    }
    asked_by.is_some_and(|parent| parent == lead || is_lead(lead_above(snapshot, parent)))
}

/// Whether `caller` may say that these sessions, or the agents of this
/// mission, are being ended on purpose (ADR 0030): by the rule of
/// [`may_close`], so that a close never stops halfway.
pub(crate) fn may_end(
    snapshot: &Snapshot,
    caller: &Caller,
    params: &EndingParams,
) -> Result<(), String> {
    let mission = params.mission.as_deref();
    of_its_own(snapshot, caller, mission, &params.sessions, ENDS)
}

/// Whether `caller` may close this mission: the person, the lead it is under,
/// or any lead when no running lead is above it (nobody, or one that ended).
/// A coordinator never closes its own (ADR 0028).
pub(crate) fn may_close(snapshot: &Snapshot, caller: &Caller, mission: &str) -> Result<(), String> {
    of_its_own(snapshot, caller, Some(mission), &[], CLOSES)
}

fn of_its_own(
    snapshot: &Snapshot,
    caller: &Caller,
    mission: Option<&str>,
    sessions: &[String],
    what: &str,
) -> Result<(), String> {
    let Some(lead) = acting_lead(snapshot, caller, what)? else {
        return Ok(());
    };
    // Those a first close left behind are taken up by a second one.
    let of_it = |a: &UiAgent| {
        mission.is_some() && (a.mission.as_deref() == mission || a.left_by.as_deref() == mission)
    };
    let concerned = |a: &&UiAgent| a.place != Place::Lead && of_it(a);
    let members: Vec<&UiAgent> = snapshot.agents.iter().filter(concerned).collect();
    if let Some(other) = members
        .iter()
        .filter_map(|a| lead_above(snapshot, &a.session_id))
        .find(|above| above.alive && above.session_id != lead.session_id)
    {
        return Err(format!(
            "refused: this mission is under the lead {}. Only that lead, or the person, {what}",
            display_name(other)
        ));
    }
    let own = |id: &String| {
        members.iter().any(|a| a.session_id == *id)
            || is_under(snapshot, &lead.session_id, id, None)
    };
    if sessions.iter().all(own) {
        Ok(())
    } else {
        Err(format!(
            "refused: these agents are not under the lead {}, nor in the mission it closes",
            display_name(lead)
        ))
    }
}

const CLOSES: &str = "closes a mission, and no lead one that is under another";
const ENDS: &str = "says that an agent is ended on purpose, and a lead only of those under it";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_person_or_the_lead_above_says_what_is_ended() {
        let mut tree = tree();
        for agent in &mut tree.agents {
            if ["coord", "api"].contains(&agent.session_id.as_str()) {
                agent.mission = Some("refunds".to_owned());
            }
        }
        let by = |id: &str| Caller::Agent(id.to_owned());
        let one = EndingParams::ends("api");
        let mission = EndingParams {
            sessions: vec!["coord".to_owned()],
            mission: Some("refunds".to_owned()),
            ends: true,
            by: None,
        };
        for asked in [&one, &mission] {
            assert_eq!(may_end(&tree, &Caller::Person, asked), Ok(()));
            assert_eq!(may_end(&tree, &by("boss"), asked), Ok(()));
            for caller in [by("other"), by("coord"), by("api"), by("solo")] {
                assert!(may_end(&tree, &caller, asked).is_err(), "{caller:?}");
            }
            assert!(may_end(&tree, &Caller::Unknown(Doubt::Unlisted), asked).is_err());
        }
        assert_eq!(may_close(&tree, &Caller::Person, "refunds"), Ok(()));
        assert_eq!(may_close(&tree, &by("boss"), "refunds"), Ok(()));
        for caller in [
            by("other"),
            by("coord"),
            by("api"),
            Caller::Unknown(Doubt::Unlisted),
        ] {
            let refused = may_close(&tree, &caller, "refunds").unwrap_err();
            assert!(refused.contains("refused"), "{refused}");
        }
        // Another agent slipped in with its own mission.
        let mut mixed = mission.clone();
        mixed.sessions.push("solo".to_owned());
        assert!(may_end(&tree, &by("boss"), &mixed).is_err());
        // One linked to the mission with no agent above it.
        tree.agents[4].mission = Some("refunds".to_owned());
        assert_eq!(may_end(&tree, &by("boss"), &mixed), Ok(()));
    }

    #[test]
    fn an_agent_launches_but_gives_no_role_with_a_record() {
        let tree = tree();
        let by = |id: &str| Caller::Agent(id.to_owned());
        let launch = |id: &str, kind: Place, session: Option<&str>| LaunchRecord {
            id: id.to_owned(),
            kind,
            name: "new".to_owned(),
            session_id: session.map(str::to_owned),
            parent: Some("coord".to_owned()),
            mission: Some("refunds".to_owned()),
            cwd: "/shop".into(),
            ..LaunchRecord::default()
        };
        let new = launch("l1", Place::Worker, None);
        // `volee launch`: before the session, then with its id once listed.
        for caller in [
            by("coord"),
            by("boss"),
            Caller::Unknown(Doubt::Unlisted),
            Caller::Person,
        ] {
            assert_eq!(may_put(&tree, &caller, &new, None), Ok(()));
        }
        let started = launch("l1", Place::Worker, Some("api"));
        assert_eq!(may_put(&tree, &by("coord"), &started, Some(&new)), Ok(()));
        // Itself, or another, made a lead.
        for session in ["coord", "api"] {
            let lead = launch("l2", Place::Lead, Some(session));
            assert!(may_put(&tree, &by("coord"), &lead, None).is_err());
            assert!(may_put(&tree, &Caller::Unknown(Doubt::Unlisted), &lead, None).is_err());
            assert_eq!(may_put(&tree, &Caller::Person, &lead, None), Ok(()));
        }
        // By its name, or over what was launched.
        let mut named = launch("l3", Place::Lead, None);
        named.name = "the-coord".to_owned();
        named.cwd = tree.agents[1].cwd.clone();
        assert!(may_put(&tree, &by("coord"), &named, None).is_err());
        let lead = launch("l1", Place::Lead, None);
        assert!(may_put(&tree, &by("coord"), &lead, Some(&new)).is_err());

        // Or as the session of a lead it says it launches.
        let named = launch("l4", Place::Lead, Some("coord"));
        assert!(
            may_put(
                &tree,
                &by("coord"),
                &named,
                Some(&launch("l4", Place::Lead, None))
            )
            .is_err()
        );

        // The name of one that ended is free again.
        let mut ended = tree.clone();
        ended.agents[2].alive = false;
        ended.agents[2].cwd = "/shop/.claude/worktrees/api".into();
        let mut again = launch("l5", Place::Worker, None);
        again.name = "the-api".to_owned();
        assert_eq!(may_put(&ended, &by("coord"), &again, None), Ok(()));
        // That of a running session is not, even one started by hand: until
        // the new one has its id, the record would be of that one.
        ended.agents[4].cwd = "/shop".into();
        again.name = "the-solo".to_owned();
        let why = may_put(&ended, &by("coord"), &again, None).unwrap_err();
        assert!(why.contains("already called the-solo"), "{why}");
        assert_eq!(may_put(&ended, &Caller::Person, &again, None), Ok(()));

        // Taking one back: a launch that failed, by who made it.
        assert_eq!(may_forget(&tree, &by("coord"), &new), Ok(()));
        assert!(may_forget(&tree, &by("solo"), &new).is_err());
        assert!(may_forget(&tree, &by("coord"), &started).is_err());
        assert!(may_forget(&tree, &by("other"), &started).is_err());
        assert_eq!(may_forget(&tree, &by("boss"), &started), Ok(()));
        assert_eq!(may_forget(&tree, &Caller::Person, &started), Ok(()));
    }

    /// Who may close `refunds`, and announce it: both answer the same.
    fn closers(tree: &Snapshot) -> Vec<&'static str> {
        let ending = EndingParams {
            sessions: vec!["coord".to_owned(), "api".to_owned()],
            mission: Some("refunds".to_owned()),
            ends: true,
            by: None,
        };
        ["boss", "other", "coord", "api", "solo"]
            .into_iter()
            .filter(|id| {
                let caller = Caller::Agent((*id).to_owned());
                let may = may_close(tree, &caller, "refunds").is_ok();
                assert_eq!(may, may_end(tree, &caller, &ending).is_ok(), "{id}");
                may
            })
            .collect()
    }

    #[test]
    fn a_mission_no_running_lead_is_above_is_closed_by_any_lead() {
        let mut tree = tree();
        for agent in &mut tree.agents[1..3] {
            agent.mission = Some("refunds".to_owned());
        }
        assert_eq!(closers(&tree), ["boss"]);
        let why = may_close(&tree, &Caller::Agent("other".to_owned()), "refunds").unwrap_err();
        assert!(why.contains("under the lead the-boss"), "{why}");
        // Its lead ended.
        tree.agents[0].alive = false;
        assert_eq!(closers(&tree), ["boss", "other"]);
        // Started under nobody.
        tree.agents[0].alive = true;
        tree.agents[1].parent = None;
        assert_eq!(closers(&tree), ["boss", "other"]);
        // Closed once: what it left moved under a lead.
        for agent in &mut tree.agents[1..3] {
            agent.mission = None;
            agent.left_by = Some("refunds".to_owned());
            agent.parent = Some("other".to_owned());
        }
        assert_eq!(closers(&tree), ["other"]);
    }

    fn agent(id: &str, place: Place, parent: Option<&str>, pid: u32) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            name: Some(format!("the-{id}")),
            place,
            parent: parent.map(str::to_owned),
            alive: true,
            pid: Some(pid),
            ..UiAgent::default()
        }
    }

    fn tree() -> Snapshot {
        Snapshot {
            agents: vec![
                agent("boss", Place::Lead, None, 10),
                agent("coord", Place::Mission, Some("boss"), 20),
                agent("api", Place::Worker, Some("coord"), 30),
                agent("other", Place::Lead, None, 40),
                agent("solo", Place::Own, None, 50),
            ],
            ..Snapshot::default()
        }
    }

    fn by(id: &str) -> Caller {
        Caller::Agent(id.to_owned())
    }

    #[test]
    fn only_the_lead_above_answers_and_only_when_it_is_on() {
        let tree = tree();
        let lead = may_answer(&tree, &by("boss"), "api", true).expect("its lead, two up");
        assert_eq!(lead.map(|l| l.session_id.as_str()), Some("boss"));
        assert!(may_answer(&tree, &by("boss"), "coord", true).is_ok());
        for (who, said) in [
            ("coord", "is a coordinator"),
            ("api", "is a worker"),
            ("other", "is not the lead above the-api"),
            ("solo", "is no lead"),
        ] {
            let why = may_answer(&tree, &by(who), "api", true).expect_err(who);
            assert!(why.contains(said) && why.contains("the-boss"), "{why}");
        }
        assert!(may_answer(&tree, &Caller::Unknown(Doubt::Unlisted), "api", true).is_err());
        let off = may_answer(&tree, &by("boss"), "api", false).expect_err("off");
        assert!(off.contains(LINE) && off.contains("For you"), "{off}");
        // A lead does not answer its own question.
        assert!(may_answer(&tree, &by("boss"), "boss", true).is_err());
        // The person always does.
        assert_eq!(may_answer(&tree, &Caller::Person, "api", false), Ok(None));
    }

    #[test]
    fn no_agent_links_its_way_above_the_one_that_asks() {
        let tree = tree();
        assert_eq!(may_link(&tree, &Caller::Person, "api"), Ok(()));
        assert_eq!(may_link(&tree, &by("boss"), "api"), Ok(()));
        assert_eq!(may_link(&tree, &by("boss"), "solo"), Ok(()));
        // A coordinator that would make itself a lead, a worker, a session on
        // its own, and a lead that would take another's worker.
        for (who, session) in [("coord", "coord"), ("api", "api"), ("solo", "solo")] {
            let why = may_link(&tree, &by(who), session).expect_err(who);
            assert!(why.contains("only the person or a lead"), "{why}");
        }
        let why = may_link(&tree, &by("other"), "api").expect_err("another's");
        assert!(why.contains("the-boss"), "{why}");
        assert!(may_link(&tree, &Caller::Unknown(Doubt::Unlisted), "api").is_err());
    }

    /// A caller in a terminal, run by `pids`.
    fn typed(pids: &[u32]) -> Line {
        Line {
            pids: pids.to_vec(),
            ..Line::typed(0)
        }
    }

    #[test]
    fn the_process_says_who_calls_before_what_it_says() {
        let tree = tree();
        let who = |line: Option<&Line>, says: Option<&str>| caller(&tree, line, says);
        // A worker's command that claims to be the lead.
        assert_eq!(who(Some(&typed(&[99, 98, 30, 5])), Some("boss")), by("api"));
        // And one that hides what it is.
        assert_eq!(who(Some(&typed(&[99, 30])), None), by("api"));
        // The rights of a lead are for its own session, not for who names it.
        assert_eq!(
            who(Some(&typed(&[99, 98])), Some("boss")),
            Caller::Unknown(Doubt::Unproven)
        );
        let mut runs = tree.clone();
        runs.agents[0].pid = Some(98);
        assert_eq!(
            caller(&runs, Some(&typed(&[99, 98])), Some("boss")),
            by("boss")
        );
        // Resumed: the same session, whose new process is not listed yet.
        runs.agents[0].alive = false;
        let resumed = Line {
            agent: true,
            ..typed(&[99, 97])
        };
        let doubt = caller(&runs, Some(&resumed), Some("boss"));
        assert_eq!(doubt, Caller::Unknown(Doubt::Unlisted));
        let why = acting_lead(&runs, &doubt, "merges").unwrap_err();
        assert!(why.contains("wait, then try again"), "{why}");
        assert_eq!(
            who(Some(&typed(&[99, 98])), Some("nobody")),
            Caller::Unknown(Doubt::Unlisted)
        );
        assert_eq!(who(Some(&typed(&[99, 98])), None), Caller::Person);
        // Nothing says who runs it: not the person for all that.
        assert_eq!(who(None, None), Caller::Unknown(Doubt::Unread));
        assert_eq!(who(None, Some("api")), by("api"));
        assert!(may_decide(&Caller::Unknown(Doubt::Unread)).is_err());
        assert!(may_decide(&by("boss")).is_err());
        assert_eq!(may_decide(&Caller::Person), Ok(()));
        // The process of a session that ended may be another program's now.
        let mut ended = tree.clone();
        ended.agents[2].alive = false;
        assert_eq!(caller(&ended, Some(&typed(&[30])), None), Caller::Person);
    }

    #[test]
    fn in_doubt_it_is_not_the_person() {
        let tree = tree();
        let who = |line: &Line, says: Option<&str>| caller(&tree, Some(line), says);
        // An agent that just started, not listed yet: with a terminal or not,
        // whatever it says or hides.
        for terminal in [true, false] {
            let agent = Line {
                agent: true,
                terminal,
                ..typed(&[99, 98])
            };
            for says in [None, Some("nobody"), Some("boss")] {
                assert_eq!(who(&agent, says), Caller::Unknown(Doubt::Unlisted));
            }
        }
        // What an agent left in the background, once its parents are gone.
        let detached = Line {
            terminal: false,
            ..typed(&[99])
        };
        assert_eq!(who(&detached, None), Caller::Unknown(Doubt::NoTerminal));
        // It says whose it is: it has the rights of that one, no more.
        assert_eq!(who(&detached, Some("api")), by("api"));
        // The person, by ssh: `ssh machine volee tell ...` has no terminal.
        let ssh = Line {
            ssh: true,
            ..detached
        };
        assert_eq!(who(&ssh, None), Caller::Person);
    }

    #[test]
    fn a_lead_sets_aside_what_is_under_it_or_under_nobody_and_never_under_another() {
        let mut tree = tree();
        let mut other = tree.agents[0].clone();
        other.session_id = "other".to_owned();
        other.name = Some("other".to_owned());
        other.alive = false;
        tree.agents.push(other);
        let may = |lead: &str, workers: &[(&str, Option<&str>)]| {
            let lead = tree.agents.iter().find(|a| a.session_id == lead).unwrap();
            let workers: Vec<_> = workers
                .iter()
                .map(|(id, by)| ((*id).to_owned(), by.map(str::to_owned)))
                .collect();
            may_set_aside(&tree, lead, &workers)
        };
        assert_eq!(may("boss", &[("api", None)]), Ok(()));
        assert_eq!(may("boss", &[("solo", None)]), Ok(()));
        // No longer listed: where who launched it is, or nobody any more.
        assert_eq!(may("boss", &[("gone", Some("coord"))]), Ok(()));
        assert_eq!(may("boss", &[("gone", Some("gone-too"))]), Ok(()));
        assert_eq!(may("boss", &[("gone", None)]), Ok(()));
        for workers in [
            &[("api", None)][..],
            &[("solo", None), ("api", None)],
            &[("gone", Some("coord"))],
            &[("gone", Some("boss"))],
            // Its own worktree.
            &[("boss", None)],
        ] {
            let why = may("other", workers).unwrap_err();
            assert!(why.contains("under the lead the-boss"), "{why}");
        }
        // A lead that stopped is still the one above.
        assert!(may("boss", &[("gone", Some("other"))]).is_err());
        assert!(may("boss", &[]).unwrap_err().contains("knows no agent"));
    }

    #[test]
    fn who_volee_cannot_tell_makes_no_lead_and_takes_back_only_what_nobody_listed_launched() {
        let tree = tree();
        let unknown = Caller::Unknown(Doubt::NoTerminal);
        let launch = |kind: Place, session: Option<&str>, parent: Option<&str>| LaunchRecord {
            id: "l1".to_owned(),
            kind,
            name: "new".to_owned(),
            session_id: session.map(str::to_owned),
            parent: parent.map(str::to_owned),
            cwd: "/shop".into(),
            ..LaunchRecord::default()
        };
        assert!(may_put(&tree, &unknown, &launch(Place::Lead, None, None), None).is_err());
        let first = launch(Place::Worker, None, Some("just-started"));
        assert_eq!(may_put(&tree, &unknown, &first, None), Ok(()));
        // Its worker is not a session that was there already.
        let taken = launch(Place::Worker, Some("solo"), Some("just-started"));
        for caller in [&unknown, &by("coord")] {
            assert!(may_put(&tree, caller, &taken, Some(&first)).is_err());
        }
        // The one that came is.
        let mut came = tree.clone();
        came.agents[4].name = Some("new".to_owned());
        came.agents[4].cwd = "/shop/.claude/worktrees/new".into();
        assert_eq!(may_put(&came, &unknown, &taken, Some(&first)), Ok(()));

        assert_eq!(may_forget(&tree, &unknown, &first), Ok(()));
        for parent in [None, Some("boss")] {
            let other = launch(Place::Worker, None, parent);
            assert!(may_forget(&tree, &unknown, &other).is_err(), "{parent:?}");
        }
    }

    #[test]
    fn only_a_lead_acts_for_the_person_and_only_on_what_is_under_it() {
        let mut snapshot = tree();
        snapshot.agents.push(agent("alone", Place::Own, None, 70));
        let act = |caller: &Caller| {
            acting_lead(&snapshot, caller, "merges").map(|l| l.map(|a| a.session_id.clone()))
        };
        assert_eq!(act(&Caller::Person), Ok(None));
        for found in &snapshot.agents {
            let id = found.session_id.clone();
            let done = act(&Caller::Agent(id.clone()));
            if found.place == Place::Lead {
                assert_eq!(done, Ok(Some(id)));
            } else {
                assert!(done.unwrap_err().contains("Only the person"), "{id}");
            }
        }
        assert!(act(&Caller::Unknown(Doubt::Unlisted)).is_err());
        assert!(act(&Caller::Agent("gone".to_owned())).is_err());
        // What is listed is where the tree puts it, whoever launched it.
        for found in &snapshot.agents {
            let id = &found.session_id;
            let above = lead_above(&snapshot, id).map(|a| a.session_id.clone());
            for lead in snapshot.agents.iter().filter(|a| a.place == Place::Lead) {
                assert_eq!(
                    is_under(&snapshot, &lead.session_id, id, Some(&lead.session_id)),
                    above.as_ref() == Some(&lead.session_id),
                    "{id}"
                );
            }
        }
        // What ended and left the list is where its launcher is.
        let lead = snapshot
            .agents
            .iter()
            .find(|a| a.place == Place::Lead)
            .unwrap();
        assert!(is_under(
            &snapshot,
            &lead.session_id,
            "ended",
            Some(&lead.session_id)
        ));
        assert!(!is_under(
            &snapshot,
            &lead.session_id,
            "ended",
            Some("alone")
        ));
        assert!(!is_under(&snapshot, &lead.session_id, "ended", None));
    }

    #[test]
    fn a_cycle_of_parents_ends() {
        let mut tree = tree();
        tree.agents[0].parent = Some("api".to_owned());
        assert_eq!(above(&tree, "api").len(), 2);
    }

    #[test]
    fn the_setting_is_read_live_and_off_when_the_file_is_broken() {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("config.lua");
        let setting = Setting::new(file.clone());
        assert!(!setting.on(), "no file");
        std::fs::write(&file, format!("return {{ {LINE} }}")).expect("written");
        assert!(setting.on());
        std::fs::write(&file, "return { lead = { answers = } } -- broken").expect("written");
        assert!(!setting.on());
    }

    /// A question of `api`, asked at 0 and held ten minutes.
    fn asked(id: &str) -> Snapshot {
        let mut tree = tree();
        tree.lead_answers = true;
        tree.decisions.push(DecisionCard {
            id: id.to_owned(),
            kind: DecisionKind::Question,
            session_id: "api".to_owned(),
            tool_name: "AskUserQuestion".to_owned(),
            summary: "Publish?".to_owned(),
            tool_input: serde_json::Value::Null,
            suggestions: Vec::new(),
            questions: serde_json::Value::Null,
            created_at: 0,
            expires_at: 600_000,
            asked_by: None,
        });
        tree
    }

    fn calls(tree: &Snapshot, now: i64) -> bool {
        !calls_the_person(tree, volee_config::Reports::default(), now)
            .0
            .decisions
            .is_empty()
    }

    #[test]
    fn a_question_the_lead_has_is_silent_then_calls_the_person_when_nobody_answers() {
        let mut tree = asked("d1");
        assert_eq!(
            calls_the_person(&tree, volee_config::Reports::default(), 0).1,
            Some(LEAD_FIRST_MS)
        );
        assert!(!calls(&tree, LEAD_FIRST_MS - 1));
        assert!(calls(&tree, LEAD_FIRST_MS));
        assert_eq!(
            calls_the_person(&tree, volee_config::Reports::default(), LEAD_FIRST_MS).1,
            None
        );
        // The badge of the live view follows the same time.
        let first = lead_first(&tree, volee_config::Reports::default());
        assert_eq!(first.get("d1"), Some(&LEAD_FIRST_MS));
        // Held for less: it rings while volee can still answer it.
        tree.decisions[0].expires_at = 60_000;
        assert!(!calls(&tree, 29_999) && calls(&tree, 30_000));
    }

    #[test]
    fn a_request_that_is_the_persons_calls_them_at_once() {
        // The setting is off.
        let mut off = asked("d1");
        off.lead_answers = false;
        assert!(calls(&off, 0));
        // A question for them by name, and a permission.
        assert!(calls(&asked("msg:1"), 0));
        let mut permission = asked("d1");
        permission.decisions[0].kind = DecisionKind::Permission;
        assert!(calls(&permission, 0));
        assert!(lead_first(&permission, volee_config::Reports::default()).is_empty());
    }

    #[test]
    fn a_question_whose_lead_cannot_answer_calls_the_person_at_once() {
        // No lead above.
        let mut alone = asked("d1");
        alone.decisions[0].session_id = "solo".to_owned();
        assert!(calls(&alone, 0));
        // It is stopped, or its process is gone.
        let mut stopped = asked("d1");
        stopped.agents[0].state = Some(AgentState::Stopped);
        assert!(calls(&stopped, 0));
        let mut gone = asked("d1");
        gone.agents[0].alive = false;
        assert!(calls(&gone, 0));
        // volee could not bring it the question; an older failure says nothing.
        let mut unreached = asked("d1");
        let failed = |created_at| volee_proto::report::ReportView {
            state: NoticeState::NotDelivered,
            summary: String::new(),
            created_at,
            via: None,
            why: None,
            waiting: 0,
        };
        unreached.agents[0].report = Some(failed(1));
        assert!(calls(&unreached, 2));
        unreached.agents[0].report = Some(failed(-1));
        assert!(!calls(&unreached, 2));
        // The person's settings: volee tells it nothing, or does not wake it.
        let with = |state, enabled, wake| {
            let mut tree = asked("d1");
            tree.agents[0].state = Some(state);
            let reports = volee_config::Reports { enabled, wake };
            !calls_the_person(&tree, reports, 0).0.decisions.is_empty()
        };
        assert!(with(AgentState::Working, false, true));
        assert!(with(AgentState::Idle, true, false));
        assert!(
            !with(AgentState::Working, true, false),
            "its next hook says it"
        );
        assert!(!with(AgentState::Idle, true, true));
    }
}
