//! The shape of the Tree view: which agents it shows, in which order and how
//! deep. The outline and the cards draw the same rows, and the arrows walk
//! them.

use crate::app::{App, SUBAGENT_LINGER_MS};
use volee_proto::ui::{Place, UiAgent};

/// One line of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    /// The session, `None` for a subagent, which cannot be selected.
    pub(crate) id: Option<String>,
    /// The session it hangs from, and the subagent's position there.
    pub(crate) subagent: Option<(String, usize)>,
    pub(crate) depth: usize,
    /// The links drawn before the name in the outline.
    pub(crate) links: String,
}

/// Whether the line is a mission that is over: it left the tree of its lead,
/// and is drawn beside the others that are to close.
fn apart(app: &App, agent: &UiAgent) -> bool {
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

/// Whether the agent is one of the sessions that hang from nothing and hold
/// nothing: they are shown side by side.
fn alone(app: &App, agent: &UiAgent) -> bool {
    matches!(agent.place, Place::Own | Place::Worker)
        && app.left_under(agent).is_none()
        && parent_of(app, agent).is_none()
        && children(app, agent).is_empty()
}

/// The roots on screen: the tree of the selection, or every session on its
/// own when the selection is one of them, or all that a closed mission left.
pub(crate) fn roots(app: &App) -> Vec<&UiAgent> {
    let selected = app.selected_agent().filter(|a| app.stands(a));
    let urgent = || {
        let urgent = app.urgent();
        let here = urgent.iter().find(|a| !app.to_close(a));
        here.or(urgent.first()).copied()
    };
    let Some(first) = selected.or_else(urgent) else {
        return Vec::new();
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
        return tops;
    }
    let agents = app.snapshot.agents.iter();
    if apart(app, root) {
        let mut over: Vec<&UiAgent> = agents.filter(|a| app.stands(a) && apart(app, a)).collect();
        over.sort_by_key(|a| (App::name(a), a.session_id.clone()));
        return over;
    }
    if !alone(app, root) {
        return vec![root];
    }
    let mut own: Vec<&UiAgent> = app
        .snapshot
        .agents
        .iter()
        .filter(|a| app.stands(a) && alone(app, a) && !apart(app, a))
        .collect();
    // Missions with nobody above them, workers of before the missions, or
    // sessions on their own.
    let kind = |a: &UiAgent| (app.mission_shown(a).is_some(), a.outside_missions());
    own.retain(|a| kind(a) == kind(root));
    own.sort_by_key(|a| (a.background, App::name(a), a.session_id.clone()));
    own
}

/// How many agents the filter shows that are in another tree than the one on
/// screen: the tree has one at a time, the list has them all.
pub(crate) fn elsewhere(app: &App) -> usize {
    if app.filter.is_empty() {
        return 0;
    }
    let here: std::collections::HashSet<&str> = roots(app)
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

/// How many ended drones of `agent` are folded away: older than the lingering
/// ones or past the last few. `.` lists them.
pub(crate) fn folded(app: &App, agent: &UiAgent) -> usize {
    agent.drones.len() - drones(app, agent).len()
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

pub(crate) fn rows(app: &App) -> Vec<Row> {
    let mut rows = Vec::new();
    for root in roots(app) {
        walk(app, root, 0, "", "", &mut rows);
    }
    rows
}

fn walk(app: &App, agent: &UiAgent, depth: usize, own: &str, under: &str, rows: &mut Vec<Row>) {
    // A loop in the records cannot recurse for ever.
    if depth > 6 {
        return;
    }
    rows.push(Row {
        id: Some(agent.session_id.clone()),
        subagent: None,
        depth,
        links: own.to_owned(),
    });
    let subagents = drones(app, agent);
    let children = children(app, agent);
    let total = subagents.len() + children.len();
    let links = |index: usize| {
        let last = index + 1 == total;
        (
            format!("{under}{}", if last { "╰─ " } else { "├─ " }),
            format!("{under}{}", if last { "   " } else { "│  " }),
        )
    };
    for (index, subagent) in subagents.iter().enumerate() {
        rows.push(Row {
            id: None,
            subagent: Some((agent.session_id.clone(), *subagent)),
            depth: depth + 1,
            links: links(index).0,
        });
    }
    for (index, child) in children.iter().enumerate() {
        let (own, under) = links(subagents.len() + index);
        walk(app, child, depth + 1, &own, &under, rows);
    }
}
