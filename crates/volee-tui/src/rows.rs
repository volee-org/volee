//! Agents as an indented list: which rows, how deep, and what is folded. All
//! lists every tree and folds them; the overview of the Tree lists one and
//! folds nothing. `draw::table` draws both.

use std::collections::BTreeSet;

use volee_proto::ui::{Place, UiAgent};

use crate::app::App;

/// The heading of the sessions on their own, which folds and is selected as an
/// agent is: no session id looks like this.
pub(crate) const OWN: &str = "\u{1}own";

/// One row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Item {
    /// The session, or [`OWN`].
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
        if found.contains(&parent.session_id) || found.len() > 8 {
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
            items: Vec::new(),
        }
    }

    fn keeps(&self, agent: &UiAgent) -> bool {
        self.kept
            .as_ref()
            .is_none_or(|kept| kept.contains(&agent.session_id))
    }

    fn under(&self, agent: &UiAgent) -> Vec<&'a UiAgent> {
        self.agents
            .iter()
            .filter(|a| a.parent.as_deref() == Some(&agent.session_id) && self.keeps(a))
            .copied()
            .collect()
    }

    fn folded(&self, id: &str) -> bool {
        self.kept.is_none() && !self.open.contains(id) && self.app.kept.folded.contains(id)
    }

    fn add(&mut self, agent: &'a UiAgent, depth: usize) {
        // A loop in the records cannot recurse for ever.
        if depth > 8 {
            return;
        }
        let children = self.under(agent);
        let folded = !children.is_empty() && self.folded(&agent.session_id);
        let (mut hidden, mut waiting) = (0, 0);
        if folded {
            for below in self.app.under(&agent.session_id) {
                if self.app.listed(below) {
                    hidden += 1;
                    waiting += usize::from(self.app.own_status(below).waits_for_you());
                }
            }
        }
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
}

/// Every agent of All: the leads and what is under them, then the sessions on
/// their own.
pub(crate) fn all(app: &App) -> Vec<Item> {
    let mut walk = Walk::new(app);
    let roots: Vec<&UiAgent> = walk
        .agents
        .iter()
        .filter(|a| above(app, a).is_none() && walk.keeps(a))
        .copied()
        .collect();
    let (own, trees): (Vec<&UiAgent>, Vec<&UiAgent>) = roots.into_iter().partition(|a| {
        matches!(a.place, Place::Own | Place::Worker)
            && !walk
                .agents
                .iter()
                .any(|b| b.parent.as_deref() == Some(&a.session_id))
    });
    for root in &trees {
        walk.add(root, 0);
    }
    // Alone in the list, they need no heading.
    let heading = !own.is_empty() && !trees.is_empty();
    if heading {
        let inside = own
            .iter()
            .any(|a| Some(&a.session_id) == app.selected.as_ref());
        let folded = !inside && walk.folded(OWN);
        let waiting = own
            .iter()
            .filter(|a| app.own_status(a).waits_for_you())
            .count();
        walk.items.push(Item {
            id: OWN.to_owned(),
            depth: 0,
            fold: Some(folded),
            hidden: if folded { own.len() } else { 0 },
            waiting: if folded { waiting } else { 0 },
            context: walk.kept.is_some(),
        });
        if folded {
            return walk.items;
        }
    }
    for agent in own {
        walk.add(agent, usize::from(heading));
    }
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
        if items[at].fold == Some(false) && self.filter.is_empty() {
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
        if let Some(on) = &self.selected {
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
