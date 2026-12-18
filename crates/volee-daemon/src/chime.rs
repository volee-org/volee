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

/// What was already heard.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    requests: HashSet<String>,
    /// The agents that had finished at the last snapshot; `None` before the
    /// first, which only tells where things stand: a daemon that restarts
    /// does not ring for every agent that finished last week.
    finished: Option<HashSet<String>>,
    last: Option<Instant>,
}

impl Heard {
    /// The kinds that are new in `snapshot`. All of its requests and finished
    /// agents are remembered.
    fn fresh(&mut self, snapshot: &Snapshot) -> Vec<Kind> {
        let mut fresh = Vec::new();
        for card in &snapshot.decisions {
            if !self.requests.contains(&card.id) {
                fresh.push(match card.kind {
                    DecisionKind::Question => Kind::Question,
                    DecisionKind::Permission => Kind::Permission,
                });
            }
        }
        self.requests = snapshot.decisions.iter().map(|c| c.id.clone()).collect();
        let finished: HashSet<String> = snapshot
            .agents
            .iter()
            .filter(|agent| agent.finished)
            .map(|agent| agent.session_id.clone())
            .collect();
        if let Some(before) = &self.finished
            && finished.iter().any(|id| !before.contains(id))
        {
            fresh.push(Kind::Finished);
        }
        self.finished = Some(finished);
        fresh
    }

    /// Plays the sound `snapshot` calls for, if one: the most urgent of the
    /// new kinds that are on, unless one just played.
    pub(crate) fn hear(&mut self, chime: &Chime, snapshot: &Snapshot, now: Instant) {
        let fresh = self.fresh(snapshot);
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
        heard.hear(&chime, &asked, now);
        heard.hear(&chime, &asked, now + Duration::from_secs(10));
        assert_eq!(*played.lock().expect("lock"), [Kind::Question]);
    }

    #[test]
    fn a_question_answered_before_the_snapshot_is_built_makes_no_sound() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        let now = Instant::now();
        heard.hear(&chime, &snapshot(vec![]), now);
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
        heard.hear(&chime, &two, now);
        // A third, a second later, is part of the same burst.
        let three = snapshot(vec![
            card("a", DecisionKind::Question),
            card("b", DecisionKind::Question),
            card("c", DecisionKind::Question),
        ]);
        heard.hear(&chime, &three, now + Duration::from_secs(1));
        assert_eq!(played.lock().expect("lock").len(), 1);
        // Another one, well after, rings.
        let four = snapshot(vec![card("d", DecisionKind::Question)]);
        heard.hear(&chime, &four, now + Duration::from_secs(20));
        assert_eq!(played.lock().expect("lock").len(), 2);
    }

    #[test]
    fn a_permission_and_finished_work_are_silent_unless_turned_on() {
        let (chime, played) = recording(&Sound::default());
        let mut heard = Heard::default();
        let now = Instant::now();
        let mut first = snapshot(vec![]);
        first.agents = vec![agent("w", false)];
        heard.hear(&chime, &first, now);
        let mut next = snapshot(vec![card("p", DecisionKind::Permission)]);
        next.agents = vec![agent("w", true)];
        heard.hear(&chime, &next, now + Duration::from_secs(10));
        assert!(played.lock().expect("lock").is_empty());

        let (chime, played) = recording(&all_on());
        let mut heard = Heard::default();
        heard.hear(&chime, &first, now);
        heard.hear(&chime, &next, now + Duration::from_secs(10));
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
        heard.hear(&chime, &start, now);
        assert!(played.lock().expect("lock").is_empty());
        start.agents.push(agent("new", true));
        heard.hear(&chime, &start, now + Duration::from_secs(10));
        assert_eq!(*played.lock().expect("lock"), [Kind::Finished]);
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
                Instant::now(),
            );
            assert!(played.lock().expect("lock").is_empty());
        }
    }
}
