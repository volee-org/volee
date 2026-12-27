//! What calls the person, and what is new among it: shared by the sound and by
//! the notification, so that both speak of the same things.

use std::collections::HashSet;

use volee_proto::ui::{DecisionCard, DecisionKind, Snapshot, WaitsForPerson};
use volee_sound::Kind;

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
    pub(crate) line: &'a str,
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
        line: &asked.summary,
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
            line: why,
            known: false,
        })
    });
    asked.chain(waits).collect()
}

/// The calls already seen.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    /// When the daemon started, in milliseconds since the Unix epoch.
    started: i64,
    /// `None` before the first snapshot.
    ids: Option<HashSet<String>>,
}

impl Seen {
    pub(crate) fn new(started: i64) -> Self {
        Self { started, ids: None }
    }

    /// The ids of `calls`, all of `snapshot`, that are new. Before the first
    /// snapshot, what was asked before the daemon started already called: a
    /// question of `ask_human` outlives it.
    pub(crate) fn fresh(&mut self, snapshot: &Snapshot, calls: &[Call<'_>]) -> HashSet<String> {
        let fresh = calls.iter().filter(|call| {
            !call.known
                && match &self.ids {
                    Some(ids) => !ids.contains(&call.id),
                    None => call.at >= self.started,
                }
        });
        let fresh = fresh.map(|call| call.id.clone()).collect();
        let mut ids: HashSet<String> = calls.iter().map(|call| call.id.clone()).collect();
        // One that works for a moment, on a report, then waits for the same
        // thing again calls once.
        let there = |id: &String| {
            let session = id
                .strip_prefix(WAIT)
                .and_then(|rest| rest.rsplit_once(':'))
                .map(|(session, _)| session);
            session.is_some_and(|session| snapshot.agents.iter().any(|a| a.session_id == session))
        };
        ids.extend(
            self.ids
                .take()
                .unwrap_or_default()
                .into_iter()
                .filter(there),
        );
        self.ids = Some(ids);
        fresh
    }

    pub(crate) fn has(&self, id: &str) -> bool {
        self.ids.as_ref().is_some_and(|ids| ids.contains(id))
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
        seen.fresh(snapshot, &of(snapshot)).len()
    }

    #[test]
    fn a_wait_calls_once_though_the_agent_works_in_between() {
        let mut seen = Seen::new(100);
        assert_eq!(news(&mut seen, &waiting(Some(50))), 0, "before the daemon");
        assert_eq!(news(&mut seen, &waiting(Some(200))), 1);
        assert_eq!(news(&mut seen, &waiting(None)), 0);
        assert_eq!(news(&mut seen, &waiting(Some(200))), 0);
        assert_eq!(news(&mut seen, &waiting(Some(300))), 1);
        // Forgotten with its agent.
        news(&mut seen, &Snapshot::default());
        assert_eq!(seen.ids, Some(HashSet::new()));
    }
}
