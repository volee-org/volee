//! The last words of an agent, as a card shows them: a sentence or two that say
//! something, in plain words.

/// Two sentences are shown while they fit in this many characters.
const WANTED: usize = 240;
/// One sentence longer than this ends at a clause.
const MOST: usize = 300;
/// How much of a message is read.
const READ: usize = 6_000;
/// The words a sentence has to say something.
const WORDS: usize = 6;
/// For how many turns that say nothing the words before them are kept.
pub(crate) const TURNS: u32 = 5;

/// The first one or two sentences of `text` that teach something, without
/// Markdown, headings, tables, code nor quotes; `None` when none does.
///
/// A sentence teaches something when it has at least [`WORDS`] words: "Done.",
/// "Received, thank you." and "Nothing new here." do not, in any language. Where
/// words are not apart, two characters count as one. What is in brackets and
/// holds only paths and commit ids goes; anywhere else they stay, because the
/// sentence would break without them.
pub(crate) fn said(text: &str) -> Option<String> {
    let text: String = text.chars().take(READ).collect();
    let mut told = blocks(&text)
        .into_iter()
        .flat_map(|block| sentences(&block))
        .filter(|sentence| teaches(sentence));
    let first = told.next()?;
    let long = first.chars().count();
    if long > MOST {
        return Some(clause(&first));
    }
    let next = told
        .next()
        .filter(|next| long + 1 + next.chars().count() <= WANTED);
    Some(match next {
        Some(next) => format!("{first} {next}"),
        None => first,
    })
}

fn teaches(sentence: &str) -> bool {
    let apart = |c: &char| u32::from(*c) >= 0x2e80 && c.is_alphanumeric();
    let words = sentence
        .split_whitespace()
        .filter(|word| word.chars().any(|c| c.is_alphanumeric() && !apart(&c)));
    words.count() + sentence.chars().filter(apart).count() / 2 >= WORDS
}

/// The paragraphs and the items of the lists, each on one line.
fn blocks(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    // Whether the next line goes on with the last block.
    let mut open = false;
    let mut fenced = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fenced = !fenced;
            open = false;
            continue;
        }
        let bold = line.len() > 4
            && line.starts_with("**")
            && line.ends_with("**")
            && !line[2..line.len() - 2].contains("**")
            && !line.ends_with(".**");
        if fenced
            || bold
            || line.starts_with(['#', '|', '>'])
            || !line.chars().any(char::is_alphanumeric)
        {
            open = false;
            continue;
        }
        let (item, words) = unlisted(line);
        let words = plain(words);
        if words.is_empty() {
            continue;
        }
        match found.last_mut() {
            Some(last) if open && !item => {
                last.push(' ');
                last.push_str(&words);
            }
            _ => found.push(words),
        }
        open = true;
    }
    found.iter().map(|block| without_marks(block)).collect()
}

/// A line without the mark of a list, and whether it had one.
fn unlisted(line: &str) -> (bool, &str) {
    for mark in ["- ", "* ", "+ ", "• "] {
        if let Some(rest) = line.strip_prefix(mark) {
            let rest = rest.trim_start();
            let done = ["[ ] ", "[x] ", "[X] "];
            let rest = done.iter().find_map(|mark| rest.strip_prefix(mark));
            return (
                true,
                rest.unwrap_or_else(|| line[mark.len()..].trim_start()),
            );
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = &line[digits..];
    let rest = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "));
    match rest {
        Some(rest) if (1..=2).contains(&digits) => (true, rest.trim_start()),
        _ => (false, line),
    }
}

/// A line without the marks of Markdown, control characters, nor those that
/// change the direction of what follows.
fn plain(line: &str) -> String {
    let line = unlinked(line).replace("**", "").replace("~~", "");
    let chars: Vec<char> = line.chars().collect();
    let mut kept = String::with_capacity(line.len());
    for (at, &c) in chars.iter().enumerate() {
        let hidden = matches!(
            c,
            '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'
        );
        let near = |at: Option<usize>| at.and_then(|at| chars.get(at)).is_some_and(|c| *c != ' ');
        let both = near(at.checked_sub(1)) && near(Some(at + 1));
        match c {
            '\t' => kept.push(' '),
            '`' => {}
            c if c.is_control() || hidden => {}
            // `*word*` loses its marks, `2 * 3` and `a*b` keep theirs.
            '*' if !both && (near(at.checked_sub(1)) || near(Some(at + 1))) => {}
            c => kept.push(c),
        }
    }
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `[text](address)` as its text.
fn unlinked(line: &str) -> String {
    let mut kept = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find('[') {
        let after = &rest[start + 1..];
        let link = after.find("](").and_then(|end| {
            let close = after[end + 2..].find(')')?;
            (!after[..end].contains('[')).then_some((end, end + 2 + close + 1))
        });
        let Some((end, close)) = link else {
            kept.push_str(&rest[..=start]);
            rest = after;
            continue;
        };
        kept.push_str(rest[..start].trim_end_matches('!'));
        kept.push_str(&after[..end]);
        rest = &after[close..];
    }
    kept.push_str(rest);
    kept
}

/// Without the brackets that hold only paths and commit ids.
fn without_marks(block: &str) -> String {
    let mut kept = String::with_capacity(block.len());
    let mut rest = block;
    while let Some(start) = rest.find(" (") {
        let inside = &rest[start + 2..];
        let Some(end) = inside.find(')') else {
            break;
        };
        let mut words = inside[..end]
            .split([' ', ',', ';'])
            .filter(|word| !word.is_empty())
            .peekable();
        kept.push_str(&rest[..start]);
        if words.peek().is_none() || !words.all(is_a_mark) {
            kept.push_str(&rest[start..start + 2 + end + 1]);
        }
        rest = &inside[end + 1..];
    }
    kept.push_str(rest);
    kept
}

/// A commit id or a path: `187d4982b`, `src/main.rs`, `guard.rs:12`.
fn is_a_mark(word: &str) -> bool {
    let commit = (7..=40).contains(&word.len())
        && word.chars().all(|c| c.is_ascii_hexdigit())
        && word.chars().any(|c| c.is_ascii_digit());
    let named = word.split(':').next().unwrap_or(word);
    let file = named.rsplit_once('.').is_some_and(|(stem, end)| {
        !stem.is_empty()
            && (1..=5).contains(&end.len())
            && end.chars().all(|c| c.is_ascii_alphabetic())
    });
    let path = named.contains('/') && named.len() > 1;
    commit || file || path
}

/// The sentences of a block. `0.27.0`, `config.lua` and `e.g. this` end none.
fn sentences(block: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut now = String::new();
    let mut chars = block.chars().peekable();
    while let Some(c) = chars.next() {
        now.push(c);
        let apart = chars.peek().is_none_or(|next| next.is_whitespace());
        let ends = match c {
            '。' | '！' | '？' => true,
            '!' | '?' | '…' => apart,
            '.' if apart => {
                let word = now.split_whitespace().next_back().unwrap_or_default();
                let word = word.trim_end_matches('.');
                let short = word.chars().count() < 4 || word.contains('.');
                let next = chars.clone().find(|next| !next.is_whitespace());
                !(short && next.is_some_and(char::is_lowercase))
            }
            _ => false,
        };
        if ends {
            found.push(std::mem::take(&mut now));
        }
    }
    found.push(now);
    let found = found.iter().map(|sentence| sentence.trim());
    found
        .filter(|sentence| !sentence.is_empty())
        .map(|sentence| {
            // An item of a list has no mark of its own.
            let ends =
                sentence.ends_with(['.', '!', '?', '…', ':', '。', '！', '？', ')', '»', '"']);
            let end = if ends { "" } else { "." };
            format!("{}{end}", sentence.trim_end_matches([',', ';']))
        })
        .collect()
}

/// The beginning of a sentence too long to be shown, up to the end of a clause,
/// else of a word.
fn clause(sentence: &str) -> String {
    let start: String = sentence.chars().take(MOST).collect();
    let ends = start.char_indices().filter(|(at, c)| {
        matches!(*c, ',' | ';' | ':' | ')') && start[at + c.len_utf8()..].starts_with(' ')
    });
    // Not so early that nothing is said.
    let end = ends
        .filter(|(at, _)| *at > start.len() / 3)
        .map(|(at, c)| if c == ')' { at + 1 } else { at })
        .last()
        .or_else(|| start.rfind(' '))
        .unwrap_or(start.len());
    format!("{} …", start[..end].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(text: &str, wanted: &str) {
        assert_eq!(said(text).as_deref(), Some(wanted), "{text}");
    }

    #[test]
    fn a_report_is_its_first_two_sentences_in_plain_words() {
        is(
            "Bonjour !\n\n## Résultat\n\nTes deux points et la liste d'avant sont **écrits**, \
             chacun avec\nses tests (187d4982b, `src/guard.rs`). Rien n'est compilé ni testé \
             depuis d58472798. Le reste suit.\n\n| a | b |",
            "Tes deux points et la liste d'avant sont écrits, chacun avec ses tests. Rien n'est \
             compilé ni testé depuis d58472798.",
        );
    }

    #[test]
    fn what_is_no_sentence_is_skipped() {
        is(
            "**Summary**\n```sh\nrm -rf the whole build folder now\n```\n> a quote of six words \
             or more\n| a table | of | many | words | in | it |\n- [x] The cart reads its products \
             in one query\n- Done",
            "The cart reads its products in one query.",
        );
        is(
            "See [the guide of the cart](https://example.com/a) before you merge it.",
            "See the guide of the cart before you merge it.",
        );
        is(
            "1. The *first* page takes 2 * 3 seconds to load.",
            "The first page takes 2 * 3 seconds to load.",
        );
    }

    #[test]
    fn an_answer_that_teaches_nothing_is_none() {
        for text in [
            "",
            "Compris.",
            "Reçu, merci.",
            "Rien de nouveau.",
            "OK!",
            "Done.",
            "# A heading with more than six words in it",
            "了解しました。",
        ] {
            assert_eq!(said(text), None, "{text}");
        }
        is(
            "Reçu. Je lis le code du zoom, sans rien compiler.",
            "Je lis le code du zoom, sans rien compiler.",
        );
        is(
            "カートは商品を一つのクエリで読みます。",
            "カートは商品を一つのクエリで読みます。",
        );
    }

    #[test]
    fn a_version_a_file_and_an_abbreviation_end_no_sentence() {
        is(
            "Version 0.27.0 reads config.lua once, e.g. when it starts. The guide says so in its \
             second page.",
            "Version 0.27.0 reads config.lua once, e.g. when it starts. The guide says so in its \
             second page.",
        );
    }

    #[test]
    fn a_path_stays_where_the_sentence_needs_it() {
        is(
            "The bug is in src/cart/query.rs since commit 187d4982b (see the guide).",
            "The bug is in src/cart/query.rs since commit 187d4982b (see the guide).",
        );
    }

    #[test]
    fn a_long_sentence_ends_at_a_clause_and_says_so() {
        let part = "the cart reads each of its products alone";
        let long = vec![part; 20].join(", ");
        let shown = said(&long).unwrap();
        assert!(shown.chars().count() <= MOST + 2, "{shown}");
        assert!(shown.ends_with("alone …"), "{shown}");
        let words = "word ".repeat(200);
        let shown = said(&words).unwrap();
        assert!(shown.ends_with("word …"), "{shown}");
        // One word that never ends neither breaks nor hangs.
        assert_eq!(said(&"é".repeat(9_000)), None);
    }

    #[test]
    fn nothing_that_moves_the_screen_is_kept() {
        is(
            "The \u{1b}[31mcart\u{202e} reads its\u{7} products in one query.",
            "The [31mcart reads its products in one query.",
        );
    }
}
