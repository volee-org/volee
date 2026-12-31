//! The words that changed between a line and the line that replaces it
//! (ADR 0086): what a diff shows brighter inside a removed and an added line.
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

/// A line longer than this many bytes is compared with no other: neither for
/// the pairing nor for its words.
pub const MOST_BYTES: usize = 2000;

/// Above this many pairs of lines in one block (its removed lines times its
/// added lines), the lines are paired by their rank and no pairing is looked
/// for. Measured: a block of 500 lines against 500 takes about 10 ms.
pub const MOST_LINE_PAIRS: usize = 250_000;

/// How alike two lines must be to face each other because of it: half of
/// their words in common.
const ALIKE: f32 = 0.5;

/// Two lines that face each other when old and new are shown side by side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facing {
    /// The index of the removed line, among the removed lines of the block.
    pub old: usize,
    /// The index of the added line, among the added lines of the block.
    pub new: usize,
    /// The two are alike, or nobody looked: their words are worth comparing.
    /// Without it they only stand next to each other, one replaced by the
    /// other, and share too little to mark anything.
    pub compare: bool,
}

/// What a line is compared by: its words, sorted. A line with no word (a
/// brace, a blank line) is compared by its signs.
fn key(line: &str) -> Vec<&str> {
    if line.len() > MOST_BYTES {
        return Vec::new();
    }
    let all = texts(line, &words(line));
    let is_word = |text: &&str| text.chars().next().is_some_and(|c| kind(c) == Kind::Word);
    let mut key: Vec<&str> = all.iter().copied().filter(is_word).collect();
    if key.is_empty() {
        key = all
            .into_iter()
            .filter(|text| !text.trim().is_empty())
            .collect();
        // A blank line is like another blank line.
        if key.is_empty() {
            key.push("");
        }
    }
    key.sort_unstable();
    key
}

/// How alike two lines are, from 0 to 1: the share of their words that both
/// have.
fn likeness(a: &[&str], b: &[&str]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (mut i, mut j, mut common) = (0, 0, 0u32);
    while i < a.len() && j < b.len() {
        match a[i].cmp(b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => (i, j, common) = (i + 1, j + 1, common + 1),
        }
    }
    // Lines hold few words: nothing is lost in these numbers.
    #[allow(clippy::cast_precision_loss)]
    let share = 2.0 * common as f32 / (a.len() + b.len()) as f32;
    share
}

/// Which removed line of a block faces which added line. `old` are the
/// removed lines and `new` the added ones, in the order of the file.
///
/// Lines that are alike face each other, the pairing that keeps the most
/// alike wins, and it never crosses: the order of the lines is kept on both
/// sides. Between two such pairs, the lines left on both sides face each
/// other by their rank, one replaced by the other, without being compared; a
/// line with nothing left to face it stays alone. A block too large to look
/// (see [`MOST_LINE_PAIRS`]) is paired by rank from its first line.
#[must_use]
pub fn pair(old: &[&str], new: &[&str]) -> Vec<Facing> {
    let by_rank = |from_old: usize, from_new: usize, count: usize, compare: bool| {
        (0..count).map(move |at| Facing {
            old: from_old + at,
            new: from_new + at,
            compare,
        })
    };
    if old.len().saturating_mul(new.len()) > MOST_LINE_PAIRS {
        return by_rank(0, 0, old.len().min(new.len()), true).collect();
    }
    let old_keys: Vec<Vec<&str>> = old.iter().map(|line| key(line)).collect();
    let new_keys: Vec<Vec<&str>> = new.iter().map(|line| key(line)).collect();
    let alike = |i: usize, j: usize| {
        let share = likeness(&old_keys[i], &new_keys[j]);
        (share >= ALIKE).then_some(share)
    };
    // The most likeness the lines from i and from j on can keep.
    let width = new.len() + 1;
    let mut best = vec![0f32; (old.len() + 1) * width];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            let apart = best[(i + 1) * width + j].max(best[i * width + j + 1]);
            let together = alike(i, j).map_or(0.0, |share| share + best[(i + 1) * width + j + 1]);
            best[i * width + j] = apart.max(together);
        }
    }
    let mut pairs = Vec::new();
    // Where the lines not yet paired start, on each side.
    let (mut left_old, mut left_new) = (0, 0);
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        let here = best[i * width + j];
        let together = alike(i, j).map(|share| share + best[(i + 1) * width + j + 1]);
        if together.is_some_and(|together| together >= here) {
            let between = (i - left_old).min(j - left_new);
            pairs.extend(by_rank(left_old, left_new, between, false));
            pairs.push(Facing {
                old: i,
                new: j,
                compare: true,
            });
            (i, j) = (i + 1, j + 1);
            (left_old, left_new) = (i, j);
        } else if best[(i + 1) * width + j] >= here {
            i += 1;
        } else {
            j += 1;
        }
    }
    let between = (old.len() - left_old).min(new.len() - left_new);
    pairs.extend(by_rank(left_old, left_new, between, false));
    pairs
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

    type Pairs = Vec<(usize, usize)>;

    /// The pairs as (old, new), and those that are compared.
    fn paired(old: &[&str], new: &[&str]) -> (Pairs, Pairs) {
        let pairs = pair(old, new);
        // Never crossing, never twice the same line.
        for two in pairs.windows(2) {
            assert!(
                two[0].old < two[1].old && two[0].new < two[1].new,
                "{pairs:?}"
            );
        }
        let all = pairs.iter().map(|f| (f.old, f.new)).collect();
        let compared = pairs
            .iter()
            .filter(|f| f.compare)
            .map(|f| (f.old, f.new))
            .collect();
        (all, compared)
    }

    #[test]
    fn a_line_added_in_the_middle_does_not_shift_the_others() {
        let old = ["let a = first();", "let b = second();", "let c = third();"];
        let new = [
            "let a = first(1);",
            "log::info!(\"between\");",
            "let b = second(2);",
            "let c = third(3);",
        ];
        let (all, compared) = paired(&old, &new);
        assert_eq!(all, [(0, 0), (1, 2), (2, 3)]);
        assert_eq!(compared, all, "the new line faces nothing");
    }

    #[test]
    fn a_line_removed_in_the_middle_does_not_shift_the_others() {
        let old = [
            "alpha = load(path)",
            "check(alpha)",
            "beta = load(other)",
            "gamma = join(alpha, beta)",
        ];
        let new = [
            "alpha = load(path, strict)",
            "beta = load(other, strict)",
            "gamma = join(alpha, beta, 2)",
        ];
        let (all, compared) = paired(&old, &new);
        assert_eq!(all, [(0, 0), (2, 1), (3, 2)]);
        assert_eq!(compared, all);
    }

    #[test]
    fn a_block_rewritten_whole_is_paired_by_rank_and_not_compared() {
        let old = [
            "for item in items:",
            "    total += item.price",
            "print(total)",
        ];
        let new = [
            "values = map(cost, basket)",
            "amount = sum(values)",
            "return amount",
            "# done",
        ];
        let (all, compared) = paired(&old, &new);
        assert_eq!(all, [(0, 0), (1, 1), (2, 2)]);
        assert_eq!(compared, []);
    }

    #[test]
    fn lines_between_two_alike_pairs_face_each_other_by_rank() {
        let old = ["fn start() {", "old body one", "old body two", "fn end() {"];
        let new = [
            "fn start(now: bool) {",
            "something else",
            "fn end(now: bool) {",
        ];
        let (all, compared) = paired(&old, &new);
        assert_eq!(all, [(0, 0), (1, 1), (3, 2)]);
        assert_eq!(compared, [(0, 0), (3, 2)]);
    }

    #[test]
    fn the_pairing_that_keeps_the_most_alike_wins() {
        // The first added line is a little like the first removed one, and
        // exactly like the second: pairing it early would lose the rest.
        let old = ["x = compute(a)", "y = compute(a, b)", "z = finish(y)"];
        let new = ["y = compute(a, b)", "z = finish(y, 1)"];
        let (all, _) = paired(&old, &new);
        assert_eq!(all, [(1, 0), (2, 1)]);
    }

    #[test]
    fn braces_and_blank_lines_are_alike_and_a_long_line_is_like_none() {
        assert_eq!(paired(&["}", ""], &["", "}"]).0.len(), 1);
        assert_eq!(paired(&["]"], &["}"]).1, []);
        let long = "word ".repeat(MOST_BYTES);
        let (all, compared) = paired(&[long.as_str()], &[long.as_str()]);
        assert_eq!((all, compared), (vec![(0, 0)], vec![]));
        assert!(pair(&[], &["a"]).is_empty() && pair(&["a"], &[]).is_empty());
    }

    #[test]
    fn a_very_large_block_is_paired_by_rank() {
        let old: Vec<String> = (0..600).map(|n| format!("line {n}")).collect();
        let new: Vec<String> = (0..500).map(|n| format!("row {n}")).collect();
        let old: Vec<&str> = old.iter().map(String::as_str).collect();
        let new: Vec<&str> = new.iter().map(String::as_str).collect();
        assert!(old.len() * new.len() > MOST_LINE_PAIRS);
        let (all, compared) = paired(&old, &new);
        assert_eq!(all.len(), 500);
        assert!(all.iter().all(|(a, b)| a == b));
        assert_eq!(compared, all, "nobody looked: the words are compared");
    }

    #[test]
    fn words_leave_nothing_out() {
        let line = "a_b+=  c\té";
        let cut: Vec<&str> = words(line).iter().map(|&(s, e)| &line[s..e]).collect();
        assert_eq!(cut, ["a_b", "+", "=", "  ", "c", "\t", "é"]);
    }
}
