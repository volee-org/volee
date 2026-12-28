//! From a snapshot to the flock: who sits where, in which feathers.

use std::collections::BTreeMap;

use volee_proto::ui::{Place, UiAgent};

use crate::app::{App, Status};
use crate::birds::{Flock, Member, Mission, State, Worker};
use crate::missions::facts::is_node;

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

/// Somebody with a bird, before it has a place.
#[derive(Clone, Debug)]
pub(super) struct Perched {
    pub(super) member: Member,
    pub(super) place: Place,
    /// The session above it.
    pub(super) parent: Option<String>,
    pub(super) mission: Option<String>,
    /// It is all of its mission: one line and one card, everywhere.
    pub(super) whole: bool,
    pub(super) launched: Vec<Member>,
}

/// The branch an agent sits on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Branch {
    /// Under this coordinator.
    Led(String),
    /// Of this mission, which has no coordinator, or whose coordinator is not
    /// there.
    Left(String),
    /// Outside a mission.
    Own,
}

fn branch_of(birds: &BTreeMap<&str, &Perched>, bird: &Perched) -> Branch {
    let mut above = bird;
    // A loop in the records cannot hang the interface.
    for _ in 0..8 {
        let Some(parent) = above.parent.as_deref().and_then(|id| birds.get(id)) else {
            break;
        };
        if parent.place == Place::Mission {
            return Branch::Led(parent.member.id.clone());
        }
        above = parent;
    }
    match &bird.mission {
        Some(mission) => Branch::Left(mission.clone()),
        None => Branch::Own,
    }
}

impl App {
    /// Whether the agent has a bird: it works, it waits for the person or its session is there.
    /// A lead and whoever is of an open mission keep theirs once their session ended, as in the
    /// Tree: Claude Code stops one that rested for some hours.
    pub(crate) fn perches(&self, agent: &UiAgent) -> bool {
        // The line above the agents of a mission nobody coordinates is no agent.
        if is_node(agent) {
            return false;
        }
        let over = match self.own_status(agent) {
            Status::Gone => true,
            Status::Finished | Status::Merged => !agent.alive,
            _ => false,
        };
        !over || self.has_a_place(agent)
    }

    /// How many agents All (`2`) lists and the tree does not.
    pub(super) fn grounded(&self) -> usize {
        let agents = self.snapshot.agents.iter();
        agents
            .filter(|a| self.listed(a) && !is_node(a) && !self.perches(a))
            .count()
    }

    pub(crate) fn bird_state(&self, agent: &UiAgent) -> State {
        match self.own_status(agent) {
            Status::Permission | Status::Question | Status::Waiting | Status::InWords { .. } => {
                State::Waiting
            }
            Status::Failed => State::Blocked,
            Status::Finished => State::Finished,
            Status::Merged => State::Published,
            Status::Working => State::Working,
            // Its session ended, whatever was last said of it.
            Status::Gone => State::Resting,
            // Nothing was said of it yet: it is not said to sleep.
            _ if agent.state.is_none() => State::Awake,
            _ => State::Resting,
        }
    }

    fn perched(&self, agent: &UiAgent) -> Perched {
        Perched {
            member: Member {
                id: agent.session_id.clone(),
                name: self.title(agent),
                state: self.bird_state(agent),
                commits: agent.changes.map_or(0, |c| c.ahead),
            },
            place: agent.place,
            parent: self.above(agent),
            mission: agent.mission.clone(),
            whole: self.mission_shown(agent).is_some(),
            launched: self.chicks(agent),
        }
    }

    /// The session above it, past the line of its mission, which is none.
    pub(super) fn above(&self, agent: &UiAgent) -> Option<String> {
        let parent = agent.parent.as_ref()?;
        match self.agent(parent).filter(|above| is_node(above)) {
            Some(node) => node.parent.clone(),
            None => Some(parent.clone()),
        }
    }

    fn chicks(&self, agent: &UiAgent) -> Vec<Member> {
        crate::tree::drones(self, agent)
            .into_iter()
            .map(|i| &agent.drones[i])
            .map(|drone| {
                let running = drone.ended_at.is_none();
                chick(&agent.session_id, &drone.id, &drone.kind, running)
            })
            .collect()
    }
}

/// Something `session` launched.
pub(super) fn chick(session: &str, id: &str, kind: &str, running: bool) -> Member {
    Member {
        id: format!("{session}/{id}"),
        name: kind.to_owned(),
        state: if running {
            State::Working
        } else {
            State::Resting
        },
        commits: 0,
    }
}

/// Everybody who has a bird now.
pub(super) fn of(app: &App, slots: &mut Slots) -> Flock {
    // Through a parent that is gone, a worker still finds its mission: the
    // records say it by name.
    let agents = app.snapshot.agents.iter().filter(|a| app.perches(a));
    let mut flock = seated(agents.map(|a| app.perched(a)).collect(), slots);
    // The name it was opened as is the key of its place; the other is read.
    for mission in &mut flock.missions {
        mission.name = app.mission_called(&mission.name).to_owned();
    }
    flock
}

/// The same birds, each on its branch.
pub(super) fn seated(mut birds: Vec<Perched>, slots: &mut Slots) -> Flock {
    birds.sort_by(|a, b| (&a.member.name, &a.member.id).cmp(&(&b.member.name, &b.member.id)));
    let known: BTreeMap<&str, &Perched> = birds.iter().map(|b| (b.member.id.as_str(), b)).collect();
    let mut leads = Vec::new();
    let mut branches: BTreeMap<Branch, Vec<&Perched>> = BTreeMap::new();
    for bird in &birds {
        match bird.place {
            Place::Lead => leads.push(bird.member.clone()),
            Place::Mission => {
                branches
                    .entry(Branch::Led(bird.member.id.clone()))
                    .or_default();
            }
            Place::Worker | Place::Own => {
                branches
                    .entry(branch_of(&known, bird))
                    .or_default()
                    .push(bird);
            }
        }
    }
    let led = branches.keys().filter(|b| **b != Branch::Own).count();
    let mut seated: Vec<(String, Mission)> = Vec::new();
    for (branch, birds) in branches {
        let key = match &branch {
            Branch::Led(id) | Branch::Left(id) => id.clone(),
            Branch::Own => "\u{1}own".to_owned(),
        };
        let ids: Vec<&str> = birds.iter().map(|b| b.member.id.as_str()).collect();
        let places = slots.of(&key, &ids);
        let mut workers: Vec<Worker> = birds
            .iter()
            .zip(places)
            .map(|(bird, slot)| Worker {
                member: bird.member.clone(),
                launched: bird.launched.clone(),
                slot,
            })
            .collect();
        workers.sort_by_key(|w| w.slot);
        let chief = match (&branch, birds.as_slice()) {
            (Branch::Led(id), _) => known.get(id.as_str()).copied(),
            // The one agent of a mission is that mission: its bird is where the
            // branch is born, and the name is there once.
            (Branch::Left(_), [one]) if one.whole => {
                workers.clear();
                Some(*one)
            }
            _ => None,
        };
        let name = match (&branch, chief) {
            (_, Some(chief)) => chief.mission.as_ref().unwrap_or(&chief.member.name).clone(),
            (Branch::Left(name), _) => name.clone(),
            _ => String::new(),
        };
        // Whoever asked for a mission nobody coordinates is right above its
        // agents.
        let led_by = |bird: &&Perched| {
            let parent = bird.parent.as_ref()?;
            let above = known.get(parent.as_str())?;
            (above.place == Place::Lead).then(|| parent.clone())
        };
        let mission = |workers| Mission {
            name: name.clone(),
            coordinator: chief.map(|c| c.member.clone()),
            launched: chief.map(|c| c.launched.clone()).unwrap_or_default(),
            workers,
            slot: 0,
            lead: match (&branch, chief) {
                (Branch::Left(_), _) => birds.iter().find_map(led_by),
                (_, chief) => chief.and_then(|c| c.parent.clone()),
            },
        };
        if branch != Branch::Own {
            seated.push((key, mission(workers)));
            continue;
        }
        // Many sessions outside a mission would not hold on one branch. Where both
        // sides of the trunk are free, they take both.
        let mut groups: BTreeMap<usize, Vec<Worker>> = BTreeMap::new();
        for worker in workers {
            groups
                .entry(group_of(worker.slot, led % 2 == 0))
                .or_default()
                .push(worker);
        }
        for (n, workers) in groups {
            seated.push((format!("{key}{n}"), mission(workers)));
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

/// The branch of a session outside a mission, among theirs.
fn group_of(slot: usize, both_sides: bool) -> usize {
    if both_sides {
        slot / (2 * TOGETHER) * 2 + slot % 2
    } else {
        slot / TOGETHER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_on_their_own_use_both_sides_of_the_trunk_when_they_are_free() {
        let groups = |both| -> Vec<_> { (0..12).map(|slot| group_of(slot, both)).collect() };
        assert_eq!(groups(true), [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 2, 3]);
        assert_eq!(groups(false), [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2]);
    }

    #[test]
    fn a_place_is_kept_until_it_is_left() {
        let mut slots = Slots::default();
        assert_eq!(slots.of("m", &["a", "b", "c"]), [0, 1, 2]);
        assert_eq!(slots.of("m", &["c"]), [2]);
        assert_eq!(slots.of("m", &["c", "d", "e", "f"]), [2, 0, 1, 3]);
        assert_eq!(slots.of("n", &["c"]), [0]);
    }
}
