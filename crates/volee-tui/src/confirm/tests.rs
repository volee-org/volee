//! Words typed where a letter opens a window, and its next letter says yes.

use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use volee_proto::act::{WorktreeList, WorktreeRow};
use volee_proto::again::Again;
use volee_proto::disk::{Build, TreeWeight};
use volee_proto::ui::{Place, Snapshot};

use crate::act::{GUARD_MS, Mode};
use crate::app::{App, Effect};
use crate::drawer::Drawer;
use crate::fixture::snapshot;
use crate::screen_tests::screen;

const MANY: usize = 60;

fn cut(name: &str) -> Again {
    Again {
        session_id: format!("s-{name}"),
        name: name.to_owned(),
        place: Place::Worker,
        mission: None,
        cwd: PathBuf::from("/w/shop"),
        ended_at: Some(1),
        how: "the machine stopped".to_owned(),
        hold: None,
    }
}

/// `many` worktrees that can go and have a build, and as many cut agents.
fn app(many: usize) -> App {
    let mut app = App::new("volee");
    app.now = 1_000_000;
    app.take(Snapshot {
        updated_at: Some(1),
        again: (0..many).map(|n| cut(&format!("cut-{n:02}"))).collect(),
        ..snapshot()
    });
    let path = |n| PathBuf::from(format!("/w/shop/old-{n:02}"));
    app.act.worktrees = WorktreeList {
        rows: (0..many)
            .map(|n| WorktreeRow {
                repo: "/w/shop".into(),
                repo_name: "shop".to_owned(),
                path: path(n),
                branch: Some(format!("old-{n:02}")),
                delivered: Some("merged into main".to_owned()),
                ..Default::default()
            })
            .collect(),
        ..WorktreeList::default()
    };
    app.act.worktrees_read = true;
    app.act.disk.trees = (0..many).map(|n| weight(path(n))).collect();
    app.put_drawer(Drawer::Worktrees);
    app.zone = crate::app::Zone::View;
    app.now += 10 * GUARD_MS;
    screen(&mut app, 100, 30);
    app
}

fn weight(path: PathBuf) -> TreeWeight {
    TreeWeight {
        path,
        builds: vec![Build {
            folder: "target".to_owned(),
            bytes: 1 << 30,
            capped: false,
        }],
        ..TreeWeight::default()
    }
}

/// Types `text`, a key every `pause` milliseconds, each drawn.
fn types(app: &mut App, text: &str, pause: i64) -> Vec<Effect> {
    let mut done = Vec::new();
    for c in text.chars() {
        done.extend(app.key(KeyEvent::from(KeyCode::Char(c))));
        screen(app, 100, 30);
        app.now += pause;
    }
    done
}

#[test]
fn a_word_typed_there_opens_a_window_and_says_yes_to_nothing() {
    for many in [2, MANY] {
        for word in ["Copy", "copy", "Friday", "friday", "Always", "Axle"] {
            for pause in [0, 40, 200, 400] {
                let mut app = app(many);
                assert_eq!(types(&mut app, word, pause), [], "{word} at {pause} ms");
            }
        }
    }
}

#[test]
fn a_yes_after_a_look_is_taken_at_once() {
    for (open, last) in [("C", 'y'), ("c", 'y'), ("Z", 'y'), ("Aa", 'y'), ("A", 'x')] {
        let mut app = app(2);
        assert_eq!(types(&mut app, open, GUARD_MS), [], "{open}");
        assert_eq!(types(&mut app, &last.to_string(), 0).len(), 1, "{open}");
    }
}

#[test]
fn what_is_longer_than_its_window_is_read_to_its_end_first() {
    for open in ["C", "Z", "Aa"] {
        let mut app = app(MANY);
        types(&mut app, open, GUARD_MS);
        assert_eq!(types(&mut app, "y", GUARD_MS), [], "{open}");
        let shown = screen(&mut app, 100, 30);
        assert!(shown.contains("more to read first"), "{open}: {shown}");
        // `j` goes down, and `G` to the end.
        let before = screen(&mut app, 100, 30);
        types(&mut app, "j", GUARD_MS);
        assert_ne!(screen(&mut app, 100, 30), before, "{open}");
        types(&mut app, "G", GUARD_MS);
        assert_eq!(types(&mut app, "y", 0).len(), 1, "{open}");
    }
}

/// Everywhere else it goes to the next one that waits (ADR 0071).
#[test]
fn n_is_no_answer_to_a_window_that_asks() {
    for open in ["C", "c", "Z", "z", "Aa"] {
        let mut app = app(2);
        types(&mut app, open, GUARD_MS);
        let (asks, drawer, agent) = (app.act.mode.clone(), app.drawer(), app.selected.clone());
        assert_ne!(asks, Mode::None, "{open}");
        assert_eq!(types(&mut app, "n", 0), [], "{open}");
        assert_eq!(app.act.mode, asks, "{open}: the window stays");
        let shown = screen(&mut app, 80, 24);
        assert!(shown.contains("y confirms, esc cancels"), "{open}: {shown}");
        assert_eq!((app.drawer(), &app.selected), (drawer, &agent), "{open}");
        assert_eq!(types(&mut app, "y", GUARD_MS), [], "{open}: right after it");
        assert_eq!(types(&mut app, "y", 0).len(), 1, "{open}");
    }
}

/// An agent is cut while the person is about to press `↵`.
#[test]
fn an_agent_that_comes_above_does_not_take_the_enter() {
    for code in [KeyCode::Enter, KeyCode::Char('x')] {
        let mut app = app(2);
        types(&mut app, "A", GUARD_MS);
        let mut next = app.snapshot.clone();
        next.again.insert(0, cut("new"));
        app.by_itself(|app| app.take(next));
        // The cursor stayed on its agent, so the key is taken.
        let effect = app.key(KeyEvent::from(code));
        assert!(format!("{effect:?}").contains("s-cut-00"), "{effect:?}");

        // The agent under the cursor left: the key was for it.
        let mut app = self::app(3);
        types(&mut app, "Aj", GUARD_MS);
        let mut next = app.snapshot.clone();
        next.again.remove(1);
        app.by_itself(|app| app.take(next));
        assert_eq!(app.key(KeyEvent::from(code)), None);
        app.now += GUARD_MS;
        // It is on the one that took its place, not on the first.
        let effect = app.key(KeyEvent::from(code));
        assert!(format!("{effect:?}").contains("s-cut-02"), "{effect:?}");
    }
}
