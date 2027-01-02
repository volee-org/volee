//! The launches that wait for the person, whatever they wait for: whether their
//! subject is another one (ADR 0093, section 5), or for the model or the effort they
//! name (ADR 0094, [`super::above`]). One list, one proof of who answers.
//! Only the person does: not a lead that answers for them, not a message. To open one
//! is a launch, which their client makes.

mod kept;

use std::sync::Arc;

use volee_config::Config;
use volee_proto::above::Door;
use volee_proto::paths::command_name;
use volee_proto::records::LaunchRecord;
use volee_proto::subject::{AnswerParams, Waiting};
use volee_proto::ui::{Place, Snapshot};
use volee_proto::work::Answer;

use super::acts::{self, Did, Here};
use super::subject::{self, Opens};
use crate::delegation::{Caller, person_only};
use crate::error::DaemonError;
use crate::letters::{Post, VOLEE};
use crate::server::Shared;
use crate::support::blocking;
use crate::ui::LaunchStore;

pub(crate) use kept::Kept;
pub(in crate::missions) use kept::{Refused, is_it};

pub(super) fn kept(store: &LaunchStore, now: i64) -> Result<Kept, String> {
    Kept::read(store, now, subject::within())
}

pub(super) fn gone(id: u32) -> String {
    format!(
        "no launch waits as {id}: it was answered, or its mission was closed. See `{} mission \
         choose`",
        command_name()
    )
}

fn name_of(mission: &LaunchRecord) -> &str {
    mission.mission.as_deref().unwrap_or(&mission.name)
}

/// Keeps the launch of `waiting` for the person, once: the same one asked again is
/// the same request. Its number, and whether it is a new one.
pub(super) fn once(memory: &mut Kept, waiting: Waiting) -> (u32, bool) {
    let mut all = memory.waiting.iter_mut();
    let same = |known: &&mut Waiting| is_it(known, &waiting.by, &waiting.record, &waiting.door);
    let Some(known) = all.find(same) else {
        return (memory.wait(waiting), true);
    };
    let is_new =
        known.above.as_ref().map(|one| one.what) != waiting.above.as_ref().map(|one| one.what);
    if known.above.is_some() || waiting.above.is_some() {
        let (id, at) = (known.id, known.at);
        *known = Waiting { id, at, ..waiting };
    } else {
        known.more = waiting.more;
    }
    (known.id, is_new)
}

/// The name of a mission `waiting` would be opened beside, or works in, and that is
/// not open any more, or is being closed (`is_closing`).
pub(super) fn closed_one(
    launches: &[LaunchRecord],
    is_closing: impl Fn(&str) -> bool,
    waiting: &Waiting,
) -> Option<String> {
    let is_open = |id: &String| {
        let mut all = launches.iter();
        all.any(|l| l.id == *id && !is_closing(name_of(l)))
    };
    let mut beside = waiting.beside.iter();
    if let Some(closed) = beside.find(|one| !is_open(&one.launch)) {
        return Some(closed.name.clone());
    }
    let record = &waiting.record;
    let into = (record.mission.as_ref()).filter(|_| record.kind == Place::Worker)?;
    let open = super::record_of(launches, into).is_some_and(|l| !is_closing(name_of(l)));
    (!open).then(|| into.clone())
}

/// The request `id`, which the person opens with the launch `record`. Their yes is for
/// those words, and nothing else.
pub(super) fn asked_as(
    here: &Here<'_>,
    memory: &Kept,
    record: &LaunchRecord,
    id: u32,
) -> Result<Waiting, String> {
    person_only(here.caller, "says what becomes of a launch that waits")?;
    let waiting = memory.waiting.iter().find(|waiting| waiting.id == id);
    let waiting = waiting.ok_or_else(|| gone(id))?;
    let what = |l: &LaunchRecord| (l.kind, l.name.clone(), l.task.clone(), l.cwd.clone());
    if waiting.door != Door::Launch || what(record) != what(&waiting.record) {
        return Err(format!(
            "refused: this is not the launch that waits as {id}"
        ));
    }
    let is_closing = |name: &str| here.store.is_closing(name);
    if let Some(closed) = closed_one(here.launches, is_closing, waiting) {
        return Err(format!(
            "the mission {closed} is closed since: nothing was launched. Whoever asked is told to \
             launch it again"
        ));
    }
    Ok(waiting.clone())
}

/// From now on, the strongest model is no question in the open mission called `name`.
pub(super) fn always(store: &LaunchStore, name: &str, now: i64) -> Result<(), String> {
    let launches = store.open()?;
    let Some(mission) = super::record_of(&launches, name) else {
        return Ok(());
    };
    let mut memory = kept(store, now)?;
    if memory.always.contains(&mission.id) {
        return Ok(());
    }
    memory
        .always
        .retain(|id| launches.iter().any(|l| l.id == *id));
    memory.always.push(mission.id.clone());
    memory.write(store)
}

/// The launches that wait for the person now.
fn standing(store: &LaunchStore) -> Result<Vec<Waiting>, String> {
    let mut waiting = kept(store, crate::acts::now_ms())?.waiting;
    if !waiting.is_empty() {
        let launches = store.open()?;
        waiting.retain(|one| closed_one(&launches, |name| store.is_closing(name), one).is_none());
    }
    Ok(waiting)
}

/// `subject.list`.
pub(crate) async fn list(shared: &Arc<Shared>) -> Result<Vec<Waiting>, DaemonError> {
    let store = crate::ui::launch_store(shared)?;
    blocking(move || standing(&store))
        .await?
        .map_err(DaemonError::Unavailable)
}

/// Tells the agent that launched what waited what came of it, once.
fn tell(
    post: Option<&Post>,
    snapshot: &Snapshot,
    waiting: &Waiting,
    text: &str,
    now: i64,
) -> Result<(), String> {
    let (Some(post), Some(session)) = (post, waiting.by.session.as_deref()) else {
        return Ok(());
    };
    let name = &waiting.record.name;
    let text = format!("From volee: you launched \"{name}\", and it waited for the person. {text}");
    let key = (format!("subject:{}", waiting.id), VOLEE);
    crate::missions::keep::leave(post, snapshot, session, key, text, now).map(|_| ())
}

fn forget(store: &LaunchStore, id: u32, now: i64) -> Result<(), String> {
    let mut memory = kept(store, now)?;
    memory.waiting.retain(|waiting| waiting.id != id);
    memory.write(store)
}

/// What they answered of the model and the effort of `waiting`, for its agent.
fn chose(waiting: &Waiting) -> String {
    let named = |name: &Option<String>| name.clone();
    let (model, effort) = (named(&waiting.more.model), named(&waiting.more.effort));
    let model = model.map_or_else(|| "the model of the table".to_owned(), |model| model);
    let effort = effort.map_or_else(String::new, |effort| format!(", {effort} effort"));
    format!("They chose {model}{effort}")
}

/// What an opened launch leaves here: the request it was, and what holds in its
/// mission from now on.
pub(crate) fn opened(
    store: &LaunchStore,
    post: Option<&Post>,
    snapshot: &Snapshot,
    opens: &Opens,
    mission: Option<&str>,
) -> Result<(), String> {
    if let (true, Some(mission)) = (opens.always, mission) {
        always(store, mission, crate::acts::now_ms())?;
    }
    let Some(waiting) = &opens.yes else {
        return Ok(());
    };
    let now = crate::acts::now_ms();
    let memory = kept(store, now)?;
    if let Some(known) = memory.waiting.iter().find(|one| one.id == waiting.id) {
        let text = if known.above.is_some() {
            format!("{}, and its agent starts.", chose(waiting))
        } else {
            "They said that it is another subject: its mission is open, and its agent starts."
                .to_owned()
        };
        tell(post, snapshot, waiting, &text, now)?;
    }
    forget(store, waiting.id, now)
}

/// Takes away the requests whose mission was closed: the yes would be for what is
/// not there any more. Whether one went.
pub(crate) fn sweep(
    store: &LaunchStore,
    post: &Post,
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    now: i64,
) -> Result<bool, String> {
    let memory = kept(store, now)?;
    let mut changed = false;
    for waiting in &memory.waiting {
        let Some(closed) = closed_one(launches, |name| store.is_closing(name), waiting) else {
            continue;
        };
        let text = format!(
            "The mission {closed} is closed since, so they are not asked any more, and nothing was \
             started. Launch it again if it is still wanted."
        );
        tell(Some(post), snapshot, waiting, &text, now)?;
        post.note_action(
            &waiting.record.name,
            &format!("does not wait for you any more: the mission {closed} is closed"),
        );
        forget(store, waiting.id, now)?;
        changed = true;
    }
    Ok(changed)
}

/// Does what `waiting` asked beside a launch, once the person answered: as
/// its agent asked it, with what they chose.
fn goes_on(
    here: &Here<'_>,
    config: &Config,
    row: &Waiting,
    out: Option<&str>,
) -> Result<Did, String> {
    let named = (row.more.model.clone(), row.more.effort.clone());
    match &row.door {
        Door::Launch => Err(format!(
            "this is a launch, which the client of the person makes: `{} mission choose {}`",
            command_name(),
            row.id
        )),
        Door::Join(into) => subject::joins(here, row, into),
        Door::Act {
            params,
            proposes,
            unsure,
        } => acts::goes_on(here, params, (*proposes, *unsure), named, out),
        Door::Fix(params) => super::version::goes_on(here, config, params, named),
    }
}

/// `subject.answer`.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: AnswerParams,
) -> Result<Answer, DaemonError> {
    let post = super::post_of(shared);
    let config = shared.settings.clone();
    // Read before the lock: what `origin` says of a release.
    let waiting = list(shared).await?;
    let waiting = waiting.into_iter().find(|one| one.id == params.id);
    let origin = match waiting.map(|one| one.door) {
        Some(Door::Act { params, .. }) => {
            match super::version::out_on_origin(shared, &params).await? {
                Ok(origin) => origin.out,
                Err(why) => return Ok(Did::refused(why).answer),
            }
        }
        _ => None,
    };
    acts::alone(shared, peer, params.by.clone(), move |here| {
        person_only(here.caller, "says what becomes of a launch that waits")?;
        let memory = kept(here.store, here.now)?;
        let waiting = memory.waiting.iter().find(|one| one.id == params.id);
        let mut waiting = waiting.ok_or_else(|| gone(params.id))?.clone();
        let (did, text) = match (&params.join, params.pick) {
            (None, None) => {
                let waited = if waiting.above.is_some() {
                    "waited for the person"
                } else {
                    "waited to be opened"
                };
                let message = format!("dropped: it {waited}, and nothing was started");
                let did = Did::done(&waiting.record.name, None, message);
                let text = "They dropped it: nothing was started. Do not launch it again.";
                (did, text.to_owned())
            }
            (Some(into), _) => {
                if let Some(above) = &waiting.above {
                    return Err(format!("its subject is settled: {}", above.asks()));
                }
                let did = subject::joins(here, &waiting, into)?;
                let id = did.answer.action.as_ref().map_or(0, |action| action.id);
                let text =
                    format!("They joined it to the mission {into}: it is the action {id} there.");
                (did, text)
            }
            (None, Some(pick)) => {
                super::above::picked(&mut waiting, Some(pick))?;
                // As its agent asked it: it is its request, and it is told.
                let caller = waiting
                    .by
                    .session
                    .clone()
                    .map_or(Caller::Person, Caller::Agent);
                let did = goes_on(
                    &Here {
                        caller: &caller,
                        by: waiting.by.clone(),
                        row: Some(&waiting),
                        ..*here
                    },
                    &config,
                    &waiting,
                    origin.as_deref(),
                )?;
                let text = format!("{}. {}", chose(&waiting), did.answer.message);
                (did, text)
            }
        };
        if did.waits {
            return Ok(did);
        }
        let into = did
            .answer
            .action
            .as_ref()
            .map(|action| action.mission.clone());
        if let Some(into) = into.filter(|_| waiting.agreed.always) {
            always(here.store, &into, here.now)?;
        }
        tell(post.as_deref(), here.snapshot, &waiting, &text, here.now)?;
        forget(here.store, waiting.id, here.now)?;
        Ok(did)
    })
    .await
}
