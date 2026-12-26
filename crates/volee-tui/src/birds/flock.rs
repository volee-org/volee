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

    /// In words, for the bottom line.
    pub const fn words(self) -> &'static str {
        match self {
            Self::Awake => "idle",
            Self::Working => "working",
            Self::Resting => "resting",
            Self::Waiting => "waiting for you",
            Self::Finished => "to read",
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
    /// How many commits it made: as many twigs in its nest.
    pub commits: u32,
}

/// A worker and what it launched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worker {
    /// The worker itself.
    pub member: Member,
    /// Its subagents and background commands: chicks.
    pub launched: Vec<Member>,
    /// Its place among the others of the branch, which gives its coat.
    pub slot: usize,
}

/// A mission: one bough. Without a name, the sessions nobody leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mission {
    /// Its name, under the coordinator.
    pub name: String,
    /// Who leads it. Without one, the branch only holds its workers.
    pub coordinator: Option<Member>,
    /// What the coordinator launched: chicks beside it.
    pub launched: Vec<Member>,
    /// Who works in it.
    pub workers: Vec<Worker>,
    /// Its place among the others, which gives its colours.
    pub slot: usize,
    /// The lead its coordinator answers to, when it is there.
    pub lead: Option<String>,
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

/// The coat of a worker: the `n`th of the `mission`th branch.
pub(crate) fn coat(mission: usize, n: usize) -> Ink {
    COATS[(mission * 3 + n) % COATS.len()]
}

/// The coat and the scarf of a coordinator.
pub(crate) fn chief(mission: usize) -> (Ink, Ink) {
    CHIEFS[mission % CHIEFS.len()]
}
