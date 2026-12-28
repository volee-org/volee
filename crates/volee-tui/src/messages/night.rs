//! One night of work, for the tests of the Messages screen: a lead, three
//! coordinators, their workers, and what they ask the person.

use serde_json::json;
use volee_core::state::AgentState::{Idle, Working};
use volee_proto::act::JournalLine;
use volee_proto::plumage::{Hue, Plumage};
use volee_proto::ui::{
    DecisionCard, DecisionKind, DescribedBy, MissionCard, Place, Snapshot, Suggestion, UiAgent,
    WaitsForPerson,
};
use volee_proto::work::{Action, Asker, NEVER_CAME};

use crate::fixture::{NOW, agent, changes, described, minutes};

const PUBLISHER: &str = "volee-0-25-0";
const BIRDS: &str = "birds-nests";
const DESIGN: &str = "shop-design";

fn wears(agent: &mut UiAgent, coat: Hue, scarf: Option<Hue>, mission: Option<&str>) {
    agent.plumage = Some(Plumage {
        coat,
        scarf,
        cap: false,
    });
    agent.mission = mission.map(str::to_owned);
}

fn card(id: &str, session: &str, kind: DecisionKind, since: i64, summary: &str) -> DecisionCard {
    DecisionCard {
        id: id.to_owned(),
        kind,
        session_id: session.to_owned(),
        tool_name: "AskUserQuestion".to_owned(),
        summary: summary.to_owned(),
        tool_input: serde_json::Value::Null,
        suggestions: Vec::new(),
        questions: serde_json::Value::Null,
        created_at: minutes(since),
        expires_at: 0,
        asked_by: None,
    }
}

/// What the agents ask, this night: three requests and two results.
#[allow(clippy::too_many_lines)] // One machine, described agent by agent.
pub(crate) fn night() -> Snapshot {
    let mut agents = vec![
        agent("lead", Place::Lead, None, "work", "main", Idle, 50),
        agent(
            PUBLISHER,
            Place::Mission,
            Some("lead"),
            "volee",
            "main",
            Working,
            12,
        ),
        agent(
            "actions-daemon",
            Place::Worker,
            Some(PUBLISHER),
            "volee",
            "actions-daemon",
            Working,
            4,
        ),
        agent(
            "review-daemon",
            Place::Worker,
            Some(PUBLISHER),
            "volee",
            "review-daemon",
            Working,
            9,
        ),
        agent(
            BIRDS,
            Place::Mission,
            Some("lead"),
            "volee",
            "main",
            Working,
            21,
        ),
        agent(
            "absent-birds",
            Place::Worker,
            Some(BIRDS),
            "volee",
            "absent-birds",
            Idle,
            360,
        ),
        agent(
            DESIGN,
            Place::Mission,
            Some("lead"),
            "shop",
            "main",
            Idle,
            600,
        ),
        agent(
            "take-over",
            Place::Worker,
            Some(DESIGN),
            "shop",
            "take-over",
            Idle,
            9 * 1_440,
        ),
    ];
    let worn = [
        (Hue::Mauve, None, None),
        (Hue::Pink, Some(Hue::Teal), Some(PUBLISHER)),
        (Hue::Green, Some(Hue::Teal), Some(PUBLISHER)),
        (Hue::Yellow, Some(Hue::Teal), Some(PUBLISHER)),
        (Hue::Lavender, Some(Hue::Yellow), Some(BIRDS)),
        (Hue::Peach, Some(Hue::Yellow), Some(BIRDS)),
        (Hue::Sky, Some(Hue::Peach), Some(DESIGN)),
        (Hue::Blue, Some(Hue::Peach), Some(DESIGN)),
    ];
    for (agent, (coat, scarf, mission)) in agents.iter_mut().zip(worn) {
        wears(agent, coat, scarf, mission);
    }
    for (at, text, work) in [
        (
            5,
            "A stopped lead leaves the tree at last",
            changes(2, 32, 5, 1),
        ),
        (
            7,
            "The design to take over is written down",
            changes(1, 128, 0, 1),
        ),
    ] {
        described(&mut agents[at], text, DescribedBy::Model);
        agents[at].finished = true;
        agents[at].changes = Some(work);
    }
    let publish = DecisionCard {
        questions: json!([{
            "question": "Everything is green, but for 7 minor defects. Do I publish 0.25.0?\nYou said yes \"once all is green\". The blocking one and the 3 important ones are fixed. Seven details of display are left: none loses any work.",
            "header": "Publish",
            "options": [
                { "label": "Yes, publish. The 7 go into 0.26.0 (Recommended)",
                  "description": "It merges, publishes, then installs 0.25.0 on this Mac." },
                { "label": "No, fix them first",
                  "description": "actions-screens fixes them, review-daemon reads, then it asks you again." },
                { "label": "Show me the 7 first",
                  "description": "It sends you the list here. Nothing is published meanwhile." }
            ]
        }]),
        ..card(
            "d-publish",
            PUBLISHER,
            DecisionKind::Question,
            12,
            "Publish 0.25.0 with 7 minor defects?",
        )
    };
    let command = "git push origin mission/volee-0-25-0";
    let push = DecisionCard {
        tool_name: "Bash".to_owned(),
        tool_input: json!({
            "command": command,
            "description": "The tests on Linux only run there."
        }),
        suggestions: vec![Suggestion {
            index: 0,
            label: "Always allow git push in this repository".to_owned(),
        }],
        expires_at: NOW + 6 * 60_000,
        ..card(
            "d-push",
            "actions-daemon",
            DecisionKind::Permission,
            4,
            command,
        )
    };
    let tree = DecisionCard {
        questions: json!([{
            "question": "Do I keep \"The great oak\" for the screen of the birds?\nIt is the only staging that holds in every size of window tried, from 80x24 to yours.",
            "header": "Tree",
            "options": [
                { "label": "Yes, the great oak (Recommended)",
                  "description": "It writes the task of the port, planned for 0.26.0." },
                { "label": "Keep the tree as it is" },
                { "label": "Wait until I have seen the page",
                  "description": "It rests, and this goes down to what is to read." }
            ]
        }]),
        ..card(
            "d-tree",
            BIRDS,
            DecisionKind::Question,
            21,
            "Which tree for the birds?",
        )
    };
    Snapshot {
        agents,
        decisions: vec![publish, push, tree],
        updated_at: Some(NOW),
        ..Snapshot::default()
    }
}

/// The same machine, when nobody needs the person.
pub(crate) fn nothing_to_do() -> Snapshot {
    let mut snapshot = night();
    snapshot.decisions.clear();
    for agent in &mut snapshot.agents {
        agent.finished = false;
    }
    snapshot
}

/// The same night, and an agent that waits in its text.
pub(crate) fn in_words(declared: bool) -> Snapshot {
    let mut snapshot = night();
    snapshot.decisions.clear();
    if let Some(agent) = snapshot.agents.get_mut(3) {
        agent.state = Some(Idle);
        agent.waits_for_person = Some(WaitsForPerson {
            since: minutes(7),
            why: "Do you want the review now? I can also wait for the last fix.".to_owned(),
            declared,
        });
    }
    snapshot
}

/// The same agent, with a question the one above it reads first.
pub(crate) fn asked_above() -> Snapshot {
    let mut snapshot = in_words(false);
    if let Some(agent) = snapshot.agents.get_mut(3) {
        let asked = agent.waits_for_person.take();
        agent.asks_above = asked.map(|asked| volee_proto::ui::AsksAbove {
            since: asked.since,
            why: asked.why,
            offer: false,
        });
        agent.parent = Some("volee-0-25-0".to_owned());
    }
    snapshot
}

/// The same agent, cut after the person told it something.
pub(crate) fn interrupted() -> Snapshot {
    let mut snapshot = in_words(false);
    if let Some(agent) = snapshot.agents.get_mut(3) {
        agent.waits_for_person = None;
        agent.interrupted = Some(minutes(7));
    }
    snapshot
}

/// The same night, and a mission with three actions whose agents never came: one
/// asked of anybody, one that names a model nobody runs on, and a release. The fourth
/// only waits.
pub(crate) fn nobody_came() -> Snapshot {
    let mut snapshot = night();
    snapshot.decisions.clear();
    let action = |id: u32, goal: &str| Action {
        id,
        goal: goal.to_owned(),
        started_by: Some(Asker::person()),
        started_at: Some(minutes(9)),
        missed: Some(NEVER_CAME.to_owned()),
        lost_at: Some(minutes(9)),
        // Its coordinator was told, and did nothing.
        nobody_at: Some(minutes(6)),
        ..Action::default()
    };
    let named = Action {
        model: Some("haiku".to_owned()),
        // Its launch is still open: it names who never came.
        agent: Some("l-lost".to_owned()),
        ..action(2, "Tidy the notes")
    };
    let release = Action {
        release: true,
        ..action(3, "Release 0.26.0")
    };
    let waits = Action {
        missed: None,
        ..action(4, "Draw the owl")
    };
    snapshot.missions = vec![MissionCard {
        name: BIRDS.to_owned(),
        actions: vec![action(1, "Draw the nests"), named, release, waits],
        ..MissionCard::default()
    }];
    snapshot
}

/// What the person settled that day.
pub(crate) fn journal() -> Vec<JournalLine> {
    let line = |id, ago, kind: &str, message: &str| JournalLine {
        id,
        at: minutes(ago),
        repo: "volee".to_owned(),
        branch: "main".to_owned(),
        kind: kind.to_owned(),
        ok: true,
        automatic: false,
        message: message.to_owned(),
    };
    vec![
        line(
            2,
            180,
            "answer",
            "Answered \"Publish once all is green?\": Yes",
        ),
        line(1, 181, "allow", "Allowed: git merge --no-ff volee-0-24-3"),
    ]
}
