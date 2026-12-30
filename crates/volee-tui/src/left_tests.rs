//! Where a worker that a closed mission left is (ADR 0082): nowhere on the screen of
//! the work in progress, and in Worktrees until the person decides. What a lead that
//! is gone left is still folded in the rail (ADR 0056).

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_core::AgentState;
use volee_proto::ui::{MissionCard, Place, Snapshot};

use crate::app::{App, CLOSED, Overlay, Section, Zone};
use crate::drawer::Shape;
use crate::screen_tests::{app, screen};
use crate::sift::Filter;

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

/// The same worker, launched with no mission by a lead that is gone.
fn of_a_lead(snapshot: &mut Snapshot) {
    worker(snapshot).left_by = None;
    worker(snapshot).former_lead = Some("lead-developer".to_owned());
}

/// Its worktree, as the daemon lists it.
fn row(app: &App) -> volee_proto::act::WorktreeRow {
    let agent = app.agent(LEFT).unwrap();
    volee_proto::act::WorktreeRow {
        repo_name: "shop-web".to_owned(),
        path: agent.cwd.clone(),
        branch: agent.branch.clone(),
        base: Some("main".to_owned()),
        ahead: 2,
        unproven: Some("no merged pull request holds it".to_owned()),
        kept_because: Some("no proof that its work landed".to_owned()),
        unproven_only: true,
        ..volee_proto::act::WorktreeRow::default()
    }
}

#[test]
fn what_a_closed_mission_left_is_nowhere_on_the_screen_of_the_work() {
    let mut app = with(|s| worker(s).finished = true);
    assert!(app.put_away(app.agent(LEFT).unwrap()));
    assert!(!own(&app));
    let rows = all(&app);
    assert!(
        !rows
            .iter()
            .any(|id| id.contains(LEFT) || id.starts_with("CLOSED")),
        "{rows:?}"
    );
    let tree = crate::tree::roots(&app);
    assert!(tree.iter().all(|a| a.session_id != LEFT), "{tree:?}");
    // Finished work of a closed mission is not news: neither counted nor to read.
    assert_eq!(app.counts().1, 0);
    assert!(app.column().1.iter().all(|a| a.session_id != LEFT));
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        for shape in [Shape::List, Shape::Tree] {
            app.put_shape(shape);
            let shown = screen(&mut app, width, height);
            assert!(
                !shown.contains(LEFT) && !shown.contains("closed ("),
                "{shown}"
            );
        }
        insta::assert_snapshot!(
            format!("left_folded_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
    // `.` shows the ended sessions, and no filter brings it back.
    press(&mut app, &[KeyCode::Char('.')]);
    assert!(!all(&app).contains(&LEFT.to_owned()));
    app.sift(Filter::Word("web-ch".to_owned()));
    assert!(!all(&app).contains(&LEFT.to_owned()));
    app.sift(Filter::All);
    press(&mut app, &[KeyCode::Char('M')]);
    assert!(!screen(&mut app, 190, 50).contains(LEFT));
}

#[test]
fn it_is_in_worktrees_under_the_mission_that_left_it() {
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let mut app = with(|_| {});
        app.act.worktrees.rows = vec![row(&app)];
        app.act.worktrees_read = true;
        press(&mut app, &[KeyCode::Char('W')]);
        app.reply(crate::act::Reply::Worktrees(
            volee_proto::act::WorktreeList {
                rows: vec![row(&app)],
                ..volee_proto::act::WorktreeList::default()
            },
        ));
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("left by checkout"), "{shown}");
        assert!(
            shown.contains("feat/checkout") || shown.contains(LEFT),
            "{shown}"
        );
        insta::assert_snapshot!(format!("left_unfolded_{width}x{height}"), shown);
    }
    // By the name the mission was given since.
    let mut app = with(|s| s.missions[0].shown = Some("faster-cart".to_owned()));
    app.act.worktrees.rows = vec![row(&app)];
    let group = app.group_of(&app.act.worktrees.rows[0]);
    assert_eq!(group, crate::act::trees::Group::Left("checkout".to_owned()));
    press(&mut app, &[KeyCode::Char('W')]);
    app.reply(crate::act::Reply::Worktrees(
        volee_proto::act::WorktreeList {
            rows: vec![row(&app)],
            ..volee_proto::act::WorktreeList::default()
        },
    ));
    assert!(screen(&mut app, 190, 50).contains("left by faster-cart"));
}

#[test]
fn closing_a_mission_says_once_who_it_left_and_where_they_are() {
    // The mission is open, and its worker stopped.
    let open = || {
        let mut snapshot = closed();
        let worker = worker(&mut snapshot);
        (worker.mission, worker.left_by) = (Some("checkout".to_owned()), None);
        snapshot.missions[0].closed_on = None;
        snapshot
    };
    let mut app = app();
    app.take(open());
    assert_eq!(app.overlay, None);
    // It left two: the worktree of one stays, the other's went with the close.
    let both = || {
        let mut snapshot = closed();
        let mut tidied = worker(&mut snapshot).clone();
        tidied.session_id = "api-checkout".to_owned();
        tidied.name = Some("api-checkout".to_owned());
        tidied.cwd = "/gone/api-checkout".into();
        snapshot.agents.push(tidied);
        snapshot
    };
    // Nothing is said before the worktrees are read: volee asks, and waits.
    let asks = app.take(both());
    assert_eq!(app.overlay, None);
    assert!(
        matches!(
            asks,
            Some(crate::app::Effect::Call(crate::act::Call::Worktrees))
        ),
        "{asks:?}"
    );
    let stays = volee_proto::act::WorktreeList {
        rows: vec![row(&app)],
        ..volee_proto::act::WorktreeList::default()
    };
    app.reply(crate::act::Reply::Worktrees(stays));
    let Some(Overlay::Told(report)) = app.overlay.clone() else {
        panic!("{:?}", app.overlay);
    };
    assert_eq!(report.title, "checkout is closed");
    let said = report.lines.join(" ");
    // Only the one that Worktrees has under « left by ».
    // And only what volee knows: that its worktree stays. Why is in Worktrees.
    assert!(
        said.contains("It left web-checkout: its worktree stays."),
        "{said}"
    );
    assert!(!said.contains("proven"), "{said}");
    assert!(said.contains("says why"), "{said}");
    assert!(said.contains("W, under « left by checkout »"), "{said}");
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("Nothing is lost"), "{shown}");
    }
    // Once: neither the next snapshot nor the next read says it again.
    app.overlay = None;
    app.take(both());
    let stays = volee_proto::act::WorktreeList {
        rows: vec![row(&app)],
        ..volee_proto::act::WorktreeList::default()
    };
    app.reply(crate::act::Reply::Worktrees(stays));
    assert_eq!(app.overlay, None);
    // One that left nobody says nothing.
    let mut app = self::app();
    app.take(open());
    app.take({
        let mut snapshot = closed();
        snapshot.agents.retain(|a| a.session_id != LEFT);
        snapshot
    });
    assert_eq!(app.overlay, None);
}

/// The read of the worktrees fails: the next picture asks again, and what the
/// mission left is still said, with the words for several.
#[test]
fn a_read_that_fails_is_asked_again_for_what_a_mission_left() {
    let open = || {
        let mut snapshot = closed();
        let worker = worker(&mut snapshot);
        (worker.mission, worker.left_by) = (Some("checkout".to_owned()), None);
        snapshot.missions[0].closed_on = None;
        snapshot
    };
    // Two of it stay, in the same worktree.
    let two = || {
        let mut snapshot = closed();
        let mut other = worker(&mut snapshot).clone();
        other.session_id = "api-checkout".to_owned();
        other.name = Some("api-checkout".to_owned());
        snapshot.agents.push(other);
        snapshot
    };
    let is_read = |asks: &Option<crate::app::Effect>| {
        matches!(
            asks,
            Some(crate::app::Effect::Call(crate::act::Call::Worktrees))
        )
    };
    let mut app = app();
    app.take(open());
    assert!(is_read(&app.take(two())));
    app.reply(crate::act::Reply::Failed(
        "the daemon did not answer".to_owned(),
    ));
    app.overlay = None;
    // Asked again at the next picture, once.
    assert!(is_read(&app.take(two())));
    assert!(!is_read(&app.take(two())));
    let stays = volee_proto::act::WorktreeList {
        rows: vec![row(&app)],
        ..volee_proto::act::WorktreeList::default()
    };
    app.reply(crate::act::Reply::Worktrees(stays));
    let Some(Overlay::Told(report)) = app.overlay.clone() else {
        panic!("{:?}", app.overlay);
    };
    let said = report.lines.join(" ");
    assert!(
        said.contains("It left web-checkout, api-checkout: their worktrees stay."),
        "{said}"
    );
    assert!(said.contains("Nothing is lost"), "{said}");
}

/// The close removed the worktree and deleted the branch as merged: the agent is
/// still put away with its mission, and nothing of it stays. Nothing is said.
#[test]
fn a_close_that_left_nothing_says_nothing() {
    let open = || {
        let mut snapshot = closed();
        let worker = worker(&mut snapshot);
        (worker.mission, worker.left_by) = (Some("checkout".to_owned()), None);
        snapshot.missions[0].closed_on = None;
        snapshot
    };
    let mut app = app();
    app.take(open());
    // The close still stops and tidies: its worktree is still there, and volee
    // does not even ask yet.
    let closing = {
        let mut snapshot = closed();
        worker(&mut snapshot).ended = Some(volee_proto::ui::Ended::WithItsMission);
        snapshot
    };
    assert_eq!(app.take(closing.clone()), None);
    let still = volee_proto::act::WorktreeList {
        rows: vec![row(&app)],
        ..volee_proto::act::WorktreeList::default()
    };
    app.reply(crate::act::Reply::Worktrees(still));
    assert_eq!(app.take(closing), None);
    assert_eq!(app.overlay, None);
    // It is over: now the worktrees are read.
    let asks = app.take(closed());
    assert!(
        matches!(
            asks,
            Some(crate::app::Effect::Call(crate::act::Call::Worktrees))
        ),
        "{asks:?}"
    );
    assert_eq!(app.overlay, None);
    // No worktree of it is left: only the main checkout.
    let main = volee_proto::act::WorktreeRow {
        main: true,
        path: "/code/shop-web".into(),
        ..volee_proto::act::WorktreeRow::default()
    };
    let read = |rows, reading| volee_proto::act::WorktreeList {
        rows,
        reading,
        ..volee_proto::act::WorktreeList::default()
    };
    // While the daemon still reads, nothing is concluded.
    app.reply(crate::act::Reply::Worktrees(read(vec![main.clone()], true)));
    assert_eq!(app.overlay, None);
    app.reply(crate::act::Reply::Worktrees(read(vec![main], false)));
    assert_eq!(app.overlay, None);
    // And a later read that would show one does not bring it back: it was judged.
    let late = read(vec![row(&app)], false);
    app.reply(crate::act::Reply::Worktrees(late));
    assert_eq!(app.overlay, None);
}

/// Nothing that a filter shows is left out of the screen in silence: neither what
/// has no place in the tree, nor the tree when one group is alone on screen.
#[test]
fn a_filter_says_how_many_it_shows_that_are_not_on_screen() {
    let cases = [
        // `nightly-deps` is in the tree, what the lead left is not.
        ("nightly-deps", "1 more outside the tree"),
        // What the lead left is alone on screen.
        (LEFT, "2 more outside this group"),
    ];
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        for (selected, words) in cases {
            let mut app = with(|s| {
                of_a_lead(s);
                for agent in &mut s.agents {
                    agent.repo = Some("deps".to_owned());
                }
                s.agents
                    .retain(|a| a.place != Place::Lead && a.place != Place::Mission);
            });
            app.sift(Filter::Repository("deps".to_owned()));
            app.selected = Some(selected.to_owned());
            app.put_shape(Shape::Tree);
            let shown = screen(&mut app, width, height);
            assert!(shown.contains(words) || width < 100, "{shown}");
            let brief = if selected == LEFT { "2 more" } else { "1 more" };
            assert!(shown.contains(brief), "{shown}");
            assert!(shown.contains("v lists all"), "{shown}");
            app.put_shape(Shape::List);
            let shown = screen(&mut app, width, height);
            assert!(!shown.contains("v lists all"), "{shown}");
            for id in ["nightly-deps", "try-ratatui", LEFT] {
                assert!(all(&app).contains(&id.to_owned()), "{id}: {shown}");
            }
            // Without a filter nothing is left out that the person asked for.
            app.sift(Filter::All);
            assert_eq!(crate::tree::elsewhere(&app), 0);
        }
    }
}

#[test]
fn in_the_rail_what_a_lead_left_is_a_line_under_its_name() {
    let mut app = with(of_a_lead);
    app.zone = Zone::Rail;
    screen(&mut app, 190, 50);
    app.selected = Some(CLOSED.to_owned());
    press(&mut app, &[KeyCode::Right, KeyCode::Down]);
    assert_eq!(app.selected.as_deref(), Some(LEFT));
    // A new snapshot keeps it.
    let again = || {
        let mut snapshot = closed();
        of_a_lead(&mut snapshot);
        snapshot
    };
    app.take(again());
    assert_eq!(app.selected.as_deref(), Some(LEFT));
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(app.selected.as_deref(), Some(CLOSED));
    app.take(again());
    assert_eq!(app.selected.as_deref(), Some(CLOSED));
    assert!(!app.closed_unfolded());
}

#[test]
fn who_is_alive_or_never_had_a_mission_is_not_put_away() {
    let alive = with(|s| {
        worker(s).alive = true;
        worker(s).state = Some(AgentState::Idle);
    });
    assert!(own(&alive) && !alive.put_away(alive.agent(LEFT).unwrap()));
    // A session nobody launched, stopped too, has no mission that left it.
    let alone = with(|s| {
        worker(s).left_by = None;
        worker(s).place = Place::Own;
    });
    assert!(own(&alone));
}

/// Closing takes the record of the coordinator back, and its session is still
/// listed by the daemon, stopped in the worktree of the mission: the branch says
/// whose it is. Seen with real agents.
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
    let app = with(|s| coordinator(s, "mission/checkout"));
    let in_own = |app: &App| {
        app.section(Section::Own)
            .iter()
            .any(|a| a.session_id == "boss")
    };
    assert!(!in_own(&app) && app.put_away(app.agent("boss").unwrap()));
    assert!(
        !all(&app)
            .iter()
            .any(|id| id == "boss" || id.starts_with("CLOSED"))
    );
    assert!(app.column().1.is_empty(), "its finished work is no news");
    // Another branch says nothing of a mission.
    for branch in ["feat/checkout", "mission/other"] {
        let app = with(|s| coordinator(s, branch));
        assert!(in_own(&app), "{branch}");
    }
}

/// Launched with no mission by a lead that is gone: one fold away in the rail.
#[test]
fn a_stopped_worker_of_a_lead_that_is_gone_is_folded_under_its_name() {
    let mut app = with(of_a_lead);
    assert!(!own(&app));
    assert_eq!(all(&app).last().unwrap(), "CLOSED+1");
    app.put_shape(Shape::List);
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        app.selected = Some("try-ratatui".to_owned());
        app.closed_open = false;
        let folded = screen(&mut app, width, height);
        assert!(!folded.contains(LEFT), "{folded}");
        app.selected = Some(LEFT.to_owned());
        let shown = screen(&mut app, width, height);
        assert!(
            shown.contains(LEFT) && shown.contains("FORMER LEADS"),
            "{shown}"
        );
        insta::assert_snapshot!(format!("left_by_a_lead_{width}x{height}"), shown);
    }
    assert!(app.closable().is_err(), "no mission to close");
    let mut two = closed();
    of_a_lead(&mut two);
    let mut other = worker(&mut two).clone();
    other.session_id = "web-other".to_owned();
    two.agents.push(other);
    app.take(two);
    app.put_shape(Shape::Tree);
    let shown = screen(&mut app, 190, 50);
    let left = "left by  the former lead";
    assert!(shown.contains(left), "{shown}");
    assert_eq!(crate::tree::roots(&app).len(), 2);
    assert!(shown.contains("▾ former leads (1)"), "{shown}");
    // It runs again: it is a session like the others.
    let alive = with(|s| {
        of_a_lead(s);
        worker(s).alive = true;
        worker(s).state = Some(AgentState::Idle);
    });
    assert!(own(&alive) && !all(&alive).iter().any(|r| r.starts_with("CLOSED")));
    // Found by the name of that lead.
    let mut app = with(of_a_lead);
    screen(&mut app, 190, 50);
    for c in "/lead-dev".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.selected.as_deref(), Some(LEFT));
}

/// Closing gives what it leaves to the lead that asked for the mission. That lead goes
/// on with something else, or stopped: the worker is no card of it.
#[test]
fn a_lead_does_not_hold_what_a_closed_mission_left() {
    for stopped in [false, true] {
        let mut app = with(|s| {
            worker(s).parent = Some("lead-shop".to_owned());
            // Its worktree is on a commit, with no branch.
            (worker(s).branch, worker(s).changes) = (None, None);
            if stopped {
                let lead = s.agents.iter_mut().find(|a| a.session_id == "lead-shop");
                let lead = lead.unwrap();
                (lead.alive, lead.kept) = (false, true);
                lead.state = Some(AgentState::Stopped);
            }
        });
        assert!(!all(&app).contains(&LEFT.to_owned()));
        let lead = app.agent("lead-shop").unwrap();
        let under = crate::tree::children(&app, lead);
        assert!(under.iter().all(|a| a.session_id != LEFT));
        app.selected = Some("lead-shop".to_owned());
        app.put_shape(Shape::Tree);
        assert!(!screen(&mut app, 190, 50).contains(LEFT));
    }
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
    // Its last hook named the main checkout.
    let folder = std::path::PathBuf::from("/work/shop-web/.claude/worktrees/web-checkout");
    let mut app = with(|snapshot| {
        of_a_lead(snapshot);
        worker(snapshot).worked_in = Some(folder.clone());
    });
    app.selected = Some(LEFT.to_owned());
    assert_ne!(app.agent(LEFT).unwrap().cwd, folder);
    let mut effect = None;
    for c in " az".chars() {
        effect = app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    let look = SetAside {
        path: folder,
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
        ..SetAside::default()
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
    let mut app = with(of_a_lead);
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

#[test]
fn who_went_on_with_the_work_is_said_with_how_it_is_known() {
    let shown = |change: &dyn Fn(&mut volee_proto::ui::UiAgent)| {
        let mut app = with(|snapshot| {
            of_a_lead(snapshot);
            change(worker(snapshot));
        });
        app.selected = Some(LEFT.to_owned());
        app.put_shape(Shape::List);
        screen(&mut app, 100, 30);
        press(&mut app, &[KeyCode::Char('o')]);
        screen(&mut app, 100, 30)
    };
    let taken = |noted| volee_proto::ui::TakenOver {
        by: "web-cart".to_owned(),
        noted,
    };
    let deduced = shown(&|agent| {
        agent.taken_over = Some(taken(false));
        agent.lines_landed = Some(80);
    });
    assert!(
        deduced.contains("Its work is taken over (deduced) by web-cart."),
        "{deduced}"
    );
    assert!(!deduced.contains("80%"), "{deduced}");
    let noted = shown(&|agent| agent.taken_over = Some(taken(true)));
    assert!(noted.contains("(noted) by web-cart"), "{noted}");
    // However long the name is.
    let long = shown(&|agent| {
        agent.taken_over = Some(volee_proto::ui::TakenOver {
            by: "a-very-long-name-".repeat(9),
            noted: true,
        });
    });
    assert!(
        long.contains("Its work is taken over (noted) by") && long.contains("a-very-long-name-"),
        "{long}"
    );
    let hint = shown(&|agent| agent.lines_landed = Some(80));
    assert!(
        hint.contains("80% of its lines are in the default branch: a hint, not a proof."),
        "{hint}"
    );
    assert!(!shown(&|agent| agent.lines_landed = Some(0)).contains("0% of its"));
}

/// The window that closes a mission asks what becomes of each work nothing
/// proves. Without an answer it stays.
#[test]
fn closing_asks_what_becomes_of_the_work_nothing_proves() {
    use crate::act::{GUARD_MS, Mode};
    use crate::app::Effect;
    use crate::close::decide::Fate;
    use volee_proto::act::WorktreeRow;
    let mut snapshot = crate::fixture::snapshot();
    snapshot.decisions.clear();
    for agent in &mut snapshot.agents {
        if agent.mission.as_deref() == Some("checkout") {
            agent.state = Some(AgentState::Idle);
            agent.drones.clear();
        }
    }
    let of = |a: &&volee_proto::ui::UiAgent| {
        a.mission.as_deref() == Some("checkout") && a.place == Place::Worker
    };
    let rows: Vec<WorktreeRow> = snapshot
        .agents
        .iter()
        .filter(of)
        .enumerate()
        .map(|(at, agent)| WorktreeRow {
            path: agent.cwd.clone(),
            branch: agent.branch.clone(),
            base: Some("main".to_owned()),
            ahead: 2,
            agents: agent.name.clone().into_iter().collect(),
            unproven: Some("no merged pull request holds it".to_owned()),
            taken_by: (at == 0).then(|| "feat/cart".to_owned()),
            dirty: at > 1,
            ..WorktreeRow::default()
        })
        .collect();
    let mut app = app();
    app.take(snapshot);
    app.act.mode = Mode::CloseMission {
        name: "checkout".to_owned(),
        text: "Sell more than one thing".to_owned(),
        plan: None,
    };
    let plan = {
        let find = |_: &volee_proto::ui::UiAgent| {
            Ok(crate::end::Target::Pane {
                multiplexer: "tmux",
                pid: 7,
            })
        };
        let inspect = |_: &WorktreeRow| volee_git::sensitive::Sensitive::default();
        let machine = crate::close::Machine {
            rows: &rows,
            find: &find,
            inspect: &inspect,
        };
        crate::close::plan(&app.snapshot, "checkout", None, &machine, &[]).unwrap()
    };
    let asked = plan.undecided().len();
    assert!(asked >= 1 && plan.kept.len() >= asked, "{plan:?}");
    app.can_close("checkout", Ok(plan));
    app.now += GUARD_MS;
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("▸ stays, in Worktrees"), "{shown}");
    press(&mut app, &[KeyCode::Tab]);
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let shown = screen(&mut app, width, height);
        assert!(
            shown.contains("taken over (deduced) by feat/cart"),
            "{shown}"
        );
        insta::assert_snapshot!(format!("close_asks_{width}x{height}"), shown);
    }
    // The line that is typed is the same field as before.
    press(&mut app, &[KeyCode::Tab, KeyCode::Char('!')]);
    let effect = app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    let Some(Effect::Close(plan, text)) = effect else {
        panic!("{effect:?}");
    };
    assert_eq!(text, "Sell more than one thing!");
    assert_eq!(plan.undecided()[0].1.fate(), &Fate::Aside);
    assert!(
        plan.undecided()[1..]
            .iter()
            .all(|(_, open)| open.fate() == &Fate::Stays)
    );
}

/// Ten of them do not fit in a small terminal: the one the keys are on is
/// always there, whole, with what is typed.
#[test]
fn many_works_to_decide_of_keep_the_chosen_one_in_sight() {
    use crate::act::Mode;
    use crate::close::decide::{Fate, Open};
    use crate::close::{Note, Plan};
    let kept = |at: usize| Note {
        name: format!("worker-{at}"),
        why: "no proof that its work landed: no merged pull request holds it".to_owned(),
        open: Some(Open {
            fates: vec![Fate::Stays, Fate::Aside],
            ..Open::default()
        }),
        ..Note::default()
    };
    let mut app = with(|_| {});
    app.act.mode = Mode::CloseMission {
        name: "checkout".to_owned(),
        text: "Sell more than one thing".to_owned(),
        plan: Some(Box::new(Plan {
            mission: "checkout".to_owned(),
            kept: (0..10).map(kept).collect(),
            ..Plan::default()
        })),
    };
    for at in 0..10 {
        press(&mut app, &[KeyCode::Tab]);
        let shown = screen(&mut app, 80, 24);
        for wanted in [
            &format!("worker-{at}: no proof"),
            "▸ set aside",
            "Sell more than one thing",
            "↵ close",
        ] {
            assert!(shown.contains(wanted), "{wanted}: {shown}");
        }
        press(&mut app, &[KeyCode::Down]);
    }
    insta::assert_snapshot!("close_asks_many_80x24", screen(&mut app, 80, 24));
}

/// What becomes of each is never cut, however wide a name is, and what does
/// not fit above is counted.
#[test]
fn a_long_name_or_a_long_plan_never_hides_what_is_decided() {
    use crate::act::Mode;
    use crate::close::decide::{Fate, Open};
    use crate::close::{Note, Plan};
    let taken = Fate::Taken(volee_proto::ui::TakenOver {
        by: "後続".repeat(20),
        noted: false,
    });
    let open = |at: usize| Open {
        fates: vec![Fate::Stays, Fate::Aside, taken.clone()],
        chosen: at % 3,
        ..Open::default()
    };
    let kept = |at: usize| Note {
        name: format!("{at}-{}", "作業".repeat(30)),
        why: "no proof that its work landed".to_owned(),
        open: Some(open(at)),
        ..Note::default()
    };
    let mut app = with(|_| {});
    let mode = |plan: Plan| Mode::CloseMission {
        name: "checkout".to_owned(),
        text: "Sell more than one thing".to_owned(),
        plan: Some(Box::new(plan)),
    };
    app.act.mode = mode(Plan {
        mission: "checkout".to_owned(),
        kept: (0..10).map(kept).collect(),
        ..Plan::default()
    });
    let shown = screen(&mut app, 80, 24);
    let rows = |start: &str| {
        let row = shown.lines().find(|line| line.contains(start));
        row.unwrap_or_else(|| panic!("{start}: {shown}")).to_owned()
    };
    assert!(rows("  1-").contains("…: set aside: remove its worktree"));
    assert!(rows("  2-").contains(": remove its worktree: taken over (deduced)"));
    insta::assert_snapshot!("close_asks_wide_80x24", shown);
    // Ten reasons that nothing is asked about.
    let told = |at: usize| Note {
        name: format!("worker-{at}"),
        why: "uncommitted changes".to_owned(),
        ..Note::default()
    };
    app.act.mode = mode(Plan {
        mission: "checkout".to_owned(),
        kept: (0..30).map(told).collect(),
        ..Plan::default()
    });
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("more lines"), "{shown}");
    assert!(shown.contains("Sell more than one thing"), "{shown}");
    insta::assert_snapshot!("close_plan_too_long_80x24", shown);
}
