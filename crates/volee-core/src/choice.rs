//! The model and the effort a request deserves, from its words (ADR 0061):
//! English and French. A table read in order; in doubt, it writes code.

/// Which model, by what it is worth: the settings name it for each agent, so
/// that a new version of a model changes nothing here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// The best one.
    Best,
    /// A light one, for what needs no thought.
    Light,
}

/// What a request deserves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The model.
    pub tier: Tier,
    /// The effort: `low`, `medium`, `high` or `max`.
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

    /// The same for a request of an agent that leads nothing: the most is spent
    /// only when the person or a lead asks for it.
    #[must_use]
    pub fn without_the_most(self) -> Self {
        if self.effort == "max" {
            return Self::row(self.tier, "high", "an analysis in depth, asked by an agent");
        }
        self
    }

    /// The name of its model, between the two the settings give.
    #[must_use]
    pub const fn model<'a>(&self, best: &'a str, light: &'a str) -> &'a str {
        match self.tier {
            Tier::Best => best,
            Tier::Light => light,
        }
    }

    /// One line for who launches: `opus, medium effort: writes code`.
    #[must_use]
    pub fn line(&self, best: &str, light: &str) -> String {
        let doubt = if self.recognised { "" } else { " (in doubt)" };
        format!(
            "{}, {} effort: {}{doubt}",
            self.model(best, light),
            self.effort,
            self.reason
        )
    }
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
    "risk*",
    "dangerous",
    "delicate",
    "complex*",
    "critical",
    "difficile*",
    "dur",
    "dure",
    "risque*",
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
/// Looks at something, and changes nothing.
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

/// The words of a text, in lower case, without accents.
fn words_of(text: &str) -> Vec<String> {
    let bare = |c: char| match c {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    };
    text.chars()
        .flat_map(char::to_lowercase)
        .map(bare)
        .collect::<String>()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn is(word: &str, among: &[&str]) -> bool {
    among.iter().any(|known| match known.strip_suffix('*') {
        Some(start) => word.starts_with(start),
        None => word == *known,
    })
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
    "no", "not", "without", "never", "don", "dont", "pas", "sans", "aucun*", "ni", "non", "jamais",
];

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
    let mut sentences = text.split(['.', ',', ';', ':', '!', '?', '\n', '(', ')']);
    sentences.any(|sentence| {
        let words = words_of(sentence);
        words.windows(2).enumerate().any(|(at, pair)| {
            let (one, two) = (pair[0].as_str(), pair[1].as_str());
            let phrase = matches!((one, two), ("in", "depth") | ("en", "profondeur")) && studied;
            let named = is(one, DEEP) && is(two, STUDIES) || is(one, STUDIES) && is(two, DEEP);
            // `an in-depth analysis`.
            let next = words
                .get(at + 2)
                .filter(|next| !(phrase && is(next, STUDIES)));
            let refused = words[at.saturating_sub(4)..at]
                .iter()
                .any(|word| is(word, NOT));
            (phrase || named) && !refused && next.is_none_or(|next| is(next, GOES_ON))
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
    let hard = words.iter().enumerate().any(|(at, word)| {
        let thing = words.get(at + 1).is_some_and(|next| is(next, HARD_THINGS));
        is(word, HARD) && !(word == "hard" && thing)
    });
    let writes = first(WRITES);
    if asks_for_depth(text) {
        return Choice::row(Tier::Best, "max", "an analysis in depth, as asked");
    }
    let review = first(REVIEWS).filter(|at| writes.is_none_or(|writes| *at < writes));
    if review.is_some() && first(RELEASES).is_some() {
        return Choice::row(Tier::Best, "high", "a review before a release");
    }
    let small = first(SMALL).is_some() && words.iter().filter(|word| is(word, WRITES)).count() <= 1;
    let looks = first(LOOKS).is_some();
    if !hard && (small || writes.is_none() && !looks && first(TIDIES).is_some()) {
        return Choice::row(Tier::Light, "low", "prepares or tidies");
    }
    if looks && writes.is_none() {
        return Choice::row(Tier::Best, "medium", "looks at something");
    }
    let (effort, reason) = if hard {
        ("high", "writes code, said to be hard or risky")
    } else {
        ("medium", "writes code")
    };
    Choice {
        recognised: writes.is_some(),
        ..Choice::row(Tier::Best, effort, reason)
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
    fn each_kind_of_work_has_its_model_and_its_effort() {
        use Tier::{Best, Light};
        for (text, tier, effort) in [
            ("Fix the cart that loses its items", Best, "medium"),
            ("Corrige le panier qui perd ses articles", Best, "medium"),
            ("Ajoute un bouton pour écarter un dossier", Best, "medium"),
            ("Find and fix the crash at start", Best, "medium"),
            (
                "Implement the merge queue, this one is tricky",
                Best,
                "high",
            ),
            ("Réécris le verrou, c'est risqué", Best, "high"),
            ("Remove the hard-coded path", Best, "medium"),
            ("Look at why the daemon is slow", Best, "medium"),
            ("Regarde pourquoi le daemon est lent", Best, "medium"),
            ("Review the branch", Best, "medium"),
            ("Review everything before the release", Best, "high"),
            ("Relecture avant publication", Best, "high"),
            ("Fix the review screen of the release", Best, "medium"),
            ("Do an in-depth analysis of the scheduler", Best, "max"),
            ("Fais une analyse approfondie du planificateur", Best, "max"),
            ("Étudie le code en profondeur", Best, "max"),
            ("Analyse approfondie : où passe le temps ?", Best, "max"),
            ("Look into the locks in depth, then report", Best, "max"),
            ("Rename the files of the folder", Light, "low"),
            ("Prépare les notes de la version", Light, "low"),
            ("Fix a typo in the README", Light, "low"),
            ("Range le dossier docs", Light, "low"),
        ] {
            assert_eq!(said(text), (tier, effort, true), "{text}");
        }
    }

    #[test]
    fn in_doubt_it_writes_code_and_says_so() {
        for text in [
            "",
            "The cart loses its items",
            "Le panier perd ses articles",
        ] {
            assert_eq!(said(text), (Tier::Best, "medium", false), "{text}");
        }
        assert_eq!(said("It is a hard one"), (Tier::Best, "high", false));
        let line = choose("The cart").line("opus", "haiku");
        assert_eq!(line, "opus, medium effort: writes code (in doubt)");
    }

    #[test]
    fn the_most_is_never_spent_without_the_words_for_it() {
        for text in [
            "Add an exhaustive match on the states",
            "Fix the deeply nested list",
            "Show the nodes in depth 3 of the tree",
            "A complete rewrite of the parser, very hard and risky",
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
        ] {
            assert_ne!(choose(text).effort, "max", "{text}");
        }
    }

    #[test]
    fn a_light_model_is_never_chosen_for_code_or_a_risk() {
        for text in [
            "Clean up the cache and fix its lock",
            "Prepare the migration, it is risky",
            "Rename the field and change every caller",
            "Look at how the files are sorted",
        ] {
            assert_eq!(choose(text).tier, Tier::Best, "{text}");
        }
    }
}
