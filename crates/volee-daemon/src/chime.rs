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
use volee_proto::ui::Snapshot;
use volee_sound::{Kind, Settings};

use crate::calls::{self, Call, Seen};

/// The shortest time between two sounds: questions that come one after the
/// other are one sound, not a burst.
const GAP_MS: i64 = 3_000;
const MINUTE_MS: i64 = 60_000;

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

    /// Whether a notification shows while no open interface has the focus.
    pub(crate) fn notifies_unfocused(&self) -> bool {
        (self.settings)().notify_unfocused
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
            at: crate::acts::now_ms(),
            minute: u16::try_from(time.hour() * 60 + time.minute()).unwrap_or_default(),
        }
    }
}

/// A call that was heard, or was there when the daemon started.
#[derive(Clone, Copy, Debug)]
struct Called {
    at: i64,
    /// It rang its second and last time.
    reminded: bool,
}

/// What git said of the agents of a snapshot. Work that git has not shown yet
/// is not work that is missing.
#[derive(Debug, Default)]
pub(crate) struct GitRead {
    /// Whether the agents were read once with git, not only listed.
    pub(crate) whole: bool,
    /// The agents git failed for.
    pub(crate) failed: HashSet<String>,
}

/// What was already heard. The first reading only tells where things stand: a
/// daemon that restarts does not ring for every agent that finished last week,
/// but it does for what came since it started.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    /// When the daemon started, in milliseconds since the Unix epoch.
    started: i64,
    seen_calls: Seen,
    /// When each call first rang, for its one reminder.
    called: HashMap<String, Called>,
    /// The agents that had finished; `None` before git was read.
    finished: Option<HashSet<String>>,
    /// The agents seen, and those among them git never answered for.
    seen: HashSet<String>,
    unread: HashSet<String>,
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

    /// Whether an agent of `snapshot` finished since the last one.
    fn finishes(&mut self, snapshot: &Snapshot, git: &GitRead) -> bool {
        if !git.whole {
            return false;
        }
        let first = self.finished.is_none();
        let before = self.finished.take().unwrap_or_default();
        let (mut finished, mut seen) = (HashSet::new(), HashSet::new());
        let mut news = false;
        for agent in &snapshot.agents {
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
                news |= !was && (!first || recent);
                finished.insert(id.clone());
            }
        }
        self.unread.retain(|id| seen.contains(id));
        self.finished = Some(finished);
        self.seen = seen;
        news
    }

    /// The kinds that are new in `snapshot`, whose calls are `calls`. All of
    /// them and the finished agents are remembered.
    fn fresh(
        &mut self,
        snapshot: &Snapshot,
        calls: &[Call<'_>],
        git: &GitRead,
        now: i64,
        delay: i64,
    ) -> Vec<Kind> {
        let new = self.seen_calls.fresh(snapshot, calls);
        self.called.retain(|id, _| self.seen_calls.has(id));
        for call in calls {
            let is_new = new.contains(&call.id);
            // One that was there before the daemon had its reminder, if its
            // time went by.
            self.called.entry(call.id.clone()).or_insert(Called {
                at: if is_new { now } else { call.at },
                reminded: !is_new && call.at + delay <= now,
            });
        }
        let mut fresh: Vec<Kind> = calls
            .iter()
            .filter(|call| new.contains(&call.id))
            .map(|call| call.kind)
            .collect();
        if self.finishes(snapshot, git) {
            fresh.push(Kind::Finished);
        }
        fresh
    }

    /// Plays the sound `snapshot` calls for, if one: the most urgent of the
    /// kinds that are on, among what is new and what still waits since
    /// `remind_after`. That reminder comes once, and not in the quiet hours: it
    /// waits for their end. Gives when to come back for the next one.
    pub(crate) fn hear(
        &mut self,
        chime: &Chime,
        snapshot: &Snapshot,
        git: &GitRead,
        now: Moment,
    ) -> Option<i64> {
        let calls = calls::of(snapshot);
        let settings = (chime.settings)();
        let delay = i64::from(settings.remind_after) * MINUTE_MS;
        let fresh = self.fresh(snapshot, &calls, git, now.at, delay);
        let mut next = None::<i64>;
        let mut later = |at: i64| next = Some(next.map_or(at, |n| n.min(at)));
        let mut due = Vec::new();
        for call in &calls {
            let Some(called) = self.called.get(&call.id) else {
                continue;
            };
            if delay == 0 || called.reminded || !settings.plays(call.kind) {
                continue;
            }
            if called.at + delay > now.at {
                later(called.at + delay);
            } else {
                due.push(call);
            }
        }
        if let Some(quiet) = settings.quiet_hours.filter(|q| q.holds(now.minute))
            && !due.is_empty()
        {
            let left = (i64::from(quiet.to) - i64::from(now.minute)).rem_euclid(24 * 60);
            later(now.at + left * MINUTE_MS);
            due.clear();
        }
        let kind = Kind::ALL.into_iter().find(|kind| {
            settings.plays(*kind)
                && (fresh.contains(kind) || due.iter().any(|call| call.kind == *kind))
        });
        let Some(kind) = kind else {
            return next;
        };
        if self.last.is_some_and(|last| (now.at - last).abs() < GAP_MS) {
            if !due.is_empty() {
                later(now.at + GAP_MS);
            }
            return next;
        }
        for call in due {
            if let Some(called) = self.called.get_mut(&call.id) {
                called.reminded = true;
            }
        }
        self.last = Some(now.at);
        (chime.play)(kind, &settings);
        next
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
        heard.fresh(snapshot, &calls::of(snapshot), git, 0, 0)
    }

    /// Git answered for every agent.
    fn read() -> GitRead {
        GitRead {
            whole: true,
            failed: HashSet::new(),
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

    #[test]
    fn an_agent_git_fails_for_is_neither_finished_nor_new() {
        let failed = GitRead {
            whole: true,
            failed: HashSet::from(["a".to_owned()]),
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
        late.created_at = 98;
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
        let next = heard.hear(&chime, &asked, &read(), at(0));
        assert_eq!(next, Some(at(1800).at));
        assert_eq!(heard.hear(&chime, &asked, &read(), at(1799)), next);
        assert_eq!(count(), 1);
        assert_eq!(heard.hear(&chime, &asked, &read(), at(1800)), None);
        assert_eq!(count(), 2);
        assert_eq!(heard.hear(&chime, &asked, &read(), at(90_000)), None);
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
            }];
            now
        };
        let mut heard = Heard::default();
        heard.hear(&chime, &snapshot(vec![]), &read(), at(0));
        let old = lapsed(at(-3600).at);
        assert_eq!(heard.hear(&chime, &old, &read(), at(1)), None);
        let mut heard = Heard::default();
        let recent = lapsed(at(-60).at);
        let next = heard.hear(&chime, &recent, &read(), at(2));
        assert_eq!(next, Some(at(1740).at));
        assert!(played.lock().expect("lock").is_empty());
    }

    #[test]
    fn a_reminder_waits_for_the_end_of_the_quiet_hours() {
        let night = Sound {
            quiet_hours: Some("22:00-08:00".parse().unwrap()),
            ..Sound::default()
        };
        let (chime, played) = recording(&night);
        let count = || played.lock().expect("lock").len();
        let mut heard = Heard::default();
        let asked = snapshot(vec![card("q", DecisionKind::Question)]);
        let late = |seconds: i64, minute: u16| Moment {
            minute,
            ..at(seconds)
        };
        // The first sound is not a reminder: the person chose to be called.
        heard.hear(&chime, &asked, &read(), late(0, 23 * 60));
        assert_eq!(count(), 1);
        let next = heard.hear(&chime, &asked, &read(), late(1800, 23 * 60 + 30));
        assert_eq!(next, Some(at(1800 + 510 * 60).at));
        assert_eq!(count(), 1);
        heard.hear(&chime, &asked, &read(), late(1800 + 510 * 60, 8 * 60));
        assert_eq!(count(), 2);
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
        assert_eq!(heard.hear(&chime, &asked, &read(), at(0)), None);
        assert_eq!(heard.hear(&chime, &asked, &read(), at(90_000)), None);
        assert_eq!(played.lock().expect("lock").len(), 1);
    }
}
