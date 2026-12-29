//! Who has a bird, what each key does, and that nothing moves or is said
//! without a fact.

use ratatui::Terminal as Screen;
use ratatui::backend::TestBackend;
use volee_core::state::{AgentState, InputRequest};
use volee_proto::between::{AgentMessage, Delivery, Party};
use volee_proto::plumage::Hue;
use volee_proto::ui::{Changes, DecisionCard, DecisionKind, Drone, MissionCard, Snapshot, UiAgent};

use super::*;
use crate::act::Call;
use crate::birds::State;
use crate::fixture::{NOW, big, four_missions, missions, snapshot};
use crate::talk::Page;

mod states;

const SIZES: [(u16, u16); 3] = [(80, 24), (100, 30), (190, 50)];
const FINE: Terminal = Terminal {
    colors: true,
    octants: true,
};

fn app(snapshot: Snapshot) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.aviary.terminal = FINE;
    app.take(snapshot);
    app.act.settings.animations = true;
    press(&mut app, KeyCode::Char('b'));
    app
}

fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn draw_at(app: &mut App, (width, height): (u16, u16)) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    crate::draw::draw(app, &mut buffer);
    buffer
}

fn text(buffer: &Buffer) -> String {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|y| {
            let line: String = (area.left()..area.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect();
            line + "\n"
        })
        .collect()
}

fn seen(app: &mut App, size: (u16, u16)) -> String {
    text(&draw_at(app, size))
}

/// Draws for `ticks` tenths of a second.
fn run(app: &mut App, ticks: i64) {
    for _ in 0..ticks {
        app.now += 100;
        draw_at(app, (190, 50));
    }
}

fn agent<'a>(snapshot: &'a mut Snapshot, id: &str) -> &'a mut UiAgent {
    let found = snapshot.agents.iter_mut().find(|a| a.session_id == id);
    found.expect("in the fixture")
}

/// The first worker of a mission in the fixture, and its coordinator.
fn worker(snapshot: &Snapshot) -> (String, String) {
    let is_chief = |id: &str| {
        let above = snapshot.agents.iter().find(|a| a.session_id == id);
        above.is_some_and(|a| a.place == Place::Mission)
    };
    snapshot
        .agents
        .iter()
        .filter(|a| a.alive)
        .find_map(|a| {
            let parent = a.parent.clone().filter(|p| is_chief(p))?;
            Some((a.session_id.clone(), parent))
        })
        .expect("a worker under a mission")
}

fn member_of(app: &App, id: &str) -> crate::birds::Member {
    let flock = flock::of(app, &mut Slots::default());
    let workers = flock.missions.iter().flat_map(|m| &m.workers);
    workers
        .map(|w| &w.member)
        .chain(&flock.leads)
        .find(|m| m.id == id)
        .expect("a bird")
        .clone()
}

fn state_of(app: &App, id: &str) -> State {
    member_of(app, id).state
}

fn page(messages: Vec<AgentMessage>) -> Page {
    let mut page = Page::default();
    page.said.messages = messages;
    page
}

fn message(id: &str, from: &str, to: &str, text: &str, at: i64) -> AgentMessage {
    let party = |id: &str| Party {
        name: id.to_owned(),
        session_id: Some(id.to_owned()),
    };
    AgentMessage {
        id: id.to_owned(),
        at,
        from: party(from),
        to: party(to),
        text: text.to_owned(),
        ..AgentMessage::default()
    }
}

#[test]
fn it_opens_on_its_key_only_and_leaves_no_clock_behind() {
    let mut app = App::new("volee");
    app.now = NOW;
    app.aviary.terminal = FINE;
    app.act.settings.animations = true;
    app.take(snapshot());
    assert!(!app.aviary.on);
    press(&mut app, KeyCode::Char('b'));
    assert!(seen(&mut app, (100, 30)).contains(" BIRDS "));
    assert!(app.frame().is_some(), "somebody works in the fixture");
    for back in [KeyCode::Esc, KeyCode::Char('q'), KeyCode::Char('b')] {
        app.aviary.on = true;
        draw_at(&mut app, (100, 30));
        assert_eq!(press(&mut app, back), None);
        assert!(!app.aviary.on && app.aviary.stage.is_none());
        assert_eq!(app.next_read(), None, "nothing is asked for it any more");
    }
    assert!(!seen(&mut app, (100, 30)).contains(" BIRDS "));
}

#[test]
fn every_agent_that_is_there_has_a_bird_and_a_name() {
    for size in SIZES {
        let mut app = app(big());
        let screen = seen(&mut app, size);
        let here: Vec<UiAgent> = app
            .snapshot
            .agents
            .iter()
            .filter(|a| app.perches(a))
            .cloned()
            .collect();
        for a in here.iter().filter(|a| a.place != Place::Mission) {
            assert!(
                app.hits.iter().any(|(_, id)| *id == a.session_id),
                "{} at {size:?}\n{screen}",
                a.session_id
            );
            if a.place != Place::Lead {
                // Its whole name when it is chosen, whatever the room in the tree.
                app.selected = Some(a.session_id.clone());
                let screen = seen(&mut app, size);
                let last = screen.lines().last().unwrap_or_default();
                assert!(last.contains(&App::name(a)), "{size:?}\n{last}");
            }
        }
    }
}

/// An agent that ended on its own, one a closed mission left, one that ended in an open mission.
fn with_ended() -> (Snapshot, [String; 3]) {
    let mut facts = big();
    let ids = ["ended-alone", "ended-left", "ended-in-mission"].map(str::to_owned);
    let mission = facts.agents.iter().find_map(|a| a.mission.clone());
    let one = facts.agents[0].clone();
    for (n, id) in ids.iter().enumerate() {
        let mut a = one.clone();
        a.session_id.clone_from(id);
        a.name = Some(id.clone());
        (a.alive, a.finished, a.state) = (false, true, None);
        (a.parent, a.place) = (None, Place::Own);
        a.mission = mission.clone().filter(|_| n == 2);
        a.left_by = (n == 1).then(|| "an-old-mission".to_owned());
        facts.agents.push(a);
    }
    (facts, ids)
}

#[test]
fn who_ended_outside_a_mission_has_no_bird_and_all_still_lists_it() {
    let (facts, [alone, left, kept]) = with_ended();
    for (size, words) in [((80, 24), false), ((190, 50), false), ((79, 24), true)] {
        let mut app = app(facts.clone());
        app.selected = None;
        let screen = seen(&mut app, size);
        let has = |id: &str| app.hits.iter().any(|(_, hit)| hit == id);
        assert!(
            words || !has(&alone) && !has(&left) && has(&kept),
            "{screen}"
        );
        // What a closed mission left is in no list: Worktrees has it (ADR 0082).
        assert!(screen.contains("+1 in the list"), "{size:?}\n{screen}");
        // Everybody in the list has a bird, or is counted.
        for hidden in [false, true] {
            app.show_hidden = hidden;
            for id in app.snapshot.agents.iter().filter(|a| app.listed(a)) {
                let mut at = self::app(facts.clone());
                (at.show_hidden, at.selected) = (hidden, Some(id.session_id.clone()));
                let rows = crate::rows::all(&at);
                assert!(
                    rows.iter().any(|r| r.id == id.session_id),
                    "{}",
                    id.session_id
                );
            }
            let listed = app.snapshot.agents.iter().filter(|a| app.listed(a)).count();
            let perched = app
                .snapshot
                .agents
                .iter()
                .filter(|a| app.perches(a))
                .count();
            assert_eq!(listed, perched + app.grounded());
        }
    }
}

/// After a quiet night Claude Code stopped every background session: a lead, the coordinators of
/// four open missions, one of them with nobody under it, and their workers.
fn after_a_quiet_night() -> Snapshot {
    let mut facts = four_missions();
    for a in &mut facts.agents {
        (a.alive, a.finished, a.kept) = (false, false, true);
        a.state = Some(AgentState::Stopped);
        a.drones.clear();
    }
    facts
}

#[test]
fn a_lead_and_an_open_mission_keep_their_birds_when_their_sessions_ended() {
    let mut facts = after_a_quiet_night();
    // A closed mission left one, still under the lead: it is on no branch.
    let mut left = facts.agents[1].clone();
    left.session_id = "left".to_owned();
    left.name = Some("left".to_owned());
    (left.place, left.mission) = (Place::Worker, None);
    left.left_by = Some("an-old-mission".to_owned());
    facts.agents.push(left);
    let stays = |a: &&UiAgent| a.place == Place::Lead || a.mission.is_some();
    let ids = facts.agents.iter().filter(stays);
    let ids: Vec<String> = ids.map(|a| a.session_id.clone()).collect();
    assert!(ids.len() > 9);
    for size in [(80, 24), (100, 30), (190, 50), (79, 24)] {
        let mut app = app(facts.clone());
        let screen = seen(&mut app, size);
        for id in &ids {
            assert!(app.hits.iter().any(|(_, hit)| hit == id), "{id}\n{screen}");
        }
        assert!(app.hits.iter().all(|(_, hit)| hit != "left"), "{screen}");
    }
    let flock = flock::of(&app(facts.clone()), &mut Slots::default());
    assert_eq!(flock.leads.len(), 1, "the top of the tree is not empty");
    assert_eq!(flock.leads[0].state, State::Resting);
    let missions = facts.agents.iter().filter(|a| a.place == Place::Mission);
    assert_eq!(flock.missions.len(), missions.count());
    for mission in &flock.missions {
        let chief = mission.coordinator.as_ref().expect("its coordinator");
        assert_eq!(chief.state, State::Resting);
    }
}

/// One rule for both: a lead or somebody of a mission is on the two screens, or on none.
#[test]
fn the_tree_and_the_birds_never_disagree_on_a_lead_nor_a_mission() {
    for facts in [snapshot(), big(), four_missions(), after_a_quiet_night()] {
        // Each of them ended in turn, still listed or not.
        for n in 0..facts.agents.len() {
            for kept in [true, false] {
                let mut facts = facts.clone();
                let one = &mut facts.agents[n];
                (one.alive, one.finished, one.kept) = (false, false, kept);
                one.state = Some(AgentState::Stopped);
                let mut app = app(facts);
                for agent in app.snapshot.agents.clone() {
                    if agent.place != Place::Lead && agent.mission.is_none() {
                        continue;
                    }
                    app.selected = Some(agent.session_id.clone());
                    let rows = crate::tree::rows(&app);
                    let shown = rows
                        .iter()
                        .any(|r| r.id.as_ref() == Some(&agent.session_id));
                    assert_eq!(shown, app.perches(&agent), "{}", agent.session_id);
                }
            }
        }
    }
}

#[test]
fn the_words_say_the_levels_too() {
    let mut app = app(snapshot());
    // Too small for a tree.
    let screen = seen(&mut app, (79, 30));
    let (id, chief) = worker(&app.snapshot);
    let column = |id: &str| {
        let row = app.hits.iter().find(|(_, hit)| hit == id).expect("a row").0;
        let line = screen.lines().nth(usize::from(row.y)).expect("a line");
        line.chars().position(char::is_alphanumeric)
    };
    assert!(column(&id) > column(&chief), "{screen}");
}

#[test]
fn the_state_of_a_bird_is_the_status_the_other_views_say() {
    let mut facts = snapshot();
    let (id, _) = worker(&facts);
    let set = |facts: &mut Snapshot, state: Option<AgentState>| {
        facts.decisions.clear();
        let a = agent(facts, &id);
        (a.finished, a.merged_commit, a.changes, a.state) = (false, None, None, state);
    };
    set(&mut facts, Some(AgentState::Working));
    assert_eq!(state_of(&app(facts.clone()), &id), State::Working);
    set(&mut facts, Some(AgentState::Failed));
    assert_eq!(state_of(&app(facts.clone()), &id), State::Blocked);
    set(&mut facts, None);
    assert_eq!(state_of(&app(facts.clone()), &id), State::Awake);
    let request = InputRequest::Question;
    set(&mut facts, Some(AgentState::NeedsInput { request }));
    assert_eq!(state_of(&app(facts.clone()), &id), State::Waiting);
    set(&mut facts, Some(AgentState::Idle));
    assert_eq!(state_of(&app(facts.clone()), &id), State::Resting);
    agent(&mut facts, &id).finished = true;
    let to_read = app(facts.clone()).counts().1;
    assert_eq!(state_of(&app(facts.clone()), &id), State::Finished);
    // Merged: it is no more to read, here as in the header.
    let a = agent(&mut facts, &id);
    a.finished = false;
    a.merged_commit = Some("abc".to_owned());
    a.changes = Some(Changes {
        merged: true,
        ..Changes::default()
    });
    let merged = app(facts);
    assert_eq!(state_of(&merged, &id), State::Published);
    assert_eq!(merged.counts().1, to_read - 1);
}

#[test]
fn enter_opens_the_bird_the_arrows_chose_and_leaving_comes_back_to_it() {
    let mut app = app(snapshot());
    draw_at(&mut app, (190, 50));
    app.selected = Some(worker(&app.snapshot).0);
    let from = app.selected.clone();
    press(&mut app, KeyCode::Up);
    assert_ne!(app.selected, from);
    let id = app.selected.clone().expect("a bird");
    assert_eq!(
        press(&mut app, KeyCode::Enter),
        Some(Effect::View(id.clone()))
    );
    assert!(!app.birds_shown());
    app.live = None;
    assert!(seen(&mut app, (190, 50)).contains(" BIRDS "));
    assert_eq!(app.selected, Some(id));
}

#[test]
fn the_arrows_reach_every_bird() {
    for size in SIZES {
        let mut app = app(big());
        draw_at(&mut app, size);
        let all: HashSet<String> = app.hits.iter().map(|(_, id)| id.clone()).collect();
        let mut reached = HashSet::new();
        let mut next = vec![app.hits[0].1.clone()];
        while let Some(id) = next.pop() {
            if reached.insert(id.clone()) {
                for code in [KeyCode::Up, KeyCode::Down, KeyCode::Left, KeyCode::Right] {
                    app.selected = Some(id.clone());
                    press(&mut app, code);
                    next.extend(app.selected.clone());
                }
            }
        }
        assert_eq!(reached, all, "{size:?}");
    }
}

/// A question of `session` that volee holds.
fn which_color(session: &str) -> DecisionCard {
    DecisionCard {
        id: "q1".to_owned(),
        kind: DecisionKind::Question,
        session_id: session.to_owned(),
        tool_name: "AskUserQuestion".to_owned(),
        summary: "Which color?".to_owned(),
        tool_input: serde_json::Value::Null,
        suggestions: Vec::new(),
        questions: serde_json::json!([{"question": "Which color?", "options": [{"label": "blue"}]}]),
        created_at: NOW,
        ..serde_json::from_value(serde_json::json!({
            "id": "", "kind": "question", "session_id": "", "tool_name": "", "summary": "",
            "tool_input": null, "suggestions": [], "questions": null, "created_at": 0,
            "expires_at": 0, "asked_by": null
        }))
        .expect("a card")
    }
}

#[test]
fn a_question_is_said_and_its_key_answers_it_here() {
    let mut facts = snapshot();
    facts.decisions.clear();
    let (id, _) = worker(&facts);
    agent(&mut facts, &id).state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    facts.decisions.push(which_color(&id));
    for size in SIZES {
        let mut app = app(facts.clone());
        let screen = seen(&mut app, size);
        assert!(screen.contains("FOR YOU · n"), "{screen}");
        assert!(screen.contains("Which color?"), "{screen}");
        app.now += 1_000;
        press(&mut app, KeyCode::Char('n'));
        assert!(app.asks.is_some());
        assert!(seen(&mut app, size).contains("blue"));
        press(&mut app, KeyCode::Esc);
        assert!(app.asks.is_none() && app.aviary.on);
        // A click on the badge does the same.
        app.now += 1_000;
        draw_at(&mut app, size);
        let badge = app.watch.at.expect("the badge");
        app.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: badge.x + 1,
            row: badge.y,
            modifiers: KeyModifiers::NONE,
        });
        assert!(app.asks.is_some());
    }
}

/// The birds opened over a window choose, open and write as they do over the tree, and the window
/// comes back as it was left (ADR 0071).
#[test]
fn over_a_window_the_birds_have_their_keys_and_give_it_back() {
    use crate::drawer::Drawer;
    let windows = [
        (Drawer::Messages, false),
        (Drawer::Messages, true),
        (Drawer::Journal, false),
        (Drawer::Worktrees, false),
    ];
    for (drawer, between) in windows {
        let on = format!("{drawer:?} {between}");
        let mut app = app(snapshot());
        press(&mut app, KeyCode::Esc);
        app.now += 1_000;
        draw_at(&mut app, (190, 50));
        press(&mut app, KeyCode::Char(drawer.key()));
        app.turn_to(between);
        draw_at(&mut app, (190, 50));
        app.now += 1_000;
        let left = app.selected.clone();
        press(&mut app, KeyCode::Char('b'));
        assert!(app.birds_shown(), "{on}");
        draw_at(&mut app, (190, 50));
        app.selected = Some(worker(&app.snapshot).0);
        press(&mut app, KeyCode::Up);
        let chosen = app.selected.clone().expect("a bird");
        assert_ne!(Some(&chosen), left.as_ref(), "{on}");
        // Time and the news of the daemon leave the choice where it is.
        app.now += 1_000;
        draw_at(&mut app, (190, 50));
        app.take(snapshot());
        draw_at(&mut app, (190, 50));
        assert_eq!(app.selected.as_ref(), Some(&chosen), "{on}");
        let opened = press(&mut app, KeyCode::Enter);
        assert_eq!(opened, Some(Effect::View(chosen.clone())), "{on}");
        app.live = None;
        assert_eq!(app.can_press(crate::can::Do::View), Ok(()), "{on}");
        app.now += 1_000;
        press(&mut app, KeyCode::Esc);
        assert!(!app.birds_shown(), "{on}");
        assert!(app.drawn(drawer), "{on}");
        assert_eq!(app.selected, left, "{on}");
    }
}

/// An opinion that the agent `id` would like.
fn opinion_for(id: &str) -> volee_proto::questions::FeedbackCard {
    volee_proto::questions::FeedbackCard {
        id: 1,
        session_id: Some(id.to_owned()),
        asked_by: "a worker".to_owned(),
        text: "Is this wording clear?".to_owned(),
        look: None,
        answers: Vec::new(),
        about: None,
        since: NOW - 60_000,
        lost: None,
        typed: None,
    }
}

/// An opinion waits for nobody, and `n` opens it all the same, by the birds as in Messages.
#[test]
fn n_opens_an_opinion_when_nothing_else_waits() {
    let mut facts = nobody_asks();
    let (id, _) = worker(&facts);
    facts.opinions = vec![opinion_for(&id)];
    for size in SIZES {
        for key in ['n', 'N'] {
            let mut app = app(facts.clone());
            draw_at(&mut app, size);
            assert_eq!(app.asks_waiting().len(), 0);
            press(&mut app, KeyCode::Char(key));
            assert!(app.asks.is_some(), "{size:?} {key}");
            let screen = seen(&mut app, size);
            assert!(screen.contains("Is this wording clear?"), "{screen}");
            assert!(!screen.contains(NOTHING), "{screen}");
        }
    }
}

/// The bottom line says who would like an opinion, drawn or in words, once nobody is blocked: the
/// red goes before the yellow.
#[test]
fn an_opinion_is_said_on_the_bottom_line_once_nobody_is_blocked() {
    let mut quiet = nobody_asks();
    let (id, _) = worker(&quiet);
    quiet.opinions = vec![opinion_for(&id)];
    let mut blocked = quiet.clone();
    agent(&mut blocked, &id).state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    for size in SIZES {
        for words in [false, true] {
            let mut app = app(quiet.clone());
            if words {
                app.aviary.taste.pixels = Pixels::Text;
            }
            let last = |app: &mut App| {
                let screen = seen(app, size);
                screen.lines().last().unwrap_or_default().to_owned()
            };
            let line = last(&mut app);
            let said = if size.0 >= 100 {
                "◐ a worker: your opinion · n"
            } else {
                "◐ 1 opinion · n"
            };
            assert!(line.contains(said), "{size:?} {words}: {line}");
            app.now += 1_000;
            app.take(blocked.clone());
            let line = last(&mut app);
            assert!(line.contains("1 FOR YOU · n"), "{size:?} {words}: {line}");
            assert!(!line.contains('◐'), "{size:?} {words}: {line}");
        }
    }
}

/// Once its window is closed, an answer that did not leave is not one that waits, and `u` takes it
/// back from the birds.
#[test]
fn u_takes_an_answer_back_from_the_birds_and_its_agent_is_not_counted() {
    let mut facts = nobody_asks();
    let (id, _) = worker(&facts);
    agent(&mut facts, &id).state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    let mut card = which_color(&id);
    card.expires_at = NOW + 3_600_000;
    facts.decisions.push(card);
    for size in SIZES {
        let mut app = app(facts.clone());
        draw_at(&mut app, size);
        app.now += 1_000;
        press(&mut app, KeyCode::Char('n'));
        draw_at(&mut app, size);
        app.now += crate::messages::READ_MS;
        press(&mut app, KeyCode::Char('1'));
        press(&mut app, KeyCode::Enter);
        app.now += 400;
        if app.asks.is_some() {
            press(&mut app, KeyCode::Esc);
        }
        assert!(app.asks.is_none() && app.birds_shown(), "{size:?}");
        assert!(app.can_undo(), "{size:?}");
        let last = |app: &mut App| {
            let screen = seen(app, size);
            screen.lines().last().unwrap_or_default().to_owned()
        };
        let line = last(&mut app);
        assert!(!line.contains("1 waits"), "{size:?}: {line}");
        assert!(line.contains("u undo"), "{size:?}: {line}");
        app.now += 1_000;
        press(&mut app, KeyCode::Char('u'));
        assert!(!app.can_undo(), "{size:?}");
        assert!(app.asks.is_some() && app.birds_shown(), "{size:?}");
        let screen = seen(&mut app, size);
        assert!(screen.contains("Which color?"), "{screen}");
    }
}

/// The same facts, and nobody waits for the person.
fn nobody_asks() -> Snapshot {
    let mut quiet = snapshot();
    quiet.decisions.clear();
    for a in &mut quiet.agents {
        if matches!(a.state, Some(AgentState::NeedsInput { .. })) {
            a.state = Some(AgentState::Idle);
        }
    }
    quiet
}

/// `n` said that nothing waits, then somebody asks: the line says it no more, in words either.
#[test]
fn nothing_waits_is_not_said_beside_somebody_who_asks() {
    let quiet = nobody_asks();
    let (id, _) = worker(&quiet);
    let mut facts = quiet.clone();
    agent(&mut facts, &id).state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    for size in SIZES {
        for words in [false, true] {
            let mut app = app(quiet.clone());
            if words {
                app.aviary.taste.pixels = Pixels::Text;
            }
            draw_at(&mut app, size);
            press(&mut app, KeyCode::Char('n'));
            let screen = seen(&mut app, size);
            assert!(screen.contains(NOTHING), "{screen}");
            app.now += 1_000;
            app.take(facts.clone());
            let screen = seen(&mut app, size);
            assert_eq!(app.aviary.stage.is_none(), words);
            assert!(screen.contains("1 FOR YOU · n"), "{screen}");
            assert!(!screen.contains(NOTHING), "{screen}");
            // What another key said is still said.
            press(&mut app, KeyCode::Char('f'));
            assert!(seen(&mut app, size).contains("feathers: "), "{size:?}");
        }
    }
}

/// Who is counted and has no request here is named, with where to go: an agent that stopped, a
/// question its lead has first. What waits in a terminal has its line in the window.
#[test]
fn n_names_who_waits_when_it_has_nothing_to_open() {
    type Waits = fn(&mut Snapshot, &str);
    let quiet = nobody_asks();
    let (id, _) = worker(&quiet);
    let changes: [(Waits, &str); 2] = [
        (
            |facts, id| agent(facts, id).state = Some(AgentState::Failed),
            " stopped",
        ),
        (
            |facts, id| {
                facts.decisions.push(which_color(id));
                facts.lead_first.insert("q1".to_owned(), NOW + 3_600_000);
            },
            " waits for its lead: Which color?",
        ),
    ];
    for (change, words) in changes {
        let mut facts = quiet.clone();
        change(&mut facts, &id);
        let mut app = app(facts);
        assert_eq!(app.counts().0, 1, "{words}");
        draw_at(&mut app, (190, 50));
        press(&mut app, KeyCode::Char('n'));
        assert!(app.asks.is_none());
        let said = format!("{}{words}", App::name(app.agent(&id).expect("there")));
        let line = |app: &mut App| {
            let screen = seen(app, (190, 50));
            screen.lines().last().unwrap_or_default().to_owned()
        };
        let last = line(&mut app);
        assert!(last.contains(&said), "{said}\n{last}");
        // It is over: neither that nor that nothing waits is said of another moment.
        app.now += 1_000;
        app.take(quiet.clone());
        assert!(!line(&mut app).contains(words), "{words}");
        press(&mut app, KeyCode::Char('n'));
        assert!(line(&mut app).contains(NOTHING));
        let mut facts = quiet.clone();
        change(&mut facts, &id);
        app.take(facts);
        assert!(!line(&mut app).contains(NOTHING), "{words}");
    }
    let mut facts = quiet;
    let one = agent(&mut facts, &id);
    one.waiting_for = Some("a dialog to be answered".to_owned());
    one.state = Some(AgentState::NeedsInput {
        request: InputRequest::Dialog,
    });
    let mut app = app(facts);
    draw_at(&mut app, (190, 50));
    press(&mut app, KeyCode::Char('n'));
    assert!(app.asks.is_some());
    let screen = seen(&mut app, (190, 50));
    assert!(screen.contains("a dialog to be answered"), "{screen}");
}

#[test]
fn a_new_message_flies_once_and_an_old_one_never() {
    let mut app = app(snapshot());
    let (from, to) = worker(&app.snapshot);
    app.talked(Ok(page(vec![message(
        "old",
        &from,
        &to,
        "Old.",
        NOW - 60_000,
    )])));
    run(&mut app, 100);
    let told = |app: &mut App, words: &str| {
        (0..150).any(|_| {
            app.now += 100;
            seen(app, (190, 50)).contains(words)
        })
    };
    assert!(!told(&mut app, "Old."));
    let new = message("new", &from, &to, "\n Done \u{1b}[2J 完了.\nMore.", app.now);
    let lost = AgentMessage {
        state: Delivery::Failed,
        ..message("lost", &to, &from, "Lost.", app.now)
    };
    app.talked(Ok(page(vec![new, lost])));
    assert!(
        told(&mut app, "Done [2J 完 了"),
        "the first sentence, cleaned"
    );
    run(&mut app, 100);
    assert!(!told(&mut app, "Done"), "only once");
    assert!(!told(&mut app, "Lost."));
}

#[test]
fn a_sentence_after_an_i_that_was_refused_does_nothing() {
    let mut app = app(snapshot());
    let (id, _) = worker(&app.snapshot);
    let ended = agent(&mut app.snapshot, &id);
    (ended.alive, ended.background) = (false, false);
    app.selected = Some(id);
    let taste = app.aviary.taste;
    app.now += 1_000;
    assert_eq!(press(&mut app, KeyCode::Char('i')), None);
    for c in "quit, next, fix r".chars() {
        app.now += 400;
        assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
    }
    assert!(app.birds_shown() && app.asks.is_none());
    assert_eq!(app.aviary.taste, taste);
}

#[test]
fn messages_are_read_while_it_is_shown_only() {
    let mut app = app(snapshot());
    app.talked(Ok(Page::default()));
    app.now += 5_000;
    app.talk_is_old();
    assert!(matches!(
        app.next_read(),
        Some(Effect::Call(Call::Between(_)))
    ));
    app.talked(Ok(Page::default()));
    app.now += 5_000;
    app.talk_is_old();
    let id = worker(&app.snapshot).0;
    app.view_agent(id, crate::live::ViewMode::Insert);
    assert_eq!(app.next_read(), None, "an agent is in front");
}

#[test]
fn a_mission_closed_while_it_is_open_flies_away() {
    a_mission_closes(true);
}

#[test]
fn the_last_words_of_a_mission_are_said_even_when_nothing_moves() {
    a_mission_closes(false);
}

fn a_mission_closes(moves: bool) {
    let mut facts = snapshot();
    let (_, chief) = worker(&facts);
    let name = agent(&mut facts, &chief)
        .mission
        .clone()
        .unwrap_or(chief.clone());
    agent(&mut facts, &chief).mission = Some(name.clone());
    facts.missions = vec![MissionCard {
        name: name.clone(),
        ..MissionCard::default()
    }];
    let mut app = app(facts.clone());
    app.act.settings.animations = moves;
    draw_at(&mut app, (190, 50));
    facts.missions[0].closed_on = Some("2026-12-24".to_owned());
    facts.missions[0].summary = Some("Shipped to everybody.".to_owned());
    facts
        .agents
        .retain(|a| a.session_id != chief && a.parent.as_ref() != Some(&chief));
    app.take(facts);
    let said = (0..60).any(|_| {
        app.now += 100;
        seen(&mut app, (190, 50)).contains("Shipped to")
    });
    assert!(said);
    run(&mut app, 200);
    assert!(
        !app.aviary.stage.as_ref().expect("drawn").scene.is_lively() || !app.asked().is_empty()
    );
}

/// A name may be used again: the second mission that has it closes as the first one did.
#[test]
fn a_mission_with_the_name_of_a_closed_one_closes_with_its_own_words() {
    let open = snapshot();
    let (_, chief) = worker(&open);
    let key = open.agents.iter().find(|a| a.session_id == chief);
    let key = key.and_then(|a| a.mission.clone()).expect("a mission");
    let open = renamed(open, &key, &key);
    let card = |at: i64, words: &str| MissionCard {
        name: key.clone(),
        closed_on: Some("2026-12-28".to_owned()),
        closed_at: Some(at),
        summary: Some(words.to_owned()),
        ..MissionCard::default()
    };
    let mut none = open.clone();
    none.agents.retain(|a| a.mission.as_ref() != Some(&key));
    none.missions.retain(|m| m.name != key);
    let mut app = app(open.clone());
    draw_at(&mut app, (190, 50));
    let mut closed = Vec::new();
    for (at, words) in [(1, "The first one."), (2, "The second one.")] {
        closed.push(card(at, words));
        let mut facts = none.clone();
        facts.missions.extend(closed.clone());
        app.take(facts);
        app.now += 100;
        draw_at(&mut app, (190, 50));
        let scene = &app.aviary.stage.as_ref().expect("a tree").scene;
        assert_eq!(scene.news(), Some(&*format!("{key} is closed")), "{words}");
        let said = (0..80).any(|_| {
            app.now += 100;
            seen(&mut app, (190, 50)).contains(words)
        });
        assert!(said, "{words}");
        run(&mut app, 300);
        // The second one grew from the cut of the first, and left its own; that tree is read again.
        let shape = app.aviary.stage.as_ref().expect("a tree").scene.shape();
        assert_eq!(shape.matches("\ncut ").count(), 1, "{shape}");
        let flock = flock::of(&app, &mut Slots::default());
        let again = Scene::planted(190, 50, flock, Some(&shape)).expect("a tree");
        assert_eq!(again.shape(), shape);
        // The next one of that name.
        let mut facts = open.clone();
        facts.missions.extend(closed.clone());
        app.take(facts);
        run(&mut app, 300);
    }
}

/// Given another name while its birds fly off: that one is said, of it and not of the next one.
#[test]
fn a_mission_renamed_once_closed_has_its_new_name() {
    let open = snapshot();
    let (_, chief) = worker(&open);
    let key = open.agents.iter().find(|a| a.session_id == chief);
    let key = key.and_then(|a| a.mission.clone()).expect("a mission");
    let mut app = app(renamed(open.clone(), &key, &key));
    draw_at(&mut app, (190, 50));
    let closed = |name: &str| {
        let mut facts = renamed(open.clone(), &key, name);
        facts.agents.retain(|a| a.mission.as_ref() != Some(&key));
        let mut cards = facts.missions.iter_mut();
        let card = cards.find(|m| m.name == key).expect("its card");
        card.closed_on = Some("2026-12-28".to_owned());
        card.closed_at = Some(1);
        card.summary = Some("Shipped.".to_owned());
        facts
    };
    for name in [&*key, "harbor"] {
        app.take(closed(name));
        app.now += 100;
        draw_at(&mut app, (190, 50));
        let scene = &app.aviary.stage.as_ref().expect("a tree").scene;
        assert_eq!(scene.news(), Some(&*format!("{name} is closed")));
    }
}

#[test]
fn with_no_animation_nothing_moves_and_the_picture_is_still_right() {
    let mut app = app(snapshot());
    app.act.settings.animations = false;
    let before = draw_at(&mut app, (100, 30));
    assert_eq!(app.frame(), None);
    app.now += 60_000;
    assert_eq!(before, draw_at(&mut app, (100, 30)));
    let (from, to) = worker(&app.snapshot);
    app.talked(Ok(page(vec![message("m", &from, &to, "Hello.", app.now)])));
    // Nobody flies: the words are there, still, for as long as they take to read.
    let said = draw_at(&mut app, (100, 30));
    assert!(text(&said).contains("Hello."));
    assert_eq!(app.frame(), Some(1_000), "only their end is awaited");
    app.now += 5_000;
    assert_eq!(said, draw_at(&mut app, (100, 30)));
    app.now += 2_000;
    assert_eq!(before, draw_at(&mut app, (100, 30)));
    assert_eq!(app.frame(), None);
}

#[test]
fn m_opens_the_message_of_the_bubble_whole() {
    let mut app = app(snapshot());
    draw_at(&mut app, (80, 24));
    let (from, to) = worker(&app.snapshot);
    let long = "The first line.\n\nA second paragraph.\u{1b}[31m ".to_owned() + &"word ".repeat(90);
    let whole = message("m7", &from, &to, &long, app.now);
    app.talked(Ok(page(vec![whole.clone()])));
    app.now += 100;
    draw_at(&mut app, (80, 24));
    app.now += 200;
    let screen = seen(&mut app, (80, 24));
    assert!(
        screen.contains("The first line. · A second paragraph."),
        "{screen}"
    );
    assert!(
        screen.contains("m whole message") && !screen.contains('\u{1b}'),
        "{screen}"
    );
    let asked = press(&mut app, KeyCode::Char('m'));
    assert_eq!(asked, Some(Effect::Call(Call::Message("m7".to_owned()))));
    app.reply(crate::act::Reply::Message(
        "m7".to_owned(),
        Ok(page(vec![whole])),
    ));
    assert!(matches!(app.act.mode, crate::act::Mode::Message { .. }));
    press(&mut app, KeyCode::Esc);
    // Later, the bird still leads to it; one that never wrote says so.
    app.now += 60_000;
    app.aviary.stage = None;
    app.selected = Some(from);
    let asked = press(&mut app, KeyCode::Char('m'));
    assert_eq!(asked, Some(Effect::Call(Call::Message("m7".to_owned()))));
    app.act.busy = None;
    app.selected = None;
    assert_eq!(press(&mut app, KeyCode::Char('m')), None);
}

#[test]
fn what_the_chosen_bird_says_stays_open() {
    let mut facts = snapshot();
    let (from, to) = worker(&facts);
    // With a question of its own, it is the question that stays.
    facts.decisions.clear();
    agent(&mut facts, &from).state = Some(AgentState::Working);
    let mut app = app(facts);
    draw_at(&mut app, (100, 30));
    app.aviary.chosen = Some(from.clone());
    app.selected = Some(from.clone());
    app.talked(Ok(page(vec![message("m", &from, &to, "Hello.", app.now)])));
    run(&mut app, 300);
    assert!(seen(&mut app, (190, 50)).contains("Hello."));
    // Selected, but not by a key or a click here: the bubble has its time and goes.
    app.aviary.chosen = None;
    run(&mut app, 100);
    assert!(!seen(&mut app, (190, 50)).contains("Hello."));
}

#[test]
fn a_flock_of_any_shape_is_drawn_at_any_size() {
    let mut shapes = vec![Snapshot::default(), snapshot(), big()];
    let mut no_lead = snapshot();
    no_lead.agents.retain(|a| a.place != Place::Lead);
    let mut alone = snapshot();
    for a in &mut alone.agents {
        (a.place, a.parent, a.mission) = (Place::Own, None, None);
    }
    let mut many = big();
    for n in 0..4 {
        let copies: Vec<UiAgent> = big()
            .agents
            .into_iter()
            .map(|mut a| {
                a.session_id = format!("{}-{n}", a.session_id);
                a.parent = a.parent.map(|p| format!("{p}-{n}"));
                a.name = Some("検索\u{7}サービス".to_owned());
                a
            })
            .collect();
        many.agents.extend(copies);
    }
    shapes.extend([no_lead, alone, many]);
    for shape in shapes {
        // volee has its own words for a window this small; nothing here counts on it.
        for (width, height) in (1..=4).flat_map(|w| (1..=3).map(move |h| (w, h))) {
            let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
            text::draw(&mut app(shape.clone()), &mut buffer);
        }
        for size in [
            (30, 10),
            (79, 24),
            (80, 23),
            (80, 24),
            (100, 30),
            (190, 50),
            (300, 90),
        ] {
            for terminal in [FINE, Terminal::default()] {
                let mut app = app(shape.clone());
                app.aviary.terminal = terminal;
                let screen = seen(&mut app, size);
                assert!(screen.contains("BIRDS"), "{size:?}\n{screen}");
                assert!(!screen.contains('\u{7}'));
                for code in [KeyCode::Down, KeyCode::Right, KeyCode::Up] {
                    press(&mut app, code);
                    draw_at(&mut app, size);
                }
            }
        }
    }
}

#[test]
fn a_flight_survives_a_resize_and_the_end_of_its_agent() {
    let mut app = app(snapshot());
    let (from, to) = worker(&app.snapshot);
    draw_at(&mut app, (190, 50));
    app.talked(Ok(page(vec![message("m", &from, &to, "Hello.", app.now)])));
    app.now += 500;
    draw_at(&mut app, (190, 50));
    for size in [(80, 24), (60, 20), (100, 30)] {
        app.now += 200;
        draw_at(&mut app, size);
    }
    let mut facts = app.snapshot.clone();
    facts
        .agents
        .retain(|a| a.session_id != from && a.session_id != to);
    app.take(facts);
    run(&mut app, 50);
}

#[test]
fn the_keys_change_the_feathers_and_the_pixels_and_both_are_kept() {
    let dir = tempfile::tempdir().expect("a directory");
    let file = dir.path().join("tui.json");
    std::fs::write(&file, r#"{"theme":"auto"}"#).expect("written");
    let mut app = app(snapshot());
    let first = draw_at(&mut app, (100, 30));
    let Some(Effect::KeepBirds(taste)) = press(&mut app, KeyCode::Char('f')) else {
        panic!("the feathers are kept");
    };
    assert_eq!(taste.plumage, Plumage::Pompon);
    assert_ne!(first, draw_at(&mut app, (100, 30)));
    let Some(Effect::KeepBirds(taste)) = press(&mut app, KeyCode::Char('x')) else {
        panic!("the pixels are kept");
    };
    crate::theme::settings::save_birds(&file, taste).expect("written");
    assert_eq!(crate::theme::settings::load_birds(&file), taste);
    let theme = crate::theme::settings::load(&file).theme;
    assert_eq!(theme.as_deref(), Some("auto"));
}

#[test]
fn a_terminal_without_true_color_gets_words() {
    let mut app = app(snapshot());
    app.aviary.terminal = Terminal::default();
    let screen = seen(&mut app, (100, 30));
    assert!(
        screen.contains("working") && !screen.contains('▄'),
        "{screen}"
    );
    assert!(app.aviary.stage.is_none());
    assert_eq!(app.frame(), None);
}

#[test]
fn what_the_terminal_gets_is_what_was_drawn() {
    // A wide name must not shift the rest of its line.
    let mut facts = snapshot();
    let (id, _) = worker(&facts);
    agent(&mut facts, &id).name = Some("検索サービス".to_owned());
    let mut app = app(facts);
    let mut screen = Screen::new(TestBackend::new(190, 50)).expect("a screen");
    let drawn = draw_at(&mut app, (190, 50));
    screen
        .draw(|frame| frame.buffer_mut().clone_from(&drawn))
        .expect("drawn");
    assert!(text(screen.backend().buffer()).contains("検 索"));
}

#[test]
fn names_come_before_what_was_launched() {
    let mut facts = snapshot();
    let (id, chief) = worker(&facts);
    let one = Drone {
        id: "d".to_owned(),
        kind: "Explore".to_owned(),
        started_at: NOW,
        ..Drone::default()
    };
    let numbered = |n: usize| Drone {
        id: n.to_string(),
        ..one.clone()
    };
    facts
        .agents
        .retain(|a| a.session_id == id || a.session_id == chief);
    let a = agent(&mut facts, &id);
    a.name = Some("refunds-api".to_owned());
    a.drones = (0..9).map(numbered).collect();
    let mut app = app(facts);
    app.selected = Some(id);
    let screen = seen(&mut app, (100, 30));
    let names = &screen[..screen.rfind(" BIRDS ").unwrap_or(0)];
    assert!(names.contains("refunds-api"), "{screen}");
    assert!(
        screen.contains("9 launched"),
        "the line says them all: {screen}"
    );

    // What it does is in clear: a command may hold a secret.
    let mut facts = app.snapshot.clone();
    facts.decisions.clear();
    let a = agent(&mut facts, app.selected.as_deref().unwrap_or_default());
    a.state = Some(AgentState::Working);
    a.doing = Some("Bash: TOKEN=abc curl x".to_owned());
    a.did = vec![crate::fixture::did(0, "runs curl")];
    app.take(facts);
    let screen = seen(&mut app, (160, 40));
    assert!(screen.contains("9 launched · runs curl"), "{screen}");
    assert!(!screen.contains("TOKEN"), "{screen}");
}

fn film_of(app: &mut App) -> Reel {
    let (from, to) = worker(&app.snapshot);
    let actor = |id: &str, place| volee_proto::film::Actor {
        session_id: id.to_owned(),
        name: id.to_owned(),
        place,
        at_first: Some(What::Resting),
        ..volee_proto::film::Actor::default()
    };
    let moment = |minutes: i64, what| volee_proto::film::Moment {
        at: app.now - minutes * 60_000,
        session_id: from.clone(),
        what,
    };
    let words = "Which color?".to_owned();
    let film = volee_proto::film::Film {
        since: app.now - 60 * 60_000,
        until: app.now,
        actors: vec![actor(&from, Place::Worker), actor(&to, Place::Mission)],
        moments: vec![
            moment(50, What::Working),
            moment(40, What::Waiting { words }),
            moment(
                20,
                What::Message {
                    id: "m1".to_owned(),
                    to: to.clone(),
                    words: "Done.".to_owned(),
                },
            ),
        ],
        days: 14,
    };
    Reel {
        shifts: vec![0; 4],
        film,
    }
}

#[test]
fn the_film_is_read_from_the_last_time_plays_and_gives_the_birds_back() {
    let mut app = app(snapshot());
    app.aviary.seen = Some(NOW - 7_200_000);
    draw_at(&mut app, (100, 30));
    let asked = press(&mut app, KeyCode::Char('r'));
    assert_eq!(asked, Some(Effect::Call(Call::Film(NOW - 7_200_000))));
    let reel = film_of(&mut app);
    app.filmed(Ok(reel));
    let mut screens = String::new();
    for _ in 0..400 {
        app.now += 100;
        screens += &seen(&mut app, (100, 30));
    }
    assert!(screens.contains(" FILM ") && !screens.contains(" BIRDS "));
    assert!(screens.contains("waited for you: Which color?"));
    assert!(screens.contains("Done."));
    assert!(screens.contains("the end"));
    draw_at(&mut app, (100, 30));
    assert_eq!(app.frame(), None, "over: nothing runs");
    press(&mut app, KeyCode::Esc);
    assert!(app.aviary.on && seen(&mut app, (100, 30)).contains(" BIRDS "));
}

#[test]
fn the_film_holds_goes_back_and_opens_its_moment() {
    let mut app = app(snapshot());
    let (from, to) = worker(&app.snapshot);
    draw_at(&mut app, (100, 30));
    let reel = film_of(&mut app);
    app.filmed(Ok(reel));
    draw_at(&mut app, (100, 30));
    press(&mut app, KeyCode::Char(' '));
    let held = draw_at(&mut app, (100, 30));
    assert_eq!(app.frame(), None);
    app.now += 5_000;
    assert_eq!(held, draw_at(&mut app, (100, 30)));
    press(&mut app, KeyCode::Right);
    let screen = seen(&mut app, (100, 30));
    assert!(screen.contains("waited for you"));
    // Its bubble too, and no key to answer what is over.
    assert!(
        screen.contains("asked you") && !screen.contains(" answer "),
        "{screen}"
    );
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.overlay, Some(Overlay::Card));
    assert_eq!(app.selected.as_ref(), Some(&from));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Right);
    // The message is read by its id: the last ones may not have it.
    let read = |app: &mut App, id: &str, read| {
        let asked = press(app, KeyCode::Enter);
        assert_eq!(asked, Some(Effect::Call(Call::Message("m1".to_owned()))));
        app.reply(crate::act::Reply::Message(id.to_owned(), read));
    };
    read(&mut app, "m1", Ok(page(Vec::new())));
    assert!(seen(&mut app, (100, 30)).contains("no longer has this message"));
    let whole = message("m1", &from, &to, "Done.\nAll of it.", NOW);
    read(&mut app, "m1", Ok(page(vec![whole])));
    assert!(seen(&mut app, (100, 30)).contains("All of it."));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Left);
    assert!(seen(&mut app, (100, 30)).contains("waited for you"));
}

#[test]
fn a_film_of_nothing_says_so_and_a_still_screen_does_not_play() {
    let mut app = app(snapshot());
    draw_at(&mut app, (100, 30));
    app.filmed(Ok(Reel::default()));
    let screen = seen(&mut app, (100, 30));
    assert!(screen.contains("nothing happened the last day"), "{screen}");
    let week = Effect::Call(Call::Film(NOW - 7 * 24 * 3_600_000));
    assert_eq!(
        press(&mut app, KeyCode::Char('+')),
        Some(week),
        "as it says"
    );
    app.act.settings.animations = false;
    let reel = film_of(&mut app);
    app.filmed(Ok(reel));
    seen(&mut app, (100, 30));
    assert_eq!(app.frame(), None);
    press(&mut app, KeyCode::Right);
    assert!(seen(&mut app, (100, 30)).contains("waited for you"));
}

#[test]
fn the_last_time_is_kept_beside_the_view() {
    let dir = tempfile::tempdir().expect("a directory");
    let view = dir.path().join("state").join("view.json");
    assert_eq!(super::seen(&view, NOW), None);
    leave(&view, NOW).expect("written");
    assert_eq!(super::seen(&view, NOW + 1), Some(NOW));
    assert_eq!(shape(&view), None, "no tree was shown");
}

/// The places of the birds: the row and the column where a click finds each.
fn places(app: &mut App, size: (u16, u16)) -> Vec<(Rect, String)> {
    draw_at(app, size);
    app.hits.clone()
}

#[test]
fn the_same_tree_comes_back_after_a_key_and_after_a_restart() {
    let dir = tempfile::tempdir().expect("a directory");
    let view = dir.path().join("state").join("view.json");
    for size in SIZES {
        let mut first = app(four_missions());
        places(&mut first, size);
        // One mission leaves: its bough goes, and the others stay where they are.
        let (_, chief) = worker(&first.snapshot);
        let mut facts = first.snapshot.clone();
        let own = |a: &UiAgent| a.session_id == chief || a.parent.as_ref() == Some(&chief);
        facts.agents.retain(|a| !own(a));
        first.take(facts.clone());
        for _ in 0..400 {
            first.now += 100;
            draw_at(&mut first, size);
        }
        let tree = first.aviary.shape_now().expect("a tree");
        for key in ['x', 'b', 'b'] {
            press(&mut first, KeyCode::Char(key));
            draw_at(&mut first, size);
            assert_eq!(first.aviary.shape_now().as_ref(), Some(&tree), "{key}");
        }
        keep_shape(&view, &tree).expect("written");
        let mut again = app(facts);
        again.aviary.shape = shape(&view);
        again.now = first.now;
        draw_at(&mut again, size);
        assert_eq!(again.aviary.shape_now(), Some(tree), "{size:?}");
    }
    let files = std::fs::read_dir(view.parent().expect("a directory")).expect("listed");
    assert_eq!(files.count(), 1, "nothing half written is left");
}

#[test]
fn a_tree_that_cannot_be_used_gives_a_fresh_one() {
    let dir = tempfile::tempdir().expect("a directory");
    let view = dir.path().join("view.json");
    let file = dir.path().join(TREE);
    let size = (120, 40);
    let shown = |kept: Option<String>| {
        let mut app = app(four_missions());
        app.aviary.shape = kept;
        let screen = seen(&mut app, size);
        assert!(screen.contains(" BIRDS "), "{screen}");
        let stage = app.aviary.stage.as_ref().expect("a tree");
        assert_eq!(stage.scene.unseated(), 0);
        app.aviary.shape_now().expect("a tree")
    };
    assert_eq!(shape(&view), None, "missing");
    let fresh = shown(None);
    let half = &fresh[..fresh.len() / 2];
    let old = fresh.replacen("oak-1", "oak-0", 1);
    for bad in ["", "\0\u{1}", "oak-1", half, &old] {
        std::fs::write(&file, bad).expect("written");
        assert_eq!(shown(shape(&view)), fresh, "{bad:?}");
    }
    std::fs::write(&file, [0xff, 0xfe, 0x00]).expect("written");
    assert_eq!(shape(&view), None, "no text");
    let long = "oak-1 ".repeat(100_000);
    std::fs::write(&file, long).expect("written");
    assert_eq!(shape(&view), None, "too long to be one");
    // The tree of a larger window: everybody has a place in this one.
    let mut large = app(four_missions());
    draw_at(&mut large, (190, 50));
    std::fs::write(&file, large.aviary.shape_now().expect("a tree")).expect("written");
    shown(shape(&view));
    std::fs::remove_file(&file).expect("removed");
    std::fs::create_dir(&file).expect("a directory in its place");
    assert_eq!(shape(&view), None);
    // It cannot be written there: that is said, and nothing half written is left.
    assert!(keep_shape(&view, &fresh).is_err());
    assert_eq!(std::fs::read_dir(dir.path()).expect("listed").count(), 1);
}

/// Another window may have kept a newer tree: this one keeps its own only if it showed it.
#[test]
fn a_window_that_never_showed_the_birds_keeps_no_tree() {
    let mut first = app(four_missions());
    draw_at(&mut first, (120, 40));
    let tree = first.aviary.shape_now().expect("a tree");
    let mut app = App::new("volee");
    app.now = NOW;
    app.aviary.terminal = FINE;
    app.aviary.shape = Some(tree.clone());
    app.take(four_missions());
    draw_at(&mut app, (120, 40));
    assert_eq!(app.aviary.shape_now(), None);
    press(&mut app, KeyCode::Char('b'));
    draw_at(&mut app, (120, 40));
    press(&mut app, KeyCode::Char('b'));
    assert_eq!(app.aviary.shape_now(), Some(tree), "shown, then closed");
}

/// A terminal that closes ends volee with no time to write: the file has the tree once it settled
/// after a change, and nothing is written while it moves nor while it stays the same.
#[test]
fn the_tree_is_kept_once_it_changed_and_only_then() {
    let dir = tempfile::tempdir().expect("a directory");
    let view = dir.path().join("view.json");
    let file = dir.path().join(TREE);
    for size in SIZES {
        let mut app = app(with_settings());
        // As the loop does: a drawing, then what is to keep.
        let turn = |app: &mut App| {
            app.now += 100;
            draw_at(app, size);
            keep_tree(app, &view, false);
        };
        turn(&mut app);
        let first = shape(&view).expect("written");
        // The birds move, one looks elsewhere, and at a film: the same tree.
        std::fs::remove_file(&file).expect("removed");
        for _ in 0..50 {
            turn(&mut app);
        }
        for key in ['b', 'b', 'f'] {
            press(&mut app, KeyCode::Char(key));
            turn(&mut app);
        }
        let reel = film_of(&mut app);
        app.filmed(Ok(reel));
        for _ in 0..50 {
            turn(&mut app);
        }
        assert!(app.aviary.film.is_some());
        press(&mut app, KeyCode::Esc);
        turn(&mut app);
        assert!(app.aviary.film.is_none() && !file.exists(), "{size:?}");
        // A mission leaves.
        let (_, chief) = worker(&app.snapshot);
        let mut facts = app.snapshot.clone();
        let own = |a: &UiAgent| a.session_id == chief || a.parent.as_ref() == Some(&chief);
        facts.agents.retain(|a| !own(a));
        app.take(facts.clone());
        turn(&mut app);
        let plays = |app: &App| {
            app.aviary
                .stage
                .as_ref()
                .expect("a tree")
                .scene
                .is_playing()
        };
        assert!(plays(&app));
        let mut ends = app.clone();
        for _ in 0..400 {
            if !plays(&app) {
                break;
            }
            assert!(!file.exists(), "{size:?}: not while it moves");
            turn(&mut app);
        }
        let kept = shape(&view).expect("written");
        assert_ne!(kept, first);
        // Leaving in the middle of the movement keeps the same one.
        std::fs::remove_file(&file).expect("removed");
        keep_tree(&mut ends, &view, true);
        assert_eq!(shape(&view).as_ref(), Some(&kept));
        // The next window has everybody where they were, and has nothing to write.
        std::fs::remove_file(&file).expect("removed");
        let mut again = self::app(facts);
        again.aviary.begin(Some(kept.clone()));
        again.now = app.now;
        turn(&mut again);
        assert_eq!(again.aviary.drawn(), Some(kept), "{size:?}");
        assert!(!file.exists());
    }
}

/// A write that fails is not tried again at each drawing, but at the next change.
#[test]
fn a_tree_that_could_not_be_written_waits_for_the_next_change() {
    let dir = tempfile::tempdir().expect("a directory");
    let view = dir.path().join("view.json");
    let file = dir.path().join(TREE);
    std::fs::create_dir(&file).expect("a directory in its place");
    let mut app = app(four_missions());
    draw_at(&mut app, (190, 50));
    keep_tree(&mut app, &view, false);
    std::fs::remove_dir(&file).expect("removed");
    keep_tree(&mut app, &view, false);
    assert!(!file.exists());
    draw_at(&mut app, (120, 40));
    keep_tree(&mut app, &view, false);
    assert!(file.is_file());
}

/// The fixture, then the same without its first mission: the tree has a bough to take back.
fn while_it_changes(size: (u16, u16)) -> App {
    let mut app = app(four_missions());
    draw_at(&mut app, size);
    let (_, chief) = worker(&app.snapshot);
    let mut facts = app.snapshot.clone();
    let own = |a: &UiAgent| a.session_id == chief || a.parent.as_ref() == Some(&chief);
    facts.agents.retain(|a| !own(a));
    app.take(facts);
    for _ in 0..3 {
        app.now += 100;
        draw_at(&mut app, size);
    }
    assert!(plays(&app));
    app
}

fn plays(app: &App) -> bool {
    let stage = app.aviary.stage.as_ref().expect("drawn");
    stage.scene.is_playing()
}

#[test]
fn a_key_ends_the_animation_and_still_does_its_work() {
    let size = (190, 50);
    // Any key, even one that means nothing here.
    let mut idle = while_it_changes(size);
    assert_eq!(press(&mut idle, KeyCode::Char('z')), None);
    assert!(!plays(&idle));
    let mut app = while_it_changes(size);
    let before = app.selected.clone();
    press(&mut app, KeyCode::Down);
    assert!(!plays(&app));
    assert_ne!(app.selected, before, "the arrow chose a bird");
    let mut app = while_it_changes(size);
    let effect = press(&mut app, KeyCode::Char('f'));
    assert!(matches!(effect, Some(Effect::KeepBirds(_))) && !plays(&app));
    let mut app = while_it_changes(size);
    press(&mut app, KeyCode::Esc);
    assert!(!app.aviary.on);
    // And a click chooses the bird it is on.
    let mut app = while_it_changes(size);
    let (place, id) = app.hits.last().cloned().expect("a bird");
    app.aviary_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: place.x,
        row: place.y,
        modifiers: KeyModifiers::NONE,
    });
    assert!(!plays(&app));
    assert_eq!(app.selected, Some(id));
}

#[test]
fn a_resize_shows_the_right_tree_at_once() {
    for to in SIZES {
        let mut app = while_it_changes((120, 40));
        draw_at(&mut app, to);
        let stage = app.aviary.stage.as_ref().expect("drawn");
        assert!(!stage.scene.is_playing(), "{to:?}");
        assert_eq!(stage.scene.unseated(), 0);
        // Too small for a tree, then back: the sides are kept.
        let tree = app.aviary.shape_now();
        assert!(seen(&mut app, (60, 20)).contains("BIRDS"));
        draw_at(&mut app, to);
        assert_eq!(app.aviary.shape_now(), tree, "{to:?}");
    }
}

#[test]
fn every_key_can_be_read_in_24_rows() {
    let mut app = app(snapshot());
    draw_at(&mut app, (80, 24));
    press(&mut app, KeyCode::Char('?'));
    let mut read = seen(&mut app, (80, 24));
    assert!(!read.contains("a V in the sky") && read.contains("more keys"));
    for _ in 0..40 {
        press(&mut app, KeyCode::Down);
    }
    read = seen(&mut app, (80, 24));
    assert!(read.contains("a V in the sky"), "{read}");
}

#[test]
fn a_few_sessions_without_a_mission_have_their_whole_names_at_80x24() {
    let mut machine = snapshot();
    let mut one = machine.agents[0].clone();
    one.place = Place::Own;
    (one.parent, one.mission) = (None, None);
    machine.agents = (0..5)
        .map(|n| {
            let mut agent = one.clone();
            agent.session_id = format!("s{n}");
            agent.name = Some(format!("agent-{n:02}"));
            agent
        })
        .collect();
    machine.decisions.clear();
    let mut app = app(machine);
    let screen = seen(&mut app, (80, 24));
    for n in 0..5 {
        assert!(screen.contains(&format!("agent-{n:02}")), "{n}");
    }
}

#[test]
fn the_clock_of_the_film_never_leaves_the_bottom_line() {
    let mut app = crate::demo::app("volee", NOW);
    app.aviary.terminal = self::app(snapshot()).aviary.terminal;
    draw_at(&mut app, (80, 24));
    app.key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE));
    draw_at(&mut app, (80, 24));
    app.key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
    for _ in 0..330 {
        app.now += 100;
        let screen = seen(&mut app, (80, 24));
        let last = screen.lines().last().unwrap_or_default();
        assert!(last.contains(" FILM "), "{last}");
        assert!(last.contains('▶') || last.contains('‖'), "{last}");
    }
}

#[test]
fn a_mission_nobody_coordinates_has_one_bird_for_each_agent_and_no_other() {
    let mut app = app(missions());
    let mut slots = Slots::default();
    let flock = flock::of(&app, &mut slots);
    let of = |name: &str| {
        let mission = flock.missions.iter().find(|m| m.name == name);
        let mission = mission.unwrap_or_else(|| panic!("{name} has a branch"));
        assert_eq!(mission.lead.as_deref(), Some("lead"), "{name}");
        let workers = mission.workers.iter().map(|w| w.member.id.clone());
        let head = mission.coordinator.as_ref().map(|c| c.name.clone());
        (head, workers.collect::<Vec<_>>())
    };
    let alone = |name: &str| (Some(name.to_owned()), Vec::new());
    assert_eq!(of("checkout-slow"), alone("checkout-slow"));
    assert_eq!(of("volee-0.25.1"), alone("volee 0.25.1"));
    assert_eq!(
        of("search-cart"),
        (None, vec!["box".to_owned(), "index".to_owned()])
    );
    assert_eq!(flock.missions.len(), 4);
    // Its line above them is no agent: nobody looks for it in the list.
    assert_eq!(app.grounded(), 0);
    app.aviary.terminal = Terminal::default();
    for (width, height) in SIZES {
        let shown = seen(&mut app, (width, height));
        insta::assert_snapshot!(format!("missions_{width}x{height}"), shown);
    }
    app.aviary.terminal = FINE;
    let shown = seen(&mut app, (190, 50));
    // The bottom line names the bird that is chosen.
    let shown = shown.lines().take(49).collect::<String>();
    for name in [
        "checkout-slow",
        "login-times",
        "search-cart",
        "index",
        "box",
    ] {
        assert_eq!(shown.matches(name).count(), 1, "{name}: {shown}");
    }
}

/// Its coordinator is not listed: a worker does not take its place for having
/// the name of the mission.
#[test]
fn a_worker_named_as_its_mission_is_not_its_coordinator() {
    let mut machine = missions();
    let card = &mut machine.missions[1];
    assert_eq!(card.name, "login-times");
    card.no_session = false;
    let app = app(machine);
    let flock = flock::of(&app, &mut Slots::default());
    let mut missions = flock.missions.iter();
    let mission = missions.find(|m| m.name == "login-times").unwrap();
    assert!(mission.coordinator.is_none());
    assert_eq!(mission.workers.len(), 1);
}

/// What each agent wears in the tree, by session.
fn worn(app: &App) -> BTreeMap<String, crate::birds::Dress> {
    let flock = flock::of(app, &mut Slots::default());
    let leads = flock
        .leads
        .iter()
        .map(|l| (l.id.clone(), l.dress.expect("told")));
    let boughs = flock.missions.iter().flat_map(|m| {
        let chief = m
            .coordinator
            .iter()
            .map(|c| (c.id.clone(), m.chief_dress()));
        chief.chain(m.workers.iter().map(|w| (w.member.id.clone(), m.dress(w))))
    });
    leads.chain(boughs).collect()
}

#[test]
fn an_agent_has_one_colour_in_the_tree_and_in_its_portrait() {
    for told in [true, false] {
        // In the last one, an agent is all of its mission, and coordinates nobody.
        for mut facts in [snapshot(), big(), four_missions(), missions()] {
            for agent in &mut facts.agents {
                if agent.mission.is_some() {
                    agent.plumage.get_or_insert(volee_proto::plumage::Plumage {
                        coat: Hue::Green,
                        scarf: Some(Hue::Peach),
                        cap: false,
                    });
                }
                // A daemon from before the colours says none.
                agent.plumage = agent.plumage.filter(|_| told);
            }
            if told && let Some(worn) = &mut facts.agents[1].plumage {
                worn.cap = true;
            }
            let app = app(facts);
            let birds = worn(&app);
            assert!(birds.len() > 2);
            for (id, dress) in birds {
                let agent = app.agent(&id).expect("an agent");
                let photo = app.pictured(agent);
                assert_eq!(
                    (dress.coat, dress.cap),
                    (photo.coat, photo.cap),
                    "{id} {told}"
                );
                // Its name, wherever it is written.
                let Color::Rgb(r, g, b) = app.color_of(agent) else {
                    panic!("a colour of the theme");
                };
                assert_eq!(dress.coat, u32::from_be_bytes([0, r, g, b]), "{id} {told}");
                let chief = agent.place == Place::Mission;
                // Without one of its own, a coordinator has the one of its bough.
                if !chief || photo.scarf.is_some() {
                    assert_eq!(dress.scarf, photo.scarf, "{id}");
                }
                assert!(chief || dress.scarf.is_none(), "{id}: a scarf on a worker");
            }
        }
    }
}

#[test]
fn why_an_agent_waits_is_said_also_once_its_session_ended() {
    for (alive, declared) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut facts = snapshot();
        facts.decisions.clear();
        let (id, _) = worker(&facts);
        let one = agent(&mut facts, &id);
        one.alive = alive;
        one.state = Some(AgentState::Idle);
        one.waiting_for = Some("input needed".to_owned());
        one.waits_for_person = Some(volee_proto::ui::WaitsForPerson {
            since: NOW,
            why: "the word on the palette".to_owned(),
            declared,
        });
        let mut app = app(facts);
        assert_eq!(state_of(&app, &id), State::Waiting, "{alive} {declared}");
        let said = &app.asked()[&id];
        // The bubble and the card of its coordinator say the same.
        let words = member_of(&app, &id).words;
        let guess = words.is_some_and(|words| said.starts_with(&format!("{words}: ")));
        assert!(
            said.ends_with("the word on the palette") && guess != declared,
            "{said}"
        );
        let screen = seen(&mut app, (190, 50));
        assert!(screen.contains("palette"), "{alive} {declared}\n{screen}");
    }
}

/// A wait may last for hours: it does not hide what the person looks at meanwhile.
#[test]
fn a_key_opens_the_card_of_a_bird_while_another_waits() {
    for size in [(80, 24), (120, 40), (254, 78)] {
        let mut facts = snapshot();
        facts.decisions.clear();
        let (id, chief) = worker(&facts);
        let one = agent(&mut facts, &id);
        one.state = Some(AgentState::Idle);
        one.waits_for_person = Some(volee_proto::ui::WaitsForPerson {
            since: NOW,
            why: "the word on the palette".to_owned(),
            declared: false,
        });
        let mut app = app(facts);
        let card = format!("? {} · seems to wait", member_of(&app, &id).name);
        app.selected = Some(id.clone());
        let screen = seen(&mut app, size);
        assert!(screen.contains("palette"), "{size:?}\n{screen}");
        assert!(!screen.contains(&card), "{size:?}\n{screen}");
        press(&mut app, KeyCode::Up);
        assert_eq!(app.selected.as_deref(), Some(&*chief));
        let screen = seen(&mut app, size);
        // Its words are in the bubble, or in the bottom line.
        for words in [&*card, "seems to wait: the word"] {
            assert!(screen.contains(words), "{size:?} {words}\n{screen}");
        }
    }
}

/// An agent that did not start asks for something too: in the words of the other views.
#[test]
fn an_agent_that_did_not_start_says_what_it_needs() {
    use volee_proto::prepare::{Phase, Preparation};
    for (phase, words) in [
        (Phase::Asks, "needs your yes"),
        (Phase::Cancelled, "stopped by you"),
    ] {
        let mut facts = snapshot();
        facts.decisions.clear();
        let (id, _) = worker(&facts);
        agent(&mut facts, &id).preparation = Some(Preparation {
            launch: "l1".to_owned(),
            repo: "/work/shop".into(),
            folder: "/work/shop/.claude/worktrees/fix".into(),
            phase,
            step: "bun install".to_owned(),
            since: NOW,
            why: None,
            tail: Vec::new(),
        });
        let mut app = app(facts);
        assert_eq!(state_of(&app, &id), State::Waiting);
        assert_eq!(app.asked()[&id], words);
        assert_eq!(member_of(&app, &id).words.as_deref(), Some(words));
        app.selected = Some(id);
        let screen = seen(&mut app, (190, 50));
        let last = screen.lines().last().unwrap_or_default();
        assert!(last.contains(words), "{last}");
        assert!(screen.matches(words).count() > 1, "{screen}");
        // In words too, its line and the bottom one say the same.
        app.aviary.taste.pixels = Pixels::Text;
        let screen = seen(&mut app, (100, 30));
        assert!(screen.matches(words).count() > 1, "{screen}");
    }
}

/// The same facts, with a mission of this key that people call `name` now.
fn renamed(mut facts: Snapshot, key: &str, name: &str) -> Snapshot {
    if !facts.missions.iter().any(|m| m.name == key) {
        facts.missions.push(MissionCard {
            name: key.to_owned(),
            ..MissionCard::default()
        });
    }
    let mut cards = facts.missions.iter_mut();
    let card = cards.find(|m| m.name == key).expect("its card");
    card.shown = Some(name.to_owned());
    facts
}

/// Its key stays the one of its bough: only the words change, in the tree, in words, on the bottom
/// line and when it closes.
#[test]
fn a_mission_has_its_new_name_everywhere_and_its_bough_stays() {
    let facts = snapshot();
    let (id, chief) = worker(&facts);
    let key = facts.agents.iter().find(|a| a.session_id == id);
    let key = key.and_then(|a| a.mission.clone()).expect("a mission");
    let mut app = app(renamed(facts.clone(), &key, &key));
    draw_at(&mut app, (190, 50));
    let tree = app.aviary.drawn();
    app.take(renamed(facts.clone(), &key, "harbor"));
    app.now += 100;
    let screen = seen(&mut app, (190, 50));
    assert!(screen.contains("harbor"), "{screen}");
    assert_eq!(app.aviary.drawn(), tree);
    let flock = flock::of(&app, &mut Slots::default());
    let mission = flock.missions.iter().find(|m| m.id == key);
    assert_eq!(mission.expect("by its key").name, "harbor");
    app.selected = Some(id);
    assert!(
        app.birds_said().contains(" · harbor"),
        "{}",
        app.birds_said()
    );
    app.selected = Some(chief.clone());
    assert_eq!(app.birds_said().matches("harbor").count(), 1);
    // Beside a version too, it is said once.
    let mut versioned = renamed(facts.clone(), &key, "harbor");
    let mut cards = versioned.missions.iter_mut();
    let card = cards.find(|m| m.name == key).expect("its card");
    let mut version = volee_proto::work::VersionCard::default();
    version.version.repo = "/work/shop".into();
    version.version.number = "1.4.0".to_owned();
    card.version = Some(version);
    app.take(versioned);
    let said = app.birds_said();
    assert!(said.contains("shop 1.4.0"), "{said}");
    assert_eq!(said.matches("harbor").count(), 1, "{said}");
    app.take(renamed(facts.clone(), &key, "harbor"));
    // In a film that holds.
    let mut reel = film_of(&mut app);
    for actor in &mut reel.film.actors {
        actor.mission = Some(key.clone());
    }
    app.filmed(Ok(reel));
    run(&mut app, 20);
    app.aviary.film.as_mut().expect("a film").playing = false;
    app.take(renamed(facts.clone(), &key, "marina"));
    let screen = seen(&mut app, (190, 50));
    assert!(
        screen.contains("marina") && !screen.contains("harbor"),
        "{screen}"
    );
    app.end_film();
    app.take(renamed(facts.clone(), &key, "harbor"));
    // In words.
    app.aviary.taste.pixels = Pixels::Text;
    assert!(seen(&mut app, (100, 30)).contains("harbor"));
    app.aviary.taste.pixels = Pixels::Auto;
    draw_at(&mut app, (190, 50));
    // Renamed, then closed, before anything was drawn.
    let mut facts = renamed(facts, &key, "pier");
    facts.agents.retain(|a| a.mission.as_ref() != Some(&key));
    let mut cards = facts.missions.iter_mut();
    let card = cards.find(|m| m.name == key).expect("its card");
    card.closed_on = Some("2026-12-28".to_owned());
    app.take(facts);
    app.now += 100;
    let screen = seen(&mut app, (190, 50));
    assert!(screen.contains("pier is closed"), "{screen}");
}

/// Two coordinators of one mission have its new name both: the one that holds the bough keeps it.
#[test]
fn a_new_name_does_not_give_a_bough_to_another_coordinator() {
    let mut facts = snapshot();
    let (id, chief) = worker(&facts);
    let key = agent(&mut facts, &id).mission.clone().expect("a mission");
    facts.agents.retain(|a| a.parent.as_ref() != Some(&chief));
    let mut other = agent(&mut facts, &chief).clone();
    other.session_id = "0-another".to_owned();
    other.name = Some("zz".to_owned());
    facts.agents.push(other);
    let holds = |facts: Snapshot| {
        let flock = flock::of(&app(facts), &mut Slots::default());
        let mission = flock.missions.into_iter().find(|m| m.id == key);
        mission.and_then(|m| m.coordinator).map(|c| c.id)
    };
    let before = holds(facts.clone());
    assert!(before.is_some());
    assert_eq!(holds(renamed(facts, &key, "harbor")), before);
}

/// With the settings of a daemon, as they are when nobody changed one.
fn with_settings() -> Snapshot {
    Snapshot {
        settings: crate::settings::invented(),
        ..snapshot()
    }
}

/// Goes to the line of `key` in the window of the settings.
fn go_to(app: &mut App, key: &str) {
    let lines = &app.snapshot.settings;
    let at = lines.iter().position(|s| s.key == key).expect("a line");
    for _ in 0..at {
        press(app, KeyCode::Down);
    }
}

#[test]
fn the_feathers_are_the_same_from_their_key_and_from_the_settings() {
    let ways: [fn(&mut App) -> Option<Effect>; 2] = [
        |app| press(app, KeyCode::Char('f')),
        |app| {
            press(app, KeyCode::Char(','));
            go_to(app, FEATHERS);
            let effect = press(app, KeyCode::Right);
            press(app, KeyCode::Esc);
            effect
        },
    ];
    let said = |ok: bool| volee_proto::act::Acted {
        ok,
        message: String::new(),
    };
    for change in ways {
        let mut app = app(with_settings());
        let before = draw_at(&mut app, (190, 50));
        let tree = app.aviary.drawn();
        let effect = change(&mut app);
        let Some(Effect::Setting(params)) = effect else {
            panic!("the daemon keeps it, once: {effect:?}");
        };
        assert_eq!(
            (params.key.as_str(), params.value),
            (FEATHERS, Some("pompon".into()))
        );
        assert_eq!(app.aviary.taste.plumage, Plumage::Pompon);
        let row = find(&app.snapshot.settings, FEATHERS).expect("a line");
        assert_eq!(row.value, "pompon");
        assert_ne!(draw_at(&mut app, (190, 50)), before);
        assert_eq!(app.aviary.drawn(), tree);
        // A snapshot that left before the daemon knew does not bring the old ones back.
        app.take(with_settings());
        assert_eq!(app.aviary.taste.plumage, Plumage::Pompon);
        assert!(app.setting_said(&said(true)).is_none());
        // Refused, it is as it was, and that is said.
        assert!(change(&mut app).is_some());
        app.setting_said(&said(false));
        assert_eq!(app.aviary.taste.plumage, Plumage::Pompon);
        assert!(app.note.is_some());
    }
}

#[test]
fn the_settings_open_over_the_birds_and_leave_them_as_they_were() {
    for size in SIZES {
        let mut app = app(with_settings());
        draw_at(&mut app, size);
        app.now += 100;
        draw_at(&mut app, size);
        let tree = app.aviary.drawn();
        press(&mut app, KeyCode::Char(','));
        assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
        let screen = seen(&mut app, size);
        assert!(screen.contains("automatic review"), "{screen}");
        press(&mut app, KeyCode::Char(','));
        assert!(app.overlay.is_none() && app.birds_shown());
        app.now += 100;
        draw_at(&mut app, size);
        let scene = &app.aviary.stage.as_ref().expect("still there").scene;
        assert!(!scene.is_playing(), "{size:?}: nothing is played again");
        assert_eq!(app.aviary.drawn(), tree);
    }
}

#[test]
fn animations_switched_off_in_the_settings_stop_the_birds_and_the_film_at_once() {
    let mut app = app(with_settings());
    draw_at(&mut app, (190, 50));
    let mut fewer = with_settings();
    let (_, chief) = worker(&fewer);
    let key = agent(&mut fewer, &chief).mission.clone();
    fewer.agents.retain(|a| a.mission != key);
    press(&mut app, KeyCode::Char(','));
    go_to(&mut app, "animations");
    // Something changes under the window.
    app.take(fewer);
    app.now += 100;
    draw_at(&mut app, (190, 50));
    let playing = |app: &App| {
        let stage = app.aviary.stage.as_ref().expect("a tree");
        stage.scene.is_playing()
    };
    assert!(playing(&app));
    press(&mut app, KeyCode::Right);
    assert!(!app.act.settings.animations);
    draw_at(&mut app, (190, 50));
    assert!(!playing(&app));
    press(&mut app, KeyCode::Esc);

    let mut app = self::app(with_settings());
    let reel = film_of(&mut app);
    app.filmed(Ok(reel));
    run(&mut app, 30);
    let film = |app: &App| app.aviary.film.as_ref().expect("a film").playing;
    assert!(film(&app));
    app.act.settings.animations = false;
    run(&mut app, 1);
    assert!(!film(&app) && !playing(&app));
}

/// An answer that comes once the daemon is gone, a refusal or not, does not bring back older
/// feathers: the file has those of the last press.
#[test]
fn a_late_answer_leaves_the_feathers_kept_without_the_daemon() {
    let said = |ok: bool| volee_proto::act::Acted {
        ok,
        message: String::new(),
    };
    for (before, ok) in [(1, false), (2, false), (1, true), (2, true)] {
        let mut app = app(with_settings());
        draw_at(&mut app, (190, 50));
        for _ in 0..before {
            press(&mut app, KeyCode::Char('f'));
        }
        app.lost();
        let effect = press(&mut app, KeyCode::Char('f'));
        let Some(Effect::KeepBirds(taste)) = effect else {
            panic!("the file has it: {effect:?}");
        };
        assert!(app.setting_said(&said(ok)).is_none(), "nothing older");
        assert_eq!(app.aviary.taste.plumage, taste.plumage, "{before}");
        let row = find(&app.snapshot.settings, FEATHERS).expect("a line");
        assert_eq!(row.value, taste.plumage.name());
    }
}

/// Pressed again before the daemon answered: the last one is worn, and is the last one asked.
#[test]
fn feathers_chosen_twice_before_an_answer_are_the_last_ones() {
    let said = volee_proto::act::Acted {
        ok: true,
        message: String::new(),
    };
    let mut app = app(with_settings());
    draw_at(&mut app, (190, 50));
    assert!(matches!(
        press(&mut app, KeyCode::Char('f')),
        Some(Effect::Setting(_))
    ));
    let first = app.aviary.taste.plumage;
    assert!(
        press(&mut app, KeyCode::Char('f')).is_none(),
        "one at a time"
    );
    let last = app.aviary.taste.plumage;
    assert_ne!(first, last);
    app.take(with_settings());
    let next = app.setting_said(&said);
    let Some(Effect::Setting(params)) = next else {
        panic!("then the last one: {next:?}");
    };
    assert_eq!(params.value, Some(last.name().into()));
    assert!(app.setting_said(&said).is_none());
    assert_eq!(app.aviary.taste.plumage, last);
}

/// What changed while nothing moved is not played once animations are on again.
#[test]
fn animations_switched_on_again_play_nothing_old() {
    let mut app = app(with_settings());
    draw_at(&mut app, (190, 50));
    let mut fewer = with_settings();
    let (_, chief) = worker(&fewer);
    let key = agent(&mut fewer, &chief).mission.clone();
    fewer.agents.retain(|a| a.mission != key);
    let turn = |app: &mut App, on: bool| {
        press(app, KeyCode::Char(','));
        go_to(app, "animations");
        press(app, KeyCode::Right);
        press(app, KeyCode::Esc);
        assert_eq!(app.act.settings.animations, on);
        app.now += 100;
        draw_at(app, (190, 50));
    };
    turn(&mut app, false);
    // The daemon said yes, and its next picture has it.
    let yes = volee_proto::act::Acted {
        ok: true,
        message: String::new(),
    };
    app.setting_said(&yes);
    fewer.settings.clone_from(&app.snapshot.settings);
    app.take(fewer);
    app.now += 100;
    draw_at(&mut app, (190, 50));
    let tree = app.aviary.drawn();
    turn(&mut app, true);
    for _ in 0..30 {
        let scene = &app.aviary.stage.as_ref().expect("a tree").scene;
        assert!(!scene.is_playing() && scene.news().is_none());
        assert_eq!(app.aviary.drawn(), tree);
        run(&mut app, 1);
    }
}

/// A film was read already: without the daemon it goes on, and its keys hold it.
#[test]
fn a_film_is_held_by_its_key_when_the_daemon_is_gone() {
    let mut app = app(with_settings());
    let reel = film_of(&mut app);
    app.filmed(Ok(reel));
    run(&mut app, 10);
    app.lost();
    run(&mut app, 10);
    let playing = |app: &App| app.aviary.film.as_ref().expect("a film").playing;
    assert!(playing(&app));
    press(&mut app, KeyCode::Char(' '));
    assert!(!playing(&app) && app.note.is_none(), "{:?}", app.note);
    press(&mut app, KeyCode::Char(' '));
    assert!(playing(&app));
}
