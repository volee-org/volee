//! What volee itself says inside an explanation, in the person's language
//! (ADR 0092).
//!
//! It is the one place where volee's own words are not English. The person
//! decided that everything inside the explanation of a change is in their
//! language: the text, which the session writes, and also the sentences
//! around it, which say what volee thinks of that text ("an opinion", "7 of 8
//! links found"). The session they judge does not write those: they are
//! here, written once and read by a person, one function per sentence, each
//! taking its numbers.
//!
//! This file holds that table and nothing else of the interface: the frame
//! of a window, the footer bar and every other screen stay English.
//!
//! Two languages have a table: English and French. Any other gets the text
//! of the session in that language and these sentences in English, and
//! [`Said::no_table`] is the line that says so.

use crate::explain::{Ask, WORDS};

/// A language volee has its own sentences in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tongue {
    /// English, and the fallback of every language with no table.
    English,
    /// French.
    French,
}

impl Tongue {
    /// The table of a language as a person names it, when there is one. The
    /// name is matched whole or by its first word, with case and accents
    /// ignored: "français", "Francais", `fr`, `fr-FR`, `fr_CA`, "French",
    /// "french (France)", "Französisch" are French; "en", "en-GB", "English",
    /// "anglais", "Englisch" are English.
    #[must_use]
    pub fn of(named: &str) -> Option<Self> {
        let named: String = named
            .trim()
            .chars()
            .flat_map(char::to_lowercase)
            .map(plain)
            .collect();
        let head = named.split(['-', '_', ' ', '(']).next().unwrap_or_default();
        let is = |names: &[&str]| names.contains(&head) || names.contains(&named.as_str());
        if is(&["fr", "fra", "french", "francais", "franzosisch"]) {
            Some(Self::French)
        } else if is(&["en", "eng", "english", "anglais", "englisch"]) {
            Some(Self::English)
        } else {
            None
        }
    }
}

/// A letter without its accent, for the few that a name of these languages
/// carries.
fn plain(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        other => other,
    }
}

/// A number with its thousands apart, as the language writes them.
fn figure(tongue: Tongue, number: u64) -> String {
    let digits = number.to_string();
    let apart = match tongue {
        Tongue::English => ',',
        // A space that does not break.
        Tongue::French => '\u{a0}',
    };
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(apart);
        }
        out.push(digit);
    }
    out
}

/// volee's own sentences inside an explanation, in one language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    tongue: Tongue,
    /// The language asked, when volee has no table for it.
    without: Option<String>,
}

impl Said {
    /// The sentences for the language the person named; English when the
    /// name is absent or has no table.
    #[must_use]
    pub fn for_language(named: Option<&str>) -> Self {
        let named = named.map(str::trim).filter(|named| !named.is_empty());
        let tongue = named.and_then(Tongue::of);
        Self {
            tongue: tongue.unwrap_or(Tongue::English),
            without: named.filter(|_| tongue.is_none()).map(str::to_owned),
        }
    }

    /// The language of these sentences.
    #[must_use]
    pub fn tongue(&self) -> Tongue {
        self.tongue
    }

    fn pick(&self, english: &str, french: &str) -> String {
        match self.tongue {
            Tongue::English => english,
            Tongue::French => french,
        }
        .to_owned()
    }

    /// The name of a language inside a sentence: its own name in the language
    /// of these sentences when volee knows it ("français", never `fr-FR`),
    /// else what was typed.
    fn name_of(&self, named: &str) -> String {
        match (self.tongue, Tongue::of(named)) {
            (Tongue::English, Some(Tongue::English)) => "English",
            (Tongue::English, Some(Tongue::French)) => "French",
            (Tongue::French, Some(Tongue::English)) => "anglais",
            (Tongue::French, Some(Tongue::French)) => "français",
            (_, None) => named.trim(),
        }
        .to_owned()
    }

    fn number(&self, number: u64) -> String {
        figure(self.tongue, number)
    }

    /// The line that says these sentences are English because volee has none
    /// in the language asked; `None` when it has them.
    #[must_use]
    pub fn no_table(&self) -> Option<String> {
        self.without.as_ref().map(|language| {
            format!("volee has no sentences of its own in {language}: its own lines are in English")
        })
    }

    /// One of the nineteen words of the titles and of the legend, by its key
    /// ([`WORDS`]). A key that is not one of them gives nothing.
    #[must_use]
    pub fn word(&self, key: &str) -> Option<&'static str> {
        let english = WORDS.iter().find(|(known, _)| *known == key)?.1;
        Some(match self.tongue {
            Tongue::English => english,
            Tongue::French => match key {
                "what" => "Ce qui change",
                "why" => "Pourquoi",
                "look_first" => "À regarder en premier",
                "not_in_it" => "Ce qui n'y est pas",
                "parts" => "Les parties touchées",
                "no_flow" => "Pas de parcours",
                "file" => "fichier",
                "files" => "fichiers",
                "touched" => "touchée",
                "not_touched" => "non touchée",
                "depends_on" => "dépend de",
                "new_link" => "nouveau lien",
                "added_in" => "ajouté dans",
                "link_added" => "lien ajouté",
                "added" => "ajouté",
                "removed" => "retiré",
                "changed" => "modifié",
                "renamed" => "renommé",
                "not_found" => "introuvable",
                _ => english,
            },
        })
    }

    // Whose word it is, and of what.

    /// "AI explanation · an opinion".
    #[must_use]
    pub fn opinion(&self) -> String {
        self.pick(
            "AI explanation · an opinion",
            "explication de l'IA · un avis",
        )
    }

    /// "of 4f1c2ab": the commit an explanation was written for.
    #[must_use]
    pub fn of_commit(&self, tip: &str) -> String {
        match self.tongue {
            Tongue::English => format!("of {tip}"),
            Tongue::French => format!("du commit {tip}"),
        }
    }

    /// Said of an explanation whose commit is no longer the last one.
    #[must_use]
    pub fn not_current(&self, tip: &str) -> String {
        match self.tongue {
            Tongue::English => format!("of {tip}, not of the last commit"),
            Tongue::French => format!("du commit {tip}, pas du dernier"),
        }
    }

    /// "written with the review, in one pass".
    #[must_use]
    pub fn with_review(&self) -> String {
        self.pick(
            "written with the review, in one pass",
            "écrite avec la relecture, en une passe",
        )
    }

    // What it cost: the time first, then the tokens, then the equivalent.

    /// "41 s".
    #[must_use]
    pub fn seconds(&self, seconds: u64) -> String {
        format!("{}\u{a0}s", self.number(seconds))
    }

    /// "227,000 tokens read".
    #[must_use]
    pub fn tokens_read(&self, tokens: u64) -> String {
        match self.tongue {
            Tongue::English => format!("{} tokens read", self.number(tokens)),
            Tongue::French => format!("{} jetons lus", self.number(tokens)),
        }
    }

    /// "7,000 written".
    #[must_use]
    pub fn tokens_written(&self, tokens: u64) -> String {
        match self.tongue {
            Tongue::English => format!("{} written", self.number(tokens)),
            Tongue::French => format!("{} écrits", self.number(tokens)),
        }
    }

    /// "answered by claude-haiku-5-5".
    #[must_use]
    pub fn answered_by(&self, model: &str) -> String {
        match self.tongue {
            Tongue::English => format!("answered by {model}"),
            Tongue::French => format!("réponse de {model}"),
        }
    }

    /// The equivalent in money of a session, which is not a bill.
    #[must_use]
    pub fn equivalent(&self, usd: f64) -> String {
        match self.tongue {
            Tongue::English => format!("an equivalent of {usd:.3} USD, not a bill"),
            Tongue::French => format!(
                "l'équivalent de {} USD, pas une facture",
                format!("{usd:.3}").replace('.', ",")
            ),
        }
    }

    /// "asked again: nothing was spent".
    #[must_use]
    pub fn cost_nothing(&self) -> String {
        self.pick(
            "already written for this commit: nothing was spent",
            "déjà écrite pour ce commit\u{a0}: rien n'a été dépensé",
        )
    }

    // The language.

    /// "in French: the language chosen in volee", or the guess.
    #[must_use]
    pub fn language(&self, asked: &str, chosen: bool) -> String {
        let asked = self.name_of(asked);
        match (self.tongue, chosen) {
            (Tongue::English, true) => format!("in {asked}: the language chosen in volee"),
            (Tongue::English, false) => format!("in {asked}: a guess, not yet chosen in volee"),
            (Tongue::French, true) => format!("en {asked}\u{a0}: la langue choisie dans volee"),
            (Tongue::French, false) => {
                format!("en {asked}\u{a0}: langue supposée, pas encore choisie dans volee")
            }
        }
    }

    /// "asked in German, came back in French".
    #[must_use]
    pub fn came_back(&self, asked: &str, back: &str) -> String {
        let (asked, back) = (self.name_of(asked), self.name_of(back));
        match self.tongue {
            Tongue::English => format!("asked in {asked}, came back in {back}"),
            Tongue::French => format!("demandée en {asked}, revenue en {back}"),
        }
    }

    /// "names of the code as they are".
    #[must_use]
    pub fn code_names(&self) -> String {
        self.pick("names of the code as they are", "noms du code tels quels")
    }

    /// Said when the answer of the session could not be read in its parts.
    #[must_use]
    pub fn plain_text(&self) -> String {
        self.pick(
            "the session did not answer in the form asked: its text, as it wrote it",
            "la session n'a pas répondu dans la forme demandée\u{a0}: son texte, tel quel",
        )
    }

    // The places.

    /// "↵ opens this line in the code".
    #[must_use]
    pub fn opens_line(&self) -> String {
        self.pick(
            "↵ opens this line in the code",
            "↵ ouvre cette ligne dans le code",
        )
    }

    /// "2 places left out: not in the code at this commit".
    #[must_use]
    pub fn places_dropped(&self, dropped: u64) -> String {
        match (self.tongue, dropped) {
            (Tongue::English, 1) => "1 place left out: not in the code at this commit".to_owned(),
            (Tongue::English, n) => format!("{n} places left out: not in the code at this commit"),
            (Tongue::French, 1) => "1 endroit écarté\u{a0}: absent du code à ce commit".to_owned(),
            (Tongue::French, n) => {
                format!("{n} endroits écartés\u{a0}: absents du code à ce commit")
            }
        }
    }

    // The diagrams.

    /// Said of the parts touched, which volee draws itself.
    #[must_use]
    pub fn drawn_by_volee(&self) -> String {
        self.pick(
            "drawn by volee from git and the manifests · no model · exact",
            "dessiné par volee depuis git et les fichiers des paquets · sans modèle · exact",
        )
    }

    /// The title of the box of the files that are in no part: "outside
    /// packages". It is the title of a box: sixteen characters at most.
    #[must_use]
    pub fn outside_the_parts(&self) -> String {
        self.pick("outside packages", "hors des paquets")
    }

    /// "written in French".
    #[must_use]
    pub fn written_in(&self, asked: &str) -> String {
        let asked = self.name_of(asked);
        match self.tongue {
            Tongue::English => format!("written in {asked}"),
            Tongue::French => format!("écrite en {asked}"),
        }
    }

    /// `text` between the quotation marks of the language: « » with a space
    /// that does not break inside in French, “ ” otherwise.
    #[must_use]
    pub fn quoted(&self, text: &str) -> String {
        match self.tongue {
            Tongue::English => format!("\u{201c}{text}\u{201d}"),
            Tongue::French => format!("\u{ab}\u{a0}{text}\u{a0}\u{bb}"),
        }
    }

    /// "found", said of one link of a flow.
    #[must_use]
    pub fn found(&self) -> String {
        self.pick("found", "trouvé")
    }

    /// "AI drawing · an opinion".
    #[must_use]
    pub fn ai_drawing(&self) -> String {
        self.pick("AI drawing · an opinion", "dessin de l'IA · un avis")
    }

    /// The title of a flow before anything is asked.
    #[must_use]
    pub fn a_path(&self) -> String {
        self.pick("A path", "Un parcours")
    }

    /// "7 of 8 links found in the code at 4f1c2ab".
    #[must_use]
    pub fn links_found(&self, found: u64, of: u64, tip: &str) -> String {
        match (self.tongue, of) {
            (Tongue::English, 1) => format!("{found} of 1 link found in the code at {tip}"),
            (Tongue::English, _) => format!("{found} of {of} links found in the code at {tip}"),
            (Tongue::French, 1) => format!("{found} lien sur 1 trouvé dans le code à {tip}"),
            (Tongue::French, _) => match found {
                0 | 1 => format!("{found} lien sur {of} trouvé dans le code à {tip}"),
                _ => format!("{found} liens sur {of} trouvés dans le code à {tip}"),
            },
        }
    }

    /// "1 not found, drawn dotted".
    #[must_use]
    pub fn not_found_dotted(&self, missing: u64) -> String {
        match self.tongue {
            Tongue::English => format!("{missing} not found, drawn dotted"),
            Tongue::French if missing > 1 => format!("{missing} introuvables, en pointillé"),
            Tongue::French => format!("{missing} introuvable, en pointillé"),
        }
    }

    /// "one path, of 3 parts touched". The number is the one the drawing of
    /// the parts shows: one count for both.
    #[must_use]
    pub fn one_path(&self, parts: u64) -> String {
        match self.tongue {
            Tongue::English => format!("one path, of {parts} parts touched"),
            Tongue::French => format!("un seul parcours, sur {parts} parties touchées"),
        }
    }

    /// "the AI names 2 more, not drawn:", before their list.
    #[must_use]
    pub fn other_paths(&self, others: u64) -> String {
        match (self.tongue, others) {
            (Tongue::English, 1) => "the AI names 1 more, not drawn:".to_owned(),
            (Tongue::English, n) => format!("the AI names {n} more, not drawn:"),
            (Tongue::French, 1) => "l'IA en cite 1 autre, non dessiné\u{a0}:".to_owned(),
            (Tongue::French, n) => format!("l'IA en cite {n} autres, non dessinés\u{a0}:"),
        }
    }

    /// "12 steps, 10 drawn": said when the session gave more than are kept.
    #[must_use]
    pub fn steps_drawn(&self, given: u64, drawn: u64) -> String {
        match self.tongue {
            Tongue::English => format!("{given} steps, {drawn} drawn"),
            Tongue::French => format!("{given} étapes, {drawn} dessinées"),
        }
    }

    /// "and 2 more", after a list that was bounded.
    #[must_use]
    pub fn and_more(&self, more: u64) -> String {
        match self.tongue {
            Tongue::English => format!("and {more} more"),
            Tongue::French if more > 1 => format!("et {more} autres"),
            Tongue::French => format!("et {more} autre"),
        }
    }

    /// What a drawing whose links all exist still does not prove.
    #[must_use]
    pub fn what_found_means(&self, tip: &str) -> String {
        match self.tongue {
            Tongue::English => format!(
                "volee opened each file at {tip} and looked for the name on that line. A drawing \
                 whose links all exist can still leave out the one that matters: it is an \
                 opinion, and it gates nothing."
            ),
            Tongue::French => format!(
                "volee a ouvert chaque fichier à {tip} et cherché le nom sur cette ligne. Un \
                 dessin dont tous les liens existent peut encore oublier celui qui compte\u{a0}: \
                 c'est un avis, et il ne bloque rien."
            ),
        }
    }

    /// Said where a flow would be, before an explanation is asked.
    #[must_use]
    pub fn flow_not_asked(&self) -> String {
        self.pick(
            "not asked: it is drawn with the explanation, when the change has a path worth one",
            "pas demandé\u{a0}: il est dessiné avec l'explication, quand un parcours aide à comprendre",
        )
    }

    // Before it is asked.

    /// "No explanation of this change yet."
    #[must_use]
    pub fn none_yet(&self) -> String {
        self.pick(
            "No explanation of this change yet.",
            "Pas encore d'explication pour ce changement.",
        )
    }

    /// "Nothing was asked, nothing was spent."
    #[must_use]
    pub fn nothing_spent(&self) -> String {
        self.pick(
            "Nothing was asked, nothing was spent.",
            "Rien n'a été demandé, rien dépensé.",
        )
    }

    /// "Your setting: only on a key", for a value of the setting
    /// `review.explain` (`on_a_key`, `several_parts`, `always`).
    #[must_use]
    pub fn setting(&self, value: &str) -> String {
        let (english, french) = match value {
            "several_parts" => (
                "ahead of time when several parts are touched",
                "préparée d'avance quand plusieurs parties sont touchées",
            ),
            "always" => ("always ahead of time", "toujours préparée d'avance"),
            _ => ("only on a key", "seulement sur une touche"),
        };
        match self.tongue {
            Tongue::English => format!("Your setting: {english}"),
            Tongue::French => format!("Votre réglage\u{a0}: {french}"),
        }
    }

    /// "ASK THE REVIEW SESSION".
    #[must_use]
    pub fn ask_title(&self) -> String {
        self.pick(
            "Ask the review session",
            "Demander à la session de relecture",
        )
    }

    /// "the price is said before, nothing leaves before ↵".
    #[must_use]
    pub fn price_first(&self) -> String {
        self.pick(
            "the price is said before, nothing leaves before ↵",
            "le coût est affiché avant, rien ne part avant ↵",
        )
    }

    /// The name of one of the three things to ask for.
    #[must_use]
    pub fn ask(&self, ask: Ask) -> String {
        match ask {
            Ask::Both => self.pick(
                "The explanation and the review, in one pass",
                "L'explication et la relecture, en une passe",
            ),
            Ask::Explain => self.pick("The explanation alone", "L'explication seule"),
            Ask::Review => self.pick("The review alone", "La relecture seule"),
        }
    }

    /// What one of the three gives.
    #[must_use]
    pub fn ask_gives(&self, ask: Ask) -> String {
        match ask {
            Ask::Both => self.pick(
                "remarks at their line, then what changes and why",
                "des remarques à leur ligne, puis ce qui change et pourquoi",
            ),
            Ask::Explain => self.pick(
                "what changes, why, what to look at first, a path if it helps",
                "ce qui change, pourquoi, quoi regarder en premier, un parcours s'il aide",
            ),
            Ask::Review => self.pick("remarks at their line", "des remarques à leur ligne"),
        }
    }

    /// "about 35 s · about 180,000 tokens read, 7,000 written". The tokens are
    /// rounded here ([`crate::explain::about`]): an estimate is never said to
    /// the unit. The seconds are as they are.
    #[must_use]
    pub fn estimate(&self, seconds: u64, read: u64, written: u64) -> String {
        let (seconds, read, written) = (
            self.number(seconds),
            self.number(crate::explain::about(read)),
            self.number(crate::explain::about(written)),
        );
        match self.tongue {
            Tongue::English => {
                format!("about {seconds}\u{a0}s · about {read} tokens read, {written} written")
            }
            Tongue::French => {
                format!("environ {seconds}\u{a0}s · environ {read} jetons lus, {written} écrits")
            }
        }
    }

    /// Where the figures of an estimate come from: volee's trial, or as many
    /// sessions of this machine.
    #[must_use]
    pub fn estimate_from(&self, sessions: u64) -> String {
        match (self.tongue, sessions) {
            (Tongue::English, 0) => {
                "the figures of volee's trial, until this machine has its own".to_owned()
            }
            (Tongue::French, 0) => {
                "les chiffres de l'essai de volee, en attendant ceux de cette machine".to_owned()
            }
            (Tongue::English, 1) => "from the last session of this machine".to_owned(),
            (Tongue::French, 1) => "d'après la dernière session de cette machine".to_owned(),
            (Tongue::English, n) => format!("from the last {n} sessions of this machine"),
            (Tongue::French, n) => {
                format!("d'après les {n} dernières sessions de cette machine")
            }
        }
    }

    /// The time first, then the tokens, and money as an equivalent.
    #[must_use]
    pub fn what_it_spends(&self) -> String {
        self.pick(
            "The time first, then the tokens, which count in your quota: a few cents at most as \
             an equivalent.",
            "Le temps en premier, puis les jetons, qui comptent dans votre quota\u{a0}: quelques \
             centimes au plus en équivalent.",
        )
    }

    /// What the session may do, and what is kept of it.
    #[must_use]
    pub fn read_only_and_kept(&self, tip: &str) -> String {
        match self.tongue {
            Tongue::English => format!(
                "A read-only session: it reads the change at {tip} and writes nothing in the \
                 repository. What it writes is kept for this commit: opening it again costs \
                 nothing."
            ),
            Tongue::French => format!(
                "Une session en lecture seule\u{a0}: elle lit le changement à {tip} et n'écrit rien \
                 dans le dépôt. Ce qu'elle écrit est gardé pour ce commit\u{a0}: le rouvrir ne coûte \
                 rien."
            ),
        }
    }

    /// "It will be written in French".
    #[must_use]
    pub fn will_be_in(&self, asked: &str) -> String {
        let asked = self.name_of(asked);
        match self.tongue {
            Tongue::English => format!("It will be written in {asked}"),
            Tongue::French => format!("Elle sera écrite en {asked}"),
        }
    }

    // While it is written, and when it is not.

    /// "Being written for 12 s".
    #[must_use]
    pub fn writing(&self, seconds: u64) -> String {
        match self.tongue {
            Tongue::English => format!("Being written for {}\u{a0}s", self.number(seconds)),
            Tongue::French => format!("En cours d'écriture depuis {}\u{a0}s", self.number(seconds)),
        }
    }

    /// "It failed: why". The reason is the program's own words, as they
    /// are.
    #[must_use]
    pub fn failed(&self, why: &str) -> String {
        match self.tongue {
            Tongue::English => format!("It failed: {why}"),
            Tongue::French => format!("Elle a échoué\u{a0}: {why}"),
        }
    }

    /// Said of a change too large to be explained: nothing is asked.
    #[must_use]
    pub fn too_large(&self, kilobytes: u64, most: u64) -> String {
        let (kilobytes, most) = (self.number(kilobytes), self.number(most));
        match self.tongue {
            Tongue::English => format!(
                "This change is too large to be explained: a diff of {kilobytes} KB, and volee \
                 asks nothing above {most} KB. The parts touched stay."
            ),
            Tongue::French => format!(
                "Ce changement est trop grand pour être expliqué\u{a0}: un diff de {kilobytes} Ko, et \
                 volee ne demande rien au-dessus de {most} Ko. Les parties touchées restent."
            ),
        }
    }

    /// "It was stopped: nothing is kept of it."
    #[must_use]
    pub fn stopped(&self) -> String {
        self.pick(
            "It was stopped: nothing is kept of it.",
            "Elle a été arrêtée\u{a0}: rien n'en est gardé.",
        )
    }

    // The hints of keys inside the pane: what each key does, never the key.

    /// What a key inside the pane does, by its name in English. A name that
    /// is not one of them is given back as it is.
    #[must_use]
    pub fn hint(&self, english: &str) -> String {
        let french = match english {
            "a place" => "un endroit",
            "go to it" => "y aller",
            "the diagrams" => "les schémas",
            "the text" => "le texte",
            "a part, a step" => "une partie, une étape",
            "go to that line" => "aller à cette ligne",
            "copy as Mermaid text" => "copier en texte Mermaid",
            "ask" => "demander",
            "ask again" => "redemander",
            "ask for both" => "demander les deux",
            "choose" => "choisir",
            "stop the writing" => "arrêter l'écriture",
            "back to the diff" => "retour au diff",
            "changes when it is written" => "pour choisir quand elle est écrite",
            "to change it" => "pour la changer",
            other => other,
        };
        self.pick(english, french)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_matched_by_its_usual_names_case_and_accents_ignored() {
        for french in [
            "français",
            "Francais",
            "FRANÇAIS",
            "fr",
            "fr-FR",
            "fr_CA",
            "French",
            "french (France)",
            "  Français ",
            "Französisch",
        ] {
            assert_eq!(Tongue::of(french), Some(Tongue::French), "{french}");
        }
        for english in ["en", "en-GB", "English", "anglais", "Englisch", "ENGLISH"] {
            assert_eq!(Tongue::of(english), Some(Tongue::English), "{english}");
        }
        for none in ["Deutsch", "de", "español", "", "frisian", "entish", "free"] {
            assert_eq!(Tongue::of(none), None, "{none}");
        }
    }

    #[test]
    fn a_language_with_no_table_gets_english_and_one_line_that_says_so() {
        let german = Said::for_language(Some("Deutsch"));
        assert_eq!(german.tongue(), Tongue::English);
        assert_eq!(german.opinion(), "AI explanation · an opinion");
        assert!(german.no_table().unwrap().contains("in Deutsch"));
        assert_eq!(Said::for_language(Some("fr")).no_table(), None);
        assert_eq!(Said::for_language(None).no_table(), None);
        assert_eq!(Said::for_language(Some("  ")).no_table(), None);
    }

    #[test]
    fn every_word_has_its_french_within_the_width_of_a_word() {
        let (english, french) = (
            Said::for_language(None),
            Said::for_language(Some("français")),
        );
        for (key, word) in WORDS {
            assert_eq!(english.word(key), Some(word));
            let translated = french.word(key).unwrap();
            assert_ne!(translated, word, "{key} has no French");
            assert!(
                translated.chars().count() <= crate::explain::WORD_MAX,
                "{key}"
            );
        }
        assert_eq!(french.word("nothing"), None);
    }

    #[test]
    fn the_numbers_go_into_the_sentences_as_each_language_writes_them() {
        let (english, french) = (
            Said::for_language(Some("en")),
            Said::for_language(Some("fr")),
        );
        assert_eq!(english.tokens_read(227_000), "227,000 tokens read");
        assert_eq!(french.tokens_read(227_000), "227\u{a0}000 jetons lus");
        assert_eq!(french.tokens_read(999), "999 jetons lus");
        assert_eq!(english.tokens_written(1_234_567), "1,234,567 written");
        assert_eq!(
            french.links_found(7, 8, "4f1c2ab"),
            "7 liens sur 8 trouvés dans le code à 4f1c2ab"
        );
        assert_eq!(
            french.links_found(1, 3, "4f1c2ab"),
            "1 lien sur 3 trouvé dans le code à 4f1c2ab"
        );
        assert_eq!(
            english.links_found(7, 8, "4f1c2ab"),
            "7 of 8 links found in the code at 4f1c2ab"
        );
        assert_eq!(
            french.one_path(3),
            "un seul parcours, sur 3 parties touchées"
        );
        assert_eq!(
            french.other_paths(2),
            "l'IA en cite 2 autres, non dessinés\u{a0}:"
        );
        assert_eq!(french.not_found_dotted(1), "1 introuvable, en pointillé");
        assert_eq!(
            french.estimate(35, 180_415, 6962),
            "environ 35\u{a0}s · environ 180\u{a0}000 jetons lus, 7\u{a0}000 écrits"
        );
        assert_eq!(
            french.came_back("allemand", "fr"),
            "demandée en allemand, revenue en français"
        );
        assert_eq!(
            french.setting("on_a_key"),
            "Votre réglage\u{a0}: seulement sur une touche"
        );
        assert_eq!(french.hint("ask again"), "redemander");
        assert_eq!(
            french.equivalent(0.019),
            "l'équivalent de 0,019 USD, pas une facture"
        );
        assert_eq!(
            english.equivalent(0.019),
            "an equivalent of 0.019 USD, not a bill"
        );
        for typed in ["fr-FR", "Français", "french", "FR"] {
            assert_eq!(
                french.language(typed, true),
                "en français\u{a0}: la langue choisie dans volee"
            );
            assert_eq!(english.will_be_in(typed), "It will be written in French");
        }
        assert_eq!(french.will_be_in("Deutsch"), "Elle sera écrite en Deutsch");
        assert_eq!(french.of_commit("4f1c2ab"), "du commit 4f1c2ab");
        assert_eq!(
            french.estimate_from(1),
            "d'après la dernière session de cette machine"
        );
        assert_eq!(
            english.estimate_from(4),
            "from the last 4 sessions of this machine"
        );
        assert_eq!(french.steps_drawn(12, 10), "12 étapes, 10 dessinées");
        assert_eq!(french.hint("unknown"), "unknown");
        assert_eq!(english.hint("ask again"), "ask again");
    }

    #[test]
    fn no_sentence_of_either_language_is_empty_or_holds_a_forbidden_dash() {
        for said in [Said::for_language(None), Said::for_language(Some("fr"))] {
            let all = [
                said.opinion(),
                said.of_commit("abc"),
                said.not_current("abc"),
                said.with_review(),
                said.seconds(3),
                said.answered_by("m"),
                said.equivalent(0.019),
                said.cost_nothing(),
                said.language("French", true),
                said.language("French", false),
                said.code_names(),
                said.plain_text(),
                said.opens_line(),
                said.places_dropped(1),
                said.places_dropped(2),
                said.drawn_by_volee(),
                said.outside_the_parts(),
                said.ai_drawing(),
                said.a_path(),
                said.what_found_means("abc"),
                said.flow_not_asked(),
                said.none_yet(),
                said.nothing_spent(),
                said.setting("always"),
                said.setting("several_parts"),
                said.ask_title(),
                said.price_first(),
                said.ask(Ask::Both),
                said.ask_gives(Ask::Explain),
                said.ask_gives(Ask::Review),
                said.estimate_from(0),
                said.estimate_from(4),
                said.what_it_spends(),
                said.read_only_and_kept("abc"),
                said.will_be_in("French"),
                said.writing(12),
                said.failed("why"),
                said.too_large(300, 250),
                said.stopped(),
            ];
            for sentence in all {
                assert_ne!(sentence.trim(), "");
                assert!(!sentence.contains('\u{2014}'), "{sentence}");
                assert!(
                    !sentence.contains(" :"),
                    "a line could begin with a colon: {sentence}"
                );
            }
        }
    }

    #[test]
    fn a_text_is_quoted_as_the_language_quotes() {
        let french = Said::for_language(Some("fran\u{e7}ais"));
        assert_eq!(
            french.quoted("un panier"),
            "\u{ab}\u{a0}un panier\u{a0}\u{bb}"
        );
        assert_eq!(
            Said::for_language(Some("Deutsch")).quoted("x"),
            "\u{201c}x\u{201d}"
        );
        assert_eq!(
            Said::for_language(None).quoted("a cart"),
            "\u{201c}a cart\u{201d}"
        );
    }
}
