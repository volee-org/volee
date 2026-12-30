//! The work that is left is handed over (ADR 0079, 5.17; ADR 0085).
//!
//! A mission looks finished on the screen ([`finished::judge`], quiet for
//! `close_after`), one of its agents still holds commits nothing delivered,
//! and another open mission of the same repository may take them. Then:
//!
//! - "volee looks after it", set for this very practice: the agent is handed
//!   over when exactly one mission is sure by a fact and the case is clean
//!   (everything committed, pushed, and a merge that does not conflict). Any
//!   refusal is written once in the Journal, and nothing changes;
//! - "propose": an advice whose yes hands over, to the one sure mission or to
//!   the only one that can take it. With several and none sure, the advice
//!   names the command and offers nothing to do.
//!
//! With no mission that may take it, nothing is said: it is finished work, to
//! merge. No commit moves in any case ([`crate::hand`]).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, PoisonError};

use volee_core::practice::{HAND_OVER, Part, Place, Scope, Verdict, find};
use volee_proto::mission::parts;
use volee_proto::ui::{Place as Role, Snapshot};
use volee_store::NewJournalEntry;

use super::Service;
use crate::acts::now_ms;
use crate::hand::when::{self, Chosen, Refusal};
use crate::hand::{self, By, Case};
use crate::missions::finished;
use crate::practice::Offer;
use crate::server::Shared;

/// What was last said of the work an agent holds, by session.
#[derive(Clone, Debug, Default)]
pub(super) struct Looked {
    /// The refusals the Journal already has.
    told: HashSet<String>,
}

/// The agents that were looked at, by session.
pub(super) type Hands = HashMap<String, Looked>;

/// What volee would do of `case` alone, and why not.
pub(super) fn alone(case: &Case) -> Result<when::Target, String> {
    match when::choose(&case.targets).map_err(|why| why.says())? {
        Chosen::Sure(target) => {
            when::alone(&case.left, &target).map_err(|why| why.says())?;
            Ok(target)
        }
        Chosen::Candidate(target) => Err(format!(
            "{} may take it, and nothing proves it ({})",
            target.called,
            target.because(&case.left.from)
        )),
        Chosen::Several(names) => Err(format!(
            "{} could each take it, and nothing says which",
            names.join(", ")
        )),
    }
}

/// What the Journal says of work volee did not hand over by itself.
pub(super) fn kept(case: &Case, why: &str, volee: &str) -> String {
    format!(
        "{}, and nothing changed: {why}. Hand it over yourself when you want: `{} mission \
         handover {} <mission>`",
        case.left.says(),
        volee,
        volee_mux::shell::quote(&case.left.agent),
    )
}

fn store_and_snapshot(
    shared: &Arc<Shared>,
) -> Result<(crate::ui::LaunchStore, Arc<Snapshot>), String> {
    let snapshot = super::snapshot_of(shared).ok_or("volee does not know who runs yet")?;
    let store = crate::ui::launch_store(shared).map_err(|error| error.to_string())?;
    Ok((store, snapshot))
}

/// The advice about the work `case` holds.
fn offer(shared: &Arc<Shared>, case: &Case) -> Option<Offer> {
    let left = &case.left;
    let volee = crate::reports::program();
    let (why, event, yes) = match when::choose(&case.targets) {
        Err(Refusal::NoTarget) => return None,
        Err(why) => (why.says(), "held".to_owned(), None),
        Ok(Chosen::Several(names)) => (
            format!(
                "{} could each take it, and nothing says which. Name one: `{volee} mission \
                 handover {} <mission>`",
                names.join(", "),
                volee_mux::shell::quote(&left.agent)
            ),
            "several".to_owned(),
            None,
        ),
        Ok(Chosen::Sure(target) | Chosen::Candidate(target)) => {
            let (shared, session) = (Arc::clone(shared), case.session.clone());
            let to = target.name.clone();
            // Short, and what matters first: the window cuts what a yes does.
            let does = format!(
                "hands {} over to {}. No commit moves: it delivers them there itself",
                left.agent, target.called
            );
            let mut more = String::new();
            if !left.dirty.is_empty() {
                more.push_str(". It has files that are not committed");
            }
            if !target.conflicts.is_empty() {
                more.push_str(". The merge conflicts, and it settles that");
            }
            if left.in_mission_folder {
                more = format!(
                    "{more}. {} then stays open, since its own folder is where {} works: you \
                     close it",
                    left.from, left.agent
                );
            }
            let act: crate::practice::Act = Arc::new(move || {
                // Judged again right before, on the facts as they are then.
                let (store, snapshot) = store_and_snapshot(&shared)?;
                let by = By::Asked(volee_proto::work::Asker::person());
                hand::hand_over(&shared, &store, &snapshot, &session, Some(&to), &by, false)
            });
            (
                format!(
                    "{} can take it: {}{more}",
                    target.called,
                    target.because(&left.from)
                ),
                format!("to:{}", target.name),
                Some((does, act)),
            )
        }
    };
    Some(Offer {
        practice: HAND_OVER,
        part: Part::Advice,
        subject: hand::subject(&case.session),
        about: left.agent.clone(),
        event: format!("{}/{event}", case.key()),
        // Said when that agent rests: it is handed over only then.
        agent: Some(case.session.clone()),
        project: case.project.clone(),
        mission: Some(case.from.clone()),
        projects: None,
        seen: format!("{} ends: {}", left.from, left.says()),
        why,
        cost: 0,
        yes,
        always: case.project.clone().map_or(Scope::All, Scope::Project),
    })
}

impl Service {
    fn note_hand(&self, case: &Case, message: &str) {
        self.actions.note(&NewJournalEntry {
            at: now_ms(),
            repo: case.project.as_deref().unwrap_or_default(),
            branch: &case.from,
            tip: "",
            kind: "handover",
            ok: true,
            automatic: true,
            message,
        });
    }

    /// The work that is left in the missions that end (ADR 0079, 5.17).
    pub(super) fn left_work(&self, snapshot: &Arc<Snapshot>) {
        let Some(practice) = find(HAND_OVER) else {
            return;
        };
        let Ok(store) = crate::ui::launch_store(&self.shared) else {
            return;
        };
        // What a daemon that died left half done, whatever the setting says now.
        hand::finish(&self.shared, &store);
        let practices = &self.shared.practice;
        let now = now_ms();
        let mut seen = HashSet::new();
        let mut launches = None;
        // What was said stays said while nothing proves it false: an agent that
        // moved a moment ago, or that git could not be asked about, still holds
        // its work, and the advice the person reads is not taken from under them.
        let said = (self.handed.lock().unwrap_or_else(PoisonError::into_inner)).clone();
        for card in snapshot.missions.iter().filter(|m| m.closed_on.is_none()) {
            use finished::NotYet;
            match finished::judge(card, snapshot, now, self.values.close_after_ms) {
                Ok(_) => {}
                Err(
                    NotYet::Recent(_) | NotYet::Waits(_) | NotYet::Written(_) | NotYet::Holds(_),
                ) => {
                    let workers = parts(snapshot, &card.name);
                    let kept = workers.iter().map(|agent| &agent.session_id);
                    seen.extend(kept.filter(|session| said.contains(*session)).cloned());
                    continue;
                }
                Err(_) => continue,
            }
            for agent in parts(snapshot, &card.name) {
                if agent.place != Role::Worker {
                    continue;
                }
                let place = Place {
                    project: volee_core::practice::Project::of(agent.repo.as_deref()),
                    mission: Some(&card.name),
                };
                let subject = hand::subject(&agent.session_id);
                let stance = practices.stance(practice, Part::Advice, &place, Some(&subject));
                if stance.verdict == Verdict::Nothing {
                    continue;
                }
                if launches.is_none() {
                    launches = store.open().ok();
                }
                let Some(launches) = &launches else { return };
                let is_closing = |name: &str| store.is_closing(name);
                let case = match hand::read(snapshot, launches, &is_closing, &agent.session_id) {
                    Ok(case) => case,
                    Err(why) => {
                        tracing::trace!(agent = %agent.session_id, why = %why.says(), "no hand over");
                        let passing = matches!(why, Refusal::Busy(_) | Refusal::Unreadable(_));
                        if passing && said.contains(&agent.session_id) {
                            seen.insert(agent.session_id.clone());
                        }
                        continue;
                    }
                };
                // Taken back once: the person said no, and the command stays theirs.
                if case.record.taken_back.is_some() {
                    continue;
                }
                if case.targets.is_empty() {
                    // Finished work with nowhere else to go: to merge, as always.
                    continue;
                }
                seen.insert(case.session.clone());
                if stance.verdict == Verdict::Propose {
                    if let Some(offer) = offer(&self.shared, &case) {
                        practices.offer(offer);
                    }
                    continue;
                }
                let done = alone(&case).and_then(|target| {
                    hand::hand_over(
                        &self.shared,
                        &store,
                        snapshot,
                        &case.session,
                        Some(&target.name),
                        &By::Setting,
                        false,
                    )
                });
                if let Err(why) = done {
                    let said = kept(&case, &why, &crate::reports::program());
                    let mut hands = self.hands.lock().unwrap_or_else(PoisonError::into_inner);
                    let looked = hands.entry(case.session.clone()).or_default();
                    if looked.told.insert(format!("{}/{why}", case.key())) {
                        self.note_hand(&case, &said);
                    }
                }
            }
        }
        // Work that was delivered, handed over or taken up again takes its advice along.
        let mut before = self.handed.lock().unwrap_or_else(PoisonError::into_inner);
        for session in before.difference(&seen) {
            practices.withdraw(HAND_OVER, &hand::subject(session));
        }
        (self.hands.lock().unwrap_or_else(PoisonError::into_inner))
            .retain(|session, _| seen.contains(session));
        *before = seen;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hand::when::{Left, Sure, Target};

    fn case(targets: Vec<Target>) -> Case {
        Case {
            session: "s1".to_owned(),
            record: volee_proto::records::LaunchRecord {
                id: "l1".to_owned(),
                ..Default::default()
            },
            from: "refunds".to_owned(),
            project: Some("shop".to_owned()),
            left: Left {
                agent: "wren".to_owned(),
                from: "refunds".to_owned(),
                commits: 2,
                published: true,
                ..Left::default()
            },
            tip: "abc1234".to_owned(),
            targets,
        }
    }

    fn target(name: &str, sure: Option<Sure>) -> Target {
        Target {
            name: name.to_owned(),
            called: name.to_owned(),
            sure,
            ..Target::default()
        }
    }

    #[test]
    fn alone_only_one_sure_mission_and_a_clean_case_are_handed_over() {
        let sure = target("returns", Some(Sure::Holds(1)));
        assert_eq!(alone(&case(vec![sure.clone()])), Ok(sure.clone()));
        // A mission that is only possible is the person's to choose.
        let why = alone(&case(vec![target("returns", None)])).unwrap_err();
        assert!(why.contains("nothing proves it"), "{why}");
        let why = alone(&case(vec![target("returns", None), target("carts", None)])).unwrap_err();
        assert!(why.contains("returns, carts"), "{why}");
        let two = alone(&case(vec![
            sure.clone(),
            target("carts", Some(Sure::Asked(2))),
        ]));
        assert!(two.unwrap_err().contains("by a fact"));
        // The clean case only.
        let mut local = case(vec![sure]);
        local.left.published = false;
        assert!(alone(&local).unwrap_err().contains("only on this machine"));
    }

    /// The close of a finished mission (5.14) never takes the mission an agent
    /// was handed over to for finished while that agent has its action there,
    /// so it is never stopped by it; and the mission it left has it no more
    /// among the agents a close stops.
    #[test]
    fn the_close_of_a_finished_mission_leaves_a_handed_over_agent_alone() {
        use volee_core::state::AgentState;
        use volee_proto::ui::{MissionCard, UiAgent};
        use volee_proto::work::{Action, Step};
        let (min, now) = (60_000, 1_000 * 60_000);
        let action = |id, state, agent: &str| Action {
            id,
            state,
            at: now - 60 * min,
            started_at: Some(now - 50 * min),
            done_at: (state == Step::Done).then_some(now - 40 * min),
            agent: Some(agent.to_owned()),
            ..Action::default()
        };
        // As the hand over leaves them: the agent is of "returns", with the
        // action it was given there in its hands.
        let wren = UiAgent {
            session_id: "s1".to_owned(),
            name: Some("wren".to_owned()),
            place: Role::Worker,
            mission: Some("returns".to_owned()),
            state: Some(AgentState::Idle),
            alive: true,
            since: Some(now - 40 * min),
            ..UiAgent::default()
        };
        let left = MissionCard {
            name: "refunds".to_owned(),
            actions: vec![action(1, Step::Done, "l1")],
            ..MissionCard::default()
        };
        let joined = MissionCard {
            name: "returns".to_owned(),
            actions: vec![action(1, Step::Done, "l0"), action(2, Step::Doing, "l1")],
            ..MissionCard::default()
        };
        let snapshot = Snapshot {
            agents: vec![wren],
            missions: vec![left.clone(), joined.clone()],
            ..Snapshot::default()
        };
        assert_eq!(
            finished::judge(&joined, &snapshot, now, 10 * min),
            Err(finished::NotYet::Undone(1))
        );
        // The mission it left may look finished: no agent of it is left to stop.
        assert!(finished::judge(&left, &snapshot, now, 10 * min).is_ok());
        assert_eq!(parts(&snapshot, "refunds").len(), 0);
    }

    #[test]
    fn the_journal_says_what_was_left_why_and_the_command() {
        let said = kept(&case(Vec::new()), "two could take it", "volee");
        assert!(said.starts_with("wren holds 2 commits that refunds did not get"));
        assert!(said.contains("nothing changed: two could take it"));
        assert!(said.ends_with("`volee mission handover wren <mission>`"));
    }
}
