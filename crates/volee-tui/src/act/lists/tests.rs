use std::collections::BTreeSet;

use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use volee_proto::act::{JournalLine, WorktreeList, WorktreeRow};
use volee_proto::disk::{Build, DiskView, TreeWeight};

use super::super::tests::{keys, worktree_row};
use super::super::{Call, GUARD_MS, Reply};
use super::*;
use crate::drawer::Shape;
use crate::screen_tests::{app, screen};

const SIZES: [(u16, u16); 4] = [(280, 84), (200, 56), (120, 40), (80, 24)];

fn done(id: i64, ago: i64, kind: &str, branch: &str, message: &str) -> JournalLine {
    JournalLine {
        id,
        at: app().now - ago * 60_000,
        repo: "/home/you/work/shop-web".to_owned(),
        branch: branch.to_owned(),
        kind: kind.to_owned(),
        ok: kind != "fix",
        automatic: kind == "answer",
        message: message.to_owned(),
    }
}

/// Forty entries, the newest first; every fourth one failed.
fn entries() -> Vec<JournalLine> {
    let kinds = ["merge", "answer", "tidy", "fix"];
    (0..40)
        .map(|n| {
            let kind = kinds[usize::try_from(n).unwrap() % 4];
            let branch = format!("feat/checkout-with-a-rather-long-name-{n}");
            let message = format!(
                "Entry {n}: the work was read whole, then its commits went into main, one after \
                 the other, and the branch stays until the mission is closed.\nSecond line of {n}."
            );
            done(100 - n, n * 7, kind, &branch, &message)
        })
        .collect()
}

fn trees(many: usize) -> Vec<WorktreeRow> {
    (0..many)
        .map(|n| {
            let name = format!("work-{n}");
            let kept = (n % 3 == 1).then(|| "uncommitted changes in 3 files".to_owned());
            WorktreeRow {
                delivered: kept.is_none().then(|| "merged into main".to_owned()),
                kept_because: kept,
                mission: (n % 2 == 0).then(|| "checkout".to_owned()),
                agents: vec![format!("agent-{n}")],
                ahead: u32::from(n == 1),
                ..worktree_row(&name)
            }
        })
        .collect()
}

fn list(rows: Vec<WorktreeRow>) -> Reply {
    Reply::Worktrees(WorktreeList {
        rows,
        ..WorktreeList::default()
    })
}

/// The window open on what it lists.
fn on(drawer: Drawer) -> App {
    let mut app = app();
    keys(&mut app, &drawer.key().to_string());
    match drawer {
        Drawer::Journal => app.reply(Reply::Journal(entries())),
        _ => app.reply(list(trees(12))),
    };
    app
}

fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(code.into())
}

fn control(app: &mut App, c: char) {
    app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
}

const BOTH: [Drawer; 2] = [Drawer::Journal, Drawer::Worktrees];

/// What the tree has: what a window gives back.
fn there(app: &App) -> impl PartialEq + std::fmt::Debug + use<> {
    (
        app.selected.clone(),
        app.zone,
        app.filter.clone(),
        app.shape,
        app.zoom.on.clone(),
    )
}

#[test]
fn the_tree_comes_back_as_it_was_whatever_was_done_in_the_window() {
    for shape in [Shape::Tree, Shape::List] {
        for drawer in BOTH {
            for typed in ["", "jj", "G", "/work\n", "/zzz", "\n", "\nj"] {
                let mut app = app();
                app.put_shape(shape);
                app.selected = Some("web-checkout".to_owned());
                let before = there(&app);
                let opens = drawer.key();
                keys(&mut app, &opens.to_string());
                app.reply(Reply::Journal(entries()));
                app.reply(list(trees(12)));
                for c in typed.chars() {
                    let code = if c == '\n' {
                        KeyCode::Enter
                    } else {
                        KeyCode::Char(c)
                    };
                    press(&mut app, code);
                }
                // `esc` leaves the word, then the line, then the window.
                for _ in 0..3 {
                    if app.drawer().is_some() {
                        press(&mut app, KeyCode::Esc);
                    }
                }
                assert_eq!(app.drawer(), None, "{drawer:?} {typed:?}");
                assert_eq!(app.act.mode, Mode::None, "{drawer:?} {typed:?}");
                assert_eq!(there(&app), before, "{drawer:?} {typed:?}");
            }
        }
    }
}

#[test]
fn the_line_and_the_word_are_found_again() {
    for drawer in BOTH {
        let mut app = on(drawer);
        keys(&mut app, "/1");
        press(&mut app, KeyCode::Enter);
        keys(&mut app, "jj");
        let (at, word) = (app.list_at(), app.list_word().to_owned());
        assert_eq!((at, word.as_str()), (2, "1"), "{drawer:?}");
        let opens = drawer.key().to_string();
        keys(&mut app, &opens);
        assert_eq!(app.drawer(), None);
        // The other one opens on its own line, with its own word.
        let other = BOTH.into_iter().find(|other| *other != drawer).unwrap();
        keys(&mut app, &other.key().to_string());
        assert_eq!((app.list_at(), app.list_word()), (0, ""));
        keys(&mut app, &opens);
        assert_eq!((app.list_at(), app.list_word()), (2, "1"), "{drawer:?}");
    }
}

#[test]
fn the_cursor_stays_on_its_entry_when_others_come_above() {
    let mut app = on(Drawer::Journal);
    keys(&mut app, "jjj");
    let on = app.act.lists.journal.on;
    assert_eq!(on, Some(97));
    let mut more = entries();
    more.insert(0, done(101, 0, "merge", "new", "New."));
    app.reply(Reply::Journal(more));
    assert_eq!((app.list_at(), app.act.lists.journal.on), (4, on));
}

#[test]
fn the_keys_move_as_everywhere() {
    for drawer in BOTH {
        let mut app = on(drawer);
        screen(&mut app, 120, 40);
        let last = app.list_len() - 1;
        assert!(last > 8, "{drawer:?}");
        keys(&mut app, "G");
        assert_eq!(app.list_at(), last);
        keys(&mut app, "k");
        assert_eq!(app.list_at(), last - 1);
        keys(&mut app, "g");
        assert_eq!(app.list_at(), 0);
        control(&mut app, 'd');
        let half = app.list_at();
        assert!(half > 1, "{drawer:?}: {half}");
        control(&mut app, 'u');
        assert_eq!(app.list_at(), 0);
    }
}

#[test]
fn every_letter_is_text_while_the_word_is_typed() {
    for drawer in BOTH {
        let mut app = on(drawer);
        let agent = app.selected.clone();
        keys(&mut app, "/MJWnNqucCzZ?gG 1");
        assert_eq!(app.list_word(), "MJWnNqucCzZ?gG 1", "{drawer:?}");
        assert!(app.drawn(drawer) && app.writes());
        assert_eq!((&app.overlay, &app.selected), (&None, &agent));
        let shown = screen(&mut app, 120, 40);
        assert!(shown.contains("Nothing here has"), "{shown}");
        assert!(shown.contains("esc as it was"), "{shown}");
        control(&mut app, 'u');
        app.paste("work\n");
        assert_eq!(app.list_word(), "work");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.list_word(), "wor");
        // Another word, given up: the one that was kept is there.
        press(&mut app, KeyCode::Enter);
        keys(&mut app, "/x");
        press(&mut app, KeyCode::Esc);
        assert_eq!((app.list_word(), app.drawer()), ("wor", Some(drawer)));
    }
}

#[test]
fn a_word_starts_on_the_first_line_that_has_it_and_giving_it_up_goes_back() {
    let mut app = on(Drawer::Journal);
    keys(&mut app, "jjjjj");
    keys(&mut app, "/failed");
    assert_eq!(app.list_at(), 0);
    assert!(app.journal_lines().iter().all(|entry| !entry.ok));
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.list_at(), 5);
}

#[test]
fn what_removes_all_removes_only_what_the_word_shows() {
    let mut app = on(Drawer::Worktrees);
    let all = app.can_go().len();
    keys(&mut app, "/work-3");
    press(&mut app, KeyCode::Enter);
    assert!(all > 1 && app.can_go().len() == 1, "{all}");
    let shown = screen(&mut app, 200, 56);
    assert!(shown.contains("C remove the one that can go"), "{shown}");
    keys(&mut app, "C");
    assert!(matches!(&app.act.mode, Mode::TidyAll { go, .. } if go.len() == 1));
}

#[test]
fn nothing_is_read_while_a_window_is_closed() {
    let mut app = app();
    let read = Some(Effect::Call(Call::Worktrees));
    assert_eq!(keys(&mut app, "W"), read);
    assert_eq!(keys(&mut app, "W"), None);
    // The reading it had asked for ends: nothing is weighed.
    assert_eq!(app.reply(list(trees(2))), None);
    assert_eq!(app.refresh(), None);
    let mut moved = app.snapshot.clone();
    moved.agents[0].branch = Some("elsewhere".to_owned());
    assert_eq!(app.take(moved), None);
    assert_eq!(keys(&mut app, "W"), read);
    assert_eq!(
        app.reply(list(trees(2))),
        Some(Effect::Call(Call::Disk)),
        "then it weighs"
    );
    assert_eq!(keys(&mut app, "J"), Some(Effect::Call(Call::Journal)));
    assert_eq!(app.refresh(), Some(Effect::Call(Call::Journal)));
    keys(&mut app, "J");
    assert_eq!(app.refresh(), None);
}

#[test]
fn a_line_opens_in_full_and_closes_on_the_list() {
    let mut app = on(Drawer::Journal);
    keys(&mut app, "j");
    press(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, 80, 24);
    for said in ["lead · answer · shop-web", "Second line of 1.", "7 min ago"] {
        assert!(shown.contains(said), "{said}: {shown}");
    }
    keys(&mut app, "q");
    assert_eq!((app.drawer(), app.list_at()), (Some(Drawer::Journal), 1));

    let mut app = on(Drawer::Worktrees);
    press(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, 120, 40);
    for said in ["/w/shop-work-0", "in it: agent-0", "mission checkout"] {
        assert!(shown.contains(said), "{said}: {shown}");
    }
    assert!(shown.contains("c remove"), "{shown}");
    app.now += GUARD_MS;
    keys(&mut app, "c");
    assert!(matches!(&app.act.mode, Mode::Tidy { path, .. } if path.ends_with("shop-work-0")));
}

#[test]
fn an_open_worktree_that_leaves_the_list_closes_and_its_key_acts_on_no_other() {
    let mut app = on(Drawer::Worktrees);
    press(&mut app, KeyCode::Enter);
    app.now += 5_000;
    let mut rows = trees(12);
    rows.remove(0);
    app.by_itself(|app| app.reply(list(rows)));
    assert_eq!(app.act.mode, Mode::None);
    assert!(app.guarded());
    assert_eq!(keys(&mut app, "c"), None);
    assert_eq!(app.act.mode, Mode::None);
}

#[test]
fn the_builds_of_all_ask_first_and_no_project_is_ignored() {
    let mut app = on(Drawer::Worktrees);
    let mut rows = trees(4);
    for row in &mut rows {
        row.agents.clear();
    }
    app.reply(list(rows.clone()));
    let weigh = |row: &WorktreeRow| TreeWeight {
        path: row.path.clone(),
        bytes: 3_000_000_000,
        capped: false,
        builds: vec![Build {
            folder: "target".to_owned(),
            bytes: 2_000_000_000,
            capped: false,
        }],
    };
    app.reply(Reply::Disk(DiskView {
        trees: rows.iter().map(weigh).collect(),
        ..DiskView::default()
    }));
    app.now += 5_000;
    for (typed, of, size) in [
        ("Z", "4 build folders of 4 worktrees", "8.0 GB"),
        ("z", "1 build folder of shop work-0", "2.0 GB"),
    ] {
        let mut app = app.clone();
        assert_eq!(keys(&mut app, typed), None, "it asks");
        assert!(matches!(app.act.mode, Mode::Clean(_)), "{typed}");
        let shown = screen(&mut app, 120, 40);
        for said in [of, size, "The code, the commits and the branches stay."] {
            assert!(shown.contains(said), "{typed} {said}: {shown}");
        }
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            (&app.act.mode, app.drawer()),
            (&Mode::None, Some(Drawer::Worktrees))
        );
    }
    // With nothing to remove, it says so and asks nothing of a project.
    let mut app = on(Drawer::Worktrees);
    assert_eq!(keys(&mut app, "Z"), None);
    assert_eq!(app.act.mode, Mode::None);
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("has builds to remove"), "{shown}");
}

/// The keys on the bottom border of the window.
fn border(shown: &str) -> Vec<String> {
    let line = shown.lines().rev().find(|line| line.contains('╚')).unwrap();
    let (_, line) = line.split_once('╚').unwrap();
    let line = line.split('╝').next().unwrap();
    let keys = line.trim_matches('═').trim();
    let keys = keys.split("   ").filter(|key| !key.is_empty());
    keys.map(str::to_owned).collect()
}

#[test]
fn no_key_of_the_border_has_two_meanings_and_each_one_acts() {
    let mut seen = BTreeSet::new();
    for drawer in BOTH {
        for (width, height) in SIZES {
            let mut app = on(drawer);
            for row in 0..app.list_len() {
                app.list_to(row);
                let shown = screen(&mut app, width, height);
                let mut letters: Vec<String> = Vec::new();
                for key in border(&shown) {
                    letters.push(key.split(' ').next().unwrap().to_owned());
                    seen.insert(key.clone());
                }
                let all = letters.len();
                letters.sort_unstable();
                letters.dedup();
                assert_eq!(all, letters.len(), "{drawer:?}: {shown}");
                for letter in letters.iter().filter(|letter| letter.len() == 1) {
                    let mut app = app.clone();
                    app.now += 5_000;
                    app.note = None;
                    app.act.settings.editors = Vec::new();
                    keys(&mut app, letter);
                    assert_eq!(app.note, None, "{drawer:?} {letter} is refused");
                }
            }
        }
    }
    assert!(
        seen.contains("c remove") && seen.contains("/ filter"),
        "{seen:?}"
    );
}

#[test]
fn a_list_under_another_window_offers_no_key() {
    for drawer in BOTH {
        let mut app = on(drawer);
        press(&mut app, KeyCode::Enter);
        assert!(matches!(app.act.mode, Mode::Entry(_)), "{drawer:?}");
        let shown = screen(&mut app, 80, 24);
        assert_eq!(border(&shown), Vec::<String>::new(), "{shown}");
    }
}

#[test]
fn a_click_chooses_a_line_and_a_second_one_opens_it() {
    for drawer in BOTH {
        let mut app = on(drawer);
        screen(&mut app, 120, 40);
        let mut rows = app.presses.iter().filter_map(|(area, press)| match press {
            Press::Row(2) => Some(*area),
            _ => None,
        });
        let row = rows.next_back().unwrap();
        let click = |app: &mut App| {
            app.mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: row.x + 4,
                row: row.y,
                modifiers: KeyModifiers::NONE,
            });
        };
        click(&mut app);
        assert_eq!((app.list_at(), &app.act.mode), (2, &Mode::None));
        screen(&mut app, 120, 40);
        click(&mut app);
        assert!(matches!(app.act.mode, Mode::Entry(_)), "{drawer:?}");
    }
}

#[test]
fn a_click_beside_ends_the_word_with_the_window() {
    let mut app = on(Drawer::Journal);
    keys(&mut app, "/mer");
    app.do_press(Press::Close);
    assert_eq!((app.drawer(), &app.act.mode), (None, &Mode::None));
    let agent = app.selected.clone();
    keys(&mut app, "J");
    assert_eq!((app.list_word(), app.selected.clone()), ("mer", agent));
}

#[test]
fn the_wheel_moves_the_list_and_not_the_agent_under_it() {
    let mut app = on(Drawer::Journal);
    let agent = app.selected.clone();
    app.mouse(MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 40,
        row: 10,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!((app.list_at(), &app.selected), (3, &agent));
    // At its end, nor under another window, does it reach the tree.
    keys(&mut app, "G");
    assert!(app.list_wheel(true));
    keys(&mut app, "?");
    assert!(app.list_wheel(true));
    assert_eq!(app.selected, agent);
}

#[test]
fn a_list_scrolls_only_when_its_cursor_would_leave_and_says_what_is_out_of_sight() {
    let line = |row| ((String::new(), fg(theme::DIM)), row);
    let lines: Vec<Row> = [
        None,
        Some(0),
        Some(1),
        None,
        None,
        Some(2),
        Some(3),
        Some(4),
    ]
    .map(line)
    .to_vec();
    assert_eq!(follow(&lines, 1, 0, 4), 0);
    assert_eq!(follow(&lines, 5, 0, 4), 2, "just enough");
    assert_eq!(follow(&lines, 5, 3, 4), 3, "it was there");
    assert_eq!(follow(&lines, 5, 4, 4), 3, "with its headings");
    assert_eq!(follow(&lines, 7, 0, 1), 7);
    assert_eq!(follow(&[], 0, 3, 4), 0);

    let mut app = on(Drawer::Journal);
    let shown = screen(&mut app, 80, 24);
    assert!(
        shown.contains("40 entries") && shown.contains("▾ "),
        "{shown}"
    );
    keys(&mut app, "G");
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("▴ ") && !shown.contains("▾ "), "{shown}");
}

#[test]
fn both_lists_at_every_size() {
    for (width, height) in SIZES {
        for drawer in BOTH {
            let mut app = on(drawer);
            keys(&mut app, "jj");
            let name = drawer.name().to_lowercase();
            let shown = screen(&mut app, width, height);
            insta::assert_snapshot!(format!("{name}_{width}x{height}"), shown);
            press(&mut app, KeyCode::Enter);
            let shown = screen(&mut app, width, height);
            insta::assert_snapshot!(format!("{name}_entry_{width}x{height}"), shown);
        }
    }
}
