//! An agent that is stuck (ADR 0079, 5.13). After two failed tries on the same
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

use volee_core::practice::{self as rule, Part, Place, STUCK_AGENT, Scope, Subject, Verdict};
use volee_proto::work::{Action, Asker, Origin};
use volee_store::NewJournalEntry;

use super::acts::Here;
use super::{add, closed_list, record_of};
use crate::practice::Offer;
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
            let place = Place {
                project: stuck.project.as_deref(),
                mission: Some(&stuck.mission),
            };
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
            shared.practice.offer(Offer {
                practice: STUCK_AGENT,
                part: Part::Advice,
                subject,
                about: who.clone(),
                event: format!("{}/{}", stuck.mission, stuck.id),
                agent: Some(stuck.session.clone()),
                always: stuck.project.clone().map_or(Scope::All, Scope::Project),
                project: stuck.project.clone(),
                mission: Some(stuck.mission.clone()),
                seen,
                why: "a third way in the same conversation carries the two that failed; a fresh \
                      agent starts from what was learnt, in its own words"
                    .to_owned(),
                cost: 0,
                yes: Some((
                    format!(
                        "proposes an action for a fresh agent in {}, with the lines of {who}: \
                         you start it there, and {who} is not stopped",
                        stuck.mission
                    ),
                    Arc::new(move || yes(&weak, &asked)),
                )),
            });
        }
    }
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
