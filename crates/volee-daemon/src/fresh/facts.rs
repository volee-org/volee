//! The facts of an agent whose conversation may be left for a fresh one, each read
//! where it is kept: of a lead (ADR 0080) and of a worker (ADR 0094, point 3).
//! Nothing is judged here, and what could not be read is said so.

use std::path::Path;

use serde_json::Value;
use volee_mux::process;
use volee_proto::records::LaunchRecord;
use volee_proto::tune::{Busy, Temporary};
use volee_proto::ui::{Snapshot, UiAgent};
use volee_store::LetterState;

use super::handover;
use super::when::{Facts, Rest};
use crate::acts::now_ms;
use crate::release::Views;
use crate::tune::claude;
use crate::tune::plan;
use crate::ui::LaunchStore;

/// Whose facts are read, and where.
#[derive(Clone, Copy)]
pub(crate) struct Of<'a> {
    pub(crate) snapshot: &'a Snapshot,
    pub(crate) store: &'a LaunchStore,
    /// The folder of volee's own files.
    pub(crate) dir: &'a Path,
    pub(crate) agent: &'a UiAgent,
    /// Its launch, proven to be of this session.
    pub(crate) record: Option<&'a LaunchRecord>,
    pub(crate) views: &'a Views,
}

/// The facts that are read the same way for every agent, with its temporary files.
/// Left to who asks: [`Facts::shown`], which lists every program of the machine
/// ([`is_shown`]), [`Facts::notes`], which only a lead keeps, and
/// [`Facts::claimed`].
pub(crate) fn read(of: &Of<'_>) -> (Facts, Temporary) {
    let Of {
        snapshot,
        store,
        dir,
        agent,
        record,
        views,
    } = *of;
    let now = now_ms();
    let session = agent.session_id.as_str();
    let digest = store.digest(session);
    let rest = match Busy::of(snapshot, agent) {
        Some(Busy::Answer) => Rest::Asks,
        Some(Busy::Subagent | Busy::Turn) => Rest::Works,
        None => {
            // The hooks know a turn that starts before the list does.
            let ended = digest.ended.as_ref().map_or(0, |turn| turn.at);
            if digest.active.is_some_and(|(_, at)| at > ended) {
                Rest::Works
            } else {
                Rest::Rests
            }
        }
    };
    let ended = |id: &String| {
        let drone = agent.drones.iter().find(|drone| drone.id == *id);
        drone.is_some_and(|drone| drone.ended_at.is_some())
    };
    let tasks = digest.left_running().map(|ids| {
        let runs = ids.iter().filter(|id| !ended(id));
        runs.cloned().collect::<Vec<_>>()
    });
    let below = handover::under(snapshot, session);
    let asks = |one: &&&UiAgent| {
        let card = |card: &volee_proto::ui::DecisionCard| card.session_id == one.session_id;
        one.asks_above.as_ref().is_some_and(|asks| !asks.offer)
            || snapshot.decisions.iter().any(card)
    };
    let asked_by = below.iter().find(asks).map(|one| {
        let named = one.name.clone();
        named.unwrap_or_else(|| claude::short(&one.session_id).to_owned())
    });
    let tuned = crate::tune::kept::read(&dir.join(crate::tune::FILE));
    // Messages that cannot be read are not messages that are not there.
    let letters = store.with(|store| store.open_letters(now)).ok();
    let any = |is: &dyn Fn(&volee_store::StoredLetter) -> bool| {
        let mut all = letters.as_ref()?.iter();
        Some(all.any(|letter| letter.session_id == session && is(letter)))
    };
    let open = |state: LetterState| matches!(state, LetterState::Waiting | LetterState::Sent);
    let written = store.with(|store| store.letters(Some(session), 50));
    let last_letter = written.ok().and_then(|letters| {
        let persons = letters.iter().filter(|letter| letter.sender.is_none());
        persons.map(|letter| letter.created_at).max()
    });
    let given = tuned.as_ref().ok().and_then(|kept| kept.given.get(session));
    let mode_moved = record.and_then(|record| {
        let runs = plan::current(record, &digest.runs_with, given);
        plan::moved(record, &runs, given)
    });
    let temporary = crate::tune::temporary::of(session, digest.job_dir.as_deref());
    let facts = Facts {
        now,
        ours: record.is_some(),
        background: agent.background,
        tokens: agent.context_tokens,
        window: agent.context_window.map(|window| window.tokens),
        model: agent.model.clone(),
        cache: agent.cache.map(|cache| cache.at(now)),
        answered_at: agent.cache.and_then(|cache| cache.last_answer_at),
        lifetime_ms: agent
            .cache
            .and_then(|cache| cache.lifetime_secs)
            .map(|s| i64::from(s) * 1_000),
        cold_at: agent.cache.and_then(|cache| cache.cold_at),
        rest,
        waits_in_words: agent.waits_for_person.is_some(),
        tasks,
        crons: (digest.weight.crons).map(|crons| u32::try_from(crons).unwrap_or(u32::MAX)),
        programs: Some(
            (crate::tune::ends_with(agent).into_iter())
                .map(|ends| ends.what)
                .collect(),
        ),
        asked_by,
        change_waits: tuned
            .as_ref()
            .is_ok_and(|kept| kept.changes.contains_key(session)),
        view_open: !views.of(session).is_empty(),
        draft: draft(dir, session),
        letter_on_its_way: any(&|letter| letter.sender.is_none() && open(letter.state)),
        prompted_at: digest.person_at,
        last_word_at: digest.person_at.max(last_letter),
        in_flight: any(&|letter| letter.sender.is_some() && letter.state == LetterState::Sent),
        mode_moved,
        temporary_known: !matches!(temporary, Temporary::Unknown) && tuned.is_ok(),
        ..Facts::default()
    };
    (facts, temporary)
}

/// Whether a terminal shows `session`; `None` when the system does not say. It
/// lists every program of the machine: asked last, and only when it decides.
pub(crate) fn is_shown(session: &str) -> Option<bool> {
    let all = process::commands()?;
    Some(crate::tune::is_open(
        all.values().map(String::as_str),
        session,
    ))
}

/// Whether a draft is kept for `session` in the interface; `None` when the file
/// cannot be read. Only the presence of its entry is read.
fn draft(dir: &Path, session: &str) -> Option<bool> {
    let text = match std::fs::read_to_string(dir.join("drafts.json")) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
    };
    let drafts = serde_json::from_str::<Value>(&text).ok()?;
    Some(drafts.get(session).is_some() || drafts.pointer("/drafts")?.get(session).is_some())
}
