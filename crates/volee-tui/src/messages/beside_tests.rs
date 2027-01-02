//! A launch that waits for the person (ADR 0093): its line, its card and what each
//! answer does.

use ratatui::crossterm::event::KeyCode;
use volee_proto::records::LaunchRecord;
use volee_proto::subject::{AnswerParams, Candidate, Waiting};
use volee_proto::ui::Snapshot;
use volee_proto::work::{Answer, Asker, NewAgent};

use super::items::beside_line;
use super::night::{night, nothing_to_do};
use super::tests::{answer, inbox, key, later, screen, select};
use super::*;
use crate::act::{Call, Reply};
use crate::fixture::minutes;

/// The sizes of the other screens with something to launch.
pub(crate) const SIZES: [(u16, u16); 3] = [(80, 24), (120, 40), (190, 50)];

pub(crate) fn candidate(name: &str, objective: &str, words: &str) -> Candidate {
    Candidate {
        launch: format!("l-{name}"),
        name: name.to_owned(),
        objective: objective.to_owned(),
        fact: format!("its objective: words in common ({words})"),
    }
}

/// What the lead launched, and says to be another subject.
pub(crate) fn launched() -> Waiting {
    Waiting {
        id: 3,
        record: LaunchRecord {
            name: "texts".to_owned(),
            task: Some(
                "Translate the landing page into Spanish, with the product names".to_owned(),
            ),
            ..LaunchRecord::default()
        },
        because: "only the words of the page change".to_owned(),
        beside: vec![candidate(
            "landing",
            "Redesign the landing page of the product",
            "landing, product",
        )],
        by: Asker::agent("lead", "lead"),
        at: minutes(1),
        ..Waiting::default()
    }
}

fn with(waiting: Waiting) -> Snapshot {
    Snapshot {
        beside: vec![waiting],
        ..nothing_to_do()
    }
}

/// Messages, on that launch.
fn on(waiting: Waiting) -> App {
    let line = beside_line(waiting.id);
    let mut app = inbox(with(waiting));
    select(&mut app, &line);
    app
}

fn long() -> Waiting {
    let mut long = launched();
    long.record.name = "texts-of-the-landing-page-in-every-language-of-the-shop".to_owned();
    long.record.task = Some("Translate every sentence of the landing page ".repeat(12));
    long.because = "only the words of the page change, and nobody else writes there ".repeat(9);
    long.beside[0].name = "landing-page-of-the-product-redesigned-for-the-spring".to_owned();
    long
}

fn several() -> Waiting {
    let mut several = launched();
    several.beside.extend([
        candidate("prices", "Show the prices of the product", "product"),
        candidate("menu", "Repair the menu of the landing page", "landing"),
        candidate(
            "footer",
            "Rewrite the footer of the landing page",
            "landing",
        ),
    ]);
    several
}

#[test]
fn a_launch_that_waits_is_the_persons_with_its_count() {
    let mut snapshot = night();
    snapshot.beside = vec![launched()];
    let mut app = inbox(snapshot);
    let line = beside_line(3);
    // After who is stopped, before what nobody does.
    assert_eq!(app.requests().last(), Some(&line));
    assert_eq!(app.requests().len(), 4);
    assert!(screen(&mut app, SIZES[2]).contains("◉ 1 launch waits for you"));
    let mut app = on(launched());
    assert_eq!(app.whose_line(&line).as_deref(), Some("lead"));
    for size in SIZES {
        let shown = screen(&mut app, size);
        assert!(shown.contains("◉ 1 launch waits for you"), "{shown}");
        assert!(!shown.contains("nothing waits"), "{shown}");
        assert!(shown.contains("1 to answer"), "{shown}");
    }
}

#[test]
fn to_join_comes_first_and_nothing_is_chosen_for_the_person() {
    let mut app = on(launched());
    let labels = |app: &App| {
        let choices = app.inbox_item().unwrap().choices.into_iter();
        choices.map(|choice| choice.label).collect::<Vec<_>>()
    };
    assert_eq!(
        labels(&app),
        ["Join landing", "Open it beside landing", "Drop it"]
    );
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(app.note.as_ref().unwrap().contains("Nothing is chosen"));
    assert!(!app.act.asking);
    for c in ['i', 'x'] {
        assert_eq!(key(&mut app, KeyCode::Char(c)), None, "{c}");
    }
    let app = on(several());
    assert_eq!(
        labels(&app),
        [
            "Join landing",
            "Join prices",
            "Join menu",
            "Open it beside them",
            "Drop it"
        ]
    );
}

#[test]
fn each_answer_is_asked_once_and_to_open_it_is_a_launch() {
    let call = |join: Option<&str>| {
        Some(Effect::Call(Call::Beside(AnswerParams {
            id: 3,
            join: join.map(str::to_owned),
            pick: None,
            by: None,
        })))
    };
    assert_eq!(answer(&mut on(launched()), '1'), call(Some("landing")));
    assert_eq!(answer(&mut on(launched()), '3'), call(None));
    assert_eq!(answer(&mut on(several()), '2'), call(Some("prices")));
    let mut app = on(launched());
    let opens = answer(&mut app, '2');
    assert_eq!(opens, Some(Effect::Beside(Box::new(launched()))));
    assert_eq!(key(&mut app, KeyCode::Enter), None, "asked once");
}

#[test]
fn what_it_became_is_said_and_the_agent_it_needs_is_started() {
    let mut app = on(launched());
    answer(&mut app, '1');
    let agent = NewAgent::default();
    let said = Answer {
        ok: true,
        message: "joined landing as action 2".to_owned(),
        launch: Some(Box::new(agent.clone())),
        ..Answer::default()
    };
    let next = app.reply(Reply::Beside(Box::new(said)));
    assert_eq!(next, Some(Effect::ForAction(Box::new(agent))));
    assert!(!app.act.asking && app.act.busy.is_none());
    app.take(nothing_to_do());
    later(&mut app, READ_MS);
    assert_eq!(app.note.as_deref(), Some("joined landing as action 2"));
    // Refused: it is said, and the line is still there to answer.
    let mut app = on(launched());
    answer(&mut app, '3');
    app.reply(Reply::Beside(Box::new(Answer {
        message: "the daemon is busy".to_owned(),
        ..Answer::default()
    })));
    assert!(screen(&mut app, SIZES[1]).contains("the daemon is busy"));
    assert!(!app.act.asking);
}

/// Another client answered, or its mission closed.
#[test]
fn a_launch_taken_away_while_it_is_on_screen_goes_without_an_error() {
    let mut app = on(launched());
    key(&mut app, KeyCode::Char('2'));
    app.take(nothing_to_do());
    later(&mut app, READ_MS);
    assert!(app.overlay.is_none());
    let said = app.note.clone().unwrap_or_default();
    assert!(
        said.starts_with("That launch waits for you no more"),
        "{said}"
    );
    assert_eq!(key(&mut app, KeyCode::Enter), None);
}

#[test]
fn the_card_of_a_launch_that_waits() {
    for (width, height) in SIZES {
        for (name, waiting) in [
            ("beside", launched()),
            ("beside_long", long()),
            ("beside_several", several()),
        ] {
            let mut app = on(waiting);
            let shown = screen(&mut app, (width, height));
            insta::assert_snapshot!(format!("{name}_{width}x{height}"), shown);
        }
    }
}
