//! An agent that is stuck (ADR 0079, 5.15). After two failed tries on the same
//! problem its brief tells it to stop and to say so: `volee done --stuck
//! "<what I tried, what I saw>"`. The action is then marked stuck, not done,
//! and its lines are kept with it.
//!
//! What volee does of it is bounded by ADR 0015: it only adds a proposed action
//! to the mission, whose words carry the lines of the agent. The person, or the
//! lead above, starts it as any proposed action (ADR 0061), and a fresh agent
//! takes it. Nothing is started here, and the agent that was stuck is never
//! stopped.

use std::fmt::Write as _;
use std::sync::{Arc, PoisonError, Weak};

use volee_core::practice::{self as rule, Part, STUCK_AGENT, Subject, Verdict};
use volee_proto::records::LaunchRecord;
use volee_proto::ui::Snapshot;
use volee_proto::work::{Action, Asker, Origin, Step};
use volee_store::NewJournalEntry;

use super::acts::Here;
use super::{add, closed_list, record_of};
use crate::practice::{Act, Offer, Practices};
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// How many lines of the agent are kept: what it tried and what it saw, not
/// its whole conversation.
pub(super) const LINES: usize = 6;

/// How long one kept line may be, in characters.
const LINE: usize = 300;

/// The lines of an agent as they are kept, and how many lines were cut.
pub(super) fn kept(text: &str) -> (String, usize) {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let short = |line: &str| {
        if line.chars().count() > LINE {
            let cut: String = line.chars().take(LINE - 1).collect();
            format!("{cut}…")
        } else {
            line.to_owned()
        }
    };
    let first: Vec<String> = lines.by_ref().take(LINES).map(short).collect();
    (first.join("\n"), lines.count())
}

/// What an agent said it is stuck on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Stuck {
    /// The mission, by name.
    pub(super) mission: String,
    /// The action it was stuck on, and its goal.
    pub(super) id: u32,
    pub(super) goal: String,
    /// The session of the agent.
    pub(super) session: String,
    /// The project it works in, when volee knows it.
    pub(super) project: Option<String>,
    /// The agent, as who proposes the next action.
    pub(super) by: Asker,
    /// What it tried and what it saw, as kept.
    pub(super) lines: String,
}

/// What the agent that said it is stuck is answered.
pub(super) fn noted(id: u32, cut: usize) -> String {
    let mut said = format!("action {id} is noted as stuck, not done");
    if cut > 0 {
        let _ = write!(
            said,
            " (volee kept your first {LINES} lines and cut {cut} more)"
        );
    }
    said.push_str(
        ". Who is above reads your lines, and a fresh agent may be proposed with them: try no \
         third way, and end your turn",
    );
    said
}

impl Stuck {
    /// What the caller of `here` said of `action`, when it is an agent.
    pub(super) fn of(here: &Here, mission: &str, action: &Action, lines: String) -> Option<Self> {
        let session = here.by.session.clone()?;
        let agent = here
            .snapshot
            .agents
            .iter()
            .find(|a| a.session_id == session);
        Some(Self {
            mission: mission.to_owned(),
            id: action.id,
            goal: action.goal.clone(),
            project: agent.and_then(|a| a.repo.clone()),
            session,
            by: here.by.clone(),
            lines,
        })
    }

    /// The request the proposed action comes from: it is added once.
    fn key(&self) -> String {
        format!("stuck-{}", self.id)
    }

    /// Who the advice is about, and what names it: the same one is never said
    /// twice.
    fn subject(&self) -> Subject {
        Subject::Agent(self.session.clone())
    }

    fn event(&self) -> String {
        format!("{}/{}", self.mission, self.id)
    }

    /// Where it stands for the setting: an agent in a project volee does not
    /// know is not about everything.
    fn stands(&self) -> crate::practice::stands::Stands {
        crate::practice::stands::Stands::of(self.project.as_deref(), Some(&self.mission))
    }

    /// The advice of a fresh agent, whose yes is `yes`.
    fn offer(&self, yes: Act) -> Offer {
        let who = self.by.spoken();
        Offer {
            practice: STUCK_AGENT,
            part: Part::Advice,
            subject: self.subject(),
            about: who.clone(),
            event: self.event(),
            agent: Some(self.session.clone()),
            always: self.stands().always(),
            project: self.project.clone(),
            mission: Some(self.mission.clone()),
            projects: self.stands().unsure(),
            seen: format!("{who} is stuck on action {} after two tries", self.id),
            why: "a third way in the same conversation carries the two that failed; a fresh \
                  agent starts from what was learnt, in its own words"
                .to_owned(),
            cost: 0,
            yes: Some((
                format!(
                    "proposes an action for a fresh agent, with its lines. You start it; {who} \
                     is not stopped"
                ),
                yes,
            )),
        }
    }

    /// The words of the proposed action: its first line is its goal.
    fn words(&self) -> String {
        format!(
            "Take over action {} with a fresh agent: {} was stuck on it after two tries\n\nThe \
             action: {}\n\nWhat {} tried and saw, in its own words:\n{}",
            self.id,
            self.by.spoken(),
            self.goal,
            self.by.spoken(),
            self.lines
        )
    }
}

/// Adds the proposed action a fresh agent takes, once. What was done, in
/// words, or why not. Blocking.
pub(super) fn propose(store: &LaunchStore, stuck: &Stuck, now: i64) -> Result<String, String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let launches = store.open()?;
    let name = &stuck.mission;
    let Some(mission) = record_of(&launches, name) else {
        return Err(format!("the mission {name} is closed"));
    };
    let key = stuck.key();
    let same = |id: u32| format!("action {id} of {name} is proposed already");
    if let Some(there) = mission
        .actions
        .iter()
        .find(|a| a.key.as_ref() == Some(&key))
    {
        return Ok(same(there.id));
    }
    if let Some(why) = closed_list(mission) {
        return Err(why.to_owned());
    }
    let mut id = None;
    let written = store.rewrite(&mission.id, |record| {
        let number = add(
            record,
            &stuck.words(),
            Origin::Proposed,
            stuck.by.clone(),
            now,
        );
        if let Some(action) = record.actions.iter_mut().find(|a| a.id == number) {
            (action.key, action.fresh) = (Some(key.clone()), true);
        }
        id = Some(number);
    })?;
    match id.filter(|_| written) {
        Some(id) => Ok(format!(
            "action {id} is proposed in {name}: a fresh agent takes over action {} with what {} \
             learnt. It starts only when you, or the lead above, start it",
            stuck.id,
            stuck.by.spoken()
        )),
        None => Err("the mission was closed meanwhile".to_owned()),
    }
}

/// What "yes" does, from the one place for advice.
fn yes(shared: &Weak<Shared>, stuck: &Stuck) -> Result<String, String> {
    let shared = shared.upgrade().ok_or("volee is stopping")?;
    let store = crate::ui::launch_store(&shared).map_err(|error| error.to_string())?;
    let did = propose(&store, stuck, crate::acts::now_ms())?;
    crate::ui::launches_changed(&shared);
    Ok(format!(
        "{did}. To undo it: drop that action in the mission"
    ))
}

fn journal(shared: &Shared, stuck: &Stuck, ok: bool, message: &str) {
    let Some(actions) = shared.services.get().and_then(|s| s.actions.clone()) else {
        return;
    };
    actions.note(&NewJournalEntry {
        at: crate::acts::now_ms(),
        repo: "",
        branch: &stuck.mission,
        tip: "",
        kind: "advice",
        ok,
        automatic: true,
        message,
    });
}

/// What volee does once an agent said it is stuck, by the setting: under
/// "volee proposes", the advice of a fresh agent, said when that agent rests;
/// where the practice is looked after, the proposed action itself, told in the
/// Journal; under "never", nothing. Whatever the setting, nothing is started
/// and nobody is stopped.
pub(super) async fn follow(shared: &Arc<Shared>, stuck: Stuck) {
    let Some(practice) = rule::find(STUCK_AGENT) else {
        return;
    };
    let subject = Subject::Agent(stuck.session.clone());
    let verdict = {
        let (shared, stuck, subject) = (Arc::clone(shared), stuck.clone(), subject.clone());
        blocking(move || {
            let stands = stuck.stands();
            let place = stands.place();
            let stance = (shared.practice).stance(practice, Part::Advice, &place, Some(&subject));
            stance.verdict
        })
        .await
    };
    let who = stuck.by.spoken();
    let seen = format!("{who} is stuck on action {} after two tries", stuck.id);
    match verdict {
        Ok(Verdict::Nothing) | Err(_) => {}
        Ok(Verdict::Do) => {
            let (store, now) = (crate::ui::launch_store(shared), crate::acts::now_ms());
            let Ok(store) = store else { return };
            let proposed = stuck.clone();
            let done = blocking(move || propose(&store, &proposed, now));
            match done.await {
                Ok(Ok(did)) => {
                    let said = format!(
                        "{seen}: {did}. Nothing was started and {who} was not stopped. To undo \
                         it: drop that action in the mission"
                    );
                    journal(shared, &stuck, true, &said);
                    crate::ui::launches_changed(shared);
                }
                Ok(Err(why)) => {
                    let said = format!("{seen}, and no fresh agent was proposed: {why}");
                    journal(shared, &stuck, false, &said);
                }
                Err(error) => tracing::warn!(%error, "a stuck agent was not followed"),
            }
        }
        Ok(Verdict::Propose) => {
            let (weak, asked) = (Arc::downgrade(shared), stuck.clone());
            let act: Act = Arc::new(move || yes(&weak, &asked));
            shared.practice.offer(stuck.offer(act));
        }
    }
}

/// The stuck actions of `launches`, the open missions, that still wait for a
/// fresh agent: marked stuck, in a mission whose list is open, and for which no
/// action was proposed. The mark on the action is all that is read, so a daemon
/// that starts again finds them. `snapshot` only says the project.
pub(super) fn waiting(launches: &[LaunchRecord], snapshot: &Snapshot) -> Vec<Stuck> {
    let mut found = Vec::new();
    let missions = launches.iter().filter(|record| {
        record.kind == volee_proto::ui::Place::Mission && closed_list(record).is_none()
    });
    for mission in missions {
        let Some(name) = mission.mission.as_deref() else {
            continue;
        };
        for action in &mission.actions {
            let by = action.done_by.as_ref().filter(|_| action.stuck);
            let Some((by, session)) = by.and_then(|by| Some((by, by.session.clone()?))) else {
                continue;
            };
            let key = format!("stuck-{}", action.id);
            let taken_over = mission.actions.iter().any(|a| a.key.as_ref() == Some(&key));
            if action.state != Step::Done || taken_over {
                continue;
            }
            let of = |agent: &&volee_proto::ui::UiAgent| agent.session_id == session;
            let near = |agent: &&volee_proto::ui::UiAgent| agent.mission.as_deref() == Some(name);
            let agents = &snapshot.agents;
            let agent = agents.iter().find(of).or_else(|| agents.iter().find(near));
            found.push(Stuck {
                mission: name.to_owned(),
                id: action.id,
                goal: action.goal.clone(),
                project: agent.and_then(|agent| agent.repo.clone()),
                session,
                by: by.clone(),
                lines: action.result.clone().unwrap_or_default(),
            });
        }
    }
    found
}

/// Makes the advice of `practices` say what `stuck` says, and nothing else:
/// each one is offered where the setting proposes (the same event is never said
/// twice), and an advice whose action was taken over, or whose mission is
/// closed, goes without a word. Blocking.
pub(super) fn settle(practices: &Practices, stuck: &[Stuck], yes: &dyn Fn(&Stuck) -> Act) {
    let Some(practice) = rule::find(STUCK_AGENT) else {
        return;
    };
    practices.withdraw_unless(STUCK_AGENT, |subject, event| {
        (stuck.iter()).any(|one| one.subject() == *subject && one.event() == event)
    });
    for one in stuck {
        let stands = one.stands();
        let stance = practices.stance(
            practice,
            Part::Advice,
            &stands.place(),
            Some(&one.subject()),
        );
        // Where volee looks after it, the action was proposed when the agent said
        // it: one the person dropped since is not proposed again.
        if stance.verdict == Verdict::Propose {
            practices.offer(one.offer(yes(one)));
        }
    }
}

/// One look at the stuck actions of the open missions (ADR 0079, 5.15): the
/// advice lives in memory, and is built again from what the missions say.
/// Blocking.
pub(crate) fn look(shared: &Arc<Shared>, snapshot: &Snapshot) {
    let Ok(store) = crate::ui::launch_store(shared) else {
        return;
    };
    let Ok(launches) = store.open() else {
        return;
    };
    let weak = Arc::downgrade(shared);
    let act = |stuck: &Stuck| -> Act {
        let (weak, asked) = (weak.clone(), stuck.clone());
        Arc::new(move || yes(&weak, &asked))
    };
    settle(&shared.practice, &waiting(&launches, snapshot), &act);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_of_an_agent_are_bounded_and_the_cut_is_counted() {
        let (lines, cut) = kept("I tried a\n\n  and b  \nI saw c");
        assert_eq!((lines.as_str(), cut), ("I tried a\nand b\nI saw c", 0));
        let long: Vec<String> = (1..=9).map(|n| format!("line {n}")).collect();
        let (lines, cut) = kept(&long.join("\n"));
        assert_eq!(lines.lines().count(), LINES);
        assert_eq!(cut, 3);
        assert!(lines.ends_with("line 6"));
        let (line, cut) = kept(&"x".repeat(LINE + 50));
        assert_eq!((line.chars().count(), cut), (LINE, 0));
        assert!(line.ends_with('…'));
    }

    /// The mission `cart`, whose action 3 its agent `s-1` was stuck on.
    fn cart() -> LaunchRecord {
        let action = |id: u32, goal: &str| Action {
            id,
            goal: goal.to_owned(),
            state: Step::Done,
            done_by: Some(Asker::agent("s-1", "cart-3")),
            done_at: Some(i64::from(id)),
            result: Some("done".to_owned()),
            ..Action::default()
        };
        let mut stuck = action(3, "fix the total");
        (stuck.stuck, stuck.result) = (true, Some("tried a: saw b".to_owned()));
        LaunchRecord {
            id: "m-cart".to_owned(),
            kind: volee_proto::ui::Place::Mission,
            mission: Some("cart".to_owned()),
            actions: vec![action(2, "add the tax"), stuck],
            ..LaunchRecord::default()
        }
    }

    /// The picture, listed: `s-1` in the given state when it is there.
    fn picture(state: Option<volee_core::state::AgentState>) -> Snapshot {
        let agent = |state| volee_proto::ui::UiAgent {
            session_id: "s-1".to_owned(),
            repo: Some("shop".to_owned()),
            mission: Some("cart".to_owned()),
            state: Some(state),
            alive: true,
            ..volee_proto::ui::UiAgent::default()
        };
        Snapshot {
            agents: state.map(agent).into_iter().collect(),
            updated_at: Some(1),
            ..Snapshot::default()
        }
    }

    /// A daemon that just started, where the person chose that volee proposes.
    fn started(dir: &std::path::Path) -> Practices {
        let file = dir.join("config.lua");
        std::fs::write(&file, r#"return { practice = "propose" }"#).unwrap();
        let store = volee_store::Store::open(&dir.join("volee.db")).unwrap();
        Practices::new(file, Box::new(Vec::new), Some(store))
    }

    fn nothing(_: &Stuck) -> Act {
        Arc::new(|| Ok(String::new()))
    }

    #[test]
    fn a_stuck_action_is_read_from_its_mark_until_it_is_taken_over() {
        use volee_core::state::AgentState::Idle;
        let found = waiting(&[cart()], &picture(Some(Idle)));
        let [stuck] = found.as_slice() else {
            panic!("one action is stuck: {found:?}");
        };
        assert_eq!((stuck.mission.as_str(), stuck.id), ("cart", 3));
        assert_eq!(stuck.goal, "fix the total");
        assert_eq!(stuck.session, "s-1");
        assert_eq!(stuck.by.spoken(), "cart-3");
        assert_eq!(stuck.lines, "tried a: saw b");
        assert_eq!(stuck.project.as_deref(), Some("shop"));
        // Its agent left the picture: it is still stuck.
        assert_eq!(waiting(&[cart()], &picture(None)).len(), 1);
        // A fresh agent was proposed for it: nothing is left to advise.
        let mut taken = cart();
        let mut over = taken.actions[0].clone();
        (over.id, over.key) = (4, Some("stuck-3".to_owned()));
        taken.actions.push(over);
        assert_eq!(waiting(&[taken], &picture(Some(Idle))), []);
        // The release of its version started: its list is closed.
        let mut frozen = cart();
        let mut release = frozen.actions[0].clone();
        (release.id, release.release, release.state) = (5, true, Step::Doing);
        frozen.actions.push(release);
        assert!(closed_list(&frozen).is_some());
        assert_eq!(waiting(&[frozen], &picture(Some(Idle))), []);
        // A closed mission is not among the open ones.
        assert_eq!(waiting(&[], &picture(Some(Idle))), []);
    }

    #[test]
    fn the_advice_is_built_again_at_start_and_goes_with_its_cause() {
        use volee_core::state::AgentState::{Idle, Working};
        let dir = tempfile::tempdir().unwrap();
        // Nothing was kept of the advice the daemon before had offered.
        let practices = started(dir.path());
        let rests = picture(Some(Idle));
        assert_eq!(practices.advice(&rests), None);
        settle(&practices, &waiting(&[cart()], &rests), &nothing);
        let shown = practices.advice(&rests).expect("the advice is back");
        assert_eq!(shown.seen, "cart-3 is stuck on action 3 after two tries");
        // It waits for the rest of its agent, and is shown once that one left.
        let works = picture(Some(Working));
        assert_eq!(practices.advice(&works), None);
        let left = picture(None);
        settle(&practices, &waiting(&[cart()], &left), &nothing);
        assert!(practices.advice(&left).is_some());
        // A second look says nothing twice.
        settle(&practices, &waiting(&[cart()], &rests), &nothing);
        assert_eq!(practices.advice(&rests).map(|one| one.id), Some(shown.id));
        // The mission was closed: its advice goes, and no yes is left to say so.
        settle(&practices, &waiting(&[], &rests), &nothing);
        assert_eq!(practices.advice(&rests), None);
    }

    #[test]
    fn the_proposed_action_carries_the_lines_and_names_who_wrote_them() {
        let stuck = Stuck {
            mission: "cart".to_owned(),
            id: 3,
            goal: "fix the total".to_owned(),
            session: "s-1".to_owned(),
            project: None,
            by: Asker::agent("s-1", "cart-3"),
            lines: "tried a: saw b".to_owned(),
        };
        let words = stuck.words();
        assert_eq!(
            words.lines().next(),
            Some("Take over action 3 with a fresh agent: cart-3 was stuck on it after two tries")
        );
        assert!(words.contains("fix the total"));
        assert!(words.ends_with("in its own words:\ntried a: saw b"));
        assert_eq!(stuck.key(), "stuck-3");
    }
}
