//! The rule of the limit (ADR 0094, point 6), pure: every time and every setting is given.

use std::collections::{HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use volee_core::practice::Verdict;
use volee_proto::limit::{HeldStart, Limit, Near, Read, Seen, Window};

/// A reading nobody confirmed for this long is said to be old. A default, not measured.
const OLD_MS: i64 = 30 * 60 * 1000;

/// Two times of a reset this close are of the same window.
const SAME_RESET_MS: i64 = 10 * 60 * 1000;

/// The longest what is next waits after a stop by the limit with no share known: the
/// length of the shorter window.
const STOPPED_MS: i64 = 5 * 60 * 60 * 1000;

/// After the reset, one goes on at a time: the next one this long after.
pub(super) const ONE_BY_ONE_MS: i64 = 60 * 1000;

/// A start nobody asked about for this long is no longer wanted: its action was dropped,
/// or whoever waited for it is gone. They ask far more often.
const FORGOTTEN_MS: i64 = 15 * 60 * 1000;

/// How many answers are remembered, to know one that is said again.
const MARKS: usize = 256;

/// What makes the limit near.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Cause {
    FiveHour,
    SevenDay,
    /// An agent was stopped by the limit, and no share is known.
    Stopped,
}

/// The limit came near once: until `resets_at`, it is the same time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Crossing {
    pub(super) cause: Cause,
    pub(super) resets_at: i64,
}

impl Crossing {
    fn is(&self, other: &Self) -> bool {
        self.cause == other.cause && (self.resets_at - other.resets_at).abs() <= SAME_RESET_MS
    }
}

/// What stays over a restart of the daemon.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Kept {
    read: Option<Read>,
    marks: VecDeque<u64>,
    /// The times it came near that last.
    crossings: Vec<Crossing>,
    /// Those the person said yes to the pause for.
    yes: Vec<Crossing>,
    /// Those they let everything go for.
    let_go: Vec<Crossing>,
}

/// Why something goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// The limit is not near any more, and it is its turn.
    Turn,
    /// The setting no longer holds it.
    Setting,
    /// The person let it go.
    Person,
}

impl Why {
    pub(super) const fn says(self) -> &'static str {
        match self {
            Self::Turn => "the limit is not near any more, and it is its turn",
            Self::Setting => "the setting no longer holds it there",
            Self::Person => "you let it go",
        }
    }
}

/// What is done with a start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keep {
    Go,
    /// It waits already.
    Held,
    /// It waits from now.
    New,
}

/// What tells a start from another.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Start {
    Action(String, u32),
    Launch(String),
}

#[derive(Clone, Debug)]
struct Waits {
    start: Start,
    verdict: Verdict,
    shown: HeldStart,
    asked_at: i64,
}

#[derive(Debug, Default)]
pub(super) struct State {
    /// `quota_near`, in percent.
    near: u8,
    /// This daemon's own account.
    account: Option<u64>,
    kept: Kept,
    dirty: bool,
    /// Since when an agent is stopped by the limit, the first of them.
    stopped: Option<i64>,
    held: Vec<Waits>,
    /// What went on, and is not held again for the same crossing.
    passed: HashSet<Start>,
    turn_at: Option<i64>,
    gone: Vec<(HeldStart, Why)>,
}

const fn live(window: Option<Window>, now: i64) -> Option<Window> {
    match window {
        Some(window) if window.resets_at > now => Some(window),
        _ => None,
    }
}

impl State {
    pub(super) fn new(near: u8, account: Option<u64>, kept: Kept) -> Self {
        Self {
            near,
            account,
            kept,
            ..Self::default()
        }
    }

    pub(super) const fn set_near(&mut self, near: u8) {
        self.near = near;
    }

    /// What is to be written, when it changed since the last call.
    pub(super) fn take_changed(&mut self) -> Option<Kept> {
        std::mem::take(&mut self.dirty).then(|| self.kept.clone())
    }

    /// Takes what an agent said. `false` when it teaches nothing: it is of another
    /// account, the line of an old answer ran again, or the windows are over.
    pub(super) fn seen(&mut self, seen: &Seen, now: i64) -> bool {
        if self.account != Some(seen.account) {
            return false;
        }
        if let Some(mark) = seen.mark {
            if self.kept.marks.contains(&mark) {
                return false;
            }
            self.kept.marks.push_back(mark);
            if self.kept.marks.len() > MARKS {
                self.kept.marks.pop_front();
            }
        }
        let before = self.read(now);
        // A window that starts again before the one known is an earlier one.
        let newer = |said: Option<Window>, known: Option<Window>| {
            live(said, now).filter(|said| {
                known.is_none_or(|known| said.resets_at >= known.resets_at - SAME_RESET_MS)
            })
        };
        let known = before.unwrap_or_default();
        let five_hour = newer(seen.five_hour, known.five_hour);
        let seven_day = newer(seen.seven_day, known.seven_day);
        if five_hour.is_none() && seven_day.is_none() {
            return false;
        }
        self.kept.read = Some(Read {
            at: now,
            old: false,
            five_hour: five_hour.or(known.five_hour),
            seven_day: seven_day.or(known.seven_day),
        });
        self.dirty = true;
        self.cross(now);
        true
    }

    /// The last reading, without what started again since; `None` when nothing is left.
    pub(super) fn read(&self, now: i64) -> Option<Read> {
        let read = self.kept.read?;
        let (five_hour, seven_day) = (live(read.five_hour, now), live(read.seven_day, now));
        (five_hour.is_some() || seven_day.is_some()).then_some(Read {
            old: now - read.at >= OLD_MS,
            five_hour,
            seven_day,
            ..read
        })
    }

    /// Since when an agent is stopped by the limit; `None` when none is.
    pub(super) fn stopped(&mut self, since: Option<i64>, now: i64) {
        self.stopped = since;
        self.cross(now);
    }

    /// Judges what is near now.
    fn cross(&mut self, now: i64) {
        let mut found = Vec::new();
        if let Some(read) = self.read(now) {
            let both = [
                (Cause::FiveHour, read.five_hour),
                (Cause::SevenDay, read.seven_day),
            ];
            for (cause, window) in both {
                if let Some(window) = window.filter(|window| window.used >= self.near) {
                    let resets_at = window.resets_at;
                    found.push(Crossing { cause, resets_at });
                }
            }
        } else if let Some(since) = self.stopped.filter(|since| now - since < STOPPED_MS) {
            found.push(Crossing {
                cause: Cause::Stopped,
                resets_at: since + STOPPED_MS,
            });
        }
        let known = &self.kept.crossings;
        if found.iter().any(|one| !known.iter().any(|it| it.is(one))) {
            self.passed.clear();
        }
        // The same one keeps the time it was first said with: it names its advice.
        let now: Vec<Crossing> = found
            .into_iter()
            .map(|one| known.iter().find(|it| it.is(&one)).copied().unwrap_or(one))
            .collect();
        if now != self.kept.crossings {
            self.kept.yes.retain(|one| now.contains(one));
            self.kept.let_go.retain(|one| now.contains(one));
            self.kept.crossings = now;
            self.dirty = true;
        }
    }

    /// What is near and what the person did not let go, the last to end.
    pub(super) fn crossing(&self) -> Option<Crossing> {
        let all = self.kept.crossings.iter();
        all.filter(|one| !self.kept.let_go.contains(one))
            .max_by_key(|one| one.resets_at)
            .copied()
    }

    /// Whether the pause of what is near was agreed to.
    pub(super) fn agreed(&self) -> bool {
        self.crossing()
            .is_some_and(|one| self.kept.yes.contains(&one))
    }

    /// Until when a start waits where the setting says `verdict`.
    fn holding(&self, verdict: Verdict) -> Option<i64> {
        let holds = |one: &&Crossing| match verdict {
            Verdict::Nothing => false,
            Verdict::Do => true,
            Verdict::Propose => self.kept.yes.contains(one),
        };
        let all = self.kept.crossings.iter();
        all.filter(|one| !self.kept.let_go.contains(one))
            .filter(holds)
            .map(|one| one.resets_at)
            .max()
    }

    /// Whether `start` waits, where the setting says `verdict`. `shown`: how it is said.
    pub(super) fn keep(
        &mut self,
        start: Start,
        verdict: Verdict,
        shown: HeldStart,
        now: i64,
    ) -> Keep {
        if let Some(held) = self.held.iter_mut().find(|held| held.start == start) {
            held.verdict = verdict;
            held.asked_at = now;
        }
        self.settle(now);
        if self.held.iter().any(|held| held.start == start) {
            return Keep::Held;
        }
        if self.passed.contains(&start) {
            return Keep::Go;
        }
        // After the reset, what comes now waits behind what waited: not all at once.
        let behind = self.holding(Verdict::Do).is_none() && !self.held.is_empty();
        let until = match self.holding(verdict) {
            Some(until) => until,
            None if behind && verdict != Verdict::Nothing => now,
            None => return Keep::Go,
        };
        self.held.push(Waits {
            start,
            verdict,
            shown: HeldStart {
                since: now,
                until,
                ..shown
            },
            asked_at: now,
        });
        Keep::New
    }

    /// Lets go what does not wait any more.
    pub(super) fn settle(&mut self, now: i64) {
        self.cross(now);
        self.held.retain(|held| now - held.asked_at < FORGOTTEN_MS);
        let ends: Vec<Option<i64>> = (self.held.iter())
            .map(|held| self.holding(held.verdict))
            .collect();
        for (held, until) in self.held.iter_mut().zip(&ends) {
            // Another window may have come near since.
            if let Some(until) = until {
                held.shown.until = *until;
            } else {
                held.shown.until = held.shown.until.min(now);
            }
        }
        let over = |held: &Waits| held.verdict == Verdict::Nothing;
        while let Some(at) = self.held.iter().position(over) {
            self.goes(at, Why::Setting);
        }
        // In the order they came: the first that nothing holds.
        let due = self.turn_at.is_none_or(|at| now - at >= ONE_BY_ONE_MS);
        let free = (self.held.iter()).position(|held| self.holding(held.verdict).is_none());
        if let Some(at) = free.filter(|_| due) {
            self.goes(at, Why::Turn);
            self.turn_at = Some(now);
        }
    }

    fn goes(&mut self, at: usize, why: Why) {
        let held = self.held.remove(at);
        self.passed.insert(held.start);
        self.gone.push((held.shown, why));
    }

    /// What went on since the last call, for the Journal.
    pub(super) fn gone(&mut self) -> Vec<(HeldStart, Why)> {
        std::mem::take(&mut self.gone)
    }

    /// The person agrees to the pause. `false` when nothing is near any more.
    pub(super) fn say_yes(&mut self, now: i64) -> bool {
        self.cross(now);
        for one in &self.kept.crossings {
            if !self.kept.yes.contains(one) {
                self.kept.yes.push(*one);
                self.dirty = true;
            }
        }
        !self.kept.crossings.is_empty()
    }

    /// The person lets go what waits of `mission`, or everything: nothing waits then until
    /// a window comes near again. How many went, and whether the pause itself ended.
    pub(super) fn let_go(&mut self, mission: Option<&str>, now: i64) -> (usize, bool) {
        self.cross(now);
        let mut went = 0;
        let is_its = |held: &Waits| mission.is_none() || held.shown.mission.as_deref() == mission;
        while let Some(at) = self.held.iter().position(is_its) {
            self.goes(at, Why::Person);
            went += 1;
        }
        let ends = mission.is_none() && self.crossing().is_some();
        if ends {
            self.kept.let_go.clone_from(&self.kept.crossings);
            self.dirty = true;
        }
        (went, ends)
    }

    /// What `one` is, in words.
    pub(super) fn seen_says(&self, one: Crossing, now: i64) -> String {
        let read = self.read(now).unwrap_or_default();
        let used = |window: Option<Window>| window.unwrap_or_default().used;
        match one.cause {
            Cause::FiveHour => format!("{} % of the 5 hours is used", used(read.five_hour)),
            Cause::SevenDay => format!("{} % of the week is used", used(read.seven_day)),
            Cause::Stopped => {
                "an agent was stopped by the limit, and the share used is unknown".to_owned()
            }
        }
    }

    pub(super) fn view(&mut self, now: i64) -> Limit {
        self.settle(now);
        let all = self.kept.crossings.iter().max_by_key(|one| one.resets_at);
        let near = self.crossing().or_else(|| all.copied());
        Limit {
            read: self.read(now),
            unknown: None,
            near: near.map(|one| Near {
                seen: self.seen_says(one, now),
                until: one.resets_at,
                let_go: self.crossing().is_none(),
            }),
            held: self.held.iter().map(|held| held.shown.clone()).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60 * 1000;
    const HOUR: i64 = 60 * MIN;
    const NOW: i64 = 1_000 * HOUR;
    /// When the window of five hours, then the one of the week, starts again.
    const RESET: i64 = NOW + HOUR;
    const WEEK: i64 = NOW + 50 * HOUR;

    fn says(mark: u64, five: u8, week: u8) -> Seen {
        let window = |used, resets_at| Some(Window { used, resets_at });
        Seen {
            account: 1,
            mark: Some(mark),
            five_hour: window(five, RESET),
            seven_day: window(week, WEEK),
        }
    }

    fn state() -> State {
        State::new(80, Some(1), Kept::default())
    }

    fn ask(state: &mut State, id: u32, verdict: Verdict, now: i64) -> Keep {
        let shown = HeldStart {
            mission: Some(format!("m{id}")),
            action: Some(id),
            ..HeldStart::default()
        };
        state.keep(Start::Action(format!("m{id}"), id), verdict, shown, now)
    }

    fn used(state: &State, now: i64) -> Option<(Option<u8>, Option<u8>)> {
        let of = |window: Option<Window>| window.map(|window| window.used);
        let read = state.read(now)?;
        Some((of(read.five_hour), of(read.seven_day)))
    }

    #[test]
    fn the_newest_reading_counts_and_what_teaches_nothing_does_not() {
        let mut state = state();
        assert_eq!(used(&state, NOW), None);
        assert!(state.seen(&says(1, 10, 5), NOW));
        assert!(state.seen(&says(2, 12, 6), NOW + MIN));
        // The line of an old answer runs again when somebody attaches.
        assert!(!state.seen(&says(1, 10, 5), NOW + 2 * MIN));
        // Another account is never mixed with this one.
        let other = Seen {
            account: 2,
            ..says(3, 99, 99)
        };
        assert!(!state.seen(&other, NOW + 2 * MIN));
        // Nor is the window before, which an agent that slept still says.
        let mut before = says(4, 95, 7);
        before.five_hour = Some(Window {
            used: 95,
            resets_at: RESET - 50 * MIN,
        });
        assert!(state.seen(&before, NOW + 3 * MIN));
        assert_eq!(used(&state, NOW + 3 * MIN), Some((Some(12), Some(7))));
        assert_eq!(state.read(NOW + 3 * MIN).unwrap().at, NOW + 3 * MIN);
    }

    #[test]
    fn a_reading_grows_old_and_ends_with_its_window() {
        let mut state = state();
        state.seen(&says(1, 10, 5), NOW);
        assert!(!state.read(NOW + 29 * MIN).unwrap().old);
        assert!(state.read(NOW + 30 * MIN).unwrap().old);
        assert_eq!(used(&state, RESET), Some((None, Some(5))));
        assert_eq!(used(&state, WEEK), None);
        // A reading of windows that are over is none.
        assert!(!state.seen(&says(2, 90, 90), WEEK));
    }

    #[test]
    fn an_unknown_account_reads_nothing() {
        let mut state = State::new(80, None, Kept::default());
        assert!(!state.seen(&says(1, 90, 5), NOW));
    }

    #[test]
    fn from_eighty_percent_what_is_next_waits_where_the_setting_says_so() {
        let mut state = state();
        state.seen(&says(1, 79, 5), NOW);
        assert_eq!(ask(&mut state, 1, Verdict::Do, NOW), Keep::Go);
        state.seen(&says(2, 81, 5), NOW);
        assert_eq!(ask(&mut state, 2, Verdict::Nothing, NOW), Keep::Go);
        assert_eq!(ask(&mut state, 3, Verdict::Propose, NOW), Keep::Go);
        assert_eq!(ask(&mut state, 4, Verdict::Do, NOW), Keep::New);
        assert_eq!(ask(&mut state, 4, Verdict::Do, NOW), Keep::Held);
        // A yes to the advice holds the others too, and never where it is "never".
        assert!(state.say_yes(NOW));
        assert_eq!(ask(&mut state, 3, Verdict::Propose, NOW), Keep::New);
        assert_eq!(ask(&mut state, 2, Verdict::Nothing, NOW), Keep::Go);
        let view = state.view(NOW);
        assert_eq!(view.held.len(), 2);
        let near = view.near.unwrap();
        assert_eq!(near.seen, "81 % of the 5 hours is used");
        assert_eq!((near.until, view.held[0].until), (RESET, RESET));
    }

    #[test]
    fn either_window_counts_and_the_last_to_end_says_until_when() {
        let mut state = state();
        state.seen(&says(1, 81, 85), NOW);
        ask(&mut state, 1, Verdict::Do, NOW);
        assert_eq!(state.view(NOW).held[0].until, WEEK);
        // The week comes near after the yes for the five hours: it is asked again.
        let mut state = self::state();
        state.seen(&says(1, 81, 5), NOW);
        state.say_yes(NOW);
        assert!(state.agreed());
        state.seen(&says(2, 82, 80), NOW);
        assert!(!state.agreed());
    }

    #[test]
    fn a_crossing_is_one_until_its_window_starts_again() {
        let mut state = state();
        state.seen(&says(1, 81, 5), NOW);
        let first = state.crossing().unwrap();
        let mut later = says(2, 90, 5);
        later.five_hour = Some(Window {
            used: 90,
            resets_at: RESET + 1000,
        });
        state.seen(&later, NOW + MIN);
        assert_eq!(state.crossing(), Some(first));
        let mut next = says(3, 88, 5);
        next.five_hour = Some(Window {
            used: 88,
            resets_at: RESET + 5 * HOUR,
        });
        state.seen(&next, RESET + HOUR);
        assert_ne!(state.crossing().unwrap(), first);
    }

    #[test]
    fn after_the_reset_they_go_one_by_one_and_who_comes_then_waits_behind() {
        let mut state = state();
        state.seen(&says(1, 81, 5), NOW);
        for id in 1..=2 {
            assert_eq!(ask(&mut state, id, Verdict::Do, NOW), Keep::New);
        }
        for now in (NOW..RESET).step_by(10 * 60 * 1000) {
            for id in 1..=2 {
                assert_eq!(ask(&mut state, id, Verdict::Do, now), Keep::Held);
            }
        }
        assert_eq!(ask(&mut state, 1, Verdict::Do, RESET), Keep::Go);
        assert_eq!(ask(&mut state, 2, Verdict::Do, RESET), Keep::Held);
        assert_eq!(ask(&mut state, 3, Verdict::Do, RESET), Keep::New);
        assert!(state.view(RESET).held[1].until <= RESET);
        let second = RESET + ONE_BY_ONE_MS;
        assert_eq!(ask(&mut state, 3, Verdict::Do, second), Keep::Held);
        assert_eq!(ask(&mut state, 2, Verdict::Do, second), Keep::Go);
        let third = second + ONE_BY_ONE_MS;
        assert_eq!(ask(&mut state, 3, Verdict::Do, third), Keep::Go);
        assert_eq!(ask(&mut state, 4, Verdict::Do, third), Keep::Go);
        let whys: Vec<Why> = state.gone().into_iter().map(|(_, why)| why).collect();
        assert_eq!(whys, [Why::Turn; 3]);
    }

    #[test]
    fn what_the_person_lets_go_is_not_held_again_before_another_window() {
        let mut state = state();
        state.seen(&says(1, 81, 5), NOW);
        ask(&mut state, 1, Verdict::Do, NOW);
        ask(&mut state, 2, Verdict::Do, NOW);
        // One mission: the others still wait, and so does what comes.
        assert_eq!(state.let_go(Some("m1"), NOW), (1, false));
        assert_eq!(ask(&mut state, 1, Verdict::Do, NOW), Keep::Go);
        assert_eq!(ask(&mut state, 2, Verdict::Do, NOW), Keep::Held);
        assert_eq!(state.let_go(None, NOW), (1, true));
        assert_eq!(ask(&mut state, 3, Verdict::Do, NOW), Keep::Go);
        assert!(state.view(NOW).near.unwrap().let_go);
        assert_eq!(state.let_go(None, NOW), (0, false));
        // The week comes near: that is another one.
        state.seen(&says(2, 82, 80), NOW);
        assert_eq!(ask(&mut state, 4, Verdict::Do, NOW), Keep::New);
    }

    #[test]
    fn a_setting_changed_to_never_lets_go_at_once() {
        let mut state = state();
        state.seen(&says(1, 81, 5), NOW);
        ask(&mut state, 1, Verdict::Do, NOW);
        assert_eq!(ask(&mut state, 1, Verdict::Nothing, NOW), Keep::Go);
        assert_eq!(state.gone()[0].1, Why::Setting);
    }

    #[test]
    fn with_no_share_known_a_stop_by_the_limit_pauses_until_it_ends() {
        let mut state = state();
        state.stopped(Some(NOW), NOW);
        assert_eq!(ask(&mut state, 1, Verdict::Do, NOW), Keep::New);
        let near = state.view(NOW).near.unwrap();
        assert!(near.seen.contains("unknown"), "{}", near.seen);
        assert_eq!(near.until, NOW + STOPPED_MS);
        // The agent goes on: the limit is over.
        state.stopped(None, NOW + MIN);
        assert_eq!(ask(&mut state, 1, Verdict::Do, NOW + MIN), Keep::Go);
        // One stopped since yesterday says nothing of now.
        state.stopped(Some(NOW - 20 * HOUR), NOW);
        assert_eq!(state.crossing(), None);
        // A share that is known wins over the guess.
        state.seen(&says(1, 20, 5), NOW);
        state.stopped(Some(NOW), NOW);
        assert_eq!(state.crossing(), None);
    }

    #[test]
    fn a_restart_keeps_the_reading_and_what_the_person_said() {
        let mut state = state();
        state.seen(&says(1, 81, 5), NOW);
        state.let_go(None, NOW);
        let kept = state.take_changed().unwrap();
        assert_eq!(state.take_changed(), None);
        let text = serde_json::to_string(&kept).unwrap();
        let mut state = State::new(80, Some(1), serde_json::from_str(&text).unwrap());
        assert_eq!(ask(&mut state, 1, Verdict::Do, NOW), Keep::Go);
        assert!(!state.seen(&says(1, 81, 5), NOW));
    }

    #[test]
    fn what_nobody_asks_about_any_more_is_forgotten() {
        let mut state = state();
        state.seen(&says(1, 81, 5), NOW);
        ask(&mut state, 1, Verdict::Do, NOW);
        assert_eq!(state.view(NOW + FORGOTTEN_MS).held, []);
    }
}
