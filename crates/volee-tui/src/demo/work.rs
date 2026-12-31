//! The missions of the demo that one agent does, and what their keys change:
//! a question answered, a fix finished, and a version ready to be released.

use volee_core::state::AgentState;
use volee_proto::ui::{Changes, MissionCard, Place, Snapshot, UiAgent};
use volee_proto::work::{
    ActParams, Action, Answer, Asker, Change, LeadRenameParams, Origin, RenameParams, Step,
    TreeCard, Version, VersionCard,
};

use super::scene::path;

const MINUTE: i64 = 60_000;

fn done(id: u32, goal: &str, agent: &str, at: (i64, i64), result: &str) -> Action {
    Action {
        id,
        goal: goal.to_owned(),
        by: Asker::person(),
        at: at.0,
        state: Step::Done,
        agent: Some(agent.to_owned()),
        model: Some("opus".to_owned()),
        effort: Some("medium".to_owned()),
        started_by: Some(Asker::person()),
        started_at: Some(at.0),
        done_by: Some(Asker::agent(agent, agent)),
        done_at: Some(at.1),
        result: Some(result.to_owned()),
        ..Action::default()
    }
}

fn proposed(id: u32, goal: &str, agent: &str, at: i64) -> Action {
    Action {
        id,
        goal: goal.to_owned(),
        origin: Origin::Proposed,
        by: Asker::agent(agent, agent),
        at,
        ..Action::default()
    }
}

/// A mission of `repo` and its agent, which has the same name.
fn mission(
    name: &str,
    goal: &str,
    (repo, branch): (&str, &str),
    changes: Option<Changes>,
    actions: Vec<Action>,
) -> (MissionCard, UiAgent) {
    let folder = format!("{}/.claude/worktrees/{branch}", path(repo));
    let since = actions.iter().filter_map(|a| a.done_at).max();
    let agent = UiAgent {
        session_id: name.to_owned(),
        name: Some(name.to_owned()),
        launch: Some(name.to_owned()),
        place: Place::Worker,
        parent: Some("lead".to_owned()),
        mission: Some(name.to_owned()),
        state: Some(AgentState::Idle),
        since,
        alive: true,
        kept: true,
        cwd: folder.clone().into(),
        repo: Some(repo.to_owned()),
        branch: Some(branch.to_owned()),
        base: Some("main".to_owned()),
        base_source: Some("remote-default".to_owned()),
        model: Some("Opus 5.5".to_owned()),
        effort: Some("medium".to_owned()),
        context_percent: Some(14),
        wrote: changes.is_some(),
        changes: Some(changes.unwrap_or_default()),
        ..UiAgent::default()
    };
    let card = MissionCard {
        name: name.to_owned(),
        objective: Some(goal.to_owned()),
        actions,
        trees: vec![TreeCard {
            repo: path(repo).into(),
            branch: branch.to_owned(),
            folder: folder.into(),
            shown: changes.is_some(),
        }],
        parent: Some("lead".to_owned()),
        no_session: true,
        ..MissionCard::default()
    };
    (card, agent)
}

fn wrote(files: u32, insertions: u32, deletions: u32, ahead: u32) -> Changes {
    Changes {
        ahead,
        files,
        insertions,
        deletions,
        ..Changes::default()
    }
}

/// The three of them, with their agents.
pub(super) fn missions(now: i64) -> Vec<(MissionCard, UiAgent)> {
    let at = |from: i64, to: i64| (now - from * MINUTE, now - to * MINUTE);
    let (mut docs, mut writer) = mission(
        "docs-fix",
        "Fix the dead links of the guide",
        ("docs", "docs-fix"),
        Some(wrote(2, 15, 12, 1)),
        vec![done(
            1,
            "Fix the dead links of the guide",
            "docs-fix",
            at(21, 9),
            "The links of the getting started page and of the install page work again.\n\n\
             The link checker ran and passed. The old blog has no replacement: its link is left \
             as it was.",
        )],
    );
    writer.finished = true;
    writer.model = Some("Haiku 4.5".to_owned());
    writer.effort = Some("low".to_owned());
    docs.actions[0].model = Some("haiku".to_owned());
    docs.actions[0].effort = Some("low".to_owned());
    let (mut cart, mut reader) = mission(
        "slow-cart",
        "Why is the cart slow?",
        ("web", "mission/slow-cart"),
        None,
        vec![
            done(
                1,
                "Find why the cart is slow",
                "slow-cart",
                at(16, 7),
                "The cart asks for each product alone: 41 requests for 40 lines.\n\n\
                 One request with all the ids answers in 60 ms instead of 2.1 s.",
            ),
            proposed(2, "Ask for the products in one request", "slow-cart", now),
            proposed(3, "Do the same for the order page", "slow-cart", now),
            proposed(4, "Rename the two cart files", "slow-cart", now),
        ],
    );
    // Launched by the person, without the lead: this one and the version.
    cart.parent = None;
    reader.parent = None;
    let release = Action {
        id: 3,
        goal: "Release 1.4.1".to_owned(),
        by: Asker::person(),
        at: now - 200 * MINUTE,
        release: true,
        ..Action::default()
    };
    let (mut web, mut fixer) = mission(
        "web-1.4.1",
        "Fixes after 1.4.0",
        ("web", "mission/web-1.4.1"),
        Some(wrote(5, 62, 18, 2)),
        vec![
            done(
                1,
                "The total is wrong after a refund",
                "web-1.4.1",
                at(200, 150),
                "The refunded lines are left out of the total, with a test.",
            ),
            done(
                2,
                "The menu stays open on a phone",
                "web-1.4.1",
                at(120, 12),
                "A tap outside closes the menu.",
            ),
            release,
        ],
    );
    web.parent = None;
    fixer.parent = None;
    let version = Version {
        repo: path("web").into(),
        number: "1.4.1".to_owned(),
        v: true,
        tests: Some("passed".to_owned()),
        tests_at: Some(now - 12 * MINUTE),
        changed_at: Some(now - 14 * MINUTE),
        loose: false,
        tagged_at: None,
        instead: None,
        began_at: None,
        tests_clear: None,
    };
    web.version = Some(VersionCard::of(version, &web.actions));
    vec![(docs, writer), (cart, reader), (web, fixer)]
}

/// Gives a mission another name, as the daemon would.
pub(super) fn rename(snapshot: &mut Snapshot, asked: &RenameParams) -> Answer {
    let missions = &mut snapshot.missions;
    if volee_proto::mission::meant(missions, &asked.name)
        .is_some_and(|other| other.name != asked.mission)
    {
        return Answer {
            message: format!("a mission is called {} already", asked.name),
            ..Answer::default()
        };
    }
    let mut open = missions.iter_mut().filter(|card| card.closed_on.is_none());
    let Some(card) = open.find(|card| card.name == asked.mission) else {
        return Answer {
            message: "This mission is closed.".to_owned(),
            ..Answer::default()
        };
    };
    let old = card.called().to_owned();
    card.before.extend(card.shown.take());
    card.before.retain(|name| *name != asked.name);
    card.shown = (asked.name != card.name).then(|| asked.name.clone());
    Answer {
        ok: true,
        message: format!("renamed from {old} to {}", asked.name),
        ..Answer::default()
    }
}

/// Gives a lead another name, as the daemon would: its first name still means it.
pub(super) fn rename_lead(snapshot: &mut Snapshot, asked: &LeadRenameParams) -> Answer {
    let refused = |message: String| Answer {
        message,
        ..Answer::default()
    };
    if let Err(why) = volee_proto::work::check_name(&asked.name) {
        return refused(why);
    }
    let leads = || snapshot.agents.iter().filter(|a| a.place == Place::Lead);
    if leads().any(|a| a.session_id != asked.session_id && a.is_called(&asked.name)) {
        let name = &asked.name;
        return refused(format!(
            "a lead is called {name} already: choose another name"
        ));
    }
    let mut leads = snapshot.agents.iter_mut();
    let lead = leads.find(|a| a.place == Place::Lead && a.session_id == asked.session_id);
    let Some(lead) = lead else {
        return refused("This is not a lead.".to_owned());
    };
    let old = lead.called().unwrap_or_default().to_owned();
    lead.before.extend(lead.shown.take());
    lead.before.retain(|name| *name != asked.name);
    lead.shown = (lead.name.as_deref() != Some(asked.name.as_str())).then(|| asked.name.clone());
    Answer {
        ok: true,
        message: format!("renamed from {old} to {}", asked.name),
        ..Answer::default()
    }
}

/// Changes what a mission has to do, as the daemon would. No agent is started.
pub(super) fn change(snapshot: &mut Snapshot, now: i64, asked: &ActParams) -> Answer {
    let refused = |why: &str| Answer {
        message: why.to_owned(),
        ..Answer::default()
    };
    let mut cards = snapshot.missions.iter_mut();
    let Some(card) = cards.find(|card| card.name == asked.mission) else {
        return refused("This mission is closed.");
    };
    let hand = |agent: &UiAgent| agent.mission.as_deref() == Some(&asked.mission);
    let Some(agent) = snapshot.agents.iter_mut().find(|a| hand(a)) else {
        return refused("This mission has no agent.");
    };
    let busy = card.actions.iter().any(|a| a.state == Step::Doing);
    let mut start = |action: &mut Action, model: Option<&String>, effort: Option<&String>| {
        action.started_by = Some(Asker::person());
        if busy {
            return format!("Action {} starts when the agent is free.", action.id);
        }
        action.state = Step::Doing;
        action.started_at = Some(now);
        action.agent.clone_from(&agent.launch);
        action.model = Some(model.map_or("opus", String::as_str).to_owned());
        action.effort = Some(effort.map_or("medium", String::as_str).to_owned());
        agent.state = Some(AgentState::Working);
        agent.since = Some(now);
        agent.finished = false;
        agent.action = Some(action.id);
        agent.doing = Some("Reading what is asked".to_owned());
        format!("Action {} is started in the demo.", action.id)
    };
    let message = match &asked.what {
        Change::Ask {
            words,
            model,
            effort,
            ..
        } => {
            let mut action = Action {
                id: card.actions.iter().map(|a| a.id).max().unwrap_or(0) + 1,
                goal: words.lines().next().unwrap_or_default().to_owned(),
                by: Asker::person(),
                at: now,
                ..Action::default()
            };
            let said = start(&mut action, model.as_ref(), effort.as_ref());
            card.actions.push(action);
            said
        }
        Change::Start {
            id, model, effort, ..
        } => match card.actions.iter_mut().find(|a| a.id == *id) {
            Some(action) => start(action, model.as_ref(), effort.as_ref()),
            None => return refused("This action is gone."),
        },
        Change::Drop { id } => {
            card.actions.retain(|a| a.id != *id);
            format!("Action {id} is dropped.")
        }
        Change::Move { .. } => "The order stays as it is in the demo.".to_owned(),
        Change::Version { number } => {
            match &mut card.version {
                Some(version) => version.version.number.clone_from(number),
                none => {
                    let release = Action {
                        id: card.actions.iter().map(|a| a.id).max().unwrap_or(0) + 1,
                        origin: Origin::Proposed,
                        by: Asker::person(),
                        at: now,
                        release: true,
                        ..Action::default()
                    };
                    card.actions.push(release);
                    let version = Version {
                        repo: path(agent.repo.as_deref().unwrap_or_default()).into(),
                        number: number.clone(),
                        ..Version::default()
                    };
                    *none = Some(VersionCard::of(version, &card.actions));
                }
            }
            for action in card.actions.iter_mut().filter(|a| a.release) {
                action.goal = format!("Release {number}");
            }
            format!("The version is {number}.")
        }
    };
    if let Some(version) = &mut card.version {
        *version = VersionCard::of(version.version.clone(), &card.actions);
    }
    Answer {
        ok: true,
        message,
        ..Answer::default()
    }
}
