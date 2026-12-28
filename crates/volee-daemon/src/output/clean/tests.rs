use super::*;

const SMALL: Limits = Limits {
    columns: 20,
    lines: 4,
    text: 60,
    open: 32,
};

fn all(bytes: &[u8]) -> Cleaned {
    clean(bytes, Start::Line, Limits::default())
}

/// The text of every line, the one that is not finished included.
fn texts(bytes: &[u8]) -> Vec<String> {
    let done = all(bytes);
    let lines = done.lines.into_iter().chain(done.open);
    lines.map(|line| line.text).collect()
}

fn one(text: &str) -> String {
    texts(text.as_bytes()).concat()
}

/// Reads `bytes` as they come, in pieces that end at `cuts`, as the reader does:
/// what is not done with is given again with what follows.
fn in_pieces(bytes: &[u8], cuts: &[usize], limits: Limits) -> (Vec<Line>, Option<Line>) {
    let (mut lines, mut open) = (Vec::new(), None);
    let (mut from, mut start) = (0, Start::Line);
    for end in cuts.iter().copied().chain([bytes.len()]) {
        loop {
            let done = clean(&bytes[from..end.max(from)], start, limits);
            lines.extend(done.lines);
            open = done.open;
            from += done.taken;
            start = done.next;
            if !done.more {
                break;
            }
            assert!(done.taken > 0, "it says there is more and does not move");
        }
    }
    (lines, open)
}

#[test]
fn finished_lines_are_done_with_and_the_last_one_is_read_again() {
    let done = all(b"one\ntwo\nend");
    assert_eq!(done.lines.len(), 2);
    assert_eq!(done.open.unwrap().text, "end");
    assert_eq!(done.taken, 8);
    assert_eq!(done.next, Start::Line);
    assert!(!done.more);
    assert_eq!(all(b""), Cleaned::default());
    assert_eq!(all(b"\n").open, None);
    assert_eq!(texts(b"a\r\n\r\nb\r\n"), ["a", "", "b"]);
}

#[test]
fn colours_titles_and_links_are_taken_out() {
    assert_eq!(
        one("\x1b[1;38;5;196mred\x1b[0m and \x1b[38:2::1:2:3mmore\x1b[m"),
        "red and more"
    );
    assert_eq!(one("\x1b]0;a title\x07text"), "text");
    assert_eq!(
        one("\x1b]8;;https://example.org\x1b\\link\x1b]8;;\x1b\\."),
        "link."
    );
    assert_eq!(one("\x1b(B1\x1b=2\x1b73\x1bPq#0\x1b\\4"), "1234");
    assert_eq!(one("\x1b[?25lhidden cursor\x1b[?25h"), "hidden cursor");
    // Not said for this line alone.
    assert_eq!(one("a\x1b[2J\x1b[Hb"), "ab");
}

#[test]
fn a_code_that_its_line_cuts_is_dropped_and_the_next_line_is_whole() {
    for cut in [
        "\x1b",
        "\x1b[",
        "\x1b[3",
        "\x1b(",
        "\x1b]0;title",
        "\x1b]0;t\x1b",
    ] {
        let text = format!("a{cut}\nnext");
        assert_eq!(texts(text.as_bytes()), ["a", "next"], "{cut:?}");
    }
}

#[test]
fn a_progress_bar_shows_its_last_state() {
    assert_eq!(one("10%\r55%\r100%"), "100%");
    assert_eq!(one("10%\r55%\r"), "55%");
    // As in a terminal, what is not written over stays, unless it is erased.
    assert_eq!(one("downloading\rdone"), "doneloading");
    assert_eq!(one("downloading\r\x1b[Kdone"), "done");
    assert_eq!(one("downloading\x1b[2K\rdone"), "done");
    assert_eq!(one("downloading\rdone\x1b[K"), "done");
    assert_eq!(one("abcdef\x1b[3D\x1b[1K!"), "   !ef");
    assert_eq!(one("abc\x1b[1GX\x1b[2CY"), "XbcY");
    assert_eq!(one("|\x08/\x08-"), "-");
    assert_eq!(one("\x08\x08a"), "a");
}

#[test]
fn a_tab_goes_to_the_next_stop() {
    assert_eq!(one("a\tb\tc"), "a       b       c");
    assert_eq!(one("12345678\tb"), "12345678        b");
}

#[test]
fn other_controls_are_shown_and_never_sent() {
    assert_eq!(one("a\0b\x07\x7f"), "a␀b␇␡");
    assert_eq!(one("\u{9b}31m"), "<9b>31m");
    assert_eq!(one("safe\u{202e}txt"), "safe<202e>txt");
    assert_eq!(one("\x1bé"), "␛é");
}

#[test]
fn bytes_that_are_no_text_are_replaced() {
    assert_eq!(texts(b"no\xebl\n"), ["no\u{fffd}l"]);
    // Cut by the end of the reading: not shown yet, and not lost.
    let whole = "é€🦀".as_bytes();
    assert_eq!(texts(&whole[..1]), [""]);
    assert_eq!(texts(&whole[..4]), ["é"]);
    assert_eq!(texts(&whole[..8]), ["é€"]);
    assert_eq!(texts(whole), ["é€🦀"]);
}

#[test]
fn a_long_line_is_bounded_and_says_so() {
    let done = clean(&[b'x'; 30], Start::Line, SMALL);
    let open = done.open.unwrap();
    assert_eq!((open.text.len(), open.cut), (20, true));
    assert_eq!(done.taken, 0);
    // Erased and written again, it is whole.
    let again = clean(b"xxxxxxxxxxxxxxxxxxxxxxxxx\r\x1b[Kok", Start::Line, SMALL);
    assert_eq!(
        again.open.unwrap(),
        Line {
            text: "ok".into(),
            cut: false
        }
    );
    // A few bytes cannot ask for more room than there is.
    let far = one("\x1b[99999999999999999999999Gx\x1b[4000000000Cy\t\tz");
    assert_eq!(far, "");
}

#[test]
fn a_line_that_never_ends_is_given_once_then_passed_over() {
    let mut bytes = vec![b'x'; 100];
    let done = clean(&bytes, Start::Line, SMALL);
    assert_eq!(done.lines.len(), 1);
    assert!(done.lines[0].cut);
    assert_eq!(
        (done.taken, done.next, done.open),
        (100, Start::InLine, None)
    );
    bytes.extend(b"xxx\nnext\n");
    let done = clean(&bytes[100..], done.next, SMALL);
    assert_eq!(done.lines[0].text, "next");
    assert_eq!((done.taken, done.next), (9, Start::Line));
    // Half a line end is not a line of its own.
    let done = clean(b"xx\r", Start::InLine, SMALL);
    assert_eq!((done.taken, done.next), (2, Start::InLine));
    assert_eq!(clean(b"\r\nnext\n", done.next, SMALL).lines[0].text, "next");
}

#[test]
fn a_progress_bar_that_never_ends_its_line_starts_from_its_last_state() {
    let states: Vec<String> = (0..40).map(|n| format!("{n:>3} of 40\r")).collect();
    let bar = states.concat();
    let done = clean(bar.as_bytes(), Start::Line, SMALL);
    assert_eq!(done.lines, []);
    assert_eq!(done.open.unwrap().text, " 39 of 40");
    assert_eq!(done.taken, bar.len() - 10);
    assert_eq!(done.next, Start::Line);
}

#[test]
fn a_reading_stops_at_its_limits_and_the_next_one_goes_on() {
    let text = "line\n".repeat(10);
    let done = clean(text.as_bytes(), Start::Line, SMALL);
    assert_eq!((done.lines.len(), done.taken, done.more), (4, 20, true));
    let (lines, open) = in_pieces(text.as_bytes(), &[], SMALL);
    assert_eq!((lines.len(), open), (10, None));
    // Four lines of twenty are over the sixty characters of a reading.
    let wide = "\x1b[20Gx\n".repeat(9);
    let done = clean(wide.as_bytes(), Start::Line, SMALL);
    assert_eq!((done.lines.len(), done.more), (3, true));
}

#[test]
fn a_first_reading_starts_with_a_line_and_keeps_the_last_ones() {
    assert_eq!(pass_over(b"half\nwhole\n", false, SMALL), 5);
    assert_eq!(pass_over(b"half\nwhole\n", true, SMALL), 0);
    assert_eq!(pass_over(b"1%\r2%\r3%", false, SMALL), 3);
    assert_eq!(
        pass_over("é tail".as_bytes().split_at(1).1, false, SMALL),
        1
    );
    assert_eq!(pass_over(b"", false, SMALL), 0);
    let six = b"1\n2\n3\n4\n5\n6\n";
    let from = pass_over(six, true, SMALL);
    let done = clean(&six[from..], Start::Line, SMALL);
    assert_eq!(done.lines[0].text, "3");
    assert!(!done.more);
}

#[test]
fn a_program_or_an_archive_is_not_text() {
    assert!(is_text(b""));
    assert!(is_text("\x1b[32m✓\x1b[0m 12 passés\r\n".as_bytes()));
    assert!(is_text(b"d\xe9j\xe0 pass\xe9e, \xe0 refaire"));
    assert!(is_text(&"é".as_bytes()[..1]));
    assert!(!is_text(b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0"));
    assert!(!is_text(b"w\0i\0d\0e\0"));
    let mut random = Seeded(7);
    let noise: Vec<u8> = (0..4_000).map(|_| random.byte()).collect();
    assert!(!is_text(&noise));
}

/// The same numbers at every run (splitmix64), so that a failure can be tried
/// again from the seed it names.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, end: usize) -> usize {
        usize::try_from(self.next() % end as u64).unwrap()
    }

    fn byte(&mut self) -> u8 {
        self.next().to_le_bytes()[0]
    }

    /// An output made of what goes wrong: codes whole and cut, line ends of
    /// every kind, characters of several bytes, and noise.
    fn output(&mut self) -> Vec<u8> {
        const PIECES: &[&[u8]] = &[
            b"word",
            b" ",
            b"\n",
            b"\n",
            b"\r\n",
            b"\r",
            b"\t",
            b"\x08",
            b"\x1b",
            b"\x1b[",
            b"\x1b[31m",
            b"\x1b[K",
            b"\x1b[1K",
            b"\x1b[2K",
            b"\x1b[7G",
            b"\x1b[3D",
            b"\x1b[99999999999999999999C",
            b"\x1b[?25l",
            b"\x1b]0;title",
            b"\x07",
            b"\x1b\\",
            b"\x1bP1;2q",
            b"\x1b(B",
            b"\x18",
            b"\0",
            b"\x7f",
            b"\xc3",
            b"\xa9",
            "é".as_bytes(),
            "🦀".as_bytes(),
            "\u{202e}".as_bytes(),
            "\u{9b}".as_bytes(),
            "\u{9c}".as_bytes(),
        ];
        let mut out = Vec::new();
        for _ in 0..self.below(60) {
            if self.below(8) == 0 {
                out.push(self.byte());
            } else {
                out.extend(PIECES[self.below(PIECES.len())]);
            }
        }
        out
    }
}

#[test]
fn nothing_a_program_writes_gets_past_the_limits_or_reaches_the_terminal() {
    for seed in 0..20_000 {
        let mut random = Seeded(seed);
        let bytes = random.output();
        for (start, limits) in [
            (Start::Line, SMALL),
            (Start::InLine, SMALL),
            (Start::Line, Limits::default()),
        ] {
            let done = clean(&bytes, start, limits);
            assert!(done.taken <= bytes.len(), "seed {seed}");
            assert!(done.lines.len() <= limits.lines + 1, "seed {seed}");
            assert!(
                bytes.len() <= limits.open || done.taken > 0,
                "seed {seed}: it stays at the same place"
            );
            for line in done.lines.iter().chain(&done.open) {
                assert!(line.text.chars().count() <= limits.columns, "seed {seed}");
                assert!(
                    !line.text.chars().any(|c| c.is_control() || is_hidden(c)),
                    "seed {seed}: {:?}",
                    line.text
                );
            }
        }
        let from = pass_over(&bytes, false, SMALL);
        assert!(from <= bytes.len(), "seed {seed}");
        let _ = is_text(&bytes);
    }
}

#[test]
fn a_reading_cut_anywhere_gives_the_same_lines() {
    for seed in 0..20_000 {
        let mut random = Seeded(seed);
        let bytes = random.output();
        let mut cuts: Vec<usize> = (0..random.below(6))
            .map(|_| random.below(bytes.len() + 1))
            .collect();
        cuts.sort_unstable();
        // No line is longer than what is read again.
        let limits = Limits {
            open: 10_000,
            ..SMALL
        };
        assert_eq!(
            in_pieces(&bytes, &cuts, limits),
            in_pieces(&bytes, &[], limits),
            "seed {seed}, cut at {cuts:?}"
        );
    }
}
