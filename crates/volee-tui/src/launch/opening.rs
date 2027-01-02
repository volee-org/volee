//! Opening the mission of a launch (ADR 0093): the daemon judges whether an open
//! one has its subject, and this client does what it says.

use volee_proto::above::{Pick, What};
use volee_proto::blocking::{self, BlockingError};
use volee_proto::methods::Empty;
use volee_proto::mission::display_name;
use volee_proto::practice::PracticeRead;
use volee_proto::records::LaunchRecord;
use volee_proto::subject::{LaunchOpen, More, OpenParams, Opened, Waiting};
use volee_proto::ui::{Place, Snapshot};
use volee_proto::work::Answer;

use super::{Busy, Done, Kind, Plan, Repo, Request, Setup, Where, advice, run};

/// How long the daemon has to say which positions hold.
const POSITIONS: std::time::Duration = std::time::Duration::from_secs(10);

/// What is around a launch, with the positions that hold now. Those of a snapshot are
/// of the last time it was built: a position changed a moment before is not there yet,
/// and the launch followed the old one. A daemon that does not answer leaves them.
fn around(setup: &Setup, snapshot: &Snapshot) -> advice::Around {
    let mut around = advice::Around::of(snapshot);
    if let Ok(now) = blocking::call::<PracticeRead>(&setup.socket, Empty {}, POSITIONS)
        && now.known
    {
        around.said = now.said;
    }
    around
}

/// What a launch says when volee chooses nothing and something was not named: Claude
/// Code then takes what the person set there, or else what it has for the model.
fn your_own(request: &Request) -> Option<String> {
    let what = match (&request.model, &request.effort) {
        (None, None) => "the model and the effort",
        (None, Some(_)) => "the model",
        (Some(_), None) => "the effort",
        (Some(_), Some(_)) => return None,
    };
    (request.kind != Kind::Lead).then(|| {
        format!(
            "{what} of your own Claude Code settings: volee chooses none here (`model_by_task` \
             is `never`)"
        )
    })
}

/// Whether `plan` opens a mission, unless one has its subject.
pub(super) fn opens(plan: &Plan) -> bool {
    match plan.record.kind {
        Place::Mission => true,
        Place::Worker => plan.record.mission.is_none(),
        _ => false,
    }
}

/// Whether the daemon judges `plan` before it is written: it opens a mission, or it
/// names a model or an effort that no action asked for (ADR 0094).
fn is_judged(plan: &Plan) -> bool {
    let more = &plan.opens.more;
    let names = more.model.is_some() || more.effort.is_some();
    let of_an_action = plan.record.action.is_some();
    opens(plan) || plan.opens.yes.is_some() || names && !of_an_action
}

/// What a launch says beside its record. What volee chose is not named.
pub(super) fn of(request: &Request) -> OpenParams {
    let named = |chosen: bool, value: &Option<String>| value.clone().filter(|_| !chosen);
    let (model, effort) = request.chosen;
    OpenParams {
        more: More {
            repos: request.repos.iter().map(|repo| repo.path.clone()).collect(),
            model: named(model, &request.model),
            effort: named(effort, &request.effort),
            worker_model: request.worker_model.clone(),
            worker_effort: request.worker_effort.clone(),
            questions_first: request.questions_first,
        },
        because: request.because.clone(),
        yes: request.yes,
        pick: request.pick,
        subject: request.subject.clone(),
        ..OpenParams::default()
    }
}

/// Asks the daemon to open it. A daemon from before this cannot be asked.
pub(super) fn ask(setup: &Setup, plan: &Plan) -> Result<Opened, BlockingError> {
    let params = OpenParams {
        record: plan.record.clone(),
        ..plan.opens.clone()
    };
    run::once_more::<LaunchOpen>(setup, &params)
}

/// What the daemon gave the launch that opens a mission, if it was asked, and what it
/// says beside that.
type Given = (Option<Result<LaunchRecord, BlockingError>>, Vec<String>);

/// Has `plan` judged, and its mission opened when it is to open one. The error is how the launch
/// ended, when it is not its own agent that starts.
pub(super) fn given(
    title: &str,
    plan: &Plan,
    setup: &Setup,
    adapters: &[Box<dyn volee_mux::Multiplexer>],
) -> Result<Given, Box<Done>> {
    if !is_judged(plan) {
        return Ok((None, Vec::new()));
    }
    let title = title.to_owned();
    match ask(setup, plan) {
        Ok(Opened::Alone { record, said }) => Ok((Some(Ok(*record)), said)),
        Ok(Opened::Joined(answer)) => Err(Box::new(joined(title, *answer, plan, setup, adapters))),
        Ok(Opened::Unsure { message, .. }) => Err(Box::new(run::done(title, false, vec![message]))),
        Ok(Opened::Waits { message, .. }) => {
            Err(Box::new(run::elsewhere(title, true, vec![message])))
        }
        Err(BlockingError::OlderDaemon) => Ok((None, Vec::new())),
        Err(error) => Ok((Some(Err(error)), Vec::new())),
    }
}

/// The launch is an action of an open mission now: starts the agent it needs, if
/// it needs one.
pub(super) fn joined(
    title: String,
    answer: Answer,
    plan: &Plan,
    setup: &Setup,
    adapters: &[Box<dyn volee_mux::Multiplexer>],
) -> Done {
    let lines: Vec<String> = answer.message.lines().map(str::to_owned).collect();
    let Some(agent) = answer.launch else {
        return run::elsewhere(title, answer.ok, lines);
    };
    let mut done = super::for_action(&agent, setup, adapters, plan.place);
    if !done.ok {
        let (mission, action) = (agent.record.mission, agent.record.action);
        done.report.lines.push(format!(
            "The action waits: `{} mission start {} {} --now` launches a new agent for it",
            super::launcher(setup),
            mission.unwrap_or_default(),
            action.unwrap_or_default()
        ));
    }
    done.report.title = title;
    done.report.lines.splice(0..0, lines);
    done.elsewhere = true;
    done
}

/// Launches `request` as `volee launch` does: with the model its words deserve where it
/// names none, and the advice of a launch (ADR 0079), which is never a refusal and says
/// nothing of what the person said "never" to. The error says why it cannot be.
pub fn start(
    mut request: Request,
    setup: &Setup,
    snapshot: &Snapshot,
    adapters: &[Box<dyn volee_mux::Multiplexer>],
    place: Where,
) -> Result<Done, String> {
    let around = around(setup, snapshot);
    let (follows, advice) = advice::for_request(&request, setup, &around);
    // "never" for that practice is the person's own default: nothing is chosen, and
    // what the launch names is still said.
    let (chosen, own) = if follows {
        (super::choose(&mut request, setup), None)
    } else {
        (super::named(&request, setup), your_own(&request))
    };
    let plan = super::plan(&request, setup, &super::new_session_id(), place)?;
    let mut done = super::launch(&plan, setup, adapters);
    if done.ok && !done.elsewhere {
        // The daemon gave it another model than the one named, and said so.
        let is_said = (done.report.lines.iter()).any(|line| line.starts_with("model "));
        let chosen = chosen.into_iter().chain(own).filter(|_| !is_said);
        let chosen = chosen.map(|line| format!("model      {line}"));
        done.report.lines.extend(chosen);
        let advice = advice
            .iter()
            .map(|one| format!("advice     {}", one.line()));
        done.report.lines.extend(advice);
    }
    Ok(done)
}

/// The person lets the launch `waiting` go on: beside the missions that may have its
/// subject, or with what they `pick` of its model or its effort. It is the launch
/// whoever asked wanted.
pub fn open_beside(
    waiting: &Waiting,
    pick: Option<Pick>,
    setup: &Setup,
    snapshot: &Snapshot,
    adapters: &[Box<dyn volee_mux::Multiplexer>],
    place: Where,
) -> Result<Done, String> {
    let setup = Setup {
        busy: Busy::of(snapshot),
        ..setup.clone()
    };
    start(
        said_yes(waiting, pick, snapshot),
        &setup,
        snapshot,
        adapters,
        place,
    )
}

/// The launch that `waiting` is, as the person answers: the same words, under the
/// agent that asked.
fn said_yes(waiting: &Waiting, pick: Option<Pick>, snapshot: &Snapshot) -> Request {
    let (record, more) = (&waiting.record, &waiting.more);
    let (mut model, mut effort) = (more.model.clone(), more.effort.clone());
    if pick == Some(Pick::Table) {
        match waiting.above.as_ref().map(|above| above.what) {
            Some(What::Effort) => effort = Some("high".to_owned()),
            Some(What::Model) => model = None,
            None => {}
        }
    }
    let mut repos: Vec<Repo> = more.repos.iter().map(|path| Repo::at(path)).collect();
    if repos.is_empty() {
        repos.push(Repo::at(&record.cwd));
    }
    let mut agents = snapshot.agents.iter();
    let above = agents.find(|agent| Some(&agent.session_id) == record.parent.as_ref());
    Request {
        kind: match record.kind {
            Place::Mission => Kind::Mission,
            Place::Lead => Kind::Lead,
            _ => Kind::Worker,
        },
        mission: (record.mission.clone()).filter(|_| record.kind == Place::Worker),
        action: record.action,
        name: record.name.clone(),
        task: record.task.clone().unwrap_or_default(),
        repos,
        parent: record.parent.clone(),
        parent_name: above.map(display_name),
        model,
        effort,
        permission_mode: record.permission_mode.clone(),
        lead_answers: record.lead_answers,
        worker_model: more.worker_model.clone(),
        worker_effort: more.worker_effort.clone(),
        questions_first: more.questions_first,
        yes: Some(waiting.id),
        pick,
        ..Request::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use volee_proto::above::Above;

    use volee_core::practice::{Entry, MODEL_BY_TASK, Position, Scope, Source};

    use crate::launch::{choose, new_session_id, plan};

    fn view(position: Position) -> volee_proto::practice::View {
        let mut view = volee_proto::practice::View {
            known: true,
            ..Default::default()
        };
        view.said.entries.push(Entry {
            scope: Scope::All,
            practice: Some(MODEL_BY_TASK.to_owned()),
            position,
            source: Source::Chosen,
            config: None,
        });
        view
    }

    #[test]
    fn a_launch_follows_the_position_that_holds_and_not_the_one_of_the_snapshot() {
        use std::io::{BufRead as _, BufReader, Write as _};

        let dir = tempfile::tempdir().unwrap();
        let setup = Setup {
            socket: dir.path().join("s"),
            ..Setup::default()
        };
        let before = Snapshot {
            practice: view(Position::Never),
            ..Snapshot::default()
        };
        let request = Request {
            name: "texts".to_owned(),
            task: "Write the texts".to_owned(),
            ..Request::default()
        };
        let follows = |around| advice::for_request(&request, &setup, &around).0;
        // Nobody answers: what the snapshot says.
        assert!(!follows(around(&setup, &before)));

        let listener = std::os::unix::net::UnixListener::bind(&setup.socket).unwrap();
        let daemon = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            let asked: serde_json::Value = serde_json::from_str(&line).unwrap();
            let answer = serde_json::json!({"jsonrpc": "2.0", "id": asked["id"],
                "result": view(Position::LookAfter)});
            writeln!(&stream, "{answer}").unwrap();
            asked["method"].clone()
        });
        assert!(follows(around(&setup, &before)));
        assert_eq!(daemon.join().unwrap(), "practice.read");
    }

    #[test]
    fn what_volee_neither_chose_nor_was_told_is_said() {
        let mut request = Request {
            kind: Kind::Worker,
            ..Request::default()
        };
        let said = your_own(&request).unwrap();
        assert!(
            said.starts_with("the model and the effort of your own"),
            "{said}"
        );
        request.model = Some("opus".to_owned());
        assert!(your_own(&request).unwrap().starts_with("the effort of"));
        request.effort = Some("low".to_owned());
        assert_eq!(your_own(&request), None);
    }

    #[test]
    fn what_volee_chose_is_not_said_to_be_named_and_a_yes_is_the_same_launch() {
        let setup = Setup::default();
        let mut request = Request {
            name: "texts".to_owned(),
            task: "Write the texts".to_owned(),
            repos: vec![Repo::at("/work/shop".as_ref())],
            effort: Some("high".to_owned()),
            because: Some("only the words".to_owned()),
            parent: Some("s-boss".to_owned()),
            ..Request::default()
        };
        choose(&mut request, &setup);
        let asked = plan(&request, &setup, &new_session_id(), Where::Background);
        let asked = asked.unwrap();
        assert!(opens(&asked) && asked.record.model.is_some());
        assert_eq!(asked.opens.more.model, None);
        assert_eq!(asked.opens.more.effort.as_deref(), Some("high"));
        assert_eq!(asked.opens.because.as_deref(), Some("only the words"));
        let waiting = Waiting {
            id: 4,
            record: asked.record.clone(),
            more: asked.opens.more.clone(),
            ..Waiting::default()
        };
        let yes = said_yes(&waiting, None, &Snapshot::default());
        assert_eq!((yes.yes, yes.because.as_ref()), (Some(4), None));
        assert_eq!((&yes.name, &yes.task), (&request.name, &request.task));
        assert_eq!((yes.model, &yes.parent), (None, &request.parent));
        // One more in an open mission opens none. It is judged for what it names.
        request.mission = Some("landing".to_owned());
        let more = |request: &Request| {
            plan(request, &setup, &new_session_id(), Where::Background).unwrap()
        };
        assert!(!opens(&more(&request)) && is_judged(&more(&request)));
        request.effort = None;
        assert!(!is_judged(&more(&request)));
    }

    #[test]
    fn what_the_person_picks_is_the_launch_that_was_asked_with_that_alone_changed() {
        let of = |what: What, pick: Pick| {
            let mut waiting = Waiting {
                above: Some(Above {
                    what,
                    ..Above::default()
                }),
                ..Waiting::default()
            };
            (waiting.more.model, waiting.more.effort) =
                (Some("fable".to_owned()), Some("max".to_owned()));
            waiting.record.mission = Some("cart".to_owned());
            waiting.record.kind = Place::Worker;
            let yes = said_yes(&waiting, Some(pick), &Snapshot::default());
            assert_eq!(yes.mission.as_deref(), Some("cart"));
            (yes.model, yes.effort)
        };
        let some = |word: &str| Some(word.to_owned());
        let high = of(What::Effort, Pick::Table);
        assert_eq!(high, (some("fable"), some("high")));
        assert_eq!(of(What::Model, Pick::Table), (None, some("max")));
        assert_eq!(of(What::Model, Pick::Always), (some("fable"), some("max")));
    }
}
