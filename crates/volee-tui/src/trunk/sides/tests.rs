//! Real files, and the two screens that read them.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use volee_proto::ui::{MissionCard, Place, Snapshot, UiAgent};

use super::*;
use crate::fixture::{NOW, big, four_missions};

const SIZE: (u16, u16) = (190, 50);

/// A volee that starts, and the first answer of its daemon.
fn starts(view: &Path, machine: Snapshot) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.aviary.terminal = crate::aviary::Terminal {
        colors: true,
        octants: true,
    };
    app.aviary.begin(crate::aviary::shape(view));
    begin(&mut app, view);
    app.take(machine);
    draws(&mut app, SIZE);
    keep(&mut app, view, false);
    app
}

fn draws(app: &mut App, (width, height): (u16, u16)) {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    crate::draw::draw(app, &mut buffer);
}

/// Where the cards are: the side and the order there, from the top.
fn cards(app: &App) -> Vec<(String, Side, i32)> {
    let (width, height) = app.room();
    let cards = app.trunk(width, height);
    let slots = cards.plan.slots.iter();
    let slots = slots.filter_map(|s| Some((s.id.to_owned(), s.side?, s.y)));
    slots.collect()
}

/// A mission of `under`, with one agent.
fn mission(machine: &mut Snapshot, name: &str, under: &str) {
    let of = |place: Place, id: String, above: &str| {
        let found = machine.agents.iter().find(|a| a.place == place);
        UiAgent {
            name: Some(id.clone()),
            session_id: id,
            parent: Some(above.to_owned()),
            mission: Some(name.to_owned()),
            ..found.unwrap().clone()
        }
    };
    let chief = format!("chief-{name}");
    let new = [
        of(Place::Mission, chief.clone(), under),
        of(Place::Worker, format!("hand-{name}"), &chief),
    ];
    machine.agents.extend(new);
}

fn leaves(machine: &mut Snapshot, name: &str) {
    machine
        .agents
        .retain(|a| a.mission.as_deref() != Some(name));
}

fn lead(machine: &Snapshot) -> String {
    let lead = machine.agents.iter().find(|a| a.place == Place::Lead);
    lead.unwrap().session_id.clone()
}

/// A machine with six missions that came one after the other, in an order no rule
/// would give again.
fn one_by_one(view: &Path) -> (App, Snapshot) {
    let mut machine = four_missions();
    let lead = lead(&machine);
    let mut app = starts(view, machine.clone());
    for name in ["zebra", "apple", "mango"] {
        mission(&mut machine, name, &lead);
        app.take(machine.clone());
        draws(&mut app, SIZE);
        keep(&mut app, view, false);
    }
    (app, machine)
}

fn view(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("state").join("view.json")
}

#[test]
fn volee_starts_again_with_the_same_tree() {
    let dir = tempfile::tempdir().unwrap();
    let (before, machine) = one_by_one(&view(&dir));
    let again = starts(&view(&dir), machine.clone());
    assert_eq!(again.zoom.sides, before.zoom.sides);
    assert_eq!(cards(&again), cards(&before));
    // Without the file, that order is lost: this is what the test proves.
    let new = tempfile::tempdir().unwrap();
    let other = starts(&view(&new), machine);
    assert_ne!(cards(&other), cards(&before));
}

#[test]
fn a_mission_with_another_name_keeps_its_place() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, mut machine) = one_by_one(&view(&dir));
    let before = cards(&app);
    machine.missions.push(MissionCard {
        name: "zebra".to_owned(),
        shown: Some("a-first-name".to_owned()),
        ..MissionCard::default()
    });
    app.take(machine.clone());
    draws(&mut app, SIZE);
    assert_eq!(app.mission_called("zebra"), "a-first-name");
    assert_eq!(cards(&app), before);
    let again = starts(&view(&dir), machine);
    assert_eq!(cards(&again), before);
}

#[test]
fn a_mission_that_is_closed_then_gone_moves_nobody_nor_does_the_next_one() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, mut machine) = one_by_one(&view(&dir));
    let who = |app: &App| -> Vec<(String, Side)> {
        let cards = cards(app).into_iter();
        cards.map(|(id, side, _)| (id, side)).collect()
    };
    let but = |all: Vec<(String, Side)>, gone: &str| -> Vec<(String, Side)> {
        all.into_iter()
            .filter(|(id, _)| !id.contains(gone))
            .collect()
    };
    let before = who(&app);
    let lead = lead(&machine);
    // Closed: its agents are there no more, and its card says so. Then nothing does.
    leaves(&mut machine, "zebra");
    machine.missions.push(MissionCard {
        name: "zebra".to_owned(),
        closed_on: Some("2026-12-28".to_owned()),
        ..MissionCard::default()
    });
    for closed in [true, false] {
        machine.missions.retain(|m| closed || m.name != "zebra");
        app.take(machine.clone());
        draws(&mut app, SIZE);
        keep(&mut app, &view(&dir), false);
        assert_eq!(who(&app), but(before.clone(), "zebra"), "{closed}");
    }
    let mut again = starts(&view(&dir), machine.clone());
    mission(&mut machine, "newest", &lead);
    for app in [&mut app, &mut again] {
        app.take(machine.clone());
        draws(app, SIZE);
        assert_eq!(but(who(app), "newest"), but(before.clone(), "zebra"));
        // Under those of its side.
        let side = app.zoom.sides.side_of("newest").unwrap();
        let keys = [&app.zoom.sides.left, &app.zoom.sides.right];
        let keys = keys[usize::from(side == Side::Right)];
        assert_eq!(keys.last().unwrap(), "newest");
    }
}

/// What volee 0.29 left: the tree of the birds, and no `sides.json`.
#[test]
fn a_file_that_is_missing_or_damaged_starts_from_the_tree_of_the_birds() {
    let dir = tempfile::tempdir().unwrap();
    let view = view(&dir);
    let mut old = starts(&view, big());
    // Sides the rule would not give: all is turned round.
    let sides = &mut old.zoom.sides;
    std::mem::swap(&mut sides.left, &mut sides.right);
    sides.alone = sides.alone.map(Side::other);
    old.key(ratatui::crossterm::event::KeyCode::Char('b').into());
    draws(&mut old, SIZE);
    crate::aviary::keep_tree(&mut old, &view, true);
    let turned = old.zoom.sides.clone();
    let tree = std::fs::read(view.with_file_name("tree")).unwrap();
    let file = view.with_file_name(FILE);
    let sorted = |sides: &Kept| {
        let mut sides = sides.clone();
        // The lead's own agents have no branch in that tree.
        for keys in [&mut sides.left, &mut sides.right] {
            keys.retain(|key| !key.starts_with("lead"));
            keys.sort();
        }
        sides
    };
    for damaged in [
        None,
        Some(""),
        Some("{ \"left\": [\"a\""),
        Some("[3]"),
        Some("{}"),
    ] {
        match damaged {
            Some(text) => std::fs::write(&file, text).unwrap(),
            None => std::fs::remove_file(&file).unwrap(),
        }
        let app = starts(&view, big());
        assert_eq!(sorted(&app.zoom.sides), sorted(&turned), "{damaged:?}");
        assert_eq!(app.note, None, "{damaged:?}");
        // The file is whole again, and what 0.29 reads is as it left it.
        assert_eq!(read(&view).as_ref(), Some(&app.zoom.sides));
        assert_eq!(std::fs::read(view.with_file_name("tree")).unwrap(), tree);
    }
    // Neither can be read: volee opens, and chooses.
    std::fs::write(&file, "{").unwrap();
    std::fs::write(view.with_file_name("tree"), "oak-0").unwrap();
    let app = starts(&view, big());
    assert_ne!(sorted(&app.zoom.sides), sorted(&turned));
    assert_eq!(app.note, None);
}

#[test]
fn two_windows_do_not_lose_what_the_other_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let view = view(&dir);
    std::fs::create_dir_all(view.parent().unwrap()).unwrap();
    // Eight windows at once, each with missions of its own and one they all have.
    std::thread::scope(|all| {
        for window in 0..8 {
            let view = &view;
            all.spawn(move || {
                let mut app = App::new("volee");
                begin(&mut app, view);
                for n in 0..20 {
                    let sides = &mut app.zoom.sides;
                    let keys = if window % 2 == 0 {
                        &mut sides.left
                    } else {
                        &mut sides.right
                    };
                    if n == 0 && !keys.iter().any(|key| key == "all") {
                        keys.push("all".to_owned());
                    }
                    keys.push(format!("{window}-{n}"));
                    while app.zoom.sides != app.zoom.written {
                        keep(&mut app, view, true);
                    }
                }
            });
        }
    });
    let kept = read(&view).unwrap();
    let mut keys: Vec<&String> = kept.left.iter().chain(&kept.right).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 8 * 20 + 1);
    assert_eq!(kept.left.len() + kept.right.len(), keys.len());
    // What each window wrote is in the order it wrote it.
    for window in 0..8 {
        let side = [&kept.left, &kept.right][window % 2];
        let of = format!("{window}-");
        let mine: Vec<&String> = side.iter().filter(|key| key.starts_with(&of)).collect();
        let all: Vec<String> = (0..20).map(|n| format!("{of}{n}")).collect();
        assert_eq!(mine, all.iter().collect::<Vec<_>>());
    }
}

#[test]
fn a_window_waits_for_its_turn_without_stopping_and_takes_the_side_already_given() {
    let dir = tempfile::tempdir().unwrap();
    let view = view(&dir);
    let mut app = starts(&view, four_missions());
    let written = read(&view).unwrap();
    let Ok(Some(turn)) = hold(&view, false) else {
        panic!("nobody writes")
    };
    // Another window gives a side to a new mission, and this one the other side.
    app.zoom.sides.left.push("new".to_owned());
    keep(&mut app, &view, false);
    assert_eq!(read(&view).unwrap(), written, "it was not its turn");
    let mut more = written.clone();
    more.right.push("new".to_owned());
    write(&view, &more).unwrap();
    drop(turn);
    keep(&mut app, &view, false);
    assert_eq!(read(&view).unwrap(), more);
    assert_eq!(app.zoom.sides, more);
}

#[test]
fn a_great_oak_without_room_moves_a_mission_for_itself_alone() {
    let dir = tempfile::tempdir().unwrap();
    let view = view(&dir);
    let machine = four_missions();
    let mut app = starts(&view, machine.clone());
    std::fs::remove_file(view.with_file_name(FILE)).unwrap();
    // Everybody on one side: the least window has no room for that.
    let sides = &mut app.zoom.sides;
    let right = std::mem::take(&mut sides.right);
    sides.left.extend(right);
    sides.alone = sides.alone.map(|_| Side::Left);
    draws(&mut app, SIZE);
    keep(&mut app, &view, true);
    let (sides, before) = (app.zoom.sides.clone(), cards(&app));
    app.key(ratatui::crossterm::event::KeyCode::Char('b').into());
    draws(&mut app, (80, 24));
    crate::aviary::keep_tree(&mut app, &view, true);
    let tree = of_the_birds(&view);
    assert!(!tree.right.is_empty(), "{tree:?}");
    keep(&mut app, &view, true);
    assert_eq!(app.zoom.sides, sides);
    assert_eq!(read(&view).unwrap(), sides);
    app.key(ratatui::crossterm::event::KeyCode::Esc.into());
    draws(&mut app, SIZE);
    assert_eq!(cards(&app), before);
    // The next volee reads that tree too, and believes the file.
    let mut again = starts(&view, machine);
    assert_eq!(missions(&again), missions(&app));
    assert_eq!(cards(&again), before);
    // With room again, the oak has them where the cards do.
    let oak = oak(&mut again, SIZE);
    assert_eq!(astray(&oak, &sides), Vec::<String>::new());
}

/// The missions of each side, from the top. Of the sessions on their own, the cards of this
/// machine have none and the oak has a branch.
fn missions(app: &App) -> [Vec<String>; 2] {
    let sides = &app.zoom.sides;
    [sides.left.clone(), sides.right.clone()]
}

/// The great oak of `app` in a window of this size, as it would be kept.
fn oak(app: &mut App, size: (u16, u16)) -> String {
    if !app.aviary.on {
        app.key(ratatui::crossterm::event::KeyCode::Char('b').into());
    }
    draws(app, size);
    app.aviary.oak().unwrap()
}

/// The missions that are not on that oak where `sides` says.
fn astray(oak: &str, sides: &Kept) -> Vec<String> {
    let there = crate::birds::sides(oak).into_iter();
    let there = there.filter(|(_, key)| !key.starts_with(OWN));
    let astray = there.filter(|(side, key)| sides.side_of(key).map(Side::sign) != Some(*side));
    astray.map(|(_, key)| key).collect()
}

/// The tree volee 0.29 leaves once it showed these machines one after the other: nobody
/// tells its oak a side, so all that places them is what 0.29 does.
fn left_by_0_29(machines: &[Snapshot], (cols, rows): (u16, u16), before: Option<&str>) -> String {
    let mut slots = crate::aviary::Slots::default();
    let mut oak: Option<crate::birds::Scene> = None;
    for machine in machines {
        let mut app = App::new("volee");
        app.now = NOW;
        app.take(machine.clone());
        let flock = crate::aviary::flock_of(&app, &mut slots);
        assert!(flock.missions.iter().all(|m| m.side.is_none()));
        if let Some(oak) = &mut oak {
            oak.update(flock);
            oak.finish();
        } else {
            oak = crate::birds::Scene::planted(cols, rows, flock, before);
        }
    }
    oak.unwrap().shape()
}

/// The window an oak was drawn for, from its first line.
fn window_of(oak: &str) -> (u16, u16) {
    let mut words = oak.split_whitespace().skip(1);
    let mut next = || words.next().unwrap().parse::<u16>().unwrap();
    let (cols, steps) = (next(), next());
    (cols, steps / 2 + 1)
}

/// The first start after 0.29: the same oak to the last leaf, in every window, and the
/// cards take its sides.
#[test]
fn the_oak_of_0_29_is_drawn_again_as_it_was() {
    let lead = lead(&four_missions());
    let mut machine = four_missions();
    let mut story = vec![machine.clone()];
    for name in ["zebra", "apple", "mango"] {
        mission(&mut machine, name, &lead);
        story.push(machine.clone());
    }
    let nowhere = tempfile::tempdir().unwrap();
    let mut other = starts(&view(&nowhere), machine.clone());
    let size = window_of(&oak(&mut other, SIZE));
    // Then all those of the left are closed.
    for (side, key) in crate::birds::sides(&left_by_0_29(&story, size, None)) {
        if side < 0 {
            leaves(&mut machine, &key);
        }
    }
    let before = std::mem::replace(&mut machine, story[story.len() - 1].clone());
    story.push(before);
    // Written by the program of 0.29.0 itself, which was shown the same story.
    assert_eq!(
        left_by_0_29(&story, size, None),
        include_str!("tree-0.29.0")
    );
    // Decided for 0.31, and no longer what this test asks of the tree above: all its missions are
    // on one side, so it is set aside (see `an_older_tree_with_an_empty_half_is_set_aside_once`).
    // "Nobody moves" holds for every other tree: the same story, before those of the left are closed.
    story.pop();
    let tree = left_by_0_29(&story, size, None);

    for window in [SIZE, (280, 84), (120, 40), (80, 24)] {
        let dir = tempfile::tempdir().unwrap();
        let view = view(&dir);
        std::fs::create_dir_all(view.parent().unwrap()).unwrap();
        std::fs::write(view.with_file_name("tree"), &tree).unwrap();
        let mut app = starts(&view, machine.clone());
        assert_eq!(astray(&tree, &app.zoom.sides), Vec::<String>::new());
        assert_eq!(astray(&tree, &read(&view).unwrap()), Vec::<String>::new());
        let shown = oak(&mut app, window);
        let there = left_by_0_29(
            std::slice::from_ref(&machine),
            window_of(&shown),
            Some(&tree),
        );
        assert_eq!(shown, there, "{window:?}");
    }
}

#[test]
fn a_mission_with_another_name_keeps_its_side_on_both_screens() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, mut machine) = one_by_one(&view(&dir));
    let (sides, before) = (missions(&app), cards(&app));
    let tree = crate::birds::sides(&oak(&mut app, SIZE));
    assert!(tree.iter().any(|(_, key)| key == "zebra"), "{tree:?}");
    machine.missions.push(MissionCard {
        name: "zebra".to_owned(),
        shown: Some("a-first-name".to_owned()),
        ..MissionCard::default()
    });
    app.take(machine.clone());
    assert_eq!(crate::birds::sides(&oak(&mut app, SIZE)), tree);
    crate::aviary::keep_tree(&mut app, &view(&dir), true);
    keep(&mut app, &view(&dir), true);
    let mut again = starts(&view(&dir), machine);
    assert_eq!(cards(&again), before);
    assert_eq!(crate::birds::sides(&oak(&mut again, SIZE)), tree);
    assert_eq!(missions(&again), sides);
}

/// The birds had it before the tree did: they do not move it when the tree has it.
#[test]
fn a_mission_the_oak_had_first_stays_on_its_side() {
    let dir = tempfile::tempdir().unwrap();
    let mut machine = four_missions();
    let mut app = starts(&view(&dir), machine.clone());
    let lead = lead(&machine);
    mission(&mut machine, "newest", &lead);
    // What the rule says, then an oak that has it on the other side.
    let nowhere = tempfile::tempdir().unwrap();
    let mut other = starts(&view(&nowhere), four_missions());
    other.take(machine.clone());
    draws(&mut other, SIZE);
    let rule = other.zoom.sides.side_of("newest").unwrap();
    let Kept { left, right, .. } = &mut other.zoom.sides;
    for keys in [&mut *left, &mut *right] {
        keys.retain(|key| key != "newest");
    }
    match rule {
        Side::Left => right.push("newest".to_owned()),
        Side::Right => left.push("newest".to_owned()),
    }
    let tree = oak(&mut other, SIZE);
    assert_eq!(astray(&tree, &other.zoom.sides), Vec::<String>::new());

    app.aviary.begin(Some(tree));
    app.take(machine);
    draws(&mut app, SIZE);
    assert_eq!(app.zoom.sides.side_of("newest"), Some(rule.other()));
}

#[test]
fn the_filter_and_the_selection_do_not_choose_the_side_of_a_new_mission() {
    let dir = tempfile::tempdir().unwrap();
    let (mut free, mut machine) = one_by_one(&view(&dir));
    let (mut sifted, _) = one_by_one(&view(&dir));
    let lead = lead(&machine);
    mission(&mut machine, "newest", &lead);
    free.take(machine.clone());
    draws(&mut free, SIZE);
    sifted.filter = crate::sift::Filter::Word("mango".to_owned());
    sifted.take(machine);
    draws(&mut sifted, SIZE);
    let word = std::mem::take(&mut sifted.filter);
    draws(&mut sifted, SIZE);
    assert_eq!(sifted.zoom.sides, free.zoom.sides);
    assert_eq!(word, crate::sift::Filter::Word("mango".to_owned()));
}

#[test]
fn the_oldest_missions_that_are_gone_are_forgotten_once_a_side_has_many() {
    let mut kept = Kept {
        left: (0..=ABSENT).map(|n| format!("gone-{n}")).collect(),
        right: vec!["gone".to_owned()],
        alone: None,
    };
    kept.left.insert(0, "here".to_owned());
    kept.prune(|key| key == "here");
    assert_eq!(kept.left.len(), ABSENT + 1);
    assert_eq!(kept.left[..2], ["here", "gone-1"]);
    assert_eq!(kept.right, ["gone"]);
}

#[test]
fn a_session_that_goes_on_keeps_the_place_of_the_one_before() {
    let mut kept = Kept {
        left: vec!["a".to_owned(), "was".to_owned(), "b".to_owned()],
        ..Kept::default()
    };
    kept.follow("was", "now");
    assert_eq!(kept.left, ["a", "now", "b"]);
    kept.follow("a", "b");
    assert_eq!(kept.left, ["a", "now", "b"], "it has its own");
}

/// The tree is built a second time only for a mission that has no side.
#[test]
fn nobody_is_looked_for_again_once_everybody_has_a_side() {
    let dir = tempfile::tempdir().unwrap();
    for machine in [four_missions(), big(), crate::fixture::team(3, false)] {
        let mut app = starts(&view(&dir), machine.clone());
        let new = |app: &App| {
            let (width, height) = app.room();
            app.trunk(width, height).new
        };
        assert_eq!(new(&app), Vec::<String>::new());
        let mut more = machine;
        let lead = lead(&more);
        mission(&mut more, "newest", &lead);
        app.take(more);
        assert_eq!(new(&app), ["newest"]);
        draws(&mut app, SIZE);
        assert_eq!(new(&app), Vec::<String>::new());
        // The birds find everybody on a side, or know that the tree has not them.
        app.key(ratatui::crossterm::event::KeyCode::Char('b').into());
        draws(&mut app, SIZE);
        let sides = app.zoom.sides.clone();
        let mut slots = crate::aviary::Slots::default();
        let flock = crate::aviary::flock_of(&app, &mut slots);
        let keys = flock.missions.iter().map(|m| m.id.as_str());
        assert_eq!(app.without_a_side(keys), Vec::<String>::new());
        assert_eq!(app.zoom.sides, sides);
    }
}

/// Written by the program of 0.30.0 itself: twelve sessions on their own, three of them
/// that became coordinators one by one, three more that joined the last one, and six
/// that stayed. It has all the missions on the right, and three sessions on the left.
const ONE_SIDED: &str = include_str!("tree-0.30.0");

/// Who was there.
fn of_0_30() -> Snapshot {
    let mut machine = four_missions();
    let lead = lead(&machine);
    machine.missions.clear();
    for name in ["m0", "m1", "m2"] {
        mission(&mut machine, name, &lead);
    }
    let hand = |a: &UiAgent| a.session_id == "hand-m2";
    let hand = machine.agents.iter().find(|a| hand(a)).unwrap().clone();
    machine.agents.retain(|a| {
        a.session_id == lead || a.session_id.starts_with("chief-m") || a.session_id == "hand-m2"
    });
    for n in 0..8 {
        let id = format!("one-{n}");
        let own = n > 1;
        machine.agents.push(UiAgent {
            name: Some(id.clone()),
            session_id: id,
            place: if own { Place::Own } else { Place::Worker },
            parent: hand.parent.clone().filter(|_| !own),
            mission: hand.mission.clone().filter(|_| !own),
            ..hand.clone()
        });
    }
    machine
}

fn left_there(view: &Path, name: &str, text: &str) {
    std::fs::create_dir_all(view.parent().unwrap()).unwrap();
    std::fs::write(view.with_file_name(name), text).unwrap();
}

/// How many missions are on each side.
fn halves(sides: &Kept) -> [usize; 2] {
    [sides.left.len(), sides.right.len()]
}

#[test]
fn an_older_tree_with_an_empty_half_is_set_aside_once() {
    let dir = tempfile::tempdir().unwrap();
    let view = view(&dir);
    left_there(&view, "tree", ONE_SIDED);
    assert_eq!(halves(&of_the_birds(&view)), [0, 3]);
    let mut first = starts(&view, of_0_30());
    let sides = first.zoom.sides.clone();
    assert_eq!(halves(&sides), [2, 1], "{sides:?}");
    assert_eq!(read(&view).unwrap(), sides);
    // The next one moves nobody, whether the birds were shown or not, and they have
    // the same sides.
    for birds in [false, true] {
        let mut next = starts(&view, of_0_30());
        assert_eq!(next.zoom.sides, sides, "birds: {birds}");
        assert_eq!(cards(&next), cards(&first), "birds: {birds}");
        assert_eq!(read(&view).unwrap(), sides);
        assert_eq!(astray(&oak(&mut next, SIZE), &sides), Vec::<String>::new());
        if !birds {
            crate::aviary::keep_tree(&mut next, &view, true);
            assert_eq!(halves(&of_the_birds(&view)), [2, 1]);
        }
    }
    draws(&mut first, SIZE);
    assert_eq!(first.zoom.sides, sides);
}

#[test]
fn an_empty_half_that_was_kept_since_stays_and_so_does_one_mission_alone() {
    let dir = tempfile::tempdir().unwrap();
    let view = view(&dir);
    left_there(&view, "tree", ONE_SIDED);
    // `sides.json` is there: whatever it says, nobody moves.
    let kept = Kept {
        right: ["m0", "m1", "m2"].map(str::to_owned).to_vec(),
        alone: Some(Side::Right),
        ..Kept::default()
    };
    write(&view, &kept).unwrap();
    let app = starts(&view, of_0_30());
    assert_eq!(app.zoom.sides, kept);
    assert_eq!(read(&view).unwrap(), kept);
    // Damaged, the tree of the birds says it, as it did.
    left_there(&view, FILE, "{ \"left\": [\"a\"");
    assert_eq!(halves(&starts(&view, of_0_30()).zoom.sides), [0, 3]);
    // One mission leaves the other half empty: it does not move for that.
    let one = Kept {
        right: vec!["m0".to_owned()],
        ..Kept::default()
    };
    assert!(!one.leaves_a_half_empty());
    assert!(!Kept::default().leaves_a_half_empty());
}

/// What a mission that comes costs, once, with forty agents there.
/// `cargo test --release -p volee-tui --lib sides::tests::cost -- --ignored --nocapture`
#[test]
#[ignore = "measures, in release"]
fn cost() {
    let mut machine = four_missions();
    let lead = lead(&machine);
    for n in 0.. {
        if machine.agents.len() >= 40 {
            break;
        }
        mission(&mut machine, &format!("more-{n}"), &lead);
    }
    for birds in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut app = starts(&view(&dir), machine.clone());
        if birds {
            oak(&mut app, SIZE);
        }
        let sides = app.zoom.sides.clone();
        let time = |what: &str, app: &mut App, f: &dyn Fn(&mut App)| {
            let mut ms: Vec<f64> = (0..200)
                .map(|_| {
                    app.zoom.sides.clone_from(&sides);
                    let start = std::time::Instant::now();
                    f(app);
                    start.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            ms.sort_by(f64::total_cmp);
            println!(
                "{} agents, birds {birds}, {what}: {:.3} ms, at worst {:.3} ms",
                app.snapshot.agents.len(),
                ms[ms.len() / 2],
                ms[ms.len() - 1]
            );
        };
        time("one mission comes", &mut app, &|app| {
            app.zoom.sides.right.pop();
            app.settle_sides(vec!["more-0".to_owned()]);
        });
        time("every mission", &mut app, &|app| {
            app.zoom.sides = Kept::default();
            app.settle_sides(vec!["more-0".to_owned()]);
        });
        time("a whole screen", &mut app, &|app| draws(app, SIZE));
    }
}

/// A first day, as the journey of the birds lives it: two sessions on their own, then the
/// first mission, which the person launched.
fn first_day() -> (Snapshot, Snapshot) {
    let mut machine = four_missions();
    let hand = machine.agents.iter().find(|a| a.place == Place::Worker);
    let hand = hand.unwrap().clone();
    let one = |id: &str, place: Place, above: Option<&str>, mission: Option<&str>| UiAgent {
        name: Some(id.to_owned()),
        session_id: id.to_owned(),
        place,
        parent: above.map(str::to_owned),
        mission: mission.map(str::to_owned),
        ..hand.clone()
    };
    machine.missions.clear();
    machine.agents = vec![
        one("one", Place::Own, None, None),
        one("two", Place::Own, None, None),
    ];
    let alone = machine.clone();
    machine.agents.extend([
        one("chief-first", Place::Mission, None, Some("first")),
        one(
            "hand-first",
            Place::Worker,
            Some("chief-first"),
            Some("first"),
        ),
    ]);
    (alone, machine)
}

/// The cuts of an oak that was kept: their side and whose they are.
fn cuts(oak: &str) -> Vec<(i32, String)> {
    let cuts = oak.lines().filter(|line| line.starts_with("cut "));
    let cut = |line: &str| {
        let mut words = line.split(' ');
        let side = words.nth(1).unwrap().parse().unwrap();
        (side, words.nth(2).unwrap().trim_matches('"').to_owned())
    };
    cuts.map(cut).collect()
}

/// Seen in the journey of the birds: the first mission of somebody who has sessions on
/// their own went on their side, under them. A half of both screens stayed empty, the
/// great oak was drawn smaller to hold them, and the cut of that mission, once closed,
/// was sometimes lost. It takes the free half, as in 0.30.0.
#[test]
fn the_first_mission_beside_sessions_on_their_own_takes_the_free_half() {
    const WINDOW: (u16, u16) = (150, 44);
    for slowly in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let view = view(&dir);
        let (alone, with) = first_day();
        let mut app = starts(&view, alone.clone());
        // Nobody but them: the oak chooses their side.
        let before = oak(&mut app, WINDOW);
        let was = crate::birds::sides(&before);
        app.take(with.clone());
        let there = oak(&mut app, WINDOW);
        keep(&mut app, &view, false);
        let own = app.zoom.sides.alone.expect("they have a side");
        assert_eq!(was, [(own.sign(), ALONE.to_owned())], "they did not move");
        let side = app.zoom.sides.side_of("first").expect("it has a side");
        assert_eq!(side, own.other(), "the half they are not on");
        // The oak has them where the cards do.
        assert_eq!(astray(&there, &app.zoom.sides), [""; 0], "{there}");
        let boughs = crate::birds::sides(&there);
        let of = |key: &str| boughs.iter().find(|(_, k)| k == key).map(|(side, _)| *side);
        assert_eq!(of("first"), Some(side.sign()), "{there}");
        assert_eq!(of(ALONE), Some(own.sign()), "{there}");
        // The person closes it while the birds are open. `slowly`: its agents are still
        // listed for a moment.
        let mut closed = alone.clone();
        closed.missions.push(MissionCard {
            name: "first".to_owned(),
            closed_on: Some("2026-12-29".to_owned()),
            closed_at: Some(NOW),
            ..MissionCard::default()
        });
        if slowly {
            let mut still = with.clone();
            still.missions.clone_from(&closed.missions);
            app.take(still);
            app.now += 500;
            oak(&mut app, WINDOW);
        }
        app.take(closed);
        let mut left = String::new();
        for _ in 0..60 {
            app.now += 500;
            left = oak(&mut app, WINDOW);
        }
        assert_eq!(
            cuts(&left),
            [(side.sign(), "first".to_owned())],
            "{slowly}\n{left}"
        );
        assert_eq!(app.zoom.sides.alone, Some(own));
    }
}
