//! What becomes of a launch that waits for the person (ADR 0093, section 5). Only
//! the person answers: not a lead that answers for them, not a message. Opening it
//! beside the others is a launch, which their client makes ([`super::gate`]).

use std::sync::Arc;

use volee_proto::records::LaunchRecord;
use volee_proto::subject::{AnswerParams, Waiting};
use volee_proto::ui::Snapshot;
use volee_proto::work::{Answer, Asker, Origin, one_line};

use super::{gone, kept, name_of};
use crate::delegation::person_only;
use crate::error::DaemonError;
use crate::letters::{Post, VOLEE};
use crate::missions::acts::{self, Did, Here};
use crate::missions::{add, closed_list, next};
use crate::server::Shared;
use crate::support::blocking;
use crate::ui::LaunchStore;

/// The name of a mission `waiting` would be opened beside and that is not open any
/// more, or is being closed.
pub(super) fn closed_one(
    store: &LaunchStore,
    launches: &[LaunchRecord],
    waiting: &Waiting,
) -> Option<String> {
    let is_open = |id: &String| {
        let mut all = launches.iter();
        all.any(|l| l.id == *id && !store.is_closing(name_of(l)))
    };
    let mut beside = waiting.beside.iter();
    let closed = beside.find(|one| !is_open(&one.launch))?;
    Some(closed.name.clone())
}

/// The launches that wait for the person now.
fn standing(store: &LaunchStore) -> Result<Vec<Waiting>, String> {
    let mut waiting = kept(store, crate::acts::now_ms())?.waiting;
    if !waiting.is_empty() {
        let launches = store.open()?;
        waiting.retain(|one| closed_one(store, &launches, one).is_none());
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

/// The mission of the request `id` is open, on the person's yes.
pub(crate) fn opened(
    store: &LaunchStore,
    post: Option<&Post>,
    snapshot: &Snapshot,
    id: u32,
) -> Result<(), String> {
    let now = crate::acts::now_ms();
    let memory = kept(store, now)?;
    if let Some(waiting) = memory.waiting.iter().find(|waiting| waiting.id == id) {
        let text =
            "They said that it is another subject: its mission is open, and its agent starts.";
        tell(post, snapshot, waiting, text, now)?;
    }
    forget(store, id, now)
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
        let Some(closed) = closed_one(store, launches, waiting) else {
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

/// `subject.answer`.
pub(crate) async fn answer(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: AnswerParams,
) -> Result<Answer, DaemonError> {
    let services = shared.services.get();
    let post = services.and_then(|services| services.post.clone());
    acts::alone(shared, peer, params.by.clone(), move |here| {
        person_only(here.caller, "says what becomes of a launch that waits")?;
        let memory = kept(here.store, here.now)?;
        let waiting = memory.waiting.iter().find(|one| one.id == params.id);
        let waiting = waiting.ok_or_else(|| gone(params.id))?;
        let name = &waiting.record.name;
        let (did, text) = match &params.join {
            None => {
                let did = Did::done(
                    name,
                    None,
                    "dropped: it waited to be opened, and nothing was started".to_owned(),
                );
                let text = "They dropped it: nothing was started. Do not launch it again.";
                (did, text.to_owned())
            }
            Some(into) => {
                let did = joins(here, waiting, into)?;
                let id = did.answer.action.as_ref().map_or(0, |action| action.id);
                let text =
                    format!("They joined it to the mission {into}: it is the action {id} there.");
                (did, text)
            }
        };
        tell(post.as_deref(), here.snapshot, waiting, &text, here.now)?;
        forget(here.store, waiting.id, here.now)?;
        Ok(did)
    })
    .await
}

/// Puts what waits in the mission `into`, as the action whoever launched it asked
/// for and the person started.
fn joins(here: &Here<'_>, waiting: &Waiting, into: &str) -> Result<Did, String> {
    let one = waiting.beside.iter().find(|one| one.name == into);
    let one = one.ok_or_else(|| {
        let names: Vec<&str> = waiting.beside.iter().map(|one| one.name.as_str()).collect();
        format!("it may join {}, and not {into}", names.join(", "))
    })?;
    let mission = here.launches.iter().find(|l| l.id == one.launch);
    let mission = mission.ok_or_else(|| format!("the mission {into} is closed"))?;
    super::super::not_closing(here.store, name_of(mission))?;
    if let Some(why) = closed_list(mission) {
        return Err(why.to_owned());
    }
    let (record, more) = (&waiting.record, &waiting.more);
    let task = record.task.as_deref().unwrap_or_default();
    let mut id = 0;
    let after = acts::rewritten(here, mission, |change| {
        id = add(change, task, Origin::Asked, waiting.by.clone(), here.now);
        acts::name(change, id, (more.model.clone(), more.effort.clone()));
        acts::keyed(change, id, &record.id);
        acts::marked(change, id, true);
        if let Some(action) = change.actions.iter_mut().find(|a| a.id == id) {
            action.started_by = Some(Asker::person());
            action.chosen_at = Some(here.now);
        }
        next::name_one(here.snapshot, change, id, here.launches, false);
    })?;
    let mut did = acts::said(here, &after, id, false, "started");
    let goal = one_line(task);
    did.noted = Some(format!(
        "{}: joined {into} as action {id}, as the person said. {goal}. {}",
        name_of(mission),
        super::super::split::out_of(into, id)
    ));
    Ok(did)
}
