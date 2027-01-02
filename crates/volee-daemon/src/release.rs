//! `mission.release` (ADR 0050): a worker is done. The daemon says whether it
//! may be, and remembers it; the client ends the session and asks for the
//! worktree to be removed by the rule of closing a mission.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use volee_core::AgentState;
use volee_git::GitCli;
use volee_proto::methods::Empty;
use volee_proto::mission::display_name;
use volee_proto::records::{EndingParams, LaunchRecord, Seat};
use volee_proto::trees::{Looking, Release, ReleaseParams, ReleaseStep};
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::waits::{Unanswered, unanswered};
use volee_store::NewJournalEntry;

use crate::delegation::{self, Caller};
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

/// The sessions shown in live views, by the process of the interface.
#[derive(Debug, Default)]
pub(crate) struct Views(Mutex<BTreeMap<u32, String>>);

impl Views {
    fn note(&self, looking: Looking) {
        let mut views = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match looking.session_id {
            Some(session) => views.insert(looking.pid, session),
            None => views.remove(&looking.pid),
        };
    }

    /// The interfaces that show `session`.
    pub(crate) fn of(&self, session: &str) -> Vec<u32> {
        let views = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let shows = |(_, shown): &(&u32, &String)| shown.as_str() == session;
        views.iter().filter(shows).map(|(pid, _)| *pid).collect()
    }
}

/// `live.looking`.
pub(crate) fn looking(shared: &Shared, params: Looking) -> Empty {
    shared.views.note(params);
    Empty {}
}

/// Whether `caller` may release the worker of `record`: the person, the
/// coordinator of its mission, or the lead above it.
/// With `taken`, it is not delivered: whoever leads the mission answers for it,
/// and a lead further up does not.
pub(crate) fn may(
    snapshot: &Snapshot,
    caller: &Caller,
    record: &LaunchRecord,
    mission: Option<&LaunchRecord>,
    taken: bool,
) -> Result<(), String> {
    let session = match caller {
        Caller::Person => return Ok(()),
        Caller::Agent(session) => session,
        Caller::Unknown(doubt) => {
            return Err(format!("refused: volee cannot tell who asks: {doubt}"));
        }
    };
    let asks = snapshot.agents.iter().find(|a| a.session_id == *session);
    let coordinates = asks.is_some_and(|a| {
        a.place == Place::Mission
            && a.mission.is_some()
            && a.mission == record.mission
            && mission.is_none_or(|m| !m.no_session && m.session_id.as_ref() == Some(session))
    });
    let worker = record.session_id.as_deref().unwrap_or_default();
    let leads = asks.is_some_and(|a| a.place == Place::Lead)
        && delegation::is_under(snapshot, session, worker, record.parent.as_deref());
    if coordinates || (leads && !taken) {
        Ok(())
    } else if leads {
        Err(format!(
            "refused: only the coordinator of its mission or the person says that somebody went on \
             with the work of {}",
            record.name
        ))
    } else {
        Err(format!(
            "refused: only the coordinator of its mission, the lead above it or the person \
             releases {}",
            record.name
        ))
    }
}

/// What the person did not answer to it, in words. It holds the worker back even
/// when its session ended: the answer would start it again.
fn waits(snapshot: &Snapshot, agent: &UiAgent) -> Option<String> {
    let said = match unanswered(snapshot, agent)? {
        Unanswered::Asked(_) => {
            return Some("it asks something that nobody answered yet".to_owned());
        }
        Unanswered::InWords(wait) if wait.declared => "it says that it waits for the person",
        Unanswered::InWords(_) => {
            return Some(
                "it seems to wait for the person, who answers it or sets that aside (`x` in For \
                 you)"
                    .to_owned(),
            );
        }
    };
    Some(said.to_owned())
}

/// What it would like the person's opinion on, in words (ADR 0072). The answer goes
/// to it, and would start it again.
pub(crate) fn asks_an_opinion(snapshot: &Snapshot, agent: &UiAgent) -> Option<String> {
    let mut open = snapshot.opinions.iter();
    let one = open.find(|one| one.session_id.as_ref() == Some(&agent.session_id))?;
    let about = one.about.as_ref();
    let about = about.map_or_else(String::new, |about| format!(" about `{about}`"));
    Some(format!(
        "it asked for an opinion{about} that the person did not give yet. They answer it or set it \
         aside (`x` in Messages), or it takes it back (`volee feedback --over`)"
    ))
}

/// Why the session must not be ended now, from what the interfaces show.
fn busy(snapshot: &Snapshot, agent: &UiAgent) -> Option<String> {
    let state = agent.state.as_ref();
    if let Some(why) = waits(snapshot, agent) {
        Some(why)
    } else if matches!(state, Some(AgentState::NeedsInput { .. })) {
        Some("it asks something that nobody answered yet".to_owned())
    } else if matches!(state, Some(AgentState::Working | AgentState::Launching)) {
        Some("it is working".to_owned())
    } else if agent.runs_a_subagent() {
        Some("a subagent of it is working".to_owned())
    } else {
        None
    }
}

/// Why what it did would be lost, from its folder.
/// With `taken`, somebody went on with its commits, and its branch keeps them.
pub(crate) fn undelivered(git: &GitCli, seat: &Seat, taken: bool) -> Result<(), String> {
    if !seat.folder.is_dir() {
        return Ok(());
    }
    files_left(git, seat)?;
    commits_left(git, seat, taken)
}

fn silent(error: &volee_git::GitError) -> String {
    format!("git did not answer: {error}")
}

/// What is not committed in its worktree: files, new ones included, or a merge or a
/// rebase under way.
pub(crate) fn files_left(git: &GitCli, seat: &Seat) -> Result<(), String> {
    let said = |error: volee_git::GitError| silent(&error);
    if let Some(what) = git.under_way(&seat.folder).map_err(said)? {
        return Err(format!("{what} is under way in its worktree"));
    }
    let files = git.uncommitted(&seat.folder).map_err(said)?;
    if let Some(first) = files.first() {
        let more = match files.len() {
            1 => String::new(),
            many => format!(" and {} more", many - 1),
        };
        return Err(format!("not committed in its worktree: {first}{more}"));
    }
    Ok(())
}

/// The commits of its worktree that the branch of its mission does not have.
pub(crate) fn commits_left(git: &GitCli, seat: &Seat, taken: bool) -> Result<(), String> {
    let said = |error: volee_git::GitError| silent(&error);
    if taken && seat.own {
        return match git.current_branch(&seat.folder).map_err(said)? {
            Some(_) => Ok(()),
            None => Err("it is on no branch: nothing would keep its commits".to_owned()),
        };
    }
    // What is committed on no branch, or on another one, is not delivered.
    if git.delivered(&seat.folder, &seat.branch).map_err(said)? {
        if !seat.own
            && git.current_branch(&seat.folder).map_err(said)?.as_ref() != Some(&seat.branch)
        {
            // The next worker of the mission works there.
            return Err(format!(
                "its worktree is not on {0}: ask it to run `git switch {0}`",
                seat.branch
            ));
        }
        Ok(())
    } else {
        Err(format!(
            "it has commits that are not in {}: ask it to deliver them",
            seat.branch
        ))
    }
}

/// The launch of the worker `who` means. The name of a launch goes first, even once
/// it is in no list, then the one a session has now, when it is the one of a single
/// agent.
fn asked_for<'a>(
    launches: &'a [LaunchRecord],
    snapshot: &Snapshot,
    who: &str,
) -> Result<&'a LaunchRecord, String> {
    let mut renamed = volee_proto::mission::agents_named(&snapshot.agents, who);
    renamed.retain(|a| a.session_name.as_deref() == Some(who));
    let found = crate::trees::launch_of(launches, snapshot, who)
        .filter(|record| record.kind == Place::Worker && record.seat.is_some())
        .or_else(|| called(launches, who));
    match (found, renamed.as_slice()) {
        (Some(record), _) => Some(record),
        (None, [one]) => called(launches, &one.session_id),
        (None, []) => None,
        (None, several) => {
            return Err(format!(
                "refused: {who} is the name of the session of {} agents, {}: use the name of one",
                several.len(),
                volee_proto::mission::each_named(several)
            ));
        }
    }
    .ok_or_else(|| {
        if crate::trees::opened_by_hand(launches, snapshot, who).is_some() {
            return "refused: volee did not launch this session, the person opened it: only the \
                    person ends it. What it delivered is in the mission"
                .to_owned();
        }
        "refused: only a worker of a mission with a branch of its own is released. The others \
         leave when the mission is closed"
            .to_owned()
    })
}

/// `mission.release`.
pub(crate) async fn release(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: ReleaseParams,
) -> Result<Release, DaemonError> {
    // Judged on the states of now until its session is ended. After, only on what
    // git says of its worktree right there: refused for a slow reading, it would
    // stay half released.
    let (caller, snapshot) = match params.step {
        ReleaseStep::Check | ReleaseStep::Ends => {
            let about = crate::agents_view::About::Agent(params.session_id.clone());
            match crate::acts::caller_now(shared, peer, params.by.clone(), &about).await {
                Ok(now) => now,
                Err(why) => {
                    return Ok(Release {
                        message: format!("it is not released, nothing was ended: {why}"),
                        ..Release::default()
                    });
                }
            }
        }
        _ => crate::acts::caller_of(shared, peer, params.by.clone()).await,
    };
    let store = crate::ui::launch_store(shared)?;
    let launches = blocking(move || store.open()).await?;
    let launches = launches.map_err(DaemonError::Unavailable)?;
    let launches = crate::trees::with_links(launches, &snapshot);
    let refused = |message: String| {
        Ok(Release {
            message,
            ..Release::default()
        })
    };
    let record = match asked_for(&launches, &snapshot, &params.session_id) {
        Ok(record) => record.clone(),
        Err(why) => return refused(why),
    };
    let taken_by = match crate::set_aside::taker(params.taken_by.as_deref()) {
        Ok(by) => by,
        Err(why) => return refused(format!("refused: {why}")),
    };
    let taken_by = taken_by.as_deref();
    let mission = record.mission.as_deref();
    let mission = mission.and_then(|name| crate::missions::record_of(&launches, name));
    if let Err(why) = may(&snapshot, &caller, &record, mission, taken_by.is_some()) {
        return refused(why);
    }
    if taken_by == Some(record.name.as_str()) {
        return refused("refused: it cannot have taken its own work over".to_owned());
    }
    let session = record.session_id.clone().unwrap_or(params.session_id);
    let person = caller == Caller::Person;
    let name = record.name.clone();
    let step = params.step;
    // From the last look to the end of its worktree, nobody hands it anything
    // or starts it again: a message written meanwhile waits.
    let hand = shared.services.get().and_then(|s| s.actions.clone());
    let let_go = || hand.as_ref().map(|hand| hand.release(&session, false));
    let kept = match (step, &hand) {
        (ReleaseStep::Ends, Some(hand)) => hand.claim_to_end(&session),
        (ReleaseStep::Done, Some(hand)) => hand.keep(&session),
        _ => Ok(()),
    };
    let not = |why: &str| match step {
        ReleaseStep::Done => format!("its session ended, but {name} is not released: {why}"),
        _ => format!("{name} is not released, nothing was ended: {why}"),
    };
    if let Err(why) = kept {
        return refused(not(&why));
    }
    if matches!(step, ReleaseStep::Kept | ReleaseStep::Tidied) {
        let_go();
        if step == ReleaseStep::Kept {
            tell_reports(shared, &caller, &session, false, &snapshot).await?;
        }
    } else {
        if let Some(why) = holds(
            shared,
            &snapshot,
            &session,
            (&record, taken_by),
            step,
            person,
        )
        .await?
        {
            if step != ReleaseStep::Check {
                let_go();
            }
            return refused(not(&why));
        }
        match step {
            ReleaseStep::Ends => tell_reports(shared, &caller, &session, true, &snapshot).await?,
            ReleaseStep::Done => {
                done(shared, &caller, &snapshot, &session, (&record, taken_by)).await?;
            }
            _ => {}
        }
    }
    let mut record = record;
    // Launched for a mission of its own and linked to this one since: that
    // worktree is of the first mission, and stays.
    if let Some(seat) = &mut record.seat {
        seat.own &= !crate::trees::is_of_a_mission(&launches, &seat.folder);
    }
    Ok(Release {
        ok: true,
        message: String::new(),
        record: Some(record),
    })
}

/// The one worker of that name, or whose session starts so: one that ended a
/// while ago is in no list any more.
fn called<'a>(launches: &'a [LaunchRecord], who: &str) -> Option<&'a LaunchRecord> {
    let placed = |record: &&LaunchRecord| record.kind == Place::Worker && record.seat.is_some();
    let starts = |record: &&LaunchRecord| {
        let session = record.session_id.as_deref();
        !who.is_empty() && session.is_some_and(|session| session.starts_with(who))
    };
    let named: Vec<_> = launches
        .iter()
        .filter(placed)
        .filter(|r| r.name == who)
        .collect();
    let found = if named.is_empty() {
        launches.iter().filter(placed).filter(starts).collect()
    } else {
        named
    };
    match found.as_slice() {
        [one] => Some(one),
        _ => None,
    }
}

/// Why the agent of `record` may still come (ADR 0061): released now, it would
/// run in a place given to another.
async fn under_way(
    shared: &Arc<Shared>,
    snapshot: &Snapshot,
    record: &LaunchRecord,
) -> Result<Option<String>, DaemonError> {
    let store = crate::ui::launch_store(shared)?;
    let preparations = crate::missions::preparations(shared);
    let (snapshot, record) = (snapshot.clone(), record.clone());
    let why = blocking(move || {
        let all = crate::missions::Launches {
            store: &store,
            snapshot: &snapshot,
            preparations: &preparations,
        };
        all.why(&record)
    });
    let why = why.await?.map_err(DaemonError::Unavailable)?;
    Ok(why.map(|why| format!("it {why}")))
}

/// What holds the worker back. Once its session ended, only its work does.
async fn holds(
    shared: &Arc<Shared>,
    snapshot: &Snapshot,
    session: &str,
    (record, taken_by): (&LaunchRecord, Option<&str>),
    step: ReleaseStep,
    person: bool,
) -> Result<Option<String>, DaemonError> {
    if let Some(why) = under_way(shared, snapshot, record).await? {
        return Ok(Some(why));
    }
    let agent = snapshot.agents.iter().find(|a| a.session_id == session);
    // Taken for ended, it would run on with its worktree gone.
    if let Some(why) = agent.and_then(volee_proto::mission::doubt_of) {
        return Ok(Some(why));
    }
    let there = agent.filter(|_| step != ReleaseStep::Done);
    let held = |agent| waits(snapshot, agent).or_else(|| asks_an_opinion(snapshot, agent));
    if let Some(why) = there.and_then(held) {
        return Ok(Some(why));
    }
    let running = there.filter(|agent| agent.alive);
    if let Some(agent) = running {
        if let Some(why) = busy(snapshot, agent) {
            return Ok(Some(why));
        }
        let views = if person {
            Vec::new()
        } else {
            shared.views.of(session)
        };
        let (store, id) = (crate::ui::launch_store(shared)?, session.to_owned());
        let machine = shared.programs;
        let why = blocking(move || {
            if store.has_unread(&id)? {
                return Err("a message to it did not reach it yet".to_owned());
            }
            if views.is_empty() {
                return Ok(());
            }
            let runs = machine()?;
            if runs.iter().any(|program| views.contains(&program.pid)) {
                return Err("somebody looks at it in volee".to_owned());
            }
            Ok(())
        })
        .await?;
        if let Err(why) = why {
            return Ok(Some(why));
        }
    }
    let Some(seat) = record.seat.clone() else {
        return Ok(None);
    };
    let taken = taken_by.is_some();
    // One that ended is listed where it was launched: only a running one says where it is.
    let works_in = running.map(|agent| agent.cwd.clone());
    let (store, id) = (crate::ui::launch_store(shared)?, record.id.clone());
    let why = blocking(move || {
        let git = GitCli::new();
        if let Err(why) = undelivered(&git, &seat, taken) {
            return Ok(Some(why));
        }
        let Some(folder) = works_in else {
            return Ok(None);
        };
        let launches = store.open()?;
        let others = launches.iter().filter(|launch| launch.id != id);
        let others: Vec<&Seat> = others.filter_map(|launch| launch.seat.as_ref()).collect();
        Ok(elsewhere(&git, &seat, &others, &folder))
    });
    why.await?.map_err(DaemonError::Unavailable)
}

/// Whether `folder` is a worktree beside a main checkout, which has its `.git` in it. A
/// submodule is none: git says in the worktree that has it when something changed there.
fn is_worktree(folder: &Path) -> bool {
    let link = std::fs::read_to_string(folder.join(".git")).unwrap_or_default();
    let to = link.trim().strip_prefix("gitdir: ").map(Path::new);
    let of = to.and_then(Path::parent).and_then(Path::file_name);
    of.is_some_and(|name| name == "worktrees")
}

/// Why what it did would be lost, when it works in `folder` and not in its own. The
/// main checkout is the person's, and the place of one of the `others` is that agent's:
/// what is there is not its work, and going to look there keeps nobody.
pub(crate) fn elsewhere(
    git: &GitCli,
    seat: &Seat,
    others: &[&Seat],
    folder: &Path,
) -> Option<String> {
    let there = crate::agents_view::git_root(folder)?;
    let is = |place: &Path| crate::acts::same(&there, place);
    let is_taken = |other: &&Seat| is(&other.folder) || is(&other.mission_folder);
    let is_its_place = is(&seat.folder) || is(&seat.mission_folder);
    if is_its_place || !is_worktree(&there) || others.iter().any(is_taken) {
        return None;
    }
    let seat = Seat {
        folder: there.clone(),
        own: true,
        ..seat.clone()
    };
    let why = undelivered(git, &seat, false).err()?;
    Some(format!("it works in {}: {why}", there.display()))
}

/// Why `folder`, where it works, is not its place: what it did there is in no proof read
/// in its worktree. For who replaces an agent nobody asked to end: [`elsewhere`] lets
/// one that only went to look at the main checkout be released.
pub(crate) fn away(seat: &Seat, folder: &Path) -> Option<String> {
    let there = crate::agents_view::git_root(folder);
    let there = there.as_deref().unwrap_or(folder);
    let is = |place: &Path| crate::acts::same(there, place);
    let is_its_place = is(&seat.folder) || is(&seat.mission_folder);
    (!is_its_place).then(|| format!("it is in {}, not in its worktree", there.display()))
}

/// The session and the name of the agent that asks; `None`: the person.
pub(crate) fn agent_of(snapshot: &Snapshot, caller: &Caller) -> Option<(String, String)> {
    let Caller::Agent(id) = caller else {
        return None;
    };
    let known = snapshot.agents.iter().find(|a| a.session_id == *id);
    Some((id.clone(), known.map_or_else(|| id.clone(), display_name)))
}

/// The reports must not start it again (ADR 0030).
async fn tell_reports(
    shared: &Arc<Shared>,
    caller: &Caller,
    session: &str,
    ends: bool,
    snapshot: &Arc<Snapshot>,
) -> Result<(), DaemonError> {
    let Some(path) = crate::ui::reports_file(shared) else {
        return Ok(());
    };
    let params = EndingParams {
        ends,
        ..EndingParams::ends(session)
    };
    let by = crate::reports::Ender {
        client: None,
        agent: agent_of(snapshot, caller),
    };
    crate::reports::ending(path, params, Arc::clone(snapshot), by)
        .await
        .map_err(|error| DaemonError::Unavailable(format!("cannot note it: {error}")))
}

/// Remembers that the worker is done, and says it in the Journal.
async fn done(
    shared: &Arc<Shared>,
    caller: &Caller,
    snapshot: &Snapshot,
    session: &str,
    (record, taken_by): (&LaunchRecord, Option<&str>),
) -> Result<(), DaemonError> {
    if record.done_at.is_some() {
        return Ok(());
    }
    let store = crate::ui::launch_store(shared)?;
    let now = crate::acts::now_ms();
    let id = record.id.clone();
    let taker = taken_by.map(str::to_owned);
    let judged = record.starts_at;
    let written = blocking(move || {
        let _one = crate::trees::ONE
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let launches = store.open()?;
        if launches.iter().any(|l| l.id == id && l.starts_at != judged) {
            return Err("it is not released: its agent was started meanwhile".to_owned());
        }
        store.rewrite(&id, |record| {
            record.done_at = Some(now);
            record.taken_by = taker.or(record.taken_by.take());
        })
    });
    written.await?.map_err(DaemonError::Unavailable)?;
    crate::ui::launches_changed(shared);
    if *caller == Caller::Person && shared.practice.next.releases_by_itself(session) {
        return Ok(());
    }
    let by = match caller {
        Caller::Agent(id) => snapshot
            .agents
            .iter()
            .find(|a| a.session_id == *id)
            .and_then(|a| a.name.clone())
            .unwrap_or_else(|| id.clone()),
        _ => "you".to_owned(),
    };
    if let Some(actions) = shared.services.get().and_then(|s| s.actions.clone())
        && let Some(seat) = &record.seat
    {
        actions.note(&NewJournalEntry {
            at: now,
            repo: &record.cwd.to_string_lossy(),
            branch: &seat.branch,
            tip: "",
            kind: "release",
            ok: true,
            automatic: *caller != Caller::Person,
            message: &format!(
                "{} released by {by}: {}. Its conversation stays: in {}, claude \
                 --resume {session}",
                record.name,
                match taken_by {
                    Some(taker) =>
                        format!("its work is taken over by {taker}, and its branch stays"),
                    None => format!("its work is in {}", seat.branch),
                },
                seat.folder.display()
            ),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::WaitsForPerson;

    use super::*;

    #[test]
    fn what_works_out_of_its_worktree_is_away() {
        let root = tempfile::tempdir().unwrap();
        let place = |name: &str| {
            let folder = root.path().join(name);
            std::fs::create_dir_all(folder.join(".git")).unwrap();
            std::fs::create_dir_all(folder.join("src")).unwrap();
            folder
        };
        let (shop, cart) = (place("shop"), place("cart"));
        let seat = Seat {
            folder: cart.clone(),
            mission_folder: cart.clone(),
            ..Seat::default()
        };
        assert_eq!(away(&seat, &cart), None);
        assert_eq!(away(&seat, &cart.join("src")), None);
        let why = away(&seat, &shop).unwrap();
        assert!(why.ends_with("shop, not in its worktree"), "{why}");
        assert!(away(&seat, Path::new("/gone")).is_some());
    }

    #[test]
    fn a_worker_that_waits_for_the_person_is_not_released() {
        let of = |alive: bool, waits: Option<bool>| {
            let agent = UiAgent {
                session_id: "api".to_owned(),
                alive,
                state: Some(AgentState::Idle),
                waits_for_person: waits.map(|declared| WaitsForPerson {
                    since: 1,
                    why: "I wait for your go.".to_owned(),
                    declared,
                }),
                ..UiAgent::default()
            };
            waits_of(&agent)
        };
        for alive in [true, false] {
            assert_eq!(of(alive, None), None);
            assert!(of(alive, Some(true)).unwrap().contains("it says"));
            assert!(of(alive, Some(false)).unwrap().contains("it seems"));
        }
        // Its hold ended with its session, and the answer goes as a message.
        let card = serde_json::json!({
            "id": "q", "kind": "question", "session_id": "api", "tool_name": "AskUserQuestion",
            "summary": "Which?", "tool_input": {}, "suggestions": [], "questions": [],
            "created_at": 1, "expires_at": 0
        });
        let late = serde_json::json!({"card": card, "at": 2});
        let snapshot = Snapshot {
            lapsed: vec![serde_json::from_value(late).unwrap()],
            ..Snapshot::default()
        };
        let agent = UiAgent {
            session_id: "api".to_owned(),
            ..UiAgent::default()
        };
        assert!(
            waits(&snapshot, &agent)
                .unwrap()
                .contains("nobody answered")
        );
    }

    /// Its launch names one folder, and its session may work in another one.
    #[test]
    fn what_a_worker_did_is_looked_for_where_it_works() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let run = |folder: &Path, args: &[&str]| {
            let git = std::process::Command::new("git")
                .arg("-C")
                .arg(folder)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(args)
                .output()
                .unwrap();
            assert!(git.status.success(), "{args:?}: {git:?}");
        };
        let repo = root.join("shop");
        std::fs::create_dir(&repo).unwrap();
        run(&repo, &["init", "-q", "-b", "main"]);
        run(&repo, &["commit", "-q", "--allow-empty", "-m", "first"]);
        let (own, other) = (root.join("own"), root.join("other"));
        for (folder, branch) in [(&own, "mission/cart"), (&other, "other")] {
            let folder = folder.to_str().unwrap();
            run(&repo, &["worktree", "add", "-q", "-b", branch, folder]);
        }
        let seat = Seat {
            branch: "mission/cart".to_owned(),
            folder: own.clone(),
            ..Seat::default()
        };
        let git = GitCli::new();
        let at = |folder: &Path| elsewhere(&git, &seat, &[], folder);
        assert_eq!(undelivered(&git, &seat, false), Ok(()));
        std::fs::create_dir(own.join("src")).unwrap();
        // What the person left in the main checkout is theirs.
        std::fs::write(repo.join("draft.rs"), "1\n").unwrap();
        for folder in [&own, &own.join("src"), &other, &repo, &root] {
            assert_eq!(at(folder), None, "{}", folder.display());
        }
        // A submodule has its `.git` elsewhere too, and no branch of a mission.
        let module = own.join("module");
        std::fs::create_dir(&module).unwrap();
        std::fs::write(module.join(".git"), "gitdir: ../../.git/modules/module\n").unwrap();
        assert!(is_worktree(&other) && !is_worktree(&module) && !is_worktree(&repo));
        assert_eq!(at(&module), None);
        std::fs::remove_dir_all(&module).unwrap();
        std::fs::write(other.join("new.rs"), "1\n").unwrap();
        // Nor is the work of another agent, in whose place it went to look.
        let theirs = Seat {
            folder: other.clone(),
            ..seat.clone()
        };
        assert_eq!(elsewhere(&git, &seat, &[&theirs], &other), None);
        let why = at(&other).unwrap();
        assert!(why.contains("other: not committed"), "{why}");
        run(&other, &["add", "."]);
        run(&other, &["commit", "-q", "-m", "new"]);
        let why = at(&other).unwrap();
        assert!(why.contains("not in mission/cart"), "{why}");
        run(&own, &["merge", "-q", "other"]);
        assert_eq!(at(&other), None);
    }

    /// Running or not: the answer would start it again.
    #[test]
    fn an_opinion_that_was_asked_for_holds_its_agent_back() {
        let card = |about: Option<&str>| {
            let card = serde_json::json!({
                "id": 1, "session_id": "api", "asked_by": "api", "text": "Good?", "since": 1,
                "about": about
            });
            serde_json::from_value(card).unwrap()
        };
        let agent = |session: &str| UiAgent {
            session_id: session.to_owned(),
            ..UiAgent::default()
        };
        let mut snapshot = Snapshot {
            opinions: vec![card(None)],
            ..Snapshot::default()
        };
        assert_eq!(asks_an_opinion(&snapshot, &agent("web")), None);
        let why = asks_an_opinion(&snapshot, &agent("api")).unwrap();
        assert!(why.contains("asked for an opinion that"), "{why}");
        snapshot.opinions = vec![card(Some("home"))];
        let why = asks_an_opinion(&snapshot, &agent("api")).unwrap();
        assert!(why.contains("about `home`"), "{why}");
    }

    fn waits_of(agent: &UiAgent) -> Option<String> {
        waits(&Snapshot::default(), agent)
    }

    #[test]
    fn a_worker_is_released_by_its_launch_then_by_the_name_of_its_session() {
        let record = |name: &str| LaunchRecord {
            id: format!("launch-{name}"),
            kind: Place::Worker,
            name: name.to_owned(),
            session_id: Some(format!("session-{name}")),
            seat: Some(Seat::default()),
            ..LaunchRecord::default()
        };
        let launches = ["cart", "till", "docs", "river"].map(record);
        let agent = |name: &str, now: &str| UiAgent {
            session_id: format!("session-{name}"),
            name: Some(name.to_owned()),
            session_name: Some(now.to_owned()),
            launch: Some(format!("launch-{name}")),
            ..UiAgent::default()
        };
        // The agent of "river" ended: it is in no list.
        let snapshot = Snapshot {
            agents: vec![
                agent("cart", "river"),
                agent("till", "both"),
                agent("docs", "both"),
            ],
            ..Snapshot::default()
        };
        let found = |who| asked_for(&launches, &snapshot, who).map(|r| r.name.as_str());
        assert_eq!(found("cart"), Ok("cart"));
        assert_eq!(found("river"), Ok("river"), "a launch goes first");
        assert_eq!(
            asked_for(&launches[..3], &snapshot, "river").unwrap().name,
            "cart"
        );
        let two = found("both").unwrap_err();
        assert!(two.contains("till (session-), docs (session-)"), "{two}");
        assert!(found("nobody").is_err());
    }
}
