use volee_proto::roles::{RoleRecord, RoleSource};
use volee_proto::ui::Changes;

use super::*;
use crate::digest::{Ended, Last, Left};

const HOUR: i64 = 60 * 60_000;
const NOW: i64 = 1000 * HOUR;

/// The machine and the daemon run since long before `NOW`.
const UP: Lifetime = Lifetime {
    at: NOW,
    before_boot: Some(NOW - 201 * HOUR),
    boot: Some(NOW - 200 * HOUR),
    since: NOW - 200 * HOUR,
};

/// The machine started an hour ago, and the daemon last ran two hours ago.
const RESTARTED: Lifetime = Lifetime {
    at: NOW,
    before_boot: Some(NOW - 2 * HOUR),
    boot: Some(NOW - HOUR),
    since: NOW - HOUR + 60_000,
};

fn left(at: i64, reason: &str, rested: Option<i64>) -> Facts {
    Facts {
        last: Some(at),
        left: Some((at, Some(reason.to_owned()))),
        rested,
        ..Facts::default()
    }
}

#[test]
fn what_the_person_ended_is_never_proposed() {
    for reason in ON_PURPOSE {
        let facts = left(NOW - 2 * HOUR, reason, None);
        assert_eq!(end_of(&facts, &RESTARTED), End::OnPurpose, "{reason}");
    }
    let facts = Facts {
        ended_in_volee: true,
        together: true,
        ..left(NOW - 2 * HOUR, "other", None)
    };
    assert_eq!(end_of(&facts, &RESTARTED), End::OnPurpose);
}

#[test]
fn a_cut_is_proven_by_what_is_around_it() {
    let cut = |facts: &Facts, life: &Lifetime| match end_of(facts, life) {
        End::Cut(how) => how,
        other => panic!("{other:?}"),
    };
    let shutdown = left(NOW - 2 * HOUR - 30_000, "other", None);
    assert_eq!(cut(&shutdown, &RESTARTED), "the machine stopped");
    // The power went: no hook said anything.
    let silent = Facts {
        last: Some(NOW - 3 * HOUR),
        ..Facts::default()
    };
    assert_eq!(cut(&silent, &RESTARTED), "the machine stopped");
    assert_eq!(
        cut(&silent, &UP),
        "Claude Code stopped it, or its process was killed"
    );
    let together = Facts {
        together: true,
        ..left(NOW - HOUR, "other", Some(NOW - HOUR - 1))
    };
    assert_eq!(cut(&together, &UP), "it ended together with others");
}

#[test]
fn an_end_nothing_explains_is_asked() {
    let unclear = |facts: &Facts, life: &Lifetime| match end_of(facts, life) {
        End::Unclear(_) => {}
        other => panic!("{other:?}"),
    };
    // `claude stop` or a closed tab, a few minutes after its turn.
    let stopped = left(NOW - HOUR, "other", Some(NOW - HOUR - 60_000));
    unclear(&stopped, &UP);
    // The same after any rest: Claude Code says nothing when it stops one.
    for hours in [1, 3, 8, 9, 16] {
        unclear(
            &left(NOW - HOUR, "other", Some(NOW - (hours + 1) * HOUR)),
            &UP,
        );
    }
    // The same, long before the machine stopped.
    let earlier = left(NOW - 5 * HOUR, "other", Some(NOW - 5 * HOUR - 60_000));
    unclear(&earlier, &RESTARTED);
    unclear(&left(NOW - HOUR, "other", None), &UP);
    unclear(&Facts::default(), &UP);
    // The daemon did not run when it ended: it may have said why to nobody.
    let unheard = Facts {
        last: Some(NOW - 300 * HOUR),
        ..Facts::default()
    };
    let later = Lifetime { boot: None, ..UP };
    unclear(&unheard, &later);
}

#[test]
fn the_end_before_a_restart_is_kept_by_the_daemons_after_it() {
    let before = Lifetime {
        at: 1_000,
        ..Lifetime::default()
    };
    let first = Lifetime::follow(before, Some(5_000), 6_000);
    assert_eq!(first.before_boot, Some(1_000));
    // The daemon alone restarts.
    let second = Lifetime::follow(first, Some(5_000), 9_000);
    assert_eq!((second.before_boot, second.since), (Some(1_000), 9_000));
    let new = Lifetime::follow(Lifetime::default(), Some(5_000), 6_000);
    assert_eq!(new.before_boot, None);
}

#[test]
fn this_machine_says_when_it_started() {
    let boot = boot().unwrap();
    assert!(boot > 1_000_000_000_000 && boot < now_ms(), "{boot}");
}

struct World {
    dir: tempfile::TempDir,
    launches: Vec<LaunchRecord>,
    roles: RolesFile,
    missions: Vec<MissionCard>,
    agents: Vec<UiAgent>,
    whole: bool,
    digest: Digest,
    conversation: Option<bool>,
    doubt: Option<String>,
    life: Lifetime,
}

impl World {
    // The fields of a summary are not all visible here.
    #[allow(clippy::field_reassign_with_default)]
    /// A worker `api` of the open mission `refunds`, cut by a restart.
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path().to_path_buf();
        let mut digest = Digest::default();
        digest.last = Some(Last {
            event: "SessionEnd".to_owned(),
            at: NOW - 2 * HOUR,
            cwd: None,
        });
        digest.left = Some(Left {
            at: NOW - 2 * HOUR,
            reason: Some("other".to_owned()),
        });
        digest.started_in = Some(cwd.display().to_string());
        digest.effort = Some("high".to_owned());
        digest.tells_ends = true;
        digest.ended = Some(Ended {
            at: NOW - 3 * HOUR,
            ..Ended::default()
        });
        Self {
            launches: vec![LaunchRecord {
                id: "l1".to_owned(),
                kind: Place::Worker,
                name: "api".to_owned(),
                session_id: Some("s-api".to_owned()),
                mission: Some("refunds".to_owned()),
                cwd: cwd.clone(),
                ..LaunchRecord::default()
            }],
            roles: RolesFile::default(),
            missions: vec![MissionCard {
                name: "refunds".to_owned(),
                ..MissionCard::default()
            }],
            agents: Vec::new(),
            whole: true,
            digest,
            conversation: Some(true),
            doubt: None,
            life: RESTARTED,
            dir,
        }
    }

    /// Those it proposes.
    fn rows(&self) -> Vec<(Again, Start)> {
        let found = self.scene(false).into_iter().filter(|(_, rested)| !rested);
        found
            .map(|(start, _)| (start.agent.clone(), start))
            .collect()
    }

    fn scene(&self, awaited: bool) -> Vec<(Start, bool)> {
        let digest = Arc::new(self.digest.clone());
        Scene {
            launches: &self.launches,
            roles: &self.roles,
            missions: &self.missions,
            agents: &self.agents,
            whole: self.whole,
            digest: &|_| Arc::clone(&digest),
            awaited: &|_| awaited,
            ended: &|_, _| false,
            doubt: &|_| self.doubt.clone(),
            conversation: &|_, _| self.conversation,
            life: self.life,
            now: NOW,
        }
        .again()
    }

    fn agent(&self, id: &str, alive: bool) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            name: Some("api".to_owned()),
            alive,
            cwd: self.dir.path().to_path_buf(),
            ..UiAgent::default()
        }
    }

    fn cannot(&self) -> String {
        match self.rows().remove(0).0.hold {
            Some(Hold::Cannot(why)) => why,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn an_agent_the_restart_cut_is_ready_with_what_it_was() {
    let world = World::new();
    let (row, start) = world.rows().remove(0);
    assert!(row.ready(), "{row:?}");
    assert_eq!(
        (row.name.as_str(), row.mission.as_deref(), &*row.how),
        ("api", Some("refunds"), "the machine stopped")
    );
    assert_eq!(row.cwd, world.dir.path());
    assert_eq!(start.effort.as_deref(), Some("high"));
    assert_eq!(start.record.unwrap().id, "l1");
}

#[test]
fn one_that_runs_is_done_or_is_of_a_closed_mission_is_not_there() {
    let mut world = World::new();
    world.agents = vec![world.agent("s-api", true)];
    assert!(world.rows().is_empty(), "it runs");

    world.agents = vec![UiAgent {
        changes: Some(Changes {
            merged: true,
            ..Changes::default()
        }),
        ..world.agent("s-api", false)
    }];
    assert!(world.rows().is_empty(), "its work landed");
    world.agents[0].changes = Some(Changes {
        merged: true,
        dirty: true,
        ..Changes::default()
    });
    assert_eq!(world.rows().len(), 1, "something is left in its worktree");

    let mut world = World::new();
    world.missions[0].closed_on = Some("2026-12-24".to_owned());
    assert!(world.rows().is_empty(), "its mission is closed");
    let mut world = World::new();
    world.launches[0].left_by = Some("old".to_owned());
    assert!(world.rows().is_empty(), "a closed mission left it");
    let mut again = world.launches[0].clone();
    again.left_by = None;
    world.launches.insert(0, again);
    assert!(world.rows().is_empty(), "two launches, the last one tells");
    let mut world = World::new();
    world.digest.left.as_mut().unwrap().reason = Some("prompt_input_exit".to_owned());
    assert!(world.rows().is_empty(), "the person typed /exit");
}

#[test]
fn what_cannot_go_on_says_why() {
    let mut world = World::new();
    world.conversation = Some(false);
    assert_eq!(world.cannot(), "its conversation is not found");
    world.conversation = Some(true);
    world.agents = vec![world.agent("s-other", true)];
    assert_eq!(world.cannot(), "another session of its name runs there");
    world.agents.clear();
    world.digest.started_in = Some("/nowhere/api".to_owned());
    assert_eq!(
        world.cannot(),
        "its directory /nowhere/api no longer exists"
    );
}

/// Nothing proves whether it goes on in another session: "all" leaves it, and
/// the person starts it again knowing why.
#[test]
fn one_in_doubt_is_for_the_person_with_the_real_reason() {
    let mut world = World::new();
    world.doubt = Some("it may go on in the session x".to_owned());
    let (row, _) = world.rows().remove(0);
    let why = "it may go on in the session x".to_owned();
    assert_eq!(row.hold, Some(Hold::Ask(why.clone())));
    // The other one has its name and its folder: it is the one to look at.
    world.agents = vec![world.agent("s-other", true)];
    assert_eq!(world.cannot(), why);
    world.agents.clear();
    world.digest.left.as_mut().unwrap().reason = Some("prompt_input_exit".to_owned());
    assert!(world.rows().is_empty(), "the person typed /exit");
    // A `/clear` whose other half volee did not hear.
    world.digest.left.as_mut().unwrap().reason = Some("clear".to_owned());
    assert_eq!(world.rows().remove(0).0.hold, Some(Hold::Ask(why)));
    world.doubt = None;
    assert!(world.rows().is_empty(), "it went on, or its terminal ended");
}

#[test]
fn a_linked_session_goes_on_too_and_an_unlinked_one_does_not() {
    let mut world = World::new();
    world.launches.clear();
    let mut link = RoleRecord {
        session_id: "s-lead".to_owned(),
        name: Some("boss".to_owned()),
        role: Role::Lead,
        source: RoleSource::Linked,
        at: 1,
    };
    world.roles.set(link.clone());
    let rows = world.rows();
    assert_eq!(
        (rows[0].0.name.as_str(), rows[0].0.place),
        ("boss", Place::Lead)
    );
    assert!(rows[0].0.ready());
    link.role = Role::Alone;
    world.roles.set(link);
    assert_eq!(world.rows(), []);
}

#[test]
fn a_worker_git_says_nothing_of_is_asked() {
    let world = World::new();
    std::fs::create_dir(world.dir.path().join(".git")).unwrap();
    let row = world.rows().remove(0).0;
    assert!(matches!(row.hold, Some(Hold::Ask(_))), "{row:?}");
}

/// What git said last is not what there is now: it stays in sight, and "all" leaves it.
#[test]
fn a_worker_whose_repository_is_silent_is_never_taken_for_merged_nor_for_done() {
    let mut world = World::new();
    std::fs::create_dir(world.dir.path().join(".git")).unwrap();
    let silence = volee_proto::reread::GitSilence {
        repo: "shop".to_owned(),
        known: true,
        ..Default::default()
    };
    for merged in [true, false] {
        world.agents = vec![UiAgent {
            changes: Some(Changes {
                merged,
                ..Changes::default()
            }),
            git_silence: Some(silence.clone()),
            ..world.agent("s-api", false)
        }];
        let rows = world.rows();
        assert_eq!(rows.len(), 1, "merged: {merged}");
        assert!(matches!(rows[0].0.hold, Some(Hold::Ask(_))), "{rows:?}");
    }
}

#[test]
fn one_that_is_not_started_again_says_why() {
    let world = World::new();
    let runs = world.agent("s-api", true);
    assert_eq!(not_startable(Some(&runs)), "it runs already");
    let unread = UiAgent {
        unread: true,
        ..world.agent("s-api", false)
    };
    let why = not_startable(Some(&unread));
    assert!(why.contains("git is still read") && why.contains("try again"));
    // It runs, whatever git still reads of it: trying again would say the same.
    let both = UiAgent {
        unread: true,
        ..world.agent("s-api", true)
    };
    assert_eq!(not_startable(Some(&both)), "it runs already");
    // Nothing says why: never that it has nothing left to do, which refuses nobody.
    let over = world.agent("s-api", false);
    for why in [not_startable(Some(&over)), not_startable(None)] {
        assert!(why.contains("cannot be resumed right now"), "{why}");
        assert!(!why.contains("nothing left"), "{why}");
    }
}

/// It was proposed, and git is read again for its folder when the yes comes: the reading
/// that has no row for it says so, and not the one of before, where nothing was read.
#[test]
fn a_claim_says_why_by_the_reading_that_has_no_row() {
    let mut world = World::new();
    world.agents = vec![world.agent("s-api", false)];
    let rows = world.scene(false);
    let start = at_the_act(rows, &world.agents, "s-api");
    assert_eq!(
        start.map(|start| start.agent.session_id),
        Ok("s-api".to_owned())
    );
    world.agents[0].unread = true;
    let rows = world.scene(false);
    let why = at_the_act(rows, &world.agents, "s-api").unwrap_err();
    assert!(
        why.contains("git is still read") && why.contains("try again"),
        "{why}"
    );
    // No reading at all: nothing is said of what it has left.
    assert!(nothing_read().contains("cannot be resumed right now"));
}

#[test]
fn only_the_person_starts_one_again() {
    assert!(person_only(&Caller::Person).is_ok());
    assert!(person_only(&Caller::Agent("s-lead".to_owned())).is_err());
    assert!(person_only(&Caller::Unknown(crate::delegation::Doubt::Unread)).is_err());
}

#[test]
fn one_that_runs_again_still_tells_of_those_that_ended_with_it() {
    let mut world = World::new();
    world.launches.push(LaunchRecord {
        id: "l2".to_owned(),
        name: "web".to_owned(),
        session_id: Some("s-web".to_owned()),
        cwd: world.dir.path().to_path_buf(),
        ..LaunchRecord::default()
    });
    world.life = UP;
    world.digest.cuts = vec![NOW - 2 * HOUR];
    let hows = |world: &World| -> Vec<String> {
        let rows = world.rows();
        rows.into_iter().map(|(row, _)| row.how).collect()
    };
    let together = "it ended together with others";
    assert_eq!(hows(&world), [together, together]);
    let mut web = world.agent("s-web", true);
    web.name = Some("web".to_owned());
    world.agents = vec![web];
    assert_eq!(hows(&world), [together]);
}

#[test]
fn a_worker_of_the_branch_of_its_mission_goes_on_in_its_place_until_it_is_done() {
    let mut world = World::new();
    let folder = world.dir.path().join("tests");
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    world.launches[0].seat = Some(volee_proto::records::Seat {
        folder: folder.clone(),
        own: true,
        ..volee_proto::records::Seat::default()
    });
    // Delivered, and at rest: it may get another task.
    world.agents = vec![UiAgent {
        changes: Some(Changes {
            merged: true,
            ..Changes::default()
        }),
        ..world.agent("s-api", false)
    }];
    let row = world.rows().remove(0).0;
    assert_eq!(row.cwd, folder);
    assert!(row.ready(), "{row:?}");
    // Its place is never made again.
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(world.cannot().contains("no longer exists"));
    world.launches[0].done_at = Some(NOW);
    assert_eq!(world.rows(), []);
}

/// A summary kept by a volee before 0.24, without the fields it did not have.
fn as_before(digest: &Digest) -> Digest {
    let mut body = serde_json::to_value(digest).unwrap();
    for field in ["left", "cuts", "started_in", "effort", "tells_ends"] {
        body.as_object_mut().unwrap().remove(field);
    }
    serde_json::from_value(body).unwrap()
}

#[test]
fn an_end_an_older_volee_heard_is_asked_never_taken_for_a_cut() {
    let mut world = World::new();
    world.digest.left.as_mut().unwrap().reason = Some("prompt_input_exit".to_owned());
    assert_eq!(world.rows(), [], "the person ended it");
    world.digest = as_before(&world.digest);
    for (event, life) in [
        ("SessionEnd", RESTARTED),
        // A hook of the session that came in after its end.
        ("SubagentStop", RESTARTED),
        ("SessionEnd", UP),
    ] {
        world.digest.last.as_mut().unwrap().event = event.to_owned();
        world.life = life;
        let row = world.rows().remove(0).0;
        assert!(matches!(row.hold, Some(Hold::Ask(_))), "{event}: {row:?}");
    }
}

#[test]
fn a_worker_whose_start_an_older_volee_heard_goes_on_where_it_worked() {
    let mut world = World::new();
    let folder = world.dir.path().join("api");
    std::fs::create_dir(&folder).unwrap();
    world.digest = as_before(&world.digest);
    world.digest.worked_in = Some(folder.display().to_string());
    assert_eq!(world.rows().remove(0).0.cwd, folder);
}

#[test]
fn a_released_worker_is_not_there_even_linked_by_hand() {
    let mut world = World::new();
    world.launches[0].done_at = Some(NOW);
    world.roles.roles.push(RoleRecord {
        session_id: "s-api".to_owned(),
        name: None,
        role: Role::Worker {
            mission: Some("refunds".to_owned()),
            lead: None,
        },
        source: RoleSource::Linked,
        at: NOW,
    });
    assert_eq!(world.rows(), []);
}

/// git is still read: it may have nothing left to do, and "all" would start it.
#[test]
fn one_that_just_ended_is_proposed_once_git_was_read_for_it() {
    let mut world = World::new();
    world.agents = vec![UiAgent {
        unread: true,
        ..world.agent("s-api", false)
    }];
    assert_eq!(world.scene(false).len(), 0);
    world.agents[0].unread = false;
    assert_eq!(world.scene(false).len(), 1);
    // A daemon that just started shows who was cut before git says anything.
    world.agents[0].unread = true;
    world.whole = false;
    assert_eq!(world.scene(false).len(), 1);
}

/// A stopped worker with no commit whose last turn ended: each thing that may
/// wait for it, or that is not known, has it proposed again.
#[test]
#[allow(clippy::too_many_lines)] // One line or so per case.
fn a_worker_with_nothing_left_to_do_is_only_resumed_by_name() {
    fn world() -> World {
        let mut world = World::new();
        world.digest.prompted = Some(NOW - 4 * HOUR);
        world.digest.ended.as_mut().unwrap().words = Some("Which? I took this.\n\nDone.".into());
        std::fs::create_dir(world.dir.path().join(".git")).unwrap();
        let place = world.dir.path().join("src").display().to_string();
        world.digest.worked_at = Some([place].into());
        world.agents = vec![UiAgent {
            changes: Some(Changes::default()),
            ..world.agent("s-api", false)
        }];
        world
    }
    let done = world();
    let found = done.scene(false);
    assert!(found.len() == 1 && found[0].1, "{found:?}");
    assert!(found[0].0.agent.possible(), "it starts when it is named");
    assert!(!done.scene(true)[0].1, "a message or a decision waits");
    let mut linked = world();
    linked.agents[0].real_folder = Some("/elsewhere".into());
    assert!(linked.scene(false)[0].1, "its hooks name the link too");
    let change = |change: fn(&mut Changes)| {
        let mut world = world();
        change(world.agents[0].changes.as_mut().unwrap());
        world
    };
    let turn = |change: fn(&mut Ended)| {
        let mut world = world();
        change(world.digest.ended.as_mut().unwrap());
        world
    };
    let with = |change: fn(&mut World)| {
        let mut world = world();
        change(&mut world);
        world
    };
    let proposed = vec![
        ("it committed", change(|c| c.ahead = 1)),
        ("a file is not committed", change(|c| c.dirty = true)),
        ("a program ran", turn(|t| t.background = 1)),
        (
            "it asks something",
            turn(|t| t.words = Some("Which one?".into())),
        ),
        (
            "it asked, and said more",
            turn(|t| t.words = Some("Done.\n\nMerge it? I wait for your word.".into())),
        ),
        ("its last words are unknown", turn(|t| t.words = None)),
        (
            "the turn failed",
            turn(|t| t.error = Some("overloaded".into())),
        ),
        (
            "cut in a turn",
            with(|w| w.digest.active = Some((9, NOW - 2 * HOUR))),
        ),
        (
            "a prompt had no answer",
            with(|w| w.digest.prompted = Some(NOW - 2 * HOUR)),
        ),
        ("no turn ended", with(|w| w.digest.ended = None)),
        ("git says nothing", with(|w| w.agents[0].changes = None)),
        (
            "git was read where its last command ran",
            with(|w| w.agents[0].worked_in = Some("/r/api".into())),
        ),
        (
            "where it works is a guess",
            with(|w| w.agents[0].place_guessed = true),
        ),
        (
            "it was in another checkout too",
            with(|w| {
                w.digest.worked_at.as_mut().unwrap().insert("/r".into());
            }),
        ),
        (
            "where it was is unknown",
            with(|w| w.digest.worked_at = None),
        ),
        (
            "what merged is not its work",
            with(|w| {
                w.agents[0].changes.as_mut().unwrap().merged = true;
                w.agents[0].worked_in = Some("/r/api".into());
            }),
        ),
        ("it is not listed", with(|w| w.agents.clear())),
        (
            "it waited",
            with(|w| w.agents[0].waiting_for = Some("permission".into())),
        ),
        (
            "what it delivered is not counted",
            with(|w| {
                w.launches[0].seat = Some(volee_proto::records::Seat {
                    folder: w.dir.path().to_path_buf(),
                    own: true,
                    ..volee_proto::records::Seat::default()
                });
            }),
        ),
        ("a lead", with(|w| w.launches[0].kind = Place::Lead)),
        (
            "a coordinator",
            with(|w| w.launches[0].kind = Place::Mission),
        ),
    ];
    for (why, world) in proposed {
        assert_eq!(world.rows().len(), 1, "{why}");
    }
    // On the branch of the mission itself, no commit is no commit.
    let shared = with(|w| {
        w.launches[0].seat = Some(volee_proto::records::Seat {
            folder: w.dir.path().to_path_buf(),
            ..volee_proto::records::Seat::default()
        });
    });
    assert_eq!(shared.rows(), []);
}
