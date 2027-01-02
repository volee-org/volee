//! The closed lists of the rule. They are short on purpose: an entry is there
//! for a case of ADR 0093, or because it is grammar. A word that is missing
//! costs a question; one too many can join two works that are not the same.

/// What is done, and not to what: no subject. The verbs are written in full,
/// not by their start as in [`crate::choice`]: `check*` would take `checkout`.
/// A word that is also a thing (`search`, `list`, `review`, `build`) is not here.
pub(super) const WORK: &[&str] = &[
    // The kinds of work, and what every request says.
    "finish",
    "finishes",
    "redesign",
    "new",
    "version",
    "versions",
    "current",
    "variation",
    "variations",
    "page",
    "pages",
    "bring",
    "work",
    "finir",
    "finis",
    "termine",
    "terminer",
    "refonte",
    "nouveau",
    "nouveaux",
    "nouvelle",
    "nouvelles",
    "actuel",
    "actuelle",
    "travail",
    // What a number is the number of.
    "issue",
    "issues",
    "bug",
    "bugs",
    "ticket",
    "tickets",
    "pr",
    "prs",
];

/// The verbs of [`crate::choice`], in the forms a request is written in.
pub(super) const VERBS: &[&str] = &[
    "fix",
    "fixes",
    "fixing",
    "repair",
    "add",
    "adds",
    "adding",
    "implement",
    "write",
    "rewrite",
    "refactor",
    "create",
    "make",
    "replace",
    "migrate",
    "remove",
    "delete",
    "develop",
    "tidy",
    "clean",
    "rename",
    "prepare",
    "reorder",
    "look",
    "check",
    "explore",
    "find",
    "investigate",
    "explain",
    "compare",
    "read",
    "verify",
    "corrige",
    "corriger",
    "repare",
    "reparer",
    "ajoute",
    "ajouter",
    "ecris",
    "ecrire",
    "reecris",
    "reecrire",
    "refais",
    "refaire",
    "cree",
    "creer",
    "remplace",
    "remplacer",
    "modifie",
    "modifier",
    "supprime",
    "supprimer",
    "fais",
    "faire",
    "migre",
    "migrer",
    "ranger",
    "nettoie",
    "nettoyer",
    "renomme",
    "renommer",
    "trier",
    "regarde",
    "regarder",
    "verifie",
    "verifier",
    "explique",
    "expliquer",
    "cherche",
    "chercher",
    "lis",
    "lire",
    "trouve",
    "trouver",
];

/// Grammar that the empty words of a name leave in, because a name is cut
/// from one short line. What changes the sense (`not`, `without`) stays a word.
pub(super) const GRAMMAR: &[&str] = &[
    "as", "be", "been", "by", "from", "had", "has", "have", "he", "if", "into", "she", "so",
    "them", "then", "there", "these", "they", "those", "up", "was", "we", "were", "you", "your",
    "cet", "cette", "ces", "donc", "elle", "elles", "il", "ils", "leur", "leurs", "nous", "ont",
    "par", "si", "sur", "vous", "y",
];

/// Numbers in letters, and what they say.
pub(super) const NUMBERS: &[(&str, &str)] = &[
    ("two", "2"),
    ("three", "3"),
    ("four", "4"),
    ("five", "5"),
    ("six", "6"),
    ("seven", "7"),
    ("eight", "8"),
    ("nine", "9"),
    ("ten", "10"),
    ("deux", "2"),
    ("trois", "3"),
    ("quatre", "4"),
    ("cinq", "5"),
    ("sept", "7"),
    ("huit", "8"),
    ("neuf", "9"),
    ("dix", "10"),
];

/// French, then the English word it is read as.
pub(super) const PAIRS: &[(&str, &str)] = &[
    ("panier", "cart"),
    ("paiement", "checkout"),
    ("remboursement", "refund"),
];

/// The one family of areas that is fixed: its words never look alike.
pub(super) const SITE: &[&str] = &[
    "site",
    "website",
    "doc",
    "documentation",
    "guide",
    "readme",
    "logo",
    "demo",
];

/// Before a number, they say that it is a landmark and not the subject.
pub(super) const LANDMARKS: &[&str] = &[
    "after", "before", "like", "since", "than", "apres", "avant", "comme", "depuis",
];

/// Between a landmark and its number: `after the pull request #12`.
pub(super) const BETWEEN: &[&str] = &[
    "the", "issue", "issues", "pr", "prs", "pull", "request", "requests", "bug", "ticket", "and",
    "or", "l", "la", "le", "les", "et", "ou",
];
