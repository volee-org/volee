//! What calls the person, and what is new among it: shared by the sound and by
//! the notification, so that both speak of the same things.

use std::borrow::Cow;
use std::collections::HashSet;

use volee_proto::ui::{DecisionCard, DecisionKind, Snapshot, WaitsForPerson};
use volee_sound::Kind;

/// How many calls are remembered. Past it, one that still waits may call again.
const REMEMBERED: usize = 10_000;
/// How the id of a wait starts (ADR 0065).
const WAIT: &str = "waits:";

/// One thing that waits for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Call<'a> {
    pub(crate) id: String,
    pub(crate) session: &'a str,
    pub(crate) kind: Kind,
    /// Since when it waits.
    pub(crate) at: i64,
    /// Whether an agent asks nothing volee holds: it waits in its words.
    pub(crate) in_words: bool,
    /// What it asks, or waits for.
    pub(crate) line: Cow<'a, str>,
    /// It called before, under another id.
    known: bool,
}

/// Everything of `snapshot` that waits for the person and makes a noise.
pub(crate) fn of(snapshot: &Snapshot) -> Vec<Call<'_>> {
    let card = |card: &'_ DecisionCard| match card.kind {
        DecisionKind::Question => Kind::Question,
        DecisionKind::Permission => Kind::Permission,
    };
    let held = snapshot
        .decisions
        .iter()
        .filter(|card| !crate::prepare::cards::is_quiet(card))
        .map(|held| (held, false));
    // It rang when it was asked.
    let lapsed = snapshot.lapsed.iter().map(|lapsed| (&lapsed.card, true));
    let asked = held.chain(lapsed).map(|(asked, known)| Call {
        id: asked.id.clone(),
        session: &asked.session_id,
        kind: card(asked),
        at: asked.created_at,
        in_words: false,
        line: Cow::from(&asked.summary),
        known,
    });
    let waits = snapshot.agents.iter().filter_map(|agent| {
        let WaitsForPerson { since, why, .. } = agent.waits_for_person.as_ref()?;
        Some(Call {
            id: format!("{WAIT}{}:{since}", agent.session_id),
            session: &agent.session_id,
            kind: Kind::Question,
            at: *since,
            in_words: true,
            line: Cow::from(why),
            known: false,
        })
    });
    // What an agent launched, and only the person opens (ADR 0093), or chooses the
    // model or the effort of (ADR 0094): one question after the other.
    let beside = snapshot.beside.iter().chain(&snapshot.above);
    let beside = beside.filter_map(|waiting| {
        let asked = waiting.above.as_ref();
        Some(Call {
            id: match asked.map(|above| above.what) {
                None => format!("beside:{}", waiting.id),
                Some(what) => format!("above:{}:{what:?}", waiting.id),
            },
            session: waiting.by.session.as_deref()?,
            kind: Kind::Question,
            at: waiting.at,
            in_words: false,
            line: asked.map_or(Cow::from(&waiting.because), |above| above.asks().into()),
            known: false,
        })
    });
    asked.chain(waits).chain(beside).collect()
}

/// The calls already seen.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    /// When the daemon started, in milliseconds since the Unix epoch.
    started: i64,
    ids: HashSet<String>,
}

impl Seen {
    pub(crate) fn new(started: i64) -> Self {
        Self {
            started,
            ids: HashSet::new(),
        }
    }

    /// The ids of `calls` that are new. What waited before the daemon started
    /// already called, whenever it is seen: the first listing may fail, and a
    /// question of `ask_human` outlives the daemon.
    pub(crate) fn fresh(&mut self, calls: &[Call<'_>]) -> HashSet<String> {
        let fresh = calls
            .iter()
            .filter(|call| !call.known && call.at >= self.started && !self.ids.contains(&call.id));
        let fresh = fresh.map(|call| call.id.clone()).collect();
        // One that works for a moment on a report, or that a listing missed, then
        // waits for the same thing again calls once.
        if self.ids.len() >= REMEMBERED {
            self.ids.clear();
        }
        self.ids.extend(calls.iter().map(|call| call.id.clone()));
        fresh
    }

    pub(crate) fn has(&self, id: &str) -> bool {
        self.ids.contains(id)
    }
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::UiAgent;

    use super::*;

    fn waiting(since: Option<i64>) -> Snapshot {
        let waits_for_person = since.map(|since| WaitsForPerson {
            since,
            why: "the key".to_owned(),
            declared: true,
        });
        Snapshot {
            agents: vec![UiAgent {
                session_id: "s".to_owned(),
                waits_for_person,
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        }
    }

    fn news(seen: &mut Seen, snapshot: &Snapshot) -> usize {
        seen.fresh(&of(snapshot)).len()
    }

    #[test]
    fn a_wait_calls_once_though_the_agent_works_in_between() {
        let mut seen = Seen::new(100);
        assert_eq!(news(&mut seen, &waiting(Some(50))), 0, "before the daemon");
        assert_eq!(news(&mut seen, &waiting(Some(200))), 1);
        assert_eq!(news(&mut seen, &waiting(None)), 0);
        assert_eq!(news(&mut seen, &waiting(Some(200))), 0);
        assert_eq!(news(&mut seen, &waiting(Some(300))), 1);
        // Missed by one listing, it is not new when it comes back.
        assert_eq!(news(&mut seen, &Snapshot::default()), 0);
        assert_eq!(news(&mut seen, &waiting(Some(300))), 0);
    }

    #[test]
    fn a_launch_that_waits_for_the_person_calls_once() {
        let mut waiting = volee_proto::subject::Waiting {
            id: 2,
            at: 200,
            by: volee_proto::work::Asker::agent("s", "boss"),
            ..volee_proto::subject::Waiting::default()
        };
        let snapshot = |waiting: &volee_proto::subject::Waiting| Snapshot {
            beside: vec![waiting.clone()],
            ..Snapshot::default()
        };
        let mut seen = Seen::new(100);
        assert_eq!(news(&mut seen, &snapshot(&waiting)), 1);
        assert_eq!(news(&mut seen, &snapshot(&waiting)), 0);
        // What the person typed themself does not call them.
        (waiting.id, waiting.by) = (3, volee_proto::work::Asker::person());
        assert_eq!(news(&mut seen, &snapshot(&waiting)), 0);
    }

    /// The first listing failed, and gave nobody.
    #[test]
    fn what_waited_before_the_daemon_started_calls_nobody_whenever_it_is_seen() {
        let mut seen = Seen::new(100);
        assert_eq!(news(&mut seen, &Snapshot::default()), 0);
        assert_eq!(news(&mut seen, &waiting(Some(50))), 0);
        assert_eq!(news(&mut seen, &waiting(Some(150))), 1);
    }
}
