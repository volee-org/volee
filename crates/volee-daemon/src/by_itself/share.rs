//! The machine agents share (ADR 0079, 5.16): where the person chose that the
//! next action of a mission waits, what goes on now, and the advice.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, PoisonError};

use volee_core::practice::{Part, Place, SHARE_MACHINE, Scope, Subject, Verdict, find};
use volee_proto::share::runs_say;
use volee_proto::ui::Snapshot;
use volee_proto::work::Step;

use super::Service;
use crate::acts::now_ms;
use crate::practice::Offer;
use crate::share::{lasted, note};

impl Service {
    /// One look: the setting of each open mission, what goes on, what is said.
    pub(super) fn shared_machine(&self, snapshot: &Snapshot) {
        let Some(practice) = find(SHARE_MACHINE) else {
            return;
        };
        let share = &self.shared.share;
        let practices = &self.shared.practice;
        // Read at each look, as the position is: no restart for a new value.
        if let Some(said) = practices.share() {
            share.set(said);
        }
        let (mut chosen, mut proposed) = (HashSet::new(), HashMap::new());
        let mut left = HashMap::new();
        for card in snapshot.missions.iter().filter(|c| c.closed_on.is_none()) {
            let mut agents = snapshot.agents.iter();
            let project = agents
                .find(|agent| agent.mission.as_ref() == Some(&card.name))
                .and_then(|agent| agent.repo.clone());
            let place = Place {
                project: volee_core::practice::Project::or_everything(project.as_deref()),
                mission: Some(&card.name),
            };
            let subject = Subject::Mission(card.name.clone());
            match (practices.stance(practice, Part::Act, &place, Some(&subject))).verdict {
                Verdict::Do => {
                    chosen.insert(card.name.clone());
                }
                Verdict::Propose => {
                    proposed.insert(card.name.clone(), project);
                }
                Verdict::Nothing => {}
            }
            let undone = card.actions.iter().filter(|a| a.state != Step::Done);
            left.insert(card.name.clone(), undone.count());
        }
        share.choose(chosen, left);
        let now = now_ms();
        for (held, why) in share.release(now) {
            let said = format!("its action #{} goes on: {why}", held.action);
            self.actions.note(&note(&held.mission, &said, now));
        }
        let mut offered = HashSet::new();
        for (mission, runs, since) in share.passing() {
            if let Some(project) = proposed.get(&mission) {
                offered.insert(mission.clone());
                practices.offer(self.hold_offer(&mission, project.as_deref(), runs, since));
            }
        }
        // Fewer runs, or another setting: the advice leaves with its fact.
        let mut before = (self.sharing.lock()).unwrap_or_else(PoisonError::into_inner);
        for mission in before.difference(&offered) {
            practices.withdraw(SHARE_MACHINE, &Subject::Mission(mission.clone()));
        }
        *before = offered;
    }

    fn hold_offer(&self, mission: &str, project: Option<&str>, runs: u32, since: i64) -> Offer {
        let (shared, name) = (Arc::clone(&self.shared), mission.to_owned());
        let most = lasted(shared.share.values().hold_max_ms);
        Offer {
            practice: SHARE_MACHINE,
            part: Part::Act,
            subject: Subject::Mission(mission.to_owned()),
            about: mission.to_owned(),
            event: since.to_string(),
            agent: None,
            project: project.map(str::to_owned),
            mission: Some(mission.to_owned()),
            projects: None,
            seen: format!("{mission} started its next action among {}", runs_say(runs)),
            why: "they share the processors and the disk; holding it changes who ends first \
                  and spares the disk, not the minutes"
                .to_owned(),
            cost: 0,
            yes: Some((
                format!(
                    "holds the next actions of this mission while the runs are that many, \
                     {most} at most each; no command is delayed or stopped"
                ),
                Arc::new(move || shared.share.say_yes(&name)),
            )),
            always: Scope::Mission(mission.to_owned()),
        }
    }
}
