//! A heavy worker that no action waits for is released (ADR 0094, point 3).
//!
//! [`judge`] reads the screen and the reports: its action is done, nothing waits for
//! it, and the agent above it was told, read it and rests, for as long as an advice
//! waits for an answer. What it could lose is then read by the same scale as for a
//! next action, and it is released by `volee release`, run as a program of its own,
//! which proves everything again right before.
//!
//! One with nobody above it is only proposed, whatever the setting: nobody but the
//! person knows whether they go on with it.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use volee_core::practice::{HEAVY_SESSION, Part, Subject, Verdict};
use volee_proto::notice::NoticeState;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{MissionCard, Place, Snapshot, UiAgent};
use volee_proto::weight::CacheState;
use volee_proto::work::{Action, Step};
use volee_store::NewJournalEntry;

use super::{LOOK, Service};
use crate::acts::now_ms;
use crate::fresh::next::{Free, Scale, Weighed, answer_by};
use crate::missions::{is_wanted, rests};
use crate::practice::Offer;
use crate::reports::Report;

/// How long a release may run before volee stops waiting for it. It is never cut: it may
/// be between the end of the session and its record.
const MAY_TAKE: Duration = Duration::from_secs(120);

/// How the event of such an advice starts.
const KEY: &str = "spare:";

/// A worker whose action is done and that nothing waits for.
#[derive(Debug)]
struct Spare<'a> {
    agent: &'a UiAgent,
    mission: &'a MissionCard,
    /// The same until it does another action.
    key: String,
    /// Nobody is above it: only the person says so.
    alone: bool,
}

/// Why it is left alone now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotYet {
    /// No worker of an open mission that runs, or its action is not done.
    NotDone,
    /// An action waits for it.
    Awaited,
    /// The agent above it was not told of its result.
    NotTold,
    /// The agent above it may still answer.
    MayAnswer,
    /// The same, and only time is missing: until then.
    Until(i64),
}

/// Whether `action` goes to the agent of `launch`, or may: one that no agent was named
/// for goes to whoever is free.
fn awaits(action: &Action, launch: &str) -> bool {
    let named = action.named.as_deref().is_none_or(|named| named == launch);
    is_wanted(action) && action.agent.is_none() && named
}

/// Judges one worker. `read_since` says when the agent of a session last ended a turn.
fn judge<'a>(
    snapshot: &'a Snapshot,
    agent: &'a UiAgent,
    reports: &[Report],
    ended: impl Fn(&str) -> Option<i64>,
    now: i64,
) -> Result<Spare<'a>, NotYet> {
    let launch = agent.launch.as_deref().ok_or(NotYet::NotDone)?;
    if agent.place != Place::Worker || !agent.alive || !rests(snapshot, agent) {
        return Err(NotYet::NotDone);
    }
    let named = |card: &&MissionCard| Some(&card.name) == agent.mission.as_ref();
    let mission = snapshot.missions.iter().find(named);
    let mission = mission.filter(|card| card.closed_on.is_none());
    let mission = mission.ok_or(NotYet::NotDone)?;
    let its = |action: &&Action| action.agent.as_deref() == Some(launch);
    let mut last: Option<(&Action, i64)> = None;
    for action in mission.actions.iter().filter(its) {
        // What it is stuck on has an advice of its own, and is not done.
        let done = action
            .done_at
            .filter(|_| action.state == Step::Done && !action.stuck);
        let at = done.ok_or(NotYet::NotDone)?;
        if last.is_none_or(|(_, before)| at >= before) {
            last = Some((action, at));
        }
    }
    let (action, done_at) = last.ok_or(NotYet::NotDone)?;
    if mission.actions.iter().any(|action| awaits(action, launch)) {
        return Err(NotYet::Awaited);
    }
    let warm = agent
        .cache
        .filter(|cache| cache.at(now) == CacheState::Warm);
    let cold_at = warm.and_then(|cache| cache.cold_at);
    let told_at = match agent.parent.as_deref() {
        None => done_at,
        Some(parent) => {
            let above = snapshot.agents.iter().find(|a| a.session_id == parent);
            let above = above.ok_or(NotYet::NotTold)?;
            let (told_at, made_at) = told(reports, agent, parent, done_at)?;
            let read = ended(parent).is_some_and(|at| at >= made_at);
            if !read || !rests(snapshot, above) {
                return Err(NotYet::MayAnswer);
            }
            told_at
        }
    };
    let due = answer_by(told_at, cold_at);
    if now < due {
        return Err(NotYet::Until(due));
    }
    Ok(Spare {
        agent,
        mission,
        key: format!("{KEY}{}/{}:{done_at}", mission.name, action.id),
        alone: agent.parent.is_none(),
    })
}

/// When `parent` was last told of what `child` did, and when that report was made, once
/// nothing about it waits any more.
fn told(
    reports: &[Report],
    child: &UiAgent,
    parent: &str,
    done_at: i64,
) -> Result<(i64, i64), NotYet> {
    let of = |r: &&Report| r.child == child.session_id && r.parent == parent;
    if (reports.iter().filter(of)).any(|r| r.state == NoticeState::Waiting) {
        return Err(NotYet::NotTold);
    }
    let since = reports
        .iter()
        .filter(of)
        .filter(|r| r.created_at >= done_at);
    let reached = since.filter(|r| r.state == NoticeState::Delivered);
    let told = reached.filter_map(|r| Some((r.delivered_at?, r.created_at)));
    told.max().ok_or(NotYet::NotTold)
}

/// What becomes of one that holds nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Release,
    Offer,
}

fn way(alone: bool, does: bool) -> Way {
    if does && !alone {
        Way::Release
    } else {
        Way::Offer
    }
}

/// Runs `volee release` on `session`, as the person's own command would: its lines.
fn run(program: &Path, session: &str) -> Result<Vec<String>, String> {
    let child = Command::new(program)
        .args(["release", session])
        // The daemon may have been started from the session of an agent: this is asked
        // by nobody but the setting, or the person who said yes.
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("volee could not run its own release: {error}"))?;
    match super::close::follow(child, MAY_TAKE, false, session) {
        super::close::Ran::Said(said) => said.map_err(|why| why.join(" ")),
        super::close::Ran::StillRuns(child) => {
            super::close::left_to_end(child);
            Err(format!(
                "its release did not end in {} s and was not cut: it goes on",
                MAY_TAKE.as_secs()
            ))
        }
    }
}

/// The lines of a release in one, for the Journal: what was ended, and the command that
/// takes the conversation up again.
fn released(name: &str, free: &Free, lines: &[String]) -> String {
    format!(
        "{name} released by volee: its action is done, no other waits for it, and it holds \
         nothing ({}). To stop this: the settings (,), good practice. {}",
        free.heavy,
        lines.join(" ")
    )
}

fn offer(spare: &Spare<'_>, free: &Free, program: &Path) -> Offer {
    let (program, session) = (program.to_path_buf(), free.session.clone());
    let name = &free.name;
    Offer {
        practice: HEAVY_SESSION,
        part: if spare.alone { Part::Advice } else { Part::Act },
        subject: Subject::Agent(free.session.clone()),
        about: name.clone(),
        event: spare.key.clone(),
        agent: Some(free.session.clone()),
        always: free.stands.always(),
        project: free.stands.project.clone(),
        mission: Some(spare.mission.name.clone()),
        projects: free.stands.unsure(),
        seen: format!("{name} is heavy, its action is done, and no other waits for it"),
        why: format!(
            "{}. Your next words to it would send all of it again. Nothing of it would be lost: \
             all is delivered, nothing runs or waits, and its conversation can be resumed",
            free.heavy
        ),
        cost: free.tokens,
        yes: Some((
            format!("releases {name}"),
            Arc::new(move || run(&program, &session).map(|lines| lines.join(" "))),
        )),
    }
}

/// What was last looked at of one worker.
#[derive(Clone, Debug)]
pub(super) struct Looked {
    key: String,
    at: i64,
    /// Its advice stands.
    offered: bool,
    /// The refusal the Journal has.
    told: Option<String>,
}

pub(super) type Spares = HashMap<String, Looked>;

impl Service {
    /// The heavy workers that no action waits for.
    pub(super) fn spare_workers(&self, snapshot: &Snapshot) {
        let (Some(program), Ok(store)) = (
            self.program.as_deref(),
            crate::ui::launch_store(&self.shared),
        ) else {
            return;
        };
        let (now, scale) = (now_ms(), Scale::new(&self.shared));
        let heavy = |agent: &&UiAgent| scale.is_heavy(agent, now);
        let heavy: Vec<&UiAgent> = snapshot.agents.iter().filter(heavy).collect();
        let mut all = self.spares.lock().unwrap_or_else(PoisonError::into_inner);
        if heavy.is_empty() && all.is_empty() {
            *self.due.lock().unwrap_or_else(PoisonError::into_inner) = None;
            return;
        }
        let path = crate::ui::reports_file(&self.shared);
        let reports = path.map(|path| crate::reports::read(&path).reports);
        let reports = reports.unwrap_or_default();
        let ended = |session: &str| Some(store.digest(session).ended.as_ref()?.at);
        let mut still = HashSet::new();
        let mut due: Option<i64> = None;
        for agent in heavy {
            let spare = match judge(snapshot, agent, &reports, ended, now) {
                Ok(spare) => spare,
                Err(why) => {
                    if let NotYet::Until(at) = why {
                        due = Some(due.map_or(at, |before| before.min(at)));
                    }
                    tracing::trace!(agent = %agent.session_id, ?why, "a heavy worker stays");
                    continue;
                }
            };
            let session = agent.session_id.clone();
            let before = all.get(&session).filter(|looked| looked.key == spare.key);
            let pause = i64::try_from(LOOK.as_millis()).unwrap_or(i64::MAX);
            if let Some(looked) = before.filter(|looked| now - looked.at < pause) {
                if looked.offered {
                    still.insert(spare.key.clone());
                }
                continue;
            }
            let mut looked = before.cloned().unwrap_or_else(|| Looked {
                key: spare.key.clone(),
                at: now,
                offered: false,
                told: None,
            });
            (looked.at, looked.offered) = (now, false);
            if let Some((launch, free)) = weighed(&scale, snapshot, &store, &spare) {
                match way(spare.alone, free.does) {
                    Way::Offer => {
                        looked.offered = true;
                        still.insert(spare.key.clone());
                        self.shared.practice.offer(offer(&spare, &free, program));
                    }
                    Way::Release => self.release_spare(program, &launch, &free, &mut looked),
                }
            }
            all.insert(session, looked);
        }
        *self.due.lock().unwrap_or_else(PoisonError::into_inner) = due;
        all.retain(|session, _| snapshot.agents.iter().any(|a| a.session_id == *session));
        // One that works again, or that holds something now, takes its advice along.
        (self.shared.practice).withdraw_unless(HEAVY_SESSION, |_, event| {
            !event.starts_with(KEY) || still.contains(event)
        });
    }

    fn release_spare(
        &self,
        program: &Path,
        launch: &LaunchRecord,
        free: &Free,
        looked: &mut Looked,
    ) {
        // The Journal has one line for it, which says who did it.
        let done = {
            let _by_itself = self.shared.practice.next.by_itself(&free.session);
            run(program, &free.session)
        };
        let (ok, message) = match done {
            Ok(lines) => (true, released(&free.name, free, &lines)),
            Err(why) if looked.told.as_ref() == Some(&why) => return,
            Err(why) => {
                looked.told = Some(why.clone());
                (
                    false,
                    format!("{} is heavy and was not released: {why}", free.name),
                )
            }
        };
        self.actions.note(&NewJournalEntry {
            at: now_ms(),
            repo: &launch.cwd.to_string_lossy(),
            branch: launch.seat.as_ref().map_or("", |seat| &seat.branch),
            tip: "",
            kind: "release",
            ok,
            automatic: true,
            message: &message,
        });
    }
}

/// Its launch and its weight, when it holds nothing and the setting asks.
fn weighed(
    scale: &Scale,
    snapshot: &Snapshot,
    store: &crate::ui::LaunchStore,
    spare: &Spare<'_>,
) -> Option<(LaunchRecord, Box<Free>)> {
    if scale.says(spare.agent) == Verdict::Nothing {
        return None;
    }
    let launches = crate::trees::with_links(store.open().ok()?, snapshot);
    let mission = crate::missions::record_of(&launches, &spare.mission.name)?;
    let its = |launch: &&LaunchRecord| Some(&launch.id) == spare.agent.launch.as_ref();
    let launch = launches.iter().find(its)?;
    match scale.weigh(snapshot, store, &launches, mission, launch) {
        Weighed::Free(free) => Some((launch.clone(), free)),
        Weighed::Goes | Weighed::Holds { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use volee_core::AgentState;
    use volee_proto::tune::Temporary;
    use volee_proto::weight::Cache;
    use volee_proto::work::Origin;

    use super::*;
    use crate::practice::stands::Stands;

    const MINUTE: i64 = 60_000;
    /// When the action was done; its report was made and arrived a minute later each.
    const DONE: i64 = 100 * MINUTE;
    const TOLD: i64 = DONE + 2 * MINUTE;
    const LATER: i64 = TOLD + 5 * MINUTE;

    struct Scene {
        snapshot: Snapshot,
        reports: Vec<Report>,
        ended: Option<i64>,
        now: i64,
    }

    fn report(state: NoticeState) -> Report {
        serde_json::from_value(serde_json::json!({
            "id": "r1", "key": "e:cart", "parent": "boss", "child": "cart",
            "what": "ended", "summary": "", "text": "", "created_at": DONE + MINUTE,
            "state": state, "delivered_at": TOLD,
        }))
        .unwrap()
    }

    fn agent(name: &str, place: Place) -> UiAgent {
        UiAgent {
            session_id: name.to_owned(),
            name: Some(name.to_owned()),
            launch: Some(name.to_owned()),
            state: Some(AgentState::Idle),
            alive: true,
            place,
            ..UiAgent::default()
        }
    }

    fn done() -> Action {
        Action {
            id: 1,
            state: Step::Done,
            agent: Some("cart".to_owned()),
            done_at: Some(DONE),
            ..Action::default()
        }
    }

    /// A worker that did its action, and its lead, who read it and rests.
    fn scene() -> Scene {
        let worker = UiAgent {
            parent: Some("boss".to_owned()),
            mission: Some("shop".to_owned()),
            ..agent("cart", Place::Worker)
        };
        let mission = MissionCard {
            name: "shop".to_owned(),
            actions: vec![done()],
            ..MissionCard::default()
        };
        Scene {
            snapshot: Snapshot {
                agents: vec![worker, agent("boss", Place::Lead)],
                missions: vec![mission],
                ..Snapshot::default()
            },
            reports: vec![report(NoticeState::Delivered)],
            ended: Some(TOLD + MINUTE),
            now: LATER,
        }
    }

    /// Whether the worker of the scene is alone, or why it stays.
    fn judged(change: impl FnOnce(&mut Scene)) -> Result<bool, NotYet> {
        let mut scene = scene();
        change(&mut scene);
        let ended = |session: &str| scene.ended.filter(|_| session == "boss");
        let worker = &scene.snapshot.agents[0];
        judge(&scene.snapshot, worker, &scene.reports, ended, scene.now).map(|spare| spare.alone)
    }

    fn next(named: Option<&str>) -> Action {
        Action {
            id: 2,
            origin: Origin::Asked,
            named: named.map(str::to_owned),
            ..Action::default()
        }
    }

    #[test]
    fn one_whose_action_is_done_and_told_is_spare() {
        assert_eq!(judged(|_| {}), Ok(false));
    }

    #[test]
    fn one_that_works_or_is_stuck_or_has_no_action_is_not() {
        let not = |change: fn(&mut Scene)| assert_eq!(judged(change), Err(NotYet::NotDone));
        not(|s| s.snapshot.agents[0].state = Some(AgentState::Working));
        not(|s| s.snapshot.agents[0].alive = false);
        not(|s| s.snapshot.agents[0].place = Place::Mission);
        not(|s| s.snapshot.missions[0].actions[0].stuck = true);
        not(|s| s.snapshot.missions[0].actions[0].state = Step::Doing);
        not(|s| s.snapshot.missions[0].actions.clear());
        not(|s| s.snapshot.missions[0].closed_on = Some("2027-01-02".to_owned()));
    }

    /// What was only proposed waits for nobody: once chosen, a fresh agent does it.
    #[test]
    fn one_that_an_action_waits_for_is_not() {
        let with = |action: Action| judged(|s| s.snapshot.missions[0].actions.push(action));
        assert_eq!(with(next(None)), Err(NotYet::Awaited));
        assert_eq!(with(next(Some("cart"))), Err(NotYet::Awaited));
        assert_eq!(with(next(Some("other"))), Ok(false));
        let proposed = Action {
            origin: Origin::Proposed,
            ..next(None)
        };
        assert_eq!(with(proposed), Ok(false));
    }

    #[test]
    fn nobody_is_released_before_the_agent_above_was_told() {
        let not = |change: fn(&mut Scene)| assert_eq!(judged(change), Err(NotYet::NotTold));
        not(|s| s.reports.clear());
        not(|s| s.reports[0].state = NoticeState::Waiting);
        not(|s| s.reports[0].state = NoticeState::NotDelivered);
        // It is about the action before.
        not(|s| s.reports[0].created_at = DONE - MINUTE);
        // Another one of it is held.
        not(|s| s.reports.push(report(NoticeState::Waiting)));
        // volee does not see who is above.
        not(|s| s.snapshot.agents.truncate(1));
    }

    #[test]
    fn nobody_is_released_while_the_agent_above_may_answer() {
        let not = |change: fn(&mut Scene)| assert_eq!(judged(change), Err(NotYet::MayAnswer));
        not(|s| s.snapshot.agents[1].state = Some(AgentState::Working));
        // The turn in which it reads it did not end.
        not(|s| s.ended = Some(DONE));
        not(|s| s.ended = None);
    }

    #[test]
    fn only_time_is_missing_until_the_delay_is_over() {
        assert_eq!(judged(|s| s.now = LATER - 1), Err(NotYet::Until(LATER)));
    }

    fn cache(cold_at: i64) -> Cache {
        Cache {
            state: CacheState::Warm,
            lifetime_secs: Some(300),
            last_answer_at: Some(cold_at - 5 * MINUTE),
            cold_at: Some(cold_at),
            ..Cache::default()
        }
    }

    #[test]
    fn a_warm_one_goes_before_its_cache_ends_and_a_cold_one_after_the_delay() {
        let at = |now: i64, cold_at: i64| {
            judged(|s| {
                s.now = now;
                s.snapshot.agents[0].cache = Some(cache(cold_at));
            })
        };
        assert_eq!(at(TOLD + 2 * MINUTE, TOLD + 3 * MINUTE), Ok(false));
        assert_eq!(
            at(TOLD + MINUTE, TOLD + 3 * MINUTE),
            Err(NotYet::Until(TOLD + 2 * MINUTE))
        );
        assert_eq!(at(TOLD + 2 * MINUTE, TOLD), Err(NotYet::Until(LATER)));
    }

    #[test]
    fn one_with_nobody_above_is_only_ever_proposed() {
        assert_eq!(judged(|s| s.snapshot.agents[0].parent = None), Ok(true));
        assert_eq!(way(true, true), Way::Offer);
        assert_eq!(way(true, false), Way::Offer);
        assert_eq!(way(false, false), Way::Offer);
        assert_eq!(way(false, true), Way::Release);
    }

    #[test]
    fn the_journal_says_who_did_it_and_how_to_take_it_up_again() {
        let free = Free {
            session: "cart".to_owned(),
            name: "cart".to_owned(),
            heavy: "310k tokens".to_owned(),
            tokens: 310_000,
            does: true,
            cold_at: None,
            temporary: Temporary::default(),
            stands: Stands::of(Some("shop"), Some("shop")),
        };
        let lines = [
            "Released cart.",
            "To take it up again: claude --resume cart",
        ];
        let said = released("cart", &free, &lines.map(str::to_owned));
        assert!(
            said.starts_with("cart released by volee: its action is done"),
            "{said}"
        );
        // Last, to be copied as it is.
        assert!(said.ends_with("claude --resume cart"), "{said}");
    }
}
