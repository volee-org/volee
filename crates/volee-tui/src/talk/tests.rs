use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use volee_proto::between::Party;

use super::*;
use crate::act::Reply;
use crate::draw::draw;
use crate::fixture::{NOW, snapshot};

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

fn message(id: &str, ago: i64, mission: Option<&str>, text: &str) -> AgentMessage {
    let party = |name: &str| Party {
        name: name.to_owned(),
        session_id: None,
    };
    AgentMessage {
        id: id.to_owned(),
        at: NOW - ago,
        from: party("lead"),
        to: party("volee-0-22-0"),
        mission: mission.map(str::to_owned),
        text: text.to_owned(),
        state: Delivery::Delivered,
        ..AgentMessage::default()
    }
}

fn page(messages: Vec<AgentMessage>) -> Page {
    Page {
        said: AgentMessages {
            messages,
            more: false,
            days: 14,
        },
        shifts: Vec::new(),
    }
}

fn some() -> Page {
    let mut report = message("c", 9 * MINUTE, Some("volee-0-22-0"), "Tests finished.");
    report.by_volee = true;
    let mut lost = message("d", 3 * MINUTE, None, "Are you there?");
    lost.state = Delivery::Failed;
    page(vec![
        message("a", 2 * DAY, Some("drones"), "Start with the listing."),
        message(
            "b",
            DAY,
            Some("volee-0-22-0"),
            "\n  Publish: yes\nand install",
        ),
        report,
        lost,
    ])
}

fn screen(app: &mut App, width: u16, height: u16) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    draw(app, &mut buffer);
    (0..height)
        .map(|y| {
            let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned() + "\n"
        })
        .collect()
}

fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn messages() -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.width = 100;
    app.take(snapshot());
    key(&mut app, KeyCode::Char('3'));
    app
}

const READ: Effect = Effect::Call(Call::Between(DEFAULT_LIMIT));

#[test]
fn nothing_is_read_before_the_tab_opens_and_never_twice_at_once() {
    let mut app = messages();
    assert!(!app.talking(), "for you opens first");
    assert_eq!(app.next_read(), None);
    assert_eq!(key(&mut app, KeyCode::Right), Some(READ));
    app.take(snapshot());
    app.now += PACE_MS;
    assert_eq!(app.next_read(), None, "one is on its way");
    app.reply(Reply::Between(Ok(some())));
    assert_eq!(app.next_read(), Some(READ), "a snapshot came meanwhile");
    app.reply(Reply::Between(Ok(some())));
    app.take(snapshot());
    app.now += PACE_MS - 1;
    assert_eq!(app.next_read(), None, "not twice within the pace");
    assert!(app.read_waits());
    app.now += 1;
    assert_eq!(app.next_read(), Some(READ));
    app.reply(Reply::Between(Ok(some())));
    assert_eq!(app.next_read(), None, "nothing moved");
    key(&mut app, KeyCode::Left);
    app.take(snapshot());
    app.now += DAY;
    assert_eq!(app.next_read(), None, "the tab is closed");
}

#[test]
fn a_thread_for_each_mission_the_last_to_speak_first_and_the_rest_at_the_end() {
    let thread = |name: &str| Row::Thread(name.to_owned());
    let page = some();
    assert_eq!(
        page.rows(NOW),
        [
            thread("volee-0-22-0"),
            Row::Day(page.day(1)),
            Row::Message(1),
            Row::Day("today".to_owned()),
            Row::Message(2),
            thread("drones"),
            Row::Day(page.day(0)),
            Row::Message(0),
            thread("outside a mission"),
            Row::Message(3),
        ]
    );
}

#[test]
fn a_time_is_the_one_of_this_machine_that_day() {
    let mut page = page(vec![message("a", 0, None, "x"), message("b", 0, None, "y")]);
    page.shifts = vec![3600, 7200, 7200];
    let hour = |place: usize| page.time(place)[..2].parse::<i64>().unwrap();
    assert_eq!((hour(0) + 1) % 24, hour(1));
}

#[test]
fn the_first_line_that_says_something_is_the_one_shown() {
    assert_eq!(first_line(&some().said.messages[1]), "Publish: yes");
    assert_eq!(first_line(&message("a", 0, None, " \n")), "");
}

#[test]
fn arrows_walk_the_threads_and_the_choice_survives_a_new_read() {
    let mut app = messages();
    key(&mut app, KeyCode::Right);
    app.reply(Reply::Between(Ok(some())));
    let at = |app: &App| {
        let place = app.talk_at().unwrap();
        app.talk.page.as_ref().unwrap().said.messages[place]
            .id
            .clone()
    };
    assert_eq!(at(&app), "c", "the newest of the first thread");
    key(&mut app, KeyCode::Down);
    assert_eq!(at(&app), "a");
    let mut newer = some();
    newer
        .said
        .messages
        .push(message("e", 0, Some("drones"), "More."));
    app.reply(Reply::Between(Ok(newer)));
    assert_eq!(at(&app), "a");
    key(&mut app, KeyCode::Char('G'));
    assert_eq!(at(&app), "d");
    key(&mut app, KeyCode::Char('g'));
    assert_eq!(at(&app), "a", "drones spoke last: its thread is first");
}

#[test]
fn enter_opens_the_whole_text_and_nothing_acts_on_an_agent() {
    let mut app = messages();
    let selected = app.selected.clone();
    key(&mut app, KeyCode::Right);
    app.reply(Reply::Between(Ok(some())));
    for c in ['y', 'a', 'n', 'm', 'd'] {
        assert_eq!(key(&mut app, KeyCode::Char(c)), None);
        assert_eq!(app.act.mode, Mode::None, "{c}");
        assert!(
            app.note
                .as_ref()
                .is_some_and(|n| n.contains("only read here"))
        );
    }
    key(&mut app, KeyCode::Up);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("lead → volee-0-22-0") && shown.contains("and install"));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.act.mode, Mode::None);
    assert!(app.talking());
    // `o` stays what the panel under the list says: the agent's card.
    key(&mut app, KeyCode::Char('o'));
    assert!(!matches!(app.act.mode, Mode::Message { .. }));
    assert!(app.overlay.is_some());
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.selected, selected);
}

#[test]
fn a_daemon_that_cannot_answer_is_said_in_the_tab() {
    let mut app = messages();
    key(&mut app, KeyCode::Right);
    assert!(screen(&mut app, 100, 30).contains("Reading the messages"));
    app.reply(Reply::Between(Err("The daemon is older.".to_owned())));
    assert!(screen(&mut app, 100, 30).contains("The daemon is older."));
    assert!(app.overlay.is_none(), "no window over the screen");
    app.reply(Reply::Between(Ok(page(Vec::new()))));
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("No agent wrote to another in the last 14 days."));
    app.reply(Reply::Between(Ok(some())));
    app.reply(Reply::Between(Err("no answer".to_owned())));
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("Tests finished.") && shown.contains("not up to date: no answer"));
}

#[test]
fn a_long_thread_keeps_its_name_in_sight() {
    let mut app = messages();
    key(&mut app, KeyCode::Right);
    let many = (0..60).map(|n| message(&n.to_string(), (60 - n) * 1000, Some("long"), "x"));
    app.reply(Reply::Between(Ok(page(many.collect()))));
    let shown = screen(&mut app, 80, 24);
    assert!(
        shown.contains(" long\n") || shown.contains(" long "),
        "{shown}"
    );
    assert!(shown.contains('▸'));
}

#[test]
fn the_tab_at_three_sizes() {
    let mut app = messages();
    key(&mut app, KeyCode::Right);
    app.reply(Reply::Between(Ok(some())));
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let shown = screen(&mut app, width, height);
        insta::assert_snapshot!(format!("between_{width}x{height}"), shown);
    }
}
