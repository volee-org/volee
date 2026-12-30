//! A fresh coordinator above the agents of a mission that grew (ADR 0084),
//! started by this client: the daemon starts no agent (ADR 0015). It writes
//! that the mission has a coordinator from now on and gives what it knows of
//! the mission; this starts the session, in Claude Code's background, and
//! takes the change back when it does not start.

use volee_proto::act::Acted;
use volee_proto::blocking;
use volee_proto::grow::{BackParams, GrowParams, MissionGrow, MissionGrowBack, free_name};
use volee_proto::ui::{MissionCard, Snapshot};

use super::run::{Done, Unstarted, place, write_brief};
use super::{Kind, Repo, Request, Setup, Where, again, briefs};

/// What a fresh coordinator is started on: what it knows is in its brief.
pub const FIRST_MESSAGE: &str = "You start as the coordinator of a mission that was at work \
     before you came. Read the handover in your instructions, say in a few lines what each agent \
     does and what waits, then end your turn: volee wakes you with their reports.";

/// How long the daemon is given to answer.
const ANSWER: std::time::Duration = std::time::Duration::from_secs(20);

/// What is asked.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    /// The mission, by its name or the one it is called.
    pub mission: String,
    /// `--model` and `--effort`, absent for what volee chooses.
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Nobody asked: the launch of an agent made the mission grow, and the
    /// daemon refuses unless the person set that volee looks after it.
    pub by_setting: bool,
}

/// The open mission `name` names.
fn card<'a>(snapshot: &'a Snapshot, name: &str) -> Option<&'a MissionCard> {
    let open = || snapshot.missions.iter().filter(|m| m.closed_on.is_none());
    open()
        .find(|mission| mission.name == name)
        .or_else(|| open().find(|mission| mission.called() == name))
}

/// Where the coordinator of `card` works: the repositories of the mission, or
/// those of its agents while none has a branch yet.
fn repos(card: &MissionCard, snapshot: &Snapshot, setup: &Setup) -> Vec<Repo> {
    let known = |path: &std::path::Path| {
        let mut repos = setup.repos.iter();
        let known = repos.find(|repo| repo.path == path).cloned();
        known.unwrap_or_else(|| Repo::at(path))
    };
    let mut found: Vec<Repo> = card.trees.iter().map(|tree| known(&tree.repo)).collect();
    if found.is_empty() {
        let of_it = |agent: &&volee_proto::ui::UiAgent| {
            agent.mission.as_deref() == Some(card.name.as_str())
        };
        for agent in snapshot.agents.iter().filter(of_it) {
            let name = agent.repo.as_deref();
            let repo = name.and_then(|name| setup.repos.iter().find(|repo| repo.name == name));
            found.extend(repo.cloned());
        }
    }
    found.dedup_by(|one, other| one.path == other.path);
    found
}

/// The request of the coordinator of `card`, named so that no agent has its
/// name: the first agent of a mission has the name of the mission (ADR 0061).
fn request(
    card: &MissionCard,
    snapshot: &Snapshot,
    setup: &Setup,
    asked: &Asked,
) -> Result<(Request, String), String> {
    let repos = repos(card, snapshot, setup);
    if repos.is_empty() {
        return Err(format!(
            "volee knows no repository of the mission {} yet: its coordinator would start \
             nowhere. Try again once its agent has started",
            card.name
        ));
    }
    let lives = |agent: &&volee_proto::ui::UiAgent| agent.alive && agent.ended.is_none();
    let names = snapshot.agents.iter().filter(lives);
    let taken: Vec<String> = names.filter_map(|agent| agent.name.clone()).collect();
    let parent_name = card.parent.as_ref().and_then(|parent| {
        let mut agents = snapshot.agents.iter();
        let above = agents.find(|agent| &agent.session_id == parent);
        above.and_then(|agent| agent.name.clone())
    });
    let objective = card.objective.clone().filter(|o| !o.trim().is_empty());
    let request = Request {
        kind: Kind::Mission,
        name: card.name.clone(),
        task: objective.unwrap_or_else(|| "none is written: see the handover".to_owned()),
        repos,
        parent: card.parent.clone(),
        parent_name,
        model: asked.model.clone(),
        effort: asked.effort.clone(),
        joins: true,
        ..Request::default()
    };
    Ok((request, free_name(&card.name, &taken)))
}

/// Starts a fresh coordinator above the agents of the mission `asked` names,
/// as `snapshot` shows it. Nothing is stopped; when it does not start, the
/// mission is put back as it was.
pub fn coordinate(asked: &Asked, setup: &Setup, snapshot: &Snapshot) -> Done {
    let title = format!("coordinator above {}", asked.mission);
    let refused = |why: String| Done::refused(title.clone(), why);
    let Some(card) = card(snapshot, &asked.mission) else {
        return refused(format!("no open mission is called {}", asked.mission));
    };
    let Some(id) = card.launch.clone() else {
        return refused(format!(
            "volee does not know the launch of the mission {}",
            card.name
        ));
    };
    let (mut request, name) = match request(card, snapshot, setup, asked) {
        Ok(request) => request,
        Err(why) => return refused(why),
    };
    let chosen = super::choose(&mut request, setup);
    let mut plan = match super::plan(&request, setup, &id, Where::Background) {
        Ok(plan) => plan,
        Err(why) => return refused(why),
    };
    // Its session has a name of its own, and it starts on the handover, not on
    // the objective as a coordinator that opens a mission does.
    let at = plan.argv.iter().position(|word| word == "--name");
    if let Some(word) = at.and_then(|at| plan.argv.get_mut(at + 1)) {
        word.clone_from(&name);
    }
    if let Some(at) = plan.argv.iter().rposition(|word| word == "--") {
        plan.argv.truncate(at);
    }
    plan.record.options = again::options(&plan.argv);
    plan.record.name.clone_from(&name);
    plan.argv
        .extend(["--".to_owned(), FIRST_MESSAGE.to_owned()]);
    let params = GrowParams {
        mission: card.name.clone(),
        name: name.clone(),
        options: plan.record.options.clone(),
        model: request.model.clone(),
        cwd: plan.cwd.clone(),
        by_setting: asked.by_setting,
        by: setup.env.get("CLAUDE_CODE_SESSION_ID").cloned(),
    };
    let grown = match blocking::call::<MissionGrow>(&setup.socket, params, ANSWER) {
        Ok(grown) if grown.ok => grown,
        // The setting does not ask for one here: nothing to say of it.
        Ok(grown) if grown.quiet => {
            let mut done = refused(String::new());
            done.report.lines.clear();
            return done;
        }
        Ok(grown) => return refused(grown.message),
        Err(error) => return refused(format!("no coordinator was started: {error}")),
    };
    // From here the mission waits for its coordinator: a failure gives it back.
    let back = |why: &str| {
        let params = BackParams {
            mission: card.name.clone(),
            failed: Some(why.to_owned()),
            by: setup.env.get("CLAUDE_CODE_SESSION_ID").cloned(),
        };
        match blocking::call::<MissionGrowBack>(&setup.socket, params, ANSWER) {
            Ok(acted) => acted.message,
            Err(error) => format!(
                "the daemon did not answer ({error}): it puts the mission back by itself within \
                 two minutes"
            ),
        }
    };
    let ready = match &mut plan.brief {
        Some((path, text)) => {
            briefs::add(text, &format!("\n{}\n", grown.handover.trim_end()));
            write_brief(path, text)
        }
        None => Ok(()),
    };
    let placed = ready
        .map_err(Unstarted::from)
        .and_then(|()| place(&plan, setup, &[]));
    match placed {
        Ok((mut lines, open)) => {
            lines.insert(0, format!("✓ {}", grown.message));
            lines.extend(chosen.map(|line| format!("model      {line}")));
            let mut done = Done::refused(title, String::new());
            done.ok = true;
            done.report.lines = lines;
            done.open = open;
            done
        }
        // It may have started all the same: the daemon waits for it, and puts
        // the mission back when nobody comes.
        Err(Unstarted { why, may_come }) if may_come => Done::refused(
            title,
            format!(
                "{why}. It may have started all the same: volee waits two minutes for it, then \
                 puts the mission back as it was"
            ),
        ),
        Err(Unstarted { why, .. }) => {
            let said = back(&why);
            Done::refused(title, format!("{why}. {said}"))
        }
    }
}

/// After an agent was launched into `mission`: where the person set that volee
/// looks after it and a fact says that the works depend on each other, this
/// client starts the coordinator in the same go. What it says, and nothing
/// when nothing was started: the advice then stays what it is, a proposal.
pub(super) fn by_setting(setup: &Setup, mission: &str) -> Vec<String> {
    use volee_proto::methods::Empty;
    let Ok(snapshot) =
        blocking::call::<volee_proto::ui::UiSubscribe>(&setup.socket, Empty {}, ANSWER)
    else {
        return Vec::new();
    };
    // A mission with its coordinator, or of this one agent: nothing to ask.
    let alone = |card: &MissionCard| {
        let of_it = |agent: &&volee_proto::ui::UiAgent| {
            agent.alive && agent.mission.as_deref() == Some(card.name.as_str())
        };
        snapshot.agents.iter().filter(of_it).count() == 0
    };
    match card(&snapshot, mission) {
        Some(card) if card.no_session && !alone(card) => {}
        _ => return Vec::new(),
    }
    let asked = Asked {
        mission: mission.to_owned(),
        by_setting: true,
        ..Asked::default()
    };
    let done = coordinate(&asked, setup, &snapshot);
    if !done.ok {
        return unstarted(&done.report.lines);
    }
    done.report.lines
}

/// What the launch that made a mission grow says when the setting asked for a
/// coordinator and none was started: why, in one line. Nothing when the setting
/// did not ask for one.
fn unstarted(why: &[String]) -> Vec<String> {
    if why.is_empty() {
        return Vec::new();
    }
    let why = why.join(". ");
    vec![format!(
        "coordinator none was started by itself: {}",
        why.trim_end_matches('.')
    )]
}

/// The yes to the advice, in the interface: this starts the coordinator, then
/// the daemon takes the answer. What is said is whether it started.
pub(crate) fn on_yes(
    setup: &Setup,
    snapshot: &Snapshot,
    params: volee_proto::practice::AnswerParams,
    does: &volee_proto::grow::Does,
) -> Acted {
    use crate::settings::practice::{Ask, ask};
    let volee_proto::grow::Does::Coordinate { mission } = does;
    let asked = Asked {
        mission: mission.clone(),
        ..Asked::default()
    };
    let start = || {
        let done = coordinate(&asked, setup, snapshot);
        Acted {
            ok: done.ok,
            message: done.report.lines.join(". "),
        }
    };
    in_order(start, || ask(&setup.socket, Ask::Answer(params)))
}

/// Starts, and answers the advice only once that worked: a yes whose start
/// fails spends no advice and sets nothing, "always" included, and the Journal
/// says of no coordinator that it started.
fn in_order(start: impl FnOnce() -> Acted, answer: impl FnOnce() -> Acted) -> Acted {
    let started = start();
    if !started.ok {
        let message = format!(
            "{}. The advice stays as it was, and nothing was set",
            started.message.trim_end_matches('.')
        );
        return Acted { ok: false, message };
    }
    let answered = answer();
    if answered.ok {
        return started;
    }
    let message = format!(
        "{}. Its advice was not answered ({}): answer it again, or leave it, it goes once the \
         coordinator is seen",
        started.message.trim_end_matches('.'),
        answered.message
    );
    Acted { ok: true, message }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use volee_proto::ui::{Place, UiAgent};
    use volee_proto::work::TreeCard;

    use super::*;

    fn snapshot() -> Snapshot {
        let worker = |name: &str| UiAgent {
            session_id: format!("s-{name}"),
            name: Some(name.to_owned()),
            place: Place::Worker,
            mission: Some("refunds".to_owned()),
            repo: Some("shop".to_owned()),
            alive: true,
            ..UiAgent::default()
        };
        Snapshot {
            agents: vec![
                worker("refunds"),
                worker("totals"),
                UiAgent {
                    session_id: "lead".to_owned(),
                    name: Some("lead-shop".to_owned()),
                    place: Place::Lead,
                    alive: true,
                    ..UiAgent::default()
                },
            ],
            missions: vec![MissionCard {
                name: "refunds".to_owned(),
                objective: Some("Refunds end to end".to_owned()),
                launch: Some("m1".to_owned()),
                parent: Some("lead".to_owned()),
                no_session: true,
                ..MissionCard::default()
            }],
            ..Snapshot::default()
        }
    }

    fn setup() -> Setup {
        Setup {
            repos: vec![Repo {
                name: "shop".to_owned(),
                path: PathBuf::from("/code/shop"),
            }],
            ..Setup::default()
        }
    }

    #[test]
    fn the_coordinator_gets_a_free_name_the_objective_and_who_is_above() {
        let snapshot = snapshot();
        let card = card(&snapshot, "refunds").expect("open");
        let (request, name) =
            request(card, &snapshot, &setup(), &Asked::default()).expect("a request");
        // The first agent of the mission has its name.
        assert_eq!(name, "refunds-coordinator");
        assert_eq!(request.name, "refunds");
        assert_eq!(request.task, "Refunds end to end");
        assert_eq!(request.parent.as_deref(), Some("lead"));
        assert_eq!(request.parent_name.as_deref(), Some("lead-shop"));
        // No branch is made yet: the repository of its agents.
        assert_eq!(request.repos[0].path, PathBuf::from("/code/shop"));
        assert!(request.joins);
    }

    #[test]
    fn the_branches_of_the_mission_say_where_it_works() {
        let mut snapshot = snapshot();
        snapshot.missions[0].trees = vec![TreeCard {
            repo: PathBuf::from("/code/other"),
            ..TreeCard::default()
        }];
        let card = card(&snapshot, "refunds").expect("open");
        let found = repos(card, &snapshot, &setup());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, PathBuf::from("/code/other"));
    }

    #[test]
    fn with_no_repository_known_nothing_is_asked_of_the_daemon() {
        let mut snapshot = snapshot();
        snapshot.agents.clear();
        let card = card(&snapshot, "refunds").expect("open");
        let why = request(card, &snapshot, &setup(), &Asked::default()).expect_err("refused");
        assert!(why.contains("no repository"), "{why}");
        assert!(card_is_none(&snapshot));
    }

    fn card_is_none(snapshot: &Snapshot) -> bool {
        card(snapshot, "elsewhere").is_none()
    }

    #[test]
    fn it_joins_an_open_mission_and_keeps_its_launch() {
        let snapshot = snapshot();
        let mut setup = setup();
        setup.busy = super::super::Busy::of(&snapshot);
        setup.claude = "claude".to_owned();
        let card = card(&snapshot, "refunds").expect("open");
        let (request, _) = request(card, &snapshot, &setup, &Asked::default()).expect("a request");
        // The mission is open, and that is why: no "already open" here.
        let plan = super::super::plan(&request, &setup, "m1", Where::Background).expect("a plan");
        assert_eq!(plan.record.id, "m1");
        assert!(!plan.argv.iter().any(|word| word == "-w"));
        let brief = plan.brief.expect("a brief").1;
        assert!(brief.contains("You are the coordinator of the mission \"refunds\""));
        // An ordinary one is still refused.
        let ordinary = Request {
            joins: false,
            ..request
        };
        let why = super::super::plan(&ordinary, &setup, "m2", Where::Background);
        assert!(why.expect_err("refused").contains("already open"));
    }

    #[test]
    fn a_yes_whose_start_fails_is_never_answered() {
        let said = |ok: bool, message: &str| Acted {
            ok,
            message: message.to_owned(),
        };
        let answered = std::cell::Cell::new(0);
        let answer = || {
            answered.set(answered.get() + 1);
            said(true, "noted")
        };
        let done = in_order(|| said(false, "claude said no."), answer);
        assert!(!done.ok);
        assert_eq!(answered.get(), 0);
        assert_eq!(
            done.message,
            "claude said no. The advice stays as it was, and nothing was set"
        );
        // It started: the advice is answered, once.
        let done = in_order(|| said(true, "cart-coordinator started"), answer);
        assert_eq!((done.ok, answered.get()), (true, 1));
        assert_eq!(done.message, "cart-coordinator started");
        // Started, and the daemon gone meanwhile: it is said, and it did start.
        let done = in_order(|| said(true, "started"), || said(false, "no daemon"));
        assert!(done.ok && done.message.contains("was not answered (no daemon)"));
    }

    #[test]
    fn a_coordinator_that_the_setting_asked_and_that_did_not_start_is_said() {
        assert_eq!(unstarted(&[]), Vec::<String>::new());
        let why = ["refused: volee cannot tell who asks.".to_owned()];
        assert_eq!(
            unstarted(&why),
            ["coordinator none was started by itself: refused: volee cannot tell who asks"]
        );
    }
}
