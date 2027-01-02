//! What volee does by itself where the person chose so (ADR 0079): one look
//! every [`LOOK`] and at each change of the screen, and one round per practice.
//!
//! The advice of a stuck agent (5.15) is looked at here too, and lives with its
//! mission (`missions::stuck`).
//!
//! Each round follows the same three steps, and a new practice is one more
//! module and one more line in [`Service::round`]:
//!
//! 1. a pure function judges the facts of the snapshot, and gives a refusal
//!    with its sentence for what it leaves alone;
//! 2. [`Practices::stance`] says do, propose or nothing, for the place;
//! 3. "do" acts and writes the Journal with the way back; "propose" offers an
//!    advice whose yes does the same act, judged again right before; an offer
//!    whose fact is no longer true is withdrawn.
//!
//! The rounds: guessed waits that grew old, the work that is left in a mission
//! that ends (`hand`), the heavy workers that nothing waits for (`spare`), and the
//! finished missions (`close`).
//!
//! Nothing here is one of the acts ADR 0079, section 2, lists: no work is
//! deleted, nothing is merged or published, and no agent that works is stopped.
//! Two things here do stop agents, where the person chose so or on their yes to the
//! advice: the close of a finished mission stops those of it that rest (ADR 0020 as
//! amended, ADR 0079, 5.14), and a heavy worker that holds nothing and that nothing
//! waits for is released (ADR 0094, point 3).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::watch;
use volee_core::practice::{OLD_GUESSED_WAITS, Part, Subject, Verdict, find};
use volee_proto::ui::Snapshot;

use crate::actions::Actions;
use crate::acts::now_ms;
use crate::missions::finished::CLOSE_AFTER_MS;
use crate::practice::Offer;
use crate::practice::stands::Stands;
use crate::server::Shared;
use crate::support::blocking;
use crate::waits::old::{self, GUESSED_WAIT_OLD_MS, Old};

mod close;
mod hand;
mod limit;
mod share;
mod spare;

/// How often the facts are looked at when nothing changes: time alone makes a
/// wait old.
const LOOK: Duration = Duration::from_secs(60);

/// The named values of what volee does by itself (ADR 0079): defaults that
/// are to become the person's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Values {
    /// `guessed_wait_old`: from when a guessed wait is old.
    pub(crate) guessed_wait_old_ms: i64,
    /// `close_after`: how long a mission stays finished before it is closed.
    pub(crate) close_after_ms: i64,
}

impl Default for Values {
    fn default() -> Self {
        Self {
            guessed_wait_old_ms: GUESSED_WAIT_OLD_MS,
            close_after_ms: CLOSE_AFTER_MS,
        }
    }
}

/// The shortest `close_after` a trial may ask for: a mission is never closed
/// the moment its last action ends.
const CLOSE_AFTER_FLOOR_MS: i64 = 10_000;

impl Values {
    /// The defaults, but for what a trial lowers through the environment of
    /// the daemon: `VOLEE_GUESSED_WAIT_OLD_SECS` and `VOLEE_CLOSE_AFTER_SECS`.
    /// Read once, when it starts.
    pub(crate) fn read(variable: impl Fn(&str) -> Option<String>) -> Self {
        let seconds = |name: &str| {
            let seconds = variable(name)?.trim().parse::<u64>().ok()?;
            Some(i64::try_from(seconds.saturating_mul(1_000)).unwrap_or(i64::MAX))
        };
        let mut values = Self::default();
        if let Some(old) = seconds("VOLEE_GUESSED_WAIT_OLD_SECS") {
            values.guessed_wait_old_ms = old;
        }
        if let Some(after) = seconds("VOLEE_CLOSE_AFTER_SECS") {
            values.close_after_ms = after.max(CLOSE_AFTER_FLOOR_MS);
        }
        values
    }
}

/// `guessed_wait_old` of this daemon, read once: what tells the screen that a
/// question waits too long is what makes a guess old.
pub(crate) fn guessed_wait_old_ms() -> i64 {
    static VALUE: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| Values::read(|name| std::env::var(name).ok()).guessed_wait_old_ms)
}

pub(crate) struct Service {
    shared: Arc<Shared>,
    actions: Arc<Actions>,
    values: Values,
    /// This program, to run the close of the person; none when it cannot be
    /// told, and then no mission is closed or proposed.
    program: Option<PathBuf>,
    /// What was asked of the close, by mission.
    closes: Mutex<close::Closes>,
    /// The agents whose old wait is offered as an advice, by session.
    offered: Mutex<HashSet<String>>,
    /// The missions whose next action among many runs is offered as an advice.
    sharing: Mutex<HashSet<String>>,
    /// What the Journal has of the work that was not handed over, by agent.
    hands: Mutex<hand::Hands>,
    /// The agents whose work is looked at, by session, to take an advice back.
    handed: Mutex<HashSet<String>>,
    /// The heavy workers that nothing waits for, by session.
    spares: Mutex<spare::Spares>,
    /// When one of them may be released, if nothing changes until then.
    due: Mutex<Option<i64>>,
}

/// Looks after what the person chose, until `stop`.
pub(crate) async fn watch(
    shared: Arc<Shared>,
    actions: Arc<Actions>,
    mut stop: watch::Receiver<bool>,
) {
    let Some(ui) = shared.ui.get().cloned() else {
        return;
    };
    let mut snapshots = ui.snapshots();
    let service = Arc::new(Service {
        shared,
        actions,
        values: Values::read(|name| std::env::var(name).ok()),
        program: std::env::current_exe().ok(),
        closes: Mutex::default(),
        offered: Mutex::default(),
        sharing: Mutex::default(),
        hands: Mutex::default(),
        handed: Mutex::default(),
        spares: Mutex::default(),
        due: Mutex::default(),
    });
    loop {
        let round = Arc::clone(&service);
        if let Err(error) = blocking(move || round.round()).await {
            tracing::warn!(%error, "a look at what volee does by itself failed");
        }
        tokio::select! {
            changed = snapshots.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(service.pause()) => {}
            _ = stop.changed() => return,
        }
        // Snapshots come in bursts: one look serves them all.
        tokio::select! {
            () = tokio::time::sleep(Duration::from_secs(2)) => {}
            _ = stop.changed() => return,
        }
    }
}

fn snapshot_of(shared: &Shared) -> Option<Arc<Snapshot>> {
    let snapshot = shared.ui.get()?.with_roles()?;
    // Before the first listing, nobody knows who runs.
    snapshot.updated_at.is_some().then_some(snapshot)
}

/// Sets `old` aside, on the facts as they are now. Blocking.
fn forget(shared: &Shared, old: &Old, value: i64) -> Result<String, String> {
    let snapshot = snapshot_of(shared).ok_or("volee does not know who runs yet")?;
    let store = crate::ui::launch_store(shared).map_err(|error| error.to_string())?;
    let command = volee_proto::command_name();
    let done = old::set_aside(&store, &snapshot, old, (now_ms(), value), &command)?;
    crate::ui::launches_changed(shared);
    Ok(done)
}

/// The old guesses of `snapshot`, each with what the person's setting says of it
/// where its agent works: set it aside, propose it, or nothing. Nothing is done
/// here, and nothing is done of a guess whose place says neither: a setting
/// nobody answered and `never` leave every wait where it is.
fn old_guesses(
    practices: &crate::practice::Practices,
    snapshot: &Snapshot,
    back: &std::collections::BTreeMap<String, i64>,
    (now, value): (i64, i64),
) -> Vec<(Old, Verdict)> {
    let Some(practice) = find(OLD_GUESSED_WAITS) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for agent in &snapshot.agents {
        let brought = back.get(&agent.session_id).copied();
        let Some(Ok(old)) = old::judge(agent, brought, now, value) else {
            continue;
        };
        // An agent volee cannot place is never looked after by itself.
        let stands = Stands::of(old.project.as_deref(), old.mission.as_deref());
        let subject = Subject::Agent(old.session.clone());
        let stance = practices.stance(practice, Part::Act, &stands.place(), Some(&subject));
        let verdict = stance.verdict;
        found.push((old, verdict));
    }
    found
}

/// How long until the next look when nothing changes: [`LOOK`], or less when something
/// is due before. What is due comes right before a cache ends: a minute late is too late.
fn pause(due: Option<i64>, now: i64) -> Duration {
    due.map_or(LOOK, |at| {
        Duration::from_millis(u64::try_from(at - now).unwrap_or_default()).min(LOOK)
    })
}

impl Service {
    fn pause(&self) -> Duration {
        let due = *self.due.lock().unwrap_or_else(PoisonError::into_inner);
        pause(due, now_ms())
    }

    fn round(&self) {
        let Some(snapshot) = snapshot_of(&self.shared) else {
            return;
        };
        self.old_waits(&snapshot);
        crate::missions::look_at_stuck(&self.shared, &snapshot);
        // Before the close: what is handed over no longer holds its mission open.
        self.left_work(&snapshot);
        // And before it too: a heavy worker does not wait for the whole mission to end.
        self.spare_workers(&snapshot);
        self.finished_missions(&snapshot);
        self.shared_machine(&snapshot);
        self.near_the_limit(&snapshot);
    }

    /// The guessed waits that grew old (ADR 0079, 5.13).
    fn old_waits(&self, snapshot: &Snapshot) {
        let Ok(store) = crate::ui::launch_store(&self.shared) else {
            return;
        };
        let practices = &self.shared.practice;
        let now = now_ms();
        old::forget_gone(&store, snapshot, now);
        let back = old::brought_back(&store);
        let mut offered = HashSet::new();
        let value = self.values.guessed_wait_old_ms;
        for (old, verdict) in old_guesses(practices, snapshot, &back, (now, value)) {
            match verdict {
                Verdict::Nothing => {}
                Verdict::Do => match forget(&self.shared, &old, value) {
                    Ok(done) => {
                        let said = format!("{done}. To stop this: the settings (,), good practice");
                        self.actions.note(&old::entry(&old, &said, now));
                    }
                    Err(why) => tracing::debug!(%why, "an old wait was not set aside"),
                },
                Verdict::Propose => {
                    offered.insert(old.session.clone());
                    practices.offer(self.offer(&old, now));
                }
            }
        }
        // A wait that ended, or that somebody set aside, takes its advice along.
        let mut before = self.offered.lock().unwrap_or_else(PoisonError::into_inner);
        for session in before.difference(&offered) {
            practices.withdraw(OLD_GUESSED_WAITS, &Subject::Agent(session.clone()));
        }
        *before = offered;
    }

    fn offer(&self, old: &Old, now: i64) -> Offer {
        let stands = Stands::of(old.project.as_deref(), old.mission.as_deref());
        let (shared, wait) = (Arc::clone(&self.shared), old.clone());
        let value = self.values.guessed_wait_old_ms;
        let lasted = old::lasted(now - old.since);
        Offer {
            practice: OLD_GUESSED_WAITS,
            part: Part::Act,
            subject: Subject::Agent(old.session.clone()),
            about: old.name.clone(),
            event: old.since.to_string(),
            // It is about an agent that seems to wait: its rest is not waited for.
            agent: None,
            project: old.project.clone(),
            mission: old.mission.clone(),
            projects: stands.unsure(),
            seen: format!("{} seems to wait for you for {lasted}", old.name),
            why: format!(
                "volee only guessed it from its last words, more than {} ago, and it still \
                 counts among what waits for you",
                old::lasted(value)
            ),
            cost: 0,
            yes: Some((
                "sets this wait aside: nothing is sent, nobody is stopped".to_owned(),
                Arc::new(move || forget(&shared, &wait, value)),
            )),
            always: stands.always(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the round would do of one guess of 30 hours and one the agent
    /// declared, under what `config` says.
    fn round_under(config: &str) -> Vec<(String, Verdict)> {
        use volee_proto::ui::{UiAgent, WaitsForPerson};
        const HOUR: i64 = 60 * 60 * 1000;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config.lua");
        std::fs::write(&file, config).unwrap();
        let store = volee_store::Store::open(&dir.path().join("volee.db")).unwrap();
        let practices = crate::practice::Practices::new(file, Box::new(Vec::new), Some(store));
        let now = 1_000 * HOUR;
        let waits = |session: &str, declared| UiAgent {
            session_id: session.to_owned(),
            name: Some(session.to_owned()),
            // One whose project volee cannot name is `lost`.
            repo: (session != "lost").then(|| "shop".to_owned()),
            alive: true,
            waits_for_person: Some(WaitsForPerson {
                since: now - 30 * HOUR,
                why: "Shall I go on?".to_owned(),
                declared,
            }),
            ..UiAgent::default()
        };
        let snapshot = Snapshot {
            agents: vec![
                waits("guess", false),
                waits("said", true),
                waits("lost", false),
            ],
            ..Snapshot::default()
        };
        let back = std::collections::BTreeMap::new();
        let found = old_guesses(&practices, &snapshot, &back, (now, GUESSED_WAIT_OLD_MS));
        (found.into_iter())
            .map(|(old, verdict)| (old.session, verdict))
            .collect()
    }

    #[test]
    fn an_old_guess_is_set_aside_only_where_the_person_chose_that_volee_does() {
        // An agent in a project volee does not know is never looked after by
        // itself: proposed at most.
        let guess = |verdict| {
            let lost = if verdict == Verdict::Do {
                Verdict::Propose
            } else {
                verdict
            };
            vec![("guess".to_owned(), verdict), ("lost".to_owned(), lost)]
        };
        // Nobody answered, and never: every wait stays where it is.
        assert_eq!(round_under("return {}"), guess(Verdict::Nothing));
        assert_eq!(
            round_under(r#"return { practice = "never" }"#),
            guess(Verdict::Nothing)
        );
        // Proposed: an advice, and nothing done before its yes.
        assert_eq!(
            round_under(r#"return { practice = "propose" }"#),
            guess(Verdict::Propose)
        );
        // Only "volee looks after it" does it, and never what an agent said itself.
        assert_eq!(
            round_under(r#"return { practice = "look_after" }"#),
            guess(Verdict::Do)
        );
    }

    #[test]
    fn a_trial_lowers_a_value_and_nothing_else_changes_it() {
        assert_eq!(Values::read(|_| None), Values::default());
        assert_eq!(Values::default().guessed_wait_old_ms, 24 * 60 * 60 * 1000);
        let lowered =
            Values::read(|name| (name == "VOLEE_GUESSED_WAIT_OLD_SECS").then(|| " 30 ".to_owned()));
        assert_eq!(lowered.guessed_wait_old_ms, 30_000);
        assert_eq!(lowered.close_after_ms, 10 * 60 * 1000);
        let both = Values::read(|_| Some("5".to_owned()));
        assert_eq!(
            (both.guessed_wait_old_ms, both.close_after_ms),
            (5_000, 10_000)
        );
        // A mission is never closed the moment it ends: the delay has a floor.
        let none = Values::read(|name| (name == "VOLEE_CLOSE_AFTER_SECS").then(|| "0".to_owned()));
        assert_eq!(none.close_after_ms, 10_000);
        let wrong = Values::read(|_| Some("soon".to_owned()));
        assert_eq!(wrong, Values::default());
    }

    #[test]
    fn what_is_due_is_looked_at_on_time() {
        let secs = Duration::from_secs;
        assert_eq!(pause(None, 5_000), LOOK);
        assert_eq!(pause(Some(25_000), 5_000), secs(20));
        assert_eq!(pause(Some(500_000), 5_000), LOOK);
        assert_eq!(pause(Some(1_000), 5_000), secs(0));
    }
}
