//! The window as a person uses it: what opens it, its keys, what it asks of the
//! daemon, and how it looks at three sizes. Every output here is made up.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_proto::output::{Line, NoOutput, Output, Place, Reading, TailOf, Tails};
use volee_proto::ui::{Drone, DroneSource, How};

use super::{PACE_MS, TAILS_MS, listed, no_output, state, wrote};
use crate::act::Call;
use crate::app::{App, Effect, Overlay};
use crate::fixture::NOW;
use crate::screen_tests::{app, screen};

const SIZES: [(u16, u16); 3] = [(190, 50), (120, 40), (80, 24)];

fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

/// The agent of the fixture that launched something.
fn launcher(app: &App) -> String {
    let has = |agent: &&volee_proto::ui::UiAgent| agent.drones.iter().any(|d| d.id == "c1");
    let agent = app.snapshot.agents.iter().find(has).unwrap();
    agent.session_id.clone()
}

/// The window open on the command of the fixture that runs.
fn opened() -> App {
    let mut app = app();
    app.selected = Some(launcher(&app));
    let asked = key(&mut app, KeyCode::Char('O'));
    assert_eq!(app.overlay, Some(Overlay::Output));
    assert!(
        matches!(asked, Some(Effect::Call(Call::Output(_)))),
        "{asked:?}"
    );
    while app.output.id != "c1" {
        key(&mut app, KeyCode::Tab);
    }
    app
}

fn lines(range: std::ops::Range<usize>) -> Vec<Line> {
    range
        .map(|n| Line {
            text: format!("test orders::case_{n:03} ... ok"),
            cut: false,
        })
        .collect()
}

fn read(lines: Vec<Line>, at: u64) -> Output {
    Output {
        command: Some("cargo test --workspace --locked -- --nocapture".to_owned()),
        lines,
        wrote_at: Some(NOW - 3_000),
        next: Some(Place {
            at,
            file: "1:2".to_owned(),
            in_line: false,
        }),
        ..Output::default()
    }
}

fn answer(app: &mut App, read: Output) {
    let (session, id) = (app.output.session.clone(), app.output.id.clone());
    app.output_read(&session, &id, Ok(read));
}

#[test]
fn the_window_at_three_sizes() {
    for (width, height) in SIZES {
        let mut app = opened();
        insta::assert_snapshot!(
            format!("output_reading_{width}x{height}"),
            screen(&mut app, width, height)
        );
        answer(&mut app, read(lines(0..80), 10));
        insta::assert_snapshot!(
            format!("output_{width}x{height}"),
            screen(&mut app, width, height)
        );
        // Gone up: nothing moves, and what arrives is counted.
        key(&mut app, KeyCode::Up);
        key(&mut app, KeyCode::Up);
        answer(&mut app, read(lines(80..92), 20));
        insta::assert_snapshot!(
            format!("output_up_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}

#[test]
fn what_cannot_be_read_says_which_case_it_is_at_three_sizes() {
    for (width, height) in SIZES {
        let mut app = opened();
        let none = Output {
            command: Some("nohup ./serve.sh > /dev/null &".to_owned()),
            none: Some(NoOutput::ThrownAway),
            runs: Some(true),
            ..Output::default()
        };
        answer(&mut app, none);
        insta::assert_snapshot!(
            format!("output_none_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}

#[test]
fn the_text_follows_its_end_until_the_person_goes_up_and_g_goes_back() {
    let mut app = opened();
    answer(&mut app, read(lines(0..200), 10));
    let shown = screen(&mut app, 120, 40);
    assert!(
        shown.contains("case_199") && shown.contains("follows the end"),
        "{shown}"
    );
    key(&mut app, KeyCode::Up);
    let before = screen(&mut app, 120, 40);
    assert!(
        !before.contains("case_199") && before.contains("case_198"),
        "{before}"
    );
    answer(&mut app, read(lines(200..203), 20));
    let after = screen(&mut app, 120, 40);
    assert!(after.contains("↓ 3 new lines"), "{after}");
    let text = |screen: &str| -> Vec<String> {
        let rows = screen.lines().filter(|row| row.contains("case_"));
        rows.map(str::to_owned).collect()
    };
    assert_eq!(text(&before), text(&after));
    key(&mut app, KeyCode::Char('G'));
    let back = screen(&mut app, 120, 40);
    assert!(
        back.contains("case_202") && back.contains("follows the end"),
        "{back}"
    );
    // Going down to the end follows again too.
    key(&mut app, KeyCode::Up);
    key(&mut app, KeyCode::Down);
    assert!(screen(&mut app, 120, 40).contains("follows the end"));
    key(&mut app, KeyCode::Char('g'));
    assert!(screen(&mut app, 120, 40).contains("case_000"));
}

#[test]
fn the_daemon_is_asked_twice_a_second_one_reading_at_a_time_and_only_while_open() {
    let mut app = opened();
    // The first one is on its way.
    assert_eq!(app.next_output(), None);
    answer(&mut app, read(lines(0..3), 10));
    assert_eq!(app.next_output(), None, "too soon");
    app.now += PACE_MS;
    let Some(Effect::Call(Call::Output(asked))) = app.next_output() else {
        panic!("a reading is due");
    };
    assert_eq!(asked.id, "c1");
    assert_eq!(asked.from.map(|from| from.at), Some(10));
    // More to read at once: asked without waiting.
    let more = Output {
        more: true,
        ..read(lines(3..4), 20)
    };
    answer(&mut app, more);
    assert!(app.next_output().is_some());
    answer(&mut app, read(Vec::new(), 30));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.overlay, None);
    app.now += 10 * PACE_MS;
    assert_eq!(app.next_output(), None);
}

#[test]
fn an_answer_about_another_one_is_dropped_and_a_file_read_again_starts_over() {
    let mut app = opened();
    let session = app.output.session.clone();
    app.output_read(&session, "another", Ok(read(lines(0..5), 10)));
    assert!(!screen(&mut app, 120, 40).contains("case_"));
    answer(&mut app, read(lines(0..5), 10));
    let again = Output {
        again: true,
        ..read(lines(40..42), 5)
    };
    answer(&mut app, again);
    let shown = screen(&mut app, 120, 40);
    assert!(
        shown.contains("case_041") && !shown.contains("case_004"),
        "{shown}"
    );
}

#[test]
fn an_older_daemon_is_said_and_the_window_is_not_empty() {
    let mut app = opened();
    let (session, id) = (app.output.session.clone(), app.output.id.clone());
    app.output_read(&session, &id, Err(volee_proto::rpc::older_daemon()));
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("older than this volee"), "{shown}");
    assert!(shown.contains("cargo test"), "{shown}");
}

#[test]
fn an_agent_that_launched_nothing_says_so_and_opens_nothing() {
    let mut app = app();
    let alone = app
        .snapshot
        .agents
        .iter()
        .find(|agent| agent.drones.is_empty());
    app.selected = Some(alone.unwrap().session_id.clone());
    assert_eq!(key(&mut app, KeyCode::Char('O')), None);
    assert_eq!(app.overlay, None);
    assert!(screen(&mut app, 120, 40).contains("launched nothing"));
}

#[test]
fn tab_goes_round_and_esc_gives_the_screen_back_as_it_was() {
    let mut app = app();
    app.selected = Some(launcher(&app));
    let before = screen(&mut app, 120, 40);
    key(&mut app, KeyCode::Char('O'));
    let first = app.output.id.clone();
    let count = listed(app.agent(&app.output.session).unwrap()).len();
    for _ in 0..count {
        key(&mut app, KeyCode::Tab);
    }
    assert_eq!(app.output.id, first);
    key(&mut app, KeyCode::BackTab);
    assert_ne!(app.output.id, first);
    key(&mut app, KeyCode::Esc);
    assert_eq!(screen(&mut app, 120, 40), before);
}

#[test]
fn no_key_of_the_window_asks_anything_but_a_reading() {
    let keys = "abcdefghijklmnoprstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 !$%&/()=?+-.,;:";
    for c in keys.chars() {
        let mut app = opened();
        answer(&mut app, read(lines(0..5), 10));
        let asked = key(&mut app, KeyCode::Char(c));
        let reads = matches!(asked, None | Some(Effect::Call(Call::Output(_))));
        // `o` goes to the conversation, which only shows.
        assert!(reads || c == 'o', "{c}: {asked:?}");
    }
}

fn drone(source: DroneSource) -> Drone {
    Drone {
        id: "d".to_owned(),
        source,
        started_at: NOW - 180_000,
        ..Drone::default()
    }
}

#[test]
fn it_opens_on_a_failure_not_taken_up_then_on_what_runs() {
    let mut app = app();
    let session = launcher(&app);
    app.selected = Some(session.clone());
    key(&mut app, KeyCode::Char('O'));
    let first = app.output_drone().unwrap();
    assert_eq!(first.ended_at, None, "nothing failed: the first that runs");
    key(&mut app, KeyCode::Esc);
    let failed = Drone {
        id: "failed".to_owned(),
        ended_at: Some(NOW - 1_000),
        how: Some(How::Failed),
        stays: true,
        ..drone(DroneSource::Command)
    };
    let agent = app
        .snapshot
        .agents
        .iter_mut()
        .find(|a| a.session_id == session);
    agent.unwrap().drones.push(failed);
    key(&mut app, KeyCode::Char('O'));
    assert_eq!(app.output.id, "failed");
}

#[test]
fn the_state_is_said_in_plain_words_and_never_done_when_nobody_knows() {
    let running = drone(DroneSource::Command);
    assert_eq!(state(NOW, &running), "runs, for 3 min");
    let ended = |how| Drone {
        ended_at: Some(NOW - 20_000),
        how: Some(how),
        code: (how == How::Failed).then_some(2),
        ..drone(DroneSource::Command)
    };
    assert_eq!(state(NOW, &ended(How::Done)), "done, 20 s ago");
    assert_eq!(state(NOW, &ended(How::Failed)), "failed, exit 2, 20 s ago");
    assert_eq!(state(NOW, &ended(How::Stopped)), "stopped, 20 s ago");
    let unknown = state(NOW, &ended(How::Unknown));
    assert_eq!(unknown, "ended 20 s ago, volee does not know how");
}

#[test]
fn when_it_last_wrote_is_a_fact() {
    assert_eq!(
        wrote(NOW, Some(NOW - 3_000), true).unwrap(),
        "last line 3 s ago"
    );
    let quiet = wrote(NOW, Some(NOW - 360_000), true).unwrap();
    assert_eq!(quiet, "nothing written for 6 min");
    assert!(!quiet.contains("hang"));
    assert_eq!(
        wrote(NOW, Some(NOW - 360_000), false).unwrap(),
        "last wrote 6 min ago"
    );
    assert_eq!(wrote(NOW, None, true), None);
}

#[test]
fn every_case_without_an_output_has_its_words() {
    let all = [
        NoOutput::Unlisted,
        NoOutput::Subagent,
        NoOutput::Monitor,
        NoOutput::ThrownAway,
        NoOutput::Pipe,
        NoOutput::Removed,
        NoOutput::NotAFile,
        NoOutput::Refused,
        NoOutput::Gone,
        NoOutput::NoPath,
        NoOutput::Unknown,
        NoOutput::Unreadable,
        NoOutput::Other,
    ];
    let mut seen = std::collections::HashSet::new();
    for why in all {
        let said = no_output(why, None, None);
        assert!(
            seen.insert(said[0].clone()),
            "{why:?} says what another says"
        );
        let runs = no_output(why, Some(true), None);
        assert!(runs.last().unwrap().contains("does run"), "{why:?}");
    }
    let gone = no_output(NoOutput::Unknown, Some(false), None);
    assert!(gone[0].contains("process is gone"));
    let monitor = Drone {
        last: Some("compiling".to_owned()),
        ..drone(DroneSource::Monitor)
    };
    let said = no_output(NoOutput::Monitor, None, Some(&monitor));
    assert!(said[1].ends_with("compiling"));
}

#[test]
fn what_is_not_text_is_said_to_be_so() {
    let mut app = opened();
    let binary = Output {
        reading: Reading::NotText,
        ..read(Vec::new(), 10)
    };
    answer(&mut app, binary);
    assert!(screen(&mut app, 120, 40).contains("not text"));
}

// ---- the last lines, in the zoom ----------------------------------------------

/// The zoom on the agent of the fixture that launched something.
fn zoomed() -> App {
    let mut app = app();
    let on = launcher(&app);
    app.selected = Some(on.clone());
    app.zoom.on = vec![on];
    app
}

fn tails(app: &App) -> Tails {
    Tails {
        items: vec![TailOf {
            session: launcher(app),
            id: "c1".to_owned(),
            lines: lines(7..10),
            wrote_at: Some(NOW - 4_000),
            none: None,
        }],
    }
}

#[test]
fn the_zoom_says_the_last_lines_of_what_runs_at_three_sizes() {
    for (width, height) in SIZES {
        let mut app = zoomed();
        let read = tails(&app);
        app.tails_read(Ok(read));
        let drawn = screen(&mut app, width, height);
        if height >= 40 {
            assert!(drawn.contains("LAST LINES"), "{drawn}");
        }
        insta::assert_snapshot!(format!("zoom_last_lines_{width}x{height}"), drawn);
    }
}

#[test]
fn the_last_lines_are_asked_once_a_second_and_only_while_the_zoom_is_in_sight() {
    let mut app = app();
    assert_eq!(app.next_tails(), None, "no zoom, nothing is asked");
    assert_eq!(app.tails_wake(), None);

    let mut app = zoomed();
    let Some(Effect::Call(Call::Tails(asked))) = app.next_tails() else {
        panic!("the zoom asks for the last lines");
    };
    assert!(asked.items.iter().any(|which| which.id == "c1"));
    assert!(asked.items.len() <= volee_proto::output::MAX_TAILS);
    assert_eq!(asked.lines, volee_proto::output::MAX_TAIL_LINES);
    assert!(app.tails_wake().is_some());
    assert_eq!(app.next_tails(), None, "one reading at a time");
    let read = tails(&app);
    app.tails_read(Ok(read));
    assert_eq!(app.next_tails(), None, "and not before a second");
    app.now += TAILS_MS;
    assert!(app.next_tails().is_some());
    app.tails_read(Ok(Tails::default()));

    // Covered by a window, it asks nothing.
    app.now += TAILS_MS;
    app.overlay = Some(Overlay::Help);
    assert_eq!(app.next_tails(), None);
    assert_eq!(app.tails_wake(), None);
    app.overlay = None;

    // The zoom closed: nothing is asked and nothing read is kept.
    app.zoom.on.clear();
    assert_eq!(app.next_tails(), None);
    assert!(app.tail_of(&launcher(&app), "c1").is_none());
}

#[test]
fn a_daemon_that_does_not_know_the_last_lines_is_not_asked_again() {
    let mut app = zoomed();
    assert!(app.next_tails().is_some());
    app.tails_read(Err("unknown method".to_owned()));
    app.now += 10 * TAILS_MS;
    assert_eq!(app.next_tails(), None);
    assert_eq!(app.tails_wake(), None);
    let drawn = screen(&mut app, 190, 50);
    assert!(!drawn.contains("LAST LINES"), "{drawn}");
}

#[test]
fn the_page_of_a_mission_says_the_last_lines_under_what_its_agent_runs() {
    let mut app = zoomed();
    let on = launcher(&app);
    let chief = app
        .agent(&on)
        .and_then(|agent| crate::tree::chief_of(&app, agent));
    let chief = chief.map(|chief| chief.session_id.clone());
    app.zoom.on = vec![chief.unwrap_or(on)];
    let wanted = app.tails_wanted();
    assert!(wanted.iter().any(|which| which.id == "c1"), "{wanted:?}");
    let read = tails(&app);
    app.tails_read(Ok(read));
    let drawn = screen(&mut app, 190, 50);
    assert!(drawn.contains("test orders::case_009 ... ok"), "{drawn}");
    assert!(drawn.contains("last line 4 s ago"), "{drawn}");
}

#[test]
fn r_is_left_free_out_of_the_work_screen() {
    let mut app = app();
    app.selected = Some(launcher(&app));
    let asked = key(&mut app, KeyCode::Char('R'));
    assert_ne!(app.overlay, Some(Overlay::Output));
    assert!(
        !matches!(asked, Some(Effect::Call(Call::Output(_)))),
        "{asked:?}"
    );
}

#[test]
fn a_click_on_a_line_of_a_larger_card_opens_what_that_one_writes() {
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let mut app = zoomed();
    let on = launcher(&app);
    screen(&mut app, 190, 50);
    let wanted = super::line_id(&on, "c1");
    let hit = app.hits.iter().rev().find(|(_, id)| *id == wanted);
    let (row, _) = hit.expect("the line of the command is recorded");
    let (column, row) = (row.x + 3, row.y);
    for kind in [
        MouseEventKind::Down(MouseButton::Left),
        MouseEventKind::Up(MouseButton::Left),
    ] {
        app.mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        });
    }
    assert_eq!(app.overlay, Some(Overlay::Output));
    assert_eq!(
        (app.output.session.as_str(), app.output.id.as_str()),
        (on.as_str(), "c1")
    );
    // A click elsewhere on the card still only selects its agent.
    assert_eq!(super::line_of(&on), None);
}

#[test]
fn where_the_text_comes_from_is_said_and_the_code_claude_code_gave_is_apart() {
    let mut said = Output {
        wrote_at: Some(NOW - 4_000),
        ..Output::default()
    };
    assert_eq!(super::source(NOW, &said, true), ["last line 4 s ago"]);
    said.exited = Some(2);
    assert_eq!(
        super::source(NOW, &said, false).last().map(String::as_str),
        Some("Claude Code says: exited with code 2")
    );
    said.told = true;
    assert_eq!(
        super::source(NOW, &said, false)[0],
        "what Claude Code gave its agent when it ended"
    );

    // The code is said once, in the reading that held its line: it is kept.
    let mut app = opened();
    answer(
        &mut app,
        Output {
            exited: Some(2),
            ..read(lines(0..3), 10)
        },
    );
    answer(&mut app, read(Vec::new(), 10));
    let drawn = screen(&mut app, 190, 50);
    assert!(drawn.contains("exited with code 2"), "{drawn}");
}

// ---- selecting from the keyboard (ADR 0073) -------------------------------------

#[test]
fn v_selects_in_what_was_written_and_y_copies_it() {
    let mut app = opened();
    answer(&mut app, read(lines(0..10), 10));
    screen(&mut app, 190, 50);
    // A whole line, then the one above it too.
    assert_eq!(key(&mut app, KeyCode::Char('V')), None);
    for (width, height) in SIZES {
        insta::assert_snapshot!(
            format!("output_visual_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
    let drawn = screen(&mut app, 190, 50);
    assert!(drawn.contains("VISUAL LINE · 1 line"), "{drawn}");
    key(&mut app, KeyCode::Char('k'));
    let drawn = screen(&mut app, 190, 50);
    assert!(drawn.contains("VISUAL LINE · 2 lines"), "{drawn}");
    // What arrives meanwhile moves nothing.
    answer(&mut app, read(lines(10..14), 20));
    assert_eq!(
        screen(&mut app, 190, 50).replace("0 s ago", ""),
        drawn.replace("0 s ago", "")
    );
    let copied = key(&mut app, KeyCode::Char('y'));
    let texts: Vec<String> = lines(8..10).into_iter().map(|line| line.text).collect();
    assert_eq!(copied, Some(Effect::Copy(texts.join("\n"))));
    // The window is still open, the selection is over, and it says what was copied.
    assert_eq!(app.overlay, Some(Overlay::Output));
    let after = screen(&mut app, 190, 50);
    assert!(
        !after.contains("VISUAL") && after.contains("Copied 2 lines."),
        "{after}"
    );
    key(&mut app, KeyCode::Up);
    assert!(!screen(&mut app, 190, 50).contains("Copied"));
}

#[test]
fn esc_leaves_the_selection_first_and_the_window_then() {
    let mut app = opened();
    answer(&mut app, read(lines(0..10), 10));
    screen(&mut app, 190, 50);
    key(&mut app, KeyCode::Char('v'));
    assert!(screen(&mut app, 190, 50).contains("VISUAL · 1 line, 1 characters"));
    // No key of the window acts while selecting: tab does not go to the next one.
    let chosen = app.output.id.clone();
    assert_eq!(key(&mut app, KeyCode::Tab), None);
    assert_eq!(app.output.id, chosen);
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.overlay, Some(Overlay::Output));
    assert!(!screen(&mut app, 190, 50).contains("VISUAL"));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.overlay, None);
}

#[test]
fn nothing_is_selected_where_there_is_no_text() {
    let mut app = opened();
    screen(&mut app, 190, 50);
    key(&mut app, KeyCode::Char('v'));
    assert!(!screen(&mut app, 190, 50).contains("VISUAL"));
}
