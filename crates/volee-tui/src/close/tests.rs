// Emptiness is what several of these say.
#![allow(clippy::assert_is_empty)]

use volee_core::state::AgentState;

use super::programs::{self, Program};
use super::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use volee_git::sensitive::Ignored;

type Find<'a> = &'a dyn Fn(&UiAgent) -> Result<Target, String>;

/// A plan where the worktrees hold nothing that git does not know.
fn plan(
    snapshot: &Snapshot,
    mission: &str,
    caller: Option<&str>,
    rows: &[WorktreeRow],
    find: Find,
) -> Result<Plan, Vec<String>> {
    plan_with(
        snapshot,
        mission,
        caller,
        rows,
        find,
        &|_| Sensitive::default(),
        &[],
    )
}

fn plan_with(
    snapshot: &Snapshot,
    mission: &str,
    caller: Option<&str>,
    rows: &[WorktreeRow],
    find: Find,
    inspect: &dyn Fn(&WorktreeRow) -> Sensitive,
    allow: &[String],
) -> Result<Plan, Vec<String>> {
    let machine = Machine {
        rows,
        find,
        inspect,
    };
    super::plan(snapshot, mission, caller, &machine, allow)
}

fn lab() -> Sensitive {
    Sensitive {
        ignored: vec![Ignored {
            path: "lab/".to_owned(),
            files: 1204,
            bytes: 19_000_000_000,
            capped: false,
        }],
        ..Sensitive::default()
    }
}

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

/// It refuses nothing: what nobody answered ends with the mission, and is said.
#[test]
fn closing_says_how_many_opinions_have_no_answer() {
    let opinion = |id: i64, session: &str| volee_proto::questions::FeedbackCard {
        id,
        session_id: Some(session.to_owned()),
        asked_by: session.to_owned(),
        text: "Do you like it?".to_owned(),
        look: None,
        answers: Vec::new(),
        about: None,
        since: 1,
        lost: None,
        typed: None,
    };
    let agents = vec![
        agent("w1", "api", Place::Worker, "/r/.wt/api"),
        agent("c1", "boss", Place::Mission, "/r"),
    ];
    let mut shown = snapshot(agents);
    let of = |shown: &Snapshot| {
        let rows = [main_row(), row("/r/.wt/api", "api")];
        plan(shown, "m", None, &rows, &|a| pane(&a.session_id)).unwrap()
    };
    assert_eq!(of(&shown).unanswered, 0);
    // The other one is of no agent of this mission.
    shown.opinions = vec![opinion(1, "w1"), opinion(2, "elsewhere")];
    let report = of(&shown).expected();
    assert_eq!(report.lines()[1], "1 opinion asked, not answered.");
    assert!(report.line().starts_with("1 opinion asked, not answered"));
    assert_eq!(report.json()["unanswered"], 1);
    shown.opinions.push(opinion(3, "c1"));
    let lines = of(&shown).expected().lines();
    assert_eq!(lines[1], "2 opinions asked, not answered.");
}

#[test]
fn finished_agents_are_stopped_and_a_delivered_worktree_is_removed() {
    let mut worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    worker.finished = true;
    let coordinator = agent("c1", "boss", Place::Mission, "/r");
    let mut inside = row("/r/.wt/api", "api");
    inside.agents = vec!["api".to_owned()];
    inside.kept_because = Some("api is in it".to_owned());
    let found = plan(
        &snapshot(vec![worker, coordinator]),
        "m",
        None,
        &[main_row(), inside],
        &|a| pane(&a.session_id),
    )
    .unwrap();
    let names: Vec<_> = found.stop.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["api", "boss"]);
    assert_eq!(found.tidy.len(), 1);
    assert_eq!(found.tidy[0].branch, "api");
    assert!(found.kept.is_empty());
    assert!(found.under_lead.is_empty());
}

#[test]
fn a_worktree_whose_work_did_not_land_is_kept_and_its_worker_moves_under_the_lead() {
    let worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    let mut unmerged = row("/r/.wt/api", "api");
    unmerged.delivered = None;
    let found = plan(
        &snapshot(vec![worker]),
        "m",
        None,
        &[main_row(), unmerged],
        &|a| pane(&a.session_id),
    )
    .unwrap();
    assert_eq!(found.stop.len(), 1);
    assert!(found.tidy.is_empty());
    assert_eq!(found.kept.len(), 1);
    assert_eq!(found.kept[0].why, "no proof that its work landed");
    assert_eq!(found.kept[0].branch.as_deref(), Some("api"));
    assert_eq!(found.under_lead, ["w1"]);
}

#[test]
fn a_dirty_or_locked_worktree_is_kept() {
    let a = agent("w1", "a", Place::Worker, "/r/.wt/a");
    let b = agent("w2", "b", Place::Worker, "/r/.wt/b");
    let mut dirty = row("/r/.wt/a", "a");
    dirty.dirty = true;
    let mut locked = row("/r/.wt/b", "b");
    locked.kept_because = Some("locked by someone else".to_owned());
    let found = plan(
        &snapshot(vec![a, b]),
        "m",
        None,
        &[main_row(), dirty, locked],
        &|a| pane(&a.session_id),
    )
    .unwrap();
    let why: Vec<_> = found.kept.iter().map(|n| n.why.as_str()).collect();
    assert_eq!(why, ["uncommitted changes", "locked by someone else"]);
    assert!(found.tidy.is_empty());
}

#[test]
fn an_agent_volee_cannot_place_is_not_touched_and_its_worktree_stays() {
    let worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    let mut inside = row("/r/.wt/api", "api");
    inside.agents = vec!["api".to_owned()];
    let found = plan(
        &snapshot(vec![worker]),
        "m",
        None,
        &[main_row(), inside],
        &|_| Err("volee cannot tell for sure which pane it runs in.".to_owned()),
    )
    .unwrap();
    assert!(found.stop.is_empty());
    assert_eq!(found.untouched.len(), 1);
    assert_eq!(found.untouched[0].name, "api");
    assert_eq!(found.kept[0].why, "api is in it");
    assert_eq!(found.under_lead, ["w1"]);
}

/// An agent that was handed over to another mission while it sits in the
/// folder of this one (ADR 0085): closing this mission stops nobody of the
/// other one, so its folder and its branch stay, and the plan says who is in it.
#[test]
fn the_folder_of_the_mission_stays_while_an_agent_of_another_mission_is_in_it() {
    let mut coordinator = agent("c1", "boss", Place::Mission, "/r");
    coordinator.finished = true;
    let mut handed = agent("w1", "web", Place::Worker, "/r/.wt/m");
    handed.mission = Some("n".to_owned());
    let mut folder = row("/r/.wt/m", "mission/m");
    folder.mission = Some("m".to_owned());
    folder.agents = vec!["web".to_owned()];
    folder.kept_because = Some("web is in it".to_owned());
    let found = plan(
        &snapshot(vec![coordinator, handed]),
        "m",
        None,
        &[main_row(), folder.clone()],
        &|a| pane(&a.session_id),
    )
    .unwrap();
    let stopped: Vec<_> = found.stop.iter().map(|s| s.session.as_str()).collect();
    assert_eq!(stopped, ["c1"]);
    let why: Vec<_> = found.kept.iter().map(|n| n.why.as_str()).collect();
    assert_eq!(why, ["web is in it"]);
    assert!(found.tidy.is_empty());
    // Once it left the folder, the same plan removes it.
    folder.agents.clear();
    folder.kept_because = None;
    let rows = [main_row(), folder];
    let gone = snapshot(vec![agent("c1", "boss", Place::Mission, "/r")]);
    let found = plan(&gone, "m", None, &rows, &|a| pane(&a.session_id)).unwrap();
    assert!(found.kept.is_empty());
    assert_eq!(found.tidy.len(), 1);
}

#[test]
fn a_session_that_ended_since_the_snapshot_is_simply_gone() {
    let worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    // The daemon still says so for a moment, right after a first close.
    let mut inside = row("/r/.wt/api", "api");
    inside.agents = vec!["api".to_owned()];
    inside.kept_because = Some("api is in it".to_owned());
    let found = plan(
        &snapshot(vec![worker]),
        "m",
        None,
        &[main_row(), inside],
        &|_| Err("Claude Code no longer lists it: it has ended.".to_owned()),
    )
    .unwrap();
    assert!(found.stop.is_empty() && found.untouched.is_empty());
    assert!(found.kept.is_empty(), "{:?}", found.kept);
    assert_eq!(found.tidy.len(), 1);
    assert_eq!(found.sessions, ["w1"]);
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

/// The person opened the repository through a link: git names the worktrees by their
/// real path, and the mission is closed as it would be without the link.
#[test]
fn a_repository_opened_through_a_link_forgets_no_worktree() {
    let mut left = row("/r/.wt/web", "web");
    left.delivered = None;
    let rows = [main_row(), row("/r/.wt/api", "api"), left];
    let of = |agents: Vec<UiAgent>| {
        let find = |a: &UiAgent| pane(&a.session_id);
        plan(&snapshot(agents), "m", None, &rows, &find).unwrap()
    };
    let at = |session: &str, name: &str| {
        let there = format!("/r/.wt/{name}");
        agent(session, name, Place::Worker, &there)
    };
    let linked = |session: &str, name: &str| UiAgent {
        cwd: format!("/link/.wt/{name}").into(),
        real_folder: Some(format!("/r/.wt/{name}").into()),
        ..at(session, name)
    };
    let found = of(vec![linked("w1", "api"), linked("w2", "web")]);
    let expected = of(vec![at("w1", "api"), at("w2", "web")]);
    assert_eq!(found.tidy, expected.tidy);
    assert_eq!(found.kept, expected.kept);
    assert_eq!(found.places, expected.places);
    assert_eq!(found.tidy[0].name, "api");
    assert_eq!(found.kept[0].name, "web");
}

/// Seen for real with 0.24.0: after a `cd`, closing the mission removed the
/// person's own worktree in the name of the worker, and never said the work.
#[test]
fn a_worktree_where_only_the_last_command_was_is_never_removed() {
    let mut work = row("/r/.wt/api", "api");
    work.delivered = None;
    let rows = [main_row(), work, row("/r/.wt/mine", "mine")];
    let of = |worker: UiAgent, rows: &[WorktreeRow]| {
        plan(&snapshot(vec![worker]), "m", None, rows, &|a| {
            pane(&a.session_id)
        })
        .unwrap()
    };
    // The main checkout, another worktree, a folder that is gone.
    for last in [
        "/r",
        "/r/.wt/mine",
        "/r/.wt/mine/src",
        "/r/.wt/gone",
        "/tmp",
    ] {
        for alive in [true, false] {
            let mut worker = agent("w1", "api", Place::Worker, last);
            worker.alive = alive;
            worker.worked_in = Some(PathBuf::from("/r/.wt/api"));
            let found = of(worker, &rows);
            assert!(found.tidy.is_empty(), "{last}: {found:?}");
            assert_eq!(found.kept.len(), 1, "{last}: {found:?}");
            assert_eq!(found.kept[0].branch.as_deref(), Some("api"));
            assert!(found.kept[0].why.contains("no proof"), "{found:?}");
            assert!(found.kept[0].open.is_some(), "it can be decided of");
            assert_eq!(found.places, [PathBuf::from("/r/.wt/api")]);
            assert_eq!(found.under_lead, ["w1"]);
        }
    }
    // Nothing else says where it worked: kept, said, and not to decide of.
    let mut lost = agent("w1", "api", Place::Worker, "/r/.wt/mine");
    lost.place_guessed = true;
    let found = of(lost.clone(), &rows);
    assert!(
        found.tidy.is_empty() && found.places.is_empty(),
        "{found:?}"
    );
    assert_eq!(found.kept.len(), 1);
    assert!(found.kept[0].why.contains("not sure"), "{found:?}");
    assert!(found.kept[0].open.is_none());
    assert_eq!(found.under_lead, ["w1"]);
    // Nobody asks about what a coordinator looked at.
    let looked = UiAgent {
        place: Place::Mission,
        ..lost.clone()
    };
    let found = of(looked, &rows);
    assert!(found.tidy.is_empty() && found.kept.is_empty(), "{found:?}");
    // The worktree volee made for the mission is known by itself.
    let mut made = row("/r/.wt/mine", "mine");
    made.mission = Some("m".to_owned());
    assert_eq!(of(lost, &[main_row(), made]).tidy.len(), 1);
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
fn nothing_is_said_kept_of_a_worker_that_was_released() {
    // Its worktree is gone: git lists it no more.
    let folder = "/r/.claude/worktrees/api";
    let mut worker = agent("w1", "api", Place::Worker, folder);
    worker.alive = false;
    let found = plan(&snapshot(vec![worker]), "m", None, &[main_row()], &|a| {
        pane(&a.session_id)
    })
    .unwrap();
    assert!(found.kept.is_empty(), "{:?}", found.kept);
    assert!(found.under_lead.is_empty(), "{:?}", found.under_lead);
}

#[test]
fn the_report_says_what_was_stopped_tidied_and_kept() {
    let report = Report {
        undone: Vec::new(),
        unanswered: 0,
        mission: "m".to_owned(),
        called: None,
        dry_run: true,
        resumed: false,
        decided: Vec::new(),
        stopped: vec!["api".to_owned()],
        untouched: vec![Note {
            name: "web".to_owned(),
            branch: None,
            why: "volee cannot tell".to_owned(),
            ..Note::default()
        }],
        tidied: vec![Tidy {
            name: "api".to_owned(),
            repo: PathBuf::from("/r"),
            path: PathBuf::from("/r/.wt/api"),
            branch: "api".to_owned(),
            branches: Vec::new(),
            consented: false,
        }],
        kept: vec![Note {
            name: "db".to_owned(),
            branch: Some("db".to_owned()),
            why: "uncommitted changes".to_owned(),
            ..Note::default()
        }],
        frozen: Vec::new(),
        ended: Vec::new(),
        left: Vec::new(),
        unknown: Vec::new(),
        adrift: false,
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
fn the_report_says_which_branches_go_and_how_to_bring_one_back() {
    let worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    let mut api = row("/r/.wt/api", "feat/api");
    let fate = |name: &str, goes, why: &str| BranchFate {
        name: name.to_owned(),
        tip: "1a2b".to_owned(),
        goes,
        why: why.to_owned(),
    };
    api.branches = vec![
        fate("feat/api", false, "volee has no record that it created it"),
        fate("worktree-api", true, "merged into main"),
    ];
    let found = plan(
        &snapshot(vec![worker]),
        "m",
        None,
        &[main_row(), api],
        &|a| pane(&a.session_id),
    )
    .unwrap();
    let mut report = found.expected();
    assert_eq!(
        report.lines()[2..],
        [
            "Would remove the worktree of: api.",
            "Keeps the branch feat/api: volee has no record that it created it.",
            "Would delete the local branch worktree-api: merged into main.",
        ]
    );
    assert_eq!(report.json()["tidied"][0]["branches"][1]["goes"], true);
    report.dry_run = false;
    assert_eq!(
        report.lines()[4],
        "Deleted the local branch worktree-api: merged into main. \
         To bring it back: git branch worktree-api 1a2b"
    );
    assert_eq!(
        report.line(),
        "stopped api; tidied api; deleted the branches worktree-api"
    );
}

#[test]
fn a_close_that_fails_still_says_what_it_removed_and_how_to_bring_it_back() {
    let report = Report {
        mission: "m".to_owned(),
        tidied: vec![Tidy {
            name: "api".to_owned(),
            branches: vec![BranchFate {
                name: "worktree-api".to_owned(),
                tip: "1a2b".to_owned(),
                goes: true,
                why: "merged into main".to_owned(),
            }],
            ..Tidy::default()
        }],
        ..Report::default()
    };
    assert_eq!(
        report.unfinished("the daemon is gone"),
        "Done before the close failed:\n\
         Removed the worktree of: api.\n\
         Deleted the local branch worktree-api: merged into main. \
         To bring it back: git branch worktree-api 1a2b\n\
         The close is not finished: the daemon is gone\n\
         Close it again to take up the rest."
    );
    assert_eq!(Report::default().unfinished("no"), "no");
    // The refusal of the daemon says that nothing changed: it does not know better.
    let refused = "Not closed, nothing changed:\nweb is working.";
    let said = report.unfinished(refused);
    assert!(!said.contains("nothing changed"), "{said}");
    assert!(
        said.contains("The close is not finished: web is working."),
        "{said}"
    );
    // Nothing was done, though a worktree was to stay: nothing is said to be.
    let note = |name: &str, why: &str| Note {
        name: name.to_owned(),
        why: why.to_owned(),
        ..Note::default()
    };
    let idle = Report {
        kept: vec![note("api", "it holds changes")],
        untouched: vec![note("db", "it is the one that asks")],
        ..Report::default()
    };
    assert_eq!(
        idle.unfinished(refused),
        format!("{refused}\nNot touched: db: it is the one that asks")
    );
}

#[test]
fn closing_again_takes_up_what_the_first_close_left() {
    let mut left = agent("w1", "api", Place::Worker, "/r/.wt/api");
    (left.mission, left.left_by) = (None, Some("m".to_owned()));
    left.alive = false;
    // Its worktree went since: nothing of it is left, and nothing is said.
    let mut gone = agent("w2", "web", Place::Worker, "/r");
    (gone.mission, gone.left_by) = (None, Some("m".to_owned()));
    gone.alive = false;
    let mut snap = snapshot(vec![left, gone]);
    let rows = [main_row(), row("/r/.wt/api", "api")];
    let find: Find = &|_| unreachable!("nobody is alive");
    let found = plan(&snap, "m", None, &rows, find).unwrap();
    assert!(found.resumed);
    assert_eq!(found.tidy.len(), 1);
    assert!(found.kept.is_empty() && found.under_lead.is_empty());
    assert_eq!(
        found.expected().lines()[0],
        "The mission m is already closed: this takes up what it left."
    );
    // Still not landed: it stays for a third time.
    let mut unmerged = row("/r/.wt/api", "api");
    unmerged.delivered = None;
    let still = plan(&snap, "m", None, &[main_row(), unmerged], find).unwrap();
    assert_eq!(still.under_lead, ["w1"]);
    // An open mission of the same name comes first.
    snap.agents
        .push(agent("w3", "db", Place::Worker, "/r/.wt/db"));
    let open = plan(&snap, "m", None, &rows, &|a| pane(&a.session_id)).unwrap();
    assert!(!open.resumed && open.tidy.is_empty());
    assert_eq!(open.stop.len(), 1);
}

#[test]
fn a_closed_mission_that_left_nothing_says_so_and_asks_the_daemon_nothing() {
    let mut snap = snapshot(vec![]);
    snap.missions.push(volee_proto::ui::MissionCard {
        name: "m".to_owned(),
        closed_on: Some("2026-12-20".to_owned()),
        ..Default::default()
    });
    let found = plan(&snap, "m", None, &[], &|_| Err(String::new())).unwrap();
    let reach = Reach {
        socket: PathBuf::from("/nonexistent.sock"),
        home: PathBuf::from("/nonexistent"),
        claude: "/nonexistent/claude".to_owned(),
        env: std::collections::BTreeMap::default(),
        machine: programs::read_machine,
    };
    let said = std::sync::Mutex::new(Vec::new());
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    let report = run(&found, &Closing::default(), &reach, &say).unwrap();
    assert_eq!(
        report.lines(),
        ["The mission m is already closed, and it left nothing to tidy."]
    );
    assert!(said.lock().unwrap().is_empty());
}

#[test]
fn every_agent_is_stopped_and_each_one_is_said_even_when_the_daemon_fails() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    fake_daemon(&dir.path().join("none.sock"), |method, _| {
        Some(at_rest(method))
    });
    // Lists three background sessions, refuses to stop the last one.
    let claude = dir.path().join("claude");
    let session = |n: u32| format!(r#"{{"sessionId":"w{n}","kind":"background","id":"id{n}"}}"#);
    let listing = [1, 2, 3].map(session).join(",");
    fs::write(
        &claude,
        format!(
            "#!/bin/sh\n[ \"$1\" = agents ] && {{ echo '[{listing}]'; exit 0; }}\n\
             [ \"$2\" = id3 ] && {{ echo no >&2; exit 1; }}\nexit 0\n"
        ),
    )
    .unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let reach = Reach {
        socket: dir.path().join("none.sock"),
        home: dir.path().to_owned(),
        claude: claude.to_string_lossy().into_owned(),
        env: std::collections::BTreeMap::default(),
        machine: programs::read_machine,
    };
    let stop = |n: u32, name: &str| Stop {
        name: name.to_owned(),
        session: format!("w{n}"),
        target: Target::Background {
            id: format!("id{n}"),
            pid: None,
        },
        cwd: dir.path().to_owned(),
    };
    let found = Plan {
        mission: "m".to_owned(),
        stop: vec![stop(1, "api"), stop(2, "web"), stop(3, "db")],
        ..Plan::default()
    };
    let said = std::sync::Mutex::new(Vec::new());
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    let why = run(&found, &Closing::default(), &reach, &say).unwrap_err();
    // What was done comes first, whole, then the error.
    let lines: Vec<&str> = why.lines().collect();
    assert_eq!(lines[0], "Done before the close failed:");
    assert_eq!(lines[1], "Stopped: api, web.");
    assert!(lines[2].starts_with("Not touched: db: "), "{why}");
    let failed = lines.len() - 2;
    assert!(
        lines[failed].starts_with("The close is not finished: "),
        "{why}"
    );
    assert_eq!(lines[failed + 1], "Close it again to take up the rest.");
    let mut said = said.into_inner().unwrap();
    assert_eq!(said.remove(0), "Stopping api, web, db...");
    said.sort();
    assert!(said[0].starts_with("Not stopped: db: "), "{said:?}");
    assert_eq!(said[1..], ["Stopped api.", "Stopped web."]);
}

#[test]
fn the_daemon_knows_a_mission_closes_before_an_agent_stops_and_when_it_failed() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (claude, stops) = (dir.path().join("claude"), dir.path().join("stops"));
    fs::write(
        &claude,
        format!(
            "#!/bin/sh\n[ \"$1\" = agents ] && {{ echo '[{{\"sessionId\":\"w1\",\"kind\":\
             \"background\",\"id\":\"id1\"}}]'; exit 0; }}\necho $1 $2 >> '{}'\n",
            stops.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let reach = Reach {
        claude: claude.to_string_lossy().into_owned(),
        machine: programs::read_machine,
        ..reach_of(dir.path())
    };
    // A daemon that refuses to record the close.
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = std::sync::Arc::clone(&asked);
    fake_daemon(&reach.socket, move |method, params| {
        if method == "records.ending" {
            log.lock().unwrap().push((params.clone(), stops.exists()));
            return Some(Ok(json!({})));
        }
        Some(at_rest(method))
    });
    let found = Plan {
        leaves: vec!["w2".to_owned()],
        mission: "m".to_owned(),
        stop: vec![Stop {
            name: "api".to_owned(),
            session: "w1".to_owned(),
            target: Target::Background {
                id: "id1".to_owned(),
                pid: None,
            },
            cwd: dir.path().to_owned(),
        }],
        ..Plan::default()
    };
    run(&found, &Closing::default(), &reach, &|_| {}).unwrap_err();
    let asked = asked.lock().unwrap();
    let (first, stopped) = asked.first().unwrap();
    assert_eq!(
        *first,
        serde_json::json!({"sessions": ["w1"], "mission": "m", "leaves": ["w2"], "ends": true})
    );
    assert!(!stopped, "said before anything is stopped");
    let (last, stopped) = asked.last().unwrap();
    assert_eq!(*last, serde_json::json!({"mission": "m", "ends": false}));
    assert!(stopped, "api was stopped");
}

#[test]
fn a_close_the_daemon_refuses_stops_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let calls = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = std::sync::Arc::clone(&calls);
    let reach = reach_of(dir.path());
    fake_daemon(&reach.socket, move |method, _| {
        log.lock().unwrap().push(method.to_owned());
        if method == "records.ending" {
            return Some(Err("refused: m is a coordinator".to_owned()));
        }
        Some(at_rest(method))
    });
    let found = Plan {
        mission: "m".to_owned(),
        stop: vec![Stop {
            name: "api".to_owned(),
            session: "w1".to_owned(),
            target: Target::Background {
                id: "id1".to_owned(),
                pid: None,
            },
            cwd: dir.path().to_owned(),
        }],
        ..Plan::default()
    };
    let said = std::sync::Mutex::new(Vec::new());
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    assert_eq!(
        run(&found, &Closing::default(), &reach, &say).unwrap_err(),
        "Not closed, nothing changed: refused: m is a coordinator"
    );
    assert!(said.into_inner().unwrap().is_empty());
    assert!(
        !calls
            .lock()
            .unwrap()
            .contains(&"records.close_mission".to_owned())
    );
}

/// A shell that plays the agent, with a program under it that outlives it.
struct Outliving(std::process::Child);

impl Drop for Outliving {
    fn drop(&mut self) {
        // The program first: it is found by its parent.
        std::process::Command::new("pkill")
            .args(["-P", &self.0.id().to_string()])
            .status()
            .ok();
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

#[test]
fn what_an_agent_left_is_stopped_even_with_a_worktree_kept_but_not_with_an_agent_left() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    fake_daemon(&dir.path().join("none.sock"), |method, _| {
        Some(at_rest(method))
    });
    let claude = dir.path().join("claude");
    // It cannot stop the session `id2`.
    fs::write(
        &claude,
        "#!/bin/sh\n[ \"$1\" = agents ] && { echo '[{\"sessionId\":\"w1\",\"kind\":\"background\",\
         \"id\":\"id1\"},{\"sessionId\":\"w2\",\"kind\":\"background\",\"id\":\"id2\"}]'; exit 0; }\n\
         [ \"$2\" = id2 ] && exit 1\nexit 0\n",
    )
    .unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let reach = Reach {
        socket: dir.path().join("none.sock"),
        home: dir.path().to_owned(),
        claude: claude.to_string_lossy().into_owned(),
        env: std::collections::BTreeMap::default(),
        machine: programs::read_machine,
    };
    let agent = Outliving(
        std::process::Command::new("sh")
            .args(["-c", "sleep 60 & wait"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap(),
    );
    let stop = |n: u32, name: &str| Stop {
        name: name.to_owned(),
        session: format!("w{n}"),
        target: Target::Background {
            id: format!("id{n}"),
            pid: None,
        },
        cwd: dir.path().to_owned(),
    };
    let mut found = Plan {
        mission: "m".to_owned(),
        stop: vec![stop(1, "api"), stop(2, "web")],
        roots: vec![agent.0.id()],
        // The worktree of api stays: that says nothing of what it runs.
        under_lead: vec!["w1".to_owned()],
        ..Plan::default()
    };
    for _ in 0..50 {
        found.programs =
            programs::collect(&found.ties(Vec::new()), programs::read_machine).unwrap();
        if !found.programs.is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let pid = found.programs[0].pid;
    let close = |plan: &Plan| run(plan, &Closing::default(), &reach, &|_| {}).unwrap_err();
    let why = close(&found);
    assert!(
        why.contains("an agent of the mission still runs: nothing was done"),
        "{why}"
    );
    assert!(end::alive(pid).unwrap());
    found.stop.pop();
    let why = close(&found);
    assert!(
        why.contains(&format!(
            "Stopped a program the mission had left: sleep (pid {pid}"
        )),
        "{why}"
    );
    assert_eq!(
        programs::survivors(&found.programs, &programs::read_machine().unwrap()),
        []
    );
}

#[test]
fn a_clean_looking_worktree_with_a_precious_ignored_lab_is_kept_and_announced() {
    let worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    let found = plan_with(
        &snapshot(vec![worker]),
        "m",
        None,
        &[main_row(), row("/r/.wt/api", "api")],
        &|a| pane(&a.session_id),
        &|_| lab(),
        &[],
    )
    .unwrap();
    assert!(found.tidy.is_empty(), "yes to the close is not consent");
    assert_eq!(found.kept.len(), 1);
    assert_eq!(
        found.kept[0].why,
        "it holds files git ignores and nothing else keeps, which removing it would lose: \
         lab/ (1204 files, 19.0 GB)"
    );
    assert_eq!(found.kept[0].consent.as_deref(), Some("api"));
    assert_eq!(found.under_lead, ["w1"]);
    let lines = found.expected().lines();
    assert!(
        lines
            .iter()
            .any(|l| l.contains("lab/ (1204 files, 19.0 GB)"))
    );
    assert!(
        lines
            .iter()
            .any(|l| l.ends_with("mission close m --remove api"))
    );
}

#[test]
fn only_naming_the_worktree_lets_its_ignored_files_go() {
    let worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    for word in ["api", "w1-not-a-name"] {
        let found = plan_with(
            &snapshot(vec![worker.clone()]),
            "m",
            None,
            &[main_row(), row("/r/.wt/api", "api")],
            &|a| pane(&a.session_id),
            &|_| lab(),
            &[word.to_owned()],
        )
        .unwrap();
        let named = word == "api";
        assert_eq!(found.tidy.len(), usize::from(named), "{word}");
        assert!(found.tidy.first().is_none_or(|t| t.consented));
        assert_eq!(found.kept.len(), usize::from(!named), "{word}");
    }
}

#[test]
fn what_blocks_a_worktree_is_said_with_how_many_and_where() {
    let worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    let mut dirty = row("/r/.wt/api", "api");
    dirty.dirty = true;
    let found = plan_with(
        &snapshot(vec![worker.clone()]),
        "m",
        None,
        &[main_row(), dirty],
        &|a| pane(&a.session_id),
        &|_| Sensitive {
            modified: 2,
            untracked: vec!["notes.md".to_owned()],
            untracked_total: 1,
            ..Sensitive::default()
        },
        &[],
    )
    .unwrap();
    assert_eq!(
        found.kept[0].why,
        "uncommitted changes: 2 modified, 1 untracked (notes.md)"
    );
    let mut unmerged = row("/r/.wt/api", "api");
    unmerged.delivered = None;
    let found = plan_with(
        &snapshot(vec![worker]),
        "m",
        None,
        &[main_row(), unmerged],
        &|a| pane(&a.session_id),
        &|_| Sensitive {
            ahead: 3,
            ..Sensitive::default()
        },
        &[],
    )
    .unwrap();
    assert_eq!(
        found.kept[0].why,
        "no proof that its work landed: 3 commits the base does not have"
    );
}

#[test]
fn a_lab_that_appears_after_the_plan_stops_the_removal() {
    let tidy = Tidy {
        name: "api".to_owned(),
        repo: PathBuf::from("/r"),
        path: PathBuf::from("/r/.wt/api"),
        branch: "api".to_owned(),
        branches: Vec::new(),
        consented: false,
    };
    assert_eq!(guard(&tidy, &Sensitive::default()), None);
    let held = guard(&tidy, &lab()).unwrap();
    assert!(held.why.contains("lab/ (1204 files"));
    assert_eq!(held.consent.as_deref(), Some("api"));
    // Named by the person, it goes.
    let agreed = Tidy {
        consented: true,
        ..tidy
    };
    assert_eq!(guard(&agreed, &lab()), None);
}

#[test]
fn a_real_worktree_with_an_ignored_lab_is_read_and_kept_by_the_plan() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let main = root.join("repo");
    fs::create_dir(&main).unwrap();
    let git = |dir: &Path, args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    git(&main, &["init", "-q", "-b", "main"]);
    fs::write(main.join(".gitignore"), "target/\nlab/\nout/\n").unwrap();
    git(&main, &["add", "."]);
    git(&main, &["commit", "-q", "-m", "root"]);
    let wt = root.join("wt-api");
    git(
        &main,
        &["worktree", "add", "-q", "-b", "api", wt.to_str().unwrap()],
    );
    // Clean to git; a build output, a lab, and an `out/` filled by hand, all ignored.
    fs::create_dir_all(wt.join("target")).unwrap();
    fs::write(wt.join("target/CACHEDIR.TAG"), "build").unwrap();
    fs::create_dir_all(wt.join("out")).unwrap();
    fs::write(wt.join("out/notes.md"), "notes").unwrap();
    fs::create_dir_all(wt.join("lab")).unwrap();
    fs::write(wt.join("lab/results.db"), vec![1u8; 2048]).unwrap();
    let mut api = row(wt.to_str().unwrap(), "api");
    api.repo = main.clone();
    api.base = Some("main".to_owned());
    // Proven delivered (an empty branch is part of its base): only the lab keeps it.
    let worker = agent("w1", "api", Place::Worker, wt.to_str().unwrap());
    let inspect = |row: &WorktreeRow| sensitive::inspect(&row.path, row.base.as_deref());
    let rows = [main_row(), api];
    let machine = Machine {
        rows: &rows,
        find: &|a| pane(&a.session_id),
        inspect: &inspect,
    };
    let kept = super::plan(&snapshot(vec![worker.clone()]), "m", None, &machine, &[]).unwrap();
    assert!(kept.tidy.is_empty());
    assert_eq!(
        kept.kept[0].why,
        "it holds files git ignores and nothing else keeps, which removing it would lose: \
         lab/ (1 file, 2.0 KB), out/ (1 file, 5 B)"
    );
    // Named, it is let go.
    let agreed = super::plan(
        &snapshot(vec![worker]),
        "m",
        None,
        &machine,
        &["wt-api".to_owned()],
    )
    .unwrap();
    assert_eq!(agreed.tidy.len(), 1);
    assert!(agreed.tidy[0].consented);
}

/// What could not be read is known to nobody: no yes covers it.
#[test]
fn a_folder_that_was_not_read_keeps_the_worktree_and_offers_nothing() {
    let shut = Sensitive {
        closed: vec!["lab/".to_owned()],
        ..Sensitive::default()
    };
    let worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    let rows = [main_row(), row("/r/.wt/api", "api")];
    let allow = ["api".to_owned()];
    let plan = plan_with(
        &snapshot(vec![worker]),
        "m",
        None,
        &rows,
        &|a| pane(&a.session_id),
        &|_| shut.clone(),
        &allow,
    )
    .unwrap();
    assert!(plan.tidy.is_empty());
    assert!(plan.kept[0].why.contains("could not read lab/"));
    assert_eq!(plan.kept[0].consent, None);
    let tidy = Tidy {
        name: "api".to_owned(),
        repo: "/r".into(),
        path: "/r/.wt/api".into(),
        branch: "api".to_owned(),
        ..Tidy::default()
    };
    assert_eq!(guard(&tidy, &shut).unwrap().consent, None);
}

fn frozen_snapshot() -> Snapshot {
    // The coordinator is listed as working but its last hook is a stop; the
    // worker finished.
    let mut coordinator = agent("c1", "coord", Place::Mission, "/r");
    coordinator.state = Some(AgentState::Working);
    coordinator.stopped_last = true;
    let mut worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
    worker.state = Some(AgentState::Done);
    snapshot(vec![coordinator, worker])
}

#[test]
fn a_coordinator_that_ended_its_turn_needs_the_confirmation() {
    let snap = frozen_snapshot();
    let found = plan(
        &snap,
        "m",
        None,
        &[main_row(), row("/r/.wt/api", "api")],
        &|a| pane(&a.session_id),
    )
    .unwrap();
    assert_eq!(found.frozen, ["coord"]);
    // The dry run says so, and names how to go on.
    let lines = found.expected().lines();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("Needs your confirmation: coord is listed as working"))
    );
    assert!(lines.iter().any(|l| l.contains("--frozen")));
    // Without the confirmation `run` refuses before touching anything, and
    // names the option.
    let reach = Reach {
        socket: PathBuf::from("/nonexistent.sock"),
        home: PathBuf::from("/nonexistent"),
        claude: "/nonexistent/claude".to_owned(),
        env: std::collections::BTreeMap::default(),
        machine: programs::read_machine,
    };
    let refused = run(&found, &Closing::default(), &reach, &|_| {}).unwrap_err();
    assert!(refused.starts_with("Not closed, nothing changed:"));
    assert!(refused.contains("mission close m --frozen"));
}

#[test]
fn what_was_asked_and_is_not_done_is_dropped_only_by_its_number() {
    use volee_proto::work::{Action, Origin, Step};
    let mut snap = snapshot(vec![agent("w1", "api", Place::Worker, "/r/.wt/api")]);
    let action = |id, goal: &str, origin| Action {
        id,
        goal: goal.to_owned(),
        origin,
        ..Action::default()
    };
    snap.missions = vec![volee_proto::ui::MissionCard {
        name: "m".to_owned(),
        actions: vec![
            action(2, "Fix the tax", Origin::Asked),
            action(3, "Write the guide", Origin::Proposed),
        ],
        ..volee_proto::ui::MissionCard::default()
    }];
    let rows = [main_row(), row("/r/.wt/api", "api")];
    let found = plan(&snap, "m", None, &rows, &|a| pane(&a.session_id)).unwrap();
    let lines = found.expected().lines().join("\n");
    let asks = "Needs your confirmation: Action 2, asked by the person, not started: Fix the tax";
    assert!(lines.contains(asks), "{lines}");
    assert!(!lines.contains("guide"), "{lines}");
    // Nobody knows what came of one with no result, and volee says no more.
    snap.missions[0].actions[0].state = Step::Doing;
    let found = plan(&snap, "m", None, &rows, &|a| pane(&a.session_id)).unwrap();
    let said = "Action 2, asked by the person, no result given: Fix the tax";
    assert!(found.expected().line().starts_with(said));
}

#[test]
fn work_proved_by_a_hook_blocks_even_with_the_confirmation() {
    for (hook_after_stop, subagent) in [(false, true), (true, false)] {
        let mut snap = frozen_snapshot();
        let coordinator = &mut snap.agents[0];
        coordinator.stopped_last = !hook_after_stop;
        if subagent {
            coordinator.drones.push(volee_proto::ui::Drone {
                started_at: 1,
                ended_at: None,
                ..Default::default()
            });
        }
        let refused = plan(&snap, "m", None, &[], &|a| pane(&a.session_id)).unwrap_err();
        assert!(refused[1].contains("coord"), "{refused:?}");
    }
}

fn left_sleep() -> Program {
    Program {
        pid: 4242,
        ppid: 1,
        name: "sleep".to_owned(),
        since: "Sat Dec 20 10:11:12 2026".to_owned(),
        cwd: Some(PathBuf::from("/r/.wt/api/lab")),
        ..Program::default()
    }
}

#[test]
fn a_worktree_where_a_program_still_runs_is_kept_and_the_program_is_named() {
    let tidy = Tidy {
        name: "api".to_owned(),
        repo: PathBuf::from("/r"),
        path: PathBuf::from("/r/.wt/api"),
        branch: "api".to_owned(),
        branches: Vec::new(),
        consented: false,
    };
    let note = occupied(&tidy, &[left_sleep()], &[]).unwrap();
    assert_eq!(
        note.why,
        "a program still runs in it, which seems left by the mission: sleep (pid 4242, \
         since Sat Dec 20 10:11:12 2026, in /r/.wt/api/lab)"
    );
    assert_eq!(note.consent, None);
    // Another worktree's program does not hold it.
    let other = Tidy {
        path: PathBuf::from("/r/.wt/db"),
        ..tidy
    };
    assert_eq!(occupied(&other, &[left_sleep()], &[]), None);
}

/// The agent was cleared, then moved to the background: what it started before
/// carries the session it had then.
#[test]
fn what_an_agent_started_before_its_session_changed_is_still_its_own() {
    let mut one = agent("w3", "api", Place::Worker, "/r/.wt/api");
    (one.pid, one.launch) = (Some(11), Some("l".to_owned()));
    let earlier = |session: &str, pid: Option<u32>| volee_proto::ui::Earlier {
        session: session.to_owned(),
        pid,
    };
    one.earlier = vec![earlier("w1", Some(10)), earlier("w2", Some(11))];
    let rows = [main_row(), row("/r/.wt/api", "api")];
    let plan = plan(&snapshot(vec![one.clone()]), "m", None, &rows, &|_| {
        pane("w1")
    })
    .unwrap();
    assert_eq!(plan.sessions, ["w3", "w1", "w2"]);
    assert_eq!(plan.terminals, [10], "its own program is no other terminal");
    // A server it detached is proven, whichever of them started it.
    let server = Program {
        cwd: Some(PathBuf::from("/r/.wt/api")),
        ..left_sleep()
    };
    let of = |session: &str| {
        let marks = HashMap::from([(server.pid, "l".to_owned())]);
        let sessions = HashMap::from([(server.pid, session.to_owned())]);
        let ties = plan.ties(Vec::new());
        let machine = [server.clone()];
        programs::tied(&machine, &marks, &sessions, &ties, &HashSet::new())[0].proven
    };
    assert!(of("w1") && of("w2") && of("w3"));
    assert!(!of("somebody"), "the launch alone proves nothing");
}

#[test]
fn the_terminal_left_by_the_left_arrow_is_named() {
    let tidy = tidy_of(Path::new("/r/.wt/api"));
    let first = Program {
        pid: 10,
        name: "claude".to_owned(),
        cwd: Some(PathBuf::from("/r/.wt/api")),
        ..Program::default()
    };
    let left = [left_sleep(), first];
    let why = occupied(&tidy, &left, &[10]).unwrap().why;
    assert!(
        why.contains("before the left arrow") && why.contains("process 10"),
        "{why}"
    );
    let why = occupied(&tidy, &left, &[]).unwrap().why;
    assert!(why.contains("sleep"), "{why}");
}

/// Its services outlive one agent, and serve the others.
#[test]
fn nobody_is_told_to_kill_claude_code() {
    let of = |name: &str, path: &str, command: &str| Program {
        name: name.to_owned(),
        path: path.to_owned(),
        command: command.to_owned(),
        ..left_sleep()
    };
    let plan = Plan {
        mission: "m".to_owned(),
        programs: vec![
            of("claude bg-spare", "claude", "claude bg-spare --bg-spare"),
            of("claude", "/x/claude", "claude bg-pty-host"),
            of("2.1.358", "/s/claude/versions/2.1.358", "2.1.358 daemon"),
            of("2.1.358", "2.1.358", "2.1.358 daemon"),
            of("node", "node", "node /x/@anthropic-ai/claude-code/cli.js"),
            of(
                "node",
                "node",
                "node --max-old-space-size=8192 --enable-source-maps \
                 /x/@anthropic-ai/claude-code/cli.js",
            ),
        ],
        ..Plan::default()
    };
    for dry_run in [true, false] {
        let report = Report {
            dry_run,
            ..plan.expected()
        };
        let lines = report.lines().join("\n");
        assert!(
            !lines.contains("kill") && !lines.contains("claude"),
            "{lines}"
        );
        assert_eq!(report.json()["left"], serde_json::json!([]));
    }
}

#[test]
fn the_dry_run_lists_what_seems_left_without_stopping_it() {
    let plan = Plan {
        mission: "m".to_owned(),
        programs: vec![left_sleep()],
        ..Plan::default()
    };
    let lines = plan.expected().lines();
    assert!(
        lines.contains(
            &"Runs now and seems left by the mission, but nothing proves it: sleep (pid 4242, \
          since Sat Dec 20 10:11:12 2026, in /r/.wt/api/lab)."
                .to_owned()
        ),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"  To stop it yourself: kill 4242".to_owned()),
        "{lines:?}"
    );
    assert_eq!(plan.expected().json()["left"][0]["pid"], 4242);
    // Proven: it is stopped, and that is said before.
    let plan = Plan {
        mission: "m".to_owned(),
        programs: vec![Program {
            proven: true,
            ..left_sleep()
        }],
        ..Plan::default()
    };
    assert!(!plan.is_empty());
    let lines = plan.expected().lines();
    let line = "Would stop, if it outlives its agent: sleep (pid 4242, ";
    assert!(lines.iter().any(|l| l.starts_with(line)), "{lines:?}");
}

/// A daemon that answers each request with what `answer` says of its method:
/// a result, an error, or nothing at all.
fn fake_daemon(
    socket: &Path,
    answer: impl Fn(&str, &Value) -> Option<Result<Value, String>> + Send + Sync + 'static,
) {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::os::unix::net::UnixListener::bind(socket).unwrap();
    let answer = std::sync::Arc::new(answer);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let answer = std::sync::Arc::clone(&answer);
            thread::spawn(move || {
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).ok();
                let asked: Value = serde_json::from_str(&line).unwrap_or_default();
                let method = asked["method"].as_str().unwrap_or_default();
                let reply = match answer(method, &asked["params"]) {
                    Some(Ok(result)) => json!({"jsonrpc": "2.0", "id": 1, "result": result}),
                    Some(Err(why)) => json!({"jsonrpc": "2.0", "id": 1,
                        "error": {"code": if why.starts_with("refused") { -32602 } else { -32000 },
                            "message": why}}),
                    // The caller gives up long before.
                    None => return thread::sleep(Duration::from_secs(60)),
                };
                writeln!(&stream, "{reply}").ok();
            });
        }
    });
}

/// An agent that a link put elsewhere works in the only worktree: closing again
/// would find nothing, and is not advised.
#[test]
fn what_no_agent_of_the_mission_stays_with_is_not_to_close_again() {
    let dir = tempfile::tempdir().unwrap();
    fake_daemon(&dir.path().join("d.sock"), |method, _| {
        Some(if method == "records.close_mission" {
            Ok(json!({}))
        } else {
            at_rest(method)
        })
    });
    let kept = |under_lead: Vec<String>| Plan {
        mission: "solo".to_owned(),
        kept: vec![Note {
            name: "solo".to_owned(),
            why: "solo is in it".to_owned(),
            ..Note::default()
        }],
        under_lead,
        ..Plan::default()
    };
    let close = |plan: &Plan| {
        let report = run(plan, &Closing::default(), &reach_of(dir.path()), &|_| {});
        report.unwrap().lines().join("\n")
    };
    let said = close(&kept(Vec::new()));
    assert!(!said.contains("mission close solo"), "{said}");
    assert!(
        said.contains("Worktrees is where to remove what was kept"),
        "{said}"
    );
    // One of its agents stays: a second close finds it.
    let said = close(&kept(vec!["w1".to_owned()]));
    assert!(said.contains("mission close solo"), "{said}");
}

/// No agent works, and the rest fails.
fn at_rest(method: &str) -> Result<Value, String> {
    match method {
        "ui.subscribe" => Ok(serde_json::to_value(snapshot(Vec::new())).unwrap()),
        "records.ending" => Ok(json!({})),
        _ => Err("no such luck".to_owned()),
    }
}

fn reach_of(dir: &Path) -> Reach {
    Reach {
        socket: dir.join("d.sock"),
        home: dir.to_owned(),
        claude: "/usr/bin/false".to_owned(),
        env: std::collections::BTreeMap::default(),
        machine: || Ok(Vec::new()),
    }
}

fn tidy_of(path: &Path) -> Tidy {
    Tidy {
        name: "api".to_owned(),
        repo: PathBuf::from("/r"),
        path: path.to_owned(),
        branch: "worktree-api".to_owned(),
        consented: true,
        ..Tidy::default()
    }
}

#[test]
fn a_daemon_that_does_not_say_what_it_did_is_not_said_to_have_kept() {
    let dir = tempfile::tempdir().unwrap();
    fake_daemon(&dir.path().join("d.sock"), |_, _| None);
    let reach = reach_of(dir.path());
    let tree = dir.path().join("api");
    fs::create_dir(&tree).unwrap();
    let ask = |path: &Path| {
        let wait = Duration::from_millis(200);
        match tidy_one(&tidy_of(path), ("m", None), &reach, &|_| {}, wait) {
            Outcome::Unknown(note) => note.why,
            other => panic!("nobody knows: {other:?}"),
        }
    };
    assert!(ask(&tree).contains("may still be at it"));
    // Removed meanwhile: what became of the branch is not known.
    assert!(ask(&dir.path().join("gone")).contains("is gone"));
    let report = Report {
        mission: "m".to_owned(),
        unknown: vec![Note {
            name: "api".to_owned(),
            why: ask(&tree),
            ..Note::default()
        }],
        ..Report::default()
    };
    let lines = report.lines();
    assert!(
        lines[1].starts_with("Not known: the worktree of api: "),
        "{lines:?}"
    );
    assert!(
        lines[2].starts_with("What stays can be taken up later"),
        "{lines:?}"
    );
    // One that cannot be reached was asked nothing.
    let mut reach = reach.clone();
    reach.socket = dir.path().join("nobody.sock");
    assert!(matches!(
        tidy_one(&tidy_of(&tree), ("m", None), &reach, &|_| {}, SLOW),
        Outcome::Kept(_)
    ));
}

#[test]
fn a_machine_that_cannot_be_read_keeps_the_worktrees_and_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&asked);
    fake_daemon(&dir.path().join("d.sock"), move |method, _| {
        seen.lock().unwrap().push(method.to_owned());
        Some(Ok(if method == "ui.subscribe" {
            serde_json::to_value(snapshot(Vec::new())).unwrap()
        } else {
            json!({})
        }))
    });
    let mut reach = reach_of(dir.path());
    reach.machine = || Err("ps did not answer".to_owned());
    let plan = Plan {
        mission: "m".to_owned(),
        tidy: vec![tidy_of(dir.path())],
        programs: vec![Program {
            pid: 4_000_000,
            name: "server".to_owned(),
            proven: true,
            ..Program::default()
        }],
        ..Plan::default()
    };
    let report = run(&plan, &Closing::default(), &reach, &|_| {}).unwrap();
    assert!(
        report.ended.is_empty() && report.tidied.is_empty(),
        "{report:?}"
    );
    assert!(
        report.kept[0].why.contains("ps did not answer"),
        "{report:?}"
    );
    assert!(
        report.left[0]
            .failed
            .as_ref()
            .unwrap()
            .contains("ps did not answer"),
        "{report:?}"
    );
    let asked = asked.lock().unwrap();
    assert!(!asked.iter().any(|m| m == "worktrees.tidy"), "{asked:?}");
}

#[test]
fn an_agent_that_went_back_to_work_since_the_plan_is_not_stopped() {
    let dir = tempfile::tempdir().unwrap();
    fake_daemon(&dir.path().join("d.sock"), |_, _| {
        let mut worker = agent("w1", "api", Place::Worker, "/r/.wt/api");
        worker.state = Some(AgentState::Working);
        Some(Ok(serde_json::to_value(snapshot(vec![worker])).unwrap()))
    });
    let plan = Plan {
        mission: "m".to_owned(),
        stop: vec![Stop {
            name: "api".to_owned(),
            session: "w1".to_owned(),
            cwd: dir.path().to_owned(),
            target: Target::Background {
                id: "id1".to_owned(),
                pid: None,
            },
        }],
        ..Plan::default()
    };
    let said = std::sync::Mutex::new(Vec::new());
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    let why = run(&plan, &Closing::default(), &reach_of(dir.path()), &say).unwrap_err();
    assert!(why.contains("api is working"), "{why}");
    assert!(said.lock().unwrap().is_empty(), "nothing was touched");
}

/// The worktree of a mission with one branch, and its base.
fn shared_row() -> WorktreeRow {
    WorktreeRow {
        mission: Some("m".to_owned()),
        base: Some("main".to_owned()),
        ..row("/r/.wt/m", "mission/m")
    }
}

#[test]
fn the_worktree_of_a_mission_goes_last_and_by_the_name_of_the_mission() {
    let beside = WorktreeRow {
        mission: Some("m".to_owned()),
        base: Some("mission/m".to_owned()),
        ..row("/r/.wt/web", "worktree-web")
    };
    let mut one = agent("w1", "api", Place::Worker, "/r/.wt/m");
    one.alive = false;
    let coordinator = agent("c", "m", Place::Mission, "/r");
    let snap = snapshot(vec![coordinator, one]);
    // The one beside was left by a worker nobody lists any more.
    let rows = [main_row(), shared_row(), beside];
    let found = plan(&snap, "m", None, &rows, &|a| pane(&a.session_id)).unwrap();
    let tidied: Vec<&str> = found.tidy.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(tidied, ["web", "m"], "{found:?}");
    assert!(found.kept.is_empty() && found.under_lead.is_empty());
}

/// Every worker was released: without the coordinator, a second close would
/// not find the mission.
#[test]
fn a_mission_whose_worktree_stays_is_found_again_by_its_coordinator() {
    let mut dirty = shared_row();
    dirty.delivered = None;
    let snap = snapshot(vec![agent("c", "m", Place::Mission, "/r")]);
    let rows = [main_row(), dirty];
    let found = plan(&snap, "m", None, &rows, &|a| pane(&a.session_id)).unwrap();
    assert_eq!((found.kept.len(), found.kept[0].name.as_str()), (1, "m"));
    assert_eq!(found.under_lead, ["c"]);
}

/// Something may hold the worktree only when it is to be removed.
#[test]
fn the_worktree_of_a_mission_kept_at_the_last_moment_has_somebody_to_find_it_by() {
    let coordinator = || agent("c", "m", Place::Mission, "/r");
    let worker = agent("w", "m", Place::Worker, "/r/.wt/m");
    for (agents, stands) in [
        (vec![coordinator()], "c"),
        (vec![coordinator(), worker], "w"),
    ] {
        let snap = snapshot(agents);
        let rows = [main_row(), shared_row()];
        let found = plan(&snap, "m", None, &rows, &|a| pane(&a.session_id)).unwrap();
        assert!(found.under_lead.is_empty(), "{found:?}");
        let note = found.tidy.last().unwrap().stays("sh runs in it".to_owned());
        assert_eq!(note.name, "m");
        assert_eq!(who_stays(&found, &note), [stands]);
    }
}

/// `volee release` itself: an `out/` filled by hand keeps the worker and its
/// worktree, whether it is there at the first look or comes while the session ends.
#[test]
fn a_release_never_takes_a_folder_filled_by_hand() {
    use volee_proto::records::Seat;
    let git = |dir: &Path, args: &[&str]| {
        let mut git = std::process::Command::new("git");
        let git = git.arg("-C").arg(dir).args(["-c", "user.name=t"]);
        let git = git.args(["-c", "user.email=t@t", "-c", "commit.gpgsign=false"]);
        let out = git.args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    let fill = |folder: &Path| {
        fs::create_dir(folder.join("out")).unwrap();
        fs::write(folder.join("out/notes.md"), "notes").unwrap();
    };
    for (first, late) in [(false, false), (true, false), (false, true)] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (repo, folder) = (root.join("repo"), root.join("api"));
        fs::create_dir(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        fs::write(repo.join(".gitignore"), "out/\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-qm", "root"]);
        let at = folder.to_str().unwrap();
        git(&repo, &["worktree", "add", "-q", "-b", "api", at]);
        if first {
            fill(&folder);
        }
        let record = LaunchRecord {
            id: "l1".to_owned(),
            name: "api".to_owned(),
            session_id: Some("w1".to_owned()),
            seat: Some(Seat {
                folder: folder.clone(),
                own: true,
                ..Seat::default()
            }),
            ..LaunchRecord::default()
        };
        let list = json!({"rows": [WorktreeRow { repo, ..row(at, "api") }], "errors": []});
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let heard = std::sync::Arc::clone(&asked);
        let there = folder.clone();
        fake_daemon(&root.join("d.sock"), move |method, params| {
            let step = params["step"].as_str().unwrap_or(method).to_owned();
            if late && step == "ends" {
                fill(&there);
            }
            heard.lock().unwrap().push(step);
            Some(match method {
                "mission.release" => Ok(json!({"ok": true, "message": "", "record": record})),
                "worktrees.list" => Ok(list.clone()),
                "worktrees.tidy" => Ok(json!({"ok": true, "message": "Removed"})),
                _ => at_rest(method),
            })
        });
        let said =
            crate::release::release("w1", &crate::release::Asked::default(), &reach_of(&root));
        let asked = asked.lock().unwrap().clone();
        let tidied = asked.iter().any(|step| step == "worktrees.tidy");
        assert_eq!(tidied, !first && !late, "{asked:?} {said:?}");
        if first {
            let why = said.unwrap_err();
            assert!(why.contains("out/ (1 file, 5 B)"), "{why}");
            assert!(why.contains("nothing was ended"), "{why}");
            assert!(!asked.iter().any(|step| step == "ends"), "{asked:?}");
        } else if late {
            let lines = said.unwrap().join("\n");
            assert!(lines.contains("out/ (1 file, 5 B)"), "{lines}");
        } else {
            said.unwrap();
        }
    }
}

/// git was silent before anything was done: nobody is stopped for a close that
/// cannot say what would be lost, and nothing is said to be safe.
#[test]
fn a_close_stops_at_its_plan_when_git_does_not_answer_for_the_mission() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, other) = (dir.path().join("shop"), dir.path().join("docs"));
    for at in [&repo, &other] {
        fs::create_dir_all(at.join(".git")).unwrap();
        fs::create_dir_all(at.join(".wt/api")).unwrap();
    }
    let of = |repo: &Path| -> Vec<WorktreeRow> {
        [(repo.to_owned(), "main"), (repo.join(".wt/api"), "api")]
            .map(|(path, branch)| WorktreeRow {
                repo: repo.to_owned(),
                main: branch == "main",
                ..row(&path.to_string_lossy(), branch)
            })
            .to_vec()
    };
    let plan_with = |rows: Vec<WorktreeRow>, silent: Vec<PathBuf>| {
        let dir = tempfile::tempdir().unwrap();
        let list = WorktreeList {
            rows,
            silent,
            ..WorktreeList::default()
        };
        fake_daemon(&dir.path().join("d.sock"), move |method, _| {
            Some(if method == "worktrees.list" {
                Ok(serde_json::to_value(&list).unwrap())
            } else {
                at_rest(method)
            })
        });
        let place = repo.join(".wt/api");
        let mut worker = agent("w1", "api", Place::Worker, &place.to_string_lossy());
        worker.alive = false;
        plan_for(
            &snapshot(vec![worker]),
            "m",
            None,
            &[],
            &reach_of(dir.path()),
        )
    };
    // It went silent on the way; it never answered; an older daemon does not say so.
    for (rows, silent) in [
        (of(&repo), vec![repo.clone()]),
        (Vec::new(), vec![repo.clone()]),
        (of(&other), Vec::new()),
    ] {
        let said = plan_with(rows, silent).unwrap_err().join("\n");
        assert!(said.starts_with("Not closed, nothing changed: "), "{said}");
        assert!(said.contains("does not answer (git or GitHub)"), "{said}");
    }
    // Another repository holds nothing back.
    let plan = plan_with(of(&repo), vec![other.clone()]).unwrap();
    assert_eq!(plan.tidy.len() + plan.kept.len(), 1, "{plan:?}");
}

/// It rested when the person was asked, and began a turn since.
#[test]
fn an_agent_that_went_back_to_work_is_not_stopped_by_the_close() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (claude, stops) = (dir.path().join("claude"), dir.path().join("stops"));
    let script = format!(
        "#!/bin/sh\n[ \"$1\" = agents ] && {{ echo '[{{\"sessionId\":\"w1\",\"kind\":\
         \"background\",\"id\":\"id1\",\"state\":\"working\",\"status\":\"busy\"}}]'; exit 0; }}\n\
         echo $1 $2 >> '{}'\n",
        stops.display()
    );
    fs::write(&claude, script).unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let reach = Reach {
        claude: claude.to_string_lossy().into_owned(),
        ..reach_of(dir.path())
    };
    let stop = Stop {
        name: "api".to_owned(),
        session: "w1".to_owned(),
        cwd: dir.path().to_owned(),
        target: Target::Background {
            id: "id1".to_owned(),
            pid: None,
        },
    };
    let why = stop_one(&stop, false, &reach, &|_| {}).unwrap_err();
    assert!(why.contains("went back to work"), "{why}");
    assert!(!stops.exists());
    // One the person knows to be frozen says so too, and they agreed.
    stop_one(&stop, true, &reach, &|_| {}).unwrap();
    assert_eq!(fs::read_to_string(&stops).unwrap(), "stop id1\n");
}

/// Agents are stopped on the word of the daemon only: a no that takes its time is
/// heard, and silence is no yes.
#[test]
fn a_close_waits_for_the_word_of_the_daemon_and_takes_no_silence_for_a_yes() {
    use std::os::unix::fs::PermissionsExt;
    let close = |takes: Option<Duration>, waits: Duration| {
        let dir = tempfile::tempdir().unwrap();
        let (claude, stops) = (dir.path().join("claude"), dir.path().join("stops"));
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = agents ] && {{ echo '[{{\"sessionId\":\"w1\",\"kind\":\
             \"background\",\"id\":\"id1\"}}]'; exit 0; }}\necho $1 $2 >> '{}'\n",
            stops.display()
        );
        fs::write(&claude, script).unwrap();
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
        let reach = Reach {
            claude: claude.to_string_lossy().into_owned(),
            ..reach_of(dir.path())
        };
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = std::sync::Arc::clone(&asked);
        fake_daemon(&reach.socket, move |method, params| {
            if method != "records.ending" {
                return Some(at_rest(method));
            }
            let ends = params["ends"] == json!(true);
            log.lock().unwrap().push(ends);
            if ends {
                thread::sleep(takes?);
                return Some(Err("api went back to work".to_owned()));
            }
            Some(Ok(json!({})))
        });
        let found = Plan {
            mission: "m".to_owned(),
            stop: vec![Stop {
                name: "api".to_owned(),
                session: "w1".to_owned(),
                cwd: dir.path().to_owned(),
                target: Target::Background {
                    id: "id1".to_owned(),
                    pid: None,
                },
            }],
            ..Plan::default()
        };
        let why = run_within(&found, &Closing::default(), &reach, &|_| {}, waits).unwrap_err();
        assert!(!stops.exists(), "an agent was stopped: {why}");
        assert!(why.starts_with("Not closed, nothing changed: "), "{why}");
        // The daemon may have heard: it is told that nothing ends.
        assert_eq!(*asked.lock().unwrap(), [true, false], "{why}");
        why
    };
    let late = close(Some(Duration::from_millis(500)), Duration::from_secs(30));
    assert!(late.contains("api went back to work"), "{late}");
    let silent = close(None, Duration::from_millis(200));
    assert!(silent.contains("did not answer in time"), "{silent}");
}

/// Two workers of `m` that rest, to stop.
fn two_to_stop(dir: &Path) -> Plan {
    let stop = |name: &str, session: &str| Stop {
        name: name.to_owned(),
        session: session.to_owned(),
        cwd: dir.to_owned(),
        target: Target::Background {
            id: format!("id-{session}"),
            pid: None,
        },
    };
    Plan {
        mission: "m".to_owned(),
        stop: vec![stop("api", "w1"), stop("web", "w2")],
        ..Plan::default()
    }
}

fn resting(session: &str, name: &str) -> UiAgent {
    let mut one = agent(session, name, Place::Worker, "/r/.wt/x");
    one.state = Some(AgentState::Idle);
    one
}

const OVER: Closing = Closing {
    summary: String::new(),
    by: None,
    frozen: false,
    undone: Vec::new(),
    finished: Some(finished::Asked {
        stops: true,
        quiet_since: None,
    }),
};

/// The plan took a while, and the person wrote to a worker meanwhile: the
/// snapshot the close was planned on did not have that message.
#[test]
fn a_message_written_while_the_plan_was_read_stops_nobody() {
    use volee_proto::letters::{Letter, LetterState};
    let dir = tempfile::tempdir().unwrap();
    let letter = Letter {
        id: 7,
        session_id: "w2".to_owned(),
        state: LetterState::Waiting,
        ..Letter::default()
    };
    fake_daemon(&dir.path().join("d.sock"), move |method, params| {
        Some(match method {
            "ui.subscribe" => {
                let mut written = resting("w2", "web");
                written.letter = Some(letter.clone());
                Ok(serde_json::to_value(snapshot(vec![resting("w1", "api"), written])).unwrap())
            }
            "letters.list" if params["session_id"] == "w2" => Ok(json!([letter.clone()])),
            "letters.list" => Ok(json!([])),
            _ => Ok(json!({})),
        })
    });
    let said = std::sync::Mutex::new(Vec::new());
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    let why = run(&two_to_stop(dir.path()), &OVER, &reach_of(dir.path()), &say).unwrap_err();
    assert!(why.contains("web has a message"), "{why}");
    assert!(why.starts_with("Not closed, nothing changed"), "{why}");
    assert!(said.lock().unwrap().is_empty(), "nobody was touched");
}

/// A message that is older than the newest one, and still waits, is unread too:
/// the card of the agent shows only the newest.
#[test]
fn an_older_message_that_still_waits_stops_nobody() {
    use volee_proto::letters::{Letter, LetterState};
    let dir = tempfile::tempdir().unwrap();
    let letter = |id: i64, state: LetterState| Letter {
        id,
        session_id: "w1".to_owned(),
        state,
        ..Letter::default()
    };
    fake_daemon(&dir.path().join("d.sock"), move |method, params| {
        Some(match method {
            "ui.subscribe" => {
                let mut read = resting("w1", "api");
                read.letter = Some(letter(9, LetterState::Arrived));
                Ok(serde_json::to_value(snapshot(vec![read, resting("w2", "web")])).unwrap())
            }
            "letters.list" if params["session_id"] == "w1" => Ok(json!([
                letter(9, LetterState::Arrived),
                letter(8, LetterState::Waiting)
            ])),
            "letters.list" => Ok(json!([])),
            _ => Ok(json!({})),
        })
    });
    let said = std::sync::Mutex::new(Vec::new());
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    let why = run(&two_to_stop(dir.path()), &OVER, &reach_of(dir.path()), &say).unwrap_err();
    assert!(why.contains("api has a message"), "{why}");
    assert!(said.lock().unwrap().is_empty(), "nobody was touched");
}

/// The first agent could not be stopped: the second is left alone, and the
/// mission is not closed. A close by hand goes on with the others.
#[test]
fn a_late_refusal_of_one_stops_nobody_more_and_refuses_the_whole() {
    let dir = tempfile::tempdir().unwrap();
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&asked);
    fake_daemon(&dir.path().join("d.sock"), move |method, _| {
        seen.lock().unwrap().push(method.to_owned());
        Some(match method {
            "ui.subscribe" => {
                Ok(
                    serde_json::to_value(snapshot(vec![
                        resting("w1", "api"),
                        resting("w2", "web"),
                    ]))
                    .unwrap(),
                )
            }
            "letters.list" => Ok(json!([])),
            _ => Ok(json!({})),
        })
    });
    let said = std::sync::Mutex::new(Vec::new());
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    // Claude Code does not answer (`/usr/bin/false`): the first cannot be found again.
    let why = run(&two_to_stop(dir.path()), &OVER, &reach_of(dir.path()), &say).unwrap_err();
    let said = said.lock().unwrap().join("\n");
    assert!(said.contains("Not stopped: api"), "{said}");
    assert!(!said.contains("web:"), "the second was not tried: {said}");
    assert!(why.contains("api"), "{why}");
    assert!(why.contains("Nobody else was stopped"), "{why}");
    let asked = asked.lock().unwrap();
    assert!(
        !asked.iter().any(|m| m == "records.close_mission"),
        "{asked:?}"
    );
    assert!(!asked.iter().any(|m| m == "worktrees.tidy"), "{asked:?}");
}

/// The person writes to the second agent after the first was stopped: the read
/// before EACH stop is what sees it. The daemon says "both rest" until the first
/// is stopped, and "the second has a message" from then on.
#[cfg(unix)]
#[test]
fn a_message_written_between_two_stops_keeps_the_second_agent() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use volee_proto::letters::{Letter, LetterState};
    let dir = tempfile::tempdir().unwrap();
    // A Claude Code that lists both at rest, and writes down who it stops.
    let claude = dir.path().join("claude");
    let stopped = dir.path().join("stopped");
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = agents ]; then\n  echo '[{{\"sessionId\":\"w1\",\"id\":\"id-w1\",\
         \"status\":\"idle\"}},{{\"sessionId\":\"w2\",\"id\":\"id-w2\",\"status\":\"idle\"}}]'\n\
         else\n  echo \"$2\" >> '{}'\nfi\n",
        stopped.display()
    );
    fs::write(&claude, script).unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    let letter = Letter {
        id: 7,
        session_id: "w2".to_owned(),
        state: LetterState::Waiting,
        ..Letter::default()
    };
    let reads = std::sync::Arc::new(AtomicUsize::new(0));
    let (count, asked) = (
        std::sync::Arc::clone(&reads),
        std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
    );
    let seen = std::sync::Arc::clone(&asked);
    let after = stopped.clone();
    fake_daemon(&dir.path().join("d.sock"), move |method, _| {
        seen.lock().unwrap().push(method.to_owned());
        Some(match method {
            "ui.subscribe" => {
                let mut second = resting("w2", "web");
                count.fetch_add(1, Ordering::SeqCst);
                // Written once the first agent is stopped, and not before.
                if after.exists() {
                    second.letter = Some(letter.clone());
                }
                Ok(serde_json::to_value(snapshot(vec![resting("w1", "api"), second])).unwrap())
            }
            "letters.list" => Ok(json!([])),
            _ => Ok(json!({})),
        })
    });
    let mut reach = reach_of(dir.path());
    reach.claude = claude.display().to_string();
    let said = std::sync::Mutex::new(Vec::new());
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    let why = run(&two_to_stop(dir.path()), &OVER, &reach, &say).unwrap_err();
    let said = said.lock().unwrap().join("\n");
    assert!(reads.load(Ordering::SeqCst) >= 3, "{said}");
    // The first was stopped; the second, written to meanwhile, was not.
    assert_eq!(
        fs::read_to_string(&stopped).unwrap().trim(),
        "id-w1",
        "{said}"
    );
    assert!(said.contains("Stopped api."), "{said}");
    assert!(said.contains("Not stopped: web has a message"), "{said}");
    assert!(why.contains("web has a message"), "{why}");
    let asked = asked.lock().unwrap();
    assert!(
        !asked.iter().any(|m| m == "records.close_mission"),
        "{asked:?}"
    );
    assert!(!asked.iter().any(|m| m == "worktrees.tidy"), "{asked:?}");
}
