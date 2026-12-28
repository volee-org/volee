//! A sound when an agent needs the person (ADR 0032).
//!
//! The daemon plays it, not the interface: it hears a question when no
//! interface is open, and the interface cannot know whether the person looks
//! at it. It plays at most one sound per change of the snapshot and one every
//! few seconds, and none for a request that is gone by the time the snapshot
//! is built: the first to answer, in the terminal or in volee, wins.
//!
//! The daemon has no chime unless its caller gives one, so that a test never
//! plays anything.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::Timelike as _;
use volee_config::QuietHours;
use volee_proto::ui::{Changes, Snapshot};
use volee_sound::{Kind, Settings};
use volee_store::Store;

use crate::calls::{self, Call, Seen};

/// The shortest time between two sounds: questions that come one after the
/// other are one sound, not a burst.
const GAP_MS: i64 = 3_000;
const MINUTE_MS: i64 = 60_000;
const DAY_MINUTES: i64 = 24 * 60;
/// How often the quiet hours are looked at again while they last: they may be
/// changed, and the clock may, in the night of a daylight saving change.
const LOOK_AGAIN_MS: i64 = 5 * MINUTE_MS;

type ReadSettings = Arc<dyn Fn() -> Settings + Send + Sync>;
type PlayKind = Arc<dyn Fn(Kind, &Settings) + Send + Sync>;

/// What the daemon plays with: where the settings come from, read afresh at
/// each sound so that a change applies without a restart, and what makes the
/// noise.
#[derive(Clone)]
pub struct Chime {
    settings: ReadSettings,
    play: PlayKind,
}

impl std::fmt::Debug for Chime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chime").finish_non_exhaustive()
    }
}

impl Chime {
    /// A chime that reads `settings` and calls `play` for each sound.
    pub fn new(
        settings: impl Fn() -> Settings + Send + Sync + 'static,
        play: impl Fn(Kind, &Settings) + Send + Sync + 'static,
    ) -> Self {
        Self {
            settings: Arc::new(settings),
            play: Arc::new(play),
        }
    }

    /// The system's: the player of the settings, else the first one found.
    /// `home` finds sounds named `~/...` and the person's own.
    pub fn system(
        settings: impl Fn() -> Settings + Send + Sync + 'static,
        home: std::path::PathBuf,
    ) -> Self {
        Self::new(settings, move |kind, settings| {
            let sound = settings.kind(kind);
            if let Err(error) = volee_sound::play(
                settings.player.as_deref(),
                &sound.name,
                settings.volume,
                &home,
            ) {
                tracing::warn!(%error, kind = kind.word(), "cannot play a sound");
            }
        })
    }
}

/// A time, as the clock and the calendar of the machine say it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    /// Milliseconds since the Unix epoch.
    pub(crate) at: i64,
    /// The minute of the day, for the quiet hours.
    pub(crate) minute: u16,
}

impl Moment {
    pub(crate) fn now() -> Self {
        let time = chrono::Local::now();
        Self {
            at: time.timestamp_millis(),
            minute: u16::try_from(time.hour() * 60 + time.minute()).unwrap_or_default(),
        }
    }
}

/// What the quiet hours make of a snapshot, for the sound and the notification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Quiet {
    /// Each call is told as it comes.
    #[default]
    No,
    /// Nothing is told.
    During,
    /// They ended, and something still waits: it is told once, all together.
    Over,
}

/// What came of a snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rung {
    /// When to come back, though nothing changes meanwhile.
    pub(crate) next: Option<i64>,
    pub(crate) quiet: Quiet,
}

/// Where the daemon keeps when the quiet hours last ended: the one that starts
/// after it must not tell the same end again.
const KEY: &str = "quiet_hours_ended";

/// When the quiet hours last ended, as an earlier daemon kept it.
pub(crate) fn read_end(store: &Store) -> i64 {
    let text = store.meta(KEY).unwrap_or_else(|error| {
        tracing::warn!(%error, "cannot read when the quiet hours ended");
        None
    });
    text.and_then(|text| text.parse().ok()).unwrap_or_default()
}

pub(crate) fn keep_end(store: &Store, ended: i64) {
    if let Err(error) = store.set_meta(KEY, &ended.to_string()) {
        tracing::warn!(%error, "cannot keep when the quiet hours ended");
    }
}

/// Where a call stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// It came in the quiet hours: nobody was told.
    Held,
    /// It was told once, at this time.
    Told(i64),
    /// It is never told again.
    Done,
}

/// The settings that say when, at one moment.
#[derive(Clone, Copy, Debug)]
struct Rule {
    now: Moment,
    /// How long after the first sound the reminder comes; 0 for never.
    delay: i64,
    hours: Option<QuietHours>,
    /// When the quiet hours last ended.
    ended: i64,
}

impl Rule {
    /// The minute of the day at `at`. A change of the clock between `at` and
    /// now makes it wrong by an hour, for what a daemon finds when it starts.
    fn minute(&self, at: i64) -> u16 {
        let since = at.div_euclid(MINUTE_MS) - self.now.at.div_euclid(MINUTE_MS);
        let minute = (i64::from(self.now.minute) + since).rem_euclid(DAY_MINUTES);
        u16::try_from(minute).unwrap_or_default()
    }

    /// The next time the day is at `minute`.
    fn next(&self, minute: u16) -> i64 {
        let left = (i64::from(minute) - i64::from(self.now.minute)).rem_euclid(DAY_MINUTES);
        (self.now.at.div_euclid(MINUTE_MS) + left) * MINUTE_MS
    }

    /// Whether `at` was in quiet hours whose end told nothing yet.
    fn silent(&self, at: i64) -> bool {
        at > self.ended && self.hours.is_some_and(|hours| hours.holds(self.minute(at)))
    }

    /// When a call told at `at` is told again.
    fn reminder(&self, at: i64) -> Option<i64> {
        (self.delay > 0).then_some(at + self.delay)
    }

    /// Where a call that is not new stands: it was asked at `at`, before the
    /// daemon started or under another id.
    fn known(&self, at: i64) -> Step {
        if at <= self.ended {
            return Step::Done;
        }
        let due = self.reminder(at);
        if self.silent(at) || due.is_some_and(|due| due <= self.now.at && self.silent(due)) {
            return Step::Held;
        }
        match due {
            Some(due) if due > self.now.at => Step::Told(at),
            _ => Step::Done,
        }
    }
}

/// What git said of the agents of a snapshot. Work that git has not shown yet
/// is not work that is missing.
#[derive(Debug, Default)]
pub(crate) struct GitRead {
    /// Whether the agents were read once with git, not only listed.
    pub(crate) whole: bool,
    /// The agents git failed for.
    pub(crate) failed: HashSet<String>,
    /// The snapshot git was read for, when the one heard has newer states: work is
    /// finished there, and what waits for the person waits here.
    pub(crate) of: Option<std::sync::Arc<Snapshot>>,
}

/// What was already heard. The first reading only tells where things stand: a
/// daemon that restarts does not ring for every agent that finished last week,
/// but it does for what came since it started.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    /// When the daemon started, in milliseconds since the Unix epoch.
    started: i64,
    seen_calls: Seen,
    /// Where each call stands, for its one reminder.
    steps: HashMap<String, Step>,
    /// Whether the last snapshot came in the quiet hours.
    quiet: bool,
    /// When they last ended. What waited then had its last sound.
    ended: i64,
    /// The agents that had finished; `None` before git was read.
    finished: Option<HashSet<String>>,
    /// What each agent had done when it last finished.
    done: HashMap<String, Changes>,
    /// The agents seen, and those among them git never answered for.
    seen: HashSet<String>,
    unread: HashSet<String>,
    /// The opinions asked for that were open, by who asked and the subject.
    asked: HashSet<(String, Option<String>)>,
    /// Every one seen, by number.
    opinions_seen: HashSet<i64>,
    last: Option<i64>,
}

impl Heard {
    pub(crate) fn new(started: i64) -> Self {
        Self {
            started,
            seen_calls: Seen::new(started),
            ..Self::default()
        }
    }

    /// The same, for a daemon whose quiet hours last ended at `ended`.
    pub(crate) fn since(self, ended: i64) -> Self {
        Self { ended, ..self }
    }

    /// When the quiet hours last ended, to give to [`Self::since`].
    pub(crate) fn ended(&self) -> i64 {
        self.ended
    }

    /// Whether an agent of `snapshot` finished since the last one.
    fn finishes(&mut self, snapshot: &Snapshot, git: &GitRead) -> bool {
        if !git.whole {
            return false;
        }
        let first = self.finished.is_none();
        let before = self.finished.take().unwrap_or_default();
        let (mut finished, mut seen) = (HashSet::new(), HashSet::new());
        let mut news = false;
        for agent in &git.of.as_deref().unwrap_or(snapshot).agents {
            let id = &agent.session_id;
            let was = before.contains(id);
            let known = self.seen.contains(id);
            seen.insert(id.clone());
            if git.failed.contains(id) {
                if !known {
                    self.unread.insert(id.clone());
                }
                if was {
                    finished.insert(id.clone());
                }
                continue;
            }
            let first = self.unread.remove(id) || first;
            if agent.finished {
                let recent = agent.since.is_some_and(|since| since >= self.started);
                // One that worked again without another commit, to say what came
                // of it or to answer, finishes nothing new.
                let done = agent.changes;
                let same = done.is_some_and(|done| {
                    let of = |c: &Changes| (c.ahead, c.files, c.insertions, c.deletions);
                    let now = of(&done);
                    let last = self.done.insert(id.clone(), done);
                    last.is_some_and(|last| of(&last) == now)
                });
                news |= !was && !same && (!first || recent);
                finished.insert(id.clone());
            }
        }
        self.unread.retain(|id| seen.contains(id));
        self.finished = Some(finished);
        self.seen = seen;
        news
    }

    /// Whether `snapshot` has an opinion asked for that is new (ADR 0072). One asked
    /// again on the same subject, or that comes back with an answer that did not
    /// arrive, called before; and it is no [`Call`], so that nothing reminds of it.
    fn opinions(&mut self, snapshot: &Snapshot) -> bool {
        let before = std::mem::take(&mut self.asked);
        let mut news = false;
        for one in &snapshot.opinions {
            let who = one.session_id.as_ref().unwrap_or(&one.asked_by);
            let subject = (who.clone(), one.about.clone());
            let first = self.opinions_seen.insert(one.id);
            news |= first && one.since >= self.started && !before.contains(&subject);
            self.asked.insert(subject);
        }
        news
    }

    /// The calls and the kinds that are new in `snapshot`, whose calls are
    /// `calls`. All of them and the finished agents are remembered.
    fn fresh(
        &mut self,
        snapshot: &Snapshot,
        calls: &[Call<'_>],
        git: &GitRead,
    ) -> (HashSet<String>, Vec<Kind>) {
        let new = self.seen_calls.fresh(calls);
        let mut kinds: Vec<Kind> = calls
            .iter()
            .filter(|call| new.contains(&call.id))
            .map(|call| call.kind)
            .collect();
        if self.opinions(snapshot) {
            kinds.push(Kind::Opinion);
        }
        if self.finishes(snapshot, git) {
            kinds.push(Kind::Finished);
        }
        (new, kinds)
    }

    /// Says where the calls seen for the first time stand; those of `new` are
    /// `held` in the quiet hours.
    fn place(&mut self, calls: &[Call<'_>], new: &HashSet<String>, rule: &Rule, held: bool) {
        self.steps.retain(|id, _| self.seen_calls.has(id));
        for call in calls {
            let first = || match new.contains(&call.id) {
                true if held => Step::Held,
                true => Step::Told(rule.now.at),
                false => rule.known(call.at),
            };
            self.steps.entry(call.id.clone()).or_insert_with(first);
        }
    }

    /// Plays the sound `snapshot` calls for, if one: the most urgent of the
    /// kinds that are on, among what is new and what still waits since
    /// `remind_after`. That reminder comes once.
    ///
    /// Nothing plays in the quiet hours. Their end is one sound for all that
    /// still waits, the last one of each: it is the reminder of what rang before
    /// them. Work that finished in them makes none: it waits for no answer.
    pub(crate) fn hear(
        &mut self,
        chime: &Chime,
        snapshot: &Snapshot,
        git: &GitRead,
        now: Moment,
    ) -> Rung {
        let calls = calls::of(snapshot);
        let settings = (chime.settings)();
        let rule = Rule {
            now,
            delay: i64::from(settings.remind_after) * MINUTE_MS,
            hours: settings.quiet_hours,
            ended: self.ended,
        };
        let hours = rule.hours.filter(|hours| hours.holds(now.minute));
        let leaves = self.quiet && hours.is_none();
        let (new, fresh) = self.fresh(snapshot, &calls, git);
        self.place(&calls, &new, &rule, hours.is_some() || leaves);
        self.quiet = hours.is_some();
        if let Some(hours) = hours {
            return Rung {
                next: Some(rule.next(hours.to).min(now.at + LOOK_AGAIN_MS)),
                quiet: Quiet::During,
            };
        }

        let mut next = None::<i64>;
        let mut later = |at: i64| next = Some(next.map_or(at, |n| n.min(at)));
        let (mut held, mut due) = (Vec::new(), Vec::new());
        for call in &calls {
            let told = match self.steps.get(&call.id) {
                Some(Step::Held) => {
                    held.push(call);
                    continue;
                }
                Some(Step::Told(at)) => *at,
                Some(Step::Done) | None => continue,
            };
            let Some(at) = rule.reminder(told) else {
                continue;
            };
            // A computer that slept through the quiet hours saw none of them.
            if leaves || (at <= now.at && rule.silent(at)) {
                held.push(call);
                continue;
            }
            if let Some(hours) = rule.hours {
                later(rule.next(hours.from));
            }
            if !settings.plays(call.kind) {
                continue;
            }
            if at > now.at {
                later(at);
            } else {
                due.push(call);
            }
        }
        let quiet = if held.is_empty() {
            Quiet::No
        } else {
            Quiet::Over
        };
        if leaves || quiet == Quiet::Over {
            self.ended = now.at;
        }
        for call in &held {
            self.steps.insert(call.id.clone(), Step::Done);
        }
        let kind = Kind::ALL.into_iter().find(|kind| {
            settings.plays(*kind)
                && (fresh.contains(kind) || due.iter().chain(&held).any(|call| call.kind == *kind))
        });
        let Some(kind) = kind else {
            return Rung { next, quiet };
        };
        let burst = self.last.is_some_and(|last| (now.at - last).abs() < GAP_MS);
        // The end of the quiet hours comes once: it is not left out.
        if burst && held.is_empty() {
            if !due.is_empty() {
                later(now.at + GAP_MS);
            }
            return Rung { next, quiet };
        }
        for call in due {
            self.steps.insert(call.id.clone(), Step::Done);
        }
        self.last = Some(now.at);
        (chime.play)(kind, &settings);
        Rung { next, quiet }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::Value;
    use volee_config::{Sound, SoundKind};
    use volee_proto::ui::{DecisionCard, DecisionKind, UiAgent, WaitsForPerson};

    use super::*;

    fn card(id: &str, kind: DecisionKind) -> DecisionCard {
        DecisionCard {
            asked_by: None,
            id: id.to_owned(),
            kind,
            session_id: "s".to_owned(),
            tool_name: "Bash".to_owned(),
            summary: String::new(),
            tool_input: Value::Null,
            suggestions: Vec::new(),
            questions: Value::Null,
            created_at: 0,
            expires_at: 0,
        }
    }

    fn snapshot(cards: Vec<DecisionCard>) -> Snapshot {
        Snapshot {
            decisions: cards,
            ..Snapshot::default()
        }
    }

    fn agent(id: &str, finished: bool) -> UiAgent {
        serde_json::from_value(serde_json::json!({
            "session_id": id, "name": null, "place": "worker", "parent": null,
            "mission": null, "objective": null, "state": null, "waiting_for": null,
            "since": null, "background": false, "alive": true, "pid": null, "cwd": "/",
            "repo": null, "branch": null, "base": null, "changes": null,
            "finished": finished, "model": null, "context_percent": null,
            "subagents": [], "doing": null
        }))
        .expect("an agent")
    }

    fn at(seconds: i64) -> Moment {
        Moment {
            at: 1_000_000 + seconds * 1000,
            minute: 12 * 60,
        }
    }

    fn fresh(heard: &mut Heard, snapshot: &Snapshot, git: &GitRead) -> Vec<Kind> {
        heard.fresh(snapshot, &calls::of(snapshot), git).1
    }

    /// Git answered for every agent.
    fn read() -> GitRead {
        GitRead {
            whole: true,
            ..GitRead::default()
        }
    }

    /// Whether `next` rings after what `heard` heard.
    fn rings(heard: &mut Heard, agents: Vec<UiAgent>, git: &GitRead) -> bool {
        let snapshot = Snapshot {
            agents,
            ..Snapshot::default()
        };
        fresh(heard, &snapshot, git) == [Kind::Finished]
    }

    /// A chime that notes what it would have played.
    fn recording(sound: &Sound) -> (Chime, Arc<Mutex<Vec<Kind>>>) {
        let played = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&played);
        let settings = Settings::merge(sound, &Sound::default());
        let chime = Chime::new(
            move || settings.clone(),
            move |kind, _| seen.lock().expect("lock").push(kind),
        );
        (chime, played)
    }

    fn all_on() -> Sound {
        let on = SoundKind {
            enabled: Some(true),
            name: None,
        };
        Sound {
            permission: on.clone(),
            finished: on,
            ..Sound::default()
        }
    }

    #[test]
    fn a_question_rings_once() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        let asked = snapshot(vec![card("q1", DecisionKind::Question)]);
        heard.hear(&chime, &asked, &read(), at(0));
        heard.hear(&chime, &asked, &read(), at(10));
        assert_eq!(*played.lock().expect("lock"), [Kind::Question]);
    }

    #[test]
    fn a_question_answered_before_the_snapshot_is_built_makes_no_sound() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        heard.hear(&chime, &snapshot(vec![]), &read(), at(0));
        assert!(played.lock().expect("lock").is_empty());
    }

    #[test]
    fn several_questions_at_once_are_one_sound() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        let two = snapshot(vec![
            card("a", DecisionKind::Question),
            card("b", DecisionKind::Question),
        ]);
        heard.hear(&chime, &two, &read(), at(0));
        // A third, a second later, is part of the same burst.
        let three = snapshot(vec![
            card("a", DecisionKind::Question),
            card("b", DecisionKind::Question),
            card("c", DecisionKind::Question),
        ]);
        heard.hear(&chime, &three, &read(), at(1));
        assert_eq!(played.lock().expect("lock").len(), 1);
        // Another one, well after, rings.
        let four = snapshot(vec![card("d", DecisionKind::Question)]);
        heard.hear(&chime, &four, &read(), at(20));
        assert_eq!(played.lock().expect("lock").len(), 2);
    }

    #[test]
    fn a_permission_and_finished_work_are_silent_unless_turned_on() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        let mut first = snapshot(vec![]);
        first.agents = vec![agent("w", false)];
        heard.hear(&chime, &first, &read(), at(0));
        let mut next = snapshot(vec![card("p", DecisionKind::Permission)]);
        next.agents = vec![agent("w", true)];
        heard.hear(&chime, &next, &read(), at(10));
        assert!(played.lock().expect("lock").is_empty());

        let (chime, played) = recording(&all_on());
        let mut heard = Heard::default();
        heard.hear(&chime, &first, &read(), at(0));
        heard.hear(&chime, &next, &read(), at(10));
        // Both are new; the permission is the more urgent, and one sound.
        assert_eq!(*played.lock().expect("lock"), [Kind::Permission]);
    }

    /// One of `api`, asked `seconds` after the start of the clock of these tests.
    fn opinion(id: i64, about: Option<&str>, seconds: i64) -> Snapshot {
        let card = serde_json::json!({
            "id": id, "session_id": "api", "asked_by": "api", "text": "Good?",
            "about": about, "since": at(seconds).at
        });
        Snapshot {
            opinions: vec![serde_json::from_value(card).expect("an opinion")],
            ..Snapshot::default()
        }
    }

    #[test]
    fn an_opinion_is_heard_once_and_only_when_turned_on() {
        let heard_of = |sound: &Sound| {
            let (chime, played) = recording(sound);
            let mut heard = Heard::new(at(0).at);
            let mut minutes = 1;
            let mut next = |snapshot: &Snapshot| {
                heard.hear(&chime, snapshot, &read(), at(minutes * 60));
                minutes += 1;
                std::mem::take(&mut *played.lock().expect("lock"))
            };
            [
                // Asked before the daemon started.
                next(&opinion(1, Some("old"), -5)),
                next(&opinion(2, Some("page"), 5)),
                next(&opinion(2, Some("page"), 5)),
                // Asked again on the same subject.
                next(&opinion(3, Some("page"), 8)),
                // Its answer leaves, and does not arrive.
                next(&Snapshot::default()),
                next(&opinion(3, Some("page"), 8)),
                // Another one, on another subject.
                next(&opinion(4, None, 9)),
            ]
        };
        let one = || vec![Kind::Opinion];
        let sound = Sound {
            opinion: SoundKind {
                enabled: Some(true),
                name: None,
            },
            ..Sound::default()
        };
        let expected = [vec![], one(), vec![], vec![], vec![], vec![], one()];
        assert_eq!(heard_of(&sound), expected);
        assert!(heard_of(&Sound::default()).iter().all(Vec::is_empty));
    }

    #[test]
    fn nothing_reminds_of_an_opinion_nor_calls_at_the_end_of_the_quiet_hours() {
        let on = |quiet_hours: Option<&str>| Sound {
            opinion: SoundKind {
                enabled: Some(true),
                name: None,
            },
            remind_after: Some(1),
            quiet_hours: quiet_hours.map(|hours| hours.parse().expect("hours")),
            ..Sound::default()
        };
        let (chime, played) = recording(&on(None));
        let mut heard = Heard::default();
        let asked = opinion(1, None, 0);
        assert_eq!(heard.hear(&chime, &asked, &read(), at(0)).next, None);
        heard.hear(&chime, &asked, &read(), at(120));
        assert_eq!(*played.lock().expect("lock"), [Kind::Opinion]);

        let (chime, played) = recording(&on(Some("11:00-12:30")));
        let mut heard = Heard::default();
        heard.hear(&chime, &asked, &read(), at(0));
        let after = Moment {
            minute: 12 * 60 + 31,
            ..at(31 * 60)
        };
        assert_eq!(heard.hear(&chime, &asked, &read(), after).quiet, Quiet::No);
        assert!(played.lock().expect("lock").is_empty());
    }

    #[test]
    fn finished_work_that_was_already_finished_when_volee_started_is_not_news() {
        let (chime, played) = recording(&all_on());
        let mut heard = Heard::default();
        let mut start = snapshot(vec![]);
        start.agents = vec![agent("old", true)];
        heard.hear(&chime, &start, &read(), at(0));
        assert!(played.lock().expect("lock").is_empty());
        start.agents.push(agent("new", true));
        heard.hear(&chime, &start, &read(), at(10));
        assert_eq!(*played.lock().expect("lock"), [Kind::Finished]);
    }

    #[test]
    fn work_seen_before_git_was_read_is_not_news_when_it_is() {
        let listed = GitRead::default();
        let mut heard = Heard::new(100);
        assert!(!rings(&mut heard, vec![agent("old", false)], &listed));
        // The first listing may even fail: nobody is there.
        assert!(!rings(&mut heard, vec![], &listed));
        let mut old = agent("old", true);
        old.since = Some(99);
        assert!(!rings(&mut heard, vec![old.clone()], &read()));
        assert!(rings(&mut heard, vec![old, agent("new", true)], &read()));
    }

    #[test]
    fn work_that_ends_while_the_daemon_starts_is_news() {
        let mut heard = Heard::new(100);
        assert!(!rings(
            &mut heard,
            vec![agent("a", false)],
            &GitRead::default()
        ));
        let mut ended = agent("a", true);
        ended.since = Some(100);
        assert!(rings(&mut heard, vec![ended.clone()], &read()));
        assert!(!rings(&mut heard, vec![ended], &read()));
    }

    /// The states heard are ahead of git, and may stay so on a busy machine.
    #[test]
    fn work_finishes_as_git_read_it_though_the_states_heard_are_newer() {
        let mut heard = Heard::new(100);
        assert!(!rings(&mut heard, vec![agent("a", false)], &read()));
        // git has not answered: nothing finished, and nothing is forgotten.
        assert!(!rings(
            &mut heard,
            vec![agent("a", false)],
            &GitRead::default()
        ));
        let answered = GitRead {
            of: Some(std::sync::Arc::new(Snapshot {
                agents: vec![agent("a", true)],
                ..Snapshot::default()
            })),
            ..read()
        };
        assert!(rings(&mut heard, vec![agent("a", false)], &answered));
        assert!(!rings(&mut heard, vec![agent("a", false)], &answered));
    }

    #[test]
    fn the_same_work_finishes_once_though_its_agent_worked_again() {
        let with = |finished: bool, ahead: u32| UiAgent {
            changes: Some(Changes {
                ahead,
                files: 1,
                ..Default::default()
            }),
            ..agent("a", finished)
        };
        let mut heard = Heard::new(100);
        assert!(!rings(&mut heard, vec![with(false, 0)], &read()));
        assert!(rings(&mut heard, vec![with(true, 1)], &read()));
        // It is reminded to say what came of it, says it, and rests again.
        assert!(!rings(&mut heard, vec![with(false, 1)], &read()));
        assert!(!rings(&mut heard, vec![with(true, 1)], &read()));
        // Another commit is other work.
        assert!(!rings(&mut heard, vec![with(false, 1)], &read()));
        assert!(rings(&mut heard, vec![with(true, 2)], &read()));
    }

    #[test]
    fn an_agent_git_fails_for_is_neither_finished_nor_new() {
        let failed = GitRead {
            whole: true,
            failed: HashSet::from(["a".to_owned()]),
            of: None,
        };
        // Never read: the first answer says where it stands.
        let mut heard = Heard::new(100);
        assert!(!rings(&mut heard, vec![agent("a", false)], &failed));
        assert!(!rings(&mut heard, vec![agent("a", true)], &read()));
        // Known as finished: a failure does not make it finish again.
        assert!(!rings(&mut heard, vec![agent("a", false)], &failed));
        assert!(!rings(&mut heard, vec![agent("a", true)], &read()));
        // Known at work: it did finish.
        assert!(!rings(&mut heard, vec![agent("a", false)], &read()));
        assert!(!rings(&mut heard, vec![agent("a", false)], &failed));
        assert!(rings(&mut heard, vec![agent("a", true)], &read()));
    }

    #[test]
    fn a_question_kept_from_before_the_daemon_started_does_not_ring_again() {
        let mut heard = Heard::new(100);
        let mut asked = card("old", DecisionKind::Question);
        asked.created_at = 99;
        let mut snapshot = snapshot(vec![asked]);
        assert_eq!(fresh(&mut heard, &snapshot, &read()), []);
        let mut new = card("new", DecisionKind::Question);
        new.created_at = 100;
        snapshot.decisions.push(new);
        assert_eq!(fresh(&mut heard, &snapshot, &read()), [Kind::Question]);
        // One its lead had first calls the person later: that is news.
        let mut late = card("late", DecisionKind::Question);
        late.created_at = 101;
        snapshot.decisions.push(late);
        assert_eq!(fresh(&mut heard, &snapshot, &read()), [Kind::Question]);
    }

    #[test]
    fn sound_off_or_volume_zero_is_silence() {
        for sound in [
            Sound {
                enabled: Some(false),
                ..Sound::default()
            },
            Sound {
                volume: Some(0),
                ..Sound::default()
            },
        ] {
            let (chime, played) = recording(&sound);
            let mut heard = Heard::default();
            heard.hear(
                &chime,
                &snapshot(vec![card("q", DecisionKind::Question)]),
                &read(),
                at(0),
            );
            assert!(played.lock().expect("lock").is_empty());
        }
    }

    fn waits(id: &str, since: i64) -> UiAgent {
        UiAgent {
            waits_for_person: Some(WaitsForPerson {
                since,
                why: "the key".to_owned(),
                declared: false,
            }),
            ..agent(id, false)
        }
    }

    #[test]
    fn an_agent_that_waits_in_its_words_rings_like_a_question() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        let mut now = snapshot(vec![]);
        now.agents = vec![waits("w", 5)];
        heard.hear(&chime, &now, &read(), at(0));
        assert_eq!(*played.lock().expect("lock"), [Kind::Question]);
    }

    #[test]
    fn what_nobody_answers_rings_once_more_then_never() {
        let (chime, played) = recording(&Sound::default());
        let count = || played.lock().expect("lock").len();
        let mut heard = Heard::default();
        let asked = snapshot(vec![card("q", DecisionKind::Question)]);
        let next = heard.hear(&chime, &asked, &read(), at(0)).next;
        assert_eq!(next, Some(at(1800).at));
        assert_eq!(heard.hear(&chime, &asked, &read(), at(1799)).next, next);
        assert_eq!(count(), 1);
        let nothing = Rung::default();
        assert_eq!(heard.hear(&chime, &asked, &read(), at(1800)), nothing);
        assert_eq!(count(), 2);
        assert_eq!(heard.hear(&chime, &asked, &read(), at(90_000)), nothing);
        assert_eq!(count(), 2);
    }

    /// A question that lost its hold, or was there before the daemon, rang.
    #[test]
    fn what_rang_before_is_reminded_only_when_its_time_comes() {
        let (chime, played) = recording(&Sound::default());
        let lapsed = |created_at: i64| {
            let mut card = card("lapsed:s:1", DecisionKind::Question);
            card.created_at = created_at;
            let mut now = snapshot(vec![]);
            now.lapsed = vec![volee_proto::waits::Lapsed {
                card,
                at: created_at,
                only_there: None,
                typed: std::collections::BTreeMap::new(),
                lost: None,
            }];
            now
        };
        let mut heard = Heard::default();
        heard.hear(&chime, &snapshot(vec![]), &read(), at(0));
        let old = lapsed(at(-3600).at);
        assert_eq!(heard.hear(&chime, &old, &read(), at(1)).next, None);
        let mut heard = Heard::default();
        let recent = lapsed(at(-60).at);
        let next = heard.hear(&chime, &recent, &read(), at(2)).next;
        assert_eq!(next, Some(at(1740).at));
        assert!(played.lock().expect("lock").is_empty());
    }

    const NIGHT: &str = "22:00-08:00";

    /// A time by the clock of the first day: `24 + 8` is eight the next morning.
    fn clock(hour: i64, minute: i64) -> Moment {
        let minutes = hour * 60 + minute;
        Moment {
            at: 20_000 * DAY_MINUTES * MINUTE_MS + minutes * MINUTE_MS,
            minute: u16::try_from(minutes % DAY_MINUTES).expect("a minute"),
        }
    }

    fn asked(id: &str, at: Moment) -> DecisionCard {
        DecisionCard {
            created_at: at.at,
            ..card(id, DecisionKind::Question)
        }
    }

    /// A daemon, its sounds, and settings that may change.
    struct Night {
        chime: Chime,
        sound: Arc<Mutex<Sound>>,
        played: Arc<Mutex<Vec<Kind>>>,
        heard: Heard,
    }

    impl Night {
        fn with(sound: Sound, heard: Heard) -> Self {
            let sound = Arc::new(Mutex::new(sound));
            let played = Arc::new(Mutex::new(Vec::new()));
            let (read, notes) = (Arc::clone(&sound), Arc::clone(&played));
            let chime = Chime::new(
                move || Settings::merge(&read.lock().expect("lock"), &Sound::default()),
                move |kind, _| notes.lock().expect("lock").push(kind),
            );
            Self {
                chime,
                sound,
                played,
                heard,
            }
        }

        fn new(hours: &str) -> Self {
            Self::with(quiet(Some(hours)), Heard::default())
        }

        /// A daemon that starts at `started`, when the hours last ended at `ended`.
        fn started(started: Moment, ended: Moment) -> Self {
            let heard = Heard::new(started.at).since(ended.at);
            Self::with(quiet(Some(NIGHT)), heard)
        }

        fn change(&self, hours: Option<&str>) {
            *self.sound.lock().expect("lock") = quiet(hours);
        }

        fn hear(&mut self, cards: &[DecisionCard], now: Moment) -> Rung {
            let snapshot = snapshot(cards.to_vec());
            self.heard.hear(&self.chime, &snapshot, &read(), now)
        }

        fn count(&self) -> usize {
            self.played.lock().expect("lock").len()
        }
    }

    fn quiet(hours: Option<&str>) -> Sound {
        Sound {
            quiet_hours: hours.map(|hours| hours.parse().expect("hours")),
            ..Sound::default()
        }
    }

    #[test]
    fn the_quiet_hours_are_silent_and_their_end_rings_once() {
        let mut night = Night::new(NIGHT);
        let one = asked("a", clock(23, 0));
        let rung = night.hear(std::slice::from_ref(&one), clock(23, 0));
        assert_eq!(rung.quiet, Quiet::During);
        assert_eq!(rung.next, Some(clock(23, 5).at));
        let all = [one, asked("b", clock(24 + 3, 0)), asked("c", clock(31, 0))];
        assert_eq!(night.hear(&all, clock(31, 0)).quiet, Quiet::During);
        let rung = night.hear(&all, clock(31, 58));
        assert_eq!(rung.next, Some(clock(32, 0).at), "their very end");
        assert_eq!(night.count(), 0);
        assert_eq!(night.hear(&all, clock(32, 0)).quiet, Quiet::Over);
        assert_eq!(night.count(), 1);
        // It was the last sound of each.
        assert_eq!(night.hear(&all, clock(32, 1)), Rung::default());
        assert_eq!(night.hear(&all, clock(40, 0)), Rung::default());
        assert_eq!(night.hear(&all, clock(47, 0)).quiet, Quiet::During);
        assert_eq!(night.hear(&all, clock(56, 0)), Rung::default());
        assert_eq!(night.count(), 1);
    }

    #[test]
    fn the_end_of_the_quiet_hours_is_kept_for_the_next_daemon() {
        let store = Store::open_in_memory().expect("a store");
        assert_eq!(read_end(&store), 0);
        keep_end(&store, 42);
        assert_eq!(read_end(&store), 42);
    }

    #[test]
    fn hours_of_one_day_are_kept_too() {
        let mut night = Night::new("12:00-14:00");
        let one = [asked("a", clock(12, 0))];
        assert_eq!(night.hear(&one, clock(12, 0)).quiet, Quiet::During);
        assert_eq!(night.hear(&one, clock(14, 0)).quiet, Quiet::Over);
        assert_eq!(night.count(), 1);
    }

    #[test]
    fn every_kind_is_silent_in_the_quiet_hours() {
        let sound = Sound {
            quiet_hours: quiet(Some(NIGHT)).quiet_hours,
            ..all_on()
        };
        let mut night = Night::with(sound, Heard::default());
        let mut now = snapshot(vec![]);
        now.agents = vec![agent("done", false)];
        let hear = |night: &mut Night, now: &Snapshot, at| {
            night.heard.hear(&night.chime, now, &read(), at).quiet
        };
        hear(&mut night, &now, clock(23, 0));
        now.agents = vec![agent("done", true), waits("w", clock(23, 10).at)];
        now.decisions = vec![card("p", DecisionKind::Permission)];
        now.lapsed = vec![volee_proto::waits::Lapsed {
            card: asked("lapsed:s:1", clock(22, 30)),
            at: clock(23, 10).at,
            only_there: None,
            typed: std::collections::BTreeMap::new(),
            lost: None,
        }];
        assert_eq!(hear(&mut night, &now, clock(23, 10)), Quiet::During);
        assert_eq!(night.count(), 0);
        assert_eq!(hear(&mut night, &now, clock(32, 0)), Quiet::Over);
        assert_eq!(*night.played.lock().expect("lock"), [Kind::Question]);
    }

    #[test]
    fn work_that_finished_in_the_quiet_hours_does_not_ring_at_their_end() {
        let sound = Sound {
            quiet_hours: quiet(Some(NIGHT)).quiet_hours,
            ..all_on()
        };
        let mut night = Night::with(sound, Heard::default());
        for (finished, at) in [
            (false, clock(23, 0)),
            (true, clock(23, 10)),
            (true, clock(32, 0)),
        ] {
            let mut now = snapshot(vec![]);
            now.agents = vec![agent("done", finished)];
            let rung = night.heard.hear(&night.chime, &now, &read(), at);
            assert_ne!(rung.quiet, Quiet::Over);
        }
        assert_eq!(night.count(), 0);
    }

    #[test]
    fn what_is_answered_in_the_quiet_hours_never_rings() {
        let mut night = Night::new(NIGHT);
        night.hear(&[asked("a", clock(21, 50))], clock(21, 50));
        assert_eq!(night.count(), 1);
        let two = [asked("a", clock(21, 50)), asked("b", clock(23, 0))];
        night.hear(&two, clock(23, 0));
        night.hear(&[], clock(25, 0));
        assert_eq!(night.hear(&[], clock(32, 0)), Rung::default());
        assert_eq!(night.count(), 1);
    }

    #[test]
    fn the_end_of_the_quiet_hours_is_the_reminder() {
        let mut night = Night::new(NIGHT);
        let one = [asked("a", clock(21, 50))];
        // It comes back when they start, to know that they did.
        assert_eq!(night.hear(&one, clock(21, 50)).next, Some(clock(22, 0).at));
        assert_eq!(night.hear(&one, clock(22, 20)).quiet, Quiet::During);
        assert_eq!(night.count(), 1);
        assert_eq!(night.hear(&one, clock(32, 0)).quiet, Quiet::Over);
        assert_eq!(night.count(), 2);
        assert_eq!(night.hear(&one, clock(33, 0)), Rung::default());
        assert_eq!(night.count(), 2);
    }

    #[test]
    fn a_reminder_due_after_the_quiet_hours_comes_at_their_end() {
        let mut night = Night::new(NIGHT);
        night.sound.lock().expect("lock").remind_after = Some(12 * 60);
        let one = [asked("a", clock(21, 50))];
        for at in [clock(21, 50), clock(22, 0), clock(32, 0), clock(33, 50)] {
            night.hear(&one, at);
        }
        assert_eq!(night.count(), 2);
    }

    #[test]
    fn what_had_its_reminder_before_the_quiet_hours_is_left_alone() {
        let mut night = Night::new(NIGHT);
        let one = [asked("a", clock(20, 0))];
        for at in [clock(20, 0), clock(20, 30), clock(22, 0)] {
            night.hear(&one, at);
        }
        assert_eq!(night.count(), 2);
        assert_eq!(night.hear(&one, clock(32, 0)), Rung::default());
        assert_eq!(night.count(), 2);
    }

    #[test]
    fn without_reminders_the_end_rings_for_what_nobody_heard_only() {
        let mut night = Night::new(NIGHT);
        night.sound.lock().expect("lock").remind_after = Some(0);
        let before = [asked("a", clock(21, 50))];
        night.hear(&before, clock(21, 50));
        night.hear(&before, clock(23, 0));
        assert_eq!(night.hear(&before, clock(32, 0)).quiet, Quiet::No);
        assert_eq!(night.count(), 1);
        let during = [asked("b", clock(47, 0))];
        night.hear(&during, clock(47, 0));
        assert_eq!(night.hear(&during, clock(56, 0)).quiet, Quiet::Over);
        assert_eq!(night.count(), 2);
    }

    #[test]
    fn the_end_is_told_though_the_sound_is_off() {
        let mut night = Night::new(NIGHT);
        night.sound.lock().expect("lock").enabled = Some(false);
        let one = [asked("a", clock(23, 0))];
        assert_eq!(night.hear(&one, clock(23, 0)).quiet, Quiet::During);
        assert_eq!(night.hear(&one, clock(32, 0)).quiet, Quiet::Over);
        assert_eq!(night.hear(&one, clock(33, 0)).quiet, Quiet::No);
        assert_eq!(night.count(), 0);
    }

    #[test]
    fn a_daemon_started_in_the_quiet_hours_tells_their_end() {
        // Asked in them, or before them with a reminder due in them.
        for at in [clock(23, 0), clock(21, 50)] {
            let mut night = Night::started(clock(26, 0), clock(8, 0));
            let one = [asked("a", at)];
            assert_eq!(night.hear(&one, clock(26, 0)).quiet, Quiet::During);
            assert_eq!(night.hear(&one, clock(32, 0)).quiet, Quiet::Over);
            assert_eq!(night.count(), 1);
        }
        // This one had both its sounds in the day.
        let mut night = Night::started(clock(26, 0), clock(8, 0));
        let one = [asked("a", clock(12, 0))];
        night.hear(&one, clock(26, 0));
        assert_eq!(night.hear(&one, clock(32, 0)), Rung::default());
        assert_eq!(night.count(), 0);
    }

    #[test]
    fn a_daemon_started_after_the_quiet_hours_tells_what_no_daemon_told() {
        for at in [clock(23, 0), clock(21, 50)] {
            let one = [asked("a", at)];
            let mut night = Night::started(clock(33, 0), clock(8, 0));
            assert_eq!(night.hear(&one, clock(33, 0)).quiet, Quiet::Over);
            assert_eq!(night.hear(&one, clock(34, 0)), Rung::default());
            assert_eq!(night.count(), 1);
            assert_eq!(night.heard.ended(), clock(33, 0).at, "for the next daemon");
            // Another daemon was there at eight.
            let mut night = Night::started(clock(33, 0), clock(32, 0));
            assert_eq!(night.hear(&one, clock(33, 0)), Rung::default());
            assert_eq!(night.count(), 0);
        }
    }

    #[test]
    fn a_computer_asleep_all_through_the_quiet_hours_tells_their_end() {
        let mut night = Night::new(NIGHT);
        let one = [asked("a", clock(21, 50))];
        night.hear(&one, clock(21, 50));
        assert_eq!(night.hear(&one, clock(33, 0)).quiet, Quiet::Over);
        assert_eq!(night.hear(&one, clock(34, 0)), Rung::default());
        assert_eq!(night.count(), 2);
    }

    #[test]
    fn hours_changed_while_they_last_apply_at_once() {
        // Taken away: this is their end.
        let mut night = Night::new(NIGHT);
        let one = [asked("a", clock(23, 0))];
        night.hear(&one, clock(23, 0));
        night.change(None);
        assert_eq!(night.hear(&one, clock(23, 5)).quiet, Quiet::Over);
        assert_eq!(night.count(), 1);
        // Put back: it had its sound.
        night.change(Some(NIGHT));
        assert_eq!(night.hear(&one, clock(23, 6)).quiet, Quiet::During);
        assert_eq!(night.hear(&one, clock(32, 0)), Rung::default());
        assert_eq!(night.count(), 1);

        // Longer, then shorter.
        let mut night = Night::new(NIGHT);
        night.hear(&one, clock(23, 0));
        night.change(Some("22:00-10:00"));
        assert_eq!(night.hear(&one, clock(32, 0)).quiet, Quiet::During);
        night.change(Some("22:00-09:00"));
        assert_eq!(night.hear(&one, clock(33, 0)).quiet, Quiet::Over);
        assert_eq!(night.count(), 1);

        // Chosen while something waits.
        let mut night = Night::new("12:00-13:00");
        let one = [asked("a", clock(15, 0))];
        night.hear(&one, clock(15, 0));
        night.change(Some("15:00-16:00"));
        assert_eq!(night.hear(&one, clock(15, 30)).quiet, Quiet::During);
        assert_eq!(night.hear(&one, clock(16, 0)).quiet, Quiet::Over);
        assert_eq!(night.count(), 2);
    }

    /// The clock of `real`, moved by `hours`.
    fn moved(real: Moment, hours: i64) -> Moment {
        let minute = i64::from(real.minute) + hours * 60;
        Moment {
            minute: u16::try_from(minute.rem_euclid(DAY_MINUTES)).expect("a minute"),
            ..real
        }
    }

    #[test]
    fn the_quiet_hours_end_by_the_clock_when_it_goes_forward() {
        let mut night = Night::new(NIGHT);
        let one = [asked("a", clock(23, 0))];
        night.hear(&one, clock(23, 0));
        // At two it is three: eight comes an hour sooner.
        let rung = night.hear(&one, moved(clock(30, 58), 1));
        assert_eq!(rung.next, Some(clock(31, 0).at));
        assert_eq!(night.count(), 0);
        let end = moved(clock(31, 0), 1);
        assert_eq!(end.minute, 8 * 60);
        assert_eq!(night.hear(&one, end).quiet, Quiet::Over);
        assert_eq!(night.count(), 1);
    }

    #[test]
    fn an_hour_that_comes_twice_rings_once() {
        let mut night = Night::new("22:00-02:30");
        let one = [asked("a", clock(23, 0))];
        night.hear(&one, clock(23, 0));
        assert_eq!(night.hear(&one, clock(26, 30)).quiet, Quiet::Over);
        // At three it is two again: the hours come back, and end again.
        let again = moved(clock(27, 0), -1);
        assert_eq!(night.hear(&one, again).quiet, Quiet::During);
        assert_eq!(night.hear(&one, moved(clock(27, 30), -1)), Rung::default());
        assert_eq!(night.count(), 1);
    }

    #[test]
    fn no_reminder_when_it_is_off() {
        let off = Sound {
            remind_after: Some(0),
            ..Sound::default()
        };
        let (chime, played) = recording(&off);
        let mut heard = Heard::default();
        let asked = snapshot(vec![card("q", DecisionKind::Question)]);
        assert_eq!(heard.hear(&chime, &asked, &read(), at(0)).next, None);
        assert_eq!(heard.hear(&chime, &asked, &read(), at(90_000)).next, None);
        assert_eq!(played.lock().expect("lock").len(), 1);
    }
}
