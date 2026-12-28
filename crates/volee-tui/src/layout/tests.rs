use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use volee_proto::ui::Snapshot;

use super::*;
use crate::fixture::{NOW, big, four_missions, snapshot};

const SIZES: [(u16, u16); 4] = [(190, 50), (100, 30), (80, 24), (60, 20)];

fn on(selected: &str, machine: Snapshot) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.take(machine);
    app.selected = Some(selected.to_owned());
    app
}

fn screen(app: &mut App, (width, height): (u16, u16)) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    crate::draw::draw(app, &mut buffer);
    (0..height)
        .map(|y| {
            let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
}

fn arrow(app: &mut App, key: KeyCode) {
    app.key(KeyEvent::new(key, KeyModifiers::NONE));
}

/// How many agents have a line of their own.
fn everybody(app: &App) -> usize {
    app.snapshot.agents.iter().filter(|a| app.stands(a)).count()
}

/// `count` workers under the mission `search`, on top of what is there.
fn crowd(mut machine: Snapshot, count: usize) -> Snapshot {
    let worker = machine
        .agents
        .iter()
        .find(|a| a.session_id == "index")
        .unwrap()
        .clone();
    for n in 0..count {
        let mut more = worker.clone();
        more.session_id = format!("more-{n:02}");
        more.name = Some(more.session_id.clone());
        machine.agents.push(more);
    }
    machine
}

/// Everybody is there once, inside the width, over nobody, and every link
/// ends beside the two it joins.
fn sound(plan: &Plan, width: i32, agents: usize) {
    assert_eq!(plan.nodes.len(), agents);
    for (at, node) in plan.nodes.iter().enumerate() {
        let name = &node.agent.session_id;
        assert!(node.x >= 0 && node.x + node.width <= width, "{name}");
        for other in &plan.nodes[at + 1..] {
            let apart = node.x + node.width <= other.x
                || other.x + other.width <= node.x
                || node.end() <= other.y
                || other.end() <= node.y;
            assert!(apart, "{name} over {}", other.agent.session_id);
        }
        for (x, y) in node.path() {
            assert!((0..width).contains(&x), "{name}");
            for other in &plan.nodes {
                let on = (other.x..other.x + other.width).contains(&x)
                    && (other.y..other.end()).contains(&y);
                assert!(!on, "the link of {name} crosses {}", other.agent.session_id);
            }
        }
    }
}

#[test]
fn the_whole_tree_fits_any_width_and_nothing_covers_anything() {
    for machine in [big(), four_missions(), crowd(big(), 40), snapshot()] {
        let app = on("lead-shop", machine);
        for width in [36, 56, 70, 114, 250] {
            sound(&lines(&app, width), width, everybody(&app));
        }
    }
}

#[test]
fn a_zoomed_mission_keeps_its_workers_linked_at_any_width() {
    for (extra, under) in [(0, 4), (1, 5), (12, 16), (40, 44)] {
        let mut app = on("mission-search", crowd(big(), extra));
        app.zoom.on = vec!["mission-search".to_owned()];
        for width in [36, 56, 70, 114, 250] {
            let plan = zoomed(&app, width);
            sound(&plan, width, under);
            assert!(plan.nodes[1..].iter().all(|n| !n.path().is_empty()));
        }
    }
}

#[test]
fn a_zoomed_worker_stays_linked_to_its_mission() {
    let mut app = on("index", big());
    app.zoom.on = vec!["index".to_owned()];
    let plan = zoomed(&app, 70);
    sound(&plan, 70, 2);
    assert_eq!(plan.nodes[0].agent.session_id, "mission-search");
    assert_eq!(plan.nodes[1].look, Look::Whole);
    assert_eq!(plan.nodes[1].path().len(), 1);
}

#[test]
fn a_mission_without_a_lead_and_one_without_a_worker() {
    let mut machine = big();
    machine.agents.retain(|a| a.place != Place::Lead);
    let app = on("mission-search", machine);
    sound(&lines(&app, 70), 70, everybody(&app));

    let mut app = on("mission-docs", four_missions());
    app.zoom.on = vec!["mission-docs".to_owned()];
    sound(&zoomed(&app, 70), 70, 1);
}

#[test]
fn sessions_on_their_own_are_side_by_side() {
    let mut machine = snapshot();
    machine.agents.retain(|a| a.place == Place::Own);
    let first = machine.agents[0].session_id.clone();
    let app = on(&first, machine);
    let plan = lines(&app, 70);
    sound(&plan, 70, everybody(&app));
    assert!(plan.nodes.iter().all(|n| n.via.is_empty()));
}

#[test]
fn every_lead_is_there_with_its_missions_one_under_the_other() {
    let mut machine = big();
    let mut others = big().agents;
    for agent in &mut others {
        let renamed = |id: &str| format!("blog-{id}");
        agent.session_id = renamed(&agent.session_id);
        agent.name = Some(agent.session_id.clone());
        agent.parent = agent.parent.as_deref().map(renamed);
    }
    machine.agents.extend(others);
    for selected in ["lead-shop", "blog-lead-shop", "index"] {
        let app = on(selected, machine.clone());
        for width in [36, 70, 250] {
            let plan = lines(&app, width);
            sound(&plan, width, everybody(&app));
            let rows = |lead: &str| {
                let lead = app.agent(lead).unwrap();
                let team = tree::subtree(&app, lead).into_iter();
                let rows = team.map(|a| plan.find(&a.session_id).unwrap().y);
                rows.collect::<Vec<_>>()
            };
            let (first, second) = (rows("blog-lead-shop"), rows("lead-shop"));
            // A blank line between the two, and nobody of the one in the other.
            assert_eq!(first.iter().max().unwrap() + 2, second[0], "{width}");
            assert!(second.iter().all(|y| *y >= second[0]));
        }
    }
}

#[test]
fn long_and_wide_names_are_cut_and_the_state_stays() {
    let mut machine = big();
    for agent in &mut machine.agents {
        agent.name = Some(format!(
            "{} 日本語の長い名前 and then some more of it",
            agent.session_id
        ));
    }
    for size in SIZES {
        let mut app = on("index", machine.clone());
        press(&mut app, "-");
        let shown = screen(&mut app, size);
        assert!(shown.contains('…') && shown.contains("▷1"), "{shown}");
        let width = i32::from(app.zoom.area.width) - 4;
        sound(&lines(&app, width), width, everybody(&app));
    }
}

#[test]
fn the_selected_agent_is_on_screen_at_every_size_and_what_is_not_is_counted() {
    for keys in ["-", "-+", "-++"] {
        let mut app = on("mission-search", crowd(big(), 40));
        for size in SIZES.into_iter().chain(SIZES.into_iter().rev()) {
            screen(&mut app, size);
            if app.zoom.on.is_empty() && app.kept.detail.is_none() {
                press(&mut app, keys);
            }
            for id in ["mission-search", "more-39", "index", "more-20"] {
                app.selected = Some(id.to_owned());
                let shown = screen(&mut app, size);
                let hits = app.hits.iter();
                let tree = app.zoom.area;
                let seen = hits
                    .filter(|(at, _)| tree.intersection(*at) == *at)
                    .any(|(_, at)| at == id);
                assert!(seen, "{size:?} {id}\n{shown}");
                assert!(shown.contains(" more "), "{size:?} {id}\n{shown}");
                assert!(!shown.contains('◂'));
            }
        }
    }
}

#[test]
fn the_arrows_go_where_the_eye_does() {
    let mut app = on("lead-shop", big());
    press(&mut app, "-");
    screen(&mut app, (190, 50));
    let mut go = |key, to: &str| {
        arrow(&mut app, key);
        assert_eq!(app.selected.as_deref(), Some(to), "{key:?}");
    };
    go(KeyCode::Down, "mission-billing");
    go(KeyCode::Right, "mission-mobile");
    go(KeyCode::Down, "offline-cart");
    go(KeyCode::Down, "onboarding");
    go(KeyCode::Left, "receipts");
    go(KeyCode::Up, "invoices");
    go(KeyCode::Up, "mission-billing");
    go(KeyCode::Up, "lead-shop");
}

#[test]
fn the_arrows_reach_everybody_and_come_back() {
    for size in SIZES {
        let mut app = on("lead-shop", crowd(big(), 12));
        screen(&mut app, size);
        press(&mut app, "-");
        let width = i32::from(app.zoom.area.width) - 4;
        let plan = lines(&app, width);
        let mut seen = vec!["lead-shop"];
        let mut at = 0;
        while let Some(id) = seen.get(at).copied() {
            for way in [Way::Down, Way::Right, Way::Left, Way::Up] {
                let next = plan.next(id, way);
                seen.extend(next.filter(|next| !seen.contains(next)));
            }
            at += 1;
        }
        assert_eq!(seen.len(), everybody(&app), "{size:?}: {seen:?}");
        for _ in 0..60 {
            screen(&mut app, size);
            arrow(&mut app, KeyCode::Down);
        }
        for _ in 0..80 {
            screen(&mut app, size);
            arrow(&mut app, KeyCode::Up);
        }
        assert_eq!(app.selected.as_deref(), Some("lead-shop"));
        screen(&mut app, size);
        assert_eq!(app.zoom.top, 0, "{size:?}");
    }
}

/// The links of a worker of the lead itself go up to the lead, whatever the
/// row it is on.
#[test]
fn a_worker_of_the_lead_hangs_from_it_on_any_row() {
    let app = on("lead-shop", four_missions());
    for width in [36, 56, 74, 114] {
        let plan = lines(&app, width);
        let (lead, worker) = (
            plan.find("lead-shop").unwrap(),
            plan.find("fix-typo").unwrap(),
        );
        let path = worker.path();
        assert_eq!(path[0], (lead.centre(), 1), "{width}");
        assert_eq!(
            path[path.len() - 1],
            (worker.centre(), worker.y - 1),
            "{width}"
        );
    }
}

/// A color says a state, the same at the three levels.
#[test]
fn an_agent_has_the_color_of_its_state_at_every_level_and_one_that_waits_stands_out() {
    let mut machine = four_missions();
    let index = machine.agents.iter_mut().find(|a| a.session_id == "index");
    index.unwrap().state = Some(volee_core::AgentState::NeedsInput {
        request: volee_core::state::InputRequest::Question,
    });
    let red = theme_color(crate::theme::RED);
    let blue = theme_color(crate::theme::BLUE);
    for (keys, name) in [("-", true), ("-+", false), ("-++", false)] {
        let mut app = on("mission-search", machine.clone());
        let mut buffer = Buffer::empty(Rect::new(0, 0, 190, 50));
        crate::draw::draw(&mut app, &mut buffer);
        press(&mut app, keys);
        buffer.reset();
        crate::draw::draw(&mut app, &mut buffer);
        let of = |id: &str| {
            let tree = app.zoom.area;
            let here = |at: &Rect| tree.intersection(*at) == *at;
            let found = app.hits.iter().find(|(at, hit)| here(at) && hit == id);
            let area = found.unwrap().0;
            let cells = area.positions().map(|at| buffer[at].clone());
            cells.filter(|c| c.symbol() != " ").collect::<Vec<_>>()
        };
        let waits = of("index");
        assert!(
            waits.iter().any(|c| c.symbol() == "◉" && c.fg == red),
            "{keys}"
        );
        if name {
            assert!(waits.iter().filter(|c| c.fg == red).count() > "index".len());
        }
        let works = of("typo-tolerance");
        assert!(
            works.iter().any(|c| c.symbol() == "●" && c.fg == blue),
            "{keys}"
        );
        assert!(works.iter().all(|c| c.fg != red), "{keys}");
    }
}

fn theme_color(color: impl Into<ratatui::style::Color>) -> ratatui::style::Color {
    color.into()
}

#[test]
fn four_missions_at_the_three_sizes() {
    for size in [(190, 50), (100, 30), (80, 24)] {
        let name = format!("{}x{}", size.0, size.1);
        let mut app = on("mission-search", four_missions());
        press(&mut app, "-");
        insta::assert_snapshot!(format!("four_overview_{name}"), screen(&mut app, size));
        press(&mut app, "++");
        insta::assert_snapshot!(format!("four_mission_{name}"), screen(&mut app, size));
        app.selected = Some("typo-tolerance".to_owned());
        press(&mut app, "+");
        insta::assert_snapshot!(format!("four_worker_{name}"), screen(&mut app, size));
    }
}

/// The frame of the Tree, its two edges.
fn frame(app: &mut App, size: (u16, u16)) -> (String, String) {
    let shown = screen(app, size);
    let of = |y: u16| -> String {
        let line = shown.lines().nth(usize::from(y)).unwrap();
        let from = usize::from(app.zoom.area.x);
        line.chars().skip(from).collect()
    };
    let tree = app.zoom.area;
    (of(tree.y), of(tree.bottom() - 1))
}

#[test]
fn every_level_counts_who_is_out_of_sight_and_who_waits_there() {
    let mut machine = crowd(four_missions(), 60);
    for agent in &mut machine.agents {
        if agent.session_id.starts_with("more-") {
            agent.state = Some(volee_core::AgentState::NeedsInput {
                request: volee_core::state::InputRequest::Question,
            });
        }
    }
    for size in SIZES {
        for keys in ["-", "", "+"] {
            let mut app = on("mission-search", machine.clone());
            screen(&mut app, size);
            press(&mut app, keys);
            let (above, below) = frame(&mut app, size);
            let edges = format!("{above}{below}");
            assert!(edges.contains(" wait"), "{size:?} {keys:?}\n{edges}");
            assert!(edges.contains(['▾', '▴']), "{edges}");
            let mut buffer = Buffer::empty(Rect::new(0, 0, size.0, size.1));
            crate::draw::draw(&mut app, &mut buffer);
            let y = app.zoom.area.bottom() - 1;
            let marks = (0..size.0).map(|x| &buffer[(x, y)]);
            let mut marks = marks.filter(|c| c.symbol() == "▾");
            assert!(marks.all(|c| c.fg == theme_color(crate::theme::RED)));
        }
    }
}
