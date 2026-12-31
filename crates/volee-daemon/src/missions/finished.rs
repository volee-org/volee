//! A mission that is finished, as far as the screen says it (ADR 0079, 5.14).
//!
//! [`judge`] is the first of two looks, and a pure one: every action done, the
//! version published when the mission prepares one, nobody at work, nothing
//! that waits, nobody writing to it, and all of that for
//! [`CLOSE_AFTER_MS`]. It proves nothing about the work: the second look is the
//! plan of the close itself (`volee mission close --finished`), which reads git
//! and the forge and refuses as soon as anything would stay.
//!
//! A mission that is not finished gets no advice and no line: it is simply
//! under way. Each reason has its sentence all the same, for a log and for the
//! tests.

use volee_core::practice::{Project, Scope};
use volee_proto::letters::LetterState;
use volee_proto::mission::{display_name, holds_open, parts};
use volee_proto::notice::NoticeState;
use volee_proto::ui::{MissionCard, Place, Snapshot, UiAgent};
use volee_proto::work::{self, Action, Step, VersionCard};

/// `close_after`: how long a mission must stay finished, counted from the last
/// change of anything in it, before volee closes it by itself. A default, to
/// become the person's: 10 minutes.
pub(crate) const CLOSE_AFTER_MS: i64 = 10 * 60 * 1000;

/// A mission that looks finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Finished {
    /// The name it was opened with.
    pub(crate) name: String,
    /// What people call it.
    pub(crate) called: String,
    /// Its projects, by name, as far as volee knows them: those of every agent
    /// that was ever listed in it, and of each repository it has a branch in.
    pub(crate) projects: Vec<String>,
    /// Its agents that run and rest: those its close stops.
    pub(crate) rested: Vec<Rested>,
    /// Its agents whose guessed wait volee set aside by itself, by name: nobody
    /// looked at what they seemed to ask.
    pub(crate) forgot: Vec<String>,
    /// Whether that is all of them. Not when a repository of it has no name
    /// volee can prove, or when nothing says where it worked: its close is then
    /// proposed at most.
    pub(crate) sure: bool,
    /// The last change of anything in it.
    pub(crate) since: i64,
    /// The steps an agent proposed in it and nobody started. They hold nothing
    /// for the person's close; by itself, volee does not close past them.
    pub(crate) proposed: usize,
}

impl Finished {
    /// What names this state of the mission: the same one is looked at once.
    pub(crate) fn key(&self) -> String {
        format!("{}@{}", self.name, self.since)
    }
}

/// An agent of a finished mission that rests, and what finds its conversation
/// again once it is stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rested {
    pub(crate) name: String,
    pub(crate) session: String,
    pub(crate) folder: std::path::PathBuf,
}

/// Why a mission is not finished yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NotYet {
    /// It is closed.
    Closed,
    /// It has no action: nothing says what it had to do.
    NoAction,
    /// This many actions are not done.
    Undone(usize),
    /// It prepares a version that is not published.
    NotPublished,
    /// Its agent was stuck on this action, and nobody took it over: it is not done.
    Stuck(u32),
    /// An agent of it works, asks or cannot be placed: the line the close by
    /// hand gives.
    Holds(String),
    /// An agent of it seems to wait, or was interrupted.
    Waits(String),
    /// A message is on its way to an agent of it.
    Written(String),
    /// A report on its agents waits for an agent of it.
    Unread(String),
    /// It was given a coordinator (ADR 0084), which is not seen yet.
    Awaited,
    /// Its coordinator came and is gone, and nobody took it back: what would
    /// be finished without that, for the person to be told.
    Gone(Box<Finished>),
    /// Something changed in it less than `close_after` ago: this many
    /// milliseconds are left.
    Recent(i64),
}

impl NotYet {
    /// Why, in a sentence.
    pub(crate) fn says(&self) -> String {
        match self {
            Self::Closed => "it is closed already".to_owned(),
            Self::NoAction => "no action of it was done: nothing says what it had to do".to_owned(),
            Self::Undone(count) => format!("{count} of its actions are not done"),
            Self::NotPublished => "the version it prepares is not published".to_owned(),
            Self::Stuck(id) => format!("action {id} is stuck, not done"),
            Self::Holds(line) => line.clone(),
            Self::Waits(name) => format!("{name} seems to wait for an answer"),
            Self::Written(name) => format!("a message for {name} is on its way"),
            Self::Unread(name) => format!("{name} did not read a report on its agents yet"),
            Self::Awaited => "its coordinator was asked for and is not seen yet".to_owned(),
            Self::Gone(mission) => format!(
                "its coordinator is gone: take it back with `volee mission coordinate {} --back`, \
                 or start it again",
                mission.name
            ),
            Self::Recent(left) => format!(
                "something changed in it a moment ago: {} s more of quiet",
                left / 1000
            ),
        }
    }
}

/// Whether `mission` looks finished at `now`, quiet for `after`.
pub(crate) fn judge(
    mission: &MissionCard,
    snapshot: &Snapshot,
    now: i64,
    after: i64,
) -> Result<Finished, NotYet> {
    if mission.closed_on.is_some() {
        return Err(NotYet::Closed);
    }
    if mission.actions.is_empty() {
        return Err(NotYet::NoAction);
    }
    let released = (mission.version.as_ref()).is_none_or(VersionCard::released);
    // What an agent gave up on is not done, whatever ended after it.
    if let Some(stuck) = work::stuck_left(&mission.actions).first() {
        return Err(NotYet::Stuck(stuck.id));
    }
    // What was asked or started, as the person's close counts it.
    let undone = work::undone(&mission.actions, released).len();
    if undone > 0 {
        return Err(NotYet::Undone(undone));
    }
    if !released {
        return Err(NotYet::NotPublished);
    }
    let done = |action: &&Action| action.state == Step::Done;
    let proposed = mission.actions.len() - mission.actions.iter().filter(done).count();
    if proposed == mission.actions.len() {
        return Err(NotYet::NoAction);
    }
    if let Some(line) = holds_open(snapshot, &mission.name).into_iter().next() {
        return Err(NotYet::Holds(line));
    }
    let agents = parts(snapshot, &mission.name);
    for agent in &agents {
        let session = &agent.session_id;
        let asks = (snapshot.decisions.iter()).any(|card| card.session_id == *session)
            || (snapshot.lapsed.iter()).any(|lapsed| lapsed.card.session_id == *session);
        if asks
            || agent.waits_for_person.is_some()
            || agent.asks_above.is_some()
            || agent.interrupted.is_some()
        {
            return Err(NotYet::Waits(display_name(agent)));
        }
        if (agent.letter.as_ref()).is_some_and(|letter| letter.state != LetterState::Arrived) {
            return Err(NotYet::Written(display_name(agent)));
        }
        let unread = (agent.report.as_ref()).is_some_and(|report| {
            report.state == NoticeState::Waiting || report.waiting > 0 || report.held.is_some()
        });
        if unread {
            return Err(NotYet::Unread(display_name(agent)));
        }
    }
    let actions = mission.actions.iter().flat_map(|action| {
        [Some(action.at), action.started_at, action.done_at]
            .into_iter()
            .flatten()
    });
    let moved = agents.iter().filter_map(|agent| agent.since);
    // A message of the person, even one that arrived, starts the quiet again.
    let written = (agents.iter()).filter_map(|agent| Some(agent.letter.as_ref()?.created_at));
    // So does a coordinator it was given.
    let since = (actions.chain(moved).chain(written).chain(mission.grew_at))
        .max()
        .unwrap_or(now);
    if now - since < after {
        return Err(NotYet::Recent(after - (now - since)));
    }
    let (projects, sure) = projects_of(mission, snapshot);
    let finished = Finished {
        name: mission.name.clone(),
        called: (mission.shown.clone()).unwrap_or_else(|| mission.name.clone()),
        projects,
        sure,
        rested: (agents.iter())
            .filter(|agent| agent.alive)
            .map(|agent| Rested {
                name: display_name(agent),
                session: agent.session_id.clone(),
                folder: agent.cwd.clone(),
            })
            .collect(),
        forgot: (agents.iter())
            .filter(|agent| agent.forgotten.is_some())
            .map(|agent| display_name(agent))
            .collect(),
        since,
        proposed,
    };
    // Given a coordinator (ADR 0084) that nobody sees: it is on its way, or it
    // came and is gone. Either way the mission stays open; the second is said.
    let above = |agent: &&UiAgent| {
        agent.place == Place::Mission && agent.mission.as_ref() == Some(&mission.name)
    };
    let mut given = snapshot.agents.iter().filter(above);
    if mission.grew_at.is_some() && !given.clone().any(|a| a.alive && a.ended.is_none()) {
        return Err(match given.next() {
            Some(_) => NotYet::Gone(Box::new(finished)),
            None => NotYet::Awaited,
        });
    }
    Ok(finished)
}

/// The projects of `mission` and whether they are all known. They come from
/// what the mission holds, not from who is left in it: every agent listed in it,
/// alive or ended, and each repository it has a branch in, named by an agent
/// that works under that repository. A repository nobody names is not guessed.
pub(crate) fn projects_of(mission: &MissionCard, snapshot: &Snapshot) -> (Vec<String>, bool) {
    let of_it = |agent: &&UiAgent| {
        let name = Some(&mission.name);
        agent.mission.as_ref() == name || agent.left_by.as_ref() == name
    };
    let mut names: Vec<String> = (snapshot.agents.iter())
        .filter(of_it)
        .filter_map(|agent| agent.repo.clone())
        .collect();
    let mut sure = true;
    for tree in &mission.trees {
        let of_tree = (snapshot.agents.iter())
            .filter(|agent| {
                agent.cwd.starts_with(&tree.repo) || agent.cwd.starts_with(&tree.folder)
            })
            .find_map(|agent| agent.repo.clone());
        match of_tree {
            Some(name) => names.push(name),
            None => sure = false,
        }
    }
    names.sort_unstable();
    names.dedup();
    let sure = sure && !names.is_empty();
    (names, sure)
}

impl Finished {
    /// Where the setting is asked for it.
    pub(crate) fn project(&self) -> Project<'_> {
        if self.sure {
            Project::among(&self.projects)
        } else {
            Project::NotSure(&self.projects)
        }
    }

    /// What "always" is offered for: its project when it has one and only one,
    /// and else this mission. Never everything.
    pub(crate) fn always(&self) -> Scope {
        match (&self.projects[..], self.sure) {
            ([one], true) => Scope::Project(one.clone()),
            _ => Scope::Mission(self.name.clone()),
        }
    }

    /// Why volee does not close it by itself, when the person would have
    /// something to look at first. Their own close is not held by it.
    pub(crate) fn held_by_itself(&self) -> Option<String> {
        if let Some(name) = self.forgot.first() {
            // Nobody looked at what it asked: volee only stopped showing it.
            return Some(format!(
                "{name} seemed to wait for you, and volee set it aside by itself once it was \
                 old: nobody looked at it. See it again with `volee waits --back {name}`"
            ));
        }
        (self.proposed > 0).then(|| {
            // Nobody looked at it yet: closing would bury it.
            format!(
                "{} step(s) proposed in it were not started: start one (o on the mission)",
                self.proposed
            )
        })
    }

    /// The project a line of the Journal is filed under.
    pub(crate) fn filed(&self) -> &str {
        match &self.projects[..] {
            [one] => one,
            _ => "",
        }
    }
}

/// The words `volee` is run with to close `mission` when it is entirely over.
/// `stops`: the agents of it that rest may be stopped.
pub(crate) fn words(mission: &str, stops: bool, dry_run: bool, quiet_since: i64) -> Vec<String> {
    let since = quiet_since.to_string();
    // Whatever moved in it after volee judged it quiet is not stopped.
    let mut words = vec![
        "mission",
        "close",
        mission,
        "--finished",
        "--quiet-since",
        &since,
    ];
    if !stops {
        words.push("--stop-nobody");
    }
    if dry_run {
        words.push("--dry-run");
    }
    words.into_iter().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use volee_core::state::AgentState;
    use volee_proto::letters::Letter;
    use volee_proto::ui::{AsksAbove, DecisionCard, UiAgent, WaitsForPerson};
    use volee_proto::work::Origin;

    use super::*;

    const MIN: i64 = 60_000;
    const NOW: i64 = 1_000 * MIN;

    fn action(id: u32, state: Step, done_at: Option<i64>) -> Action {
        Action {
            id,
            state,
            at: NOW - 60 * MIN,
            done_at,
            ..Action::default()
        }
    }

    fn mission() -> MissionCard {
        MissionCard {
            name: "refunds".to_owned(),
            actions: vec![
                action(1, Step::Done, Some(NOW - 30 * MIN)),
                action(2, Step::Done, Some(NOW - 20 * MIN)),
            ],
            ..MissionCard::default()
        }
    }

    fn agent(session: &str) -> UiAgent {
        UiAgent {
            session_id: session.to_owned(),
            name: Some(format!("agent-{session}")),
            mission: Some("refunds".to_owned()),
            repo: Some("shop".to_owned()),
            state: Some(AgentState::Idle),
            since: Some(NOW - 15 * MIN),
            alive: true,
            ..UiAgent::default()
        }
    }

    fn world(agents: Vec<UiAgent>) -> Snapshot {
        Snapshot {
            agents,
            ..Snapshot::default()
        }
    }

    fn judged(mission: &MissionCard, world: &Snapshot) -> Result<Finished, NotYet> {
        judge(mission, world, NOW, CLOSE_AFTER_MS)
    }

    #[test]
    fn every_action_done_and_quiet_for_the_delay_is_finished() {
        let found = judged(&mission(), &world(vec![agent("a"), agent("b")])).unwrap();
        assert_eq!(found.name, "refunds");
        assert_eq!(found.called, "refunds");
        assert_eq!(
            (found.projects.as_slice(), found.sure),
            (&["shop".to_owned()][..], true)
        );
        assert_eq!(found.project(), Project::Named("shop"));
        assert_eq!(found.always(), Scope::Project("shop".to_owned()));
        // The last change of anything: the agents came to rest after the last action.
        assert_eq!(found.since, NOW - 15 * MIN);
        assert_eq!(found.key(), format!("refunds@{}", NOW - 15 * MIN));
        // With no agent left, the actions say since when.
        let alone = judged(&mission(), &world(Vec::new())).unwrap();
        assert_eq!(alone.since, NOW - 20 * MIN);
        // Nothing says where it worked: volee does not know its project.
        assert_eq!((alone.projects.len(), alone.sure), (0, false));
        assert_eq!(alone.project(), Project::NotSure(&[]));
        assert_eq!(alone.always(), Scope::Mission("refunds".to_owned()));
    }

    #[test]
    fn a_mission_under_way_is_not_finished() {
        let mut closed = mission();
        closed.closed_on = Some("2026-12-29".to_owned());
        assert_eq!(judged(&closed, &world(Vec::new())), Err(NotYet::Closed));

        let mut empty = mission();
        empty.actions.clear();
        assert_eq!(judged(&empty, &world(Vec::new())), Err(NotYet::NoAction));

        let mut doing = mission();
        doing.actions.push(action(3, Step::Doing, None));
        doing.actions.push(Action {
            origin: Origin::Asked,
            ..action(4, Step::Next, None)
        });
        assert_eq!(judged(&doing, &world(Vec::new())), Err(NotYet::Undone(2)));

        // A step an agent proposed and nobody started holds nothing, as for the
        // person's close; it is counted, for volee does not close past it alone.
        let mut proposed = mission();
        proposed.actions.push(Action {
            origin: Origin::Proposed,
            ..action(3, Step::Next, None)
        });
        assert_eq!(judged(&proposed, &world(Vec::new())).unwrap().proposed, 1);
        assert_eq!(judged(&mission(), &world(Vec::new())).unwrap().proposed, 0);
        // Only proposals: nothing was ever done in it.
        proposed.actions.retain(|action| action.state != Step::Done);
        assert_eq!(judged(&proposed, &world(Vec::new())), Err(NotYet::NoAction));

        let mut works = agent("a");
        works.state = Some(AgentState::Working);
        let held = judged(&mission(), &world(vec![works])).unwrap_err();
        assert!(
            matches!(&held, NotYet::Holds(line) if line.contains("is working")),
            "{held:?}"
        );
    }

    /// A launch that failed to start waits for a choice of the person: volee closes
    /// nothing over it, and says why.
    #[test]
    fn a_launch_that_failed_to_start_holds_a_finished_mission() {
        let mut failed = agent("late");
        failed.preparation = Some(volee_proto::prepare::Preparation {
            launch: "late".to_owned(),
            phase: volee_proto::prepare::Phase::Failed,
            ..Default::default()
        });
        let held = judged(&mission(), &world(vec![failed])).unwrap_err();
        assert!(
            matches!(&held, NotYet::Holds(line) if line.contains("volee prepare give-up")),
            "{held:?}"
        );
    }

    #[test]
    fn a_stuck_action_nobody_took_over_keeps_its_mission_open_whatever_ended_since() {
        // Its agent said stuck on action 1, and another ended action 2 after it.
        let mut stuck = mission();
        stuck.actions[0].stuck = true;
        assert_eq!(judged(&stuck, &world(Vec::new())), Err(NotYet::Stuck(1)));
        assert_eq!(NotYet::Stuck(1).says(), "action 1 is stuck, not done");
        // The last one, the same.
        let mut last = mission();
        last.actions[1].stuck = true;
        assert_eq!(judged(&last, &world(Vec::new())), Err(NotYet::Stuck(2)));
        // A fresh agent did the action proposed for it: taken over.
        stuck.actions.push(Action {
            key: Some("stuck-1".to_owned()),
            fresh: true,
            ..action(3, Step::Done, Some(NOW - 12 * MIN))
        });
        assert!(judged(&stuck, &world(Vec::new())).is_ok());
        // The person said that it is done after all.
        last.actions[1].stuck = false;
        assert!(judged(&last, &world(Vec::new())).is_ok());
    }

    #[test]
    fn a_version_that_is_not_published_keeps_its_mission_open() {
        let mut version = mission();
        version.version = Some(VersionCard::default());
        assert_eq!(
            judged(&version, &world(Vec::new())),
            Err(NotYet::NotPublished)
        );
    }

    #[test]
    fn a_question_a_wait_or_a_guess_keeps_it_open() {
        let waits = |change: &dyn Fn(&mut UiAgent)| {
            let mut one = agent("a");
            change(&mut one);
            judged(&mission(), &world(vec![one]))
        };
        let name = || Err(NotYet::Waits("agent-a".to_owned()));
        // Even a guess: closing would answer it for the person.
        assert_eq!(
            waits(&|a| a.waits_for_person = Some(WaitsForPerson::default())),
            name()
        );
        assert_eq!(
            waits(&|a| a.asks_above = Some(AsksAbove::default())),
            name()
        );
        assert_eq!(waits(&|a| a.interrupted = Some(NOW)), name());
        // A permission of an agent that works is said by the close itself.
        let mut asking = world(vec![agent("a")]);
        let card = serde_json::json!({
            "id": "d1", "kind": "permission", "session_id": "a", "tool_name": "Bash",
            "summary": "ls", "tool_input": {}, "suggestions": [], "questions": null,
            "created_at": 1, "expires_at": 2,
        });
        (asking.decisions).push(serde_json::from_value::<DecisionCard>(card).unwrap());
        assert!(judged(&mission(), &asking).is_err());
    }

    #[test]
    fn a_mission_whose_coordinator_is_awaited_is_not_finished() {
        // It was just given a coordinator, and nobody coordinates it yet.
        let mut grown = mission();
        grown.grew_at = Some(NOW - 30 * MIN);
        assert_eq!(
            judged(&grown, &world(vec![agent("a")])),
            Err(NotYet::Awaited)
        );
        // One that ended, or that is of another mission, is not it.
        let mut gone = agent("c");
        gone.place = Place::Mission;
        gone.alive = false;
        let mut other = agent("d");
        other.place = Place::Mission;
        other.mission = Some("orders".to_owned());
        let seen = world(vec![agent("a"), other.clone()]);
        assert_eq!(judged(&grown, &seen), Err(NotYet::Awaited));
        // It came and is gone: still not finished, and the words say what is
        // true and what to do, with what would be closed.
        let seen = world(vec![agent("a"), gone, other]);
        let Err(NotYet::Gone(left)) = judged(&grown, &seen) else {
            panic!("{:?}", judged(&grown, &seen));
        };
        assert_eq!((left.name.as_str(), left.rested.len()), ("refunds", 1));
        let says = NotYet::Gone(left).says();
        assert!(says.contains("its coordinator is gone"), "{says}");
        assert!(
            says.contains("volee mission coordinate refunds --back"),
            "{says}"
        );
        // While anything else keeps it open, that is what is said.
        let mut undone = grown.clone();
        undone.actions[1].state = Step::Next;
        let mut gone = agent("c");
        gone.place = Place::Mission;
        gone.ended = Some(volee_proto::ui::Ended::ByThePerson);
        let seen = world(vec![agent("a"), gone]);
        assert!(matches!(judged(&undone, &seen), Err(NotYet::Undone(_))));
        assert!(matches!(judged(&grown, &seen), Err(NotYet::Gone(_))));
        // It is seen: the mission is judged as any coordinated one, and giving it
        // a coordinator was a change of it.
        let mut coordinator = agent("c");
        coordinator.place = Place::Mission;
        let seen = world(vec![agent("a"), coordinator]);
        assert!(judged(&grown, &seen).is_ok());
        grown.grew_at = Some(NOW - MIN);
        assert!(matches!(judged(&grown, &seen), Err(NotYet::Recent(_))));
    }

    #[test]
    fn a_report_its_agent_did_not_read_keeps_the_mission_open() {
        use volee_proto::report::ReportView;
        let reported = |state: NoticeState, waiting: usize| {
            let mut above = agent("a");
            above.report = Some(ReportView {
                state,
                summary: String::new(),
                created_at: 0,
                via: None,
                why: None,
                waiting,
                held: None,
            });
            judged(&mission(), &world(vec![above]))
        };
        let unread = Err(NotYet::Unread("agent-a".to_owned()));
        assert_eq!(reported(NoticeState::Waiting, 0), unread);
        assert_eq!(reported(NoticeState::Delivered, 2), unread);
        // A report it has read holds nothing.
        assert!(reported(NoticeState::Delivered, 0).is_ok());
        let says = NotYet::Unread("agent-a".to_owned()).says();
        assert_eq!(says, "agent-a did not read a report on its agents yet");
    }

    #[test]
    fn a_message_of_the_person_starts_the_quiet_again() {
        let mut written = agent("a");
        written.letter = Some(Letter {
            state: LetterState::Waiting,
            created_at: NOW - MIN,
            ..Letter::default()
        });
        assert_eq!(
            judged(&mission(), &world(vec![written.clone()])),
            Err(NotYet::Written("agent-a".to_owned()))
        );
        // Arrived, it still counts as a change: the agent may answer it.
        if let Some(letter) = &mut written.letter {
            letter.state = LetterState::Arrived;
        }
        assert_eq!(
            judged(&mission(), &world(vec![written])),
            Err(NotYet::Recent(9 * MIN))
        );
    }

    #[test]
    fn the_delay_counts_from_the_last_change_of_anything() {
        let mut fresh = agent("a");
        fresh.since = Some(NOW - 4 * MIN);
        assert_eq!(
            judged(&mission(), &world(vec![fresh])),
            Err(NotYet::Recent(6 * MIN))
        );
        let mut just = mission();
        just.actions[1].done_at = Some(NOW - CLOSE_AFTER_MS);
        assert!(judged(&just, &world(Vec::new())).is_ok());
        just.actions[1].done_at = Some(NOW - CLOSE_AFTER_MS + 1);
        assert_eq!(judged(&just, &world(Vec::new())), Err(NotYet::Recent(1)));
    }

    #[test]
    fn the_projects_of_a_mission_are_all_of_them_and_not_those_of_who_is_left() {
        use volee_proto::work::TreeCard;
        // Two projects: both, and "always" is for this mission, never for everything.
        let mut other = agent("b");
        other.repo = Some("site".to_owned());
        let found = judged(&mission(), &world(vec![agent("a"), other])).unwrap();
        assert_eq!(found.projects, ["shop", "site"]);
        assert!(found.sure);
        assert!(matches!(found.project(), Project::Several(names) if names.len() == 2));
        assert_eq!(found.always(), Scope::Mission("refunds".to_owned()));

        // An agent that ended or left is still of the mission.
        let mut ended = agent("a");
        ended.alive = false;
        ended.state = None;
        ended.since = None;
        let mut moved = agent("b");
        moved.repo = Some("site".to_owned());
        moved.mission = Some("orders".to_owned());
        moved.left_by = Some("refunds".to_owned());
        let found = judged(&mission(), &world(vec![ended, moved])).unwrap();
        assert_eq!(found.projects, ["shop", "site"]);

        // A repository of the mission that nobody names: not all are known.
        let mut branched = mission();
        branched.trees = vec![TreeCard {
            repo: "/work/tools".into(),
            branch: "mission/refunds".to_owned(),
            folder: "/work/tools/.claude/worktrees/refunds".into(),
            shown: true,
        }];
        let found = judged(&branched, &world(vec![agent("a")])).unwrap();
        assert_eq!(
            (found.projects.as_slice(), found.sure),
            (&["shop".to_owned()][..], false)
        );
        assert_eq!(found.project(), Project::NotSure(&["shop".to_owned()]));
        assert_eq!(found.always(), Scope::Mission("refunds".to_owned()));
        // An agent of another mission that works under that repository names it.
        let mut neighbour = agent("z");
        neighbour.mission = Some("orders".to_owned());
        neighbour.repo = Some("tools".to_owned());
        neighbour.cwd = "/work/tools/src".into();
        let found = judged(&branched, &world(vec![agent("a"), neighbour])).unwrap();
        assert_eq!(found.projects, ["shop", "tools"]);
        assert!(found.sure);
    }

    #[test]
    fn a_wait_volee_set_aside_by_itself_still_keeps_it_from_closing_by_itself() {
        // Nobody looked at what the agent seemed to ask: volee forgot it itself.
        let mut waits = agent("a");
        waits.forgotten = Some(NOW - 30 * MIN);
        let found = judged(&mission(), &world(vec![waits, agent("b")])).unwrap();
        assert_eq!(found.forgot, ["agent-a"]);
        let why = found.held_by_itself().unwrap();
        assert!(why.contains("agent-a seemed to wait for you"), "{why}");
        assert!(why.contains("volee set it aside by itself"), "{why}");
        assert!(why.contains("`volee waits --back agent-a`"), "{why}");
        // A wait the person set aside, or answered, holds nothing.
        let found = judged(&mission(), &world(vec![agent("a")])).unwrap();
        assert_eq!((found.forgot.len(), found.held_by_itself()), (0, None));
        // An agent of another mission is not its business.
        let mut other = agent("z");
        other.mission = Some("orders".to_owned());
        other.forgotten = Some(NOW - 30 * MIN);
        let found = judged(&mission(), &world(vec![agent("a"), other])).unwrap();
        assert_eq!(found.held_by_itself(), None);
    }

    #[test]
    fn every_reason_has_its_sentence() {
        let reasons = [
            NotYet::Closed,
            NotYet::NoAction,
            NotYet::Undone(2),
            NotYet::NotPublished,
            NotYet::Stuck(2),
            NotYet::Holds("agent-a is working.".to_owned()),
            NotYet::Waits("agent-a".to_owned()),
            NotYet::Written("agent-a".to_owned()),
            NotYet::Unread("agent-a".to_owned()),
            NotYet::Awaited,
            NotYet::Recent(30_000),
        ];
        for reason in reasons {
            assert_ne!(reason.says(), "", "{reason:?}");
        }
        assert_eq!(NotYet::Undone(2).says(), "2 of its actions are not done");
    }

    #[test]
    fn the_command_is_the_close_of_the_person_and_never_removes_by_consent() {
        assert_eq!(
            words("refunds", false, true, 7),
            [
                "mission",
                "close",
                "refunds",
                "--finished",
                "--quiet-since",
                "7",
                "--stop-nobody",
                "--dry-run"
            ]
        );
        assert_eq!(
            words("refunds", true, false, 7),
            [
                "mission",
                "close",
                "refunds",
                "--finished",
                "--quiet-since",
                "7"
            ]
        );
        for stops in [true, false] {
            for dry_run in [true, false] {
                let words = words("refunds", stops, dry_run, 7);
                assert!(!words.iter().any(|word| word == "--remove"));
                assert!(!words.iter().any(|word| word == "--frozen"));
                assert!(!words.iter().any(|word| word == "--undone"));
            }
        }
    }
}
