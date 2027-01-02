//! Words as they are compared: in lower case, without accents. One reading for
//! the choice of a model ([`crate::choice`]), the names made of a request (in
//! `volee-proto`) and the subject of a mission ([`crate::subject`]).

/// Words that say nothing of the subject, in English and in French.
pub const EMPTY: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "at", "for", "and", "or", "with", "that", "is",
    "are", "it", "its", "my", "our", "this", "do", "does", "why", "how", "what", "where", "when",
    "which", "le", "la", "les", "un", "une", "des", "du", "de", "d", "l", "s", "n", "c", "qu",
    "que", "qui", "et", "ou", "au", "aux", "en", "dans", "pour", "avec", "est", "sont", "ce", "se",
    "ses", "son", "sa", "pourquoi", "comment", "quoi", "quel", "quelle", "quand",
];

/// `text` in lower case, without the accents of French.
#[must_use]
pub fn plain(text: &str) -> String {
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
        .collect()
}

/// The words of a text, in lower case, without accents.
#[must_use]
pub fn words_of(text: &str) -> Vec<String> {
    plain(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_have_no_case_no_accent_and_no_sign() {
        assert_eq!(
            words_of("Écarte l'APERÇU, #12 !"),
            ["ecarte", "l", "apercu", "12"]
        );
        assert_eq!(words_of(" ?! "), [""; 0]);
    }
}
