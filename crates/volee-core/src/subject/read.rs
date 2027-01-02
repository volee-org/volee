//! One text, read for the rule: its words, its subject words, the numbers it
//! names, the paths it writes and the areas its words name.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::tables::{BETWEEN, GRAMMAR, LANDMARKS, NUMBERS, PAIRS, SITE, VERBS, WORK};
use crate::named::paths_in;
use crate::plain::{EMPTY, words_of};

/// The subject words of a text: what each is compared by, and how it is written.
pub(super) type Words = BTreeMap<String, String>;

/// A place of the repository that a word names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Area {
    /// The fixed family: the site, its documents and what shows the product.
    Site,
    /// A folder.
    Folder(String),
}

/// What a word is compared by: no plural, and one word for a French and
/// English pair. Never shown: it may lose its last letters.
fn key(word: &str) -> String {
    let word = bare_form(word);
    PAIRS
        .iter()
        .find(|(french, _)| bare_form(french) == word)
        .map_or(word, |(_, english)| bare_form(english))
}

fn bare_form(word: &str) -> String {
    let mut word = word;
    if word.len() > 3 && !word.ends_with("ss") {
        word = word.strip_suffix('s').unwrap_or(word);
    }
    // `queries` and `query`, `boxes` and `box`: the same end on both.
    if let Some(start) = word.strip_suffix("ie").filter(|start| start.len() > 1) {
        return format!("{start}y");
    }
    if ["che", "she", "sse", "xe"]
        .iter()
        .any(|end| word.ends_with(end))
    {
        word = word.strip_suffix('e').unwrap_or(word);
    }
    word.to_owned()
}

/// The number that `word` is, written one way: `093`, `v93` and `93` are one.
fn number_of(word: &str) -> Option<&str> {
    let digits = word.strip_prefix('v').unwrap_or(word);
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        let short = digits.trim_start_matches('0');
        return Some(if short.is_empty() { "0" } else { short });
    }
    let mut letters = NUMBERS.iter();
    let (_, number) = letters.find(|(letters, _)| *letters == word)?;
    Some(number)
}

/// What the repository says to the words: its name and its folders.
#[derive(Debug)]
pub(super) struct Ground {
    /// The words of its name: they say nothing in it.
    name: Vec<String>,
    /// The last word of each folder, as it is compared, and the folder.
    folders: Vec<(String, String)>,
    depth: usize,
}

impl Ground {
    /// Of the `repository` at this path, whose folders are `areas`: those that
    /// are deeper than `depth` name nothing.
    pub(super) fn new(repository: &str, areas: &[String], depth: usize) -> Self {
        let name = Path::new(repository).file_name();
        let folders = areas.iter().filter_map(|area| {
            let area = area.trim_start_matches("./").trim_matches('/');
            let (_, last) = area.rsplit_once('/').unwrap_or(("", area));
            let word = words_of(last).pop()?;
            (area.split('/').count() <= depth).then(|| (key(&word), area.to_owned()))
        });
        Self {
            name: name.map_or_else(Vec::new, |name| words_of(&name.to_string_lossy())),
            folders: folders.collect(),
            depth,
        }
    }

    /// The subject words among `words`.
    fn subject(&self, words: &[String]) -> Words {
        let mut kept = Words::new();
        let mut rest = words;
        while let Some((word, after)) = rest.split_first() {
            if !self.name.is_empty() && rest.starts_with(&self.name) {
                rest = &rest[self.name.len()..];
                continue;
            }
            rest = after;
            let listed = [EMPTY, GRAMMAR, WORK, VERBS]
                .iter()
                .any(|list| list.contains(&word.as_str()));
            let letter = word.len() == 1;
            if !listed && !letter && number_of(word).is_none() {
                kept.entry(key(word)).or_insert_with(|| word.clone());
            }
        }
        kept
    }

    /// The stem of a name: its subject words.
    pub(super) fn stem(&self, name: &str) -> Words {
        self.subject(&words_of(name))
    }

    /// The areas that the word compared by `key` names.
    pub(super) fn named_by(&self, key: &str) -> Vec<Area> {
        if SITE.contains(&key) {
            return vec![Area::Site];
        }
        self.folders
            .iter()
            .filter(|(word, _)| word == key)
            .map(|(_, folder)| Area::Folder(folder.clone()))
            .collect()
    }

    /// Whether the file or folder `path` is in `area`.
    pub(super) fn holds(&self, area: &Area, path: &str) -> bool {
        match area {
            Area::Folder(folder) => Path::new(path).starts_with(folder),
            Area::Site => path.split('/').take(self.depth).any(|part| {
                let stem = Path::new(part).file_stem().unwrap_or_default();
                words_of(&stem.to_string_lossy())
                    .last()
                    .is_some_and(|word| SITE.contains(&key(word).as_str()))
            }),
        }
    }

    /// Whether two areas are one, or one holds the other.
    pub(super) fn meet(&self, one: &Area, other: &Area) -> bool {
        match (one, other) {
            (Area::Site, Area::Site) => true,
            (area, Area::Folder(folder)) if self.holds(area, folder) => true,
            (Area::Folder(folder), area) => self.holds(area, folder),
            (Area::Site, Area::Folder(_)) => false,
        }
    }
}

/// An issue or a pull request that a text names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Number {
    number: u32,
    /// It is named to say when or how, not what.
    landmark: bool,
}

/// One text of a side.
#[derive(Debug, Default)]
pub(super) struct Text {
    /// As it is written.
    pub(super) raw: String,
    /// It ends with `…`: volee cut it to one short line.
    pub(super) cut: bool,
    /// Every word, in order.
    pub(super) all: Vec<String>,
    /// Its subject words.
    pub(super) words: Words,
    /// The areas its words name, with the word.
    pub(super) areas: Vec<(String, Area)>,
    /// The paths it writes.
    pub(super) paths: Vec<String>,
    numbers: Vec<Number>,
    /// Every number it says, an issue or not: `0.33.0` is one. No subject
    /// word, but two texts that say different ones are not equal.
    counts: BTreeSet<String>,
}

impl Text {
    pub(super) fn read(raw: &str, ground: &Ground) -> Self {
        // A path, an address and a number are read as what they are: their
        // letters are no words of the subject.
        let mut words: Vec<String> = Vec::new();
        let mut numbers = Vec::new();
        let mut counts = BTreeSet::new();
        for token in raw.split_whitespace() {
            if let Some(number) = number_in(token, &words, &ground.name) {
                let before = words.iter().rev();
                let mut before = before.skip_while(|word| BETWEEN.contains(&word.as_str()));
                let landmark = before
                    .next()
                    .is_some_and(|word| LANDMARKS.contains(&word.as_str()));
                // `pull request #12`: two words that say what the number is.
                if words.ends_with(&["pull".to_owned(), "request".to_owned()]) {
                    words.truncate(words.len() - 2);
                }
                numbers.push(Number { number, landmark });
                counts.insert(number.to_string());
            } else if !token.contains("://") && paths_in(token).is_empty() {
                let spoken = words_of(token);
                let said: Vec<&str> = spoken.iter().filter_map(|word| number_of(word)).collect();
                if !said.is_empty() {
                    counts.insert(said.join("."));
                }
                words.extend(spoken);
            }
        }
        let words = ground.subject(&words);
        let areas = words.iter().flat_map(|(key, written)| {
            let named = ground.named_by(key).into_iter();
            named.map(|area| (written.clone(), area))
        });
        Self {
            raw: raw.to_owned(),
            cut: raw.trim_end().ends_with('…'),
            all: words_of(raw),
            areas: areas.collect(),
            words,
            paths: paths_in(raw),
            numbers,
            counts,
        }
    }

    /// Whether both say numbers, and not the same ones: `ADR 93` and `ADR 94`.
    pub(super) fn counts_differ(&self, other: &Self) -> bool {
        !self.counts.is_empty() && !other.counts.is_empty() && self.counts != other.counts
    }

    /// Whether both write paths, and not the same ones: a file named without
    /// its folder is the one that ends so, a folder is not the file it holds.
    pub(super) fn paths_differ(&self, other: &Self) -> bool {
        let one = |a: &str, b: &str| Path::new(a).ends_with(b) || Path::new(b).ends_with(a);
        let all_in = |some: &[String], others: &[String]| {
            let mut some = some.iter();
            some.all(|path| others.iter().any(|other| one(path, other)))
        };
        let both = !self.paths.is_empty() && !other.paths.is_empty();
        both && !(all_in(&self.paths, &other.paths) && all_in(&other.paths, &self.paths))
    }

    /// Every number it names.
    pub(super) fn numbers(&self) -> BTreeSet<u32> {
        self.numbers.iter().map(|named| named.number).collect()
    }

    /// The one issue or pull request it is about.
    pub(super) fn about(&self) -> Option<u32> {
        let (first, rest) = self.numbers.split_first()?;
        let one = rest.iter().all(|other| other.number == first.number);
        let landmark = self.numbers.iter().all(|named| named.landmark);
        (one && !landmark).then_some(first.number)
    }

    /// Whether it writes the name of a mission. A name of one word is also a
    /// word: it counts after `mission`, or before the number of an action.
    pub(super) fn names(&self, mission: &str) -> bool {
        let mission = mission.to_lowercase();
        let raw = self.raw.to_lowercase();
        let part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '/' | '.');
        let mut announced = false;
        for token in raw.split(|c| !part(c)).filter(|token| !token.is_empty()) {
            let token = token.trim_matches(['.', '/']);
            let (token, branch) = match token.strip_prefix("mission/") {
                Some(name) => (name, true),
                None => (token, false),
            };
            let (name, action) = match token.rsplit_once('/') {
                Some((name, number)) if number.parse::<u32>().is_ok() => (name, true),
                _ => (token, false),
            };
            let several = name.contains(['-', '_']);
            if name == mission && (several || action || branch || announced) {
                return true;
            }
            announced = token == "mission";
        }
        false
    }
}

/// The issue or pull request of this repository that `token` names, after the
/// words `before`: `#12`, `name#12`, `issue 12`, or its address. The number of
/// an action of a mission is none.
fn number_in(token: &str, before: &[String], repository: &[String]) -> Option<u32> {
    let here = |name: &str| words_of(name) == repository;
    let parse = |digits: &str| {
        let fits = (1..=6).contains(&digits.len()) && !digits.starts_with('0');
        fits.then(|| digits.parse::<u32>().ok()).flatten()
    };
    let digits = |text: &str| {
        let end = text.find(|c: char| !c.is_ascii_digit());
        let (digits, rest) = text.split_at(end.unwrap_or(text.len()));
        // `#12b` and `1.2` are no numbers; `#12's` and `#12).` are.
        let goes_on = rest.trim_start_matches(['.', ',']).chars().next();
        let ends = goes_on.is_none_or(|c| !c.is_alphanumeric());
        ends.then(|| parse(digits)).flatten()
    };
    let token = token.trim_start_matches(['(', '[', '<', '"', '\'', '`']);
    if token.contains("://") {
        let parts: Vec<&str> = token.split('/').collect();
        let at = parts
            .iter()
            .position(|part| matches!(*part, "issues" | "pull"))?;
        let named = here(parts.get(at.checked_sub(1)?)?);
        return named.then(|| digits(parts.get(at + 1)?)).flatten();
    }
    let last = before.last().map(String::as_str);
    if matches!(last, Some("action" | "actions")) {
        return None;
    }
    if let Some((name, number)) = token.split_once('#') {
        let (_, name) = name.rsplit_once('/').unwrap_or(("", name));
        return (name.is_empty() || here(name))
            .then(|| digits(number))
            .flatten();
    }
    let request = before.ends_with(&["pull".to_owned(), "request".to_owned()]);
    (request || matches!(last, Some("issue" | "pr" | "ticket" | "bug")))
        .then(|| digits(token))
        .flatten()
}
