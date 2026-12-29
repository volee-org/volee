//! What happens in the tree: who is where, who flies, who speaks. No pixel here: the painter reads
//! this, and tests run it without a terminal.
//!
//! Time is counted in ticks, ten a second. Nothing moves that is not told by [`Scene::update`],
//! [`Scene::message`] or [`Scene::leave`]; a working bird weaves because its agent works. What is
//! told is true at once, in the names, the states and the counts: only the picture takes its time,
//! and [`Scene::finish`] ends it.

use std::collections::{HashMap, HashSet, VecDeque};

use super::brood::{self, FULL, Held, Mood, STRAW};
use super::flock::{Dress, Fate, Flock, Little, Member, Mission, State, lead_dress};
use super::look::{Eye, LAMP_FLYING, Look, Plumage, Pose, Rank, Size};
use super::oak::{self, Layout, Name, Plan, Role, Seat, Step, Who};
use super::show::{Act, Cue, FAREWELL, HATCHING, Show, Turn};
use unicode_width::UnicodeWidthStr as _;

use super::paint::{Ink, hash, hue, mix, round};
use super::talk::{Speech, Talk};

pub(super) type P = (f64, f64);

/// Ticks in a second.
pub const TICKS: u32 = 10;
/// The smallest window with a tree; under it the flock is said in words.
const LEAST: (u16, u16) = (80, 24);
/// How many letters fly at once: more would be a crowd nobody can follow.
const LETTERS: usize = 3;
/// When an egg opened that nobody saw open: it is always long ago.
const LONG_AGO: i32 = i32::MIN / 2;
/// How long a letter waits for its writer or its reader to be on a branch.
const PATIENCE: i32 = 300;
/// The egg cracks, then opens.
const CRACKS: i32 = 14;
const OPENS: i32 = 26;
/// Between two eggs that open, and between the first and the last, however many they are.
const APART: i32 = 3;
const TOGETHER: i32 = 10;
/// The V is formed, this long after its birds left; it is gone after that.
const GOES: i32 = 34;
const GONE: i32 = 84;
/// The longest one waits for its turn to take off from a place where another is named.
const SOON: i32 = 5;
/// A nest is woven, or comes undone, in this many ticks.
pub(crate) const WOVEN: i32 = 4;
/// A new bough is long enough for its nest after this many ticks.
const GROWS: i32 = 14;
/// Who goes to a bough that is still to grow flies this long at least.
const MOVES: i32 = 28;

/// One bird.
#[allow(clippy::struct_excessive_bools)] // Independent facts, and none is a state of another.
#[derive(Debug, Clone)]
pub(crate) struct Bird {
    pub(crate) id: String,
    /// What is written under it.
    pub(crate) name: String,
    /// The same without what the name of its mission already says.
    pub(crate) short: String,
    pub(crate) rank: Rank,
    pub(crate) state: State,
    /// Instead of the words of its state.
    guess: Option<String>,
    pub(crate) coat: Ink,
    pub(crate) scarf: Option<Ink>,
    pub(crate) cap: bool,
    pub(crate) mission: Option<usize>,
    /// The bough it is on.
    pub(crate) group: String,
    pub(crate) twigs: i32,
    pub(crate) launched: Vec<Little>,
    pub(crate) size: Size,
    /// Its feet. `None`: it has no perch.
    pub(crate) home: Option<P>,
    /// 1 when it looks to the right, away from the trunk.
    pub(crate) side: i32,
    pub(crate) nest: Option<Den>,
    /// No room for a bird: it is a little one in the nest of its coordinator.
    pub(crate) folded: bool,
    /// Its own rhythm, so that birds do not move as one.
    pub(crate) phase: i32,
    pub(crate) flight: Option<Flight>,
    /// How much of its nest is there, of [`WOVEN`], and how that changes.
    pub(crate) woven: i32,
    weaves: i32,
    /// It is on its way, and not in sight yet.
    pub(crate) absent: bool,
    /// The bough it sits on: that of its group, but while it moves to another.
    bough: String,
    /// It is not in the flock any more: it leaves.
    pub(crate) parting: bool,
    /// It leaves with its team.
    teamed: bool,
    /// The question it waits with.
    asks: Option<String>,
    /// It turns to another bird until then.
    turned: Option<(i32, i32)>,
    /// It hops until then.
    cheers: i32,
    /// When its egg began to hatch.
    hatching: Option<i32>,
}

/// Where a nest rests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Den {
    pub(crate) at: P,
    pub(crate) size: Size,
    /// The bird sits in it.
    pub(crate) inside: bool,
}

/// What the bubble shows now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Said<'a> {
    /// The message, for who wants to read it whole.
    pub(crate) id: Option<&'a str>,
    pub(crate) speaker: &'a str,
    pub(crate) reader: Option<&'a str>,
    /// Who speaks, and to whom.
    pub(crate) head: &'a str,
    /// It asks the person something.
    pub(crate) call: bool,
    pub(crate) text: &'a str,
    /// How many wait for their turn.
    pub(crate) more: usize,
}

/// A bird in the air.
#[derive(Debug, Clone)]
pub(crate) enum Flight {
    /// With an envelope, to another bird.
    Carry {
        from: P,
        to: P,
        t: i32,
        n: i32,
        reader: String,
    },
    /// Beside the reader, while it speaks.
    Hover { at: P, until: i32 },
    /// Back to its branch, or to a new one.
    Home { from: P, t: i32, n: i32 },
    /// Out of the picture, for good.
    Away { from: P, to: P, t: i32, n: i32 },
    /// In the V of its mission: the `rank`th from the head.
    Formation {
        from: P,
        t: i32,
        party: u32,
        team: usize,
        rank: usize,
    },
}

/// Where a bird is now, and how it is drawn there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Posture {
    pub(crate) at: P,
    pub(crate) look: Look,
    pub(crate) letter: bool,
}

/// A piece of confetti, or a straw that falls.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Paper {
    pub(crate) at: P,
    speed: P,
    pub(crate) ink: Ink,
    age: i32,
}

/// A little one that ended and flies off.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stray {
    pub(crate) at: P,
    pub(crate) dir: i32,
    pub(crate) coat: Ink,
    age: i32,
}

/// Missions that closed at once: their birds are in the air, in a V each. Another one may leave
/// before these are gone.
#[derive(Debug, Clone)]
struct Party {
    id: u32,
    t: i32,
    teams: usize,
    /// How far from the middle of the sky, in heights of the window: another V may be there.
    aside: f64,
}

/// A message whose birds are not free yet.
#[derive(Debug, Clone)]
struct Letter {
    from: String,
    to: String,
    until: i32,
}

/// A way to go from a bird to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// To who leads, or the lead.
    Up,
    /// To who is led.
    Down,
    /// Along the branches.
    Left,
    /// Along the branches.
    Right,
}

/// What a nest shows, and how many more it holds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Brood {
    pub(crate) nest: brood::Nest,
    pub(crate) held: Vec<Held>,
    pub(crate) more: usize,
}

/// One line about the chosen bird.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Fact {
    pub(crate) mark: char,
    pub(crate) ink: Ink,
    pub(crate) what: String,
    pub(crate) note: String,
}

/// The tree and everybody in it.
#[derive(Debug, Clone)]
pub struct Scene {
    /// How light the sky is, in eighths.
    pub(crate) light: u8,
    /// The time of the wall clock, in milliseconds.
    clock: i64,
    who: Who,
    /// The tree once everything told has happened, and where everybody is in it.
    goal: Layout,
    last: Plan,
    /// The tree as it is now: the goal, or a step towards it.
    pub(crate) plan: Plan,
    /// The workers are in the nest of their coordinator in the tree of now.
    nested: bool,
    show: Show,
    /// Whether anything is animated.
    moves: bool,
    /// What just happened, in words, while it is shown.
    news: String,
    /// Whose name is in it, and what is said of them, while they may still get another one.
    news_of: Option<(String, &'static str)>,
    pub(crate) birds: Vec<Bird>,
    pub(crate) now: i32,
    pub(crate) papers: Vec<Paper>,
    pub(crate) strays: Vec<Stray>,
    parties: Vec<Party>,
    /// How many there were.
    farewells: u32,
    letters: VecDeque<Letter>,
    /// The last words of a mission, and when to say them: a bubble does not cover an egg that opens.
    farewell_words: Vec<(i32, Speech)>,
    talk: Talk,
    /// What the chosen bird says stays on screen.
    held: bool,
    /// What each mission can be called.
    pub(crate) signs: Vec<Vec<String>>,
    /// How many times everybody took a place.
    pub(crate) settled: u32,
    flock: Flock,
    /// The bird the keys are on.
    pub(crate) selected: Option<String>,
}

/// Whether this name would be read as the one of that bird: it is at its feet.
fn under(name: &Name, b: &Bird) -> bool {
    let Some((x, y)) = b.home else {
        return false;
    };
    let u = b.size.u().max(0.5);
    let below = 2. * f64::from(name.row) - y;
    (-1. ..=6. * u + 6.).contains(&below) && (name.x - x).abs() <= 12. * u
}

/// One line for all of it: a dot says where a paragraph ends.
fn one_line(text: &str) -> String {
    let parts = text.split("\n\n").map(clean).filter(|p| !p.is_empty());
    parts.collect::<Vec<_>>().join(" · ")
}

/// Where a moment is among the missions that close in a story.
#[derive(Debug, Clone, Default)]
pub struct Story {
    /// Closed by then.
    pub closed: Vec<String>,
    /// Still to close.
    pub later: Vec<String>,
}

/// The side of every bough of a tree that was kept, -1 on the left and 1 on the right, from the top.
/// Nothing when it cannot be read.
pub(crate) fn sides(shape: &str) -> Vec<(i32, String)> {
    Layout::read(shape).map_or_else(Vec::new, |tree| tree.sides())
}

/// Who the tree has to seat.
fn who(flock: &Flock) -> Who {
    let group = |m: &Mission| oak::Group {
        id: m.id.clone(),
        coordinator: m.coordinator.as_ref().map(|c| c.id.clone()),
        workers: m.workers.iter().map(|w| w.member.id.clone()).collect(),
        ribbon: is_mission(m).then(|| m.ribbon()),
        side: m.side,
    };
    let some = |m: &&Mission| m.coordinator.is_some() || !m.workers.is_empty();
    Who {
        leads: flock.leads.iter().map(|l| l.id.clone()).collect(),
        groups: flock.missions.iter().filter(some).map(group).collect(),
    }
}

/// What is said of a mission that is new, and of an agent.
const BEGINS: &str = "begins";
const ARRIVES: &str = "arrives";
/// The same of a mission that is over: nobody has its name any more, [`Scene::closed_as`] says it.
const CLOSES: &str = "is closed";

/// Not the sessions nobody leads.
fn is_mission(m: &Mission) -> bool {
    m.coordinator.is_some() || !m.name.is_empty()
}

/// The size a bird is drawn at: the smallest one is drawn by hand, once.
fn drawn(u: f64) -> Size {
    if u <= 0.45 {
        Size(42)
    } else {
        Size((u * 100.).round() as u16)
    }
}

impl Scene {
    /// The scene for a window. `None` when it is too small to draw a tree.
    pub fn new(cols: u16, rows: u16, flock: Flock) -> Option<Self> {
        Self::planted(cols, rows, flock, None)
    }

    /// The same, with the tree of another time, as [`Scene::shape`] wrote it: whoever is still
    /// there has the same place.
    pub fn planted(cols: u16, rows: u16, flock: Flock, shape: Option<&str>) -> Option<Self> {
        let who = who(&flock);
        let before = shape.and_then(Layout::read);
        let goal = grown(cols, rows, &who, before.as_ref())?;
        let plan = Plan::new(&goal, &who);
        let nested = goal.folded;
        let mut scene = Self {
            light: 0,
            clock: 0,
            who,
            goal,
            last: plan.clone(),
            plan,
            show: Show::default(),
            moves: true,
            news: String::new(),
            news_of: None,
            birds: Vec::new(),
            now: 0,
            papers: Vec::new(),
            strays: Vec::new(),
            parties: Vec::new(),
            farewells: 0,
            nested,
            letters: VecDeque::new(),
            farewell_words: Vec::new(),
            talk: Talk::default(),
            held: false,
            signs: Vec::new(),
            settled: 0,
            flock: Flock::default(),
            selected: None,
        };
        scene.list(flock);
        for b in &mut scene.birds {
            b.absent = false;
        }
        scene.seat(true);
        Some(scene)
    }

    /// The same tree at another moment of a story, with nothing on its way: who was there has the
    /// same place, and the cuts are those of then.
    pub fn jump(&self, flock: Flock, story: &Story) -> Option<Self> {
        let (cols, rows) = (self.goal.w as u16, (self.goal.h / 2) as u16 + 1);
        let mut scene = Self::moment((cols, rows), flock, Some(&self.goal), story)?;
        scene.moves = self.moves;
        Some(scene)
    }

    /// A moment of a story, in the tree that [`Scene::shape`] wrote.
    pub fn told(
        size: (u16, u16),
        flock: Flock,
        shape: Option<&str>,
        story: &Story,
    ) -> Option<Self> {
        let before = shape.and_then(Layout::read);
        Self::moment(size, flock, before.as_ref(), story)
    }

    fn moment(
        (cols, rows): (u16, u16),
        flock: Flock,
        before: Option<&Layout>,
        story: &Story,
    ) -> Option<Self> {
        let mut goal = grown(cols, rows, &who(&flock), before)?;
        // Whoever is not there at that moment left a cut: only a mission that was closed by then
        // has one, and not one that had yet to begin.
        let old = before.map_or(&[][..], |b| &b.cuts);
        // A name may be used again: the oldest cuts are those of the ones closed by then.
        let mut kept: HashMap<String, usize> = HashMap::new();
        goal.cuts.retain(|cut| {
            let closed = story.closed.iter().filter(|id| **id == cut.of).count();
            if !story.later.contains(&cut.of) {
                return closed > 0 || old.iter().any(|c| c.of == cut.of);
            }
            let kept = kept.entry(cut.of.clone()).or_default();
            *kept += 1;
            *kept <= closed
        });
        let newest = goal.cuts.iter().map(|cut| cut.age).min().unwrap_or(0);
        for cut in &mut goal.cuts {
            cut.age -= newest;
        }
        Self::planted(cols, rows, flock, Some(&goal.write()))
    }

    /// The shape of the tree, to keep.
    pub fn shape(&self) -> String {
        self.goal.write()
    }

    /// The window changed: everybody has a place at once. False when it is now too small.
    pub fn resize(&mut self, cols: u16, rows: u16) -> bool {
        self.finish();
        let Some(goal) = grown(cols, rows, &self.who, Some(&self.goal)) else {
            return false;
        };
        self.goal = goal;
        self.last = Plan::new(&self.goal, &self.who);
        self.settle();
        self.seat(true);
        true
    }

    /// Whether changes are shown as they happen, or only their end.
    pub fn animate(&mut self, moves: bool) {
        self.moves = moves;
        if !moves {
            self.finish();
        }
    }

    /// What time it is, in milliseconds since the Unix epoch: how long a command has run.
    pub fn at(&mut self, clock: i64) {
        self.clock = clock;
    }

    /// The agents as they are now. Facts change at once; the tree follows.
    pub fn update(&mut self, flock: Flock) {
        if flock == self.flock {
            return;
        }
        let who = who(&flock);
        let told = self.news().is_some();
        let before = std::mem::take(&mut self.flock);
        let states: Vec<(String, State)> = self
            .birds
            .iter()
            .filter(|b| !b.parting)
            .map(|b| (b.id.clone(), b.state))
            .collect();
        let known: HashSet<&str> = states.iter().map(|(id, _)| id.as_str()).collect();
        self.list(flock);
        self.reword();
        let mut come: Vec<String> = self
            .birds
            .iter()
            .filter(|b| !b.parting && !known.contains(b.id.as_str()))
            .map(|b| b.id.clone())
            .collect();
        let gone: Vec<String> = self
            .birds
            .iter()
            .filter(|b| b.parting && known.contains(b.id.as_str()))
            .map(|b| b.id.clone())
            .collect();
        // Everything moves at once: nobody would see that somebody calls.
        let urgent = self.birds.iter().any(|b| {
            let was = states.iter().find(|(id, _)| *id == b.id).map(|(_, s)| *s);
            !b.parting && was != Some(b.state) && b.state.needs_you()
        });
        if !self.moves {
            self.finish();
        }
        if who == self.who {
            if urgent && (self.show.sweeps() || self.hides_who_waits()) {
                self.finish();
            }
            return;
        }
        let steps = self.goal.follow(&who);
        self.who = who;
        if let Some(step) = steps.last() {
            self.goal = step.layout().clone();
        }
        self.last = Plan::new(&self.goal, &self.who);
        let again = |s: &Step| matches!(s, Step::Again { .. });
        let sweeps = steps.iter().any(again);
        // Until the whole tree is drawn again the names are those of the tree on screen: who waits for
        // the person may have none there.
        let unnamed = |b: &Bird| b.state.needs_you() && self.unnamed(b);
        let lost = (sweeps || self.show.will_sweep()) && self.birds.iter().any(unnamed);
        if !self.moves || lost || urgent && (sweeps || self.show.sweeps()) {
            self.finish();
            return;
        }
        let (news, of) = self.words_of(&before, &come, &gone);
        // A change with nothing to say leaves what is still shown its words.
        if !told || !news.is_empty() {
            (self.news, self.news_of) = (news, of);
        }
        come.extend(self.find_room());
        self.show.add(self.acts(steps, &come, &gone));
        self.fold_in();
        self.settled += 1;
        if self.show.is_over() {
            self.settle();
            self.seat(false);
        }
        while self.show.is_late() {
            self.skip_one();
        }
        if self.hides_who_waits() {
            self.finish();
            return;
        }
        self.hurry();
        self.make_way();
    }

    /// Those the tree had no place for, and has one now: they come as somebody new does.
    fn find_room(&mut self) -> Vec<String> {
        let (plan, last) = (&self.plan, &self.last);
        let waited = |b: &&mut Bird| {
            let had = b.home.is_some() || plan.seats.contains_key(&b.id);
            !had && !b.parting && !b.absent && last.seats.contains_key(&b.id)
        };
        let new = self.birds.iter_mut().filter(waited).map(|b| {
            b.absent = true;
            b.id.clone()
        });
        new.collect()
    }

    /// Whether it has a place in the tree of now, and none in the one on screen.
    fn unnamed(&self, b: &Bird) -> bool {
        let seats = |plan: &Plan| plan.seats.contains_key(&b.id);
        !b.parting && seats(&self.last) && !seats(&self.plan)
    }

    /// Before everything moves at once the names are those of the tree on screen. Somebody who has
    /// no place in it would wait to be named: what comes before is over now, and the next tick
    /// begins that movement. Birds that were about to leave do it over the tree that changes.
    fn hurry(&mut self) {
        if !self.show.will_sweep() || !self.birds.iter().any(|b| self.unnamed(b)) {
            return;
        }
        // The tree on screen stays the one the movement starts from. Several missions that were to leave
        // one after the other leave together.
        let mut leave = Vec::new();
        for cue in self.show.hurry() {
            match cue {
                Cue::Arrive(id) => {
                    if let Some(i) = self.find(&id) {
                        self.birds[i].absent = false;
                    }
                }
                Cue::Vee(teams) => leave.extend(teams),
                Cue::Leave(_) => self.cue(cue),
                Cue::Undo(_) | Cue::Cheer(_) => {}
            }
        }
        if !leave.is_empty() {
            self.cue(Cue::Vee(leave));
        }
    }

    /// The birds still on the place a name is for, when it is not theirs any more. None once the tree
    /// of now has that name there: its own bird is there too.
    fn holders<'a>(&'a self, name: &'a Name) -> impl Iterator<Item = &'a Bird> {
        let same = |n: &Name| n.id == name.id && n.row == name.row && (n.x - name.x).abs() < 0.1;
        let settled = self.show.is_over() || self.plan.names.iter().any(same);
        let owner = self.birds.iter().find(|b| b.id == name.id && !b.parting);
        // The name of a mission is right under whoever is of it.
        let sign = owner.map_or(Some(&name.id), |b| {
            (b.rank == Rank::Coordinator).then_some(&b.group)
        });
        let seats = &self.named().seats;
        self.birds.iter().filter(move |b| {
            let theirs = b.id == name.id && !b.parting || sign == Some(&b.group);
            let place = seats.get(&b.id).map(|s| (s.x, s.y));
            let left = b.parting || place != b.home;
            !settled && !theirs && left && b.in_sight() && under(name, b)
        })
    }

    /// The names, each on the place its bird goes to, or under it while it still sits where it was.
    pub(crate) fn names(&self) -> impl Iterator<Item = &Name> {
        self.named().names.iter().map(|n| {
            let was = |b: &&Bird| {
                let seat = self.plan.seats.get(&b.id).map(|s| (s.x, s.y));
                b.id == n.id && !b.parting && b.sits() && seat == b.home
            };
            let old = |b: &Bird| self.plan.names.iter().find(|o| o.id == b.id);
            self.birds.iter().find(was).and_then(old).unwrap_or(n)
        })
    }

    /// Whether another bird still sits over the place of this name: it would be read as its own.
    pub(crate) fn is_taken(&self, name: &Name) -> bool {
        self.holders(name).any(Bird::sits)
    }

    /// The birds that have yet to leave a place where another one is named.
    fn in_the_way(&self) -> Vec<String> {
        let leaves = |b: &&Bird| {
            matches!(
                b.flight,
                Some(Flight::Formation { .. } | Flight::Away { .. })
            )
        };
        let names = self.names();
        let all = names.flat_map(|n| self.holders(n)).filter(|b| !leaves(b));
        all.map(|b| b.id.clone()).collect()
    }

    /// Whether who needs the person has its name on a place that is not free.
    fn hides_who_waits(&self) -> bool {
        let mut taken = self.names().filter(|n| self.is_taken(n));
        taken.any(|n| {
            let owner = self.birds.iter().find(|b| b.id == n.id && !b.parting);
            let group = owner.map_or(&n.id, |b| &b.group);
            let calls = |b: &Bird| {
                let mine = b.id == n.id || b.group == *group && self.has_no_name(b);
                mine && !b.parting && matches!(b.state, State::Waiting | State::Blocked)
            };
            self.birds.iter().any(calls)
        })
    }

    /// A name waits less than a second for the birds that leave its place: what comes before is over
    /// now, and they leave at the next tick.
    fn make_way(&mut self) {
        while !self.show.is_over() && !self.show.will_sweep() {
            let way = self.in_the_way();
            let moves = |id: &String| {
                let bough = self.birds.iter().find(|b| b.id == *id).map(|b| &b.bough);
                match self.show.tree() {
                    Some(Step::Close { groups, .. }) => bough.is_some_and(|b| groups.contains(b)),
                    Some(Step::Leave { ids, .. }) => ids.contains(id),
                    _ => false,
                }
            };
            let begins = self.show.begins() && way.iter().all(moves);
            if way.is_empty() || begins || self.show.lets_go(&way) {
                return;
            }
            if self.show.begins() {
                self.begin();
            }
            for cue in self.show.skip() {
                match cue {
                    Cue::Arrive(id) => {
                        if let Some(i) = self.find(&id) {
                            self.birds[i].absent = false;
                        }
                    }
                    Cue::Vee(_) | Cue::Leave(_) => self.cue(cue),
                    Cue::Undo(_) | Cue::Cheer(_) => {}
                }
            }
        }
    }

    /// What just happened, in words: who comes and who leaves is said before it is seen.
    fn words_of(
        &self,
        before: &Flock,
        come: &[String],
        gone: &[String],
    ) -> (String, Option<(String, &'static str)>) {
        let named = |m: &&Mission| is_mission(m) && !m.name.is_empty();
        let has = |flock: &Flock, id: &str| flock.missions.iter().any(|m| m.id == id);
        let new: Vec<&Mission> = self.flock.missions.iter().filter(named).collect();
        let new: Vec<_> = new.iter().filter(|m| !has(before, &m.id)).collect();
        let old = before.missions.iter().filter(named);
        let old: Vec<_> = old.filter(|m| !has(&self.flock, &m.id)).collect();
        let name = |id: &String| self.birds.iter().find(|b| b.id == *id);
        let of = match (&new[..], &old[..], come, gone) {
            ([m], ..) => Some((m.id.clone(), BEGINS)),
            ([], [m], ..) => Some((m.id.clone(), CLOSES)),
            ([], [], [id], []) => Some((id.clone(), ARRIVES)),
            _ => None,
        };
        let words = match (&new[..], &old[..], come, gone) {
            ([_], ..) | ([], [], [_], []) => {
                let words = of.as_ref().and_then(|of| self.words_now(of));
                words.unwrap_or_default()
            }
            ([], [m], ..) => format!("{} {CLOSES}", clean(&m.name)),
            ([], many, ..) if !many.is_empty() => format!("{} missions are closed", many.len()),
            ([], [], [], [id]) => {
                name(id).map_or_else(String::new, |b| format!("{} leaves", b.name))
            }
            (many, ..) if !many.is_empty() => format!("{} missions begin", many.len()),
            _ => String::new(),
        };
        (words, of)
    }

    /// What is said of a mission or a bird, by the name it has now.
    fn words_now(&self, (id, what): &(String, &'static str)) -> Option<String> {
        // Another one may have the key of the one that was closed.
        if *what == CLOSES {
            return None;
        }
        let name = if *what == BEGINS {
            let mission = self.flock.missions.iter().find(|m| m.id == *id)?;
            clean(&mission.name)
        } else {
            self.birds.iter().find(|b| b.id == *id)?.name.clone()
        };
        Some(format!("{name} {what}"))
    }

    /// What there is to see until the tree is as it was told, in order.
    fn acts(&self, steps: Vec<Step>, come: &[String], gone: &[String]) -> Vec<Act> {
        let mut acts = Vec::new();
        let bird = |id: &str| self.birds.iter().find(|b| b.id == id);
        let alone = |id: &&String| bird(id).is_some_and(|b| !b.teamed);
        let leave: Vec<_> = gone.iter().filter(alone).cloned().collect();
        if !leave.is_empty() {
            let cues = leave.into_iter().map(|id| (0, Cue::Leave(id))).collect();
            acts.push(Act::new(8, cues));
        }
        // Who found a perch flies to it; who is folded in a nest is there.
        let perch = |id: &str| self.last.seats.get(id).is_some_and(|s| !s.folded);
        let mut left: Vec<&String> = come.iter().filter(|id| perch(id)).collect();
        let arrive = |ids: Vec<&String>, from: i32| -> Vec<(i32, Cue)> {
            let gap = (30 / ids.len().max(1) as i32).clamp(1, 5);
            let at = (0..).map(|n| from + n * gap);
            at.zip(ids)
                .map(|(at, id)| (at, Cue::Arrive(id.clone())))
                .collect()
        };
        // When the whole tree is drawn again, what comes before is in that drawing: a bough does not go
        // back first, for a tree that is about to be another.
        let again = |s: &Step| matches!(s, Step::Again { .. });
        let from = steps.iter().rposition(again).unwrap_or(0);
        for step in steps.into_iter().skip(from) {
            let mut cues = Vec::new();
            match &step {
                Step::Close { groups, .. } => cues.push((0, Cue::Undo(groups.clone()))),
                Step::Open { groups, .. } => {
                    let of = |id: &str| bird(id).is_some_and(|b| groups.contains(&b.group));
                    let (mine, others) = left.iter().partition(|id| of(id));
                    left = others;
                    cues = arrive(mine, 3);
                }
                Step::Join { ids, .. } => {
                    let (mine, others) = left.iter().partition(|id| ids.contains(id));
                    left = others;
                    cues = arrive(mine, 1);
                }
                _ => {}
            }
            acts.push(Act::tree(step, cues));
        }
        if !left.is_empty() {
            let cues = arrive(left, 0);
            acts.push(Act::new(cues.last().map_or(0, |c| c.0) + 14, cues));
        }
        acts
    }

    /// Everybody of the flock, keeping what each bird was doing. Whoever is not in it any more
    /// stays, as somebody who leaves; whoever comes is not in sight yet.
    fn list(&mut self, flock: Flock) {
        let mut before = std::mem::take(&mut self.birds);
        let mut out = Vec::new();
        for m in &flock.leads {
            out.push(Bird::new(m, Rank::Lead, lead_dress(m), &[]));
        }
        self.signs = signs(&flock.missions);
        for (n, mission) in flock.missions.iter().enumerate() {
            let own = |mut b: Bird| {
                b.mission = Some(n);
                b.group.clone_from(&mission.id);
                b
            };
            if let Some(c) = &mission.coordinator {
                let dress = mission.chief_dress();
                let mut b = own(Bird::new(c, Rank::Coordinator, dress, &mission.launched));
                b.name = clean(&mission.name);
                b.short.clone_from(self.signs[n].get(1).unwrap_or(&b.name));
                out.push(b);
            }
            for w in &mission.workers {
                let dress = mission.dress(w);
                out.push(own(Bird::new(&w.member, Rank::Worker, dress, &w.launched)));
            }
        }
        shorten(&mut out, &flock.missions);
        for b in &mut out {
            if let Some(i) = before.iter().position(|o| o.id == b.id) {
                let old = before.swap_remove(i);
                if let Some(den) = old.nest.filter(|_| self.moves && old.in_sight()) {
                    let ended = |l: &&Little| b.launched.iter().all(|k| k.id != l.id);
                    self.strays
                        .extend(old.launched.iter().filter(ended).map(|_| Stray {
                            at: (den.at.0, den.at.1 - 8. * old.size.u()),
                            dir: old.side,
                            coat: old.coat,
                            age: 0,
                        }));
                }
                b.keep(old, self.now);
            }
        }
        // Eggs that hatch at the same time open one after the other.
        let now = self.now;
        let hatch = |b: &&mut Bird| b.hatching == Some(now);
        let last = out.iter_mut().filter(hatch).count() as i32 - 1;
        for (n, b) in out.iter_mut().filter(hatch).enumerate() {
            let n = n as i32;
            b.hatching = Some(now + (n * APART).min(n * TOGETHER / last.max(1)));
        }
        for mut b in before {
            // Nothing is left of who had no bird, but in the nest of a coordinator that has yet to leave.
            if b.home.is_some() && !b.absent && (!b.folded || b.teamed) {
                (b.parting, b.mission, b.asks) = (true, None, None);
                if b.state == State::Waiting {
                    b.state = State::Awake;
                }
                out.push(b);
            }
        }
        self.birds = out;
        self.flock = flock;
    }

    /// Everybody on the perch the tree of now gives them. `jump`: at once, with no flight.
    fn seat(&mut self, jump: bool) {
        self.settled += 1;
        for b in self.birds.iter_mut().filter(|b| !b.parting) {
            if jump && matches!(b.flight, Some(Flight::Formation { .. })) {
                // It is out of its V, for good.
                b.teamed = false;
            }
            let Some(seat) = self.plan.seats.get(&b.id) else {
                if jump {
                    (b.home, b.nest, b.flight) = (None, None, None);
                    (b.woven, b.weaves) = (WOVEN, 0);
                }
                continue;
            };
            let old = b.home.filter(|_| b.in_sight() && !jump);
            if jump && b.folded && !seat.folded {
                // It is out of the nest it was to leave with: no V has it.
                b.teamed = false;
            }
            b.sit(seat);
            if b.folded {
                b.absent = false;
            }
            if jump {
                b.flight = None;
                (b.woven, b.weaves) = (WOVEN, 0);
            } else if let Some((from, to)) = old.zip(b.home)
                && !b.folded
                && (from.0 - to.0).hypot(from.1 - to.1) > 0.5
                && b.flight.is_none()
            {
                let n = trip(from, to);
                b.flight = Some(Flight::Home { from, t: 0, n });
                b.woven = 0;
            } else if b.folded && b.flight.is_none() && b.weaves < 0 {
                // The nest that came undone was where its team was before.
                b.weaves = 1;
            }
        }
        self.tuck();
    }

    /// In a nest, one is beside the other, for the keys.
    fn tuck(&mut self) {
        let mut folded: Vec<String> = Vec::new();
        for b in self.birds.iter_mut().filter(|b| b.folded && !b.parting) {
            let nth = folded.iter().filter(|g| **g == b.group).count();
            folded.push(b.group.clone());
            b.home = b.nest.map(|den| {
                let aside = nth as f64 * 3. - 3.;
                (den.at.0 + aside * f64::from(b.side), den.at.1 + 8.)
            });
        }
    }

    /// Whoever comes to a nest that is already there is in it at once, whatever is still to be
    /// shown: the nest says how many they are, and who waits for the person.
    fn fold_in(&mut self) {
        if !self.nested {
            return;
        }
        for i in 0..self.birds.len() {
            let b = &self.birds[i];
            let seat = self.last.seats.get(&b.id).filter(|s| s.folded);
            let Some(seat) = seat.filter(|_| b.absent && !b.parting) else {
                continue;
            };
            let there = |o: &&Bird| {
                let holds = o.rank == Rank::Coordinator || o.folded;
                holds && o.group == b.group && !o.parting && !o.absent
            };
            let Some(mate) = self.birds.iter().find(there) else {
                continue;
            };
            let (nest, side) = (mate.nest, mate.side);
            let b = &mut self.birds[i];
            b.sit(seat);
            (b.nest, b.side, b.absent) = (nest, side, false);
        }
        self.tuck();
    }

    /// The oldest step is taken as seen: the next ones have the time to be.
    fn skip_one(&mut self) {
        if self.show.begins() {
            self.begin();
        }
        for cue in self.show.skip() {
            match cue {
                Cue::Arrive(id) => {
                    if let Some(i) = self.find(&id) {
                        self.birds[i].absent = false;
                    }
                }
                Cue::Leave(id) => self.birds.retain(|b| b.id != id || !b.parting),
                Cue::Vee(teams) => {
                    let groups = self.groups_of(&teams);
                    let mine = |b: &Bird| {
                        let flies = teams.iter().flatten().any(|id| *id == b.id);
                        flies || b.folded && b.teamed && groups.contains(&b.group)
                    };
                    self.birds.retain(|b| !(b.parting && mine(b)));
                    for b in self.birds.iter_mut().filter(|b| mine(b)) {
                        b.teamed = false;
                    }
                }
                Cue::Undo(_) | Cue::Cheer(_) => {}
            }
        }
    }

    /// The end of everything that moves, at once: what every animation leads to. What is said is
    /// still said.
    pub fn finish(&mut self) {
        self.say_farewells(true);
        let quiet = self.show.is_over()
            && self.parties.is_empty()
            && self.papers.is_empty()
            && self.strays.is_empty()
            && self.letters.is_empty()
            && self.birds.iter().all(Bird::is_settled);
        if quiet && self.plan == self.last {
            return;
        }
        self.show.clear();
        self.news.clear();
        self.news_of = None;
        self.papers.clear();
        self.strays.clear();
        self.letters.clear();
        self.parties.clear();
        self.birds.retain(|b| !b.parting);
        for b in &mut self.birds {
            (b.absent, b.teamed, b.turned, b.cheers) = (false, false, None, 0);
            if b.hatching.is_some() {
                b.hatching = Some(LONG_AGO);
            }
        }
        self.settle();
        self.seat(true);
    }

    /// The tree of now is the last one.
    fn settle(&mut self) {
        self.plan = self.last.clone();
        self.nested = self.goal.folded;
    }

    /// Whether something happens that a key ends.
    pub fn is_playing(&self) -> bool {
        !self.show.is_over() || !self.parties.is_empty() || self.birds.iter().any(|b| b.absent)
    }

    /// What just happened, in words, while it is shown.
    pub fn news(&self) -> Option<&str> {
        let shown = !self.news.is_empty() && self.is_playing();
        shown.then_some(self.news.as_str())
    }

    /// The change of the tree that is drawn now.
    pub(crate) fn turn(&self) -> Option<&Turn> {
        self.show.turn()
    }

    /// The plan the names are written on: where everybody goes, as soon as it is known. Before
    /// everything moves at once, that is still the tree of now.
    pub(crate) fn named(&self) -> &Plan {
        if self.show.will_sweep() {
            &self.plan
        } else {
            &self.last
        }
    }

    /// Whether the name of its team stands for it: it is folded in that nest, or it will be once there.
    pub(crate) fn has_no_name(&self, b: &Bird) -> bool {
        b.folded || self.named().seats.get(&b.id).is_some_and(|s| s.folded)
    }

    /// How many agents have no place: the tree is full.
    pub fn unseated(&self) -> usize {
        let there = self.birds.iter().filter(|b| !b.parting);
        there
            .filter(|b| !self.last.seats.contains_key(&b.id))
            .count()
    }

    /// How light the sky is, from 0, deep night, to 8. In steps: each one draws the sky anew.
    pub fn dawn(&mut self, light: u8) {
        self.light = light.min(8);
    }

    /// Whether a message sent now would leave at once.
    pub fn post_is_free(&self) -> bool {
        self.letters.is_empty()
    }

    /// Put the keys on a bird, or on none.
    pub fn select(&mut self, id: Option<&str>) {
        self.selected = id.map(str::to_owned);
    }

    /// Whether what the chosen bird says stays on screen: the person chose it.
    pub fn hold(&mut self, held: bool) {
        self.held = held;
    }

    /// Whether something moves that is not a bird at its work: more frames are worth it.
    pub fn is_lively(&self) -> bool {
        self.is_playing()
            || !self.papers.is_empty()
            || !self.strays.is_empty()
            || !self.letters.is_empty()
            || self.birds.iter().any(|b| {
                let hatching = b
                    .hatching
                    .is_some_and(|since| self.now - since < OPENS + 40);
                b.flight.is_some() || b.state == State::Waiting || hatching
            })
    }

    /// Whether somebody is on its way, or speaks.
    pub fn in_the_air(&self) -> bool {
        self.is_playing()
            || !self.letters.is_empty()
            || !self.talk.is_done()
            || self.birds.iter().any(|b| b.flight.is_some())
    }

    /// Whether anything moves at all.
    pub fn is_still(&self) -> bool {
        let runs = |b: &Bird| b.launched.iter().any(|l| l.fate == Fate::Running);
        let rests = |b: &Bird| matches!(b.state, State::Awake | State::Published) && !runs(b);
        !self.is_lively() && self.talk.is_quiet() && self.birds.iter().all(rests)
    }

    /// The missions, in the order of the flock.
    pub(crate) fn missions(&self) -> &[Mission] {
        &self.flock.missions
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.birds.iter().position(|b| b.id == id)
    }

    /// A message: the bird flies to the other with an envelope, and the bubble says it when its
    /// turn comes. The bird waits for both to be on their branch.
    pub fn message(&mut self, from: &str, to: &str, text: &str) {
        self.mail(None, from, to, Some(text));
    }

    /// A message known by its `id`; without `text` the bird flies and nothing is said.
    pub fn mail(&mut self, id: Option<&str>, from: &str, to: &str, text: Option<&str>) {
        self.letters.push_back(Letter {
            from: from.to_owned(),
            to: to.to_owned(),
            until: self.now + PATIENCE,
        });
        if let Some(text) = text {
            self.words(id, from, Some(to), text, false);
        }
    }

    /// Words in the bubble, from somebody who stays on its branch; `to` is `None` for everybody.
    pub fn tell(&mut self, id: Option<&str>, from: &str, to: Option<&str>, text: &str) {
        self.words(id, from, to, text, false);
    }

    /// The question somebody had for the person, as a thing of the past.
    pub fn asked(&mut self, from: &str, text: &str) {
        self.words(None, from, None, text, true);
    }

    fn words(&mut self, id: Option<&str>, from: &str, to: Option<&str>, text: &str, call: bool) {
        self.talk.push(Speech {
            id: id.map(str::to_owned),
            speaker: from.to_owned(),
            reader: to.map(str::to_owned),
            head: String::new(),
            text: one_line(text),
            closes: None,
            call,
        });
    }

    /// The last words that waited for the eggs to open, or all of them.
    fn say_farewells(&mut self, all: bool) {
        let now = self.now;
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.farewell_words)
            .into_iter()
            .partition(|(at, _)| all || *at <= now);
        self.farewell_words = wait;
        for (_, speech) in due {
            self.talk.push(speech);
        }
    }

    /// Time goes by for what is said, and for nothing else: a still picture is read too.
    pub fn read_on(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.speak();
        }
    }

    fn speak(&mut self) {
        let held = self.selected.as_deref().filter(|_| self.held);
        self.talk.tick(held);
        // Who speaks is known by its name for as long as it is said, even if it leaves.
        while let Some(speech) = self.talk.open().filter(|s| s.head.is_empty()) {
            match (self.head(speech), self.talk.open_mut()) {
                (Some(head), Some(speech)) => speech.head = head,
                _ => self.talk.skip(),
            }
        }
    }

    /// Who speaks to whom, when they are there.
    fn head(&self, speech: &Speech) -> Option<String> {
        let name = |id: &str| {
            let found = self.birds.iter().find(|b| b.id == id);
            found.map(|b| b.name.clone())
        };
        let from = name(&speech.speaker)?;
        match &speech.reader {
            None if speech.call => Some(format!("{from} asked you")),
            None => Some(from),
            Some(to) if speech.speaker != *to => name(to).map(|to| format!("{from} → {to}")),
            Some(_) => None,
        }
    }

    /// The name of a mission changed. `mission` is its key, which never does: nobody moves.
    pub fn rename(&mut self, mission: &str, name: &str) {
        let is = |m: &&mut Mission| m.id == mission && is_mission(m) && m.name != name;
        let mut flock = self.flock.clone();
        if let Some(m) = flock.missions.iter_mut().find(is) {
            name.clone_into(&mut m.name);
            self.update(flock);
        }
    }

    /// The same for a mission that was closed, for as long as something here still has its name.
    pub fn closed_as(&mut self, mission: &str, name: &str) {
        let name = clean(name);
        let own = |b: &&mut Bird| b.parting && b.group == mission && b.rank == Rank::Coordinator;
        for b in self.birds.iter_mut().filter(own) {
            b.name.clone_from(&name);
        }
        let of = self.news_of.as_ref();
        if of.is_some_and(|(id, what)| id == mission && *what == CLOSES) {
            self.news = format!("{name} {CLOSES}");
        }
        self.talk.rename(mission, &name);
        for (_, speech) in &mut self.farewell_words {
            speech.rename(mission, &name);
        }
    }

    /// What is being said, or about to be, takes the new name of whoever has one.
    fn reword(&mut self) {
        if let Some(words) = self.news_of.as_ref().and_then(|of| self.words_now(of)) {
            self.news = words;
        }
        let open = self.talk.open().filter(|s| !s.head.is_empty());
        if let Some(head) = open.and_then(|s| self.head(s))
            && let Some(speech) = self.talk.open_mut()
        {
            speech.head = head;
        }
        for n in 0..self.farewell_words.len() {
            if let Some(head) = self.head(&self.farewell_words[n].1) {
                self.farewell_words[n].1.head = head;
            }
        }
    }

    /// What the bubble shows: the question of the chosen bird, a message, then the questions in
    /// turn. The badge says at any time that somebody waits.
    pub(crate) fn said(&self) -> Option<Said<'_>> {
        let calls = || {
            let waits = |b: &&Bird| b.state == State::Waiting && !b.parting;
            let birds = self.birds.iter().filter(waits);
            birds.filter_map(|b| Some((b, b.asks.as_deref()?)))
        };
        let many = calls().count();
        let mine = self.selected.as_ref().filter(|_| self.held);
        let mine = mine.and_then(|id| calls().find(|(b, _)| b.id == *id));
        if let Some(s) = self.talk.open().filter(|_| mine.is_none()) {
            return Some(Said {
                id: s.id.as_deref(),
                speaker: &s.speaker,
                reader: s.reader.as_deref(),
                head: &s.head,
                call: s.call,
                text: &s.text,
                more: self.talk.waiting(),
            });
        }
        let (b, text) = mine.or_else(|| calls().nth(self.talk.turn(many)))?;
        Some(Said {
            id: None,
            speaker: &b.id,
            reader: None,
            head: &b.name,
            call: true,
            text,
            more: many - 1,
        })
    }

    /// The message in the bubble, if it is one.
    pub fn message_said(&self) -> Option<&str> {
        self.said()?.id
    }

    /// How many messages had no time to be said here.
    pub fn missed(&self) -> usize {
        self.talk.missed()
    }

    /// The letters whose birds are both there leave.
    fn post(&mut self) {
        let flying =
            |b: &&Bird| matches!(b.flight, Some(Flight::Carry { .. } | Flight::Hover { .. }));
        let mut room = LETTERS.saturating_sub(self.birds.iter().filter(flying).count());
        for letter in std::mem::take(&mut self.letters) {
            // A worker with no bird of its own sends its coordinator.
            let known = self.flyer(&letter.from).zip(self.flyer(&letter.to));
            let Some((a, b)) = known.filter(|(a, b)| a != b && letter.until > self.now) else {
                continue;
            };
            let (writer, reader) = (&self.birds[a], &self.birds[b]);
            if writer.home.is_none() || reader.home.is_none() || writer.parting || reader.parting {
                continue;
            }
            let busy = |b: &Bird| b.flight.is_some() || b.absent || b.teamed;
            if room == 0 || busy(writer) || busy(reader) {
                self.letters.push_back(letter);
                continue;
            }
            room -= 1;
            self.send(a, b);
        }
    }

    /// Where who speaks for this agent is, when nothing beats or hops.
    pub(crate) fn flyer_at(&self, b: &Bird) -> Option<P> {
        let b = &self.birds[self.flyer(&b.id)?];
        match b.flight {
            Some(Flight::Hover { at, .. }) => Some(at),
            Some(Flight::Carry { to, .. }) => Some(to),
            _ => b.home,
        }
    }

    /// Who speaks for this agent: itself, or its coordinator when it is folded.
    pub(crate) fn voice(&self, id: &str) -> Option<&str> {
        self.flyer(id).map(|i| &*self.birds[i].id)
    }

    /// Who waits for the person.
    pub(crate) fn waiting(&self) -> impl Iterator<Item = &str> {
        let waits = |b: &&Bird| b.state == State::Waiting && !b.parting;
        self.birds.iter().filter(waits).map(|b| &*b.id)
    }

    /// The bird that flies for this agent.
    fn flyer(&self, id: &str) -> Option<usize> {
        let i = self.find(id)?;
        let b = &self.birds[i];
        if !b.folded {
            return Some(i);
        }
        let chief = |o: &Bird| o.rank == Rank::Coordinator && o.group == b.group && !o.parting;
        self.birds.iter().position(chief)
    }

    fn send(&mut self, a: usize, b: usize) {
        let (writer, reader) = (&self.birds[a], &self.birds[b]);
        let (Some((ax, ay)), Some((bx, by))) = (writer.home, reader.home) else {
            return;
        };
        let s = if ax >= bx { 1. } else { -1. };
        let (ua, ub) = (writer.size.u().max(0.5), reader.size.u());
        let edge = 12. * ua;
        let x = (bx + s * (12. * ub + 11. * ua)).clamp(edge, f64::from(self.plan.w) - edge);
        let y = (by - 11. * ub).max(21. * ua);
        let n = trip((ax, ay), (x, y));
        let reader = reader.id.clone();
        self.birds[a].flight = Some(Flight::Carry {
            from: (ax, ay),
            to: (x, y),
            t: 0,
            n,
            reader,
        });
    }

    /// The question or the permission a bird waits with; it stays until it is answered.
    pub fn call(&mut self, id: &str, text: &str) {
        if let Some(i) = self.find(id)
            && self.birds[i].state == State::Waiting
        {
            self.birds[i].asks = Some(clean(text));
        }
    }

    /// The bird the keys go to from another one.
    ///
    /// Up goes to who leads, down to who is led, left and right along a bough.
    pub fn toward(&self, from: &str, way: Way) -> Option<String> {
        // Two rows are further apart than what a row waves.
        const ROW: f64 = 7.;
        let place = |b: &Bird| b.home.filter(|_| !b.parting);
        let Some((start, (x, y))) = self
            .birds
            .iter()
            .find(|b| b.id == from)
            .and_then(|b| Some((b, place(b)?)))
        else {
            let first = self.birds.iter().find(|b| place(b).is_some());
            return first.map(|b| b.id.clone());
        };
        let middle = f64::from(self.plan.w) / 2.;
        let trunkward = match way {
            Way::Left => x > middle,
            Way::Right => x < middle,
            Way::Up | Way::Down => false,
        };
        // The smallest pair goes first: what this way means, then how far.
        let far = |b: &Bird| {
            let (bx, by) = place(b)?;
            let (dx, dy) = (bx - x, by - y);
            let own = start.rank != Rank::Lead && b.group == start.group && b.rank != Rank::Lead;
            let leads = own && b.rank == Rank::Coordinator;
            let level = own && dy.abs() < ROW || start.rank == Rank::Lead && b.rank == Rank::Lead;
            let is_up = b.rank == Rank::Lead && start.rank != Rank::Lead;
            let is_down = start.rank == Rank::Lead && b.rank != Rank::Lead;
            let (rank, ahead, aside) = match way {
                Way::Up => {
                    let rank = match (start.rank, b.rank) {
                        (Rank::Worker, Rank::Worker) if own && dy < -ROW => 0,
                        (Rank::Worker, _) if leads => 1,
                        (Rank::Coordinator, Rank::Coordinator | Rank::Lead) => 0,
                        _ if own || is_down => return None,
                        _ => 2,
                    };
                    let up = if leads || is_up {
                        dy.abs().max(ROW)
                    } else {
                        -dy
                    };
                    (rank, up - ROW / 2., dx.abs() * 0.4)
                }
                Way::Down => {
                    let rank = match (start.rank, b.rank) {
                        (Rank::Coordinator, Rank::Worker) if own => 0,
                        (Rank::Worker, Rank::Worker) if own && dy > ROW => 0,
                        (Rank::Lead, Rank::Coordinator) => 0,
                        _ if own || is_up => return None,
                        _ => 1,
                    };
                    let below = own && start.rank == Rank::Coordinator || is_down;
                    let down = if below { dy.abs().max(ROW) } else { dy };
                    (rank, down - ROW / 2., dx.abs() * 0.4)
                }
                Way::Left | Way::Right => {
                    let ahead = if way == Way::Left { -dx } else { dx };
                    let rank = if level && b.rank == start.rank {
                        0
                    } else if trunkward && leads {
                        1
                    } else {
                        2
                    };
                    (rank, ahead, dy.abs() * 4.)
                }
            };
            (ahead > 0.).then_some((rank, ahead + aside))
        };
        self.birds
            .iter()
            .filter(|b| b.id != from)
            .filter_map(|b| Some((far(b)?, b)))
            .min_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
            .map(|(_, b)| b.id.clone())
    }

    /// A mission is over: its birds fly off in a V, and its last words are said. Those the next
    /// updates no longer list never come back; the others do. `mission` is its key, not its name.
    pub fn leave(&mut self, mission: &str, words: &str) {
        let own = |b: &&mut Bird| b.group == mission && !b.parting;
        let mut team: Vec<&mut Bird> = self.birds.iter_mut().filter(own).collect();
        team.sort_by_key(|b| b.rank != Rank::Coordinator);
        let Some(first) = team.first() else {
            return;
        };
        let (speaker, head) = (first.id.clone(), first.name.clone());
        let named = first.rank == Rank::Coordinator;
        let mut at = self.now;
        if self.moves {
            let flies = |b: &&&mut Bird| b.home.is_some() && !b.folded;
            let ids: Vec<String> = team.iter().filter(flies).map(|b| b.id.clone()).collect();
            // With nobody to fly off, the nest goes at once and there is no egg to wait for.
            if !ids.is_empty() {
                let left = |b: &&mut Bird| b.hatching.map_or(0, |t| t + OPENS - self.now);
                let left = team.iter().map(left).max().unwrap_or(0).max(0);
                at += left;
                for b in team.into_iter().filter(|b| b.home.is_some()) {
                    b.teamed = true;
                }
                let farewell = if left > 0 { HATCHING } else { FAREWELL };
                self.show.party(ids, farewell);
            }
        }
        if !clean(words).is_empty() {
            let speech = Speech {
                id: None,
                speaker,
                reader: None,
                // It may be gone when this is said.
                head,
                text: one_line(words),
                closes: named.then(|| mission.to_owned()),
                call: false,
            };
            self.farewell_words.push((at, speech));
            self.say_farewells(false);
        }
    }

    /// One tenth of a second.
    pub fn tick(&mut self) {
        self.now += 1;
        self.clock += i64::from(1_000 / TICKS);
        for _ in 0..self.show.pace() {
            self.play();
        }
        self.post();
        self.say_farewells(false);
        self.speak();
        self.fly();
        self.celebrate();
        self.papers.retain_mut(|p| {
            p.at.0 += p.speed.0;
            p.at.1 += p.speed.1;
            p.speed.1 += 0.28;
            p.age += 1;
            p.age < 16
        });
        self.strays.retain_mut(|s| {
            s.at.0 += f64::from(s.dir) * 2.2;
            s.at.1 -= 1.5 + f64::from(s.age) * 0.12;
            s.age += 1;
            s.age < 40 && s.at.1 > -4.
        });
    }

    /// One tick of the show: a step begins, its cues are given, it ends.
    fn play(&mut self) {
        if self.show.begins() {
            self.begin();
        }
        for cue in self.show.step() {
            self.cue(cue);
        }
        if self.show.is_over() {
            self.birds.retain(|b| !(b.parting && b.is_tucked()));
            // The tree of the last step, with who came or left meanwhile.
            if self.plan != self.last {
                self.settle();
                self.seat(false);
            }
            for b in &mut self.birds {
                b.absent = false;
            }
        }
    }

    /// The next step takes the tree to its own.
    fn begin(&mut self) {
        let Some(step) = self.show.tree().cloned() else {
            return;
        };
        let plan = Plan::new(step.layout(), &self.who);
        let again = matches!(step, Step::Again { .. });
        self.nested = step.layout().folded;
        let from = std::mem::replace(&mut self.plan, plan);
        self.show.turned(from);
        if again {
            // Who leaves in a V does it over the new tree, where their nests have no bough.
            self.birds
                .retain(|b| !b.parting || b.flight.is_some() || b.teamed);
            for i in 0..self.birds.len() {
                if self.birds[i].parting {
                    self.undo(i);
                }
            }
        }
        self.seat(again);
        match &step {
            Step::Close { groups, .. } => self.move_out(|b| groups.contains(&b.bough)),
            Step::Leave { ids, .. } => self.move_out(|b| ids.contains(&b.id)),
            Step::Open { groups, .. } => self.weave_later(groups),
            _ => {}
        }
    }

    /// The wood under these birds goes, and they stay: they fly to their new place, and land once it
    /// is there. Who has no place in a full tree is only counted.
    fn move_out(&mut self, goes: impl Fn(&Bird) -> bool) {
        for i in 0..self.birds.len() {
            let b = &self.birds[i];
            let stays = !b.parting && !b.teamed && b.in_sight() && b.flight.is_none();
            let seated = self.plan.seats.contains_key(&b.id);
            let Some(from) = b.home.filter(|_| stays && !seated && goes(b)) else {
                continue;
            };
            let Some(to) = self.last.seats.get(&b.id).map(|s| (s.x, s.y)) else {
                self.fly_off(i);
                continue;
            };
            self.undo(i);
            let b = &mut self.birds[i];
            // Its nest stays behind.
            (b.home, b.nest, b.woven, b.weaves) = (Some(to), None, 0, 0);
            let n = trip(from, to).max(MOVES);
            b.flight = Some(Flight::Home { from, t: 0, n });
        }
    }

    /// A folded team with nobody to stand beside its nest: it is woven once its bough is there.
    fn weave_later(&mut self, groups: &[String]) {
        for i in 0..self.birds.len() {
            let b = &self.birds[i];
            if groups.contains(&b.group) && self.keeps_the_nest(b) {
                let b = &mut self.birds[i];
                (b.woven, b.weaves) = (-GROWS, 1);
            }
        }
    }

    fn cue(&mut self, cue: Cue) {
        match cue {
            Cue::Arrive(id) => {
                let wide = f64::from(self.plan.w);
                // One that comes back before it left never went out of sight.
                let Some(i) = self.find(&id).filter(|i| self.birds[*i].absent) else {
                    return;
                };
                let b = &mut self.birds[i];
                b.absent = false;
                let Some((_, y)) = b.home else { return };
                let u = b.size.u();
                let x = if b.side > 0 { wide + 16. * u } else { -16. * u };
                let from = (x, (y - 22. * u).max(18. * u));
                b.flight = Some(Flight::Home { from, t: 0, n: 13 });
                (b.woven, b.weaves) = (0, 0);
            }
            Cue::Leave(id) => {
                // It may have come back since, or be on its way out already.
                let leaves = |b: &Bird| b.parting && !matches!(b.flight, Some(Flight::Away { .. }));
                let Some(i) = self.find(&id).filter(|i| leaves(&self.birds[*i])) else {
                    return;
                };
                self.fly_off(i);
            }
            Cue::Undo(groups) => {
                for i in 0..self.birds.len() {
                    if groups.contains(&self.birds[i].bough) {
                        self.undo(i);
                    }
                }
            }
            Cue::Cheer(ids) => {
                for (n, id) in ids.iter().enumerate() {
                    // An egg still to open has its own, once it does.
                    let opened = |b: &Bird| b.hatching.is_none_or(|t| self.now - t >= OPENS);
                    if let Some(i) = self.find(id)
                        && self.birds[i].state == State::Published
                        && opened(&self.birds[i])
                    {
                        self.birds[i].cheers = self.now + 40;
                        self.confetti(i, n as i32 * 9);
                    }
                }
            }
            Cue::Vee(teams) => {
                self.farewells += 1;
                let party = self.farewells;
                let way = self.in_the_way();
                for (team, ids) in teams.iter().enumerate() {
                    self.talk.take_off(ids);
                    for (rank, id) in ids.iter().enumerate() {
                        let Some(i) = self.find(id) else { continue };
                        let b = &mut self.birds[i];
                        let t = -(rank.div_ceil(2) as i32) * 2 - team as i32 * 6;
                        // A name waits for its place.
                        let t = if way.contains(id) { t.max(-SOON) } else { t };
                        b.flight = b.home.map(|from| Flight::Formation {
                            from,
                            t,
                            party,
                            team,
                            rank,
                        });
                        b.teamed = b.flight.is_some();
                    }
                }
                // What was folded in the nest of a coordinator that leaves goes with it.
                let groups = self.groups_of(&teams);
                for b in self.birds.iter_mut().filter(|b| b.folded) {
                    b.teamed &= !groups.contains(&b.group);
                }
                let free = |aside: &f64| {
                    let near = |p: &Party| p.t < GOES + 20 && (p.aside - aside).abs() < 0.1;
                    !self.parties.iter().any(near)
                };
                let aside = [0., 0.24, -0.24].into_iter().find(free).unwrap_or(0.);
                self.parties.push(Party {
                    id: party,
                    t: 0,
                    teams: teams.len(),
                    aside,
                });
            }
        }
    }

    /// It leaves the tree by the side it is on.
    fn fly_off(&mut self, i: usize) {
        self.undo(i);
        let wide = f64::from(self.plan.w);
        let b = &mut self.birds[i];
        let Some(from) = b.home else { return };
        let u = b.size.u();
        let x = if b.side > 0 { wide + 20. * u } else { -20. * u };
        let to = (x, (from.1 - 30. * u).max(16. * u));
        b.flight = Some(Flight::Away {
            from,
            to,
            t: 0,
            n: 18,
        });
    }

    /// The boughs these teams leave.
    fn groups_of(&self, teams: &[Vec<String>]) -> HashSet<String> {
        let mine = |b: &&Bird| teams.iter().flatten().any(|id| *id == b.id);
        let groups = self.birds.iter().filter(mine).map(|b| b.group.clone());
        groups.collect()
    }

    /// A nest comes undone: a few straws fall.
    fn undo(&mut self, i: usize) {
        let b = &mut self.birds[i];
        if b.woven < 0 {
            // It was not begun.
            (b.woven, b.weaves) = (0, 0);
        }
        let Some(den) = b.nest.filter(|_| b.weaves >= 0 && b.woven > 0) else {
            return;
        };
        b.weaves = -1;
        for q in 0..6 {
            let (a, c, e) = (b.phase + q, b.phase * 3 + q, b.phase * 7 + q);
            self.papers.push(Paper {
                at: (
                    den.at.0 + (hash(a) - 0.5) * 12. * b.size.u(),
                    den.at.1 - 3. * b.size.u(),
                ),
                speed: ((hash(c) - 0.5) * 0.9, -0.6 - hash(e) * 1.1),
                ink: STRAW[2 + q as usize % 3],
                age: q % 3,
            });
        }
    }

    fn confetti(&mut self, i: usize, seed: i32) {
        let b = &self.birds[i];
        let Some(den) = b.nest else { return };
        let inks = [hue::YELLOW, hue::PINK, hue::TEAL, hue::PEACH, b.coat];
        for q in 0..9 {
            let seed = seed + i as i32 * 9 + q;
            self.papers.push(Paper {
                at: (den.at.0, den.at.1 - 7. * b.size.u()),
                speed: ((hash(seed) - 0.5) * 2.8, -1.1 - hash(seed + 71) * 1.7),
                ink: inks[q as usize % inks.len()],
                age: 0,
            });
        }
    }

    /// Birds in the air go on, and nests are woven.
    fn fly(&mut self) {
        let now = self.now;
        let mut arrived = Vec::new();
        let mut gone = Vec::new();
        let (plan, last) = (&self.plan.seats, &self.last.seats);
        for (i, b) in self.birds.iter_mut().enumerate() {
            // Its bough is still to grow, however much is shown before: it lands once it is there.
            let early = !b.parting && !plan.contains_key(&b.id) && last.contains_key(&b.id);
            b.woven = (b.woven + b.weaves)
                .clamp(-GROWS, WOVEN)
                .max(b.woven.min(0));
            if b.woven == WOVEN || b.woven == 0 && b.weaves > 0 {
                b.weaves = b.weaves.min(i32::from(b.woven == 0));
            }
            match &mut b.flight {
                Some(Flight::Carry { t, n, .. }) => {
                    *t += 1;
                    if t >= n {
                        arrived.push(i);
                    }
                }
                Some(Flight::Hover { at, until }) if *until <= now => {
                    let from = *at;
                    b.flight = b.home.map(|to| Flight::Home {
                        from,
                        t: 0,
                        n: trip(from, to),
                    });
                }
                Some(Flight::Home { t, n, .. }) if early && *t >= *n - GROWS => {}
                Some(Flight::Home { t, n, .. }) => {
                    *t += 1;
                    if t >= n {
                        b.flight = None;
                        if !b.parting && !plan.contains_key(&b.id) {
                            // Its place went while it flew.
                            b.home = None;
                        } else if b.woven == 0 {
                            b.weaves = 1;
                            b.cheers = now + 12;
                        }
                    }
                }
                Some(Flight::Away { to, t, n, .. }) => {
                    *t += 1;
                    if t < n {
                        continue;
                    }
                    if b.parting {
                        gone.push(b.id.clone());
                        continue;
                    }
                    // It found a place meanwhile, or is still listed with none.
                    b.home = plan
                        .get(&b.id)
                        .or(last.get(&b.id))
                        .map(|seat| (seat.x, seat.y));
                    let from = *to;
                    b.flight = b.home.map(|to| Flight::Home {
                        from,
                        t: 0,
                        n: trip(from, to),
                    });
                }
                Some(Flight::Formation { t, .. }) => *t += 1,
                Some(Flight::Hover { .. }) | None => {}
            }
        }
        for i in arrived {
            self.deliver(i);
        }
        self.birds.retain(|b| !(b.parting && gone.contains(&b.id)));
    }

    fn deliver(&mut self, i: usize) {
        let Some(Flight::Carry { to, reader, .. }) = self.birds[i].flight.take() else {
            return;
        };
        let until = self.now + 50;
        self.birds[i].flight = Some(Flight::Hover { at: to, until });
        if let Some(r) = self.find(&reader).map(|r| &mut self.birds[r]) {
            let toward = if r.home.is_some_and(|(x, _)| x <= to.0) {
                1
            } else {
                -1
            };
            r.turned = Some((until, toward));
            r.cheers = until - 10;
            self.birds[i].turned = Some((until, -toward));
        } else {
            let toward = if to.0 < f64::from(self.plan.w) / 2. {
                1
            } else {
                -1
            };
            self.birds[i].turned = Some((until, toward));
        }
    }

    /// The eggs that open and the V that goes.
    fn celebrate(&mut self) {
        let now = self.now;
        for i in 0..self.birds.len() {
            if self.birds[i]
                .hatching
                .is_some_and(|since| now - since == OPENS)
            {
                self.confetti(i, 0);
                self.birds[i].cheers = now + 40;
            }
        }
        for party in &mut self.parties {
            party.t += 1;
        }
        let over = |p: &Party| p.t >= GONE + 6 * p.teams as i32;
        let gone: Vec<u32> = self
            .parties
            .iter()
            .filter(|p| over(p))
            .map(|p| p.id)
            .collect();
        if gone.is_empty() {
            return;
        }
        self.parties.retain(|p| !gone.contains(&p.id));
        // Those of another V are still in it, or wait for it.
        let formed = |b: &Bird| matches!(&b.flight, Some(Flight::Formation { party, .. }) if gone.contains(party));
        self.birds.retain(|b| !(b.parting && formed(b)));
        for b in self.birds.iter_mut().filter(|b| formed(b)) {
            b.teamed = false;
            let placed = |plan: &Plan| plan.seats.contains_key(&b.id);
            if !placed(&self.plan) && !placed(&self.last) {
                // Still listed, and no room for it: it does not come back.
                (b.home, b.flight) = (None, None);
                continue;
            }
            if let (Some(Flight::Formation { rank, .. }), Some(home)) = (&b.flight, b.home) {
                let rank = *rank as i32;
                let from = (-20. - f64::from(rank) * 5., home.1 - 14.);
                b.flight = Some(Flight::Home {
                    from,
                    t: -rank,
                    n: 24,
                });
            }
        }
    }

    /// A folded team with no coordinator: the first of it keeps their nest.
    fn keeps_the_nest(&self, b: &Bird) -> bool {
        let own = |o: &&Bird| o.group == b.group && !o.parting;
        let first = self.birds.iter().find(own);
        b.folded && first.is_some_and(|o| o.folded && o.id == b.id)
    }

    /// The nests nobody stands beside.
    pub(crate) fn lone_nests(&self) -> impl Iterator<Item = (&Bird, Brood)> {
        let folded = self.birds.iter().filter(|b| b.folded && !b.parting);
        folded.filter_map(|b| Some((b, self.brood(b)?)))
    }

    /// The nest of a bird and what it holds: its egg or its shell first, then what it launched, or
    /// its workers when they have no room of their own. `None`: no nest to see.
    pub(crate) fn brood(&self, b: &Bird) -> Option<Brood> {
        let holds = b.rank == Rank::Coordinator || self.keeps_the_nest(b);
        let den = b
            .nest
            .filter(|_| b.woven > 0 && !b.absent && (!b.folded || holds))?;
        let calls = |z: usize| (self.now + b.off(z)) % 16 < 7;
        let egg = |b: &Bird| match b.state {
            State::Finished => Some(Held::Egg {
                coat: b.coat,
                cracked: false,
            }),
            State::Published => {
                let age = b.hatching.map_or(OPENS, |since| self.now - since);
                Some(if age >= OPENS {
                    Held::Shell { coat: b.coat }
                } else {
                    Held::Egg {
                        coat: b.coat,
                        cracked: age >= CRACKS,
                    }
                })
            }
            _ => None,
        };
        let mut held: Vec<Held> = egg(b).filter(|_| !b.folded).into_iter().collect();
        let mine = |w: &&Bird| w.folded && w.group == b.group && (!w.parting || b.parting);
        let team = self.birds.iter().filter(mine);
        let team: Vec<&Bird> = team.filter(|_| holds).collect();
        let mut waits = Vec::new();
        for w in &team {
            let z = held.len();
            let blink = |n: i32| self.now % (2 * n) < n;
            if !w.is_tucked() {
                continue;
            }
            if w.state == State::Waiting {
                waits.push(z);
            }
            held.push(egg(w).unwrap_or(Held::Little {
                coat: if w.state == State::Waiting && blink(3) {
                    hue::RED
                } else {
                    w.coat
                },
                cap: w.cap,
                mood: match w.state {
                    State::Working if calls(z) => Mood::Calls,
                    State::Waiting if blink(2) => Mood::Calls,
                    State::Resting => Mood::Sleeps,
                    State::Blocked => Mood::Failed,
                    _ => Mood::Waits,
                },
            }));
        }
        // What a folded worker launched has no room to show; its frame says it.
        let launched = b.by_urgency().into_iter().filter(|_| !b.folded);
        for l in launched {
            let z = held.len();
            held.push(Held::Little {
                coat: b.coat,
                cap: b.cap,
                mood: match l.fate {
                    Fate::Running if calls(z) => Mood::Calls,
                    Fate::Running => Mood::Waits,
                    Fate::Ended => Mood::Sleeps,
                    Fate::Failed => Mood::Failed,
                },
            });
        }
        // A coordinator makes no commit: its nest is there for what it holds.
        let twigs = match (holds, team.len()) {
            (true, 0) => 0,
            (true, _) => 14,
            _ => b.twigs.min(FULL),
        };
        if held.is_empty() && twigs == 0 {
            return None;
        }
        let tiny = b.size.0 < 50;
        let n = brood::shown(den.size, tiny, &held);
        // Who waits is never only a number: it takes the place of the last one seen that does not,
        // and every other keeps its own.
        let mut places = (0..n).rev().filter(|z| !waits.contains(z));
        for hidden in waits.iter().filter(|z| **z >= n) {
            let Some(place) = places.next() else { break };
            held.swap(place, *hidden);
        }
        let more = held.len() - n;
        held.truncate(n);
        Some(Brood {
            nest: brood::Nest {
                at: den.at,
                size: den.size,
                tiny,
                twigs,
                seed: b.phase + 3,
                dir: b.side,
                sat_in: den.inside,
                grown: f64::from(b.woven) / f64::from(WOVEN),
            },
            held,
            more,
        })
    }

    /// What the chosen bird does, line by line: what it launched, and for how long; its workers
    /// for a coordinator.
    pub(crate) fn facts(&self, b: &Bird, most: usize) -> Vec<Fact> {
        let mut out = Vec::new();
        let fact = |mark, ink, what: &str, note: String| Fact {
            mark,
            ink,
            what: what.to_owned(),
            note,
        };
        let mut waits = 0;
        if b.rank == Rank::Coordinator {
            let mine = |w: &&Bird| w.rank == Rank::Worker && w.group == b.group && !w.parting;
            let mut team: Vec<&Bird> = self.birds.iter().filter(mine).collect();
            // Who waits for the person comes first, the others keep their order.
            team.sort_by_key(|w| w.state != State::Waiting);
            waits = team.partition_point(|w| w.state == State::Waiting);
            out.extend(team.into_iter().map(|w| {
                let mark = match w.state {
                    State::Working => '●',
                    State::Finished => '○',
                    State::Resting => '–',
                    State::Blocked => '✗',
                    State::Waiting => '?',
                    State::Published => '✓',
                    State::Awake => '·',
                };
                fact(mark, w.state.lamp(), &w.name, w.words().to_owned())
            }));
        }
        out.extend(b.by_urgency().into_iter().map(|l| match l.fate {
            Fate::Running => {
                let since = l.since.filter(|_| self.clock > 0);
                let long = since.map_or_else(String::new, |s| lasted(self.clock - s));
                fact('●', hue::GREEN, &clean(&l.name), long)
            }
            Fate::Ended => fact('–', hue::FAINT, &clean(&l.name), "ended".to_owned()),
            Fate::Failed => fact('✗', hue::RED, &clean(&l.name), "failed".to_owned()),
        }));
        if out.len() > most {
            let more = out.len() - most + 1;
            out.truncate(most - 1);
            let (ink, words) = match waits.saturating_sub(most - 1) {
                0 => (hue::FAINT, format!("{more} more")),
                1 => (hue::RED, format!("{more} more, 1 waits")),
                n => (hue::RED, format!("{more} more, {n} wait")),
            };
            out.push(fact('+', ink, &words, String::new()));
        }
        if b.rank == Rank::Worker && b.twigs > 0 {
            let s = if b.twigs == 1 { "" } else { "s" };
            let commits = format!("{} commit{s}", b.twigs);
            out.push(fact('≡', STRAW[4], &commits, String::new()));
        }
        match b.state {
            State::Finished => out.push(fact('○', hue::YELLOW, "finished work", String::new())),
            State::Published => out.push(fact('✓', hue::TEAL, "work merged", String::new())),
            _ => {}
        }
        out
    }

    /// The bird the person chose, when what it does is worth a frame.
    pub(crate) fn chosen(&self) -> Option<&Bird> {
        let id = self.selected.as_ref().filter(|_| self.held)?;
        self.birds.iter().find(|b| b.id == *id && !b.parting)
    }

    /// How many rows the picture has, without the bottom line.
    pub(crate) fn rows(&self) -> i32 {
        self.plan.h / 2
    }

    /// Where a bird is and how it stands. `None`: it is out of the picture.
    pub(crate) fn posture(&self, b: &Bird, plumage: Plumage) -> Option<Posture> {
        let home = b.home.filter(|_| b.in_sight())?;
        let look = self.look(b, plumage);
        let Some(flight) = &b.flight else {
            return Some(Posture {
                at: self.perched(b, home),
                look,
                letter: false,
            });
        };
        let mut look = Look {
            size: look.size.max(Size(50)),
            coat: b.coat,
            pose: [
                Pose::Up,
                Pose::Up,
                Pose::Mid,
                Pose::Down,
                Pose::Down,
                Pose::Mid,
            ][(self.now + b.phase).rem_euclid(6) as usize],
            eye: Eye::Open,
            lamp: LAMP_FLYING,
            beat: (self.now >> 1) % 2,
            air: true,
            twig: false,
            ruffled: false,
            ..look
        };
        let mut letter = false;
        let heads = |from: P, to: P| if to.0 >= from.0 { 1 } else { -1 };
        let at = match *flight {
            Flight::Carry { from, to, t, n, .. } => {
                letter = true;
                look.dir = heads(from, to);
                arc(from, to, t, n)
            }
            Flight::Hover { at, .. } => {
                look.eye = Eye::Happy;
                look.dir = b.turned.map_or(look.dir, |(_, d)| d);
                (at.0, at.1 + round((f64::from(self.now) * 0.5).sin()))
            }
            Flight::Home { from, t, n } => {
                look.dir = heads(from, home);
                arc(from, home, t, n)
            }
            Flight::Away { from, to, t, n } => {
                look.dir = heads(from, to);
                arc(from, to, t, n)
            }
            Flight::Formation {
                from,
                t,
                party,
                team,
                rank,
            } => {
                // The V left with its party: who has not come back is gone.
                let party = self.parties.iter().find(|p| p.id == party)?;
                if t < 0 {
                    return Some(Posture {
                        at: self.perched(b, from),
                        look: self.look(b, plumage),
                        letter,
                    });
                }
                look.eye = Eye::Happy;
                look.dir = 1;
                let to = self.in_the_v(party, team, rank, b.size.u());
                let k = ease(f64::from(t) / 24.);
                (
                    lerp(from.0, to.0, k),
                    lerp(from.1, to.1, k) - (k * std::f64::consts::PI).sin() * 6.,
                )
            }
        };
        if at.0 > f64::from(self.plan.w) + 30. {
            return None;
        }
        Some(Posture {
            at: (at.0, at.1.max(15. * look.size.u())),
            look,
            letter,
        })
    }

    /// The place of the `rank`th bird of a V, on the right of the trunk. It holds a moment, then
    /// goes faster and faster.
    fn in_the_v(&self, party: &Party, team: usize, rank: usize, u: f64) -> P {
        let (t, teams) = (party.t, party.teams);
        let (w, h) = (f64::from(self.plan.w), f64::from(self.plan.h));
        let gone = f64::from(t - team as i32 * 6 - GOES).max(0.);
        let x = w * 0.8 + gone.powf(1.55) * w / 300.;
        let middle = (teams as f64 - 1.) / 2.;
        let y = h * (0.42 + party.aside + (team as f64 - middle) * 0.24) - gone * 0.1;
        let row = rank.div_ceil(2) as f64;
        let side = if rank % 2 == 1 { -1. } else { 1. };
        (x - row * 24. * u, y + side * row * 11. * u)
    }

    /// The feet of a perched bird: in its nest it stands higher, with the hops of its state.
    fn perched(&self, b: &Bird, home: P) -> P {
        let y = home.1 + f64::from(self.hop(b));
        let den = b.nest.filter(|den| den.inside && self.brood(b).is_some());
        // The smallest drawings are made character by character: on whole rows only.
        match den {
            Some(den) if den.size.0 < 50 => (home.0, ((y - den.lift()) / 2.).round() * 2.),
            Some(den) => (home.0, y - den.lift()),
            None => (home.0, y),
        }
    }

    fn hop(&self, b: &Bird) -> i32 {
        let beat = (self.now + b.phase).rem_euclid(40);
        if b.cheers > self.now && b.state != State::Waiting {
            return if self.now % 6 < 2 { -1 } else { 0 };
        }
        if b.state == State::Finished && (beat == 3 || beat == 4) {
            -2
        } else {
            0
        }
    }

    /// How a perched bird shows its state: the posture first, then the light, then the colour.
    pub(crate) fn look(&self, b: &Bird, plumage: Plumage) -> Look {
        let now = self.now;
        let beat = (now + b.phase).rem_euclid(40);
        let blink = (now + b.phase * 3).rem_euclid(47) < 2;
        let swallow = plumage == Plumage::Swallow;
        let mut o = Look {
            size: b.size,
            coat: b.coat,
            pose: Pose::Sit,
            eye: if blink { Eye::Closed } else { Eye::Open },
            lamp: b.state.lamp(),
            rank: b.rank,
            scarf: b.scarf,
            cap: b.cap,
            dir: b
                .turned
                .filter(|(until, _)| *until > now)
                .map_or(b.side, |(_, d)| d),
            beat: 0,
            air: false,
            twig: false,
            ruffled: false,
        };
        match b.state {
            State::Awake => {}
            State::Working => {
                o.beat = (now >> 1) % 4;
                o.twig = beat < 18;
                let inside = b.nest.is_some_and(|den| den.inside);
                let down = !inside && ((14..18).contains(&beat) || (22..25).contains(&beat));
                o.pose = if down {
                    Pose::Peck
                } else {
                    // Upright between two twigs, whatever its feathers: the first little one of
                    // the nest beside it stays in sight.
                    Pose::Sit
                };
            }
            // Somebody speaks to it: it is awake for that long.
            State::Resting if b.cheers > now => {}
            State::Resting => {
                o.pose = Pose::Sleep;
                o.eye = Eye::Closed;
                if swallow {
                    o.coat = mix(b.coat, 0x565a92, 0.42);
                }
            }
            State::Waiting => {
                o.pose = if (now >> 1) % 2 == 1 {
                    Pose::Up
                } else {
                    Pose::Down
                };
                o.eye = Eye::Wide;
                o.coat = hue::RED;
            }
            State::Finished | State::Published => {
                if beat < 26 {
                    o.eye = Eye::Happy;
                }
                if swallow {
                    o.pose = Pose::Proud;
                }
            }
            State::Blocked => {
                o.ruffled = true;
                o.beat = (now >> 2) % 3;
                o.eye = Eye::Cross;
                if swallow {
                    o.pose = Pose::Low;
                    o.coat = mix(b.coat, 0x7f8198, 0.5);
                }
            }
        }
        if b.rank == Rank::Coordinator && o.beat == 0 {
            o.beat = i32::from((now + b.phase).rem_euclid(30) < 4);
        }
        if b.cheers > now && b.state != State::Waiting {
            o.eye = Eye::Happy;
        }
        o
    }
}

impl Den {
    /// How much higher than the wood the bird in it stands.
    fn lift(&self) -> f64 {
        f64::from(brood::room(self.size).h) / 2.
    }
}

impl Bird {
    fn new(m: &Member, rank: Rank, dress: Dress, launched: &[Little]) -> Self {
        let seed =
            m.id.bytes()
                .fold(7i32, |n, c| n.wrapping_mul(31).wrapping_add(i32::from(c)));
        Self {
            id: m.id.clone(),
            name: clean(&m.name),
            short: clean(&m.name),
            rank,
            state: m.state,
            guess: m.words.clone(),
            coat: dress.coat,
            scarf: dress.scarf,
            cap: dress.cap,
            mission: None,
            group: String::new(),
            twigs: i32::try_from(m.commits).unwrap_or(i32::MAX),
            launched: launched.to_vec(),
            size: Size(100),
            home: None,
            side: 1,
            nest: None,
            folded: false,
            phase: (hash(seed) * 40.) as i32,
            flight: None,
            woven: WOVEN,
            weaves: 0,
            absent: true,
            bough: String::new(),
            parting: false,
            teamed: false,
            asks: None,
            turned: None,
            cheers: 0,
            // Merged before this screen looked: it hatched long ago.
            hatching: (m.state == State::Published).then_some(LONG_AGO),
        }
    }

    /// What it does, in words.
    fn words(&self) -> &str {
        self.guess.as_deref().unwrap_or(self.state.words())
    }

    /// Whether it is on its perch, or in the air: not in a nest, not on its way.
    pub(crate) fn in_sight(&self) -> bool {
        self.home.is_some() && !self.absent && !self.is_tucked()
    }

    /// Whether it is still on its perch.
    fn sits(&self) -> bool {
        self.in_sight()
            && match self.flight {
                None => true,
                Some(Flight::Formation { t, .. }) => t < 0,
                _ => false,
            }
    }

    /// In the nest of its team: it flew there first when it was in sight.
    fn is_tucked(&self) -> bool {
        self.folded && self.flight.is_none()
    }

    /// The rhythm of the `z`th thing in its nest.
    pub(crate) fn off(&self, z: usize) -> i32 {
        (hash(self.phase * 5 + z as i32 * 7) * 40.) as i32
    }

    fn is_settled(&self) -> bool {
        self.flight.is_none()
            && !self.absent
            && !self.parting
            && self.woven == WOVEN
            && self.cheers == 0
            && self.turned.is_none()
            && self.hatching.is_none_or(|since| since == LONG_AGO)
    }

    /// What it launched: what failed, then what runs, then what ended.
    fn by_urgency(&self) -> Vec<&Little> {
        let mut all: Vec<&Little> = self.launched.iter().collect();
        all.sort_by_key(|l| match l.fate {
            Fate::Failed => 0,
            Fate::Running => 1,
            Fate::Ended => 2,
        });
        all
    }

    /// Take a perch.
    fn sit(&mut self, seat: &Seat) {
        self.bough.clone_from(&self.group);
        self.size = drawn(seat.size);
        self.home = Some((seat.x, seat.y));
        self.side = seat.dir;
        self.folded = seat.folded;
        self.nest = seat.nest.map(|n| Den {
            at: (n.x, n.y),
            size: drawn(n.size),
            inside: n.inside && seat.role == Role::Worker,
        });
    }

    /// Take from the same bird, a moment before, what it was doing.
    fn keep(&mut self, old: Self, now: i32) {
        (self.size, self.home, self.side) = (old.size, old.home, old.side);
        (self.nest, self.folded) = (old.nest, old.folded);
        self.bough = old.bough;
        (self.woven, self.weaves) = (old.woven, old.weaves);
        (self.absent, self.teamed) = (old.absent, old.teamed);
        self.flight = old.flight;
        if old.parting {
            self.teamed &= !self.folded;
            // It is back before it was gone.
            self.weaves = 1;
            if let Some(Flight::Away { from, to, t, n }) = self.flight {
                let from = arc(from, to, t, n);
                self.flight = Some(Flight::Home { from, t: 0, n: 13 });
            }
        }
        self.turned = old.turned;
        self.cheers = old.cheers;
        if self.state == State::Published {
            // Its commits are in the base now: it still made this nest.
            self.twigs = self.twigs.max(old.twigs);
            self.hatching = if old.state == State::Published {
                old.hatching
            } else {
                Some(now)
            };
        }
        // A question goes away with its answer.
        let answered = old.state == State::Waiting && self.state != State::Waiting;
        self.asks = old.asks.filter(|_| !answered);
        if answered {
            self.cheers = now + 30;
        }
    }
}

/// The tree for this window: the one there was, brought to who is there now, when it was drawn for
/// the same window; else a new one that keeps the sides and the cuts.
fn grown(cols: u16, rows: u16, who: &Who, before: Option<&Layout>) -> Option<Layout> {
    if cols < LEAST.0 || rows < LEAST.1 {
        return None;
    }
    let rows = rows - 1;
    if let Some(old) = before.filter(|b| b.w == i32::from(cols) && b.h == i32::from(rows) * 2) {
        let steps = old.follow(who);
        return Some(steps.last().map_or(old, Step::layout).clone());
    }
    Layout::grow(cols, rows, who, before)
}

/// `42 s`, `7 min`, `2 h 05`.
fn lasted(ms: i64) -> String {
    let s = ms.max(0) / 1_000;
    match s {
        0..60 => format!("{s} s"),
        60..3_600 => format!("{} min", s / 60),
        _ => format!("{} h {:02}", s / 3_600, s / 60 % 60),
    }
}

/// What each mission can be called, the whole name first, then shorter and shorter, never cut
/// inside a word and never as another one could be: `volee-0-24-2` is `volee`, or `volee-24` beside
/// `volee-0-25-2`.
pub(super) fn signs(missions: &[Mission]) -> Vec<Vec<String>> {
    let names: Vec<String> = missions.iter().map(|m| clean(&m.name)).collect();
    let version = |c: char| c.is_ascii_digit() || matches!(c, '-' | '.');
    let split = |name: &str| {
        let stem = name.trim_end_matches(version);
        let numbers = name[stem.len()..].split(['-', '.']);
        let numbers = numbers.filter(|n| !n.is_empty()).map(str::to_owned);
        (stem.to_owned(), numbers.collect::<Vec<_>>())
    };
    let signs = names.iter().enumerate().map(|(n, name)| {
        let (stem, numbers) = split(name);
        let others = || names.iter().enumerate().filter(move |(o, _)| *o != n);
        let mut out = vec![name.clone()];
        let family: Vec<_> = others()
            .map(|(_, other)| split(other))
            .filter(|(other, _)| *other == stem)
            .map(|(_, numbers)| numbers)
            .collect();
        if stem.is_empty() || family.iter().any(|f| f.len() != numbers.len()) {
            return out;
        }
        let differs = |(i, own): &(usize, &String)| family.iter().any(|f| f[*i] != **own);
        let own = numbers.iter().enumerate().filter(differs);
        let short: Vec<&str> = std::iter::once(&*stem)
            .chain(own.map(|(_, number)| &**number))
            .collect();
        let short = short.join("-");
        out.push(short.clone());
        // Then its first words, while they are those of no other mission.
        let mut left = &*short;
        while let Some((start, _)) = left.rsplit_once('-') {
            left = start;
            if left.width() < 3 || others().any(|(_, other)| other.starts_with(left)) {
                break;
            }
            out.push(left.to_owned());
        }
        out
    });
    signs.collect()
}

/// `garde-0-24-2` in the mission `volee-0-24-2` is `garde`, as `refunds-api` in `refunds` is
/// `api`: when all of a mission still differ.
fn shorten(birds: &mut [Bird], missions: &[Mission]) {
    let parts = |name: &str| name.split('-').map(str::to_owned).collect::<Vec<_>>();
    for (n, mission) in missions.iter().enumerate() {
        let of = parts(&clean(&mission.name));
        let short = |name: &str| {
            let all = parts(name);
            let same = |(a, b): &(&String, &String)| a == b;
            let tail = all
                .iter()
                .rev()
                .zip(of.iter().rev())
                .take_while(same)
                .count();
            let head = all.iter().zip(&of).take_while(same).count();
            // Something is left, or the name stays whole.
            if head + tail < all.len() {
                all[head..all.len() - tail].join("-")
            } else {
                name.to_owned()
            }
        };
        let mine = |b: &&mut Bird| b.mission == Some(n) && b.rank == Rank::Worker;
        let mut names: Vec<String> = Vec::new();
        for b in birds.iter_mut().filter(mine) {
            b.short = short(&b.name);
            names.push(b.short.clone());
        }
        let many = names.len();
        names.sort_unstable();
        names.dedup();
        if names.len() < many {
            for b in birds.iter_mut().filter(mine) {
                b.short.clone_from(&b.name);
            }
        }
    }
}

/// `text` on one line, with nothing a terminal would obey: it was written by an agent.
fn clean(text: &str) -> String {
    let plain = |c: char| if c.is_control() { ' ' } else { c };
    let text: String = text.chars().take(super::talk::KEPT).map(plain).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How long a flight lasts.
fn trip(a: P, b: P) -> i32 {
    round(8. + (a.0 - b.0).hypot(a.1 - b.1) * 0.22) as i32
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    if t < 0.5 {
        2. * t * t
    } else {
        1. - (2. - 2. * t).powi(2) / 2.
    }
}

/// A point of a flight: it rises, then comes down.
fn arc(from: P, to: P, t: i32, n: i32) -> P {
    let k = ease(f64::from(t) / f64::from(n.max(1)));
    let high = ((to.0 - from.0).abs() * 0.22 + 3.).min(14.);
    (
        lerp(from.0, to.0, k),
        lerp(from.1, to.1, k) - (k * std::f64::consts::PI).sin() * high,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::birds::demo::{STORY, crowd, missions, shapes, small_flock, story};
    use crate::birds::flock::Worker;
    use crate::birds::frames::Bubble;
    use crate::birds::names::labels;

    fn scene() -> Scene {
        Scene::new(190, 50, small_flock()).expect("a tree")
    }

    fn bird<'a>(s: &'a Scene, id: &str) -> &'a Bird {
        s.birds.iter().find(|b| b.id == id).expect("a bird")
    }

    fn run(s: &mut Scene, ticks: i32) {
        for _ in 0..ticks {
            s.tick();
        }
    }

    #[test]
    fn a_mission_is_called_shorter_and_never_as_another() {
        let of = |names: &[&str]| {
            let named = |name: &&str| Mission {
                name: (*name).to_owned(),
                ..small_flock().missions[0].clone()
            };
            signs(&names.iter().map(named).collect::<Vec<_>>())
        };
        assert_eq!(of(&["volee-0-24-2"]), [["volee-0-24-2", "volee"]]);
        let two = of(&["volee-0-24-2", "volee-0-25-2"]);
        assert_eq!(two[1], ["volee-0-25-2", "volee-25"]);
        // The whole name comes before its first words, which are never those of another mission.
        assert_eq!(of(&["sign-in"]), [["sign-in", "sign-in", "sign"]]);
        assert_eq!(of(&["sign-in", "sign-up"])[0], ["sign-in", "sign-in"]);
        assert_eq!(of(&["v2", "v2.1"])[0], ["v2"]);
        assert_eq!(of(&["2026-12"]), [["2026-12"]]);
    }

    #[test]
    fn a_message_is_carried_read_and_the_bird_comes_home() {
        let mut s = scene();
        let id = "basket/basket-api";
        s.message(id, "coord-basket", "Ready.");
        s.tick();
        let p = s.posture(bird(&s, id), Plumage::Swallow).expect("in sight");
        assert!(p.letter && p.look.air);
        let said = s.said().expect("said");
        assert_eq!((said.head, said.text), ("basket-api → basket", "Ready."));
        // Long enough to be read, wherever the bird is.
        run(&mut s, 58);
        assert!(s.said().is_some());
        run(&mut s, 100);
        assert!(bird(&s, id).flight.is_none() && s.said().is_none());
    }

    #[test]
    fn nobody_moves_when_nothing_happens() {
        let mut flock = small_flock();
        for m in &mut flock.missions {
            for w in &mut m.workers {
                w.member.state = State::Awake;
                w.launched.clear();
            }
        }
        let mut s = Scene::new(190, 50, flock).expect("a tree");
        run(&mut s, 200);
        assert!(s.is_still() && !s.is_lively());
    }

    #[test]
    fn the_card_of_a_coordinator_does_not_say_for_sure_what_was_guessed() {
        let mut flock = small_flock();
        let mission = &mut flock.missions[0];
        let chief = mission.coordinator.as_ref().expect("one").id.clone();
        let worker = &mut mission.workers[0].member;
        worker.state = State::Waiting;
        let id = worker.id.clone();
        let said = |flock: &Flock| -> Vec<String> {
            let mut s = Scene::new(190, 50, small_flock()).expect("a tree");
            s.update(flock.clone());
            let facts = s.facts(bird(&s, &chief), 9);
            facts.into_iter().map(|f| f.note).collect()
        };
        assert!(said(&flock).contains(&"waiting for you".to_owned()), "{id}");
        flock.missions[0].workers[0].member.words = Some("seems to wait".to_owned());
        let words = said(&flock);
        assert!(words.contains(&"seems to wait".to_owned()), "{words:?}");
        assert!(!words.contains(&"waiting for you".to_owned()), "{words:?}");
    }

    /// A team of twelve, and who waits in it.
    fn twelve(waits: &[usize]) -> Flock {
        let mut flock = crowd();
        let one = flock.missions[0].workers[0].clone();
        flock.missions[0].workers = (0..12)
            .map(|n| {
                let mut w = one.clone();
                w.slot = n;
                w.launched.clear();
                w.member.id = format!("twelve/{n}");
                w.member.name = format!("w{n}");
                w.member.dress = Some(Dress {
                    coat: 0x10_0000 + n as Ink,
                    scarf: None,
                    cap: false,
                });
                w.member.state = match n {
                    _ if waits.contains(&n) => State::Waiting,
                    1 => State::Blocked,
                    _ => State::Working,
                };
                w
            })
            .collect();
        flock
    }

    /// The first beat after `s` where who waits is red.
    fn when_red(mut s: Scene) -> Scene {
        while s.now % 6 >= 3 {
            s.tick();
        }
        s
    }

    #[test]
    fn a_card_too_short_for_a_team_names_who_waits_first() {
        for (cols, rows, most) in [(80, 24, 4), (120, 40, 8)] {
            let card = |waits: &[usize]| -> Vec<String> {
                let s = Scene::new(cols, rows, twelve(waits)).expect("a tree");
                let facts = s.facts(bird(&s, "coord-basket"), most);
                facts.into_iter().map(|f| f.what).collect()
            };
            let names = |all: &[usize]| all.iter().map(|n| format!("w{n}")).collect::<Vec<_>>();
            let plain = card(&[]);
            assert_eq!(plain[..3], names(&[0, 1, 2]), "{cols}");
            assert_eq!(plain[most - 1], format!("{} more", 13 - most));
            assert_eq!(card(&[11])[..3], names(&[11, 0, 1]), "{cols}");
            assert_eq!(card(&[10, 4])[..3], names(&[4, 10, 0]), "{cols}");
            // More who wait than lines: the last one counts them.
            let all: Vec<usize> = (0..12).collect();
            let left = 13 - most;
            let last = |waits: &[usize]| card(waits)[most - 1].clone();
            assert_eq!(last(&all[..most]), format!("{left} more, 1 waits"));
            assert_eq!(last(&all), format!("{left} more, {left} wait"));
        }
    }

    #[test]
    fn a_little_one_that_waits_is_always_seen_and_moves_no_other() {
        for (cols, rows) in [(80, 24), (120, 40)] {
            let nest = |waits: &[usize]| -> (Vec<Ink>, usize) {
                let s = Scene::new(cols, rows, twelve(waits)).expect("a tree");
                let s = when_red(s);
                assert!(s.goal.folded);
                let brood = s.brood(bird(&s, "coord-basket")).expect("a nest");
                let coat = |h: &Held| match h {
                    Held::Little { coat, .. } => *coat,
                    _ => panic!("{h:?}"),
                };
                (brood.held.iter().map(coat).collect(), brood.more)
            };
            let (plain, more) = nest(&[]);
            assert!(more > 0 && !plain.contains(&hue::RED), "{cols}");
            let n = plain.len();
            for hidden in n..12 {
                let (held, still) = nest(&[hidden]);
                assert_eq!(still, more);
                assert_eq!(held[..n - 1], plain[..n - 1], "{cols}, {hidden}");
                assert_eq!(held[n - 1], hue::RED, "{cols}, {hidden}");
            }
            // Those already seen stay where they are.
            for seen in 0..n {
                let mut red = plain.clone();
                red[seen] = hue::RED;
                assert_eq!(nest(&[seen]), (red, more), "{cols}, {seen}");
            }
            // As many as there is room for.
            let red = |waits: &[usize]| nest(waits).0.iter().filter(|c| **c == hue::RED).count();
            assert_eq!(red(&[n - 1, 11]), 2.min(n), "{cols}");
            assert_eq!(red(&(0..12).collect::<Vec<_>>()), n, "{cols}");
        }
    }

    /// While "basket is closed" is said, somebody else changes of colour: that says nothing.
    #[test]
    fn what_is_said_stays_when_a_change_has_no_words() {
        let mut flock = small_flock();
        let mut s = Scene::new(190, 50, flock.clone()).expect("a tree");
        flock.missions.remove(0);
        s.update(flock.clone());
        run(&mut s, 2);
        assert_eq!(s.news(), Some("basket is closed"));
        flock.missions[0].coordinator.as_mut().expect("one").dress = Some(Dress {
            coat: hue::BLUE,
            scarf: Some(hue::RED),
            cap: false,
        });
        s.update(flock.clone());
        assert_eq!(s.news(), Some("basket is closed"));
        // Once it was shown, it is never said again.
        run(&mut s, 300);
        assert_eq!(s.news(), None);
        for slot in 2..4 {
            let mut worker = flock.missions[0].workers[0].clone();
            worker.slot = slot;
            worker.member.id = format!("new/{slot}");
            flock.missions[0].workers.push(worker);
        }
        s.update(flock);
        assert!(s.is_playing());
        assert_eq!(s.news(), None);
    }

    /// A mission gets another name while its bough grows: every word is new at the next frame, and
    /// the tree and its birds go on as if nothing was said.
    #[test]
    fn a_new_name_in_the_middle_of_a_change_moves_nobody() {
        for (cols, rows) in [(80, 24), (120, 40), (190, 50)] {
            let mut flock = missions(3);
            let mut new = flock.missions.pop().expect("a third one");
            let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
            // A work to read ends a tree drawn again: nobody would see it.
            let workers = new.workers.iter_mut().map(|w| &mut w.member);
            for m in new.coordinator.iter_mut().chain(workers) {
                m.state = State::Working;
            }
            let key = new.id.clone();
            flock.missions.push(new);
            s.update(flock.clone());
            run(&mut s, 12);
            assert!(s.is_playing());
            let mut same = s.clone();
            "harbor".clone_into(&mut flock.missions[2].name);
            s.update(flock);
            assert_eq!(s.news(), Some("harbor begins"), "{cols}");
            let chief = |b: &&Bird| b.group == key && b.rank == Rank::Coordinator;
            assert!(s.birds.iter().filter(chief).all(|b| b.name == "harbor"));
            let places = |s: &Scene| -> Vec<String> {
                let birds = s.birds.iter();
                let of = |b: &Bird| format!("{} {:?} {:?} {}", b.id, b.home, b.flight, b.absent);
                birds.map(of).collect()
            };
            for tick in 0..200 {
                assert_eq!(places(&s), places(&same), "{cols}, tick {tick}");
                assert!(s.plan == same.plan && s.last == same.last, "{cols}, {tick}");
                assert_eq!(s.is_playing(), same.is_playing(), "{cols}, tick {tick}");
                s.tick();
                same.tick();
            }
            let named = labels(&s).iter().any(|l| l.text == "harbor");
            assert!(named, "{cols}");
            // Closed under the name it was just given, which nobody had drawn yet.
            s.rename(&key, "pier");
            let mut flock = s.flock.clone();
            flock.missions.pop();
            s.update(flock);
            assert_eq!(s.news(), Some("pier is closed"), "{cols}");
        }
    }

    /// The same agents in other colours, as with a daemon that chose none: they follow their order.
    fn recoloured(mut flock: Flock) -> Flock {
        let inks = [hue::GREEN, hue::PINK, hue::SKY, hue::YELLOW, hue::PEACH];
        let mut inks = inks.into_iter().cycle();
        for mission in &mut flock.missions {
            let scarf = inks.next();
            let workers = mission.workers.iter_mut().map(|w| &mut w.member);
            for member in mission.coordinator.iter_mut().chain(workers) {
                let coat = inks.next().expect("one more");
                member.dress = Some(Dress {
                    coat,
                    scarf,
                    cap: false,
                });
            }
        }
        flock
    }

    #[test]
    fn a_cap_is_worn_on_the_bough_in_the_air_and_in_the_nest() {
        for (cols, rows) in [(80, 24), (190, 50)] {
            let mut flock = recoloured(crowd());
            for mission in &mut flock.missions {
                for worker in &mut mission.workers {
                    worker.member.state = State::Working;
                    let dress = worker.member.dress.as_mut().expect("a colour");
                    dress.cap = true;
                    worker.launched = vec![Little {
                        id: format!("{}/1", worker.member.id),
                        name: "proofread".to_owned(),
                        fate: Fate::Running,
                        since: None,
                    }];
                }
            }
            let s = Scene::new(cols, rows, flock).expect("a tree");
            let mut seen = 0;
            for b in &s.birds {
                let look = s.look(b, Plumage::Swallow);
                assert_eq!(look.cap, b.rank == Rank::Worker, "{}", b.id);
                for held in s.brood(b).map(|brood| brood.held).unwrap_or_default() {
                    if let Held::Little { cap, .. } = held {
                        // Folded, it is a worker; else what the one of this nest launched.
                        assert_eq!(cap, s.goal.folded || look.cap, "{}", b.id);
                        seen += 1;
                    }
                }
            }
            assert!(seen > 0, "{cols}x{rows}");
        }
    }

    #[test]
    fn a_colour_that_changes_moves_nobody() {
        for (cols, rows) in [(80, 24), (120, 40), (190, 50), (320, 90)] {
            for flock in [small_flock(), crowd()] {
                let what = format!("{cols}x{rows}, {}", flock.missions.len());
                let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
                let (before, seats) = (still(&s), s.plan.seats.clone());
                s.update(recoloured(flock.clone()));
                assert!(!s.is_playing(), "{what}");
                assert_eq!(s.plan.seats, seats, "{what}");
                assert!(s.birds.iter().all(|b| b.flight.is_none()), "{what}");
                assert_eq!(still(&s), before, "{what}");
                let worn = |b: &Bird| b.rank != Rank::Coordinator || b.scarf.is_some();
                assert!(s.birds.iter().all(worn), "{what}");

                // Nor does it cut short or add to what is on its way.
                let less = {
                    let mut less = flock.clone();
                    less.missions.pop();
                    less
                };
                let play = |colours: bool| {
                    let mut s = Scene::new(cols, rows, less.clone()).expect("a tree");
                    s.update(flock.clone());
                    run(&mut s, 5);
                    if colours {
                        s.update(recoloured(flock.clone()));
                    }
                    let mut ticks = 0;
                    while s.is_playing() && ticks < 600 {
                        s.tick();
                        ticks += 1;
                    }
                    (ticks, still(&s))
                };
                assert_eq!(play(true), play(false), "{what}");
            }
        }
    }

    #[test]
    fn an_update_in_the_middle_of_a_flight_does_not_stop_it() {
        let mut s = scene();
        s.message("search/index", "lead", "Done.");
        run(&mut s, 5);
        let mut flock = small_flock();
        flock.missions[0].workers.remove(0);
        s.update(flock);
        assert!(bird(&s, "search/index").flight.is_some());
        assert!(bird(&s, "basket/basket-api").parting);
        run(&mut s, 200);
        assert!(s.birds.iter().all(|b| b.id != "basket/basket-api"));
        assert!(bird(&s, "search/index").flight.is_none());
    }

    #[test]
    fn a_message_to_somebody_unknown_moves_nobody() {
        let mut s = scene();
        s.message("search/index", "nobody", "Hello?");
        s.message("search/index", "search/index", "Hello?");
        s.tick();
        assert!(s.birds.iter().all(|b| b.flight.is_none()));
    }

    #[test]
    fn a_question_stays_until_it_is_answered() {
        let mut s = scene();
        let id = "search/index";
        let mut flock = small_flock();
        flock.missions[1].workers[0].member.state = State::Waiting;
        s.update(flock);
        s.call(id, "Which one?");
        run(&mut s, 1000);
        assert!(s.said().expect("still asked").call);
        s.update(small_flock());
        assert!(s.said().is_none());
    }

    #[test]
    fn merged_work_hatches_once_and_stays_hatched() {
        let mut s = scene();
        let id = "basket/basket-tests";
        let held = |s: &Scene| s.brood(bird(s, id)).expect("a nest").held[0];
        let egg = |cracked| move |h| matches!(h, Held::Egg { cracked: c, .. } if c == cracked);
        assert!(egg(false)(held(&s)));
        let mut flock = small_flock();
        flock.missions[0].workers[1].member.state = State::Published;
        s.update(flock.clone());
        assert!(egg(false)(held(&s)));
        run(&mut s, CRACKS);
        assert!(egg(true)(held(&s)));
        run(&mut s, 200);
        flock.missions[1].workers[0].member.commits += 1;
        s.update(flock.clone());
        assert!(matches!(held(&s), Held::Shell { .. }));
        // Merged before the screen opened: nothing hatches again.
        let late = Scene::new(190, 50, flock).expect("a tree");
        assert!(matches!(held(&late), Held::Shell { .. }));
    }

    #[test]
    fn a_closed_mission_flies_off_in_a_v_even_once_it_left_the_list() {
        for (cols, rows) in [(80, 24), (100, 30), (190, 50)] {
            let mut s = Scene::new(cols, rows, small_flock()).expect("a tree");
            s.leave("basket", "Closed.");
            s.tick();
            let mut flock = small_flock();
            flock.missions.remove(0);
            s.update(flock.clone());
            run(&mut s, FAREWELL + 30);
            let flying = s.birds.iter().filter(|b| b.flight.is_some());
            let flying = flying.filter_map(|b| s.posture(b, Plumage::Swallow));
            // In a small tree the workers are in the nest of their coordinator.
            let folded = s.goal.folded;
            assert_eq!(flying.count(), if folded { 1 } else { 3 }, "{cols}x{rows}");
            run(&mut s, 200);
            assert_eq!(s.birds.len(), 9);
            assert!(!s.is_playing() && s.birds.iter().all(|b| b.flight.is_none()));
            assert_eq!(s.goal.cuts.len(), 1, "its bough left a cut");
        }
    }

    #[test]
    fn a_mission_that_is_still_listed_comes_back() {
        let mut s = scene();
        s.leave("basket", "");
        run(&mut s, 200);
        assert_eq!(s.birds.len(), 12);
        assert!(s.birds.iter().all(|b| b.flight.is_none()));
    }

    #[test]
    fn letters_wait_for_their_birds_and_for_one_another() {
        let mut s = scene();
        s.message("basket/basket-api", "coord-basket", "One.");
        s.message("basket/basket-api", "coord-basket", "Two.");
        for id in [
            "search/index",
            "search/filters",
            "sign-in/sessions",
            "docs/guide",
        ] {
            s.message(id, "lead", "Done.");
        }
        let mut said = std::collections::BTreeSet::new();
        for _ in 0..PATIENCE {
            s.tick();
            let up = s.birds.iter().filter(|b| b.flight.is_some()).count();
            assert!(up <= LETTERS + 3, "{up} in the air");
            said.extend(s.said().map(|b| b.text.to_owned()));
        }
        assert!(said.contains("One.") && said.contains("Two.") && said.contains("Done."));
    }

    #[test]
    fn a_reader_who_leaves_during_the_flight_does_not_stop_the_letter() {
        let mut s = scene();
        s.message("basket/basket-api", "basket/basket-tests", "Look.");
        run(&mut s, 3);
        let mut flock = small_flock();
        flock.missions[0].workers.remove(1);
        s.update(flock);
        assert!(s.resize(80, 24));
        run(&mut s, 200);
        assert!(bird(&s, "basket/basket-api").flight.is_none());
    }

    #[test]
    fn what_agents_write_cannot_drive_the_terminal() {
        let mut s = scene();
        s.message("search/index", "lead", "a\x1b[2Jb\n\tc");
        s.tick();
        assert_eq!(s.said().expect("said").text, "a [2Jb c");
    }

    #[test]
    fn the_whole_story_plays_at_every_size() {
        for (cols, rows) in [(80, 24), (100, 30), (190, 50)] {
            for start in [small_flock(), crowd()] {
                let mut flock = start;
                let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
                for t in 0..STORY * 2 {
                    story(&mut s, &mut flock, t % STORY);
                    s.tick();
                    for b in &s.birds {
                        let _ = s.posture(b, Plumage::Swallow);
                    }
                }
                assert!(s.birds.iter().all(|b| b.home.is_some()), "{cols}x{rows}");
            }
        }
    }

    /// Up is who leads, down who is led, at any size and whatever the shape of the tree.
    #[test]
    fn up_and_down_follow_who_leads_whom() {
        use crate::birds::demo::{crowd, long_names};
        for (cols, rows) in [(80, 24), (120, 40), (190, 50)] {
            for flock in [small_flock(), crowd(), long_names(1)] {
                let scene = Scene::new(cols, rows, flock.clone()).expect("a tree");
                let lead = &flock.leads[0].id;
                for m in &flock.missions {
                    let Some(chief) = &m.coordinator else {
                        continue;
                    };
                    let climb = |id: &str| {
                        let mut at = id.to_owned();
                        let mut seen = vec![at.clone()];
                        while let Some(next) = scene.toward(&at, Way::Up) {
                            seen.push(next.clone());
                            at = next;
                        }
                        seen
                    };
                    assert_eq!(climb(&chief.id).last(), Some(lead), "{cols}");
                    for w in &m.workers {
                        let path = climb(&w.member.id);
                        assert!(path.contains(&chief.id), "{cols} {path:?}");
                        assert_eq!(path.last(), Some(lead));
                    }
                    if !m.workers.is_empty() {
                        let down = scene.toward(&chief.id, Way::Down).expect("a worker");
                        assert!(m.workers.iter().any(|w| w.member.id == down), "{down}");
                    }
                }
            }
        }
    }

    /// One bird, where it is and what it shows.
    type Still = (String, State, Option<P>, Option<Den>, i32);

    /// Every name, where it is and in which colour.
    fn written(s: &Scene) -> Vec<(String, i32, i32, Ink)> {
        let all = labels(s).into_iter();
        let mut all: Vec<_> = all.map(|l| (l.text, l.x, l.row, l.ink)).collect();
        all.sort();
        all
    }

    /// Who has a bird, whoever leaves aside.
    fn birds_of(s: &Scene) -> Vec<String> {
        let all = s.birds.iter().filter(|b| !b.parting);
        let mut all: Vec<String> = all.map(|b| b.id.clone()).collect();
        all.sort();
        all
    }

    /// Who is in the flock.
    fn listed(flock: &Flock) -> Vec<String> {
        let who = who(flock);
        let teams = who.groups.into_iter();
        let teams = teams.flat_map(|g| g.coordinator.into_iter().chain(g.workers));
        let mut all: Vec<String> = who.leads.into_iter().chain(teams).collect();
        all.sort();
        all
    }

    fn still(s: &Scene) -> Vec<Still> {
        let all = s.birds.iter();
        all.map(|b| (b.id.clone(), b.state, b.home, b.nest, b.woven))
            .collect()
    }

    /// A small tree folds its teams: each worker is still in a nest, coordinator or not.
    #[test]
    fn a_folded_team_without_a_coordinator_still_has_its_nest() {
        let mut flock = crowd();
        flock.missions[0].coordinator = None;
        let s = Scene::new(80, 24, flock).expect("a tree");
        assert!(s.goal.folded);
        let nests: Vec<Brood> = s.lone_nests().map(|(_, brood)| brood).collect();
        assert_eq!(nests.len(), 1);
        assert_eq!(nests[0].held.len() + nests[0].more, 4);
    }

    /// Flocks that follow one another: a mission comes, one is closed, somebody leaves or arrives.
    fn changes() -> Vec<Flock> {
        let four = small_flock();
        let mut less = four.clone();
        less.missions.remove(1);
        let mut one = less.clone();
        one.missions[0].workers.remove(0);
        let mut more = four.clone();
        more.missions[2].workers.push(Worker {
            slot: 2,
            ..crowd().missions[0].workers[0].clone()
        });
        vec![less, one, four, more, crowd(), missions(2), small_flock()]
    }

    #[test]
    fn what_is_told_is_true_at_once_and_the_picture_ends_there() {
        for (cols, rows) in [(80, 24), (120, 40), (190, 50)] {
            let mut played = Scene::new(cols, rows, small_flock()).expect("a tree");
            let mut cut = played.clone();
            for flock in changes() {
                played.update(flock.clone());
                let there = |s: &Scene| {
                    let all = s.birds.iter().filter(|b| !b.parting);
                    all.map(|b| (b.id.clone(), b.state)).collect::<Vec<_>>()
                };
                let mut wanted: Vec<(String, State)> = Vec::new();
                wanted.extend(flock.leads.iter().map(|m| (m.id.clone(), m.state)));
                for m in &flock.missions {
                    wanted.extend(m.coordinator.iter().map(|m| (m.id.clone(), m.state)));
                    let all = m.workers.iter().map(|w| &w.member);
                    wanted.extend(all.map(|m| (m.id.clone(), m.state)));
                }
                assert_eq!(there(&played), wanted);
                // The names and what the nests hold too, once the tree of now can show them: a
                // tree about to be drawn again shows its own until then.
                let mut first = played.clone();
                first.tick();
                if !first.show.will_sweep() {
                    let mut end = first.clone();
                    end.finish();
                    assert_eq!(written(&first), written(&end), "{cols}x{rows}");
                    for b in first.birds.iter().filter(|b| !b.parting) {
                        let many = |s: &Scene, b: &Bird| s.brood(b).map(|n| n.held.len() + n.more);
                        if let Some(now) = many(&first, b) {
                            assert_eq!(Some(now), many(&end, bird(&end, &b.id)), "{}", b.id);
                        }
                    }
                }
                run(&mut played, 400);
                assert!(!played.is_playing(), "{cols}x{rows}: {:?}", played.show);
                // A key in the middle leads to the same picture.
                cut.update(flock);
                run(&mut cut, 7);
                cut.finish();
                assert_eq!(still(&cut), still(&played), "{cols}x{rows}");
                assert_eq!(cut.plan, played.plan);
            }
        }
    }

    #[test]
    fn changes_that_follow_one_another_are_all_there_in_the_end() {
        for (cols, rows) in [(80, 24), (190, 50)] {
            let mut s = Scene::new(cols, rows, small_flock()).expect("a tree");
            for (n, flock) in changes().into_iter().cycle().take(20).enumerate() {
                s.update(flock);
                run(&mut s, n as i32 % 5);
            }
            let last = changes()[19 % changes().len()].clone();
            run(&mut s, 600);
            assert!(!s.is_playing());
            let mut now = still(&s);
            s.finish();
            assert_eq!(now, still(&s));
            now.retain(|(id, ..)| {
                let who = who(&last);
                let own = |g: &oak::Group| g.coordinator.iter().chain(&g.workers).any(|i| i == id);
                !(who.leads.contains(id) || who.groups.iter().any(own))
            });
            assert!(now.is_empty(), "{now:?}");
        }
    }

    #[test]
    fn a_restart_shows_the_same_tree() {
        for (_, flock) in shapes() {
            let s = Scene::new(120, 40, flock.clone()).expect("a tree");
            let again = Scene::planted(120, 40, flock, Some(&s.shape())).expect("a tree");
            assert_eq!(still(&s), still(&again));
            assert_eq!(s.plan, again.plan);
        }
        assert!(Scene::planted(120, 40, small_flock(), Some("oak-0 what")).is_some());
    }

    /// Whatever part of the text is lost, everybody has a place.
    #[test]
    fn a_damaged_tree_is_never_in_the_way() {
        let whole = scene().shape();
        let lines: Vec<&str> = whole.lines().collect();
        for n in 0..lines.len() {
            let mut lost = lines.clone();
            lost.remove(n);
            for text in [lines[..n].join("\n"), lost.join("\n")] {
                let s = Scene::planted(190, 50, small_flock(), Some(&text)).expect("a tree");
                assert_eq!(s.unseated(), 0, "line {n}");
            }
        }
    }

    /// A mission that leaves while the birds of another are in the air does not bring them back.
    #[test]
    fn two_missions_that_close_one_after_the_other_leave_one_after_the_other() {
        for wait in [10, 45, 70, 90] {
            let mut s = scene();
            let mut flock = small_flock();
            s.leave("basket", "");
            flock.missions.remove(0);
            s.update(flock.clone());
            let mut out: HashSet<String> = HashSet::new();
            for t in 0..400 {
                if t == wait {
                    s.leave("search", "");
                    flock.missions.remove(0);
                    s.update(flock.clone());
                }
                s.tick();
                let parting: Vec<&Bird> = s.birds.iter().filter(|b| b.parting).collect();
                for b in parting {
                    let seen = s.posture(b, Plumage::Swallow).is_some();
                    assert!(!(seen && out.contains(&b.id)), "{wait}: {} is back", b.id);
                    if !seen && b.flight.is_some() {
                        out.insert(b.id.clone());
                    }
                }
            }
            assert!(!s.is_playing() && s.parties.is_empty());
            assert_eq!(birds_of(&s), listed(&flock));
            assert_eq!(s.birds.len(), listed(&flock).len(), "nobody is left behind");
        }
    }

    /// The crowd without its last missions: one more that closes and its folded teams come out.
    fn almost_open(cols: u16, rows: u16) -> Flock {
        let mut flock = crowd();
        if cols < 120 {
            for mission in &mut flock.missions {
                mission.workers.truncate(2);
            }
        }
        while let Some(last) = flock.missions.pop() {
            let s = Scene::new(cols, rows, flock.clone()).expect("a tree");
            if !s.goal.folded {
                flock.missions.push(last);
                assert!(flock.missions.len() > 1, "two can close");
                return flock;
            }
        }
        panic!("always folded at {cols}x{rows}");
    }

    /// Folded or not, whatever is still to be shown, and with somebody for whom the whole tree is
    /// drawn again: each team leaves, in a V of its own.
    #[test]
    fn every_closed_mission_leaves_in_its_own_v() {
        for (cols, rows) in [(80, 24), (120, 40), (190, 50)] {
            for (wait, newcomer) in [0, 1, 5, 20, 30, 45]
                .into_iter()
                .flat_map(|t| [(t, None), (t, Some(1)), (t, Some(6))])
            {
                let what = format!("{cols}x{rows}, {wait} ticks, {newcomer:?}");
                let mut flock = if cols == 190 {
                    small_flock()
                } else {
                    almost_open(cols, rows)
                };
                let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
                assert_eq!(s.goal.folded, cols < 190);
                let mut chiefs = Vec::new();
                let mut flown: HashSet<String> = HashSet::new();
                for t in 0..500 {
                    if t == 0 || t == wait {
                        let mission = flock.missions.pop().expect("one more");
                        chiefs.push(mission.coordinator.expect("a coordinator").id);
                        s.leave(&mission.id, "");
                        s.update(flock.clone());
                        if t == wait && chiefs.len() == 1 {
                            let mission = flock.missions.pop().expect("one more");
                            chiefs.push(mission.coordinator.expect("a coordinator").id);
                            s.leave(&mission.id, "");
                            s.update(flock.clone());
                        }
                    }
                    if newcomer.is_some_and(|n| t == wait + n) {
                        let mut second = flock.leads[0].clone();
                        (second.id, second.name) = ("night".to_owned(), "nocturne".to_owned());
                        flock.leads.push(second);
                        s.update(flock.clone());
                    }
                    s.tick();
                    // Their nests have no bough in the new tree.
                    let sweeps = |t: &&Turn| matches!(t.step, Step::Again { .. });
                    if s.turn().filter(sweeps).is_some_and(|t| t.t > WOVEN as u32) {
                        let bough = |b: &Bird| s.plan.seats.contains_key(&b.id);
                        let gone = |b: &Bird| b.parting && !bough(b) && s.brood(b).is_some();
                        assert!(!s.birds.iter().any(gone), "a nest in the air");
                    }
                    let mut there: Vec<(P, &str)> = Vec::new();
                    for b in &s.birds {
                        let Some(Flight::Formation { t, .. }) = b.flight else {
                            continue;
                        };
                        flown.insert(b.id.clone());
                        if let Some(p) = s.posture(b, Plumage::Swallow).filter(|_| t >= 24) {
                            there.push((p.at, &b.id));
                        }
                    }
                    for (n, (a, one)) in there.iter().enumerate() {
                        for (b, other) in &there[..n] {
                            let far = (a.0 - b.0).hypot(a.1 - b.1);
                            assert!(far > 3., "{what}: {one} over {other} at {t}");
                        }
                    }
                }
                for id in &chiefs {
                    assert!(flown.contains(id), "{what}: {id} vanished");
                }
                assert!(!s.is_playing(), "{what}");
                assert_eq!(birds_of(&s), listed(&flock), "{what}");
                assert_eq!(s.birds.len(), listed(&flock).len(), "{what}");
            }
        }
    }

    /// The first mission of the flock is closed, and its sessions are still listed: on their own.
    fn on_their_own(flock: &mut Flock) -> String {
        let mut mission = flock.missions.remove(0);
        let member = mission.coordinator.take().expect("a coordinator");
        let chief = member.id.clone();
        let chief_of_it = Worker {
            member,
            launched: Vec::new(),
            slot: 0,
        };
        mission.workers.insert(0, chief_of_it);
        (mission.id, mission.name, mission.lead) = ("own".to_owned(), String::new(), None);
        flock.missions.push(mission);
        chief
    }

    /// More missions than a small tree has boughs for: the place of one that closes is for one that
    /// had none.
    fn full() -> Flock {
        let mut flock = crowd();
        for n in 0..6 {
            let mut mission = flock.missions[n].clone();
            mission.slot = 6 + n;
            for id in [&mut mission.id, &mut mission.name] {
                id.push_str("-too");
            }
            let workers = mission.workers.iter_mut().map(|w| &mut w.member);
            for m in mission.coordinator.iter_mut().chain(workers) {
                m.id.push_str("-too");
            }
            flock.missions.push(mission);
        }
        flock
    }

    /// The sessions of a closed mission may stay listed, on their own: once the tree has room for
    /// them again, each leaves it as any other does.
    #[test]
    fn who_stayed_after_its_mission_closed_leaves_when_it_ends() {
        for (cols, rows) in [(80, 24), (120, 40)] {
            let mut flock = almost_open(cols, rows);
            let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
            assert!(s.goal.folded);
            s.leave(&flock.missions[0].id.clone(), "");
            on_their_own(&mut flock);
            let own = flock.missions.last_mut().expect("those on their own");
            let mut other = own.clone();
            own.workers.truncate(1);
            other.workers.remove(0);
            (other.id, other.name) = ("other".to_owned(), "other".to_owned());
            let ids: Vec<String> = other.workers.iter().map(|w| w.member.id.clone()).collect();
            flock.missions.push(other);
            s.update(flock.clone());
            run(&mut s, 300);
            // The others go, and the whole tree opens.
            flock.missions.retain(|m| m.id == "own" || m.id == "other");
            s.update(flock.clone());
            run(&mut s, 300);
            assert!(!s.goal.folded && ids.iter().all(|id| !bird(&s, id).folded));
            flock.missions.retain(|m| m.id == "own");
            s.update(flock.clone());
            let mut left = HashSet::new();
            for _ in 0..200 {
                s.tick();
                let away = |b: &&Bird| matches!(b.flight, Some(Flight::Away { .. }));
                left.extend(s.birds.iter().filter(away).map(|b| b.id.clone()));
            }
            assert!(ids.iter().all(|id| left.contains(id)), "{cols}: {left:?}");
            assert_eq!(birds_of(&s), listed(&flock));
        }
    }

    /// How the sessions of a closed mission stay listed.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Stays {
        /// On one bough.
        Together,
        /// On two boughs, which grow one after the other.
        Apart,
        /// And somebody comes for whom the whole tree is drawn again.
        AndALead,
    }

    /// The missions the tree has a bough for: not all of them when it is full.
    fn boughs(s: &Scene, flock: &Flock) -> HashSet<String> {
        let seated = |m: &&Mission| {
            let workers = m.workers.iter().map(|w| &w.member);
            let mut all = m.coordinator.iter().chain(workers);
            all.any(|m| s.last.seats.contains_key(&m.id))
        };
        let there = flock.missions.iter().filter(seated);
        there.map(|m| m.id.clone()).collect()
    }

    /// The wood that is there, as the steps of the tree say it.
    #[derive(Default)]
    struct Wood {
        boughs: HashSet<String>,
        /// The missions when the change on screen began, and its number.
        then: (u32, HashSet<String>),
    }

    impl Wood {
        fn follow(&mut self, s: &Scene, flock: &Flock) {
            let Some(turn) = s.turn() else {
                if !s.is_playing() {
                    // Nothing is on its way: the whole tree of now is painted.
                    self.boughs = boughs(s, flock);
                }
                return;
            };
            if turn.n != self.then.0 {
                self.then = (turn.n, boughs(s, flock));
            }
            let t = turn.t as i32;
            match &turn.step {
                Step::Close { groups, .. } if t > WOVEN => {
                    self.boughs.retain(|g| !groups.contains(g));
                }
                Step::Open { groups, .. } if t >= GROWS / 2 => {
                    self.boughs.extend(groups.iter().cloned());
                }
                // Everybody is on the new tree at once; the old wood goes meanwhile.
                Step::Again { .. } => {
                    let new = &self.then.1;
                    self.boughs.retain(|g| t <= WOVEN || new.contains(g));
                    self.boughs.extend(new.iter().cloned());
                }
                _ => {}
            }
        }
    }

    /// The daemon may list the sessions of a closed mission for some seconds, or for good when they
    /// were only taken out of it. In every window, at every tick, whoever is not in the air is on a
    /// bough that is there, and so is every nest; its name and its state are there from the first.
    #[test]
    fn nobody_stands_and_no_nest_hangs_where_there_is_no_bough() {
        let sizes = [(80, 24), (120, 40), (190, 50), (254, 78), (320, 90)];
        let flocks = [small_flock(), missions(3), crowd(), full()];
        let stays = [Stays::Together, Stays::Apart, Stays::AndALead];
        let cases = sizes.into_iter().flat_map(|size| {
            let each = (0..flocks.len()).flat_map(move |f| stays.map(|how| (f, how)));
            each.map(move |(f, how)| (size, f, how))
        });
        for ((cols, rows), f, how) in cases {
            for (said, gone) in [8, 20, 40, 60, 100, 400]
                .into_iter()
                .flat_map(|t| [(true, t), (false, t)])
            {
                let what =
                    format!("{cols}x{rows}, flock {f}, {how:?}, said {said}, gone at {gone}");
                let mut flock = flocks[f].clone();
                let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
                let mut wood = Wood {
                    boughs: boughs(&s, &flock),
                    ..Wood::default()
                };
                let closed = flock.missions[0].id.clone();
                if said {
                    s.leave(&closed, "");
                }
                let chief = on_their_own(&mut flock);
                if how == Stays::Apart {
                    let own = flock.missions.last_mut().expect("those on their own");
                    let mut other = own.clone();
                    own.workers.truncate(1);
                    other.workers.remove(0);
                    (other.id, other.name) = ("other".to_owned(), "other".to_owned());
                    flock.missions.push(other);
                }
                if how == Stays::AndALead {
                    let mut second = flock.leads[0].clone();
                    (second.id, second.name) = ("night".to_owned(), "nocturne".to_owned());
                    flock.leads.push(second);
                }
                s.update(flock.clone());
                assert_eq!(birds_of(&s), listed(&flock), "{what}");
                // Somebody who waits would have been hidden: all is there.
                let at_once = !s.is_playing();
                let calls = |b: &Bird| matches!(b.state, State::Waiting | State::Blocked);
                assert!(!at_once || s.birds.iter().any(calls), "{what}");
                let mut flew = false;
                for t in 0..gone + 200 {
                    if t == gone {
                        flock.missions.retain(|m| m.id != "own" && m.id != "other");
                        s.update(flock.clone());
                        assert_eq!(birds_of(&s), listed(&flock), "{what}");
                    }
                    s.tick();
                    let chief = s.birds.iter().find(|b| b.id == chief);
                    let flight = chief.and_then(|b| b.flight.as_ref());
                    flew |= matches!(flight, Some(Flight::Formation { .. }));
                    wood.follow(&s, &flock);
                    for b in s.birds.iter().filter(|b| b.rank != Rank::Lead) {
                        let stands = b.in_sight() && b.flight.is_none();
                        let holds = wood.boughs.contains(&b.bough);
                        assert!(
                            !stands || holds,
                            "{what}, tick {t}: {} stands on nothing",
                            b.id
                        );
                        let starts = matches!(b.flight, Some(Flight::Home { t, .. }) if t <= 0);
                        let placed = |plan: &Plan| plan.seats.contains_key(&b.id);
                        let goes = !starts || b.parting || placed(&s.plan) || placed(&s.last);
                        assert!(goes, "{what}, tick {t}: {} comes for no place", b.id);
                        let nest = s.brood(b).is_some();
                        assert!(
                            !nest || holds,
                            "{what}, tick {t}: the nest of {} hangs",
                            b.id
                        );
                    }
                }
                // Who is still listed when the whole tree is drawn again has its place there at once.
                let flies = said && how != Stays::AndALead && !at_once;
                assert_eq!(flew, flies, "{what}");
                assert!(!s.is_playing(), "{what}");
                assert!(s.birds.iter().all(|b| b.flight.is_none()), "{what}");
                assert_eq!(birds_of(&s), listed(&flock), "{what}");
                assert_eq!(s.birds.len(), listed(&flock).len(), "{what}");
            }
        }
    }

    #[test]
    fn a_folded_team_keeps_its_eggs_until_it_leaves() {
        for merged in [true, false] {
            let mut flock = crowd();
            let closed = flock.missions[0].id.clone();
            let chief = flock.missions[0].coordinator.clone().expect("one").id;
            let mut s = Scene::new(80, 24, flock.clone()).expect("a tree");
            assert!(s.goal.folded);
            if merged {
                for w in &mut flock.missions[0].workers {
                    w.member.state = State::Published;
                }
                s.update(flock.clone());
            }
            let held = |s: &Scene| {
                let chief = s.birds.iter().find(|b| b.id == chief)?;
                Some(s.brood(chief).map_or(0, |n| n.held.len()))
            };
            let many = held(&s);
            assert_ne!(many, Some(0));
            s.leave(&closed, "Off we go!");
            flock.missions.remove(0);
            s.update(flock.clone());
            let hatching = |b: &Bird| b.hatching.filter(|t| *t != LONG_AGO);
            let last = s.birds.iter().filter_map(hatching).max();
            assert_eq!(last.is_some(), merged);
            let opens = last.map_or(0, |t| t + OPENS);
            let mut waited = 0;
            while s.parties.is_empty() {
                assert_eq!(held(&s), many, "tick {waited}: its nest is as it was");
                assert!(waited < 100, "it never leaves");
                s.tick();
                waited += 1;
                // They go with the birds that take off.
                let said = s.said().is_some() || !s.parties.is_empty();
                assert_eq!(said, s.now >= opens, "tick {waited}");
            }
            run(&mut s, 300);
            assert_eq!(s.birds.len(), listed(&flock).len(), "nobody is left behind");
        }
    }

    /// With nobody to fly off there is no egg on screen: its last words do not wait.
    #[test]
    fn a_folded_team_without_a_coordinator_says_its_last_words_at_once() {
        let mut flock = crowd();
        flock.missions[0].coordinator = None;
        let closed = flock.missions[0].id.clone();
        let mut s = Scene::new(80, 24, flock.clone()).expect("a tree");
        for w in &mut flock.missions[0].workers {
            w.member.state = State::Published;
        }
        s.update(flock.clone());
        s.leave(&closed, "Off we go!");
        flock.missions.remove(0);
        s.update(flock);
        s.tick();
        assert!(s.said().is_some());
    }

    #[test]
    fn two_teams_that_leave_together_are_both_glad() {
        let mut flock = missions(3);
        for w in flock.missions.iter_mut().flat_map(|m| &mut m.workers) {
            w.member.state = State::Published;
        }
        let mut s = Scene::new(190, 50, flock.clone()).expect("a tree");
        for mission in flock.missions.drain(..2) {
            s.leave(&mission.id, "");
        }
        s.update(flock);
        run(&mut s, 5);
        let mut merged = s
            .birds
            .iter()
            .filter(|b| b.parting && b.rank == Rank::Worker);
        assert!(merged.clone().count() > 2 && merged.all(|b| b.cheers > s.now));
    }

    /// Whatever happens meanwhile, the eggs open, then the words are said, then the birds leave.
    #[test]
    fn nobody_leaves_before_the_last_egg_opens() {
        for later in [1, 5, 20, 40] {
            let mut flock = crowd();
            flock.missions.truncate(3);
            for w in &mut flock.missions[0].workers {
                w.member.state = State::Finished;
            }
            let closed = flock.missions[0].id.clone();
            let mut s = Scene::new(190, 50, flock.clone()).expect("a tree");
            for w in &mut flock.missions[0].workers {
                w.member.state = State::Published;
            }
            assert!(flock.missions[0].workers.len() > 2);
            s.update(flock.clone());
            s.leave(&closed, "Off we go!");
            flock.missions.remove(0);
            s.update(flock.clone());
            let opens = s.birds.iter().filter_map(|b| b.hatching).max();
            let opens = opens.expect("eggs") + OPENS;
            let mut words = None;
            for t in 0..200 {
                if t == later {
                    flock.missions[0].workers.pop();
                    s.update(flock.clone());
                }
                s.tick();
                words = words.or(s.said().map(|_| s.now));
                if !s.parties.is_empty() {
                    break;
                }
            }
            assert!(!s.parties.is_empty());
            assert!(s.now >= opens, "{later}: {} before {opens}", s.now);
            assert!(words.is_some_and(|w| w >= opens && w < s.now), "{later}");
        }
    }

    /// It waits for the person and has its name; then something needs the whole tree again.
    #[test]
    fn who_waits_never_loses_its_name() {
        let red = |s: &Scene, id: &str| {
            let mut all = labels(s).into_iter();
            let l = all.find(|l| l.bird.is_some_and(|b| b.id == id));
            l.is_some_and(|l| l.ink == hue::RED)
        };
        let mut lost = 0;
        for (cols, rows) in [(80, 24), (120, 40), (160, 45), (190, 50)] {
            for new in 0..small_flock().missions.len() {
                let what = format!("{cols}x{rows}, {new}");
                let mut all = small_flock();
                let mission = all.missions.remove(new);
                let mut s = Scene::new(cols, rows, all.clone()).expect("a tree");
                // Its bough is still to grow.
                all.missions.push(mission);
                let mission = all.missions.last_mut().expect("the new one");
                let Some(worker) = mission.workers.first_mut() else {
                    continue;
                };
                worker.member.state = State::Waiting;
                let id = worker.member.id.clone();
                s.update(all.clone());
                if !red(&s, &id) {
                    // There is no room for its name in this window.
                    let rest = Scene::new(cols, rows, all).expect("a tree");
                    assert!(!red(&rest, &id), "{what}");
                    continue;
                }
                lost += usize::from(s.unnamed(bird(&s, &id)));
                let mut second = all.leads[0].clone();
                (second.id, second.name) = ("night".to_owned(), "nocturne".to_owned());
                all.leads.push(second);
                s.update(all);
                assert!(red(&s, &id), "{what}: all is about to be drawn again");
                for _ in 0..200 {
                    s.tick();
                    assert!(red(&s, &id), "{what}, tick {}", s.now);
                }
            }
        }
        assert_ne!(lost, 0, "it never waited for its perch");
    }

    #[test]
    fn who_comes_back_before_it_left_keeps_its_bird() {
        let all = small_flock();
        let mut less = all.clone();
        less.missions[1].workers.remove(0);
        let mut s = scene();
        // Something else is on screen meanwhile.
        s.leave("basket", "");
        s.tick();
        s.update(less.clone());
        run(&mut s, 2);
        s.update(all.clone());
        run(&mut s, 400);
        assert!(!s.is_playing());
        assert_eq!(birds_of(&s), listed(&all));
        assert!(bird(&s, "search/index").in_sight());
        assert!(labels(&s).iter().any(|l| l.text == "index"));
        // Whatever the moment it comes and goes, whoever is there has a bird.
        let mut s = scene();
        for t in 0..300 {
            let flock = if t / 7 % 2 == 0 { &less } else { &all };
            if t % 7 == 0 {
                s.update(flock.clone());
            }
            s.tick();
            assert_eq!(birds_of(&s), listed(flock), "tick {t}");
        }
        s.update(all.clone());
        run(&mut s, 400);
        assert_eq!(birds_of(&s), listed(&all));
        assert!(s.birds.iter().all(Bird::in_sight));
    }

    /// The tree of a story that begins before one of its missions: no cut says it was closed.
    #[test]
    fn only_a_mission_that_was_closed_leaves_a_cut() {
        let s = scene();
        let mut less = small_flock();
        let id = less.missions.remove(0).id;
        let cuts = |story: &Story| {
            let jump = s.jump(less.clone(), story).expect("a tree");
            let told = Scene::told((190, 50), less.clone(), Some(&s.shape()), story);
            let told = told.expect("a tree");
            assert_eq!(jump.goal.cuts.len(), told.goal.cuts.len());
            jump.goal.cuts.len()
        };
        assert_eq!(cuts(&Story::default()), 0, "it has yet to begin");
        let closed = Story {
            closed: vec![id],
            ..Story::default()
        };
        assert_eq!(cuts(&closed), 1);
    }

    /// A name used twice in a story: the cuts of a moment are those of the ones closed by then.
    #[test]
    fn a_name_closed_twice_leaves_one_cut_at_a_time() {
        let all = small_flock();
        let mut less = all.clone();
        let id = less.missions.remove(0).id;
        let story = |closed: usize| Story {
            closed: vec![id.clone(); closed],
            later: vec![id.clone(); 2 - closed],
        };
        let cuts = |s: &Scene| s.goal.cuts.iter().filter(|c| c.of == id).count();
        // The moments of the story, how many were closed by then, and the cuts one sees: the
        // second one grew from the cut of the first.
        let moments = [(&all, 0, 0), (&less, 1, 1), (&all, 1, 0), (&less, 2, 1)];
        let mut s = scene();
        for (flock, closed, seen) in moments.into_iter().chain(moments.into_iter().rev()) {
            s = s.jump(flock.clone(), &story(closed)).expect("a tree");
            assert_eq!(cuts(&s), seen, "{closed} closed");
        }
        // From the tree of now, where both are closed.
        let mut now = scene();
        for flock in [&less, &all, &less] {
            now.update(flock.clone());
            now.finish();
        }
        assert_eq!(cuts(&now), 1);
        let told = |flock: &Flock, shape: &str, closed: usize| {
            let told = Scene::told((190, 50), flock.clone(), Some(shape), &story(closed));
            told.expect("a tree")
        };
        for (flock, closed, seen) in moments {
            assert_eq!(cuts(&told(flock, &now.shape(), closed)), seen, "{closed}");
        }
        // Had it grown elsewhere, the trunk would have both: the older one is of the first.
        let mut older = now.goal.cuts[0].clone();
        (older.y, older.age) = (older.y - 12., 1);
        now.goal.cuts.insert(0, older.clone());
        let shape = now.shape();
        assert_eq!(cuts(&told(&less, &shape, 2)), 2);
        let first = told(&less, &shape, 1);
        assert_eq!(cuts(&first), 1);
        assert!((first.goal.cuts[0].y - older.y).abs() < 1e-6);
    }

    /// Renamed while its birds fly off, and while its last words wait or are said.
    #[test]
    fn a_closed_mission_takes_its_new_name_for_as_long_as_it_is_seen() {
        for moves in [true, false] {
            let mut flock = small_flock();
            let mut s = scene();
            s.animate(moves);
            let closed = flock.missions[0].id.clone();
            s.leave(&closed, "Off we go!");
            flock.missions.remove(0);
            s.update(flock.clone());
            s.closed_as(&closed, "harbor");
            if moves {
                assert_eq!(s.news(), Some("harbor is closed"));
                let own = |b: &&Bird| b.group == closed && b.rank == Rank::Coordinator;
                assert!(s.birds.iter().filter(own).all(|b| b.name == "harbor"));
            }
            let head = |s: &Scene| s.talk.open().map(|speech| speech.head.clone());
            let step = |s: &mut Scene| if moves { s.tick() } else { s.read_on(1) };
            for _ in 0..200 {
                if head(&s).is_some() {
                    break;
                }
                step(&mut s);
            }
            assert_eq!(head(&s).as_deref(), Some("harbor"));
            // Again, while it is said; an update in between changes nothing.
            s.closed_as(&closed, "pier");
            s.update(flock.clone());
            step(&mut s);
            assert_eq!(head(&s).as_deref(), Some("pier"));
            // Another mission is not called so.
            s.closed_as(&flock.missions[0].id.clone(), "marina");
            assert_eq!(head(&s).as_deref(), Some("pier"));
        }
    }

    /// In a small tree a worker that comes is in the nest at once, even while something else is
    /// shown, and the name over the nest is red as soon as it waits.
    #[test]
    fn who_comes_to_a_nest_is_counted_at_once() {
        let full = crowd();
        let mut less = full.clone();
        let mut new = less.missions[1].workers.pop().expect("a worker");
        let mut s = Scene::new(80, 24, less.clone()).expect("a tree");
        assert!(s.goal.folded);
        let many = |s: &Scene| {
            let brood = s.brood(bird(s, "coord-search")).expect("a nest");
            brood.held.len() + brood.more
        };
        let before = many(&s);
        s.leave("mobile", "");
        run(&mut s, 3);
        new.member.state = State::Working;
        less.missions[1].workers.push(new);
        s.update(less.clone());
        assert!(s.is_playing(), "the other mission is still there");
        assert_eq!(many(&s), before + 1);
        let last = less.missions[1].workers.last_mut().expect("the new one");
        last.member.state = State::Waiting;
        s.update(less);
        let name = |s: &Scene| {
            let all = labels(s).into_iter();
            let mut mine = all.filter(|l| l.bird.is_some_and(|b| b.id == "coord-search"));
            mine.next().map(|l| l.ink)
        };
        assert_eq!(name(&s), Some(hue::RED));
    }

    /// A mission closes, then a worker comes with a change that draws the whole tree again: its name
    /// does not wait for the end of the farewell, and nobody forgets the farewell.
    #[test]
    fn a_name_waits_less_than_a_second_for_a_whole_new_tree() {
        const SECOND: i32 = TICKS as i32;
        let red = |s: &Scene| {
            let mut all = labels(s).into_iter();
            let l = all.find(|l| l.bird.is_some_and(|b| b.id == "search/filters"))?;
            Some(l.ink == hue::RED)
        };
        for (cols, rows) in [(120, 40), (190, 50)] {
            for (after, state) in [0, 1, 10, 30, 50]
                .into_iter()
                .flat_map(|t| [(t, State::Working), (t, State::Waiting)])
            {
                let mut full = small_flock();
                let mut second = full.leads[0].clone();
                (second.id, second.name) = ("night".to_owned(), "nocturne".to_owned());
                let mut flock = full.clone();
                flock.missions[1].workers.remove(1);
                let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
                s.leave("basket", "");
                flock.missions.remove(0);
                s.update(flock);
                run(&mut s, after);

                full.missions.remove(0);
                full.leads.push(second);
                full.missions[0].workers[1].member.state = state;
                assert_eq!(full.missions[0].workers[1].member.id, "search/filters");
                s.update(full.clone());
                // Who is there, in which state, is known at the first frame.
                assert_eq!(birds_of(&s), listed(&full));
                assert_eq!(bird(&s, "search/filters").state, state);
                if state == State::Waiting {
                    assert_eq!(red(&s), Some(true), "{cols}x{rows} after {after}");
                    assert!(!s.is_playing(), "nothing hides who waits");
                    continue;
                }
                assert!(s.show.will_sweep(), "the whole tree is drawn again");
                let mut waited = 0;
                while red(&s).is_none() && waited < 400 {
                    s.tick();
                    waited += 1;
                }
                assert!(
                    waited < SECOND,
                    "{waited} ticks, {cols}x{rows} after {after}"
                );
                // The birds of the closed mission still leave together.
                assert!(!s.parties.is_empty(), "{cols}x{rows} after {after}");
                assert!(s.birds.iter().any(|b| b.parting && b.flight.is_some()));
                run(&mut s, 400);
                assert!(!s.is_playing());
                assert!(s.birds.iter().all(|b| b.in_sight() && !b.teamed));
                assert_eq!(birds_of(&s), listed(&full));
            }
        }
    }

    /// The names written at the feet of a bird that sits where another one has its place.
    fn wrong(s: &Scene) -> Vec<String> {
        let sits = |b: &&Bird| {
            let at = s.posture(b, Plumage::Swallow);
            b.parting && at.is_some_and(|p| !p.look.air)
        };
        let old: Vec<&Bird> = s.birds.iter().filter(sits).collect();
        let at_its_feet = |l: &crate::birds::names::Label<'_>| {
            old.iter().any(|b| {
                let (x, y) = b.home.expect("it sits");
                let (middle, u) = (f64::from(l.x) + f64::from(l.wide()) / 2., b.size.u());
                let below = 2. * f64::from(l.row) - y;
                (middle - x).abs() < 9. * u && (0. ..6. * u + 5.).contains(&below)
            })
        };
        let all = labels(s).into_iter().filter(at_its_feet);
        all.map(|l| l.text).collect()
    }

    /// A mission takes the place of one that was closed, whose birds are still there: no name is under
    /// another bird, and it waits less than a second. Who waits for the person is named at once.
    #[test]
    fn a_name_is_never_under_a_bird_that_leaves() {
        const SECOND: i32 = TICKS as i32;
        let mut late = 0;
        for (cols, rows) in [(80, 24), (120, 40), (190, 50)] {
            for (wait, eggs) in [0, 1, 10, 30]
                .into_iter()
                .flat_map(|t| [(t, false), (t, true)])
            {
                for state in [State::Working, State::Waiting] {
                    let what = format!("{cols}x{rows}, {wait} ticks, eggs {eggs}, {state:?}");
                    let mut flock = missions(3);
                    let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
                    if eggs {
                        for w in &mut flock.missions[0].workers {
                            w.member.state = State::Published;
                        }
                        s.update(flock.clone());
                    }
                    let mut new = flock.missions.remove(0);
                    s.leave(&new.id, "Off we go!");
                    if wait > 0 {
                        s.update(flock.clone());
                        run(&mut s, wait);
                    }
                    (new.id, new.name) = ("harbor".to_owned(), "harbor".to_owned());
                    let chief = new.coordinator.as_mut().expect("one");
                    (chief.id, chief.name) = ("harbor/chief".to_owned(), "harbor".to_owned());
                    chief.state = state;
                    for (n, w) in new.workers.iter_mut().enumerate() {
                        w.member.id = format!("harbor/{n}");
                        w.member.name = format!("pier{n}");
                        w.member.state = State::Working;
                    }
                    flock.missions.push(new);
                    s.update(flock.clone());
                    let named = |s: &Scene| labels(s).iter().any(|l| l.text == "harbor");
                    let mut waited = 0;
                    while !named(&s) && waited < 400 {
                        assert_eq!(wrong(&s), [""; 0], "{what}, after {waited}");
                        s.tick();
                        waited += 1;
                    }
                    assert!(waited < SECOND, "{what}: {waited} ticks");
                    late += waited;
                    if state == State::Waiting {
                        assert_eq!(waited, 0, "{what}");
                    } else {
                        assert!(
                            s.birds.iter().any(|b| b.parting),
                            "{what}: they still leave"
                        );
                    }
                    for t in 0..200 {
                        assert_eq!(wrong(&s), [""; 0], "{what}, tick {t}");
                        s.tick();
                    }
                    run(&mut s, 200);
                    assert!(!s.is_playing(), "{what}");
                    assert_eq!(birds_of(&s), listed(&flock), "{what}");
                }
            }
        }
        assert_ne!(late, 0, "no place was still taken");
    }

    /// The mission that comes has a worker that waits for the person, whether another one was closed some
    /// ticks before or its place was free. Whether the change is played or not, it is said on red at every
    /// frame: by its name, or by the one of its folded team.
    #[test]
    fn who_comes_and_waits_is_said_at_every_frame() {
        let (mut played, mut folded) = (0, 0);
        for (cols, rows) in [(80, 24), (120, 40), (190, 50), (254, 78)] {
            for (wait, led) in [-1, 0, 1, 10, 30]
                .into_iter()
                .flat_map(|t| [(t, true), (t, false)])
            {
                let what = format!("{cols}x{rows}, {wait} ticks, led {led}");
                let mut flock = missions(3);
                let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
                let mut new = flock.missions[0].clone();
                if wait >= 0 {
                    flock.missions.remove(0);
                    s.leave(&new.id, "Off we go!");
                }
                if wait > 0 {
                    s.update(flock.clone());
                    run(&mut s, wait);
                }
                (new.id, new.name) = ("harbor".to_owned(), "harbor".to_owned());
                let chief = new.coordinator.as_mut().expect("one");
                (chief.id, chief.name) = ("harbor/chief".to_owned(), "harbor".to_owned());
                if !led {
                    (new.coordinator, new.led) = (None, false);
                }
                for (n, w) in new.workers.iter_mut().enumerate() {
                    w.member.id = format!("harbor/{n}");
                    w.member.name = format!("pier{n}");
                    w.member.state = State::Working;
                }
                new.workers[1].member.state = State::Waiting;
                flock.missions.push(new);
                s.update(flock);
                for t in 0..200 {
                    let said = labels(&s).iter().any(|l| l.calls && l.ink == hue::RED);
                    assert!(said, "{what}, tick {t}");
                    let there = |b: &Bird| b.id == "harbor/1" && !b.absent;
                    if !s.birds.iter().any(there) {
                        played += 1;
                        folded += i32::from(s.goal.folded);
                    }
                    s.tick();
                }
            }
        }
        assert!(
            played > folded && folded > 0,
            "{played} played, {folded} folded"
        );
    }

    /// However many leave, one after the other: each name of the mission that takes their place waits
    /// less than a second, and none once it calls.
    #[test]
    fn a_large_team_leaves_its_places_within_a_second() {
        let team = |mission: &str| {
            let mut flock = missions(1);
            let one = flock.missions[0].workers[0].clone();
            let worker = |n: usize| {
                let mut w = one.clone();
                w.member.id = format!("{mission}/{n}");
                w.member.name = format!("{mission}{n}");
                w.member.state = State::Working;
                w
            };
            flock.missions[0].workers = (0..14).map(worker).collect();
            (flock.missions[0].id, flock.missions[0].name) = (mission.into(), mission.into());
            let chief = flock.missions[0].coordinator.as_mut().expect("one");
            (chief.id, chief.name) = (format!("{mission}/chief"), mission.into());
            flock
        };
        let mut s = Scene::new(190, 50, team("quay")).expect("a tree");
        s.leave("quay", "Off we go!");
        s.update(team("pier"));
        let mut calls = s.clone();
        let mut end = s.clone();
        end.finish();
        assert!(written(&end).len() > 10);
        let at_first = written(&s).len();
        assert!(at_first < written(&end).len(), "their places are taken");
        for _ in 1..TICKS {
            s.tick();
        }
        assert_eq!(written(&s), written(&end));
        assert!(s.birds.iter().any(|b| b.parting), "they still leave");

        let named = |s: &Scene, id: &str| {
            let all = labels(s);
            all.iter().any(|l| l.bird.is_some_and(|b| b.id == id))
        };
        let mut flock = team("pier");
        let hidden = |w: &&mut Worker| named(&end, &w.member.id) && !named(&calls, &w.member.id);
        let worker = flock.missions[0].workers.iter_mut().find(hidden);
        let worker = worker.expect("one without its name");
        worker.member.state = State::Waiting;
        let id = worker.member.id.clone();
        calls.update(flock);
        assert!(named(&calls, &id));
    }

    /// The daemon may still list the agents of a closed mission, out of it: each keeps its name under
    /// it until they leave, and nothing hurries them.
    #[test]
    fn who_is_about_to_leave_is_named_where_it_sits() {
        for (cols, rows) in [(120, 40), (190, 50)] {
            let mut flock = small_flock();
            let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
            s.leave("basket", "Off we go!");
            on_their_own(&mut flock);
            s.update(flock);
            let mut seen = 0;
            for t in 0..FAREWELL / 2 {
                for l in labels(&s) {
                    let Some(b) = l.bird.filter(|b| b.group == "own") else {
                        continue;
                    };
                    let (x, y) = b.home.expect("a perch");
                    let middle = f64::from(l.x) + f64::from(l.wide()) / 2.;
                    let below = 2. * f64::from(l.row) - y;
                    let near = (middle - x).abs() < 12. * b.size.u() && (0. ..20.).contains(&below);
                    assert!(near, "{cols}x{rows}, tick {t}: {}", l.text);
                    seen += 1;
                }
                assert!(s.parties.is_empty(), "{cols}x{rows}, tick {t}");
                s.tick();
            }
            assert_ne!(seen, 0);
        }
    }

    /// The same for a worker that takes the perch of another, while a closed mission has the stage.
    #[test]
    fn a_worker_is_not_named_under_the_one_it_follows() {
        for (cols, rows) in [(120, 40), (190, 50)] {
            let mut flock = small_flock();
            let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
            for w in &mut flock.missions[0].workers {
                w.member.state = State::Published;
            }
            s.update(flock.clone());
            s.leave("basket", "Off we go!");
            flock.missions.remove(0);
            s.update(flock.clone());
            run(&mut s, 5);
            let next = &mut flock.missions[0].workers[0].member;
            (next.id, next.name) = ("search/quay".to_owned(), "quay".to_owned());
            s.update(flock.clone());
            assert!(labels(&s).iter().all(|l| l.text != "quay"), "it is taken");
            let named = |s: &Scene| labels(s).iter().any(|l| l.text == "quay");
            let mut waited = 0;
            while !named(&s) && waited < 400 {
                s.tick();
                waited += 1;
            }
            assert!(waited < TICKS as i32, "{cols}x{rows}: {waited} ticks");
            assert!(
                !s.parties.is_empty(),
                "the closed mission still leaves in its V"
            );
            run(&mut s, 400);
            assert!(!s.is_playing());
            assert_eq!(birds_of(&s), listed(&flock));
        }
    }

    /// Teams come out of their nests as soon as the birds of a closed mission are gone: its bough does
    /// not go back into a tree that is about to be drawn again.
    #[test]
    fn a_tree_that_opens_again_does_it_at_once() {
        let full = crowd();
        let mut s = Scene::new(120, 40, full.clone()).expect("a tree");
        assert!(s.goal.folded);
        let mut less = full;
        let mut opened = false;
        while let Some(last) = less.missions.pop() {
            s.leave(&last.id, "");
            s.update(less.clone());
            opened = !s.goal.folded;
            let mut kinds = Vec::new();
            let mut flew = false;
            while s.is_playing() {
                s.tick();
                flew |= !s.parties.is_empty();
                if let Some(turn) = s.turn().filter(|t| t.t == 0) {
                    kinds.push(turn.step.clone());
                }
            }
            assert!(flew, "the birds leave in their V");
            if opened {
                let [step] = &kinds[..] else {
                    panic!("{} steps", kinds.len());
                };
                assert!(matches!(step, Step::Again { .. }));
                assert_eq!(s.goal.cuts.len(), 6 - less.missions.len());
                break;
            }
        }
        assert!(opened, "it never had room again");
        assert_eq!(birds_of(&s), listed(&less));
    }

    /// Without animation a drawing costs nothing more when nothing changed, however long ago an egg
    /// opened.
    #[test]
    fn a_still_tree_seats_nobody_again() {
        for (cols, rows) in [(80, 24), (190, 50)] {
            let mut flock = crowd();
            let mut s = Scene::new(cols, rows, flock.clone()).expect("a tree");
            run(&mut s, 5_000);
            flock.missions[0].workers[0].member.state = State::Published;
            s.update(flock);
            s.animate(false);
            let settled = s.settled;
            s.animate(false);
            assert_eq!(s.settled, settled, "{cols}x{rows}");
        }
    }

    /// The missions closed later are there, on the sides they have now, and left no cut.
    #[test]
    fn a_jump_back_takes_the_cuts_away() {
        let mut s = scene();
        let all = small_flock();
        let mut less = all.clone();
        let closed = less.missions.remove(0).id;
        s.update(less);
        s.finish();
        assert_eq!(s.goal.cuts.len(), 1);
        let story = Story {
            later: vec![closed],
            ..Story::default()
        };
        let back = s.jump(all, &story).expect("a tree");
        assert!(back.goal.cuts.is_empty() && !back.is_playing());
        for b in &s.birds {
            assert_eq!(bird(&back, &b.id).side, b.side, "{}", b.id);
        }
    }

    #[test]
    fn a_sleeper_wakes_while_somebody_speaks_to_it() {
        let mut flock = small_flock();
        flock.leads[0].state = State::Resting;
        let lead = flock.leads[0].id.clone();
        let mut s = Scene::new(120, 40, flock).expect("a tree");
        let pose = |s: &Scene| s.look(bird(s, &lead), Plumage::Swallow).pose;
        assert_eq!(pose(&s), Pose::Sleep);
        s.message("coord-basket", &lead, "Ready.");
        let awake = (0..100).filter(|_| {
            s.tick();
            let look = s.look(bird(&s, &lead), Plumage::Swallow);
            look.pose == Pose::Sit && look.coat == bird(&s, &lead).coat
        });
        assert!(awake.count() >= 30);
        assert_eq!(pose(&s), Pose::Sleep, "then it sleeps again");
    }

    #[test]
    fn at_work_upright_or_in_the_nest_and_merged_work_makes_proud() {
        let mut s = scene();
        let id = s.birds.iter().find(|b| b.state == State::Working);
        let id = id.expect("one at work").id.clone();
        for plumage in Plumage::ALL {
            for _ in 0..40 {
                s.tick();
                let pose = s.look(bird(&s, &id), plumage).pose;
                assert!(matches!(pose, Pose::Sit | Pose::Peck), "{pose:?}");
            }
        }
        let i = s.find(&id).expect("there");
        s.birds[i].state = State::Published;
        assert_eq!(s.look(bird(&s, &id), Plumage::Swallow).pose, Pose::Proud);
    }

    /// Where there is room, the last words of a mission hide nobody who leaves with it.
    #[test]
    fn the_farewell_hides_nobody_who_leaves() {
        for (cols, rows) in [(120, 40), (190, 50)] {
            let mut s = Scene::new(cols, rows, small_flock()).expect("a tree");
            let mut less = small_flock();
            less.missions.remove(0);
            s.leave("basket", "Everything is in main. Off we go!");
            s.update(less);
            run(&mut s, 3);
            let bubble = Bubble::new(&s, &s.said().expect("said"), None).expect("a place");
            let leaving: Vec<P> = s
                .birds
                .iter()
                .filter(|b| b.parting)
                .filter_map(|b| s.flyer_at(b))
                .collect();
            assert_ne!(leaving.len(), 0);
            for (x, y) in leaving {
                // The middle of the bird, over its feet.
                let (col, row) = (x as i32, (y / 2.) as i32 - 2);
                assert!(!bubble.at.holds(col, row), "{cols}x{rows}: {col},{row}");
            }
        }
    }

    /// The eggs of a mission that closes with its merge: each opens once, then there is confetti.
    #[test]
    fn confetti_wait_for_the_egg_to_open() {
        let mut flock = small_flock();
        for w in &mut flock.missions[0].workers {
            w.member.state = State::Finished;
        }
        let mut s = Scene::new(120, 40, flock.clone()).expect("a tree");
        for w in &mut flock.missions[0].workers {
            w.member.state = State::Published;
        }
        s.update(flock.clone());
        s.leave("basket", "Bye.");
        flock.missions.remove(0);
        s.update(flock);
        for t in 1..OPENS {
            s.tick();
            assert!(s.papers.is_empty(), "tick {t}: no egg is open");
        }
        run(&mut s, 2);
        assert!(!s.papers.is_empty());
    }

    /// At 80 columns a bubble takes the whole width: the last words wait for the eggs. Without an egg
    /// they are said at once, and a key says them at once too.
    #[test]
    fn the_last_words_do_not_cover_an_egg_that_opens() {
        let closing = |merged: bool| {
            let mut flock = missions(2);
            let closed = flock.missions[0].id.clone();
            for w in &mut flock.missions[0].workers {
                w.member.state = State::Finished;
            }
            let mut s = Scene::new(80, 24, flock.clone()).expect("a tree");
            if merged {
                for w in &mut flock.missions[0].workers {
                    w.member.state = State::Published;
                }
                s.update(flock.clone());
            }
            s.leave(&closed, "Off we go!");
            flock.missions.remove(0);
            s.update(flock);
            s
        };
        let said = |s: &Scene| s.said().map(|b| b.text.to_owned());
        let words = Some("Off we go!".to_owned());

        let mut s = closing(true);
        for t in 1..OPENS {
            s.tick();
            assert_eq!(said(&s), None, "tick {t}: no egg is open");
        }
        run(&mut s, TOGETHER + 2);
        assert_eq!(said(&s), words);
        assert!(s.birds.iter().any(|b| b.parting), "before they leave");

        let mut s = closing(false);
        s.tick();
        assert_eq!(said(&s), words);

        let mut s = closing(true);
        run(&mut s, 3);
        s.finish();
        s.tick();
        assert_eq!(said(&s), words, "a key hides no word");
    }

    #[test]
    fn the_last_words_leave_the_sky_to_the_v_once_read() {
        let story = "The search answers at once, even on a slow network. ".repeat(4);
        for (words, eggs) in [
            ("Basket is closed. Off we go!", true),
            (&*story, true),
            ("Bye.", false),
        ] {
            let mut flock = missions(2);
            let closed = flock.missions[0].id.clone();
            let mut s = Scene::new(80, 24, flock.clone()).expect("a tree");
            if eggs {
                for w in &mut flock.missions[0].workers {
                    w.member.state = State::Published;
                }
                s.update(flock.clone());
            }
            s.leave(&closed, words);
            flock.missions.remove(0);
            s.update(flock);
            let (mut shown, mut flown) = (0, 0);
            for _ in 0..200 {
                s.tick();
                shown += i32::from(s.said().is_some());
                flown += i32::from(s.said().is_some() && !s.parties.is_empty());
            }
            let letters = words.trim().chars().count() as i32;
            assert!(shown >= letters / 2, "{words}: {shown}");
            if letters < 40 {
                assert!(flown <= 5, "{words}: {flown}");
            }
        }
    }

    #[test]
    fn eggs_open_one_after_the_other_within_a_second() {
        for many in [1, 2, 3, 6, 14] {
            let mut flock = missions(1);
            let one = flock.missions[0].workers[0].clone();
            let egg = |n: usize| {
                let mut w = one.clone();
                w.member.id = format!("w{n}");
                w.member.name = format!("part{n}");
                w.member.state = State::Finished;
                w
            };
            flock.missions[0].workers = (0..many).map(egg).collect();
            let closed = flock.missions[0].id.clone();
            let mut s = Scene::new(190, 50, flock.clone()).expect("a tree");
            for w in &mut flock.missions[0].workers {
                w.member.state = State::Published;
            }
            s.update(flock.clone());
            let mut opened: Vec<i32> = s.birds.iter().filter_map(|b| b.hatching).collect();
            opened.retain(|t| *t != LONG_AGO);
            assert_eq!(opened.len(), many);
            s.leave(&closed, "Off we go!");
            flock.missions.clear();
            s.update(flock);
            opened.sort_unstable();
            let last = opened[many - 1] - s.now;
            assert_eq!(opened[0], s.now);
            assert!(last <= TOGETHER, "{many} eggs: {last}");
            opened.dedup();
            assert!(opened.len() >= many.min(6), "{many} eggs: {opened:?}");
            run(&mut s, OPENS + last - 1);
            assert!(s.said().is_none(), "{many} eggs: the last one is not open");
            run(&mut s, 2);
            assert!(s.said().is_some(), "{many} eggs");
        }
    }

    #[test]
    fn without_animation_everybody_is_there_at_once() {
        let mut s = scene();
        s.animate(false);
        for flock in changes() {
            s.leave(&flock.missions[0].id.clone(), "Bye.");
            s.update(flock);
            assert!(!s.is_playing() && s.birds.iter().all(|b| !b.absent && !b.parting));
            assert_eq!(s.plan, s.last);
        }
    }
}
