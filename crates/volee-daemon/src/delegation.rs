//! Who may answer a question held for the person (ADR 0031): the person, and,
//! when they turned it on (`lead.answers`, in volee's settings or in
//! `config.lua`), the lead above the agent that asks.
//!
//! Who calls is read from the machine, not from what the caller says: the
//! process at the other end of the socket, and its ancestors, against the
//! processes of the agents volee lists. What it says of itself
//! (`CLAUDE_CODE_SESSION_ID`) only counts when no ancestor is an agent. The
//! person is known by what the machine shows too, a terminal and no agent
//! above; in doubt, it is not them (ADR 0059).
//! Everything that decides is pure.

use std::collections::BTreeMap;
use std::sync::Arc;

use volee_core::state::AgentState;
use volee_mux::process::Line;
use volee_proto::mission::display_name;
use volee_proto::notice::NoticeState;
use volee_proto::records::{EndingParams, LaunchRecord};
use volee_proto::ui::{
    DecisionCard, DecisionKind, Place, Snapshot, UiAgent, UnansweredAbove, WaitsForPerson,
};

/// What turns it on, as the person writes it.
pub(crate) const LINE: &str = "lead = { answers = true }";

/// How long a question is the lead's before it rings for the person: a wake a
/// minute at most, and the time of a turn. Half of its hold when that is
/// shorter: what nobody answers must ring while volee can still answer it.
const LEAD_FIRST_MS: i64 = 2 * 60_000;

pub(crate) use volee_proto::waits::ABOVE_FIRST_MS;

/// Whether a lead may answer for the person, as the settings say now.
#[derive(Debug)]
pub(crate) struct Setting {
    live: Arc<crate::settings::Live>,
}

impl Setting {
    pub(crate) fn new(live: Arc<crate::settings::Live>) -> Self {
        Self { live }
    }

    /// Whether the lead may answer for the person, now, for who may wait: the
    /// files may be read. Those that do not load leave it off.
    pub(crate) fn on(&self) -> bool {
        self.live.on(crate::settings::ANSWERS)
    }
}

/// Whether the lead answers for one agent: what the person said of that agent,
/// else what they said for all.
pub(crate) fn answers_for(general: bool, own: Option<bool>) -> bool {
    own.unwrap_or(general)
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
    /// It has a terminal and no agent above, and names a session that is not
    /// there: a terminal that an agent once opened keeps that name.
    Inherited,
}

impl std::fmt::Display for Doubt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unread => {
                "the running programs could not be read, or it ended before they were. Try again"
            }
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
            Self::Inherited => {
                "its environment names an agent (CLAUDE_CODE_SESSION_ID) that does not run it. A \
                 terminal opened by an agent keeps that name: the person runs the command with \
                 `env -u CLAUDE_CODE_SESSION_ID` before it"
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
    let own_terminal = line.is_some_and(|line| line.terminal && !line.agent);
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
            Some(agent) if agent.place != Place::Lead => Caller::Agent(agent.session_id.clone()),
            _ if own_terminal => Caller::Unknown(Doubt::Inherited),
            // The rights of a lead are the person's: a word does not give them.
            Some(_) => Caller::Unknown(Doubt::Unproven),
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

/// Whether `above` is told now of what an agent under it asked at `since`: it is
/// there, volee reached it, and the person's `reports` let volee tell it.
fn hears(above: &UiAgent, since: i64, reports: volee_config::Reports) -> bool {
    let gone = !above.alive || matches!(above.state, Some(AgentState::Stopped | AgentState::Lost));
    let unreached = above.report.as_ref().is_some_and(|report| {
        report.state == NoticeState::NotDelivered && report.created_at >= since
    });
    let rests = matches!(above.state, Some(AgentState::Idle | AgentState::Done));
    reports.enabled && !gone && !unreached && (reports.wake || !rests)
}

/// Gives to the person the questions that ended a turn and that the agent above did
/// not answer in time, or cannot (ADR 0065). When the next one is theirs, if any.
/// `long_after` is from when such a question has waited too long.
pub(crate) fn hand_over(
    snapshot: &mut Snapshot,
    reports: volee_config::Reports,
    (now, long_after): (i64, i64),
) -> Option<i64> {
    let theirs_at = |agent: &UiAgent| {
        let asked = agent.asks_above.as_ref()?;
        let above = above(snapshot, &agent.session_id);
        let hears = above
            .first()
            .is_some_and(|a| hears(a, asked.since, reports));
        match hears {
            // Its work is done: it offers more, and the one above may leave it there.
            true if asked.offer => None,
            true => Some(asked.since + ABOVE_FIRST_MS),
            false => Some(now),
        }
    };
    let due: Vec<Option<i64>> = snapshot.agents.iter().map(theirs_at).collect();
    for (agent, at) in snapshot.agents.iter_mut().zip(&due) {
        agent.unanswered_above = None;
        if at.is_some_and(|at| at <= now)
            && let Some(asked) = agent.asks_above.take()
        {
            // A question, not a guess from its words: it says where it comes from, so
            // that nothing forgets it by itself (ADR 0079, 5.13), and when it is old.
            agent.unanswered_above = Some(UnansweredAbove {
                long: now - asked.since >= long_after,
            });
            agent.waits_for_person = Some(WaitsForPerson {
                since: asked.since,
                why: asked.why,
                declared: false,
            });
        }
    }
    due.into_iter().flatten().filter(|at| *at > now).min()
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
    let mut agents = snapshot.agents.iter();
    let asks = agents.find(|agent| agent.session_id == card.session_id);
    let own = asks.and_then(|agent| agent.lead_answers);
    if !answers_for(snapshot.lead_answers, own)
        || card.kind != DecisionKind::Question
        || card.id.starts_with(crate::questions::CARD_PREFIX)
        || card.id.starts_with(volee_proto::prepare::CARD_PREFIX)
        || card.is_about_settings()
    {
        return None;
    }
    let lead = lead_above(snapshot, &card.session_id)?;
    if !hears(lead, card.created_at, reports) {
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
             for them ({LINE} in config.lua, or in volee's settings). It stays in their For you, and in the terminal of \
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

/// Why `agent` is known not to be the one `launch` started, in words. Claude Code may
/// list a session before it gives its name: that says nothing against it.
fn is_not_of(agent: &UiAgent, launch: &LaunchRecord) -> Option<String> {
    let short: String = agent.session_id.chars().take(8).collect();
    let name = agent.name.as_ref().filter(|name| **name != launch.name);
    if agent.place == launch.kind {
        None
    } else if agent.place != Place::Own {
        Some(format!("{short} has a place of its own"))
    } else if let Some(name) = name {
        Some(format!("{short} is called {name}, and not {}", launch.name))
    } else if !agent.cwd.starts_with(&launch.cwd) {
        Some(format!("{short} works in {}", agent.cwd.display()))
    } else {
        None
    }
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

/// What volee knows of the sessions a launch names, now and before.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Past {
    /// The session it names was there before it, or is that of another launch.
    pub(crate) taken: bool,
    /// Several sessions have the start of the id it gives.
    pub(crate) several: bool,
    /// The session it named until now did come.
    pub(crate) came: bool,
}

/// Whether `caller` launched `launch`. An agent that just started may launch
/// already: its launch names a session volee does not list. Never one of the
/// person or of another.
fn launched(snapshot: &Snapshot, caller: &Caller, launch: &LaunchRecord) -> bool {
    let by = launch.launched_by.as_ref().or(launch.parent.as_ref());
    match caller {
        Caller::Person => true,
        Caller::Agent(id) => by == Some(id),
        Caller::Unknown(_) => {
            by.is_some_and(|id| !snapshot.agents.iter().any(|a| a.session_id == *id))
        }
    }
}

/// Whether `caller` may write this launch, `known` being what was written
/// under its id. Launching a worker or a mission is anyone's, an agent just
/// started or with no role included; a lead has rights of its own, so only the
/// person or a lead launches one (ADR 0015). A launch is written once, since a
/// resume runs what it says: then the session that came is added to it, by who
/// launched it. Nobody but the person writes one over a session that is there,
/// or was. What an agent says of that session gives it nothing until it is proven
/// ([`crate::launches::from_client`]).
pub(crate) fn may_put(
    snapshot: &Snapshot,
    caller: &Caller,
    launch: &LaunchRecord,
    known: Option<&LaunchRecord>,
    past: Past,
) -> Result<(), String> {
    const THERE: &str = "refused: that session was there before this launch";
    if *caller == Caller::Person {
        return Ok(());
    }
    if launch.kind == Place::Lead {
        acting_lead(snapshot, caller, "launches another lead")?;
    }
    let listed = snapshot.agents.iter().find(|a| launch.is_of(&a.session_id));
    let Some(known) = known.map(LaunchRecord::as_said) else {
        if past.taken || listed.is_some() {
            return Err(THERE.to_owned());
        }
        // volee's client knows the session of a launch before it starts only for
        // a tab, where it gives Claude Code the id of the launch itself.
        let named = launch.session_id.as_ref();
        if named.is_some_and(|id| *id != launch.id) || launch.short_id.is_some() {
            return Err("refused: only the person launches over a session they name".to_owned());
        }
        return match session_of(snapshot, launch) {
            Some(agent) => may_link(snapshot, caller, &agent.session_id).map_err(|_| {
                format!(
                    "refused: a running session is already called {} there. Launch under another \
                     name",
                    launch.name
                )
            }),
            None => Ok(()),
        };
    };
    // Without what the daemon noted on it since.
    let said = |l: &LaunchRecord| {
        let mut said = LaunchRecord {
            session_id: None,
            short_id: None,
            said: None,
            left_by: None,
            taken_by: None,
            trees: None,
            seat: None,
            done_at: None,
            ..l.clone()
        };
        crate::launches::not_said(&mut said);
        said
    };
    if said(&known) != said(launch) {
        return Err("refused: what was launched does not change".to_owned());
    }
    let same = |said: &Option<String>, had: &Option<String>| said.is_none() || said == had;
    // The hook of its agent may prove the session before its client says it again: the
    // start of the id is then nothing new.
    let is_known = known.session_id.as_ref().is_some_and(|id| {
        let starts = |short: &String| {
            volee_proto::records::is_short(short) && id.starts_with(short.as_str())
        };
        same(&launch.session_id, &known.session_id) && launch.short_id.as_ref().is_none_or(starts)
    });
    if is_known
        || same(&launch.session_id, &known.session_id) && same(&launch.short_id, &known.short_id)
    {
        return Ok(());
    }
    // The start of an id is said once, as Claude Code gives it, and the whole id
    // that comes after starts with it.
    let short = known.short_id.as_ref().or(launch.short_id.as_ref());
    let agree = short.is_none_or(|short| {
        volee_proto::records::is_short(short)
            && launch.short_id.as_ref().is_none_or(|said| said == short)
            && (launch.session_id.as_ref()).is_none_or(|id| id.starts_with(short.as_str()))
    });
    if !agree {
        return Err("refused: another session already came for this launch".to_owned());
    }
    // volee chose the id of a session for a tab, and that tab was gone when its
    // worktree was ready: it has another one.
    let never_came = known.session_id.as_ref() == Some(&known.id) && !past.came;
    // A worker whose worktree was prepared is started by a program with nothing
    // above it.
    let starts = launched(snapshot, caller, &known)
        || known.kind == Place::Worker && matches!(caller, Caller::Unknown(_));
    if !starts || known.session_id.is_some() && !never_came {
        return Err("refused: only who launched it says which session came".to_owned());
    }
    if past.taken || listed.is_some_and(|a| *caller == Caller::Agent(a.session_id.clone())) {
        return Err(THERE.to_owned());
    }
    if let Some(why) = listed.and_then(|agent| is_not_of(agent, launch)) {
        return Err(format!(
            "refused: that is not the session of this launch: {why}"
        ));
    }
    if past.several {
        return Err(
            "refused: several sessions have that start of an id, and volee cannot tell which one \
             came"
                .to_owned(),
        );
    }
    Ok(())
}

/// Whether `caller` may forget this launch: who launched it, when its session
/// never came, else by the rule of [`may_close`].
pub(crate) fn may_forget(
    snapshot: &Snapshot,
    caller: &Caller,
    launch: &LaunchRecord,
) -> Result<(), String> {
    let session = session_of(snapshot, launch).map(|a| a.session_id.clone());
    if *caller == Caller::Person || session.is_none() && launched(snapshot, caller, launch) {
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
    // One nobody coordinates may have no agent any more: it is still under the
    // lead who asked for it.
    let mut asked = snapshot.missions.iter().filter(|m| m.closed_on.is_none());
    let asked = asked
        .find(|m| mission == Some(m.name.as_str()))
        .and_then(|m| m.parent.as_deref())
        .and_then(|id| snapshot.agents.iter().find(|a| a.session_id == id))
        .filter(|a| a.place == Place::Lead);
    // Those a first close left behind are taken up by a second one.
    let of_it = |a: &UiAgent| {
        mission.is_some() && (a.mission.as_deref() == mission || a.left_by.as_deref() == mission)
    };
    let concerned = |a: &&UiAgent| a.place != Place::Lead && of_it(a);
    let members: Vec<&UiAgent> = snapshot.agents.iter().filter(concerned).collect();
    if let Some(other) = members
        .iter()
        .filter_map(|a| lead_above(snapshot, &a.session_id))
        .chain(asked)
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
            undone: Vec::new(),
            leaves: None,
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
    #[allow(clippy::too_many_lines)] // One launch, asked by everyone.
    fn an_agent_launches_but_gives_no_role_with_a_record() {
        let tree = tree();
        let new_here = Past::default();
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
        // A worker or a mission is anyone's to launch, with no role too.
        for kind in [Place::Worker, Place::Mission] {
            for caller in [
                by("coord"),
                by("boss"),
                by("solo"),
                by("api"),
                Caller::Unknown(Doubt::Unlisted),
                Caller::Person,
            ] {
                let new = launch("l1", kind, None);
                assert_eq!(may_put(&tree, &caller, &new, None, new_here), Ok(()));
            }
        }
        // A lead is the person's, or a lead's.
        let lead = launch("l2", Place::Lead, None);
        for caller in [Caller::Person, by("boss")] {
            assert_eq!(may_put(&tree, &caller, &lead, None, new_here), Ok(()));
        }
        for caller in [
            by("coord"),
            by("api"),
            by("solo"),
            Caller::Unknown(Doubt::Unlisted),
        ] {
            let why = may_put(&tree, &caller, &lead, None, new_here).unwrap_err();
            assert!(why.contains("the person"), "{why}");
        }

        // The session that came: by who launched it, once.
        let new = launch("l1", Place::Worker, None);
        let started = launch("l1", Place::Worker, Some("came"));
        let put = |caller: &Caller, now: &LaunchRecord, known: &LaunchRecord, past: Past| {
            may_put(&tree, caller, now, Some(known), past)
        };
        assert_eq!(put(&by("coord"), &started, &new, new_here), Ok(()));
        assert_eq!(put(&Caller::Person, &started, &new, new_here), Ok(()));
        // The daemon noted something on it meanwhile.
        let noted = LaunchRecord {
            starts_at: Some(1),
            wrote_at: Some(1),
            launched_by: Some("coord".to_owned()),
            ..new.clone()
        };
        assert_eq!(put(&by("coord"), &started, &noted, new_here), Ok(()));
        for caller in [by("boss"), by("api"), by("solo")] {
            assert!(put(&caller, &started, &new, new_here).is_err());
        }
        let other = launch("l1", Place::Worker, Some("another"));
        assert!(put(&by("coord"), &other, &started, new_here).is_err());
        // Not one that was there before.
        let taken = Past {
            taken: true,
            ..new_here
        };
        assert!(put(&by("coord"), &started, &new, taken).is_err());
        assert!(may_put(&tree, &by("boss"), &started, None, taken).is_err());
        let listed = launch("l3", Place::Worker, Some("solo"));
        for caller in [by("boss"), by("solo"), by("coord")] {
            assert!(may_put(&tree, &caller, &listed, None, new_here).is_err());
        }
        // The one volee chose for a tab that was gone.
        let chosen = launch("l1", Place::Worker, Some("l1"));
        let waiter = Caller::Unknown(Doubt::NoTerminal);
        assert_eq!(put(&waiter, &started, &chosen, new_here), Ok(()));
        let came = Past {
            came: true,
            ..new_here
        };
        assert!(put(&waiter, &started, &chosen, came).is_err());
        // The start of its id, as `claude --bg` gave it, then all of it.
        let begun = LaunchRecord {
            short_id: Some("28ea197e".to_owned()),
            ..new.clone()
        };
        let whole = |session: &str| LaunchRecord {
            session_id: Some(session.to_owned()),
            ..begun.clone()
        };
        assert_eq!(put(&by("coord"), &begun, &new, new_here), Ok(()));
        assert_eq!(put(&waiter, &begun, &chosen, new_here), Ok(()));
        assert_eq!(
            put(&by("coord"), &whole("28ea197e-1"), &begun, new_here),
            Ok(())
        );
        // The daemon wrote the whole id first.
        assert_eq!(
            put(&by("coord"), &begun, &whole("28ea197e-1"), new_here),
            Ok(())
        );
        assert!(put(&by("coord"), &whole("38ea197e-1"), &begun, new_here).is_err());
        assert!(put(&by("boss"), &begun, &new, new_here).is_err());
        assert!(put(&by("coord"), &begun, &new, taken).is_err());
        let several = Past {
            several: true,
            ..new_here
        };
        let why = put(&by("coord"), &begun, &new, several).unwrap_err();
        assert!(why.contains("cannot tell which one came"), "{why}");
        assert!(may_put(&tree, &by("coord"), &begun, None, new_here).is_err());
        for short in ["", "2", "38ea197e"] {
            let other = LaunchRecord {
                short_id: Some(short.to_owned()),
                ..new.clone()
            };
            assert!(
                put(&by("coord"), &other, &begun, new_here).is_err(),
                "{short}"
            );
        }
        // A mission waits for no worktree.
        let mission = launch("l1", Place::Mission, None);
        let named = launch("l1", Place::Mission, Some("came"));
        assert!(put(&waiter, &named, &mission, new_here).is_err());

        // What was launched does not change, whoever asks.
        for change in [
            LaunchRecord {
                kind: Place::Mission,
                ..new.clone()
            },
            LaunchRecord {
                options: vec!["--dangerously-skip-permissions".to_owned()],
                ..new.clone()
            },
            LaunchRecord {
                cwd: "/elsewhere".into(),
                ..new.clone()
            },
        ] {
            for caller in [by("coord"), by("boss"), waiter.clone()] {
                assert!(put(&caller, &change, &new, new_here).is_err(), "{change:?}");
            }
        }

        // The name of one that ended is free again.
        let mut ended = tree.clone();
        ended.agents[2].alive = false;
        ended.agents[2].cwd = "/shop/.claude/worktrees/api".into();
        let mut again = launch("l5", Place::Worker, None);
        again.name = "the-api".to_owned();
        assert_eq!(
            may_put(&ended, &by("coord"), &again, None, new_here),
            Ok(())
        );
        // That of a running session is not, even one started by hand: until
        // the new one has its id, the record would be of that one.
        ended.agents[4].cwd = "/shop".into();
        again.name = "the-solo".to_owned();
        let why = may_put(&ended, &by("coord"), &again, None, new_here).unwrap_err();
        assert!(why.contains("already called the-solo"), "{why}");
        assert_eq!(
            may_put(&ended, &Caller::Person, &again, None, new_here),
            Ok(())
        );

        // Taking one back: a launch that failed, by who made it.
        assert_eq!(may_forget(&tree, &by("coord"), &new), Ok(()));
        assert!(may_forget(&tree, &by("solo"), &new).is_err());
        let there = launch("l1", Place::Worker, Some("api"));
        assert!(may_forget(&tree, &by("coord"), &there).is_err());
        assert!(may_forget(&tree, &by("other"), &there).is_err());
        assert_eq!(may_forget(&tree, &by("boss"), &there), Ok(()));
        assert_eq!(may_forget(&tree, &Caller::Person, &there), Ok(()));
    }

    /// Who may close `refunds`, and announce it: both answer the same.
    fn closers(tree: &Snapshot) -> Vec<&'static str> {
        let ending = EndingParams {
            sessions: vec!["coord".to_owned(), "api".to_owned()],
            mission: Some("refunds".to_owned()),
            ends: true,
            by: None,
            undone: Vec::new(),
            leaves: None,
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
            Caller::Unknown(Doubt::Inherited)
        );
        let detached = Line {
            terminal: false,
            ..typed(&[99, 98])
        };
        assert_eq!(
            who(Some(&detached), Some("boss")),
            Caller::Unknown(Doubt::Unproven)
        );
        assert_eq!(
            who(Some(&detached), Some("nobody")),
            Caller::Unknown(Doubt::Unlisted)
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
            Caller::Unknown(Doubt::Inherited)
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
        let new_here = Past::default();
        let lead = launch(Place::Lead, None, None);
        assert!(may_put(&tree, &unknown, &lead, None, new_here).is_err());
        let first = launch(Place::Worker, None, Some("just-started"));
        assert_eq!(may_put(&tree, &unknown, &first, None, new_here), Ok(()));
        // Its worker is not a session that was there already.
        let taken = launch(Place::Worker, Some("solo"), Some("just-started"));
        for caller in [&unknown, &by("coord")] {
            assert!(may_put(&tree, caller, &taken, Some(&first), new_here).is_err());
        }
        // The one that came is.
        let mut came = tree.clone();
        came.agents[4].name = Some("new".to_owned());
        came.agents[4].cwd = "/shop/.claude/worktrees/new".into();
        assert_eq!(
            may_put(&came, &unknown, &taken, Some(&first), new_here),
            Ok(())
        );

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
        let config = volee_config::Config::load(&file, dir.path()).expect("no file is fine");
        let live = crate::settings::Live::new(file.clone(), &config, None);
        let setting = Setting::new(Arc::new(live));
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

    /// The question that ends a turn, read at `now`: that of `api`, whose coordinator
    /// has it first.
    fn asked_above(change: impl Fn(&mut Snapshot), now: i64) -> (bool, Option<i64>) {
        let mut tree = tree();
        let api = tree.agents.iter_mut().find(|a| a.session_id == "api");
        api.expect("it asks").asks_above = Some(volee_proto::ui::AsksAbove {
            since: 0,
            why: "Shall I go on?".to_owned(),
            offer: false,
        });
        change(&mut tree);
        let next = hand_over(&mut tree, volee_config::Reports::default(), (now, i64::MAX));
        let api = tree.agents.iter().find(|a| a.session_id == "api").unwrap();
        assert_ne!(api.asks_above.is_some(), api.waits_for_person.is_some());
        (api.waits_for_person.is_some(), next)
    }

    #[test]
    fn a_question_the_one_above_has_becomes_the_persons_without_an_answer() {
        let same = |_: &mut Snapshot| {};
        assert_eq!(asked_above(same, 0), (false, Some(ABOVE_FIRST_MS)));
        assert_eq!(
            asked_above(same, ABOVE_FIRST_MS - 1),
            (false, Some(ABOVE_FIRST_MS))
        );
        assert_eq!(asked_above(same, ABOVE_FIRST_MS), (true, None));
        // What it offers, its work done, never rings.
        let offer = |tree: &mut Snapshot| {
            let mut asking = tree.agents.iter_mut().filter_map(|a| a.asks_above.as_mut());
            asking.next().unwrap().offer = true;
        };
        assert_eq!(asked_above(offer, ABOVE_FIRST_MS * 9), (false, None));
        // The one above is not there to read it: at once.
        for change in [
            |tree: &mut Snapshot| tree.agents[1].state = Some(AgentState::Stopped),
            |tree: &mut Snapshot| tree.agents[1].alive = false,
            |tree: &mut Snapshot| drop(tree.agents.remove(1)),
        ] {
            assert_eq!(asked_above(change, 1), (true, None));
        }
    }

    #[test]
    fn a_question_nobody_above_answered_is_no_guess_and_is_never_set_aside_by_itself() {
        use crate::waits::old::{GUESSED_WAIT_OLD_MS, Left, judge};
        let handed = |now: i64| {
            let mut tree = tree();
            let api = tree.agents.iter_mut().find(|a| a.session_id == "api");
            api.expect("it asks").asks_above = Some(volee_proto::ui::AsksAbove {
                since: 0,
                why: "Shall I go on?".to_owned(),
                offer: false,
            });
            hand_over(
                &mut tree,
                volee_config::Reports::default(),
                (now, GUESSED_WAIT_OLD_MS),
            );
            let api = tree.agents.iter().find(|a| a.session_id == "api").unwrap();
            api.clone()
        };
        // It is the person's, and says where it comes from.
        let api = handed(ABOVE_FIRST_MS);
        assert!(api.waits_for_person.is_some());
        assert_eq!(api.unanswered_above.map(|asked| asked.long), Some(false));
        // Older than a guess may grow: it stays, and the screen is told.
        let late = 2 * GUESSED_WAIT_OLD_MS;
        let api = handed(late);
        assert_eq!(api.unanswered_above.map(|asked| asked.long), Some(true));
        assert_eq!(
            judge(&api, None, late, GUESSED_WAIT_OLD_MS),
            Some(Err(Left::AskedAbove))
        );
        // The same words, only read in what an agent last said, are forgotten.
        let mut guess = api;
        guess.unanswered_above = None;
        assert!(matches!(
            judge(&guess, None, late, GUESSED_WAIT_OLD_MS),
            Some(Ok(_))
        ));
        // Nothing of it is left once the wait is no longer one.
        let mut tree = tree();
        tree.agents[0].unanswered_above = Some(volee_proto::ui::UnansweredAbove::default());
        hand_over(&mut tree, volee_config::Reports::default(), (1, 1));
        assert_eq!(tree.agents[0].unanswered_above, None);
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
    fn what_the_person_said_of_one_agent_decides_whom_its_question_calls() {
        let with = |general, own| {
            let mut tree = asked("d1");
            tree.lead_answers = general;
            let api = tree.agents.iter_mut().find(|a| a.session_id == "api");
            api.expect("it asks").lead_answers = own;
            calls(&tree, 0)
        };
        assert!(with(true, Some(false)), "its lead does not answer for it");
        assert!(!with(false, Some(true)), "its lead has it first");
        assert!(with(false, None) && !with(true, None), "as for the others");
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
            held: None,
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
