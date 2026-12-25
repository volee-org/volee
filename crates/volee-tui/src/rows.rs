//! Agents as an indented list: which rows, how deep, and what is folded. All
//! lists every tree and folds them; the overview of the Tree lists one and
//! folds nothing. `draw::table` draws both.

use std::collections::BTreeSet;

use volee_proto::ui::{Place, UiAgent};

use crate::app::{App, CLOSED};

/// The heading of the sessions on their own, which folds and is selected as an
/// agent is: no session id looks like this.
pub(crate) const OWN: &str = "\u{1}own";

/// One row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    /// The session, [`OWN`] or [`CLOSED`].
    pub(crate) id: String,
    pub(crate) depth: usize,
    /// Whether it is folded; `None` when it has nothing under it.
    pub(crate) fold: Option<bool>,
    /// How many agents the fold hides, and how many of them wait for the
    /// person.
    pub(crate) hidden: usize,
    pub(crate) waiting: usize,
    /// It is there only to say where a match of the filter is.
    pub(crate) context: bool,
}

/// The agent above `agent`, whatever the filter.
fn above<'a>(app: &'a App, agent: &UiAgent) -> Option<&'a UiAgent> {
    app.agent(agent.parent.as_deref()?)
        .filter(|p| app.listed(p))
}

/// Every agent above `session`, the nearest first.
fn ancestors(app: &App, session: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut at = app.agent(session);
    while let Some(parent) = at.and_then(|agent| above(app, agent)) {
        // A loop in the records cannot hang the interface.
        if parent.session_id == session || found.contains(&parent.session_id) {
            break;
        }
        found.push(parent.session_id.clone());
        at = Some(parent);
    }
    found
}

/// The list being made.
struct Walk<'a> {
    app: &'a App,
    /// The listed agents, those that wait for the person or hold one that does
    /// first, then the most urgent.
    agents: Vec<&'a UiAgent>,
    /// The rows the filter keeps, `None` without one.
    kept: Option<BTreeSet<String>>,
    /// What holds the selection is shown open, whatever its fold says: the
    /// selection never goes out of sight.
    open: BTreeSet<String>,
    /// The agents that have their place, on a row or inside a fold.
    placed: BTreeSet<&'a str>,
    items: Vec<Item>,
}

impl<'a> Walk<'a> {
    fn new(app: &'a App) -> Self {
        let mut agents: Vec<&UiAgent> = app
            .snapshot
            .agents
            .iter()
            .filter(|a| app.listed(a))
            .collect();
        agents.sort_by_cached_key(|a| (!app.calls(a), app.urgency(a)));
        let kept = (!app.filter.is_empty()).then(|| {
            agents
                .iter()
                .filter(|a| app.shown(a))
                .flat_map(|a| {
                    let mut ids = ancestors(app, &a.session_id);
                    ids.push(a.session_id.clone());
                    ids
                })
                .collect()
        });
        let mut open = BTreeSet::new();
        if let Some(on) = &app.selected {
            open.extend(ancestors(app, on));
        }
        Self {
            app,
            agents,
            kept,
            open,
            placed: BTreeSet::new(),
            items: Vec::new(),
        }
    }

    fn keeps(&self, agent: &UiAgent) -> bool {
        self.kept
            .as_ref()
            .is_none_or(|kept| kept.contains(&agent.session_id))
    }

    /// The agents under `agent` that have no place yet: in a loop of the
    /// records, the one that closes it is above already.
    fn under(&self, agent: &UiAgent) -> Vec<&'a UiAgent> {
        self.agents
            .iter()
            .filter(|a| a.parent.as_deref() == Some(&agent.session_id))
            .filter(|a| self.keeps(a) && !self.placed.contains(a.session_id.as_str()))
            .copied()
            .collect()
    }

    /// Puts all that is under `agent` inside its fold: how many, and how many
    /// of them wait.
    fn hide(&mut self, agent: &'a UiAgent) -> (usize, usize) {
        let (mut hidden, mut waiting) = (0, 0);
        for child in self.under(agent) {
            if self.placed.insert(&child.session_id) {
                let (more, wait) = self.hide(child);
                hidden += 1 + more;
                waiting += wait + usize::from(self.app.own_status(child).waits_for_you());
            }
        }
        (hidden, waiting)
    }

    fn folded(&self, id: &str) -> bool {
        self.kept.is_none() && !self.open.contains(id) && self.app.kept.folded.contains(id)
    }

    fn add(&mut self, agent: &'a UiAgent, depth: usize) {
        if !self.placed.insert(&agent.session_id) {
            return;
        }
        let children = self.under(agent);
        let folded = !children.is_empty() && self.folded(&agent.session_id);
        let (hidden, waiting) = if folded { self.hide(agent) } else { (0, 0) };
        self.items.push(Item {
            id: agent.session_id.clone(),
            depth,
            fold: (!children.is_empty()).then_some(folded),
            hidden,
            waiting,
            context: !self.app.shown(agent),
        });
        if !folded {
            for child in children {
                self.add(child, depth + 1);
            }
        }
    }

    /// What closed missions left, by mission, under a heading that is folded
    /// until the person opens it.
    fn add_closed(&mut self) {
        let missions = self.app.closed_missions();
        let agents: Vec<_> = missions.iter().flat_map(|m| &m.agents).copied().collect();
        if agents.is_empty() {
            return;
        }
        let folded = !self.app.closed_unfolded();
        self.items.push(Item {
            id: CLOSED.to_owned(),
            depth: 0,
            fold: Some(folded),
            hidden: if folded { agents.len() } else { 0 },
            waiting: 0,
            context: self.kept.is_some(),
        });
        if !folded {
            for agent in agents {
                self.add(agent, 1);
            }
        }
    }

    /// The sessions on their own, under their heading if `heading`.
    fn add_own(&mut self, own: &[&'a UiAgent], heading: bool) {
        if heading {
            let inside = own
                .iter()
                .any(|a| Some(&a.session_id) == self.app.selected.as_ref());
            let folded = !inside && self.folded(OWN);
            let waits = |a: &&&UiAgent| self.app.own_status(a).waits_for_you();
            let waiting = own.iter().filter(waits).count();
            self.items.push(Item {
                id: OWN.to_owned(),
                depth: 0,
                fold: Some(folded),
                hidden: if folded { own.len() } else { 0 },
                waiting: if folded { waiting } else { 0 },
                context: self.kept.is_some(),
            });
            if folded {
                self.placed
                    .extend(own.iter().map(|a| a.session_id.as_str()));
                return;
            }
        }
        for agent in own {
            self.add(agent, usize::from(heading));
        }
    }
}

/// Every agent of All: the leads and what is under them, then the sessions on
/// their own, before the trees less urgent than them when one waits.
pub(crate) fn all(app: &App) -> Vec<Item> {
    let mut walk = Walk::new(app);
    let agents: Vec<&UiAgent> = walk
        .agents
        .iter()
        .filter(|a| walk.keeps(a) && app.left_under(a).is_none())
        .copied()
        .collect();
    let (own, trees): (Vec<&UiAgent>, Vec<&UiAgent>) = agents
        .iter()
        .copied()
        .filter(|a| above(app, a).is_none())
        .partition(|a| {
            matches!(a.place, Place::Own | Place::Worker)
                && !walk
                    .agents
                    .iter()
                    .any(|b| b.parent.as_deref() == Some(&a.session_id))
        });
    // In a loop of the records nobody is on top: its lead is, or its most
    // urgent. Nobody is ever left out.
    let mut looped: Vec<&UiAgent> = agents
        .into_iter()
        .filter(|a| {
            let above_it = ancestors(app, &a.session_id);
            let top = above_it.last().and_then(|id| app.agent(id));
            above(app, top.unwrap_or(a)).is_some()
        })
        .collect();
    looped.sort_by_key(|a| match a.place {
        Place::Lead => 0,
        Place::Mission => 1,
        _ => 2,
    });
    // Alone in the list, they need no heading.
    let heading = !(own.is_empty() || trees.is_empty() && looped.is_empty());
    let first = own.first().filter(|a| app.calls(a));
    let mut waits = first.map(|a| app.urgency(a));
    for tree in trees.into_iter().chain(looped) {
        if waits
            .as_ref()
            .is_some_and(|own| !app.calls(tree) || *own < app.urgency(tree))
        {
            waits = None;
            walk.add_own(&own, heading);
        }
        walk.add(tree, 0);
    }
    if !own
        .iter()
        .any(|a| walk.placed.contains(a.session_id.as_str()))
        && !own.is_empty()
    {
        walk.add_own(&own, heading);
    }
    walk.add_closed();
    walk.items
}

/// The tree the Tree shows, in its order, nothing folded.
pub(crate) fn tree(app: &App) -> Vec<Item> {
    crate::tree::rows(app)
        .into_iter()
        .filter_map(|row| {
            Some(Item {
                id: row.id?,
                depth: row.depth,
                fold: None,
                hidden: 0,
                waiting: 0,
                context: false,
            })
        })
        .collect()
}

impl App {
    /// `←` in All: folds the row, or goes to what it is under.
    pub(crate) fn fold(&mut self) {
        let items = all(self);
        let Some(at) = items
            .iter()
            .position(|i| Some(&i.id) == self.selected.as_ref())
        else {
            return;
        };
        if items[at].id == CLOSED {
            self.open_closed(false);
        } else if items[at].fold == Some(false) && self.filter.is_empty() {
            self.kept.folded.insert(items[at].id.clone());
        } else if let Some(parent) = items[..at]
            .iter()
            .rev()
            .find(|i| i.depth < items[at].depth && !i.context)
        {
            self.selected = Some(parent.id.clone());
        }
    }

    /// `→` in All: unfolds the row.
    pub(crate) fn unfold(&mut self) {
        // The filter shows no fold: none changes unseen.
        if !self.filter.is_empty() {
            return;
        }
        if self.selected.as_deref() == Some(CLOSED) {
            self.open_closed(true);
        } else if let Some(on) = &self.selected {
            self.kept.folded.remove(on);
        }
    }

    /// Forgets the folds of sessions that are gone for good.
    pub(crate) fn prune_folds(&mut self) {
        let agents = &self.snapshot.agents;
        self.kept
            .prune(|id| id == OWN || agents.iter().any(|a| a.session_id == id));
    }

    /// `↵` on the heading of the sessions on their own.
    pub(crate) fn toggle_own(&mut self) {
        if !self.filter.is_empty() {
            return;
        }
        if !self.kept.folded.remove(OWN) {
            self.kept.folded.insert(OWN.to_owned());
        }
    }

    /// Whether the selection is that heading, and it is there.
    pub(crate) fn on_the_heading(&self) -> bool {
        self.selected.as_deref() == Some(OWN) && all(self).iter().any(|i| i.id == OWN)
    }
}

#[cfg(test)]
mod tests;
