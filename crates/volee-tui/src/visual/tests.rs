use ratatui::style::Style;

use super::{Count, Kind, Move, Place, Text, Visual};
use crate::markdown;
use crate::select::map::Joint;

/// Rows as a terminal shows them.
fn plain(rows: &[&str]) -> Text {
    let mut text = Text::default();
    for row in rows {
        text.plain(row, None);
    }
    text
}

fn page(source: &str, width: usize) -> Text {
    let mut text = Text::default();
    text.page(source, markdown::page(source, width, Style::new()));
    text
}

fn begin(text: Text, row: usize) -> Visual {
    let all = 0..text.len();
    Visual::new(text, all, row, Kind::Characters).unwrap()
}

/// Types `keys` in a view of ten rows: `^d` and `^u` are said by `D` and `U`.
fn keys(visual: &mut Visual, keys: &str) {
    for key in keys.chars() {
        match key {
            'v' => visual.select(Kind::Characters),
            'V' => visual.select(Kind::Lines),
            'o' => visual.swap(),
            'n' | 'N' => {
                visual.again(key == 'n');
            }
            'D' | 'U' => {
                let to = Move::of(key.to_ascii_lowercase(), true).unwrap();
                visual.go(to, 10);
            }
            _ => {
                visual.go(Move::of(key, false).unwrap(), 10);
            }
        }
    }
}

/// Where the cursor is after `typed`, from the start of the first row.
fn after(rows: &[&str], typed: &str) -> (usize, usize) {
    let mut visual = begin(plain(rows), 0);
    keys(&mut visual, typed);
    let Place { row, at } = visual.cursor();
    (row, at)
}

/// What is copied after `typed`, from the start of the first row.
fn copied(text: Text, typed: &str) -> String {
    let mut visual = begin(text, 0);
    keys(&mut visual, typed);
    visual.copied()
}

#[test]
fn a_letter_moves_by_one_and_stops_at_the_edges() {
    let rows = ["abc", "", "de"];
    assert_eq!(after(&rows, "h"), (0, 0));
    assert_eq!(after(&rows, "ll"), (0, 2));
    assert_eq!(after(&rows, "lllll"), (0, 2));
    assert_eq!(after(&rows, "k"), (0, 0));
    assert_eq!(after(&rows, "jl"), (1, 0));
    assert_eq!(after(&rows, "jjjj"), (2, 0));
    assert_eq!(after(&rows, "$"), (0, 2));
    assert_eq!(after(&rows, "$0"), (0, 0));
    assert_eq!(after(&rows, "j$"), (1, 0));
    assert_eq!(after(&rows, "G"), (2, 1));
    assert_eq!(after(&rows, "Gg"), (0, 0));
    let mut visual = begin(plain(&rows), 0);
    assert!(!visual.go(Move::Up, 10));
    assert!(visual.go(Move::Down, 10));
}

#[test]
fn up_and_down_keep_the_column() {
    let rows = ["abcdef", "ab", "", "abcdef"];
    assert_eq!(after(&rows, "llllj"), (1, 1));
    assert_eq!(after(&rows, "lllljjj"), (3, 4));
    assert_eq!(after(&rows, "lllljjjkkk"), (0, 4));
    // Any other move takes another column.
    assert_eq!(after(&rows, "lllljhjj"), (3, 0));
    // The end stays the end.
    assert_eq!(after(&rows, "j$k"), (0, 5));
    // A column is one of the screen: a wide character has two.
    assert_eq!(after(&["日本語", "abcdef"], "llj"), (1, 4));
    assert_eq!(after(&["abcdef", "日本語"], "lllj"), (1, 1));
}

#[test]
fn half_a_view_up_and_down() {
    let rows = vec!["abc"; 12];
    assert_eq!(after(&rows, "lD"), (5, 1));
    assert_eq!(after(&rows, "lDDD"), (11, 1));
    assert_eq!(after(&rows, "GU"), (6, 2));
    assert_eq!(after(&rows, "DUU"), (0, 0));
    let mut visual = begin(plain(&rows), 0);
    visual.go(Move::HalfDown, 0);
    assert_eq!(visual.cursor().row, 1);
}

#[test]
fn words_are_those_of_vim() {
    let rows = ["let a_1 = f(x);", "", "  end -- é"];
    let walk = |key: &str| -> Vec<(usize, usize)> {
        (1..14)
            .map(|times| after(&rows, &key.repeat(times)))
            .collect()
    };
    let starts = [
        (0, 4),
        (0, 8),
        (0, 10),
        (0, 11),
        (0, 12),
        (0, 13),
        (1, 0),
        (2, 2),
        (2, 6),
        (2, 9),
        (2, 9),
        (2, 9),
        (2, 9),
    ];
    assert_eq!(walk("w"), starts);
    let ends = [
        (0, 2),
        (0, 6),
        (0, 8),
        (0, 10),
        (0, 11),
        (0, 12),
        (0, 14),
        (2, 4),
        (2, 7),
        (2, 9),
        (2, 9),
        (2, 9),
        (2, 9),
    ];
    assert_eq!(walk("e"), ends);
    let back: Vec<_> = (1..14)
        .map(|times| after(&rows, &("G".to_owned() + &"b".repeat(times))))
        .collect();
    let mut before: Vec<_> = starts[..9].iter().rev().copied().collect();
    before.extend([(0, 0); 4]);
    assert_eq!(back, before);
}

#[test]
fn a_word_cut_by_the_screen_is_one() {
    let mut text = Text::default();
    text.plain("one sun", Some(Joint::Cut));
    text.plain("set two", None);
    let mut visual = begin(text, 0);
    keys(&mut visual, "ww");
    assert_eq!(visual.cursor(), Place { row: 1, at: 4 });
    keys(&mut visual, "b");
    assert_eq!(visual.cursor(), Place { row: 0, at: 4 });
    keys(&mut visual, "e");
    assert_eq!(visual.cursor(), Place { row: 1, at: 2 });
}

#[test]
fn blocks_are_between_empty_rows() {
    let rows = ["a", "b", "", "", "c", "d"];
    assert_eq!(after(&rows, "}"), (2, 0));
    assert_eq!(after(&rows, "}}"), (5, 0));
    assert_eq!(after(&rows, "G{"), (3, 0));
    assert_eq!(after(&rows, "G{{"), (0, 0));
    assert_eq!(after(&["", "ab"], "}"), (1, 1));
    assert_eq!(after(&["ab", ""], "j{"), (0, 0));
}

#[test]
fn a_character_is_what_the_terminal_shows_as_one() {
    let rows = ["e\u{301}日👩\u{200d}💻x"];
    let mut visual = begin(plain(&rows), 0);
    assert_eq!(visual.cursor_columns(), 0..1);
    keys(&mut visual, "l");
    assert_eq!(visual.cursor_columns(), 1..3);
    keys(&mut visual, "l");
    assert_eq!(visual.cursor_columns(), 3..5);
    assert_eq!(visual.lit(0), Some(0..5));
    assert_eq!(visual.copied(), "e\u{301}日👩\u{200d}💻");
    keys(&mut visual, "ll");
    assert_eq!(visual.cursor_columns(), 5..6);
    let count = Count {
        lines: 1,
        characters: 4,
    };
    assert_eq!(visual.count(), count);
}

#[test]
fn what_is_lit_is_what_is_selected() {
    let mut visual = begin(plain(&["abcd", "", "efgh"]), 0);
    keys(&mut visual, "lvjj");
    assert_eq!(visual.lit(0), Some(1..4));
    assert_eq!(visual.lit(1), Some(0..1));
    assert_eq!(visual.lit(2), Some(0..2));
    assert_eq!(visual.lit(3), None);
    assert_eq!(visual.copied(), "bcd\n\nef");
    let count = Count {
        lines: 3,
        characters: 5,
    };
    assert_eq!(visual.count(), count);
    keys(&mut visual, "V");
    assert_eq!(visual.lit(0), Some(0..4));
    assert_eq!(visual.lit(2), Some(0..4));
    assert_eq!(visual.copied(), "abcd\n\nefgh");
    // Back to characters: the ends are where they were.
    keys(&mut visual, "v");
    assert_eq!(visual.lit(0), Some(1..4));
    assert_eq!(visual.kind(), Kind::Characters);
}

#[test]
fn the_same_key_again_starts_from_the_cursor() {
    assert_eq!(copied(plain(&["one two"]), "wve"), "two");
    assert_eq!(copied(plain(&["a", "b", "c"]), "VjVj"), "b\nc");
}

#[test]
fn the_other_end() {
    let mut visual = begin(plain(&["one two", "three"]), 0);
    keys(&mut visual, "wvj");
    let (cursor, anchor) = (visual.cursor, visual.anchor);
    keys(&mut visual, "o");
    assert_eq!(visual.cursor(), Place { row: 0, at: 4 });
    keys(&mut visual, "h");
    assert_eq!(visual.lit(0), Some(3..7));
    keys(&mut visual, "l");
    keys(&mut visual, "o");
    assert_eq!((visual.cursor, visual.anchor.place), (cursor, anchor.place));
}

#[test]
fn a_search_comes_round() {
    let rows = ["Feat a", "b feature", "defeat"];
    let mut visual = begin(plain(&rows), 1);
    let found = visual.find("feat").unwrap();
    assert_eq!((found.index, found.count, found.round), (2, 3, false));
    assert_eq!(visual.cursor(), Place { row: 1, at: 2 });
    assert_eq!(visual.again(true).unwrap().index, 3);
    let found = visual.again(true).unwrap();
    assert_eq!((found.index, found.round), (1, true));
    assert_eq!(visual.cursor(), Place { row: 0, at: 0 });
    let found = visual.again(false).unwrap();
    assert_eq!((found.index, found.round), (3, true));
    assert_eq!(visual.again(false).unwrap().index, 2);
    // Nowhere: the cursor stays, and the word is still the one to search.
    assert_eq!(visual.find("nothing"), None);
    assert_eq!(visual.cursor(), Place { row: 1, at: 2 });
    assert_eq!(visual.word(), Some("nothing"));
    assert_eq!(visual.find(""), None);
    assert_eq!(visual.word(), None);
    assert_eq!(visual.again(true), None);
}

#[test]
fn a_search_reads_a_cut_line_in_one_piece() {
    let mut text = Text::default();
    text.plain("a long", Some(Joint::Space));
    text.plain("bran", Some(Joint::Cut));
    text.plain("ch", None);
    text.plain("name", None);
    let mut visual = begin(text, 0);
    assert!(visual.find("long branch").is_some());
    assert_eq!(visual.cursor(), Place { row: 0, at: 2 });
    assert_eq!(visual.find("branchname"), None);
    // An accent is a part of its letter.
    let mut visual = begin(plain(&["xe\u{301}", "xe"]), 0);
    let found = visual.find("xe").unwrap();
    assert_eq!((found.index, found.count), (1, 1));
}

#[test]
fn rows_of_a_terminal_are_copied_as_they_are() {
    let mut text = Text::default();
    text.plain("$ cargo  ", Some(Joint::Exact));
    text.plain("test   ", None);
    text.plain("  ok", None);
    assert_eq!(copied(text, "VG"), "$ cargo  test\n  ok");
    assert_eq!(copied(plain(&["", "a", "", ""]), "VG"), "a");
    assert_eq!(copied(plain(&["", ""]), "VG"), "");
}

const REPORT: &str = "\
# The export is ready

The **CSV export** works from the *Orders* page, on branch `feat/csv-export`.
Three commits.


- `src/export.rs`: one function, `rows()`, reads the orders
  - ~~a second one~~ removed
1. Build it with `just build`
- [x] tests, see [the issue](https://git.example/12)

> Do we keep the old format for `v1` clients?
> Nobody answered yet.

```rust
fn rows(from: usize) -> Vec<Row> {
\t// 500 at a time: **not** a sign here

    orders.iter().skip(from).take(500).collect()
}
```

| File | Lines | What for |
|:-----|------:|----------|
| `src/export.rs` | 120 | the export itself, and its errors |
| `src/orders.rs` | 8 | a button |

---
Left: the paths `src/*.rs`.
";

const CODE: &str = "\
fn rows(from: usize) -> Vec<Row> {
\t// 500 at a time: **not** a sign here

    orders.iter().skip(from).take(500).collect()
}";

/// What is copied from the first `from` to the first `to` after it, both
/// included.
fn between(text: Text, kind: Kind, from: &str, to: &str) -> String {
    let mut visual = begin(text, 0);
    visual.go(Move::Bottom, 10);
    visual.find(from).unwrap();
    visual.anchor = visual.cursor;
    visual.kind = kind;
    if from != to {
        visual.find(to).unwrap();
    }
    for c in to.chars().skip(1) {
        let Place { row, at } = visual.cursor();
        if at < visual.text.end_of(row).at {
            visual.put(Place { row, at: at + 1 });
        } else if c != ' ' || visual.text.joint(row) != Some(Joint::Space) {
            visual.put(Place {
                row: row + 1,
                at: 0,
            });
        }
    }
    visual.copied()
}

#[test]
fn a_whole_page_is_its_source() {
    for width in [100, 40, 24, 12] {
        for typed in ["VG", "vG", "GVVg", "Gvg"] {
            assert_eq!(copied(page(REPORT, width), typed), REPORT, "{width}");
        }
    }
}

#[test]
fn a_block_of_code_alone_gives_the_code() {
    for width in [100, 30, 16] {
        let whole = |kind, from| between(page(REPORT, width), kind, from, "}");
        assert_eq!(whole(Kind::Lines, "fn rows"), CODE, "{width}");
        assert_eq!(whole(Kind::Characters, "fn rows"), CODE, "{width}");
        // With the row that names its language, too.
        assert_eq!(whole(Kind::Lines, "rust"), CODE, "{width}");
    }
    assert_eq!(copied(page("```\na\n\n  b\n```\n", 40), "VG"), "a\n\n  b");
    assert_eq!(copied(page("- ```sh\n  a\n  b\n  ```", 40), "VG"), "a\nb");
    assert_eq!(copied(page("- ```\n  a\n  b\n  ```", 40), "VG"), "a\nb");
    assert_eq!(copied(page("> ```\n> a\n> b\n> ```", 40), "VG"), "a\nb");
    assert_eq!(copied(page("```\na\nb\nc\n```", 40), "Vj"), "a\nb");
}

#[test]
fn code_in_a_larger_choice_keeps_its_signs() {
    let text = between(page(REPORT, 100), Kind::Lines, "Nobody", "}");
    assert_eq!(
        text,
        format!("Nobody answered yet.\n\n```rust\n{CODE}\n```")
    );
    // A part of it has none.
    let text = between(page(REPORT, 100), Kind::Lines, "orders.iter", "120");
    assert!(text.starts_with("    orders.iter()"), "{text}");
    assert!(!text.contains("```"), "{text}");
    // Two blocks are more than one.
    let two = "```\na\n```\n```\nb\n```";
    assert_eq!(copied(page(two, 40), "VG"), two);
    let more = format!("{two}\nc");
    assert_eq!(copied(page(&more, 40), "Vj"), two);
}

#[test]
fn a_line_selected_whole_is_in_markdown() {
    let line = |word| between(page(REPORT, 100), Kind::Lines, word, word);
    assert_eq!(line("The export"), "# The export is ready");
    assert_eq!(
        line("CSV"),
        "The **CSV export** works from the *Orders* page, on branch `feat/csv-export`."
    );
    assert_eq!(line("a second"), "- ~~a second one~~ removed");
    assert_eq!(line("just build"), "1. Build it with `just build`");
    assert_eq!(
        line("tests"),
        "- [x] tests, see [the issue](https://git.example/12)"
    );
    assert_eq!(line("orders.rs"), "| `src/orders.rs` | 8 | a button |");
    assert_eq!(line("Left"), "Left: the paths `src/*.rs`.");
    // Cut by the screen, it has to be selected in all its rows.
    let source = "one **two** three\n\nfour";
    assert_eq!(copied(page(source, 8), "Vj"), "one **two** three");
    assert_eq!(copied(page(source, 8), "V"), "one two");
    // Several lines are what they are between.
    let text = between(page(REPORT, 100), Kind::Lines, "src/export", "just");
    assert_eq!(
        text,
        "- `src/export.rs`: one function, `rows()`, reads the orders\n  - \
         ~~a second one~~ removed\n1. Build it with `just build`"
    );
}

#[test]
fn a_part_of_a_line_gives_its_words() {
    for width in [100, 30] {
        let part = |from, to| between(page(REPORT, width), Kind::Characters, from, to);
        assert_eq!(part("CSV", "Orders"), "CSV export works from the Orders");
        assert_eq!(
            part("feat/csv-export", "feat/csv-export"),
            "feat/csv-export"
        );
        assert_eq!(part("see", "/12"), "see the issue (https://git.example/12");
        assert_eq!(part("just", "build"), "just build");
        assert_eq!(
            part("commits", "one function"),
            "commits.\n\n\n- src/export.rs: one function"
        );
        assert_eq!(
            part("Orders", "commits"),
            "Orders page, on branch feat/csv-export.\nThree commits"
        );
        assert_eq!(
            part("500 at", "orders.iter"),
            "500 at a time: **not** a sign here\n\n    orders.iter"
        );
    }
    let part = between(
        page(REPORT, 100),
        Kind::Characters,
        "120",
        "the export itself",
    );
    assert_eq!(part, "120 | the export itself");
}

#[test]
fn a_tab_is_one_character_even_cut() {
    for width in 4..20 {
        let source = "a\n\n```\nword\tword\tword\t.\n```";
        let mut visual = begin(page(source, width), 2);
        keys(&mut visual, "vG");
        assert_eq!(visual.copied(), "word\tword\tword\t.", "{width}");
    }
    let mut visual = begin(page("a\n\n```\nb\tc\n```", 40), 2);
    keys(&mut visual, "vl");
    // The bar is no part of it.
    assert_eq!(visual.lit(2), Some(2..7));
}

#[test]
fn several_texts_and_rows_follow_one_another() {
    let mut text = Text::default();
    text.plain("10:38  api to you", None);
    text.page("**done**\n", markdown::page("**done**\n", 40, Style::new()));
    text.plain("", None);
    text.plain("10:40  you to api", None);
    text.page(
        "```\na\n```",
        markdown::page("```\na\n```", 40, Style::new()),
    );
    let all = "10:38  api to you\n**done**\n\n10:40  you to api\n```\na\n```";
    assert_eq!(copied(text.clone(), "VG"), all);
    assert_eq!(copied(text.clone(), "jVV"), "**done**");
    assert_eq!(copied(text, "GVV"), "a");
}

#[test]
fn nothing_to_select() {
    let new = |text: Text, within| Visual::new(text, within, 0, Kind::Characters);
    assert!(new(Text::default(), 0..0).is_none());
    assert!(new(plain(&["a"]), 1..4).is_none());
    assert!(new(plain(&["a"]), 0..4).is_some());
    let visual = Visual::new(plain(&["a", "b", "c"]), 1..2, 0, Kind::Lines).unwrap();
    assert_eq!(visual.cursor().row, 1);
}

/// Numbers that look like chance, the same at each run.
struct Chance(u64);

impl Chance {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).unwrap() % most
    }
}

const PARTS: &[&str] = &[
    "word",
    " ",
    "  ",
    "\n",
    "\n\n",
    "é",
    "e\u{301}",
    "\u{301}",
    "日本",
    "👩\u{200d}💻",
    "\u{200d}",
    "\t",
    "**",
    "`",
    "[a](https://a.example)",
    "\n- ",
    "\n1. ",
    "\n> ",
    "\n# ",
    "\n```rs\n",
    "\n```\n",
    "\n    ",
    "\n| a | b |\n|---|:-:|\n| c ",
    "|",
    "\n---\n",
    "\u{1b}",
    "\r\n",
    "a.b(c)",
];

#[test]
fn no_key_leaves_the_text_whatever_it_is() {
    let mut chance = Chance(0x9e37_79b9_7f4a_7c15);
    for round in 0..1_500 {
        let count = 1 + chance.below(20);
        let source: String = (0..count)
            .map(|_| PARTS[chance.below(PARTS.len())])
            .collect();
        let width = 4 + chance.below(40);
        let mut text = Text::default();
        if round % 2 == 0 {
            text.page(&source, markdown::page(&source, width, Style::new()));
        } else {
            let joints = [
                None,
                Some(Joint::Space),
                Some(Joint::Cut),
                Some(Joint::Exact),
            ];
            for row in source.lines() {
                text.plain(row, joints[chance.below(4)]);
            }
        }
        let rows = text.len();
        let first = chance.below(3);
        let last = rows.saturating_sub(chance.below(3));
        let start = chance.below(rows + 2);
        let Some(mut visual) = Visual::new(text, first..last, start, Kind::Characters) else {
            continue;
        };
        visual.find("a");
        for _ in 0..60 {
            let typed = "hjklwbe0${}gGDUovVnN".as_bytes();
            let key = char::from(typed[chance.below(typed.len())]);
            keys(&mut visual, &key.to_string());
            for end in [visual.cursor.place, visual.anchor.place] {
                assert!((first..last).contains(&end.row), "{key} {end:?} {source:?}");
                let characters = visual.text.characters(end.row);
                assert!(end.at < characters.max(1), "{key} {end:?} {source:?}");
            }
            let cursor = visual.cursor_columns();
            let lit = visual.lit(visual.cursor().row).unwrap();
            assert!(!cursor.is_empty(), "{source:?}");
            assert!(lit.start <= cursor.start && cursor.end <= lit.end);
            for row in 0..rows {
                let lit = visual.lit(row);
                assert!(lit.is_none() || (first..last).contains(&row));
            }
            let _ = (visual.count(), visual.copied());
        }
        let ends = (visual.cursor, visual.anchor);
        keys(&mut visual, "oo");
        assert_eq!(ends, (visual.cursor, visual.anchor));
    }
}

#[test]
fn a_whole_page_is_its_source_whatever_it_is() {
    let mut chance = Chance(0x2545_f491_4f6c_dd1d);
    for _ in 0..3_000 {
        let count = 1 + chance.below(20);
        let source: String = (0..count)
            .map(|_| PARTS[chance.below(PARTS.len())])
            .collect();
        let width = 4 + chance.below(40);
        let laid = markdown::page(&source, width, Style::new());
        let mut text = Text::default();
        // Something else with it: a block of code is then never alone.
        text.plain("before", None);
        text.page(&source, laid.clone());
        let said = (1..text.len()).any(|row| text.characters(row) > 0);
        if !said {
            continue;
        }
        let whole = laid.source(&source, 0..source.len());
        assert_eq!(
            copied(text, "VG"),
            format!("before\n{}", whole.trim_end_matches('\n')),
            "{width} {source:?}"
        );
    }
}
