use volee_proto::ui::Snapshot;

use super::*;
use crate::fixture::snapshot;

fn view(phase: Phase) -> Preparation {
    Preparation {
        launch: "l1".to_owned(),
        repo: "/work/shop".into(),
        folder: "/work/shop/.claude/worktrees/fix".into(),
        phase,
        step: "bun install".to_owned(),
        since: 1_000_000,
        why: Some("exit code 1".to_owned()),
        tail: vec!["error: lockfile had changes".to_owned()],
    }
}

fn app(phase: Phase) -> App {
    let mut app = App::new("volee");
    app.now = 1_000_000;
    let mut snapshot = snapshot();
    snapshot.decisions.clear();
    snapshot.agents.push(UiAgent {
        session_id: "launch:l1".to_owned(),
        name: Some("fix".to_owned()),
        repo: Some("shop".to_owned()),
        cwd: "/work/shop".into(),
        kept: true,
        preparation: Some(view(phase)),
        ..UiAgent::default()
    });
    app.take(Snapshot {
        updated_at: Some(1),
        ..snapshot
    });
    app.selected = Some("launch:l1".to_owned());
    app.now += 12_000;
    app
}

fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn screen(app: &mut App, width: u16, height: u16) -> String {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    crate::draw::draw(app, &mut buffer);
    let line = |y| {
        (0..width)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
    };
    (0..height).map(line).collect::<Vec<_>>().join("\n")
}

fn proposal() -> Proposal {
    Proposal {
        repo: "/work/shop".into(),
        name: "shop".to_owned(),
        guessed: vec!["bun install --frozen-lockfile".to_owned()],
        commands: vec!["bun install --frozen-lockfile".to_owned()],
        scripts: vec![ScriptLine {
            file: "package.json".to_owned(),
            name: "postinstall".to_owned(),
            command: "node build.js".to_owned(),
        }],
        settings: vec![".npmrc".to_owned()],
        offered: vec![".env.local".to_owned(), ".env".to_owned()],
        token: "read".to_owned(),
        ..Proposal::default()
    }
}

fn seen(app: &mut App, proposal: Proposal) {
    app.reply(reply(Ok(Said::Seen(Box::new(proposal)))));
}

#[test]
fn the_card_says_what_runs_and_since_when() {
    let mut app = app(Phase::Running);
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("preparing 12 s"), "{shown}");
    assert!(shown.contains("bun install"), "{shown}");
    for (width, height) in [(80, 24), (100, 30)] {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("fix ━"), "{shown}");
        assert!(shown.contains("preparing 12 s"), "{shown}");
    }
}

#[test]
fn the_state_of_a_preparation_is_whole_in_a_narrow_tree() {
    for phase in [Phase::Asks, Phase::Running, Phase::Failed, Phase::Queued] {
        let mut app = app(phase);
        for (width, height) in [(60, 20), (80, 24), (100, 30)] {
            let shown = screen(&mut app, width, height);
            let row = shown.lines().find(|l| l.contains("━ fix ━")).expect(&shown);
            let agent = app.selected_agent().unwrap();
            let words = [app.preparing_short(agent), app.preparing_least(agent)];
            let whole = |words: &String| row.contains(&format!(" {words} ━"));
            // A card of 60 columns has room for the sign alone.
            let sign = width == 60 && [" ● ━", " ◉ ━", " ○ ━"].iter().any(|s| row.contains(s));
            assert!(
                sign || words.iter().flatten().any(whole),
                "{phase:?}: {row}"
            );
        }
    }
}

#[test]
fn a_failure_says_why_and_offers_what_can_be_done() {
    let mut app = app(Phase::Failed);
    assert!(app.counts().0 > 0);
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("bun install failed: exit code 1"), "{shown}");
    assert!(shown.contains("lockfile had changes"), "{shown}");
    app.now += GUARD_MS;
    let go_on = |without| {
        let launch = "l1".to_owned();
        Some(Effect::Prepare(Ask::GoOn { launch, without }))
    };
    assert_eq!(press(&mut app.clone(), KeyCode::Char('r')), go_on(false));
    assert_eq!(press(&mut app.clone(), KeyCode::Char('s')), go_on(true));
    assert_eq!(
        press(&mut app, KeyCode::Char('x')),
        Some(Effect::Prepare(Ask::GiveUp("l1".to_owned())))
    );
}

#[test]
fn what_runs_can_only_be_stopped() {
    let mut app = app(Phase::Running);
    press(&mut app, KeyCode::Enter);
    screen(&mut app, 80, 24);
    app.now += GUARD_MS;
    for key in ['r', 's', 'x', 'y'] {
        assert_eq!(press(&mut app, KeyCode::Char(key)), None);
    }
    assert_eq!(
        press(&mut app, KeyCode::Char('c')),
        Some(Effect::Prepare(Ask::Stop("l1".to_owned())))
    );
}

#[test]
fn a_change_is_read_in_the_worktree_that_waits_before_the_yes() {
    let mut app = app(Phase::Asks);
    press(&mut app, KeyCode::Enter);
    app.now += GUARD_MS;
    let look = press(&mut app, KeyCode::Enter);
    let Some(Effect::Prepare(Ask::Look(params))) = look else {
        panic!("{look:?}");
    };
    assert_eq!(params.launch.as_deref(), Some("l1"));
    // Not read yet: nothing to agree to.
    assert_eq!(press(&mut app, KeyCode::Char('y')), None);
    let changed = Choice::Changed(vec!["postinstall in package.json".to_owned()]);
    seen(
        &mut app,
        Proposal {
            choice: changed,
            ..proposal()
        },
    );
    // A `y` on its way when the text appeared agrees to nothing.
    assert_eq!(press(&mut app, KeyCode::Char('y')), None);
    app.now += GUARD_MS;
    // Nor one typed before the end was on screen.
    screen(&mut app, 80, 12);
    assert_eq!(press(&mut app, KeyCode::Char('y')), None);
    app.overlay = None;
    let shown = screen(&mut app, 80, 40);
    assert!(shown.contains("postinstall: node build.js"), "{shown}");
    press(&mut app, KeyCode::Char('1'));
    let chosen = press(&mut app, KeyCode::Char('y'));
    let Some(Effect::Prepare(Ask::Choose(params))) = chosen else {
        panic!("{chosen:?}");
    };
    assert_eq!(params.token, "read");
    assert_eq!(params.commands, ["bun install --frozen-lockfile"]);
    assert_eq!(params.copies, [".env.local"]);
    assert_eq!(params.launch.as_deref(), Some("l1"));
    assert!(!params.never);
}

#[test]
fn the_commands_can_be_written_and_the_project_left_alone() {
    let mut app = app(Phase::Running);
    app.open_project("/work/shop".into(), None);
    seen(&mut app, proposal());
    app.now += GUARD_MS;
    press(&mut app, KeyCode::Char('e'));
    app.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    app.paste("make deps");
    press(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, 100, 40);
    assert!(shown.contains("  make deps"), "{shown}");
    let mut never = app.clone();
    match press(&mut app, KeyCode::Char('y')) {
        Some(Effect::Prepare(Ask::Choose(params))) => assert_eq!(params.commands, ["make deps"]),
        other => panic!("{other:?}"),
    }
    match press(&mut never, KeyCode::Char('N')) {
        Some(Effect::Prepare(Ask::Choose(params))) => assert!(params.never),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_window_closes_when_the_agent_starts() {
    let mut app = app(Phase::Ready);
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.act.mode, Mode::Prepare(_)));
    let mut next = app.snapshot.clone();
    next.agents.pop();
    app.take(next);
    assert_eq!(app.act.mode, Mode::None);
}

/// Its worktree is there, and `r`, `s` or `x` is asked.
#[test]
fn one_that_was_stopped_or_failed_stays_in_the_views() {
    for phase in [Phase::Cancelled, Phase::Failed] {
        let mut app = app(phase);
        let mut facts = app.snapshot.clone();
        // As the daemon says it when the agent works in no worktree yet.
        facts.agents.last_mut().unwrap().kept = false;
        app.take(facts);
        let agent = app.agent("launch:l1").unwrap();
        assert!(app.listed(agent), "{phase:?}");
        assert!(app.own_status(agent).waits_for_you());
        for view in ["tree", "list"] {
            assert!(
                screen(&mut app, 190, 50).contains("fix"),
                "{phase:?} {view}"
            );
            press(&mut app, KeyCode::Char('v'));
        }
    }
}

/// Nothing of the project runs unless the person asks for it, by name.
#[test]
fn the_install_scripts_are_named_and_added_by_the_person_only() {
    let mut app = app(Phase::Running);
    let _ = app.open_project("/work/shop".into(), None);
    let full = "bun install --frozen-lockfile".to_owned();
    let quiet = format!("{full} --ignore-scripts");
    let mut read = proposal();
    read.commands = vec![quiet];
    let read_first = read.commands.clone();
    read.quiet = true;
    read.installs.clone_from(&read.scripts);
    read.full = Some(WithScripts {
        commands: vec![full.clone()],
        scripts: std::mem::take(&mut read.scripts),
        settings: vec!["build.js".to_owned()],
    });
    seen(&mut app, read);
    let commands = |app: &mut App| {
        app.now += GUARD_MS;
        let mut app = app.clone();
        press(&mut app, KeyCode::Char('G'));
        screen(&mut app, 100, 60);
        match press(&mut app, KeyCode::Char('y')) {
            Some(Effect::Prepare(Ask::Choose(params))) => params.commands,
            other => panic!("{other:?}"),
        }
    };
    let shown = screen(&mut app, 100, 60);
    assert!(shown.contains("do not run. i adds them"), "{shown}");
    assert!(shown.contains("postinstall: node build.js"), "{shown}");
    assert!(!shown.contains("THAT RUN WITH THEM"), "{shown}");
    assert!(!shown.contains("to agree is to trust"), "{shown}");
    assert_eq!(commands(&mut app), read_first);
    press(&mut app, KeyCode::Char('i'));
    let shown = screen(&mut app, 100, 60);
    assert!(shown.contains("THAT RUN WITH THEM"), "{shown}");
    assert!(shown.contains("build.js"), "{shown}");
    assert!(shown.contains("trust what agents commit"), "{shown}");
    assert_eq!(commands(&mut app), [full]);
    press(&mut app, KeyCode::Char('i'));
    assert_eq!(commands(&mut app), read_first);
    // Written by the person: the scripts are named, and `i` does not replace it.
    press(&mut app, KeyCode::Char('e'));
    for c in " --silent".chars() {
        press(&mut app, KeyCode::Char(c));
    }
    press(&mut app, KeyCode::Enter);
    let written = commands(&mut app);
    assert!(written[0].ends_with("--silent"), "{written:?}");
    let shown = screen(&mut app, 100, 60);
    assert!(shown.contains("YOUR COMMAND MAY RUN"), "{shown}");
    assert!(shown.contains("postinstall: node build.js"), "{shown}");
    assert!(!shown.contains("i with the scripts"), "{shown}");
    press(&mut app, KeyCode::Char('i'));
    assert!(screen(&mut app, 100, 60).contains("What you wrote stays"));
    assert_eq!(commands(&mut app), written);
}

/// Other commands are other commands to read: the window goes back to them.
#[test]
fn what_changed_in_the_commands_is_read_from_the_top_before_the_yes() {
    let read = Proposal {
        full: Some(WithScripts {
            commands: vec!["bun install".to_owned()],
            scripts: proposal().scripts,
            settings: Vec::new(),
        }),
        ..proposal()
    };
    for change in ["i", "e!"] {
        let mut app = app(Phase::Running);
        let _ = app.open_project("/work/shop".into(), None);
        seen(&mut app, read.clone());
        app.now += GUARD_MS;
        press(&mut app, KeyCode::Char('G'));
        screen(&mut app, 80, 24);
        for key in change.chars() {
            press(&mut app, KeyCode::Char(key));
        }
        if change != "i" {
            // Its end is in sight while it is written.
            screen(&mut app, 80, 24);
            press(&mut app, KeyCode::Enter);
        }
        let shown = screen(&mut app, 80, 24);
        assert!(shown.contains("COMMANDS"), "{change}: {shown}");
        assert_eq!(press(&mut app, KeyCode::Char('y')), None, "{change}");
        app.overlay = None;
        press(&mut app, KeyCode::Char('G'));
        screen(&mut app, 80, 24);
        let chosen = press(&mut app, KeyCode::Char('y'));
        assert!(
            matches!(chosen, Some(Effect::Prepare(Ask::Choose(_)))),
            "{change}: {chosen:?}"
        );
    }
}

/// `1` to `9` reach nine files: the cursor reaches the others.
#[test]
fn every_local_file_can_be_ticked() {
    let mut app = app(Phase::Running);
    let _ = app.open_project("/work/shop".into(), None);
    let names: Vec<String> = (1..=12).map(|n| format!(".env.part-{n}")).collect();
    seen(
        &mut app,
        Proposal {
            offered: names.clone(),
            ..proposal()
        },
    );
    app.now += GUARD_MS;
    // On no file yet, `space` ticks none.
    press(&mut app, KeyCode::Char(' '));
    for _ in 0..11 {
        press(&mut app, KeyCode::Tab);
    }
    press(&mut app, KeyCode::Char(' '));
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("▸   [x] .env.part-11"), "{shown}");
    assert!(shown.contains("⇥ next file"), "{shown}");
    // Around the end, then back.
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("▸ 1 [ ] .env.part-1"), "{shown}");
    press(&mut app, KeyCode::BackTab);
    press(&mut app, KeyCode::Char(' '));
    press(&mut app, KeyCode::Char('2'));
    screen(&mut app, 80, 24);
    press(&mut app, KeyCode::Char('G'));
    screen(&mut app, 80, 24);
    match press(&mut app, KeyCode::Char('y')) {
        Some(Effect::Prepare(Ask::Choose(params))) => assert_eq!(
            params.copies,
            [".env.part-11", ".env.part-12", ".env.part-2"]
        ),
        other => panic!("{other:?}"),
    }
}

/// Seen in the journey of a preparation, at 80x24: beside `preparing 6 s` the name of a
/// mission was cut to a few letters, and two that begin alike looked the same. The
/// shorter word says the same and leaves the name whole, as the tree of 0.30.0 did.
#[test]
fn a_name_stays_whole_beside_the_short_word_of_a_preparation() {
    use volee_proto::ui::{MissionCard, Place};
    for phase in [Phase::Asks, Phase::Running, Phase::Failed, Phase::Queued] {
        let mut app = app(phase);
        let mut snapshot = crate::missions::facts::without_nodes(&app.snapshot);
        let first = snapshot.agents.iter().position(|a| a.preparation.is_some());
        let mut first = snapshot.agents.remove(first.unwrap());
        (first.place, first.parent) = (Place::Mission, None);
        for (launch, name) in [("l1", "site-checks"), ("l2", "site-charts")] {
            let mut one = first.clone();
            one.session_id = format!("launch:{launch}");
            one.name = Some(name.to_owned());
            one.mission = Some(name.to_owned());
            if let Some(view) = &mut one.preparation {
                launch.clone_into(&mut view.launch);
            }
            snapshot.agents.push(one);
            snapshot.missions.push(MissionCard {
                name: name.to_owned(),
                ..MissionCard::default()
            });
        }
        app.take(snapshot);
        let shown = screen(&mut app, 80, 24);
        let agent = app.agent("launch:l2").unwrap();
        let least = app.preparing_least(agent).unwrap();
        for name in ["site-checks", "site-charts"] {
            let framed = |l: &&str| l.contains(name) && (l.contains('─') || l.contains('━'));
            let frame = shown.lines().find(framed);
            let frame = frame.unwrap_or_else(|| panic!("{phase:?}: {name} is cut\n{shown}"));
            assert!(frame.contains(&least), "{phase:?}: {frame}");
        }
    }
}
