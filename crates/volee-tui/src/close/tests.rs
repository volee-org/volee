// Emptiness is what several of these say.
#![allow(clippy::assert_is_empty)]

use volee_core::state::AgentState;

use super::*;

fn agent(session: &str, name: &str, place: Place, dir: &str) -> UiAgent {
    UiAgent {
        session_id: session.to_owned(),
        name: Some(name.to_owned()),
        place,
        mission: Some("m".to_owned()),
        alive: true,
        cwd: PathBuf::from(dir),
        branch: Some(name.to_owned()),
        ..UiAgent::default()
    }
}

fn snapshot(agents: Vec<UiAgent>) -> Snapshot {
    Snapshot {
        agents,
        ..Snapshot::default()
    }
}

fn row(path: &str, branch: &str) -> WorktreeRow {
    WorktreeRow {
        repo: PathBuf::from("/r"),
        repo_name: "r".to_owned(),
        path: PathBuf::from(path),
        branch: Some(branch.to_owned()),
        delivered: Some("merged into main".to_owned()),
        ..WorktreeRow::default()
    }
}

fn main_row() -> WorktreeRow {
    WorktreeRow {
        path: PathBuf::from("/r"),
        main: true,
        kept_because: Some("the main checkout".to_owned()),
        ..row("/r", "main")
    }
}

#[allow(clippy::unnecessary_wraps)] // The shape `plan` takes.
fn pane(session: &str) -> Result<Target, String> {
    Ok(Target::Pane {
        multiplexer: "tmux",
        pid: if session == "w1" { 11 } else { 12 },
    })
}

#[test]
fn a_mission_that_works_is_refused_before_anything_is_planned() {
    let mut busy = agent("w1", "api", Place::Worker, "/r/.wt/api");
    busy.state = Some(AgentState::Working);
    let lines = plan(&snapshot(vec![busy]), "m", None, &[], &|a| {
        pane(&a.session_id)
    })
    .unwrap_err();
    assert_eq!(lines, ["Not closed, nothing changed:", "api is working."]);
}

#[test]
fn a_session_that_ended_since_the_snapshot_is_simply_gone() {
    let worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    let found = plan(&snapshot(vec![worker]), "m", None, &[], &|_| {
        Err("Claude Code no longer lists it: it has ended.".to_owned())
    })
    .unwrap();
    assert!(found.stop.is_empty() && found.untouched.is_empty());
}

#[test]
fn the_caller_and_leads_are_never_stopped() {
    let coordinator = agent("c1", "boss", Place::Mission, "/r");
    let lead = agent("l1", "lead", Place::Lead, "/r");
    let found = plan(
        &snapshot(vec![coordinator, lead]),
        "m",
        Some("c1"),
        &[main_row()],
        &|a| pane(&a.session_id),
    )
    .unwrap();
    assert!(found.stop.is_empty());
    assert_eq!(found.untouched[0].why, "it is the one that asks");
}

#[test]
fn a_worker_in_the_main_checkout_stays_and_moves_under_the_lead() {
    let worker = agent("w1", "api", Place::Worker, "/r");
    let found = plan(&snapshot(vec![worker]), "m", None, &[main_row()], &|a| {
        pane(&a.session_id)
    })
    .unwrap();
    assert!(found.tidy.is_empty());
    assert_eq!(found.under_lead, ["w1"]);
    assert!(found.kept[0].why.contains("main checkout"));
}

#[test]
fn the_report_says_what_was_stopped_tidied_and_kept() {
    let report = Report {
        mission: "m".to_owned(),
        dry_run: true,
        stopped: vec!["api".to_owned()],
        untouched: vec![Note {
            name: "web".to_owned(),
            branch: None,
            why: "volee cannot tell".to_owned(),
        }],
        tidied: vec![Tidy {
            name: "api".to_owned(),
            repo: PathBuf::from("/r"),
            path: PathBuf::from("/r/.wt/api"),
            branch: "api".to_owned(),
        }],
        kept: vec![Note {
            name: "db".to_owned(),
            branch: Some("db".to_owned()),
            why: "uncommitted changes".to_owned(),
        }],
    };
    assert_eq!(
        report.lines(),
        [
            "Would close the mission m.",
            "Would stop: api.",
            "Would remove the worktree of: api (branch api stays).",
            "Kept the worktree of db (branch db): uncommitted changes.",
            "Not touched: web: volee cannot tell",
        ]
    );
    assert_eq!(
        report.line(),
        "stopped api; tidied api; kept db; not touched web"
    );
    assert_eq!(report.json()["kept"][0]["branch"], "db");
}

#[test]
fn finished_agents_are_stopped_and_every_worktree_stays_for_now() {
    let mut worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    worker.finished = true;
    let coordinator = agent("c1", "boss", Place::Mission, "/r");
    let found = plan(
        &snapshot(vec![worker, coordinator]),
        "m",
        None,
        &[main_row(), row("/r/.wt/api", "api")],
        &|a| pane(&a.session_id),
    )
    .unwrap();
    let names: Vec<_> = found.stop.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["api", "boss"]);
    assert!(found.tidy.is_empty());
    assert_eq!(found.kept[0].why, "tidy it from 5 Worktrees");
    assert_eq!(found.under_lead, ["w1"]);
}
