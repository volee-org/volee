//! A mission is one line, one card and one count, whoever coordinates it (ADR 0061).

use volee_core::AgentState;
use volee_proto::roles::RoleSource;
use volee_proto::ui::{Place, Snapshot, UiAgent};

use crate::app::{App, Section};
use crate::drawer::Shape;
use crate::fixture::{NOW, team};
use crate::screen_tests::screen;

/// The mission `cart` of the fixture with `workers` agents, its coordinator linked since.
fn linked(workers: usize) -> Snapshot {
    let mut snapshot = team(workers, true);
    let above = snapshot.agents.iter_mut().find(|a| a.session_id == "cart");
    let above = above.expect("in the fixture");
    above.session_id = "coord".to_owned();
    above.name = Some("coord".to_owned());
    (above.launch, above.role_source) = (None, Some(RoleSource::Linked));
    for agent in &mut snapshot.agents {
        if agent.place == Place::Worker {
            agent.parent = Some("coord".to_owned());
        }
    }
    snapshot
}

fn at(snapshot: Snapshot) -> App {
    let mut app = crate::screen_tests::app();
    app.now = NOW;
    app.take(snapshot);
    app.put_shape(Shape::Tree);
    app
}

fn lines(app: &App) -> Vec<String> {
    let of = |a: &&&UiAgent| a.mission.as_deref() == Some("cart");
    let section = app.section(Section::Missions);
    section.iter().filter(of).map(|a| app.title(a)).collect()
}

/// The coordinator runs, or its session ended: the daemon then says that the workers are
/// under the lead, who hears of them meanwhile.
#[test]
fn a_linked_coordinator_is_the_line_of_its_mission() {
    for alive in [true, false] {
        for workers in 0..3 {
            let mut snapshot = linked(workers);
            for agent in &mut snapshot.agents {
                if agent.session_id == "coord" {
                    (agent.alive, agent.kept) = (alive, true);
                } else if agent.place == Place::Worker && !alive {
                    agent.parent = Some("lead".to_owned());
                }
            }
            let mut app = at(snapshot);
            assert_eq!(lines(&app).len(), 1, "{alive} {workers} {:?}", lines(&app));
            assert_eq!(app.under("coord").len(), workers, "{alive}");
            assert_eq!(app.over(), Vec::<String>::new());
            let shown = screen(&mut app, 190, 50);
            let counted = format!("missions 1  workers {workers}");
            assert!(shown.contains(&counted), "{counted}\n{shown}");
            // One branch in the birds, and one row in what `volee mission ls` prints.
            let birds = crate::missions::facts::without_nodes(&app.snapshot);
            assert_eq!(
                birds.agents.len(),
                app.snapshot.agents.len(),
                "no line is added"
            );
        }
    }
}

/// Two were linked: one is the line of the mission and the other is under it. It stays the
/// same one whatever the order of the list and whoever works or ended, or the cards move.
#[test]
fn of_two_coordinators_the_same_one_is_always_the_line_of_the_mission() {
    let mut snapshot = linked(2);
    let first = snapshot.agents.iter().find(|a| a.session_id == "coord");
    let mut second = first.expect("in the fixture").clone();
    second.session_id = "second".to_owned();
    second.name = Some("second".to_owned());
    snapshot.agents.push(second);
    for agent in &mut snapshot.agents {
        if agent.place == Place::Worker {
            agent.parent = Some("lead".to_owned());
        }
    }
    let mut turned = snapshot.clone();
    turned.agents.reverse();
    for agent in &mut turned.agents {
        match agent.session_id.as_str() {
            "coord" => (agent.alive, agent.kept, agent.state) = (false, true, None),
            "second" => agent.state = Some(AgentState::Working),
            _ => {}
        }
    }
    for snapshot in [snapshot, turned] {
        let mut app = at(snapshot);
        assert_eq!(lines(&app).len(), 1, "{:?}", lines(&app));
        assert_eq!(app.section(Section::Missions)[0].session_id, "coord");
        assert_eq!(app.under("coord").len(), 3);
        assert_eq!(app.under("second").len(), 0);
        let shown = screen(&mut app, 190, 50);
        assert!(shown.contains("missions 1  workers 2"), "{shown}");
        assert!(shown.contains("second"), "it is reached: {shown}");
    }
}
