//! `mission.done` and `mission.act` (ADR 0061): an agent says that its action is
//! done, and who leads a mission changes what it has to do.

use std::fmt::Write as _;
use std::sync::{Arc, PoisonError};

use volee_core::state::AgentState;
use volee_git::GitCli;
use volee_proto::above::Door;
use volee_proto::prepare::Preparation;
use volee_proto::records::LaunchRecord;
use volee_proto::subject::Waiting;
use volee_proto::ui::{Place, Snapshot};
use volee_proto::waits::{Unanswered, unanswered};
use volee_proto::work::{
    ActParams, Action, ActionRef, Answer, Asker, Change, DoneParams, NewAgent, Origin, Step,
};
use volee_store::NewJournalEntry;

use super::above::{Named, Settled, Work, settles};
use super::instead::Instead;
use super::next::{self, Who};
use super::subject;
use super::under_way::{Launches, is_seen, preparations};
use super::{NEVER_CAME, add, asker, closed_list, may_lead, not_closing, record_of};
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::practice::Table;
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// How long the words of an action or a result may be: more goes in a file.
const LONGEST: usize = 8000;

/// What becomes of what an agent proposes. It repeats it in its last words, which
/// are read (ADR 0065): it never says that something waits.
pub(super) const SEEN: &str =
    "The person sees that in volee and starts it there: do not ask for it";

/// What the Journal says of an action that joined a mission after an unsure answer
/// (ADR 0093).
const NOT_SURE: &str = "volee was not sure that it has the subject of this mission";

/// Words as they are kept, or why they are not.
pub(super) fn words(text: &str, by: &Asker, what: &str) -> Result<String, String> {
    let text = crate::letters::cleaned(text);
    if text.is_empty() {
        return Err(format!("{what} is empty"));
    }
    let long = text.chars().count();
    if long > LONGEST {
        return Err(format!(
            "{what} has {long} characters, and {LONGEST} at most are kept: write it in a file and \
             name it"
        ));
    }
    if !by.is_person() && crate::actions::fix::signs_as_the_person(&text) {
        return Err(format!(
            "refused: {what} holds the words volee signs the person's messages with"
        ));
    }
    Ok(text)
}

/// What one call did.
#[derive(Debug, Default)]
pub(super) struct Did {
    pub(super) answer: Answer,
    /// For the Journal, when something changed.
    pub(super) noted: Option<String>,
    /// The agent said that it is stuck: what a fresh one is proposed with.
    pub(super) stuck: Option<super::stuck::Stuck>,
    /// It is not done: it waits for the person ([`super::above`]).
    pub(super) waits: bool,
}

impl Did {
    pub(super) fn refused(why: impl Into<String>) -> Self {
        Self {
            answer: Answer {
                message: why.into(),
                ..Answer::default()
            },
            ..Self::default()
        }
    }

    pub(super) fn done(mission: &str, id: Option<u32>, message: String) -> Self {
        Self {
            noted: Some(format!("{mission}: {message}")),
            answer: Answer {
                ok: true,
                message,
                action: id.map(|id| ActionRef {
                    mission: mission.to_owned(),
                    id,
                }),
                ..Answer::default()
            },
            ..Self::default()
        }
    }

    /// The same, with what is said of its model.
    pub(super) fn with(mut self, line: Option<String>) -> Self {
        if let Some(line) = line {
            self.answer.message = format!("{}. The model is {line}", self.answer.message);
        }
        self
    }
}

/// What a call reads.
pub(super) struct Here<'a> {
    pub(super) snapshot: &'a Snapshot,
    pub(super) caller: &'a Caller,
    pub(super) by: Asker,
    pub(super) launches: &'a [LaunchRecord],
    pub(super) store: &'a LaunchStore,
    pub(super) preparations: &'a [Preparation],
    pub(super) now: i64,
    /// The models of the settings, and what the person chose for them.
    pub(super) table: &'a Table,
    /// The request the person answers, when this does what it asked.
    pub(super) row: Option<&'a Waiting>,
    /// What says whether the agent that is free is heavy, when the client that asks
    /// can launch a fresh one instead.
    pub(super) scale: Option<&'a crate::fresh::next::Scale>,
}

/// Notes that the client which has the answer launches an agent for the action:
/// nobody else does meanwhile.
pub(super) fn launches_one(store: &LaunchStore, answer: &Answer, now: i64) -> Result<(), String> {
    let Some(of) = answer.action.as_ref().filter(|_| answer.launch.is_some()) else {
        return Ok(());
    };
    let launches = store.open()?;
    let Some(mission) = record_of(&launches, &of.mission) else {
        return Ok(());
    };
    store.rewrite(&mission.id, |record| {
        let mut actions = record.actions.iter_mut();
        if let Some(action) = actions.find(|a| a.id == of.id) {
            action.started_at = Some(now);
        }
    })?;
    Ok(())
}

/// Runs `work` on the launches as they are, alone, then says what it did in the
/// Journal and to the interfaces.
pub(super) async fn alone(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    says: Option<String>,
    work: impl FnOnce(&Here<'_>) -> Result<Did, String> + Send + 'static,
) -> Result<Answer, DaemonError> {
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, says).await;
    let store = crate::ui::launch_store(shared)?;
    let preparations = preparations(shared);
    let practice = Arc::clone(&shared.practice);
    let scale = crate::fresh::next::Scale::new(shared);
    let did = blocking(move || {
        let table = practice.table();
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open()?;
        let launches = match &caller {
            Caller::Agent(session) => crate::trees::with_caller(launches, &snapshot, session),
            _ => crate::trees::with_links(launches, &snapshot),
        };
        let by = asker(&snapshot, &caller);
        let now = crate::acts::now_ms();
        let did = work(&Here {
            snapshot: &snapshot,
            caller: &caller,
            launches: &launches,
            store: &store,
            preparations: &preparations,
            now,
            by: by.clone(),
            table: &table,
            row: None,
            scale: Some(&scale),
        });
        if let Ok(did) = &did {
            launches_one(&store, &did.answer, now)?;
        }
        did.map(|mut did| {
            // The Journal says what the mission is called now.
            if let Some(noted) = &mut did.noted
                && let Some((name, rest)) = noted.split_once(": ")
            {
                let now = volee_proto::mission::called(&snapshot.missions, name);
                *noted = format!("{now}: {rest}");
            }
            let of = did.answer.action.as_ref();
            let title = of
                .map(|of| volee_proto::mission::called(&snapshot.missions, &of.mission).to_owned());
            (did, by, title)
        })
    })
    .await?;
    let (did, by, title) = match did {
        Ok(did) => did,
        Err(why) => (Did::refused(why), Asker::default(), None),
    };
    if let Some(text) = did.noted {
        noted(shared, title.as_deref().unwrap_or_default(), &text, &by);
        crate::ui::launches_changed(shared);
    }
    Ok(did.answer)
}

/// Writes in the Journal what `by` did in a mission.
pub(crate) fn noted(shared: &Shared, mission: &str, text: &str, by: &Asker) {
    let Some(actions) = shared.services.get().and_then(|s| s.actions.clone()) else {
        return;
    };
    let text = if by.is_person() {
        text.to_owned()
    } else {
        format!("{text} (by {})", by.spoken())
    };
    actions.note(&NewJournalEntry {
        at: crate::acts::now_ms(),
        repo: "",
        branch: mission,
        tip: "",
        kind: "action",
        ok: true,
        automatic: false,
        message: &text,
    });
}

/// `mission.done`.
pub(crate) async fn done(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: DoneParams,
) -> Result<Answer, DaemonError> {
    let says = params.by.clone();
    let stuck = Arc::new(std::sync::Mutex::new(None));
    let seen = Arc::clone(&stuck);
    let answer = alone(shared, peer, says, move |here| {
        let mut did = finish(here, &params)?;
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = did.stuck.take();
        Ok(did)
    })
    .await?;
    let stuck = stuck.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(stuck) = stuck.filter(|_| answer.ok) {
        super::stuck::follow(shared, stuck).await;
    }
    Ok(answer)
}

/// The mission of the caller, and its launch.
fn own<'a>(here: &Here<'a>) -> Result<(&'a LaunchRecord, &'a LaunchRecord), String> {
    let id = match here.caller {
        Caller::Agent(id) => id,
        Caller::Person => {
            return Err(
                "an agent says it of its own action. For the action of an agent, name it: \
                 --action <mission>/<number>"
                    .to_owned(),
            );
        }
        Caller::Unknown(doubt) => {
            return Err(format!("refused: volee cannot tell who asks: {doubt}"));
        }
    };
    let launch = crate::trees::work_of(here.launches, here.snapshot, id);
    let mission = launch
        .and_then(|l| l.mission.as_deref())
        .and_then(|name| record_of(here.launches, name));
    let (Some(launch), Some(mission)) = (launch, mission) else {
        return Err("refused: you do no action of an open mission".to_owned());
    };
    Ok((mission, launch))
}

/// Whether an action is to do and nobody has it.
fn is_free(action: &Action) -> bool {
    next::is_wanted(action) && action.agent.is_none()
}

/// The action the caller has in progress, when it names none. Its words may be
/// about one it had before: then it has to say which.
fn only_one<'a>(mission: &'a LaunchRecord, launch: &LaunchRecord) -> Result<&'a Action, String> {
    if crate::trees::is_by_hand(launch) {
        // volee gave it nothing: it cannot know which one it did.
        let free: Vec<_> = mission.actions.iter().filter(|a| is_free(a)).collect();
        let name = name_of(mission);
        let Some(first) = free.first() else {
            return Err(format!(
                "not noted: no action of {name} waits for somebody. If you did something else, \
                 tell who linked you here"
            ));
        };
        let all: Vec<String> = free.iter().map(|a| next::cited(a)).collect();
        return Err(format!(
            "not noted: say which action you did. Nobody has: {}. For example: volee done \
             \"<what came of it>\" --action {name}/{}",
            all.join("; "),
            first.id
        ));
    }
    let its = |a: &&Action| a.agent.as_ref() == Some(&launch.id);
    let had: Vec<&Action> = mission.actions.iter().filter(its).collect();
    // One that says it has it, before volee saw that.
    let open = |a: &&&Action| a.state != Step::Done;
    let doing = had.iter().filter(|a| a.state == Step::Doing);
    // One it said nothing of may still be there: the last it got is the one.
    let doing = doing.max_by_key(|a| a.started_at);
    let doing = doing.or_else(|| had.iter().find(open));
    let doing = doing.ok_or_else(|| {
        "nothing of yours is in progress: what you had is done already. volee gives you the next \
         action when there is one"
            .to_owned()
    })?;
    if had.len() == 1 {
        return Ok(doing);
    }
    Err(format!(
        "not noted: you had several actions here, say which one it is. The one in progress is \
         {cited}: volee done \"<what came of it>\" --action {name}/{id}",
        id = doing.id,
        cited = next::cited(doing),
        name = name_of(mission)
    ))
}

/// Why an agent does not say that `action` is done, when another one has it, and
/// what to do for one that did the work.
fn not_its_own(here: &Here, mission: &LaunchRecord, action: &Action) -> Option<String> {
    let Caller::Agent(caller) = here.caller else {
        return None;
    };
    action.agent.as_ref()?;
    let (id, name) = (action.id, name_of_agent(here, action));
    let above = if !mission.no_session && mission.session_id.as_ref() != Some(caller) {
        " and the coordinator of the mission"
    } else if mission.parent.is_some() {
        " and the lead above the mission"
    } else {
        ""
    };
    Some(format!(
        "refused: action {id} is {name}'s: only {name}, the person or the lead above the mission \
         says that it is done. If you did the work, tell {name}{above}"
    ))
}

/// The action a `volee done` is about, in its mission, and whether it is the
/// caller's own.
fn about<'a>(
    here: &Here<'a>,
    params: &DoneParams,
) -> Result<(&'a LaunchRecord, &'a Action, bool), String> {
    Ok(match &params.action {
        None => {
            let (mission, launch) = own(here)?;
            (mission, only_one(mission, launch)?, true)
        }
        Some(named) => {
            let (mission, action) = find(here, &named.mission, named.id)?;
            let mine = own(here).is_ok_and(|(its, launch)| {
                action.agent.as_ref() == Some(&launch.id)
                    // One the person opened and linked takes what nobody has.
                    || its.id == mission.id
                        && crate::trees::is_by_hand(launch)
                        && is_free(action)
                        && !next::is_launching(action, here.now)
            });
            if !mine {
                // Not a coordinator: only who is above says it of somebody else's.
                may_lead(
                    here.snapshot,
                    here.caller,
                    mission,
                    true,
                    "says that the action of another is done",
                )
                .map_err(|why| not_its_own(here, mission, action).unwrap_or(why))?;
            }
            (mission, action, mine)
        }
    })
}

/// The result of an action said done: when its agent was stuck on it and it is
/// done after all, what that agent wrote stays in the list, first.
fn after_tried(action: &mut Action, stuck: bool, result: String) -> String {
    match action.result.take().filter(|_| action.stuck && !stuck) {
        Some(tried) => format!("{tried}\n\n{result}"),
        None => result,
    }
}

fn finish(here: &Here, params: &DoneParams) -> Result<Did, String> {
    let (mission, action, mine) = about(here, params)?;
    let id = action.id;
    if params.stuck && !mine {
        return Err(format!(
            "refused: only the agent that does action {id} says that it is stuck on it. Its own \
             words are what a fresh agent starts from"
        ));
    }
    match action.state {
        Step::Doing => {}
        Step::Done if action.stuck && params.stuck => {
            return Err(format!("action {id} is noted as stuck already"));
        }
        // Stuck is not done: who may say that it is done says so after all, when
        // the work was done another way. That takes the mark away.
        Step::Done if action.stuck => {}
        Step::Done => return Err(format!("action {id} is done already")),
        // It went to its agent, which says so before volee saw it arrive.
        Step::Next if action.agent.is_some() || mine => {}
        Step::Next => return Err(format!("action {id} did not start: drop it instead")),
    }
    let what = if params.stuck {
        "what you tried and saw"
    } else {
        "the result"
    };
    let result = words(&params.result, &here.by, what)?;
    let (result, cut) = if params.stuck {
        super::stuck::kept(&result)
    } else {
        (result, 0)
    };
    let lines = result.clone();
    let proposed: Vec<String> = params
        .next
        .iter()
        .map(|goal| words(goal, &here.by, "a next step"))
        .collect::<Result<_, _>>()?;
    let closed = closed_list(mission).is_some();
    let mut after = mission.clone();
    let mut numbers = Vec::new();
    let written = here.store.rewrite(&mission.id, |record| {
        if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
            action.state = Step::Done;
            action.result = Some(after_tried(action, params.stuck, result));
            action.stuck = params.stuck;
            (action.done_by, action.done_at) = (Some(here.by.clone()), Some(here.now));
            (action.silent_at, action.missed, action.named) = (None, None, None);
        }
        if !closed {
            for goal in &proposed {
                let by = here.by.clone();
                numbers.push(add(record, goal, Origin::Proposed, by, here.now));
            }
        }
        after = record.clone();
    })?;
    if !written {
        return Err("the mission was closed meanwhile".to_owned());
    }
    let name = after.mission.clone().unwrap_or_default();
    let mut message = if params.stuck {
        super::stuck::noted(id, cut)
    } else {
        format!("action {id} is done")
    };
    if closed && !proposed.is_empty() {
        message.push_str(
            ". What you propose is not kept: the release of this version started. `volee fix` puts \
             it in the next one",
        );
    } else if let [one] = numbers.as_slice() {
        let _ = write!(message, ". Proposed: action {one}. {SEEN}");
    } else if !numbers.is_empty() {
        let all: Vec<String> = numbers.iter().map(ToString::to_string).collect();
        let _ = write!(message, ". Proposed: actions {}. {SEEN}", all.join(", "));
    }
    let mut did = Did::done(&name, Some(id), message);
    if params.stuck {
        did.stuck = super::stuck::Stuck::of(here, &name, action, lines);
    }
    if mine {
        let add = |did: &mut Did, text: String| did.answer.message.push_str(&text);
        if after.actions.iter().any(next::is_wanted) {
            add(
                &mut did,
                ". volee gives you the next action once you end your turn".to_owned(),
            );
        }
        let its = here
            .launches
            .iter()
            .find(|l| Some(&l.id) == action.agent.as_ref());
        if let Some(seat) = its.and_then(|l| l.seat.as_ref()).filter(|seat| seat.own)
            && let Err(why) = crate::release::undelivered(&GitCli::new(), seat, false)
        {
            add(
                &mut did,
                format!(". Your work is not in the mission yet: {why}"),
            );
        }
    }
    Ok(did)
}

fn find<'a>(
    here: &Here<'a>,
    mission: &str,
    id: u32,
) -> Result<(&'a LaunchRecord, &'a Action), String> {
    let record = open(here, mission)?;
    let action = record.actions.iter().find(|a| a.id == id);
    action
        .map(|action| (record, action))
        .ok_or_else(|| format!("the mission {mission} has no action {id}"))
}

pub(super) fn open<'a>(here: &Here<'a>, mission: &str) -> Result<&'a LaunchRecord, String> {
    let record = record_of(here.launches, mission);
    let record = record.ok_or_else(|| format!("no open mission is called {mission}"))?;
    not_closing(here.store, mission)?;
    Ok(record)
}

/// `mission.act`.
pub(crate) async fn act(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: ActParams,
) -> Result<Answer, DaemonError> {
    let says = params.by.clone();
    let origin = match super::version::out_on_origin(shared, &params).await? {
        Ok(origin) => origin,
        Err(why) => return Ok(Did::refused(why).answer),
    };
    let config = shared.settings.clone();
    let done = alone(shared, peer, says, move |here| {
        change(here, &config, params, origin.out.as_deref())
    });
    let mut answer = done.await?;
    if let Some(unsure) = origin.unsure.filter(|_| answer.ok) {
        answer.message = format!("{}. {unsure}", answer.message);
    }
    Ok(answer)
}

/// `out`: the tag this change needs, when `origin` has it already.
fn change(
    here: &Here,
    config: &volee_config::Config,
    params: ActParams,
    out: Option<&str>,
) -> Result<Did, String> {
    let mission = open(here, &params.mission)?;
    let id = match &params.what {
        Change::Start { id, .. } | Change::Drop { id } | Change::Move { id, .. } => Some(*id),
        Change::Ask { .. } | Change::Version { .. } => None,
    };
    let action = match id {
        Some(id) => Some(find(here, &params.mission, id)?.1),
        None => None,
    };
    let release = action.is_some_and(|action| action.release);
    // It comes with a release, and with what others find wrong in the repository.
    let versioned = matches!(params.what, Change::Version { .. }) && mission.version.is_none();
    let what = if release {
        "starts or drops a release"
    } else if versioned {
        "makes a mission the one of a version"
    } else {
        "changes what it has to do"
    };
    // What it was refused to open a moment ago may go there, as an idea at least.
    let unsure = match &params.what {
        Change::Ask { words, .. } => subject::was_unsure(here, mission, words)?,
        _ => false,
    };
    let may = may_lead(
        here.snapshot,
        here.caller,
        mission,
        release || versioned,
        what,
    );
    if let (
        true,
        Err(_),
        Change::Ask {
            words,
            model,
            effort,
            ..
        },
    ) = (unsure, &may, &params.what)
    {
        let named = (model.clone(), effort.clone());
        return asks(here, mission, &params, (words, named, false), (true, true));
    }
    may?;
    let asked = params.clone();
    match (params.what, action) {
        (
            Change::Ask {
                words,
                model,
                effort,
                now,
            },
            _,
        ) => {
            let named = (model, effort);
            asks(here, mission, &asked, (&words, named, now), (false, unsure))
        }
        (
            Change::Start {
                model,
                effort,
                now,
                untested,
                ..
            },
            Some(action),
        ) => {
            if action.release && action.state == Step::Next {
                super::version::not_free(here, mission, out)?;
            }
            let named = (model, effort);
            starts(here, mission, action, &asked, (named, now, untested))
        }
        (Change::Drop { .. }, Some(action)) => drop_one(here, mission, action, out),
        (Change::Move { before, .. }, Some(action)) => put_before(here, mission, action, before),
        (Change::Version { number }, _) => {
            super::version::renumber(here, config, mission, &number, out)
        }
        _ => Err("this action is gone".to_owned()),
    }
}

/// Asks for `words` in `mission`, or proposes it there, once what it names is settled
/// (ADR 0094).
pub(super) fn asks(
    here: &Here,
    mission: &LaunchRecord,
    params: &ActParams,
    (text, named, now): (&str, Named, bool),
    (proposes, unsure): (bool, bool),
) -> Result<Did, String> {
    if asked_with(mission, &params.key, &here.by).is_none() {
        // What is refused is refused first: nobody is asked about it.
        words(text, &here.by, "what you ask")?;
        if let Some(why) = closed_list(mission) {
            return Err(why.to_owned());
        }
    }
    let door = Door::Act {
        params: Box::new(params.clone()),
        proposes,
        unsure,
    };
    let (named, line) = match settles(here, Work::of(mission, text, named, door))? {
        Settled::Goes(named, line) => (named, line),
        Settled::Waits(did) => return Ok(*did),
    };
    let mut did = if proposes {
        subject::propose(here, mission, text, named, &params.key, unsure)?
    } else {
        ask(here, mission, text, named, now, &params.key, unsure)?
    };
    if unsure {
        subject::settled(here, mission, text)?;
        did.noted = did.noted.map(|noted| format!("{noted}. {NOT_SURE}"));
    }
    Ok(did.with(line))
}

/// Starts `action` with what is named for it now, once that is settled.
fn starts(
    here: &Here,
    mission: &LaunchRecord,
    action: &Action,
    params: &ActParams,
    (named, now, untested): (Named, bool, bool),
) -> Result<Did, String> {
    let text = action.words.as_ref().unwrap_or(&action.goal);
    let door = Door::Act {
        params: Box::new(params.clone()),
        proposes: false,
        unsure: false,
    };
    let (named, line) = match settles(here, Work::of(mission, text, named, door))? {
        Settled::Goes(named, line) => (named, line),
        Settled::Waits(did) => return Ok(*did),
    };
    Ok(start(here, mission, action, named, now, untested)?.with(line))
}

/// Does what an agent asked with `params`, now that the person chose `named` for it.
pub(super) fn goes_on(
    here: &Here,
    params: &ActParams,
    (proposes, unsure): (bool, bool),
    named: Named,
    out: Option<&str>,
) -> Result<Did, String> {
    let mission = open(here, &params.mission)?;
    match &params.what {
        Change::Ask { words, now, .. } => {
            let asked = (words.as_str(), named, *now);
            asks(here, mission, params, asked, (proposes, unsure))
        }
        Change::Start {
            id, now, untested, ..
        } => {
            let (mission, action) = find(here, &params.mission, *id)?;
            if action.release && action.state == Step::Next {
                super::version::not_free(here, mission, out)?;
            }
            starts(here, mission, action, params, (named, *now, *untested))
        }
        _ => Err("nothing in this names a model or an effort".to_owned()),
    }
}

/// Rewrites a mission, and returns it as it is now. `change` sees it, and it is
/// returned, with who leads it now, which is not written.
pub(super) fn rewritten(
    here: &Here,
    mission: &LaunchRecord,
    change: impl FnOnce(&mut LaunchRecord),
) -> Result<LaunchRecord, String> {
    let mut after = mission.clone();
    let written = here.store.rewrite(&mission.id, |record| {
        let opened = (record.session_id.clone(), record.no_session);
        (record.session_id, record.no_session) = (mission.session_id.clone(), mission.no_session);
        change(record);
        after = record.clone();
        (record.session_id, record.no_session) = opened;
    })?;
    if written {
        Ok(after)
    } else {
        Err("the mission was closed meanwhile".to_owned())
    }
}

pub(super) fn ask(
    here: &Here,
    mission: &LaunchRecord,
    text: &str,
    named: (Option<String>, Option<String>),
    now: bool,
    key: &str,
    unsure: bool,
) -> Result<Did, String> {
    if let Some(id) = asked_with(mission, key, &here.by) {
        let mut did = said(here, mission, id, now, "asked");
        did.noted = None;
        return Ok(did);
    }
    if let Some(why) = closed_list(mission) {
        return Err(why.to_owned());
    }
    let text = words(text, &here.by, "what you ask")?;
    let mut id = 0;
    let after = rewritten(here, mission, |record| {
        id = add(record, &text, Origin::Asked, here.by.clone(), here.now);
        name(record, id, named);
        keyed(record, id, key);
        marked(record, id, unsure);
        // Who coordinates asks for what is to be done: it says it once.
        let asks = here.by.session.as_ref();
        let own = !record.no_session && asks.is_some() && asks == record.session_id.as_ref();
        if let Some(action) = record.actions.iter_mut().find(|a| a.id == id && own) {
            action.started_by = Some(here.by.clone());
        }
        next::name_one(here.snapshot, record, id, here.launches, now);
    })?;
    Ok(said(here, &after, id, now, "asked"))
}

/// The action `by` asked for with the request `key` already: a client that had
/// no answer from a daemon that stopped asks again.
pub(super) fn asked_with(mission: &LaunchRecord, key: &str, by: &Asker) -> Option<u32> {
    let same = |a: &&Action| a.key.as_deref() == Some(key) && a.by.session == by.session;
    mission.actions.iter().find(same).map(|a| a.id)
}

/// Notes the request an action comes from.
pub(super) fn keyed(record: &mut LaunchRecord, id: u32, key: &str) {
    if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
        action.key = (!key.is_empty()).then(|| key.to_owned());
    }
}

/// Notes that volee was not sure that an action has the subject of its mission.
pub(super) fn marked(record: &mut LaunchRecord, id: u32, unsure: bool) {
    if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
        action.unsure = unsure;
    }
}

/// Notes the model and the effort somebody named for an action.
pub(super) fn name(
    record: &mut LaunchRecord,
    id: u32,
    (model, effort): (Option<String>, Option<String>),
) {
    if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
        action.model = model.or(action.model.take());
        action.effort = effort.or(action.effort.take());
    }
}

/// Why `action`, which the agent it was launched for did not get, is not given again:
/// that agent came, runs, or may still come, and two would do it (ADR 0061).
pub(super) fn still_comes(here: &Here, action: &Action) -> Result<(), String> {
    let its = |l: &&LaunchRecord| {
        action.agent.as_ref() == Some(&l.id) && l.action == Some(action.id) && l.done_at.is_none()
    };
    let Some(launch) = here.launches.iter().find(its) else {
        return Ok(());
    };
    let (id, name) = (action.id, &launch.name);
    if is_seen(here.snapshot, launch) {
        return Err(format!("action {id} started already: {name} is there"));
    }
    let all = Launches {
        store: here.store,
        snapshot: here.snapshot,
        preparations: here.preparations,
    };
    let why = all.why(launch)?;
    why.map_or(Ok(()), |why| {
        Err(format!("action {id} is not given again: {name} {why}"))
    })
}

fn start(
    here: &Here,
    mission: &LaunchRecord,
    action: &Action,
    named: (Option<String>, Option<String>),
    now: bool,
    untested: bool,
) -> Result<Did, String> {
    let id = action.id;
    match action.state {
        Step::Next if action.on_its_way() => {
            return Err(format!(
                "action {id} started already: it is on its way to {}",
                name_of_agent(here, action)
            ));
        }
        Step::Next if next::is_launching(action, here.now) => {
            return Err(format!(
                "action {id} started already: a new agent is being launched for it. If none comes \
                 in two minutes, start it again"
            ));
        }
        Step::Next => still_comes(here, action)?,
        Step::Doing => return Err(format!("action {id} started already")),
        Step::Done => return Err(format!("action {id} is done already")),
    }
    if action.release {
        // Its task lists what was done: nothing may still be on its way.
        let left = |a: &&Action| !a.release && (a.state == Step::Doing || next::is_wanted(a));
        let left: Vec<String> = mission
            .actions
            .iter()
            .filter(left)
            .map(next::cited)
            .collect();
        if !left.is_empty() {
            return Err(format!(
                "the release waits for what is asked: {}. Let it end, say what came of it \
                 (volee done), or drop it",
                left.join("; ")
            ));
        }
        super::version::may_go_out(mission, id, untested)?;
    } else if let Some(why) = closed_list(mission) {
        return Err(why.to_owned());
    }
    // Whoever cannot wait gets the new agent they ask for again, though one is free.
    let launched = |l: &LaunchRecord| Some(&l.id) == action.agent.as_ref() && l.action == Some(id);
    let anew = now
        && match action.agent {
            Some(_) => here.launches.iter().any(launched),
            None => action.started_at.is_some(),
        };
    let after = rewritten(here, mission, |record| {
        name(record, id, named);
        if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
            (action.started_by, action.chosen_at) = (Some(here.by.clone()), Some(here.now));
            // One that was missed goes again, to whoever is free.
            (action.agent, action.started_at) = (None, None);
            (action.missed, action.lost_at, action.nobody_at) = (None, None, None);
            if let Some(version) = record.version.as_mut().filter(|_| action.release) {
                version.began_at.get_or_insert(here.now);
            }
        }
        if anew {
            let mut actions = record.actions.iter_mut();
            if let Some(action) = actions.find(|a| a.id == id) {
                action.named = None;
            }
        } else {
            next::name_one(here.snapshot, record, id, here.launches, now);
        }
    })?;
    if anew {
        let why = action.missed.as_deref().unwrap_or(NEVER_CAME).to_owned();
        return Ok(goes(here, &after, id, Who::New(why), "started"));
    }
    Ok(said(here, &after, id, now, "started"))
}

/// What holds an action that its agent does not get yet, and how it ends.
fn held_by(launch: &LaunchRecord, held: Unanswered<'_>) -> String {
    let name = &launch.name;
    match held {
        Unanswered::Asked(_) => format!(
            "{name} asked something that nobody answered yet, and gets this once it has gone on \
             with the answer"
        ),
        Unanswered::InWords(wait) => {
            let how = if wait.declared {
                "says that it waits"
            } else {
                "seems to wait"
            };
            format!(
                "{name} {how} for the person (\"{}\"). It gets this once somebody writes to it, or \
                 once the person presses `x` on it in volee: it does not wait for them",
                wait.why
            )
        }
    }
}

/// Who does the action from now on, in words, with the launch when it needs a
/// new agent.
pub(super) fn said(here: &Here, mission: &LaunchRecord, id: u32, now: bool, what: &str) -> Did {
    let name = mission.mission.clone().unwrap_or_default();
    let Some(action) = mission.actions.iter().find(|a| a.id == id) else {
        return Did::refused("this action is gone");
    };
    let led = !mission.no_session && action.started_by.is_none();
    if led {
        let message =
            format!("action {id} is {what}: the coordinator of the mission is told, and starts it");
        return Did::done(&name, Some(id), message);
    }
    let who = next::who(here.snapshot, mission, action, here.launches, now);
    goes(here, mission, id, who, what)
}

/// The same, once `who` does it is known.
fn goes(here: &Here, mission: &LaunchRecord, id: u32, who: Who<'_>, what: &str) -> Did {
    let name = mission.mission.clone().unwrap_or_default();
    let Some(action) = mission.actions.iter().find(|a| a.id == id) else {
        return Did::refused("this action is gone");
    };
    match who {
        Who::Free(launch) => match super::instead::of(here, mission, id, launch) {
            Instead::Starts(free) => super::instead::start(here, mission, action, &free, what)
                .unwrap_or_else(Did::refused),
            Instead::Goes(more) => Did::done(
                &name,
                Some(id),
                format!("action {id} is {what}: {} gets it now{more}", launch.name),
            ),
        },
        Who::Busy(launch) => {
            // Within the minute volee waits before it says that what it did has no result.
            let agent = next::agent_of(here.snapshot, launch);
            let held = agent.and_then(|a| unanswered(here.snapshot, a));
            if let Some(held) = held {
                let message = format!("action {id} is {what}, and held: {}", held_by(launch, held));
                return Did::done(&name, Some(id), message);
            }
            let asked = agent.and_then(|a| a.asks_above.as_ref());
            if let Some(asked) = asked.filter(|asked| !asked.offer) {
                let message = format!(
                    "action {id} is {what}: {} asked the agent above it something (\"{}\"), and \
                     gets this once that is answered",
                    launch.name, asked.why
                );
                return Did::done(&name, Some(id), message);
            }
            let when = if agent.is_some_and(|a| !a.alive || a.state == Some(AgentState::Failed)) {
                "does not run, and what it did has no result yet. Within two minutes volee gives \
                 this to it, or asks for a new agent"
            } else {
                "gets it when what it does is done"
            };
            let message = format!("action {id} is {what}: {} {when}", launch.name);
            Did::done(&name, Some(id), message)
        }
        Who::New(why) => {
            let agent = new_agent(here, mission, action);
            let mut did = Did::done(
                &name,
                Some(id),
                format!("action {id} is {what}: a new agent does it, {why}"),
            );
            did.answer.launch = Some(Box::new(agent));
            did
        }
    }
}

/// Whether it is the person, a lead or a coordinator: who may spend the most.
pub(super) fn leads(snapshot: &Snapshot, who: &Asker) -> bool {
    let place = |id: &String| {
        let mut agents = snapshot.agents.iter();
        agents.find(|a| a.session_id == *id).map(|a| a.place)
    };
    match &who.session {
        None => true,
        Some(id) => matches!(place(id), Some(Place::Lead | Place::Mission)),
    }
}

/// The launch of the agent an action needs.
pub(super) fn new_agent(here: &Here, mission: &LaunchRecord, action: &Action) -> NewAgent {
    let name = mission.mission.clone().unwrap_or_default();
    let taken = |name: &str| here.launches.iter().any(|l| l.name == name);
    let first = here
        .launches
        .iter()
        .all(|l| l.id == mission.id || l.mission != mission.mission);
    let mut called = if first && mission.no_session {
        name.clone()
    } else {
        format!("{name}-{}", action.id)
    };
    let mut more = 2;
    while taken(&called) && !(first && mission.no_session) {
        called = format!("{name}-{}-{more}", action.id);
        more += 1;
    }
    let tree = mission.trees.iter().flatten().next();
    let record = LaunchRecord {
        kind: Place::Worker,
        name: called,
        mission: Some(name),
        action: Some(action.id),
        parent: mission
            .parent
            .clone()
            .filter(|_| mission.no_session)
            .or_else(|| mission.session_id.clone().filter(|_| !mission.no_session)),
        task: Some(next::task(mission, action)),
        cwd: tree.map_or_else(|| mission.cwd.clone(), |tree| tree.repo.clone()),
        ..LaunchRecord::default()
    };
    NewAgent {
        record,
        words: action
            .words
            .as_ref()
            .filter(|_| !action.release)
            .unwrap_or(&action.goal)
            .clone(),
        from_outside: action.started_by.is_none() && !leads(here.snapshot, &action.by),
        model: action.model.clone(),
        effort: action.effort.clone(),
        // An agent that said it is stuck is never ended by volee: the fresh one
        // gets a worktree of its own.
        release_first: (!action.fresh)
            .then(|| release_first(here, mission))
            .flatten(),
        instead: false,
    }
}

/// The agent to release before a new one, so that the new one works in the
/// worktree of the mission: at rest, with nothing in progress, and everything
/// it did delivered. The release itself checks it again.
fn release_first(here: &Here, mission: &LaunchRecord) -> Option<String> {
    let git = GitCli::new();
    next::crew(mission, here.launches)
        .into_iter()
        .filter(|launch| launch.seat.as_ref().is_some_and(|seat| !seat.own))
        .find(|launch| {
            let rests = next::agent_of(here.snapshot, launch)
                .is_none_or(|agent| next::rests(here.snapshot, agent));
            let seat = launch.seat.as_ref();
            !next::does_one(mission, launch)
                && rests
                && seat.is_some_and(|seat| crate::release::undelivered(&git, seat, false).is_ok())
        })
        .and_then(|launch| launch.session_id.clone())
}

fn drop_one(
    here: &Here,
    mission: &LaunchRecord,
    action: &Action,
    out: Option<&str>,
) -> Result<Did, String> {
    let id = action.id;
    if action.state == Step::Done {
        return Err(format!(
            "action {id} is done: what was done stays in the list"
        ));
    }
    if action.release
        && mission
            .version
            .as_ref()
            .is_some_and(|v| v.tagged_at.is_some())
    {
        return Err("this version is released: its mission can be closed".to_owned());
    }
    if action.release && action.state == Step::Next && action.started_by.is_none() {
        return Err("the release did not start: it only waits".to_owned());
    }
    let made = action.release && super::version::is_out(mission, out)?;
    rewritten(here, mission, |record| {
        if action.release {
            if let Some(version) = record.version.as_mut().filter(|_| !made) {
                version.began_at = None;
            }
            if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
                *action = Action {
                    id,
                    goal: action.goal.clone(),
                    origin: Origin::Proposed,
                    by: action.by.clone(),
                    // A new one: what was said of the one before is not said again.
                    at: here.now,
                    release: true,
                    ..Action::default()
                };
            }
        } else {
            record.actions.retain(|a| a.id != id);
        }
    })?;
    let mut message = if action.release {
        "the release is dropped: the list is open again".to_owned()
    } else {
        format!("action {id} is dropped: {}", action.goal)
    };
    if let Some(launch) = &action.agent {
        // What an agent is launched for is in its hands from the start.
        let launched = here
            .launches
            .iter()
            .any(|l| l.id == *launch && l.action == Some(id));
        // The next action of that number is another one.
        here.store.rewrite(launch, |record| {
            record.action = record.action.filter(|of| *of != id);
        })?;
        let key = super::letter_key(&mission.id, action);
        let untold = !launched && action.on_its_way() && here.store.take_letter_back(&key)?;
        if !untold {
            let _ = write!(
                message,
                ". {} {} and is not stopped: tell it",
                name_of_agent(here, action),
                if action.state == Step::Doing {
                    "was doing it"
                } else {
                    "may have it"
                }
            );
        }
    }
    Ok(Did::done(&name_of(mission), Some(id), message))
}

/// The name of the agent an action went to.
pub(super) fn name_of_agent(here: &Here, action: &Action) -> String {
    let its = |l: &&LaunchRecord| Some(&l.id) == action.agent.as_ref();
    let launch = here.launches.iter().find(its);
    launch.map_or_else(|| "its agent".to_owned(), |l| l.name.clone())
}

fn name_of(mission: &LaunchRecord) -> String {
    mission.mission.clone().unwrap_or_default()
}

fn put_before(
    here: &Here,
    mission: &LaunchRecord,
    action: &Action,
    before: Option<u32>,
) -> Result<Did, String> {
    let id = action.id;
    if action.release {
        return Err("the release is always the last action".to_owned());
    }
    if action.state != Step::Next {
        return Err(format!("action {id} started already"));
    }
    if before == Some(id) {
        return Err("an action does not go before itself".to_owned());
    }
    if let Some(other) = before {
        let there = mission.actions.iter().find(|a| a.id == other);
        let there = there.ok_or_else(|| format!("the mission has no action {other}"))?;
        if there.state != Step::Next {
            return Err(format!(
                "action {other} started already: nothing goes before it"
            ));
        }
    }
    rewritten(here, mission, |record| {
        let Some(from) = record.actions.iter().position(|a| a.id == id) else {
            return;
        };
        let moved = record.actions.remove(from);
        let to = match before {
            Some(other) => record.actions.iter().position(|a| a.id == other),
            None => record.actions.iter().position(|a| a.release),
        };
        let to = to.unwrap_or(record.actions.len());
        record.actions.insert(to, moved);
    })?;
    let place = before.map_or_else(
        || "last".to_owned(),
        |other| format!("before action {other}"),
    );
    Ok(Did::done(
        &name_of(mission),
        Some(id),
        format!("action {id} goes {place}"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use volee_proto::ui::WaitsForPerson;

    #[test]
    fn what_is_held_says_by_what_and_the_two_ways_out() {
        let launch = LaunchRecord {
            name: "api".to_owned(),
            ..LaunchRecord::default()
        };
        for (declared, how) in [(true, "says that it waits"), (false, "seems to wait")] {
            let wait = WaitsForPerson {
                since: 1,
                why: "I wait for your go.".to_owned(),
                declared,
            };
            let said = held_by(&launch, Unanswered::InWords(&wait));
            assert!(
                said.starts_with(&format!("api {how} for the person")),
                "{said}"
            );
            for word in ["I wait for your go.", "writes to it", "`x`"] {
                assert!(said.contains(word), "{said}");
            }
        }
    }
}
