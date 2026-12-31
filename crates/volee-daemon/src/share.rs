//! The machine agents share (ADR 0079, 5.16): how many whole test runs volee
//! sees at once, and the next action of a mission that waits while they are
//! too many.
//!
//! What volee holds is only its own: the moment it gives the next action to an
//! agent that rests (ADR 0061). A command an agent runs is the agent's: none is
//! delayed, refused or stopped, and no hook answer waits for this. So the count
//! is a fact that is shown, and the hold changes who starts first, never how
//! long a run takes.
//!
//! A hold is in memory only. It ends when a run ends, when the runs cannot be
//! counted, when the daemon starts again, when the person lets it go, and after
//! [`HOLD_MAX_MS`] whatever happens.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use volee_proto::act::Acted;
use volee_proto::records::LaunchRecord;
use volee_proto::share::{Held, LetGo, Machine, runs_say};
use volee_proto::ui::{DroneSource, Snapshot};
use volee_proto::work::Asker;

use crate::error::DaemonError;
use crate::server::Shared;

#[cfg(test)]
mod tests;

/// `heavy_at_once`: from how many whole runs seen at once the next action of a
/// mission waits. The default; the person's own is `share.at_once`.
pub(crate) const HEAVY_AT_ONCE: u32 = 2;

/// `hold_max`: the longest a next action waits, whatever runs.
pub(crate) const HOLD_MAX_MS: i64 = 15 * 60 * 1000;

/// From how many runs the count is said at all: one agent alone sees nothing.
const SHOWN_FROM: u32 = 2;

/// With an order, one action goes on at a time: the next one this long after.
const ONE_BY_ONE_MS: i64 = 60 * 1000;

/// Who goes first when a run ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum First {
    /// Nobody: every held action goes on together.
    #[default]
    Nobody,
    /// The person says who, with the key: nothing goes on by itself before
    /// the longest hold.
    ByHand,
    /// The mission with the fewest actions left, then one more every minute.
    Nearest,
}

/// The named values of the practice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Values {
    /// From how many whole runs a next action waits; 0 holds nothing.
    pub(crate) at_once: u32,
    /// The longest hold.
    pub(crate) hold_max_ms: i64,
    /// Who goes first.
    pub(crate) first: First,
}

impl Default for Values {
    fn default() -> Self {
        Self {
            at_once: HEAVY_AT_ONCE,
            hold_max_ms: HOLD_MAX_MS,
            first: First::Nobody,
        }
    }
}

impl Values {
    /// What `config.lua` says, and what a trial lowers through the environment
    /// of the daemon: `VOLEE_SHARE_HOLD_SECS`, never above [`HOLD_MAX_MS`].
    pub(crate) fn read(
        config: volee_config::Share,
        variable: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let lowered = variable("VOLEE_SHARE_HOLD_SECS")
            .and_then(|seconds| seconds.trim().parse::<i64>().ok())
            .map(|seconds| seconds.saturating_mul(1_000))
            .filter(|ms| (0..=HOLD_MAX_MS).contains(ms));
        Self {
            at_once: config.at_once,
            hold_max_ms: lowered.unwrap_or(HOLD_MAX_MS),
            first: match config.first {
                volee_config::First::Nobody => First::Nobody,
                volee_config::First::ByHand => First::ByHand,
                volee_config::First::Nearest => First::Nearest,
            },
        }
    }
}

/// How many whole test runs the agents volee knows run now, as their hooks
/// said: a command an agent waits for, not ended, whose line launches every
/// test. `None` when the picture itself is in doubt. There may be more: a
/// wrapper, a command in the background or another terminal is not counted.
pub(crate) fn runs(snapshot: &Snapshot) -> Option<u32> {
    if snapshot.error.is_some() || snapshot.updated_at.is_none() {
        return None;
    }
    let agents = snapshot.agents.iter().filter(|agent| agent.alive);
    let whole = agents
        .flat_map(|agent| &agent.drones)
        .filter(|drone| drone.source == DroneSource::Command && drone.ended_at.is_none())
        .filter_map(|drone| drone.command.as_deref())
        .filter(|command| is_whole(command))
        .count();
    Some(u32::try_from(whole).unwrap_or(u32::MAX))
}

/// Whether `command` launches every test of a project, whatever it does with
/// what they print: where their output goes changes nothing of what runs.
fn is_whole(command: &str) -> bool {
    let line = command.replace("2>&1", " ").replace("2>/dev/null", " ");
    crate::test_run::of(&line).is_some_and(|tests| tests.every)
}

/// Why a held action goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// A run ended: they are fewer than the value.
    Ended,
    /// It is its turn: its mission has the fewest actions left.
    Turn,
    /// It waited the longest volee holds.
    Bound,
    /// The runs cannot be counted any more.
    Unknown,
    /// The setting no longer asks for a hold there.
    Setting,
    /// The person let it go.
    Person,
}

impl Why {
    fn says(self, values: &Values) -> String {
        match self {
            Self::Ended => "a whole test run ended".to_owned(),
            Self::Turn => "it is its turn: its mission has the fewest actions left".to_owned(),
            Self::Bound => format!(
                "it waited {}, the longest volee holds one",
                lasted(values.hold_max_ms)
            ),
            Self::Unknown => "volee cannot count the runs any more".to_owned(),
            Self::Setting => "the setting no longer holds it there".to_owned(),
            Self::Person => "you let it go".to_owned(),
        }
    }
}

/// `15 min`, `40 s`.
pub(crate) fn lasted(ms: i64) -> String {
    let seconds = ms.max(0) / 1_000;
    if seconds >= 60 {
        format!("{} min", seconds / 60)
    } else {
        format!("{seconds} s")
    }
}

/// What the keeper does with a next action it would give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Keep {
    /// Give it.
    Go,
    /// It waits already.
    Held,
    /// It waits from now, with this many runs seen.
    New(u32),
}

/// What is known now. Pure: every time is given.
#[derive(Debug, Default)]
pub(crate) struct State {
    /// The whole runs seen; `None` when they cannot be counted.
    runs: Option<u32>,
    /// Since when they are several.
    many_since: Option<i64>,
    /// The missions where the person chose that volee holds.
    chosen: HashSet<String>,
    /// Those they said yes for, while the runs are that many.
    yes: HashSet<String>,
    /// The actions left, by mission, for the order.
    left: HashMap<String, usize>,
    /// What waits, the oldest first.
    held: Vec<Held>,
    /// What was let go while the runs were too many: not held again.
    passed: HashSet<(String, u32)>,
    /// The missions whose action started among too many runs with no hold
    /// chosen, and since when: what an advice may say.
    passing: BTreeMap<String, i64>,
    /// When the last one went on in its turn.
    turn_at: Option<i64>,
    /// The missions an action of which waited to the bound among the runs of
    /// now. A run whose end volee never saw (a call cut short, a hook lost
    /// while the daemon was down) is counted for ever, and no value says how
    /// long the tests of a project may take: such runs cost a mission one
    /// wait, not one for each of its actions.
    bound: HashSet<String>,
    /// What went on and was not written in the Journal yet.
    gone: Vec<(Held, Why)>,
}

impl State {
    fn over(&self, values: &Values) -> bool {
        values.at_once > 0 && self.runs.is_some_and(|runs| runs >= values.at_once)
    }

    /// Notes what was counted.
    pub(crate) fn look(&mut self, runs: Option<u32>, now: i64) {
        self.runs = runs;
        if runs.is_some_and(|runs| runs >= SHOWN_FROM) {
            self.many_since.get_or_insert(now);
        } else {
            self.many_since = None;
        }
    }

    /// Whether the next action `action` of `mission`, which an agent that
    /// rests would get now, waits. In doubt it goes.
    pub(crate) fn keep(&mut self, values: &Values, mission: &str, action: u32, now: i64) -> Keep {
        let is_it = |held: &Held| held.mission == mission && held.action == action;
        if self.held.iter().any(is_it) {
            return Keep::Held;
        }
        let (true, Some(runs)) = (self.over(values), self.runs) else {
            return Keep::Go;
        };
        if self.passed.contains(&(mission.to_owned(), action)) || self.bound.contains(mission) {
            return Keep::Go;
        }
        if !self.chosen.contains(mission) && !self.yes.contains(mission) {
            self.passing.entry(mission.to_owned()).or_insert(now);
            return Keep::Go;
        }
        self.held.push(Held {
            mission: mission.to_owned(),
            action,
            since: now,
            until: now.saturating_add(values.hold_max_ms),
            runs,
        });
        Keep::New(runs)
    }

    /// Judges what goes on now and keeps it for the Journal. Whoever reads a
    /// hold calls it first, the keeper and the picture alike: the round that
    /// writes the Journal may come minutes later.
    fn settle(&mut self, values: &Values, now: i64) {
        let gone = self.release(values, now);
        self.gone.extend(gone);
    }

    /// What goes on now, and why.
    pub(crate) fn release(&mut self, values: &Values, now: i64) -> Vec<(Held, Why)> {
        let mut gone = Vec::new();
        let mut take = |held: &mut Vec<Held>, why: Why, which: &dyn Fn(&Held) -> bool| {
            let (out, stay): (Vec<_>, Vec<_>) = held.drain(..).partition(which);
            *held = stay;
            gone.extend(out.into_iter().map(|held| (held, why)));
        };
        if self.runs.is_none() {
            take(&mut self.held, Why::Unknown, &|_| true);
            // A yes was for the runs of then, and nobody knows them any more.
            self.passed.clear();
            self.passing.clear();
            self.bound.clear();
            self.yes.clear();
            return gone;
        }
        let over = self.over(values);
        if !over {
            self.passed.clear();
            self.passing.clear();
            self.bound.clear();
        }
        take(&mut self.held, Why::Bound, &|held| now >= held.until);
        let (chosen, yes) = (&self.chosen, &self.yes);
        take(&mut self.held, Why::Setting, &|held| {
            !chosen.contains(&held.mission) && !yes.contains(&held.mission)
        });
        if !over {
            match values.first {
                First::Nobody => take(&mut self.held, Why::Ended, &|_| true),
                First::ByHand => {}
                First::Nearest => {
                    let due = self.turn_at.is_none_or(|at| now - at >= ONE_BY_ONE_MS);
                    let left = |held: &Held| self.left.get(&held.mission).copied();
                    let first = self.held.iter().min_by_key(|held| {
                        (left(held).unwrap_or(usize::MAX), held.since, held.action)
                    });
                    if let Some(first) = first.filter(|_| due).cloned() {
                        take(&mut self.held, Why::Turn, &|held| *held == first);
                        self.turn_at = Some(now);
                    }
                }
            }
            let held = &self.held;
            self.yes
                .retain(|mission| held.iter().any(|held| held.mission == *mission));
        }
        for (held, why) in &gone {
            self.passed.insert((held.mission.clone(), held.action));
            if *why == Why::Bound {
                self.bound.insert(held.mission.clone());
            }
        }
        gone
    }

    /// The person lets the actions of `mission` go, or all of them.
    pub(crate) fn let_go(&mut self, mission: Option<&str>) -> Vec<Held> {
        let (gone, stay): (Vec<_>, Vec<_>) = self
            .held
            .drain(..)
            .partition(|held| mission.is_none_or(|mission| held.mission == mission));
        self.held = stay;
        for held in &gone {
            self.passed.insert((held.mission.clone(), held.action));
        }
        gone
    }

    /// What an interface shows: nothing under two runs with nothing held.
    pub(crate) fn view(&self) -> Option<Machine> {
        let runs = self.runs.unwrap_or(0);
        (runs >= SHOWN_FROM || !self.held.is_empty()).then(|| Machine {
            runs,
            since: self.many_since,
            held: self.held.clone(),
        })
    }
}

/// What the keeper writes in the Journal when an action starts to wait.
fn held_says(values: &Values, goal: &str, action: u32, runs: u32) -> String {
    format!(
        "its next action (#{action}, {goal}) waits: {}. It goes on when one ends, and after {} \
         at most; U in volee lets it go now. No command is delayed or stopped. To stop this: \
         the settings (,), good practice",
        runs_say(runs),
        lasted(values.hold_max_ms),
    )
}

/// The state of the daemon, and its lock.
#[derive(Debug, Default)]
pub(crate) struct Share {
    values: Mutex<Values>,
    state: Mutex<State>,
}

impl Share {
    pub(crate) fn new(values: Values) -> Self {
        Self {
            values: Mutex::new(values),
            state: Mutex::default(),
        }
    }

    /// The named values, as `config.lua` said them last.
    pub(crate) fn values(&self) -> Values {
        *(self.values.lock()).unwrap_or_else(PoisonError::into_inner)
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        // Plain values, never left half-written.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts the runs of a picture that was just built, and says what it shows.
    pub(crate) fn look(&self, snapshot: &Snapshot, now: i64) -> Option<Box<Machine>> {
        let values = self.values();
        let mut state = self.state();
        state.look(runs(snapshot), now);
        state.settle(&values, now);
        state.view().map(Box::new)
    }

    /// Whether the keeper leaves the action `id` of `mission` where it is, and
    /// what the Journal says the first time. One the person started themselves
    /// is never held: their word is an order.
    pub(crate) fn holds(
        &self,
        mission: &LaunchRecord,
        id: u32,
        now: i64,
    ) -> (bool, Option<String>) {
        let Some(name) = mission.mission.as_deref() else {
            return (false, None);
        };
        let Some(action) = mission.actions.iter().find(|action| action.id == id) else {
            return (false, None);
        };
        if action.started_by.as_ref().is_some_and(Asker::is_person) {
            return (false, None);
        }
        let values = self.values();
        let mut state = self.state();
        state.settle(&values, now);
        match state.keep(&values, name, id, now) {
            Keep::Go => (false, None),
            Keep::Held => (true, None),
            Keep::New(runs) => {
                let goal = volee_proto::work::one_line(&action.goal);
                (true, Some(held_says(&values, &goal, id, runs)))
            }
        }
    }

    /// What `config.lua` says now.
    /// The longest hold is not of that file: it stays as it was read at the
    /// start.
    pub(crate) fn set(&self, config: volee_config::Share) {
        let mut values = (self.values.lock()).unwrap_or_else(PoisonError::into_inner);
        *values = Values {
            hold_max_ms: values.hold_max_ms,
            ..Values::read(config, |_| None)
        };
    }

    /// Where the person chose a hold, and what is left of each mission.
    pub(crate) fn choose(&self, chosen: HashSet<String>, left: HashMap<String, usize>) {
        let mut state = self.state();
        (state.chosen, state.left) = (chosen, left);
    }

    /// What went on since the last call, for the Journal.
    pub(crate) fn release(&self, now: i64) -> Vec<(Held, String)> {
        let values = self.values();
        let mut state = self.state();
        state.settle(&values, now);
        let gone = std::mem::take(&mut state.gone);
        gone.into_iter()
            .map(|(held, why)| (held, why.says(&values)))
            .collect()
    }

    /// The missions an advice may be about, the runs seen and since when.
    pub(crate) fn passing(&self) -> Vec<(String, u32, i64)> {
        let state = self.state();
        let runs = state.runs.unwrap_or(0);
        let all = state.passing.iter();
        all.map(|(mission, at)| (mission.clone(), runs, *at))
            .collect()
    }

    /// The yes of the person to the advice: the next actions of `mission` wait
    /// while the runs are that many.
    pub(crate) fn say_yes(&self, mission: &str) -> Result<String, String> {
        let mut state = self.state();
        let values = self.values();
        if !state.over(&values) {
            return Err("the runs are fewer now: nothing is held".to_owned());
        }
        state.yes.insert(mission.to_owned());
        state.passing.remove(mission);
        Ok(format!(
            "the next actions of {mission} wait while the whole runs are that many, {} at most \
             each; U lets one go",
            lasted(values.hold_max_ms)
        ))
    }
}

/// `share.let_go`: the person lets a held action go on. Never an agent.
pub(crate) async fn let_go(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: LetGo,
) -> Result<Acted, DaemonError> {
    let no = |message: String| Acted { ok: false, message };
    if let Err(why) = crate::practice::by(shared, peer).await {
        return Ok(no(why));
    }
    let gone = shared.share.state().let_go(params.mission.as_deref());
    if gone.is_empty() {
        return Ok(no("no action waits there: nothing was held".to_owned()));
    }
    let actions = shared.services.get().and_then(|all| all.actions.as_ref());
    if let Some(actions) = actions {
        for held in &gone {
            let why = Why::Person.says(&shared.share.values());
            let said = format!("its action #{} goes on: {why}", held.action);
            actions.note(&note(&held.mission, &said, shared.now()));
        }
    }
    if let Some(ui) = shared.ui.get() {
        ui.look_again();
    }
    let missions: Vec<&str> = gone.iter().map(|held| held.mission.as_str()).collect();
    Ok(Acted {
        ok: true,
        message: format!("let go: the next action of {}", missions.join(", ")),
    })
}

/// A line of the Journal about an action of `mission`.
pub(crate) fn note<'a>(
    mission: &'a str,
    message: &'a str,
    at: i64,
) -> volee_store::NewJournalEntry<'a> {
    volee_store::NewJournalEntry {
        at,
        repo: "",
        branch: mission,
        tip: "",
        kind: "action",
        ok: true,
        automatic: true,
        message,
    }
}
