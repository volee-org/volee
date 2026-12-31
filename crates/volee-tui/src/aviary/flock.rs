//! From a snapshot to the flock: who sits where, in which feathers.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use volee_proto::ui::{Drone, DroneSource, How, Place, UiAgent};

use crate::app::{App, Status};
use crate::birds::{Fate, Flock, Little, Member, Mission, State, Worker};
use crate::launched;
use crate::missions::facts::is_node;
use crate::trunk::sides::OWN;
use crate::trunk::{Kept, Side};

/// How many agents outside a mission share a branch.
const TOGETHER: usize = 3;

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
    pub(super) launched: Vec<Little>,
}

/// The branch an agent sits on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Branch {
    /// Of this mission. It has one branch, whoever coordinates it and whether they are there.
    Of(String),
    /// Under this coordinator, whose mission has no name.
    Led(String),
    /// Outside a mission.
    Own,
}

fn branch_of(birds: &BTreeMap<&str, &Perched>, bird: &Perched) -> Branch {
    let mut above = bird;
    // A loop in the records cannot hang the interface.
    for _ in 0..8 {
        if above.place == Place::Mission {
            let id = || Branch::Led(above.member.id.clone());
            return above.mission.clone().map_or_else(id, Branch::Of);
        }
        let Some(parent) = above.parent.as_deref().and_then(|id| birds.get(id)) else {
            break;
        };
        above = parent;
    }
    bird.mission.clone().map_or(Branch::Own, Branch::Of)
}

/// Who holds a branch, among its birds: its coordinator, or the one agent that is all of its
/// mission. Of two coordinators, the one the others are under; the other is one of the team.
fn chief_of(birds: &[&Perched]) -> Option<usize> {
    if let [one] = birds
        && one.whole
    {
        return Some(0);
    }
    let under = |chief: &Perched| {
        let id = Some(chief.member.id.as_str());
        birds.iter().filter(|b| b.parent.as_deref() == id).count()
    };
    let chiefs = (0..birds.len()).filter(|&n| birds[n].place == Place::Mission);
    // Of those that have as many, by what never changes: a mission renamed gives its coordinators
    // another name, and nobody moves for that.
    chiefs.min_by_key(|&n| (Reverse(under(birds[n])), &birds[n].member.id))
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
            Status::Permission
            | Status::Question
            | Status::Waiting
            | Status::InWords { .. }
            | Status::Interrupted => State::Waiting,
            Status::Failed => State::Blocked,
            // The Tree says "to read" of both: a result needs no commit.
            Status::Finished | Status::Result => State::Finished,
            Status::Merged => State::Published,
            Status::Working => State::Working,
            // The agent above it has its question first: it expects an answer, so it does not
            // sleep, and nothing is asked of the person, so it does not call.
            // The quota holds it: it does not sleep, and nobody can answer for it.
            // Stuck, it stopped and said so: it neither finished nor sleeps.
            Status::AsksAbove | Status::Quota | Status::Stuck => State::Awake,
            // Nothing was said of it yet: it is not said to sleep.
            Status::Idle | Status::Waits(_) if agent.state.is_none() => State::Awake,
            // Those under it that wait call themselves. One whose session ended rests too,
            // whatever was last said of it.
            Status::Gone | Status::Idle | Status::Waits(_) => State::Resting,
        }
    }

    fn perched(&self, agent: &UiAgent) -> Perched {
        let status = self.own_status(agent);
        let told = matches!(status, Status::AsksAbove | Status::Interrupted);
        let asked = || told.then(|| self.words(agent, status));
        // What did not start says what it needs, as in the other views.
        let start = || {
            let words = self.preparing_short(agent);
            words.filter(|_| status.waits_for_you())
        };
        Perched {
            member: Member {
                id: agent.session_id.clone(),
                name: self.title(agent),
                state: self.bird_state(agent),
                words: guess(status).or_else(start).or_else(asked),
                commits: agent.changes.map_or(0, |c| c.ahead),
                dress: Some(self.feathers(agent)),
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

    /// What it launched, for its nest: who runs first.
    fn chicks(&self, agent: &UiAgent) -> Vec<Little> {
        crate::tree::drones(self, agent)
            .into_iter()
            .map(|i| little(&agent.session_id, &agent.drones[i]))
            .collect()
    }
}

/// The words of the other views for an agent that volee only guessed to wait, from what it said last:
/// it may be wrong.
pub(super) fn guess(status: Status) -> Option<String> {
    matches!(status, Status::InWords { declared: false }).then(|| status.words())
}

/// Something `session` launched, by the name a person understands.
fn little(session: &str, drone: &Drone) -> Little {
    let name = launched::name(drone);
    let kind = drone.kind.trim();
    // What a subagent was asked says little without what it is.
    let name = if drone.source == DroneSource::Subagent && !kind.is_empty() && kind != name {
        format!("{kind}: {name}")
    } else {
        name
    };
    let fate = match launched::how(drone) {
        None => Fate::Running,
        Some(How::Failed) => Fate::Failed,
        Some(_) => Fate::Ended,
    };
    Little {
        id: format!("{session}/{}", drone.id),
        name,
        fate,
        since: Some(drone.started_at),
    }
}

/// Everybody who has a bird now.
pub(crate) fn of(app: &App, slots: &mut Slots) -> Flock {
    // Through a parent that is gone, a worker still finds its mission: the
    // records say it by name.
    let agents = app.snapshot.agents.iter().filter(|a| app.perches(a));
    let birds = agents.map(|a| app.perched(a)).collect();
    let mut flock = seated(birds, slots, |mission| shown(app, mission));
    on_their_sides(&mut flock, &app.zoom.sides);
    flock
}

/// Gives each branch the side it has in the Tree too. Of the sessions outside a mission, which are
/// on one branch there, only the first ones have it.
pub(super) fn on_their_sides(flock: &mut Flock, sides: &Kept) {
    for mission in &mut flock.missions {
        mission.side = sides.side_of(&mission.id).map(Side::sign);
    }
}

/// The same birds, each on its branch. `called` gives the name of a mission to read.
pub(super) fn seated(
    mut birds: Vec<Perched>,
    slots: &mut Slots,
    called: impl Fn(&str) -> String,
) -> Flock {
    birds.sort_by(|a, b| (&a.member.name, &a.member.id).cmp(&(&b.member.name, &b.member.id)));
    let known: BTreeMap<&str, &Perched> = birds.iter().map(|b| (b.member.id.as_str(), b)).collect();
    let mut leads = Vec::new();
    let mut branches: BTreeMap<Branch, Vec<&Perched>> = BTreeMap::new();
    for bird in &birds {
        match bird.place {
            Place::Lead => leads.push(bird.member.clone()),
            Place::Mission | Place::Worker | Place::Own => {
                branches
                    .entry(branch_of(&known, bird))
                    .or_default()
                    .push(bird);
            }
        }
    }
    let mut seated: Vec<Mission> = Vec::new();
    for (branch, mut birds) in branches {
        let key = match &branch {
            Branch::Led(id) | Branch::Of(id) => id.clone(),
            Branch::Own => OWN.to_owned(),
        };
        // Where the branch is born, and its name is there once.
        let chief = match branch {
            Branch::Own => None,
            _ => chief_of(&birds).map(|n| birds.remove(n)),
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
        let name = match (&branch, chief) {
            (Branch::Of(key), _) => called(key),
            (_, Some(chief)) => chief.member.name.clone(),
            _ => String::new(),
        };
        // Whoever asked for a mission nobody coordinates is right above its
        // agents.
        let led_by = |bird: &&Perched| {
            let parent = bird.parent.as_ref()?;
            let above = known.get(parent.as_str())?;
            (above.place == Place::Lead).then(|| parent.clone())
        };
        let mission = |id: String, workers| Mission {
            id,
            name: name.clone(),
            coordinator: chief.map(|c| c.member.clone()),
            led: chief.is_some_and(|c| c.place == Place::Mission),
            launched: chief.map(|c| c.launched.clone()).unwrap_or_default(),
            workers,
            slot: 0,
            lead: match chief {
                Some(chief) if chief.place == Place::Mission => chief.parent.clone(),
                _ => chief.iter().chain(&birds).find_map(led_by),
            },
            side: None,
        };
        if branch != Branch::Own {
            seated.push(mission(key, workers));
            continue;
        }
        // Many sessions outside a mission would not hold on one branch. A session stays on its
        // own whatever else comes or goes.
        let mut groups: BTreeMap<usize, Vec<Worker>> = BTreeMap::new();
        for worker in workers {
            groups
                .entry(worker.slot / TOGETHER)
                .or_default()
                .push(worker);
        }
        for (n, workers) in groups {
            let key = format!("{key}{n}");
            seated.push(mission(key, workers));
        }
    }
    let keys: Vec<&str> = seated.iter().map(|m| m.id.as_str()).collect();
    let places = slots.of("\u{1}branches", &keys);
    let seated = seated.into_iter().zip(places);
    let mut missions: Vec<Mission> = seated
        .map(|(mission, slot)| Mission { slot, ..mission })
        .collect();
    missions.sort_by_key(|m| m.slot);
    Flock { leads, missions }
}

/// What to write for a mission, from what it was created as (ADR 0068). The only place that gives a
/// name to read: everything else that is known of a mission goes by its key.
pub(super) fn shown(app: &App, mission: &str) -> String {
    app.mission_called(mission).to_owned()
}

#[cfg(test)]
mod tests {
    use volee_proto::ui::DroneEnd;

    use super::*;
    use crate::birds::Scene;

    fn perched(id: &str, place: Place, parent: Option<&str>) -> Perched {
        Perched {
            member: Member {
                id: id.to_owned(),
                name: id.to_owned(),
                state: State::Working,
                words: None,
                commits: 0,
                dress: None,
            },
            place,
            parent: parent.map(str::to_owned),
            mission: (place != Place::Lead).then(|| "basket".to_owned()),
            whole: false,
            launched: Vec::new(),
        }
    }

    fn team(mission: &Mission) -> Vec<&str> {
        let team = mission.workers.iter();
        team.map(|w| w.member.id.as_str()).collect()
    }

    /// One mission is one branch: whoever is of it sits there, its coordinator known or not.
    #[test]
    fn a_mission_has_one_branch_whoever_is_known() {
        let mut slots = Slots::default();
        let chief = perched("chief", Place::Mission, Some("lead"));
        let birds = vec![
            perched("lead", Place::Lead, None),
            chief,
            perched("linked", Place::Worker, Some("chief")),
            perched("alone", Place::Worker, None),
            perched("below", Place::Worker, Some("somebody gone")),
        ];
        let flock = seated(birds.clone(), &mut slots, str::to_owned);
        let [mission] = &flock.missions[..] else {
            panic!("{:?}", flock.missions);
        };
        assert_eq!(
            (mission.id.as_str(), mission.name.as_str()),
            ("basket", "basket")
        );
        assert_eq!(mission.coordinator.as_ref().expect("one").id, "chief");
        assert_eq!(mission.lead.as_deref(), Some("lead"));
        assert_eq!(team(mission).len(), 3);
        // Two coordinators: the one the others are under holds the branch.
        let mut two = birds;
        two.push(perched("a second chief", Place::Mission, Some("lead")));
        let flock = seated(two, &mut slots, str::to_owned);
        assert_eq!(flock.missions.len(), 1);
        let mission = &flock.missions[0];
        assert_eq!(mission.coordinator.as_ref().expect("one").id, "chief");
        assert_eq!(team(mission).len(), 4);
    }

    /// The coordinator goes, then comes back: its mission stays the same branch, on the same side, and
    /// nobody else changes side.
    #[test]
    fn a_branch_stays_while_its_coordinator_is_away() {
        for (cols, rows) in [(80, 24), (120, 40), (190, 50)] {
            let mut slots = Slots::default();
            let mut birds = vec![perched("lead", Place::Lead, None)];
            for name in ["basket", "search", "sign-in"] {
                let chief = format!("coord-{name}");
                birds.push(perched(&chief, Place::Mission, Some("lead")));
                birds.push(perched(&format!("{name}-1"), Place::Worker, Some(&chief)));
                birds.push(perched(&format!("{name}-2"), Place::Worker, None));
                for b in birds.iter_mut().rev().take(3) {
                    b.mission = Some(name.to_owned());
                }
            }
            let all = seated(birds.clone(), &mut slots, str::to_owned);
            birds.retain(|b| b.member.id != "coord-search");
            let away = seated(birds, &mut slots, str::to_owned);
            let ids = |f: &Flock| -> Vec<(String, usize)> {
                let missions = f.missions.iter();
                missions.map(|m| (m.id.clone(), m.slot)).collect()
            };
            assert_eq!(ids(&away), ids(&all));
            // The id of each branch, and its side.
            let sides = |s: &Scene| -> Vec<(String, String)> {
                let shape = s.shape();
                let boughs = shape.lines().filter(|l| l.starts_with("bough "));
                let mut sides: Vec<_> = boughs
                    .map(|l| {
                        let id = l.rsplit(' ').next().unwrap_or_default();
                        (
                            id.to_owned(),
                            l.split(' ').nth(1).unwrap_or_default().to_owned(),
                        )
                    })
                    .collect();
                sides.sort();
                sides
            };
            let mut scene = Scene::new(cols, rows, all.clone()).expect("a tree");
            let before = sides(&scene);
            assert_eq!(before.len(), 3);
            for flock in [away, all] {
                scene.update(flock);
                scene.finish();
                assert_eq!(sides(&scene), before, "{cols}x{rows}");
                assert!(!scene.shape().contains("\ncut "), "no mission was closed");
            }
        }
    }

    #[test]
    fn a_little_one_says_its_command_or_what_it_is_and_fails_only_for_sure() {
        use DroneSource::{Command, Subagent};
        let drone = |kind: &str, task: Option<&str>, source, ended_at, end| Drone {
            id: "1".to_owned(),
            kind: kind.to_owned(),
            task: task.map(str::to_owned),
            source,
            ended_at,
            end,
            ..Drone::default()
        };
        let of = |d: &Drone| {
            let little = little("s", d);
            (little.name, little.fate)
        };
        let run = drone("bash", Some("cargo test"), Command, None, DroneEnd::Failed);
        assert_eq!(of(&run), ("cargo test".to_owned(), Fate::Running));
        let bad = drone("bash", Some("  "), Command, Some(1), DroneEnd::Failed);
        assert_eq!(of(&bad), ("bash".to_owned(), Fate::Failed));
        let over = drone("", None, Command, Some(1), DroneEnd::Done);
        assert_eq!(of(&over), ("a command".to_owned(), Fate::Ended));
        let sub = drone("Explore", Some("the logs"), Subagent, None, DroneEnd::Done);
        assert_eq!(of(&sub), ("Explore: the logs".to_owned(), Fate::Running));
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
