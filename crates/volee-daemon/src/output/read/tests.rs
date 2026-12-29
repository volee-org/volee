use std::io::Write as _;
use std::os::unix::fs::MetadataExt;

use super::*;

fn file(text: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b1.output");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

fn texts(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

fn add(path: &Path, text: &[u8]) {
    let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    file.write_all(text).unwrap();
}

#[test]
fn the_first_reading_gives_the_lines_and_the_next_only_what_is_new() {
    let (_dir, path) = file(b"one\ntwo\n3 of");
    let first = follow(&path, None).unwrap();
    assert_eq!(texts(&first.lines), ["one", "two"]);
    assert_eq!(
        first.open.as_ref().map(|line| line.text.as_str()),
        Some("3 of")
    );
    assert!(!first.again && !first.more && first.left_out == 0);
    assert!(first.wrote_at.is_some());
    add(&path, b" 4\nfour\n");
    let second = follow(&path, first.next.as_ref()).unwrap();
    assert_eq!(texts(&second.lines), ["3 of 4", "four"]);
    assert_eq!(second.open, None);
    let third = follow(&path, second.next.as_ref()).unwrap();
    assert!(third.lines.is_empty() && third.open.is_none() && !third.again);
    assert_eq!(third.next, second.next);
}

#[test]
fn colours_are_taken_out_and_a_rewritten_line_shows_its_last_state() {
    let (_dir, path) = file(b"\x1b[32mok\x1b[0m\n10%\r50%\r100%\n");
    let read = follow(&path, None).unwrap();
    assert_eq!(texts(&read.lines), ["ok", "100%"]);
}

#[test]
fn only_the_end_of_a_long_file_is_read_and_what_was_left_out_is_counted() {
    let line = [b'x'; 99];
    let mut text = Vec::new();
    for _ in 0..4_000 {
        text.extend_from_slice(&line);
        text.push(b'\n');
    }
    text.extend_from_slice(b"the end\n");
    let (_dir, path) = file(&text);
    let read = follow(&path, None).unwrap();
    assert!(
        read.left_out > 0 && read.left_out.is_multiple_of(100),
        "{}",
        read.left_out
    );
    assert_eq!(
        read.left_out + 100 * (read.lines.len() as u64 - 1) + 8,
        text.len() as u64
    );
    assert_eq!(read.lines.last().unwrap().text, "the end");
    assert!(!read.more);
    assert_eq!(read.next.as_ref().unwrap().at, text.len() as u64);
}

#[test]
fn a_file_that_got_shorter_or_was_replaced_is_read_again_from_its_end() {
    let (_dir, path) = file(b"one\ntwo\n");
    let first = follow(&path, None).unwrap();
    std::fs::write(&path, b"new\n").unwrap();
    let shorter = follow(&path, first.next.as_ref()).unwrap();
    assert!(shorter.again);
    assert_eq!(texts(&shorter.lines), ["new"]);
    let other = path.with_file_name("other");
    std::fs::write(&other, b"another file\nof the same length or more\n").unwrap();
    std::fs::rename(&other, &path).unwrap();
    let replaced = follow(&path, shorter.next.as_ref()).unwrap();
    assert!(replaced.again);
    assert_eq!(replaced.lines.len(), 2);
}

#[test]
fn a_file_that_is_not_text_gives_no_line() {
    let bytes: Vec<u8> = (0..2_000u32).map(|n| (n % 251) as u8).collect();
    let (_dir, path) = file(&bytes);
    let read = follow(&path, None).unwrap();
    assert_eq!(read.reading, Reading::NotText);
    assert!(read.lines.is_empty() && read.open.is_none());
    assert_eq!(tail(&path, 3).unwrap().0, Vec::new());
}

#[test]
fn a_link_a_folder_a_pipe_and_a_missing_file_are_not_read() {
    let (dir, path) = file(b"a secret\n");
    let link = dir.path().join("link.output");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert_eq!(follow(&link, None).unwrap_err(), NoOutput::Refused);
    assert_eq!(tail(&link, 3).unwrap_err(), NoOutput::Refused);
    assert_eq!(follow(dir.path(), None).unwrap_err(), NoOutput::Refused);
    let missing = dir.path().join("gone.output");
    assert_eq!(follow(&missing, None).unwrap_err(), NoOutput::Gone);
    let pipe = dir.path().join("pipe.output");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.is_ok_and(|status| status.success()));
    // Nobody writes to it: opening it must not wait.
    assert_eq!(follow(&pipe, None).unwrap_err(), NoOutput::Refused);
}

#[test]
fn reading_changes_neither_the_file_nor_when_it_was_written() {
    let (_dir, path) = file(b"one\ntwo\n");
    let before = std::fs::metadata(&path).unwrap();
    let read = follow(&path, None).unwrap();
    follow(&path, read.next.as_ref()).unwrap();
    tail(&path, 3).unwrap();
    let after = std::fs::metadata(&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"one\ntwo\n");
    assert_eq!((before.len(), before.ino()), (after.len(), after.ino()));
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    assert_eq!(before.mode(), after.mode());
}

#[test]
fn the_cards_get_the_last_lines_that_say_something() {
    let (_dir, path) = file(b"one\n\ntwo\n   \nthree\nfour\n\nfi");
    let (lines, wrote_at) = tail(&path, 3).unwrap();
    assert_eq!(texts(&lines), ["three", "four", "fi"]);
    assert!(wrote_at.is_some());
    assert_eq!(tail(&path, 0).unwrap().0, Vec::new());
    let (_dir, empty) = file(b"");
    assert_eq!(tail(&empty, 3).unwrap().0, Vec::new());
}

#[test]
fn the_cards_read_the_last_bytes_only() {
    let mut text = vec![b'x'; 100_000];
    text.extend_from_slice(b"\nlast\n");
    let (_dir, path) = file(&text);
    let (lines, _) = tail(&path, 3).unwrap();
    assert_eq!(texts(&lines), ["last"]);
}

/// A small generator with a seed: the same bytes at each run.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn read_in_pieces_a_file_gives_the_lines_it_gives_at_once() {
    let mut seeded = Seeded(0x9E37_79B9_7F4A_7C15);
    let parts: [&[u8]; 8] = [
        b"plain words ",
        b"\n",
        b"\x1b[1;31mred\x1b[0m",
        b"\r",
        "accentu\u{e9} \u{2713} ".as_bytes(),
        b"\t",
        b"\x1b[2K",
        b"12345",
    ];
    for _ in 0..40 {
        let mut text = Vec::new();
        for _ in 0..(seeded.next() % 300) {
            text.extend_from_slice(parts[(seeded.next() % 8) as usize]);
        }
        text.push(b'\n');
        let (_dir, path) = file(&text);
        let whole = follow(&path, None).unwrap();
        std::fs::write(&path, b"").unwrap();
        let (mut lines, mut from) = (Vec::new(), None);
        let mut rest = text.as_slice();
        // The same file, written a few bytes at a time and read after each.
        let first = follow(&path, None).unwrap();
        from = first.next.or(from);
        while !rest.is_empty() {
            let step = ((seeded.next() % 40) as usize + 1).min(rest.len());
            add(&path, &rest[..step]);
            rest = &rest[step..];
            let read = follow(&path, from.as_ref()).unwrap();
            assert!(!read.again);
            lines.extend(read.lines);
            from = read.next;
        }
        assert_eq!(lines, whole.lines);
    }
}

#[test]
fn the_line_claude_code_adds_is_taken_away_and_its_code_given() {
    let line = |text: &str| Line {
        text: text.to_owned(),
        cut: false,
    };
    let mut lines = vec![line("built"), line("[exited with code 2]")];
    assert_eq!(exited(&mut lines, false), Some(2));
    assert_eq!(lines, [line("built")]);

    // Not the last thing read, or not that line: it is the command's.
    let mut lines = vec![line("[exited with code 2]"), line("more")];
    assert_eq!(exited(&mut lines, false), None);
    let mut lines = vec![line("[exited with code 2]")];
    assert_eq!(exited(&mut lines, true), None);
    let mut lines = vec![line("[exited with code two]")];
    assert_eq!(exited(&mut lines, false), None);
    assert_eq!(lines.len(), 1);
}
