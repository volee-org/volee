use std::fmt::Write as _;
use std::time::Instant;

use ratatui::style::{Color, Modifier, Style};
use unicode_width::UnicodeWidthStr;

use super::{Page, Piece, Row, line, page, plain};
use crate::select::map;
use crate::theme::{self, Appearance};

/// What an agent writes at the end of its work, invented.
const REPORT: &str = "\
# The export is ready

The **CSV export** works from the *Orders* page, on branch `feat/csv-export`.
Three commits, `cargo nextest run` passes: **412 tests**, 0 failure.

## What changed

- `src/export.rs`: one function, `rows()`, reads the orders in pages of 500
- the button of the page
  - hidden when there is no order
  - ~~a second one in the menu~~ removed, nobody asked for it
1. Build it with `just build`
2. Open <https://shop.example/orders?from=1&to=2>
- [x] tests
- [ ] the guide, see [the issue](https://git.example/shop/issues/12)

> Do we keep the old format for `v1` clients?
> Nobody answered yet.

```rust
fn rows(from: usize) -> Vec<Row> {
    // 500 at a time: **not** a sign here
    orders.iter().skip(from).take(500).collect()
}
```

| File | Lines | What for |
|:-----|------:|----------|
| `src/export.rs` | 120 | the export itself, and its errors |
| `src/orders.rs` | 8 | a button |

---
Left: the paths `src/*.rs` and tests/*.rs, 2 * 3 * 4, snake_case, a ` alone.";

fn base() -> Style {
    theme::fg(theme::TEXT)
}

fn row_text(row: &Row) -> String {
    row.pieces.iter().map(|piece| piece.text.as_str()).collect()
}

fn shown(text: &str, width: usize) -> Vec<String> {
    page(text, width, base())
        .rows
        .iter()
        .map(row_text)
        .collect()
}

fn one(text: &str) -> String {
    shown(text, 200).join("\n")
}

fn piece<'a>(page: &'a Page, text: &str) -> &'a Piece {
    page.rows
        .iter()
        .flat_map(|row| &row.pieces)
        .find(|piece| piece.text == text)
        .unwrap_or_else(|| panic!("no piece {text:?}: {:?}", page.rows))
}

fn has(text: &str, words: &str, modifier: Modifier) -> bool {
    let page = page(text, 200, base());
    piece(&page, words).style.add_modifier.contains(modifier)
}

#[test]
fn a_report_reads_well_in_every_width() {
    for width in [100, 76, 40, 20] {
        let mut said = String::new();
        for row in shown(REPORT, width) {
            assert!(row.width() <= width, "{width}: {row}");
            let _ = writeln!(said, "{row}");
        }
        insta::assert_snapshot!(format!("report_{width}"), said);
    }
}

#[test]
fn signs_become_looks() {
    assert_eq!(one("a **b c** d *e* _f_ ~~g~~ `h i`"), "a b c d e f g h i");
    assert!(has("a **b c** d", "b c", Modifier::BOLD));
    assert!(has("a *b* d", "b", Modifier::ITALIC));
    assert!(has("a _b_ d", "b", Modifier::ITALIC));
    assert!(has("a ~~b~~ d", "b", Modifier::CROSSED_OUT));
    assert!(has("# b", "b", Modifier::BOLD));
    let both = Modifier::BOLD | Modifier::ITALIC;
    assert!(has("***b***", "b", both));
    assert!(has("**a *b***", "b", both));
    assert!(has("**two\nlines**", "lines", Modifier::BOLD));
    assert!(has("**`b`**", "b", Modifier::BOLD));
    assert!(has("l'**arbre** ici", "arbre", Modifier::BOLD));
    assert!(has("これは**太字**です", "太字", Modifier::BOLD));
    let code = page("a `b` c", 80, base());
    assert!(piece(&code, "b").style.bg.is_some());
    assert_ne!(piece(&code, "b").style.fg, piece(&code, "a ").style.fg);
    assert_eq!(one("`` a`b ``"), "a`b");
    assert_eq!(one(r"a \*b\* c"), "a *b* c");
}

#[test]
fn what_may_not_be_a_sign_stays() {
    for text in [
        "mission/volee-0-27-0",
        "*.rs",
        "*.rs and *.toml, or *.md*",
        "src/*.rs, lib/*.rs",
        "crates/*/src and docs/*/x",
        "**/*.rs and **/*.toml",
        "snake_case and other_case_here",
        "__init__.py and __main__",
        "2 * 3 * 4 = 24",
        "2*3*4 = 24",
        "2**3**4",
        "a ` alone",
        "**never closed",
        "*args, **kwargs",
        "(*p) = (*q)",
        "~5 min or ~10",
        "table[index](x.y)",
        "[ ] and [x] and [a](b)",
        "a && b || c > d < e",
        r"C:\Users\me and \[a-z\]",
        r"grep 'a\|b' file",
        "#12 is not a title, C# neither",
        "-5 degrees",
        "volee <agent> --all",
        "&nbsp; <br> <!-- hm -->",
        "a | b",
        "====",
        "*",
        "**",
        "`",
        "_",
        "[](",
        "a_b* c*_d",
    ] {
        assert_eq!(one(text), text);
        assert_eq!(plain(text), text);
    }
}

#[test]
fn a_block_of_code_shows_its_signs_as_they_are() {
    let text = "```sh\ncargo test **x**  # `y`\n\tmake\n```\nafter";
    assert_eq!(
        one(text),
        "sh\n│ cargo test **x**  # `y`\n│     make\nafter"
    );
    // Never closed: what was cut is still there.
    assert_eq!(
        one("before\n```\nlet a = 1;\n\n- b"),
        "before\n│ let a = 1;\n│\n│ - b"
    );
    assert_eq!(
        one("said:\n\n    make *x*\n\nafter"),
        "said:\n\n│ make *x*\n\nafter"
    );
    // In an item, the code starts where the item does.
    assert_eq!(one("- a\n  ```\n  b\n    c\n  ```"), "• a\n  │ b\n  │   c");
}

#[test]
fn lists_nest_and_go_on_under_their_words() {
    let text = "- one two three\n  - four five six\n    seven\n    1. eight\n- nine";
    assert_eq!(
        shown(text, 14),
        [
            "• one two",
            "  three",
            "  • four five",
            "    six",
            "    seven",
            "    1. eight",
            "• nine"
        ]
    );
    // Deeper than there is room for, it is still read.
    let deep: String = (0..30).fold(String::new(), |mut text, level| {
        let _ = writeln!(text, "{}- level{level}", "  ".repeat(level));
        text
    });
    let rows = shown(&deep, 20);
    assert!(rows.iter().all(|row| row.width() <= 20), "{rows:?}");
    assert!(rows.iter().any(|row| row.contains("level29")), "{rows:?}");
}

#[test]
fn a_link_never_hides_its_address() {
    assert_eq!(
        one("see [the *PR*](https://a.example/1) now"),
        "see the PR (https://a.example/1) now"
    );
    assert_eq!(
        one("[https://bank.example](https://evil.example)"),
        "https://bank.example (https://evil.example)"
    );
    assert_eq!(
        one("[a.rs](a.rs) <https://b.example/_c_>"),
        "a.rs https://b.example/_c_"
    );
    assert_eq!(one("![shot](img/a.png)"), "shot (img/a.png)");
    assert_eq!(one("![](img/a.png)"), "img/a.png");
    assert_eq!(
        one("[x](https://a.example \"a title\")"),
        "x (https://a.example \"a title\")"
    );
    assert_eq!(
        one("**https://a.example/b_c_d/** (https://a.example/e_(f))."),
        "https://a.example/b_c_d/ (https://a.example/e_(f))."
    );
    assert_eq!(plain("[a](https://b.example)"), "a (https://b.example)");
}

#[test]
fn a_table_folds_when_there_is_no_room() {
    let text =
        "| Name | What |\n|---|--:|\n| `a\\|b` | one two three four five |\n| c | `x|y` | more |";
    assert_eq!(
        shown(text, 60),
        [
            "Name │                    What │",
            "─────┼─────────────────────────┼─────",
            "a|b  │ one two three four five │",
            "c    │                     x|y │ more",
        ]
    );
    assert_eq!(
        shown(text, 28),
        [
            "Name │           What │",
            "─────┼────────────────┼─────",
            "a|b  │  one two three │",
            "     │      four five │",
            "c    │            x|y │ more",
        ]
    );
    assert_eq!(
        shown(text, 18),
        [
            "Name: a|b",
            "  What: one two",
            "  three four five",
            "Name: c",
            "  What: x|y",
            "  more"
        ]
    );
}

#[test]
fn nothing_speaks_to_the_terminal_or_hides() {
    let text = "a\u{1b}[31mb\u{7}\r\n`c\u{202e}d` \u{200b}\u{ad}\u{9b}2J \u{e0041} x\ry\n```\n\u{1b}]52;c;aaaa\u{7}\n```\n[t](https://a.example/\u{202e}x)";
    for width in [3, 10, 200] {
        for row in &page(text, width, base()).rows {
            for (text, _) in row.spans() {
                let (text, _) = map::unmarked(&text);
                assert!(!text.chars().any(super::clean::hides), "{text:?}");
            }
        }
    }
    assert_eq!(
        shown(text, 200)[..2],
        [
            "a\\x1b[31mb\\x07",
            "c\\u{202e}d \\u{200b}\\xad\\x9b2J \\u{e0041} x\\x0dy"
        ]
    );
    assert!(!plain(text).chars().any(super::clean::hides));
    // What is copied neither.
    let all = page(text, 80, base()).source(text, 0..text.len());
    assert!(
        !all.chars().any(|c| c != '\n' && super::clean::hides(c)),
        "{all:?}"
    );
    // A family is one picture.
    assert_eq!(
        one("👨\u{200d}👩\u{200d}👧 ❤\u{fe0f}"),
        "👨\u{200d}👩\u{200d}👧 ❤\u{fe0f}"
    );
}

#[test]
fn rows_are_cut_between_characters_and_say_how_they_go_on() {
    let text = "**été** 日本語日本語 👩\u{200d}💻👩\u{200d}💻 `src/a_very_long_path/file.rs` e\u{301}e\u{301}e\u{301}";
    for width in 2..40 {
        let page = page(text, width, base());
        let mut back = String::new();
        for row in &page.rows {
            let said = row_text(row);
            assert!(said.width() <= width, "{width}: {said:?}");
            assert!(!said.starts_with(['\u{301}', '\u{200d}']), "{said:?}");
            back.push_str(&said);
            match row.joint {
                Some(map::SPACE) => back.push(' '),
                Some(map::CUT) | None => {}
                Some(other) => panic!("{other:?}"),
            }
        }
        assert_eq!(back, plain(text), "{width}");
    }
}

#[test]
fn one_row_loses_no_word() {
    let text = "## Done\n\n- **one**: `a`\n- [ ] two\n\n1. three\nfour\n\n| a | b |\n|---|---|\n| c | d |\n\n```\nlet e;\n```\n---\n> f";
    assert_eq!(
        plain(text),
        "Done · one: a · ☐ two · 1. three · four a · b · c · d · let e; f"
    );
    let width = |width| -> String {
        line(
            "**The tests** pass, the `review` found nothing else",
            width,
            base(),
        )
        .into_iter()
        .map(|(text, _)| text)
        .collect()
    };
    assert_eq!(width(80), "The tests pass, the review found nothing else");
    assert_eq!(width(28), "The tests pass, the review…");
    assert_eq!(width(18), "The tests pass…");
    assert_eq!(width(4), "The…");
    assert_eq!(width(1), "…");
    assert_eq!(width(0), "");
    for columns in 0..200 {
        let said: String = line(REPORT, columns, base())
            .into_iter()
            .map(|(text, _)| text)
            .collect();
        assert!(said.width() <= columns, "{columns}: {said}");
        assert!(!said.contains('\n'));
    }
}

/// What is copied between the first and the last piece that hold `from` and
/// `to`.
fn copied(text: &str, from: &str, to: &str) -> String {
    let page = page(text, 200, base());
    let pieces: Vec<&Piece> = page.rows.iter().flat_map(|row| &row.pieces).collect();
    let place = |words: &str| {
        let piece = pieces.iter().find(|p| p.text.contains(words)).unwrap();
        let at = piece.at.start + piece.text.find(words).unwrap();
        at..at + words.len()
    };
    page.source(text, place(from).start..place(to).end)
}

#[test]
fn a_copy_gives_back_what_was_written() {
    for width in [10, 80] {
        assert_eq!(
            page(REPORT, width, base()).source(REPORT, 0..REPORT.len()),
            REPORT
        );
    }
    let text = "Run `cargo test` in **the *old* folder**, see [it](https://a.example/b) now";
    assert_eq!(copied(text, "Run", "now"), text);
    assert_eq!(copied(text, "cargo", "test"), "cargo test");
    assert_eq!(copied(text, "Run", "test"), "Run `cargo test`");
    assert_eq!(copied(text, "cargo", "old"), "`cargo test` in the *old*");
    assert_eq!(copied(text, "https", "/b"), "https://a.example/b");
    let block = "Then:\n```sh\nmake\nmake install\n```\ndone";
    assert_eq!(copied(block, "make", "install"), "make\nmake install");
    assert_eq!(copied(block, "Then", "done"), block);
    let quote = "> one\n> **two**\n\nthree";
    assert_eq!(copied(quote, "one", "two"), "one\n**two**");
    assert_eq!(
        copied(quote, "one", "three"),
        "one\n> **two**\n\nthree".replacen("one\n> ", "> one\n> ", 1)
    );
}

/// Texts made at random of what a parser gets wrong.
fn odd_texts() -> impl Iterator<Item = String> {
    const PARTS: &[&str] = &[
        "*",
        "**",
        "***",
        "_",
        "__",
        "~~",
        "`",
        "``",
        "```",
        "\n```\n",
        "\\",
        "[",
        "](",
        ")",
        "](https://a.example)",
        "<",
        ">",
        "\n> ",
        "\n- ",
        "\n  - ",
        "\n1. ",
        "\n# ",
        " # ",
        "|",
        "\n|---|---|\n",
        "\n| a | b |\n|---|:-:|\n| c ",
        "\n---\n",
        "\n\n",
        "\n    ",
        "\t",
        " ",
        "  ",
        "word",
        "é",
        "日本",
        "👩\u{200d}💻",
        "\u{200d}",
        "e\u{301}",
        "\u{1b}",
        "\r\n",
        "\r",
        "- [x] ",
        "https://b.example/_c_",
        "!",
        "a.rs",
        "/",
        "x",
    ];
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move |most: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed >> 33).unwrap() % most
    };
    (0..6_000).map(move |_| {
        let count = 1 + next(24);
        (0..count).map(|_| PARTS[next(PARTS.len())]).collect()
    })
}

#[test]
fn nothing_is_lost_whatever_the_text() {
    for text in odd_texts() {
        for width in [8, 13, 40] {
            let page = page(&text, width, base());
            let mut there = vec![false; text.len()];
            for row in &page.rows {
                let said = row_text(row);
                assert!(said.width() <= width, "{width} {text:?}: {said:?}");
                for piece in &row.pieces {
                    assert!(text.get(piece.at.clone()).is_some(), "{text:?} {piece:?}");
                    there[piece.at.clone()].fill(true);
                }
            }
            for (at, c) in text.char_indices() {
                let sign = " \t\r\n\\`*_~[]()!<>#|:-".contains(c);
                assert!(there[at] || sign, "{c:?} at {at} is lost: {text:?}");
            }
            assert_eq!(
                page.source(&text, 0..text.len()),
                super::clean::safe(&text),
                "{text:?}"
            );
        }
        let _ = line(&text, 9, base());
    }
}

#[allow(clippy::many_single_char_names)] // Red, green, blue.
/// How far apart two colors are, as WCAG counts it.
fn contrast(a: Color, b: Color) -> f64 {
    let light = |color| {
        let Color::Rgb(r, g, b) = color else {
            panic!("{color:?}")
        };
        let one = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * one(r) + 0.7152 * one(g) + 0.0722 * one(b)
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn every_theme_shows_every_look() {
    let text = "# title\nwords `code` [link](https://a.example)";
    let both = [Appearance::Dark, Appearance::Light];
    let themes = theme::all(&[]);
    for (choice, on) in themes.iter().flat_map(|theme| both.map(|on| (theme, on))) {
        theme::activate(choice.palette(on));
        let ground = Color::from(theme::BASE);
        let page = page(text, 80, theme::fg(theme::TEXT));
        for row in &page.rows {
            for piece in &row.pieces {
                let own = piece.style.fg.unwrap();
                let far = contrast(own, piece.style.bg.unwrap_or(ground));
                assert!(far >= 3.0, "{}: {:?} {far:.1}", choice.name, piece.text);
            }
        }
        let fgs = |words| piece(&page, words).style.fg;
        assert_ne!(fgs("code"), fgs("words "), "{}", choice.name);
        assert_ne!(fgs("link"), fgs("words "), "{}", choice.name);
    }
    theme::activate(theme::Palette::default());
}

/// Texts that would take far longer if a part were read again for each sign. The limit is
/// far above what one takes: a loaded machine is slow too.
#[test]
fn no_text_takes_long() {
    let many = |part: &str| part.repeat(100_000 / part.len());
    for text in [
        many("*a "),
        many("a* "),
        many("*a _b "),
        many("**a* "),
        many("["),
        many("[a]("),
        many("[a](b.c"),
        many("`a ``b "),
        many("https://"),
        many("<https://"),
        many("> "),
        many("- "),
        many("|"),
        many("a|b\n"),
        many("|a\n|-\n"),
        many("(https://a)))"),
        many("\\*"),
        many("word "),
        many("日"),
        format!("{}\n", many(" ")),
        many("\n"),
        many("_a__b "),
        format!("*a {}", many("_b c* ")),
        format!("| a | b |\n|---|---|\n{}", many("| c | d |\n")),
    ] {
        let start = Instant::now();
        let rows = page(&text, 80, base()).rows.len();
        let _ = line(&text, 80, base());
        let took = start.elapsed();
        let head: String = text.chars().take(12).collect();
        assert!(took.as_secs() < 20, "{head:?}: {took:?} for {rows} rows");
    }
}

/// `cargo test --release -p volee-tui -- --ignored --nocapture markdown_speed`
#[test]
#[ignore = "a measure, not a check"]
fn markdown_speed() {
    let mut said = String::new();
    for times in [1, 10, 100, 1_000] {
        let text = format!("{REPORT}\n\n").repeat(times);
        let rounds = 2_000 / times.max(20);
        let each = |what: &dyn Fn()| {
            let start = Instant::now();
            for _ in 0..rounds {
                what();
            }
            start.elapsed() / u32::try_from(rounds).unwrap()
        };
        let whole = each(&|| drop(page(&text, 100, base())));
        let row = each(&|| drop(line(&text, 100, base())));
        let bare = each(&|| drop(crate::draw::windows::wrap(&text, 100)));
        let _ = writeln!(
            said,
            "{} bytes: page {whole:?}, one row {row:?}, plain wrap {bare:?}",
            text.len()
        );
    }
    std::fs::write(std::env::temp_dir().join("volee-markdown-speed.txt"), said).unwrap();
}
