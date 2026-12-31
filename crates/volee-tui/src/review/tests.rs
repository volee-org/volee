//! The review window as a person uses it: what opens it, what it asks of the
//! daemon, its keys and the mouse, and how it looks at the two sizes of the
//! design. The change is the invented one of [`super::sample`].

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use volee_proto::change::{Group, LineKind, MarkParams, Marked};

use super::diff::{self, Row};
use super::tree::{self, Folds, Stop};
use super::{Focus, TWO_COLUMNS, WIDE, sample};
use crate::act::{Call, Open, Reply};
use crate::app::{App, Effect, Overlay};
use crate::screen_tests::{app, screen};

const LARGE: (u16, u16) = (200, 60);
const SMALL: (u16, u16) = (100, 30);
/// The agent of the fixture whose work is finished.
const DONE: &str = "docs-api";

/// Answers what the window asks, as the daemon would, until it asks nothing.
fn serve(app: &mut App, mut effect: Option<Effect>) -> Option<Effect> {
    while let Some(Effect::Call(call)) = effect {
        effect = match call {
            Call::ChangeTree(asked) => {
                let tree = Box::new(sample::tree());
                app.reply(Reply::ChangeTree(asked.session_id, Ok(tree)))
            }
            Call::ChangeFile(asked) => {
                let read = sample::diff(&asked.path, asked.offset)
                    .map(Box::new)
                    .ok_or_else(|| "no such file".to_owned());
                app.reply(Reply::ChangeFile(asked, read))
            }
            // The daemon keeps the mark.
            Call::ChangeMark(asked) => {
                let marked = Marked {
                    ok: true,
                    read: 0,
                    note: None,
                };
                app.reply(Reply::ChangeMark(asked, Ok(marked)))
            }
            // The closing words of the agent: the fixture has none.
            Call::Work(_) => None,
            other => panic!("the window asked {other:?}"),
        };
    }
    effect
}

fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.now += 2 * crate::act::GUARD_MS;
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

/// A key, and the answers of the daemon to what it asked.
fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    let effect = press(app, code);
    serve(app, effect)
}

fn keys(app: &mut App, typed: &str) {
    for character in typed.chars() {
        key(app, KeyCode::Char(character));
    }
}

/// The window just opened on finished work: nothing is read yet.
fn waiting(size: (u16, u16)) -> (App, Option<Effect>) {
    let mut app = app();
    app.selected = Some(DONE.to_owned());
    let asked = press(&mut app, KeyCode::Char('d'));
    screen(&mut app, size.0, size.1);
    (app, asked)
}

/// The window with its tree and its first file read.
fn opened(size: (u16, u16)) -> App {
    let (mut app, asked) = waiting(size);
    serve(&mut app, asked);
    screen(&mut app, size.0, size.1);
    app
}

/// The window on the file of the sample whose diff is written whole.
fn on_the_gateway(size: (u16, u16)) -> App {
    let mut app = opened(size);
    while app.review.shown().map(|file| file.path.as_str()) != Some(sample::GATEWAY) {
        assert_eq!(key(&mut app, KeyCode::Tab), None);
        assert_eq!(app.note, None, "tab stopped before the gateway");
    }
    screen(&mut app, size.0, size.1);
    app
}

fn shown(app: &App) -> String {
    app.review
        .shown()
        .map(|file| file.path.clone())
        .unwrap_or_default()
}

fn mouse(app: &mut App, kind: MouseEventKind, column: u16, row: u16) -> Option<Effect> {
    let effect = app.mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
    serve(app, effect)
}

#[test]
fn d_on_finished_work_opens_at_once_and_says_what_it_waits_for() {
    for size in [LARGE, SMALL] {
        let (mut app, asked) = waiting(size);
        assert_eq!(app.overlay, Some(Overlay::Review));
        let Some(Effect::Call(Call::ChangeTree(tree))) = &asked else {
            panic!("{asked:?}");
        };
        assert_eq!(tree.session_id, DONE);
        let text = screen(&mut app, size.0, size.1);
        assert!(
            text.contains("waiting for the daemon to read the change of"),
            "{text}"
        );
        insta::assert_snapshot!(format!("review_waiting_{}x{}", size.0, size.1), text);
    }
}

#[test]
fn the_window_at_the_two_sizes() {
    let mut large = on_the_gateway(LARGE);
    keys(&mut large, "]jjjjjj");
    let text = screen(&mut large, LARGE.0, LARGE.1);
    assert!(text.contains("file 10 of 12 · change 2 of 5"), "{text}");
    assert!(text.contains("TESTS · 2") && text.contains("FOLDED · 2 · lock, generated"));
    insta::assert_snapshot!("review_200x60", text);

    keys(&mut large, "u");
    let text = screen(&mut large, LARGE.0, LARGE.1);
    assert!(
        text.contains("before, at main │ after, at 4f1c2ab"),
        "{text}"
    );
    insta::assert_snapshot!("review_side_by_side_200x60", text);

    keys(&mut large, "uT");
    let text = screen(&mut large, LARGE.0, LARGE.1);
    assert!(text.contains("plain tree · T reading order"), "{text}");
    assert!(!text.contains("TESTS · 2"), "{text}");
    insta::assert_snapshot!("review_plain_tree_200x60", text);

    let mut small = on_the_gateway(SMALL);
    keys(&mut small, "]jjjjjj");
    let text = screen(&mut small, SMALL.0, SMALL.1);
    assert!(text.contains("file 10/12 · chg 2/5"), "{text}");
    insta::assert_snapshot!("review_100x30", text);

    keys(&mut small, "t");
    let text = screen(&mut small, SMALL.0, SMALL.1);
    assert!(
        text.contains("CODE · 7") && text.contains("t diff"),
        "{text}"
    );
    insta::assert_snapshot!("review_tree_100x30", text);
}

#[test]
fn tab_walks_the_files_that_are_read_and_stops_at_the_last() {
    let mut app = opened(LARGE);
    let first = shown(&app);
    assert_eq!(first, "packages/api/tests/orders/order_page.test.ts");
    let mut seen = vec![first];
    for _ in 0..11 {
        key(&mut app, KeyCode::Tab);
        seen.push(shown(&app));
    }
    seen.dedup();
    assert_eq!(seen.len(), 12, "{seen:?}");
    // The folded ones are not on the way.
    assert!(!seen.iter().any(|path| path == "bun.lock"), "{seen:?}");
    key(&mut app, KeyCode::Tab);
    assert_eq!(app.note.as_deref(), Some("This is the last file."));
    key(&mut app, KeyCode::BackTab);
    assert_eq!(shown(&app), seen[10]);
}

#[test]
fn the_brackets_go_change_by_change_and_on_into_the_next_file() {
    let mut app = on_the_gateway(LARGE);
    let rows = app.review.rows().unwrap().clone();
    assert_eq!(rows.changes.len(), 5);
    assert_eq!(
        app.review.line, rows.changes[0],
        "opened on its first change"
    );
    for change in 1..5 {
        key(&mut app, KeyCode::Char(']'));
        assert_eq!(app.review.line, rows.changes[change]);
    }
    key(&mut app, KeyCode::Char('['));
    assert_eq!(app.review.line, rows.changes[3]);
    keys(&mut app, "]]");
    assert_eq!(shown(&app), "packages/payments/src/stripe_client.ts");
    let next = app.review.rows().unwrap();
    assert_eq!(app.review.line, next.changes[0]);
    // And back, on the last change of the file before.
    key(&mut app, KeyCode::Char('['));
    assert_eq!(shown(&app), sample::GATEWAY);
    assert_eq!(app.review.line, rows.changes[4]);
}

#[test]
fn side_by_side_needs_a_named_width_and_says_so() {
    let mut app = on_the_gateway(SMALL);
    let bottom = super::keys(&app);
    assert!(!bottom.contains("u "), "{bottom}");
    key(&mut app, KeyCode::Char('u'));
    let said = app.note.clone().unwrap_or_default();
    assert_eq!(
        said,
        "too narrow for two columns: they need 160 columns, this screen has 100"
    );
    assert!(screen(&mut app, SMALL.0, SMALL.1).contains("too narrow for two columns"));
    assert!(!app.review.two);

    let mut app = on_the_gateway(LARGE);
    assert!(super::keys(&app).contains("u side by side"));
    let line = app.review.rows().unwrap().rows[app.review.line].at();
    key(&mut app, KeyCode::Char('u'));
    assert!(app.review.two && app.note.is_none());
    assert!(super::keys(&app).contains("u one column"));
    // The cursor stays on the line it was on.
    let line = line.unwrap();
    assert_eq!(app.review.rows().unwrap().find(line), Some(app.review.line));
    // A screen made narrower goes back to one column by itself.
    screen(&mut app, TWO_COLUMNS - 1, 50);
    assert!(!app.review.two);
    assert_eq!(app.review.rows().unwrap().find(line), Some(app.review.line));
}

#[test]
fn the_words_that_changed_stand_out_on_the_line() {
    let mut app = on_the_gateway(LARGE);
    let mut buffer = Buffer::empty(Rect::new(0, 0, LARGE.0, LARGE.1));
    crate::draw::draw(&mut app, &mut buffer);
    let row = (0..LARGE.1)
        .find(|y| {
            let line: String = (0..LARGE.0).map(|x| buffer[(x, *y)].symbol()).collect();
            line.contains("−     return this.client.capture")
        })
        .expect("the removed line is on screen");
    let line: String = (0..LARGE.0).map(|x| buffer[(x, row)].symbol()).collect();
    let column = |word: &str| {
        let bytes = line.find(word).unwrap();
        u16::try_from(line[..bytes].chars().count()).unwrap()
    };
    let changed = &buffer[(column("return this"), row)];
    let unchanged = &buffer[(column(".capture"), row)];
    assert!(changed.modifier.contains(Modifier::BOLD));
    assert!(!unchanged.modifier.contains(Modifier::BOLD));
    assert_ne!(changed.bg, unchanged.bg, "the word has a ground of its own");
    // Without colors the word is still told: bold on a ground is reversed.
    app.look.colorless = true;
    let mut plain = Buffer::empty(Rect::new(0, 0, LARGE.0, LARGE.1));
    crate::draw::draw(&mut app, &mut plain);
    assert!(
        plain[(column("return this"), row)]
            .modifier
            .contains(Modifier::REVERSED)
    );
}

#[test]
fn the_tree_is_read_by_keyboard() {
    let mut app = on_the_gateway(LARGE);
    key(&mut app, KeyCode::Char('t'));
    assert_eq!(app.review.focus, Focus::Tree);
    assert!(super::keys(&app).starts_with("j k file"));
    key(&mut app, KeyCode::Char('j'));
    assert_eq!(shown(&app), "packages/payments/src/stripe_client.ts");
    // A folded file is shown folded, and `↵` reads it all the same.
    keys(&mut app, "jj");
    assert_eq!(shown(&app), "bun.lock");
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("Folded: lock file."), "{text}");
    assert!(!app.review.read.contains_key("bun.lock"));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.review.focus, Focus::Diff);
    assert!(app.review.read.contains_key("bun.lock"));
    // A folder folds on `←` and opens again on `→`.
    keys(&mut app, "tkkk");
    assert_eq!(shown(&app), sample::GATEWAY);
    key(&mut app, KeyCode::Left);
    assert!(matches!(app.review.at, Some(Stop::Folder(_))));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("▸ packages/payments/src/ · 2 files"),
        "{text}"
    );
    key(&mut app, KeyCode::Right);
    assert!(matches!(app.review.at, Some(Stop::File(_))));
}

#[test]
fn the_wheel_and_a_click_do_what_the_keys_do() {
    // A screen lower than the diff is long.
    let mut app = on_the_gateway((200, 24));
    let text = app.review.view.text;
    let top = app.review.top;
    mouse(&mut app, MouseEventKind::ScrollDown, text.x + 4, text.y + 4);
    assert_eq!(app.review.top, top + 3);
    assert!(app.review.line >= app.review.top, "the cursor came along");
    mouse(&mut app, MouseEventKind::ScrollUp, text.x + 4, text.y + 4);
    assert_eq!(app.review.top, top);
    // A click on a line puts the cursor there.
    mouse(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        text.x + 20,
        text.y + 2,
    );
    assert_eq!(app.review.line, app.review.top + 2);
    // A click on a file of the tree shows it.
    let rows = app.review.view.tree_rows.clone();
    let (row, stop) = rows
        .into_iter()
        .find(|(_, stop)| matches!(stop, Stop::File(at) if Some(*at) != app.review.file))
        .unwrap();
    let Stop::File(clicked) = stop else {
        unreachable!()
    };
    mouse(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        row.x + 8,
        row.y,
    );
    assert_eq!(app.review.at, Some(stop));
    assert_eq!(app.review.file, Some(clicked));
    assert!(
        app.review.read.contains_key(&shown(&app)),
        "its diff is read"
    );
    // The wheel over the tree moves the tree, and no file changes.
    let (tree, top) = (app.review.view.tree, app.review.tree_top);
    mouse(&mut app, MouseEventKind::ScrollDown, tree.x + 2, tree.y + 5);
    let down = app.review.tree_top;
    mouse(&mut app, MouseEventKind::ScrollUp, tree.x + 2, tree.y + 5);
    assert_eq!(app.review.file, Some(clicked));
    assert!(down != top || app.review.tree_top != down, "the tree moved");
    // A click on the words that close it closes it.
    let close = app.review.view.close;
    mouse(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        close.x + 2,
        close.y,
    );
    assert_eq!(app.overlay, None);
}

#[test]
fn the_diff_tool_of_the_person_is_on_shift_d_when_there_is_one() {
    let mut app = on_the_gateway(LARGE);
    assert!(!app.review.tool, "a test looks at no machine");
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(!text.contains("D your diff tool"), "{text}");
    assert_eq!(key(&mut app, KeyCode::Char('D')), None);
    let said = app.note.clone().unwrap_or_default();
    assert!(
        said.contains("No diff tool of yours is installed"),
        "{said}"
    );

    app.review.tool = true;
    assert!(super::keys(&app).contains("D your diff tool"));
    let opened = key(&mut app, KeyCode::Char('D'));
    let Some(Effect::Open(Open::Diff { base, branch, .. })) = opened else {
        panic!("{opened:?}");
    };
    assert_eq!(base, "main");
    assert!(branch.is_some());
    // The tool opens over the window, which is there again when it closes.
    assert_eq!(app.overlay, Some(Overlay::Review));
    app.overlay = None;
    app.catch_up();
    assert_eq!(app.overlay, Some(Overlay::Review));
    assert_eq!(shown(&app), sample::GATEWAY);
}

#[test]
fn every_key_the_bottom_line_writes_acts() {
    for size in [LARGE, SMALL] {
        for in_tree in [false, true] {
            let fresh = || {
                let mut app = on_the_gateway(size);
                app.review.tool = true;
                if in_tree {
                    key(&mut app, KeyCode::Char('t'));
                }
                screen(&mut app, size.0, size.1);
                app
            };
            let written = super::keys(&fresh());
            for one in written.split("   ") {
                let name = one.split(' ').next().unwrap_or_default();
                let code = match name {
                    "tab" => KeyCode::Tab,
                    "space" => KeyCode::Char(' '),
                    "esc" => KeyCode::Esc,
                    "↵" => KeyCode::Enter,
                    "←" => KeyCode::Left,
                    name => KeyCode::Char(name.chars().next().unwrap()),
                };
                let mut app = fresh();
                let before = format!("{:?}{:?}", app.review, app.overlay);
                let effect = key(&mut app, code);
                let after = format!("{:?}{:?}", app.review, app.overlay);
                assert!(
                    before != after || effect.is_some(),
                    "{size:?}, tree {in_tree}: `{one}` does nothing"
                );
                assert_eq!(
                    app.note, None,
                    "{size:?}, tree {in_tree}: `{one}` is refused"
                );
            }
        }
    }
}

#[test]
fn what_the_daemon_cannot_read_is_said_and_asked_again_on_enter() {
    let (mut app, _) = waiting(LARGE);
    let older = "the daemon does not know change.tree: restart it".to_owned();
    app.reply(Reply::ChangeTree(DONE.to_owned(), Err(older)));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("The change was not read: the daemon does not know"));
    assert!(text.contains("↵ asks again"), "{text}");
    let again = press(&mut app, KeyCode::Enter);
    assert!(
        matches!(again, Some(Effect::Call(Call::ChangeTree(_)))),
        "{again:?}"
    );

    // One file that is not read leaves the others readable.
    let mut app = opened(LARGE);
    let asked = press(&mut app, KeyCode::Tab);
    let Some(Effect::Call(Call::ChangeFile(asked))) = asked else {
        panic!("{asked:?}");
    };
    app.reply(Reply::ChangeFile(asked, Err("git said no".to_owned())));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("This file was not read: git said no"),
        "{text}"
    );
    let again = press(&mut app, KeyCode::Enter);
    assert!(
        matches!(again, Some(Effect::Call(Call::ChangeFile(_)))),
        "{again:?}"
    );
}

#[test]
fn a_long_diff_is_cut_and_its_rest_is_loaded_on_enter() {
    let mut app = opened(LARGE);
    while shown(&app) != sample::LONG {
        key(&mut app, KeyCode::Tab);
    }
    key(&mut app, KeyCode::Char('G'));
    let rows = app.review.rows().unwrap();
    assert_eq!(rows.rows.last(), Some(&Row::Rest(20)));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("… 20 more lines of this file: ↵ loads them"),
        "{text}"
    );
    let asked = press(&mut app, KeyCode::Enter);
    let Some(Effect::Call(Call::ChangeFile(params))) = &asked else {
        panic!("{asked:?}");
    };
    assert_eq!((params.path.as_str(), params.offset), (sample::LONG, 30));
    serve(&mut app, asked);
    let rows = app.review.rows().unwrap();
    // One hunk: its heading, then every line, and nothing left to load.
    assert_eq!(rows.rows.len(), 51);
    assert!(!rows.rows.iter().any(|row| matches!(row, Row::Rest(_))));
}

#[test]
fn one_request_at_a_time_and_an_answer_for_another_window_is_dropped() {
    let (mut app, asked) = waiting(LARGE);
    let Some(Effect::Call(Call::ChangeTree(tree))) = asked else {
        panic!("{asked:?}");
    };
    // The answer about the tree asks for the first file, and nothing more.
    let first = app.reply(Reply::ChangeTree(
        tree.session_id,
        Ok(Box::new(sample::tree())),
    ));
    let Some(Effect::Call(Call::ChangeFile(first))) = first else {
        panic!("{first:?}");
    };
    assert_eq!(
        press(&mut app, KeyCode::Tab),
        None,
        "the first is not answered"
    );
    let read = sample::diff(&first.path, 0).map(Box::new).unwrap();
    let second = app.reply(Reply::ChangeFile(first.clone(), Ok(read.clone())));
    assert!(matches!(second, Some(Effect::Call(Call::ChangeFile(_)))));
    // Closed: what arrives late changes nothing.
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.overlay, None);
    assert_eq!(app.reply(Reply::ChangeFile(first, Ok(read))), None);
    assert!(app.review.read.is_empty() && app.review.tree.is_none());
}

#[test]
fn the_demo_reads_the_invented_change() {
    let mut demo = crate::demo::app("volee", crate::fixture::NOW);
    demo.act.settings.animations = false;
    screen(&mut demo, LARGE.0, LARGE.1);
    let finished = demo.snapshot.agents.iter().find(|agent| agent.finished);
    let session = finished
        .expect("the demo has finished work")
        .session_id
        .clone();
    let asked = demo.open_review(&session);
    assert_eq!(demo.played(asked), None);
    let text = screen(&mut demo, LARGE.0, LARGE.1);
    assert!(text.contains("TESTS · 2"), "{text}");
    assert!(text.contains("order_page.test.ts"), "{text}");
}

#[test]
fn two_columns_put_each_line_in_front_of_the_one_it_replaces() {
    let diff = sample::diff(sample::GATEWAY, 0).unwrap();
    let two = diff::side_by_side(&diff);
    let one = diff::unified(&diff);
    assert_eq!(one.changes.len(), two.changes.len());
    let line = |at: diff::At| &diff.hunks[at.hunk].lines[at.line];
    let pairs: Vec<(Option<u32>, Option<u32>)> = two
        .rows
        .iter()
        .filter_map(|row| match row {
            Row::Pair { old, new, change } if change.is_some() => Some((
                old.and_then(|at| line(at).old),
                new.and_then(|at| line(at).new),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        pairs[..3],
        [(Some(40), Some(40)), (None, Some(41)), (None, Some(42))]
    );
    // A removed line that faces nothing has an empty side.
    assert!(pairs.contains(&(Some(79), None)));
    assert!(pairs.contains(&(Some(76), Some(88))) && pairs.contains(&(None, Some(89))));
    // Every line of the diff is on one row, and only one.
    for (hunk, of) in diff.hunks.iter().enumerate() {
        for line in 0..of.lines.len() {
            let at = diff::At { hunk, line };
            assert!(two.find(at).is_some() && one.find(at).is_some());
        }
    }
    // Lines nobody compared face each other by their place.
    let mut bare = diff.clone();
    for line in &mut bare.hunks[0].lines {
        line.facing = None;
    }
    let first = diff::side_by_side(&bare).rows[3].clone();
    assert!(
        matches!(
            first,
            Row::Pair {
                old: Some(_),
                new: Some(_),
                ..
            }
        ),
        "{first:?}"
    );
}

#[test]
fn a_tab_goes_to_the_next_stop_and_nothing_reaches_the_terminal() {
    let mut line = sample::diff(sample::GATEWAY, 0).unwrap().hunks[0].lines[2].clone();
    line.text = "\tif a {\u{1b}[31m\t}".to_owned();
    line.kind = LineKind::Added;
    line.changed = vec![volee_proto::change::Span { start: 1, end: 3 }];
    let pieces = diff::pieces(&line);
    let text: String = pieces.iter().map(|(piece, _)| piece.as_str()).collect();
    assert_eq!(text, "    if a { [31m }");
    assert_eq!(pieces[1], ("if".to_owned(), true));
    line.no_newline = true;
    assert_eq!(diff::after(&line).as_deref(), Some("no end of line"));
}

#[test]
fn the_tree_in_reading_order_and_by_path() {
    let sample = sample::tree();
    let rows = tree::rows(&sample, false, &Folds::default());
    let titles: Vec<String> = rows
        .iter()
        .filter_map(|row| match row {
            tree::Row::Title { title, count } => Some(format!("{title} · {count}")),
            _ => None,
        })
        .collect();
    assert_eq!(
        titles,
        [
            "TESTS · 2",
            "INTERFACES AND DATA · 2",
            "CODE · 7",
            "CONFIGURATION · 1",
            "FOLDED · 2 · lock, generated"
        ]
    );
    let read = tree::reading(&sample, false);
    assert_eq!(read.len(), 12);
    assert!(read.iter().all(|at| !sample.files[*at].group.folded()));
    // By path: one folder is written once, and nothing is left out.
    let plain = tree::rows(&sample, true, &Folds::default());
    let files = plain
        .iter()
        .filter(|row| matches!(row, tree::Row::File { .. }));
    assert_eq!(files.count(), 14);
    let by_path = tree::reading(&sample, true);
    assert_eq!(sample.files[by_path[0]].path, "packages/api/openapi.yaml");
    // Many files: every folder starts folded, and counts what is under it.
    let mut folded = Folds::default();
    folded.all = true;
    let rows = tree::rows(&sample, false, &folded);
    assert!(rows.iter().all(|row| match row {
        tree::Row::File { at, .. } =>
            sample.files[*at].group.folded()
                || sample.files[*at].group == Group::Interfaces
                    && sample.files[*at].folder().is_empty(),
        _ => true,
    }));
    let payments = rows.iter().find_map(|row| match row {
        tree::Row::Folder {
            path,
            files,
            added,
            removed,
            ..
        } if path == "packages/payments/src" => Some((*files, *added, *removed)),
        _ => None,
    });
    assert_eq!(payments, Some((2, 19, 7)));
    assert_eq!(
        tree::name(&sample.files[10], false),
        "client.ts → stripe_client.ts"
    );
    assert_eq!(WIDE, 120);
}

/// The mark `space` asked the daemon to keep.
fn asked_mark(effect: Option<Effect>) -> MarkParams {
    match effect {
        Some(Effect::Call(Call::ChangeMark(asked))) => *asked,
        other => panic!("space asked {other:?}"),
    }
}

#[test]
fn space_marks_the_file_read_at_once_and_the_daemon_keeps_it() {
    let mut app = on_the_gateway(LARGE);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("12 files to read"), "{text}");
    assert!(text.contains("○ M gateway.ts"), "{text}");
    assert!(super::keys(&app).contains("space read"));

    let asked = asked_mark(press(&mut app, KeyCode::Char(' ')));
    let file = app.review.shown().unwrap().clone();
    assert_eq!(asked.session_id, DONE);
    assert_eq!(asked.path, sample::GATEWAY);
    assert_eq!(asked.contents, file.contents());
    assert!(asked.read);
    // Shown before the daemon answers.
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("1 of 12 files read ▰▱▱▱▱▱▱▱▱▱▱▱"), "{text}");
    assert!(text.contains("✓ M gateway.ts"), "{text}");
    assert!(super::keys(&app).contains("space not read"));
    let kept = Marked {
        ok: true,
        read: 1,
        note: None,
    };
    assert_eq!(
        app.reply(Reply::ChangeMark(Box::new(asked), Ok(kept))),
        None
    );
    assert_eq!(app.note, None);

    // Again takes the mark away.
    let asked = asked_mark(press(&mut app, KeyCode::Char(' ')));
    assert!(!asked.read);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("12 files to read"), "{text}");
    assert!(text.contains("○ M gateway.ts"), "{text}");
}

#[test]
fn the_count_of_files_read_at_the_two_sizes() {
    for (size, words) in [
        (LARGE, "3 of 12 files read ▰▰▰▱▱▱▱▱▱▱▱▱"),
        (SMALL, "3 of 12 read ▰▱▱▱▱▱"),
    ] {
        let mut app = opened(size);
        for _ in 0..3 {
            key(&mut app, KeyCode::Char(' '));
            key(&mut app, KeyCode::Tab);
        }
        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains(words), "{text}");
        insta::assert_snapshot!(format!("review_read_{}x{}", size.0, size.1), text);
    }
    // Every file read: the bar is full, and only then.
    let mut app = opened(LARGE);
    for _ in 0..12 {
        key(&mut app, KeyCode::Char(' '));
        key(&mut app, KeyCode::Tab);
    }
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("12 of 12 files read ▰▰▰▰▰▰▰▰▰▰▰▰"), "{text}");
}

#[test]
fn a_window_opened_again_shows_what_the_daemon_kept() {
    let (mut app, asked) = waiting(LARGE);
    let Some(Effect::Call(Call::ChangeTree(asked))) = asked else {
        panic!("the tree is asked first")
    };
    let mut tree = Box::new(sample::tree());
    sample::mark(&mut tree, |path| {
        path == sample::GATEWAY || path == sample::LONG
    });
    let next = app.reply(Reply::ChangeTree(asked.session_id, Ok(tree)));
    serve(&mut app, next);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("2 of 12 files read"), "{text}");
    assert!(text.contains("✓ M gateway.ts"), "{text}");
    assert!(text.contains("✓ M openapi.yaml"), "{text}");
}

#[test]
fn a_mark_the_daemon_did_not_keep_is_undone_and_said() {
    let refusals: [(Result<Marked, String>, &str); 3] = [
        (
            Err("the daemon does not know change.mark: restart it".to_owned()),
            "Not marked read: the daemon does not know change.mark: restart it",
        ),
        (
            Ok(Marked {
                ok: false,
                read: 0,
                note: Some("refused: only the person marks a file read".to_owned()),
            }),
            "Not marked read: refused: only the person marks a file read",
        ),
        (Ok(Marked::default()), "Not marked read: the daemon refused"),
    ];
    for (answer, said) in refusals {
        let mut app = on_the_gateway(LARGE);
        let asked = asked_mark(press(&mut app, KeyCode::Char(' ')));
        assert!(app.review.shown().unwrap().read);
        assert_eq!(app.reply(Reply::ChangeMark(Box::new(asked), answer)), None);
        assert!(!app.review.shown().unwrap().read, "{said}");
        assert_eq!(app.note.as_deref(), Some(said));
        let text = screen(&mut app, LARGE.0, LARGE.1);
        assert!(text.contains("12 files to read"), "{text}");
    }
    // What the daemon says of a mark it kept is said too.
    let mut app = on_the_gateway(LARGE);
    let asked = asked_mark(press(&mut app, KeyCode::Char(' ')));
    let moved = Marked {
        ok: true,
        read: 1,
        note: Some("what you marked read before could not be read".to_owned()),
    };
    // The tree said the marks were not read: once one is kept, that is over.
    let unread = format!(
        "{}/state/reviews/a.json",
        volee_proto::change::MARKS_NOT_READ
    );
    app.review.tree.as_mut().unwrap().notes = vec![unread, "another note".to_owned()];
    app.reply(Reply::ChangeMark(Box::new(asked), Ok(moved)));
    assert!(app.review.shown().unwrap().read);
    assert!(app.note.as_deref().unwrap().contains("could not be read"));
    assert_eq!(
        app.review.tree.as_ref().unwrap().notes,
        vec!["another note"]
    );
}

#[test]
fn one_mark_of_a_file_at_a_time_and_none_for_a_closed_window() {
    let mut app = on_the_gateway(LARGE);
    let asked = asked_mark(press(&mut app, KeyCode::Char(' ')));
    // The daemon did not answer yet: the same file is not asked twice.
    assert_eq!(press(&mut app, KeyCode::Char(' ')), None);
    assert!(app.note.as_deref().unwrap().contains("being written"));
    assert!(app.review.shown().unwrap().read);
    // Another file is.
    key(&mut app, KeyCode::Tab);
    let other = asked_mark(press(&mut app, KeyCode::Char(' ')));
    assert_ne!(other.path, asked.path);

    // The window is closed: a late answer changes nothing, whatever it says.
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.overlay, None);
    let late = Err("too late".to_owned());
    assert_eq!(app.reply(Reply::ChangeMark(Box::new(asked), late)), None);
    assert_eq!(app.note, None);
}

#[test]
fn a_file_edited_and_not_committed_is_not_marked() {
    let mut app = on_the_gateway(LARGE);
    let place = app.review.file.unwrap();
    app.review.tree.as_mut().unwrap().files[place].edited = true;
    assert_eq!(press(&mut app, KeyCode::Char(' ')), None);
    let said = app.note.clone().unwrap();
    assert!(
        said.contains("gateway.ts is edited and not committed: a mark would not hold"),
        "{said}"
    );
    assert!(!app.review.shown().unwrap().read);
}

#[test]
fn space_in_the_tree_marks_the_file_under_the_cursor() {
    for size in [LARGE, SMALL] {
        let mut app = on_the_gateway(size);
        key(&mut app, KeyCode::Char('t'));
        let asked = asked_mark(press(&mut app, KeyCode::Char(' ')));
        assert_eq!(asked.path, sample::GATEWAY, "{size:?}");
        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains("✓ M gateway.ts"), "{text}");
        // On a folded folder there is nothing to mark, and the window says so.
        key(&mut app, KeyCode::Left);
        assert!(matches!(app.review.at, Some(Stop::Folder(_))), "{size:?}");
        assert_eq!(press(&mut app, KeyCode::Char(' ')), None);
        assert_eq!(
            app.note.as_deref(),
            Some("Choose a file: a folder is not marked read.")
        );
    }
}
