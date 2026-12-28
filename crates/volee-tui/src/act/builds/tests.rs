use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_proto::disk::DiskView;

use super::super::tests::{keys, worktree_row};
use super::super::{Call, Effect, Reply};
use super::*;
use crate::screen_tests::{app, screen};

fn weight(name: &str, builds: &[(&str, u64)]) -> TreeWeight {
    TreeWeight {
        path: worktree_row(name).path,
        bytes: 40_000_000 + builds.iter().map(|(_, bytes)| bytes).sum::<u64>(),
        capped: false,
        builds: builds
            .iter()
            .map(|&(folder, bytes)| Build {
                folder: folder.to_owned(),
                bytes,
                capped: false,
            })
            .collect(),
    }
}

/// Three worktrees: `busy` has an agent, `rust` and `web` have none.
fn weighed() -> App {
    let mut app = app();
    keys(&mut app, "W");
    let mut busy = worktree_row("busy");
    busy.agents = vec!["billing".to_owned()];
    let rows = vec![busy, worktree_row("rust"), worktree_row("web")];
    let asked = app.reply(Reply::Worktrees(volee_proto::act::WorktreeList {
        rows,
        ..volee_proto::act::WorktreeList::default()
    }));
    assert_eq!(asked, Some(Effect::Call(Call::Disk)), "then it weighs");
    app.reply(Reply::Disk(DiskView {
        free: Some(12_400_000_000),
        low: true,
        trees: vec![
            weight("busy", &[("target", 9_000_000_000)]),
            weight("rust", &[("target", 3_100_000_000)]),
            weight("web", &[("apps/web/.next", 512_000_000)]),
        ],
        weighing: false,
    }));
    app
}

#[test]
fn a_size_takes_four_columns() {
    let said: Vec<String> = [
        900_000,
        1_000_000,
        999_000_000,
        3_149_000_000,
        48_000_000_000,
    ]
    .map(short)
    .to_vec();
    assert_eq!(said, ["", "1M", "999M", "3.1G", "48G"]);
}

#[test]
fn builds_are_offered_only_where_no_agent_is() {
    let mut app = weighed();
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("12.4 GB free"), "{shown}");
    assert!(shown.contains("Z free room in 2"), "{shown}");
    keys(&mut app, "Z");
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("free at most 3.6 GB?"), "{shown}");
    assert!(
        shown.contains("apps/web/.next · at most 512.0 MB"),
        "{shown}"
    );
    assert!(!shown.contains("target · at most 9.0 GB"), "{shown}");
    app.now += 2_000;
    screen(&mut app, 100, 30);
    let folders = |effect: Option<Effect>| match effect {
        Some(Effect::Call(Call::Clean(one))) => one.folders,
        other => panic!("no build was asked for: {other:?}"),
    };
    let done = |ok, message: &str| Reply::Acted {
        title: "free room",
        acted: Acted {
            ok,
            message: message.to_owned(),
        },
    };
    // One at a time, the heaviest first.
    assert_eq!(folders(keys(&mut app, "y")), ["target"]);
    assert!(screen(&mut app, 190, 50).contains("removing the builds of 1 of 2"));
    let next = app.reply(done(false, "Kept: a build runs"));
    assert_eq!(folders(next), ["apps/web/.next"]);
    app.reply(done(true, "512.0 MB are free"));
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("a build runs") && shown.contains("512.0 MB are free"),
        "{shown}"
    );
    assert!(app.act.cleaning.is_none());
}

#[test]
fn quitting_in_the_middle_says_what_it_leaves() {
    for quit in ['q', 'c'] {
        let mut app = weighed();
        keys(&mut app, "Z");
        app.now += 2_000;
        screen(&mut app, 100, 30);
        keys(&mut app, "y");
        let press = |app: &mut App| {
            let mut key = KeyEvent::from(KeyCode::Char(quit));
            if quit == 'c' {
                key.modifiers = KeyModifiers::CONTROL;
            }
            app.key(key)
        };
        if quit == 'q' {
            // The first one closes Worktrees.
            assert_eq!(press(&mut app), None);
            app.now += 2_000;
            screen(&mut app, 100, 30);
        }
        assert_eq!(press(&mut app), None);
        let shown = screen(&mut app, 100, 30);
        assert!(
            shown.contains("1 worktree still to free of its builds"),
            "{shown}"
        );
        let mut two = app.clone();
        let left = &mut two.act.cleaning.as_mut().unwrap().left;
        left.push_back(left[0].clone());
        two.key(KeyEvent::from(KeyCode::Esc));
        assert_eq!(press(&mut two), None);
        let shown = screen(&mut two, 100, 30);
        assert!(
            shown.contains("2 worktrees still to free of their builds"),
            "{shown}"
        );
        // Another key stays, and the next quit says it again.
        app.key(KeyEvent::from(KeyCode::Esc));
        assert_eq!(press(&mut app), None);
        assert_eq!(press(&mut app), Some(Effect::Quit));
        // The last one was asked: the daemon ends it alone.
        app.act.cleaning = None;
        app.act.leaving = false;
        assert_eq!(press(&mut app), Some(Effect::Quit));
    }
}

#[test]
fn an_agent_keeps_the_builds_of_its_worktree() {
    let mut app = weighed();
    let busy = app.act.worktrees.rows[0].clone();
    assert_eq!(
        app.why_not_cleaned(&busy).unwrap(),
        "Not while billing is in it: its builds are in use."
    );
    let main = WorktreeRow {
        main: true,
        agents: Vec::new(),
        ..busy
    };
    assert!(
        app.why_not_cleaned(&main)
            .unwrap()
            .contains("main checkout")
    );
    keys(&mut app, "Z");
    assert_eq!(keys(&mut app, "\u{1b}"), None);
}

#[test]
fn a_disk_nearly_full_is_said_on_every_view() {
    let mut app = app();
    app.snapshot.disk_low = Some(12);
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        for view in ["", "v", "M", "J", "W"] {
            keys(&mut app, view);
            let shown = screen(&mut app, width, height);
            assert!(shown.contains("only 12 GB free"), "{view} {width}\n{shown}");
        }
    }
}

/// The sound is off for a mistake in a file: the person would not know.
#[test]
fn a_sound_setting_that_cannot_be_read_is_said_on_every_view() {
    let mut app = app();
    let words = "sound.json: \"quiet_hours\" unreadable, no sound";
    app.snapshot.unreadable = Some(words.to_owned());
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        for view in ["", "v", "M", "J", "W"] {
            keys(&mut app, view);
            let shown = screen(&mut app, width, height);
            assert!(shown.contains(words), "{view} {width}\n{shown}");
        }
    }
}
