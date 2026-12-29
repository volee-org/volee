//! The words that changed between a line and the line that replaces it
//! (ADR 0084): what a diff shows brighter inside a removed and an added line.
//!
//! A line is cut in words (letters, digits and `_` together), runs of blanks,
//! and every other character alone. The longest run of words the two lines
//! share, in order, is what did not change; the rest is marked. Two lines
//! that share no word are not marked at all: everything changed, and marking
//! all of it says nothing.

use crate::change::Span;

/// Above this many pairs of words to compare, only what the two lines share
/// at their start and at their end is looked for: the middle is marked whole.
const MOST_PAIRS: usize = 40_000;

/// One word of a line: where it starts and ends, in bytes.
type Word = (usize, usize);

/// The kind of a character, which decides where a word ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Blank,
    Other,
}

fn kind(c: char) -> Kind {
    if c.is_alphanumeric() || c == '_' {
        Kind::Word
    } else if c.is_whitespace() {
        Kind::Blank
    } else {
        Kind::Other
    }
}

/// The words of `line`, one after the other, leaving nothing out.
fn words(line: &str) -> Vec<Word> {
    let mut found: Vec<Word> = Vec::new();
    let mut last = None;
    for (at, c) in line.char_indices() {
        let now = kind(c);
        match found.last_mut() {
            Some(word) if last == Some(now) && now != Kind::Other => word.1 = at + c.len_utf8(),
            _ => found.push((at, at + c.len_utf8())),
        }
        last = Some(now);
    }
    found
}

/// Which words of `old` and of `new` are in the longest run they share.
fn shared(old: &[&str], new: &[&str]) -> (Vec<bool>, Vec<bool>) {
    let (mut kept_old, mut kept_new) = (vec![false; old.len()], vec![false; new.len()]);
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    for at in 0..start {
        (kept_old[at], kept_new[at]) = (true, true);
    }
    for back in 1..=end {
        (kept_old[old.len() - back], kept_new[new.len() - back]) = (true, true);
    }
    let (a, b) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    if a.is_empty() || b.is_empty() || a.len().saturating_mul(b.len()) > MOST_PAIRS {
        return (kept_old, kept_new);
    }
    // The length of the longest shared run of a[i..] and b[j..].
    let width = b.len() + 1;
    let mut run = vec![0u32; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            run[i * width + j] = if a[i] == b[j] {
                run[(i + 1) * width + j + 1] + 1
            } else {
                run[(i + 1) * width + j].max(run[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            (kept_old[start + i], kept_new[start + j]) = (true, true);
            (i, j) = (i + 1, j + 1);
        } else if run[(i + 1) * width + j] >= run[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (kept_old, kept_new)
}

/// The words that were not kept, as spans; those that touch are joined.
fn spans(words: &[Word], kept: &[bool]) -> Vec<Span> {
    let mut found: Vec<Span> = Vec::new();
    for (&(start, end), _) in words.iter().zip(kept).filter(|(_, kept)| !**kept) {
        let (start, end) = (
            u32::try_from(start).unwrap_or(u32::MAX),
            u32::try_from(end).unwrap_or(u32::MAX),
        );
        match found.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => found.push(Span { start, end }),
        }
    }
    found
}

/// The text of each word. A word is cut on characters: each slice is one.
fn texts<'a>(line: &'a str, words: &[Word]) -> Vec<&'a str> {
    words
        .iter()
        .map(|&(start, end)| &line[start..end])
        .collect()
}

/// The parts of `old` that are not in `new`, and the parts of `new` that are
/// not in `old`, in bytes of each. Both are empty when the two lines are the
/// same, and when they share no word: there is then nothing to tell apart.
#[must_use]
pub fn changed(old: &str, new: &str) -> (Vec<Span>, Vec<Span>) {
    if old == new {
        return (Vec::new(), Vec::new());
    }
    let (old_words, new_words) = (words(old), words(new));
    let (old_text, new_text) = (texts(old, &old_words), texts(new, &new_words));
    let (kept_old, kept_new) = shared(&old_text, &new_text);
    let means_something = |word: &&str| !word.trim().is_empty();
    let common = old_text
        .iter()
        .zip(&kept_old)
        .any(|(word, kept)| *kept && means_something(word));
    if !common {
        return (Vec::new(), Vec::new());
    }
    (spans(&old_words, &kept_old), spans(&new_words, &kept_new))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The marked parts of the two lines, as text.
    fn marked<'a>(old: &'a str, new: &'a str) -> (Vec<&'a str>, Vec<&'a str>) {
        let (was, is) = changed(old, new);
        let of = |line: &'a str, spans: Vec<Span>| -> Vec<&'a str> {
            spans
                .iter()
                .map(|span| &line[span.start as usize..span.end as usize])
                .collect()
        };
        (of(old, was), of(new, is))
    }

    #[test]
    fn one_word_that_changed_is_marked_on_both_sides() {
        assert_eq!(
            marked("    return 1", "    return 2"),
            (vec!["1"], vec!["2"])
        );
        assert_eq!(
            marked(
                "let total = count(items);",
                "let total = count_all(items, true);"
            ),
            (vec!["count"], vec!["count_all", ", true"])
        );
    }

    #[test]
    fn what_is_only_added_marks_one_side() {
        assert_eq!(
            marked("fn run(a: u32) {", "fn run(a: u32, b: u32) {"),
            (vec![], vec![", b: u32"])
        );
        assert_eq!(marked("a, b, c", "a, c"), (vec!["b, "], vec![]));
    }

    #[test]
    fn lines_that_share_no_word_are_not_marked() {
        assert_eq!(marked("line 15", "and more"), (vec![], vec![]));
        assert_eq!(marked("same", "same"), (vec![], vec![]));
        // Blanks and nothing else in common.
        assert_eq!(marked("  alpha", "  beta"), (vec![], vec![]));
    }

    #[test]
    fn a_change_of_blanks_alone_is_marked() {
        assert_eq!(marked("  x = 1", "    x = 1"), (vec!["  "], vec!["    "]));
        assert_eq!(marked("x = 1", "x = 1  "), (vec![], vec!["  "]));
    }

    #[test]
    fn characters_of_several_bytes_are_cut_whole() {
        assert_eq!(
            marked("nom = \"été\"", "nom = \"hiver\""),
            (vec!["été"], vec!["hiver"])
        );
        let (was, _) = changed("prix: 10 €", "prix: 12 €");
        assert_eq!(was, [Span { start: 6, end: 8 }]);
    }

    #[test]
    fn two_changes_in_one_line_are_two_spans() {
        assert_eq!(
            marked("copy(src, dst, 10)", "move(src, dst, 20)"),
            (vec!["copy", "10"], vec!["move", "20"])
        );
    }

    #[test]
    fn a_very_long_line_keeps_its_ends_and_marks_its_middle() {
        let many = |word: &str| vec![word; 400].join(" ");
        let (old, new) = (
            format!("start {} end", many("a")),
            format!("start {} end", many("b")),
        );
        let (was, is) = changed(&old, &new);
        assert_eq!((was.len(), is.len()), (1, 1));
        assert_eq!(&old[was[0].start as usize..was[0].end as usize], many("a"));
        assert_eq!(is[0].start, 6);
    }

    #[test]
    fn words_leave_nothing_out() {
        let line = "a_b+=  c\té";
        let cut: Vec<&str> = words(line).iter().map(|&(s, e)| &line[s..e]).collect();
        assert_eq!(cut, ["a_b", "+", "=", "  ", "c", "\t", "é"]);
    }
}
