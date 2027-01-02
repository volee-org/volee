//! The launches that wait for the person, whatever they wait for: whether their
//! subject is another one (ADR 0093, section 5). One list, one proof of who answers.
//! Only the person does: not a lead that answers for them, not a message. To open one
//! is a launch, which their client makes.

mod kept;

use std::sync::Arc;

use volee_proto::paths::command_name;
use volee_proto::records::LaunchRecord;
use volee_proto::subject::{AnswerParams, Waiting};
use volee_proto::ui::Snapshot;
use volee_proto::work::Answer;

use super::acts::{self, Did};
use super::subject;
use crate::delegation::person_only;
use crate::error::DaemonError;
use crate::letters::{Post, VOLEE};
use crate::server::Shared;
use crate::support::blocking;
use crate::ui::LaunchStore;

pub(crate) use kept::Kept;
pub(in crate::missions) use kept::Refused;

pub(super) fn kept(store: &LaunchStore, now: i64) -> Result<Kept, String> {
    Kept::read(store, now, subject::within())
}

pub(super) fn gone(id: u32) -> String {
    format!(
        "no launch waits as {id}: it was answered, or its mission was closed. See `{} mission \
         beside`",
        command_name()
    )
}

fn name_of(mission: &LaunchRecord) -> &str {
    mission.mission.as_deref().unwrap_or(&mission.name)
}

/// Keeps the launch of `waiting` for the person, once: the same one asked again is
/// the same request. Its number, and whether it is a new one.
pub(super) fn once(memory: &mut Kept, waiting: Waiting) -> (u32, bool) {
    let same = |known: &&Waiting| {
        known.by.session == waiting.by.session
            && known.record.name == waiting.record.name
            && known.record.task == waiting.record.task
    };
    match memory.waiting.iter().find(same) {
        Some(known) => (known.id, false),
        None => (memory.wait(waiting), true),
    }
}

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
                let did = subject::joins(here, waiting, into)?;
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
