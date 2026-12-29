//! The tab and the question as a person uses them: their keys, what they ask
//! of the daemon, and how they look at three sizes.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_core::practice::{
    AUTO_MERGE, Entry, HEAVY_SESSION, KNOWN, PRACTICES, Position, QUIET_REPORTS, Said, Scope,
    Source, Subject,
};
use volee_proto::act::Acted;
use volee_proto::practice::{About, SetParams, Silenced, View};

use super::{Ask, invented};
use crate::app::{App, Effect, Overlay};
use crate::fixture::snapshot;
use crate::screen_tests::{app, screen};

const SIZES: [(u16, u16); 3] = [(80, 24), (120, 40), (190, 50)];

fn entry(scope: Scope, practice: Option<&str>, position: Position, source: Source) -> Entry {
    Entry {
        scope,
        practice: practice.map(str::to_owned),
        position,
        source,
        config: None,
    }
}

/// A daemon that knows the setting, and nobody answered.
fn unanswered() -> View {
    View {
        known: true,
        ..View::default()
    }
}

/// Somebody who chose, set two practices apart and silenced one advice.
fn chosen() -> View {
    let mut view = invented();
    view.said.entries.extend([
        entry(
            Scope::All,
            Some(QUIET_REPORTS),
            Position::Never,
            Source::Chosen,
        ),
        entry(
            Scope::Project("shop".to_owned()),
            Some(AUTO_MERGE),
            Position::LookAfter,
            Source::RulesLua,
        ),
    ]);
    view.silenced = vec![Silenced {
        practice: HEAVY_SESSION.to_owned(),
        subject: Subject::Agent("0123456789abcdef".to_owned()),
        name: Some("builder".to_owned()),
        at: 1,
    }];
    view
}

/// A machine where nothing waits for the person, with `view` for the setting.
fn calm(view: View) -> volee_proto::ui::Snapshot {
    let mut next = snapshot();
    next.settings = crate::settings::invented();
    next.decisions.clear();
    next.practice = view;
    next
}

fn with(view: View) -> App {
    let mut app = app();
    app.take(calm(view));
    screen(&mut app, 120, 40);
    app
}

#[test]
fn the_question_waits_while_something_waits_for_the_person() {
    let mut app = app();
    let mut next = snapshot();
    assert!(!next.decisions.is_empty(), "the fixture has decisions");
    next.practice = unanswered();
    app.take(next);
    assert_eq!(app.overlay, None);
}

fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

/// Opens the settings and goes to the tab.
fn open(app: &mut App) {
    assert_eq!(key(app, KeyCode::Char(',')), None);
    assert_eq!(key(app, KeyCode::Tab), None);
    assert!(matches!(app.overlay, Some(Overlay::Practice(_))));
}

fn asked(effect: Option<Effect>) -> Ask {
    let Some(Effect::Practice(ask)) = effect else {
        panic!("nothing was asked of the daemon: {effect:?}");
    };
    ask
}

fn set(scope: Scope, practice: Option<&str>, position: Option<Position>) -> Ask {
    Ask::Set(SetParams {
        scope,
        practice: practice.map(str::to_owned),
        position,
    })
}

#[test]
fn the_arrows_change_the_position_for_everything_and_r_takes_the_choice_away() {
    let mut app = with(invented());
    open(&mut app);
    let effect = key(&mut app, KeyCode::Right);
    assert_eq!(
        asked(effect),
        set(Scope::All, None, Some(Position::Propose))
    );
    let effect = key(&mut app, KeyCode::Left);
    assert_eq!(asked(effect), set(Scope::All, None, None));
    assert_eq!(
        asked(key(&mut app, KeyCode::Char('r'))),
        set(Scope::All, None, None)
    );
    // Nothing is on screen before the daemon says so.
    assert_eq!(app.snapshot.practice, invented());
}

#[test]
fn a_practice_is_set_apart_on_its_line_and_what_protects_the_work_does_not_change() {
    let mut app = with(invented());
    open(&mut app);
    let at = |name: &str| 1 + PRACTICES.iter().position(|p| p.name == name).unwrap();
    for _ in 0..at(QUIET_REPORTS) {
        key(&mut app, KeyCode::Down);
    }
    let effect = key(&mut app, KeyCode::Left);
    assert_eq!(
        asked(effect),
        set(Scope::All, Some(QUIET_REPORTS), Some(Position::Never))
    );
    for _ in at(QUIET_REPORTS)..at("same_file") {
        key(&mut app, KeyCode::Down);
    }
    assert_eq!(key(&mut app, KeyCode::Right), None);
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("no setting turns it off"), "{shown}");
}

#[test]
fn s_goes_to_the_project_and_the_mission_of_the_agent_the_person_is_on() {
    let mut app = with(invented());
    let scopes = app.practice_scopes();
    assert_eq!(scopes[0], Scope::All);
    assert!(scopes.len() > 1, "the fixture has an agent in a project");
    open(&mut app);
    assert_eq!(key(&mut app, KeyCode::Char('s')), None);
    let effect = key(&mut app, KeyCode::Right);
    assert_eq!(
        asked(effect),
        set(scopes[1].clone(), None, Some(Position::LookAfter))
    );
}

#[test]
fn what_was_silenced_is_listed_and_g_gives_it_back() {
    let mut app = with(chosen());
    open(&mut app);
    key(&mut app, KeyCode::Up);
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("NO LONGER SAID"), "{shown}");
    assert!(shown.contains("builder"), "{shown}");
    let effect = key(&mut app, KeyCode::Char('g'));
    assert_eq!(
        asked(effect),
        Ask::GiveBack(About {
            practice: HEAVY_SESSION.to_owned(),
            subject: Subject::Agent("0123456789abcdef".to_owned()),
        })
    );
}

#[test]
fn a_refusal_of_the_daemon_is_said_in_the_tab() {
    let mut app = with(invented());
    open(&mut app);
    key(&mut app, KeyCode::Right);
    app.practice_said(&Acted {
        ok: false,
        message: "refused: only the person says it".to_owned(),
    });
    let shown = screen(&mut app, 120, 40);
    assert!(
        shown.contains("refused: only the person says it"),
        "{shown}"
    );
}

#[test]
fn tab_goes_round_the_settings() {
    let mut app = with(invented());
    open(&mut app);
    key(&mut app, KeyCode::Tab);
    let agent = app.acted_on().is_some();
    assert_eq!(
        matches!(app.overlay, Some(Overlay::AgentSettings(_))),
        agent
    );
    key(&mut app, KeyCode::Tab);
    if agent {
        assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
    }
}

#[test]
fn somebody_who_updated_is_asked_once_with_the_cursor_on_proposes() {
    let mut app = with(unanswered());
    assert!(
        matches!(app.overlay, Some(Overlay::PracticeQuestion(_))),
        "{:?}",
        app.overlay
    );
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("▸ volee proposes"), "{shown}");
    let effect = key(&mut app, KeyCode::Enter);
    assert_eq!(
        asked(effect),
        set(Scope::All, None, Some(Position::Propose))
    );
    assert_eq!(app.overlay, None);
}

#[test]
fn leaving_the_question_changes_nothing_and_it_is_not_put_twice() {
    let mut app = with(unanswered());
    assert_eq!(asked(key(&mut app, KeyCode::Esc)), Ask::Asked);
    assert_eq!(app.overlay, None);
    // The daemon remembers it: the next snapshot does not ask.
    let mut view = unanswered();
    view.said.asked = true;
    app.take(calm(view));
    assert_eq!(app.overlay, None);
}

#[test]
fn nobody_is_asked_by_an_older_daemon_once_answered_or_over_something_else() {
    // An older daemon says nothing of the setting.
    let app = with(View::default());
    assert_eq!(app.overlay, None);
    assert!(with(invented()).overlay.is_none());
    // A file that cannot be read: the question would be answered blind.
    let mut blind = unanswered();
    blind.said = Said {
        unreadable: Some("settings.json cannot be read".to_owned()),
        ..Said::default()
    };
    assert!(with(blind).overlay.is_none());
    // Over a window that is open, it waits.
    let mut app = with(invented());
    key(&mut app, KeyCode::Char(','));
    app.take(calm(unanswered()));
    assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
    assert_eq!(KNOWN, 1);
}

#[test]
fn the_tab_at_three_sizes() {
    for (width, height) in SIZES {
        let mut app = with(chosen());
        open(&mut app);
        insta::assert_snapshot!(
            format!("practice_{width}x{height}"),
            screen(&mut app, width, height)
        );
        // On the automatic merge, with the sentence on its limit.
        for _ in 0..PRACTICES.len() {
            key(&mut app, KeyCode::Down);
        }
        insta::assert_snapshot!(
            format!("practice_merge_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}

#[test]
fn the_tab_before_anybody_chose_at_three_sizes() {
    for (width, height) in SIZES {
        let mut app = with(unanswered());
        key(&mut app, KeyCode::Esc);
        open(&mut app);
        insta::assert_snapshot!(
            format!("practice_not_chosen_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}

#[test]
fn the_question_at_three_sizes() {
    for (width, height) in SIZES {
        let mut app = with(unanswered());
        insta::assert_snapshot!(
            format!("practice_question_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}
