//! The review window as a person uses it: what opens it, what it asks of the
//! daemon, its keys and the mouse, and how it looks at the two sizes of the
//! design. The change is the invented one of [`super::sample`].

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use volee_proto::change::{
    Anchor, Approved, Approving, Group, LineKind, MarkParams, Marked, Remark, RemarkState, Remarks,
    Sending, Side,
};

use super::diff::{self, Row};
use super::tree::{self, Folds, Stop};
use super::{Answer, Asked, Focus, TWO_COLUMNS, WIDE, sample};
use crate::act::{Call, Open, Reply};
use crate::app::{App, Effect, Overlay};
use crate::screen_tests::{app, screen};

const LARGE: (u16, u16) = (200, 60);
const SMALL: (u16, u16) = (100, 30);
/// The agent of the fixture whose work is finished.
const DONE: &str = "docs-api";

thread_local! {
    /// What the daemon of a test keeps of the remarks.
    static KEPT: std::cell::RefCell<Vec<Remark>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The remarks the daemon of this test keeps.
fn kept() -> Vec<Remark> {
    KEPT.with_borrow(Clone::clone)
}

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
            // The daemon keeps the remarks, and sends nothing in a test.
            Call::Remarks(asked) => {
                let answer = KEPT.with_borrow_mut(|kept| sample::answer(kept, &asked));
                app.reply(Reply::Remarks(asked, Box::new(answer)))
            }
            Call::Summary(session) => {
                let summary = Box::new(sample::summary(&session, app.now));
                app.reply(Reply::Summary(session, Ok(summary)))
            }
            // What the daemon holds of the explanation: nothing, until it is
            // asked; then what a session would have written.
            Call::Explain(session) => {
                let view = Box::new(sample::not_explained());
                app.reply(Reply::Explained(session, Ok(view)))
            }
            Call::ExplainAsk(asked) => {
                let view = Box::new(sample::explained());
                app.reply(Reply::Explained(asked.session_id.clone(), Ok(view)))
            }
            Call::Parts(asked) => {
                let parts = Box::new(sample::parts());
                app.reply(Reply::Parts(asked.session_id.clone(), Ok(parts)))
            }
            // The daemon keeps the approval of the commit that was read.
            Call::Approve(asked) => {
                let approved = Approved {
                    approval: volee_proto::change::Approval {
                        commit: asked.tip.clone(),
                        at: volee_core::time::Timestamp::from_millis(app.now),
                        ..Default::default()
                    },
                    since: Some(0),
                    ..Approved::default()
                };
                let answer = Approving {
                    ok: true,
                    approved: Some(approved),
                    note: None,
                };
                app.reply(Reply::Approved(asked.session_id.clone(), Ok(answer)))
            }
            Call::ApproveBack(session) => {
                let answer = Approving {
                    ok: true,
                    approved: None,
                    note: None,
                };
                app.reply(Reply::Approved(session, Ok(answer)))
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
    assert!(text.contains("file 11 of 14 · change 2 of 5"), "{text}");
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
    assert!(text.contains("file 11/14 · chg 2/5"), "{text}");
    insta::assert_snapshot!("review_100x30", text);

    keys(&mut small, "t");
    let text = screen(&mut small, SMALL.0, SMALL.1);
    assert!(
        text.contains("CODE · 8") && text.contains("t diff"),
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
    for _ in 0..13 {
        key(&mut app, KeyCode::Tab);
        seen.push(shown(&app));
    }
    seen.dedup();
    assert_eq!(seen.len(), 14, "{seen:?}");
    // The folded ones are not on the way.
    assert!(!seen.iter().any(|path| path == "bun.lock"), "{seen:?}");
    key(&mut app, KeyCode::Tab);
    assert_eq!(app.note.as_deref(), Some("This is the last file."));
    key(&mut app, KeyCode::BackTab);
    assert_eq!(shown(&app), seen[12]);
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
    keys(&mut app, "jjj");
    assert_eq!(shown(&app), "bun.lock");
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("Folded: lock file."), "{text}");
    assert!(!app.review.read.contains_key("bun.lock"));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.review.focus, Focus::Diff);
    assert!(app.review.read.contains_key("bun.lock"));
    // A folder folds on `←` and opens again on `→`.
    keys(&mut app, "tkkkk");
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
    let pieces = diff::pieces_by(&line, |byte| diff::changed_at(&line, byte));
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
            "INTERFACES AND DATA · 3",
            "CODE · 8",
            "CONFIGURATION · 1",
            "FOLDED · 2 · lock, generated"
        ]
    );
    let read = tree::reading(&sample, false);
    assert_eq!(read.len(), 14);
    assert!(read.iter().all(|at| !sample.files[*at].group.folded()));
    // By path: one folder is written once, and nothing is left out.
    let plain = tree::rows(&sample, true, &Folds::default());
    let files = plain
        .iter()
        .filter(|row| matches!(row, tree::Row::File { .. }));
    assert_eq!(files.count(), 16);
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
        tree::name(&sample.files[11], false),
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

/// A key pressed to leave the keys of the window only closes them: it asks
/// the daemon nothing and changes nothing in what is read.
#[test]
fn a_key_over_the_keys_of_the_window_only_closes_them() {
    for code in [
        KeyCode::Char(' '),
        KeyCode::Char('c'),
        KeyCode::Char('C'),
        KeyCode::Char('s'),
        KeyCode::Char('u'),
        KeyCode::Char('T'),
        KeyCode::Char('t'),
        KeyCode::Char('D'),
        KeyCode::Char(']'),
        KeyCode::Char('j'),
        KeyCode::Tab,
        KeyCode::Enter,
        KeyCode::Esc,
        KeyCode::Char('q'),
        KeyCode::Char('?'),
    ] {
        let mut app = on_the_gateway(LARGE);
        let before = screen(&mut app, LARGE.0, LARGE.1);
        assert_eq!(press(&mut app, KeyCode::Char('?')), None);
        let help = screen(&mut app, LARGE.0, LARGE.1);
        assert!(help.contains("keys of the review"), "{help}");
        assert!(help.contains("← →  h l"), "{help}");
        assert!(help.contains("g G  home end"), "{help}");

        assert_eq!(press(&mut app, code), None, "{code:?} asked something");
        // The window is there as it was: not closed, nothing marked or moved.
        let after = screen(&mut app, LARGE.0, LARGE.1);
        assert!(after.contains("Review"), "{code:?} closed the window");
        assert_eq!(after, before, "{code:?} did more than close the keys");
    }
}

#[test]
fn space_marks_the_file_read_at_once_and_the_daemon_keeps_it() {
    let mut app = on_the_gateway(LARGE);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("14 files to read"), "{text}");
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
    assert!(text.contains("1 of 14 files read ▰▱▱▱▱▱▱▱▱▱▱▱"), "{text}");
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
    assert!(text.contains("14 files to read"), "{text}");
    assert!(text.contains("○ M gateway.ts"), "{text}");
}

#[test]
fn the_count_of_files_read_at_the_two_sizes() {
    for (size, words) in [
        (LARGE, "3 of 14 files read ▰▰▱▱▱▱▱▱▱▱▱▱"),
        (SMALL, "3 of 14 read ▰▱▱▱▱▱"),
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
    for _ in 0..14 {
        key(&mut app, KeyCode::Char(' '));
        key(&mut app, KeyCode::Tab);
    }
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("14 of 14 files read ▰▰▰▰▰▰▰▰▰▰▰▰"), "{text}");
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
    assert!(text.contains("2 of 14 files read"), "{text}");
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
        assert!(text.contains("14 files to read"), "{text}");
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

/// The window on the gateway, its cursor on the first line that changed.
fn on_a_change(size: (u16, u16)) -> App {
    let mut app = on_the_gateway(size);
    key(&mut app, KeyCode::Char(']'));
    screen(&mut app, size.0, size.1);
    app
}

/// What the window asks about the remarks.
fn asked_remarks(effect: Option<Effect>) -> Asked {
    let Some(Effect::Call(Call::Remarks(asked))) = effect else {
        panic!("{effect:?}");
    };
    *asked
}

/// Writes a remark where the cursor is, and lets the daemon keep it.
fn remark(app: &mut App, open: char, words: &str) {
    assert_eq!(key(app, KeyCode::Char(open)), None);
    assert!(app.review.writing.is_some(), "{open} opens the box");
    keys(app, words);
    key(app, KeyCode::Enter);
}

#[test]
fn c_writes_a_remark_on_the_line_kept_as_a_draft_and_nothing_leaves() {
    for size in [LARGE, SMALL] {
        let mut app = on_a_change(size);
        assert_eq!(press(&mut app, KeyCode::Char('c')), None);
        let text = screen(&mut app, size.0, size.1);
        assert!(
            text.contains("New remark · packages/payments/src/gateway.ts:"),
            "{text}"
        );
        assert!(text.contains("Nothing reaches the agent"), "{text}");
        assert!(text.contains("↵ keep the draft"), "{text}");

        // Every key is a letter of the remark: none closes or sends.
        keys(&mut app, "Record it before the call? q s D");
        assert_eq!(app.overlay, Some(Overlay::Review));
        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains("Record it before the call? q s D▏"), "{text}");
        if size == LARGE {
            insta::assert_snapshot!("review_remark_200x60", text);
        } else {
            insta::assert_snapshot!("review_remark_100x30", text);
        }

        // Enter asks the daemon to keep it, and asks nothing else.
        let Asked::Write(wrote) = asked_remarks(press(&mut app, KeyCode::Enter)) else {
            panic!("a draft to keep");
        };
        assert_eq!(wrote.number, None);
        assert_eq!(wrote.text, "Record it before the call? q s D");
        assert_eq!(wrote.commit.as_deref(), Some(sample::tree().to.as_str()));
        let Anchor::Line {
            path, side, quoted, ..
        } = &wrote.anchor
        else {
            panic!("{:?}", wrote.anchor);
        };
        assert_eq!(path.as_str(), sample::GATEWAY);
        assert_ne!(*side, Side::Unknown);
        assert!(quoted.chars().count() > 3, "{quoted}");
        let asked = Some(Effect::Call(Call::Remarks(Box::new(Asked::Write(wrote)))));
        // `serve` panics on any call it does not know: a fix request is one.
        serve(&mut app, asked);
        assert_eq!(kept().len(), 1);
        assert_eq!(kept()[0].state, RemarkState::Draft);
        let said = app.note.clone().unwrap_or_default();
        assert!(
            said.starts_with("Remark 1 kept as a draft. Nothing left"),
            "{said}"
        );

        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains("1 remark to send"), "{text}");
        assert!(text.contains("✎"), "{text}");
        assert!(
            super::keys(&app).contains("s send 1"),
            "{}",
            super::keys(&app)
        );
        KEPT.with_borrow_mut(Vec::clear);
    }
}

#[test]
fn the_remark_under_the_cursor_is_said_and_c_changes_it() {
    let mut app = on_a_change(LARGE);
    remark(&mut app, 'c', "first words");
    // Away and back: the bottom line says the remark of the line.
    key(&mut app, KeyCode::Down);
    assert_eq!(app.note, None);
    key(&mut app, KeyCode::Up);
    let said = app.note.clone().unwrap_or_default();
    assert!(said.starts_with("Remark 1, a draft: first words"), "{said}");

    // `c` opens it again with its words; esc keeps what was added.
    key(&mut app, KeyCode::Char('c'));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("Remark 1 · "), "{text}");
    assert!(text.contains("first words▏"), "{text}");
    keys(&mut app, ", and more");
    key(&mut app, KeyCode::Esc);
    assert_eq!(kept().len(), 1);
    assert_eq!(kept()[0].text, "first words, and more");
    assert_eq!(
        app.overlay,
        Some(Overlay::Review),
        "esc closed the box only"
    );

    // Esc on an emptied box removes nothing; enter does.
    key(&mut app, KeyCode::Char('c'));
    for _ in 0.."first words, and more".len() {
        key(&mut app, KeyCode::Backspace);
    }
    assert_eq!(key(&mut app, KeyCode::Esc), None);
    assert_eq!(kept().len(), 1);
    assert!(
        app.note
            .clone()
            .unwrap_or_default()
            .contains("stays as it was")
    );
    key(&mut app, KeyCode::Char('c'));
    for _ in 0.."first words, and more".len() {
        key(&mut app, KeyCode::Backspace);
    }
    key(&mut app, KeyCode::Enter);
    assert_eq!(kept(), Vec::new());
    assert_eq!(app.note.as_deref(), Some("Remark 1 removed."));
    assert!(!screen(&mut app, LARGE.0, LARGE.1).contains("to send"));
}

#[test]
fn a_remark_on_a_file_in_the_tree_and_on_the_whole_change() {
    let mut app = on_the_gateway(LARGE);
    key(&mut app, KeyCode::Char('t'));
    remark(&mut app, 'c', "why here");
    assert_eq!(
        kept()[0].anchor,
        Anchor::File {
            path: sample::GATEWAY.to_owned()
        }
    );
    remark(&mut app, 'C', "no test of a failure");
    assert_eq!(kept()[1].anchor, Anchor::Change);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("2 remarks to send"), "{text}");
    // The list of the remarks is with the whole request, on `v`.
    keys(&mut app, "v");
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("REMARKS · 2"), "{text}");
    assert!(text.contains("2 the whole change  draft"), "{text}");
    keys(&mut app, "x");

    // On a folder there is no file to remark on, and it is said.
    key(&mut app, KeyCode::Left);
    assert_eq!(key(&mut app, KeyCode::Char('c')), None);
    assert_eq!(app.review.writing, None);
    assert!(
        app.note
            .clone()
            .unwrap_or_default()
            .starts_with("Choose a file")
    );
}

#[test]
fn s_shows_what_leaves_word_for_word_and_asks_first() {
    for size in [LARGE, SMALL] {
        let mut app = on_a_change(size);
        remark(&mut app, 'c', "Record it before the call?");
        remark(&mut app, 'C', "No test of a failure.");

        // `s` only asks the daemon what would leave.
        let Asked::Send(dry) = asked_remarks(press(&mut app, KeyCode::Char('s'))) else {
            panic!("what would leave");
        };
        assert_eq!(dry.text, None, "nothing is agreed yet");
        let text = screen(&mut app, size.0, size.1);
        assert!(
            text.contains("asking the daemon what would leave"),
            "{text}"
        );
        serve(
            &mut app,
            Some(Effect::Call(Call::Remarks(Box::new(Asked::Send(dry))))),
        );
        assert!(
            kept()
                .iter()
                .all(|remark| remark.state == RemarkState::Draft)
        );

        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains("Send 2 remarks to"), "{text}");
        assert!(text.contains("word for word:"), "{text}");
        assert!(text.contains("2 remarks on your work."), "{text}");
        assert!(text.contains("Record it before the call?"), "{text}");
        assert!(text.contains("2. The whole change"), "{text}");
        assert!(text.contains("▸ 1 Send both"), "{text}");
        assert!(text.contains("Nothing leaves before your yes."), "{text}");
        if size == LARGE {
            insta::assert_snapshot!("review_send_200x60", text);
        } else {
            insta::assert_snapshot!("review_send_100x30", text);
        }

        // Not yet: by esc, by q, by the third choice. Nothing left.
        for not_yet in ["esc", "q", "3"] {
            match not_yet {
                "esc" => assert_eq!(press(&mut app, KeyCode::Esc), None),
                "q" => assert_eq!(press(&mut app, KeyCode::Char('q')), None),
                _ => {
                    assert_eq!(press(&mut app, KeyCode::Char('3')), None);
                    assert_eq!(press(&mut app, KeyCode::Enter), None);
                }
            }
            assert_eq!(
                app.overlay,
                Some(Overlay::Review),
                "{not_yet} closed the window"
            );
            assert_eq!(
                app.note.as_deref(),
                Some("Not sent: 2 remarks stay drafts.")
            );
            assert!(
                kept()
                    .iter()
                    .all(|remark| remark.state == RemarkState::Draft)
            );
            key(&mut app, KeyCode::Char('s'));
        }

        // Yes: the text that was shown goes back, and it is what leaves.
        let Asked::Send(yes) = asked_remarks(press(&mut app, KeyCode::Enter)) else {
            panic!("the send");
        };
        let agreed = yes.text.clone().unwrap_or_default();
        assert!(agreed.starts_with("2 remarks on your work."), "{agreed}");
        // While it leaves, no key does anything, and none closes the window.
        assert_eq!(press(&mut app, KeyCode::Esc), None);
        assert_eq!(press(&mut app, KeyCode::Enter), None);
        assert_eq!(app.overlay, Some(Overlay::Review));
        serve(
            &mut app,
            Some(Effect::Call(Call::Remarks(Box::new(Asked::Send(yes))))),
        );
        assert!(
            kept()
                .iter()
                .all(|remark| remark.state == RemarkState::Sent)
        );
        let said = app.note.clone().unwrap_or_default();
        assert!(
            said.starts_with("2 remarks sent as one fix request."),
            "{said}"
        );
        let text = screen(&mut app, size.0, size.1);
        assert!(!text.contains("to send"), "{text}");

        // Nothing is left to send, and `s` says so without asking.
        assert_eq!(press(&mut app, KeyCode::Char('s')), None);
        assert!(
            app.note
                .clone()
                .unwrap_or_default()
                .starts_with("There is no remark to send")
        );
        KEPT.with_borrow_mut(Vec::clear);
    }
}

#[test]
fn a_word_for_the_whole_change_first_then_the_send_is_asked_again() {
    let mut app = on_a_change(LARGE);
    remark(&mut app, 'c', "one");
    key(&mut app, KeyCode::Char('s'));
    key(&mut app, KeyCode::Char('2'));
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("New remark · the whole change"), "{text}");
    keys(&mut app, "and the whole");
    // Kept, then asked again: the send shows both, and nothing left.
    key(&mut app, KeyCode::Enter);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("Send 2 remarks to"), "{text}");
    assert!(text.contains("and the whole"), "{text}");
    assert!(
        kept()
            .iter()
            .all(|remark| remark.state == RemarkState::Draft)
    );
}

#[test]
fn a_send_that_fails_leaves_the_drafts_and_says_so() {
    let mut app = on_a_change(LARGE);
    remark(&mut app, 'c', "one");
    key(&mut app, KeyCode::Char('s'));
    let Asked::Send(yes) = asked_remarks(press(&mut app, KeyCode::Enter)) else {
        panic!("the send");
    };
    let failed = Sending {
        ok: false,
        sent: false,
        remarks: kept(),
        message: Some("Fix request NOT delivered: it went on. The remarks stay drafts.".to_owned()),
        ..Sending::default()
    };
    let asked = Box::new(Asked::Send(yes.clone()));
    app.reply(Reply::Remarks(asked, Box::new(Answer::Sending(Ok(failed)))));
    assert_eq!(
        app.note.as_deref(),
        Some("Fix request NOT delivered: it went on. The remarks stay drafts.")
    );
    assert_eq!(app.review.drafts(), 1);
    assert!(screen(&mut app, LARGE.0, LARGE.1).contains("1 remark to send"));

    // The daemon did not answer: volee does not say that it left, nor that it did not.
    key(&mut app, KeyCode::Char('s'));
    press(&mut app, KeyCode::Enter);
    let asked = Box::new(Asked::Send(yes));
    let silent = Answer::Sending(Err("no answer in 180 s".to_owned()));
    app.reply(Reply::Remarks(asked, Box::new(silent)));
    let said = app.note.clone().unwrap_or_default();
    assert!(
        said.starts_with("volee does not know whether the remarks left"),
        "{said}"
    );
}

#[test]
fn a_remark_the_daemon_did_not_keep_comes_back_in_its_box() {
    let mut app = on_a_change(LARGE);
    key(&mut app, KeyCode::Char('c'));
    keys(&mut app, "words not to lose");
    let Asked::Write(wrote) = asked_remarks(press(&mut app, KeyCode::Enter)) else {
        panic!("a draft to keep");
    };
    // One at a time: another box waits for the answer.
    assert_eq!(press(&mut app, KeyCode::Char('C')), None);
    assert!(app.note.clone().unwrap_or_default().contains("one moment"));
    let refused = Remarks {
        ok: false,
        remarks: Vec::new(),
        note: Some("refused: only the person writes and sends remarks".to_owned()),
    };
    let asked = Box::new(Asked::Write(wrote.clone()));
    app.reply(Reply::Remarks(
        asked,
        Box::new(Answer::Remarks(Ok(refused))),
    ));
    assert!(
        app.note
            .clone()
            .unwrap_or_default()
            .starts_with("NOT kept: refused")
    );
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("words not to lose▏"), "{text}");

    // The window was closed before the answer: the words are said, not lost.
    let asked = asked_remarks(press(&mut app, KeyCode::Enter));
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.overlay, None);
    let lost = Answer::Remarks(Err("the daemon is gone".to_owned()));
    app.reply(Reply::Remarks(Box::new(asked), Box::new(lost)));
    let said = app.note.clone().unwrap_or_default();
    assert!(
        said.contains("NOT kept") && said.contains("words not to lose"),
        "{said}"
    );
}

#[test]
fn what_is_pasted_goes_into_the_remark_and_the_mouse_closes_nothing() {
    let mut app = on_a_change(LARGE);
    key(&mut app, KeyCode::Char('c'));
    app.now += 2 * crate::act::GUARD_MS;
    assert_eq!(app.paste("two\nlines\tq"), None);
    assert_eq!(
        app.review
            .writing
            .as_ref()
            .map(|writing| writing.text.as_str()),
        Some("two\nlines q")
    );
    // A click on the words that close the window, while the box is open.
    let close = app.review.view.close;
    mouse(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        close.x,
        close.y,
    );
    assert_eq!(app.overlay, Some(Overlay::Review));
    assert!(app.review.writing.is_some());
}

#[test]
fn the_window_opened_again_shows_the_remarks_the_daemon_kept() {
    let mut app = on_a_change(LARGE);
    remark(&mut app, 'c', "kept across a close");
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.overlay, None);
    app.selected = Some(DONE.to_owned());
    key(&mut app, KeyCode::Char('d'));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("1 remark to send"), "{text}");
}

/// The window on the file `path` of the sample.
fn on_the_file(size: (u16, u16), path: &str) -> App {
    let mut app = opened(size);
    while app.review.shown().map(|file| file.path.as_str()) != Some(path) {
        assert_eq!(key(&mut app, KeyCode::Tab), None);
        assert_eq!(app.note, None, "tab stopped before {path}");
    }
    screen(&mut app, size.0, size.1);
    app
}

/// The lines of the diff as they are on screen, each over the kinds of code
/// its colours say: `k` a keyword, `s` a string, `c` a comment, `n` a number,
/// `f` a function, `t` a type, `a` a name, and `^` a word that changed.
fn kinds_on_screen(app: &mut App, size: (u16, u16)) -> String {
    use super::syntax::Kind;
    let mut buffer = Buffer::empty(Rect::new(0, 0, size.0, size.1));
    crate::draw::draw(app, &mut buffer);
    let letter = |kind: Kind| match kind {
        Kind::Comment => 'c',
        Kind::Keyword => 'k',
        Kind::Text => 's',
        Kind::Number => 'n',
        Kind::Function => 'f',
        Kind::Type => 't',
        Kind::Name => 'a',
    };
    let mut inks = Vec::new();
    for line in [LineKind::Context, LineKind::Added, LineKind::Removed] {
        let look = super::draw::look(line);
        for kind in Kind::ALL {
            let style = super::draw::ink(kind, look);
            inks.push(((style.fg, style.bg), letter(kind)));
        }
    }
    let at = app.review.view.text;
    let mut out = Vec::new();
    for y in at.top()..at.bottom() {
        let cells = (at.left()..at.right()).map(|x| &buffer[(x, y)]);
        let text: String = cells.clone().map(ratatui::buffer::Cell::symbol).collect();
        if text.trim().is_empty() {
            continue;
        }
        let heading = text.trim_start().starts_with("@@");
        let marks: String = cells
            .map(|cell| {
                // A comment is in italics, which tells it from the dim text
                // of an unchanged line.
                let italic = cell.modifier.contains(Modifier::ITALIC);
                let found = inks.iter().find(|((fg, bg), letter)| {
                    *fg == Some(cell.fg)
                        && bg.is_none_or(|bg| bg == cell.bg)
                        && (*letter == 'c') == italic
                });
                match found {
                    // The sign of a line is no code.
                    _ if [" ", "+", "−"].contains(&cell.symbol()) || heading => ' ',
                    _ if cell.modifier.contains(Modifier::BOLD) => '^',
                    Some((_, letter)) => *letter,
                    None => ' ',
                }
            })
            .collect();
        out.push(text.trim_end().to_owned());
        out.push(marks.trim_end().to_owned());
    }
    out.join("\n")
}

#[test]
fn code_is_in_colours_in_one_column_and_side_by_side() {
    let mut app = on_the_file(LARGE, sample::LEDGER);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("M packages/ledger/src/entry.rs"), "{text}");
    assert!(!text.contains("plain:"), "{text}");
    insta::assert_snapshot!("review_colours_200x60", kinds_on_screen(&mut app, LARGE));
    keys(&mut app, "u");
    assert!(app.review.two);
    insta::assert_snapshot!(
        "review_colours_side_by_side_200x60",
        kinds_on_screen(&mut app, LARGE)
    );
    // TypeScript too, whose hunks start far from the first line.
    let mut app = on_the_gateway(LARGE);
    let kinds = kinds_on_screen(&mut app, LARGE);
    assert!(kinds.contains("kkkkk kkkkk"), "{kinds}");
}

#[test]
fn a_file_in_an_unknown_language_stays_plain_and_says_so() {
    for size in [LARGE, SMALL] {
        let mut app = on_the_file(size, sample::SCHEMA);
        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains("plain: unknown language"), "{text}");
        let kinds = kinds_on_screen(&mut app, size);
        let coloured = kinds
            .lines()
            .skip(1)
            .step_by(2)
            .any(|marks| marks.contains(|mark: char| mark.is_ascii_lowercase()));
        assert!(!coloured, "{kinds}");
        if size == LARGE {
            insta::assert_snapshot!("review_plain_200x60", text);
        }
    }
}

/// Every colour of code can be read on every ground of every shipped theme,
/// light and dark: 4.5 to 1 on a plain, an added and a removed line, which
/// is what WCAG 2 asks of body text (AA), and 3 to 1 for the words that
/// changed, which are bold on a stronger ground (what it asks of bold text).
#[test]
fn every_colour_of_code_is_readable_on_every_ground_of_every_theme() {
    use super::draw::{CONTRAST, ink, look};
    use super::syntax::Kind;
    use crate::theme::{self, palettes::SHIPPED};
    const BOLD_WORDS: f32 = 3.0;
    for (id, _, palette) in SHIPPED {
        theme::activate(palette);
        for line in [LineKind::Context, LineKind::Added, LineKind::Removed] {
            let look = look(line);
            let base: ratatui::style::Color = theme::BASE.into();
            let ground = look.ground.unwrap_or(base);
            for kind in Kind::ALL {
                let color = ink(kind, look).fg.expect("a colour of code has a color");
                let ratio = theme::contrast(color, ground).expect("shipped themes are RGB");
                assert!(
                    ratio >= CONTRAST,
                    "{id}: {kind:?} on a {line:?} line is at {ratio:.2}"
                );
            }
            if line == LineKind::Context {
                continue;
            }
            // The rest of a changed line, and its words that changed.
            for (style, least) in [(look.text, CONTRAST), (look.word, BOLD_WORDS)] {
                let (text, on) = (style.fg.expect("a color"), style.bg.expect("a ground"));
                let ratio = theme::contrast(text, on).expect("shipped themes are RGB");
                assert!(ratio >= least, "{id}: {line:?} text is at {ratio:.2}");
            }
        }
    }
    theme::activate(theme::Palette::default());
}

#[test]
fn a_theme_of_the_terminal_keeps_the_color_that_says_added_and_removed() {
    use super::draw::{ink, look};
    use super::syntax::Kind;
    use crate::theme::{self, Appearance, Palette};
    use ratatui::style::Color;
    // The sixteen colors only the terminal knows: volee cannot mix a ground.
    let palette = Palette {
        appearance: Appearance::Dark,
        text: Color::Indexed(7),
        dim: Color::Indexed(8),
        faint: Color::Indexed(8),
        lavender: Color::Indexed(12),
        mauve: Color::Indexed(5),
        red: Color::Indexed(1),
        green: Color::Indexed(2),
        blue: Color::Indexed(4),
        peach: Color::Indexed(3),
        yellow: Color::Indexed(11),
        base: Color::Indexed(0),
    };
    theme::activate(palette);
    for (line, color) in [
        (LineKind::Added, palette.green),
        (LineKind::Removed, palette.red),
    ] {
        let look = look(line);
        assert_eq!(look.ground, None);
        for kind in Kind::ALL {
            assert_eq!(ink(kind, look).fg, Some(color), "{kind:?} on {line:?}");
        }
    }
    // An unchanged line takes the terminal's own colors, as they are.
    let keyword = ink(Kind::Keyword, look(LineKind::Context));
    assert_eq!(keyword.fg, Some(palette.mauve));
    theme::activate(Palette::default());
}

#[test]
fn the_words_that_changed_stand_out_over_the_colours() {
    let mut app = on_the_file(LARGE, sample::LEDGER);
    let kinds = kinds_on_screen(&mut app, LARGE);
    let lines: Vec<&str> = kinds.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains("+     pub amount: Money,"))
        .expect("the added line is on screen");
    let (text, marks) = (lines[at], lines[at + 1]);
    let word = text.find("Money").unwrap();
    let column = text[..word].chars().count();
    let marks: Vec<char> = marks.chars().collect();
    assert_eq!(&marks[column..column + 5], ['^'; 5], "{kinds}");
    // The keyword before it keeps its colour.
    let keyword = text[..text.find("pub amount").unwrap()].chars().count();
    assert_eq!(&marks[keyword..keyword + 3], ['k'; 3], "{kinds}");
}

#[test]
fn the_top_says_what_the_work_is_and_whose_word_each_line_is() {
    let mut large = on_the_gateway(LARGE);
    let text = screen(&mut large, LARGE.0, LARGE.1);
    // The request is the person's, quoted; the report is the word of the agent;
    // what volee checked is said to be so.
    assert!(
        text.contains("ASKED    \u{201c}Let a customer be refunded"),
        "{text}"
    );
    assert!(text.contains("you, 2 h ago · your words"), "{text}");
    assert!(
        text.contains("DONE     docs-api says: Endpoint, policy and gateway"),
        "{text}"
    );
    assert!(
        text.contains("TO KNOW  volee checked: ✓ tested on this result"),
        "{text}"
    );
    // The file to start with by its name: its folder is in the tree.
    assert!(
        text.contains("start with order_page.test.ts (tests)"),
        "{text}"
    );
    assert!(text.contains("v the whole request"), "{text}");

    let mut small = on_the_gateway(SMALL);
    let text = screen(&mut small, SMALL.0, SMALL.1);
    assert!(
        text.contains("✓ tested on this result · 16 files · docs-api says:"),
        "{text}"
    );
    assert!(text.contains("v the work"), "{text}");
}

/// To review and this window say whose request a work answers in the same
/// words, for every case of the one rule (`Told::whose`): the two screens
/// are read, and a difference fails.
#[test]
fn to_review_and_the_window_say_whose_request_it_is_in_the_same_words() {
    use volee_proto::change::{Writer, from};
    let lead = || Writer::Agent {
        name: "shop-lead".to_owned(),
    };
    let person = || Some(Writer::Person);
    let cases = [
        (from::FIRST_PROMPT, Writer::Person, None, true),
        (from::ACTION, Writer::Person, None, false),
        (from::LAUNCH_TASK, Writer::Person, person(), false),
        (from::LAUNCH_TASK, Writer::Unknown, person(), false),
        (from::LAUNCH_TASK, lead(), person(), false),
        (from::LAUNCH_TASK, lead(), Some(lead()), false),
        (from::ACTION, lead(), None, false),
        (from::FIRST_PROMPT, Writer::Unknown, None, false),
    ];
    for (from, by, launched, theirs) in cases {
        let there =
            crate::messages::finished_tests::asked_in_to_review(from, by.clone(), launched.clone());
        let mut app = on_the_gateway(LARGE);
        let mut summary = sample::summary(DONE, app.now);
        let asked = summary.asked.as_mut().unwrap();
        from.clone_into(&mut asked.from);
        asked.by = by;
        asked.launched = launched;
        asked.line = None;
        // The same age as the request of To review: two hours.
        asked.at = Some(app.now - 2 * 3_600_000);
        app.review.summary_asked = true;
        app.reply(Reply::Summary(DONE.to_owned(), Ok(Box::new(summary))));
        let here = screen(&mut app, LARGE.0, LARGE.1);
        assert!(here.contains(&there), "{there}: {here}");
        // "your words" only for what was typed in the session, on both.
        assert_eq!(there.contains("your words"), theirs, "{there}");
        assert_eq!(here.contains("your words"), theirs, "{there}: {here}");
        // And the whole request, on `v`, says it again the same way.
        keys(&mut app, "v");
        let whole = screen(&mut app, LARGE.0, LARGE.1);
        assert!(whole.contains(&there), "{there}: {whole}");
        let yours = whole.contains("What you asked");
        assert_eq!(
            yours,
            there.starts_with("you,") || there.starts_with("asked by you")
        );
    }
}

#[test]
fn a_request_nobody_is_known_to_have_written_is_never_the_persons() {
    use volee_proto::change::{Restated, Writer};
    let mut app = on_the_gateway(LARGE);
    let mut summary = sample::summary(DONE, app.now);
    let asked = summary.asked.as_mut().unwrap();
    asked.by = Writer::Unknown;
    asked.at = None;
    app.review.summary_asked = true;
    app.reply(Reply::Summary(
        DONE.to_owned(),
        Ok(Box::new(summary.clone())),
    ));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("volee cannot tell who wrote it"), "{text}");
    assert!(!text.contains("your words"), "{text}");

    // An agent wrote it, and a line says it again in short: both are said.
    let asked = summary.asked.as_mut().unwrap();
    asked.by = Writer::Agent {
        name: "shop-lead".to_owned(),
    };
    asked.line = Some(Restated {
        text: "Refund a customer from the order page.".to_owned(),
        language: "en".to_owned(),
        by: "model".to_owned(),
        ..Restated::default()
    });
    summary.done.clear();
    // A proof that says how to declare a check: the one line keeps its words.
    summary.know[0].text =
        "unknown: no check is declared (`volee repos check` declares one)".into();
    summary.facts.proof.as_mut().unwrap().key = "unknown".to_owned();
    app.reply(Reply::Summary(
        DONE.to_owned(),
        Ok(Box::new(summary.clone())),
    ));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("volee checked: ○ unknown: no check is declared   ·   16 files"),
        "{text}"
    );
    summary.know.clear();
    app.reply(Reply::Summary(DONE.to_owned(), Ok(Box::new(summary))));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("\u{201c}Refund a customer from the order page.\u{201d}"),
        "{text}"
    );
    assert!(
        text.contains("shop-lead · its words, summed up in en"),
        "{text}"
    );
    assert!(
        text.contains("DONE     it said nothing volee can read"),
        "{text}"
    );
    assert!(
        text.contains("volee checked: nothing could be read"),
        "{text}"
    );
}

#[test]
fn a_summary_the_daemon_cannot_give_is_said_and_an_answer_for_another_work_is_dropped() {
    let mut app = on_the_gateway(LARGE);
    app.review.summary_asked = true;
    let other = sample::summary("somebody-else", app.now);
    app.reply(Reply::Summary(
        "somebody-else".to_owned(),
        Ok(Box::new(other)),
    ));
    assert!(screen(&mut app, LARGE.0, LARGE.1).contains("docs-api says:"));
    app.reply(Reply::Summary(
        DONE.to_owned(),
        Err("git did not answer".to_owned()),
    ));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("What this work is was not read: git did not answer"),
        "{text}"
    );
    keys(&mut app, "v");
    assert_eq!(
        app.note.as_deref(),
        Some("The summary was not read: git did not answer")
    );
}

#[test]
fn v_opens_the_whole_request_as_it_was_written() {
    for (size, name) in [
        (LARGE, "review_request_200x60"),
        (SMALL, "review_request_100x30"),
    ] {
        let mut app = on_the_gateway(size);
        keys(&mut app, "v");
        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains("What you asked docs-api"), "{text}");
        assert!(text.contains("you, 2 h ago · your words"), "{text}");
        assert!(text.contains("- remove the old refund script once the new path works"));
        assert!(
            text.contains("14 lines · exactly as you wrote it"),
            "{text}"
        );
        assert!(text.contains("y copy   esc close"), "{text}");
        insta::assert_snapshot!(name, text);
        // The whole report and what volee checked are under the request: a
        // page further on a small screen.
        keys(&mut app, "  ");
        let further = screen(&mut app, size.0, size.1);
        assert!(
            further.contains("TO KNOW  what volee checked itself"),
            "{further}"
        );
        keys(&mut app, "g");
        // `y` copies the request, and the window stays; another key closes it.
        let copied = press(&mut app, KeyCode::Char('y'));
        assert!(matches!(&copied, Some(Effect::Copy(text)) if text.starts_with("Let a customer")));
        assert!(screen(&mut app, size.0, size.1).contains("What you asked docs-api"));
        let shown_before = shown(&app);
        keys(&mut app, "x");
        assert!(!screen(&mut app, size.0, size.1).contains("What you asked docs-api"));
        assert_eq!(
            shown(&app),
            shown_before,
            "the key that closes does nothing else"
        );
    }
}

#[test]
fn d_opens_three_choices_and_says_the_files_that_are_not_read() {
    for (size, name) in [(LARGE, "review_end_200x60"), (SMALL, "review_end_100x30")] {
        let mut app = on_the_gateway(size);
        keys(&mut app, " ");
        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains(if size == LARGE {
            "d end the review"
        } else {
            "d end"
        }));
        keys(&mut app, "d");
        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains("End the review of docs-api"), "{text}");
        // What is not read is said, and holds nothing.
        assert!(text.contains("You read 1 of 14 files. 13 are not read, and that holds nothing:"));
        assert!(
            text.contains("order_page.test.ts, create_refund.test.ts"),
            "{text}"
        );
        assert!(text.contains("▸ 1 Nothing to report"), "{text}");
        assert!(text.contains("  2 Nothing to report, and merge"), "{text}");
        assert!(text.contains("  3 Send my remarks"), "{text}");
        assert!(
            text.contains("volee keeps that you approved 4f1c2ab"),
            "{text}"
        );
        assert!(
            text.contains("↵ does what is chosen   1-3 choose   esc not yet"),
            "{text}"
        );
        insta::assert_snapshot!(name, text);
        // A letter typed by habit ends nothing, and esc leaves everything.
        assert_eq!(press(&mut app, KeyCode::Char('m')), None);
        assert!(app.review.end.is_some());
        assert_eq!(press(&mut app, KeyCode::Esc), None);
        assert!(app.review.end.is_none());
        assert_eq!(app.overlay, Some(Overlay::Review), "the window stays");
    }
}

#[test]
fn nothing_to_report_approves_the_commit_that_was_read() {
    let mut app = on_the_gateway(LARGE);
    keys(&mut app, "d");
    let asked = press(&mut app, KeyCode::Char('1'));
    // The tip the window read, whole: a branch that moved since is refused.
    let Some(Effect::Call(Call::Approve(params))) = &asked else {
        panic!("{asked:?}");
    };
    assert_eq!(
        (params.session_id.as_str(), params.tip.as_str()),
        (DONE, sample::tree().to.as_str())
    );
    // `d` again while the daemon writes: it waits.
    keys(&mut app, "d");
    assert!(app.review.end.is_none());
    assert_eq!(
        app.note.as_deref(),
        Some("The daemon is writing your approval: one moment.")
    );
    serve(&mut app, asked);
    assert_eq!(
        app.note.as_deref(),
        Some("approved at 4f1c2ab: the work left To review.")
    );
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains(
        "✓ approved at 4f1c2ab by you, <1 m ago · not merged · the branch did not move since"
    ));
    assert!(
        text.contains("d merge it, or take the approval back"),
        "{text}"
    );
    insta::assert_snapshot!("review_approved_200x60", text);

    // Approved: `d` offers the merge of today, or to take the approval back.
    keys(&mut app, "d");
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("▸ 1 Merge it") && text.contains("2 Take the approval back"),
        "{text}"
    );
    let back = press(&mut app, KeyCode::Char('2'));
    assert!(matches!(&back, Some(Effect::Call(Call::ApproveBack(session))) if session == DONE));
    serve(&mut app, back);
    assert_eq!(
        app.note.as_deref(),
        Some("The approval is taken back: the work is in To review again.")
    );
    assert!(!screen(&mut app, LARGE.0, LARGE.1).contains("approved at"));
}

#[test]
fn a_refusal_of_the_daemon_is_one_line_with_its_reason() {
    let mut app = on_the_gateway(LARGE);
    keys(&mut app, "d");
    let asked = press(&mut app, KeyCode::Enter);
    assert!(matches!(&asked, Some(Effect::Call(Call::Approve(_)))));
    let refused = Approving {
        ok: false,
        approved: None,
        note: Some("Not approved: docs-api is still at work".to_owned()),
    };
    app.reply(Reply::Approved(DONE.to_owned(), Ok(refused)));
    assert_eq!(
        app.note.as_deref(),
        Some("Not approved: docs-api is still at work")
    );
    assert_eq!(app.overlay, Some(Overlay::Review));
    assert!(app.review.approved().is_none());

    keys(&mut app, "d");
    let asked = press(&mut app, KeyCode::Enter);
    assert!(asked.is_some());
    app.reply(Reply::Approved(
        DONE.to_owned(),
        Err("the daemon does not answer".to_owned()),
    ));
    assert_eq!(
        app.note.as_deref(),
        Some("Not approved: the daemon does not answer")
    );
}

#[test]
fn nothing_to_report_and_merge_asks_the_merge_of_today_and_no_other() {
    let mut app = on_the_gateway(LARGE);
    keys(&mut app, "d");
    let asked = press(&mut app, KeyCode::Char('2'));
    assert!(matches!(&asked, Some(Effect::Call(Call::Approve(_)))));
    // Approved: the window closes and the work is read for the confirmation of `m`.
    let Some(Effect::Call(Call::Approve(params))) = asked else {
        unreachable!()
    };
    let approved = Approved {
        approval: volee_proto::change::Approval {
            commit: params.tip.clone(),
            ..Default::default()
        },
        since: Some(0),
        ..Approved::default()
    };
    let answer = Approving {
        ok: true,
        approved: Some(approved),
        note: None,
    };
    let next = app.reply(Reply::Approved(DONE.to_owned(), Ok(answer)));
    assert!(
        matches!(&next, Some(Effect::Call(Call::MergeRead(session))) if session == DONE),
        "{next:?}"
    );
    assert_eq!(app.overlay, None, "the review closed for the confirmation");
    assert_eq!(
        app.note.as_deref(),
        Some("approved at 4f1c2ab: the work left To review.")
    );
    // Refused: nothing is merged and the window stays.
    let mut app = on_the_gateway(LARGE);
    keys(&mut app, "d");
    press(&mut app, KeyCode::Char('2'));
    let refused = Approving {
        ok: false,
        approved: None,
        note: Some("Not approved: the branch moved since it was read".to_owned()),
    };
    assert_eq!(
        app.reply(Reply::Approved(DONE.to_owned(), Ok(refused))),
        None
    );
    assert_eq!(app.overlay, Some(Overlay::Review));
}

#[test]
fn send_my_remarks_is_what_s_does_and_with_none_it_says_so() {
    let mut app = on_the_gateway(LARGE);
    keys(&mut app, "d3");
    assert!(app.review.send.is_none());
    assert!(
        app.note.is_some(),
        "with no draft it says why nothing is sent"
    );
    remark(&mut app, 'c', "why three times");
    keys(&mut app, "d");
    let text = screen(&mut app, LARGE.0, LARGE.1);
    // The remarks come first when there are some.
    assert!(text.contains("▸ 3 Send my 1 remark"), "{text}");
    assert!(text.contains("1 remark is a draft."), "{text}");
    assert!(text.contains("Your draft is kept, not sent."), "{text}");
    key(&mut app, KeyCode::Enter);
    assert!(
        app.review.send.is_some(),
        "the fix request is shown first, as s does"
    );
}

#[test]
fn one_line_offers_to_end_when_every_file_is_read_and_nothing_opens_by_itself() {
    for (size, words) in [
        (
            LARGE,
            "nothing to report, nothing to report and merge, or your remarks.",
        ),
        (SMALL, "nothing to report, merge, or remarks."),
    ] {
        let mut app = on_the_gateway(size);
        let text = screen(&mut app, size.0, size.1);
        assert!(!text.contains("Every file is read"), "{text}");
        for file in &mut app.review.tree.as_mut().unwrap().files {
            file.read = true;
        }
        let counts = &mut app.review.tree.as_mut().unwrap().counts;
        counts.read = counts.files - counts.folded;
        let text = screen(&mut app, size.0, size.1);
        assert!(
            text.contains("✓ Every file is read. d ends the review:"),
            "{text}"
        );
        assert!(text.contains(words), "{text}");
        assert!(app.review.end.is_none(), "nothing opens by itself");
        if size == LARGE {
            insta::assert_snapshot!("review_all_read_200x60", text);
        } else {
            insta::assert_snapshot!("review_all_read_100x30", text);
        }
        keys(&mut app, "d");
        assert!(screen(&mut app, size.0, size.1).contains("You read every file: 14 of 14."));
    }
}

#[test]
fn a_work_back_after_an_approval_says_why_and_w_shows_what_changed_since() {
    let mut app = on_the_gateway(LARGE);
    let mut summary = sample::summary(DONE, app.now);
    summary.facts.approved = Some(Approved {
        approval: volee_proto::change::Approval {
            commit: "1a2b3c4d5e6f".to_owned(),
            ..Default::default()
        },
        since: Some(3),
        uncommitted: 2,
        ..Approved::default()
    });
    app.review.summary_asked = true;
    app.reply(Reply::Summary(DONE.to_owned(), Ok(Box::new(summary))));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains(
            "↺ back: 3 commits since you approved 1a2b3c4, 2 files edited and not committed"
        ),
        "{text}"
    );
    assert!(
        text.contains("w shows only what changed since your approval"),
        "{text}"
    );
    insta::assert_snapshot!("review_back_200x60", text);
    // `w` reads the tree again, from the approved commit.
    let asked = press(&mut app, KeyCode::Char('w'));
    let Some(Effect::Call(Call::ChangeTree(params))) = &asked else {
        panic!("{asked:?}");
    };
    assert_eq!(params.since.as_deref(), Some("1a2b3c4d5e6f"));
    serve(&mut app, asked);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("shown: what changed since your approval · w the whole change"),
        "{text}"
    );
    let asked = press(&mut app, KeyCode::Char('w'));
    assert!(
        matches!(&asked, Some(Effect::Call(Call::ChangeTree(params))) if params.since.is_none())
    );

    // With nothing approved, `w` says what it is for.
    let mut app = on_the_gateway(LARGE);
    keys(&mut app, "w");
    assert!(
        app.note
            .as_deref()
            .is_some_and(|note| note.starts_with("w shows what changed since"))
    );
}

#[test]
fn the_request_is_quoted_as_the_language_of_the_person_quotes() {
    let mut app = on_the_gateway(LARGE);
    assert!(screen(&mut app, LARGE.0, LARGE.1).contains("\u{201c}Let a customer be refunded"));
    app.snapshot.language = Some(Box::new(volee_proto::language::AiLanguage {
        value: "French".to_owned(),
        chosen: true,
        ..Default::default()
    }));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("\u{ab}\u{a0}Let a customer be refunded"),
        "{text}"
    );
}

#[test]
fn a_opens_the_three_asks_with_their_cost_and_nothing_leaves_before_enter() {
    for (size, name) in [
        (LARGE, "explain_asks_200x60"),
        (SMALL, "explain_asks_100x30"),
    ] {
        let mut app = on_the_gateway(size);
        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains(if size == LARGE {
            "a the explanation"
        } else {
            "a explain"
        }));
        // `a` reads what the daemon holds: no session is asked.
        let asked = press(&mut app, KeyCode::Char('a'));
        assert!(matches!(&asked, Some(Effect::Call(Call::Explain(session))) if session == DONE));
        assert_eq!(serve(&mut app, asked), None);
        let text = screen(&mut app, size.0, size.1);
        let said = volee_proto::said::Said::for_language(Some("English"));
        assert!(text.contains(&said.none_yet()), "{text}");
        assert!(text.contains(&said.ask_title().to_uppercase()), "{text}");
        for ask in volee_proto::explain::Ask::ALL {
            assert!(text.contains(&said.ask(ask)), "{text}");
        }
        assert!(
            text.contains("EXPLANATION   ↵ ask   1-3 choose   esc back to the diff"),
            "{text}"
        );
        assert!(text.contains("══ Explanation"), "{text}");
        insta::assert_snapshot!(name, text);
        // Moving and choosing ask nothing.
        assert_eq!(press(&mut app, KeyCode::Char('j')), None);
        assert_eq!(press(&mut app, KeyCode::Char('3')), None);
        assert_eq!(press(&mut app, KeyCode::Char('2')), None);
        let asked = press(&mut app, KeyCode::Enter);
        let Some(Effect::Call(Call::ExplainAsk(params))) = &asked else {
            panic!("{asked:?}");
        };
        assert_eq!(params.ask, volee_proto::explain::Ask::Explain);
        assert!(!params.again);
        // esc goes back to the diff.
        press(&mut app, KeyCode::Esc);
        assert!(!app.review.explaining());
        assert_eq!(app.overlay, Some(Overlay::Review));
    }
}

#[test]
fn a_written_explanation_at_the_two_sizes_with_its_text_parts_and_flow() {
    for (size, name) in [(LARGE, "explain_200x60"), (SMALL, "explain_100x30")] {
        let mut app = on_the_gateway(size);
        keys(&mut app, "a");
        key(&mut app, KeyCode::Enter);
        let text = screen(&mut app, size.0, size.1);
        let said = volee_proto::said::Said::for_language(Some("English"));
        assert!(text.contains(&said.opinion()), "{text}");
        assert!(
            text.contains("WHAT CHANGES") && text.contains("LOOK AT FIRST"),
            "{text}"
        );
        assert!(
            text.contains("▸ 1 packages/payments/src/gateway.ts:47"),
            "{text}"
        );
        insta::assert_snapshot!(name, text);
        if size == LARGE {
            // Beside the text: the parts, drawn by volee, and the flow.
            assert!(
                text.contains("THE PARTS TOUCHED") && text.contains("┏━ api"),
                "{text}"
            );
            // One row for each link: two boxes and the arrow with its word; the
            // link this change adds first, dotted, with the file that declares it.
            assert!(text.contains("┃┈┈ new link ┈┈┈┈┈┈┈┈▶┃"), "{text}");
            assert!(text.contains("added in payments/package.json"), "{text}");
            assert!(text.contains("│── depends on ──────▶┃"), "{text}");
            assert!(text.contains(&said.links_found(7, 8, "4f1c2ab")), "{text}");
            // The link the session drew and volee did not find, dotted too.
            assert!(text.contains("│┈┈ tells ┈┈┈┈┈┈┈┈┈┈┈▶│"), "{text}");
            assert!(text.contains("✗ not found"), "{text}");
        } else {
            // One at a time: `l` goes to the parts, then to the flow.
            assert!(text.contains("1/3   h l"), "{text}");
            keys(&mut app, "l");
            let parts = screen(&mut app, size.0, size.1);
            assert!(
                parts.contains("THE PARTS TOUCHED") && parts.contains("┏━ api"),
                "{parts}"
            );
            insta::assert_snapshot!("explain_parts_100x30", parts);
            keys(&mut app, "l");
            let flow = screen(&mut app, size.0, size.1);
            assert!(flow.contains("THE PATH OF A REFUND"), "{flow}");
            assert!(flow.contains(&said.links_found(7, 8, "4f1c2ab")), "{flow}");
            insta::assert_snapshot!("explain_flow_100x30", flow);
            keys(&mut app, "hh");
        }
        // `y` copies the drawings as Mermaid text, the link not found dotted.
        let copied = press(&mut app, KeyCode::Char('y'));
        let Some(Effect::Copy(mermaid)) = &copied else {
            panic!("{copied:?}");
        };
        assert!(mermaid.starts_with("flowchart LR\n"), "{mermaid}");
        assert!(mermaid.contains("-.->|\"tells\"|") && mermaid.contains("payments -.-> db"));
        // `a` again asks again, and says so to the daemon.
        keys(&mut app, "a");
        let again = press(&mut app, KeyCode::Enter);
        assert!(matches!(&again, Some(Effect::Call(Call::ExplainAsk(params))) if params.again));
    }
}

#[test]
fn enter_on_a_place_opens_that_line_in_the_diff() {
    let mut app = on_the_gateway(LARGE);
    keys(&mut app, "a");
    key(&mut app, KeyCode::Enter);
    // The second place is in a file that is not read yet.
    keys(&mut app, "j");
    key(&mut app, KeyCode::Enter);
    assert!(!app.review.explaining());
    let shown = app.review.shown().map(|file| file.path.clone());
    assert_eq!(
        shown.as_deref(),
        Some("packages/db/migrations/0042_refunds.sql")
    );
    let read = app.review.diff().expect("its diff was asked and read");
    let row = &read.rows(app.review.two).rows[app.review.line];
    let at = row.at().expect("a line of the diff");
    assert_eq!(read.diff.hunks[at.hunk].lines[at.line].new, Some(3));

    // A line the change did not touch is said, and a file that is not in it.
    keys(&mut app, "a");
    app.review.go_to(sample::GATEWAY, 9999);
    assert!(
        app.review
            .said
            .as_deref()
            .is_some_and(|said| said.starts_with("Line 9999 is not"))
    );
    app.review.go_to("nowhere.ts", 1);
    assert_eq!(
        app.review.said.as_deref(),
        Some("nowhere.ts is not in this change.")
    );
}

#[test]
fn while_it_is_written_the_pane_says_since_when_and_ctrl_x_stops_it() {
    use volee_proto::explain::{ExplainView, State};
    let mut app = on_the_gateway(SMALL);
    keys(&mut app, "a");
    let writing = ExplainView {
        state: State::Writing,
        since: Some(app.now - 21_000),
        ..sample::not_explained()
    };
    // The view is read again while the session writes: asked once.
    let follow = app.reply(Reply::Explained(
        DONE.to_owned(),
        Ok(Box::new(writing.clone())),
    ));
    assert!(matches!(&follow, Some(Effect::Call(Call::ExplainFollow(session))) if session == DONE));
    assert_eq!(
        app.reply(Reply::Explained(DONE.to_owned(), Ok(Box::new(writing)))),
        None
    );
    let text = screen(&mut app, SMALL.0, SMALL.1);
    let said = volee_proto::said::Said::for_language(Some("English"));
    assert!(text.contains(&said.writing(21)), "{text}");
    assert!(
        text.contains("esc back to the diff, it goes on   ctrl+x stop it"),
        "{text}"
    );
    insta::assert_snapshot!("explain_writing_100x30", text);
    // Written again over an older explanation: the text still held is said
    // to be of the older commit, it is not what is being written.
    let again = ExplainView {
        state: State::Writing,
        since: Some(app.now - 3_000),
        current: false,
        ..sample::explained()
    };
    app.reply(Reply::Explained(DONE.to_owned(), Ok(Box::new(again))));
    let older = screen(&mut app, SMALL.0, SMALL.1);
    assert!(older.contains(&said.writing(3)), "{older}");
    assert!(
        older.contains(&said.not_current("4f1c2ab")) && older.contains("WHAT CHANGES"),
        "{older}"
    );
    // Enter asks nothing more while it is written.
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    app.now += 2 * crate::act::GUARD_MS;
    let stop = app.key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL));
    assert!(matches!(&stop, Some(Effect::Call(Call::ExplainStop(session))) if session == DONE));
    // Closed while it is written: it goes on, and the review says when it is there.
    press(&mut app, KeyCode::Esc);
    assert!(!app.review.explaining());
    app.reply(Reply::Explained(
        DONE.to_owned(),
        Ok(Box::new(sample::explained())),
    ));
    assert_eq!(
        app.note.as_deref(),
        Some("The explanation is written: a shows it.")
    );
}

#[test]
fn the_pane_is_in_the_language_of_the_person_and_a_small_change_has_no_drawing() {
    use volee_proto::explain::State;
    let mut app = on_the_gateway(SMALL);
    keys(&mut app, "a");
    let mut view = sample::explained();
    view.language = "français".to_owned();
    let explanation = view.explanation.as_mut().unwrap();
    explanation.language_asked = "français".to_owned();
    explanation.flow = None;
    app.reply(Reply::Explained(
        DONE.to_owned(),
        Ok(Box::new(view.clone())),
    ));
    // One part touched and no link changed: nothing to draw.
    let mut parts = sample::parts();
    parts.parts.truncate(2);
    parts.links.clear();
    parts.touched = 1;
    app.reply(Reply::Parts(DONE.to_owned(), Ok(Box::new(parts))));
    let text = screen(&mut app, SMALL.0, SMALL.1);
    let said = volee_proto::said::Said::for_language(Some("français"));
    assert!(text.contains(&said.opinion()), "{text}");
    assert!(
        text.contains(&said.word("what").unwrap().to_uppercase()),
        "{text}"
    );
    assert!(text.contains(&said.hint("ask again")), "{text}");
    // The frame and the bottom line stay English.
    assert!(
        text.contains("esc back to the diff") && text.contains("a ask again"),
        "{text}"
    );
    assert!(text.contains("1/1"), "{text}");
    insta::assert_snapshot!("explain_french_small_change_100x30", text);

    // A change too large is said, and nothing can be asked.
    view.state = State::TooLarge;
    view.explanation = None;
    view.diff_bytes = 300 * 1024;
    app.reply(Reply::Explained(DONE.to_owned(), Ok(Box::new(view))));
    let text = screen(&mut app, SMALL.0, SMALL.1);
    let large = said.too_large(300, 250);
    assert!(text.contains(large.split(':').next().unwrap()), "{text}");
    assert_eq!(press(&mut app, KeyCode::Enter), None);
}

#[test]
fn what_is_not_committed_is_named_before_the_choices_and_nothing_is_promised_in_doubt() {
    use volee_proto::change::NotCommitted;
    let mut app = on_the_gateway(LARGE);
    app.review.tree.as_mut().unwrap().not_committed = NotCommitted {
        names: vec!["src/app.py".to_owned(), "notes.md".to_owned()],
        more: 0,
        stays: None,
    };
    keys(&mut app, "d");
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("2 files are edited and not committed: src/app.py and notes.md."),
        "{text}"
    );
    assert!(text.contains("what is not committed as it is"), "{text}");
    assert!(text.contains("The work leaves To review."), "{text}");
    insta::assert_snapshot!("review_end_not_committed_200x60", text);

    // The daemon cannot keep that state: the work will stay, and it is said before.
    keys(&mut app, "x");
    press(&mut app, KeyCode::Esc);
    app.review.tree.as_mut().unwrap().not_committed.stays =
        Some("git did not answer about the files that are not committed.".to_owned());
    keys(&mut app, "d");
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("The work stays in To review: git did not answer"),
        "{text}"
    );
    assert!(!text.contains("The work leaves To review"), "{text}");
}

#[test]
fn the_window_can_be_opened_on_the_explanation_and_nothing_is_asked_of_a_session() {
    let mut app = app();
    app.selected = Some(DONE.to_owned());
    let asked = app.open_review_explained(DONE);
    assert!(
        matches!(&asked, Some(Effect::Call(Call::ChangeTree(_)))),
        "{asked:?}"
    );
    assert!(app.review.explaining());
    // The change is read, then what the daemon holds of the explanation.
    let Some(Effect::Call(Call::ChangeTree(params))) = asked else {
        unreachable!()
    };
    let tree = Box::new(sample::tree());
    let next = app.reply(Reply::ChangeTree(params.session_id, Ok(tree)));
    assert!(matches!(&next, Some(Effect::Call(Call::Explain(session))) if session == DONE));
    assert_eq!(serve(&mut app, next), None);
    let text = screen(&mut app, SMALL.0, SMALL.1);
    let said = volee_proto::said::Said::for_language(Some("English"));
    assert!(text.contains(&said.none_yet()), "{text}");
    // esc goes back to the diff, which is then read.
    let file = press(&mut app, KeyCode::Esc);
    assert!(
        matches!(&file, Some(Effect::Call(Call::ChangeFile(_)))),
        "{file:?}"
    );
}

#[test]
fn a_work_that_came_back_opens_on_what_changed_since_the_approval() {
    let mut app = on_the_gateway(LARGE);
    // The summary comes after the whole change was read, and says it came back.
    app.review.summary = super::summary::Known::Waiting;
    let mut summary = sample::summary(DONE, app.now);
    summary.facts.approved = Some(Approved {
        approval: volee_proto::change::Approval {
            commit: "1a2b3c4d5e6f".to_owned(),
            ..Default::default()
        },
        since: Some(1),
        ..Approved::default()
    });
    let asked = app.reply(Reply::Summary(DONE.to_owned(), Ok(Box::new(summary))));
    let Some(Effect::Call(Call::ChangeTree(params))) = &asked else {
        panic!("{asked:?}");
    };
    assert_eq!(params.since.as_deref(), Some("1a2b3c4d5e6f"));
    serve(&mut app, asked);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(
        text.contains("shown: what changed since your approval · w the whole change"),
        "{text}"
    );
    // The file the summary advises to start with is not in what changed
    // since: it is not advised, and the size and the proof stay.
    assert!(text.contains("start with order_page.test.ts"), "{text}");
    let tree = app.review.tree.as_mut().unwrap();
    tree.files
        .retain(|file| !file.path.ends_with("order_page.test.ts"));
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(!text.contains("start with"), "{text}");
    assert!(text.contains("TO KNOW  volee checked: "), "{text}");
    // `w` gives the whole change, and it stays: nothing turns it back.
    let whole = press(&mut app, KeyCode::Char('w'));
    assert!(
        matches!(&whole, Some(Effect::Call(Call::ChangeTree(params))) if params.since.is_none())
    );
    serve(&mut app, whole);
    assert!(app.review.since.is_none());
    // With the whole change, the advice is back.
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(text.contains("start with order_page.test.ts"), "{text}");
}

#[test]
fn the_files_of_a_part_are_in_its_box_when_the_drawings_fit() {
    // A tall terminal: both drawings fit, so each part names its first files.
    let tall = (200, 90);
    let mut app = on_the_gateway(tall);
    keys(&mut app, "a");
    key(&mut app, KeyCode::Enter);
    let text = screen(&mut app, tall.0, tall.1);
    assert!(text.contains("┃ ~ src/gateway.ts       ┃"), "{text}");
    assert!(text.contains("→ src/stripe_client.ts"), "{text}");
    assert!(
        text.contains("+ − ~ → added, removed, changed, renamed"),
        "{text}"
    );
    // A word too long for a link is cut with a sign that says so.
    let mut long = on_the_gateway(tall);
    keys(&mut long, "a");
    let mut view = sample::explained();
    let flow = view.explanation.as_mut().unwrap().flow.as_mut().unwrap();
    flow.steps[0].verb = "asks for the refund of".to_owned();
    long.reply(Reply::Explained(DONE.to_owned(), Ok(Box::new(view))));
    let cut = screen(&mut long, tall.0, tall.1);
    assert!(cut.contains("│── asks for the r… ─▶│"), "{cut}");
    // A part is drawn with its files once; after that, its counts only.
    assert_eq!(text.matches("→ src/stripe_client.ts").count(), 1, "{text}");
    // At 200x60 they do not fit: the boxes keep the counts, the list has the files.
    let mut app = on_the_gateway(LARGE);
    keys(&mut app, "a");
    key(&mut app, KeyCode::Enter);
    let text = screen(&mut app, LARGE.0, LARGE.1);
    assert!(!text.contains("→ src/stripe_client.ts"), "{text}");
    assert!(text.contains("┃ 3 files  +21 −8        ┃"), "{text}");
    // The files of the change that are in no part have a box of their own:
    // a drawing said to be exact leaves nothing out.
    assert!(text.contains("┏━ outside packages ━━━━━┓"), "{text}");
    assert!(text.contains("┃ 2 files                ┃"), "{text}");
    // No box is a part the change does not touch: the legend does not say one.
    assert!(!text.contains("not touched"), "{text}");
}

#[test]
fn r_opens_the_asks_on_the_review_alone_and_nothing_leaves_before_enter() {
    let mut app = on_the_gateway(SMALL);
    let asked = press(&mut app, KeyCode::Char('r'));
    // Only what the daemon holds is read: no session is asked.
    assert!(matches!(&asked, Some(Effect::Call(Call::Explain(session))) if session == DONE));
    let view = Box::new(sample::not_explained());
    app.reply(Reply::Explained(DONE.to_owned(), Ok(view)));
    let text = screen(&mut app, SMALL.0, SMALL.1);
    let said = volee_proto::said::Said::for_language(Some("English"));
    let alone = said.ask(volee_proto::explain::Ask::Review);
    assert!(text.contains(&format!("▸ 3 {alone}")), "{text}");
    // `↵` asks for the review alone.
    let sent = press(&mut app, KeyCode::Enter);
    let Some(Effect::Call(Call::ExplainAsk(params))) = &sent else {
        panic!("{sent:?}");
    };
    assert_eq!(params.ask, volee_proto::explain::Ask::Review);
    // Over a written explanation, the same asks, and esc leaves them.
    let mut app = on_the_gateway(SMALL);
    press(&mut app, KeyCode::Char('r'));
    let view = Box::new(sample::explained());
    app.reply(Reply::Explained(DONE.to_owned(), Ok(view)));
    let text = screen(&mut app, SMALL.0, SMALL.1);
    assert!(text.contains(&format!("▸ 3 {alone}")), "{text}");
    press(&mut app, KeyCode::Esc);
    assert!(app.review.explaining());
    // The line of the window names the key, where there is room.
    let mut wide = on_the_gateway(LARGE);
    let text = screen(&mut wide, LARGE.0, LARGE.1);
    assert!(text.contains("r the AI review"), "{text}");
}
