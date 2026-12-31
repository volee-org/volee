//! The Tree view: the cards on their trunk, and the frame around every level.

mod branches;
pub(crate) mod coat;
pub(super) mod face;
mod head;
pub(crate) mod role;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{Drone, DroneSource, Place, UiAgent};

use self::branches::Branches;
use self::face::Face;
use super::{Frame, boxed, nobody, put};
use crate::app::{App, Status, Zone};
use crate::can::Do;
use crate::launched;
use crate::layout::{self, Look, Node};
use crate::motion::{EDGE_MS, FAST_FPS, PACKET_MS, Packet, REVEAL_MS, STEADY_FPS};
use crate::theme::{self, bold, fg};
use crate::tree;
use crate::trunk::Point;
use crate::zoom::Level;

/// What the frame says is shown: a group that is in no tree is always named.
fn title(app: &App) -> String {
    if let Some(group) = tree::group(app) {
        return format!("TREE · {}", group.what);
    }
    match tree::roots(app).as_slice() {
        [root] => format!("TREE · {}", app.title(root)),
        _ => "TREE".to_owned(),
    }
}

/// Draws one tab per lead on the first line of `inside`, when the tree has
/// tabs, and returns the room the tree has under them. A zoom is on one agent,
/// and says which in its title: it has no row.
fn under_the_tabs(app: &mut App, buffer: &mut Buffer, inside: Rect, level: Level) -> Rect {
    let tabs = level != Level::Zoom && crate::tabs::draw(app, buffer, inside);
    let rows = u16::from(tabs);
    app.zoom.area.height -= rows;
    Rect {
        y: inside.y + rows,
        height: inside.height - rows,
        ..inside
    }
}

pub(super) fn tree(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let frame = if app.zone == Zone::View {
        Frame::Focused
    } else {
        Frame::Plain
    };
    let empty =
        !app.filter.is_empty() && app.count_of(&app.filter) == 0 && tree::roots(app).is_empty();
    app.zoom.area = area;
    let level = app.level();
    let title = match (level, app.zoom.on.last().and_then(|id| app.agent(id))) {
        (Level::Zoom, Some(on)) => format!("TREE · {} · zoom", app.title(on)),
        (Level::Overview, _) => format!("{} · overview", title(app)),
        _ => title(app),
    };
    let inside = boxed(buffer, area, &title, frame);
    if inside.width < 10 || inside.height < 2 {
        return;
    }
    let inside = under_the_tabs(app, buffer, inside, level);
    let out = match level {
        Level::Cards => cards(app, buffer, inside),
        Level::Zoom if app.sheet().is_some() => match app.draw_sheet(buffer, inside) {
            Some(under) => upright(app, buffer, under, level),
            None => Out::default(),
        },
        Level::Zoom => {
            let under = app.draw_no_action(buffer, inside);
            upright(app, buffer, under, level)
        }
        Level::Overview => upright(app, buffer, inside, level),
    };
    if empty {
        let under = Rect {
            y: inside.y + 1,
            height: inside.height - 1,
            ..inside
        };
        nobody(app, buffer, under);
    } else if let Some(said) = app.nobody_under_the_tab() {
        let width = usize::from(inside.width.saturating_sub(6));
        let lines = super::windows::wrap(&said, width);
        for (y, line) in (inside.y + 1..inside.bottom()).zip(&lines) {
            put(
                buffer,
                inside.x + 3,
                y,
                inside.width - 4,
                line,
                fg(theme::DIM),
            );
        }
    }
    // Who the filter shows and is not here comes first, else the ended sessions `.`
    // would show, in full then in fewer words. What an agent launched and is over
    // has no line in the tree, with `.` or without. A zoom hides nothing.
    let missing = match (level, tree::elsewhere(app), app.hidden_parts().0) {
        (Level::Zoom, _, _) | (_, 0, 0) => None,
        (_, 0, hidden) => {
            let sessions = if hidden == 1 { "session" } else { "sessions" };
            Some((
                format!(" {hidden} ended {sessions} hidden · . show "),
                format!(" {hidden} hidden · . show "),
            ))
        }
        (_, more, _) => {
            let here = match tree::group(app) {
                Some(_) => "this group",
                // Under the tab of another lead, or left by a closed mission.
                None if app.has_tabs() => "this tab",
                None => "the tree",
            };
            Some((
                format!(" {more} more outside {here} · v lists all "),
                format!(" {more} more · v lists all "),
            ))
        }
    };
    let kept = missing.as_ref().map_or(0, |(_, brief)| {
        u16::try_from(brief.width()).unwrap_or(0) + 2
    });
    let left = levels(app, buffer, area, level, (out.low(), kept));
    let left = left + edges(buffer, area, left, kept, out);
    crate::demo::notes(app, buffer, inside);
    if let Some((mut text, brief)) = missing {
        if area.width <= u16::try_from(text.width()).unwrap_or(0) + 4 + left {
            text = brief;
        }
        let width = u16::try_from(text.width()).unwrap_or(0);
        if area.width > width + 4 + left {
            put(
                buffer,
                area.right() - width - 2,
                area.bottom() - 1,
                width,
                &text,
                fg(theme::DIM),
            );
        }
    }
}

/// The agents not whole on screen on one side, how many of them wait for the
/// person, and how many would like an opinion.
#[derive(Clone, Copy, Default)]
pub(super) struct Gone {
    pub(super) agents: usize,
    pub(super) waits: usize,
    pub(super) opinions: usize,
}

impl Gone {
    fn add(&mut self, app: &App, agent: &UiAgent) {
        self.agents += 1;
        self.waits += usize::from(app.status(agent).waits_for_you());
        self.opinions += usize::from(app.opinion_of(agent).is_some());
    }

    /// What the frame says of it, in the first words that fit in `room`.
    fn words(self, mark: &str, room: u16) -> Option<String> {
        let waits = match self.waits {
            0 => String::new(),
            n => format!(" · {}", Status::Waits(n).words()),
        };
        let opinions = match self.opinions {
            0 => String::new(),
            n => format!(" · ◐ {n}"),
        };
        [(" more", &*opinions), ("", &*opinions), ("", "")]
            .iter()
            .map(|(more, opinions)| format!(" {mark} {}{more}{waits}{opinions} ", self.agents))
            .find(|text| self.agents > 0 && text.width() <= usize::from(room))
    }

    fn style(self) -> Style {
        let color = if self.waits > 0 {
            theme::RED
        } else if self.opinions > 0 {
            theme::YELLOW
        } else {
            theme::LAVENDER
        };
        bold(color)
    }
}

/// What a view leaves out of sight.
#[derive(Clone, Copy, Default)]
pub(super) struct Out {
    pub(super) above: Gone,
    pub(super) below: Gone,
}

impl Out {
    /// Adds the agents of a card that takes the rows from `start` to `end`, when
    /// it is not whole between `top` and `bottom`.
    fn add<'a>(
        &mut self,
        app: &App,
        (start, end): (i32, i32),
        (top, bottom): (i32, i32),
        agents: impl Iterator<Item = &'a UiAgent>,
    ) {
        let side = if start < top {
            &mut self.above
        } else if end > bottom {
            &mut self.below
        } else {
            return;
        };
        for agent in agents {
            side.add(app, agent);
        }
    }

    /// The columns its words take on the lower edge.
    pub(super) fn low(self) -> u16 {
        let text = self.below.words("▾", u16::MAX);
        text.map_or(0, |text| u16::try_from(text.width()).unwrap_or(0) + 1)
    }
}

/// How many agents are out of sight, on the edges of the frame; returns the
/// width taken on the lower one, where `kept` is left free when it can be.
pub(super) fn edges(buffer: &mut Buffer, area: Rect, left: u16, kept: u16, out: Out) -> u16 {
    let long = |text: &str| u16::try_from(text.width()).unwrap_or(0);
    // Over the end of a long title: the count matters more.
    if let Some(text) = out.above.words("▴", area.width.saturating_sub(12)) {
        let width = long(&text);
        let x = area.right() - width - 2;
        put(buffer, x, area.y, width, &text, out.above.style());
    }
    let from = left + 2;
    let room = area.width.saturating_sub(from + 1);
    let words = out.below.words("▾", room.saturating_sub(kept));
    let Some(text) = words.or_else(|| out.below.words("▾", room)) else {
        return 0;
    };
    let (x, y, width) = (area.x + from, area.bottom() - 1, long(&text));
    put(buffer, x, y, width, &text, out.below.style());
    width + 1
}

/// The keys that show more or less, on the lower edge; returns their width.
/// What is out of sight is said there too, and matters more: it keeps its room,
/// `low`. `missing` is that of what is not in this tree.
fn levels(
    app: &App,
    buffer: &mut Buffer,
    area: Rect,
    level: Level,
    (low, missing): (u16, u16),
) -> u16 {
    // A new person's screen teaches few keys.
    if app.newcomer() || app.demo.is_some() {
        return 0;
    }
    let less = match level {
        Level::Overview => "",
        // The first `esc` ends the filter.
        Level::Zoom if app.filter.is_empty() => "esc back",
        Level::Zoom => "- back",
        Level::Cards => "- overview",
    };
    // The selected card says its own; on lines there is no card to say them.
    let mut keys = match level {
        Level::Overview => gestures(app, "+ cards"),
        Level::Zoom if app.on_a_line() => gestures(app, "+ zoom"),
        Level::Cards | Level::Zoom => Vec::new(),
    };
    keys.push((less, Do::ZoomOut));
    let room = area.width.saturating_sub(6 + low);
    // Beside `M`, what `o` opens is said where nothing is lost for it.
    let all = app.offered(&keys).join(" · ").width();
    if all > usize::from(room.saturating_sub(missing)) && keys.iter().any(|k| k.0 == ANSWER) {
        keys.retain(|(key, _)| !key.starts_with("o "));
    }
    let text = format!(" {} ", app.key_line(&keys, " · ", room));
    let width = u16::try_from(text.width()).unwrap_or(0);
    if text.trim().is_empty() || area.width < width + 4 {
        return 0;
    }
    put(
        buffer,
        area.x + 2,
        area.bottom() - 1,
        width,
        &text,
        fg(theme::DIM),
    );
    width + 2
}

/// The one key said to answer, on a card.
const ANSWER: &str = "M answer";
/// The settings of the selected agent, on its card and in its panel.
pub(super) const SETTINGS: &str = "S settings";

/// What `o` opens of `agent`. A request opens in Messages, where `M` answers it:
/// one key is said for that, and it is not this one.
pub(super) fn opens(app: &App, agent: &UiAgent) -> Option<(&'static str, Do)> {
    let words = match app.status(agent) {
        _ if app.decision(&agent.session_id).is_some() => return None,
        Status::Finished => "o read",
        _ if app.has_result(agent) => "o result",
        _ => "o detail",
    };
    Some((words, Do::Open))
}

/// What the person can do with the selected agent, the most useful first;
/// `closer` is what `+` does here. A mission that is over is closed first.
fn gestures<'a>(app: &App, closer: &'a str) -> Vec<(&'a str, Do)> {
    let agent = app.selected_agent();
    let waits = agent.is_some_and(|agent| {
        app.decision(&agent.session_id).is_some() || app.status(agent).waits_for_you()
    });
    let mut keys = Vec::new();
    if app.on_one_over() && app.can_press(Do::SetAside).is_ok() {
        keys.push(("space a z close", Do::SetAside));
    } else if agent.is_some_and(|agent| app.to_close(agent)) {
        // On the line of the mission itself, that key has no agent to act on.
        keys.push(("space a c close", Do::CloseMission));
    }
    keys.push((closer, Do::ZoomIn));
    keys.extend(waits.then_some((ANSWER, Do::Open)));
    // Before what the bottom line and the panel say too: it is said nowhere else.
    // After everything on one that waits: what it asks comes first.
    let settings = agent.map(|_| (SETTINGS, Do::Tune));
    keys.extend(settings.filter(|_| !waits));
    keys.extend(agent.map_or(Some(("o detail", Do::Open)), |agent| opens(app, agent)));
    keys.push(("↵ open", Do::View));
    keys.extend(settings.filter(|_| waits));
    keys
}

/// The same on the lower edge of its card, those that fit: nobody has to guess
/// them, and a key that cannot act is not there.
pub(super) fn offer(app: &App, own: &mut Buffer) {
    let area = own.area;
    let room = area.width.saturating_sub(4);
    let keys = app.key_line(&gestures(app, "+ zoom"), " · ", room.saturating_sub(2));
    if keys.is_empty() || area.height < 2 {
        return;
    }
    let (x, y) = (area.x + 2, area.bottom() - 1);
    put(own, x, y, room, &format!(" {keys} "), fg(theme::LAVENDER));
}

/// What it is, its name and how it stands, for a list.
pub(crate) fn subagent_line(app: &App, drone: &Drone) -> (String, String, ratatui::style::Color) {
    let name = launched::name(drone);
    let kind = drone.kind.trim();
    let what = if kind.is_empty() || kind == name {
        name
    } else {
        format!("{kind}: {name}")
    };
    let (state, hue) = launched::state(app, drone);
    (what, state, hue)
}

/// The mark of a drone, by what it is. A running one blinks, each a step
/// apart from its neighbour.
pub(super) fn subagent_mark(app: &App, drone: &Drone, line: usize) -> &'static str {
    let (idle, lit) = match drone.source {
        DroneSource::Subagent => ("◇", "◆"),
        DroneSource::Command => ("▷", "▶"),
        DroneSource::Monitor => ("◎", "◉"),
        DroneSource::Program => ("▫", "▪"),
    };
    if drone.ended_at.is_some() {
        return if launched::failed(drone) { "✗" } else { idle };
    }
    if !app.animates() {
        return idle;
    }
    app.moving(STEADY_FPS);
    let odd = (app.beat() / 4 + i64::try_from(line).unwrap_or(0)) % 2 == 1;
    if odd { idle } else { lit }
}

/// The part of the virtual canvas on screen.
pub(super) struct Window {
    area: Rect,
    left: i32,
    top: i32,
}

impl Window {
    pub(super) fn put(&self, buffer: &mut Buffer, x: i32, y: i32, symbol: &str, style: Style) {
        let sx = x - self.left + i32::from(self.area.x);
        let sy = y - self.top + i32::from(self.area.y);
        if let (Ok(sx), Ok(sy)) = (u16::try_from(sx), u16::try_from(sy))
            && sx >= self.area.x
            && sx < self.area.right()
            && sy >= self.area.y
            && sy < self.area.bottom()
        {
            buffer[(sx, sy)].set_symbol(symbol).set_style(style);
        }
    }

    /// Copies what was drawn aside at `(x, y)` of the canvas.
    pub(super) fn blit(&self, buffer: &mut Buffer, from: &Buffer, x: i32, y: i32) {
        let size = from.area;
        for row in 0..size.height {
            for column in 0..size.width {
                let cell = &from[(column, row)];
                self.put(
                    buffer,
                    x + i32::from(column),
                    y + i32::from(row),
                    cell.symbol(),
                    cell.style(),
                );
            }
        }
    }

    /// A cell of a link between two cards: a drawing, never copied.
    fn link(&self, buffer: &mut Buffer, x: i32, y: i32, symbol: &str, style: Style) {
        self.put(buffer, x, y, symbol, style);
        if let Some(cell) = self.on_screen(x, y, 1, 1) {
            crate::select::map::mark(cell);
        }
    }

    /// Notes where a card went, for the selection of its text.
    pub(super) fn noted(&self, (x, y): Point, (width, height): (i32, i32)) {
        if let Some(outer) = self.on_screen(x, y, width, height) {
            let inner = self.on_screen(x + 1, y + 1, width - 2, height - 2);
            crate::select::map::framed(outer, inner.unwrap_or_default());
        }
    }

    pub(super) fn on_screen(&self, x: i32, y: i32, width: i32, height: i32) -> Option<Rect> {
        let left = (x - self.left + i32::from(self.area.x)).max(i32::from(self.area.x));
        let top = (y - self.top + i32::from(self.area.y)).max(i32::from(self.area.y));
        let right =
            (x + width - self.left + i32::from(self.area.x)).min(i32::from(self.area.right()));
        let bottom =
            (y + height - self.top + i32::from(self.area.y)).min(i32::from(self.area.bottom()));
        (right > left && bottom > top).then(|| {
            let to = |v: i32| u16::try_from(v).unwrap_or(0);
            Rect::new(to(left), to(top), to(right - left), to(bottom - top))
        })
    }
}

/// The part of a new card's link grown so far, 0 to 1; `None` once it is whole.
fn growth(app: &App, node: &Node) -> Option<i64> {
    app.age_of(&node.agent.session_id)
        .filter(|age| *age < EDGE_MS)
}

/// The links above every agent, plain lines.
fn links(app: &App, window: &Window, buffer: &mut Buffer, nodes: &[Node]) {
    let style = fg(theme::FAINT);
    let whole = |node: &&Node| growth(app, node).is_none();
    // Which sides of each cell the links leave by.
    let mut cells: BTreeMap<Point, u8> = BTreeMap::new();
    for node in nodes.iter().filter(whole) {
        let Some((&start, &end)) = node.via.first().zip(node.via.last()) else {
            continue;
        };
        let mut points = vec![start];
        points.extend(node.path());
        points.push(end);
        for at in points.windows(3) {
            *cells.entry(at[1]).or_default() |= side(at[1], at[0]) | side(at[1], at[2]);
        }
    }
    for (&(x, y), &sides) in &cells {
        window.link(buffer, x, y, joint(sides), style);
    }
    for node in nodes {
        if let Some(age) = growth(app, node) {
            grow(app, window, buffer, &node.path(), age);
        }
    }
    // Dots run down to each agent at work, over the links of all of them.
    for node in nodes.iter().filter(whole) {
        if app.animates() && app.status(node.agent) == Status::Working {
            flow(app, window, buffer, &node.path());
        }
    }
}

const UP: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 4;
const RIGHT: u8 = 8;

/// The side of the cell `at` that `to`, beside it, is on.
fn side(at: Point, to: Point) -> u8 {
    match (to.0 - at.0, to.1 - at.1) {
        (0, y) if y < 0 => UP,
        (0, y) if y > 0 => DOWN,
        (x, _) if x < 0 => LEFT,
        (x, _) if x > 0 => RIGHT,
        _ => 0,
    }
}

/// The line that leaves a cell by these sides.
fn joint(sides: u8) -> &'static str {
    const UP_DOWN: u8 = UP | DOWN;
    const ACROSS: u8 = LEFT | RIGHT;
    match (sides & UP_DOWN, sides & ACROSS) {
        (_, 0) => "│",
        (0, _) => "─",
        (UP, LEFT) => "┘",
        (UP, RIGHT) => "└",
        (UP, _) => "┴",
        (DOWN, LEFT) => "┐",
        (DOWN, RIGHT) => "┌",
        (DOWN, _) => "┬",
        (_, LEFT) => "┤",
        (_, RIGHT) => "├",
        _ => "┼",
    }
}

fn grow(app: &App, window: &Window, buffer: &mut Buffer, points: &[Point], age: i64) {
    app.moving(FAST_FPS);
    let count =
        usize::try_from(age).unwrap_or(0) * points.len() / usize::try_from(EDGE_MS).unwrap_or(1);
    for (index, &(x, y)) in points.iter().take(count).enumerate() {
        let (symbol, color) = if index + 2 >= count {
            ("●", theme::TEXT)
        } else {
            ("•", theme::BLUE)
        };
        window.link(buffer, x, y, symbol, fg(color));
    }
}

/// Every sixth cell of the link carries a dot, one cell further each step. A link
/// that is not on screen asks for no other drawing.
fn flow(app: &App, window: &Window, buffer: &mut Buffer, points: &[Point]) {
    let step = app.beat();
    let mut seen = false;
    for (index, &(x, y)) in points.iter().enumerate() {
        seen |= window.on_screen(x, y, 1, 1).is_some();
        if (i64::try_from(index).unwrap_or(0) - step).rem_euclid(6) == 0 {
            window.put(buffer, x, y, "•", fg(theme::BLUE));
        }
    }
    if seen {
        app.moving(STEADY_FPS);
    }
}

/// The cells a message crosses: up to the ancestor both ends share, then down.
/// `above` says who is over an agent, and `way` the cells between the two.
fn route<'a>(
    from: &'a str,
    to: &'a str,
    above: impl Fn(&'a str) -> Option<&'a str>,
    way: impl Fn(&'a str) -> Vec<Point>,
) -> Option<Vec<Point>> {
    let chain = |id: &'a str| {
        // A loop in the records cannot hang the interface.
        std::iter::successors(Some(id), |id| above(id))
            .take(8)
            .collect::<Vec<_>>()
    };
    let (up, down) = (chain(from), chain(to));
    let shared = up.iter().position(|id| down.contains(id))?;
    let end = down.iter().position(|id| *id == up[shared])?;
    let mut points = Vec::new();
    for id in &up[..shared] {
        points.extend(way(id).into_iter().rev());
    }
    for id in down[..end].iter().rev() {
        points.extend(way(id));
    }
    (!points.is_empty()).then_some(points)
}

/// A comet on its way: a head and two fading cells behind it.
fn packet(app: &App, window: &Window, buffer: &mut Buffer, points: &[Point], packet: &Packet) {
    let age = app.now - packet.at;
    if !(0..PACKET_MS).contains(&age) {
        return;
    }
    app.moving(FAST_FPS);
    let last = i64::try_from(points.len() - 1).unwrap_or(0);
    let head = usize::try_from(age * last / PACKET_MS).unwrap_or(0);
    for (tail, (symbol, fade)) in [("●", 0.0), ("•", 0.3), ("·", 0.6)].into_iter().enumerate()
    {
        if let Some(&(x, y)) = head.checked_sub(tail).and_then(|at| points.get(at)) {
            let color = theme::mix(packet.said.color(), theme::BASE, fade);
            let style = if tail == 0 { bold(color) } else { fg(color) };
            window.link(buffer, x, y, symbol, style);
        }
    }
}

/// The cards on their trunk. The plan says where each one goes, and the arrows
/// and the scrolling read the same one.
fn cards(app: &mut App, buffer: &mut Buffer, inside: Rect) -> Out {
    let (width, height) = (i32::from(inside.width) - 2, i32::from(inside.height));
    let mut cards = app.trunk(width, height);
    let new = std::mem::take(&mut cards.new);
    if !new.is_empty() {
        drop(cards);
        app.settle_sides(new);
        cards = app.trunk(width, height);
    }
    let here: &App = app;
    let top = here.settled(&cards, height);
    let plan = &cards.plan;
    let window = window(inside, top);
    // A card is measured before the links are drawn, on screen or not: they start
    // under it.
    let mut faces: HashMap<&str, Face> = plan
        .slots
        .iter()
        .filter_map(|slot| Some((slot.id, Face::of(here, slot)?)))
        .collect();
    let branches = Branches::of(plan, &faces);
    let chosen = here.selected.as_deref();
    let lit = chosen.map_or_else(Default::default, |id| plan.lineage(id));
    for id in &lit {
        if let Some(face) = faces.get_mut(id) {
            face.light();
        }
    }
    branches.draw(here, &window, buffer, plan, &lit);
    for heading in &plan.headings {
        set_apart(&window, buffer, heading);
    }
    if here.animates() {
        for message in &here.motion.packets {
            let ends = plan.slot(&message.from).zip(plan.slot(&message.to));
            let points = ends.and_then(|(from, to)| {
                let above = |id: &str| plan.slot(id)?.above;
                route(from.id, to.id, above, |id| branches.way(id).to_vec())
            });
            if let Some(points) = points {
                packet(here, &window, buffer, &points, message);
            }
        }
    }
    let mut out = Out::default();
    let mut hits = Vec::new();
    for slot in &plan.slots {
        let Some(face) = faces.get(slot.id) else {
            continue;
        };
        let hidden = slot.hides.iter().filter_map(|id| here.agent(id));
        out.add(
            here,
            (slot.y, slot.y + face.taken()),
            (top, top + height),
            std::iter::once(face.agent).chain(hidden),
        );
        let Some(rect) = window.on_screen(slot.x, slot.y, slot.width, face.taken()) else {
            continue;
        };
        // A new card waits for its link, then draws its border.
        let wait = if branches.way(slot.id).is_empty() {
            0
        } else {
            EDGE_MS
        };
        match here.age_of(slot.id).map(|age| age - wait) {
            Some(age) if slot.side.is_some() && age < 0 => continue,
            Some(age) if slot.side.is_some() && age < REVEAL_MS => {
                let size = (slot.width, face.height());
                reveal(
                    here,
                    &window,
                    buffer,
                    face.agent,
                    (slot.x, slot.y),
                    size,
                    age,
                );
                continue;
            }
            _ => face.draw(here, &window, buffer, slot, branches.drop(slot.id)),
        }
        hits.push((rect, slot.id.to_owned()));
    }
    let open = cards.open;
    app.zoom.top = top;
    app.zoom.open = open;
    app.hits.extend(hits);
    out
}

/// The words over the cards nothing links, and a faint rule as wide as they are.
fn set_apart(window: &Window, buffer: &mut Buffer, heading: &crate::trunk::Heading) {
    let words = heading.what.words();
    let long = i32::try_from(words.width()).unwrap_or(0);
    let mut x = heading.x;
    if long + 2 <= heading.width {
        for symbol in words.graphemes(true) {
            window.put(buffer, x, heading.y, symbol, fg(theme::DIM));
            x += 1;
        }
        x += 1;
    }
    for x in x..heading.x + heading.width {
        window.link(buffer, x, heading.y, "─", fg(theme::FAINT));
    }
}

fn window(inside: Rect, top: i32) -> Window {
    Window {
        area: Rect::new(inside.x + 1, inside.y, inside.width - 2, inside.height),
        left: 0,
        top,
    }
}

/// Draws the overview or a zoom, which only go up and down, where
/// [`App::settle_top`] left them.
fn upright(app: &mut App, buffer: &mut Buffer, inside: Rect, level: Level) -> Out {
    let (width, height) = (i32::from(inside.width) - 2, i32::from(inside.height));
    let top = app.settle_top(level, width, height);
    app.zoom.top = top;
    let plan = layout::plan(app, level, width);
    let hits = drawn(app, buffer, &window(inside, top), &plan);
    let mut out = Out::default();
    for node in &plan.nodes {
        let rows = (node.y, node.end());
        out.add(app, rows, (top, top + height), std::iter::once(node.agent));
    }
    app.hits.extend(hits);
    out
}

/// Draws a plan, and returns where each agent went.
fn drawn(
    app: &App,
    buffer: &mut Buffer,
    window: &Window,
    plan: &layout::Plan,
) -> Vec<(Rect, String)> {
    let nodes = &plan.nodes;
    let linked = nodes.len() == 1 || nodes.iter().any(|n| !n.via.is_empty());
    links(app, window, buffer, nodes);
    for heading in &plan.headings {
        set_apart(window, buffer, heading);
    }
    if linked && app.animates() {
        for message in &app.motion.packets {
            let ends = plan.find(&message.from).zip(plan.find(&message.to));
            let points = ends.and_then(|(from, to)| {
                let above = |id: &str| {
                    let parent = plan.find(id)?.agent.parent.as_deref()?;
                    plan.find(parent).map(|n| n.agent.session_id.as_str())
                };
                let way = |id: &str| plan.find(id).map(Node::path).unwrap_or_default();
                route(&from.agent.session_id, &to.agent.session_id, above, way)
            });
            if let Some(points) = points {
                packet(app, window, buffer, &points, message);
            }
        }
    }
    let mut hits = Vec::new();
    for (at, node) in nodes.iter().enumerate() {
        let mut under = Vec::new();
        // A new card waits for its link, then draws its border.
        let root = linked && at == 0;
        let wait = if linked { EDGE_MS } else { 0 };
        match app.age_of(&node.agent.session_id).map(|age| age - wait) {
            Some(age) if !root && age < 0 => continue,
            Some(age) if !root && age < REVEAL_MS && node.look != Look::Line => {
                let size = (node.width, node.height);
                reveal(app, window, buffer, node.agent, (node.x, node.y), size, age);
                continue;
            }
            _ => match node.look {
                Look::Line => super::zoom::line(app, window, buffer, node),
                Look::Large | Look::Whole => {
                    under = super::zoom::card(app, window, buffer, node);
                }
            },
        }
        if let Some(rect) = window.on_screen(node.x, node.y, node.width, node.height) {
            hits.push((rect, node.agent.session_id.clone()));
        }
        // After the card: a click on one of these lines is found first.
        hits.append(&mut under);
    }
    hits
}

/// The border of a new card drawing itself clockwise, bright at its head.
fn reveal(
    app: &App,
    window: &Window,
    buffer: &mut Buffer,
    agent: &UiAgent,
    (left, top): Point,
    (width, height): (i32, i32),
    age: i64,
) {
    app.moving(FAST_FPS);
    let (right, bottom) = (width - 1, height - 1);
    let [tl, tr, bl, br, flat, upright] = role::Role::of(app, agent).edges(false);
    let mut border: Vec<(Point, &str)> = vec![((0, 0), tl)];
    border.extend((1..right).map(|x| ((x, 0), flat)));
    border.push(((right, 0), tr));
    border.extend((1..bottom).map(|y| ((right, y), upright)));
    border.push(((right, bottom), br));
    border.extend((1..right).rev().map(|x| ((x, bottom), flat)));
    border.push(((0, bottom), bl));
    border.extend((1..bottom).rev().map(|y| ((0, y), upright)));
    let count =
        usize::try_from(age).unwrap_or(0) * border.len() / usize::try_from(REVEAL_MS).unwrap_or(1);
    let own = coat::pale(agent);
    for (index, &((x, y), symbol)) in border.iter().take(count).enumerate() {
        let (symbol, color) = if index + 3 >= count {
            ("●", theme::TEXT.into())
        } else {
            (symbol, own)
        };
        window.put(buffer, left + x, top + y, symbol, fg(color));
    }
}

pub(super) fn gauge(percent: Option<u8>, cells: usize) -> String {
    let filled = percent.map_or(0, |p| (usize::from(p) * cells + 50) / 100);
    format!("{}{}", "▰".repeat(filled), "▱".repeat(cells - filled))
}

/// What a lead has under it.
pub(super) fn leads_what(app: &App, lead: &UiAgent) -> String {
    let under = app.under(&lead.session_id);
    let missions = under.iter().filter(|a| app.is_mission(a)).count();
    let workers = under.iter().filter(|a| a.place == Place::Worker);
    let workers = workers.filter(|a| app.mission_shown(a).is_none()).count();
    format!("missions {missions}  workers {workers}")
}

/// Repaints the border of a card drawn aside, its title left as it is.
pub(super) fn border(own: &mut Buffer, color: ratatui::style::Color) {
    let area = own.area;
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            let edge =
                y == area.y || y == area.bottom() - 1 || x == area.x || x == area.right() - 1;
            let cell = &mut own[(x, y)];
            if edge && role::FRAMES.contains(cell.symbol()) {
                cell.set_fg(color);
            }
        }
    }
}
