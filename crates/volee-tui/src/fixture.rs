//! A machine at work, for the screen tests: a lead, two missions, their
//! workers, subagents, sessions on their own and one that ended.

use volee_core::state::{AgentState, InputRequest};
use volee_proto::ui::{
    Changes, DecisionCard, DecisionKind, DescribedBy, Description, Drone, DroneEnd, DroneSource,
    Place, Snapshot, UiAgent,
};

pub(crate) const NOW: i64 = 1_800_000_000_000;

fn minutes(n: i64) -> i64 {
    NOW - n * 60_000
}

fn agent(
    id: &str,
    place: Place,
    parent: Option<&str>,
    repo: &str,
    branch: &str,
    state: AgentState,
    since: i64,
) -> UiAgent {
    UiAgent {
        session_id: id.to_owned(),
        name: Some(id.to_owned()),
        place,
        parent: parent.map(str::to_owned),
        state: Some(state),
        since: Some(minutes(since)),
        alive: true,
        pid: Some(48_000),
        cwd: format!("/work/{repo}").into(),
        repo: Some(repo.to_owned()),
        branch: Some(branch.to_owned()),
        base: Some("main".to_owned()),
        model: Some("Opus 5.5".to_owned()),
        context_percent: Some(38),
        ..UiAgent::default()
    }
}

fn changes(files: u32, insertions: u32, deletions: u32, ahead: u32) -> Changes {
    Changes {
        ahead,
        files,
        insertions,
        deletions,
        dirty: false,
        merged: false,
        pull_request: None,
    }
}

fn described(agent: &mut UiAgent, text: &str, by: DescribedBy) {
    agent.description = Some(Description {
        text: text.to_owned(),
        by,
    });
}

fn subagent(id: &str, kind: &str, task: &str, started: i64, ended: Option<i64>) -> Drone {
    Drone {
        id: id.to_owned(),
        kind: kind.to_owned(),
        task: Some(task.to_owned()),
        started_at: minutes(started),
        ended_at: ended.map(minutes),
        ..Drone::default()
    }
}

fn launched(
    id: &str,
    source: DroneSource,
    kind: &str,
    task: &str,
    started: i64,
    ended: Option<i64>,
    last: Option<&str>,
) -> Drone {
    Drone {
        id: id.to_owned(),
        kind: kind.to_owned(),
        task: Some(task.to_owned()).filter(|task| !task.is_empty()),
        source,
        started_at: minutes(started),
        ended_at: ended.map(minutes),
        last: last.map(str::to_owned),
        ..Drone::default()
    }
}

#[allow(clippy::too_many_lines)] // One machine, described agent by agent.
pub(crate) fn snapshot() -> Snapshot {
    use AgentState::{Done, Idle, Stopped, Working};
    let permission = AgentState::NeedsInput {
        request: InputRequest::Permission {
            tool: Some("Bash".to_owned()),
        },
    };
    let lead = agent("lead-shop", Place::Lead, None, "shop", "main", Idle, 41);
    let mut mission = agent(
        "checkout",
        Place::Mission,
        Some("lead-shop"),
        "shop",
        "main",
        Idle,
        12,
    );
    mission.mission = Some("checkout".to_owned());
    mission.objective = Some("Sell more than one thing per cart".to_owned());
    let mut api = agent(
        "api-orders",
        Place::Worker,
        Some("checkout"),
        "shop-api",
        "feat/orders",
        permission,
        12,
    );
    api.mission = Some("checkout".to_owned());
    described(
        &mut api,
        "Builds the orders API behind the cart",
        DescribedBy::Model,
    );
    api.changes = Some(changes(7, 212, 18, 3));
    api.drones = vec![
        subagent("a1", "Explore", "cart totals", 2, None),
        subagent("a2", "run tests", "pytest orders", 9, Some(3)),
        subagent("a3", "Explore", "old search", 90, Some(60)),
        launched(
            "c1",
            DroneSource::Command,
            "bash",
            "cargo test --workspace",
            5,
            None,
            None,
        ),
        launched(
            "m1",
            DroneSource::Monitor,
            "monitor",
            "watch the build",
            4,
            None,
            Some("compiling volee-daemon"),
        ),
        launched("p1", DroneSource::Program, "gate.sh", "", 30, None, None),
        launched(
            "c2",
            DroneSource::Command,
            "bash",
            "make migrate",
            40,
            Some(38),
            None,
        ),
        {
            let mut failed = launched(
                "c3",
                DroneSource::Command,
                "bash",
                "npm run lint",
                20,
                Some(19),
                Some("exit code 2"),
            );
            failed.end = DroneEnd::Failed;
            failed
        },
    ];
    let mut web = agent(
        "web-checkout",
        Place::Worker,
        Some("checkout"),
        "shop-web",
        "feat/checkout",
        Working,
        3,
    );
    web.mission = Some("checkout".to_owned());
    described(&mut web, "Rebuilds the checkout page", DescribedBy::Model);
    web.changes = Some(changes(3, 96, 4, 1));
    web.doing = Some("Edit: src/cart/CartPage.tsx".to_owned());
    web.context_percent = Some(22);
    let mut docs = agent(
        "docs-api",
        Place::Worker,
        Some("checkout"),
        "shop-docs",
        "docs/orders",
        Done,
        26,
    );
    docs.mission = Some("checkout".to_owned());
    described(
        &mut docs,
        "Documents the orders endpoints",
        DescribedBy::Model,
    );
    docs.finished = true;
    docs.changes = Some(changes(2, 40, 0, 1));
    docs.model = Some("Haiku 4.5".to_owned());
    let auth = agent(
        "auth-refactor",
        Place::Mission,
        Some("lead-shop"),
        "shop-api",
        "main",
        Working,
        7,
    );
    let mut solo = agent("try-ratatui", Place::Own, None, "sandbox", "main", Idle, 52);
    described(
        &mut solo,
        "Try ratatui widgets on a scratch project",
        DescribedBy::Excerpt,
    );
    solo.changes = None;
    solo.context_percent = None;
    solo.model = None;
    let mut background = agent(
        "nightly-deps",
        Place::Own,
        None,
        "shop",
        "deps",
        Working,
        66,
    );
    background.background = true;
    let mut ended = agent("old-fix", Place::Own, None, "shop", "fix/old", Stopped, 600);
    ended.alive = false;
    Snapshot {
        looks_again: true,
        rested: Vec::new(),
        again: Vec::new(),
        settled: Vec::new(),
        lead_answers: false,
        lead_first: std::collections::BTreeMap::new(),
        disk_low: None,
        revision: 1,
        updated_at: Some(NOW),
        error: None,
        agents: vec![lead, mission, api, web, docs, auth, solo, background, ended],
        decisions: vec![DecisionCard {
            id: "d1".to_owned(),
            kind: DecisionKind::Permission,
            session_id: "api-orders".to_owned(),
            tool_name: "Bash".to_owned(),
            summary: "Bash: pytest tests/orders -q".to_owned(),
            tool_input: serde_json::json!({
                "command": "pytest tests/orders -q",
                "description": "Run the order tests"
            }),
            suggestions: Vec::new(),
            questions: serde_json::Value::Null,
            created_at: minutes(12),
            expires_at: NOW + 600_000,
            asked_by: None,
        }],
        missions: Vec::new(),
    }
}

/// A lead with three missions of three to four workers, twelve agents under
/// it, more than any screen shows as cards, and sessions on their own.
pub(crate) fn big() -> Snapshot {
    use AgentState::{Done, Idle, Working};
    let mut machine = Snapshot {
        agents: vec![agent(
            "lead-shop",
            Place::Lead,
            None,
            "shop",
            "main",
            Working,
            12,
        )],
        updated_at: Some(NOW),
        ..Snapshot::default()
    };
    let teams: [(&str, &[(&str, &str)]); 3] = [
        (
            "billing",
            &[
                ("invoices", "shop-api"),
                ("taxes", "shop-api"),
                ("receipts", "shop-web"),
            ],
        ),
        (
            "search",
            &[
                ("index", "shop-search"),
                ("results-page", "shop-web"),
                ("typo-tolerance", "shop-search"),
            ],
        ),
        (
            "mobile",
            &[
                ("onboarding", "shop-ios"),
                ("push-notices", "shop-api"),
                ("offline-cart", "shop-ios"),
            ],
        ),
    ];
    for (mission, workers) in teams {
        let id = format!("mission-{mission}");
        let mut above = agent(
            &id,
            Place::Mission,
            Some("lead-shop"),
            "shop",
            "main",
            Idle,
            9,
        );
        above.mission = Some(mission.to_owned());
        described(
            &mut above,
            &format!("Coordinates {mission}"),
            DescribedBy::Model,
        );
        machine.agents.push(above);
        for (at, (name, repo)) in workers.iter().enumerate() {
            let state = if at == 1 { Done } else { Working };
            let since = i64::try_from(at).unwrap_or(0) * 4 + 2;
            let branch = format!("feat/{name}");
            let mut worker = agent(name, Place::Worker, Some(&id), repo, &branch, state, since);
            worker.mission = Some(mission.to_owned());
            worker.finished = at == 1;
            worker.changes = Some(changes(4, 212 - 40 * u32::try_from(at).unwrap_or(0), 18, 2));
            described(
                &mut worker,
                &format!("Builds the {name} of {mission}"),
                DescribedBy::Model,
            );
            for n in 0..(at + 1) * 2 {
                let n = i64::try_from(n).unwrap_or(0);
                worker.drones.push(subagent(
                    &format!("{name}-{n}"),
                    "Explore",
                    &format!("reads part {n} of {name}"),
                    n + 2,
                    (n % 2 == 1).then_some(n),
                ));
            }
            machine.agents.push(worker);
        }
    }
    for name in ["nightly-deps", "try-ratatui"] {
        let own = agent(name, Place::Own, None, "sandbox", "main", Idle, 52);
        machine.agents.push(own);
    }
    machine
}

/// Four missions under a lead, one of them with no worker yet, and a worker
/// of the lead itself: twelve agents.
pub(crate) fn four_missions() -> Snapshot {
    use AgentState::{Idle, Working};
    let mut machine = big();
    machine.agents.retain(|a| a.place != Place::Own);
    machine
        .agents
        .retain(|a| !["taxes", "receipts", "push-notices"].contains(&a.session_id.as_str()));
    let mut docs = agent(
        "mission-docs",
        Place::Mission,
        Some("lead-shop"),
        "shop",
        "main",
        Idle,
        1,
    );
    docs.mission = Some("docs".to_owned());
    described(&mut docs, "Rewrites the guide", DescribedBy::Model);
    machine.agents.push(docs);
    let mut fix = agent(
        "fix-typo",
        Place::Worker,
        Some("lead-shop"),
        "shop",
        "fix/typo",
        Working,
        3,
    );
    described(
        &mut fix,
        "Fixes the title of the home page",
        DescribedBy::Model,
    );
    machine.agents.push(fix);
    machine
}
