//! Whether the last words of a turn say that the agent waits for the person
//! (ADR 0065). Pure, English and French, and careful: a sentence that could be
//! about another agent, a build or a courtesy says nothing. What it finds is
//! called a deduction wherever it is shown.

use std::collections::BTreeSet;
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
    /// person are about them, and the question it ends with: that agent never
    /// reads the last words of a turn, only what is sent to it.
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
    "retour",
    "retours",
    "relecture",
    "revue",
    "arbitrage",
    "consigne",
    "consignes",
    "precision",
    "precisions",
    "feedback",
    "review",
    "guidance",
    "response",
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

/// Words of code too: what follows says that they are not the person's.
const OF_CODE: &[&str] = &[
    "to", "of", "in", "into", "site", "sites", "stack", "file", "files", "field", "fields", "data",
    "key", "keys", "type", "a", "au", "dans",
];

/// What a question asks for when only the person gives it.
const APPROVAL: &[&str] = &[
    "accord",
    "feu",
    "oui",
    "go",
    "aval",
    "validation",
    "autorisation",
    "approbation",
    "approval",
    "yes",
    "permission",
    "consent",
    "signoff",
    "sign",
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
    "manquent",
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
    "required",
    "requis",
    "requise",
    "necessaire",
    "necessaires",
    "necessary",
    "missing",
];

/// Those that say it of what comes before them, with no other verb: `your yes
/// needed`.
const MISSING: &[&str] = &[
    "attendu",
    "attendue",
    "attendus",
    "attendues",
    "manque",
    "manquent",
    "needed",
    "pending",
    "missing",
    "required",
    "requis",
    "requise",
];

/// What may stand between the wait and the word it bears on. Anything else is
/// another thing: `il faut suivre tes instructions` waits for nobody.
const BETWEEN: &[&str] = &[
    "toujours",
    "encore",
    "maintenant",
    "donc",
    "que",
    "plus",
    "juste",
    "seulement",
    "simplement",
    "uniquement",
    "aussi",
    "d",
    "de",
    "du",
    "des",
    "la",
    "le",
    "les",
    "l",
    "un",
    "une",
    "au",
    "moins",
    "par",
    "sur",
    "avoir",
    "obtenir",
    "connaitre",
    "savoir",
    "recevoir",
    "final",
    "finale",
    "clair",
    "claire",
    "explicite",
    "a",
    "an",
    "the",
    "for",
    "on",
    "by",
    "until",
    "only",
    "just",
    "still",
    "now",
    "also",
    "at",
    "least",
    "any",
    "some",
    "to",
    "have",
    "get",
    "know",
    "hear",
    "receive",
    "explicit",
    "clear",
    "last",
    "written",
];

/// What links a word to the wait said after it: `ton accord reste en attente`,
/// `your yes is all I need`.
const LINKS: &[&str] = &[
    "est", "reste", "restent", "sont", "is", "are", "remains", "remain", "still", "toujours",
    "encore",
];
const LINKED: &[&str] = &[
    "est",
    "reste",
    "restent",
    "sont",
    "is",
    "are",
    "remains",
    "remain",
    "still",
    "toujours",
    "encore",
    "en",
    "now",
    "maintenant",
    "all",
    "what",
    "i",
    "m",
    "am",
    "the",
    "only",
    "thing",
    "tout",
    "ce",
    "c",
    "que",
    "qu",
    "qui",
    "il",
    "me",
    "j",
    "la",
    "le",
    "seule",
    "seul",
    "chose",
];

/// What joins two things waited for together, and what then says that the
/// second is not: `I wait for the build to apply your decision`.
const JOINS: &[&str] = &["et", "ou", "and", "or", "plus"];
const APART: &[&str] = &[
    "pour", "afin", "to", "so", "qui", "that", "which", "because", "car", "avec", "with",
];

/// What may follow the second thing waited for. Anything else makes a statement of
/// it: `I wait for the build and your approval is recorded`.
const FOLLOWS: &[&str] = &[
    "pour",
    "afin",
    "sur",
    "avant",
    "de",
    "du",
    "d",
    "a",
    "au",
    "aux",
    "ici",
    "aussi",
    "explicite",
    "ecrit",
    "ecrite",
    "to",
    "on",
    "before",
    "for",
    "from",
    "about",
    "of",
    "here",
    "too",
    "first",
    "et",
    "ou",
    "and",
    "or",
];

/// Words around the one who waits that name nobody: `les deux attendent`, `it is
/// still waiting`.
const NAMES_NOBODY: &[&str] = &[
    // Determiners and numbers.
    "la",
    "le",
    "les",
    "l",
    "un",
    "une",
    "des",
    "du",
    "de",
    "d",
    "the",
    "a",
    "an",
    "my",
    "our",
    "mon",
    "ma",
    "mes",
    "notre",
    "nos",
    "ce",
    "cet",
    "cette",
    "ces",
    "this",
    "that",
    "these",
    "of",
    "deux",
    "trois",
    "two",
    "three",
    "both",
    "seule",
    "seul",
    "only",
    "autre",
    "other",
    // What only refers.
    "c",
    "s",
    "ca",
    "cela",
    "it",
    "il",
    "elle",
    "ils",
    "elles",
    "they",
    "en",
    "y",
    "ici",
    "here",
    // Verbs that link, negations and adverbs.
    "est",
    "sont",
    "reste",
    "restent",
    "is",
    "are",
    "be",
    "been",
    "am",
    "m",
    "re",
    "ve",
    "ll",
    "will",
    "do",
    "does",
    "did",
    "has",
    "have",
    "had",
    "remains",
    "remain",
    "ai",
    "as",
    "avons",
    "ont",
    "avoir",
    "suis",
    "sommes",
    "ne",
    "n",
    "me",
    "nous",
    "te",
    "t",
    "pas",
    "que",
    "now",
    "still",
    "also",
    "just",
    "currently",
    "then",
    "maintenant",
    "toujours",
    "encore",
    "donc",
    "alors",
    "aussi",
    "juste",
    "seulement",
    "simplement",
    "desormais",
    "for",
    "pour",
];

/// What refers to a thing named before, which may be a part of the product.
const REFERS: &[&str] = &["it", "il", "elle", "ils", "elles", "they"];

/// The agent itself, as the one who waits.
const SELF: &[&str] = &["i", "we", "je", "j", "nous", "on"];

/// What of an agent's work may wait for the person. A window, a form or another
/// agent that waits is something it tells about.
const WORK: &[&str] = &[
    "publication",
    "publier",
    "publishing",
    "release",
    "version",
    "livraison",
    "fusion",
    "merge",
    "merging",
    "pr",
    "prs",
    "mr",
    "pull",
    "request",
    "branche",
    "branches",
    "branch",
    "commit",
    "commits",
    "push",
    "pushing",
    "tag",
    "deploiement",
    "deploy",
    "deployment",
    "deploying",
    "migration",
    "mission",
    "suite",
    "rest",
    "etape",
    "step",
    "steps",
    "tache",
    "taches",
    "task",
    "tasks",
    "travail",
    "work",
    "plan",
    "correction",
    "correctif",
    "fix",
    "patch",
    "changement",
    "changements",
    "change",
    "changes",
    "decision",
    "decisions",
    "question",
    "questions",
    "point",
    "points",
    "lot",
    "installation",
    "installing",
    "suppression",
    "deleting",
    "removing",
    "relecture",
    "review",
    "phase",
    "proposition",
    "proposal",
    "choix",
    "choice",
    "ticket",
    "issue",
    "demande",
    "action",
    "actions",
    "projet",
    "project",
    "schema",
    "design",
    "maquette",
    "mockup",
    "brouillon",
    "draft",
    "rapport",
    "report",
    "spec",
    "adr",
    "tout",
    "everything",
    "all",
    "chose",
    "choses",
    "thing",
    "things",
    // How it is, with no subject: `ready and waiting for your go`.
    "ready",
    "pret",
    "prete",
    "prets",
    "done",
    "fini",
    "termine",
    "blocked",
    "bloque",
    "bloquee",
    "stuck",
    "green",
    "vert",
    "statut",
    "status",
    "besoin",
];

/// What starts another part of a statement, and what makes one of what was just
/// named.
const PARTS: &[&str] = &[
    "et", "and", "mais", "but", "donc", "so", "car", "because", "parce", "quand", "when", "si",
    "if", "ou", "or", "while", "puis", "then",
];
const RELATES: &[&str] = &["qui", "that", "which", "who"];

/// What only stresses the wait, though it reads as a negation.
const STRESSES: &[(&[&str], &[&str])] = &[
    (&["rien", "d", "autre", "que"], &["que"]),
    (&["plus", "que"], &["que"]),
    (&["nothing", "else", "but"], &[]),
    (&["nothing", "but"], &[]),
    (&["and", "nothing", "else"], &[]),
    (&["and", "nothing", "more"], &[]),
    (&["et", "rien", "d", "autre"], &[]),
    (&["et", "rien", "de", "plus"], &[]),
];

/// What the agent cannot do yet: `je ne peux pas publier sans ton accord`.
const CANNOT: &[&str] = &[
    "je ne peux pas",
    "je ne peux rien",
    "je ne peux plus",
    "on ne peut pas",
    "nous ne pouvons pas",
    "i can t",
    "i cannot",
    "i can not",
    "we can t",
    "we cannot",
];

/// What starts another statement after `and` or `et`.
const SUBJECTS: &[&str] = &[
    "je", "j", "tu", "il", "elle", "on", "nous", "vous", "ils", "elles", "i", "we", "it", "he",
    "she", "they", "this", "that", "ca", "cela",
];
const AND: &[&str] = &["et", "mais", "donc", "car", "and", "but", "so"];
/// The verbs that make of `your approval ...` a statement of its own.
const STATES: &[&str] = &[
    "est", "a", "etait", "sera", "sont", "ont", "is", "was", "has", "will", "are", "were", "had",
];
const YOUR: &[&str] = &["ton", "ta", "tes", "votre", "vos", "your"];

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
    "rien en",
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

/// Said between two things waited for, they put the second one later.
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

/// What the person is to do, after `il faut que tu`.
const DECIDES: &[&str] = &[
    "valides",
    "confirmes",
    "choisisses",
    "decides",
    "tranches",
    "dises",
    "repondes",
    "approuves",
    "donnes",
    "autorises",
    "relises",
    "testes",
    "validiez",
    "confirmiez",
    "choisissiez",
    "decidiez",
    "tranchiez",
    "disiez",
    "repondiez",
    "approuviez",
    "donniez",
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
/// They are orders at the start of what is said only: `the logs tell me what`
/// is none.
const TELL: &[&str] = &[
    "dis moi",
    "dites moi",
    "let me know",
    "tell me",
    "redis moi",
];
const POLITE: &[&str] = &[
    "please",
    "merci",
    "de",
    "stp",
    "svp",
    "s",
    "il",
    "te",
    "vous",
    "plait",
    "et",
    "and",
    "so",
    "donc",
    "alors",
    "then",
    "just",
    "mais",
    "but",
    "maintenant",
    "now",
    "could",
    "can",
    "you",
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
    "it s your call",
    "is your call",
    "that s your call",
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

/// Who a question may be for, and the words that say so before it: `Question for
/// the lead: shall I deliver?`.
const ROLES: &[&str] = &[
    "lead",
    "coordinator",
    "coordinateur",
    "coordinatrice",
    "worker",
];
const FOR: &[&str] = &[
    "question", "pour", "for", "to", "a", "au", "le", "la", "l", "the", "my", "mon", "ma", "hey",
];
/// The words of a question that tell nothing of what it asks have fewer letters, or
/// are one of these.
const TELLING: usize = 4;
const ASKING: &[&str] = &[
    "veux", "voulez", "peux", "pouvez", "dois", "doit", "faut", "want", "should", "shall", "would",
    "could",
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
    let mut words: Vec<String> = plain(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    for (said, meant) in STRESSES {
        while let Some(at) = words.windows(said.len()).position(|run| run == *said) {
            words.splice(at..at + said.len(), meant.iter().map(|w| (*w).to_owned()));
        }
    }
    words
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

/// Whether what is named second is only named, by the word `after` it.
fn goes_on(after: Option<&str>) -> bool {
    after.is_none_or(|word| FOLLOWS.contains(&word))
}

/// What a sentence says, each statement apart: a negation, or a wait, is about
/// its own. `Nothing is pushed yet, I'm waiting for your go.` says two things.
fn clauses(sentence: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    // Whether the last one names a wait and leaves its object to the next.
    let mut open = false;
    let mut add = |clause: &str, colon: bool| {
        let read = words(clause);
        if read.is_empty() {
            return;
        }
        let first = usize::from(read.len() > 1 && JOINS.contains(&read[0].as_str()));
        // `the build, your approval and ...` goes on with the list.
        let its = (first + 1..=first + 2)
            .find(|at| read.get(*at).is_some_and(|w| WORD.contains(&w.as_str())));
        let lists = YOUR.contains(&read[first].as_str())
            && its.is_some_and(|at| goes_on(read.get(at + 1).map(String::as_str)))
            && !read.iter().any(|word| STATES.contains(&word.as_str()));
        let label = read.len() <= 3 && read.iter().any(|w| WAITS.contains(&w.as_str()));
        match found.last_mut() {
            Some(last) if open => {
                last.push(' ');
                last.push_str(clause);
            }
            Some(last) if lists => {
                last.push_str(if first == 1 { " " } else { " and " });
                last.push_str(clause);
            }
            _ => found.push(clause.to_owned()),
        }
        open = colon && label;
    };
    let mut now = String::new();
    let mut chars = sentence.chars().peekable();
    while let Some(c) = chars.next() {
        let spaced = chars.peek().is_none_or(|next| next.is_whitespace());
        let ends = match c {
            ',' | ':' => spaced,
            '(' | ')' | ';' => true,
            '-' | '–' => spaced && now.ends_with(char::is_whitespace),
            _ => false,
        };
        if ends {
            add(&std::mem::take(&mut now), c == ':');
        } else {
            now.push(c);
        }
        // `... and I wait for your go` starts there.
        if c.is_whitespace() && !ends {
            let rest: String = chars.clone().take(24).collect();
            let next = words(&rest);
            let two = |word: &str, after: &str| AND.contains(&word) && SUBJECTS.contains(&after);
            if let [word, after, ..] = next.as_slice()
                && two(word, after)
                && !words(&now).is_empty()
            {
                add(&std::mem::take(&mut now), false);
            }
        }
    }
    add(&now, false);
    found
}

/// A statement as its words, between two spaces.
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

    fn word(&self, at: usize) -> &str {
        self.words.get(at).map_or("", String::as_str)
    }

    /// Whether the word at `at` is something somebody gives.
    fn given(&self, at: usize) -> bool {
        let word = self.word(at);
        let of_code = matches!(word, "call" | "input" | "sign") && {
            let next = self.word(at + 1);
            OF_CODE.contains(&next)
        };
        WORD.contains(&word) && !of_code
    }

    /// Where the statement names what only the person gives: its first word and
    /// the one after its last.
    fn asked_of_them(&self, to: Speaks) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        for at in 0..self.words.len() {
            if to == Speaks::ToThePerson {
                let given = (at + 1..=at + 2).find(|next| self.given(*next));
                if let Some(given) = given.filter(|_| YOUR.contains(&self.word(at))) {
                    found.push((at, given + 1));
                }
                let from_you = matches!(
                    (self.word(at + 1), self.word(at + 2)),
                    ("de", "toi" | "vous") | ("from", "you")
                );
                if self.given(at) && from_you {
                    found.push((at, at + 3));
                }
            }
            if self.person(at) {
                // `the person's yes`.
                let after = (at + 2..=at + 3).find(|next| self.given(*next));
                if let Some(given) = after.filter(|_| self.word(at + 1) == "s") {
                    found.push((at, given + 1));
                }
                // `le oui de la personne`.
                let back = |n: usize| at.checked_sub(n);
                let of = (1..=2)
                    .filter_map(back)
                    .any(|i| matches!(self.word(i), "de" | "d" | "of" | "from"));
                let given = (1..=4).filter_map(back).find(|i| self.given(*i));
                if let Some(given) = given.filter(|_| of) {
                    found.push((given, at + 1));
                }
            }
        }
        found
    }

    /// Whether the words from `from` to `to` say `the user`, which is also who
    /// uses what the agent makes.
    fn of_a_user(&self, (from, to): (usize, usize)) -> bool {
        self.words[from.min(to)..to.min(self.words.len())]
            .iter()
            .any(|w| {
                matches!(
                    w.as_str(),
                    "user" | "human" | "utilisateur" | "utilisatrice" | "humain"
                )
            })
    }

    /// Whether the wait said at `at` is the agent's, or that of its work, and not
    /// that of a window or of somebody it tells about. `user` when the one it waits
    /// for is only called so.
    fn is_its_own(&self, at: usize, user: bool) -> bool {
        let is_in = |words: &[&str], word: &String| words.contains(&word.as_str());
        let named = |words: &[String]| -> Vec<String> {
            let named = words.iter().filter(|word| {
                !is_in(NAMES_NOBODY, word) && !word.chars().all(|c| c.is_ascii_digit())
            });
            named.cloned().collect()
        };
        let mut end = at;
        // `J'ai fini et attends ton accord`: who waits is said before.
        let who = loop {
            let start = self.words[..end]
                .iter()
                .rposition(|word| is_in(PARTS, word));
            let part = &self.words[start.map_or(0, |i| i + 1)..end];
            match start {
                Some(before)
                    if part.iter().all(|word| is_in(NAMES_NOBODY, word))
                        && !part.iter().any(|word| is_in(REFERS, word)) =>
                {
                    end = before;
                }
                _ => break part,
            }
        };
        let near = who
            .iter()
            .rfind(|word| is_in(SELF, word) || !is_in(NAMES_NOBODY, word));
        if near.is_some_and(|word| is_in(SELF, word))
            || !user
                && who.first().is_some_and(|word| is_in(SELF, word))
                && !who.iter().any(|word| is_in(RELATES, word))
        {
            return true;
        }
        // `une décision qui attend ton accord`.
        let who = match who.iter().rposition(|word| is_in(RELATES, word)) {
            Some(link) if named(&who[link + 1..]).is_empty() && link > 0 => {
                &who[link.saturating_sub(2)..link]
            }
            Some(link) => &who[link + 1..],
            None => who,
        };
        let refers = who.iter().any(|word| is_in(REFERS, word));
        if user && refers && !matches!(self.word(at), "faut" | "manque") {
            return false;
        }
        let named = named(who);
        named.is_empty() || named.iter().any(|word| is_in(WORK, word))
    }

    /// `I can't merge without your approval`.
    fn cannot_without(&self, asked: &[(usize, usize)]) -> bool {
        self.says(CANNOT)
            && asked.iter().any(|(from, _)| {
                let before = from.checked_sub(1).map(|at| self.word(at));
                before.is_some_and(|word| matches!(word, "sans" | "without"))
            })
    }

    /// `waiting for you`, `j'attends la personne`, `j'attends que tu valides`.
    fn waits_for_them(&self, at: usize, to: Speaks) -> bool {
        let word = self.word(at);
        if to == Speaks::ToThePerson {
            let that_you = |next: usize| {
                self.word(next) == "que" && matches!(self.word(next + 1), "tu" | "vous")
            };
            match word {
                "attends" | "attend" | "attendons" | "besoin" if that_you(at + 1) => {
                    return self.is_its_own(at, false);
                }
                "faut" | "manque" if that_you(at + 1) => {
                    return DECIDES.contains(&self.word(at + 3));
                }
                "need" | "needs" if self.word(at + 1) == "you" && self.word(at + 2) == "to" => {
                    return self.is_its_own(at, false);
                }
                _ => {}
            }
        }
        let waits = matches!(
            word,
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
            && (1..=4).any(|step| {
                let next = at + step;
                let between = &self.words[at + 1..next.min(self.words.len())];
                let linked = between.iter().all(|w| {
                    matches!(
                        w.as_str(),
                        "for" | "on" | "the" | "la" | "l" | "only" | "que" | "still" | "toujours"
                    )
                });
                let you = to == Speaks::ToThePerson
                    && between.iter().any(|w| matches!(w.as_str(), "for" | "on"))
                    && self.word(next) == "you";
                linked
                    && (self.person(next) || you)
                    && self.is_its_own(at, self.of_a_user((next, next + 1)))
            })
    }

    /// Whether the wait said at `at` bears on the words from `from` to `to`.
    fn bears_on(&self, at: usize, (from, to): (usize, usize)) -> bool {
        let is_in = |words: &[&str], word: &String| words.contains(&word.as_str());
        if at < from {
            let between = &self.words[at + 1..from];
            if between.iter().all(|word| is_in(BETWEEN, word)) {
                return true;
            }
            // `the build and your approval`.
            return between.last().is_some_and(|word| is_in(JOINS, word))
                && goes_on(self.words.get(to).map(String::as_str))
                && !between
                    .iter()
                    .any(|word| is_in(APART, word) || is_in(LATER, word));
        }
        let between = &self.words[to.min(at)..at];
        match between.first() {
            None => MISSING.contains(&self.word(at)),
            Some(first) => is_in(LINKS, first) && between.iter().all(|word| is_in(LINKED, word)),
        }
    }

    fn waits(&self, to: Speaks) -> bool {
        if self.says(NOT) {
            return false;
        }
        let asked = self.asked_of_them(to);
        if self.cannot_without(&asked) {
            return true;
        }
        let theirs = |at: usize, given: (usize, usize)| {
            self.bears_on(at, given) && (at > given.0 || self.is_its_own(at, self.of_a_user(given)))
        };
        (0..self.words.len())
            .filter(|at| WAITS.contains(&self.word(*at)))
            .any(|at| self.waits_for_them(at, to) || asked.iter().any(|given| theirs(at, *given)))
    }

    /// Whether it only supposes.
    fn supposes(&self) -> bool {
        SUPPOSES.contains(&self.word(0))
    }

    fn hands_over(&self) -> bool {
        if self.says(NOT) {
            return false;
        }
        self.says(YOURS)
            || TELL.iter().any(|tell| {
                let tell = format!(" {tell} ");
                let Some((before, after)) = self.joined.split_once(&tell) else {
                    return false;
                };
                let next = after.split(' ').next().unwrap_or_default();
                before.split_whitespace().all(|word| POLITE.contains(&word)) && WHAT.contains(&next)
            })
    }

    /// Whether a question can only be for the person: it names them, or asks for
    /// their approval.
    fn is_for_the_person(&self, to: Speaks) -> bool {
        let named = |at: usize| self.person(at) && !self.of_a_user((at, at + 1));
        (0..self.words.len()).any(named)
            || self
                .asked_of_them(to)
                .iter()
                .any(|(from, end)| (*from..*end).any(|at| APPROVAL.contains(&self.word(at))))
    }

    /// Whether the question that ends the message is for somebody who reads it.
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
    /// It is only the question the message ends with, and it neither names the
    /// person nor asks for their approval: weaker than words that say it.
    pub(crate) asks: bool,
}

/// The questions of a message, to know them again.
pub(crate) fn questions(text: &str) -> Vec<String> {
    let mut asked = sentences(&unquoted(text));
    asked.retain(|sentence| sentence.ends_with('?'));
    asked
}

/// Whether `asked` and `question` ask the same: half of the telling words of the
/// shorter one are in the other, two at least.
pub(crate) fn is_the_same_question(asked: &str, question: &str) -> bool {
    let telling = |text: &str| -> BTreeSet<String> {
        let mut told = words(text);
        told.retain(|word| word.chars().count() >= TELLING && !ASKING.contains(&word.as_str()));
        told.into_iter().collect()
    };
    let (asked, question) = (telling(asked), telling(question));
    let shared = asked.intersection(&question).count();
    shared >= 2 && shared * 2 >= asked.len().min(question.len())
}

/// Whether the question that ends `text` says that it is for another agent: the one
/// called `writer`, or a role.
pub(crate) fn asks_an_agent(text: &str, writer: Option<&str>) -> bool {
    let bare: String = text.chars().filter(|c| !matches!(c, '`' | '*')).collect();
    let Some(question) = sentences(&bare).pop() else {
        return false;
    };
    let Some((before, _)) = question.split_once([',', ':']) else {
        return false;
    };
    let mut to = words(before);
    if writer.is_some_and(|writer| to.ends_with(&words(writer)) && !words(writer).is_empty()) {
        to.truncate(to.len() - writer.map_or(0, |writer| words(writer).len()));
        return to.iter().all(|word| FOR.contains(&word.as_str()));
    }
    to.pop().is_some_and(|last| ROLES.contains(&last.as_str()))
        && to.iter().all(|word| FOR.contains(&word.as_str()))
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
        let whole = read(sentence);
        if whole.supposes() {
            return false;
        }
        let courtesy = whole.says(COURTESY);
        let named = (0..whole.words.len()).any(|at| whole.person(at));
        clauses(sentence).iter().map(|clause| read(clause)).any(|clause| {
            !clause.supposes()
                && (clause.waits(to)
                    || to == Speaks::ToThePerson && !courtesy && clause.hands_over())
        })
            // `Question for the person: ...?`
            || named && sentence.ends_with('?') && whole.says(&["question pour", "question for"])
    });
    if let Some(sentence) = said {
        return Some(Found {
            sentence: shown(sentence),
            asks: false,
        });
    }
    let question = &sentences[last];
    if !question.ends_with('?') {
        return None;
    }
    let question = read(question);
    let rhetorical = RHETORICAL.contains(&question.word(0));
    let theirs = !rhetorical && question.is_for_the_person(to);
    let asks = !question.says(COURTESY) && (theirs || question.asks_them());
    asks.then(|| Found {
        sentence: shown(&sentences[last]),
        asks: !theirs,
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
