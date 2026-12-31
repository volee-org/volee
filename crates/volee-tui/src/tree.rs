//! Who the Tree view shows, under whom and in which order: every level draws
//! the same agents, and the arrows walk them.

use std::collections::HashSet;

use crate::app::{App, Left, SUBAGENT_LINGER_MS, Status};
use crate::launched;
use crate::trunk::{Kept, Team, Who};
use volee_proto::ui::{Drone, Place, UiAgent};

/// One agent of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    /// The session, `None` for a line that cannot be selected.
    pub(crate) id: Option<String>,
}

/// Whether the line is a mission that is over: it left the tree of its lead,
/// and is drawn beside the others that are to close.
pub(crate) fn apart(app: &App, agent: &UiAgent) -> bool {
    app.to_close(agent) && app.mission_shown(agent).is_some()
}

pub(crate) fn parent_of<'a>(app: &'a App, agent: &UiAgent) -> Option<&'a UiAgent> {
    if apart(app, agent) {
        return None;
    }
    app.agent(agent.parent.as_deref()?)
        .filter(|p| app.stands(p) && app.hangs(agent, p))
}

/// The top of the tree `agent` is in.
fn root_of<'a>(app: &'a App, agent: &'a UiAgent) -> &'a UiAgent {
    let mut current = agent;
    // A loop in the records cannot hang the interface.
    for _ in 0..8 {
        match parent_of(app, current) {
            Some(parent) => current = parent,
            None => break,
        }
    }
    current
}

/// The agents directly under `agent`, missions first, then by name.
pub(crate) fn children<'a>(app: &'a App, agent: &UiAgent) -> Vec<&'a UiAgent> {
    let mut children: Vec<&UiAgent> = app
        .snapshot
        .agents
        .iter()
        .filter(|a| app.hangs(a, agent) && app.stands(a) && !apart(app, a))
        .collect();
    children.sort_by_key(|a| (a.place, App::name(a), a.session_id.clone()));
    children
}

/// Whether nothing on screen is above it. In a loop of the records, one of its
/// agents is taken for the top: none of them is lost.
fn is_top(app: &App, agent: &UiAgent) -> bool {
    let mut least = &agent.session_id;
    let mut above = parent_of(app, agent);
    if above.is_none() {
        return true;
    }
    for _ in 0..app.snapshot.agents.len() {
        let Some(next) = above else {
            return false;
        };
        if next.session_id == agent.session_id {
            return *least == agent.session_id;
        }
        least = least.min(&next.session_id);
        above = parent_of(app, next);
    }
    false
}

/// Agents that are in no tree, shown by themselves when one of them is selected.
pub(crate) struct Group<'a> {
    pub(crate) agents: Vec<&'a UiAgent>,
    /// What they have in common, for the title.
    pub(crate) what: String,
}

/// The group on screen: when the selection is in no tree, or when there is
/// nothing else.
pub(crate) fn group(app: &App) -> Option<Group<'_>> {
    let agents = || app.snapshot.agents.iter().filter(|a| app.stands(a));
    let selected = app.selected_agent().filter(|a| app.stands(a));
    let first = match selected {
        Some(agent) => agent,
        None if agents().any(|a| planted(app, a)) => return None,
        None => agents().next()?,
    };
    let root = root_of(app, first);
    if let Some(from) = app.left_under(root) {
        let left = app.closed_missions();
        let of = left.into_iter().find(|m| m.from == from);
        let agents = of.map_or_else(|| vec![root], |m| m.agents);
        // One under another of them is drawn there, even when the filter leaves that
        // other out.
        let mut tops: Vec<&UiAgent> = Vec::new();
        for agent in agents {
            let top = root_of(app, agent);
            let top = if app.left_under(top) == Some(from) {
                top
            } else {
                agent
            };
            if tops.iter().all(|had| had.session_id != top.session_id) {
                tops.push(top);
            }
        }
        let what = match from {
            Left::Mission(name) => format!("left by {}", app.mission_called(name)),
            Left::Lead(_) => format!("left by {}", from.title()),
        };
        return Some(Group { agents: tops, what });
    }
    apart(app, root).then(|| {
        let mut agents: Vec<&UiAgent> = agents().filter(|a| apart(app, a)).collect();
        agents.sort_by_key(|a| (App::name(a), a.session_id.clone()));
        let what = "to close".to_owned();
        Group { agents, what }
    })
}

/// Whether the agent has a place among the others: nothing left it behind, and
/// its mission is not over.
fn planted(app: &App, agent: &UiAgent) -> bool {
    let root = root_of(app, agent);
    app.left_under(root).is_none() && !apart(app, root)
}

/// Whether it starts a branch: a mission, or an agent with others under it.
fn heads(app: &App, agent: &UiAgent) -> bool {
    app.is_mission(agent) || !children(app, agent).is_empty()
}

/// The top of every tree on screen: the leads, as they were launched, the
/// missions with nobody above them, then the sessions on their own; or one group
/// alone. With a tab per lead, only what the tab shown has.
pub(crate) fn roots(app: &App) -> Vec<&UiAgent> {
    if let Some(group) = group(app) {
        return group.agents;
    }
    let agents = app.snapshot.agents.iter();
    let mut roots: Vec<&UiAgent> = agents
        .filter(|a| app.stands(a) && is_top(app, a) && planted(app, a))
        .collect();
    let kind = |a: &UiAgent| match a.place {
        Place::Lead => 0,
        _ if heads(app, a) => 1,
        _ if a.outside_missions() => 2,
        _ if !a.background => 3,
        _ => 4,
    };
    roots.sort_by_cached_key(|a| {
        // The leads in the order of their tabs, which is that of the rail.
        let launched = (a.place == Place::Lead).then(|| crate::tabs::as_launched(a));
        (kind(a), launched, App::name(a), a.session_id.clone())
    });
    crate::tabs::only_shown(app, roots)
}

/// Who the trunk carries.
pub(crate) struct Shown<'a> {
    pub(crate) who: Who<'a>,
    /// The sides, when they are not those the missions keep: nothing hangs from a
    /// trunk, so both halves of the view are filled.
    pub(crate) spread: Option<Kept>,
}

/// What the two halves of a view without a trunk are known by.
const HALVES: [&str; 2] = ["\u{1}left", "\u{1}right"];

/// The leads, the branches and the sessions on their own, each agent once.
pub(crate) fn shown(app: &App) -> Shown<'_> {
    let mut who = Who::default();
    let mut seen = HashSet::new();
    for root in roots(app) {
        plant(app, root, None, &mut seen, &mut who);
    }
    // Missions nobody leads keep their side as those of a lead do.
    if group(app).is_none() && !(who.leads.is_empty() && who.teams.is_empty()) {
        return Shown { who, spread: None };
    }
    // One in each half in turn, read from left to right.
    let alone = std::mem::take(&mut who.alone);
    for (half, key) in HALVES.into_iter().enumerate() {
        let workers: Vec<&str> = alone.iter().skip(half).step_by(2).copied().collect();
        if !workers.is_empty() {
            who.teams.push(Team {
                key,
                workers,
                ..Team::default()
            });
        }
    }
    let [left, right] = HALVES.map(|key| vec![key.to_owned()]);
    let spread = Some(Kept {
        left,
        right,
        alone: None,
    });
    Shown { who, spread }
}

/// Puts an agent and all that is under it where they go.
fn plant<'a>(
    app: &'a App,
    agent: &'a UiAgent,
    lead: Option<&'a str>,
    seen: &mut HashSet<&'a str>,
    who: &mut Who<'a>,
) {
    let id = agent.session_id.as_str();
    if !seen.insert(id) {
        return;
    }
    if agent.place == Place::Lead {
        who.leads.push(id);
        let mut own = Vec::new();
        for child in children(app, agent) {
            if child.place == Place::Lead || heads(app, child) {
                plant(app, child, Some(id), seen, who);
            } else if seen.insert(&child.session_id) {
                own.push(child);
            }
        }
        if !own.is_empty() {
            who.teams.push(Team {
                key: id,
                lead: Some(id),
                coordinator: None,
                workers: own.iter().map(|a| a.session_id.as_str()).collect(),
                rest: None,
            });
        }
    } else if heads(app, agent) {
        let mut team = vec![agent];
        gather(app, agent, lead, seen, &mut team, who);
        who.teams.push(Team {
            // Another session may coordinate it later: it is the same mission.
            key: agent.mission.as_deref().unwrap_or(id),
            lead,
            coordinator: Some(id),
            workers: team[1..].iter().map(|a| a.session_id.as_str()).collect(),
            rest: rest(app, &team),
        });
    } else {
        who.alone.push(id);
    }
}

/// Everybody under the head of a branch, each after the one it hangs from.
/// A mission among them has a branch of its own.
fn gather<'a>(
    app: &'a App,
    above: &'a UiAgent,
    lead: Option<&'a str>,
    seen: &mut HashSet<&'a str>,
    team: &mut Vec<&'a UiAgent>,
    who: &mut Who<'a>,
) {
    for child in children(app, above) {
        if child.place == Place::Lead || app.is_mission(child) {
            plant(app, child, lead, seen, who);
        } else if seen.insert(&child.session_id) {
            team.push(child);
            gather(app, child, lead, seen, team, who);
        }
    }
}

/// How long everybody in a mission rests before it may be shown as one card.
const REST_MS: i64 = 10 * 60_000;

/// Since when nobody does or wants anything in this mission, once that is long
/// enough.
fn rest(app: &App, team: &[&UiAgent]) -> Option<i64> {
    let mut latest = None;
    for agent in team {
        let status = app.own_status(agent);
        let begins = app.mission_of(agent).is_some_and(|card| {
            card.actions
                .iter()
                .any(volee_proto::work::Action::on_its_way)
        });
        let rests = matches!(status, Status::Idle | Status::Merged | Status::Gone)
            && agent.preparation.is_none()
            && app.opinion_of(agent).is_none()
            && app.decision(&agent.session_id).is_none()
            && !begins
            && programs(app, agent).is_empty();
        if !rests {
            return None;
        }
        // The line above the agents of a mission is no agent: nobody knows more.
        if !crate::missions::facts::is_node(agent) {
            latest = latest.max(Some(agent.since?));
        }
    }
    latest.filter(|since| app.now - since >= REST_MS)
}

/// The mission `agent` works in, or the agent it was launched by, when that is
/// no lead: what `+` opens before the agent itself.
pub(crate) fn chief_of<'a>(app: &'a App, agent: &UiAgent) -> Option<&'a UiAgent> {
    if app.is_mission(agent) {
        return None;
    }
    let mut chief = None;
    let mut above = parent_of(app, agent);
    for _ in 0..app.snapshot.agents.len() {
        let Some(next) = above.filter(|a| a.place != Place::Lead) else {
            break;
        };
        chief = Some(next);
        if app.is_mission(next) {
            break;
        }
        above = parent_of(app, next);
    }
    chief
}

/// What an agent runs, the newest first, after what failed since: a failure is
/// worth a look until the agent launches something again or ends its turn.
pub(crate) fn programs<'a>(app: &App, agent: &'a UiAgent) -> Vec<&'a Drone> {
    let last = agent.drones.iter().map(|d| d.started_at).max();
    let rests = app.own_status(agent) != Status::Working;
    let fresh = |end: i64| {
        let again = last.is_some_and(|started| started > end);
        let over = rests && agent.since.is_none_or(|since| since >= end);
        !again && !over
    };
    let mut kept: Vec<&Drone> = agent
        .drones
        .iter()
        .filter(|drone| match drone.ended_at {
            None => true,
            Some(_) if !launched::failed(drone) => false,
            // The daemon says it itself since 0.31.0.
            Some(_) if drone.how.is_some() => drone.stays,
            Some(end) => fresh(end),
        })
        .collect();
    kept.sort_by_key(|drone| (drone.ended_at.is_none(), -drone.started_at));
    kept
}

/// How many agents the filter shows that have no place on screen: beside the whole
/// tree, those a closed mission left and the missions to close; beside one group,
/// everybody else. The list has them all.
pub(crate) fn elsewhere(app: &App) -> usize {
    if app.filter.is_empty() {
        return 0;
    }
    let here: HashSet<&str> = roots(app)
        .into_iter()
        .flat_map(|root| subtree(app, root))
        .map(|agent| agent.session_id.as_str())
        .collect();
    app.count_of(&app.filter)
        .saturating_sub(here.iter().filter(|id| app.shows(id)).count())
}

/// How many ended drones stay listed under one agent.
const ENDED: usize = 3;

/// The drones listed under `agent`: those running, the newest first, then
/// the last few that just ended. `.` lists them all.
pub(crate) fn drones(app: &App, agent: &UiAgent) -> Vec<usize> {
    let mut listed: Vec<usize> = agent
        .drones
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            app.show_hidden
                || s.ended_at
                    .is_none_or(|end| app.now - end <= SUBAGENT_LINGER_MS)
        })
        .map(|(index, _)| index)
        .collect();
    listed.sort_by_key(|index| {
        let subagent = &agent.drones[*index];
        (
            subagent.ended_at.is_some(),
            -subagent.ended_at.unwrap_or(subagent.started_at),
        )
    });
    if !app.show_hidden {
        let running = listed
            .iter()
            .filter(|index| agent.drones[**index].ended_at.is_none())
            .count();
        listed.truncate(running + ENDED);
    }
    listed
}

/// `agent` and every agent listed under it, in the order of the tree.
pub(crate) fn subtree<'a>(app: &'a App, agent: &'a UiAgent) -> Vec<&'a UiAgent> {
    let mut found = vec![agent];
    let mut at = vec![agent];
    // A loop in the records cannot hang the interface.
    while let Some(next) = at.pop() {
        let place = found.iter().position(|a| a.session_id == next.session_id);
        let mut place = place.map_or(found.len(), |place| place + 1);
        for child in children(app, next) {
            if !found.iter().any(|a| a.session_id == child.session_id) {
                found.insert(place, child);
                at.push(child);
                place += 1;
            }
        }
    }
    found
}

/// The agents of the zoom on `on`, itself first: all those under it, or the
/// missions of a lead, each with its workers on its card, and the workers it
/// has of its own.
pub(crate) fn zoomed<'a>(app: &'a App, on: &'a UiAgent) -> Vec<&'a UiAgent> {
    if on.place != Place::Lead {
        return subtree(app, on);
    }
    let mut found = vec![on];
    found.extend(children(app, on));
    found
}

/// Everybody in the tree, in the order the cards are drawn in, those of a
/// mission shown as one card included.
pub(crate) fn rows(app: &App) -> Vec<Row> {
    let (width, height) = app.room();
    let cards = app.trunk(width.max(1), height.max(1));
    let row = |id: &str| Row {
        id: Some(id.to_owned()),
    };
    cards.plan.everybody().map(row).collect()
}

#[cfg(test)]
mod tests;
