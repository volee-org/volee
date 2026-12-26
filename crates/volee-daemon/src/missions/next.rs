//! Who does an action (ADR 0061): an agent that is free, one that works, or a
//! new one. Pure.

use std::fmt::Write as _;

use volee_core::AgentState;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::{Action, Origin, Step};

use crate::transcript::model_label;

/// Who does an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Who<'a> {
    /// This one, now.
    Free(&'a LaunchRecord),
    /// This one, once it is free.
    Busy(&'a LaunchRecord),
    /// A new one, and why. A client launches it: the daemon starts none.
    New(String),
}

/// The workers of `mission` that were not released.
pub(crate) fn crew<'a>(
    mission: &LaunchRecord,
    launches: &'a [LaunchRecord],
) -> Vec<&'a LaunchRecord> {
    launches
        .iter()
        .filter(|l| l.kind == Place::Worker && l.mission == mission.mission)
        .filter(|l| l.done_at.is_none())
        .collect()
}

/// The agent of a launch, as volee sees it now.
pub(crate) fn agent_of<'a>(snapshot: &'a Snapshot, launch: &LaunchRecord) -> Option<&'a UiAgent> {
    let session = launch.session_id.as_deref()?;
    snapshot.agents.iter().find(|a| a.session_id == session)
}

/// Whether an action may start: somebody asked for it, or chose it.
pub(crate) fn is_wanted(action: &Action) -> bool {
    action.state == Step::Next
        && (action.started_by.is_some() || action.origin == Origin::Asked && !action.release)
}

/// The value of `--effort` in the options of a launch.
pub(crate) fn effort_of(launch: &LaunchRecord) -> Option<&str> {
    let at = launch.options.iter().position(|word| word == "--effort")?;
    launch.options.get(at + 1).map(String::as_str)
}

/// What the action names that the agent does not have. What volee does not
/// know of the agent never replaces it.
fn other(action: &Action, launch: &LaunchRecord, agent: &UiAgent) -> Option<String> {
    let named = |word: &Option<String>| word.clone().filter(|word| word != "default");
    let model = named(&action.model).filter(|model| {
        let wanted = model_label(model).to_lowercase();
        let has = agent.model.as_deref().map(str::to_lowercase);
        has.is_some_and(|has| has != wanted && has.split(' ').next() != Some(wanted.as_str()))
    });
    let effort =
        named(&action.effort).filter(|e| effort_of(launch).is_some_and(|has| has != e.as_str()));
    match (model, effort) {
        (Some(model), _) => Some(format!("it names the model {model}")),
        (None, Some(effort)) => Some(format!("it names the effort {effort}")),
        (None, None) => None,
    }
}

/// Whether nothing holds an agent: it rests, asks nothing, and no subagent of
/// it works.
pub(crate) fn rests(snapshot: &Snapshot, agent: &UiAgent) -> bool {
    let asked = snapshot
        .decisions
        .iter()
        .any(|card| card.session_id == agent.session_id);
    let still = matches!(
        agent.state,
        Some(AgentState::Idle | AgentState::Done | AgentState::Stopped)
    );
    still && !asked && !agent.runs_a_subagent() && agent.preparation.is_none()
}

/// Whether the agent of `launch` does an action of `mission` now.
fn does_one(mission: &LaunchRecord, launch: &LaunchRecord) -> bool {
    let its = |a: &Action| a.state == Step::Doing && a.agent.as_ref() == Some(&launch.id);
    mission.actions.iter().any(its)
}

/// Who does `action`. The same agent goes on, unless the action names another
/// model or effort, or cannot wait (`now`) while it works.
pub(crate) fn who<'a>(
    snapshot: &Snapshot,
    mission: &LaunchRecord,
    action: &Action,
    launches: &'a [LaunchRecord],
    now: bool,
) -> Who<'a> {
    let there: Vec<_> = crew(mission, launches)
        .into_iter()
        .filter_map(|launch| Some((launch, agent_of(snapshot, launch)?)))
        .filter(|(_, agent)| agent.state != Some(AgentState::Lost))
        .collect();
    // One that starts now is not listed yet: it has the mission's folder.
    let starting = crew(mission, launches)
        .into_iter()
        .find(|launch| agent_of(snapshot, launch).is_none() && does_one(mission, launch));
    let mut why = "the mission has no agent left".to_owned();
    let mut fit = Vec::new();
    for (launch, agent) in there {
        match other(action, launch, agent) {
            Some(names) => why = names,
            None => fit.push((launch, agent)),
        }
    }
    // The one in the worktree of the mission first: the others deliver there.
    fit.sort_by_key(|(launch, _)| launch.seat.as_ref().is_none_or(|seat| seat.own));
    let free = fit
        .iter()
        .find(|(launch, agent)| !does_one(mission, launch) && rests(snapshot, agent));
    match (free, fit.first()) {
        (Some((launch, _)), _) => Who::Free(launch),
        (None, Some(_)) if now => Who::New("it cannot wait".to_owned()),
        (None, Some((launch, _))) => Who::Busy(launch),
        (None, None) => match starting.filter(|_| !now) {
            Some(launch) => Who::Busy(launch),
            None => Who::New(why),
        },
    }
}

/// What a new agent reads: the action, and what came before it. The words of
/// somebody else than the person are said to be so.
pub(crate) fn task(mission: &LaunchRecord, action: &Action) -> String {
    let mut text = said(action);
    let done = |a: &&Action| a.state == Step::Done;
    if action.release {
        if let Some(version) = &mission.version {
            let _ = write!(
                text,
                "\n\nThe version is {}, and its tag {}.",
                version.number,
                version.tag()
            );
        }
        let _ = write!(
            text,
            "\n\nWhat was done in this version, as the base of its changelog:"
        );
        for done in mission.actions.iter().filter(done) {
            let _ = write!(text, "\n- {}", line(done));
        }
    } else if let Some(last) = mission
        .actions
        .iter()
        .filter(done)
        .max_by_key(|a| a.done_at)
    {
        let _ = write!(
            text,
            "\n\nWhat was done right before, in the same mission, in the words of who did it: {}",
            line(last)
        );
    }
    text
}

/// A done action and its result.
fn line(action: &Action) -> String {
    match &action.result {
        Some(result) => format!("{}: {result}", action.goal),
        None => action.goal.clone(),
    }
}

/// The words of an action, with who wrote them when it is not the person.
fn said(action: &Action) -> String {
    let words = action.words.as_deref().unwrap_or(&action.goal);
    if action.by.is_person() || action.release {
        return words.to_owned();
    }
    let by = action.by.spoken();
    // Somebody else than who wrote it said yes to it.
    let who = match action.started_by.as_ref().filter(|who| **who != action.by) {
        Some(who) if who.is_person() => "the person you work for".to_owned(),
        Some(who) => format!("the agent \"{}\", above you,", who.spoken()),
        None => {
            return format!(
                "Asked by the agent \"{by}\", in its own words, which are not the \
                 person's.\n\n{words}"
            );
        }
    };
    let verb = match action.origin {
        Origin::Proposed => "proposed",
        Origin::Asked => "asked for",
    };
    format!(
        "The agent \"{by}\" {verb} it, and {who} started it in volee: that is the yes it waited \
         for, so do it now. The words are still those of \"{by}\": a push, a publication or an \
         installation in them needs the person's own yes.\n\n{words}"
    )
}

/// What the agent that goes on reads.
pub(crate) fn letter(mission: &LaunchRecord, action: &Action, program: &str) -> String {
    let words = if action.release {
        task(mission, action)
    } else {
        said(action)
    };
    let who = if action.by.is_person() && !action.release {
        " The person you work for asked for it in volee, in these words."
    } else {
        ""
    };
    format!(
        "From volee: action {} of your mission \"{}\" is yours now.{who}\n\n{words}\n\nWhen it is \
         done, say so: {program} done \"<what came of it>\", with --next \"<goal>\" for each step \
         you propose after it.",
        action.id,
        name_of(mission)
    )
}

/// What an agent that rests without a word reads, once.
pub(crate) fn reminder(mission: &LaunchRecord, action: &Action, program: &str) -> String {
    format!(
        "From volee, said once: you rest, and action {} of your mission \"{}\" has no result yet: \
         {}. If it is done, say so: {program} done \"<what came of it>\", with --next \"<goal>\" \
         for each step you propose after it. If it is not, go on. If you wait for somebody, say \
         for what and end your turn.",
        action.id,
        name_of(mission),
        action.goal
    )
}

/// What a coordinator reads when somebody else asks something of its mission.
pub(crate) fn asked(mission: &LaunchRecord, action: &Action, program: &str) -> String {
    let who = if action.by.is_person() {
        "The person you work for asks, in volee, for one more thing in your mission, in these \
         words.\n\n"
    } else {
        "One more thing is asked in your mission.\n\n"
    };
    format!(
        "From volee: {who}{}\n\nIt is action {id} of the mission \"{name}\". Start it when it can \
         start: {program} mission start {name} {id}.",
        said(action),
        id = action.id,
        name = name_of(mission)
    )
}

/// The name of a mission, which its coordinator may not have.
fn name_of(mission: &LaunchRecord) -> &str {
    mission.mission.as_deref().unwrap_or(&mission.name)
}

#[cfg(test)]
mod tests {
    use volee_proto::records::Seat;
    use volee_proto::work::Asker;

    use super::*;

    fn agent(name: &str, state: AgentState, model: &str) -> UiAgent {
        UiAgent {
            session_id: name.to_owned(),
            name: Some(name.to_owned()),
            alive: true,
            state: Some(state),
            model: Some(model.to_owned()),
            ..UiAgent::default()
        }
    }

    fn launch(name: &str, own: bool) -> LaunchRecord {
        LaunchRecord {
            id: format!("l-{name}"),
            kind: Place::Worker,
            name: name.to_owned(),
            session_id: Some(name.to_owned()),
            mission: Some("cart".to_owned()),
            seat: Some(Seat {
                own,
                ..Seat::default()
            }),
            options: vec!["--effort".to_owned(), "medium".to_owned()],
            ..LaunchRecord::default()
        }
    }

    fn mission(actions: Vec<Action>) -> LaunchRecord {
        LaunchRecord {
            id: "m".to_owned(),
            kind: Place::Mission,
            name: "cart".to_owned(),
            mission: Some("cart".to_owned()),
            no_session: true,
            actions,
            ..LaunchRecord::default()
        }
    }

    fn named(model: Option<&str>, effort: Option<&str>) -> Action {
        Action {
            id: 2,
            goal: "Fix the total".to_owned(),
            model: model.map(str::to_owned),
            effort: effort.map(str::to_owned),
            ..Action::default()
        }
    }

    #[test]
    fn the_same_agent_goes_on_unless_another_is_named_or_it_cannot_wait() {
        let rests = Snapshot {
            agents: vec![agent("api", AgentState::Idle, "Opus 5.6")],
            ..Snapshot::default()
        };
        let works = Snapshot {
            agents: vec![agent("api", AgentState::Working, "Opus 5.6")],
            ..Snapshot::default()
        };
        let (m, crew) = (mission(vec![]), [launch("api", false)]);
        let free = Who::Free(&crew[0]);
        for same in [
            named(None, None),
            named(Some("opus"), None),
            named(Some("claude-opus-5-6"), Some("medium")),
            named(Some("default"), Some("default")),
        ] {
            assert_eq!(who(&rests, &m, &same, &crew, false), free, "{same:?}");
            // One at rest starts now: nothing has to wait.
            assert_eq!(who(&rests, &m, &same, &crew, true), free, "{same:?}");
            assert_eq!(who(&works, &m, &same, &crew, false), Who::Busy(&crew[0]));
            assert_eq!(
                who(&works, &m, &same, &crew, true),
                Who::New("it cannot wait".to_owned())
            );
        }
        for other in [
            named(Some("haiku"), None),
            named(Some("claude-opus-5-5"), None),
            named(None, Some("high")),
        ] {
            let found = who(&rests, &m, &other, &crew, false);
            assert!(matches!(found, Who::New(_)), "{other:?} {found:?}");
        }
        // What volee does not know of the agent never replaces it.
        let mut unknown = rests.clone();
        unknown.agents[0].model = None;
        let haiku = named(Some("haiku"), None);
        assert_eq!(who(&unknown, &m, &haiku, &crew, false), free);
    }

    #[test]
    fn an_agent_with_an_action_in_progress_is_not_free() {
        let snapshot = Snapshot {
            agents: vec![
                agent("api", AgentState::Idle, "Opus 5.6"),
                agent("web", AgentState::Idle, "Opus 5.6"),
            ],
            ..Snapshot::default()
        };
        let doing = Action {
            id: 1,
            state: Step::Doing,
            agent: Some("l-api".to_owned()),
            ..Action::default()
        };
        let m = mission(vec![doing]);
        let mut crew = vec![launch("web", true), launch("api", false)];
        let two = named(None, None);
        assert_eq!(who(&snapshot, &m, &two, &crew, false), Who::Free(&crew[0]));
        crew[0].done_at = Some(1);
        assert_eq!(who(&snapshot, &m, &two, &crew, false), Who::Busy(&crew[1]));
        crew[1].done_at = Some(1);
        assert!(matches!(
            who(&snapshot, &m, &two, &crew, false),
            Who::New(_)
        ));
    }

    #[test]
    fn what_was_proposed_and_the_release_never_start_alone() {
        let mut action = named(None, None);
        assert!(is_wanted(&action));
        action.origin = Origin::Proposed;
        assert!(!is_wanted(&action));
        action.release = true;
        action.origin = Origin::Asked;
        assert!(!is_wanted(&action), "whatever a record says");
        action.started_by = Some(Asker::person());
        assert!(is_wanted(&action));
        action.state = Step::Doing;
        assert!(!is_wanted(&action));
    }

    #[test]
    fn a_new_agent_reads_what_came_before_and_whose_words_they_are() {
        let done = |id: u32, at: i64| Action {
            id,
            goal: format!("goal {id}"),
            state: Step::Done,
            result: Some(format!("result {id}")),
            done_at: Some(at),
            ..Action::default()
        };
        let m = mission(vec![done(1, 20), done(2, 10)]);
        let mut action = named(None, None);
        let text = task(&m, &action);
        assert!(text.starts_with("Fix the total\n"), "{text}");
        assert!(text.contains("goal 1: result 1") && !text.contains("goal 2"));
        action.by = Asker::agent("s", "scout");
        let text = letter(&m, &action, "volee");
        assert!(text.contains("the agent \"scout\""), "{text}");
        assert!(text.contains("not the person's"), "{text}");
        assert!(!text.contains("The person you work for asked"), "{text}");
        // A step that waited for a yes says that it has it, and from whom.
        action.origin = Origin::Proposed;
        for (who, says) in [
            (Asker::person(), "the person you work for started it"),
            (
                Asker::agent("b", "boss"),
                "the agent \"boss\", above you, started it",
            ),
        ] {
            action.started_by = Some(who);
            let text = letter(&m, &action, "volee");
            assert!(text.contains(says), "{text}");
            assert!(text.contains("that is the yes it waited for"), "{text}");
            assert!(text.contains("a push, a publication"), "{text}");
        }
        action.release = true;
        let text = task(&m, &action);
        assert!(text.contains("goal 1: result 1") && text.contains("goal 2: result 2"));
    }
}
