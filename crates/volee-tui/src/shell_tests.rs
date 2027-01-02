//! One screen, three windows over it, and a key that means one thing (ADR 0071).

use std::ops::Range;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::style::Color;
use volee_proto::letters::{Letter, LetterState};
use volee_proto::questions::FeedbackCard;
use volee_proto::ui::DecisionCard;

use crate::act::{GUARD_MS, Mode};
use crate::app::{App, Effect, Overlay, Section, Status, Zone};
use crate::drawer::{Drawer, Press, Shape};
use crate::fixture::snapshot;
use crate::screen_tests::{app, screen};
use crate::sift::Filter;

const SIZES: [(u16, u16); 4] = [(280, 84), (200, 56), (120, 40), (80, 24)];

fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn letter(app: &mut App, c: char) -> Option<Effect> {
    key(app, KeyCode::Char(c))
}

/// The machine of the fixture, with a permission for three agents.
fn three_wait() -> App {
    let mut machine = snapshot();
    let ask = machine.decisions[0].clone();
    for (at, session) in ["web-checkout", "try-ratatui"].into_iter().enumerate() {
        machine.decisions.push(DecisionCard {
            id: format!("more-{at}"),
            session_id: session.to_owned(),
            ..ask.clone()
        });
    }
    let mut app = app();
    app.take(machine);
    screen(&mut app, 200, 56);
    app.now += 5_000;
    app
}

/// All that a window gives back.
fn there(app: &App) -> String {
    format!(
        "{:?}",
        (
            app.shape,
            &app.selected,
            app.zone,
            &app.filter,
            &app.zoom.on,
            app.zoom.top,
            &app.kept.folded,
            app.level(),
        )
    )
}

#[test]
fn each_window_opens_from_each_other_and_its_own_key_closes_it() {
    for from in [None, Some('M'), Some('J'), Some('W')] {
        for to in Drawer::ALL {
            let mut app = three_wait();
            let before = there(&app);
            if let Some(from) = from {
                letter(&mut app, from);
                app.now += GUARD_MS;
            }
            let closes = from == Some(to.key());
            letter(&mut app, to.key());
            assert_eq!(app.drawn(to), !closes, "{from:?} {to:?}");
            if !closes {
                letter(&mut app, to.key());
            }
            assert_eq!(app.drawer(), None, "{from:?} {to:?}");
            assert_eq!(there(&app), before, "{from:?} {to:?}");
        }
    }
}

#[test]
fn a_window_gives_back_the_screen_exactly_as_it_was() {
    for size in SIZES {
        for shape in [Shape::Tree, Shape::List] {
            for (filter, zoomed) in [
                (Filter::All, false),
                (Filter::Waits, false),
                (Filter::All, true),
            ] {
                for drawer in Drawer::ALL {
                    for close in [KeyCode::Esc, KeyCode::Char('q')] {
                        let mut app = three_wait();
                        app.put_shape(shape);
                        app.sift(filter.clone());
                        app.selected = Some("web-checkout".to_owned());
                        screen(&mut app, size.0, size.1);
                        if zoomed && shape == Shape::Tree {
                            letter(&mut app, '+');
                        }
                        screen(&mut app, size.0, size.1);
                        key(&mut app, KeyCode::Down);
                        let picture = screen(&mut app, size.0, size.1);
                        let before = there(&app);
                        letter(&mut app, drawer.key());
                        screen(&mut app, size.0, size.1);
                        // Long enough to be read: a key on a request counts then.
                        app.now += crate::messages::READ_MS;
                        key(&mut app, KeyCode::Down);
                        screen(&mut app, size.0, size.1);
                        key(&mut app, close);
                        app.note = None;
                        let at = format!("{size:?} {shape:?} {filter:?} {drawer:?} {close:?}");
                        assert_eq!(app.drawer(), None, "{at}");
                        assert_eq!(there(&app), before, "{at}");
                        assert_eq!(screen(&mut app, size.0, size.1), picture, "{at}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_q_pressed_twice_closes_a_window_and_does_not_leave_volee() {
    for drawer in Drawer::ALL {
        let mut app = three_wait();
        letter(&mut app, drawer.key());
        app.now += GUARD_MS;
        assert_eq!(letter(&mut app, 'q'), None, "{drawer:?}");
        assert_eq!(app.drawer(), None);
        app.now += 300;
        assert_eq!(letter(&mut app, 'q'), None, "{drawer:?}: the same q");
        app.now += 1_000;
        assert_eq!(letter(&mut app, 'q'), Some(Effect::Quit), "{drawer:?}");
    }
}

#[test]
fn q_closes_a_window_of_settings_and_never_leaves_volee() {
    type Opens = fn(&mut App);
    let opens: [(&str, Opens); 5] = [
        ("settings", |app| app.open_settings()),
        ("agent", |app| assert!(app.open_agent_settings().is_some())),
        ("theme", |app| app.choose_theme()),
        ("sound", |app| app.choose_sound()),
        ("birds", |app| app.choose_wait()),
    ];
    for (what, open) in opens {
        // An answer that can still be taken back is not sent by a `q`.
        let mut app = answered(&["web-checkout"]);
        app.snapshot.settings = crate::settings::invented();
        let theme = app.look.theme.clone();
        app.by_itself(open);
        assert!(app.overlay.is_some(), "{what}");
        app.now += GUARD_MS;
        if what == "theme" {
            key(&mut app, KeyCode::Down);
        }
        assert_eq!(letter(&mut app, 'q'), None, "{what}");
        assert_eq!(app.overlay, None, "{what}");
        assert_eq!(app.look.theme, theme, "{what}: as esc does");
        app.now += 300;
        assert_eq!(letter(&mut app, 'q'), None, "{what}: the same q");
        assert!(app.can_undo(), "{what}");
        app.now += 1_000;
        assert_eq!(letter(&mut app, 'q'), Some(Effect::Quit), "{what}");
    }
}

#[test]
fn a_q_that_closes_what_was_asked_does_not_leave_volee_when_it_comes_again() {
    let mut app = three_wait();
    let end = Mode::End {
        session: "web-checkout".to_owned(),
        target: crate::end::Target::Background {
            id: "bg1".to_owned(),
            pid: None,
        },
        since: app.now,
    };
    app.by_itself(|app| app.act.mode = end);
    app.now += GUARD_MS;
    assert_eq!(letter(&mut app, 'q'), None);
    assert_eq!(app.act.mode, Mode::None);
    app.now += 300;
    assert_eq!(letter(&mut app, 'q'), None, "the same q");
    app.now += 1_000;
    assert_eq!(letter(&mut app, 'q'), Some(Effect::Quit));
}

/// The work of `api-orders`, read from the tree or from a window.
fn reading(from: Option<Drawer>) -> App {
    let mut app = three_wait();
    if let Some(drawer) = from {
        app.open_drawer(drawer);
    }
    app.act.mode = Mode::Work("api-orders".to_owned());
    screen(&mut app, 200, 56);
    app.now += 5_000;
    app
}

#[test]
fn a_work_closes_as_the_windows_do_and_never_leaves_volee() {
    for from in [None, Some(Drawer::Messages), Some(Drawer::Worktrees)] {
        for close in [KeyCode::Esc, KeyCode::Char('q')] {
            let mut app = reading(from);
            assert_eq!(key(&mut app, close), None, "{from:?} {close:?}");
            assert_eq!(app.act.mode, Mode::None, "{from:?} {close:?}");
            // What it hid is back.
            assert_eq!(app.drawer(), from, "{close:?}");
            app.now += 300;
            assert_eq!(letter(&mut app, 'q'), None, "{from:?}: the same q");
        }
    }
}

#[test]
fn the_keys_of_everywhere_work_over_a_work() {
    for from in [None, Some(Drawer::Messages), Some(Drawer::Worktrees)] {
        for drawer in Drawer::ALL {
            let mut app = reading(from);
            letter(&mut app, drawer.key());
            assert_eq!(app.act.mode, Mode::None, "{from:?} {drawer:?}");
            assert_eq!(app.drawer(), Some(drawer), "{from:?}");
        }
        for next in ['n', 'N'] {
            let mut app = reading(from);
            letter(&mut app, next);
            assert_eq!(app.act.mode, Mode::None, "{from:?} {next}");
            assert!(app.drawn(Drawer::Messages), "{from:?} {next}");
        }
        for answer in ['y', 'a', 't'] {
            let mut app = reading(from);
            assert_eq!(letter(&mut app, answer), None, "{from:?} {answer}");
            assert!(matches!(app.act.mode, Mode::Work(_)), "{from:?} {answer}");
        }
    }
    let mut app = reading(None);
    letter(&mut app, 'v');
    assert_eq!((&app.act.mode, app.shape), (&Mode::None, Shape::List));
    let mut app = reading(None);
    letter(&mut app, '/');
    assert!(app.filtering && app.act.mode == Mode::None);
}

#[test]
fn a_q_on_what_volee_tells_closes_it_and_stays() {
    let mut app = three_wait();
    app.overlay = Some(Overlay::Told(crate::app::Report {
        title: "merged".to_owned(),
        lines: vec!["api-orders is in main.".to_owned()],
    }));
    screen(&mut app, 200, 56);
    app.now += 5_000;
    assert_eq!(letter(&mut app, 'q'), None);
    assert_eq!(app.overlay, None);
    app.now += 300;
    assert_eq!(letter(&mut app, 'q'), None, "the same q");
}

#[test]
fn the_bottom_line_always_names_the_windows_the_menu_the_keys_and_q() {
    for (width, height) in SIZES {
        for shape in [Shape::Tree, Shape::List] {
            let mut app = three_wait();
            app.put_shape(shape);
            let shown = screen(&mut app, width, height);
            let last = shown.lines().last().unwrap();
            for named in ["M Messages 3", "R To review 1", "menu", "? keys", "q quit"] {
                assert!(last.contains(named), "{width}x{height} {named}: {last}");
            }
            // The windows that count nothing give their place first, the last one first.
            let journal = last.contains("J Journal");
            assert!(journal || !last.contains("W Worktrees"), "{width}: {last}");
            assert!(width < 100 || journal, "{width}: {last}");
        }
    }
}

#[test]
fn the_settings_are_named_at_the_bottom_and_in_the_menu() {
    let settings = Press::Key(KeyCode::Char(','));
    for (width, height) in SIZES {
        for shape in [Shape::Tree, Shape::List] {
            let mut app = three_wait();
            let mut machine = app.snapshot.clone();
            machine.settings = crate::settings::invented();
            app.take(machine);
            app.put_shape(shape);
            let shown = screen(&mut app, width, height);
            let last = shown.lines().last().unwrap();
            let at = |word: &str| last.find(word);
            // The first thing that goes in a narrow terminal: the menu has it.
            assert_eq!(at(", settings").is_some(), width >= 100, "{width}: {last}");
            if width >= 100 {
                assert!(at("↵ open") < at("M Messages"), "{last}");
                assert!(at("W Worktrees") < at(", settings"), "{last}");
                assert!(at(", settings") < at("menu"), "{last}");
                app.do_press(settings.clone());
                assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
                app.overlay = None;
            }
            // In the menu at every size, with its key alone too.
            letter(&mut app, ' ');
            let menu = screen(&mut app, width, height);
            let line = menu
                .lines()
                .find(|line| line.contains("of volee: who decides"));
            let line = line.unwrap_or_else(|| panic!("{width}x{height}\n{menu}"));
            assert!(line.contains(", settings"), "{line}");
            // Those of the selected agent are the line under it.
            let line = menu
                .lines()
                .find(|line| line.contains("of the selected agent"));
            let line = line.unwrap_or_else(|| panic!("{width}x{height}\n{menu}"));
            assert!(line.contains("S its settings"), "{line}");
            for end in ["␣ leader", "agents…", "quit", "esc close"] {
                assert!(menu.contains(end), "{width}x{height} {end}\n{menu}");
            }
            letter(&mut app, ',');
            assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
        }
    }
}

#[test]
fn as_many_are_at_work_on_the_top_line_as_on_the_filter() {
    let mut app = three_wait();
    app.take(snapshot());
    let shown = screen(&mut app, 200, 56);
    let working = app.count_of(&Filter::Working);
    let top = shown.lines().next().unwrap();
    assert!(top.contains(&format!("{working} at work")), "{top}");
    assert!(shown.contains(&format!(" at work {working} ")), "{shown}");
}

/// How a test comes to a screen.
type Start = (&'static str, fn(&mut App));

#[test]
fn n_goes_to_each_that_waits_from_everywhere_and_back() {
    let starts: [Start; 5] = [
        ("tree", |_| {}),
        ("list", |app| app.put_shape(Shape::List)),
        ("messages", |app| {
            app.open_drawer(Drawer::Messages);
        }),
        ("journal", |app| {
            app.open_drawer(Drawer::Journal);
        }),
        ("worktrees", |app| {
            app.open_drawer(Drawer::Worktrees);
        }),
    ];
    for (name, start) in starts {
        let mut app = three_wait();
        app.selected = Some("lead-shop".to_owned());
        start(&mut app);
        screen(&mut app, 200, 56);
        app.now += 5_000;
        let queue = app.queue();
        assert!(queue.len() >= 3, "{name}: {queue:?}");
        let mut seen = Vec::new();
        for _ in &queue {
            letter(&mut app, 'n');
            assert!(app.drawn(Drawer::Messages), "{name}");
            seen.push(app.selected.clone().unwrap());
            screen(&mut app, 200, 56);
            app.now += 5_000;
        }
        let mut each = seen.clone();
        each.sort();
        each.dedup();
        assert_eq!(each.len(), queue.len(), "{name}: {seen:?}");
        letter(&mut app, 'N');
        assert_eq!(app.selected.as_ref(), seen.iter().rev().nth(1), "{name}");
    }
}

#[test]
fn n_on_the_tree_selects_who_waits_there_too() {
    let mut app = three_wait();
    app.selected = Some("lead-shop".to_owned());
    letter(&mut app, 'n');
    let asked = app.selected.clone();
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.drawer(), None);
    assert_eq!(app.selected, asked);
    assert!(app.queue().contains(&asked.unwrap()));
}

#[test]
fn messages_opens_on_the_request_of_the_selected_agent_or_on_the_first() {
    for (on, wanted) in [
        ("web-checkout", Some("web-checkout")),
        ("try-ratatui", Some("try-ratatui")),
        ("lead-shop", None),
    ] {
        let mut app = three_wait();
        app.selected = Some(on.to_owned());
        letter(&mut app, 'M');
        screen(&mut app, 200, 56);
        let first = app.messages()[0].clone();
        let wanted = wanted.map_or(first, str::to_owned);
        assert_eq!(app.selected, Some(wanted), "{on}");
    }
}

#[test]
fn a_digit_on_the_tree_chooses_nothing_and_says_the_windows() {
    for shape in [Shape::Tree, Shape::List] {
        for digit in '1'..='9' {
            let mut app = three_wait();
            app.put_shape(shape);
            let before = there(&app);
            assert_eq!(letter(&mut app, digit), None);
            assert_eq!((app.drawer(), there(&app)), (None, before), "{digit}");
            let note = app.note.clone().unwrap_or_default();
            for word in ["M Messages", "J Journal", "W Worktrees", "H History"] {
                assert!(note.contains(word), "{digit}: {note}");
            }
        }
    }
}

#[test]
fn escape_takes_the_filter_away_and_never_goes_to_the_rail() {
    for size in SIZES {
        for shape in [Shape::Tree, Shape::List] {
            let mut app = three_wait();
            app.put_shape(shape);
            app.sift(Filter::Waits);
            screen(&mut app, size.0, size.1);
            key(&mut app, KeyCode::Esc);
            assert_eq!(app.filter, Filter::All, "{size:?}");
            key(&mut app, KeyCode::Esc);
            assert_eq!((app.zone, &app.overlay), (Zone::View, &None), "{size:?}");
            key(&mut app, KeyCode::Tab);
            let rail = app.zone == Zone::Rail || app.overlay == Some(Overlay::Rail);
            assert!(rail, "{size:?}");
        }
    }
}

/// A key typed for one of the two never acts in the other (ADR 0041).
#[test]
fn what_opens_or_closes_by_itself_holds_the_keys_typed_for_what_it_replaced() {
    for drawer in Drawer::ALL {
        let mut opens = three_wait();
        opens.by_itself(|app| {
            app.open_drawer(drawer);
        });
        let mut closes = three_wait();
        closes.open_drawer(drawer);
        closes.now += 5_000;
        closes.by_itself(App::close_drawer);
        #[allow(clippy::large_stack_arrays)] // Two screens, in a test.
        for mut app in [opens, closes] {
            for code in [KeyCode::Enter, KeyCode::Char('1'), KeyCode::Char('m')] {
                assert_eq!(key(&mut app, code), None, "{drawer:?} {code:?}");
                assert!(app.live.is_none() && app.act.mode == Mode::None);
                assert_eq!(app.snapshot.decisions.len(), 3);
            }
        }
    }
}

#[test]
fn a_window_opened_by_its_key_takes_the_next_one_but_never_as_an_answer() {
    let mut app = three_wait();
    letter(&mut app, 'M');
    app.now += 100;
    let first = app.selected.clone();
    assert_eq!(letter(&mut app, '1'), None);
    assert!(!app.can_undo(), "nothing was answered");
    app.now += 300;
    letter(&mut app, 'n');
    assert_ne!(app.selected, first, "a move is taken at once");
}

#[test]
fn a_conversation_closes_on_the_window_it_was_opened_from() {
    for from in [None, Some(Drawer::Messages), Some(Drawer::Journal)] {
        let mut app = three_wait();
        if let Some(drawer) = from {
            app.open_drawer(drawer);
        }
        app.view_agent("web-checkout".to_owned(), crate::live::ViewMode::Normal);
        assert!(app.live.is_some());
        app.now += 5_000;
        key(&mut app, KeyCode::Esc);
        assert!(app.live.is_none());
        assert_eq!(app.drawer(), from);
    }
}

/// The four letters that answered answer nothing where the request is not whole.
#[test]
fn a_on_a_mission_adds_an_action_and_answers_nothing() {
    let mut machine = crate::fixture::missions();
    let ask = snapshot().decisions[0].clone();
    let mission = "checkout-slow";
    let worker = machine
        .agents
        .iter()
        .find(|a| a.mission.as_deref() == Some(mission))
        .unwrap();
    let session = worker.session_id.clone();
    machine.decisions = vec![DecisionCard {
        session_id: session.clone(),
        ..ask
    }];
    let mut app = app();
    app.take(machine);
    app.selected = Some(session);
    screen(&mut app, 200, 56);
    letter(&mut app, '+');
    screen(&mut app, 200, 56);
    app.now += 5_000;
    assert!(app.sheet().is_some(), "the sheet is on screen");
    for c in ['y', 't'] {
        assert_eq!(letter(&mut app, c), None, "{c}");
        assert_eq!(app.act.mode, Mode::None, "{c}");
        app.now += 1_000;
    }
    assert_eq!(letter(&mut app, 'a'), None);
    assert!(matches!(app.act.mode, Mode::Ask(_)), "{:?}", app.act.mode);
    // The bottom line says what the window does.
    let line = last_line(&mut app, (120, 40));
    assert!(line.contains("↵ ask") && !line.contains("send"), "{line}");
    assert_eq!(app.snapshot.decisions.len(), 1);
    // `n` goes to who waits, there as everywhere.
    key(&mut app, KeyCode::Esc);
    app.now += 5_000;
    letter(&mut app, 'n');
    assert!(app.drawn(Drawer::Messages));
}

#[test]
fn an_agent_with_a_dialog_in_its_terminal_is_who_n_goes_to_from_a_conversation() {
    let mut machine = snapshot();
    machine.decisions.clear();
    for agent in &mut machine.agents {
        agent.waits_for_person = None;
        agent.state = Some(volee_core::state::AgentState::Working);
        if agent.session_id == "web-checkout" {
            agent.state = Some(volee_core::state::AgentState::NeedsInput {
                request: volee_core::state::InputRequest::Dialog,
            });
        }
    }
    let mut app = app();
    app.take(machine);
    app.view_agent("lead-shop".to_owned(), crate::live::ViewMode::Normal);
    app.now += 5_000;
    let waiting = app.asks_waiting();
    assert_eq!(waiting.len(), 1, "{waiting:?}");
    assert!(waiting[0].is_of("web-checkout"));
    letter(&mut app, 'n');
    assert!(app.asks.is_some());
    assert_eq!(app.note, None);
}

#[test]
fn the_screen_and_its_windows_at_every_size() {
    for (width, height) in SIZES {
        for (name, keys) in [
            ("tree", ""),
            ("list", "v"),
            ("messages", "M"),
            ("journal", "J"),
            ("worktrees", "W"),
        ] {
            let mut app = three_wait();
            for c in keys.chars() {
                letter(&mut app, c);
            }
            let shown = screen(&mut app, width, height);
            insta::assert_snapshot!(format!("{name}_{width}x{height}"), shown);
        }
    }
}

/// An answer to each of `sessions`, chosen and sent in Messages, closed after.
fn answered(sessions: &[&str]) -> App {
    let mut app = three_wait();
    for session in sessions {
        letter(&mut app, 'M');
        app.come_to(Some((*session).to_owned()));
        screen(&mut app, 200, 56);
        app.now += crate::messages::READ_MS;
        letter(&mut app, '1');
        assert_eq!(key(&mut app, KeyCode::Enter), None, "it can be taken back");
        app.now += 400;
        key(&mut app, KeyCode::Esc);
        assert_eq!(app.drawer(), None);
    }
    assert_eq!(app.on_their_way(), sessions.len());
    app.note = None;
    app
}

fn last_line(app: &mut App, (width, height): (u16, u16)) -> String {
    let text = screen(app, width, height);
    text.lines().last().unwrap_or_default().to_owned()
}

#[test]
fn an_answer_that_did_not_leave_is_said_with_the_key_that_takes_it_back() {
    for size in SIZES {
        for over in [None, Some(Drawer::Journal), Some(Drawer::Worktrees)] {
            let mut app = answered(&["web-checkout"]);
            if let Some(drawer) = over {
                app.open_drawer(drawer);
            }
            let line = last_line(&mut app, size);
            let left = app.leaving().unwrap().1;
            let says = format!("leaves in {left} s · u undo");
            assert!(line.contains(&says), "{size:?} {over:?}: {line}");
            let name = size.0 >= 200;
            assert!(!name || line.contains("answer to web-checkout"), "{line}");
            assert!(line.contains("M Messages"), "{size:?} {over:?}: {line}");
            // Drawn again when the second it says is over, not before.
            let wakes = app.inbox_pace().unwrap();
            app.now += i64::try_from(wakes).unwrap();
            assert_eq!(app.leaving().unwrap().1, left - 1, "{size:?}");
            // In Messages it is said on the request itself.
            app.open_drawer(Drawer::Messages);
            let line = last_line(&mut app, size);
            assert!(!line.contains("u undo"), "{size:?}: {line}");
            app.close_drawer();
            letter(&mut app, 'u');
            assert!(!app.can_undo(), "{size:?} {over:?}");
            // It goes back to the request.
            assert_eq!(app.drawer(), Some(Drawer::Messages));
            app.close_drawer();
            app.note = None;
            let line = last_line(&mut app, size);
            assert!(!line.contains("u undo"), "{size:?} {over:?}: {line}");
        }
    }
}

#[test]
fn with_several_answers_the_last_line_says_how_many_and_which_one_comes_back() {
    for size in SIZES {
        let mut app = answered(&["web-checkout", "try-ratatui"]);
        let line = last_line(&mut app, size);
        assert!(line.contains("◷ 2 "), "{size:?}: {line}");
        assert!(line.contains("try-ratat"), "{size:?}: {line}");
        assert!(!line.contains("web-checkout"), "{size:?}: {line}");
        assert!(line.contains("u undo"), "{size:?}: {line}");
        assert!(line.contains("M Messages"), "{size:?}: {line}");
        assert!(line.contains("R To review"), "{size:?}: {line}");
        letter(&mut app, 'u');
        app.close_drawer();
        app.note = None;
        let line = last_line(&mut app, size);
        assert_eq!(app.leaving().unwrap().0, "web-checkout");
        assert!(!line.contains("◷ 2 "), "{size:?}: {line}");
        assert!(line.contains("u undo"), "{size:?}: {line}");
    }
}

#[test]
fn the_countdown_wakes_the_screen_for_the_next_second_of_any_answer() {
    let mut app = answered(&["web-checkout", "try-ratatui"]);
    // Each was sent 400 ms before Messages closed on it.
    let last = 5_000 - 400;
    let first = last - crate::messages::READ_MS - 400;
    let [first, last] = [first, last].map(|left| (left - 1) % 1_000 + 1);
    assert_ne!(first, last, "their seconds do not fall together");
    let nearest = u64::try_from(first.min(last)).unwrap();
    assert_eq!(app.inbox_pace(), Some(nearest));
    // Messages draws the time that is left as a bar: more often.
    letter(&mut app, 'M');
    screen(&mut app, 200, 56);
    app.now += crate::messages::READ_MS;
    assert!(app.can_undo());
    assert_eq!(app.inbox_pace(), Some(200));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.drawer(), None);
    assert_ne!(app.inbox_pace(), Some(200), "closed again");
}

#[test]
fn a_click_on_the_top_line_types_nothing_in_what_is_being_written() {
    let press = |c: char| Press::Key(KeyCode::Char(c));
    for size in SIZES {
        let mut app = three_wait();
        let mut machine = app.snapshot.clone();
        machine.lead_answers = true;
        machine.settings = crate::settings::invented();
        app.take(machine);
        // In the filter of the tree.
        letter(&mut app, '/');
        letter(&mut app, 'w');
        // Nothing under its list is clicked, and what was pressed types nothing.
        screen(&mut app, size.0, size.1);
        assert!(!app.presses.iter().any(|(_, on)| *on == press(',')));
        let word = app.picker.word.clone();
        for c in [',', 'A', '/', 'u'] {
            assert_eq!(app.do_press(press(c)), None, "{size:?} {c}");
        }
        assert_eq!(app.picker.word, word, "{size:?}");
        assert!(app.filtering && app.overlay.is_none(), "{size:?}");
        key(&mut app, KeyCode::Esc);
        // In an answer in the person's own words.
        letter(&mut app, 'M');
        screen(&mut app, size.0, size.1);
        app.now += crate::messages::READ_MS;
        letter(&mut app, 'i');
        assert!(app.writes(), "{size:?}");
        app.now += 1_000;
        letter(&mut app, 'w');
        let words = app.inbox_item().map(|item| item.words.clone());
        screen(&mut app, size.0, size.1);
        let at = app.presses.iter().find(|(_, on)| *on == press(','));
        let at = at.expect("the line can be clicked").0;
        let click = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: at.x,
            row: at.y,
            modifiers: KeyModifiers::NONE,
        };
        assert_eq!(app.mouse(click), None, "{size:?}");
        for c in [',', 'A', '/', 'u'] {
            assert_eq!(app.do_press(press(c)), None, "{size:?} {c}");
        }
        let after = app.inbox_item().map(|item| item.words.clone());
        assert_eq!(after, words, "{size:?}");
        assert!(app.writes() && app.overlay.is_none(), "{size:?}");
        key(&mut app, KeyCode::Esc);
        key(&mut app, KeyCode::Esc);
        // On the tree it opens the settings.
        app.now += 1_000;
        screen(&mut app, size.0, size.1);
        app.do_press(press(','));
        assert!(
            matches!(app.overlay, Some(Overlay::Settings(_))),
            "{size:?}"
        );
    }
}

/// `M` answers, and is the only key said for it: on a request, `o` opens the
/// same window.
#[test]
fn a_card_and_the_panel_say_one_key_to_answer() {
    for size in SIZES {
        let mut app = three_wait();
        app.selected = Some("api-orders".to_owned());
        let text = screen(&mut app, size.0, size.1);
        assert!(text.contains("M answer"), "{size:?}\n{text}");
        for other in [" o answer", " o detail"] {
            assert!(!text.contains(other), "{size:?}: {other}\n{text}");
        }
        letter(&mut app, 'o');
        assert_eq!(app.drawer(), Some(Drawer::Messages), "{size:?}");
        assert_eq!(app.selected.as_deref(), Some("api-orders"), "{size:?}");
    }
    // Where nothing is asked, `o` opens its detail, and says so.
    let mut app = three_wait();
    app.snapshot.decisions.clear();
    let quiet = |app: &App, agent: &volee_proto::ui::UiAgent| {
        !app.status(agent).waits_for_you() && !app.has_result(agent) && agent.alive
    };
    let agents = app.snapshot.agents.iter();
    let quiet: Vec<String> = agents
        .filter(|agent| quiet(&app, agent) && app.status(agent) != Status::Finished)
        .map(|agent| agent.session_id.clone())
        .collect();
    assert_ne!(quiet, Vec::<String>::new());
    for session in quiet {
        app.selected = Some(session.clone());
        let text = screen(&mut app, 200, 56);
        assert!(text.contains("o detail"), "{session}\n{text}");
        assert!(!text.contains("M answer"), "{session}\n{text}");
        letter(&mut app, 'o');
        assert_eq!(app.overlay, Some(Overlay::Card), "{session}");
        app.now += 1_000;
        key(&mut app, KeyCode::Esc);
        app.now += 1_000;
    }
}

/// The machine of the fixture, where one on its own asks for a permission, and
/// another would like an opinion and has a letter that waits.
fn one_opinion(name: &str) -> App {
    let mut machine = snapshot();
    let mut ask = machine.decisions[0].clone();
    ask.id = "more".to_owned();
    ask.session_id = "try-ratatui".to_owned();
    machine.decisions.push(ask);
    let agents = &mut machine.agents;
    let agent = agents.iter_mut().find(|a| a.session_id == "nightly-deps");
    let agent = agent.unwrap();
    agent.name = Some(name.to_owned());
    agent.letter = Some(Letter {
        id: 1,
        session_id: "nightly-deps".to_owned(),
        text: "Use the new client.".to_owned(),
        state: LetterState::Waiting,
        ..Letter::default()
    });
    machine.opinions = vec![FeedbackCard {
        id: 1,
        session_id: Some("nightly-deps".to_owned()),
        asked_by: name.to_owned(),
        text: "Is this wording clear?".to_owned(),
        look: None,
        answers: Vec::new(),
        about: Some("The wording".to_owned()),
        since: crate::fixture::minutes(3),
        lost: None,
        typed: None,
    }];
    let mut app = app();
    app.take(machine);
    screen(&mut app, 200, 56);
    app.now += 5_000;
    app.selected = Some("lead-shop".to_owned());
    app
}

/// The cells of the first line that says `word` in `area`.
fn row(app: &mut App, size: (u16, u16), columns: Range<u16>, word: &str) -> Vec<(String, Color)> {
    let mut buffer = Buffer::empty(Rect::new(0, 0, size.0, size.1));
    crate::draw::draw(app, &mut buffer);
    // The first line of the screen names those that wait, too.
    let rows = (2..size.1).map(|y| {
        let cells = columns.clone().map(|x| &buffer[(x, y)]);
        cells
            .map(|cell| (cell.symbol().to_owned(), cell.fg))
            .collect::<Vec<_>>()
    });
    let mut rows = rows.filter(|row| words(row).contains(word));
    rows.next().unwrap_or_else(|| {
        panic!(
            "{word} is not at {size:?}:\n{}",
            screen(app, size.0, size.1)
        )
    })
}

fn words(row: &[(String, Color)]) -> String {
    row.iter().map(|(sign, _)| sign.as_str()).collect()
}

/// Where `sign` is on a row, in `role`.
fn sign(row: &[(String, Color)], sign: &str, role: crate::theme::Role) -> Option<usize> {
    let color = Color::from(role);
    row.iter().position(|(s, c)| s == sign && *c == color)
}

/// The rail says who would like an opinion, on the left of the state, which
/// keeps its column; a letter gives it the place when there is one only.
#[test]
fn the_rail_marks_an_opinion_beside_the_state() {
    for size in SIZES {
        let narrow = size.0 < crate::draw::NARROW;
        let long = "a-name-longer-than-the-rail-has-room-for";
        for name in ["nightly-deps", long] {
            let mut app = one_opinion(name);
            if narrow {
                screen(&mut app, size.0, size.1);
                key(&mut app, KeyCode::Tab);
                assert_eq!(app.overlay, Some(Overlay::Rail));
            }
            let mut buffer = Buffer::empty(Rect::new(0, 0, size.0, size.1));
            crate::draw::draw(&mut app, &mut buffer);
            let hit = |id: &str| {
                let of = |(_, hit): &&(Rect, String)| hit == id;
                app.hits.iter().rfind(of).map(|(at, _)| *at)
            };
            // The rail is drawn first, but for its panel, which is over the rest.
            let rail = if narrow {
                hit("nightly-deps")
            } else {
                app.hits.iter().find(|h| h.1 == "nightly-deps").map(|h| h.0)
            };
            let at = rail.unwrap();
            let columns = at.x..at.right();
            let asks = row(&mut app, size, columns.clone(), &name[..8]);
            let waits = row(&mut app, size, columns.clone(), "try-ratatui");
            let text = words(&asks);
            let state = waits.iter().rposition(|(s, _)| s == "◉").unwrap();
            assert_ne!(asks[state].0, " ", "{size:?}: {text}");
            let mark = sign(&asks, "◐", crate::theme::YELLOW);
            assert_eq!(mark, Some(state - 2), "{size:?}: {text}");
            let letter = sign(&asks, "✉", crate::theme::YELLOW);
            let there = (name != long).then_some(state - 4);
            assert_eq!(letter, there, "{size:?}: {text}");
            assert_eq!(text.contains('…'), name == long, "{size:?}: {text}");

            // Folded, the red of the one that waits goes first.
            app.folded.insert(Section::Own);
            let head = row(&mut app, size, columns.clone(), "ON THEIR OWN");
            assert_eq!(head[state].0, "◉", "{size:?}: {}", words(&head));
            assert!(!words(&head).contains('◐'), "{size:?}");
            app.snapshot
                .decisions
                .retain(|ask| ask.session_id != "try-ratatui");
            let head = row(&mut app, size, columns, "ON THEIR OWN");
            let mark = sign(&head, "◐", crate::theme::YELLOW);
            assert_eq!(mark, Some(state), "{size:?}: {}", words(&head));
        }
    }
}

/// The list has the same mark, and no column moves for it.
#[test]
fn the_list_marks_an_opinion_and_moves_no_column() {
    for size in SIZES {
        let mut app = one_opinion("nightly-deps");
        app.put_shape(Shape::List);
        screen(&mut app, size.0, size.1);
        // The list is drawn after the rail.
        let listed = app.hits.iter().rfind(|hit| hit.1 == "lead-shop");
        let columns = listed.unwrap().0.x..size.0;
        let asks = row(&mut app, size, columns.clone(), "nightly-deps");
        let titles = words(&row(&mut app, size, columns.clone(), "STATE"));
        let title = |name: &str| {
            let before = titles.find(name).map(|at| &titles[..at]);
            before.map(|before| before.chars().count())
        };
        let (state, since) = (title("STATE").unwrap(), title("SINCE").unwrap());
        let text = words(&asks);
        // After the words of the state, in its column.
        let mark = sign(&asks, "◐", crate::theme::YELLOW).unwrap();
        assert!((state..since).contains(&mark), "{size:?}: {text}");
        let said = words(&asks[state..mark]);
        assert!(said.contains("working"), "{size:?}: {text}");
        let opinions = std::mem::take(&mut app.opinions);
        let before = words(&row(&mut app, size, columns.clone(), "STATE"));
        assert_eq!(titles, before, "{size:?}");
        // What it does is what it would like an opinion about: the rest stays.
        let end = title("WHAT IT DOES").unwrap_or(asks.len());
        let quiet = row(&mut app, size, columns.clone(), "nightly-deps");
        assert_eq!(
            words(&asks[state..end]).replace('◐', " "),
            words(&quiet[state..end]),
            "{size:?}"
        );
        app.opinions = opinions;

        // Folded, the red words of the one that waits go first.
        app.kept.folded.insert(crate::rows::OWN.to_owned());
        let head = words(&row(&mut app, size, columns.clone(), "ON THEIR OWN"));
        assert!(!head.contains('◐'), "{size:?}: {head}");
        app.snapshot
            .decisions
            .retain(|ask| ask.session_id != "try-ratatui");
        let head = row(&mut app, size, columns, "ON THEIR OWN");
        let mark = sign(&head, "◐", crate::theme::YELLOW);
        assert!(mark.is_some(), "{size:?}: {}", words(&head));
    }
}

/// The overview has the mark too, at the end of the line, where nothing else goes:
/// no sign of any line moves for it.
#[test]
fn the_overview_marks_an_opinion_and_moves_nothing() {
    let long = "a-name-longer-than-its-room-".repeat(4);
    for size in SIZES {
        for name in ["nightly-deps", long.as_str()] {
            let mut app = one_opinion(name);
            app.selected = Some("nightly-deps".to_owned());
            screen(&mut app, size.0, size.1);
            letter(&mut app, '-');
            screen(&mut app, size.0, size.1);
            // The tree is drawn after the rail.
            let line = app.hits.iter().rfind(|hit| hit.1 == "nightly-deps");
            let line = line.unwrap().0;
            let of = |app: &mut App| {
                let mut buffer = Buffer::empty(Rect::new(0, 0, size.0, size.1));
                crate::draw::draw(app, &mut buffer);
                let cells = (line.x..line.right()).map(|x| &buffer[(x, line.y)]);
                let line = cells.map(|cell| (cell.symbol().to_owned(), cell.fg));
                let line = line.collect::<Vec<_>>();
                let inside = app.zoom.area.inner(ratatui::layout::Margin::new(1, 1));
                let all = inside.positions().map(|at| buffer[at].symbol().to_owned());
                (line, all.collect::<String>())
            };
            let (asks, all) = of(&mut app);
            let text = words(&asks);
            assert!(sign(&asks, "◐", crate::theme::YELLOW).is_some(), "{text}");
            assert!(text.trim_end().ends_with(" ◐"), "{size:?}: {text}");
            assert_eq!(text.contains('…'), name == long, "{size:?}: {text}");
            app.opinions.clear();
            let (quiet, still) = of(&mut app);
            assert_eq!(words(&quiet), text.replace('◐', " "), "{size:?}");
            assert_eq!(all.replace('◐', " "), still, "{size:?}");
        }
    }
}

/// Whole, or not there: on a narrow screen the column leaves the list (ADR 0071,
/// point 16), and the detail has them.
#[test]
fn the_list_has_the_changes_whole_or_not_at_all() {
    let whole = "+212 −118 ↑3 not committed";
    for size in SIZES {
        let mut app = app();
        let mut agents = app.snapshot.agents.iter_mut();
        let agent = agents.find(|a| a.session_id == "web-checkout").unwrap();
        let mut changes = crate::fixture::changes(9, 212, 118, 3);
        changes.dirty = true;
        agent.changes = Some(changes);
        app.put_shape(Shape::List);
        app.selected = Some("web-checkout".to_owned());
        screen(&mut app, size.0, size.1);
        // The list is drawn after the rail and the box under it, which have them too.
        let listed = app.hits.iter().rfind(|hit| hit.1 == "web-checkout");
        let columns = listed.unwrap().0.x..size.0;
        let titles = words(&row(&mut app, size, columns.clone(), "STATE"));
        let text = words(&row(&mut app, size, columns, "web-checkout"));
        let wide = size.0 >= 200;
        assert_eq!(titles.contains("CHANGES"), wide, "{size:?}: {titles}");
        assert_eq!(text.contains(whole), wide, "{size:?}: {text}");
        assert_eq!(text.contains("+212"), wide, "{size:?}: {text}");
        app.overlay = Some(Overlay::Card);
        let detail = screen(&mut app, size.0, size.1);
        assert!(detail.contains(whole), "{size:?}\n{detail}");
    }
}

#[test]
fn the_bottom_line_names_the_keys_and_the_detail() {
    let mut app = app();
    letter(&mut app, '?');
    let line = last_line(&mut app, (120, 40));
    assert!(line.starts_with(" KEYS "), "{line}");
    key(&mut app, KeyCode::Esc);
    app.overlay = Some(Overlay::Card);
    let line = last_line(&mut app, (120, 40));
    assert!(line.starts_with(" DETAIL "), "{line}");
}

#[test]
fn the_menu_names_an_agent_only_where_it_acts_on_one() {
    let mut app = app();
    for (group, named) in [('a', true), ('u', false)] {
        app.overlay = Some(Overlay::Leader(vec![group]));
        let text = screen(&mut app, 120, 40);
        assert_eq!(text.contains("applies to"), named, "{group}\n{text}");
    }
}

/// Every line of the keys is whole at the least width.
#[test]
fn no_line_of_the_keys_is_cut() {
    let mut app = app();
    app.overlay = Some(Overlay::Help);
    let text = screen(&mut app, 80, 84);
    for said in ["y: close once out", "free its builds, all; its setup"] {
        assert!(text.contains(said), "{said}\n{text}");
    }
    let at = |words: &str| text.find(words).unwrap();
    assert!(at("free its builds") < at("ACTIONS (+"), "{text}");
}

/// After what is blocked, before what is to read, in the list and for `n`.
#[test]
fn an_opinion_comes_after_what_is_blocked_and_before_what_is_to_read() {
    let mut app = one_opinion("nightly-deps");
    let order: Vec<u8> = app
        .urgent()
        .into_iter()
        .map(|agent| match app.status(agent) {
            status if status.waits_for_you() => 0,
            _ if app.opinion_of(agent).is_some() => 1,
            status if status.is_to_read() => 2,
            _ => 3,
        })
        .collect();
    assert!(order.is_sorted(), "{order:?}");
    for place in 0..=3 {
        assert!(order.contains(&place), "{place}: {order:?}");
    }
    let queue = app.queue();
    let at = queue.iter().position(|line| app.agent(line).is_none());
    let (waits, to_read) = app.column();
    assert_eq!(at, Some(waits.len()), "{queue:?}");
    // What is to read holds nobody up: `n` does not walk it, To review has it.
    assert_eq!(queue.len(), waits.len() + 1);
    assert_eq!(app.to_review().len(), to_read.len());

    // The one that asks goes before a tree where nobody wants the person.
    app.snapshot.decisions.clear();
    for agent in &mut app.snapshot.agents {
        if app_waits(agent) {
            agent.state = Some(volee_core::state::AgentState::Working);
        }
    }
    let items = crate::rows::all(&app);
    let place = |id: &str| items.iter().position(|item| item.id == id);
    assert!(place("nightly-deps") < place("lead-shop"));
}

fn app_waits(agent: &volee_proto::ui::UiAgent) -> bool {
    use volee_core::state::AgentState::NeedsInput;
    matches!(agent.state, Some(NeedsInput { .. }))
}
