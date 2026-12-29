//! Where every agent goes on the overview, one line each, and in a zoom, and the
//! links between them. One plan is drawn, walked by the arrows and scrolled. The
//! cards have a plan of their own: [`crate::trunk`].

use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{Place, UiAgent};

use crate::app::App;
use crate::draw::zoom;
use crate::tree;
use crate::trunk::{Apart, Heading, Point, Way};
use crate::zoom::Level;

/// How an agent is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Its name and its state.
    Line,
    /// What it is for, and all that runs.
    Large,
    /// The same, alone on the view: what each thing says last too.
    Whole,
}

/// One agent on the canvas.
pub(crate) struct Node<'a> {
    pub(crate) agent: &'a UiAgent,
    pub(crate) look: Look,
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// How much a larger card says.
    pub(crate) parts: usize,
    /// The corners of the link from the agent above, both ends covered by the
    /// two agents; empty for one that hangs from nothing on screen.
    pub(crate) via: Vec<Point>,
    /// The row of the view it is in, and which one from the left there.
    band: usize,
    column: usize,
}

impl Node<'_> {
    pub(crate) fn centre(&self) -> i32 {
        self.x + self.width / 2
    }

    /// The line under it.
    pub(crate) fn end(&self) -> i32 {
        self.y + self.height
    }

    /// The cells of its link, from the agent above down to it.
    pub(crate) fn path(&self) -> Vec<Point> {
        let mut points: Vec<Point> = self.via.first().copied().into_iter().collect();
        for &(x, y) in self.via.iter().skip(1) {
            while let Some(&(at, on)) = points.last()
                && (at, on) != (x, y)
            {
                points.push((at + (x - at).signum(), on + (y - on).signum()));
            }
        }
        points.pop();
        if !points.is_empty() {
            points.remove(0);
        }
        points
    }
}

/// The agents of a level, each after the one it hangs from.
pub(crate) struct Plan<'a> {
    pub(crate) nodes: Vec<Node<'a>>,
    pub(crate) height: i32,
    /// What is said over the lines nothing links, as over the cards.
    pub(crate) headings: Vec<Heading>,
}

impl<'a> Plan<'a> {
    fn of(nodes: Vec<Node<'a>>) -> Self {
        let height = nodes.iter().map(Node::end).max().unwrap_or(0);
        Self {
            nodes,
            height,
            headings: Vec::new(),
        }
    }

    pub(crate) fn find(&self, id: &str) -> Option<&Node<'a>> {
        self.nodes.iter().find(|n| n.agent.session_id == id)
    }
}

/// What the overview or a zoom shows within `width` columns.
pub(crate) fn plan(app: &App, level: Level, width: i32) -> Plan<'_> {
    if level == Level::Zoom {
        zoomed(app, width)
    } else {
        lines(app, width)
    }
}

const GAP: i32 = 2;

// ---- lines -----------------------------------------------------------------

/// How far a name starts from the one it hangs from.
const INDENT: i32 = 5;
/// The widest a mission and its workers are: longer names are cut.
const WIDEST: i32 = 38;
/// Between two missions.
const APART: i32 = 3;

/// The columns a line takes: its mark, its name, and its state for one that
/// leads, whose mark says what it is.
fn line_width(app: &App, agent: &UiAgent) -> i32 {
    let state = if app.leads(agent) { 3 } else { 0 };
    let running = zoom::running(agent);
    let runs = if running > 0 {
        2 + running.to_string().len()
    } else {
        0
    };
    let next = app.next_of(agent).map_or(0, |next| 1 + next.width());
    let wide = 2 + app.title(agent).width() + state + runs + next + zoom::ASKS;
    i32::try_from(wide).unwrap_or(WIDEST).min(WIDEST)
}

fn leads(agent: &UiAgent) -> bool {
    matches!(agent.place, Place::Lead | Place::Mission)
}

/// One agent, how deep it is in its column, and which line it hangs from.
type Under<'a> = (&'a UiAgent, i32, Option<usize>);

fn stack<'a>(
    app: &'a App,
    agent: &'a UiAgent,
    depth: i32,
    above: Option<usize>,
    seen: &mut Vec<&'a str>,
    into: &mut Vec<Under<'a>>,
) {
    if seen.contains(&agent.session_id.as_str()) {
        return;
    }
    seen.push(&agent.session_id);
    let at = into.len();
    into.push((agent, depth, above));
    for child in tree::children(app, agent) {
        stack(app, child, depth + 1, Some(at), seen, into);
    }
}

fn line(agent: &UiAgent, (x, y): Point, width: i32, via: Vec<Point>) -> Node<'_> {
    Node {
        agent,
        look: Look::Line,
        x,
        y,
        width,
        height: 1,
        parts: 0,
        via,
        band: 0,
        column: 0,
    }
}

/// Everybody on lines: each lead with its missions, one under the other, then
/// the sessions on their own. Never wider than `width`.
pub(crate) fn lines(app: &App, width: i32) -> Plan<'_> {
    let roots = tree::roots(app);
    let single = roots.len() == 1;
    let heads = |agent: &&UiAgent| {
        single || agent.place == Place::Lead || !tree::children(app, agent).is_empty()
    };
    let (trees, alone): (Vec<&UiAgent>, Vec<&UiAgent>) = roots.into_iter().partition(heads);
    // Under a lead, what nothing links is set apart and says why, as on the cards:
    // the missions nobody leads, with their workers or not, then the sessions on
    // their own.
    let led = trees.iter().any(|root| root.place == Place::Lead);
    let (above, unled): (Vec<&UiAgent>, Vec<&UiAgent>) = trees
        .into_iter()
        .partition(|root| !led || root.place == Place::Lead);
    let (single, alone): (Vec<&UiAgent>, Vec<&UiAgent>) = alone
        .into_iter()
        .partition(|agent| led && app.is_mission(agent));
    let heading = |what: Apart, first: bool| (led && first).then_some(what);
    let mut blocks: Vec<(Option<Apart>, Vec<Node>)> = Vec::new();
    blocks.extend(above.iter().map(|root| (None, block(app, root, width))));
    for root in &unled {
        let first = !blocks.iter().any(|(what, _)| what.is_some());
        blocks.push((heading(Apart::NoLead, first), block(app, root, width)));
    }
    if !single.is_empty() {
        let first = !blocks.iter().any(|(what, _)| what.is_some());
        blocks.push((heading(Apart::NoLead, first), grid(app, &single, width)));
    }
    if !alone.is_empty() {
        blocks.push((heading(Apart::Alone, true), grid(app, &alone, width)));
    }
    let mut nodes: Vec<Node> = Vec::new();
    let mut headings = Vec::new();
    for (what, mut block) in blocks {
        // A blank line before the next lead.
        let mut down = nodes.iter().map(|n| n.end() + 1).max().unwrap_or(0);
        if let Some(what) = what.filter(|_| !block.is_empty()) {
            headings.push(Heading {
                what,
                x: 1,
                y: down,
                width: (width - 2).max(0),
            });
            down += 1;
        }
        let bands = nodes.iter().map(|n| n.band + 1).max().unwrap_or(0);
        for node in &mut block {
            node.y += down;
            node.band += bands;
            for (_, y) in &mut node.via {
                *y += down;
            }
        }
        nodes.append(&mut block);
    }
    Plan {
        headings,
        ..Plan::of(nodes)
    }
}

/// One tree: the missions side by side in as many rows as needed, the workers of
/// each under it.
fn block<'a>(app: &'a App, root: &'a UiAgent, width: i32) -> Vec<Node<'a>> {
    let mut seen = vec![root.session_id.as_str()];
    let mut columns: Vec<Vec<Under>> = Vec::new();
    // The workers of the lead itself: one column, under no mission.
    let mut loose: Vec<Under> = Vec::new();
    for child in tree::children(app, root) {
        if leads(child) || !tree::children(app, child).is_empty() {
            let mut column = Vec::new();
            stack(app, child, 0, None, &mut seen, &mut column);
            columns.push(column);
        } else {
            loose.push((child, 1, None));
        }
    }
    if columns.is_empty() {
        // Nothing beside it: the agents hang under its own name.
        let mut column = Vec::new();
        stack(app, root, 0, None, &mut Vec::new(), &mut column);
        let wide = wide(app, &column, width - 1);
        let mut nodes = Vec::new();
        let left = 1 + (width - 1 - wide) / 2;
        settle(app, &column, (left, 0), wide, &[], (0, 0), &mut nodes);
        return nodes;
    }
    if let [(_, depth, _)] = loose.as_mut_slice() {
        // Alone, it hangs from the lead as a mission does.
        *depth = 0;
    }
    if !loose.is_empty() {
        columns.push(loose);
    }
    let whole: Vec<i32> = columns.iter().map(|c| wide(app, c, width - 1)).collect();
    let total = whole.iter().sum::<i32>() + APART * (count(whole.len()) - 1);
    let one_row = total < width;
    // The trunk that goes down to the other rows runs at the left edge.
    let margin = if one_row { 1 } else { 3 };
    let sizes: Vec<i32> = columns
        .iter()
        .map(|c| wide(app, c, width - margin))
        .collect();
    let bands = bands(&sizes, width - margin, APART);
    let shift = if one_row { (width - 1 - total) / 2 } else { 0 };
    let first = &bands[0];
    let first = sizes[first.clone()].iter().sum::<i32>() + APART * (count(first.len()) - 1);
    let own = line_width(app, root).min(width - 1);
    let head = (margin + shift + (first - own) / 2).max(1);
    let mut nodes = vec![line(root, (head, 0), own, Vec::new())];
    let from = nodes[0].centre();
    let mut bar = 1;
    for (band, range) in bands.into_iter().enumerate() {
        let mut x = margin + shift;
        let mut trunk = vec![(from, 0), (from, 1)];
        if band > 0 {
            trunk.extend([(0, 1), (0, bar)]);
        }
        let mut tallest = 0;
        for (column, at) in range.enumerate() {
            let place = (band + 1, column);
            settle(
                app,
                &columns[at],
                (x, bar + 1),
                sizes[at],
                &trunk,
                place,
                &mut nodes,
            );
            x += sizes[at] + APART;
            tallest = tallest.max(count(columns[at].len()));
        }
        bar += 1 + tallest;
    }
    nodes
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX / 2)
}

/// The width of a column, within `room`.
fn wide(app: &App, column: &[Under], room: i32) -> i32 {
    let widest = column
        .iter()
        .map(|(agent, depth, _)| depth * INDENT + line_width(app, agent));
    widest.max().unwrap_or(0).min(WIDEST).min(room)
}

/// Which of `sizes` go on each row of `room`.
fn bands(sizes: &[i32], room: i32, gap: i32) -> Vec<std::ops::Range<usize>> {
    let mut bands = Vec::new();
    let (mut from, mut used) = (0, 0);
    for (at, size) in sizes.iter().enumerate() {
        if at > from && used + gap + size > room {
            bands.push(from..at);
            (from, used) = (at, 0);
        }
        used += size + if at > from { gap } else { 0 };
    }
    bands.push(from..sizes.len());
    bands
}

/// Puts the lines of one column from `(left, top)`, linked by `trunk` to what
/// is above it.
fn settle<'a>(
    app: &App,
    column: &[Under<'a>],
    (left, top): Point,
    wide: i32,
    trunk: &[Point],
    (band, at): (usize, usize),
    nodes: &mut Vec<Node<'a>>,
) {
    let first = nodes.len();
    for (index, (agent, depth, above)) in column.iter().enumerate() {
        // Very deep names keep a few columns.
        let indent = (depth * INDENT).min((wide - 8).max(0));
        let (x, y) = (left + indent, top + count(index));
        let mut node = line(
            agent,
            (x, y),
            line_width(app, agent).min(wide - indent),
            Vec::new(),
        );
        node.via = match above {
            Some(above) => {
                let above = &nodes[first + above];
                let down = above.x + 2;
                vec![(down, above.y), (down, y), (x - 1, y)]
            }
            None if trunk.is_empty() => Vec::new(),
            None => {
                let from = trunk[trunk.len() - 1];
                let (to, mut via) = (node.centre(), trunk.to_vec());
                if *depth > 0 {
                    let down = left + 2;
                    via.extend([(down, from.1), (down, y), (x - 1, y)]);
                } else {
                    let to = straight(from.0, to);
                    via.extend([(to, from.1), (to, y)]);
                }
                via
            }
        };
        (node.band, node.column) = (band, at);
        nodes.push(node);
    }
}

/// `to`, or `from` when a link would only step aside by one column.
fn straight(from: i32, to: i32) -> i32 {
    if (to - from).abs() <= 1 { from } else { to }
}

/// Sessions on their own, on lines, in columns of one width.
fn grid<'a>(app: &App, agents: &[&'a UiAgent], width: i32) -> Vec<Node<'a>> {
    let widest = agents.iter().map(|a| line_width(app, a)).max().unwrap_or(0);
    let wide = widest.min(width - 1);
    let across = usize::try_from((width - 1 + APART) / (wide + APART).max(1)).unwrap_or(1);
    let across = across.max(1);
    let place = |(at, agent): (usize, &&'a UiAgent)| {
        let x = 1 + count(at % across) * (wide + APART);
        let own = line_width(app, agent).min(wide);
        let mut node = line(agent, (x, count(at / across)), own, Vec::new());
        (node.band, node.column) = (at / across, at % across);
        node
    };
    agents.iter().enumerate().map(place).collect()
}

// ---- a mission or an agent, larger ------------------------------------------

/// The narrowest and the widest a larger card is beside others: sentences are
/// read in it.
const LARGE: (i32, i32) = (37, 76);
/// The widest it is alone, and that of what is zoomed on above others.
const WHOLE: (i32, i32) = (72, 100);

/// Under this many lines of view, a lead with nothing running is one line: all
/// that a terminal of 24 lines leaves is short.
pub(crate) const SHORT: u16 = 23;

/// The lines a larger card has most often, its link included.
const USUAL: usize = 9;

/// How many larger cards go side by side.
fn across(room: i32) -> i32 {
    ((room + GAP) / (LARGE.0 + GAP)).max(1)
}

/// Whether the cards of those under `on` are likely not to be all on screen,
/// `above` lines below the top. The height of its own card depends on the
/// answer: they are counted, not measured.
pub(crate) fn overflows(app: &App, on: &UiAgent, width: i32, above: usize) -> bool {
    let under = tree::zoomed(app, on).len() - 1;
    let rows = under.div_ceil(usize::try_from(across(width)).unwrap_or(1));
    above + rows * USUAL > usize::from(app.zoom.area.height.saturating_sub(2))
}

/// The agent zoomed on with those under it, in as many rows as needed: never
/// wider than `width`. One that leads nothing keeps the one above it. The cards say
/// all that the room allows: what has ended and the last calls never make them scroll.
pub(crate) fn zoomed(app: &App, width: i32) -> Plan<'_> {
    let room = app.room().1;
    let on = app.zoom.on.last().and_then(|id| app.agent(id));
    let whole = zoomed_with(app, width, on.map_or(0, zoom::most));
    if whole.height <= room {
        return whole;
    }
    // The most that fits: a card that says more is never shorter.
    let (mut fits, mut over) = (0, on.map_or(1, zoom::most));
    while over - fits > 1 {
        let half = fits.midpoint(over);
        if zoomed_with(app, width, half).height <= room {
            fits = half;
        } else {
            over = half;
        }
    }
    zoomed_with(app, width, fits)
}

fn zoomed_with(app: &App, width: i32, parts: usize) -> Plan<'_> {
    let Some(on) = app.zoom.on.last().and_then(|id| app.agent(id)) else {
        return Plan::of(Vec::new());
    };
    let under = tree::zoomed(app, on).split_off(1);
    let mut nodes = Vec::new();
    let mut top = 0;
    let (look, widest) = if under.is_empty() {
        (Look::Whole, WHOLE.0)
    } else {
        (Look::Large, WHOLE.1)
    };
    // On few lines, the room is for the missions of a lead. That of a mission is
    // read first: where it is, and what comes next.
    let short = on.place == Place::Lead && (1..SHORT).contains(&app.zoom.area.height);
    // Its actions are above, with what it launched.
    let listed = app.sheet().is_some();
    let look = if listed || short && look == Look::Large && zoom::running(on) == 0 {
        Look::Line
    } else {
        look
    };
    let own = if look == Look::Line {
        line_width(app, on).min(width - 1)
    } else {
        width.min(widest)
    };
    let left = ((width - own) / 2).max(i32::from(look == Look::Line));
    let centre = left + own / 2;
    // A mission has nothing above it; the other coordinator of one has that mission.
    let above = tree::parent_of(app, on).filter(|_| on.place != Place::Mission || app.second(on));
    if let Some(above) = above {
        let wide = line_width(app, above).min(width - 1);
        let x = (centre - wide / 2).max(1);
        nodes.push(line(above, (x, 0), wide, Vec::new()));
        top = 2;
    }
    let card = |agent, look, (x, y), wide, via| Node {
        agent,
        look,
        x,
        y,
        width: wide,
        height: match look {
            Look::Line => 1,
            _ => zoom::height(app, agent, wide, parts),
        },
        parts,
        via,
        band: 1,
        column: 0,
    };
    let via = if above.is_some() {
        vec![(centre, 0), (centre, top)]
    } else {
        Vec::new()
    };
    nodes.push(card(on, look, (left, top), own, via));
    let mut bar = nodes[nodes.len() - 1].end();
    let from = (centre, bar);
    let one_row = count(under.len()) <= across(width);
    let margin = if one_row { 0 } else { 2 };
    let room = width - margin;
    let beside = across(room).min(count(under.len()).max(1));
    let wide = ((room - GAP * (beside - 1)) / beside).min(LARGE.1);
    let used = beside * wide + (beside - 1) * GAP;
    let shift = (room - used) / 2;
    for (band, row) in under
        .chunks(usize::try_from(beside).unwrap_or(1))
        .enumerate()
    {
        let mut lowest = 0;
        for (column, agent) in row.iter().enumerate() {
            let x = margin + shift + count(column) * (wide + GAP);
            let mut via = vec![(from.0, from.1 - 1), from];
            if band > 0 {
                via.extend([(0, from.1), (0, bar)]);
            }
            let to = straight(via[via.len() - 1].0, x + wide / 2);
            via.extend([(to, bar), (to, bar + 1)]);
            // One further down hangs from an agent that is not above it here.
            if agent.parent.as_deref() != Some(&on.session_id) {
                via.clear();
            }
            let mut node = card(agent, Look::Large, (x, bar + 1), wide, via);
            (node.band, node.column) = (band + 2, column);
            lowest = lowest.max(node.end());
            nodes.push(node);
        }
        bar = lowest;
    }
    Plan::of(nodes)
}

// ---- the arrows ------------------------------------------------------------

impl Plan<'_> {
    /// The agent an arrow goes to from `id`, by what is on screen.
    pub(crate) fn next(&self, id: &str, way: Way) -> Option<&str> {
        let at = self.nodes.iter().position(|n| n.agent.session_id == id)?;
        let from = &self.nodes[at];
        let above = from.agent.parent.as_deref().and_then(|p| self.find(p));
        let first = self
            .nodes
            .iter()
            .find(|n| n.agent.parent.as_deref() == Some(id));
        let over = |n: &&Node| n.x < from.x + from.width && from.x < n.x + n.width;
        let beside = |way: Way| {
            let nodes = self.nodes.iter().filter(|n| n.band == from.band);
            nodes
                .filter(|n| match way {
                    Way::Left => n.column < from.column,
                    _ => n.column > from.column,
                })
                .min_by_key(|n| (n.column.abs_diff(from.column), (n.y - from.y).abs()))
        };
        let found = match way {
            Way::Up => {
                let nodes = self.nodes.iter().filter(|n| n.y < from.y);
                let nearest = nodes.clone().filter(over).max_by_key(|n| n.y);
                // The first line of a lead goes to the one before it.
                nearest.or(above).or_else(|| nodes.max_by_key(|n| n.y))
            }
            Way::Down => {
                let nodes = self.nodes.iter().filter(|n| n.y > from.y);
                first
                    .or_else(|| nodes.filter(over).min_by_key(|n| n.y))
                    .or_else(|| self.nodes.get(at + 1))
            }
            Way::Left => beside(way).or(above),
            Way::Right => beside(way).or(first),
        };
        found.map(|n| n.agent.session_id.as_str())
    }
}

#[cfg(test)]
mod tests;
