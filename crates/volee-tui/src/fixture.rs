//! A machine at work, for the screen tests: a lead, two missions, their
//! workers, subagents, sessions on their own and one that ended.

use volee_core::state::{AgentState, InputRequest};
use volee_proto::ui::{
    Changes, DecisionCard, DecisionKind, DescribedBy, Description, Did, Drone, DroneEnd,
    DroneSource, How, MissionCard, Place, Snapshot, UiAgent,
};
use volee_proto::work::{Action, Asker, Origin, Step, TreeCard, Version, VersionCard};

pub(crate) const NOW: i64 = 1_800_000_000_000;

pub(crate) fn minutes(n: i64) -> i64 {
    NOW - n * 60_000
}

pub(crate) fn agent(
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

pub(crate) fn changes(files: u32, insertions: u32, deletions: u32, ahead: u32) -> Changes {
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

pub(crate) fn described(agent: &mut UiAgent, text: &str, by: DescribedBy) {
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
        name: Some(task.to_owned()),
        started_at: minutes(started),
        ended_at: ended.map(minutes),
        how: ended.map(|_| How::Done),
        ..Drone::default()
    }
}

/// A call of its last ones, `at` minutes ago.
pub(crate) fn did(at: i64, what: &str) -> Did {
    Did {
        at: minutes(at),
        what: what.to_owned(),
        ..Did::default()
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
        name: Some(if task.is_empty() { kind } else { task }.to_owned()),
        started_at: minutes(started),
        ended_at: ended.map(minutes),
        how: ended.map(|_| How::Done),
        last: last.map(str::to_owned),
        ..Drone::default()
    }
}

pub(crate) fn snapshot() -> Snapshot {
    dressed(plain())
}

fn dressed(mut machine: Snapshot) -> Snapshot {
    volee_proto::plumage::dress(&mut machine);
    machine
}

#[allow(clippy::too_many_lines)] // One machine, described agent by agent.
fn plain() -> Snapshot {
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
            // It launched something since: that one is behind it.
            (failed.how, failed.code) = (Some(How::Failed), Some(2));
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
    web.did = vec![
        did(6, "reads CartPage.tsx"),
        did(4, "Run the tests of the cart"),
        did(1, "changes CartPage.tsx"),
    ];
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
        unread: false,
        lapsed: Vec::new(),
        opinions: Vec::new(),
        beside: Vec::new(),
        above: Vec::new(),
        looks_again: true,
        rested: Vec::new(),
        again: Vec::new(),
        settled: Vec::new(),
        lead_answers: false,
        language: None,
        settings: Vec::new(),
        practice: volee_proto::practice::View::default(),
        lead_first: std::collections::BTreeMap::new(),
        disk_low: None,
        machine: None,
        limit: None,
        unreadable: None,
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
    dressed(machine)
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
    dressed(machine)
}

/// An action asked by the lead `lead`, `ago` minutes ago.
fn asked(id: u32, goal: &str, ago: i64) -> Action {
    Action {
        id,
        goal: goal.to_owned(),
        by: Asker::agent("lead", "lead"),
        at: minutes(ago),
        ..Action::default()
    }
}

fn doing(mut action: Action, agent: &str, ago: i64) -> Action {
    action.state = Step::Doing;
    action.agent = Some(format!("launch-{agent}"));
    action.model = Some("opus".to_owned());
    action.effort = Some("medium".to_owned());
    action.started_by = Some(action.by.clone());
    action.started_at = Some(minutes(ago));
    action
}

fn done(action: Action, agent: &str, from: i64, to: i64, result: &str) -> Action {
    let mut action = doing(action, agent, from);
    action.state = Step::Done;
    action.done_by = Some(Asker::agent(agent, agent));
    action.done_at = Some(minutes(to));
    action.result = Some(result.to_owned());
    action
}

fn proposed(id: u32, goal: &str, by: &str) -> Action {
    Action {
        origin: Origin::Proposed,
        by: Asker::agent(by, by),
        ..asked(id, goal, 1)
    }
}

/// What a mission without a coordinator does, and its branch in `repo`.
fn mission(name: &str, goal: &str, repo: &str, shown: bool, actions: Vec<Action>) -> MissionCard {
    MissionCard {
        name: name.to_owned(),
        objective: Some(goal.to_owned()),
        actions,
        trees: vec![TreeCard {
            repo: format!("/work/{repo}").into(),
            branch: format!("mission/{name}"),
            folder: format!("/work/{repo}/.claude/worktrees/{name}").into(),
            shown,
        }],
        launch: Some(format!("mission-{name}")),
        parent: Some("lead".to_owned()),
        no_session: true,
        ..MissionCard::default()
    }
}

/// An agent of such a mission.
fn hand(name: &str, card: &MissionCard, repo: &str, state: AgentState, since: i64) -> UiAgent {
    let branch = format!("mission/{}", card.name);
    let mut agent = agent(
        name,
        Place::Worker,
        Some("lead"),
        repo,
        &branch,
        state,
        since,
    );
    agent.mission = Some(card.name.clone());
    agent.launch = Some(format!("launch-{name}"));
    agent.cwd.clone_from(&card.trees[0].folder);
    agent.wrote = card.trees[0].shown;
    agent.kept = true;
    agent.effort = Some("medium".to_owned());
    agent.changes = Some(Changes::default());
    agent
}

/// Missions and their actions (ADR 0061): one agent that did an action and is
/// at the next, one that answered a question, a version, and one with several
/// agents and no coordinator.
#[allow(clippy::too_many_lines)] // One machine, mission by mission.
pub(crate) fn missions() -> Snapshot {
    use AgentState::{Idle, Working};
    let slow = "checkout-slow";
    let checkout = mission(
        slow,
        "Why is the checkout slow?",
        "shop-api",
        true,
        vec![
            done(
                Action {
                    by: Asker::person(),
                    ..asked(1, "Find why the checkout is slow", 14)
                },
                slow,
                14,
                5,
                "The cart reads each product alone: 41 queries for 40 lines.",
            ),
            doing(asked(2, "Read the products in one query", 5), slow, 4),
            Action {
                by: Asker::person(),
                ..asked(3, "Add a test that counts the queries", 2)
            },
            proposed(4, "Do the same for the order page", slow),
        ],
    );
    let mut fixer = hand(slow, &checkout, "shop-api", Working, 4);
    fixer.changes = Some(changes(2, 36, 8, 1));
    fixer.doing = Some("Edit: src/cart/query.rs".to_owned());
    fixer.action = Some(2);
    fixer.drones = vec![subagent("a1", "Explore", "product reads", 1, None)];

    let login = "login-times";
    let answered = mission(
        login,
        "How long does a login last?",
        "shop-web",
        false,
        vec![
            done(
                asked(1, "How long does a login last?", 30),
                login,
                30,
                6,
                "Thirty days, renewed at each visit.\n\nThe cookie is set in `session.ts` with \
                 `maxAge` of thirty days. Nothing shortens it when the password changes: a stolen \
                 cookie lives until it runs out.",
            ),
            proposed(2, "End the other sessions when the password changes", login),
            proposed(3, "Say in the settings how long a login lasts", login),
            proposed(4, "Rename maxAge in the three config files", login),
        ],
    );
    let reader = hand(login, &answered, "shop-web", Idle, 6);

    let next = "volee-0.25.1";
    let mut version = mission(
        next,
        "Fixes after 0.25.0",
        "volee",
        true,
        vec![
            done(
                asked(1, "A triple click copies the word", 300),
                "click",
                300,
                200,
                "The word under the pointer is copied, not the line.",
            ),
            doing(
                asked(2, "The tree jumps when a mission closes", 247),
                "jumps",
                12,
            ),
            Action {
                by: Asker::agent("druid", "druid-binds"),
                ..asked(3, "Two birds on one branch", 221)
            },
            Action {
                release: true,
                ..asked(4, "Release 0.25.1", 300)
            },
        ],
    );
    let of = Version {
        repo: "/work/volee".into(),
        number: "0.25.1".to_owned(),
        v: true,
        tests: Some("passed".to_owned()),
        tests_at: Some(minutes(6)),
        changed_at: Some(minutes(9)),
        loose: false,
        tagged_at: None,
        instead: None,
        began_at: None,
        tests_clear: None,
    };
    version.version = Some(VersionCard::of(of, &version.actions));
    let mut jumps = hand("jumps", &version, "volee", Working, 12);
    jumps.changes = Some(changes(4, 84, 12, 2));
    jumps.action = Some(2);

    let several = mission(
        "search-cart",
        "Search inside the cart",
        "shop-api",
        true,
        vec![
            doing(asked(1, "Index the cart lines", 20), "index", 20),
            doing(asked(2, "Draw the search box", 20), "box", 18),
        ],
    );
    let index = hand("index", &several, "shop-api", Working, 20);
    let mut search = hand("box", &several, "shop-web", Idle, 3);
    search.wrote = false;
    dressed(Snapshot {
        agents: vec![
            agent("lead", Place::Lead, None, "shop", "main", Idle, 5),
            fixer,
            reader,
            jumps,
            index,
            search,
        ],
        missions: vec![checkout, answered, version, several],
        updated_at: Some(NOW),
        looks_again: true,
        ..Snapshot::default()
    })
}

/// The mission `cart` under a lead, with a coordinator and `workers` agents of
/// every kind there is to read: with a branch of its own, right on the branch of
/// the mission, waiting, silent, linked by hand since a daemon of before.
#[allow(clippy::too_many_lines)] // One agent of each kind.
pub(crate) fn team(workers: usize, actions: bool) -> Snapshot {
    use AgentState::{Idle, Working};
    use volee_proto::ui::{OnMission, Sent, WaitsForPerson};
    let mut card = mission(
        "cart",
        "Make the cart of 0.27.0 fast on a slow network. At most three workers.",
        "shop-api",
        true,
        Vec::new(),
    );
    card.no_session = false;
    if actions {
        card.actions = vec![
            done(
                asked(1, "Read the products in one query", 50),
                "cart-api",
                50,
                20,
                "One query instead of 41.",
            ),
            asked(2, "Do the same for the page of the orders", 20),
        ];
    }
    let mut above = agent(
        "cart",
        Place::Mission,
        Some("lead"),
        "shop-api",
        "main",
        Idle,
        4,
    );
    above.mission = Some("cart".to_owned());
    above.last_said = Some(
        "The two halves work together. The page of the orders comes next, once cart-tests knows \
         the currency."
            .to_owned(),
    );
    let mut agents = vec![
        agent("lead", Place::Lead, None, "shop", "main", Idle, 5),
        above,
    ];
    let names = [
        "cart-api",
        "cart-web",
        "cart-tests",
        "cart-docs",
        "cart-linked",
        "cart-images",
        "cart-taxes",
        "cart-prices",
    ];
    for name in names.into_iter().take(workers) {
        let branch = "mission/cart";
        let mut worker = agent(
            name,
            Place::Worker,
            Some("cart"),
            "shop-api",
            branch,
            Idle,
            12,
        );
        worker.mission = Some("cart".to_owned());
        worker.launch = Some(format!("launch-{name}"));
        worker.wrote = true;
        worker.on_mission = Some(OnMission::Beside);
        worker.base = Some(branch.to_owned());
        worker.changes = Some(Changes::default());
        match name {
            "cart-api" => {
                worker.state = Some(Working);
                worker.doing = Some("Bash: cd $J/int; export PATH=/opt/bin:$PATH; make".to_owned());
                worker.last_said = Some(
                    "The cart reads its products in one query, which takes 12 ms instead of 480 \
                     on the largest cart we have. The page of the orders still reads them one by \
                     one."
                        .to_owned(),
                );
                worker.delivered = Some(11);
                worker.changes = Some(changes(3, 60, 4, 2));
                worker.drones = vec![
                    subagent("s1", "Explore", "reads the page of the orders", 2, None),
                    subagent("s2", "Explore", "reads the cart", 9, Some(6)),
                ];
            }
            "cart-web" => {
                worker.state = Some(Working);
                worker.doing = Some("SendMessage".to_owned());
                worker.sent = vec![Sent {
                    to: "cart-api".to_owned(),
                    at: minutes(1),
                }];
                worker.on_mission = Some(OnMission::Shared);
                worker.base = Some("main".to_owned());
                worker.changes = Some(changes(90, 3_100, 400, 322));
            }
            "cart-tests" => {
                worker.last_said = Some("The refunds are tested in euros only.".to_owned());
                worker.waits_for_person = Some(WaitsForPerson {
                    since: minutes(3),
                    why: "Which currency do the refunds use?".to_owned(),
                    declared: true,
                });
            }
            "cart-linked" => {
                worker.before_missions = true;
                worker.role_source = Some(volee_proto::roles::RoleSource::Linked);
                worker.on_mission = None;
                worker.base = Some("main".to_owned());
                worker.branch = Some("feat/linked".to_owned());
                worker.changes = Some(changes(2, 20, 1, 1));
            }
            "cart-images" => worker.state = Some(Working),
            _ => {}
        }
        if name == "cart-docs" {
            described(
                &mut worker,
                "Writes the guide of the cart",
                DescribedBy::Model,
            );
        } else {
            described(
                &mut worker,
                &format!("Does its part: {name}"),
                DescribedBy::Model,
            );
        }
        agents.push(worker);
    }
    dressed(Snapshot {
        agents,
        missions: vec![card],
        updated_at: Some(NOW),
        looks_again: true,
        ..Snapshot::default()
    })
}
