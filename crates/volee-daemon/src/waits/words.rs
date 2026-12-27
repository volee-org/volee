//! Whether the last words of a turn say that the agent waits for the person
//! (ADR 0065). Pure, English and French, and careful: a sentence that could be
//! about another agent, a build or a courtesy says nothing. What it finds is
//! called a deduction wherever it is shown.

use std::sync::OnceLock;

/// The most of a message that is read, from its end.
const READ: usize = 6_000;
/// The longest sentence shown.
const SHOWN: usize = 200;

/// To whom "you" speaks in the last words of a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Speaks {
    /// To the person: they started the turn, or nobody in particular did.
    ToThePerson,
    /// To the agent whose message started the turn. Only words that name the
    /// person are about them.
    ToAnAgent,
}

/// What an agent may need from somebody.
const WORD: &[&str] = &[
    "accord",
    "feu",
    "oui",
    "go",
    "avis",
    "aval",
    "ok",
    "okay",
    "validation",
    "confirmation",
    "reponse",
    "reponses",
    "choix",
    "decision",
    "decisions",
    "autorisation",
    "signal",
    "phrase",
    "approbation",
    "parole",
    "verdict",
    "instruction",
    "instructions",
    "approval",
    "yes",
    "answer",
    "answers",
    "reply",
    "input",
    "call",
    "word",
    "signoff",
    "sign",
    "permission",
    "choice",
    "green",
    "consent",
    "confirm",
];

/// What says that something is missing now.
const WAITS: &[&str] = &[
    "attend",
    "attends",
    "attendent",
    "attendons",
    "attente",
    "attendu",
    "attendue",
    "attendus",
    "attendues",
    "attendrai",
    "besoin",
    "faut",
    "manque",
    "bloque",
    "bloquee",
    "wait",
    "waits",
    "waiting",
    "await",
    "awaits",
    "awaiting",
    "pending",
    "blocked",
    "need",
    "needs",
    "needed",
    "requires",
    "missing",
];

/// What says that it is not missing, or no longer.
const NOT: &[&str] = &[
    "rien ne",
    "un agent qui",
    "agents qui",
    "an agent that",
    "an agent who",
    "agents that",
    "quand il faut",
    "enregistre ton",
    "recu ton",
    "recu ta",
    "received your",
    "recorded your",
    "rien de",
    "rien n",
    "n attends pas",
    "n attends rien",
    "n attends plus",
    "n attend pas",
    "n attend rien",
    "n attend plus",
    "n attendent pas",
    "n attendent plus",
    "n ai pas besoin",
    "n ai plus besoin",
    "n a pas besoin",
    "n a plus besoin",
    "ne faut pas",
    "ne faut plus",
    "pas besoin",
    "plus besoin",
    "sans attendre",
    "sans avoir besoin",
    "aucun",
    "aucune",
    "not waiting",
    "not wait",
    "no longer",
    "without waiting",
    "nothing",
    "no need",
    "not need",
    "don t need",
    "doesn t need",
    "don t wait",
    "didn t need",
    "isn t waiting",
    "aren t waiting",
    "isn t needed",
    "not needed",
    "not blocked",
    "not pending",
    "no pending",
    "none",
];

/// Said between the wait and what it is for, they put something else first.
const LATER: &[&str] = &[
    "avant",
    "before",
    "puis",
    "then",
    "demander",
    "demanderai",
    "ask",
    "asking",
    "ensuite",
    "after",
    "apres",
];

/// How a sentence that only supposes starts.
const SUPPOSES: &[&str] = &[
    "si", "if", "s", "quand", "when", "whenever", "unless", "should",
];

/// Courtesies: they close a message and wait for nothing.
const COURTESY: &[&str] = &[
    "autre chose",
    "anything else",
    "something else",
    "if you want",
    "if you would like",
    "if you d like",
    "if you need",
    "if you have",
    "if you prefer",
    "if you run",
    "if you see",
    "if you hit",
    "if anything",
    "if something",
    "any question",
    "any other",
    "si tu veux",
    "si tu souhaites",
    "si tu as",
    "si tu preferes",
    "si tu vois",
    "si tu rencontres",
    "si besoin",
    "si quelque chose",
    "si vous voulez",
    "si vous souhaitez",
    "si vous avez",
    "si vous preferez",
    "si ca",
    "n hesite",
    "n hesitez",
    "feel free",
];

/// Orders that hand the next step to the person.
const TELL: &[&str] = &[
    "dis moi",
    "dites moi",
    "let me know",
    "tell me",
    "redis moi",
];
const WHAT: &[&str] = &[
    "si",
    "lequel",
    "laquelle",
    "lesquels",
    "lesquelles",
    "quel",
    "quelle",
    "quels",
    "quelles",
    "ce",
    "comment",
    "ou",
    "quand",
    "if",
    "whether",
    "which",
    "what",
    "how",
    "when",
    "where",
    "who",
];
const YOURS: &[&str] = &[
    "a toi de decider",
    "a toi de choisir",
    "a toi de trancher",
    "a toi de dire",
    "a vous de decider",
    "a vous de choisir",
    "a vous de trancher",
    "depend de toi",
    "depend de vous",
    "depends on you",
    "up to you",
    "your call",
    "please confirm",
    "merci de confirmer",
    "peux tu confirmer",
    "pouvez vous confirmer",
    "can you confirm",
    "could you confirm",
    "say the word",
    "des ton accord",
    "des votre accord",
    "des que tu valides",
    "des que tu confirmes",
    "des que tu reponds",
    "des que tu me dis",
    "des que tu decides",
    "des que tu donnes",
    "des que vous validez",
    "des que vous confirmez",
    "once you confirm",
    "once you approve",
    "once you decide",
    "once you answer",
    "once you reply",
    "once you say",
    "as soon as you confirm",
    "as soon as you approve",
    "as soon as you say",
    "until you confirm",
    "until you approve",
    "until you say",
    "until you decide",
    "until you answer",
];

/// How a question that asks for no answer starts.
const RHETORICAL: &[&str] = &["pourquoi", "why", "comment", "how", "et", "so"];

/// The word without case nor accent, in ASCII when it can be.
fn plain(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

fn words(text: &str) -> Vec<String> {
    plain(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The text without what is quoted, and without code: those words are not the
/// agent's.
fn unquoted(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut fenced = false;
    for line in text.lines() {
        let start = line.trim_start();
        if start.starts_with("```") || start.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || start.starts_with('>') {
            continue;
        }
        let mut until = None;
        for c in line.chars() {
            if let Some(end) = until {
                if c == end {
                    until = None;
                    // Something was named here.
                    kept.push('…');
                }
                continue;
            }
            until = match c {
                '`' | '"' => Some(c),
                '«' => Some('»'),
                '“' => Some('”'),
                _ => None,
            };
            if until.is_none() && !matches!(c, '*' | '#') {
                kept.push(c);
            }
        }
        kept.push('\n');
    }
    kept
}

/// The sentences, each with the mark that ends it.
fn sentences(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut now = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\n' {
            now.push(c);
        }
        // `0.26.0` and `config.lua` end nothing.
        let ends = match c {
            '\n' | '?' | '!' => true,
            '.' | ';' => chars.peek().is_none_or(|next| next.is_whitespace()),
            _ => false,
        };
        if ends {
            let sentence = std::mem::take(&mut now);
            // A mark alone belongs to the sentence before it.
            if sentence.chars().any(char::is_alphanumeric) {
                found.push(sentence.trim().to_owned());
            }
        }
    }
    if now.chars().any(char::is_alphanumeric) {
        found.push(now.trim().to_owned());
    }
    found
}

/// A sentence as its words, between two spaces.
struct Sentence<'a> {
    words: Vec<String>,
    joined: String,
    name: Option<&'a str>,
}

impl Sentence<'_> {
    fn says(&self, phrases: &[&str]) -> bool {
        phrases
            .iter()
            .any(|phrase| self.joined.contains(&format!(" {phrase} ")))
    }

    /// Whether the person is named at `at`: `the person`, `la personne`, `the
    /// user`, or the name they have on this machine.
    fn person(&self, at: usize) -> bool {
        let Some(word) = self.words.get(at).map(String::as_str) else {
            return false;
        };
        let before = at.checked_sub(1).and_then(|i| self.words.get(i));
        match word {
            "person" | "user" | "human" => before.is_some_and(|b| b == "the"),
            "personne" => before.is_some_and(|b| b == "la"),
            "utilisateur" | "utilisatrice" | "humain" => before.is_some_and(|b| b == "l"),
            word => self.name == Some(word),
        }
    }

    /// Where the sentence names something only the person gives.
    fn asked_of_them(&self, to: Speaks) -> Option<usize> {
        let is_word = |at: usize| {
            let word = self.words.get(at);
            word.is_some_and(|word| WORD.contains(&word.as_str()))
        };
        (0..self.words.len()).find(|&at| {
            let word = self.words[at].as_str();
            if to == Speaks::ToThePerson {
                if matches!(word, "ton" | "ta" | "tes" | "votre" | "vos" | "your")
                    && (is_word(at + 1) || is_word(at + 2))
                {
                    return true;
                }
                if is_word(at)
                    && matches!(
                        (
                            self.words.get(at + 1).map(String::as_str),
                            self.words.get(at + 2).map(String::as_str)
                        ),
                        (Some("de"), Some("toi" | "vous")) | (Some("from"), Some("you"))
                    )
                {
                    return true;
                }
            }
            // `the person's yes`, `le oui de la personne`.
            if self.person(at) {
                let after = matches!(self.words.get(at + 1).map(String::as_str), Some("s"))
                    && (is_word(at + 2) || is_word(at + 3));
                let before = (1..=4).any(|back| at.checked_sub(back).is_some_and(is_word))
                    && (1..=2).any(|back| {
                        at.checked_sub(back)
                            .and_then(|i| self.words.get(i))
                            .is_some_and(|w| matches!(w.as_str(), "de" | "of" | "from"))
                    });
                return after || before;
            }
            false
        })
    }

    /// `waiting for you`, `j'attends la personne`.
    fn waits_for_them(&self, at: usize, to: Speaks) -> bool {
        let waits = matches!(
            self.words[at].as_str(),
            "attends"
                | "attend"
                | "attendons"
                | "waiting"
                | "waits"
                | "wait"
                | "await"
                | "awaiting"
        );
        waits
            && (1..=3).any(|step| {
                let next = at + step;
                let between = &self.words[at + 1..next.min(self.words.len())];
                let linked = between
                    .iter()
                    .all(|w| matches!(w.as_str(), "for" | "on" | "the" | "la" | "l" | "only"));
                let you = to == Speaks::ToThePerson
                    && step > 1
                    && self.words.get(next).is_some_and(|w| w == "you");
                linked && (self.person(next) || you)
            })
    }

    fn waits(&self, to: Speaks) -> bool {
        if self.says(NOT) {
            return false;
        }
        let waits = |at: &usize| WAITS.contains(&self.words[*at].as_str());
        let mut at_all = (0..self.words.len()).filter(waits);
        if at_all.clone().any(|at| self.waits_for_them(at, to)) {
            return true;
        }
        let Some(asked) = self.asked_of_them(to) else {
            return false;
        };
        at_all.any(|at| {
            let (from, until) = (at.min(asked), at.max(asked));
            let between = &self.words[from..until];
            !between.iter().any(|w| LATER.contains(&w.as_str()))
        })
    }

    fn hands_over(&self) -> bool {
        if self.says(NOT) || self.says(COURTESY) {
            return false;
        }
        self.says(YOURS)
            || TELL.iter().any(|tell| {
                let tell = format!(" {tell} ");
                let after = self.joined.split_once(&tell).map(|(_, after)| after);
                let next = after.and_then(|after| after.split(' ').next());
                next.is_some_and(|next| WHAT.contains(&next))
            })
    }

    /// Whether the question that ends the message is for the person.
    fn asks_them(&self) -> bool {
        let first = self.words.first().map_or("", String::as_str);
        let to_you = self.words.iter().any(|w| {
            matches!(
                w.as_str(),
                "tu" | "toi"
                    | "te"
                    | "ton"
                    | "ta"
                    | "tes"
                    | "vous"
                    | "votre"
                    | "vos"
                    | "you"
                    | "your"
            )
        });
        let offers = self.words.len() <= 25
            && self
                .words
                .iter()
                .any(|w| matches!(w.as_str(), "je" | "j" | "on" | "i" | "we" | "me"));
        to_you || offers && !RHETORICAL.contains(&first)
    }
}

/// The sentence shown: one line, no markup, cut.
fn shown(sentence: &str) -> String {
    let line = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = line.trim_start_matches(|c: char| !c.is_alphanumeric());
    if line.chars().count() > SHOWN {
        let cut: String = line.chars().take(SHOWN - 1).collect();
        format!("{}…", cut.trim_end())
    } else {
        line.to_owned()
    }
}

/// What the last words of an agent hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    /// The sentence that says it, on one line.
    pub(crate) sentence: String,
    /// It is only the question the message ends with: weaker than words that
    /// say it.
    pub(crate) asks: bool,
}

/// The sentence that says that the agent waits for the person, when its last
/// words `text` hold one. `name` is what the person is called on this machine.
pub(crate) fn waits_for_the_person(text: &str, to: Speaks, name: Option<&str>) -> Option<Found> {
    let skip = text.chars().count().saturating_sub(READ);
    let tail: String = text.chars().skip(skip).collect();
    let sentences = sentences(&unquoted(&tail));
    let last = sentences.len().checked_sub(1)?;
    let name = name.map(plain);
    let read = |sentence: &str| {
        let words = words(sentence);
        Sentence {
            joined: format!(" {} ", words.join(" ")),
            words,
            name: name.as_deref(),
        }
    };
    // What it says outright, wherever it says it; the newest first.
    let said = sentences.iter().rev().find(|sentence| {
        let read = read(sentence);
        let supposes = read
            .words
            .first()
            .is_some_and(|w| SUPPOSES.contains(&w.as_str()));
        if supposes {
            return false;
        }
        let named = (0..read.words.len()).any(|at| read.person(at));
        read.waits(to)
            || to == Speaks::ToThePerson && read.hands_over()
            // `Question for the person: ...?`
            || named && sentence.ends_with('?') && read.says(&["question pour", "question for"])
    });
    if let Some(sentence) = said {
        return Some(Found {
            sentence: shown(sentence),
            asks: false,
        });
    }
    let question = &sentences[last];
    let asks = to == Speaks::ToThePerson
        && question.ends_with('?')
        && !read(question).says(COURTESY)
        && read(question).asks_them();
    asks.then(|| Found {
        sentence: shown(question),
        asks: true,
    })
}

/// What the person is called on this machine, when their login says a name.
pub(crate) fn login() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(|| name_of(std::env::var("USER").ok()?))
        .as_deref()
}

/// A login that is a word an agent may write for something else names nobody.
fn name_of(login: String) -> Option<String> {
    let common = [
        "root", "admin", "user", "dev", "runner", "ubuntu", "test", "build",
    ];
    let named = login.chars().count() >= 3
        && login.chars().all(char::is_alphabetic)
        && !common.contains(&login.as_str());
    named.then_some(login)
}

#[cfg(test)]
mod tests;
