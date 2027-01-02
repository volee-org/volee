//! The invented machine: repositories `api`, `web` and `docs`, a lead, a
//! mission and its two workers, a worker on its own, two sessions nobody
//! launched, a permission, a question and a finished work.

use volee_core::state::AgentState;
use volee_proto::act::{
    ChangedFile, EditorInfo, Finding, JournalLine, ReviewView, Risk, RunIn, Settings, WorkView,
    WorktreeRow,
};
use volee_proto::between::{AgentMessage, AgentMessages, Delivery, Party};
use volee_proto::disk::{Build, DiskView, TreeWeight};
use volee_proto::ui::{
    Changes, DecisionCard, DecisionKind, DescribedBy, Description, Did, Drone, DroneEnd,
    DroneSource, How, MissionCard, Place, Snapshot, Suggestion, UiAgent,
};

use std::collections::BTreeMap;

use crate::launch::{Repo, Setup};

/// The commit of the finished work.
pub(super) const TIP: &str = "8c1f2ab";
const REPOSITORIES: [&str; 3] = ["api", "web", "docs"];
const OBJECTIVE: &str = "Let a customer be refunded from the order page";

pub(super) fn path(repo: &str) -> String {
    format!("/code/{repo}")
}

/// One of the last calls of an agent.
fn did(at: i64, what: &str) -> Did {
    Did {
        at,
        what: what.to_owned(),
        ..Did::default()
    }
}

/// `agent` starts something else, said in words already.
pub(super) fn starts(agent: &mut UiAgent, what: Option<String>, now: i64) {
    agent.did.extend(what.iter().map(|what| did(now, what)));
    agent.doing = what;
}

pub(super) fn launching() -> Setup {
    Setup {
        claude: "claude".to_owned(),
        repos: REPOSITORIES
            .iter()
            .map(|name| Repo {
                name: (*name).to_owned(),
                path: path(name).into(),
            })
            .collect(),
        ..Setup::default()
    }
}

pub(super) fn settings() -> Settings {
    Settings {
        editors: vec![EditorInfo {
            name: "nvim".to_owned(),
            run_in: RunIn::Pane,
        }],
        diff: "delta".to_owned(),
        diff_set: false,
        back: String::new(),
        requests: String::new(),
        animations: true,
    }
}

/// What a session was asked, for its invented screen.
pub(super) fn task_of(session: &str) -> &'static str {
    match session {
        "lead" => "Ship the refunds, and fix the broken links in the docs.",
        "refunds" => OBJECTIVE,
        "refunds-api" => "Add the refunds table and its endpoint.",
        "refunds-web" => "Add the refund button to the order page.",
        "docs-fix" => "Fix the broken links of the getting started page.",
        "search-spike" => "Try a search index on the orders.",
        _ => "What did we decide about the release notes?",
    }
}

/// What each session is for, as the daemon would have written it.
fn about(session: &str) -> Option<Description> {
    let (text, by) = match session {
        "lead" => ("Ships the refunds and tidies the docs", DescribedBy::Model),
        "refunds" => ("Lets customers get their money back", DescribedBy::Model),
        "refunds-api" => ("Adds the refunds table and endpoint", DescribedBy::Model),
        "refunds-web" => ("Adds a refund button to the order page", DescribedBy::Model),
        "docs-fix" => (
            "Fixes broken links in the getting started page",
            DescribedBy::Model,
        ),
        "search-spike" => ("Try a search index on the orders", DescribedBy::Excerpt),
        _ => return None,
    };
    Some(Description {
        text: text.to_owned(),
        by,
    })
}

struct Sketch {
    id: &'static str,
    place: Place,
    parent: Option<&'static str>,
    mission: bool,
    repo: &'static str,
    branch: &'static str,
    state: AgentState,
    minutes: i64,
    context: u8,
    model: &'static str,
}

fn agent(sketch: Sketch, now: i64) -> UiAgent {
    UiAgent {
        session_id: sketch.id.to_owned(),
        name: Some(sketch.id.to_owned()),
        place: sketch.place,
        parent: sketch.parent.map(str::to_owned),
        mission: sketch.mission.then(|| "refunds".to_owned()),
        state: Some(sketch.state),
        since: Some(now - sketch.minutes * 60_000),
        alive: true,
        cwd: path(sketch.repo).into(),
        repo: Some(sketch.repo.to_owned()),
        branch: Some(sketch.branch.to_owned()),
        base: Some("main".to_owned()),
        base_source: Some("remote-default".to_owned()),
        model: Some(sketch.model.to_owned()),
        context_percent: Some(sketch.context),
        description: about(sketch.id),
        ..UiAgent::default()
    }
}

fn changes(files: u32, insertions: u32, deletions: u32, ahead: u32) -> Changes {
    Changes {
        ahead,
        files,
        insertions,
        deletions,
        ..Changes::default()
    }
}

// One machine, described agent by agent.
#[allow(clippy::too_many_lines)]
pub(super) fn snapshot(now: i64) -> Snapshot {
    use AgentState::{Idle, Working};
    let lead = agent(
        Sketch {
            id: "lead",
            place: Place::Lead,
            parent: None,
            mission: false,
            repo: "api",
            branch: "main",
            state: Working,
            minutes: 24,
            context: 31,
            model: "Opus 5.5",
        },
        now,
    );
    let mut lead = lead;
    lead.doing = Some("Waits for the report of the refunds mission".to_owned());
    let mut mission = agent(
        Sketch {
            id: "refunds",
            place: Place::Mission,
            parent: Some("lead"),
            mission: true,
            repo: "api",
            branch: "main",
            state: Working,
            minutes: 17,
            context: 22,
            model: "Sonnet 5.5",
        },
        now,
    );
    mission.objective = Some(OBJECTIVE.to_owned());
    mission.kept = true;
    mission.doing = Some("Reading what the workers reported".to_owned());
    let mut api = agent(
        Sketch {
            id: "refunds-api",
            place: Place::Worker,
            parent: Some("refunds"),
            mission: true,
            repo: "api",
            branch: "refunds-api",
            state: Working,
            minutes: 2,
            context: 48,
            model: "Sonnet 5.5",
        },
        now,
    );
    api.doing = Some("Bash: make migrate".to_owned());
    api.did = vec![
        did(now - 5 * 60_000, "reads refund.rs"),
        did(now - 3 * 60_000, "changes refund.rs"),
        did(now - 60_000, "Apply the new table of refunds"),
    ];
    api.more_ended = 4;
    api.changes = Some(changes(6, 184, 12, 2));
    api.drones = vec![
        Drone {
            id: "s1".to_owned(),
            kind: "Explore".to_owned(),
            task: Some("how orders are paid".to_owned()),
            name: Some("how orders are paid".to_owned()),
            started_at: now - 3 * 60_000,
            ..Drone::default()
        },
        Drone {
            id: "c1".to_owned(),
            kind: "bash".to_owned(),
            task: Some("cargo test --workspace".to_owned()),
            name: Some("Run all the tests".to_owned()),
            source: DroneSource::Command,
            started_at: now - 2 * 60_000,
            ..Drone::default()
        },
        Drone {
            id: "m1".to_owned(),
            kind: "monitor".to_owned(),
            task: Some("watch the migration".to_owned()),
            name: Some("watch the migration".to_owned()),
            source: DroneSource::Monitor,
            started_at: now - 90_000,
            last: Some("applied 0042_refunds".to_owned()),
            ..Drone::default()
        },
        Drone {
            id: "4242".to_owned(),
            kind: "gate.sh".to_owned(),
            name: Some("gate.sh".to_owned()),
            source: DroneSource::Program,
            started_at: now - 40 * 60_000,
            ..Drone::default()
        },
        Drone {
            id: "c2".to_owned(),
            kind: "bash".to_owned(),
            task: Some("npm run lint".to_owned()),
            name: Some("Check the style of the code".to_owned()),
            source: DroneSource::Command,
            started_at: now - 6 * 60_000,
            ended_at: Some(now - 60_000),
            end: DroneEnd::Failed,
            how: Some(How::Failed),
            code: Some(2),
            stays: true,
            last: Some("Background command \"npm run lint\" completed (exit code 2)".to_owned()),
            ..Drone::default()
        },
    ];
    let mut web = agent(
        Sketch {
            id: "refunds-web",
            place: Place::Worker,
            parent: Some("refunds"),
            mission: true,
            repo: "web",
            branch: "refunds-web",
            state: Working,
            minutes: 6,
            context: 27,
            model: "Sonnet 5.5",
        },
        now,
    );
    web.doing = Some("Edit: src/orders/RefundButton.tsx".to_owned());
    web.changes = Some(changes(3, 71, 5, 1));
    let search = agent(
        Sketch {
            id: "search-spike",
            place: Place::Own,
            parent: None,
            mission: false,
            repo: "api",
            branch: "search",
            state: Working,
            minutes: 4,
            context: 18,
            model: "Opus 5.5",
        },
        now,
    );
    let notes = agent(
        Sketch {
            id: "notes",
            place: Place::Own,
            parent: None,
            mission: false,
            repo: "docs",
            branch: "main",
            state: Idle,
            minutes: 52,
            context: 12,
            model: "Haiku 4.5",
        },
        now,
    );
    let (alone, hands): (Vec<_>, Vec<_>) = super::work::missions(now).into_iter().unzip();
    let mut agents = vec![lead, mission, api, web];
    agents.extend(hands);
    agents.extend([search, notes]);
    let mut missions = vec![MissionCard {
        name: "refunds".to_owned(),
        objective: Some(OBJECTIVE.to_owned()),
        ..MissionCard::default()
    }];
    missions.extend(alone);
    missions.extend(closed(now));
    let mut machine = Snapshot {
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
        settings: crate::settings::invented(),
        practice: crate::settings::practice::invented(),
        lead_first: BTreeMap::new(),
        disk_low: None,
        machine: None,
        limit: None,
        unreadable: None,
        revision: 1,
        updated_at: Some(now),
        error: None,
        agents,
        decisions: vec![permission(now), question(now)],
        missions,
    };
    volee_proto::plumage::dress(&mut machine);
    machine
}

fn permission(now: i64) -> DecisionCard {
    DecisionCard {
        id: "permission".to_owned(),
        kind: DecisionKind::Permission,
        session_id: "refunds-api".to_owned(),
        tool_name: "Bash".to_owned(),
        summary: "Bash: make migrate".to_owned(),
        tool_input: serde_json::json!({
            "command": "make migrate",
            "description": "Apply the refunds table to the local database"
        }),
        suggestions: vec![Suggestion {
            index: 0,
            label: "make *".to_owned(),
        }],
        questions: serde_json::Value::Null,
        created_at: now - 2 * 60_000,
        expires_at: 0,
        asked_by: None,
    }
}

fn question(now: i64) -> DecisionCard {
    DecisionCard {
        id: "question".to_owned(),
        kind: DecisionKind::Question,
        session_id: "search-spike".to_owned(),
        tool_name: "AskUserQuestion".to_owned(),
        summary: "Which search index should I try first?".to_owned(),
        tool_input: serde_json::Value::Null,
        suggestions: Vec::new(),
        questions: serde_json::json!([{
            "question": "Which search index should I try first?",
            "header": "Index",
            "multiSelect": false,
            "options": [
                {"label": "The database's own", "description": "Nothing new to run"},
                {"label": "A search server", "description": "Faster, one more service"}
            ]
        }]),
        created_at: now - 4 * 60_000,
        expires_at: 0,
        asked_by: None,
    }
}

fn file(path: &str, insertions: u32, deletions: u32) -> ChangedFile {
    ChangedFile {
        path: path.to_owned(),
        status: "M".to_owned(),
        insertions,
        deletions,
    }
}

fn words(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|&line| line.to_owned()).collect()
}

pub(super) fn works() -> BTreeMap<String, WorkView> {
    let docs = WorkView {
        read_at: 0,
        session_id: "docs-fix".to_owned(),
        branch: Some("docs-fix".to_owned()),
        base: Some("main".to_owned()),
        base_source: Some("remote-default".to_owned()),
        tip: Some(TIP.to_owned()),
        summary: "Fixed the broken links of the getting started page and of the install page."
            .to_owned(),
        plan: words(&[
            "✓ find the dead links",
            "✓ point them at the pages that replaced them",
            "✓ run the link checker",
        ]),
        open_points: words(&["The old blog has no replacement: its link is left as it was."]),
        commits: words(&["8c1f2ab docs: fix the dead links"]),
        files: vec![
            file("guide/getting-started.md", 12, 9),
            file("guide/install.md", 3, 3),
        ],
        tests: "The link checker ran and passed.".to_owned(),
        proof: None,
        risk: Some(Risk {
            level: "low".to_owned(),
            reasons: words(&["only documentation files changed"]),
            computed: "low".to_owned(),
            overridden: false,
        }),
        review: ReviewView {
            status: "none".to_owned(),
            ..ReviewView::default()
        },
        pull_request: None,
        diff_error: None,
        mergeable: true,
    };
    BTreeMap::from([(docs.session_id.clone(), docs)])
}

pub(super) fn review() -> ReviewView {
    ReviewView {
        status: "done".to_owned(),
        model: Some("haiku".to_owned()),
        findings: vec![Finding {
            file: "guide/install.md".to_owned(),
            line: Some(14),
            severity: Some("low".to_owned()),
            summary: "The new link points at the page, not at the section it used to name."
                .to_owned(),
        }],
        message: None,
    }
}

/// What would prepare an invented project.
pub(super) fn proposal(repo: std::path::PathBuf) -> volee_proto::prepare::Proposal {
    let install = vec!["bun install --frozen-lockfile --ignore-scripts".to_owned()];
    let names = |of: &[&str]| of.iter().map(|&name| name.to_owned()).collect();
    volee_proto::prepare::Proposal {
        name: repo
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        repo,
        guessed: install.clone(),
        commands: install,
        settings: names(&["bun.lock", "package.json"]),
        quiet: true,
        full: Some(volee_proto::prepare::WithScripts {
            commands: names(&["bun install --frozen-lockfile"]),
            scripts: vec![volee_proto::prepare::ScriptLine {
                file: "package.json".to_owned(),
                name: "postinstall".to_owned(),
                command: "bun scripts/generate-types.ts".to_owned(),
            }],
            settings: names(&["bun.lock", "package.json", "scripts/generate-types.ts"]),
        }),
        offered: vec![".env.local".to_owned()],
        token: "demo".to_owned(),
        ..volee_proto::prepare::Proposal::default()
    }
}

/// What the invented agents wrote to one another.
pub(super) fn between(now: i64) -> AgentMessages {
    let message = |id: &str, minutes: i64, from: &str, to: &str, mission: bool, text: &str| {
        let party = |name: &str| Party {
            name: name.to_owned(),
            session_id: Some(name.to_owned()),
        };
        AgentMessage {
            id: id.to_owned(),
            at: now - minutes * 60_000,
            from: party(from),
            to: party(to),
            mission: mission.then(|| "refunds".to_owned()),
            text: text.to_owned(),
            state: Delivery::Delivered,
            ..AgentMessage::default()
        }
    };
    let mut messages = vec![
        message(
            "m1",
            22,
            "lead",
            "refunds",
            true,
            "The refund button first, then the API.\n\nKeep the two pull requests apart: the \
             web one can ship behind its flag.",
        ),
        message(
            "m2",
            15,
            "refunds-web",
            "refunds",
            true,
            "The button is there; the call waits for the route.",
        ),
        message(
            "m3",
            12,
            "docs-fix",
            "lead",
            false,
            "docs-fix has finished: +15 −12, one commit on docs-fix.",
        ),
        message(
            "m4",
            6,
            "refunds",
            "refunds-api",
            true,
            "Which status does a partial refund get?",
        ),
        message(
            "m5",
            4,
            "notes",
            "old-notes",
            false,
            "Do you still have the list of pages?",
        ),
    ];
    messages[2].by_volee = true;
    messages[4].state = Delivery::Failed;
    let told = [
        (0, "The refund button first, then the API"),
        (1, "The refund button is there, it waits for the route"),
        (3, "Which status for a partial refund?"),
        (4, "The list of pages"),
    ];
    for (at, summary) in told {
        messages[at].summary = Some(summary.to_owned());
    }
    AgentMessages {
        messages,
        more: false,
        days: 14,
    }
}

/// The missions that are over, for the page History: the newest first.
fn closed(now: i64) -> Vec<MissionCard> {
    use volee_proto::history::{Closed, Done, Link};
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let names = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    let link = |label: &str, path: &str| Link {
        label: label.to_owned(),
        url: Some(format!("https://git.example.org/shop/{path}")),
    };
    let done = |goal: &str, result: &str, by: &str| Done {
        goal: goal.to_owned(),
        result: Some(result.to_owned()),
        by: Some(by.to_owned()),
    };
    let card = |name: &str, days: i64, day: &str, summary: &str, history: Closed| MissionCard {
        name: name.to_owned(),
        objective: Some(summary.to_owned()),
        closed_on: Some(day.to_owned()),
        closed_at: Some(now - days * DAY),
        summary: Some(summary.to_owned()),
        history: Some(history),
        ..MissionCard::default()
    };
    vec![
        card(
            "checkout-2",
            1,
            "yesterday",
            "One page to pay, cards and transfers",
            Closed {
                repos: names(&["web", "api"]),
                version: Some("1.4.0".to_owned()),
                links: vec![
                    link("v1.4.0", "web/releases/tag/v1.4.0"),
                    link("#212", "api/pull/212"),
                ],
                by: names(&["checkout-2", "pay-form", "pay-api"]),
                closed_by: Some("boss".to_owned()),
                report: Some("3 agents stopped, 3 worktrees removed, nothing kept.".to_owned()),
                actions: vec![
                    done(
                        "One page instead of three",
                        "The three steps are one form.",
                        "pay-form",
                    ),
                    done(
                        "Take transfers",
                        "Transfers go through the same call as cards.",
                        "pay-api",
                    ),
                    done(
                        "Release 1.4.0",
                        "Tagged and out, checks green.",
                        "checkout-2",
                    ),
                ],
                left: Vec::new(),
            },
        ),
        card(
            "stock-alerts",
            6,
            "6 days ago",
            "Mail when a product is back",
            Closed {
                repos: names(&["api"]),
                links: vec![link("#198", "api/pull/198")],
                by: names(&["stock-alerts", "mailer"]),
                report: Some("1 agent stopped. Kept: mailer, its work is not in main.".to_owned()),
                actions: vec![done(
                    "Send the mail",
                    "Sent from a queue, once per person.",
                    "mailer",
                )],
                left: names(&["mailer"]),
                ..Closed::default()
            },
        ),
    ]
}

pub(super) fn journal(now: i64) -> Vec<JournalLine> {
    let line =
        |id, minutes: i64, repo: &str, branch: &str, kind: &str, message: &str| JournalLine {
            id,
            at: now - minutes * 60_000,
            repo: path(repo),
            branch: branch.to_owned(),
            kind: kind.to_owned(),
            ok: true,
            automatic: false,
            message: message.to_owned(),
        };
    vec![
        line(
            2,
            26,
            "web",
            "refunds-web",
            "allow",
            "Allowed: Bash: npm test",
        ),
        line(
            1,
            63,
            "api",
            "export-csv",
            "merge",
            "Merged export-csv into main.",
        ),
    ]
}

fn worktree(
    repo: &str,
    branch: &str,
    ahead: u32,
    agent: Option<&str>,
    delivered: Option<&str>,
) -> WorktreeRow {
    let root = path(repo);
    let main = branch == "main";
    WorktreeRow {
        repo: root.clone().into(),
        repo_name: repo.to_owned(),
        path: if main {
            root.into()
        } else {
            format!("{root}/.claude/worktrees/{branch}").into()
        },
        branch: Some(branch.to_owned()),
        base: Some("main".to_owned()),
        base_source: Some("remote-default".to_owned()),
        main,
        ahead,
        dirty: false,
        pull_request: None,
        agents: agent.into_iter().map(str::to_owned).collect(),
        delivered: delivered.map(str::to_owned),
        holds_ignored: false,
        unread: false,
        unproven: None,
        unproven_only: !main && delivered.is_none() && agent.is_none(),
        if_agreed: None,
        taken_by: None,
        mission: match branch {
            _ if branch.starts_with("refunds-") => Some("refunds".to_owned()),
            "docs-fix" => Some(branch.to_owned()),
            _ => branch.strip_prefix("mission/").map(str::to_owned),
        },
        branches: Vec::new(),
        kept_because: match (main, delivered, agent) {
            (true, ..) => Some("it is the main checkout".to_owned()),
            (_, Some(_), None) => None,
            (_, _, Some(_)) => Some("an agent is in it".to_owned()),
            _ => Some("its work is not in main".to_owned()),
        },
    }
}

/// What the worktrees of the demo weigh.
pub(super) fn disk(rows: &[WorktreeRow]) -> DiskView {
    let weight = |row: &WorktreeRow| {
        let build = (!row.main).then(|| Build {
            folder: "target".to_owned(),
            bytes: 1_100_000_000 + 370_000_000 * u64::from(row.ahead),
            capped: false,
        });
        TreeWeight {
            path: row.path.clone(),
            bytes: 90_000_000 + build.as_ref().map_or(0, |build| build.bytes),
            capped: false,
            builds: build.into_iter().collect(),
        }
    };
    DiskView {
        free: Some(212_000_000_000),
        low: false,
        trees: rows.iter().map(weight).collect(),
        weighing: false,
    }
}

pub(super) fn worktrees() -> Vec<WorktreeRow> {
    vec![
        worktree("api", "main", 0, Some("lead"), None),
        worktree("api", "refunds-api", 2, Some("refunds-api"), None),
        worktree("web", "main", 0, None, None),
        worktree("web", "refunds-web", 1, Some("refunds-web"), None),
        worktree("web", "mission/slow-cart", 0, Some("slow-cart"), None),
        worktree("web", "mission/web-1.4.1", 2, Some("web-1.4.1"), None),
        worktree("docs", "main", 0, Some("notes"), None),
        worktree("docs", "docs-fix", 1, Some("docs-fix"), None),
        worktree("docs", "old-links", 0, None, Some("merged into main")),
    ]
}

/// What a command of the demo writes: made up, and the same at each reading.
pub(crate) fn output(now: i64, again: bool) -> volee_proto::output::Output {
    use volee_proto::output::{Line, Output, Place};
    let said = [
        "   Compiling shop-api v0.4.2",
        "    Finished `test` profile in 41.30s",
        "     Running tests/orders.rs",
        "running 18 tests",
        "test orders::a_cart_keeps_its_lines ... ok",
        "test orders::a_coupon_is_used_once ... ok",
        "test orders::an_order_is_paid_once ... ok",
    ];
    let line = |text: &&str| Line {
        text: (*text).to_owned(),
        cut: false,
    };
    Output {
        command: Some("cargo test --locked -- orders".to_owned()),
        lines: if again {
            Vec::new()
        } else {
            said.iter().map(line).collect()
        },
        open: Some(line(&"test orders::a_refund_goes_back_to_the_card ...")),
        wrote_at: Some(now - 2_000),
        next: Some(Place {
            at: 1,
            file: "demo".to_owned(),
            in_line: false,
        }),
        ..Output::default()
    }
}
