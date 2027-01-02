//! The one place for advice (ADR 0079, section 4). Whoever sees a fact that a
//! practice is about calls [`Practices::offer`] once per event, and
//! [`Practices::withdraw`] when the fact is no longer true. This module alone
//! decides whether and when the person reads it:
//!
//! - only where the setting says "propose" for that practice and place, and
//!   never once it was refused twice for that subject;
//! - never during work: the agent it is about rests, with nothing running in
//!   the background and no scheduled prompt, and does not wait for the person;
//! - never while a permission or a question is in front of the person;
//! - never two at once: what protects the work first, then the largest
//!   measured cost; the one that is shown stays until it is answered or its
//!   fact is withdrawn, which says nothing.
//!
//! There is no clock: an advice is tied to an event, and the same event is
//! never said twice. An answer is written in the Journal with how to undo it.
//! What "yes" does is the act the practice would do by itself, never one of
//! section 2: no advice deletes work, merges on red, publishes or stops an
//! agent that works. One advice has a yes that stops agents: the close of a
//! finished mission, which stops those of it that rest, as the person's own
//! close does (ADR 0079, 5.14).

use std::collections::VecDeque;
use std::sync::{Arc, PoisonError};

use volee_core::practice::{self as rule, Class, Part, Place, Position, Scope, Subject, Verdict};
use volee_core::state::AgentState;
use volee_proto::act::Acted;
use volee_proto::practice::{Advice, Answer, SetParams};
use volee_proto::ui::{Snapshot, UiAgent};
use volee_store::NewJournalEntry;

use super::{By, Practices};
use crate::acts::acted;

/// How many answered events are remembered, so that none is said twice.
const SPENT: usize = 256;

/// What "yes" does: what was done, in words for the Journal, or why not.
pub(crate) type Act = Arc<dyn Fn() -> Result<String, String> + Send + Sync>;

/// A fact somebody saw, offered as an advice.
#[derive(Clone)]
pub(crate) struct Offer {
    /// The practice it is the advice of.
    pub(crate) practice: &'static str,
    /// Which side of the practice it is: [`Part::Act`] for an act volee does
    /// by itself under "looks after it" (nothing is then said), and
    /// [`Part::Advice`] for what is only ever advised.
    pub(crate) part: Part,
    /// Who or what it is about: what a refusal is counted for.
    pub(crate) subject: Subject,
    /// The subject as a person reads it.
    pub(crate) about: String,
    /// What names the event: the same one is never said twice.
    pub(crate) event: String,
    /// The agent whose rest it waits for, by session; none for a fact that is
    /// about no agent.
    pub(crate) agent: Option<String>,
    /// The project and the mission it applies in, for the setting.
    pub(crate) project: Option<String>,
    pub(crate) mission: Option<String>,
    /// Every project it applies in and whether that is all of them, when it is
    /// about more than one or volee is not sure: the setting is then asked as
    /// whoever made the advice asked it, and `project` is not read.
    pub(crate) projects: Option<(Vec<String>, bool)>,
    /// What was seen, with its number.
    pub(crate) seen: String,
    /// Why it matters.
    pub(crate) why: String,
    /// The measured cost, in tokens, to order those that wait.
    pub(crate) cost: u64,
    /// What "yes" does, in words, and the act itself. `None` when nothing is
    /// left to do for this event: "always" and "not now" remain.
    pub(crate) yes: Option<(String, Act)>,
    /// Where "always" sets the practice to "volee looks after it".
    pub(crate) always: Scope,
}

impl std::fmt::Debug for Offer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Offer")
            .field("practice", &self.practice)
            .field("subject", &self.subject)
            .field("event", &self.event)
            .finish_non_exhaustive()
    }
}

impl Offer {
    fn id(&self) -> String {
        id_of(self.practice, &self.subject, &self.event)
    }

    fn is_about(&self, practice: &str, subject: &Subject) -> bool {
        self.practice == practice && self.subject == *subject
    }

    fn card(&self) -> Advice {
        Advice {
            id: self.id(),
            practice: self.practice.to_owned(),
            subject: self.subject.clone(),
            about: self.about.clone(),
            seen: self.seen.clone(),
            why: self.why.clone(),
            yes: self.yes.as_ref().map(|(words, _)| words.clone()),
            always: self.always.clone(),
            does: self.does(),
        }
    }

    /// What the client that reads the yes does itself, when the act is a
    /// launch: a coordinator above a mission that grew (ADR 0084). Read from
    /// the practice and its subject, which only that advice has together.
    fn does(&self) -> Option<volee_proto::grow::Does> {
        match &self.subject {
            Subject::Mission(mission) if self.practice == rule::COORDINATOR_WORTH => {
                Some(volee_proto::grow::Does::Coordinate {
                    mission: mission.clone(),
                })
            }
            _ => None,
        }
    }

    /// What protects the work goes first, then the largest cost.
    fn rank(&self) -> (u8, std::cmp::Reverse<u64>, String) {
        let class = rule::find(self.practice).map(|practice| practice.class);
        let first = u8::from(class != Some(Class::Forced));
        (first, std::cmp::Reverse(self.cost), self.id())
    }
}

/// What names the advice `event` of `practice` about `subject`.
fn id_of(practice: &str, subject: &Subject, event: &str) -> String {
    let subject = match subject {
        Subject::Agent(id) => format!("agent:{id}"),
        Subject::Project(name) => format!("project:{name}"),
        Subject::Mission(name) => format!("mission:{name}"),
        Subject::Account => "account".to_owned(),
    };
    format!("{practice}/{subject}/{event}")
}

/// What waits to be said, and what is.
#[derive(Debug, Default)]
pub(super) struct Board {
    offers: Vec<Offer>,
    /// The one the person reads now.
    shown: Option<String>,
    /// The events that were answered, the oldest first.
    spent: VecDeque<String>,
}

/// Whether nothing holds `agent`: its turn ended, nothing it started still
/// runs, no prompt of its own is scheduled, and it does not wait for the
/// person.
fn rests(agent: &UiAgent) -> bool {
    let still = matches!(
        agent.state,
        Some(AgentState::Idle | AgentState::Done | AgentState::Stopped)
    );
    let runs = agent.drones.iter().any(|drone| drone.ended_at.is_none());
    still
        && !runs
        && agent.crons.is_none()
        && agent.waits_for_person.is_none()
        && agent.preparation.is_none()
        && !crate::waits::answered(agent)
}

/// `agent` as if its turn had ended well: what else may hold it is still
/// read by [`rests`].
fn ended_well(agent: &UiAgent) -> UiAgent {
    UiAgent {
        state: Some(AgentState::Done),
        ..agent.clone()
    }
}

/// Whether `practice` is said as an advice although the setting says that
/// volee looks after it: what is done only on a yes for now (a hand over,
/// `volee_proto::hand::ONLY_ON_A_YES`; a coordinator above a mission that
/// grows, `volee_proto::grow::ONLY_ON_A_YES`).
pub(super) fn asks_first(practice: &str, verdict: Verdict) -> bool {
    let held = practice == rule::HAND_OVER && volee_proto::hand::ONLY_ON_A_YES
        || practice == rule::COORDINATOR_WORTH && volee_proto::grow::ONLY_ON_A_YES;
    verdict == Verdict::Do && held
}

impl Practices {
    fn board(&self) -> std::sync::MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Offers an advice: call it once per event, when the fact was measured.
    /// It is kept until it is answered or withdrawn, and shown when the rules
    /// of an advice allow. A newer event for the same practice and subject
    /// takes the place of the one that waited.
    pub(crate) fn offer(&self, offer: Offer) {
        if self.is_silenced(offer.practice, &offer.subject) {
            return;
        }
        let id = offer.id();
        let mut board = self.board();
        if board.spent.contains(&id) || board.offers.iter().any(|one| one.id() == id) {
            return;
        }
        let shown = board.shown.clone();
        // The one that is read is not changed under the eyes of the person.
        (board.offers)
            .retain(|one| Some(one.id()) == shown || !one.is_about(offer.practice, &offer.subject));
        if !(board.offers.iter()).any(|one| one.is_about(offer.practice, &offer.subject)) {
            board.offers.push(offer);
        }
    }

    /// The fact is no longer true: its advice goes without a word, shown or not.
    pub(crate) fn withdraw(&self, practice: &str, subject: &Subject) {
        let mut board = self.board();
        let shown = board.shown.take();
        board.offers.retain(|one| !one.is_about(practice, subject));
        board.shown = shown.filter(|id| board.offers.iter().any(|one| one.id() == *id));
    }

    /// Whether the person answered the advice `event` of `practice` about `subject`.
    pub(crate) fn was_answered(&self, practice: &str, subject: &Subject, event: &str) -> bool {
        let board = self.board();
        (board.spent.iter()).any(|id| *id == id_of(practice, subject, event))
    }

    /// Whether the advice `event` of `practice` is on the board, shown or not.
    pub(crate) fn is_offered(&self, practice: &str, event: &str) -> bool {
        let board = self.board();
        (board.offers.iter()).any(|one| one.practice == practice && one.event == event)
    }

    /// Withdraws every advice of `practice` whose subject and event `still` does
    /// not name: what a look at the facts no longer finds.
    pub(crate) fn withdraw_unless(&self, practice: &str, still: impl Fn(&Subject, &str) -> bool) {
        let mut board = self.board();
        let shown = board.shown.take();
        (board.offers).retain(|one| one.practice != practice || still(&one.subject, &one.event));
        board.shown = shown.filter(|id| board.offers.iter().any(|one| one.id() == *id));
    }

    /// The one advice to show with `snapshot`, when there is one. Blocking.
    pub(crate) fn advice(&self, snapshot: &Snapshot) -> Option<Advice> {
        let offers = self.board().offers.clone();
        if offers.is_empty() {
            return None;
        }
        let said = self.said();
        let may = |offer: &Offer| {
            let Some(practice) = rule::find(offer.practice) else {
                return false;
            };
            // An advice about a mission whose project was not given is about a
            // project volee does not know, not about everything.
            let project = match (&offer.projects, offer.project.as_deref(), &offer.mission) {
                // Asked as whoever made it asked.
                (Some((names, true)), ..) => volee_core::practice::Project::among(names),
                (Some((names, false)), ..) => volee_core::practice::Project::NotSure(names),
                (None, None, Some(_)) => volee_core::practice::Project::NotSure(&[]),
                // In no mission and no project: an advice about everything.
                (None, project, _) => volee_core::practice::Project::or_everything(project),
            };
            let place = Place {
                project,
                mission: offer.mission.as_deref(),
            };
            let verdict = said.stance(practice, offer.part, &place).verdict;
            // What only tells has no act that volee could look after, and what is only
            // advised of a heavy conversation is never done without a yes: both are said
            // all the same.
            let tells = offer.part == Part::Advice
                && (offer.yes.is_none() || practice.name == rule::HEAVY_SESSION);
            let proposed = verdict == Verdict::Propose
                || asks_first(practice.name, verdict)
                || tells && verdict == Verdict::Do;
            // One that left the picture rests for good: the person ended it. Before
            // the first listing nobody knows who runs, and it may be at work.
            let listed = snapshot.updated_at.is_some();
            // An agent that said it is stuck ended its turn on what failed
            // twice: Claude Code may call that turn failed. For its advice
            // only, that is a rest like another.
            let stuck = offer.practice == rule::STUCK_AGENT;
            let at_rest = offer.agent.as_ref().is_none_or(|session| {
                let agent = snapshot.agents.iter().find(|a| a.session_id == *session);
                agent.map_or(listed, |agent| {
                    let failed = stuck && agent.state == Some(AgentState::Failed);
                    rests(agent) || failed && rests(&ended_well(agent))
                })
            });
            proposed && at_rest && !self.is_silenced(offer.practice, &offer.subject)
        };
        // Nothing is said over what waits for the person.
        let quiet = snapshot.decisions.is_empty();
        let mut board = self.board();
        let kept = (board.shown.as_ref())
            .and_then(|id| offers.iter().find(|offer| offer.id() == *id))
            .filter(|offer| may(offer));
        let next = kept.or_else(|| {
            let mut waiting: Vec<&Offer> = offers.iter().filter(|offer| may(offer)).collect();
            waiting.sort_by_key(|offer| offer.rank());
            waiting.first().copied()
        });
        let next = next.filter(|_| quiet);
        board.shown = next.map(Offer::id);
        next.map(Offer::card)
    }

    fn journal(&self, about: &str, ok: bool, message: &str) {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(store) = store.as_ref() else { return };
        let entry = NewJournalEntry {
            at: crate::acts::now_ms(),
            repo: "",
            branch: about,
            tip: "",
            kind: "advice",
            ok,
            automatic: false,
            message,
        };
        if let Err(error) = store.journal_add(&entry) {
            tracing::warn!(%error, "cannot write the journal");
        }
    }

    /// The person's answer to the advice `id`. One that is not shown is
    /// refused, and nothing is done. Whoever calls this checked who asks.
    /// Blocking: "yes" does the act before it returns.
    pub(crate) fn answer(&self, id: &str, answer: Answer, by: By) -> Acted {
        let offer = {
            let board = self.board();
            let shown = board.shown.as_deref() == Some(id);
            let found = board.offers.iter().find(|one| one.id() == id).cloned();
            found.filter(|_| shown)
        };
        let Some(offer) = offer else {
            return acted(false, "this advice is no longer said: nothing was done");
        };
        if answer == Answer::Yes && offer.yes.is_none() {
            return acted(
                false,
                "nothing is left to do for this one: answer always, or not now",
            );
        }
        let name = rule::find(offer.practice).map_or(offer.practice, |practice| practice.name);
        let head = format!("{name}, {}: {}", offer.about, offer.seen);
        let act = |offer: &Offer| match &offer.yes {
            Some((_, act)) => act(),
            None => Ok(String::new()),
        };
        let done = match answer {
            Answer::NotNow => {
                let silenced = self.not_now(offer.practice, &offer.subject, Some(&offer.about));
                let said = if silenced {
                    "not now, for the second time: it is not said again. The settings (,) give \
                     it back"
                } else {
                    "not now. A second \"not now\" for the same subject ends it"
                };
                self.journal(&offer.about, true, &format!("{head}. You answered {said}"));
                acted(true, said)
            }
            Answer::Yes => match act(&offer) {
                Ok(did) => {
                    let said = format!("{head}. You answered yes: {did}");
                    self.journal(&offer.about, true, &said);
                    acted(true, did)
                }
                Err(why) => {
                    let said = format!("{head}. You answered yes, and it was NOT done: {why}");
                    self.journal(&offer.about, false, &said);
                    acted(false, why)
                }
            },
            Answer::Always => {
                let set = self.set(
                    &SetParams {
                        guided: false,
                        scope: offer.always.clone(),
                        practice: Some(offer.practice.to_owned()),
                        position: Some(Position::LookAfter),
                    },
                    by,
                );
                if !set.ok {
                    return set;
                }
                let did = act(&offer);
                let scope = offer.always.says();
                let undo = "To undo: the settings (,), good practice, r on its line";
                let (ok, did) = match did {
                    Ok(did) if did.is_empty() => (true, String::new()),
                    Ok(did) => (true, format!(" Now: {did}.")),
                    Err(why) => (false, format!(" This one was NOT done: {why}.")),
                };
                let said = format!(
                    "{head}. You answered always: volee does it by itself for {scope} from now \
                     on.{did} {undo}"
                );
                self.journal(&offer.about, ok, &said);
                acted(
                    ok,
                    format!("volee looks after it for {scope} from now on.{did}"),
                )
            }
        };
        let mut board = self.board();
        board.offers.retain(|one| one.id() != id);
        board.shown = None;
        board.spent.push_back(id.to_owned());
        while board.spent.len() > SPENT {
            board.spent.pop_front();
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use volee_core::practice::{HEAVY_SESSION, QUIET_REPORTS, SAME_FILE};
    use volee_proto::ui::DecisionCard;
    use volee_store::Store;

    use super::*;

    fn practices(dir: &std::path::Path) -> Practices {
        std::fs::write(dir.join("config.lua"), "return {}").unwrap();
        let store = Store::open(&dir.join("volee.db")).unwrap();
        let practices = Practices::new(dir.join("config.lua"), Box::new(Vec::new), Some(store));
        let all = SetParams {
            guided: false,
            scope: Scope::All,
            practice: None,
            position: Some(Position::Propose),
        };
        assert!(practices.set(&all, By::Interface).ok);
        practices
    }

    fn offer(practice: &'static str, agent: &str, event: &str, cost: u64) -> Offer {
        Offer {
            practice,
            part: Part::Act,
            subject: Subject::Agent(agent.to_owned()),
            about: agent.to_owned(),
            event: event.to_owned(),
            agent: Some(agent.to_owned()),
            project: Some("shop".to_owned()),
            mission: None,
            projects: None,
            seen: format!("{agent} weighs {cost} tokens"),
            why: "each turn sends them all again".to_owned(),
            cost,
            yes: None,
            always: Scope::Project("shop".to_owned()),
        }
    }

    fn agent(id: &str, state: AgentState) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            state: Some(state),
            alive: true,
            ..UiAgent::default()
        }
    }

    fn machine(agents: Vec<UiAgent>) -> Snapshot {
        Snapshot {
            agents,
            ..Snapshot::default()
        }
    }

    #[test]
    fn an_advice_about_an_agent_that_left_the_picture_is_shown() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        practices.offer(offer(QUIET_REPORTS, "a", "e1", 10));
        // Before the first listing nobody knows who runs: it may be at work.
        assert_eq!(practices.advice(&machine(Vec::new())), None);
        // Listed, and it is not there: the person ended it, and it rests for good.
        let mut listed = machine(vec![agent("b", AgentState::Working)]);
        listed.updated_at = Some(1);
        let shown = practices.advice(&listed).expect("it is shown");
        assert_eq!(shown.about, "a");
    }

    /// volee looks after the practice, and nothing can be looked after here: it is said.
    #[test]
    fn an_advice_with_no_act_is_said_where_volee_looks_after_its_practice() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        let params = SetParams {
            guided: false,
            scope: Scope::All,
            practice: Some(HEAVY_SESSION.to_owned()),
            position: Some(Position::LookAfter),
        };
        assert!(practices.set(&params, By::Interface).ok);
        let works = machine(vec![agent("a", AgentState::Working)]);
        let mut tells = offer(HEAVY_SESSION, "a", "e1", 10);
        tells.agent = None;
        practices.offer(tells.clone());
        assert_eq!(practices.advice(&works), None);
        tells.part = Part::Advice;
        tells.event = "e2".to_owned();
        practices.offer(tells.clone());
        assert!(practices.advice(&works).is_some());
        practices.withdraw(HEAVY_SESSION, &tells.subject);
        // Nor does volee ever do this one without a yes.
        tells.event = "e3".to_owned();
        tells.yes = Some(("releases a".to_owned(), Arc::new(|| Ok(String::new()))));
        practices.offer(tells);
        assert!(practices.advice(&works).is_some());
    }

    /// An agent that said it is stuck ended its turn on what failed twice, and
    /// Claude Code may call that turn failed. It rests all the same: the
    /// advice of a fresh agent is said. Any other advice still waits for a
    /// turn that ended well.
    #[test]
    fn the_advice_for_a_stuck_agent_is_said_when_its_turn_is_called_failed() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        let mut stuck = offer(rule::STUCK_AGENT, "a", "tax/1", 0);
        stuck.part = Part::Advice;
        practices.offer(stuck);
        let failed = machine(vec![agent("a", AgentState::Failed)]);
        let said = practices.advice(&failed).expect("the advice is said");
        assert_eq!(said.about, "a");
        // While it still works, nothing is said.
        let works = machine(vec![agent("a", AgentState::Working)]);
        assert_eq!(practices.advice(&works), None);
        // Its turn failed and something it started still runs: it does not rest.
        let mut busy = agent("a", AgentState::Failed);
        busy.drones.push(volee_proto::ui::Drone::default());
        assert_eq!(practices.advice(&machine(vec![busy])), None);

        let other = tempfile::tempdir().unwrap();
        let practices = self::practices(other.path());
        practices.offer(offer(QUIET_REPORTS, "b", "e1", 10));
        let failed = machine(vec![agent("b", AgentState::Failed)]);
        assert_eq!(practices.advice(&failed), None);
    }

    #[test]
    fn an_advice_waits_for_the_rest_of_its_agent_and_for_nothing_in_front_of_the_person() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        practices.offer(offer(QUIET_REPORTS, "a", "e1", 10));
        // It works.
        let works = machine(vec![agent("a", AgentState::Working)]);
        assert_eq!(practices.advice(&works), None);
        // It rests, but something it started still runs, or a prompt is scheduled.
        let mut busy = agent("a", AgentState::Idle);
        busy.drones.push(volee_proto::ui::Drone::default());
        assert_eq!(practices.advice(&machine(vec![busy])), None);
        let mut scheduled = agent("a", AgentState::Idle);
        scheduled.crons = Some(1);
        assert_eq!(practices.advice(&machine(vec![scheduled])), None);
        // It rests, and a permission is in front of the person.
        let mut asked = machine(vec![agent("a", AgentState::Idle)]);
        let card = serde_json::json!({
            "id": "d1", "kind": "permission", "session_id": "a", "tool_name": "Bash",
            "summary": "ls", "tool_input": {}, "suggestions": [], "questions": null,
            "created_at": 1, "expires_at": 2,
        });
        (asked.decisions).push(serde_json::from_value::<DecisionCard>(card).unwrap());
        assert_eq!(practices.advice(&asked), None);
        // It rests and nothing waits: somebody with one agent and no mission reads it.
        let rests = machine(vec![agent("a", AgentState::Idle)]);
        let said = practices.advice(&rests).unwrap();
        assert_eq!((said.about.as_str(), said.yes), ("a", None));
        // An agent that is gone is not at rest.
        assert_eq!(practices.advice(&machine(Vec::new())), None);
    }

    #[test]
    fn one_at_a_time_what_protects_the_work_first_then_the_largest_cost() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        let rests = machine(vec![
            agent("a", AgentState::Idle),
            agent("b", AgentState::Idle),
        ]);
        practices.offer(offer(QUIET_REPORTS, "a", "e1", 10));
        practices.offer(offer(HEAVY_SESSION, "b", "e2", 500));
        assert_eq!(practices.advice(&rests).unwrap().practice, HEAVY_SESSION);
        // The one that is read stays, whatever comes after it.
        practices.offer(offer(HEAVY_SESSION, "a", "e3", 900));
        let shown = practices.advice(&rests).unwrap();
        assert_eq!(
            (shown.practice.as_str(), shown.about.as_str()),
            (HEAVY_SESSION, "b")
        );
        // Its fact is no longer true: it goes without a word, and the next comes.
        practices.withdraw(HEAVY_SESSION, &Subject::Agent("b".to_owned()));
        assert_eq!(practices.advice(&rests).unwrap().about, "a");
        assert_eq!(offer(SAME_FILE, "a", "e", 0).rank().0, 0, "the work first");
    }

    #[test]
    fn only_where_volee_proposes() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        let rests = machine(vec![agent("a", AgentState::Idle)]);
        practices.offer(offer(QUIET_REPORTS, "a", "e1", 10));
        for position in [Position::Never, Position::LookAfter] {
            let shop = SetParams {
                guided: false,
                scope: Scope::Project("shop".to_owned()),
                practice: None,
                position: Some(position),
            };
            assert!(practices.set(&shop, By::Interface).ok);
            assert_eq!(practices.advice(&rests), None, "{position:?}");
        }
    }

    #[test]
    fn yes_does_it_at_once_and_the_journal_says_it() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        let rests = machine(vec![agent("a", AgentState::Idle)]);
        let done = Arc::new(AtomicU32::new(0));
        let count = Arc::clone(&done);
        let mut held = offer(QUIET_REPORTS, "a", "e1", 10);
        held.yes = Some((
            "holds it".to_owned(),
            Arc::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
                Ok("held".to_owned())
            }),
        ));
        practices.offer(held.clone());
        // Nothing is done for an advice nobody reads.
        assert!(!practices.answer(&held.id(), Answer::Yes, By::Interface).ok);
        assert_eq!(done.load(Ordering::SeqCst), 0);
        let said = practices.advice(&rests).unwrap();
        assert_eq!(said.yes.as_deref(), Some("holds it"));
        let answered = practices.answer(&said.id, Answer::Yes, By::Interface);
        assert!(answered.ok, "{}", answered.message);
        assert_eq!(done.load(Ordering::SeqCst), 1);
        assert_eq!(practices.advice(&rests), None);
        // The same event is never said twice.
        practices.offer(held);
        assert_eq!(practices.advice(&rests), None);
        let store = Store::open(&dir.path().join("volee.db")).unwrap();
        let journal = store.journal(10).unwrap();
        let line = journal.iter().find(|entry| entry.kind == "advice").unwrap();
        assert!(
            line.message.contains("You answered yes: held"),
            "{}",
            line.message
        );
    }

    #[test]
    fn an_advice_in_several_projects_is_judged_as_it_was_made() {
        use volee_core::practice::CLOSE_FINISHED;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("config.lua"), "return {}").unwrap();
        let store = Store::open(&dir.path().join("volee.db")).unwrap();
        let config = dir.path().join("config.lua");
        let practices = Practices::new(config, Box::new(Vec::new), Some(store));
        // Nothing is said for everything, but that the question was answered:
        // both projects of the mission say propose.
        let set = |scope: Scope, practice: Option<&str>, position| {
            let params = SetParams {
                guided: false,
                scope,
                practice: practice.map(str::to_owned),
                position: Some(position),
            };
            assert!(practices.set(&params, By::Interface).ok);
        };
        set(Scope::All, None, Position::Never);
        for project in ["shop", "site"] {
            let scope = Scope::Project(project.to_owned());
            set(scope, Some(CLOSE_FINISHED), Position::Propose);
        }
        let mut close = offer(CLOSE_FINISHED, "a", "e1", 0);
        close.subject = Subject::Mission("refunds".to_owned());
        (close.agent, close.project) = (None, None);
        close.mission = Some("refunds".to_owned());
        close.projects = Some((vec!["shop".to_owned(), "site".to_owned()], true));
        practices.offer(close.clone());
        let rests = machine(Vec::new());
        assert!(practices.advice(&rests).is_some());
        // One of them says never: it is not shown.
        set(
            Scope::Project("site".to_owned()),
            Some(CLOSE_FINISHED),
            Position::Never,
        );
        assert_eq!(practices.advice(&rests), None);
    }

    /// While a hand over is done only on a yes, "volee looks after it" set
    /// apart for it still shows its advice, and "not now" still silences it.
    #[test]
    fn a_practice_that_asks_first_is_said_and_silenced_under_look_after_too() {
        use volee_core::practice::HAND_OVER;
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        let apart = SetParams {
            guided: false,
            scope: Scope::All,
            practice: Some(HAND_OVER.to_owned()),
            position: Some(Position::LookAfter),
        };
        assert!(practices.set(&apart, By::Interface).ok);
        let rests = machine(vec![agent("a", AgentState::Idle)]);
        practices.offer(offer(HAND_OVER, "a", "e1", 0));
        let said = practices.advice(&rests).expect("the advice shows");
        let practice = rule::find(HAND_OVER).unwrap();
        let subject = Subject::Agent("a".to_owned());
        let stance = |practices: &Practices| {
            practices.stance(practice, Part::Advice, &Place::EVERYTHING, Some(&subject))
        };
        assert_eq!(stance(&practices).verdict, Verdict::Do);
        // The second "not now" for the same agent silences it.
        assert!(practices.answer(&said.id, Answer::NotNow, By::Interface).ok);
        practices.offer(offer(HAND_OVER, "a", "e2", 0));
        let again = practices.advice(&rests).expect("it is said once more");
        assert!(
            practices
                .answer(&again.id, Answer::NotNow, By::Interface)
                .ok
        );
        assert_eq!(stance(&practices).verdict, Verdict::Nothing);
        practices.offer(offer(HAND_OVER, "a", "e3", 0));
        assert_eq!(practices.advice(&rests), None);
    }

    #[test]
    fn always_sets_the_practice_apart_in_the_scope_shown_and_says_how_to_undo() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        let rests = machine(vec![agent("a", AgentState::Idle)]);
        practices.offer(offer(QUIET_REPORTS, "a", "e1", 10));
        let said = practices.advice(&rests).unwrap();
        // Nothing is left to do for this one: yes is not an answer.
        assert!(!practices.answer(&said.id, Answer::Yes, By::Interface).ok);
        let answered = practices.answer(&said.id, Answer::Always, By::Interface);
        assert!(answered.ok, "{}", answered.message);
        let place = Place {
            project: volee_core::practice::Project::Named("shop"),
            mission: None,
        };
        let practice = rule::find(QUIET_REPORTS).unwrap();
        let stance = practices.stance(practice, Part::Act, &place, None);
        assert_eq!(stance.verdict, Verdict::Do);
        let elsewhere = practices.stance(practice, Part::Act, &Place::EVERYTHING, None);
        assert_eq!(elsewhere.verdict, Verdict::Propose);
        let store = Store::open(&dir.path().join("volee.db")).unwrap();
        let journal = store.journal(10).unwrap();
        assert!(
            (journal.iter())
                .any(|entry| entry.kind == "advice" && entry.message.contains("To undo")),
            "{journal:?}"
        );
    }

    #[test]
    fn refused_twice_for_the_same_subject_it_is_not_said_again() {
        let dir = tempfile::tempdir().unwrap();
        let practices = practices(dir.path());
        let rests = machine(vec![
            agent("a", AgentState::Idle),
            agent("b", AgentState::Idle),
        ]);
        for event in ["e1", "e2"] {
            practices.offer(offer(QUIET_REPORTS, "a", event, 10));
            let said = practices.advice(&rests).unwrap();
            assert!(practices.answer(&said.id, Answer::NotNow, By::Interface).ok);
        }
        practices.offer(offer(QUIET_REPORTS, "a", "e3", 10));
        assert_eq!(practices.advice(&rests), None);
        assert_eq!(practices.silenced().len(), 1);
        // Another subject is still told, and what was silenced can be given back.
        practices.offer(offer(QUIET_REPORTS, "b", "e4", 10));
        assert_eq!(practices.advice(&rests).unwrap().about, "b");
        let a = Subject::Agent("a".to_owned());
        assert!(practices.give_back(QUIET_REPORTS, &a).ok);
        practices.withdraw(QUIET_REPORTS, &Subject::Agent("b".to_owned()));
        practices.offer(offer(QUIET_REPORTS, "a", "e5", 10));
        assert_eq!(practices.advice(&rests).unwrap().about, "a");
    }
}
