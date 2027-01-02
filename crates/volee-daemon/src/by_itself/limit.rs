//! The limit of the subscription (ADR 0094, point 6): what goes on now, for the Journal, and
//! the one advice, when the limit comes near.

use std::sync::Arc;

use volee_core::practice::{Part, QUOTA_STOP, Scope, Subject, find};
use volee_proto::ui::Snapshot;

use super::Service;
use crate::acts::now_ms;
use crate::practice::Offer;
use crate::share::note;
use crate::usage::Reader;

/// `recent_use`: what was used for this long says what to pause first. A default, not
/// measured.
const RECENT_MS: i64 = 60 * 60 * 1000;

/// How many agents the advice names.
const NAMED: usize = 3;

impl Service {
    /// One look: what stays, what goes on, what is said.
    pub(super) fn near_the_limit(&self, snapshot: &Snapshot) {
        let (limit, practices) = (&self.shared.limit, &self.shared.practice);
        if let Some(said) = practices.limit() {
            limit.set_near(said.near);
        }
        let now = now_ms();
        for (held, why) in limit.gone(now) {
            let said = crate::limit::goes_says(&held, why);
            self.actions
                .note(&note(&crate::limit::of(&held), &said, now));
        }
        practices.keep_limit(limit);
        // Another window, a reset or a yes: the advice leaves with its fact.
        let near = limit.near(now).filter(|(.., agreed)| !agreed);
        let event = near.as_ref().map(|(event, ..)| event.clone());
        practices.withdraw_unless(QUOTA_STOP, |_, said| Some(said) == event.as_deref());
        let Some((event, seen, until, _)) = near else {
            return;
        };
        if find(QUOTA_STOP).is_none()
            || practices.was_answered(QUOTA_STOP, &Subject::Account, &event)
            || practices.is_offered(QUOTA_STOP, &event)
        {
            return;
        }
        let first = self.largest(snapshot, now);
        let shared = Arc::clone(&self.shared);
        practices.offer(Offer {
            practice: QUOTA_STOP,
            part: Part::Act,
            subject: Subject::Account,
            about: "your subscription".to_owned(),
            event,
            agent: None,
            project: None,
            mission: None,
            projects: None,
            seen,
            why: if first.is_empty() {
                "at the limit every agent stops in the middle of its work".to_owned()
            } else {
                format!(
                    "at the limit every agent stops in the middle of its work; the largest use \
                     in the last hour: {}",
                    first.join(", ")
                )
            },
            cost: 0,
            yes: Some((
                format!(
                    "starts nothing more until {until}: next actions and the launches of agents \
                     wait, then go on one at a time; agents at work end what they do, and your \
                     own launches never wait"
                ),
                Arc::new(move || shared.limit.say_yes(now_ms())),
            )),
            always: Scope::All,
        });
    }

    /// The agents of missions that used the most in the last hour, the largest first,
    /// without those the person has open in a live view: what they write to is theirs.
    fn largest(&self, snapshot: &Snapshot, now: i64) -> Vec<String> {
        let Some(reader) = Reader::of(&self.shared) else {
            return Vec::new();
        };
        let used = reader.since(now - RECENT_MS).unwrap_or_else(|error| {
            tracing::debug!(%error, "what was used in the last hour cannot be read");
            Vec::new()
        });
        let named = used.iter().filter_map(|session| {
            let agent = (snapshot.agents.iter()).find(|agent| agent.session_id == *session)?;
            let may =
                agent.alive && agent.mission.is_some() && self.shared.views.of(session).is_empty();
            may.then(|| volee_proto::mission::display_name(agent))
        });
        named.take(NAMED).collect()
    }
}
