//! From a snapshot to the flock: who sits where, in which feathers.

use std::collections::BTreeMap;

use volee_proto::ui::{Place, UiAgent};

use crate::app::{App, Status};
use crate::birds::{Flock, Member, Mission, State, Worker};

/// How many agents outside a mission share a branch.
const TOGETHER: usize = 5;

/// The place of each agent among its own, kept for as long as it is there: a
/// bird does not change its feathers because another one came or left.
#[derive(Clone, Debug, Default)]
pub(crate) struct Slots(BTreeMap<String, Vec<Option<String>>>);

impl Slots {
    /// The place of each of `ids` in `group`; one that left frees its own.
    fn of(&mut self, group: &str, ids: &[&str]) -> Vec<usize> {
        let taken = self.0.entry(group.to_owned()).or_default();
        for slot in taken.iter_mut() {
            if slot.as_deref().is_some_and(|id| !ids.contains(&id)) {
                *slot = None;
            }
        }
        ids.iter()
            .map(|id| {
                let mine = |slot: &Option<String>| slot.as_deref() == Some(id);
                if let Some(at) = taken.iter().position(mine) {
                    return at;
                }
                let at = taken
                    .iter()
                    .position(Option::is_none)
                    .unwrap_or(taken.len());
                if at == taken.len() {
                    taken.push(None);
                }
                taken[at] = Some((*id).to_owned());
                at
            })
            .collect()
    }
}

/// The branch an agent sits on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Branch {
    /// Under this coordinator.
    Led(String),
    /// Of this mission, whose coordinator is not there.
    Left(String),
    /// Outside a mission.
    Own,
}

impl App {
    /// Whether the agent has a bird: it is there, or it left something to read.
    pub(crate) fn perches(&self, agent: &UiAgent) -> bool {
        self.own_status(agent) != Status::Gone
    }

    fn bird_state(&self, agent: &UiAgent) -> State {
        match self.own_status(agent) {
            Status::Permission | Status::Question | Status::Waiting => State::Waiting,
            Status::Failed => State::Blocked,
            Status::Finished => State::Finished,
            Status::Merged => State::Published,
            Status::Working => State::Working,
            // Nothing was said of it yet: it is not said to sleep.
            _ if agent.state.is_none() => State::Awake,
            _ => State::Resting,
        }
    }

    fn member(&self, agent: &UiAgent) -> Member {
        Member {
            id: agent.session_id.clone(),
            name: Self::name(agent),
            state: self.bird_state(agent),
            commits: agent.changes.map_or(0, |c| c.ahead),
        }
    }

    fn chicks(&self, agent: &UiAgent) -> Vec<Member> {
        crate::tree::drones(self, agent)
            .into_iter()
            .map(|i| &agent.drones[i])
            .map(|drone| Member {
                id: format!("{}/{}", agent.session_id, drone.id),
                name: drone.kind.clone(),
                state: if drone.ended_at.is_none() {
                    State::Working
                } else {
                    State::Resting
                },
                commits: 0,
            })
            .collect()
    }

    fn branch_of(&self, agent: &UiAgent) -> Branch {
        let mut above = agent;
        // A loop in the records cannot hang the interface.
        for _ in 0..8 {
            let Some(parent) = above.parent.as_deref().and_then(|id| self.agent(id)) else {
                break;
            };
            if parent.place == Place::Mission && self.perches(parent) {
                return Branch::Led(parent.session_id.clone());
            }
            above = parent;
        }
        match &agent.mission {
            Some(mission) => Branch::Left(mission.clone()),
            None => Branch::Own,
        }
    }
}

/// Everybody who has a bird now.
pub(super) fn of(app: &App, slots: &mut Slots) -> Flock {
    let mut agents: Vec<&UiAgent> = app.snapshot.agents.iter().collect();
    agents.retain(|a| app.perches(a));
    agents.sort_by_key(|a| (App::name(a), a.session_id.clone()));
    let mut leads = Vec::new();
    let mut branches: BTreeMap<Branch, Vec<&UiAgent>> = BTreeMap::new();
    for agent in agents {
        match agent.place {
            Place::Lead => leads.push(app.member(agent)),
            Place::Mission => {
                branches
                    .entry(Branch::Led(agent.session_id.clone()))
                    .or_default();
            }
            Place::Worker | Place::Own => {
                branches
                    .entry(app.branch_of(agent))
                    .or_default()
                    .push(agent);
            }
        }
    }
    let mut seated: Vec<(String, Mission)> = Vec::new();
    for (branch, agents) in branches {
        let key = match &branch {
            Branch::Led(id) | Branch::Left(id) => id.clone(),
            Branch::Own => "\u{1}own".to_owned(),
        };
        let ids: Vec<&str> = agents.iter().map(|a| a.session_id.as_str()).collect();
        let places = slots.of(&key, &ids);
        let mut workers: Vec<Worker> = agents
            .iter()
            .zip(places)
            .map(|(agent, slot)| Worker {
                member: app.member(agent),
                launched: app.chicks(agent),
                slot,
            })
            .collect();
        workers.sort_by_key(|w| w.slot);
        let chief = match &branch {
            Branch::Led(id) => app.agent(id),
            _ => None,
        };
        let name = match &branch {
            Branch::Led(_) => chief.map(|a| a.mission.clone().unwrap_or_else(|| App::name(a))),
            Branch::Left(name) => Some(name.clone()),
            Branch::Own => None,
        };
        let mission = |workers, chief: Option<&UiAgent>| Mission {
            name: name.clone().unwrap_or_default(),
            coordinator: chief.map(|a| app.member(a)),
            launched: chief.map(|a| app.chicks(a)).unwrap_or_default(),
            workers,
            slot: 0,
        };
        if branch != Branch::Own {
            seated.push((key, mission(workers, chief)));
            continue;
        }
        // Many sessions outside a mission would not hold on one branch.
        let mut groups: BTreeMap<usize, Vec<Worker>> = BTreeMap::new();
        for worker in workers {
            groups
                .entry(worker.slot / TOGETHER)
                .or_default()
                .push(worker);
        }
        for (n, workers) in groups {
            seated.push((format!("{key}{n}"), mission(workers, None)));
        }
    }
    let keys: Vec<&str> = seated.iter().map(|(key, _)| key.as_str()).collect();
    let places = slots.of("\u{1}branches", &keys);
    let mut missions: Vec<Mission> = seated
        .into_iter()
        .zip(places)
        .map(|((_, mission), slot)| Mission { slot, ..mission })
        .collect();
    missions.sort_by_key(|m| m.slot);
    Flock { leads, missions }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_kept_until_it_is_left() {
        let mut slots = Slots::default();
        assert_eq!(slots.of("m", &["a", "b", "c"]), [0, 1, 2]);
        assert_eq!(slots.of("m", &["c"]), [2]);
        assert_eq!(slots.of("m", &["c", "d", "e", "f"]), [2, 0, 1, 3]);
        assert_eq!(slots.of("n", &["c"]), [0]);
    }
}
