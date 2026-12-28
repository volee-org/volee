use ratatui::layout::Rect;
use volee_proto::ui::Snapshot;

use super::*;
use crate::app::Overlay;
use crate::fixture::snapshot;

fn app(who: &str) -> App {
    let mut app = App::new("volee");
    app.now = 1_000_000;
    app.take(Snapshot {
        updated_at: Some(1),
        ..snapshot()
    });
    app.selected = Some(id(&app, who));
    app.now += 10 * crate::act::GUARD_MS;
    app
}

fn id(app: &App, who: &str) -> String {
    let named = |a: &&UiAgent| App::name(a) == who;
    let found = app.snapshot.agents.iter().find(named);
    found.unwrap().session_id.clone()
}

fn key(app: &mut App, code: KeyCode, modifiers: KeyModifiers) -> Option<Effect> {
    app.key(KeyEvent::new(code, modifiers))
}

fn typed(app: &mut App, text: &str) -> Option<Effect> {
    text.chars()
        .fold(None, |_, c| key(app, KeyCode::Char(c), KeyModifiers::NONE))
}

fn enter(app: &mut App) -> Option<Effect> {
    key(app, KeyCode::Enter, KeyModifiers::NONE)
}

fn sent(effect: Option<Effect>) -> (String, String, String) {
    match effect {
        Some(Effect::Call(Call::Write(session, text, key))) => (session, text, key),
        other => panic!("nothing was sent: {other:?}"),
    }
}

fn holds() -> LetterSent {
    LetterSent {
        letter: Some(Letter::default()),
        refused: None,
    }
}

fn with_letter(app: &App, who: &str, state: LetterState, number: i64) -> Snapshot {
    let mut next = app.snapshot.clone();
    let session = id(app, who);
    let agent = next.agents.iter_mut().find(|a| a.session_id == session);
    agent.unwrap().letter = Some(Letter {
        id: number,
        session_id: session,
        text: "Use the new client.".to_owned(),
        state,
        why: Some("its session ended".to_owned()),
        ..Letter::default()
    });
    next
}

fn screen(app: &mut App, width: u16, height: u16) -> String {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = ratatui::buffer::Buffer::empty(area);
    crate::draw::draw(app, &mut buffer);
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_message_is_written_and_goes_to_the_agent_it_was_opened_for() {
    let mut app = app("web-checkout");
    let session = id(&app, "web-checkout");
    typed(&mut app, "wUse it");
    key(&mut app, KeyCode::Char('j'), KeyModifiers::CONTROL);
    typed(&mut app, "q now");
    // The selection moves by itself: the message does not.
    app.selected = Some(id(&app, "docs-api"));
    let (to, text, first) = sent(enter(&mut app));
    assert_eq!((to, text.as_str()), (session.clone(), "Use it\nq now"));
    assert_eq!(app.act.mode, Mode::None);
    // Until volee holds it, the text is there.
    assert_eq!(app.drafts.text(&session), "Use it\nq now");
    app.letter_said(&session, &first, Ok(holds()));
    assert_eq!(app.drafts.text(&session), "");
    // The same words again are another message.
    app.selected = Some(session.clone());
    typed(&mut app, "wUse it\nq now");
    assert_ne!(sent(enter(&mut app)).2, first);
}

#[test]
fn closing_the_window_keeps_the_text_of_each_agent() {
    let mut app = app("web-checkout");
    typed(&mut app, "wfirst");
    key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert_eq!(app.act.mode, Mode::None);
    app.selected = Some(id(&app, "docs-api"));
    typed(&mut app, "wsecond");
    key(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    app.selected = Some(id(&app, "web-checkout"));
    typed(&mut app, "w!");
    assert_eq!(sent(enter(&mut app)).1, "first!");
}

#[test]
fn a_text_that_got_no_answer_goes_again_as_the_same_message() {
    let mut app = app("web-checkout");
    let session = id(&app, "web-checkout");
    typed(&mut app, "wgo");
    let (_, _, first) = sent(enter(&mut app));
    app.letter_said(&session, &first, Err("timed out".to_owned()));
    assert!(matches!(&app.overlay, Some(Overlay::Told(r)) if r.lines[1].contains("one message")));
    app.overlay = None;
    typed(&mut app, "w");
    assert_eq!(
        sent(enter(&mut app)).2,
        first,
        "the same text, the same key"
    );
    app.letter_said(&session, &first, Err("timed out".to_owned()));
    app.overlay = None;
    // Another text is another message, never swallowed by the first key.
    typed(&mut app, "w on");
    let (_, text, second) = sent(enter(&mut app));
    assert_eq!(text, "go on");
    assert_ne!(second, first);
    // A refusal keeps the text too.
    let refused = LetterSent {
        letter: None,
        refused: Some("refused: no".to_owned()),
    };
    app.letter_said(&session, &second, Ok(refused));
    assert_eq!(app.drafts.text(&session), "go on");
}

#[test]
fn a_message_that_did_not_arrive_gives_its_text_back_once() {
    let mut app = app("web-checkout");
    let session = id(&app, "web-checkout");
    let waiting = with_letter(&app, "web-checkout", LetterState::Waiting, 7);
    app.take(waiting);
    let lost = with_letter(&app, "web-checkout", LetterState::NotArrived, 7);
    app.take(lost.clone());
    assert_eq!(app.drafts.text(&session), "Use the new client.");
    assert!(matches!(&app.overlay, Some(Overlay::Told(r)) if r.lines[0].contains("session ended")));
    app.overlay = None;
    app.drafts.text_mut(&session).clear();
    app.take(lost);
    assert_eq!(app.drafts.text(&session), "", "told once");
    // It can still be asked for.
    typed(&mut app, "wAlso this.");
    key(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    assert_eq!(
        app.drafts.text(&session),
        "Use the new client.\n\nAlso this."
    );
}

#[test]
fn a_message_volee_still_holds_is_taken_back_with_its_text() {
    let mut app = app("web-checkout");
    let session = id(&app, "web-checkout");
    app.take(with_letter(&app, "web-checkout", LetterState::Waiting, 7));
    typed(&mut app, "w");
    let effect = key(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    let Some(Effect::Call(Call::TakeBack(at, 7, text))) = effect else {
        panic!("{effect:?}");
    };
    let said = |ok| Acted {
        ok,
        message: "said".to_owned(),
    };
    app.letter_back(&at, &text, &said(false));
    assert_eq!(app.drafts.text(&session), "", "too late: it left");
    app.letter_back(&at, &text, &said(true));
    assert_eq!(app.drafts.text(&session), "Use the new client.");
}

#[test]
fn without_the_daemon_nothing_is_sent_and_nothing_is_lost() {
    let mut app = app("web-checkout");
    let session = id(&app, "web-checkout");
    typed(&mut app, "wgo");
    app.lost();
    app.now += 10 * crate::act::GUARD_MS;
    assert_eq!(enter(&mut app), None);
    assert!(matches!(app.act.mode, Mode::Write { .. }));
    assert_eq!(app.drafts.text(&session), "go");
}

#[test]
fn drafts_are_kept_on_disk_for_the_person_alone_beside_those_of_another_window() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state").join(FILE);
    let empty = Drafts::default();
    let (mut one, mut two) = (Drafts::default(), Drafts::default());
    one.text_mut("a").push_str("mine");
    two.text_mut("b").push_str("other");
    save(&path, &empty, &one).unwrap();
    save(&path, &empty, &two).unwrap();
    let kept = load(&path);
    assert_eq!((kept.text("a"), kept.text("b")), ("mine", "other"));
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    // A try without an answer keeps its key from one start to the next.
    let before = one.clone();
    let (key, _) = one.try_with("a", "k1".to_owned()).unwrap();
    save(&path, &before, &one).unwrap();
    let again = load(&path).try_with("a", "k2".to_owned()).unwrap();
    assert_eq!(again.0, key);
    save(&path, &one, &empty).unwrap();
    assert_eq!(load(&path).text("a"), "");
    std::fs::write(&path, "{ broken").unwrap();
    assert_eq!(load(&path), empty);
}

#[test]
fn the_panel_says_where_the_message_is_in_full_and_not_for_ever() {
    let mut app = app("docs-api");
    let mut next = with_letter(&app, "docs-api", LetterState::Waiting, 7);
    let at = next
        .agents
        .iter()
        .position(|a| App::name(a) == "docs-api")
        .unwrap();
    let mut shown = |app: &mut App, state, why: Option<&str>, settled_at| {
        let letter = next.agents[at].letter.as_mut().unwrap();
        (letter.state, letter.settled_at) = (state, settled_at);
        letter.why = why.map(str::to_owned);
        letter.via = Some("its prompt hook".to_owned());
        app.take(next.clone());
        app.overlay = None;
        screen(app, 80, 24)
    };
    let why = "it asks you a question, and gets your message once that is over";
    let waits = shown(&mut app, LetterState::Waiting, Some(why), None);
    assert!(waits.contains("✉ waits: it asks you a question"), "{waits}");
    let now = app.now;
    let arrived = shown(&mut app, LetterState::Arrived, None, Some(now));
    assert!(arrived.contains("✉ arrived (its prompt hook)"), "{arrived}");
    app.now += NEWS_MS;
    assert!(!screen(&mut app, 80, 24).contains('✉'));
}

#[test]
fn the_window_says_what_will_happen_and_fits_the_smallest_screen() {
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        for who in ["web-checkout", "docs-api", "api-orders"] {
            let mut app = app(who);
            app.take(with_letter(&app, who, LetterState::NotArrived, 7));
            app.now += 10 * crate::act::GUARD_MS;
            app.overlay = None;
            app.open_write();
            let shown = screen(&mut app, width, height);
            assert!(shown.contains(&format!("write to {who}")), "{shown}");
            assert!(shown.contains("NOT arrived"), "{shown}");
            assert!(shown.contains("^r last one back  esc keep it"), "{shown}");
            if who == "web-checkout" {
                typed(
                    &mut app,
                    "Use the client of the new library, not the old one.",
                );
                key(&mut app, KeyCode::Char('j'), KeyModifiers::CONTROL);
                typed(&mut app, "Then run the tests.");
                let shown = screen(&mut app, width, height);
                insta::assert_snapshot!(format!("write_{width}x{height}"), shown);
            }
        }
    }
    let mut app = app("web-checkout");
    let agent = |app: &App, change: &dyn Fn(&mut UiAgent)| {
        let mut agent = app.selected_agent().unwrap().clone();
        change(&mut agent);
        fate(&Snapshot::default(), &agent)
    };
    app.snapshot.decisions.clear();
    assert!(agent(&app, &|a| a.state = Some(AgentState::Working)).starts_with("It works"));
    assert!(agent(&app, &|a| a.state = Some(AgentState::Idle)).starts_with("It rests"));
    let stopped = |a: &mut UiAgent| {
        a.alive = false;
        a.state = Some(AgentState::Stopped);
    };
    assert!(agent(&app, &stopped).starts_with("It is stopped"));
}
