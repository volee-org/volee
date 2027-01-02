//! The launches, changed one at a time and as they are now. A copy read
//! earlier is never written back whole: the mission may be closed since, or
//! somebody else may have noted something on it.

use std::collections::{BTreeMap, BTreeSet};

use volee_proto::records::{LaunchRecord, SaidSession};
use volee_proto::ui::Snapshot;
use volee_proto::work::Asker;
use volee_store::{Store, StoreError};

use crate::delegation::Caller;

/// The open launches, the oldest first.
pub(crate) fn open(store: &Store) -> Result<Vec<LaunchRecord>, StoreError> {
    let bodies = store.open_launches()?;
    Ok(bodies
        .iter()
        .filter_map(|body| serde_json::from_str(body).ok())
        .collect())
}

/// When each open launch was first written, by its id: the order the agents were
/// launched in. Nothing written on a launch after moves it.
pub(crate) fn opened(store: &Store) -> Result<BTreeMap<String, i64>, StoreError> {
    Ok(store.open_launch_times()?.into_iter().collect())
}

fn body(record: &LaunchRecord) -> Result<String, StoreError> {
    serde_json::to_string(record).map_err(StoreError::Serialize)
}

/// Changes the open launch `id`. `false`, and nothing written, when it was
/// closed: that never opens it again.
pub(crate) fn rewrite(
    store: &Store,
    id: &str,
    change: impl FnOnce(&mut LaunchRecord),
) -> Result<bool, StoreError> {
    let Some(mut record) = open(store)?.into_iter().find(|record| record.id == id) else {
        return Ok(false);
    };
    change(&mut record);
    store.rewrite_launch(id, &body(&record)?)
}

/// Changes the open launches `ids` as one fact, and writes `new` with them: a daemon
/// that dies leaves all of it or nothing. `false`, and nothing written, when one of
/// them is closed, or somebody else writes them all the time.
pub(crate) fn change_together(
    store: &Store,
    new: Option<&LaunchRecord>,
    ids: &[&str],
    change: impl Fn(&mut LaunchRecord),
    now: i64,
) -> Result<bool, StoreError> {
    /// How often they are read again when somebody else wrote one meanwhile.
    const TRIES: usize = 5;
    let new = match new {
        Some(new) => Some((new.id.as_str(), body(new)?)),
        None => None,
    };
    for _ in 0..TRIES {
        let mut swaps = Vec::new();
        for known in store.open_launches()? {
            let Ok(mut record) = serde_json::from_str::<LaunchRecord>(&known) else {
                continue;
            };
            if ids.contains(&record.id.as_str()) {
                change(&mut record);
                swaps.push((record.id.clone(), known, body(&record)?));
            }
        }
        if swaps.len() != ids.len() {
            return Ok(false);
        }
        let new = new.as_ref().map(|(id, body)| (*id, body.as_str()));
        if store.swap_launches(new, &swaps, now)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Changes each open launch `change` says it changed. One that somebody else
/// writes at the same moment is read again. Whether one changed.
pub(crate) fn change_all(
    store: &Store,
    change: impl Fn(&mut LaunchRecord) -> bool,
) -> Result<bool, StoreError> {
    /// How often a launch is read again before it is left as it is.
    const TRIES: usize = 5;
    let mut changed = false;
    for _ in 0..TRIES {
        let mut again = false;
        for known in store.open_launches()? {
            let Ok(mut record) = serde_json::from_str::<LaunchRecord>(&known) else {
                continue;
            };
            if !change(&mut record) {
                continue;
            }
            let written = store.swap_launch(&record.id, &known, &body(&record)?)?;
            changed |= written;
            again |= !written;
        }
        if !again {
            break;
        }
    }
    Ok(changed)
}

/// Opens the launch of a worker given a place by the launch `coordinator`.
/// `false`, and nothing written, when that one was closed, or when the worker
/// has a launch already: it is written once. `begin` notes on `coordinator` what
/// the worker is started for, written with it.
pub(crate) fn join(
    store: &Store,
    record: &LaunchRecord,
    coordinator: Option<&str>,
    begin: impl FnOnce(&mut LaunchRecord),
    from: Option<u32>,
    now: i64,
) -> Result<bool, StoreError> {
    let of = match coordinator {
        Some(id) => match open(store)?.into_iter().find(|record| record.id == id) {
            Some(of) => Some(of),
            None => return Ok(false),
        },
        None => None,
    };
    if is_written(store, &record.id, from)? {
        return Ok(false);
    }
    let own = body(record)?;
    if let Some(mut of) = of {
        begin(&mut of);
        store.put_launch_with((&record.id, &own), (&of.id, &body(&of)?), now)?;
    } else {
        store.put_launch(&record.id, &own, now)?;
    }
    Ok(true)
}

/// Whether there is, or was, a launch `id`, for the process `from`.
pub(crate) fn is_written(store: &Store, id: &str, from: Option<u32>) -> Result<bool, StoreError> {
    Ok(is_closed(store, id, from)? || open(store)?.iter().any(|record| record.id == id))
}

/// Whether the launch `id` is closed for the process `from`. One taken back
/// before it was read is so for the process that took it back only: nobody
/// stops the launch of another.
fn is_closed(store: &Store, id: &str, from: Option<u32>) -> Result<bool, StoreError> {
    Ok(store.closed_launch(id)?.is_some_and(|body| {
        body.parse::<u32>()
            .map_or(true, |closer| Some(closer) == from)
    }))
}

/// Writes `launch`, whose agent came after all, and opens it again when it was closed.
/// `back` notes on `mission` what it does, in the same write. `false`, and nothing
/// written, when that mission is closed.
pub(crate) fn came_back(
    store: &Store,
    launch: &LaunchRecord,
    mission: &str,
    back: impl FnOnce(&mut LaunchRecord),
    now: i64,
) -> Result<bool, StoreError> {
    let all = open(store)?;
    let find = |id: &str| all.iter().find(|record| record.id == id).cloned();
    let Some(mut of) = find(mission) else {
        return Ok(false);
    };
    back(&mut of);
    // What was written on it since it was read stays.
    let mut own = find(&launch.id).unwrap_or_else(|| launch.clone());
    own.first_turn.clone_from(&launch.first_turn);
    store.put_launch_with((&own.id, &body(&own)?), (&of.id, &body(&of)?), now)?;
    Ok(true)
}

/// Takes back a launch nobody wrote yet: a client that had no answer in time
/// closes it, and may be read before its first call. What is kept is no launch,
/// only the number of that process. `false`, and nothing written, when it is
/// open by now.
pub(crate) fn never(store: &Store, id: &str, from: u32, now: i64) -> Result<bool, StoreError> {
    Ok(store.put_closed_launch(id, &from.to_string(), now)? || store.closed_launch(id)?.is_some())
}

/// Takes off a launch what only the daemon says of a mission and of the work of
/// its agents (ADR 0061).
pub(crate) fn not_said(record: &mut LaunchRecord) {
    record.no_session = false;
    record.grew = None;
    record.handed = None;
    record.taken_back = None;
    record.actions = Vec::new();
    (record.version, record.wrote_at) = (None, None);
    (record.launched_by, record.starts_at) = (None, None);
    (record.asked_by, record.written_by) = (None, None);
    (record.plumage, record.first_turn, record.launched_for) = (None, None, None);
}

/// Who launched a launch, and who wrote its task, as the daemon knows them
/// itself. Nothing of it comes from a client.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Who {
    /// Who called: the person, or an agent. It proves who launched, and never
    /// who wrote the task.
    pub(crate) launched: Option<Asker>,
    /// The agent whose words the task holds, when the daemon keeps them.
    pub(crate) wrote: Option<Asker>,
}

impl Who {
    /// Read for `record` from who calls: the person, or the agent that calls;
    /// for one volee cannot tell, nothing, which reads as not known. A launch
    /// for an action that existed keeps nothing: its words are those of the
    /// action, which says itself who asked. Neither does one with no task.
    pub(crate) fn of(
        record: &LaunchRecord,
        snapshot: &Snapshot,
        caller: &Caller,
        launches: &[LaunchRecord],
    ) -> Self {
        let Some(task) = record.task.as_deref().filter(|_| record.action.is_none()) else {
            return Self::default();
        };
        Self {
            launched: match caller {
                Caller::Unknown(_) => None,
                known => Some(crate::missions::asker(snapshot, known)),
            },
            wrote: writer_of(launches, task),
        }
    }

    /// Written on `record`.
    pub(crate) fn note(self, record: &mut LaunchRecord) {
        (record.asked_by, record.written_by) = (self.launched, self.wrote);
    }
}

/// Whether the launch `id` has a row, open or not, read or not.
pub(crate) fn was_written(store: &Store, id: &str) -> Result<bool, StoreError> {
    Ok(opened(store)?.contains_key(id) || store.closed_launch(id)?.is_some())
}

/// The fewest characters of a text of an agent that say a task holds it: a
/// shorter one ("Fix it") is in too many tasks to say anything.
const SAYS: usize = 24;

/// The agent whose words `task` holds, as the daemon keeps them on the actions
/// of the open missions: what an agent asked or proposed, and what one said
/// came of an action. Spaces and line ends do not count.
pub(crate) fn writer_of(launches: &[LaunchRecord], task: &str) -> Option<Asker> {
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let task = flat(task);
    let held = |text: &str| {
        let text = flat(text);
        text.chars().count() >= SAYS && task.contains(&text)
    };
    launches.iter().flat_map(|l| &l.actions).find_map(|action| {
        let asked = action.words.as_deref().unwrap_or(&action.goal);
        if !action.by.is_person() && held(asked) {
            return Some(action.by.clone());
        }
        let teller = action.done_by.as_ref().filter(|by| !by.is_person())?;
        (action.result.as_deref().is_some_and(held)).then(|| teller.clone())
    })
}

/// What a client says of the session of a launch, as it is kept. The word of the
/// `person` is enough. That of anybody else only says which session to look for: it
/// has the launch once something proves it (ADR 0059).
pub(crate) fn from_client(record: &mut LaunchRecord, person: bool) {
    record.said = None;
    if !person && (record.session_id.is_some() || record.short_id.is_some()) {
        record.said = Some(SaidSession {
            session_id: record.session_id.take(),
            short_id: record.short_id.take(),
        });
    }
}

/// Notes on `known`, a launch whose client speaks again, what it says of its session
/// now. The id volee chose for a tab that was gone is forgotten when the person says
/// so: the session that came in the background has another one. When somebody else
/// does, both are kept, and the other needs its proof.
fn hear(known: &mut LaunchRecord, said: LaunchRecord) {
    let is_chosen = known.session_id.as_ref() == Some(&known.id);
    let another =
        |whole: &Option<String>, short: &Option<String>| whole.is_none() && short.is_some();
    if said.session_id.is_some() || said.short_id.is_some() {
        if is_chosen && another(&said.session_id, &said.short_id) {
            known.session_id = None;
        }
        known.short_id = said.short_id.or(known.short_id.take());
        known.session_id = said.session_id.or(known.session_id.take());
        known.said = None;
    } else if let Some(said) = said.said {
        let started = another(&said.session_id, &said.short_id);
        let is_beside = is_chosen && (started || known.said.is_some());
        if known.session_id.is_some() && !is_beside {
            return;
        }
        // Another start than the one of the session it named names another session.
        let starts = |whole: &String| {
            (said.short_id.as_ref()).is_none_or(|short| whole.starts_with(short.as_str()))
        };
        let mut before = known.said.take().unwrap_or_default();
        before.session_id = before.session_id.filter(starts);
        known.said = Some(SaidSession {
            session_id: said.session_id.or(before.session_id),
            short_id: said.short_id.or(before.short_id),
        });
    }
}

/// Writes what a client says of a launch, once: a resume runs its options where
/// it says. On one already written, a client only adds the session that came,
/// and whatever else it says, a field added later included, is not read. What
/// the daemon decides is never a client's to say: a place, a branch, who has the
/// work now. `false`, and nothing written, when it was closed while the client
/// started its session, or by `from`, the process that says it, before.
#[cfg(test)]
pub(crate) fn told(
    store: &Store,
    record: LaunchRecord,
    from: Option<u32>,
    now: i64,
) -> Result<bool, StoreError> {
    told_by(store, record, from, Who::default(), now)
}

/// [`told`], with who launched it as the daemon saw it ([`Who`]): kept on a
/// launch written for the first time, and never changed after. A launch that
/// has a row already, in any state (closed, taken back before it was written,
/// or one that cannot be read), is not the first time: it keeps nothing.
pub(crate) fn told_by(
    store: &Store,
    mut record: LaunchRecord,
    from: Option<u32>,
    who: Who,
    now: i64,
) -> Result<bool, StoreError> {
    let is_new = !was_written(store, &record.id)?;
    if is_closed(store, &record.id, from)? {
        return Ok(false);
    }
    // The person may have cleared the session before its client said that it
    // came (ADR 0063).
    crate::follow::Ways::read(store).launch(&mut record);
    if let Some(mut known) = open(store)?.into_iter().find(|known| known.id == record.id) {
        hear(&mut known, record);
        record = known;
    } else {
        // An empty list says that its mission has one branch per repository.
        record.trees = record.trees.map(|_| Vec::new());
        (record.seat, record.done_at) = (None, None);
        (record.taken_by, record.left_by) = (None, None);
        not_said(&mut record);
        if is_new {
            who.note(&mut record);
        }
    }
    store.put_launch(&record.id, &body(&record)?, now)?;
    Ok(true)
}

/// Whether the session of `record` is to be proven by a hook: nothing gives it one.
pub(crate) fn waits_for_a_hook(record: &LaunchRecord) -> bool {
    record.is_unproven() && !record.no_session && record.done_at.is_none()
}

/// Forgets what was said beside the tab of each launch of `came`: volee saw that tab, so
/// the word of the person holds.
pub(crate) fn tabs_came(store: &Store, came: &BTreeSet<String>) -> Result<bool, StoreError> {
    change_all(store, |record| {
        let its = came.contains(&record.id) && record.another_was_said();
        if its {
            record.said = None;
        }
        its
    })
}

/// Whether `session` is the one a client said for `record`, or the one that has its
/// work since.
pub(crate) fn is_said(record: &LaunchRecord, ways: &crate::follow::Ways, session: &str) -> bool {
    let mut said = record.as_said();
    ways.launch(&mut said);
    said.is_of(session)
}

/// Writes down which session each launch started, by launch, once they are `proven`.
/// What follows a session reads that one. They were judged on what was read earlier:
/// one that is of another launch by now, or that somebody `linked`, stays what it is.
pub(crate) fn came(
    store: &Store,
    proven: &BTreeMap<String, String>,
    linked: &BTreeSet<String>,
) -> Result<bool, StoreError> {
    let has: BTreeSet<String> = open(store)?
        .into_iter()
        .filter_map(|record| record.session_id)
        .collect();
    let ways = crate::follow::Ways::read(store);
    // The person may have given the start of its id: no hook is waited for then, and it
    // has no session yet all the same.
    let is_open = |record: &LaunchRecord| {
        let has_none = record.session_id.is_none()
            // The tab may have come since.
            || record.another_was_said()
                && matches!(store.sessions_starting(&record.id), Ok(heard) if heard.is_empty());
        has_none && !record.no_session && record.done_at.is_none()
    };
    change_all(store, |record| {
        let its = proven.get(&record.id).filter(|session| {
            is_open(record)
                && is_said(record, &ways, session)
                && !has.contains(*session)
                && !linked.contains(*session)
        });
        let Some(session) = its else {
            return false;
        };
        // Its client may not have said the whole id yet: it is still told that this is
        // the one.
        let short = record.as_said().short_id;
        record.short_id = short.filter(|short| session.starts_with(short.as_str()));
        record.session_id = Some(session.clone());
        record.said = None;
        true
    })
}

/// Writes that `session` is the one the launch `id` started, as the person said.
/// `false` when something else says which it is by now.
pub(crate) fn is_it(store: &Store, id: &str, session: &str) -> Result<bool, StoreError> {
    change_all(store, |record| {
        // Of the start of an id alone, nothing proved which one it is.
        let open = record.session_id.is_none() && record.is_of(session);
        let its = record.id == id && (record.is_unproven() || open);
        if its {
            record.session_id = Some(session.to_owned());
            record.said = None;
        }
        its
    })
}

#[cfg(test)]
mod tests {
    use volee_proto::plumage::{Rank, choose};
    use volee_proto::records::{MissionTree, Seat};
    use volee_proto::work::{Action, Version};

    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        (dir, store)
    }

    fn launch(id: &str) -> LaunchRecord {
        LaunchRecord {
            id: id.to_owned(),
            ..LaunchRecord::default()
        }
    }

    #[test]
    fn the_time_of_a_launch_never_moves_once_it_is_written() {
        let (dir, store) = store();
        let lead = LaunchRecord {
            kind: volee_proto::ui::Place::Lead,
            name: "billing".to_owned(),
            session_id: Some("a".to_owned()),
            ..launch("lead")
        };
        assert!(told(&store, lead.clone(), None, 100).unwrap());
        assert!(join(&store, &launch("w"), Some("lead"), |_| {}, None, 200).unwrap());
        let times = |store: &Store| opened(store).unwrap().into_iter().collect::<Vec<_>>();
        let first = vec![("lead".to_owned(), 100), ("w".to_owned(), 200)];
        assert_eq!(times(&store), first);
        // Another name.
        assert!(rewrite(&store, "lead", |r| r.name = "payments".to_owned()).unwrap());
        assert_eq!(times(&store), first);
        // It goes on in a fresh conversation: another session on the same launch.
        let fresh = crate::follow::Via::Fresh;
        let moved = crate::follow::go_on(&store, dir.path(), "a", "b", fresh, 500).unwrap();
        assert!(moved.is_some());
        assert_eq!(open(&store).unwrap()[0].session_id.as_deref(), Some("b"));
        assert_eq!(times(&store), first);
        // A hand over: the launch of the worker is rewritten in place for another
        // mission, with the mark of what it was.
        let handed = volee_proto::hand::Handed {
            to: "refunds".to_owned(),
            at: 700,
            ..volee_proto::hand::Handed::default()
        };
        assert!(
            rewrite(&store, "w", |r| {
                r.mission = Some("refunds".to_owned());
                r.handed = Some(handed);
            })
            .unwrap()
        );
        assert_eq!(times(&store), first);
        // Its client says it again, and an agent that comes back is written with
        // its mission: both much later.
        assert!(told(&store, lead, None, 800).unwrap());
        assert!(came_back(&store, &launch("w"), "lead", |_| {}, 900).unwrap());
        assert_eq!(times(&store), first);
        // Closed, it has no time any more; opened again, it has its first one.
        store.close_launch("w", 950).unwrap();
        assert_eq!(times(&store), first[..1]);
    }

    #[test]
    fn a_closed_launch_is_never_opened_again_by_a_change() {
        let (_dir, store) = store();
        assert!(join(&store, &launch("c"), None, |_| {}, None, 1).unwrap());
        assert!(rewrite(&store, "c", |r| r.done_at = Some(5)).unwrap());
        assert_eq!(open(&store).unwrap()[0].done_at, Some(5));
        store.close_launch("c", 6).unwrap();
        assert!(!rewrite(&store, "c", |r| r.done_at = None).unwrap());
        assert!(!join(&store, &launch("w"), Some("c"), |_| {}, None, 7).unwrap());
        assert!(!told(&store, launch("c"), None, 8).unwrap());
        assert_eq!(open(&store).unwrap(), Vec::new());
    }

    #[test]
    fn a_launch_taken_back_first_is_closed_for_its_process_only() {
        let (_dir, store) = store();
        assert!(never(&store, "w", 7, 1).unwrap());
        assert!(!told(&store, launch("w"), Some(7), 2).unwrap());
        assert!(!join(&store, &launch("w"), None, |_| {}, Some(7), 2).unwrap());
        assert_eq!(open(&store).unwrap(), Vec::new());
        assert!(told(&store, launch("w"), Some(8), 3).unwrap());
        // It is there: only the call that looks at who asks closes it.
        assert!(!never(&store, "w", 7, 4).unwrap());
        assert_eq!(open(&store).unwrap().len(), 1);
        store.close_launch("w", 5).unwrap();
        assert!(!told(&store, launch("w"), Some(8), 6).unwrap());
    }

    #[test]
    fn a_change_keeps_what_was_noted_since() {
        let (_dir, store) = store();
        told(&store, launch("w"), None, 1).unwrap();
        rewrite(&store, "w", |r| r.session_id = Some("s".to_owned())).unwrap();
        rewrite(&store, "w", |r| r.done_at = Some(5)).unwrap();
        // A client that kept an older copy.
        told(&store, launch("w"), None, 6).unwrap();
        let kept = &open(&store).unwrap()[0];
        assert_eq!(
            (kept.session_id.as_deref(), kept.done_at),
            (Some("s"), Some(5))
        );
    }

    /// A task that holds what an agent asked, proposed or said came of an action is
    /// not the person's words, however it is laid out. Their own words are.
    #[test]
    fn a_task_that_holds_the_words_of_an_agent_is_known() {
        use volee_proto::work::Action;
        let agent = Asker::agent("s-lead", "lead");
        let mission = LaunchRecord {
            actions: vec![
                Action {
                    goal: "Round the totals of a cart once".to_owned(),
                    by: agent.clone(),
                    ..Action::default()
                },
                Action {
                    goal: "Keep the reason of a refund with it".to_owned(),
                    by: Asker::person(),
                    result: Some("The reason is kept in a new column".to_owned()),
                    done_by: Some(agent),
                    ..Action::default()
                },
                Action {
                    goal: "Fix it".to_owned(),
                    by: Asker::agent("s-lead", "lead"),
                    ..Action::default()
                },
            ],
            ..launch("m")
        };
        let wrote = |task: &str| writer_of(std::slice::from_ref(&mission), task);
        let lead = Some(Asker::agent("s-lead", "lead"));
        assert_eq!(wrote("Round the totals\n  of a cart once, please"), lead);
        assert_eq!(
            wrote("Go on.\nBefore: The reason is kept in a new column"),
            lead
        );
        // What the person asked, and a text too short to say anything.
        assert_eq!(wrote("Keep the reason of a refund with it"), None);
        assert_eq!(wrote("Fix it in the cart, then show me"), None);
    }

    /// Who calls is who launched: the person, the agent that calls, and nobody
    /// when volee cannot tell. Nothing for a launch with no task, or for an
    /// action that existed.
    #[test]
    fn who_launched_is_read_from_who_calls() {
        use crate::delegation::Doubt;
        use volee_proto::ui::UiAgent;
        let snapshot = Snapshot {
            agents: vec![UiAgent {
                session_id: "s-lead".to_owned(),
                name: Some("lead".to_owned()),
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        };
        let with_task = LaunchRecord {
            task: Some("Show the cart".to_owned()),
            ..launch("w")
        };
        let of = |record: &LaunchRecord, caller: Caller| {
            Who::of(record, &snapshot, &caller, &[]).launched
        };
        assert_eq!(of(&with_task, Caller::Person), Some(Asker::person()));
        let agent = of(&with_task, Caller::Agent("s-lead".to_owned())).unwrap();
        assert_eq!(agent.session.as_deref(), Some("s-lead"));
        for doubt in [
            Doubt::Unread,
            Doubt::Unlisted,
            Doubt::NoTerminal,
            Doubt::Inherited,
        ] {
            assert_eq!(of(&with_task, Caller::Unknown(doubt)), None);
        }
        assert_eq!(of(&launch("w"), Caller::Person), None);
        let for_an_action = LaunchRecord {
            action: Some(2),
            ..with_task
        };
        assert_eq!(of(&for_an_action, Caller::Person), None);
    }

    /// Who launched is kept on a launch written for the first time only: one that
    /// has a row already, closed or not readable, takes nothing from a later caller.
    #[test]
    fn who_launched_is_kept_the_first_time_only() {
        use volee_proto::work::Asker;
        let who = |launched: Asker| Who {
            launched: Some(launched),
            wrote: None,
        };
        let kept = |store: &Store, id: &str| {
            let all = open(store).unwrap();
            all.into_iter().find(|r| r.id == id).unwrap().asked_by
        };
        let (_dir, store) = store();
        let agent = Asker::agent("s-lead", "lead");
        // An agent launched it; the person's client speaks of it later.
        assert!(told_by(&store, launch("w"), None, who(agent.clone()), 1).unwrap());
        assert!(told_by(&store, launch("w"), None, who(Asker::person()), 2).unwrap());
        assert_eq!(kept(&store, "w"), Some(agent));
        // A caller volee cannot tell leaves nothing, and nobody adds it after.
        assert!(told_by(&store, launch("u"), None, Who::default(), 3).unwrap());
        assert!(told_by(&store, launch("u"), None, who(Asker::person()), 4).unwrap());
        assert_eq!(kept(&store, "u"), None);
        // A row that cannot be read, and one that was closed: written again,
        // they are not new.
        store.put_launch("broken", "not a launch", 5).unwrap();
        assert!(told_by(&store, launch("broken"), None, who(Asker::person()), 6).unwrap());
        assert_eq!(kept(&store, "broken"), None);
        store
            .put_launch("gone", &body(&launch("gone")).unwrap(), 7)
            .unwrap();
        store.close_launch("gone", 8).unwrap();
        if told_by(&store, launch("gone"), None, who(Asker::person()), 9).unwrap() {
            assert_eq!(kept(&store, "gone"), None);
        }
    }

    /// What an agent says is kept apart, and the word of the person replaces it.
    #[test]
    fn what_an_agent_says_is_no_session_until_it_is_proven() {
        const SESSION: &str = "28ea197e-1111-4222-8333-444455556666";
        let (_dir, store) = store();
        // What is said of the launch `w`, and what is kept then.
        let says = |session: Option<&str>, short: Option<&str>, person: bool| {
            let mut said = LaunchRecord {
                session_id: session.map(str::to_owned),
                short_id: short.map(str::to_owned),
                ..launch("w")
            };
            from_client(&mut said, person);
            told(&store, said, None, 1).unwrap();
            open(&store).unwrap().remove(0)
        };
        // The id chosen for a tab, which was gone: the background gives another one.
        let kept = says(Some("w"), None, false);
        assert!(kept.is_unproven() && !kept.is_of("w") && kept.as_said().is_of("w"));
        let kept = says(None, Some("28ea197e"), false);
        assert!(kept.is_unproven() && kept.as_said().is_of(SESSION));
        let kept = says(Some(SESSION), Some("28ea197e"), false);
        assert_eq!(kept.session_id, None);
        assert_eq!(kept.as_said().session_id.as_deref(), Some(SESSION));
        // What a client writes there itself is not read.
        let forged = LaunchRecord {
            said: Some(SaidSession::default()),
            ..launch("w")
        };
        let mut read = forged;
        from_client(&mut read, true);
        assert_eq!(read.said, None);

        // Once proven, or said by the person, no word of an agent changes it.
        let kept = says(Some(SESSION), None, true);
        assert_eq!(
            (kept.session_id.as_deref(), kept.said),
            (Some(SESSION), None)
        );
        let kept = says(Some("another"), None, false);
        assert_eq!(
            (kept.session_id.as_deref(), kept.said),
            (Some(SESSION), None)
        );
    }

    /// The person launched it in a tab that was gone when its worktree was ready, and
    /// what started it in the background is nobody volee can tell.
    #[test]
    fn the_session_of_the_person_stays_until_another_one_is_proven() {
        const SESSION: &str = "28ea197e-1111-4222-8333-444455556666";
        let world = || {
            let (dir, store) = store();
            let mut said = launch("w");
            said.session_id = Some("w".to_owned());
            from_client(&mut said, true);
            told(&store, said, None, 1).unwrap();
            for whole in [None, Some(SESSION.to_owned())] {
                let mut said = launch("w");
                (said.session_id, said.short_id) = (whole, Some("28ea197e".to_owned()));
                from_client(&mut said, false);
                told(&store, said, None, 2).unwrap();
            }
            (dir, store)
        };
        let (_dir, store) = world();
        let kept = open(&store).unwrap().remove(0);
        assert_eq!(kept.session_id.as_deref(), Some("w"), "{kept:?}");
        assert!(kept.is_of("w") && !kept.is_of(SESSION) && kept.is_unproven());
        assert!(kept.as_said().is_of(SESSION) && waits_for_a_hook(&kept));
        // Its hook proves the other one.
        let proven = BTreeMap::from([("w".to_owned(), SESSION.to_owned())]);
        assert!(came(&store, &proven, &BTreeSet::new()).unwrap());
        let kept = open(&store).unwrap().remove(0);
        assert_eq!(
            (kept.session_id.as_deref(), kept.said),
            (Some(SESSION), None)
        );

        // Or the person says which one it is.
        let (_dir, store) = world();
        let mut said = launch("w");
        said.short_id = Some("38ea197e".to_owned());
        from_client(&mut said, true);
        told(&store, said, None, 3).unwrap();
        let kept = open(&store).unwrap().remove(0);
        assert_eq!((kept.session_id, kept.said), (None, None));
        assert_eq!(kept.short_id.as_deref(), Some("38ea197e"));
    }

    /// Whoever speaks last names one session: a wrong word before is no part of it.
    #[test]
    fn a_start_said_after_another_session_names_a_session_of_its_own() {
        const SESSION: &str = "28ea197e-1111-4222-8333-444455556666";
        const WRONG: &str = "38ea197e-1111-4222-8333-444455556666";
        let (_dir, store) = store();
        told(&store, launch("w"), None, 1).unwrap();
        let says = |whole: Option<&str>, short: &str| {
            let mut said = launch("w");
            said.session_id = whole.map(str::to_owned);
            said.short_id = Some(short.to_owned());
            from_client(&mut said, false);
            told(&store, said, None, 2).unwrap();
            open(&store).unwrap().remove(0).as_said()
        };
        assert!(says(Some(WRONG), "38ea197e").is_of(WRONG));
        let now = says(None, "28ea197e");
        assert!(now.is_of(SESSION) && !now.is_of(WRONG));
        // The start of the one that was named changes nothing.
        assert!(says(Some(SESSION), "28ea197e").is_of(SESSION));
        assert_eq!(says(None, "28ea197e").session_id.as_deref(), Some(SESSION));
    }

    /// Judged a moment ago on what was read then: the word of the person, or another
    /// launch, may have come since.
    #[test]
    fn a_session_that_became_something_else_meanwhile_is_not_written() {
        const SESSION: &str = "28ea197e-1111-4222-8333-444455556666";
        let proven = BTreeMap::from([("w".to_owned(), SESSION.to_owned())]);
        let world = || {
            let (dir, store) = store();
            let mut said = launch("w");
            said.short_id = Some("28ea197e".to_owned());
            from_client(&mut said, false);
            told(&store, said, None, 1).unwrap();
            (dir, store)
        };
        let of = |store: &Store, id: &str| {
            let mut all = open(store).unwrap().into_iter();
            all.find(|record| record.id == id).unwrap().session_id
        };
        let nobody = BTreeSet::new();
        let (_dir, store) = world();
        let linked = BTreeSet::from([SESSION.to_owned()]);
        assert!(!came(&store, &proven, &linked).unwrap());
        assert_eq!(of(&store, "w"), None);
        // The person said that it is the agent of another launch.
        let mut other = launch("other");
        other.session_id = Some(SESSION.to_owned());
        told(&store, other, None, 2).unwrap();
        assert!(!came(&store, &proven, &nobody).unwrap());
        assert_eq!(of(&store, "w"), None);

        // Or that another session is the one of this launch.
        let (_dir, store) = world();
        assert!(is_it(&store, "w", "another").unwrap());
        assert!(!came(&store, &proven, &nobody).unwrap());
        assert_eq!(of(&store, "w").as_deref(), Some("another"));

        let (_dir, store) = world();
        assert!(came(&store, &proven, &nobody).unwrap());
        let kept = open(&store).unwrap().remove(0);
        assert_eq!(
            (kept.session_id.as_deref(), kept.said),
            (Some(SESSION), None)
        );
        assert_eq!(kept.short_id.as_deref(), Some("28ea197e"));
    }

    #[test]
    fn a_background_session_is_known_by_the_start_of_its_id_then_by_all_of_it() {
        const SESSION: &str = "28ea197e-1111-4222-8333-444455556666";
        let (_dir, store) = store();
        // A tab was chosen, and was gone: its id never comes.
        let mut chosen = launch("w");
        chosen.session_id = Some("w".to_owned());
        told(&store, chosen, None, 1).unwrap();
        let mut said = launch("w");
        said.short_id = Some("28ea197e".to_owned());
        told(&store, said, None, 2).unwrap();
        let kept = open(&store).unwrap().remove(0);
        assert_eq!(kept.session_id, None);
        assert!(kept.is_of(SESSION) && !kept.is_of("28ea1970") && !kept.is_unproven());
        // Not listed yet, then listed among others.
        let nobody = BTreeSet::new();
        let proven = |session: &str| BTreeMap::from([("w".to_owned(), session.to_owned())]);
        assert!(!came(&store, &proven("other"), &nobody).unwrap());
        // Nothing proved it yet: the person says it of that one, and of no other.
        assert!(!is_it(&store, "w", "other").unwrap());
        assert!(came(&store, &proven(SESSION), &nobody).unwrap());
        assert_eq!(
            open(&store).unwrap()[0].session_id.as_deref(),
            Some(SESSION)
        );
        assert!(!came(&store, &proven(SESSION), &nobody).unwrap());
        // The person cannot make it another one any more.
        assert!(!is_it(&store, "w", "other").unwrap());
    }

    #[test]
    fn a_session_is_never_known_by_a_start_too_short_to_name_one() {
        for short in ["", "28", "28ea197", "28ea197e-1", "session!"] {
            let mut record = launch("w");
            record.short_id = Some(short.to_owned());
            assert!(record.is_unproven(), "{short}");
            assert!(!record.is_of("28ea197e-1111-4222-8333-444455556666"));
        }
        assert!(launch("w").is_unproven() && !launch("w").is_of(""));
        let (_dir, store) = store();
        told(&store, launch("w"), None, 1).unwrap();
        let proven = BTreeMap::from([("w".to_owned(), "28ea197e".to_owned())]);
        assert!(!came(&store, &proven, &BTreeSet::new()).unwrap());
        assert!(is_it(&store, "w", "s").unwrap());
        assert_eq!(open(&store).unwrap()[0].session_id.as_deref(), Some("s"));
    }

    #[test]
    fn a_client_gives_no_place_and_no_branch() {
        let (_dir, store) = store();
        let made_up = LaunchRecord {
            seat: Some(Seat::default()),
            trees: Some(vec![MissionTree::default()]),
            done_at: Some(1),
            no_session: true,
            actions: vec![Action::default()],
            version: Some(Version::default()),
            wrote_at: Some(1),
            plumage: Some(choose(None, Rank::Lead, &[])),
            ..launch("w")
        };
        told(&store, made_up, None, 1).unwrap();
        let kept = &open(&store).unwrap()[0];
        assert_eq!((&kept.seat, kept.done_at), (&None, None));
        assert_eq!(kept.trees, Some(Vec::new()));
        assert!(!kept.no_session && kept.actions.is_empty());
        assert_eq!((&kept.version, kept.wrote_at), (&None, None));
        assert_eq!(kept.plumage, None);
    }
}
