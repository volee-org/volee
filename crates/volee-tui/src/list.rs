//! What `volee ls` and `volee mission ls` print: the daemon's snapshot, with
//! the words and the order of the interface.

use std::fmt::Write as _;

use serde_json::{Value, json};
use unicode_width::UnicodeWidthStr;
use volee_proto::questions::FeedbackCard;
use volee_proto::ui::{MissionCard, Snapshot, UiAgent};

use crate::app::App;
use crate::draw::{fit, place_of, role};
use crate::missions::facts::is_node;

/// The interface's state, from one snapshot: nothing filtered, nothing read.
fn read(snapshot: &Snapshot) -> App {
    let mut app = App::new("volee");
    app.take(snapshot.clone());
    app
}

/// The agents the interface lists, the ones that need the person first, as the
/// daemon said them: the lines the interface adds for the missions are no
/// agents. Without the words of their messages: what a command prints goes to
/// files and to other programs, and they may quote anything.
pub fn listed(snapshot: &Snapshot) -> Vec<UiAgent> {
    let app = read(snapshot);
    let said = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
    let rows = app.urgent().into_iter();
    let listed = rows.filter_map(|a| said(&a.session_id)).cloned();
    let without = |agent| UiAgent {
        last_said: None,
        ..agent
    };
    listed.map(without).collect()
}

/// What `volee ls --json` prints: the same, with the opinions each one would like
/// (`opinions_asked`), of which only the subject and the time are said.
///
/// # Errors
///
/// When an agent cannot be written as JSON.
pub fn listed_json(snapshot: &Snapshot) -> serde_json::Result<Vec<Value>> {
    let mut rows = Vec::new();
    for agent in listed(snapshot) {
        let mut row = serde_json::to_value(&agent)?;
        let asked: Vec<Value> = opinions(snapshot, &agent)
            .map(|one| json!({ "about": one.about, "since": one.since }))
            .collect();
        if !asked.is_empty() {
            row["opinions_asked"] = Value::Array(asked);
        }
        rows.push(row);
    }
    Ok(rows)
}

/// The opinions `agent` asked for that the person did not give.
fn opinions<'a>(
    snapshot: &'a Snapshot,
    agent: &'a UiAgent,
) -> impl Iterator<Item = &'a FeedbackCard> {
    let of = |one: &&FeedbackCard| one.session_id.as_ref() == Some(&agent.session_id);
    snapshot.opinions.iter().filter(of)
}

/// One line per listed agent. `command` is how this program is called.
pub fn agents(snapshot: &Snapshot, command: &str) -> String {
    let app = read(snapshot);
    let rows: Vec<[String; 6]> = app
        .urgent()
        .into_iter()
        .filter(|agent| !is_node(agent))
        .map(|agent| {
            // Beside the state, never in its place: it goes on (ADR 0072).
            let asked = if opinions(snapshot, agent).next().is_some() {
                ", would like your opinion"
            } else {
                ""
            };
            // What its check proves of what it delivers (ADR 0079, 5.4).
            let proof = agent.proof.as_ref();
            let proof = proof.map_or_else(String::new, |proof| format!(", {}", proof.word()));
            [
                App::name(agent),
                role(agent).to_owned(),
                app.mission_named(agent).to_owned(),
                format!("{}{asked}{proof}", app.words(agent, app.status(agent))),
                place_of(agent),
                agent.branch.clone().unwrap_or_default(),
            ]
        })
        .collect();
    if rows.is_empty() {
        return format!("No agents. Open `{command}` and press space a w to start one.\n");
    }
    table(
        ["NAME", "ROLE", "MISSION", "STATE", "REPOSITORY", "BRANCH"],
        &rows,
    )
}

/// `volee-0.28 (proto)`: what it is called, and what its branch and its folder are,
/// when that is another name.
fn named(mission: &MissionCard) -> String {
    match &mission.shown {
        Some(called) => format!("{called} ({})", mission.name),
        None => mission.name.clone(),
    }
}

/// The open missions, and the closed ones when `all`, else how many there
/// are.
pub fn missions(snapshot: &Snapshot, all: bool, command: &str) -> String {
    let (closed, open): (Vec<&MissionCard>, Vec<&MissionCard>) = snapshot
        .missions
        .iter()
        .partition(|m| m.closed_on.is_some());
    let mut out = String::new();
    if open.is_empty() {
        let _ = writeln!(
            out,
            "No open missions. Start one with `{command} launch mission <name> \
             \"<objective>\" --repo <repository>`, or with + in `{command}`."
        );
    } else {
        let rows: Vec<[String; 3]> = open
            .iter()
            .map(|mission| {
                let agents: Vec<&UiAgent> = snapshot
                    .agents
                    .iter()
                    .filter(|a| a.mission.as_ref() == Some(&mission.name))
                    .collect();
                let ended = agents.iter().filter(|a| !a.alive).count();
                let count = if ended == 0 {
                    agents.len().to_string()
                } else {
                    format!("{} ({ended} ended)", agents.len())
                };
                let objective = mission.objective.as_deref().unwrap_or_default();
                [
                    named(mission),
                    count,
                    fit(objective.lines().next().unwrap_or_default(), 70),
                ]
            })
            .collect();
        out.push_str(&table(["MISSION", "AGENTS", "OBJECTIVE"], &rows));
    }
    if closed.is_empty() {
        return out;
    }
    if !all {
        let _ = writeln!(
            out,
            "closed ({}): `{command} mission ls --all` lists them.",
            closed.len()
        );
        return out;
    }
    let rows: Vec<[String; 3]> = closed
        .iter()
        .map(|mission| {
            [
                mission.closed_on.clone().unwrap_or_default(),
                named(mission),
                mission.summary.clone().unwrap_or_default(),
            ]
        })
        .collect();
    out.push('\n');
    out.push_str(&table(["CLOSED", "MISSION", "SUMMARY"], &rows));
    out
}

/// Aligned columns. Names and lines come from agents: no control character
/// reaches the terminal.
fn table<const N: usize>(header: [&str; N], rows: &[[String; N]]) -> String {
    let rows: Vec<[String; N]> = std::iter::once(header.map(str::to_owned))
        .chain(
            rows.iter()
                .map(|row| std::array::from_fn(|i| fit(&row[i], 200))),
        )
        .collect();
    let widths: [usize; N] =
        std::array::from_fn(|i| rows.iter().map(|row| row[i].width()).max().unwrap_or(0));
    let mut out = String::new();
    for row in &rows {
        let mut line = String::new();
        for (cell, width) in row.iter().zip(widths) {
            let _ = write!(line, "{cell}{}  ", " ".repeat(width - cell.width()));
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::snapshot;

    fn with_missions() -> Snapshot {
        let mut snapshot = snapshot();
        for agent in &mut snapshot.agents {
            if agent.session_id == "web-checkout" {
                agent.alive = false;
                agent.kept = true;
                agent.name = Some("web\u{1b}[31m".to_owned());
            }
        }
        snapshot.missions = vec![
            MissionCard {
                name: "checkout".into(),
                objective: Some("Sell more than one thing per cart\nand more".into()),
                ..MissionCard::default()
            },
            MissionCard {
                name: "login".into(),
                closed_on: Some("2027-01-02".into()),
                summary: Some("Passkeys".into()),
                ..MissionCard::default()
            },
        ];
        snapshot
    }

    #[test]
    fn the_list_says_what_the_check_proves_of_a_finished_work() {
        let mut snapshot = with_missions();
        let name = App::name(&snapshot.agents[0]);
        snapshot.agents[0].proof = Some(volee_proto::act::ProofView {
            key: "never".to_owned(),
            says: "never tested: no run of `just check` was seen".to_owned(),
        });
        let printed = agents(&snapshot, "volee");
        let line = printed.lines().find(|line| line.starts_with(&name));
        assert!(
            line.is_some_and(|line| line.contains(", never tested")),
            "{printed}"
        );
        assert!(!printed.contains("no run of"), "{printed}");
        let json = listed_json(&snapshot).unwrap();
        let told = json.iter().find(|row| row["proof"]["key"] == "never");
        assert!(told.is_some(), "{json:?}");
    }

    /// The order of the screen is a choice of the person for their eyes: a program
    /// that reads what a command prints finds what it found before.
    #[test]
    fn a_command_prints_the_same_whatever_the_order_of_the_screen() {
        use crate::kept::Sort;
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let snapshot = with_missions();
        let ids = |agents: &[UiAgent]| -> Vec<String> {
            agents.iter().map(|a| a.session_id.clone()).collect()
        };
        let printed = agents(&snapshot, "volee");
        let missions = missions(&snapshot, true, "volee");
        let mut app = read(&snapshot);
        app.shape = crate::drawer::Shape::List;
        for _ in Sort::ALL {
            let shown: Vec<UiAgent> = app.urgent().into_iter().cloned().collect();
            assert_eq!(ids(&shown), ids(&listed(&snapshot)), "{:?}", app.kept.sort);
            assert_eq!(agents(&snapshot, "volee"), printed);
            assert_eq!(super::missions(&snapshot, true, "volee"), missions);
            app.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
        }
        let first: Vec<&str> = printed
            .lines()
            .skip(1)
            .filter_map(|line| line.split_whitespace().next())
            .collect();
        assert_eq!(first[0], "api-orders", "who waits is first: {printed}");
    }

    #[test]
    fn a_command_prints_no_word_of_a_message() {
        let mut snapshot = snapshot();
        for agent in &mut snapshot.agents {
            agent.last_said = Some("I told cart-api HELLO.".to_owned());
        }
        let listed = listed(&snapshot);
        assert_ne!(listed, []);
        let printed = serde_json::to_string(&listed).unwrap();
        assert!(!printed.contains("HELLO"), "{printed}");
        assert!(!agents(&snapshot, "volee").contains("HELLO"));
    }

    #[test]
    fn a_lead_the_person_renamed_is_listed_by_its_new_name() {
        let mut machine = with_missions();
        let lead = volee_proto::ui::Place::Lead;
        let lead = machine.agents.iter_mut().find(|a| a.place == lead);
        let lead = lead.expect("a lead");
        let first = lead.name.clone().unwrap();
        lead.shown = Some("billing-desk".to_owned());
        let text = agents(&machine, "volee-dev");
        let names: Vec<&str> = text
            .lines()
            .filter_map(|l| l.split_whitespace().next())
            .collect();
        assert!(names.contains(&"billing-desk"), "{text}");
        assert!(!names.contains(&first.as_str()), "{text}");
        // What a script reads keeps the name of its session, and says the new one.
        let json = listed_json(&machine).unwrap();
        let lead = json.iter().find(|a| a["shown"] == "billing-desk");
        assert_eq!(lead.expect("the lead")["name"], first.as_str());
    }

    #[test]
    fn the_agents_the_most_urgent_first_and_the_ones_a_mission_keeps() {
        let text = agents(&with_missions(), "volee-dev");
        let names: Vec<&str> = text
            .lines()
            .filter_map(|l| l.split_whitespace().next())
            .collect();
        assert_eq!(&names[..2], ["NAME", "api-orders"]);
        assert!(text.contains("ended"), "{text}");
        assert!(!text.contains('\u{1b}'), "{text}");
        assert!(!text.contains("old-fix"), "an ended session on its own");
        assert_eq!(
            agents(&Snapshot::default(), "volee-dev"),
            "No agents. Open `volee-dev` and press space a w to start one.\n"
        );
    }

    #[test]
    fn an_agent_that_waits_in_its_words_is_not_called_idle() {
        for (declared, says) in [(true, "waits for you"), (false, "seems to wait")] {
            let snapshot = Snapshot {
                agents: vec![UiAgent {
                    session_id: "api".to_owned(),
                    name: Some("api".to_owned()),
                    alive: true,
                    state: Some(volee_core::AgentState::Idle),
                    waits_for_person: Some(volee_proto::ui::WaitsForPerson {
                        since: 1,
                        why: "your go".to_owned(),
                        declared,
                    }),
                    ..UiAgent::default()
                }],
                ..Snapshot::default()
            };
            let text = agents(&snapshot, "volee");
            assert!(text.contains(says) && !text.contains("idle"), "{text}");
            let json = serde_json::to_value(listed(&snapshot)).unwrap();
            assert_eq!(json[0]["waits_for_person"]["declared"], declared);
        }
    }

    #[test]
    fn an_agent_that_asked_the_one_above_is_not_called_idle() {
        let agent = |id: &str| UiAgent {
            session_id: id.to_owned(),
            name: Some(id.to_owned()),
            alive: true,
            state: Some(volee_core::AgentState::Idle),
            ..UiAgent::default()
        };
        let mut api = agent("api");
        api.parent = Some("orders".to_owned());
        api.asks_above = Some(volee_proto::ui::AsksAbove::default());
        let snapshot = Snapshot {
            agents: vec![agent("orders"), api],
            ..Snapshot::default()
        };
        let text = agents(&snapshot, "volee");
        assert!(text.contains("asked orders"), "{text}");
    }

    #[test]
    fn an_opinion_asked_for_is_said_beside_the_state_without_its_words() {
        let snapshot = Snapshot {
            agents: vec![UiAgent {
                session_id: "api".to_owned(),
                name: Some("api".to_owned()),
                alive: true,
                state: Some(volee_core::AgentState::Working),
                ..UiAgent::default()
            }],
            opinions: vec![FeedbackCard {
                id: 1,
                session_id: Some("api".to_owned()),
                asked_by: "api".to_owned(),
                text: "HELLO?".to_owned(),
                look: None,
                answers: Vec::new(),
                about: Some("page".to_owned()),
                since: 7,
                lost: None,
                typed: None,
            }],
            ..Snapshot::default()
        };
        let text = agents(&snapshot, "volee");
        assert!(text.contains("working, would like your opinion"), "{text}");
        let rows = listed_json(&snapshot).unwrap();
        let asked = json!([{"about": "page", "since": 7}]);
        assert_eq!(rows[0]["opinions_asked"], asked);
        let printed = format!("{text}{}", Value::Array(rows));
        assert!(!printed.contains("HELLO"), "{printed}");
        let none = Snapshot {
            opinions: Vec::new(),
            ..snapshot
        };
        assert!(!agents(&none, "volee").contains("opinion"));
        assert_eq!(listed_json(&none).unwrap()[0].get("opinions_asked"), None);
    }

    #[test]
    fn missions_open_then_closed_on_request() {
        let text = missions(&with_missions(), false, "volee-dev");
        assert_eq!(
            text,
            "MISSION   AGENTS       OBJECTIVE\n\
             checkout  4 (1 ended)  Sell more than one thing per cart\n\
             closed (1): `volee-dev mission ls --all` lists them.\n"
        );
        let all = missions(&with_missions(), true, "volee-dev");
        assert!(
            all.ends_with("CLOSED      MISSION  SUMMARY\n2027-01-02  login    Passkeys\n"),
            "{all}"
        );
        let none = missions(&Snapshot::default(), false, "volee-dev");
        assert!(none.starts_with("No open missions."), "{none}");
        assert!(
            !none.contains("volee mission") && !none.contains("`volee "),
            "{none}"
        );
    }

    #[test]
    fn a_mission_is_no_agent_and_the_agents_are_as_the_daemon_said() {
        let machine = crate::fixture::missions();
        let rows = listed(&machine);
        assert_eq!(rows.len(), machine.agents.len());
        assert!(rows.iter().all(|row| machine.agents.contains(row)));
        assert!(!agents(&machine, "volee").contains("search-cart  mission"));
    }
}
