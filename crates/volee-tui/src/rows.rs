//! The list, the other shape of the tree (ADR 0071, point 16): which rows, how
//! deep, in which order, and what is folded. `draw::table` draws them.
//!
//! A sort orders brothers only: a family is never split. [`all`] gives the rows
//! the arrows walk; [`lines`] adds what the agents run, which is only read.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use volee_proto::ui::{Drone, Place, UiAgent};

use crate::app::{App, CLOSED, Section};
use crate::kept::Sort;

/// The heading of the sessions on their own, which folds and is selected as an
/// agent is: no session id looks like this.
pub(crate) const OWN: &str = "\u{1}own";

/// The start of the heading of the workers launched before the missions, then
/// the session of the lead they are under, if one is there.
const BEFORE: &str = "\u{1}before:";

/// What a heading of All heads; nothing for an agent and for [`CLOSED`].
pub(crate) fn heads(id: &str) -> Option<Section> {
    if id == OWN {
        return Some(Section::Own);
    }
    id.starts_with(BEFORE).then_some(Section::Before)
}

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
    /// How many of them would like an opinion.
    pub(crate) opinions: usize,
    /// How many things it runs that the fold hides, when it hides nobody.
    pub(crate) runs: usize,
    /// It is there only to say where a match of the filter is.
    pub(crate) context: bool,
}

/// The agent above `agent`, whatever the filter.
fn above<'a>(app: &'a App, agent: &UiAgent) -> Option<&'a UiAgent> {
    app.agent(agent.parent.as_deref()?)
        .filter(|p| app.listed(p) && app.hangs(agent, p))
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

/// The place of every listed agent among its brothers: the smallest comes first.
struct Order<'a> {
    place: BTreeMap<&'a str, usize>,
    /// The places under this one are those of who wants the person, or holds
    /// somebody who does: blocked, or for an opinion. None in the other orders.
    wants: usize,
}

impl Order<'_> {
    fn of(&self, agent: &UiAgent) -> usize {
        let place = self.place.get(agent.session_id.as_str());
        place.copied().unwrap_or(usize::MAX)
    }
}

/// Sorts `agents`, all those listed, and says the place of each: it is worth the
/// first of all those under it, except by name. The filter changes no place, so
/// the rows it leaves keep their order. Every key ends with the session: two
/// agents are never equal, and nothing moves by itself.
fn order<'a>(app: &App, agents: &mut [&'a UiAgent]) -> Order<'a> {
    let sort = app.kept.sort;
    let name = |a: &UiAgent| {
        let title = app.title(a);
        (title.to_lowercase(), title, a.session_id.clone())
    };
    match sort {
        // An opinion comes after what is blocked and before what is to read
        // (ADR 0072), the one asked for the longest ago first. It is what
        // [`App::wanted`] says, of the agent alone: the place of the first one goes
        // up to those above it.
        Sort::Urgency => agents.sort_by_cached_key(|a| {
            let opinion = app.opinion_of(a).map(|card| card.since);
            let call = match opinion {
                _ if app.own_status(a).waits_for_you() => (0, 0),
                Some(since) => (1, since),
                None => (2, 0),
            };
            (call, app.urgency(a))
        }),
        // The change that SINCE counts from, never the last event: the rows would
        // move under the eyes of the person.
        Sort::Latest => agents.sort_by_cached_key(|a| (Reverse(a.since), name(a))),
        Sort::Name => agents.sort_by_cached_key(|a| name(a)),
    }
    let mut place: BTreeMap<&str, usize> = BTreeMap::new();
    for (at, agent) in agents.iter().enumerate() {
        place.insert(&agent.session_id, at);
    }
    let mut wants = 0;
    if sort != Sort::Name {
        for (at, agent) in agents.iter().enumerate() {
            for above in ancestors(app, &agent.session_id) {
                if let Some(place) = place.get_mut(above.as_str()) {
                    *place = at.min(*place);
                }
            }
        }
    }
    if sort == Sort::Urgency {
        let first = agents.iter();
        wants = first
            .take_while(|a| app.own_status(a).waits_for_you() || app.opinion_of(a).is_some())
            .count();
    }
    let order = Order { place, wants };
    agents.sort_by_key(|a| order.of(a));
    order
}

/// What a fold hides.
#[derive(Clone, Copy, Default)]
struct Hidden {
    agents: usize,
    waiting: usize,
    opinions: usize,
}

/// The list being made.
struct Walk<'a> {
    app: &'a App,
    /// The listed agents, in the order of the list.
    agents: Vec<&'a UiAgent>,
    order: Order<'a>,
    /// The rows the filter keeps, who is above them included, `None` without one.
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
        let order = order(app, &mut agents);
        let kept = (!app.filter.is_empty()).then(|| {
            let stands = agents.iter().filter(|a| app.stands(a));
            stands.map(|a| a.session_id.clone()).collect()
        });
        let mut open = BTreeSet::new();
        if let Some(on) = &app.selected {
            open.extend(ancestors(app, on));
        }
        Self {
            app,
            agents,
            order,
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
            .filter(|a| self.app.hangs(a, agent))
            .filter(|a| self.keeps(a) && !self.placed.contains(a.session_id.as_str()))
            .copied()
            .collect()
    }

    /// Puts `agents` and all that is under them inside a fold, and says what it
    /// hides.
    fn hide(&mut self, agents: &[&'a UiAgent]) -> Hidden {
        let mut hidden = Hidden::default();
        for agent in agents {
            if !self.placed.insert(&agent.session_id) {
                continue;
            }
            let below = self.under(agent);
            let more = self.hide(&below);
            let waits = self.app.own_status(agent).waits_for_you();
            let asks = self.app.opinion_of(agent).is_some();
            hidden.agents += 1 + more.agents;
            hidden.waiting += usize::from(waits) + more.waiting;
            hidden.opinions += usize::from(asks) + more.opinions;
        }
        hidden
    }

    fn folded(&self, id: &str) -> bool {
        self.kept.is_none() && !self.open.contains(id) && self.app.kept.folded.contains(id)
    }

    fn add(&mut self, agent: &'a UiAgent, depth: usize) {
        if !self.placed.insert(&agent.session_id) {
            return;
        }
        let children = self.under(agent);
        // A filter shows who it finds, and nothing of what they run.
        let runs = match self.kept {
            None => crate::tree::programs(self.app, agent).len(),
            Some(_) => 0,
        };
        let folds = !children.is_empty() || runs > 0;
        let folded = folds && self.folded(&agent.session_id);
        let hidden = if folded {
            self.hide(&children)
        } else {
            Hidden::default()
        };
        self.items.push(Item {
            id: agent.session_id.clone(),
            depth,
            fold: folds.then_some(folded),
            hidden: hidden.agents,
            waiting: hidden.waiting,
            opinions: hidden.opinions,
            runs: if folded && hidden.agents == 0 {
                runs
            } else {
                0
            },
            context: !self.app.shown(agent),
        });
        if folded {
            return;
        }
        let (before, others): (Vec<&UiAgent>, Vec<&UiAgent>) =
            children.into_iter().partition(|a| a.outside_missions());
        let heading = format!("{BEFORE}{}", agent.session_id);
        let at = self.rank(&before, &others);
        for child in &others[..at] {
            self.add(child, depth + 1);
        }
        self.add_under(heading, &before, depth + 1);
        for child in &others[at..] {
            self.add(child, depth + 1);
        }
    }

    /// Before which of `others` the group goes: the first one less urgent than it
    /// when one of the group wants the person, else after them all. In the other
    /// orders a group is always after them.
    fn rank(&self, group: &[&UiAgent], others: &[&UiAgent]) -> usize {
        let first = group.iter().map(|a| self.order.of(a)).min();
        first
            .filter(|first| *first < self.order.wants)
            .and_then(|first| others.iter().position(|a| first < self.order.of(a)))
            .unwrap_or(others.len())
    }

    /// What closed missions left, by mission, under a heading that is folded
    /// until the person opens it.
    fn add_closed(&mut self) {
        let mut agents = Vec::new();
        for mut mission in self.app.closed_missions() {
            mission.agents.sort_by_key(|a| self.order.of(a));
            agents.extend(mission.agents);
        }
        if agents.is_empty() {
            return;
        }
        let folded = !self.app.closed_unfolded();
        let asks = |a: &&&UiAgent| self.app.opinion_of(a).is_some();
        let opinions = agents.iter().filter(asks).count();
        self.items.push(Item {
            id: CLOSED.to_owned(),
            depth: 0,
            fold: Some(folded),
            hidden: if folded { agents.len() } else { 0 },
            waiting: 0,
            opinions: if folded { opinions } else { 0 },
            runs: 0,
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
            self.add_under(OWN.to_owned(), own, 0);
            return;
        }
        for agent in own {
            self.add(agent, 0);
        }
    }

    /// `agents` under the heading `id`, which folds; nothing without any.
    fn add_under(&mut self, id: String, agents: &[&'a UiAgent], depth: usize) {
        if agents.is_empty() {
            return;
        }
        let inside = |a: &&UiAgent| {
            Some(&a.session_id) == self.app.selected.as_ref() || self.open.contains(&a.session_id)
        };
        let folded = !agents.iter().any(inside) && self.folded(&id);
        let hidden = if folded {
            self.hide(agents)
        } else {
            Hidden::default()
        };
        self.items.push(Item {
            id,
            depth,
            fold: Some(folded),
            hidden: hidden.agents,
            waiting: hidden.waiting,
            opinions: hidden.opinions,
            runs: 0,
            context: self.kept.is_some(),
        });
        if folded {
            return;
        }
        for agent in agents {
            self.add(agent, depth + 1);
        }
    }
}

/// Every agent of the list: the leads and what is under them, then the sessions on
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
                && app.mission_shown(a).is_none()
                && !walk.agents.iter().any(|b| app.hangs(b, a))
        });
    let (before, own): (Vec<&UiAgent>, Vec<&UiAgent>) =
        own.into_iter().partition(|a| a.outside_missions());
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
    let alone = trees.is_empty() && looped.is_empty();
    let heading = !(own.is_empty() || alone);
    let trees: Vec<&UiAgent> = trees.into_iter().chain(looped).collect();
    let (before_at, own_at) = (walk.rank(&before, &trees), walk.rank(&own, &trees));
    // After the last tree, what is left goes in the same order.
    for at in 0..=trees.len() {
        if at == before_at {
            walk.add_under(BEFORE.to_owned(), &before, 0);
        }
        if at == own_at {
            walk.add_own(&own, heading);
        }
        if let Some(tree) = trees.get(at) {
            walk.add(tree, 0);
        }
    }
    walk.add_closed();
    walk.items
}

/// Which lines of the list are on screen.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Roll {
    /// The first one.
    pub(crate) top: usize,
    /// How many there is room for, as last drawn.
    pub(crate) room: usize,
}

/// What a line of the list shows.
#[derive(Clone, Debug)]
pub(crate) enum Shows<'a> {
    Row(Item),
    /// Something `of` runs, or that failed: it is only read. `nth` is its place
    /// among them.
    Run {
        of: &'a str,
        drone: &'a Drone,
        nth: usize,
    },
}

/// One line of the list, and what is drawn before its name.
#[derive(Clone, Debug)]
pub(crate) struct Line<'a> {
    pub(crate) guide: String,
    pub(crate) shows: Shows<'a>,
}

/// The rows of [`all`], each unfolded agent with what it runs after those under
/// it, and the lines that say who is under whom.
pub(crate) fn lines(app: &App) -> Vec<Line<'_>> {
    /// Ends the rows from `depth` on: what they run comes after all of theirs.
    fn end<'a>(
        app: &'a App,
        open: &mut Vec<(usize, String)>,
        depth: usize,
        shown: &mut Vec<(usize, Shows<'a>)>,
    ) {
        while open.last().is_some_and(|(above, _)| *above >= depth) {
            let Some((above, id)) = open.pop() else {
                return;
            };
            let Some(agent) = app.agent(&id) else {
                continue;
            };
            let runs = crate::tree::programs(app, agent).into_iter().enumerate();
            shown.extend(runs.map(|(nth, drone)| {
                let of = agent.session_id.as_str();
                (above + 1, Shows::Run { of, drone, nth })
            }));
        }
    }
    let mut shown: Vec<(usize, Shows)> = Vec::new();
    let mut open: Vec<(usize, String)> = Vec::new();
    for item in all(app) {
        end(app, &mut open, item.depth, &mut shown);
        if item.fold == Some(false) && app.filter.is_empty() {
            open.push((item.depth, item.id.clone()));
        }
        shown.push((item.depth, Shows::Row(item)));
    }
    end(app, &mut open, 0, &mut shown);
    let depths: Vec<usize> = shown.iter().map(|(depth, _)| *depth).collect();
    let guides = guides(&depths);
    let lines = guides.into_iter().zip(shown);
    lines
        .map(|(guide, (_, shows))| Line { guide, shows })
        .collect()
}

/// The lines before each name, two columns for each depth: they say who has
/// somebody else after it under the same one.
fn guides(depths: &[usize]) -> Vec<String> {
    // Read from the end: whether one more comes at each depth.
    let mut more: Vec<bool> = Vec::new();
    let mut guides: Vec<String> = depths
        .iter()
        .rev()
        .map(|&depth| {
            more.resize(depth + 1, false);
            let mut guide: String = more
                .iter()
                .take(depth)
                .skip(1)
                .map(|more| if *more { "│ " } else { "  " })
                .collect();
            if depth > 0 {
                guide.push_str(if more[depth] { "├─" } else { "╰─" });
            }
            more[depth] = true;
            guide
        })
        .collect();
    guides.reverse();
    guides
}

impl App {
    /// The first line on screen in a list with room for `room` of `lines`: the
    /// last one, moved only as much as the selected agent needs to be there. After
    /// the wheel it needs nothing, until a key (ADR 0071).
    pub(crate) fn first_line(&self, lines: &[Line], room: usize) -> usize {
        let top = self.roll.top.min(lines.len().saturating_sub(room));
        let turned = self.zoom.turned.as_ref();
        let wanted = self.selected.as_ref().filter(|id| turned != Some(*id));
        let on = |line: &Line| matches!(&line.shows, Shows::Row(item) if Some(&item.id) == wanted);
        match lines.iter().position(on) {
            Some(at) if at < top => at,
            Some(at) => top.max((at + 1).saturating_sub(room)),
            None => top,
        }
    }

    /// The wheel in the list: it scrolls, and never moves the selection. Nothing
    /// moves while all is on the screen.
    pub(crate) fn turn_list(&mut self, down: bool) {
        const LINES: usize = 3;
        let lines = lines(self).len();
        let top = if down {
            self.roll.top + LINES
        } else {
            self.roll.top.saturating_sub(LINES)
        };
        let top = top.min(lines.saturating_sub(self.roll.room));
        if top != self.roll.top {
            self.roll.top = top;
            self.zoom.turned.clone_from(&self.selected);
        }
    }

    /// `h` in the list: folds the row, or goes to what it is under.
    pub(crate) fn fold(&mut self) {
        let items = all(self);
        let on = |i: &Item| Some(&i.id) == self.selected.as_ref();
        let Some(at) = items.iter().position(on) else {
            return;
        };
        let item = &items[at];
        if item.fold == Some(false) && self.filter.is_empty() {
            if item.id == CLOSED {
                self.open_closed(false);
            } else {
                self.kept.folded.insert(item.id.clone());
            }
            return;
        }
        // Up from one parent to the next: a row less deep may be a cousin.
        let mut depth = item.depth;
        for row in items[..at].iter().rev() {
            if row.depth < depth {
                depth = row.depth;
                if !row.context {
                    self.selected = Some(row.id.clone());
                    return;
                }
            }
        }
    }

    /// `l` in the list: unfolds the row, or goes to the first one under it.
    pub(crate) fn unfold(&mut self) {
        let items = all(self);
        let on = |i: &Item| Some(&i.id) == self.selected.as_ref();
        let Some(at) = items.iter().position(on) else {
            return;
        };
        let item = &items[at];
        if item.fold == Some(true) {
            if item.id == CLOSED {
                self.open_closed(true);
            } else {
                self.kept.folded.remove(&item.id);
            }
            return;
        }
        let under = items[at + 1..].iter();
        let first = under
            .take_while(|row| row.depth > item.depth)
            .find(|row| !row.context);
        if let Some(first) = first {
            self.selected = Some(first.id.clone());
        }
    }

    /// A click on the sign of a row: folds it or unfolds it, and selects it, so
    /// that a fold never hides the selection.
    pub(crate) fn fold_or_open(&mut self, id: &str) {
        if !self.filter.is_empty() {
            self.say("A filter shows all it finds: nothing folds.".to_owned());
            return;
        }
        let Some(item) = all(self).into_iter().find(|item| item.id == id) else {
            return;
        };
        self.selected = Some(item.id.clone());
        let opens = item.fold == Some(true);
        if item.id == CLOSED {
            self.open_closed(opens);
        } else if opens {
            self.kept.folded.remove(&item.id);
        } else {
            self.kept.folded.insert(item.id);
        }
    }

    /// `s` in the list: the next order. The frame says which one, and the
    /// selection stays.
    pub(crate) fn sort_next(&mut self) {
        let at = Sort::ALL.iter().position(|sort| *sort == self.kept.sort);
        let next = at.map_or(0, |at| (at + 1) % Sort::ALL.len());
        self.kept.sort = Sort::ALL[next];
    }

    /// Forgets the folds of sessions that are gone for good.
    pub(crate) fn prune_folds(&mut self) {
        let agents = &self.snapshot.agents;
        // The heading under a lead goes with it.
        self.kept.prune(|id| {
            let of = id.strip_prefix(BEFORE).unwrap_or(id);
            id == OWN || of.is_empty() || agents.iter().any(|a| a.session_id == of)
        });
    }

    /// `↵` on a heading: folds what it heads, or unfolds it.
    pub(crate) fn toggle_heading(&mut self) {
        let Some(id) = self.selected.clone().filter(|_| self.filter.is_empty()) else {
            return;
        };
        if !self.kept.folded.remove(&id) {
            self.kept.folded.insert(id);
        }
    }

    /// Whether the selection is a heading, and it is there.
    pub(crate) fn on_a_heading(&self) -> bool {
        let on = self.selected.as_ref().filter(|id| heads(id).is_some());
        on.is_some_and(|on| all(self).iter().any(|i| &i.id == on))
    }
}

#[cfg(test)]
mod tests;
