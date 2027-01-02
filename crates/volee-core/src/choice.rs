//! The model and the effort a request deserves, from its words (ADR 0061, and
//! the three levels of ADR 0094): English and French. A table read in order; in
//! doubt, it writes code. It never answers `max`: that is the person's to say.

use std::cmp::Ordering;

use crate::plain::words_of;

/// Which model, by what the work is worth: the settings name it for each, so
/// that a new version of a model changes nothing here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Hard work: the strongest one.
    Hard,
    /// Ordinary work, and any doubt.
    Best,
    /// Light work that only reads, lists or checks.
    Reads,
    /// Light work that tidies or prepares.
    Light,
}

impl Tier {
    /// The level, as a launch says it: the two light rows are one.
    #[must_use]
    pub const fn level(self) -> &'static str {
        match self {
            Self::Hard => "hard",
            Self::Best => "ordinary",
            Self::Reads | Self::Light => "light",
        }
    }
}

/// The name of the model of each level, as the settings give them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Models {
    /// For [`Tier::Hard`].
    pub hard: String,
    /// For [`Tier::Best`].
    pub best: String,
    /// For [`Tier::Reads`].
    pub reads: String,
    /// For [`Tier::Light`].
    pub light: String,
}

impl Default for Models {
    /// Those of somebody who chose nothing: hard work is on the ordinary model.
    fn default() -> Self {
        let [best, reads, light] = ["opus", "sonnet", "haiku"].map(str::to_owned);
        Self {
            hard: best.clone(),
            best,
            reads,
            light,
        }
    }
}

impl Models {
    /// The name of the model of `tier`.
    #[must_use]
    pub fn of(&self, tier: Tier) -> &str {
        match tier {
            Tier::Hard => &self.hard,
            Tier::Best => &self.best,
            Tier::Reads => &self.reads,
            Tier::Light => &self.light,
        }
    }

    /// Whether `model` is the strongest one: that of hard work, where it is above the
    /// one of ordinary work, else any that is above it.
    #[must_use]
    pub fn is_strongest(&self, model: &str) -> bool {
        let same = |other: &str| model.eq_ignore_ascii_case(other);
        if same(&self.best) {
            return false;
        }
        let (hard, best) = (strength(&self.hard), strength(&self.best));
        if same(&self.hard) {
            return true;
        }
        let from = hard.filter(|hard| Some(*hard) > best);
        let from = from.or(best.map(|best| best + 1));
        match (strength(model), from) {
            (Some(model), Some(from)) => model >= from,
            _ => false,
        }
    }
}

/// Whether `effort` is the most there is, which the table never answers.
#[must_use]
pub fn is_the_most(effort: &str) -> bool {
    effort.trim().eq_ignore_ascii_case("max")
}

/// What a request deserves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The model.
    pub tier: Tier,
    /// The effort: `low`, `medium` or `high`.
    pub effort: &'static str,
    /// Why, in a few words, to show beside it.
    pub reason: &'static str,
    /// Whether the words named a row of the table. `false`: it is what is
    /// chosen in doubt, and never a reason to change agent.
    pub recognised: bool,
}

impl Choice {
    const fn row(tier: Tier, effort: &'static str, reason: &'static str) -> Self {
        Self {
            tier,
            effort,
            reason,
            recognised: true,
        }
    }

    /// For an agent that hands out the work of a mission and writes none.
    pub const COORDINATES: Self = Self::row(Tier::Best, "medium", "coordinates a mission");

    /// The same for a request of an agent that leads nothing: the strongest
    /// model is spent only when the person or a lead asks for the work.
    #[must_use]
    pub fn without_the_most(self) -> Self {
        if self.tier == Tier::Hard {
            return Self {
                tier: Tier::Best,
                reason: "hard work, asked by an agent that leads nothing",
                ..self
            };
        }
        self
    }

    /// What naming `model` and `effort` means beside this choice, when one of
    /// them differs; `None` for one that is not named. An exact name is the same as
    /// its family, and one of no family volee knows is said to be unknown.
    #[must_use]
    pub fn against(
        &self,
        models: &Models,
        model: Option<&str>,
        effort: Option<&str>,
    ) -> Option<String> {
        let table = models.of(self.tier);
        let same = |model: &str| {
            let family = strength(model);
            model.eq_ignore_ascii_case(table) || family.is_some() && family == strength(table)
        };
        let model = model.filter(|model| !same(model));
        let other = effort.filter(|effort| !effort.eq_ignore_ascii_case(self.effort));
        if model.is_none() && other.is_none() {
            return None;
        }
        let order = |one: Option<&str>, its: &str, rank: fn(&str) -> Option<usize>| match one {
            None => Some(Ordering::Equal),
            Some(one) => Some(rank(one)?.cmp(&rank(its)?)),
        };
        let orders = [
            order(model, table, strength),
            order(other, self.effort, |effort| {
                EFFORTS.iter().position(|known| *known == effort)
            }),
        ];
        let more = orders.contains(&Some(Ordering::Greater));
        let less = orders.contains(&Some(Ordering::Less));
        let means = if effort == Some("max") {
            "max uses far more of the quota, and only the person asks for it"
        } else if orders.contains(&None) {
            "volee cannot tell which uses more of the quota"
        } else if more && less {
            "one of the two uses more of the quota, the other less"
        } else if more {
            "it uses more of the quota"
        } else {
            "it uses less of the quota, and may need a second try"
        };
        Some(format!("{means}. By its words: {}", self.line(models)))
    }

    /// Whether naming `model` is more than the table gives (ADR 0094, point 1): the
    /// strongest one, for work it calls ordinary or light.
    #[must_use]
    pub fn is_below(&self, models: &Models, model: &str) -> bool {
        self.tier != Tier::Hard && models.is_strongest(model)
    }

    /// One line for who launches: `ordinary work, opus, medium effort: writes
    /// code`.
    #[must_use]
    pub fn line(&self, models: &Models) -> String {
        self.line_with(models.of(self.tier), self.effort)
    }

    /// The same with the model and the effort that run.
    #[must_use]
    pub fn line_with(&self, model: &str, effort: &str) -> String {
        let doubt = if self.recognised { "" } else { " (in doubt)" };
        format!(
            "{} work, {model}, {effort} effort: {}{doubt}",
            self.tier.level(),
            self.reason
        )
    }
}

/// The efforts, the lightest first.
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// Where an effort is among them, from 1 (low) to 5 (max); 0 for one nobody knows.
#[must_use]
pub fn effort_rank(effort: &str) -> u8 {
    (1..)
        .zip(EFFORTS)
        .find(|(_, known)| *known == effort)
        .map_or(0, |(rank, _)| rank)
}

/// How strong the family of a model is, the lightest first; `None` for one volee
/// does not know.
fn strength(model: &str) -> Option<usize> {
    let model = model.to_ascii_lowercase();
    // The name Claude Code gives the strongest one an account has.
    if model.strip_suffix("[1m]").unwrap_or(&model) == "best" {
        return Some(3);
    }
    ["haiku", "sonnet", "opus", "fable"]
        .iter()
        .position(|family| model.contains(family))
}

// A word that ends with `*` stands for all that start so.

/// Writes code, or anything that stays.
const WRITES: &[&str] = &[
    "fix*",
    "repair*",
    "add",
    "adds",
    "adding",
    "implement*",
    "write*",
    "writing",
    "rewrite*",
    "refactor*",
    "build",
    "builds",
    "create*",
    "make",
    "makes",
    "change",
    "changes",
    "replace*",
    "migrate*",
    "support*",
    "code",
    "develop*",
    "bug*",
    "remove*",
    "delete*",
    "corrig*",
    "correction*",
    "repar*",
    "ajout*",
    "ecri*",
    "reecri*",
    "refai*",
    "cree*",
    "creer",
    "remplac*",
    "modifi*",
    "supprim*",
    "fais",
    "faire",
    "migre*",
    "code*",
];
/// The words that say it is hard or risky.
const HARD: &[&str] = &[
    "hard",
    "difficult",
    "tricky",
    "risky",
    "risk",
    "dangerous",
    "delicate",
    "complex",
    "complexe",
    "complexes",
    "critical",
    "difficile*",
    "dur",
    "dure",
    "risque",
    "risquee",
    "risquees",
    "delicat*",
    "dangereu*",
    "critique*",
];
/// `hard` says nothing of the work before these.
const HARD_THINGS: &[&str] = &[
    "coded", "code", "link*", "drive*", "disk*", "reset*", "wrap*",
];
/// Prepares, tidies, does what needs no thought.
const TIDIES: &[&str] = &[
    "tidy*",
    "clean*",
    "rename*",
    "format*",
    "reformat*",
    "sort",
    "sorts",
    "bump*",
    "prepare*",
    "preparation*",
    "reorder*",
    "mechanical*",
    "typo*",
    "rang*",
    "nettoy*",
    "nettoi*",
    "renomm*",
    "trie*",
    "trier",
    "mecanique*",
    "coquille*",
    "orthograph*",
];
/// What is small even when somebody says to fix it.
const SMALL: &[&str] = &["typo*", "coquille*", "orthograph*"];
/// Looks at something, and changes nothing. What only reads is told apart by
/// [`only_reads`].
const LOOKS: &[&str] = &[
    "look*",
    "check*",
    "explore*",
    "find",
    "investigat*",
    "analy*",
    "explain*",
    "compar*",
    "read",
    "list",
    "study",
    "understand",
    "verify",
    "measure*",
    "why",
    "search*",
    "regard*",
    "verif*",
    "explor*",
    "cherche*",
    "expliqu*",
    "lis",
    "lire",
    "etudi*",
    "enquet*",
    "mesur*",
    "pourquoi",
    "comprend*",
    "trouv*",
    "review*",
    "relecture*",
    "relis",
    "relire",
    "audit*",
    "revue*",
];
/// Reads what is there and says it: a request that starts with one.
const LISTS: &[&str] = &[
    "list", "lists", "read", "count", "lis", "lire", "liste", "lister", "listez", "compte",
    "compter", "comptez", "releve",
];
/// Looks for something, or says whether it is so.
const CHECKS: &[&str] = &[
    "check", "verify", "find", "search", "verifie", "verifier", "verifiez", "cherche", "chercher",
    "trouve", "trouver",
];
/// Asks for a judgement: no longer reading only.
const THINKS: &[&str] = &[
    "why",
    "how",
    "pourquoi",
    "comment",
    "cause*",
    "reason*",
    "raison*",
    "investigat*",
    "analy*",
    "explain*",
    "expliqu*",
    "compar*",
    "explor*",
    "understand",
    "comprend*",
    "study",
    "etudi*",
    "enquet*",
    "propos*",
    "suggest*",
    "recommend*",
    "decide*",
    "best",
    "better",
    "meilleur*",
    "should",
    "design*",
    "plan",
    "plans",
];
/// Something is wrong: to look for it is to investigate.
const SYMPTOMS: &[&str] = &[
    "crash*",
    "leak*",
    "slow*",
    "fail*",
    "problem*",
    "wrong",
    "broken",
    "bug*",
    "race",
    "deadlock*",
    "regression*",
    "plant*",
    "lent*",
    "fuite*",
    "echou*",
    "echec*",
    "probleme*",
    "casse*",
    "panne*",
];
/// Changes something too, in words [`WRITES`] does not have: enough to doubt.
const ALSO_CHANGES: &[&str] = &[
    "move*",
    "update*",
    "improve*",
    "optimi*",
    "install*",
    "deploy*",
    "merge",
    "rebase",
    "commit",
    "push",
    "put",
    "set",
    "convert*",
    "split",
    "extract*",
    "edit*",
    "adjust*",
    "generat*",
    "solve*",
    "resolv*",
    "translat*",
    "upgrade*",
    "send",
    "deplac*",
    "mets",
    "mettre",
    "amelior*",
    "installe*",
    "genere*",
    "resou*",
    "tradui*",
    "envoie",
    "envoyer",
    "pousse*",
    "fusionne*",
];
/// Names of things as often as work: work only where a verb stands.
const THINGS: &[&str] = &[
    "code",
    "codes",
    "coded",
    "bug",
    "bugs",
    "build",
    "builds",
    "change",
    "changes",
    "changement*",
    "commit",
    "set",
    "split",
    "push",
    "correction*",
];
/// What may come before the verb of a request.
const POLITE: &[&str] = &[
    "please",
    "just",
    "only",
    "now",
    "first",
    "can",
    "could",
    "you",
    "to",
    "juste",
    "seulement",
    "simplement",
    "peux",
    "pourrais",
    "tu",
    "d",
    "abord",
];
/// A verb may follow these.
const LINKS: &[&str] = &[
    "and", "then", "to", "also", "or", "et", "puis", "ensuite", "aussi", "ou", "de", "pour",
];
const REVIEWS: &[&str] = &[
    "review*",
    "relecture*",
    "relis",
    "relire",
    "audit*",
    "revue*",
];
const RELEASES: &[&str] = &[
    "release*",
    "publication*",
    "publier",
    "publie*",
    "publish*",
    "ship*",
    "livraison*",
    "sortie*",
];
/// A depth asked in so many words: one of these beside one of [`STUDIES`].
const DEEP: &[&str] = &[
    "deep",
    "thorough",
    "exhaustive",
    "exhausti*",
    "approfondi*",
    "poussee*",
    "complete*",
];
const STUDIES: &[&str] = &[
    "analysis",
    "analyses",
    "analyse*",
    "dive",
    "study",
    "review",
    "audit*",
    "investigation*",
    "research",
    "etude*",
    "revue*",
    "relecture*",
    "enquete*",
    "recherche*",
    "examen*",
];

fn is(word: &str, among: &[&str]) -> bool {
    among.iter().any(|known| match known.strip_suffix('*') {
        Some(start) => word.starts_with(start),
        None => word == *known,
    })
}

/// Whether the tables know `word` as work: [`crate::subject`] leaves such verbs
/// out, in its own forms.
#[cfg(test)]
pub(crate) fn names_work(word: &str) -> bool {
    [WRITES, TIDIES, LOOKS].iter().any(|among| is(word, among))
}

/// The words of [`WRITES`] that also ask for an analysis, or name what it is
/// about: `do an analysis of the code`.
const ALSO_SAID: &[&str] = &[
    "fais", "faire", "make", "write*", "writing", "ecri*", "code*", "change", "changes", "bug*",
    "build", "builds",
];
/// What may follow an analysis that is asked for. Another word makes one name of
/// both: `the deep research screen`.
const GOES_ON: &[&str] = &[
    "of", "on", "into", "about", "in", "the", "this", "that", "these", "how", "why", "what",
    "before", "and", "with", "to", "for", "from", "de", "du", "des", "d", "sur", "dans", "le",
    "la", "les", "l", "ce", "cette", "ces", "et", "avant", "pour", "avec", "comment", "pourquoi",
    "a", "au", "aux",
];
/// What says that it is not wanted, a few words before.
const NOT: &[&str] = &[
    "no", "not", "nothing", "rien", "without", "never", "don", "dont", "pas", "sans", "aucun*",
    "ni", "non", "jamais",
];

/// The parts of a text between its signs: a refusal or a verb holds in its own.
fn sentences(text: &str) -> impl Iterator<Item = Vec<String>> {
    text.split(['.', ',', ';', ':', '!', '?', '\n', '(', ')'])
        .map(words_of)
        .filter(|words| !words.is_empty())
}

/// Whether the word at `at` is not wanted: a refusal stands just before it.
fn is_refused(words: &[String], at: usize) -> bool {
    words[at.saturating_sub(4)..at]
        .iter()
        .any(|word| is(word, NOT))
}

/// Whether the words say that the work is hard or risky. Not `hard-coded`, nor
/// `not hard`.
fn is_said_hard(text: &str) -> bool {
    sentences(text).any(|words| {
        words.iter().enumerate().any(|(at, word)| {
            let next = words.get(at + 1);
            let thing = word == "hard" && next.is_some_and(|next| is(next, HARD_THINGS));
            is(word, HARD) && !thing && !is_refused(&words, at)
        })
    })
}

/// Whether the request only reads, lists or checks: its first sentence starts
/// with such a verb, and nothing in it changes, tidies, judges or looks for what
/// is wrong. Anything else is a doubt, and a doubt is ordinary work.
fn only_reads(text: &str) -> bool {
    let parts: Vec<Vec<String>> = sentences(text).collect();
    let mut first = parts.iter().flatten().skip_while(|word| is(word, POLITE));
    let Some(verb) = first.next() else {
        return false;
    };
    let lists = is(verb, LISTS);
    if !lists && !is(verb, CHECKS) {
        return false;
    }
    !parts.iter().any(|words| {
        words.iter().enumerate().any(|(at, word)| {
            let changes = is(word, WRITES) || is(word, ALSO_CHANGES);
            let verb = at == 0 || is(&words[at - 1], LINKS) || is(&words[at - 1], POLITE);
            (changes && (verb || !is(word, THINGS)))
                || is(word, TIDIES)
                || is(word, THINKS)
                || is(word, REVIEWS)
                || (!lists && is(word, SYMPTOMS))
        })
    })
}

/// Whether an analysis in depth is asked for, in so many words. Not when the
/// request is to change something, when the words are a name, or when they say
/// that it is not wanted.
fn asks_for_depth(text: &str) -> bool {
    let all = words_of(text);
    let studied = all.iter().any(|word| is(word, STUDIES) || is(word, LOOKS));
    let changes = |word: &String| is(word, WRITES) && !is(word, ALSO_SAID);
    if all.iter().any(changes) {
        return false;
    }
    sentences(text).any(|words| {
        words.windows(2).enumerate().any(|(at, pair)| {
            let (one, two) = (pair[0].as_str(), pair[1].as_str());
            let phrase = matches!((one, two), ("in", "depth") | ("en", "profondeur")) && studied;
            let named = is(one, DEEP) && is(two, STUDIES) || is(one, STUDIES) && is(two, DEEP);
            // `an in-depth analysis`.
            let next = words
                .get(at + 2)
                .filter(|next| !(phrase && is(next, STUDIES)));
            (phrase || named)
                && !is_refused(&words, at)
                && next.is_none_or(|next| is(next, GOES_ON))
        })
    })
}

/// What the request `text` deserves.
///
/// ```
/// use volee_core::choice::{Tier, choose};
///
/// let choice = choose("Renomme les fichiers du dossier");
/// assert_eq!((choice.tier, choice.effort), (Tier::Light, "low"));
/// ```
#[must_use]
pub fn choose(text: &str) -> Choice {
    let words = words_of(text);
    let first = |among: &[&str]| words.iter().position(|word| is(word, among));
    let writes = first(WRITES);
    if asks_for_depth(text) {
        return Choice::row(Tier::Hard, "high", "in depth; max is the person's to ask");
    }
    let review = first(REVIEWS).filter(|at| writes.is_none_or(|writes| *at < writes));
    if review.is_some() && first(RELEASES).is_some() {
        return Choice::row(Tier::Hard, "high", "a review before a release");
    }
    let looks = first(LOOKS).is_some();
    if is_said_hard(text) {
        return Choice {
            recognised: writes.is_some() || looks || first(TIDIES).is_some(),
            ..Choice::row(Tier::Hard, "high", "said to be hard or risky")
        };
    }
    if only_reads(text) {
        return Choice::row(Tier::Reads, "low", "only reads, lists or checks");
    }
    let small = first(SMALL).is_some() && words.iter().filter(|word| is(word, WRITES)).count() <= 1;
    if small || writes.is_none() && !looks && first(TIDIES).is_some() {
        return Choice::row(Tier::Light, "low", "prepares or tidies");
    }
    if looks && writes.is_none() {
        return Choice::row(Tier::Best, "medium", "looks at something");
    }
    Choice {
        recognised: writes.is_some(),
        ..Choice::row(Tier::Best, "medium", "writes code")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> (Tier, &'static str, bool) {
        let choice = choose(text);
        (choice.tier, choice.effort, choice.recognised)
    }

    #[test]
    fn the_strongest_is_told_from_the_models_of_the_settings() {
        let of = |hard: &str, best: &str| Models {
            hard: hard.to_owned(),
            best: best.to_owned(),
            ..Models::default()
        };
        for (models, strongest, not) in [
            (of("fable", "opus"), "claude-fable-5-2[1m]", "opus"),
            // Who updated: the one of hard work is the one of ordinary work.
            (of("opus", "opus"), "fable", "claude-opus-5-6"),
            (of("opus", "opus"), "best", "sonnet"),
            (of("opus", "sonnet"), "opus", "sonnet"),
            (of("fable", "sonnet"), "fable", "opus"),
            (of("mine", "opus"), "mine", "other"),
        ] {
            assert!(models.is_strongest(strongest), "{strongest} {models:?}");
            assert!(!models.is_strongest(not), "{not} {models:?}");
        }
        assert!(!of("fable", "fable").is_strongest("fable"));
        let models = of("fable", "opus");
        assert!(choose("Fix the total").is_below(&models, "fable"));
        assert!(!choose("Fix the total").is_below(&models, "opus"));
        assert!(!choose("Fix this risky race").is_below(&models, "fable"));
        assert!(is_the_most("MAX") && !is_the_most("xhigh"));
    }

    #[test]
    fn each_kind_of_work_has_its_model_and_its_effort() {
        use Tier::{Best, Hard, Light, Reads};
        for (tier, effort, texts) in [
            (
                Hard,
                "high",
                &[
                    "Implement the merge queue, this one is tricky",
                    "Réécris le verrou, c'est risqué",
                    "Fix the lock: there is a risk of losing data",
                    "Look at why the daemon stops, it is hard to reproduce",
                    "Prepare the migration, it is risky",
                    "Corrige la reprise, c'est un point délicat",
                    "Review everything before the release",
                    "Relecture avant publication",
                    "Do an in-depth analysis of the scheduler",
                    "Fais une analyse approfondie du planificateur",
                    "Étudie le code en profondeur",
                    "Analyse approfondie : où passe le temps ?",
                    "Look into the locks in depth, then report",
                ][..],
            ),
            (
                Best,
                "medium",
                &[
                    "Fix the cart that loses its items",
                    "Corrige le panier qui perd ses articles",
                    "Ajoute un bouton pour écarter un dossier",
                    "Find and fix the crash at start",
                    "Check the links and fix the dead ones",
                    "Vérifie les liens et corrige ceux qui sont morts",
                    "Remove the hard-coded path",
                    "Fix the typo in the parser and add a test, nothing hard",
                    "Corrige le bouton, rien de difficile là, pas de risque",
                    "Review the branch",
                    "Fix the review screen of the release",
                    "Look at why the daemon is slow",
                    "Regarde pourquoi le daemon est lent",
                    "Find why it crashes",
                    "Trouve pourquoi ça plante",
                    "Find the memory leak",
                    "Check how the cache is written",
                    "Compare the two parsers",
                    "Read the page and tell me which design is best",
                    "Check the file, then change the title",
                    "List the files, then move them to docs",
                    "Look at how the files are sorted",
                    "Look at the list of the agents",
                    "Measure how fast the tests run",
                ][..],
            ),
            (
                Reads,
                "low",
                &[
                    "List the files",
                    "List the hard-coded paths",
                    "Liste les fichiers du dossier",
                    "List the risks named in the record",
                    "List the changes since the last tag",
                    "List the open bugs",
                    "Read the code of the parser and say what it exports",
                    "Lis le journal et donne les trois dernières lignes",
                    "Check that every link of the site answers",
                    "Vérifie que les liens du site répondent",
                    "Please count the tests of each crate",
                    "Find the files that name the old address",
                    "Peux-tu chercher où est le port ?",
                ][..],
            ),
            (
                Light,
                "low",
                &[
                    "Rename the files of the folder",
                    "Prépare les notes de la version",
                    "Fix a typo in the README",
                    "Range le dossier docs",
                    "Trie les imports",
                    "Liste les fichiers puis renomme-les",
                ][..],
            ),
        ] {
            let wrong: Vec<_> = (texts.iter().map(|text| (text, said(text))))
                .filter(|(_, said)| *said != (tier, effort, true))
                .collect();
            assert!(wrong.is_empty(), "not {tier:?} {effort}: {wrong:#?}");
        }
    }

    #[test]
    fn in_doubt_it_writes_code_and_says_so() {
        for text in [
            "",
            "The cart loses its items",
            "Le panier perd ses articles",
            "The count of the cart",
        ] {
            assert_eq!(said(text), (Tier::Best, "medium", false), "{text}");
        }
        // A list that is wrong is not a request to list.
        assert_eq!(said("The list of agents is wrong").0, Tier::Best);
        assert_eq!(said("It is a hard one"), (Tier::Hard, "high", false));
        let line = choose("The cart").line(&Models::default());
        assert_eq!(
            line,
            "ordinary work, opus, medium effort: writes code (in doubt)"
        );
    }

    #[test]
    fn the_strongest_is_never_spent_without_the_words_for_it() {
        for text in [
            "Add an exhaustive match on the states",
            "Fix the deeply nested list",
            "Show the nodes in depth 3 of the tree",
            "Refactor the analysis module",
            "Fix the title of the deep research screen",
            "Look at the deep research screen",
            "Ajoute la recherche complète dans la barre du haut",
            "Corrige la revue complète qui plante au démarrage",
            "Fix the crash in the thorough review command",
            "No deep analysis, just fix the typo",
            "Look at the scheduler, without a deep analysis",
            "Pas d'analyse approfondie : corrige juste le bouton",
            "Regarde le planificateur, mais pas en profondeur",
            "Fix the hard reset of the disk",
            "This is not hard: add a button",
        ] {
            assert_ne!(choose(text).tier, Tier::Hard, "{text}");
        }
    }

    #[test]
    fn a_light_model_is_never_chosen_for_code_or_a_risk() {
        for text in [
            "Clean up the cache and fix its lock",
            "Prepare the migration, it is risky",
            "Rename the field and change every caller",
            "Check the config, it is a delicate one",
            "Find the best name for the command",
        ] {
            let tier = choose(text).tier;
            assert!(matches!(tier, Tier::Hard | Tier::Best), "{text}");
        }
    }

    #[test]
    fn what_is_named_is_said_beside_the_table_only_when_it_differs() {
        let models = Models::default();
        let tidies = choose("Rename the files");
        let said = |model, effort| tidies.against(&models, model, effort);
        assert_eq!(said(None, None), None);
        assert_eq!(said(Some("haiku"), Some("low")), None);
        assert_eq!(said(Some("claude-haiku-5-5"), None), None);
        let table = "By its words: light work, haiku, low effort: prepares or tidies";
        for (model, effort, means) in [
            (Some("fable"), None, "it uses more of the quota"),
            (
                Some("claude-opus-5-6"),
                Some("low"),
                "it uses more of the quota",
            ),
            (None, Some("high"), "it uses more of the quota"),
            (
                Some("haiku"),
                Some("max"),
                "max uses far more of the quota, and only the person asks for it",
            ),
            (
                Some("mine"),
                None,
                "volee cannot tell which uses more of the quota",
            ),
        ] {
            assert_eq!(said(model, effort), Some(format!("{means}. {table}")));
        }
        let code = choose("Fix the cart");
        let less = code.against(&models, Some("haiku"), None).unwrap();
        assert!(less.starts_with("it uses less of the quota, and may need a second try. "));
        let both = code.against(&models, Some("haiku"), Some("high")).unwrap();
        assert!(both.starts_with("one of the two uses more"), "{both}");
    }

    #[test]
    fn an_agent_that_leads_nothing_never_gets_the_strongest() {
        let choice = choose("Do a deep analysis of the cart").without_the_most();
        assert_eq!((choice.tier, choice.effort), (Tier::Best, "high"));
        let choice = choose("List the files");
        assert_eq!(choice.without_the_most(), choice);
    }
}
