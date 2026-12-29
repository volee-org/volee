//! Who is in the tree: what the screen is told, before anything is drawn or moves.

use super::paint::{Ink, hue};

/// What an agent is doing, as its bird shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    /// Awake, with nothing in hand.
    Awake,
    /// It weaves its nest.
    Working,
    /// It sleeps, head under the wing.
    Resting,
    /// It waits for the person: red, it flaps and calls.
    Waiting,
    /// It has finished: an egg in the nest, to read.
    Finished,
    /// It is stuck: feathers on end.
    Blocked,
    /// Its work is in the base: the egg hatched.
    Published,
}

impl State {
    /// The colour of its lamp, of its ring and of the light on the wood.
    pub(crate) const fn lamp(self) -> Ink {
        match self {
            Self::Awake => hue::LAVENDER,
            Self::Working => hue::GREEN,
            Self::Resting => hue::BLUE,
            Self::Waiting => hue::RED,
            Self::Finished => hue::YELLOW,
            Self::Blocked => hue::PEACH,
            Self::Published => hue::TEAL,
        }
    }

    /// Whether the person has something to do about it.
    pub(crate) const fn needs_you(self) -> bool {
        matches!(self, Self::Waiting | Self::Finished | Self::Blocked)
    }

    /// In words, for the bottom line.
    pub const fn words(self) -> &'static str {
        match self {
            Self::Awake => "idle",
            Self::Working => "working",
            Self::Resting => "resting",
            Self::Waiting => "waiting for you",
            Self::Finished => "finished",
            Self::Blocked => "blocked",
            Self::Published => "merged",
        }
    }
}

/// One agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// What tells it from every other one, from one update to the next.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it does.
    pub state: State,
    /// Other words than those of its state, where these would say too much: volee only guessed that
    /// it waits.
    pub words: Option<String>,
    /// How many commits it made: as many twigs in its nest.
    pub commits: u32,
    /// Its feathers; without them its place gives them, as in a film.
    pub dress: Option<Dress>,
}

/// The feathers of a bird.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dress {
    /// Its coat.
    pub coat: Ink,
    /// The colour of its mission. Only its coordinator has it around its neck.
    pub scarf: Option<Ink>,
    /// A pale cap on its head, when a mission has more birds than coats.
    pub cap: bool,
}

/// How something an agent launched goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fate {
    /// It runs.
    Running,
    /// It ended, and nothing says it failed.
    Ended,
    /// It failed, for sure.
    Failed,
}

/// Something an agent launched, a subagent or a command: a little one in its nest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Little {
    /// What tells it from every other one.
    pub id: String,
    /// The command in clear, or what kind of thing it is.
    pub name: String,
    /// How it goes.
    pub fate: Fate,
    /// When it started, in milliseconds since the Unix epoch, when known.
    pub since: Option<i64>,
}

/// A worker and what it launched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worker {
    /// The worker itself.
    pub member: Member,
    /// Its subagents and background commands.
    pub launched: Vec<Little>,
    /// Its place among the others of the branch, which gives its coat.
    pub slot: usize,
}

/// A mission: one bough. Without a name, the sessions nobody leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mission {
    /// What it was created as. It never changes, from one run to the next: its bough, its side, its
    /// cut and its closing are known by it. It is never written on screen.
    pub id: String,
    /// What it is called now, to be read and for nothing else: a new name moves nothing.
    pub name: String,
    /// Who holds its branch. Without one, the branch only holds its workers.
    pub coordinator: Option<Member>,
    /// Whether that one coordinates it, and wears its scarf: the one agent that is all of its
    /// mission does not.
    pub led: bool,
    /// What the coordinator launched.
    pub launched: Vec<Little>,
    /// Who works in it.
    pub workers: Vec<Worker>,
    /// Its place among the others, which gives its colours.
    pub slot: usize,
    /// The lead its coordinator answers to, when it is there.
    pub lead: Option<String>,
    /// The side of the trunk it has on every screen: -1 on the left, 1 on the right. Without one,
    /// the tree chooses. The tree of the moment puts it on the other one rather than fold.
    pub side: Option<i32>,
}

/// Everybody.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Flock {
    /// At the top of the tree.
    pub leads: Vec<Member>,
    /// The branches, from the top.
    pub missions: Vec<Mission>,
}

/// The coats of the agents.
const COATS: [Ink; 8] = [
    hue::BLUE,
    hue::GREEN,
    hue::YELLOW,
    hue::MAUVE,
    hue::TEAL,
    hue::PINK,
    hue::PEACH,
    hue::LAVENDER,
];
/// The coats of the coordinators, and the scarves: two neighbours never look alike.
const CHIEFS: [(Ink, Ink); 6] = [
    (hue::SKY, hue::PEACH),
    (hue::PINK, hue::TEAL),
    (hue::LAVENDER, hue::YELLOW),
    (hue::GREEN, hue::PINK),
    (hue::MAUVE, hue::SKY),
    (hue::PEACH, hue::GREEN),
];

/// The coat of a worker: the `n`th of the `mission`th branch, among those its coordinator does not
/// wear.
fn coat(mission: usize, n: usize, worn: [Ink; 2]) -> Ink {
    let free = || COATS.iter().filter(|c| !worn.contains(c));
    let at = (mission * 3 + n) % free().count().max(1);
    *free().nth(at).unwrap_or(&COATS[0])
}

/// The coat and the scarf of a coordinator.
fn chief(mission: usize) -> (Ink, Ink) {
    CHIEFS[mission % CHIEFS.len()]
}

/// The only door colours come through: what was chosen for an agent, else what its place gives.
impl Mission {
    /// The colour of the mission: its scarf, its ribbon on the bough, the strand in its nests.
    pub(crate) fn ribbon(&self) -> Ink {
        let workers = self.workers.iter().map(|w| &w.member);
        let mut all = self.coordinator.iter().chain(workers);
        all.find_map(|m| m.dress?.scarf).unwrap_or_else(|| {
            let (coat, scarf) = chief(self.slot);
            let worn = self.coordinator.as_ref().and_then(|c| c.dress);
            // Never the coat of its coordinator, chosen elsewhere.
            if worn.is_some_and(|w| w.coat == scarf) {
                coat
            } else {
                scarf
            }
        })
    }

    /// The feathers of its coordinator.
    pub(crate) fn chief_dress(&self) -> Dress {
        let chosen = self.coordinator.as_ref().and_then(|c| c.dress);
        Dress {
            coat: chosen.map_or_else(|| chief(self.slot).0, |d| d.coat),
            scarf: self.led.then(|| self.ribbon()),
            cap: chosen.is_some_and(|d| d.cap),
        }
    }

    /// The feathers of one of its workers.
    pub(crate) fn dress(&self, worker: &Worker) -> Dress {
        let place = || {
            let worn = [self.chief_dress().coat, self.ribbon()];
            coat(self.slot, worker.slot, worn)
        };
        let chosen = worker.member.dress;
        Dress {
            coat: chosen.map_or_else(place, |d| d.coat),
            scarf: None,
            cap: chosen.is_some_and(|d| d.cap),
        }
    }
}

/// The feathers of a lead.
pub(crate) fn lead_dress(lead: &Member) -> Dress {
    lead.dress.unwrap_or(Dress {
        coat: hue::MAUVE,
        scarf: None,
        cap: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(id: &str, dress: Option<Dress>) -> Member {
        Member {
            id: id.to_owned(),
            name: id.to_owned(),
            state: State::Working,
            words: None,
            commits: 0,
            dress,
        }
    }

    #[test]
    fn what_was_chosen_is_worn_and_only_the_coordinator_has_the_scarf() {
        let worn = |coat, cap| Dress {
            coat,
            scarf: Some(hue::PEACH),
            cap,
        };
        let worker = Worker {
            member: member("api", Some(worn(hue::BLUE, true))),
            launched: Vec::new(),
            slot: 0,
        };
        let mut mission = Mission {
            id: "cards".to_owned(),
            name: "cards".to_owned(),
            coordinator: Some(member("chief", Some(worn(hue::SKY, false)))),
            led: true,
            launched: Vec::new(),
            workers: vec![worker.clone()],
            slot: 1,
            lead: None,
            side: None,
        };
        assert_eq!(mission.ribbon(), hue::PEACH);
        assert_eq!(mission.chief_dress(), worn(hue::SKY, false));
        let bare = Dress {
            scarf: None,
            ..worn(hue::BLUE, true)
        };
        assert_eq!(mission.dress(&worker), bare);
        // Nobody coordinates it: its colour is still the one its agents carry.
        mission.coordinator = None;
        assert_eq!(mission.ribbon(), hue::PEACH);
    }

    #[test]
    fn a_coordinator_with_no_scarf_of_its_own_never_has_one_like_its_coat() {
        for slot in 0..12 {
            for coat in [hue::SKY, hue::PINK, hue::LAVENDER, hue::GREEN, hue::PEACH] {
                let worn = Dress {
                    coat,
                    scarf: None,
                    cap: false,
                };
                let mission = Mission {
                    id: "cards".to_owned(),
                    name: "cards".to_owned(),
                    coordinator: Some(member("chief", Some(worn))),
                    led: true,
                    launched: Vec::new(),
                    workers: Vec::new(),
                    slot,
                    lead: None,
                    side: None,
                };
                assert_eq!(mission.chief_dress().coat, coat);
                assert_ne!(mission.ribbon(), coat, "{slot}");
            }
        }
    }

    #[test]
    fn no_worker_looks_like_its_coordinator() {
        for mission in 0..12 {
            let (own, scarf) = chief(mission);
            let coats: Vec<Ink> = (0..6).map(|n| coat(mission, n, [own, scarf])).collect();
            assert!(
                !coats.contains(&own) && !coats.contains(&scarf),
                "{mission}"
            );
            let twice = |(n, c): (usize, &Ink)| coats[..n].contains(c);
            assert!(!coats.iter().enumerate().any(twice), "{mission}: six coats");
        }
    }
}
