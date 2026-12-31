//! « Between agents » by its keys, on the state and on its screens.

use ratatui::buffer::Buffer;
use volee_proto::letters::{Letter, LetterState};

use super::night::night;
use super::night_talk::{big_night, talked};
use super::steps::{Filter, Node};
use super::tests::{SIZES, USUAL, answer, inbox, key, screen, select, slowly};
use super::*;
use crate::act::{GUARD_MS, Reply};
use crate::drawer::Shape;
use crate::fixture::minutes;
use crate::talk::Page;

fn story(page: Page) -> App {
    let mut app = inbox(night());
    key(&mut app, KeyCode::Tab);
    app.reply(Reply::Between(Ok(page)));
    screen(&mut app, USUAL);
    app
}

#[allow(clippy::unnecessary_wraps)] // Compared with what is under the cursor.
fn step(id: &str) -> Option<Node> {
    Some(Node::Step(id.to_owned()))
}

#[allow(clippy::unnecessary_wraps)] // As above.
fn message(id: &str) -> Option<Node> {
    Some(Node::Message(id.to_owned()))
}

/// Where `words` are on the screen.
fn place_of(app: &mut App, size: (u16, u16), words: &str) -> Position {
    let shown = screen(app, size);
    let mut lines = (0u16..).zip(shown.lines());
    let (y, line) = lines.find(|(_, line)| line.contains(words)).unwrap();
    let x = line[..line.find(words).unwrap()].chars().count();
    Position::new(u16::try_from(x).unwrap(), y)
}

fn click(app: &mut App, size: (u16, u16), words: &str) {
    let at = place_of(app, size, words);
    let mouse = |kind| ratatui::crossterm::event::MouseEvent {
        kind,
        column: at.x,
        row: at.y,
        modifiers: KeyModifiers::NONE,
    };
    let button = ratatui::crossterm::event::MouseButton::Left;
    let down = mouse(ratatui::crossterm::event::MouseEventKind::Down(button));
    app.pressed(down);
    app.mouse(down);
    screen(app, size);
}

#[test]
fn it_opens_on_the_newest_step_folded_and_told_by_what_went_up() {
    let mut app = story(talked());
    assert_eq!(app.node(), step("m13"));
    let shown = screen(&mut app, SIZES[0]);
    for told in [
        "Sixth pass: 4 blocking, 3 important",
        "A lead left by /exit comes back",
        "The nests are ready to be seen",
        // No words of its own: its first sentence.
        "One blocking, three important, seven minor",
        "Fixed and delivered, 42 trials out of 42",
        "✗ 1 not delivered",
    ] {
        assert!(shown.contains(told), "{told}\n{shown}");
    }
    assert!(!shown.contains("733 tests pass"), "{shown}");
}

#[test]
fn what_is_behind_the_story_holds_none_of_its_keys() {
    let mut app = inbox(night());
    key(&mut app, KeyCode::Tab);
    app.reply(Reply::Between(Ok(talked())));
    app.now += GUARD_MS;
    // Nothing changes on this screen.
    app.by_itself(|app| app.take(night()));
    key(&mut app, KeyCode::Enter);
    assert!(app.talk.open.contains("m13"), "{:?}", app.dropped_words());
}

#[test]
fn enter_unfolds_a_step_then_opens_the_conversation() {
    let mut app = story(talked());
    key(&mut app, KeyCode::Char('g'));
    assert_eq!(app.node(), step("m1"));
    key(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, SIZES[0]);
    assert!(shown.contains("733 tests pass"), "{shown}");
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Down);
    assert_eq!(app.node(), message("m2"));
    key(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, SIZES[0]);
    assert!(shown.contains("volee-0-25-0 ⇄ actions-daemon"), "{shown}");
    assert!(
        shown.contains("What the person leaves stays left"),
        "{shown}"
    );
    key(&mut app, KeyCode::Char('q'));
    assert_eq!(app.act.mode, Mode::None);
    assert_eq!(app.node(), message("m2"), "the cursor did not move");
    key(&mut app, KeyCode::Up);
    key(&mut app, KeyCode::Up);
    key(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, SIZES[0]);
    assert!(!shown.contains("733 tests pass"), "folded: {shown}");
}

#[test]
fn a_mission_has_the_name_the_person_gave_it() {
    let mut snapshot = night();
    snapshot.missions = vec![volee_proto::ui::MissionCard {
        name: "volee-0-25-0".to_owned(),
        shown: Some("the-nests".to_owned()),
        ..Default::default()
    }];
    let mut app = inbox(snapshot);
    key(&mut app, KeyCode::Char('l'));
    app.reply(Reply::Between(Ok(talked())));
    let mission = Filter::Mission("volee-0-25-0".to_owned());
    assert_eq!(app.filter_shown(Some(&mission)).0, "the-nests");
    let shown = screen(&mut app, SIZES[0]);
    assert!(shown.contains("the-nests"), "{shown}");
}

#[test]
fn the_choice_stays_when_new_messages_come() {
    let mut app = story(talked());
    key(&mut app, KeyCode::Up);
    let chosen = app.node();
    let mut page = talked();
    let mut newer = page.said.messages[13].clone();
    newer.id = "m99".to_owned();
    newer.at = minutes(0);
    page.said.messages.push(newer);
    app.reply(Reply::Between(Ok(page)));
    assert_eq!(app.node(), chosen);
}

#[test]
fn a_conversation_writes_to_either_of_its_agents_and_comes_back() {
    let mut app = story(talked());
    key(&mut app, KeyCode::Enter);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Enter);
    let to = |app: &App| match &app.act.mode {
        Mode::Write { session, .. } => session.clone(),
        mode => panic!("{mode:?}"),
    };
    key(&mut app, KeyCode::Char('i'));
    assert_eq!(to(&app), "actions-daemon", "who wrote it");
    key(&mut app, KeyCode::Esc);
    assert!(app.conversing(), "back to the conversation");
    key(&mut app, KeyCode::Char('l'));
    key(&mut app, KeyCode::Char('i'));
    assert_eq!(to(&app), "volee-0-25-0");
}

#[test]
fn what_the_person_wrote_is_in_the_conversation_as_you() {
    let mut snapshot = night();
    snapshot.agents[2].letter = Some(Letter {
        id: 1,
        session_id: "actions-daemon".to_owned(),
        to: "actions-daemon".to_owned(),
        text: "Take your time.".to_owned(),
        state: LetterState::NotArrived,
        created_at: minutes(13),
        ..Letter::default()
    });
    let mut app = inbox(snapshot);
    key(&mut app, KeyCode::Tab);
    app.reply(Reply::Between(Ok(talked())));
    app.open_conversation("m13");
    let shown = screen(&mut app, SIZES[0]);
    assert!(
        shown.contains(" you   you → actions-daemon  ✗ not delivered"),
        "{shown}"
    );
    assert!(shown.contains("Take your time."), "{shown}");
}

#[test]
fn i_writes_to_the_agent_of_the_line_and_says_why_it_cannot() {
    let mut app = story(talked());
    key(&mut app, KeyCode::Char('i'));
    assert!(matches!(&app.act.mode, Mode::Write { session, .. } if session == "actions-daemon"));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.act.mode, Mode::None);
    let mut page = talked();
    for message in &mut page.said.messages {
        message.from.session_id = None;
    }
    app.reply(Reply::Between(Ok(page)));
    key(&mut app, KeyCode::Char('i'));
    assert_eq!(app.act.mode, Mode::None);
    assert!(
        app.note
            .as_ref()
            .is_some_and(|n| n.contains("no longer listed"))
    );
}

/// The strip of a conversation that writes: refused, the sentence that follows
/// does not close it, nor act on what is under it.
#[test]
fn a_sentence_after_a_refused_click_to_write_does_nothing() {
    let size = USUAL;
    for closed in [false, true] {
        let mut app = story(talked());
        app.open_node();
        while !app.conversing() {
            key(&mut app, KeyCode::Down);
            app.open_node();
        }
        let at = place_of(&mut app, size, "Write to ");
        let mouse = ratatui::crossterm::event::MouseEvent {
            kind: ratatui::crossterm::event::MouseEventKind::Down(
                ratatui::crossterm::event::MouseButton::Left,
            ),
            column: at.x,
            row: at.y,
            modifiers: KeyModifiers::NONE,
        };
        app.pressed(mouse);
        if closed {
            app.close();
        } else {
            app.snapshot.agents.clear();
        }
        assert_eq!(app.mouse(mouse), None);
        let mode = app.act.mode.clone();
        assert_eq!(app.conversing(), !closed);
        slowly(&mut app, "yes, n, a quiet 1 or 2");
        assert_eq!(app.act.mode, mode);
        assert!(app.talking() && app.overlay.is_none());
    }
}

#[test]
fn a_filter_shows_one_mission_one_agent_or_what_was_lost() {
    let mut app = story(talked());
    let filters = app.filters();
    assert_eq!(filters[0], (None, 11));
    assert_eq!(filters[1], (Some(Filter::Lost), 1));
    key(&mut app, KeyCode::Char('/'));
    assert!(screen(&mut app, USUAL).contains("SHOW ONLY"));
    key(&mut app, KeyCode::Char('j'));
    key(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("Where is the design?"), "{shown}");
    assert!(!shown.contains("Sixth pass"), "{shown}");
    key(&mut app, KeyCode::Char('q'));
    assert!(
        app.talk.filter.is_none() && app.talking(),
        "q shows all again"
    );
    key(&mut app, KeyCode::Char('q'));
    assert!(app.uncovered(Shape::Tree));
}

#[test]
fn the_mouse_opens_a_step_filters_and_the_wheel_moves() {
    let size = SIZES[0];
    let mut app = story(talked());
    click(&mut app, size, "Sixth pass");
    assert!(app.talk.open.contains("m1"));
    click(&mut app, size, "733 tests pass");
    assert_eq!(app.node(), message("m2"));
    assert_eq!(app.act.mode, Mode::None, "the first click chooses");
    click(&mut app, size, "733 tests pass");
    assert!(app.conversing(), "the second one opens");
    key(&mut app, KeyCode::Esc);
    click(&mut app, size, " birds-nests 1 ");
    assert_eq!(
        app.talk.filter,
        Some(Filter::Mission("birds-nests".to_owned()))
    );
    app.filter_story(None);
    app.wheel(false);
    assert_eq!(app.node(), step("m12"));
}

#[test]
fn the_reports_of_volee_are_folded_together() {
    let mut app = story(talked());
    app.talk.at = step("m7");
    key(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, SIZES[0]);
    assert!(shown.contains("┄ 2 reports of volee ▸"), "{shown}");
    assert!(!shown.contains("2 commits are not delivered"), "{shown}");
    app.talk.at = Some(Node::Reports("m10".to_owned()));
    key(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, SIZES[0]);
    assert!(shown.contains("2 commits are not delivered"), "{shown}");
}

#[test]
fn two_hundred_messages_unfold_and_every_one_is_reached() {
    let mut app = story(big_night());
    let page = app.talk.page.clone().unwrap();
    assert!(page.said.messages.len() >= 200);
    for step in page.said.messages.iter().map(|m| m.id.clone()) {
        app.talk.open.insert(step);
    }
    for size in SIZES {
        key(&mut app, KeyCode::Char('g'));
        let mut met = 0;
        for _ in 0..2_000 {
            if let Some(Node::Message(id)) = app.node() {
                met += 1;
                let shown = screen(&mut app, size);
                assert!(
                    shown.contains('▌') || shown.contains("volee"),
                    "{id}\n{shown}"
                );
            }
            let before = app.node();
            app.story_step(1);
            if app.node() == before {
                break;
            }
        }
        assert_eq!(met, page.said.messages.len());
    }
}

#[test]
fn no_line_is_cut_at_the_edge_of_any_size() {
    for width in [40, 48, 60, 61, 80, 90, 91, 110, 120, 190] {
        for height in [16, 24, 36, 50] {
            for page in [talked(), big_night()] {
                let mut app = story(page);
                screen(&mut app, (width, height));
                app.open_node();
                app.story_step(1);
                screen(&mut app, (width, height));
                app.open_node();
                screen(&mut app, (width, height));
            }
        }
    }
}

#[test]
fn the_screens_of_the_story() {
    for size in SIZES {
        let (width, height) = size;
        let mut app = story(talked());
        insta::assert_snapshot!(format!("story_{width}x{height}"), screen(&mut app, size));
        app.talk.at = step("m7");
        app.open_node();
        app.story_step(2);
        insta::assert_snapshot!(
            format!("story_open_{width}x{height}"),
            screen(&mut app, size)
        );
        app.open_node();
        insta::assert_snapshot!(
            format!("conversation_{width}x{height}"),
            screen(&mut app, size)
        );
        let mut app = story(big_night());
        insta::assert_snapshot!(
            format!("big_night_{width}x{height}"),
            screen(&mut app, size)
        );
    }
}

/// How long one picture takes, all unfolded: `cargo nextest run -p volee-tui
/// a_picture_of_a_big_night --run-ignored only --no-capture`.
#[test]
#[ignore = "it measures, and a busy machine is slow"]
#[allow(clippy::print_stdout)]
fn a_picture_of_a_big_night() {
    let mut app = story(big_night());
    app.aviary.terminal.colors = true;
    app.aviary.terminal.octants = true;
    let messages = app.talk.page.clone().unwrap().said.messages;
    app.talk.open.extend(messages.into_iter().map(|m| m.id));
    let mut buffer = Buffer::empty(Rect::new(0, 0, SIZES[0].0, SIZES[0].1));
    let mut draw = |app: &mut App| {
        let started = std::time::Instant::now();
        crate::draw::draw(app, &mut buffer);
        started.elapsed()
    };
    let first = draw(&mut app);
    let mut worst = std::time::Duration::ZERO;
    let mut all = std::time::Duration::ZERO;
    for _ in 0..200 {
        app.story_step(-1);
        let took = draw(&mut app);
        worst = worst.max(took);
        all += took;
    }
    println!(
        "first {first:?}, then {:?} each, {worst:?} at worst",
        all / 200
    );
}

/// `u` takes an answer back from the story, not from a conversation open over
/// it: a conversation does not offer it.
#[test]
fn a_conversation_does_not_offer_to_take_an_answer_back() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    assert_eq!(answer(&mut app, '1'), None);
    key(&mut app, KeyCode::Tab);
    app.reply(Reply::Between(Ok(talked())));
    key(&mut app, KeyCode::Enter);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Enter);
    assert!(app.conversing());
    let shown = screen(&mut app, USUAL);
    assert!(!shown.contains("u undo"), "{shown}");
    key(&mut app, KeyCode::Char('u'));
    assert!(app.can_undo(), "u acted in the conversation");
    key(&mut app, KeyCode::Esc);
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("u undo"), "{shown}");
    key(&mut app, KeyCode::Char('u'));
    assert!(!app.can_undo(), "{:?}", app.note);
}
