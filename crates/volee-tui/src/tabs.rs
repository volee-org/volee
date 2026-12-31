//! One tab per lead in the tree: which tabs there are, which one is shown, and
//! the row that says them.
//!
//! A tab hides agents and nothing else: the view stays the one the person chose,
//! and the top line, the rail and the bottom line speak of everybody. The tab
//! shown is the one of the selected agent, so whatever selects an agent (`n`, a
//! click in the rail, an answer) shows its tab: one rule, here.
//!
//! The row is laid out by [`lay`] and nowhere else.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{Place, UiAgent};

use crate::app::{App, Status};
use crate::draw::put;
use crate::drawer::{Press, Shape};
use crate::sift::Filter;
use crate::theme::{self, badge, bold, fg};
use crate::tree;

/// The tab of everybody that has no lead above: no session has this id.
pub(crate) const OWN: &str = "\u{1}tab-own";
/// What that tab is called, as the rail calls them, and what is left of it when
/// the row has no room.
const OWN_NAME: &str = "on their own";
const OWN_SHORT: &str = "own";
/// The columns a name keeps when the row cuts it.
const CUT: usize = 5;

/// What stays of the tabs from one screen to the next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    /// The tab shown last: it stays when the selection is on no agent.
    shown: Option<String>,
    /// The tabs there were then, in their order: who comes after one that is gone.
    order: Vec<String>,
    /// Who was selected then.
    selected: Option<String>,
    /// Who was selected last under each tab: coming back finds it.
    last: Vec<(String, String)>,
}

/// One tab: a lead with all that is under it, or everybody on their own.
#[derive(Clone, Copy)]
pub(crate) struct Tab<'a> {
    lead: Option<&'a UiAgent>,
}

impl<'a> Tab<'a> {
    pub(crate) fn id(self) -> &'a str {
        self.lead.map_or(OWN, |lead| lead.session_id.as_str())
    }

    /// What the row calls it.
    pub(crate) fn name(self) -> String {
        self.lead.map_or_else(|| OWN_NAME.to_owned(), App::name)
    }

    fn is(self, agent: &UiAgent) -> bool {
        self.lead
            .is_some_and(|lead| lead.session_id == agent.session_id)
    }
}

/// The order the leads were launched in, for the tabs and for the rail: a tab
/// never moves, so its number stays. One that volee did not launch comes after.
pub(crate) fn as_launched(agent: &UiAgent) -> (bool, i64, String, String) {
    (
        agent.launched_at.is_none(),
        agent.launched_at.unwrap_or_default(),
        // The name of its launch: another name moves no tab.
        agent.name.clone().unwrap_or_default(),
        agent.session_id.clone(),
    )
}

/// The agent right above `agent`, whatever the filter shows: a filter moves no
/// tab.
fn above<'a>(app: &'a App, agent: &UiAgent) -> Option<&'a UiAgent> {
    if tree::apart(app, agent) {
        return None;
    }
    let parent = app.agent(agent.parent.as_deref()?);
    parent.filter(|parent| app.listed(parent) && app.hangs(agent, parent))
}

/// The top of the tree `agent` is in.
fn top<'a>(app: &'a App, agent: &'a UiAgent) -> &'a UiAgent {
    let mut current = agent;
    // A loop in the records cannot hang the interface.
    for _ in 0..8 {
        match above(app, current) {
            Some(parent) => current = parent,
            None => break,
        }
    }
    current
}

/// Whether the top of a tree has its place among the others: what a closed
/// mission left, and a mission to close, are shown by themselves.
fn planted(app: &App, top: &UiAgent) -> bool {
    app.left_under(top).is_none() && !tree::apart(app, top)
}

fn is_top(app: &App, agent: &UiAgent) -> bool {
    app.listed(agent) && above(app, agent).is_none() && planted(app, agent)
}

/// The tabs, in their order: one per lead nothing is above, as they were
/// launched, then everybody on their own. None with fewer than two leads: the
/// tree is as it always was.
pub(crate) fn all(app: &App) -> Vec<Tab<'_>> {
    let agents = || app.snapshot.agents.iter();
    let mut leads: Vec<&UiAgent> = agents()
        .filter(|a| a.place == Place::Lead && is_top(app, a))
        .collect();
    if leads.len() < 2 {
        return Vec::new();
    }
    leads.sort_by_cached_key(|lead| as_launched(lead));
    let own = agents().any(|a| a.place != Place::Lead && is_top(app, a));
    let mut tabs: Vec<Tab<'_>> = leads
        .into_iter()
        .map(|lead| Tab { lead: Some(lead) })
        .collect();
    if own {
        tabs.push(Tab { lead: None });
    }
    tabs
}

/// The tab `agent` is under.
fn of<'a>(app: &'a App, tabs: &[Tab<'a>], agent: &'a UiAgent) -> Option<Tab<'a>> {
    let top = top(app, agent);
    if !app.listed(agent) || !planted(app, top) {
        return None;
    }
    let lead = tabs.iter().find(|tab| tab.is(top));
    lead.or_else(|| tabs.iter().find(|tab| tab.lead.is_none()))
        .copied()
}

/// The tab on screen among `tabs`: the one of the selected agent, else the one
/// shown last. `None` when there are no tabs.
fn shown_among<'a>(app: &'a App, tabs: &[Tab<'a>]) -> Option<Tab<'a>> {
    let selected = app.selected_agent();
    let kept = app.tabs.shown.as_deref();
    selected
        .and_then(|agent| of(app, tabs, agent))
        .or_else(|| tabs.iter().find(|tab| Some(tab.id()) == kept).copied())
        .or_else(|| tabs.first().copied())
}

/// The tab on screen. `None` when there are no tabs.
pub(crate) fn shown(app: &App) -> Option<Tab<'_>> {
    shown_among(app, &all(app))
}

/// The tabs and the one on screen, read once for a question asked of many agents.
pub(crate) struct Tabs<'a> {
    all: Vec<Tab<'a>>,
    shown: Option<Tab<'a>>,
}

impl<'a> Tabs<'a> {
    pub(crate) fn of(app: &'a App) -> Self {
        let all = all(app);
        let shown = shown_among(app, &all);
        Self { all, shown }
    }

    /// Whether `agent` is under the tab shown: always, when there are no tabs, and
    /// in the list, which has none.
    pub(crate) fn has(&self, app: &'a App, agent: &'a UiAgent) -> bool {
        let Some(shown) = self.shown.filter(|_| app.shape == Shape::Tree) else {
            return true;
        };
        of(app, &self.all, agent).is_some_and(|tab| tab.id() == shown.id())
    }
}

/// The tops of the trees the tab shown has, of `roots`: all of them when there
/// are no tabs.
pub(crate) fn only_shown<'a>(app: &'a App, mut roots: Vec<&'a UiAgent>) -> Vec<&'a UiAgent> {
    let tabs = Tabs::of(app);
    let Some(shown) = tabs.shown else {
        return roots;
    };
    let led = |root: &UiAgent| tabs.all.iter().any(|tab| tab.is(root));
    roots.retain(|root| match shown.lead {
        Some(_) => shown.is(root),
        None => !led(root),
    });
    roots
}

/// The one thing that matters most under a tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Fact {
    /// How many wait for the person, and the first of them.
    Waits(usize, String),
    /// How many have finished work to read.
    Finished(usize),
    /// How many are at work.
    Works(usize),
    Rests,
}

/// One tab as the row writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cell {
    pub(crate) name: String,
    pub(crate) fact: Fact,
    /// It is the tab on screen.
    pub(crate) shown: bool,
    /// It is the tab of those on their own: its name is the last one cut.
    pub(crate) own: bool,
}

impl Cell {
    fn red(&self) -> bool {
        matches!(self.fact, Fact::Waits(..))
    }

    /// Its name on a row that says `level`: cut from 3 on, and from 4 on for those
    /// on their own. Never the tab shown, never one that asks.
    fn named(&self, level: u8) -> String {
        if self.shown || self.red() {
            return self.name.clone();
        }
        if self.own {
            let short = if level >= 4 { OWN_SHORT } else { &self.name };
            return short.to_owned();
        }
        if level >= 3 && self.name.width() > CUT {
            let kept: String = self.name.chars().take(CUT - 1).collect();
            return format!("{kept}…");
        }
        self.name.clone()
    }

    /// What it says of its agents on a row that says `level`, with the sign of
    /// those at work as `spins`.
    fn says(&self, level: u8, spins: &str) -> String {
        let (sign, count, word) = match &self.fact {
            Fact::Waits(1, _) => ("◉", 1, "waits"),
            Fact::Waits(count, _) => ("◉", *count, "wait"),
            Fact::Finished(count) => ("✓", *count, "finished"),
            Fact::Works(count) => (spins, *count, "at work"),
            Fact::Rests if level >= 2 => return " ○".to_owned(),
            Fact::Rests => return "· ○ at rest".to_owned(),
        };
        if level >= 2 {
            return format!(" {sign}{count}");
        }
        match &self.fact {
            Fact::Waits(_, who) if level == 0 => format!("· {sign} {count} {word} · {who}"),
            _ => format!("· {sign} {count} {word}"),
        }
    }
}

/// A tab where the row puts it: its place among the tabs, its first column from
/// the start of the row, and its three parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Laid {
    pub(crate) at: usize,
    pub(crate) x: u16,
    pub(crate) number: String,
    pub(crate) name: String,
    pub(crate) fact: String,
}

impl Laid {
    fn of(at: usize, cell: &Cell, level: u8, spins: &str) -> Self {
        Self {
            at,
            x: 0,
            number: (at + 1).to_string(),
            name: format!("  {} ", cell.named(level)),
            fact: cell.says(level, spins),
        }
    }

    pub(crate) fn width(&self) -> u16 {
        let columns = self.number.width() + self.name.width() + self.fact.width();
        u16::try_from(columns).unwrap_or(u16::MAX)
    }
}

/// The row for `room` columns, and how many tabs it leaves out.
///
/// It says less as the room shrinks, the whole row at once: first not who asks,
/// then a sign and a number for a count, then the names cut, then that of those
/// on their own. After that the tabs farthest from the one shown leave, counted
/// at the end of the row; never the one shown, never one that asks.
pub(crate) fn lay(cells: &[Cell], room: u16, spins: &str) -> (Vec<Laid>, usize) {
    let row = |level: u8, kept: &[usize]| -> Vec<Laid> {
        let laid = kept
            .iter()
            .map(|at| Laid::of(*at, &cells[*at], level, spins));
        laid.collect()
    };
    let long = |row: &[Laid], gap: u16| -> u16 {
        let tabs = u16::try_from(row.len()).unwrap_or(u16::MAX);
        let widths: u16 = row.iter().map(Laid::width).sum();
        widths + gap * tabs.saturating_sub(1)
    };
    let place = |mut row: Vec<Laid>, gap: u16| {
        let mut x = 0;
        for tab in &mut row {
            tab.x = x;
            x += tab.width() + gap;
        }
        row
    };
    let mut kept: Vec<usize> = (0..cells.len()).collect();
    for level in 0..=4 {
        let whole = row(level, &kept);
        if long(&whole, 3) <= room {
            return (place(whole, 3), 0);
        }
    }
    let shown = cells.iter().position(|cell| cell.shown).unwrap_or(0);
    loop {
        let left = cells.len() - kept.len();
        let more = u16::try_from(more(left).width()).unwrap_or(0);
        let some = row(4, &kept);
        // Two columns between the tabs, and before the count.
        let fits = long(&some, 2) + if left > 0 { more + 2 } else { 0 } <= room;
        let loose = kept
            .iter()
            .copied()
            .filter(|at| *at != shown && !cells[*at].red())
            .max_by_key(|at| (at.abs_diff(shown), *at));
        match loose {
            Some(far) if !fits => kept.retain(|at| *at != far),
            _ => return (place(some, 2), left),
        }
    }
}

/// What the end of the row says of the tabs it leaves out.
fn more(left: usize) -> String {
    format!("+{left} ›")
}

impl App {
    /// The tabs as the row writes them, and the id of each.
    fn tab_cells(&self) -> Vec<(String, Cell)> {
        let tabs = all(self);
        if tabs.is_empty() {
            return Vec::new();
        }
        // No tab is on while a group is shown by itself.
        let shown = shown(self).filter(|_| tree::group(self).is_none());
        let shown = shown.map(Tab::id);
        let (waits, finished) = self.column();
        let under = |tab: Tab<'_>, agent: &UiAgent| {
            of(self, &tabs, agent).is_some_and(|its| its.id() == tab.id())
        };
        let cell = |tab: Tab<'_>| {
            let asks: Vec<&&UiAgent> = waits.iter().filter(|a| under(tab, a)).collect();
            let read = finished.iter().filter(|a| under(tab, a)).count();
            let agents = self.snapshot.agents.iter();
            let works = agents
                .filter(|a| self.listed(a) && !crate::missions::facts::is_node(a))
                .filter(|a| self.own_status(a) == Status::Working && under(tab, a))
                .count();
            let fact = match (asks.first(), read, works) {
                (Some(first), _, _) => Fact::Waits(asks.len(), Self::name(first)),
                (None, 1.., _) => Fact::Finished(read),
                (None, 0, 1..) => Fact::Works(works),
                (None, 0, 0) => Fact::Rests,
            };
            Cell {
                name: tab.name(),
                fact,
                shown: shown == Some(tab.id()),
                own: tab.lead.is_none(),
            }
        };
        let cells = tabs.iter().map(|tab| (tab.id().to_owned(), cell(*tab)));
        cells.collect()
    }

    /// Whether the tree has a row of tabs above it.
    pub(crate) fn has_tabs(&self) -> bool {
        !all(self).is_empty()
    }

    /// Shows the tab `id`: the selection goes to who was selected there last,
    /// else to its lead, else to the first agent it has.
    pub(crate) fn show_tab(&mut self, id: &str) {
        let tabs = all(self);
        let Some(tab) = tabs.iter().find(|tab| tab.id() == id).copied() else {
            return;
        };
        let its = |agent: &UiAgent| of(self, &tabs, agent).is_some_and(|its| its.id() == id);
        let stands = |agent: &&UiAgent| self.stands(agent) && its(agent);
        let last = self.tabs.last.iter().find(|(tab, _)| tab == id);
        let last = last.and_then(|(_, session)| self.agent(session));
        let first = || {
            self.snapshot
                .agents
                .iter()
                .find(|a| is_top(self, a) && its(a))
        };
        let to = last
            .filter(stands)
            .or_else(|| tab.lead.filter(stands))
            .or_else(|| self.snapshot.agents.iter().find(stands))
            // A filter shows nobody under it: the tab is shown all the same.
            .or(tab.lead)
            .or_else(first)
            .map(|agent| agent.session_id.clone());
        if to.is_some() {
            self.selected = to;
            self.zoom.turned = None;
        }
        self.tabs.shown = Some(id.to_owned());
    }

    /// `]` and `[`: the next tab, the one before. It turns around at the ends.
    pub(crate) fn step_tab(&mut self, forward: bool) {
        let ids: Vec<String> = all(self).iter().map(|tab| tab.id().to_owned()).collect();
        let Some(shown) = shown(self).map(|tab| tab.id().to_owned()) else {
            return;
        };
        let count = ids.len();
        let at = ids.iter().position(|id| *id == shown).unwrap_or(0);
        let to = if forward { at + 1 } else { at + count - 1 } % count;
        self.show_tab(&ids[to]);
    }

    /// A digit: the tab of that number, or why not.
    pub(crate) fn number_tab(&mut self, number: usize) {
        let ids: Vec<String> = all(self).iter().map(|tab| tab.id().to_owned()).collect();
        match number.checked_sub(1).and_then(|at| ids.get(at)) {
            Some(id) => self.show_tab(id),
            None => self.say(format!("There are {} tabs: ] shows the next.", ids.len())),
        }
    }

    /// Keeps the tab of the selection, and what coming back to a tab finds. When
    /// the tab shown is gone and took the selection with it, the one after it is
    /// shown.
    pub(crate) fn settle_tab(&mut self) {
        let ids: Vec<String> = all(self).iter().map(|tab| tab.id().to_owned()).collect();
        let gone = self.tabs.shown.clone().filter(|was| !ids.contains(was));
        let moved = self.selected != self.tabs.selected;
        if let Some(gone) = gone
            && moved
            && !ids.is_empty()
        {
            let was = self.tabs.order.iter().position(|id| *id == gone);
            let next = was.unwrap_or(0).min(ids.len() - 1);
            self.show_tab(&ids[next]);
        }
        let tabs = all(self);
        let shown = shown_among(self, &tabs).map(|tab| tab.id().to_owned());
        let under = self
            .selected_agent()
            .and_then(|agent| of(self, &tabs, agent));
        let under = under.map(|tab| (tab.id().to_owned(), self.selected.clone()));
        if let Some((tab, Some(session))) = under {
            self.tabs
                .last
                .retain(|(of, _)| *of != tab && ids.contains(of));
            self.tabs.last.push((tab, session));
        }
        self.tabs.shown = shown;
        self.tabs.order = ids;
        self.tabs.selected.clone_from(&self.selected);
    }

    /// What the tree says when the filter shows nobody under the tab shown, and
    /// somebody under another: how many each of the others has.
    pub(crate) fn nobody_under_the_tab(&self) -> Option<String> {
        if self.filter.is_empty() || self.shape != Shape::Tree {
            return None;
        }
        let tabs = all(self);
        let tab = shown(self)?;
        let has = |tab: Tab<'_>| {
            let agents = self.snapshot.agents.iter().filter(|a| self.shown(a));
            let its = agents.filter(|a| of(self, &tabs, a).is_some_and(|of| of.id() == tab.id()));
            its.count()
        };
        if has(tab) > 0 {
            return None;
        }
        let under = |tab: Tab<'_>| match tab.lead {
            Some(_) => format!("under {}", tab.name()),
            None => "among those on their own".to_owned(),
        };
        let others: Vec<String> = tabs
            .iter()
            .filter_map(|other| match has(*other) {
                0 => None,
                count => Some(format!("{count} {}", under(*other))),
            })
            .collect();
        if others.is_empty() {
            return None;
        }
        Some(format!(
            "The filter shows nobody {}: {}.",
            under(tab),
            others.join(", ")
        ))
    }

    /// How many agents a filter shows under the tab on screen: of everybody, when
    /// there are no tabs.
    pub(crate) fn count_under_the_tab(&self, filter: &Filter) -> usize {
        let agents = self.snapshot.agents.iter();
        let tabs = Tabs::of(self);
        agents
            .filter(|agent| self.listed(agent) && self.passes_by(agent, filter))
            .filter(|agent| tabs.has(self, agent))
            .count()
    }
}

/// The row of tabs on the first line of `inside`. `false`, and nothing drawn,
/// when there are no tabs: the tree has the whole of it.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, inside: Rect) -> bool {
    let cells = app.tab_cells();
    if cells.is_empty() || inside.width < 12 || inside.height < 4 {
        return false;
    }
    let (x, y) = (inside.x + 1, inside.y);
    let room = inside.width - 2;
    let spins = app.spinner(Status::Working.glyph());
    let only: Vec<Cell> = cells.iter().map(|(_, cell)| cell.clone()).collect();
    let (row, left) = lay(&only, room, spins);
    for tab in &row {
        let (id, cell) = &cells[tab.at];
        let from = x + tab.x;
        let end = x + room;
        let red = cell.red();
        let number = if red {
            bold(theme::RED)
        } else {
            fg(theme::FAINT)
        };
        let at = put(
            buffer,
            from,
            y,
            end.saturating_sub(from),
            &tab.number,
            number,
        );
        let name = name_style(app, id, cell);
        // The block of the tab shown starts one column after its number.
        let lead = u16::from(cell.shown);
        let name_from = at + lead;
        let text = &tab.name[usize::from(lead)..];
        let at = put(
            buffer,
            name_from,
            y,
            end.saturating_sub(name_from),
            text,
            name,
        );
        let fact = match &cell.fact {
            Fact::Waits(..) => bold(theme::RED),
            Fact::Finished(_) => fg(theme::GREEN),
            Fact::Works(_) => fg(theme::BLUE),
            Fact::Rests => fg(theme::FAINT),
        };
        let to = put(buffer, at, y, end.saturating_sub(at), &tab.fact, fact);
        let press = Press::Tab(id.clone());
        app.presses
            .push((Rect::new(from, y, to.saturating_sub(from), 1), press));
    }
    if left > 0 {
        let text = more(left);
        let width = u16::try_from(text.width()).unwrap_or(0).min(room);
        let from = x + room - width;
        put(buffer, from, y, width, &text, fg(theme::DIM));
        let next = Press::Key(KeyCode::Char(']'));
        app.presses.push((Rect::new(from, y, width, 1), next));
    }
    true
}

/// The look of the name of a tab: the one shown is a block of the color of the
/// frame, one that asks is red, a lead has its own color.
fn name_style(app: &App, id: &str, cell: &Cell) -> Style {
    if cell.shown {
        return badge(theme::LAVENDER);
    }
    if cell.red() {
        return bold(theme::RED);
    }
    match app.agent(id) {
        Some(lead) => fg(crate::draw::cards::coat::coat(lead)),
        None => fg(theme::DIM),
    }
}

#[cfg(test)]
mod tests;
