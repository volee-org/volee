//! The machine agents share (ADR 0079, 5.16): where the person chose that the
//! next action of a mission waits, what goes on now, and the advice.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, PoisonError};

use volee_core::practice::{Part, Place, SHARE_MACHINE, Subject, Verdict, find};
use volee_proto::share::runs_say;
use volee_proto::ui::{MissionCard, Snapshot};
use volee_proto::work::Step;

use super::Service;
use crate::acts::now_ms;
use crate::grow::place::Projects;
use crate::practice::{Offer, Practices};
use crate::share::{lasted, note};

/// What the setting says for each open mission, the project an advice about it
/// is filed under, and what its "always" is for.
fn stances<'a>(
    practices: &Practices,
    snapshot: &'a Snapshot,
) -> Vec<(&'a MissionCard, Verdict, Projects)> {
    let Some(practice) = find(SHARE_MACHINE) else {
        return Vec::new();
    };
    let open = snapshot.missions.iter().filter(|c| c.closed_on.is_none());
    open.map(|card| {
        // The projects the mission holds, as its close reads them: among
        // several the most careful holds, and one volee does not know is
        // never "everything", so nothing is held there by itself.
        let (names, sure) = crate::missions::finished::projects_of(card, snapshot);
        let projects = Projects { names, sure };
        let place = Place {
            project: projects.project(),
            mission: Some(&card.name),
        };
        let subject = Subject::Mission(card.name.clone());
        let verdict = (practices.stance(practice, Part::Act, &place, Some(&subject))).verdict;
        (card, verdict, projects)
    })
    .collect()
}

impl Service {
    /// One look: the setting of each open mission, what goes on, what is said.
    pub(super) fn shared_machine(&self, snapshot: &Snapshot) {
        let share = &self.shared.share;
        let practices = &self.shared.practice;
        // Read at each look, as the position is: no restart for a new value.
        if let Some(said) = practices.share() {
            share.set(said);
        }
        let (mut chosen, mut proposed) = (HashSet::new(), HashMap::new());
        let mut left = HashMap::new();
        for (card, verdict, projects) in stances(practices, snapshot) {
            match verdict {
                Verdict::Do => {
                    chosen.insert(card.name.clone());
                }
                Verdict::Propose => {
                    proposed.insert(card.name.clone(), projects);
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
            if let Some(projects) = proposed.get(&mission) {
                offered.insert(mission.clone());
                practices.offer(self.hold_offer(&mission, projects, runs, since));
            }
        }
        // Fewer runs, or another setting: the advice leaves with its fact.
        let mut before = (self.sharing.lock()).unwrap_or_else(PoisonError::into_inner);
        for mission in before.difference(&offered) {
            practices.withdraw(SHARE_MACHINE, &Subject::Mission(mission.clone()));
        }
        *before = offered;
    }

    /// `projects`: those of the mission. The advice is filed under the one that
    /// is sure, and judged again in all of them, as the round asked.
    fn hold_offer(&self, mission: &str, projects: &Projects, runs: u32, since: i64) -> Offer {
        let (project, always) = (projects.one(), projects.always(mission));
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
            projects: Some((projects.names.clone(), projects.sure)),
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
            always,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use volee_core::practice::Scope;

    use volee_proto::ui::UiAgent;
    use volee_proto::work::TreeCard;

    use super::*;

    fn agent(mission: &str, repo: &str) -> UiAgent {
        UiAgent {
            session_id: format!("{mission}-{repo}"),
            mission: Some(mission.to_owned()),
            repo: Some(repo.to_owned()),
            cwd: PathBuf::from(format!("/code/{repo}/.claude/worktrees/{mission}")),
            alive: true,
            ..UiAgent::default()
        }
    }

    fn card(name: &str, repos: &[&str]) -> MissionCard {
        let tree = |repo: &&str| TreeCard {
            repo: PathBuf::from(format!("/code/{repo}")),
            folder: PathBuf::from(format!("/code/{repo}/.claude/worktrees/{name}")),
            ..TreeCard::default()
        };
        MissionCard {
            name: name.to_owned(),
            trees: repos.iter().map(tree).collect(),
            ..MissionCard::default()
        }
    }

    /// The projects of a mission are those it holds, not the repository of the
    /// first agent found: among several the most careful holds, and where one
    /// is not known volee holds nothing by itself.
    #[test]
    fn a_mission_is_held_only_where_every_project_of_it_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config.lua");
        let config = r#"return { practice = {
            position = "propose",
            apart = { share_machine = "look_after" },
            projects = { app = { apart = { share_machine = "never" } } },
        } }"#;
        std::fs::write(&file, config).unwrap();
        let store = volee_store::Store::open(&dir.path().join("volee.db")).unwrap();
        let practices = Practices::new(file, Box::new(Vec::new), Some(store));
        let snapshot = Snapshot {
            agents: vec![
                agent("one", "site"),
                agent("two", "site"),
                agent("two", "app"),
            ],
            missions: vec![
                card("one", &["site"]),
                card("two", &["site", "app"]),
                // Nobody of it is in the picture: its project is not known.
                card("lost", &["tools"]),
                card("bare", &[]),
            ],
            ..Snapshot::default()
        };
        let found: Vec<_> = (stances(&practices, &snapshot).into_iter())
            .map(|(card, verdict, projects)| {
                let (one, always) = (
                    projects.one().map(str::to_owned),
                    projects.always(&card.name),
                );
                // What its advice carries: all of them, and whether they are sure.
                assert_eq!(projects.sure, card.name == "one" || card.name == "two");
                (card.name.as_str(), verdict, one, always)
            })
            .collect();
        let mission = |name: &str| Scope::Mission(name.to_owned());
        let site = Some("site".to_owned());
        assert_eq!(
            found,
            [
                ("one", Verdict::Do, site, Scope::Project("site".to_owned())),
                ("two", Verdict::Nothing, None, mission("two")),
                ("lost", Verdict::Propose, None, mission("lost")),
                ("bare", Verdict::Propose, None, mission("bare")),
            ]
        );
    }
}
