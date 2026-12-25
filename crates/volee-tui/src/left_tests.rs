//! Where a worker that a closed mission left is listed (ADR 0056).

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_core::AgentState;
use volee_proto::ui::{MissionCard, Place, Snapshot};

use crate::app::{App, CLOSED, Left, Section, View, Zone};
use crate::screen_tests::{app, screen};

const LEFT: &str = "web-checkout";

/// The mission `checkout` is closed: its coordinator is gone, and it left a
/// stopped worker, `web-checkout`, whose work nothing proves.
fn closed() -> Snapshot {
    let mut snapshot = crate::fixture::snapshot();
    snapshot.decisions.clear();
    let of = |a: &volee_proto::ui::UiAgent| a.mission.as_deref() == Some("checkout");
    snapshot.agents.retain(|a| !of(a) || a.session_id == LEFT);
    let worker = snapshot.agents.iter_mut().find(|a| a.session_id == LEFT);
    let worker = worker.unwrap();
    (worker.mission, worker.parent) = (None, None);
    worker.left_by = Some("checkout".to_owned());
    (worker.alive, worker.kept) = (false, true);
    worker.state = Some(AgentState::Stopped);
    worker.drones.clear();
    snapshot.missions = vec![MissionCard {
        name: "checkout".to_owned(),
        closed_on: Some("2026-12-23".to_owned()),
        summary: Some("Sell more than one thing".to_owned()),
        ..MissionCard::default()
    }];
    snapshot
}

fn with(change: impl Fn(&mut Snapshot)) -> App {
    let mut snapshot = closed();
    change(&mut snapshot);
    let mut app = app();
    app.take(snapshot);
    app.selected = Some("try-ratatui".to_owned());
    app
}

fn worker(snapshot: &mut Snapshot) -> &mut volee_proto::ui::UiAgent {
    let mut agents = snapshot.agents.iter_mut();
    agents.find(|a| a.session_id == LEFT).unwrap()
}

fn press(app: &mut App, codes: &[KeyCode]) {
    for code in codes {
        app.key(KeyEvent::new(*code, KeyModifiers::NONE));
    }
}

fn own(app: &App) -> bool {
    let own = app.section(Section::Own);
    own.iter().any(|a| a.session_id == LEFT)
}

/// The rows of All, as `id` or `id+hidden`.
fn all(app: &App) -> Vec<String> {
    let row = |i: &crate::rows::Item| match i.hidden {
        0 => i.id.replace(CLOSED, "CLOSED"),
        n => format!("{}+{n}", i.id.replace(CLOSED, "CLOSED")),
    };
    crate::rows::all(app).iter().map(row).collect()
}

#[test]
fn a_stopped_worker_is_folded_under_the_mission_that_left_it() {
    let mut app = with(|_| {});
    assert!(!own(&app));
    assert_eq!(all(&app).last().unwrap(), "CLOSED+1");
    let tree = crate::tree::roots(&app);
    assert!(tree.iter().all(|a| a.session_id != LEFT), "{tree:?}");
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        app.view = View::All;
        let shown = screen(&mut app, width, height);
        assert!(!shown.contains(LEFT), "{shown}");
        insta::assert_snapshot!(format!("left_folded_{width}x{height}"), shown);
    }
}

#[test]
fn it_is_found_again_by_the_line_the_keys_and_the_filter() {
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let mut app = with(|_| {});
        app.view = View::All;
        screen(&mut app, width, height);
        app.selected = Some(CLOSED.to_owned());
        press(&mut app, &[KeyCode::Enter]);
        assert_eq!(all(&app)[all(&app).len() - 2..], ["CLOSED", LEFT]);
        press(&mut app, &[KeyCode::Down]);
        assert_eq!(app.selected.as_deref(), Some(LEFT));
        let shown = screen(&mut app, width, height);
        assert!(shown.contains(LEFT), "{shown}");
        insta::assert_snapshot!(format!("left_unfolded_{width}x{height}"), shown);
        // `←` goes to their line, then folds it.
        press(&mut app, &[KeyCode::Left, KeyCode::Left]);
        assert_eq!(app.selected.as_deref(), Some(CLOSED));
        assert_eq!(all(&app).last().unwrap(), "CLOSED+1");
    }
    let mut app = with(|_| {});
    screen(&mut app, 190, 50);
    for c in "/web-ch".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.selected.as_deref(), Some(LEFT));
    assert!(all(&app).contains(&LEFT.to_owned()));
    assert_eq!(app.closable(), Ok("checkout".to_owned()));
    // Its own tree in the Tree, with nobody else.
    let roots = crate::tree::roots(&app);
    assert_eq!(roots.len(), 1);
    assert!(screen(&mut app, 190, 50).contains("left by the mission checkout"));
}

#[test]
fn the_tree_shows_all_that_one_mission_left() {
    let mut app = with(|s| {
        let mut other = worker(s).clone();
        other.session_id = "web-other".to_owned();
        other.name = Some("web-other".to_owned());
        s.agents.push(other);
    });
    app.selected = Some(LEFT.to_owned());
    app.view = View::Tree;
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("TREE · left by checkout"), "{shown}");
    assert_eq!(crate::tree::roots(&app).len(), 2);
}

#[test]
fn in_the_rail_it_is_a_line_under_its_mission() {
    let mut app = with(|_| {});
    app.zone = Zone::Rail;
    screen(&mut app, 190, 50);
    app.selected = Some(CLOSED.to_owned());
    press(&mut app, &[KeyCode::Right, KeyCode::Down]);
    assert_eq!(app.selected.as_deref(), Some(LEFT));
    // A new snapshot keeps it.
    app.take(closed());
    assert_eq!(app.selected.as_deref(), Some(LEFT));
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(app.selected.as_deref(), Some(CLOSED));
    app.take(closed());
    assert_eq!(app.selected.as_deref(), Some(CLOSED));
    assert!(!app.closed_unfolded());
}

#[test]
fn who_is_alive_or_has_its_lead_is_never_folded() {
    let alive = with(|s| {
        worker(s).alive = true;
        worker(s).state = Some(AgentState::Idle);
    });
    assert!(own(&alive) && !all(&alive).iter().any(|r| r.starts_with("CLOSED")));
    let under = with(|s| worker(s).parent = Some("lead-shop".to_owned()));
    assert!(!all(&under).iter().any(|r| r.starts_with("CLOSED")));
    let lead = under.agent("lead-shop").unwrap();
    assert!(
        crate::tree::children(&under, lead)
            .iter()
            .any(|a| a.session_id == LEFT)
    );
    // A session nobody launched, stopped too, has no mission to go under.
    let alone = with(|s| {
        worker(s).left_by = None;
        worker(s).place = Place::Own;
    });
    assert!(own(&alone));
}

/// Closing takes the record of the coordinator back, and its session is still
/// listed, stopped in the worktree of the mission. Seen with real agents.
#[test]
fn the_coordinator_of_a_closed_mission_goes_with_what_it_left() {
    let coordinator = |s: &mut Snapshot, branch: &str| {
        let mut other = worker(s).clone();
        other.session_id = "boss".to_owned();
        other.name = Some("checkout".to_owned());
        (other.left_by, other.launch, other.role_source) = (None, None, None);
        (other.place, other.finished) = (Place::Own, true);
        other.branch = Some(branch.to_owned());
        s.agents.push(other);
    };
    let mut app = with(|s| coordinator(s, "mission/checkout"));
    assert!(
        !app.section(Section::Own)
            .iter()
            .any(|a| a.session_id == "boss")
    );
    assert_eq!(all(&app).last().unwrap(), "CLOSED+2");
    assert!(app.column().1.iter().any(|a| a.session_id == "boss"));
    app.selected = Some("boss".to_owned());
    assert_eq!(app.closable(), Ok("checkout".to_owned()));
    // The person asked for the mission: the worker is under its coordinator.
    let mut app = with(|s| {
        coordinator(s, "mission/checkout");
        worker(s).parent = Some("boss".to_owned());
    });
    app.selected = Some(LEFT.to_owned());
    let tree = crate::tree::rows(&app);
    let ids: Vec<_> = tree.iter().filter_map(|row| row.id.as_deref()).collect();
    assert_eq!(ids, ["boss", LEFT]);
    app.selected = Some("try-ratatui".to_owned());
    assert_eq!(all(&app).last().unwrap(), "CLOSED+2");
    assert!(
        !own(&app)
            && !app
                .section(Section::Own)
                .iter()
                .any(|a| a.session_id == "boss")
    );
    // It alone is left, with nothing to close again.
    app.take({
        let mut snapshot = closed();
        coordinator(&mut snapshot, "mission/checkout");
        snapshot.agents.retain(|a| a.session_id != LEFT);
        snapshot
    });
    assert_eq!(all(&app).last().unwrap(), "CLOSED+1");
    app.selected = Some("boss".to_owned());
    assert!(app.closable().is_err());
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("▸ mission · checkout · finished"), "{shown}");
    for branch in ["feat/checkout", "mission/other"] {
        let app = with(|s| coordinator(s, branch));
        assert!(
            app.section(Section::Own)
                .iter()
                .any(|a| a.session_id == "boss")
        );
    }
}

/// Launched with no mission by a lead that is gone: one fold away, with what
/// closed missions left.
#[test]
fn a_stopped_worker_of_a_lead_that_is_gone_is_folded_under_its_name() {
    let of_a_lead = |s: &mut Snapshot| {
        worker(s).left_by = None;
        worker(s).former_lead = Some("lead-developer".to_owned());
    };
    let mut app = with(of_a_lead);
    assert!(!own(&app));
    assert_eq!(all(&app).last().unwrap(), "CLOSED+1");
    app.view = View::All;
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        app.selected = Some("try-ratatui".to_owned());
        app.closed_open = false;
        let folded = screen(&mut app, width, height);
        assert!(!folded.contains(LEFT), "{folded}");
        app.selected = Some(LEFT.to_owned());
        let shown = screen(&mut app, width, height);
        assert!(shown.contains(LEFT), "{shown}");
        insta::assert_snapshot!(format!("left_by_a_lead_{width}x{height}"), shown);
    }
    assert!(app.closable().is_err(), "no mission to close");
    let mut two = closed();
    of_a_lead(&mut two);
    let mut other = worker(&mut two).clone();
    other.session_id = "web-other".to_owned();
    two.agents.push(other);
    app.take(two);
    app.view = View::Tree;
    let shown = screen(&mut app, 190, 50);
    let title = "TREE · left by lead-developer (gone)";
    assert!(shown.contains(title), "{shown}");
    // Alone, without any closed mission.
    app.take({
        let mut snapshot = closed();
        of_a_lead(&mut snapshot);
        snapshot.missions.clear();
        snapshot
    });
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("▾ former leads (1)"), "{shown}");
    // It runs again: it is a session like the others.
    let alive = with(|s| {
        of_a_lead(s);
        worker(s).alive = true;
        worker(s).state = Some(AgentState::Idle);
    });
    assert!(own(&alive) && !all(&alive).iter().any(|r| r.starts_with("CLOSED")));
}

/// A lead that stopped is listed as long as somebody it asked for is: it
/// would hold the worker for ever, and the worker would hold it.
#[test]
fn a_stopped_lead_does_not_hold_what_a_closed_mission_left() {
    let mut app = with(|s| {
        worker(s).parent = Some("lead-shop".to_owned());
        let lead = s.agents.iter_mut().find(|a| a.session_id == "lead-shop");
        let lead = lead.unwrap();
        (lead.alive, lead.kept) = (false, true);
        lead.state = Some(AgentState::Stopped);
    });
    assert_eq!(all(&app).last().unwrap(), "CLOSED+1");
    assert_eq!(all(&app).iter().filter(|id| *id == LEFT).count(), 0);
    let lead = app.agent("lead-shop").unwrap();
    let under = crate::tree::children(&app, lead);
    assert!(under.iter().all(|a| a.session_id != LEFT));
    app.selected = Some(LEFT.to_owned());
    let roots = crate::tree::roots(&app);
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].session_id, LEFT);
    assert_eq!(all(&app)[all(&app).len() - 2..], ["CLOSED", LEFT]);
}

#[test]
fn work_to_read_still_waits_for_the_person() {
    let mut app = with(|s| worker(s).finished = true);
    let (_, finished) = app.column();
    assert!(finished.iter().any(|a| a.session_id == LEFT));
    assert!(!own(&app));
    assert!(screen(&mut app, 190, 50).contains(LEFT));
}

#[test]
fn a_mission_too_old_to_be_sent_is_named_by_what_it_left() {
    let mut app = with(|s| s.missions.clear());
    app.closed_open = true;
    let missions = app.closed_missions();
    assert_eq!(missions.len(), 1);
    assert_eq!(
        (missions[0].from, missions[0].agents.len()),
        (Left::Mission("checkout"), 1)
    );
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("closed (1)"), "{shown}");
    app.selected = Some(CLOSED.to_owned());
    app.take({
        let mut snapshot = closed();
        snapshot.missions.clear();
        snapshot
    });
    assert_eq!(app.selected.as_deref(), Some(CLOSED));
}

/// What the daemon says can be set aside.
fn aside() -> volee_proto::act::Aside {
    let path = "/home/you/work/shop-web/.claude/worktrees/web-checkout";
    volee_proto::act::Aside {
        ok: true,
        repo: "/home/you/work/shop-web".into(),
        path: path.into(),
        branch: "feat/checkout".to_owned(),
        tip: "4be19c70aa11".to_owned(),
        base: Some("main".to_owned()),
        ahead: 2,
        back: format!("git worktree add {path} feat/checkout"),
        ..volee_proto::act::Aside::default()
    }
}

#[test]
fn the_person_sets_aside_what_was_left_once_they_read_what_it_is() {
    use crate::act::{Call, Mode, Reply};
    use crate::app::Effect;
    use volee_proto::act::{Acted, SetAside};
    let mut app = with(|_| {});
    app.selected = Some(LEFT.to_owned());
    let cwd = app.agent(LEFT).unwrap().cwd.clone();
    let mut effect = None;
    for c in " az".chars() {
        effect = app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    let look = SetAside {
        path: cwd,
        ..SetAside::default()
    };
    assert_eq!(effect, Some(Effect::Call(Call::Aside(look))));
    // Nothing is asked before the daemon said what it is.
    assert_eq!(app.act.mode, Mode::None);
    app.reply(Reply::Aside(aside()));
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("set this work aside?"), "{shown}");
        insta::assert_snapshot!(format!("set_aside_{width}x{height}"), shown);
    }
    let yes = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE);
    assert_eq!(app.key(yes), None, "not in the first half second");
    app.now += 1000;
    let done = SetAside {
        path: aside().path,
        tip: Some(aside().tip),
        by: None,
    };
    assert_eq!(app.key(yes), Some(Effect::Call(Call::Aside(done))));
    app.reply(Reply::Acted {
        title: "set aside",
        acted: Acted {
            ok: true,
            message: "Set aside the work of feat/checkout".to_owned(),
        },
    });
    assert!(app.act.removing.is_none());
    assert!(screen(&mut app, 100, 30).contains("Set aside the work"));
}

#[test]
fn what_cannot_be_set_aside_says_why() {
    use crate::act::{Mode, Reply};
    let mut app = with(|_| {});
    app.selected = Some("try-ratatui".to_owned());
    assert!(app.can(crate::can::Do::SetAside).is_err());
    app.selected = Some(LEFT.to_owned());
    assert_eq!(app.can(crate::can::Do::SetAside), Ok(()));
    app.reply(Reply::Aside(volee_proto::act::Aside {
        message: "Kept: uncommitted changes".to_owned(),
        ..volee_proto::act::Aside::default()
    }));
    assert_eq!(app.act.mode, Mode::None);
    assert!(screen(&mut app, 100, 30).contains("Kept: uncommitted changes"));
}
