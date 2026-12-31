//! The two lines the screen always has, at every size.

use volee_proto::questions::FeedbackCard;

use super::*;
use crate::fixture::{NOW, minutes, snapshot};
use crate::screen_tests::{app, screen};

const SIZES: [(u16, u16); 4] = [(280, 84), (200, 56), (120, 40), (80, 24)];

/// Three agents that wait, one that would like an opinion.
fn busy() -> App {
    let mut machine = snapshot();
    let ask = machine.decisions[0].clone();
    for (at, session) in ["web-checkout", "try-ratatui"].into_iter().enumerate() {
        let mut card = ask.clone();
        card.id = format!("more-{at}");
        card.session_id = session.to_owned();
        machine.decisions.push(card);
    }
    let mut app = app();
    app.take(machine);
    app.opinions = vec![FeedbackCard {
        id: 1,
        session_id: Some("docs-api".to_owned()),
        asked_by: "docs-api".to_owned(),
        text: "Is this wording clear?".to_owned(),
        look: None,
        answers: Vec::new(),
        about: Some("The wording".to_owned()),
        since: minutes(3),
        lost: None,
        typed: None,
    }];
    app
}

fn lines(app: &mut App, (width, height): (u16, u16)) -> Vec<String> {
    let text = screen(app, width, height);
    text.lines().map(str::to_owned).collect()
}

#[test]
fn the_top_line_names_who_waits_first_at_every_size() {
    for size in SIZES {
        let mut app = busy();
        let top = lines(&mut app, size)[0].clone();
        assert!(top.contains("◉ 3 wait for you"), "{size:?}: {top}");
        let (waiting, to_read) = app.column();
        assert!(top.contains(&app.title(waiting[0])), "{size:?}: {top}");
        // The second count is there at every size, beside the first, never added to it.
        let review = format!("✓ {} to review", to_read.len());
        assert!(top.contains(&review), "{size:?}: {top}");
        // Every one is named, or counted.
        let named = waiting.iter().filter(|a| top.contains(&app.title(a)));
        let named = named.count();
        if named < waiting.len() {
            let more = format!("+{}", waiting.len() - named);
            assert!(top.contains(&more), "{size:?}: {top}");
        }
        if size.0 >= 120 {
            assert!(top.contains('◐'), "{size:?}: {top}");
        }
        if size.0 >= 200 {
            let read = format!("✓ {} to review", to_read.len());
            assert!(top.contains(&read), "{size:?}: {top}");
            assert!(top.contains("at work"), "{size:?}: {top}");
        }
        for view in ["Messages", "Journal", "Worktrees", "Tree", "List"] {
            assert!(!top.contains(view), "{size:?}: {top}");
        }
    }
}

#[test]
fn the_bottom_line_teaches_the_windows_at_every_size() {
    for size in SIZES {
        let mut app = busy();
        let last = lines(&mut app, size).pop().unwrap();
        let queue = app.queue().len();
        let to_review = app.to_review().len();
        assert!(to_review > 0, "the scene has finished work");
        for words in [
            format!("M Messages {queue}"),
            format!("R To review {to_review}"),
            "␣ menu".to_owned(),
            "? keys".to_owned(),
            "q quit".to_owned(),
        ] {
            assert!(last.contains(&words), "{size:?}: {words}: {last}");
        }
    }
}

#[test]
fn what_the_two_lines_say_is_clicked_over_a_window_too() {
    for size in SIZES {
        for under in [None, Some(Drawer::Journal), Some(Drawer::Worktrees)] {
            let mut app = busy();
            screen(&mut app, size.0, size.1);
            if let Some(drawer) = under {
                app.open_drawer(drawer);
            }
            screen(&mut app, size.0, size.1);
            let first = app.column().0[0].session_id.clone();
            let press = Press::Request(first.clone());
            let on_top = |(at, _): &&(Rect, Press)| at.y == 0;
            let hits: Vec<_> = app.presses.iter().filter(on_top).cloned().collect();
            assert!(hits.iter().any(|(_, p)| *p == press), "{size:?} {under:?}");
            app.do_press(press);
            assert!(app.drawn(Drawer::Messages), "{size:?} {under:?}");
            assert_eq!(app.selected, Some(first), "{size:?} {under:?}");
        }
    }
}

#[test]
fn the_first_line_keeps_its_colors_under_a_window_and_the_rest_fades() {
    let area = Rect::new(0, 0, 200, 56);
    let drawn = |app: &mut App| {
        let mut buffer = Buffer::empty(area);
        crate::draw::draw(app, &mut buffer);
        buffer
    };
    let mut app = busy();
    let before = drawn(&mut app);
    app.open_drawer(Drawer::Journal);
    let after = drawn(&mut app);
    for x in 0..area.width {
        assert_eq!(before[(x, 0)], after[(x, 0)], "column {x}");
    }
    let rail = |b: &Buffer| b[(1, 2)].fg;
    assert_ne!(rail(&before), rail(&after));
}

#[test]
fn nobody_waits_is_said_with_what_is_next() {
    let mut quiet = snapshot();
    quiet.decisions.clear();
    for agent in &mut quiet.agents {
        agent.state = Some(volee_core::state::AgentState::Working);
        agent.waits_for_person = None;
        agent.finished = false;
    }
    let mut app = app();
    app.take(quiet);
    let top = lines(&mut app, (120, 40))[0].clone();
    assert!(top.contains("✓ nothing waits for you"), "{top}");
    app.lost();
    app.now = NOW + 60_000;
    let shown = lines(&mut app, (120, 40));
    assert!(shown[1].contains("daemon unreachable"), "{}", shown[1]);
}

#[test]
fn the_two_lines_at_every_size() {
    for size in SIZES {
        let mut app = busy();
        let shown = lines(&mut app, size);
        let said = format!("{}\n{}", shown[0], shown.last().unwrap());
        insta::assert_snapshot!(format!("bars_{}x{}", size.0, size.1), said);
    }
}

/// Every key goes to the diff: the last line gives none of the tree's.
#[test]
fn under_a_diff_the_last_line_gives_the_keys_of_the_diff() {
    let compared = act::diff::Compared {
        dir: "/code/shop".into(),
        base: "main".to_owned(),
        branch: Some("feat/checkout".to_owned()),
        name: "web-checkout".to_owned(),
    };
    for size in SIZES {
        for drawer in [None, Some(Drawer::Worktrees)] {
            let mut app = busy();
            if let Some(drawer) = drawer {
                app.open_drawer(drawer);
            }
            screen(&mut app, size.0, size.1);
            app.diff_asked(compared.clone(), act::diff::Installed::default());
            assert!(app.popup.is_some());
            let shown = lines(&mut app, size);
            let keys = shown.iter().filter(|line| line.contains("q closes it"));
            assert_eq!(keys.count(), 1, "{size:?}: its key is said once");
            // Under 100 columns, the popup covers the last line with its own frame.
            let covered = size.0 < 100;
            let last = shown.last().unwrap();
            assert_eq!(last.contains("q closes it"), covered, "{size:?}: {last}");
            assert!(last.contains("every key goes to"), "{size:?}: {last}");
            for tree in ["M Messages", "J Journal", "menu", "q quit", "back to"] {
                assert!(!last.contains(tree), "{size:?}: {tree}: {last}");
            }
            let over = |(at, _): &&(Rect, Press)| at.y == size.1 - 1;
            assert_eq!(app.presses.iter().filter(over).count(), 0, "{size:?}");
        }
    }
}
