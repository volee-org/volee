//! What volee does by itself where the person chose so (ADR 0079): one look
//! every [`LOOK`] and at each change of the screen, and one round per practice.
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
//! that ends (`hand`), and the finished missions (`close`).
//!
//! Nothing here is one of the acts ADR 0079, section 2, lists: no work is
//! deleted, nothing is merged or published, and no agent that works is stopped.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::watch;
use volee_core::practice::{OLD_GUESSED_WAITS, Part, Place, Scope, Subject, Verdict, find};
use volee_proto::ui::Snapshot;

use crate::actions::Actions;
use crate::acts::now_ms;
use crate::missions::finished::CLOSE_AFTER_MS;
use crate::practice::Offer;
use crate::server::Shared;
use crate::support::blocking;
use crate::waits::old::{self, GUESSED_WAIT_OLD_MS, Old};

mod close;
mod hand;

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
            values.close_after_ms = after;
        }
        values
    }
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
    /// What the Journal has of the work that was not handed over, by agent.
    hands: Mutex<hand::Hands>,
    /// The agents whose work is looked at, by session, to take an advice back.
    handed: Mutex<HashSet<String>>,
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
        hands: Mutex::default(),
        handed: Mutex::default(),
    });
    loop {
        let round = Arc::clone(&service);
        if let Err(error) = blocking(move || round.round()).await {
            tracing::warn!(%error, "a look at what volee does by itself failed");
        }
        tokio::select! {
            changed = snapshots.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(LOOK) => {}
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

impl Service {
    fn round(&self) {
        let Some(snapshot) = snapshot_of(&self.shared) else {
            return;
        };
        self.old_waits(&snapshot);
        // Before the close: what is handed over no longer holds its mission open.
        self.left_work(&snapshot);
        self.finished_missions(&snapshot);
    }

    /// The guessed waits that grew old (ADR 0079, 5.13).
    fn old_waits(&self, snapshot: &Snapshot) {
        let Some(practice) = find(OLD_GUESSED_WAITS) else {
            return;
        };
        let Ok(store) = crate::ui::launch_store(&self.shared) else {
            return;
        };
        let practices = &self.shared.practice;
        let back = old::brought_back(&store);
        let now = now_ms();
        let mut offered = HashSet::new();
        for agent in &snapshot.agents {
            let brought = back.get(&agent.session_id).copied();
            let Some(Ok(old)) = old::judge(agent, brought, now, self.values.guessed_wait_old_ms)
            else {
                continue;
            };
            let place = Place {
                project: old.project.as_deref(),
                mission: old.mission.as_deref(),
            };
            let subject = Subject::Agent(old.session.clone());
            match (practices.stance(practice, Part::Act, &place, Some(&subject))).verdict {
                Verdict::Nothing => {}
                Verdict::Do => match forget(&self.shared, &old, self.values.guessed_wait_old_ms) {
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
            always: old.project.clone().map_or(Scope::All, Scope::Project),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            (5_000, 5_000)
        );
        let wrong = Values::read(|_| Some("soon".to_owned()));
        assert_eq!(wrong, Values::default());
    }
}
