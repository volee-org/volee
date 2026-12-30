//! The work that is left is handed over (ADR 0079, 5.17; ADR 0085).
//!
//! A mission looks finished on the screen ([`finished::judge`], quiet for
//! `close_after`), one of its agents still holds commits nothing delivered,
//! and another open mission of the same repository may take them. Then:
//!
//! **In this version none of it runs** ([`ONLY_BY_THE_COMMAND`]): no advice is
//! made and nobody is handed over by itself, whatever the setting says. Only
//! the person's command hands over. What follows is what comes back.
//!
//! Then a hand over is done only on a yes ([`ONLY_ON_A_YES`]):
//! "volee looks after it" proposes too, and what follows about doing it alone
//! is what comes back the day the trial passes.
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
use volee_proto::hand::{ONLY_BY_THE_COMMAND, ONLY_ON_A_YES};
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

/// What a look at the work an agent holds came to.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Came {
    /// Not volee's to look at: the setting says never, the person took a hand
    /// over of that agent back, or no other mission can take it.
    Out,
    /// It is proposed: the advice.
    Offer,
    /// It was handed over by itself: the line of the Journal is written.
    Handed,
    /// It stays, and the Journal does not have this line yet.
    Kept(String),
    /// It stays, and the Journal already says why.
    Told,
}

/// One look at `case` under `verdict`, what the setting says for that agent.
/// `hand` hands it over to the mission it is given, on the facts read again.
/// While [`ONLY_ON_A_YES`] holds, nothing is done alone: it is proposed.
pub(super) fn settle(
    looked: &mut Looked,
    case: &Case,
    verdict: Verdict,
    volee: &str,
    hand: &mut dyn FnMut(&when::Target) -> Result<String, String>,
) -> Came {
    // In this version nothing is advised and nothing is done here.
    if ONLY_BY_THE_COMMAND {
        return Came::Out;
    }
    settle_when(ONLY_ON_A_YES, looked, case, verdict, volee, hand)
}

/// [`settle`], with whether a hand over needs the person's yes: the seam of
/// the tests of what volee does alone, for the day the trial passes.
fn settle_when(
    only_on_a_yes: bool,
    looked: &mut Looked,
    case: &Case,
    verdict: Verdict,
    volee: &str,
    hand: &mut dyn FnMut(&when::Target) -> Result<String, String>,
) -> Came {
    // Taken back once: the person said no, and the command stays theirs. And
    // finished work with nowhere else to go is to merge, as always.
    // And what an agent handed over to its mission delivers there is not work
    // that the one in the folder of that mission left: never proposed on.
    let out = verdict == Verdict::Nothing
        || case.record.taken_back.is_some()
        || case.targets.is_empty()
        || case.hosts;
    if out {
        return Came::Out;
    }
    if verdict == Verdict::Propose || only_on_a_yes {
        return Came::Offer;
    }
    match alone(case).and_then(|target| hand(&target)) {
        Ok(_) => Came::Handed,
        Err(why) => {
            if looked.told.insert(format!("{}/{why}", case.key())) {
                Came::Kept(kept(case, &why, volee))
            } else {
                Came::Told
            }
        }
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

/// Hands the agent of `session` over to `to`, judged again right before on the
/// facts as they are then. Blocking.
fn again(shared: &Arc<Shared>, session: &str, to: &str, by: &By) -> Result<String, String> {
    let (store, snapshot) = store_and_snapshot(shared)?;
    hand::hand_over(shared, &store, &snapshot, session, Some(to), by, false)
}

/// The projects of a mission, and whether volee is sure of them.
type Projects = (Vec<String>, bool);

/// The advice about the work `case` holds. `always` is what "always" is
/// offered for, never everything; `act` makes what the yes does, for the
/// mission it is given.
fn offer(
    case: &Case,
    (always, projects): (Scope, Projects),
    act: &dyn Fn(String) -> crate::practice::Act,
) -> Option<Offer> {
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
            let act = act(target.name.clone());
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
        // Judged as it was made: with the projects of the mission that ends.
        projects: Some(projects),
        seen: format!("{} ends: {}", left.from, left.says()),
        why,
        cost: 0,
        yes,
        always,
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
        // What a daemon that died left half done, whatever the setting says now:
        // a hand over the person asked by the command is still finished.
        hand::finish(&self.shared, &store);
        if ONLY_BY_THE_COMMAND {
            return;
        }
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
            let finished = match finished::judge(card, snapshot, now, self.values.close_after_ms) {
                Ok(finished) => finished,
                Err(
                    NotYet::Recent(_) | NotYet::Waits(_) | NotYet::Written(_) | NotYet::Holds(_),
                ) => {
                    let workers = parts(snapshot, &card.name);
                    let kept = workers.iter().map(|agent| &agent.session_id);
                    seen.extend(kept.filter(|session| said.contains(*session)).cloned());
                    continue;
                }
                Err(_) => continue,
            };
            for agent in parts(snapshot, &card.name) {
                if agent.place != Role::Worker {
                    continue;
                }
                let place = Place {
                    project: finished.project(),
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
                // Read again right before the write, as the yes of the advice does:
                // the agent may have left its rest since this round began.
                let mut hand = |target: &when::Target| {
                    again(&self.shared, &case.session, &target.name, &By::Setting)
                };
                let outcome = {
                    let mut hands = self.hands.lock().unwrap_or_else(PoisonError::into_inner);
                    let looked = hands.entry(case.session.clone()).or_default();
                    let volee = crate::reports::program();
                    settle(looked, &case, stance.verdict, &volee, &mut hand)
                };
                match outcome {
                    Came::Out => continue,
                    Came::Offer => {
                        let (shared, session) = (Arc::clone(&self.shared), case.session.clone());
                        let act = move |to: String| -> crate::practice::Act {
                            let (shared, session) = (Arc::clone(&shared), session.clone());
                            let by = By::Asked(volee_proto::work::Asker::person());
                            Arc::new(move || again(&shared, &session, &to, &by))
                        };
                        let places = (
                            finished.always(),
                            (finished.projects.clone(), finished.sure),
                        );
                        if let Some(offer) = offer(&case, places, &act) {
                            practices.offer(offer);
                        }
                    }
                    Came::Kept(said) => self.note_hand(&case, &said),
                    Came::Handed | Came::Told => {}
                }
                seen.insert(case.session.clone());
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
            hosts: false,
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

    /// One look, and the missions `hand` was asked to hand over to.
    fn looks(looked: &mut Looked, case: &Case, verdict: Verdict) -> (Came, Vec<String>) {
        let mut asked = Vec::new();
        let mut hand = |target: &Target| {
            asked.push(target.name.clone());
            Ok("Handed".to_owned())
        };
        let outcome = settle_when(false, looked, case, verdict, "volee", &mut hand);
        (outcome, asked)
    }

    fn sure() -> Case {
        case(vec![target("returns", Some(Sure::Holds(1)))])
    }

    /// In this version a hand over is only proposed (`ONLY_ON_A_YES`): under
    /// "volee looks after it", even for the clean and sure case, nothing is
    /// done alone, nothing is written, and the person is asked.
    #[test]
    fn while_a_yes_is_needed_look_after_proposes_and_never_hands_over_alone() {
        // The day the trial passes, this test goes with the line.
        let mut asked = 0;
        let mut hand = |_: &Target| {
            asked += 1;
            Ok(String::new())
        };
        let mut looked = Looked::default();
        let came = settle_when(true, &mut looked, &sure(), Verdict::Do, "volee", &mut hand);
        assert_eq!((came, asked), (Came::Offer, 0));
        assert!(looked.told.is_empty());
    }

    /// A mission that an agent was handed over to: what its branch has beyond
    /// its base is what that agent delivers there, not work its own agent left.
    /// It is neither proposed on to a third mission nor handed over alone.
    #[test]
    fn the_agent_in_the_folder_of_a_mission_that_took_one_in_is_not_looked_at() {
        let mut host = sure();
        host.hosts = true;
        for verdict in [Verdict::Do, Verdict::Propose] {
            let came = looks(&mut Looked::default(), &host, verdict);
            assert_eq!(came, (Came::Out, Vec::new()), "{verdict:?}");
        }
    }

    /// In this version volee makes no hand over advice and hands nobody over
    /// by itself, whatever the setting says: neither for the clean and sure
    /// case, nor for the one a real run met (a mission that took an agent in,
    /// proposed on to a third one), nor for a candidate.
    #[test]
    fn in_this_version_no_advice_is_made_and_nobody_is_handed_over_whatever_is_set() {
        let mut host = case(vec![target("exchanges", None)]);
        host.hosts = false;
        let cases = [
            sure(),
            host,
            case(vec![target("returns", None), target("refunds", None)]),
        ];
        for case in &cases {
            for verdict in [Verdict::Do, Verdict::Propose] {
                let mut asked = 0;
                let mut hand = |_: &Target| {
                    asked += 1;
                    Ok(String::new())
                };
                let mut looked = Looked::default();
                let came = settle(&mut looked, case, verdict, "volee", &mut hand);
                assert_eq!((came, asked), (Came::Out, 0), "{verdict:?}");
                assert!(looked.told.is_empty());
            }
        }
    }

    #[test]
    fn where_the_setting_says_never_nothing_is_looked_at() {
        let came = looks(&mut Looked::default(), &sure(), Verdict::Nothing);
        assert_eq!(came, (Came::Out, Vec::new()));
    }

    #[test]
    fn under_propose_it_is_offered_and_never_done() {
        let came = looks(&mut Looked::default(), &sure(), Verdict::Propose);
        assert_eq!(came, (Came::Offer, Vec::new()));
        // Even a case volee would not do alone is said: the person decides.
        let only = case(vec![target("returns", None)]);
        let came = looks(&mut Looked::default(), &only, Verdict::Propose);
        assert_eq!(came, (Came::Offer, Vec::new()));
    }

    #[test]
    fn by_itself_only_the_sure_and_clean_case_is_handed_over() {
        let came = looks(&mut Looked::default(), &sure(), Verdict::Do);
        assert_eq!(came, (Came::Handed, vec!["returns".to_owned()]));
        // A candidate is never done alone: said once, then nothing more.
        let mut looked = Looked::default();
        let only = case(vec![target("returns", None)]);
        let (came, asked) = looks(&mut looked, &only, Verdict::Do);
        assert!(
            matches!(&came, Came::Kept(said) if said.contains("nothing proves it")),
            "{came:?}"
        );
        assert_eq!(asked, Vec::<String>::new());
        assert_eq!(
            looks(&mut looked, &only, Verdict::Do),
            (Came::Told, Vec::new())
        );
    }

    #[test]
    fn a_hand_over_that_was_taken_back_is_neither_done_nor_offered_again() {
        let mut back = sure();
        back.record.taken_back = Some(5);
        for verdict in [Verdict::Do, Verdict::Propose] {
            let came = looks(&mut Looked::default(), &back, verdict);
            assert_eq!(came, (Came::Out, Vec::new()), "{verdict:?}");
        }
    }

    #[test]
    fn work_with_nowhere_to_go_is_not_looked_at() {
        for verdict in [Verdict::Do, Verdict::Propose] {
            let came = looks(&mut Looked::default(), &case(Vec::new()), verdict);
            assert_eq!(came, (Came::Out, Vec::new()), "{verdict:?}");
        }
    }

    /// A refusal of the hand over itself, on the facts read again, is said once.
    #[test]
    fn what_the_facts_read_again_refuse_is_kept_and_said_once() {
        let mut looked = Looked::default();
        let mut hand =
            |_: &Target| Err("wren works: an agent is handed over only at rest".to_owned());
        let came = settle_when(false, &mut looked, &sure(), Verdict::Do, "volee", &mut hand);
        assert!(
            matches!(&came, Came::Kept(said) if said.contains("wren works")),
            "{came:?}"
        );
        let came = settle_when(false, &mut looked, &sure(), Verdict::Do, "volee", &mut hand);
        assert_eq!(came, Came::Told);
    }

    /// "Always" is offered for what the mission says, never for everything.
    #[test]
    fn always_is_offered_for_the_scope_it_is_given_and_never_for_everything() {
        let act = |_: String| -> crate::practice::Act { Arc::new(|| Ok(String::new())) };
        let mut unknown = sure();
        unknown.project = None;
        let always = Scope::Mission("refunds".to_owned());
        let projects = (vec!["shop".to_owned(), "docs".to_owned()], false);
        let offer = offer(&unknown, (always.clone(), projects.clone()), &act).unwrap();
        assert_eq!(offer.always, always);
        // And it is judged with the projects of the mission, as the round asked.
        assert_eq!(offer.projects, Some(projects));
        assert!(offer.yes.is_some());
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
