//! Whether a worker holds something that a fresh agent would not have (ADR 0094,
//! point 3): one row per line of the table of the decision, each a fact that was
//! read, with the reason to show. Pure: [`read`] fills the facts beside it.
//!
//! A fact that could not be read refuses, and says which one.

use std::path::PathBuf;

use volee_core::AgentState;
use volee_git::GitCli;
use volee_proto::mission::doubt_of;
use volee_proto::records::Seat;
use volee_proto::tune::Temporary;

use super::facts::{self, Of};
use super::when::{self, Facts, Refusal, Rest};

/// What could be lost: the lines of the table, and before them whose agent it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    /// volee started it, in the background, and knows where it goes on.
    Ours,
    Commits,
    Files,
    Runs,
    Question,
    Words,
    Temporary,
}

/// What a worker holds, and why it is then left alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) row: Row,
    pub(crate) why: String,
}

/// What is read of a worker beside [`Facts`]. `None` is "could not be read", but
/// for [`Work::doubt`] and [`Work::opinion`]: both are read in the snapshot, which
/// is there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Work {
    /// Why nobody knows in which session it goes on.
    pub(crate) doubt: Option<String>,
    /// Whether the branch of its mission has all its commits, or why not.
    pub(crate) commits: Option<Result<(), String>>,
    /// Whether everything in its worktree is committed, or why not.
    pub(crate) files: Option<Result<(), String>>,
    /// The opinion of the person it asked for.
    pub(crate) opinion: Option<String>,
    /// When it was given its last action.
    pub(crate) action_at: Option<i64>,
    /// A message waits for it, whoever wrote it.
    pub(crate) unread: Option<bool>,
    /// A report waits for it.
    pub(crate) reported: Option<bool>,
}

/// What a worker holds, the first line of the table that does not hold; `None`:
/// nothing, and its next action can go to a fresh agent.
pub(crate) fn holds(facts: &Facts, work: &Work, quiet_ms: i64) -> Option<Held> {
    let rows: [(Row, Option<String>); 7] = [
        (Row::Ours, ours(facts, work)),
        (Row::Commits, proof(work.commits.as_ref(), "its commits")),
        (Row::Files, proof(work.files.as_ref(), "its worktree")),
        (Row::Runs, runs(facts)),
        (Row::Question, question(facts, work)),
        (Row::Words, words(facts, work, quiet_ms)),
        (
            Row::Temporary,
            when::temporary(facts).map(|refusal| in_words(&refusal)),
        ),
    ];
    rows.into_iter()
        .find_map(|(row, why)| Some(Held { row, why: why? }))
}

fn in_words(refusal: &Refusal) -> String {
    // No time is said of a worker: it keeps no notes.
    refusal.why(|at| at.to_string())
}

fn unread(what: &str) -> String {
    format!("volee cannot read {what}")
}

fn proof(read: Option<&Result<(), String>>, what: &str) -> Option<String> {
    match read {
        None => Some(unread(what)),
        Some(Err(why)) => Some(why.clone()),
        Some(Ok(())) => None,
    }
}

fn ours(facts: &Facts, work: &Work) -> Option<String> {
    if !facts.ours {
        return Some("volee did not start it".to_owned());
    }
    if !facts.background {
        return Some("it is in a terminal of yours".to_owned());
    }
    work.doubt.clone()
}

/// No turn, no subagent, nothing its last turn left, no program of its own.
fn runs(facts: &Facts) -> Option<String> {
    let works = matches!(facts.rest, Rest::Works).then_some(Refusal::Works);
    works
        .or_else(|| when::runs(facts))
        .map(|refusal| in_words(&refusal))
}

/// None, none read in its last words, no opinion asked, no change that waits.
fn question(facts: &Facts, work: &Work) -> Option<String> {
    let asks = when::turn(facts).or_else(|| when::asked(facts));
    asks.map(|refusal| in_words(&refusal))
        .or_else(|| work.opinion.clone())
}

/// Nothing on its way to it, and nothing the person said to it that only its
/// conversation has: what they wrote since its action started is in no result.
fn words(facts: &Facts, work: &Work, quiet_ms: i64) -> Option<String> {
    match (work.unread, work.reported) {
        (None, _) => return Some(unread("the messages to it")),
        (_, None) => return Some(unread("the reports to it")),
        (Some(true), _) => return Some("a message to it did not reach it yet".to_owned()),
        (_, Some(true)) => return Some("a report to it did not reach it yet".to_owned()),
        (Some(false), Some(false)) => {}
    }
    if let Some(prompted) = facts.prompted_at {
        let Some(started) = work.action_at else {
            return Some(unread("when its action started"));
        };
        if prompted > started {
            return Some(
                "you wrote to it during its action, and only its conversation has that".to_owned(),
            );
        }
    }
    when::written_to(facts, quiet_ms).map(|refusal| in_words(&refusal))
}

/// What is known of a worker beside its facts.
pub(crate) struct About<'a> {
    pub(crate) seat: &'a Seat,
    /// The places of the other agents.
    pub(crate) others: &'a [&'a Seat],
    /// When it was given its last action.
    pub(crate) action_at: Option<i64>,
    /// The reports, in volee's own files.
    pub(crate) reports: Option<PathBuf>,
    /// Something else of volee starts it or ends it.
    pub(crate) claimed: bool,
    pub(crate) quiet_ms: i64,
}

/// Whether the worker of `of` holds something, read now, with what its temporary
/// folder holds: the fresh agent is told where it is.
pub(crate) fn read(of: &Of<'_>, about: &About<'_>) -> (Option<Held>, Temporary) {
    let agent = of.agent;
    let session = agent.session_id.as_str();
    let (mut facts, temporary) = facts::read(of);
    facts.claimed = about.claimed;
    // Its program ended: nothing of it is in a turn, and its conversation is there.
    if agent.state == Some(AgentState::Stopped) && !agent.alive {
        facts.rest = Rest::Rests;
    }
    let git = GitCli::new();
    // A worktree that is not there proves nothing.
    let there = about.seat.folder.is_dir();
    let files = there.then(|| {
        crate::release::files_left(&git, about.seat)?;
        let folder = agent.cwd.as_path();
        let left = crate::release::elsewhere(&git, about.seat, about.others, folder)
            .or_else(|| crate::release::away(about.seat, folder));
        left.map_or(Ok(()), Err)
    });
    let work = Work {
        doubt: doubt_of(agent),
        commits: there.then(|| crate::release::commits_left(&git, about.seat, false)),
        files,
        opinion: crate::release::asks_an_opinion(of.snapshot, agent),
        action_at: about.action_at,
        unread: of.store.has_unread(session).ok(),
        reported: (about.reports.as_deref())
            .and_then(|path| crate::reports::waits_for(path, session)),
    };
    // The programs of the machine are listed only when nothing else holds it.
    let as_if = Facts {
        shown: Some(false),
        ..facts.clone()
    };
    if holds(&as_if, &work, about.quiet_ms).is_none() {
        facts.shown = facts::is_shown(session);
        return (holds(&facts, &work, about.quiet_ms), temporary);
    }
    (holds(&as_if, &work, about.quiet_ms), temporary)
}

#[cfg(test)]
mod tests {
    use volee_proto::weight::CacheState;

    use super::*;

    const MINUTE: i64 = 60_000;
    const NOW: i64 = 10_000 * MINUTE;
    const QUIET: i64 = 2 * MINUTE;

    /// A worker that holds nothing.
    fn ready() -> (Facts, Work) {
        let facts = Facts {
            now: NOW,
            ours: true,
            background: true,
            tokens: Some(260_000),
            cache: Some(CacheState::Cold),
            tasks: Some(Vec::new()),
            crons: Some(0),
            programs: Some(Vec::new()),
            shown: Some(false),
            draft: Some(false),
            letter_on_its_way: Some(false),
            in_flight: Some(false),
            // The task it was launched with.
            prompted_at: Some(NOW - 60 * MINUTE),
            temporary_known: true,
            ..Facts::default()
        };
        let work = Work {
            commits: Some(Ok(())),
            files: Some(Ok(())),
            action_at: Some(NOW - 60 * MINUTE),
            unread: Some(false),
            reported: Some(false),
            ..Work::default()
        };
        (facts, work)
    }

    fn held(change: impl FnOnce(&mut Facts, &mut Work)) -> Held {
        let (mut facts, mut work) = ready();
        change(&mut facts, &mut work);
        holds(&facts, &work, QUIET).expect("it holds something")
    }

    #[track_caller]
    fn says(row: Row, why: &str, change: impl FnOnce(&mut Facts, &mut Work)) {
        let held = held(change);
        assert_eq!((held.row, held.why.as_str()), (row, why));
    }

    #[test]
    fn one_that_holds_nothing_is_not_held() {
        let (facts, work) = ready();
        assert_eq!(holds(&facts, &work, QUIET), None);
    }

    #[test]
    #[allow(clippy::too_many_lines)] // One row for each fact nobody could read.
    fn nothing_known_refuses() {
        let held = holds(&Facts::default(), &Work::default(), QUIET);
        assert_eq!(held.unwrap().row, Row::Ours);
        // Each row refuses by itself, when it is the only one nobody could read.
        let (known, done) = ready();
        let nothing = Facts::default();
        let rows = [
            (
                Row::Commits,
                known.clone(),
                Work {
                    commits: None,
                    ..done.clone()
                },
            ),
            (
                Row::Files,
                known.clone(),
                Work {
                    files: None,
                    ..done.clone()
                },
            ),
            (
                Row::Runs,
                Facts {
                    tasks: nothing.tasks.clone(),
                    ..known.clone()
                },
                done.clone(),
            ),
            (
                Row::Runs,
                Facts {
                    crons: None,
                    ..known.clone()
                },
                done.clone(),
            ),
            (
                Row::Runs,
                Facts {
                    programs: None,
                    ..known.clone()
                },
                done.clone(),
            ),
            (
                Row::Words,
                known.clone(),
                Work {
                    unread: None,
                    ..done.clone()
                },
            ),
            (
                Row::Words,
                known.clone(),
                Work {
                    reported: None,
                    ..done.clone()
                },
            ),
            (
                Row::Words,
                known.clone(),
                Work {
                    action_at: None,
                    ..done.clone()
                },
            ),
            (
                Row::Words,
                Facts {
                    shown: None,
                    ..known.clone()
                },
                done.clone(),
            ),
            (
                Row::Words,
                Facts {
                    draft: None,
                    ..known.clone()
                },
                done.clone(),
            ),
            (
                Row::Words,
                Facts {
                    in_flight: None,
                    ..known.clone()
                },
                done.clone(),
            ),
            (
                Row::Words,
                Facts {
                    letter_on_its_way: None,
                    ..known.clone()
                },
                done.clone(),
            ),
        ];
        for (row, facts, work) in rows {
            let held = holds(&facts, &work, QUIET).unwrap_or_else(|| panic!("{row:?}"));
            assert_eq!(held.row, row);
            assert!(held.why.starts_with("volee cannot read "), "{held:?}");
        }
        says(
            Row::Temporary,
            "volee cannot tell whether it has temporary files",
            |f, _| f.temporary_known = false,
        );
    }

    #[test]
    fn whose_agent_it_is() {
        says(Row::Ours, "volee did not start it", |f, _| f.ours = false);
        says(Row::Ours, "it is in a terminal of yours", |f, _| {
            f.background = false;
        });
        says(Row::Ours, "it may go on elsewhere", |_, w| {
            w.doubt = Some("it may go on elsewhere".to_owned());
        });
    }

    #[test]
    fn commits_its_mission_does_not_have() {
        let why = "it has commits that are not in mission/cart: ask it to deliver them";
        says(Row::Commits, why, |_, w| {
            w.commits = Some(Err(why.to_owned()));
        });
    }

    #[test]
    fn files_nobody_committed() {
        let why = "not committed in its worktree: src/new.rs";
        says(Row::Files, why, |_, w| w.files = Some(Err(why.to_owned())));
    }

    #[test]
    fn something_that_runs() {
        says(Row::Runs, "it works", |f, _| f.rest = Rest::Works);
        let says_runs = |what: &str, change: fn(&mut Facts)| {
            let why = format!("something still runs with it ({what}), and would end with it");
            says(Row::Runs, &why, |f, _| change(f));
        };
        says_runs("shell: cargo test", |f| {
            f.tasks = Some(vec!["shell: cargo test".to_owned()]);
        });
        says_runs("1 scheduled", |f| f.crons = Some(1));
        says_runs("server", |f| f.programs = Some(vec!["server".to_owned()]));
    }

    #[test]
    fn a_question() {
        says(Row::Question, "it asks something", |f, _| {
            f.rest = Rest::Asks;
        });
        let seems = held(|f, _| f.waits_in_words = true);
        assert_eq!(seems.row, Row::Question);
        assert!(seems.why.contains("a guess"), "{seems:?}");
        says(
            Row::Question,
            "a change of its settings waits for your yes",
            |f, _| f.change_waits = true,
        );
        says(Row::Question, "it asked for an opinion", |_, w| {
            w.opinion = Some("it asked for an opinion".to_owned());
        });
    }

    #[test]
    fn words_on_their_way() {
        says(
            Row::Words,
            "a message to it did not reach it yet",
            |_, w| w.unread = Some(true),
        );
        says(Row::Words, "a report to it did not reach it yet", |_, w| {
            w.reported = Some(true);
        });
        for change in [
            (|f: &mut Facts| f.shown = Some(true)) as fn(&mut Facts),
            |f| f.draft = Some(true),
            |f| f.view_open = true,
        ] {
            says(Row::Words, "you are writing to it", |f, _| change(f));
        }
        says(
            Row::Words,
            "you wrote to it during its action, and only its conversation has that",
            |f, _| f.prompted_at = Some(NOW - 30 * MINUTE),
        );
        // Its action started a moment ago, by words of the person.
        says(Row::Words, "you wrote to it a moment ago", |f, w| {
            f.prompted_at = Some(NOW - MINUTE);
            w.action_at = Some(NOW - MINUTE);
        });
        says(
            Row::Words,
            "volee starts it or ends it for something else",
            |f, _| f.claimed = true,
        );
    }

    #[test]
    fn temporary_files_that_are_counted_hold_nothing() {
        // They stay where they are, and the fresh agent is told where: only a folder
        // nobody can count refuses.
        let (facts, work) = ready();
        assert!(facts.temporary_known);
        assert_eq!(holds(&facts, &work, QUIET), None);
    }
}
