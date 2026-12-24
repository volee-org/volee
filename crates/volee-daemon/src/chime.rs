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

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use volee_proto::ui::{DecisionKind, Snapshot};
use volee_sound::{Kind, Settings};

/// The shortest time between two sounds: questions that come one after the
/// other are one sound, not a burst.
const GAP: Duration = Duration::from_secs(3);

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
    /// The requests of the last snapshot; `None` before the first.
    requests: Option<HashSet<String>>,
    /// The agents that had finished; `None` before git was read.
    finished: Option<HashSet<String>>,
    /// The agents seen, and those among them git never answered for.
    seen: HashSet<String>,
    unread: HashSet<String>,
    last: Option<Instant>,
}

impl Heard {
    pub(crate) fn new(started: i64) -> Self {
        Self {
            started,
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

    /// The kinds that are new in `snapshot`. All of its requests and finished
    /// agents are remembered.
    fn fresh(&mut self, snapshot: &Snapshot, git: &GitRead) -> Vec<Kind> {
        let mut fresh = Vec::new();
        for card in &snapshot.decisions {
            if crate::notify::is_news(self.requests.as_ref(), card, self.started) {
                fresh.push(match card.kind {
                    DecisionKind::Question => Kind::Question,
                    DecisionKind::Permission => Kind::Permission,
                });
            }
        }
        self.requests = Some(snapshot.decisions.iter().map(|c| c.id.clone()).collect());
        if self.finishes(snapshot, git) {
            fresh.push(Kind::Finished);
        }
        fresh
    }

    /// Plays the sound `snapshot` calls for, if one: the most urgent of the
    /// new kinds that are on, unless one just played.
    pub(crate) fn hear(&mut self, chime: &Chime, snapshot: &Snapshot, git: &GitRead, now: Instant) {
        let fresh = self.fresh(snapshot, git);
        if fresh.is_empty() {
            return;
        }
        let settings = (chime.settings)();
        let Some(kind) = Kind::ALL
            .into_iter()
            .find(|kind| fresh.contains(kind) && settings.plays(*kind))
        else {
            return;
        };
        if self.last.is_some_and(|last| now.duration_since(last) < GAP) {
            return;
        }
        self.last = Some(now);
        (chime.play)(kind, &settings);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::Value;
    use volee_config::{Sound, SoundKind};
    use volee_proto::ui::{DecisionCard, UiAgent};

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
        heard.fresh(&snapshot, git) == [Kind::Finished]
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
        let now = Instant::now();
        let asked = snapshot(vec![card("q1", DecisionKind::Question)]);
        heard.hear(&chime, &asked, &read(), now);
        heard.hear(&chime, &asked, &read(), now + Duration::from_secs(10));
        assert_eq!(*played.lock().expect("lock"), [Kind::Question]);
    }

    #[test]
    fn a_question_answered_before_the_snapshot_is_built_makes_no_sound() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        let now = Instant::now();
        heard.hear(&chime, &snapshot(vec![]), &read(), now);
        assert!(played.lock().expect("lock").is_empty());
    }

    #[test]
    fn several_questions_at_once_are_one_sound() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        let now = Instant::now();
        let two = snapshot(vec![
            card("a", DecisionKind::Question),
            card("b", DecisionKind::Question),
        ]);
        heard.hear(&chime, &two, &read(), now);
        // A third, a second later, is part of the same burst.
        let three = snapshot(vec![
            card("a", DecisionKind::Question),
            card("b", DecisionKind::Question),
            card("c", DecisionKind::Question),
        ]);
        heard.hear(&chime, &three, &read(), now + Duration::from_secs(1));
        assert_eq!(played.lock().expect("lock").len(), 1);
        // Another one, well after, rings.
        let four = snapshot(vec![card("d", DecisionKind::Question)]);
        heard.hear(&chime, &four, &read(), now + Duration::from_secs(20));
        assert_eq!(played.lock().expect("lock").len(), 2);
    }

    #[test]
    fn a_permission_and_finished_work_are_silent_unless_turned_on() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        let now = Instant::now();
        let mut first = snapshot(vec![]);
        first.agents = vec![agent("w", false)];
        heard.hear(&chime, &first, &read(), now);
        let mut next = snapshot(vec![card("p", DecisionKind::Permission)]);
        next.agents = vec![agent("w", true)];
        heard.hear(&chime, &next, &read(), now + Duration::from_secs(10));
        assert!(played.lock().expect("lock").is_empty());

        let (chime, played) = recording(&all_on());
        let mut heard = Heard::default();
        heard.hear(&chime, &first, &read(), now);
        heard.hear(&chime, &next, &read(), now + Duration::from_secs(10));
        // Both are new; the permission is the more urgent, and one sound.
        assert_eq!(*played.lock().expect("lock"), [Kind::Permission]);
    }

    #[test]
    fn finished_work_that_was_already_finished_when_volee_started_is_not_news() {
        let (chime, played) = recording(&all_on());
        let mut heard = Heard::default();
        let now = Instant::now();
        let mut start = snapshot(vec![]);
        start.agents = vec![agent("old", true)];
        heard.hear(&chime, &start, &read(), now);
        assert!(played.lock().expect("lock").is_empty());
        start.agents.push(agent("new", true));
        heard.hear(&chime, &start, &read(), now + Duration::from_secs(10));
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
        assert_eq!(heard.fresh(&snapshot, &read()), []);
        let mut new = card("new", DecisionKind::Question);
        new.created_at = 100;
        snapshot.decisions.push(new);
        assert_eq!(heard.fresh(&snapshot, &read()), [Kind::Question]);
        // One its lead had first calls the person later: that is news.
        let mut late = card("late", DecisionKind::Question);
        late.created_at = 98;
        snapshot.decisions.push(late);
        assert_eq!(heard.fresh(&snapshot, &read()), [Kind::Question]);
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
                Instant::now(),
            );
            assert!(played.lock().expect("lock").is_empty());
        }
    }
}
