use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::facts::is_node;
use crate::act::{Call, Mode};
use crate::app::{App, Effect, Section, Status};
use crate::drawer::Shape;
use crate::fixture::{NOW, missions};
use crate::screen_tests::screen;
use volee_proto::ui::MissionCard;
use volee_proto::work::{Answer, Change, Origin, Step};

const SIZES: [(u16, u16); 3] = [(190, 50), (100, 30), (80, 24)];

/// The fixture on screen, `on` selected.
fn app(on: &str) -> App {
    let mut app = crate::screen_tests::app();
    app.now = NOW;
    app.take(missions());
    app.now += crate::act::GUARD_MS;
    app.put_shape(Shape::Tree);
    app.selected = Some(on.to_owned());
    app
}

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
}

/// Every view at every size, as a snapshot, the same without colors.
fn look(app: &mut App, what: &str) {
    for (width, height) in SIZES {
        app.look.colorless = false;
        let shown = screen(app, width, height);
        insta::assert_snapshot!(format!("{what}_{width}x{height}"), shown);
        app.look.colorless = true;
        assert_eq!(screen(app, width, height), shown, "{what} without colors");
    }
    app.look.colorless = false;
}

#[test]
fn a_mission_with_one_agent_is_one_line_everywhere() {
    let mut app = app("checkout-slow");
    look(&mut app, "tree");
    app.put_shape(Shape::List);
    look(&mut app, "all");
    press(&mut app, "M");
    look(&mut app, "messages");
    let rail = app.section(Section::Missions);
    let titles: Vec<String> = rail.iter().map(|a| app.title(a)).collect();
    assert_eq!(
        titles,
        [
            "checkout-slow",
            "volee 0.25.1",
            "login-times",
            "search-cart"
        ]
    );
    assert_eq!(
        app.section(Section::Own),
        Vec::<&volee_proto::ui::UiAgent>::new()
    );
}

#[test]
fn a_mission_is_one_card() {
    let mut machine = missions();
    machine.missions.pop();
    machine.agents.truncate(4);
    let mut app = app("login-times");
    app.take(machine);
    app.kept.detail = Some(crate::kept::Detail::Cards);
    look(&mut app, "cards");
    // Nobody above them: side by side, and not among the sessions on their own.
    let mut alone = missions();
    alone.agents.remove(0);
    app.take(alone);
    look(&mut app, "missions");
}

#[test]
fn several_agents_hang_from_a_line_that_is_no_agent() {
    let app = app("index");
    let nodes: Vec<_> = app.snapshot.agents.iter().filter(|a| is_node(a)).collect();
    let [node] = nodes.as_slice() else {
        panic!("{nodes:?}")
    };
    assert_eq!(app.title(node), "search-cart");
    assert_eq!(node.parent.as_deref(), Some("lead"));
    assert_eq!(app.status(node), Status::Working);
    assert_eq!(app.summary(node), "1 working · 1 idle");
    // It wrote, or not yet.
    let role = |id: &str| crate::draw::role(app.agent(id).expect("listed"));
    assert_eq!((role("index"), role("box")), ("worker", "agent"));
    // Nothing is counted for it.
    assert_eq!(app.counts(), (0, 1));
    let mut app = app;
    app.selected = Some(node_id(&app));
    for key in ["w", "d", "f", "m", "L"] {
        app.note = None;
        // A refused `w` holds the text that follows it until a pause.
        app.now += crate::act::GUARD_MS;
        press(&mut app, key);
        let why = app.note.clone().unwrap_or_default();
        assert!(why.contains("select one of its agents"), "{key}: {why}");
    }
}

fn node_id(app: &App) -> String {
    let node = app.snapshot.agents.iter().find(|a| is_node(a));
    node.expect("a line above them").session_id.clone()
}

#[test]
fn a_branch_is_shown_once_something_is_on_it() {
    let app = app("checkout-slow");
    let branch = |id: &str| app.branch_of(app.agent(id).expect("listed"));
    assert_eq!(branch("checkout-slow"), Some("mission/checkout-slow"));
    assert_eq!(branch("login-times"), None);
}

#[test]
fn a_result_is_to_read_until_it_is_read_and_again_for_the_next_one() {
    let mut app = app("login-times");
    let status = |app: &App| app.status(app.agent("login-times").expect("listed"));
    assert_eq!(status(&app), Status::Result);
    app.result_is_read("login-times", 1);
    assert_eq!(status(&app), Status::Idle);
    let mut later = missions();
    later.missions[1].actions[1] = {
        let mut action = later.missions[1].actions[0].clone();
        action.id = 2;
        action.done_at = Some(NOW);
        action
    };
    app.take(later);
    assert_eq!(status(&app), Status::Result);
}

// ---- the zoom ---------------------------------------------------------------

fn zoomed(on: &str) -> App {
    let mut app = app(on);
    app.zoom.on = vec![on.to_owned()];
    app
}

/// To the release of the version, in its window, by the keys of the person.
fn to_release(app: &mut App) {
    press(app, "V");
    key(app, KeyCode::Down);
}

/// The same, up to what confirms it.
fn asks_release(app: &mut App) {
    to_release(app);
    assert_eq!(key(app, KeyCode::Enter), None, "it asks first");
}

fn change(app: &mut App, change: impl FnOnce(&mut volee_proto::ui::Snapshot)) {
    let mut machine = missions();
    change(&mut machine);
    app.take(machine);
    app.now += crate::act::GUARD_MS;
}

/// The version is ready, or its tag is out.
fn version(app: &mut App, tagged: bool) {
    version_with(app, tagged, |_| {});
}

/// The same, with something more to say of its mission.
fn version_with(app: &mut App, tagged: bool, more: impl FnOnce(&mut MissionCard)) {
    change(app, |machine| {
        let card = &mut machine.missions[2];
        for action in card.actions.iter_mut().filter(|a| !a.release) {
            action.state = Step::Done;
            action.result = Some("Fixed, with a test.".to_owned());
            action.done_at = Some(NOW - 600_000);
        }
        let version = card.version.as_mut().expect("a version");
        version.waits_for.clear();
        version.version.tagged_at = tagged.then_some(NOW);
        more(card);
        machine.agents[3].state = Some(volee_core::AgentState::Idle);
    });
}

#[test]
fn the_zoom_on_a_mission_is_its_actions() {
    let mut app = zoomed("checkout-slow");
    look(&mut app, "zoom");
    press(&mut app, "j");
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("▸ ○ 3"), "{shown}");
    assert!(shown.contains("s start"), "{shown}");
    // What volee says of who would do it is what is sent.
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("same agent · opus medium"), "{shown}");
}

#[test]
fn a_mission_whose_agent_is_starting_says_so_on_its_line() {
    let mut app = app("checkout-slow");
    let said = |app: &App| {
        let line = app.line_of("login-times").expect("a line");
        assert!(is_node(line));
        app.summary(line)
    };
    let starting = |app: &mut App, missed: Option<&str>| {
        change(app, |machine| {
            machine
                .agents
                .retain(|a| a.name.as_deref() != Some("login-times"));
            let card = &mut machine.missions[1];
            card.actions.truncate(1);
            let action = &mut card.actions[0];
            (action.state, action.result, action.done_at) = Default::default();
            action.agent = Some("launch-login-times".to_owned());
            action.missed = missed.map(str::to_owned);
        });
    };
    starting(&mut app, None);
    assert_eq!(said(&app), "its agent starts");
    starting(&mut app, Some("it was launched, and never came"));
    assert_eq!(said(&app), "no agent yet", "nobody comes");
}

#[test]
fn an_action_its_agent_did_not_get_says_why_and_starts_again() {
    let mut app = zoomed("checkout-slow");
    let third = |app: &mut App, missed: Option<&str>| {
        change(app, |machine| {
            let action = &mut machine.missions[0].actions[2];
            action.started_by = Some(volee_proto::work::Asker::person());
            action.agent = Some("launch-checkout-slow".to_owned());
            action.missed = missed.map(str::to_owned);
        });
    };
    third(&mut app, None);
    press(&mut app, "j");
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("on its way to its agent"), "{shown}");
    assert!(!shown.contains("s start"), "{shown}");
    press(&mut app, "s");
    assert_eq!(app.act.mode, Mode::None, "it is on its way");
    third(&mut app, Some("its session ended"));
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("not received: its session ended"), "{shown}");
    assert!(shown.contains("s start"), "{shown}");
    let Some(Effect::Call(Call::Act(asked))) = key(&mut app, KeyCode::Char('s')) else {
        panic!("it starts again")
    };
    assert!(
        matches!(asked.what, Change::Start { id: 3, .. }),
        "{asked:?}"
    );
}

#[test]
fn tests_nobody_saw_are_said_instead_of_ready_and_again_before_the_yes() {
    let mut app = zoomed("jumps");
    let of = |app: &mut App, why: Option<&str>| {
        version_with(app, false, |card| {
            let version = card.version.as_mut().expect("a version");
            version.tests_unknown = why.map(str::to_owned);
        });
    };
    of(&mut app, Some("no run seen"));
    look(&mut app, "version_untested");
    let shown = screen(&mut app, 80, 24);
    assert!(!shown.contains("ready"), "{shown}");
    asks_release(&mut app);
    look(&mut app, "version_untested_release");
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("Tests not known: no run seen."), "{shown}");
    let yes = |app: &mut App| match key(app, KeyCode::Char('y')) {
        Some(Effect::Call(Call::Act(asked))) => match asked.what {
            Change::Start { untested, .. } => untested,
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    // The daemon is told that the person read it, and only then.
    assert!(yes(&mut app.clone()));
    let mut seen = zoomed("jumps");
    of(&mut seen, None);
    asks_release(&mut seen);
    assert!(!yes(&mut seen));
    // Tests that ran out of date while the window was open are read first.
    asks_release(&mut seen);
    seen.by_itself(|app| of(app, Some("no run seen since the last change")));
    assert_eq!(key(&mut seen, KeyCode::Char('y')), None, "held");
}

#[test]
fn tests_that_failed_hold_a_release() {
    let mut app = zoomed("jumps");
    version_with(&mut app, false, |card| {
        let version = card.version.as_mut().expect("a version");
        version.waits_for = vec!["tests failed".to_owned()];
    });
    to_release(&mut app);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("not ready: tests failed"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(matches!(app.act.mode, Mode::Ask(_)), "nothing is asked");
}

#[test]
fn a_release_no_agent_got_starts_again() {
    let mut app = zoomed("jumps");
    version_with(&mut app, false, |card| {
        let release = card.actions.iter_mut().find(|a| a.release).expect("one");
        release.started_by = Some(volee_proto::work::Asker::person());
        release.missed = Some("its session ended".to_owned());
        card.version.as_mut().expect("a version").frozen = true;
    });
    look(&mut app, "version_missed");
    // The window opens on the number, which does not change any more.
    press(&mut app, "V");
    look(&mut app, "version_missed_window");
    press(&mut app, "9");
    key(&mut app, KeyCode::Backspace);
    app.paste("9.9.9");
    assert_eq!(key(&mut app, KeyCode::Enter), None, "nor is it sent");
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("number 0.25.1"), "{shown}");
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Enter);
    look(&mut app, "version_missed_again");
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("its agent did not get it"), "{shown}");
    press(&mut app, "y");
    assert_eq!(app.act.busy, Some("starting the release…"));
}

#[test]
fn a_mission_with_several_agents_keeps_their_cards_under_its_actions() {
    let mut app = app("index");
    let node = node_id(&app);
    app.selected = Some(node.clone());
    app.zoom.on = vec![node.clone()];
    look(&mut app, "zoom_several");
    press(&mut app, "jj");
    assert_ne!(
        app.selected,
        Some(node.clone()),
        "past the actions, its agents"
    );
    press(&mut app, "k");
    assert_eq!(app.selected, Some(node));
}

#[test]
fn a_version_says_what_it_waits_for_then_offers_its_release() {
    let mut app = zoomed("jumps");
    look(&mut app, "version");
    to_release(&mut app);
    look(&mut app, "version_waits");
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("1 in progress"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(matches!(app.act.mode, Mode::Ask(_)), "nothing is asked");
    key(&mut app, KeyCode::Esc);
    version(&mut app, false);
    look(&mut app, "version_ready");
    // A digit pressed by habit opens nothing.
    press(&mut app, "1");
    assert_eq!(app.act.mode, Mode::None);
    app.note = None;
    asks_release(&mut app);
    look(&mut app, "version_release");
    let started = key(&mut app, KeyCode::Char('y'));
    let Some(Effect::Call(Call::Act(asked))) = started else {
        panic!("{started:?}")
    };
    assert!(
        matches!(asked.what, Change::Start { id: 4, .. }),
        "{asked:?}"
    );
    version(&mut app, true);
    look(&mut app, "version_out");
    let closes = key(&mut app, KeyCode::Char('y'));
    assert_eq!(closes, Some(Effect::PlanClose("volee-0.25.1".to_owned())));
}

#[test]
fn what_nothing_undoes_waits_for_the_answer_to_its_agent() {
    // A `y` meant for that request closes no mission, and releases no version.
    for tagged in [false, true] {
        let mut app = zoomed("jumps");
        version(&mut app, tagged);
        let mut asks = crate::fixture::snapshot().decisions.remove(0);
        asks.session_id = "jumps".to_owned();
        app.snapshot.decisions = vec![asks];
        screen(&mut app, 200, 56);
        app.now += 5_000;
        if tagged {
            assert_eq!(key(&mut app, KeyCode::Char('y')), None);
            assert_eq!(app.act.mode, Mode::None);
            let why = format!("{:?} {:?}", app.note, app.overlay);
            assert!(why.contains("your answer first"), "{why}");
        } else {
            to_release(&mut app);
            let shown = screen(&mut app, 80, 24);
            assert!(shown.contains("your answer first"), "{shown}");
            assert_eq!(key(&mut app, KeyCode::Enter), None);
            assert!(matches!(app.act.mode, Mode::Ask(_)), "nothing is asked");
            key(&mut app, KeyCode::Esc);
        }
        // Another action may be written there all the same.
        app.overlay = None;
        app.now += 5_000;
        assert_eq!(key(&mut app, KeyCode::Char('a')), None);
        assert!(matches!(app.act.mode, Mode::Ask(_)), "{:?}", app.act.mode);
    }
}

#[test]
fn the_yes_to_a_release_does_not_answer_a_list_that_changed() {
    let mut app = zoomed("jumps");
    version(&mut app, false);
    asks_release(&mut app);
    app.by_itself(|app| app.take(missions()));
    assert_eq!(key(&mut app, KeyCode::Char('y')), None, "held");
    app.now += 4_000;
    assert_eq!(key(&mut app, KeyCode::Char('y')), None, "refused");
    let why = format!("{:?} {:?}", app.note, app.overlay);
    assert!(why.contains("not ready"), "{why}");
}

#[test]
fn the_window_of_a_version_opens_on_its_number_and_two_enters_never_release() {
    let mut app = zoomed("jumps");
    version(&mut app, false);
    press(&mut app, "V");
    look(&mut app, "version_window");
    // On the number, Enter is about the number.
    let first = key(&mut app, KeyCode::Enter);
    let Some(Effect::Call(Call::Act(asked))) = &first else {
        panic!("{first:?}")
    };
    assert!(matches!(asked.what, Change::Version { .. }), "{asked:?}");
    app.act.asking = false;
    app.act.busy = None;
    // On its release, a second one confirms nothing.
    asks_release(&mut app);
    for _ in 0..3 {
        assert_eq!(key(&mut app, KeyCode::Enter), None);
    }
    assert_eq!(app.act.mode, Mode::Release("volee-0.25.1".to_owned()));
    assert_eq!(app.act.busy, None);
    // Waiting is one key, and the window opens on the number again.
    key(&mut app, KeyCode::Esc);
    press(&mut app, "V");
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("▸ number"), "{shown}");
}

#[test]
fn a_number_that_was_not_saved_releases_nothing() {
    let mut app = zoomed("jumps");
    version(&mut app, false);
    press(&mut app, "V");
    key(&mut app, KeyCode::Backspace);
    press(&mut app, "2");
    key(&mut app, KeyCode::Tab);
    look(&mut app, "version_unsaved");
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("Save the number first"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(matches!(app.act.mode, Mode::Ask(_)), "nothing is asked");
    // What is typed or pasted there changes no number.
    press(&mut app, "7");
    app.paste("7");
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("number 0.25.2"), "{shown}");
    // Typed back as it was, there is nothing to save.
    key(&mut app, KeyCode::Up);
    key(&mut app, KeyCode::Backspace);
    press(&mut app, "1");
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Enter);
    assert!(matches!(app.act.mode, Mode::Release(_)));
}

#[test]
fn the_last_line_says_what_enter_does_on_each_line_of_a_version() {
    let last = |app: &mut App| {
        let shown = screen(app, 80, 24);
        shown.lines().last().unwrap().to_owned()
    };
    let mut app = zoomed("jumps");
    version(&mut app, false);
    press(&mut app, "V");
    assert!(
        last(&mut app).contains("INSERT   ↵ send"),
        "a number is typed"
    );
    key(&mut app, KeyCode::Down);
    let line = last(&mut app);
    assert!(line.contains("VERSION   ↵ release...   esc back"), "{line}");
    assert!(!line.contains("INSERT") && !line.contains("send"), "{line}");
    // Nothing leaves before the number is saved: `↵` does nothing there.
    key(&mut app, KeyCode::Up);
    key(&mut app, KeyCode::Backspace);
    press(&mut app, "2");
    key(&mut app, KeyCode::Down);
    let line = last(&mut app);
    assert!(line.contains("VERSION   ↑ number   esc back"), "{line}");
    assert!(!line.contains('↵'), "{line}");
}

#[test]
fn n_answers_nothing_to_a_release() {
    let mut app = zoomed("jumps");
    version(&mut app, false);
    asks_release(&mut app);
    press(&mut app, "nN");
    assert!(matches!(app.act.mode, Mode::Release(_)), "it stays");
    assert_eq!(app.act.busy, None);
}

// ---- the end of an action ---------------------------------------------------

fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

#[test]
fn the_end_of_an_action_offers_what_comes_next() {
    let mut app = app("login-times");
    key(&mut app, KeyCode::Char('o'));
    look(&mut app, "result");
    assert_eq!(app.kept.read.len(), 1, "it is read");
    // Another agent is proposed for what the words recognise only.
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("new agent · haiku low"), "{shown}");
    // What is shown is what is sent.
    let mut other = app.clone();
    let Some(Effect::Call(Call::Act(asked))) = starts(&mut other, '3') else {
        panic!("nothing started")
    };
    assert_eq!(
        asked.what,
        Change::Start {
            id: 4,
            model: Some("haiku".to_owned()),
            effort: Some("low".to_owned()),
            now: false,
            untested: false,
        }
    );
    // The same agent is named nothing.
    let mut other = app.clone();
    let Some(Effect::Call(Call::Act(asked))) = starts(&mut other, '2') else {
        panic!("nothing started")
    };
    assert!(matches!(
        asked.what,
        Change::Start {
            id: 3,
            model: None,
            effort: None,
            ..
        }
    ));
    // Changed by hand, it is another agent.
    press(&mut app, "e");
    key(&mut app, KeyCode::Tab);
    key(&mut app, KeyCode::Right);
    look(&mut app, "result_edit");
    // The first Enter ends the change: its line is chosen, and says who it is.
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    look(&mut app, "result_changed");
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("new agent · opus high"), "{shown}");
    assert!(shown.contains("↵ start 1"), "{shown}");
    let Some(Effect::Call(Call::Act(asked))) = key(&mut app, KeyCode::Enter) else {
        panic!("nothing started")
    };
    let Change::Start {
        id: 2,
        model: Some(model),
        effort: Some(effort),
        ..
    } = &asked.what
    else {
        panic!("{asked:?}")
    };
    assert_eq!((model.as_str(), effort.as_str()), ("opus", "high"));
}

#[test]
fn a_level_alone_never_replaces_an_agent_that_is_warm_and_not_heavy() {
    use volee_proto::weight::Cache;
    let proposed = |tokens: u64, minutes: i64, lifetime_secs: u32| {
        let mut app = app("login-times");
        let now = app.now;
        change(&mut app, |machine| {
            let mut agents = machine.agents.iter_mut();
            let agent = agents.find(|a| a.session_id == "login-times").unwrap();
            agent.context_tokens = Some(tokens);
            agent.context_window = None;
            agent.cache = Some(Cache::of(now - minutes * 60_000, lifetime_secs, now));
        });
        let card = app.card("login-times").unwrap().clone();
        app.doer(&card, "Rename the two config files", None, false)
    };
    let stays = proposed(60_000, 1, 3_600);
    assert!(!stays.new, "{}", stays.words());
    assert_eq!(stays.named(), (None, None), "nothing is named for it");
    assert!(proposed(250_000, 1, 3_600).new, "heavy");
    assert!(proposed(60_000, 90, 3_600).new, "cold");
}

/// The person chooses a step, reads it, and starts it.
fn starts(app: &mut App, digit: char) -> Option<Effect> {
    assert_eq!(key(app, KeyCode::Char(digit)), None, "it only chooses");
    assert!(matches!(app.act.mode, Mode::Next(_)));
    screen(app, 190, 50);
    key(app, KeyCode::Enter)
}

#[test]
fn a_digit_chooses_a_step_and_enter_starts_it() {
    let mut app = app("login-times");
    key(&mut app, KeyCode::Char('o'));
    screen(&mut app, 80, 24);
    // Nothing is chosen: Enter starts nothing, and says what opens the agent.
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let said = app.note.take().unwrap_or_default();
    assert!(said.contains("o opens its conversation"), "{said}");
    // A digit alone starts nothing, however often; the last one counts.
    assert_eq!(key(&mut app, KeyCode::Char('1')), None);
    assert_eq!(key(&mut app, KeyCode::Char('1')), None);
    assert_eq!(key(&mut app, KeyCode::Char('2')), None);
    assert_eq!(app.act.busy, None);
    look(&mut app, "result_chosen");
    assert_eq!(key(&mut app, KeyCode::Char('9')), None, "no such line");
    let started = key(&mut app, KeyCode::Enter);
    let Some(Effect::Call(Call::Act(asked))) = &started else {
        panic!("{started:?}")
    };
    assert!(
        matches!(asked.what, Change::Start { id: 3, .. }),
        "{asked:?}"
    );
}

#[test]
fn with_nothing_proposed_enter_starts_nothing_and_o_opens_the_conversation() {
    let mut app = app("login-times");
    change(&mut app, |machine| {
        machine.missions[1].actions.truncate(1);
    });
    key(&mut app, KeyCode::Char('o'));
    look(&mut app, "result_alone");
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let said = app.note.take().unwrap_or_default();
    assert!(said.contains("Nothing is proposed here"), "{said}");
    assert!(said.contains("o opens its conversation"), "{said}");
    assert!(matches!(app.act.mode, Mode::Next(_)), "it stays");
    let mut same = app.clone();
    let opened = key(&mut app, KeyCode::Char('o'));
    let session = "login-times".to_owned();
    let expected = same.view_agent(session, crate::live::ViewMode::Normal);
    assert!(opened.is_some());
    assert_eq!(opened, expected);
}

#[test]
fn in_a_result_a_asks_for_something_else_and_n_goes_to_who_waits() {
    let mut app = app("login-times");
    key(&mut app, KeyCode::Char('o'));
    let mut other = app.clone();
    press(&mut other, "a");
    assert!(matches!(other.act.mode, Mode::Ask(_)));
    press(&mut app, "n");
    assert!(!matches!(app.act.mode, Mode::Next(_) | Mode::Ask(_)));
}

#[test]
fn a_choice_follows_its_step_and_goes_with_it() {
    let mut app = app("login-times");
    key(&mut app, KeyCode::Char('o'));
    screen(&mut app, 190, 50);
    press(&mut app, "2");
    // The first line goes: what was chosen is on the first line now.
    let without = |app: &mut App, at: usize| {
        app.by_itself(|app| {
            let mut machine = missions();
            machine.missions[1].actions.remove(at);
            app.take(machine)
        });
        app.now += 4_000;
        screen(app, 190, 50);
    };
    let mut other = app.clone();
    without(&mut other, 1);
    let started = key(&mut other, KeyCode::Enter);
    let Some(Effect::Call(Call::Act(asked))) = &started else {
        panic!("{started:?}")
    };
    assert!(
        matches!(asked.what, Change::Start { id: 3, .. }),
        "{asked:?}"
    );
    // It goes itself: what took its line is not chosen.
    without(&mut app, 2);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let said = app.note.take().unwrap_or_default();
    assert!(said.contains("Nothing is chosen"), "{said}");
}

#[test]
fn a_digit_never_starts_what_just_took_its_line() {
    let mut app = app("login-times");
    key(&mut app, KeyCode::Char('o'));
    app.by_itself(|app| {
        let mut machine = missions();
        machine.missions[1].actions.remove(1);
        app.take(machine)
    });
    assert_eq!(key(&mut app, KeyCode::Char('1')), None);
    assert!(app.dropped_words().is_some());
}

#[test]
fn a_mission_that_wrote_nothing_closes_at_once_and_only_then() {
    let mut app = app("login-times");
    key(&mut app, KeyCode::Char('o'));
    let mission = "login-times".to_owned();
    assert_eq!(
        key(&mut app, KeyCode::Char('c')),
        Some(Effect::PlanClose(mission.clone()))
    );
    let plan = crate::close::Plan {
        mission: mission.clone(),
        ..crate::close::Plan::default()
    };
    // Something would stay: the window says it first.
    let mut other = app.clone();
    let kept = crate::close::Plan {
        untouched: vec![crate::close::Note::default()],
        ..plan.clone()
    };
    assert_eq!(other.can_close(&mission, Ok(kept)), None);
    assert!(matches!(other.act.mode, Mode::CloseMission { .. }));
    // Something was written meanwhile.
    let mut other = app.clone();
    change(&mut other, |machine| {
        machine.missions[1].trees[0].shown = true;
    });
    assert_eq!(other.can_close(&mission, Ok(plan.clone())), None);
    assert!(matches!(
        app.can_close(&mission, Ok(plan)),
        Some(Effect::Close(..))
    ));
}

#[test]
fn one_more_action_is_asked_with_who_would_do_it() {
    let mut app = zoomed("checkout-slow");
    press(&mut app, "a");
    app.paste("Rename the two config files");
    look(&mut app, "ask");
    let Some(Effect::Call(Call::Act(asked))) = key(&mut app, KeyCode::Enter) else {
        panic!("nothing asked")
    };
    let Change::Ask { words, model, .. } = &asked.what else {
        panic!("{asked:?}")
    };
    assert_eq!(words, "Rename the two config files");
    assert_eq!(model.as_deref(), Some("haiku"));
    // Refused, the words are given back.
    let refused = Answer {
        message: "the list is closed".to_owned(),
        ..Answer::default()
    };
    app.reply(crate::act::Reply::Changed(asked, Box::new(refused)));
    assert!(screen(&mut app, 100, 30).contains("Rename the two config files"));
}

#[test]
fn the_number_of_a_version_is_changed_from_its_zoom() {
    let mut app = zoomed("jumps");
    press(&mut app, "V");
    key(&mut app, KeyCode::Backspace);
    press(&mut app, "2");
    look(&mut app, "number");
    let Some(Effect::Call(Call::Act(asked))) = key(&mut app, KeyCode::Enter) else {
        panic!("nothing asked")
    };
    assert_eq!(
        asked.what,
        Change::Version {
            number: "0.25.2".to_owned()
        }
    );
}

#[test]
fn the_work_of_a_mission_that_nobody_took_can_be_set_aside() {
    use crate::can::Do;
    let mut app = app("checkout-slow");
    assert!(app.can(Do::SetAside).is_err(), "its agent runs");
    change(&mut app, |snapshot| {
        for agent in &mut snapshot.agents {
            if agent.session_id == "checkout-slow" {
                agent.alive = false;
                agent.wrote = true;
                agent.parent = None;
            }
        }
    });
    assert_eq!(app.can(Do::SetAside), Ok(()));
    app.reply(crate::act::Reply::Aside(volee_proto::act::Aside {
        ok: true,
        path: "/work/shop/.claude/worktrees/cart".into(),
        branch: "mission/cart".to_owned(),
        tip: "4be19c70aa11".to_owned(),
        ahead: 1,
        closes: Some("cart".to_owned()),
        ..volee_proto::act::Aside::default()
    }));
    let shown = screen(&mut app, 80, 24);
    assert!(
        shown.contains("The mission cart, which was only"),
        "{shown}"
    );
}

#[test]
fn what_comes_next_is_whole_on_screen_and_the_result_is_cut() {
    let mut app = app("login-times");
    change(&mut app, |snapshot| {
        let card = snapshot.missions.iter_mut();
        for card in card.filter(|card| card.name == "login-times") {
            card.actions[0].result = Some("One more line of the answer.\n".repeat(40));
            for action in &mut card.actions[1..] {
                action.goal = "A goal so long that it takes more than two lines. ".repeat(5);
            }
        }
    });
    press(&mut app, "o");
    for (width, height) in SIZES {
        let shown = screen(&mut app, width, height);
        for needle in [
            "1  ",
            "3  ",
            "a  Something else",
            "c  Close",
            "more lines (j)",
            "1-3 choose",
        ] {
            assert!(shown.contains(needle), "{needle} {width}x{height}\n{shown}");
        }
    }
}

#[test]
fn what_was_said_of_a_mission_goes_with_the_selection() {
    let mut app = app("login-times");
    let asked = volee_proto::work::ActParams {
        mission: "login-times".to_owned(),
        what: Change::Start {
            id: 2,
            model: None,
            effort: None,
            now: false,
            untested: false,
        },
        by: None,
        key: String::new(),
    };
    let answer = Answer {
        ok: true,
        message: "Action 2 is started.".to_owned(),
        ..Answer::default()
    };
    app.reply(crate::act::Reply::Changed(
        Box::new(asked),
        Box::new(answer),
    ));
    press(&mut app, "?");
    assert!(app.note.is_some(), "the same mission");
    press(&mut app, "?");
    app.selected = Some("checkout-slow".to_owned());
    press(&mut app, "+");
    assert_eq!(app.note, None);
}

#[test]
fn a_result_cut_at_its_first_line_says_so() {
    let mut app = zoomed("login-times");
    change(&mut app, |m| {
        m.missions[1].actions[0].result =
            Some("The totals are right.\nExcept with a discount: 3 of 10 are wrong.".to_owned());
    });
    let shown = screen(&mut app, 190, 50);
    let line = shown
        .lines()
        .find(|l| l.contains("The totals are right.") && l.contains("┃"));
    assert!(
        line.expect("its first line").contains("… (o)"),
        "nothing says there is more"
    );
}

#[test]
fn reading_an_old_result_leaves_the_new_one_to_read() {
    let mut app = zoomed("checkout-slow");
    change(&mut app, |m| {
        for (at, action) in m.missions[0].actions.iter_mut().enumerate().take(2) {
            action.state = Step::Done;
            action.result = Some(format!("result {}", at + 1));
            action.done_at = Some(NOW - 1000 + i64::try_from(at).unwrap());
        }
    });
    let unread = |app: &App| {
        app.result_to_read(app.card("checkout-slow").unwrap())
            .map(|a| a.id)
    };
    assert_eq!(unread(&app), Some(2));
    app.open_result("checkout-slow", 1);
    assert_eq!(unread(&app), Some(2), "only the first was opened");
}

#[test]
fn what_no_digit_starts_is_still_said() {
    let mut app = app("login-times");
    change(&mut app, |m| {
        let one = m.missions[1].actions[1].clone();
        for id in 20..32 {
            let mut more = one.clone();
            (more.id, more.goal) = (id, format!("proposal number {id}"));
            m.missions[1].actions.push(more);
        }
    });
    key(&mut app, KeyCode::Char('o'));
    let shown = screen(&mut app, 190, 50);
    assert!(
        shown.contains("proposal number 31") || shown.contains("more"),
        "left out in silence"
    );
}

#[test]
fn a_mission_whose_work_is_not_in_main_is_not_delivered() {
    for (width, height) in SIZES {
        let mut app = zoomed("checkout-slow");
        change(&mut app, |m| {
            let agent = m
                .agents
                .iter_mut()
                .find(|a| a.session_id == "checkout-slow")
                .unwrap();
            agent.on_mission = Some(volee_proto::ui::OnMission::Delivered);
        });
        let shown = screen(&mut app, width, height);
        assert!(!shown.contains("delivered"), "{width}");
    }
}

#[test]
fn a_model_can_be_chosen_when_that_of_the_agent_is_not_known() {
    let mut app = app("login-times");
    change(&mut app, |m| {
        let agent = m
            .agents
            .iter_mut()
            .find(|a| a.session_id == "login-times")
            .unwrap();
        agent.model = None;
    });
    key(&mut app, KeyCode::Char('o'));
    press(&mut app, "e");
    key(&mut app, KeyCode::Right);
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("‹ haiku ›"), "the arrow did nothing");
}

#[test]
fn two_keys_start_an_action_once() {
    let mut app = zoomed("login-times");
    press(&mut app, "j");
    let first = key(&mut app, KeyCode::Char('s'));
    let second = key(&mut app, KeyCode::Char('s'));
    assert!(first.is_some() && second.is_none(), "asked twice");
}

/// What its agent asked, or seems to wait for, holds what was chosen: the list says
/// so, and how it ends.
#[test]
fn an_action_that_is_held_says_by_what_and_how_it_ends() {
    use volee_proto::ui::WaitsForPerson;

    let held = |chosen: bool, waits: Option<bool>| {
        let mut app = zoomed("login-times");
        change(&mut app, |machine| {
            let action = &mut machine.missions[1].actions[1];
            action.started_by = chosen.then(volee_proto::work::Asker::person);
            let mut agents = machine.agents.iter_mut();
            let agent = agents.find(|a| a.session_id == "login-times").unwrap();
            agent.waits_for_person = waits.map(|declared| WaitsForPerson {
                since: NOW,
                why: "It waits for your yes.".to_owned(),
                declared,
            });
        });
        screen(&mut app, 190, 50)
    };
    let guess = held(true, Some(false));
    assert!(
        guess.contains("held: it seems to wait for you · w write · x it does not"),
        "{guess}"
    );
    let said = held(true, Some(true));
    assert!(said.contains("held: its agent waits for you"), "{said}");
    // Nothing is held: nobody chose it, or nobody waits.
    for shown in [held(false, Some(false)), held(true, None)] {
        assert!(!shown.contains("held: "), "{shown}");
    }
}

#[test]
fn an_action_that_waits_for_its_agent_says_which() {
    for (width, height) in [(280, 84), (200, 56), (120, 40), (80, 24)] {
        let mut app = zoomed("login-times");
        change(&mut app, |machine| {
            let mut agents = machine.agents.iter_mut();
            let agent = agents.find(|a| a.session_id == "login-times").unwrap();
            agent.launch = Some("l-login".to_owned());
            let action = &mut machine.missions[1].actions[1];
            action.started_by = Some(volee_proto::work::Asker::person());
            action.named = Some("l-login".to_owned());
        });
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("waits for login-times"), "{shown}");
        assert!(!shown.contains("once its agent is free"), "{shown}");
    }
}

#[test]
fn the_zoom_stays_on_the_mission_when_another_agent_goes_on() {
    let mut app = zoomed("login-times");
    assert!(app.sheet().is_some());
    change(&mut app, |m| {
        let at = m
            .agents
            .iter()
            .position(|a| a.session_id == "login-times")
            .unwrap();
        let mut next = m.agents[at].clone();
        m.agents[at].alive = false;
        next.session_id = "login-times-2".to_owned();
        next.name = Some("login-times-2".to_owned());
        next.launch = Some("launch-2".to_owned());
        m.agents.push(next);
    });
    assert!(app.sheet().is_some(), "the actions left the screen");
}

#[test]
fn the_band_counts_the_missions_listed() {
    let mut app = app("login-times");
    let band = |app: &mut App| {
        let shown = screen(app, 190, 50);
        shown
            .lines()
            .find(|l| l.contains("missions "))
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let before = band(&mut app);
    change(&mut app, |m| {
        m.agents
            .iter_mut()
            .find(|a| a.session_id == "login-times")
            .unwrap()
            .alive = false;
    });
    assert_eq!(app.section(Section::Missions).len(), 4);
    assert_eq!(band(&mut app), before, "still listed, no longer counted");
}

#[test]
fn who_does_it_never_changes_under_the_enter_of_an_ask() {
    let mut app = zoomed("checkout-slow");
    press(&mut app, "a");
    press(&mut app, "Fix the names");
    app.now += 2_000;
    app.by_itself(|app| {
        let mut m = missions();
        m.agents
            .iter_mut()
            .find(|a| a.session_id == "checkout-slow")
            .unwrap()
            .alive = false;
        app.take(m)
    });
    let after = screen(&mut app, 100, 30);
    assert!(after.contains("new agent"), "{after}");
    let sent = key(&mut app, KeyCode::Enter);
    assert!(sent.is_none(), "read as the same agent, sent for a new one");
}
#[test]
fn nothing_goes_while_a_request_is_on_its_way() {
    let mut app = zoomed("login-times");
    press(&mut app, "j");
    let Some(Effect::Call(Call::Act(asked))) = key(&mut app, KeyCode::Char('s')) else {
        panic!("asked");
    };
    press(&mut app, "a");
    press(&mut app, "Fix the names");
    assert_eq!(key(&mut app, KeyCode::Enter), None, "one at a time");
    assert!(matches!(&app.act.mode, Mode::Ask(ask) if ask.text == "Fix the names"));
    app.act.mode = Mode::None;
    let done = Answer {
        ok: true,
        message: "action 2 is started: login-times gets it now".to_owned(),
        action: Some(volee_proto::work::ActionRef {
            id: 2,
            ..Default::default()
        }),
        ..Answer::default()
    };
    app.change_answered(&asked, done);
    let said = |app: &mut App| screen(app, 190, 50).contains("gets it now");
    key(&mut app, KeyCode::Null);
    assert!(said(&mut app));
    // Before the daemon sent the mission again.
    let mut again = app.clone();
    assert_eq!(key(&mut again, KeyCode::Char('s')), None, "it is started");
    change(&mut app, |m| {
        let action = &mut m.missions[1].actions[1];
        action.state = Step::Doing;
        action.started_by = Some(volee_proto::work::Asker::person());
    });
    key(&mut app, KeyCode::Null);
    assert!(!said(&mut app), "its agent has it");
}

#[test]
fn an_action_never_reads_default() {
    let mut app = zoomed("checkout-slow");
    change(&mut app, |m| {
        let mut agents = m.agents.iter_mut();
        let agent = agents.find(|a| a.session_id == "checkout-slow");
        let agent = agent.expect("there");
        (agent.model, agent.effort) = (None, None);
    });
    press(&mut app, "a");
    press(&mut app, "Fix the names");
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("‹ as it is ›") && !shown.contains("default"),
        "{shown}"
    );
    // Only the effort is chosen: the model volee takes is said, and sent.
    key(&mut app, KeyCode::Tab);
    key(&mut app, KeyCode::Tab);
    key(&mut app, KeyCode::Right);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("new agent · opus low"), "{shown}");
    let Some(Effect::Call(Call::Act(asked))) = key(&mut app, KeyCode::Enter) else {
        panic!("asked");
    };
    let Change::Ask { model, effort, .. } = asked.what else {
        panic!("{:?}", asked.what);
    };
    assert_eq!(
        (model.as_deref(), effort.as_deref()),
        (Some("opus"), Some("low"))
    );
}

#[test]
fn one_that_hands_its_work_over_says_where_it_is() {
    let mut app = app("checkout-slow");
    change(&mut app, |m| {
        let mut agents = m.agents.iter_mut();
        let agent = agents.find(|a| a.session_id == "checkout-slow");
        let agent = agent.expect("there");
        agent.branch = Some("mission/checkout-slow".to_owned());
        agent.base.clone_from(&agent.branch);
        agent.on_mission = Some(volee_proto::ui::OnMission::Delivered);
        agent.changes = Some(volee_proto::ui::Changes::default());
        agent.wrote = true;
    });
    let agent = app.agent("checkout-slow").expect("there");
    assert_eq!(app.work_of(agent, 40), "in mission/checkout-slow");
}

#[test]
fn the_panel_says_a_result_is_cut_only_when_it_is() {
    let mut app = app("login-times");
    let more = "M shows the whole of it";
    for (result, cut) in [
        ("One line.".to_owned(), false),
        ("1\n2\n3\n4".to_owned(), true),
        ("wide ".repeat(120), true),
    ] {
        change(&mut app, |m| {
            let mut cards = m.missions.iter_mut();
            let card = cards.find(|card| card.name == "login-times");
            for action in &mut card.expect("there").actions {
                if let Some(said) = &mut action.result {
                    said.clone_from(&result);
                }
            }
        });
        for (width, height) in [(190, 50), (280, 84)] {
            let shown = screen(&mut app, width, height);
            assert_eq!(shown.matches(more).count(), usize::from(cut), "{shown}");
        }
    }
}

/// The sessions of two missions ended: one said what came of it, the other
/// both of its actions.
fn ended(on: &str) -> App {
    let mut app = app(on);
    end_two(&mut app, |_| {});
    app
}

/// The same, with something more to say of them.
fn end_two(app: &mut App, more: impl FnOnce(&mut volee_proto::ui::Snapshot)) {
    change(app, |machine| {
        for card in &mut machine.missions {
            if card.name != "search-cart" {
                continue;
            }
            for (action, at) in card.actions.iter_mut().zip([NOW - 9_000, NOW - 8_000]) {
                action.state = Step::Done;
                action.done_at = Some(at);
                action.result = Some("Done and merged.".to_owned());
            }
        }
        let of = ["login-times", "search-cart"];
        for agent in &mut machine.agents {
            if agent.mission.as_deref().is_some_and(|m| of.contains(&m)) {
                agent.alive = false;
                agent.state = Some(volee_core::AgentState::Stopped);
            }
        }
        more(machine);
    });
}

fn read_all(app: &mut App) {
    app.result_is_read("login-times", 1);
    app.result_is_read("search-cart", 2);
}

fn birds(app: &App) -> Vec<String> {
    let agents = app.snapshot.agents.iter();
    let here = agents.filter(|a| app.perches(a));
    here.map(App::name).collect()
}

#[test]
fn a_mission_that_is_over_leaves_the_tree_and_the_birds_once_it_is_read() {
    let mut app = ended("lead");
    let node = node_id(&app);
    let drawn = |app: &App| {
        let rows = crate::tree::rows(app).into_iter();
        rows.filter_map(|row| row.id).collect::<Vec<_>>()
    };
    // Something came of them that nobody read.
    assert_eq!(app.over(), Vec::<String>::new());
    assert!(drawn(&app).contains(&node));
    assert!(birds(&app).contains(&"index".to_owned()));
    read_all(&mut app);
    assert_eq!(app.over(), ["login-times", "search-cart"]);
    assert!(!drawn(&app).contains(&node));
    assert!(!drawn(&app).contains(&"login-times".to_owned()));
    for gone in ["login-times", "index", "box", "search-cart"] {
        assert!(!birds(&app).contains(&gone.to_owned()), "{gone}");
    }
    assert!(birds(&app).contains(&"checkout-slow".to_owned()));
    // They stay in MISSIONS and in All, and are drawn together when selected.
    let listed: Vec<String> = app
        .section(Section::Missions)
        .into_iter()
        .map(App::name)
        .collect();
    assert!(listed.contains(&"login-times".to_owned()));
    app.selected = Some(node.clone());
    let beside = drawn(&app);
    assert!(beside.contains(&"login-times".to_owned()) && beside.contains(&node));
    assert!(!beside.contains(&"lead".to_owned()), "{beside:?}");
    look(&mut app, "over_tree");
    // The card of a mission nobody leads says how to close it.
    assert!(screen(&mut app, 80, 24).contains("space a c close"));
    key(&mut app, KeyCode::Char('2'));
    look(&mut app, "over_all");
}

#[test]
fn a_mission_that_still_has_something_is_not_over() {
    let still = |change_it: fn(&mut MissionCard)| {
        let mut app = ended("lead");
        read_all(&mut app);
        end_two(&mut app, |machine| {
            let mut cards = machine.missions.iter_mut();
            change_it(cards.find(|c| c.name == "login-times").unwrap());
        });
        !app.over().contains(&"login-times".to_owned())
    };
    assert!(!still(|_| {}));
    assert!(still(|card| card.actions[0].result = None), "no result");
    assert!(
        still(|card| card.actions[1].origin = Origin::Asked),
        "asked"
    );
    assert!(still(|card| card.actions[1].state = Step::Doing), "doing");
    let chosen = |card: &mut MissionCard| {
        card.actions[1].started_by = Some(volee_proto::work::Asker::person());
    };
    assert!(still(chosen), "chosen");
    // Its session runs, or left commits nobody took.
    for (alive, finished) in [(true, false), (false, true)] {
        let mut app = ended("lead");
        read_all(&mut app);
        end_two(&mut app, |machine| {
            for agent in &mut machine.agents {
                if agent.session_id == "login-times" {
                    (agent.alive, agent.finished) = (alive, finished);
                }
            }
        });
        assert_eq!(app.over(), ["search-cart"]);
    }
    // Cut in the middle of a turn: files not committed, commits not merged.
    let left = |dirty: bool, ahead: u32, merged: bool| {
        let mut app = ended("lead");
        read_all(&mut app);
        end_two(&mut app, |machine| {
            let mut agents = machine.agents.iter_mut();
            let agent = agents.find(|a| a.session_id == "login-times").unwrap();
            agent.changes = Some(volee_proto::ui::Changes {
                ahead,
                dirty,
                merged,
                ..volee_proto::ui::Changes::default()
            });
        });
        app.over().contains(&"login-times".to_owned())
    };
    assert!(!left(true, 0, false), "not committed");
    assert!(!left(true, 1, true), "merged, then changed");
    assert!(!left(false, 2, false), "not merged");
    assert!(left(false, 2, true), "merged");
    // No agent is left to say what its branch became.
    let alone = |shown: bool| {
        let mut app = ended("lead");
        read_all(&mut app);
        end_two(&mut app, |machine| {
            machine.agents.retain(|a| a.session_id != "login-times");
            let mut cards = machine.missions.iter_mut();
            let card = cards.find(|c| c.name == "login-times").unwrap();
            card.trees = vec![volee_proto::work::TreeCard {
                shown,
                ..volee_proto::work::TreeCard::default()
            }];
        });
        app.over().contains(&"login-times".to_owned())
    };
    assert!(!alone(true), "a branch that was used");
    assert!(alone(false), "nothing was ever on it");
}

#[test]
fn one_yes_closes_every_mission_that_is_over_and_loses_nothing() {
    let mut app = ended("login-times");
    read_all(&mut app);
    let names = vec!["login-times".to_owned(), "search-cart".to_owned()];
    press(&mut app, " a");
    assert!(screen(&mut app, 100, 30).contains("close finished"));
    let asked = key(&mut app, KeyCode::Char('z'));
    assert_eq!(asked, Some(Effect::PlanOver(1, names.clone())));
    // Nothing goes before the machine was looked at.
    app.now += 1_000;
    assert_eq!(key(&mut app, KeyCode::Char('y')), None);
    let plan = |name: &str| crate::close::Plan {
        mission: name.to_owned(),
        ..crate::close::Plan::default()
    };
    let held = crate::close::Plan {
        kept: vec![crate::close::Note {
            name: "box".to_owned(),
            why: "it has uncommitted changes".to_owned(),
            ..crate::close::Note::default()
        }],
        ..plan(&names[1])
    };
    let found = vec![
        (names[0].clone(), Ok(plan(&names[0]))),
        (names[1].clone(), Ok(held)),
    ];
    app.by_itself(|app| app.can_close_over(1, found));
    look(&mut app, "over_asked");
    assert_eq!(key(&mut app, KeyCode::Char('y')), None, "too early");
    app.now += 1_000;
    screen(&mut app, 100, 30);
    // One that went on while the window was read stays open, and is named.
    let mut other = app.clone();
    end_two(&mut other, |machine| {
        machine.missions[1].actions[1].origin = Origin::Asked;
    });
    other.now += 1_000;
    screen(&mut other, 100, 30);
    assert_eq!(key(&mut other, KeyCode::Char('y')), None);
    let yes = key(&mut app, KeyCode::Char('y'));
    assert_eq!(
        yes,
        Some(Effect::CloseOver(vec![plan("login-times")], vec![]))
    );
}

#[test]
fn a_renamed_mission_that_does_not_close_is_said_with_its_new_name() {
    let mut app = app("login-times");
    key(&mut app, KeyCode::Char('o'));
    key(&mut app, KeyCode::Char('c'));
    let kept = crate::close::Plan {
        mission: "login-times".to_owned(),
        untouched: vec![crate::close::Note::default()],
        ..crate::close::Plan::default()
    };
    assert_eq!(app.can_close("login-times", Ok(kept)), None);
    // Its agent went on while the line was typed.
    change(&mut app, |machine| {
        machine.missions[1].shown = Some("faster-login".to_owned());
        let of = |a: &&mut volee_proto::ui::UiAgent| a.mission.as_deref() == Some("login-times");
        for agent in machine.agents.iter_mut().filter(of) {
            agent.state = Some(volee_core::AgentState::Working);
        }
    });
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let Mode::Gone { title, .. } = &app.act.mode else {
        panic!("it did not close: {:?}", app.act.mode)
    };
    assert_eq!(title, "close mission faster-login");
}

#[test]
fn an_opinion_nobody_gave_is_said_where_a_renamed_mission_closes() {
    let plan = crate::close::Plan {
        mission: "login-times".to_owned(),
        called: Some("faster-login".to_owned()),
        unanswered: 1,
        ..crate::close::Plan::default()
    };
    let renamed = |machine: &mut volee_proto::ui::Snapshot| {
        machine.missions[1].shown = Some("faster-login".to_owned());
    };
    // From its result: the window comes first.
    let mut app = app("login-times");
    change(&mut app, renamed);
    key(&mut app, KeyCode::Char('o'));
    key(&mut app, KeyCode::Char('c'));
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("Looking at what closing"), "{shown}");
    assert!(
        !shown.contains("↵ close"),
        "nothing to agree to yet: {shown}"
    );
    assert_eq!(app.can_close("login-times", Ok(plan.clone())), None);
    for (width, height) in SIZES {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("close mission faster-login?"), "{shown}");
        assert!(shown.contains("1 opinion asked, not answered"), "{shown}");
    }
    // With all those that are over, it stays open.
    let mut app = ended("login-times");
    end_two(&mut app, renamed);
    read_all(&mut app);
    press(&mut app, " a");
    key(&mut app, KeyCode::Char('z'));
    let look = app.act.look;
    let found = vec![("login-times".to_owned(), Ok(plan))];
    app.by_itself(|app| app.can_close_over(look, found));
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("STAYS OPEN · 1"), "{shown}");
    assert!(shown.contains("faster-login"), "{shown}");
    assert!(shown.contains("1 opinion asked, not answered"), "{shown}");
}

#[test]
fn a_renamed_mission_that_went_on_is_said_with_its_new_name() {
    let mut app = ended("login-times");
    read_all(&mut app);
    let plan = crate::close::Plan {
        mission: "search-cart".to_owned(),
        called: Some("faster-search".to_owned()),
        ..crate::close::Plan::default()
    };
    press(&mut app, " a");
    key(&mut app, KeyCode::Char('z'));
    let look = app.act.look;
    let found = vec![("search-cart".to_owned(), Ok(plan))];
    app.by_itself(|app| app.can_close_over(look, found));
    end_two(&mut app, |machine| {
        let mut cards = machine.missions.iter_mut();
        let card = cards.find(|c| c.name == "search-cart").unwrap();
        card.shown = Some("faster-search".to_owned());
        card.actions[1].state = Step::Doing;
    });
    app.now += 1_000;
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("faster-search"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Char('y')), None);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("faster-search stays open:"), "{shown}");
    assert!(!shown.contains("search-cart stays open"), "{shown}");
}

#[test]
fn a_mission_is_judged_again_right_before_the_grouped_close() {
    use crate::act::over::again;
    let plan = |name: &str| crate::close::Plan {
        mission: name.to_owned(),
        ..crate::close::Plan::default()
    };
    let mut app = ended("login-times");
    end_two(&mut app, |_| {});
    let read = plan("login-times");
    let now = |change: &dyn Fn(&mut volee_proto::ui::Snapshot)| {
        let mut now = app.snapshot.clone();
        change(&mut now);
        now
    };
    let still = now(&|_| {});
    assert_eq!(again(&still, &read, Ok(read.clone())), Ok(read.clone()));
    let runs = now(&|now| {
        let mut agents = now.agents.iter_mut();
        agents
            .find(|a| a.session_id == "login-times")
            .unwrap()
            .alive = true;
    });
    let why = again(&runs, &read, Ok(read.clone())).unwrap_err();
    assert_eq!(why, "its agent login-times is back");
    let started = now(&|now| {
        let mut cards = now.missions.iter_mut();
        cards.find(|c| c.name == "login-times").unwrap().actions[1].state = Step::Doing;
    });
    let why = again(&started, &read, Ok(read.clone())).unwrap_err();
    assert_eq!(why, "an action was started");
    let gone = now(&|now| now.missions.retain(|c| c.name != "login-times"));
    assert!(again(&gone, &read, Ok(read.clone())).is_err());
    let back = crate::close::Plan {
        programs: vec![crate::close::programs::Program::default()],
        ..read.clone()
    };
    let why = again(&still, &read, Ok(back)).unwrap_err();
    assert!(why.starts_with("its agent is back"), "{why}");
    let holds = crate::close::Plan {
        kept: vec![crate::close::Note {
            name: "box".to_owned(),
            why: "it has uncommitted changes".to_owned(),
            ..crate::close::Note::default()
        }],
        ..read.clone()
    };
    let why = again(&still, &read, Ok(holds)).unwrap_err();
    assert!(why.contains("uncommitted"), "{why}");
    let other = crate::close::Plan {
        tidy: vec![crate::close::Tidy::default()],
        ..read.clone()
    };
    assert!(again(&still, &read, Ok(other)).is_err(), "it was not read");
}

#[test]
fn the_window_says_which_agent_runs_and_takes_only_its_own_look() {
    let mut app = ended("login-times");
    read_all(&mut app);
    press(&mut app, " az");
    key(&mut app, KeyCode::Esc);
    app.now += 60_000;
    screen(&mut app, 80, 24);
    press(&mut app, " az");
    let found = |stop: bool| {
        let looked = app.over().into_iter().map(|name| {
            let stop = stop.then(|| crate::close::Stop {
                name: name.clone(),
                session: name.clone(),
                cwd: "/shop".into(),
                target: crate::end::Target::Pane {
                    multiplexer: "tmux",
                    pid: 4242,
                },
            });
            let plan = crate::close::Plan {
                mission: name.clone(),
                stop: stop.into_iter().collect(),
                ..crate::close::Plan::default()
            };
            (name, Ok(plan))
        });
        looked.collect::<Vec<_>>()
    };
    let (old, new) = (found(false), found(true));
    app.by_itself(|app| app.can_close_over(1, old));
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("Looking at what closing"));
    assert!(!shown.contains("y yes"), "nothing to agree to yet: {shown}");
    app.by_itself(|app| app.can_close_over(2, new));
    let shown = screen(&mut app, 80, 24);
    assert!(
        shown.contains("Its agent login-times runs: closing would stop it."),
        "{shown}"
    );
}

/// Every open mission has one line, whoever is there to do it.
#[test]
fn an_open_mission_has_one_line_and_keeps_the_selection_and_the_zoom() {
    type Change = fn(&mut volee_proto::ui::Snapshot);
    fn its(m: &mut volee_proto::ui::Snapshot) -> &mut volee_proto::ui::UiAgent {
        let mut agents = m.agents.iter_mut();
        agents.find(|a| a.session_id == "login-times").unwrap()
    }
    fn ended(m: &mut volee_proto::ui::Snapshot) {
        let agent = its(m);
        (agent.alive, agent.state, agent.finished, agent.kept) = (false, None, false, false);
    }
    let ways: [(&str, Change); 6] = [
        ("its next agent is on its way", |m| {
            ended(m);
            let next = &mut m.missions[1].actions[1];
            (next.origin, next.agent) = (Origin::Proposed, Some("launch-2".to_owned()));
        }),
        ("its agent is listed no more", |m| {
            m.agents.retain(|a| a.session_id != "login-times");
        }),
        ("its agent was linked elsewhere", |m| {
            let agent = its(m);
            (agent.mission, agent.place) = (None, volee_proto::ui::Place::Own);
        }),
        ("its first agent starts", |m| {
            m.agents.retain(|a| a.session_id != "login-times");
            m.missions[1].actions.truncate(1);
            let first = &mut m.missions[1].actions[0];
            (first.state, first.agent) = (Step::Next, Some("launch-1".to_owned()));
        }),
        ("nothing was ever asked of it", |m| {
            m.agents.retain(|a| a.session_id != "login-times");
            m.missions[1].actions.clear();
        }),
        ("another one took over beside the first", |m| {
            ended(m);
            let mut next = its(m).clone();
            (next.alive, next.kept) = (true, true);
            next.session_id = "login-times-2".to_owned();
            m.agents.push(next);
        }),
    ];
    for (why, then) in ways {
        for zoom in [true, false] {
            let mut app = if zoom {
                zoomed("login-times")
            } else {
                app("login-times")
            };
            let elsewhere = why.contains("elsewhere") && !zoom;
            app.result_is_read("login-times", 1);
            change(&mut app, then);
            let agents = app.snapshot.agents.iter();
            let lines: Vec<&str> = agents
                .filter(|a| app.shown(a))
                .filter_map(|a| Some(app.mission_shown(a)?.name.as_str()))
                .filter(|name| *name == "login-times")
                .collect();
            assert_eq!(lines.len(), 1, "{why}");
            let on = app.selected_agent().map(|a| app.title(a));
            assert_eq!(on.as_deref(), Some("login-times"), "{why} {zoom}");
            if !elsewhere {
                let line = app.line_of("login-times").map(|a| a.session_id.clone());
                assert_eq!(app.selected, line, "{why} {zoom}");
            }
            if zoom {
                assert_eq!(
                    app.zoom.on,
                    app.selected.iter().cloned().collect::<Vec<_>>()
                );
            }
            for (width, height) in SIZES {
                screen(&mut app, width, height);
            }
        }
    }
}

/// Its coordinator was linked elsewhere: what is under it stays in one place,
/// and the window of `L` does not name a coordinator nobody is.
#[test]
fn a_mission_whose_coordinator_left_keeps_a_line() {
    let mut app = app("checkout-slow");
    change(&mut app, |m| {
        let card = MissionCard {
            name: "taxes".to_owned(),
            launch: Some("launch-taxes".to_owned()),
            ..MissionCard::default()
        };
        m.missions.push(card);
    });
    let line = app.line_of("taxes").expect("a line");
    assert!(app.shown(line));
    assert_eq!(app.status(line), Status::Idle);
    let one = app.agent("checkout-slow").unwrap();
    let form = crate::link::LinkForm::new(one, &app.snapshot, "a terminal");
    let mut choices = form.choices.iter();
    let taxes = choices.find(|c| c.label.contains("taxes")).unwrap();
    assert_eq!(taxes.detail, "no coordinator listed yet");
}

#[test]
fn a_mission_is_given_another_name() {
    let mut app = app("checkout-slow");
    press(&mut app, " an");
    look(&mut app, "name");
    // The bottom line says what the window does.
    let shown = screen(&mut app, 100, 30);
    let last = shown.lines().last().unwrap_or_default();
    assert!(
        last.contains("↵ rename") && !last.contains("send"),
        "{last}"
    );
    app.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    app.paste("slow checkout");
    // What is wrong with it is said, and it goes nowhere.
    assert!(screen(&mut app, 100, 30).contains("a name is up to 40 letters"));
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    app.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    app.paste("checkout-fast");
    let Some(Effect::Call(Call::Rename(asked))) = key(&mut app, KeyCode::Enter) else {
        panic!("nothing asked")
    };
    assert_eq!(
        (asked.mission.as_str(), asked.name.as_str()),
        ("checkout-slow", "checkout-fast")
    );
    // Refused, the name is given back with why.
    let refused = Answer {
        message: "an open mission is called checkout-fast already".to_owned(),
        ..Answer::default()
    };
    let mut other = app.clone();
    other.reply(crate::act::Reply::Renamed(asked.clone(), Box::new(refused)));
    assert!(screen(&mut other, 100, 30).contains("is called checkout-fast already"));
    let done = Answer {
        ok: true,
        message: "renamed from checkout-slow to checkout-fast".to_owned(),
        ..Answer::default()
    };
    app.reply(crate::act::Reply::Renamed(asked, Box::new(done)));
    assert!(screen(&mut app, 100, 30).contains("renamed from checkout-slow"));
}

#[test]
fn a_lead_is_given_another_name() {
    let mut app = app("lead");
    assert_eq!(app.can(crate::can::Do::Rename), Ok(()));
    press(&mut app, " an");
    look(&mut app, "name_lead");
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("another name for lead "), "{shown}");
    assert!(shown.contains("│ lead▏"), "{shown}");
    assert!(
        shown.contains("Its session, its role, its missions and its messages stay."),
        "{shown}"
    );
    assert!(shown.contains("The old name still finds it."), "{shown}");
    let last = shown.lines().last().unwrap_or_default();
    assert!(
        last.contains("↵ rename") && !last.contains("send"),
        "{last}"
    );
    app.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    app.paste("the billing lead");
    // What is wrong with it is said, and it goes nowhere.
    assert!(screen(&mut app, 100, 30).contains("a name is up to 40 letters"));
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    app.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    app.paste("billing");
    let Some(Effect::Call(Call::RenameLead(asked))) = key(&mut app, KeyCode::Enter) else {
        panic!("nothing asked")
    };
    // The person asks: nobody is named as the one that does.
    assert_eq!(
        *asked,
        volee_proto::work::LeadRenameParams {
            session_id: "lead".to_owned(),
            name: "billing".to_owned(),
            by: None,
        }
    );
    // Refused, the name is given back with why, and stays until esc.
    let refused = Answer {
        message: "a lead is called billing already: choose another name".to_owned(),
        ..Answer::default()
    };
    let mut other = app.clone();
    other.reply(crate::act::Reply::LeadRenamed(
        asked.clone(),
        Box::new(refused),
    ));
    let shown = screen(&mut other, 100, 30);
    assert!(
        shown.contains("a lead is called billing already: choose another name"),
        "{shown}"
    );
    assert!(
        shown.contains("What you wrote is kept here until you close it."),
        "{shown}"
    );
    assert!(shown.contains("│ billing"), "{shown}");
    look(&mut other, "name_lead_refused");
    let done = Answer {
        ok: true,
        message: "renamed from lead to billing".to_owned(),
        ..Answer::default()
    };
    app.reply(crate::act::Reply::LeadRenamed(asked, Box::new(done)));
    assert!(screen(&mut app, 100, 30).contains("renamed from lead to billing"));
}

#[test]
fn the_name_the_person_gave_a_lead_is_said_everywhere_and_the_old_ones_find_it() {
    let mut app = app("lead");
    change(&mut app, |machine| {
        let lead = machine.agents.iter_mut().find(|a| a.session_id == "lead");
        let lead = lead.unwrap();
        lead.shown = Some("billing".to_owned());
        lead.before = vec!["money".to_owned()];
    });
    assert_eq!(App::name(app.agent("lead").unwrap()), "billing");
    let shown = screen(&mut app, 200, 60);
    // The rail and its card.
    assert!(shown.contains("◆ billing"), "{shown}");
    assert!(shown.contains("LEAD billing"), "{shown}");
    assert!(!shown.contains("LEAD lead"), "{shown}");
    // The field starts with the name it has now.
    press(&mut app, " an");
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("another name for billing "), "{shown}");
    assert!(shown.contains("│ billing▏"), "{shown}");
    key(&mut app, KeyCode::Esc);
    // Each of its names finds it.
    for wanted in ["billing", "money", "lead"] {
        app.filter = wanted.into();
        let leads = app.section(Section::Leads);
        assert!(leads.iter().any(|a| a.session_id == "lead"), "{wanted}");
    }
}

#[test]
fn another_name_is_for_a_lead_or_a_mission_and_says_so() {
    let mut app = app("lead");
    change(&mut app, |machine| {
        let mut alone = machine.agents[0].clone();
        alone.session_id = "alone".to_owned();
        alone.name = Some("alone".to_owned());
        alone.place = volee_proto::ui::Place::Own;
        alone.mission = None;
        alone.parent = None;
        machine.agents.push(alone);
    });
    app.selected = Some("alone".to_owned());
    let why = app.can(crate::can::Do::Rename).unwrap_err();
    assert!(why.contains("names a lead or a mission"), "{why}");
}

/// The window calls a mission that prepares a version as its field and the
/// commands do.
#[test]
fn the_window_of_another_name_says_one_name() {
    let mut app = app("jumps");
    press(&mut app, " an");
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("another name for volee-0.25.1 "), "{shown}");
    assert!(shown.contains("│ volee-0.25.1▏"), "{shown}");
}

#[test]
fn the_name_the_person_gave_is_shown_with_the_version_beside() {
    let mut app = app("checkout-slow");
    let titles = |app: &App| -> Vec<String> {
        let rail = app.section(Section::Missions);
        rail.iter().map(|a| app.title(a)).collect()
    };
    change(&mut app, |machine| {
        for card in &mut machine.missions {
            card.shown = Some(format!("my-{}", card.name));
        }
    });
    let shown = titles(&app);
    assert!(shown.contains(&"my-checkout-slow".to_owned()), "{shown:?}");
    let version = shown.iter().find(|t| t.ends_with(" · volee 0.25.1"));
    assert!(version.is_some_and(|t| t.starts_with("my-")), "{shown:?}");
    assert_eq!(app.mission_called("checkout-slow"), "my-checkout-slow");
    // Both names find it.
    for wanted in ["my-checkout", "checkout-slow"] {
        app.filter = wanted.into();
        assert!(titles(&app).contains(&"my-checkout-slow".to_owned()));
    }
}

#[test]
fn a_mission_without_a_version_is_given_one_from_its_zoom() {
    let mut app = zoomed("checkout-slow");
    press(&mut app, "V0.4.0");
    look(&mut app, "first_number");
    let Some(Effect::Call(Call::Act(asked))) = key(&mut app, KeyCode::Enter) else {
        panic!("nothing asked")
    };
    assert_eq!(asked.mission, "checkout-slow");
    assert_eq!(
        asked.what,
        Change::Version {
            number: "0.4.0".to_owned()
        }
    );
}

/// Seen on a real screen: a mission said `finished`, in green, while one of its two
/// agents still worked.
#[test]
fn a_mission_where_somebody_works_is_not_said_finished() {
    let mut app = app("index");
    let mut machine = app.snapshot.clone();
    let done = machine.agents.iter_mut().find(|a| a.session_id == "box");
    done.unwrap().finished = true;
    app.take(machine.clone());
    let node = app.snapshot.agents.iter().find(|a| is_node(a)).unwrap();
    assert_eq!(app.status(app.agent("box").unwrap()), Status::Finished);
    assert_eq!(app.status(node), Status::Working);
    assert_eq!(app.summary(node), "1 finished · 1 working");
    // Where the count has no room, what is to read is still said, with its count.
    assert_eq!(app.words(node, Status::Working), "1 finished");
    for (width, height) in [(200, 56), (120, 40), (80, 24)] {
        for list in [false, true] {
            app.put_shape(if list { Shape::List } else { Shape::Tree });
            let shown = screen(&mut app, width, height);
            assert!(shown.contains("1 finished"), "{width} {list}\n{shown}");
        }
    }
    // Once nobody works there, it is.
    let works = machine.agents.iter_mut().find(|a| a.session_id == "index");
    works.unwrap().state = Some(volee_core::AgentState::Idle);
    app.take(machine);
    let node = app.snapshot.agents.iter().find(|a| is_node(a)).unwrap();
    assert_eq!(app.status(node), Status::Finished);
    assert_eq!(app.words(node, Status::Finished), "finished");
}

/// Seen in 0.32.0: Claude Code lists the turn of an agent that said it is stuck
/// as ended with an error, and the card said failed, in red, of an agent that is
/// alive and whose words are to read.
#[test]
fn an_agent_that_is_stuck_and_failed_is_shown_stuck() {
    let mut app = app("login-times");
    let mut next = app.snapshot.clone();
    let card = next.missions.iter_mut().find(|m| m.name == "login-times");
    let newest = (card.expect("the fixture has it").actions.iter_mut())
        .filter(|a| a.state == Step::Done)
        .max_by_key(|a| a.done_at)
        .expect("one is done");
    newest.stuck = true;
    newest.result = Some("Tried to cache the query twice.\nSaw the same 2 s.".to_owned());
    let session = app
        .selected_agent()
        .expect("it is selected")
        .session_id
        .clone();
    let failed = |next: &mut volee_proto::ui::Snapshot| {
        let agent = next.agents.iter_mut().find(|a| a.session_id == session);
        agent.expect("it is listed").state = Some(volee_core::AgentState::Failed);
    };
    // Failed only: it is said so.
    let mut only_failed = app.snapshot.clone();
    failed(&mut only_failed);
    app.take(only_failed);
    let agent = app.selected_agent().expect("it is selected").clone();
    assert_eq!(app.own_status(&agent), Status::Failed);
    // Stuck and failed: stuck.
    failed(&mut next);
    app.take(next);
    let agent = app.selected_agent().expect("it is selected").clone();
    assert_eq!(app.own_status(&agent), Status::Stuck);
    for shape in [Shape::Tree, Shape::List] {
        app.put_shape(shape);
        for (width, height) in SIZES {
            let shown = screen(&mut app, width, height);
            let line = shown
                .lines()
                .find(|l| l.contains("login-times") && l.contains("stuck"));
            let line = line.unwrap_or_else(|| panic!("{shape:?} {width}: {shown}"));
            assert!(
                line.contains("! stuck") && !line.contains("failed"),
                "{line}"
            );
        }
    }
    app.put_shape(Shape::Tree);
    key(&mut app, KeyCode::Char('o'));
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("Stuck, not done"), "{shown}");
    assert!(!shown.contains("Ended with an error"), "{shown}");
}

#[test]
fn a_stuck_action_is_said_so_and_what_takes_it_over_goes_to_a_fresh_agent() {
    let mut app = app("login-times");
    let mut next = app.snapshot.clone();
    let card = next.missions.iter_mut().find(|m| m.name == "login-times");
    let card = card.expect("the fixture has it");
    let newest = (card.actions.iter_mut())
        .filter(|a| a.state == Step::Done)
        .max_by_key(|a| a.done_at)
        .expect("one is done");
    newest.stuck = true;
    newest.result = Some("Tried to cache the query twice.\nSaw the same 2 s.".to_owned());
    let (stuck, mut fresh) = (newest.id, 0);
    for action in &mut card.actions {
        if action.state == Step::Next && action.origin == Origin::Proposed {
            action.fresh = true;
            fresh += 1;
        }
    }
    assert!(fresh > 0, "the fixture proposes a step");
    let finished = |app: &App| app.counts().1;
    let before = finished(&app);
    app.take(next);
    // The mission is not finished: its line says stuck, in the Tree and the
    // List, and the count of finished work at the top leaves it out.
    assert_eq!(finished(&app), before - 1, "not counted as finished");
    let agent = app.selected_agent().expect("it is selected").clone();
    assert_eq!(app.own_status(&agent), Status::Stuck);
    for shape in [Shape::Tree, Shape::List] {
        app.put_shape(shape);
        for (width, height) in SIZES {
            let shown = screen(&mut app, width, height);
            let line = shown
                .lines()
                .find(|l| l.contains("login-times") && l.contains("stuck"));
            let line = line.unwrap_or_else(|| panic!("{shape:?} {width}: {shown}"));
            assert!(
                line.contains("! stuck") && !line.contains("finished"),
                "{line}"
            );
        }
    }
    app.put_shape(Shape::Tree);
    key(&mut app, KeyCode::Char('o'));
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("takes over what was stuck"), "{shown}");
    // Read, it is still stuck, and not finished.
    assert_eq!(app.own_status(&agent), Status::Stuck);
    assert!(!shown.contains("same agent"), "{shown}");
    key(&mut app, KeyCode::Esc);
    press(&mut app, "+");
    for (width, height) in SIZES {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains(&format!("! {stuck}  ")), "{width}: {shown}");
        assert!(
            shown.contains("stuck: its agent stopped after two tries"),
            "{width}: {shown}"
        );
    }
}
