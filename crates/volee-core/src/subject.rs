//! Whether a new launch has the subject of an open mission (ADR 0093). Pure:
//! facts in, answer out. No model is asked and no disk is read.
//!
//! Every text of a side is compared alone, and is its short line: the words of
//! sixty actions put together, or those of a whole task, would look like
//! everything. What is equal is the same subject; what
//! is only alike is unsure, and each answer says the fact it rests on.

mod read;
mod tables;
#[cfg(test)]
mod tests;

use std::fmt;
use std::time::Duration;

use crate::named::same;
use read::{Ground, Text, Words};

/// The named values of ADR 0093.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Values {
    /// How many subject words in common make two texts alike (D1).
    pub words_in_common: usize,
    /// How many are enough when one of them is in the name of the mission: the
    /// name says what it is about.
    pub words_with_name: usize,
    /// How many levels of folders are areas.
    pub area_depth: usize,
    /// How long a launch that was refused is judged on its refused words too.
    /// [`judge`] reads no clock: it is for the caller, which adds those words.
    pub reworded_within: Duration,
}

impl Default for Values {
    fn default() -> Self {
        Self {
            words_in_common: 3,
            words_with_name: 2,
            area_depth: 2,
            reworded_within: Duration::from_secs(30 * 60),
        }
    }
}

/// One action of a mission.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Action {
    /// Its number in the mission.
    pub number: u32,
    /// What it asks for, in its short line: never the whole task.
    pub goal: String,
}

/// What is known of a launch, or of a mission.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Side {
    /// The main checkout of its repository.
    pub repository: String,
    /// Its name. Empty when it has none yet.
    pub name: String,
    /// The other names it was shown with.
    pub shown: Vec<String>,
    /// Its objective, in its short line: for a launch, what is asked. Never the
    /// whole task, which says how to work in the words of every other one.
    pub objective: String,
    /// Its actions, without the dropped ones.
    pub actions: Vec<Action>,
    /// The files its branch changed, from the root of the repository.
    pub changed: Vec<String>,
}

/// A mission that the launch is compared with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mission {
    /// What is known of it.
    pub side: Side,
    /// Nothing asked is left and its branch is in the base: it is no candidate,
    /// and is only named.
    pub finished: bool,
}

/// What an answer rests on, as ADR 0093 numbers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// S1: both are about this issue or pull request.
    SameNumber(u32),
    /// S2: the same words, in the same order.
    SameWords(String),
    /// S3: the same stem and the same subject words, which are these.
    SameSubject(Vec<String>),
    /// V: each names areas, and none is common.
    OtherAreas {
        /// The words of the launch that name one.
        launch: Vec<String>,
        /// The words of the mission that name one.
        mission: Vec<String>,
    },
    /// D1: these subject words are in common.
    WordsInCommon(Vec<String>),
    /// D2: one side is only about these areas, and the other touches one.
    Area {
        /// The words that name them.
        words: Vec<String>,
        /// The file the other side writes or changed there; `None` when it
        /// names the area.
        path: Option<String>,
    },
    /// D3: this path is written by one, and written or changed by the other.
    Path(String),
    /// D4: the stem of one name holds the other one, which is this.
    StemHeld(Vec<String>),
    /// D5: one names the other, by this name.
    Named(String),
    /// D5: this number is in both, among several or as a landmark.
    Landmark(u32),
}

/// What a fact gives alone. The order is the one that decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    /// One subject.
    Same,
    /// Only alike.
    Unsure,
    /// Two subjects.
    Other,
}

impl Fact {
    /// Its number in ADR 0093.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::SameNumber(_) => "S1",
            Self::SameWords(_) => "S2",
            Self::SameSubject(_) => "S3",
            Self::OtherAreas { .. } => "V",
            Self::WordsInCommon(_) => "D1",
            Self::Area { .. } => "D2",
            Self::Path(_) => "D3",
            Self::StemHeld(_) => "D4",
            Self::Named(_) | Self::Landmark(_) => "D5",
        }
    }

    /// What it gives alone.
    #[must_use]
    pub const fn weight(&self) -> Weight {
        match self {
            Self::SameNumber(_) | Self::SameWords(_) | Self::SameSubject(_) => Weight::Same,
            Self::OtherAreas { .. } => Weight::Other,
            _ => Weight::Unsure,
        }
    }
}

impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SameNumber(number) => write!(f, "both are about #{number}"),
            Self::SameWords(_) => write!(f, "the same words"),
            Self::SameSubject(words) => write!(f, "same subject ({})", words.join(", ")),
            Self::OtherAreas { launch, mission } => {
                let (launch, mission) = (launch.join(", "), mission.join(", "));
                write!(f, "other places ({launch}, and {mission})")
            }
            Self::WordsInCommon(words) => write!(f, "words in common ({})", words.join(", ")),
            Self::Area { words, path } => {
                write!(f, "the same place ({}", words.join(", "))?;
                match path {
                    Some(path) => write!(f, ": {path})"),
                    None => write!(f, ")"),
                }
            }
            Self::Path(path) => write!(f, "the same path ({path})"),
            Self::StemHeld(words) => write!(f, "names that are alike ({})", words.join(", ")),
            Self::Named(name) => write!(f, "{name} is named"),
            Self::Landmark(number) => write!(f, "#{number} is named in both"),
        }
    }
}

/// Which part of a side a fact was found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// One of its names.
    Name,
    /// Its objective.
    Objective,
    /// The action of this number.
    Action(u32),
    /// The files its branch changed.
    Branch,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name => write!(f, "its name"),
            Self::Objective => write!(f, "its objective"),
            Self::Action(number) => write!(f, "action {number}"),
            Self::Branch => write!(f, "its branch"),
        }
    }
}

/// One fact, and where it is on each side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The fact.
    pub fact: Fact,
    /// Where it is in the launch.
    pub launch: Place,
    /// Where it is in the mission: which action matched.
    pub mission: Place,
}

/// A mission, and what was found in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    /// Its place in the list that was given.
    pub index: usize,
    /// Its name.
    pub name: String,
    /// What decides.
    pub decides: Found,
    /// The other facts that were found, one for each text at most, the
    /// strongest first: a mission that looks like everything has many.
    pub also: Vec<Found>,
}

impl fmt::Display for Match {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Found { fact, mission, .. } = &self.decides;
        write!(f, "{}, {mission}: {fact}", self.name)
    }
}

/// What the rule says of a launch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// It has the subject of this mission.
    Same(Match),
    /// It may have the subject of these, or it has the one of several.
    Unsure(Vec<Match>),
    /// It has a subject of its own. With the missions that were set apart by a
    /// fact; the ones it has nothing in common with are not there.
    Other(Vec<Match>),
}

/// The answer, and the finished missions that had the subject.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    /// The answer, against the open missions.
    pub answer: Answer,
    /// The finished ones that are the same or alike: to name, never to join.
    pub finished: Vec<Match>,
}

impl fmt::Display for Judged {
    /// One line to show.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |matches: &[Match]| {
            let lines: Vec<String> = matches.iter().map(Match::to_string).collect();
            lines.join("; ")
        };
        match &self.answer {
            Answer::Same(one) => write!(f, "same: {one}")?,
            Answer::Unsure(several) => write!(f, "unsure: {}", list(several))?,
            Answer::Other(apart) if apart.is_empty() => write!(f, "other: nothing in common")?,
            Answer::Other(apart) => write!(f, "other: {}", list(apart))?,
        }
        if !self.finished.is_empty() {
            write!(f, " (finished: {})", list(&self.finished))?;
        }
        Ok(())
    }
}

/// Whether `launch` has the subject of one of `missions`. `areas` are the
/// folders of its repository, from its root.
#[must_use]
pub fn judge(launch: &Side, missions: &[Mission], areas: &[String], values: &Values) -> Judged {
    let ground = Ground::new(&launch.repository, areas, values.area_depth);
    let heard = Heard::new(launch, &ground);
    let (mut same, mut unsure, mut other, mut finished) = (vec![], vec![], vec![], vec![]);
    for (index, mission) in missions.iter().enumerate() {
        if mission.side.repository != launch.repository {
            continue;
        }
        let pair = Pair {
            launch: &heard,
            mission: &Heard::new(&mission.side, &ground),
            ground: &ground,
            values,
        };
        let mut found = pair.found();
        // Stable: of two equal facts, the objective comes before the actions.
        found.sort_by_key(|found| (found.fact.weight(), found.fact.code()));
        if let Some(first) = found.first().map(|found| found.fact.weight()) {
            // What sets one action apart says nothing when another is alike.
            found.retain(|found| first == Weight::Other || found.fact.weight() != Weight::Other);
            let matched = Match {
                index,
                name: mission.side.name.clone(),
                decides: found.remove(0),
                also: found,
            };
            match first {
                Weight::Other if mission.finished => {}
                _ if mission.finished => finished.push(matched),
                Weight::Same => same.push(matched),
                Weight::Unsure => unsure.push(matched),
                Weight::Other => other.push(matched),
            }
        }
    }
    let answer = match same.len() {
        1 => Answer::Same(same.remove(0)),
        0 if unsure.is_empty() => Answer::Other(other),
        0 => Answer::Unsure(unsure),
        _ => Answer::Unsure(same),
    };
    Judged { answer, finished }
}

/// A side, read.
struct Heard<'a> {
    /// Each name, with its stem.
    names: Vec<(&'a str, Words)>,
    objective: Text,
    actions: Vec<(u32, Text)>,
    changed: &'a [String],
}

impl<'a> Heard<'a> {
    fn new(side: &'a Side, ground: &Ground) -> Self {
        let names = std::iter::once(&side.name).chain(&side.shown);
        let actions = side.actions.iter();
        Self {
            names: names
                .filter(|name| !name.is_empty())
                .map(|name| (name.as_str(), ground.stem(name)))
                .collect(),
            objective: Text::read(&side.objective, ground),
            actions: actions
                .map(|action| (action.number, Text::read(&action.goal, ground)))
                .collect(),
            changed: &side.changed,
        }
    }

    fn texts(&self) -> impl Iterator<Item = (Place, &Text)> {
        let actions = self.actions.iter();
        std::iter::once((Place::Objective, &self.objective))
            .chain(actions.map(|(number, text)| (Place::Action(*number), text)))
    }
}

/// A launch beside one mission.
struct Pair<'a> {
    launch: &'a Heard<'a>,
    mission: &'a Heard<'a>,
    ground: &'a Ground,
    values: &'a Values,
}

impl Pair<'_> {
    /// At most one fact for two texts, then what is of the whole mission: its
    /// names and its branch.
    fn found(&self) -> Vec<Found> {
        let mut found = Vec::new();
        let mut add = |fact: Option<Fact>, launch, mission| {
            found.extend(fact.map(|fact| Found {
                fact,
                launch,
                mission,
            }));
        };
        let (launch, mission) = (self.launch, self.mission);
        for (place, text) in launch.texts() {
            for (there, other) in mission.texts() {
                add(self.texts(text, other), place, there);
            }
            // V comes before what follows: here, beside its objective.
            if self.apart(text, &mission.objective).is_none() {
                add(self.branch(text, mission.changed), place, Place::Branch);
                add(named(text, mission), place, Place::Name);
            }
        }
        for (there, text) in mission.texts() {
            if self.apart(&launch.objective, text).is_none() {
                add(self.branch(text, launch.changed), Place::Branch, there);
                add(named(text, launch), Place::Name, there);
            }
        }
        if self.apart(&launch.objective, &mission.objective).is_none() {
            add(self.stems(), Place::Name, Place::Name);
        }
        found
    }

    /// The first fact of the rule between two texts.
    fn texts(&self, launch: &Text, mission: &Text) -> Option<Fact> {
        // Two files are two works, even for one issue: unsure at most.
        let places_differ = launch.paths_differ(mission);
        if let (Some(one), Some(other)) = (launch.about(), mission.about())
            && one == other
            && !places_differ
        {
            return Some(Fact::SameNumber(one));
        }
        // The end of a line that was cut is not known: it is never equal.
        let whole = !launch.cut && !mission.cut;
        if whole && !launch.all.is_empty() && launch.all == mission.all {
            return Some(Fact::SameWords(launch.raw.clone()));
        }
        // The numbers are no subject words, so they are asked here. S2 needs
        // nothing: they are among the words it compares.
        let equal = whole
            && launch.words.keys().eq(mission.words.keys())
            && !launch.counts_differ(mission)
            && !places_differ;
        let place = |key: &String| !self.ground.named_by(key).is_empty();
        if equal && !launch.words.keys().all(place) && self.one_stem() {
            return Some(Fact::SameSubject(written(&launch.words)));
        }
        let first = self.apart(launch, mission);
        let first = first.or_else(|| self.in_common(&launch.words, &mission.words));
        let first = first.or_else(|| self.area(launch, mission));
        let first = first.or_else(|| self.area(mission, launch));
        let first = first.or_else(|| {
            let mut paths = launch.paths.iter();
            let path = paths.find(|path| mission.paths.iter().any(|other| same(path, other)))?;
            Some(Fact::Path(path.clone()))
        });
        first.or_else(|| {
            let (one, other) = (launch.numbers(), mission.numbers());
            one.intersection(&other).next().copied().map(Fact::Landmark)
        })
    }

    /// V: both name areas, and none is common.
    fn apart(&self, launch: &Text, mission: &Text) -> Option<Fact> {
        let common = launch.areas.iter().any(|(_, one)| {
            let mut areas = mission.areas.iter();
            areas.any(|(_, other)| self.ground.meet(one, other))
        });
        let both = !launch.areas.is_empty() && !mission.areas.is_empty();
        (both && !common).then(|| Fact::OtherAreas {
            launch: area_words(launch),
            mission: area_words(mission),
        })
    }

    /// D1: enough words in common, or all those of one side. Any two tasks
    /// share two words: they count when the name of the mission has one.
    fn in_common(&self, launch: &Words, mission: &Words) -> Option<Fact> {
        let common = launch.iter().filter(|(key, _)| mission.contains_key(*key));
        let common: Words = common.map(|(k, v)| (k.clone(), v.clone())).collect();
        let all = common.len() == launch.len() || common.len() == mission.len();
        let mut names = self.mission.names.iter();
        let in_name = names.any(|(_, stem)| common.keys().any(|key| stem.contains_key(key)));
        let needed = if in_name {
            self.values.words_with_name
        } else {
            self.values.words_in_common
        };
        let enough = all || common.len() >= needed;
        (!common.is_empty() && enough).then(|| Fact::WordsInCommon(written(&common)))
    }

    /// Whether `text` is about areas and nothing else.
    fn only_areas(&self, text: &Text) -> bool {
        let mut keys = text.words.keys();
        !text.words.is_empty() && keys.all(|key| !self.ground.named_by(key).is_empty())
    }

    /// D2, in the words: `one` is only about areas, and `other` names one of
    /// them, by a word or by a path.
    fn area(&self, one: &Text, other: &Text) -> Option<Fact> {
        if !self.only_areas(one) {
            return None;
        }
        let named = one.areas.iter().any(|(_, area)| {
            let mut areas = other.areas.iter();
            areas.any(|(_, there)| self.ground.meet(area, there))
        });
        if named {
            return Some(Fact::Area {
                words: area_words(one),
                path: None,
            });
        }
        self.touched(one, &other.paths)
    }

    fn touched(&self, text: &Text, paths: &[String]) -> Option<Fact> {
        let mut paths = paths.iter();
        let path = paths.find(|path| {
            let mut areas = text.areas.iter();
            areas.any(|(_, area)| self.ground.holds(area, path))
        })?;
        Some(Fact::Area {
            words: area_words(text),
            path: Some(path.clone()),
        })
    }

    /// D2 and D3, in the files that the branch of the other side changed.
    fn branch(&self, text: &Text, changed: &[String]) -> Option<Fact> {
        let area = self.only_areas(text).then(|| self.touched(text, changed));
        area.flatten().or_else(|| {
            let mut paths = text.paths.iter();
            let path = paths.find(|path| changed.iter().any(|other| same(path, other)))?;
            Some(Fact::Path(path.clone()))
        })
    }

    /// Each stem of the launch beside each one of the mission. A name of work
    /// words only has none.
    fn stem_pairs(&self) -> Vec<(&Words, &Words)> {
        let mut pairs = Vec::new();
        for (_, one) in &self.launch.names {
            for (_, other) in &self.mission.names {
                if !one.is_empty() && !other.is_empty() {
                    pairs.push((one, other));
                }
            }
        }
        pairs
    }

    fn one_stem(&self) -> bool {
        self.stem_pairs()
            .iter()
            .any(|(one, other)| one.keys().eq(other.keys()))
    }

    /// D4: a stem that holds the other one.
    fn stems(&self) -> Option<Fact> {
        let holds = |one: &Words, other: &Words| other.keys().all(|key| one.contains_key(key));
        self.stem_pairs().into_iter().find_map(|(one, other)| {
            let held = if holds(one, other) {
                other
            } else if holds(other, one) {
                one
            } else {
                return None;
            };
            Some(Fact::StemHeld(written(held)))
        })
    }
}

/// D5: `text` writes a name of `side`.
fn named(text: &Text, side: &Heard<'_>) -> Option<Fact> {
    let (name, _) = side.names.iter().find(|(name, _)| text.names(name))?;
    Some(Fact::Named((*name).to_owned()))
}

fn written(words: &Words) -> Vec<String> {
    words.values().cloned().collect()
}

/// The words of `text` that name an area, each once.
fn area_words(text: &Text) -> Vec<String> {
    let mut words: Vec<String> = text.areas.iter().map(|(word, _)| word.clone()).collect();
    words.dedup();
    words
}
