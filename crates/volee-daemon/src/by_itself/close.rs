//! A finished mission is closed (ADR 0079, 5.14).
//!
//! Two looks. [`finished::judge`] reads the screen: every action done, nobody
//! at work, nothing that waits, quiet for `close_after`. Then the close of the
//! person is asked what it would do, `volee mission close <name> --finished
//! --dry-run`, run as a program of its own: the same plan, the same proofs
//! (ADRs 0006 and 0035), read again right before, and a refusal as soon as
//! anything would stay, be left or need a consent. Nothing is ever removed by
//! consent here, a build least of all (ADR 0053).
//!
//! "Propose": an advice whose yes runs that close; when it would be refused,
//! the advice says why and offers nothing to do. "volee looks after it": the
//! close is run, and the Journal says what was stopped and removed; a refusal
//! is written once, and nothing changes.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use volee_core::practice::{CLOSE_FINISHED, Part, Place, Subject, Verdict, find};
use volee_proto::ui::Snapshot;
use volee_store::{NewJournalEntry, Store, StoreError};

use super::Service;
use crate::acts::now_ms;
use crate::missions::finished::{self, Finished};
use crate::practice::Offer;

/// Whether volee, when it closes a mission by itself, may stop the agents of it
/// that rest: the person said yes (ADR 0020 as amended, ADR 0079, 5.14). Which
/// agents is the close's own judgment (`--finished`): of that mission and of no
/// other, never a lead, at rest with nothing running, asked or unread. Off, such
/// a mission stays open and the Journal says why.
pub(crate) const STOPS_AT_REST_BY_ITSELF: bool = true;

/// How long a close may run before volee gives it up: it reads git and the
/// forge, and stops programs that take a moment to leave.
const CLOSE_MAY_TAKE: Duration = Duration::from_secs(300);

/// Whether a close that is late is stopped: one that only says what it would do.
/// One that changes things may be between the stop of an agent and the record
/// of the mission, and is left to end.
pub(super) fn cuts(dry_run: bool) -> bool {
    dry_run
}

/// Where the refusals the Journal has are kept, by mission.
const TOLD: &str = "by_itself.close.told";

fn told(store: &Store) -> BTreeMap<String, BTreeSet<String>> {
    let text = store.meta(TOLD).unwrap_or_else(|error| {
        tracing::warn!(%error, "cannot read what was said of the finished missions");
        None
    });
    text.and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The refusals the Journal has for `mission`, kept over a restart of volee.
pub(super) fn remembered(store: &Store, mission: &str) -> HashSet<String> {
    let mut all = told(store);
    all.remove(mission)
        .unwrap_or_default()
        .into_iter()
        .collect()
}

/// Keeps the refusals the Journal has for `mission`, and forgets those of the
/// missions that are no longer `open`.
pub(super) fn remember(
    store: &Store,
    open: &HashSet<&str>,
    mission: &str,
    told: &HashSet<String>,
) -> Result<(), StoreError> {
    let mut all = self::told(store);
    all.retain(|name, _| open.contains(name.as_str()));
    all.insert(mission.to_owned(), told.iter().cloned().collect());
    let text = serde_json::to_string(&all).unwrap_or_default();
    store.set_meta(TOLD, &text)
}

/// How many times in a row volee asks the close about a mission that did not
/// move, every `close_after`, before it asks more rarely.
const LOOKS_AT_FIRST: u32 = 12;

/// How rarely after that, in `close_after`: 6 h with the 10 min it is by default.
const THEN_EVERY: i64 = 36;

/// What was last asked about a mission.
#[derive(Clone, Debug, Default)]
pub(super) struct Looked {
    key: String,
    at: i64,
    /// How many times it was asked with this key.
    tries: u32,
    /// The refusals the Journal already has.
    pub(super) told: HashSet<String>,
    offered: bool,
    /// A close of it that was late and goes on, while it does.
    runs: Option<Arc<AtomicBool>>,
}

impl Looked {
    fn is_running(&self) -> bool {
        (self.runs.as_ref()).is_some_and(|runs| runs.load(Ordering::Relaxed))
    }

    /// How long after the last look it is asked again: git and the forge may
    /// have changed, and a mission that never does is not asked for ever at
    /// that pace.
    fn pause(&self, after: i64) -> i64 {
        if self.tries < LOOKS_AT_FIRST {
            after
        } else {
            after.saturating_mul(THEN_EVERY)
        }
    }
}

/// What a look at a finished mission came to.
pub(super) enum Came {
    /// Nothing to do or to say now.
    Nothing,
    /// It was closed: the line of the Journal.
    Closed(String),
    /// It stays open, and the Journal does not have this line yet.
    Kept(String),
    /// Its close began and failed: the line of the Journal.
    Failed(String),
    /// Its close is late and goes on.
    StillRuns(Child),
    /// What the advice is made of.
    Offer(Said),
}

/// One look at `mission`, which is finished, under a stance that is not
/// "never". `close` runs the close: whether it stops who rests, and whether it
/// only says what it would do.
pub(super) fn settle(
    looked: &mut Looked,
    mission: &Finished,
    by_itself: bool,
    (now, after): (i64, i64),
    close: &mut dyn FnMut(bool, bool) -> Ran,
) -> Came {
    if looked.is_running() {
        return Came::Nothing;
    }
    let key = format!("{}/{by_itself}", mission.key());
    if looked.key == key {
        if now - looked.at < looked.pause(after) {
            return Came::Nothing;
        }
        looked.tries = looked.tries.saturating_add(1);
    } else {
        // What the Journal already has is not written again.
        (looked.offered, looked.tries) = (false, 0);
    }
    (looked.key, looked.at) = (key, now);
    // The yes of an advice is the person's: it stops who rests, as their close does.
    let stops = !by_itself || STOPS_AT_REST_BY_ITSELF;
    let would = match mission.held_by_itself().filter(|_| by_itself) {
        Some(why) => Err(vec![why]),
        None => match close(stops, true) {
            Ran::Said(said) => said,
            // A run that changes nothing is cut when it is late.
            Ran::StillRuns(_) => Err(vec!["the close did not answer".to_owned()]),
        },
    };
    match (by_itself, would) {
        (true, Ok(_)) => match close(stops, false) {
            Ran::Said(Ok(report)) => Came::Closed(closed(mission, after, &report)),
            Ran::Said(Err(why)) => Came::Failed(kept(mission, &why)),
            Ran::StillRuns(child) => Came::StillRuns(child),
        },
        (true, Err(why)) => {
            let said = kept(mission, &why);
            if looked.told.insert(said.clone()) {
                Came::Kept(said)
            } else {
                Came::Nothing
            }
        }
        (false, would) => {
            looked.offered = true;
            Came::Offer(would)
        }
    }
}

/// What the close said: its report, line by line, or why it refused.
type Said = Result<Vec<String>, Vec<String>>;

/// What a run of the close printed, as a report or as a refusal.
pub(super) fn read(ok: bool, stdout: &str, stderr: &str) -> Said {
    let lines = |text: &str| -> Vec<String> {
        text.lines()
            .map(|line| line.trim().trim_start_matches("Error: ").to_owned())
            .filter(|line| !line.is_empty() && !line.starts_with("Looking at what "))
            .collect()
    };
    if ok {
        return Ok(lines(stdout));
    }
    // Its reasons, one per line; without them, whatever it said.
    let said = lines(stderr);
    let reasons: Vec<String> = (said.iter())
        .filter_map(|line| line.strip_prefix("- ").map(str::to_owned))
        .collect();
    let why = if reasons.is_empty() { said } else { reasons };
    Err(if why.is_empty() {
        vec!["the close ended without saying why".to_owned()]
    } else {
        why
    })
}

/// What became of a run of the close.
pub(super) enum Ran {
    /// It ended, and said this.
    Said(Said),
    /// It did not end in time and was left to end: it is never cut once it
    /// may have begun to stop agents.
    StillRuns(Child),
}

/// Runs the close of `mission` as the person's own command would.
fn run(program: &Path, mission: &Finished, stops: bool, dry_run: bool) -> Ran {
    let name = mission.name.as_str();
    let child = Command::new(program)
        .args(finished::words(name, stops, dry_run, mission.since))
        // The daemon may have been started from the session of an agent: this
        // close is nobody's but the setting's.
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    match child {
        Ok(child) => follow(child, CLOSE_MAY_TAKE, cuts(dry_run), name),
        Err(error) => Ran::Said(Err(vec![format!(
            "volee could not run its own close: {error}"
        )])),
    }
}

/// Waits for `child` for `may_take`. Late, it is stopped when `cut`, which is
/// for a run that changes nothing, and else left to end.
pub(super) fn follow(mut child: Child, may_take: Duration, cut: bool, mission: &str) -> Ran {
    // Its report is a few lines: the pipes hold them while it runs.
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < may_take => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok(None) if cut => {
                // volee's own program, and only it.
                let _ = child.kill();
                let _ = child.wait();
                return Ran::Said(Err(vec![format!(
                    "the close did not end in {} s and was given up: look at what it left with \
                     `volee mission close {mission} --dry-run`",
                    may_take.as_secs()
                )]));
            }
            Ok(None) => return Ran::StillRuns(child),
            Err(error) => {
                return Ran::Said(Err(vec![format!(
                    "the close could not be followed: {error}"
                )]));
            }
        }
    }
    Ran::Said(match child.wait_with_output() {
        Ok(done) => read(
            done.status.success(),
            &String::from_utf8_lossy(&done.stdout),
            &String::from_utf8_lossy(&done.stderr),
        ),
        Err(error) => Err(vec![format!("the close could not be read: {error}")]),
    })
}

/// What the Journal says of a close that is not over in time.
pub(super) fn still_runs(mission: &Finished) -> String {
    format!(
        "The close of {} did not end in {} s. It was not cut, so that nothing is left half \
         done: it goes on, and volee does not ask again while it runs. See what it left with \
         `volee mission close {} --dry-run`",
        mission.called,
        CLOSE_MAY_TAKE.as_secs(),
        mission.name,
    )
}

/// What the Journal says of a mission volee closed by itself.
pub(super) fn closed(mission: &Finished, quiet_ms: i64, report: &[String]) -> String {
    // Who rested in it, by name and session: the folder may be gone, the
    // conversation is not.
    let rested: Vec<String> = (mission.rested.iter())
        .map(|agent| {
            let folder = agent.folder.display();
            format!(
                "{} (`claude --resume {}` in {folder})",
                agent.name, agent.session
            )
        })
        .collect();
    let stopped = if rested.is_empty() {
        String::new()
    } else {
        format!(
            " The agents of it that rested were stopped, and each keeps its conversation: {}. \
             Claude Code finds a conversation from the folder it was held in: when that folder \
             went with the mission, make it again first.",
            rested.join(", ")
        )
    };
    format!(
        "Closed {} by itself: every action was done and nothing moved in it for {}. {} It is \
         in History (H) with what it was for and what came of each action, and nothing that is \
         not proven in its base was removed.{stopped} To stop this: the settings (,), good \
         practice, close a finished mission",
        mission.called,
        crate::waits::old::lasted(quiet_ms),
        report.join(" "),
    )
}

/// What the Journal says of a finished mission that stays open.
pub(super) fn kept(mission: &Finished, why: &[String]) -> String {
    format!(
        "{} is finished and stays open, nothing changed: {}. Close it yourself when you want \
         (space a c), which asks you what to keep",
        mission.called,
        why.join("; "),
    )
}

impl Service {
    fn note_close(&self, mission: &Finished, ok: bool, message: &str) {
        self.actions.note(&NewJournalEntry {
            at: now_ms(),
            repo: mission.filed(),
            branch: &mission.called,
            tip: "",
            kind: "close",
            ok,
            automatic: true,
            message,
        });
    }

    /// The finished missions (ADR 0079, 5.14).
    pub(super) fn finished_missions(&self, snapshot: &Snapshot) {
        let (Some(practice), Some(program)) = (find(CLOSE_FINISHED), self.program.as_deref())
        else {
            return;
        };
        let practices = &self.shared.practice;
        let now = now_ms();
        let mut seen = HashSet::new();
        for card in snapshot.missions.iter().filter(|m| m.closed_on.is_none()) {
            let after = self.values.close_after_ms;
            let (mission, gone) = match finished::judge(card, snapshot, now, after) {
                Ok(mission) => (mission, None),
                // Finished but for a coordinator that is gone: nothing is run,
                // and the person is told as of any close that was refused.
                Err(why @ finished::NotYet::Gone(_)) => {
                    let says = format!("{} is not closed: {}.", card.name, why.says());
                    let finished::NotYet::Gone(mission) = why else {
                        continue;
                    };
                    (*mission, Some(says))
                }
                Err(why) => {
                    tracing::trace!(mission = %card.name, why = %why.says(), "not finished");
                    continue;
                }
            };
            let place = Place {
                project: mission.project(),
                mission: Some(&mission.name),
            };
            let subject = Subject::Mission(mission.name.clone());
            let verdict = (practices.stance(practice, Part::Act, &place, Some(&subject))).verdict;
            if verdict == Verdict::Nothing {
                continue;
            }
            seen.insert(mission.name.clone());
            let by_itself = verdict == Verdict::Do;
            let mut looked = self.looked(&mission.name);
            let mut close = |stops, dry_run| match &gone {
                Some(says) => Ran::Said(Err(vec![says.clone()])),
                None => run(program, &mission, stops, dry_run),
            };
            match settle(&mut looked, &mission, by_itself, (now, after), &mut close) {
                Came::Nothing => {}
                Came::Closed(said) => self.note_close(&mission, true, &said),
                Came::Kept(said) => {
                    // Not closed: it is not said as something that was done.
                    self.note_close(&mission, false, &said);
                    self.remember(snapshot, &mission.name, &looked.told);
                }
                Came::Failed(said) => self.note_close(&mission, false, &said),
                Came::StillRuns(child) => {
                    self.note_close(&mission, false, &still_runs(&mission));
                    looked.runs = Some(left_to_end(child));
                }
                Came::Offer(would) => {
                    practices.offer(offer_close(&mission, program, (&looked.key, after), would));
                }
            }
            self.keep_looked(&mission.name, looked);
        }
        // A mission that moved again, or that somebody closed, takes its advice along.
        let mut all = self.closes.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|name, looked| {
            if seen.contains(name) || looked.is_running() {
                return true;
            }
            if looked.offered {
                practices.withdraw(CLOSE_FINISHED, &Subject::Mission(name.clone()));
            }
            false
        });
    }

    fn looked(&self, mission: &str) -> Looked {
        let all = self.closes.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(looked) = all.get(mission) {
            return looked.clone();
        }
        // The first look since volee started: what the Journal already has.
        let store = crate::ui::launch_store(&self.shared).map_err(|error| error.to_string());
        let told = store.and_then(|store| store.with(|store| Ok(remembered(store, mission))));
        Looked {
            told: told.unwrap_or_default(),
            ..Looked::default()
        }
    }

    fn remember(&self, snapshot: &Snapshot, mission: &str, told: &HashSet<String>) {
        let open: HashSet<&str> = (snapshot.missions.iter())
            .filter(|mission| mission.closed_on.is_none())
            .map(|mission| mission.name.as_str())
            .collect();
        let kept = crate::ui::launch_store(&self.shared)
            .map_err(|error| error.to_string())
            .and_then(|store| store.with(|store| remember(store, &open, mission, told)));
        if let Err(error) = kept {
            tracing::warn!(%error, "what was said of a finished mission is not kept");
        }
    }

    fn keep_looked(&self, mission: &str, looked: Looked) {
        let mut all = self.closes.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert(mission.to_owned(), looked);
    }
}

/// Why a finished mission may be closed, and what the person has to judge
/// first: they are the one who does.
pub(super) fn ready(mission: &Finished) -> String {
    let mut said =
        vec!["nothing moved in it since, and all it holds is proven in its base".to_owned()];
    said.extend(mission.forgot.iter().map(|name| {
        format!(
            "{name} seemed to wait for you, and volee set that aside by itself: nobody looked \
             at it (`volee waits --back {name}` shows it again)"
        )
    }));
    if mission.proposed > 0 {
        let steps = mission.proposed;
        said.push(format!("{steps} step(s) proposed in it were not started"));
    }
    said.join(". ")
}

/// What the person can do once their yes to the close of `mission` was refused, whatever
/// the reason: a close that is refused changed nothing, volee looks at the mission again
/// as before, and their own close asks them what to keep. `after` is how long a mission
/// stays quiet before volee proposes to close it.
pub(super) fn refused(mission: &Finished, after: i64) -> String {
    format!(
        "Nothing was stopped and nothing was removed: volee proposes to close it again once \
         the mission has been quiet for {} and nothing holds it, and you can close it \
         yourself now (space a c, or `volee mission close {}`)",
        crate::waits::old::lasted(after),
        mission.name,
    )
}

/// The advice of a finished mission: its yes closes it, or it says why it stays. `after`:
/// see [`refused`].
fn offer_close(
    mission: &Finished,
    program: &Path,
    (key, after): (&str, i64),
    would: Said,
) -> Offer {
    let (judged, program) = (mission.clone(), program.to_path_buf());
    let (seen, why, event, yes) = match would {
        Ok(report) => (
            format!("{} is finished: every action is done", mission.called),
            ready(mission),
            format!("{key}/ready"),
            Some((
                format!("closes it now. {}", report.join(" ")),
                Arc::new(move || {
                    // Read again by the close itself, right before it acts.
                    match run(&program, &judged, true, false) {
                        Ran::Said(report) => report
                            .map(|lines| lines.join(" "))
                            // Told to whoever just answered yes: what comes next.
                            .map_err(|why| format!("{}. {}", why.join(" "), refused(&judged, after))),
                        Ran::StillRuns(child) => {
                            left_to_end(child);
                            Err("the close is not over yet: it goes on, and was not cut".to_owned())
                        }
                    }
                }) as crate::practice::Act,
            )),
        ),
        Err(why) => (
            format!("{} is finished and stays open", mission.called),
            why.join(" "),
            format!("{key}/held"),
            None,
        ),
    };
    Offer {
        practice: CLOSE_FINISHED,
        part: Part::Act,
        subject: Subject::Mission(mission.name.clone()),
        about: mission.called.clone(),
        event,
        // Its agents rest, or it would not be finished.
        agent: None,
        // With one project that is sure, the advice asks there; else as for a
        // project volee does not know, which proposes at most.
        project: Some(mission.filed().to_owned()).filter(|name| !name.is_empty() && mission.sure),
        mission: Some(mission.name.clone()),
        // The setting is asked for the advice as it was for the mission.
        projects: Some((mission.projects.clone(), mission.sure)),
        seen,
        why,
        cost: 0,
        yes,
        always: mission.always(),
    }
}

/// Lets a late close end by itself, and reads what it says so that it is not
/// held up. What it gives is true while it runs.
pub(super) fn left_to_end(child: Child) -> Arc<AtomicBool> {
    let runs = Arc::new(AtomicBool::new(true));
    let over = Arc::clone(&runs);
    let wait = move || {
        let _ = child.wait_with_output();
        over.store(false, Ordering::Relaxed);
    };
    if let Err(error) = std::thread::Builder::new().spawn(wait) {
        tracing::warn!(%error, "a late close is not followed");
        runs.store(false, Ordering::Relaxed);
    }
    runs
}

/// The closes that were looked at, by mission.
pub(super) type Closes = HashMap<String, Looked>;

#[cfg(test)]
mod tests {
    use super::*;

    fn mission() -> Finished {
        Finished {
            name: "refunds-1".to_owned(),
            called: "refunds".to_owned(),
            projects: vec!["shop".to_owned()],
            sure: true,
            forgot: Vec::new(),
            rested: vec![finished::Rested {
                name: "wren".to_owned(),
                session: "s-wren".to_owned(),
                folder: "/work/shop/.claude/worktrees/wren".into(),
            }],
            since: 0,
            proposed: 0,
        }
    }

    #[test]
    fn a_report_is_read_from_what_the_close_prints() {
        let said = read(
            true,
            "Closed refunds.\nRemoved the worktree of wren (worktree-wren).\n",
            "Looking at what refunds holds...\n",
        );
        assert_eq!(
            said,
            Ok(vec![
                "Closed refunds.".to_owned(),
                "Removed the worktree of wren (worktree-wren).".to_owned()
            ])
        );
    }

    #[test]
    fn a_refusal_is_read_with_each_reason_and_without_the_progress() {
        let said = read(
            false,
            "",
            "Looking at what refunds holds...\nError: Not closed, nothing changed: refunds is \
             not entirely over.\n- the worktree of wren (worktree-wren) would stay: 2 commits \
             are not in main\n",
        );
        assert_eq!(
            said.unwrap_err(),
            ["the worktree of wren (worktree-wren) would stay: 2 commits are not in main"]
        );
        // A refusal of another kind is given as it was said.
        assert_eq!(
            read(false, "", "Error: the daemon does not answer\n").unwrap_err(),
            ["the daemon does not answer"]
        );
        // A close that dies without a word still says something.
        assert_eq!(
            read(false, "", "").unwrap_err(),
            ["the close ended without saying why"]
        );
    }

    #[test]
    fn the_journal_says_what_was_done_where_to_find_it_and_how_to_stop_it() {
        let said = closed(
            &mission(),
            10 * 60_000,
            &[
                "Closed refunds.".to_owned(),
                "Removed 1 worktree.".to_owned(),
            ],
        );
        assert!(said.starts_with("Closed refunds by itself"), "{said}");
        assert!(said.contains("for 10 min"), "{said}");
        assert!(said.contains("Removed 1 worktree."), "{said}");
        assert!(said.contains("History (H)"), "{said}");
        // Who was stopped, and what opens its conversation again.
        assert!(said.contains("each keeps its conversation"), "{said}");
        let again = "wren (`claude --resume s-wren` in /work/shop/.claude/worktrees/wren)";
        assert!(said.contains(again), "{said}");
        assert!(said.contains("make it again first"), "{said}");
        // Nobody rested in it: nothing is said of a stop.
        let mut alone = mission();
        alone.rested.clear();
        let quiet = closed(&alone, 10 * 60_000, &["Closed refunds.".to_owned()]);
        assert!(!quiet.contains("stopped"), "{quiet}");
        assert!(said.contains("To stop this"), "{said}");
    }

    #[test]
    fn a_mission_that_stays_says_why_and_that_nothing_changed() {
        let said = kept(&mission(), &["a branch is not proven".to_owned()]);
        assert!(said.contains("stays open, nothing changed"), "{said}");
        assert!(said.contains("a branch is not proven"), "{said}");
    }

    const AFTER: i64 = 10 * 60_000;

    /// The person answered yes and the close refused, for one that moved meanwhile as
    /// for any reason: they are told that nothing changed and what they can do.
    #[test]
    fn a_yes_that_was_refused_says_what_comes_next() {
        let said = refused(&mission(), AFTER);
        assert_eq!(
            said,
            "Nothing was stopped and nothing was removed: volee proposes to close it again \
             once the mission has been quiet for 10 min and nothing holds it, and you can \
             close it yourself now (space a c, or `volee mission close refunds-1`)"
        );
        // The delay is said as it is set.
        assert!(refused(&mission(), 20_000).contains("quiet for 20 s"));
        // The yes of the advice says it after the reason of the close itself.
        let program = Path::new("/nowhere/volee");
        let offer = offer_close(
            &mission(),
            program,
            ("refunds@0/false", AFTER),
            Ok(Vec::new()),
        );
        let (_, yes) = offer.yes.unwrap();
        let why = yes().unwrap_err();
        assert!(
            why.starts_with("volee could not run its own close"),
            "{why}"
        );
        assert!(why.ends_with(&format!(". {said}")), "{why}");
    }

    /// A close that answers `dry` to "what would you do" and `real` when it is
    /// run, and the runs that were asked of it: whether it stops who rests, and
    /// whether it only says.
    fn looks(
        looked: &mut Looked,
        mission: &Finished,
        by_itself: bool,
        now: i64,
        (dry, real): (&Said, &Said),
    ) -> (Came, Vec<(bool, bool)>) {
        let mut asked = Vec::new();
        let mut close = |stops: bool, dry_run: bool| {
            asked.push((stops, dry_run));
            Ran::Said(if dry_run { dry.clone() } else { real.clone() })
        };
        let came = settle(looked, mission, by_itself, (now, AFTER), &mut close);
        (came, asked)
    }

    /// What a close that agrees says, and one that refuses.
    fn said() -> (Said, Said) {
        (
            Ok(vec!["Closed refunds.".to_owned()]),
            Err(vec!["a branch is not proven".to_owned()]),
        )
    }

    fn yes() -> Said {
        said().0
    }

    fn no() -> Said {
        said().1
    }

    #[test]
    fn by_itself_the_close_says_first_what_it_would_do_and_then_does_it() {
        let mut looked = Looked::default();
        let (came, asked) = looks(&mut looked, &mission(), true, 0, (&yes(), &yes()));
        assert!(
            matches!(&came, Came::Closed(said) if said.starts_with("Closed refunds by itself"))
        );
        assert_eq!(asked, [(true, true), (true, false)]);
        // What it would refuse is never run.
        let mut looked = Looked::default();
        let (came, asked) = looks(&mut looked, &mission(), true, 0, (&no(), &yes()));
        assert!(matches!(&came, Came::Kept(said) if said.contains("a branch is not proven")));
        assert_eq!(asked, [(true, true)]);
        // It said yes, and then could not: said as what failed.
        let mut looked = Looked::default();
        let (came, _) = looks(&mut looked, &mission(), true, 0, (&yes(), &no()));
        assert!(matches!(came, Came::Failed(_)));
    }

    #[test]
    fn what_the_person_has_to_look_at_first_is_never_closed_by_itself() {
        // Steps proposed in it that nobody started.
        let mut proposed = mission();
        proposed.proposed = 2;
        let mut looked = Looked::default();
        let (came, asked) = looks(&mut looked, &proposed, true, 0, (&yes(), &yes()));
        assert!(matches!(&came, Came::Kept(said) if said.contains("2 step(s) proposed")));
        assert_eq!(asked, []);
        // A wait volee set aside by itself.
        let mut forgot = mission();
        forgot.forgot = vec!["wren".to_owned()];
        let mut looked = Looked::default();
        let (came, asked) = looks(&mut looked, &forgot, true, 0, (&yes(), &yes()));
        assert!(matches!(&came, Came::Kept(said) if said.contains("wren seemed to wait for you")));
        assert_eq!(asked, []);
        // Proposed to the person, both are theirs to judge: the advice is made.
        let mut looked = Looked::default();
        let (came, asked) = looks(&mut looked, &forgot, false, 0, (&yes(), &yes()));
        assert!(matches!(came, Came::Offer(Ok(_))));
        assert_eq!(asked, [(true, true)]);
    }

    #[test]
    fn the_advice_names_what_the_person_has_to_judge_before_their_yes() {
        let plain = ready(&mission());
        assert_eq!(
            plain,
            "nothing moved in it since, and all it holds is proven in its base"
        );
        let mut open = mission();
        open.forgot = vec!["wren".to_owned()];
        open.proposed = 2;
        let said = ready(&open);
        assert!(said.starts_with(&plain), "{said}");
        assert!(said.contains("wren seemed to wait for you"), "{said}");
        assert!(said.contains("`volee waits --back wren`"), "{said}");
        assert!(
            said.contains("2 step(s) proposed in it were not started"),
            "{said}"
        );
    }

    #[test]
    fn a_refusal_is_written_once_and_asked_again_ever_more_rarely() {
        let mut looked = Looked::default();
        let (mut written, mut runs) = (0, 0);
        // Three days, a look every minute, and a close that always refuses.
        for minute in 0..3 * 24 * 60 {
            let (came, asked) = looks(
                &mut looked,
                &mission(),
                true,
                minute * 60_000,
                (&no(), &yes()),
            );
            written += usize::from(matches!(came, Came::Kept(_)));
            runs += asked.len();
        }
        assert_eq!(written, 1);
        // Every ten minutes at first, then four times a day: not 432 times.
        assert!((10..=30).contains(&runs), "{runs}");
        // The mission moved: it is asked at once, and the same refusal is not
        // written again.
        let mut moved = mission();
        moved.since = 1;
        let (came, asked) = looks(
            &mut looked,
            &moved,
            true,
            3 * 24 * 60 * 60_000,
            (&no(), &yes()),
        );
        assert!(matches!(came, Came::Nothing));
        assert_eq!(asked.len(), 1);
    }

    #[test]
    fn a_close_that_changes_things_is_never_cut_when_it_is_late() {
        assert!(cuts(true));
        assert!(!cuts(false));
        let sleeps = || {
            Command::new("sh")
                .args(["-c", "sleep 1; echo closed"])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap()
        };
        let late = Duration::from_millis(100);
        // One that only says is given up.
        let said = follow(sleeps(), late, true, "refunds-1");
        assert!(matches!(&said, Ran::Said(Err(why)) if why[0].contains("was given up")));
        // One that changes things goes on, and is not asked again while it does.
        let Ran::StillRuns(child) = follow(sleeps(), late, false, "refunds-1") else {
            panic!("it was cut");
        };
        let mut looked = Looked {
            runs: Some(left_to_end(child)),
            ..Looked::default()
        };
        assert!(looked.is_running());
        let (came, asked) = looks(&mut looked, &mission(), true, 0, (&yes(), &yes()));
        assert!(matches!(came, Came::Nothing));
        assert_eq!(asked, []);
        let started = Instant::now();
        while looked.is_running() && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!looked.is_running());
        // In time, it is read.
        let said = follow(sleeps(), Duration::from_secs(10), false, "refunds-1");
        assert!(matches!(&said, Ran::Said(Ok(lines)) if lines == &["closed"]));
    }

    #[test]
    fn what_the_journal_has_is_not_written_again_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("volee.db")).unwrap();
        let open: HashSet<&str> = ["refunds-1", "orders-1"].into();
        let told: HashSet<String> = ["refunds stays open".to_owned()].into();
        assert_eq!(remembered(&store, "refunds-1"), HashSet::new());
        remember(&store, &open, "refunds-1", &told).unwrap();
        // volee starts again: the mission is looked at as one it already wrote about.
        let mut looked = Looked {
            told: remembered(&store, "refunds-1"),
            ..Looked::default()
        };
        assert_eq!(looked.told, told);
        let said = kept(&mission(), &["a branch is not proven".to_owned()]);
        looked.told.insert(said);
        let (came, _) = looks(&mut looked, &mission(), true, 0, (&no(), &yes()));
        assert!(matches!(came, Came::Nothing));
        // Another mission has its own, and a closed one leaves nothing.
        assert_eq!(remembered(&store, "orders-1"), HashSet::new());
        let open: HashSet<&str> = ["orders-1"].into();
        remember(&store, &open, "orders-1", &told).unwrap();
        assert_eq!(remembered(&store, "refunds-1"), HashSet::new());
        assert_eq!(remembered(&store, "orders-1"), told);
    }

    #[test]
    fn by_itself_the_close_asks_only_for_what_is_entirely_over() {
        // The agents that rest may be stopped; which ones is judged by the close.
        assert!(std::hint::black_box(STOPS_AT_REST_BY_ITSELF));
        let words = finished::words("refunds", STOPS_AT_REST_BY_ITSELF, false, 42);
        let quiet = [
            "mission",
            "close",
            "refunds",
            "--finished",
            "--quiet-since",
            "42",
        ];
        assert_eq!(words, quiet);
    }
}
