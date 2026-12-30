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

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use volee_core::practice::{CLOSE_FINISHED, Part, Place, Subject, Verdict, find};
use volee_proto::ui::Snapshot;
use volee_store::NewJournalEntry;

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

/// What was last asked about a mission.
#[derive(Clone, Debug, Default)]
pub(super) struct Looked {
    key: String,
    at: i64,
    /// The refusals the Journal already has.
    told: HashSet<String>,
    offered: bool,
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

/// Runs the close of `mission` as the person's own command would.
fn run(program: &Path, mission: &str, stops: bool, dry_run: bool) -> Said {
    let child = Command::new(program)
        .args(finished::words(mission, stops, dry_run))
        // The daemon may have been started from the session of an agent: this
        // close is nobody's but the setting's.
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => return Err(vec![format!("volee could not run its own close: {error}")]),
    };
    // Its report is a few lines: the pipes hold them while it runs.
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < CLOSE_MAY_TAKE => {
                std::thread::sleep(Duration::from_millis(200));
            }
            Ok(None) => {
                // volee's own program, and only it.
                let _ = child.kill();
                let _ = child.wait();
                return Err(vec![format!(
                    "the close did not end in {} s and was given up: look at what it left with \
                     `volee mission close {mission} --dry-run`",
                    CLOSE_MAY_TAKE.as_secs()
                )]);
            }
            Err(error) => return Err(vec![format!("the close could not be followed: {error}")]),
        }
    }
    match child.wait_with_output() {
        Ok(done) => read(
            done.status.success(),
            &String::from_utf8_lossy(&done.stdout),
            &String::from_utf8_lossy(&done.stderr),
        ),
        Err(error) => Err(vec![format!("the close could not be read: {error}")]),
    }
}

/// What the Journal says of a mission volee closed by itself.
pub(super) fn closed(mission: &Finished, quiet_ms: i64, report: &[String]) -> String {
    format!(
        "Closed {} by itself: every action was done and nothing moved in it for {}. {} It is \
         in History (H) with what it was for and what came of each action, and nothing that is \
         not proven in its base was removed. An agent it stopped was at rest and keeps its \
         conversation: `claude --resume` in its folder takes it up again. To stop this: the settings (,), good practice, \
         close a finished mission",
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
            let mission = match finished::judge(card, snapshot, now, after) {
                Ok(mission) => mission,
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
            let key = format!("{}/{by_itself}", mission.key());
            let mut looked = self.looked(&mission.name);
            // Asked again after the same delay: git and the forge may have changed.
            if looked.key == key && now - looked.at < after {
                continue;
            }
            if looked.key != key {
                // What the Journal already has is not written again.
                looked.offered = false;
            }
            (looked.key, looked.at) = (key.clone(), now);
            // The yes of an advice is the person's: it stops who rests, as their close does.
            let stops = !by_itself || STOPS_AT_REST_BY_ITSELF;
            let would = if by_itself && mission.proposed > 0 {
                // Nobody looked at it yet: closing would bury it.
                Err(vec![format!(
                    "{} step(s) proposed in it were not started: start one (o on the mission), \
                     or close it yourself",
                    mission.proposed
                )])
            } else {
                run(program, &mission.name, stops, true)
            };
            match (by_itself, would) {
                (true, Ok(_)) => match run(program, &mission.name, stops, false) {
                    Ok(report) => {
                        self.note_close(&mission, true, &closed(&mission, after, &report));
                    }
                    Err(why) => self.note_close(&mission, false, &kept(&mission, &why)),
                },
                (true, Err(why)) => {
                    let said = kept(&mission, &why);
                    if looked.told.insert(said.clone()) {
                        self.note_close(&mission, true, &said);
                    }
                }
                (false, would) => {
                    looked.offered = true;
                    practices.offer(offer_close(&mission, program, &key, would));
                }
            }
            self.keep_looked(&mission.name, looked);
        }
        // A mission that moved again, or that somebody closed, takes its advice along.
        let mut all = self.closes.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|name, looked| {
            if seen.contains(name) {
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
        all.get(mission).cloned().unwrap_or_default()
    }

    fn keep_looked(&self, mission: &str, looked: Looked) {
        let mut all = self.closes.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert(mission.to_owned(), looked);
    }
}

/// The advice of a finished mission: its yes closes it, or it says why it stays.
fn offer_close(mission: &Finished, program: &Path, key: &str, would: Said) -> Offer {
    let (name, program) = (mission.name.clone(), program.to_path_buf());
    let (seen, why, event, yes) = match would {
        Ok(report) => (
            format!("{} is finished: every action is done", mission.called),
            "nothing moved in it since, and all it holds is proven in its base".to_owned(),
            format!("{key}/ready"),
            Some((
                format!("closes it now. {}", report.join(" ")),
                Arc::new(move || {
                    // Read again by the close itself, right before it acts.
                    let report = run(&program, &name, true, false);
                    report
                        .map(|lines| lines.join(" "))
                        .map_err(|why| why.join(" "))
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
        seen,
        why,
        cost: 0,
        yes,
        always: mission.always(),
    }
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
        assert!(said.contains("keeps its conversation"), "{said}");
        assert!(said.contains("To stop this"), "{said}");
    }

    #[test]
    fn a_mission_that_stays_says_why_and_that_nothing_changed() {
        let said = kept(&mission(), &["a branch is not proven".to_owned()]);
        assert!(said.contains("stays open, nothing changed"), "{said}");
        assert!(said.contains("a branch is not proven"), "{said}");
    }

    #[test]
    fn by_itself_the_close_asks_only_for_what_is_entirely_over() {
        // The agents that rest may be stopped; which ones is judged by the close.
        assert!(std::hint::black_box(STOPS_AT_REST_BY_ITSELF));
        let words = finished::words("refunds", STOPS_AT_REST_BY_ITSELF, false);
        assert_eq!(words, ["mission", "close", "refunds", "--finished"]);
    }
}
