//! The Tree view: cards joined by dotted links when there is room, the same
//! tree as an indented outline otherwise.

use std::collections::{BTreeMap, BTreeSet};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{Drone, DroneEnd, DroneSource, Place, UiAgent};

use super::{
    Frame, age, aside, boxed, color, glyph, nobody, percent, place_of, put, role_in, since,
};
use crate::app::{App, Status, Zone};
use crate::can::Do;
use crate::layout::{self, Look, Node, Point};
use crate::motion::{EDGE_MS, FAST_FPS, PACKET_MS, Packet, REVEAL_MS, STEADY_FPS};
use crate::theme::{self, bold, fg};
use crate::tree::{self, Row};
use crate::zoom::Level;

pub(super) fn tree(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let frame = if app.zone == Zone::View {
        Frame::Focused
    } else {
        Frame::Plain
    };
    let roots = tree::roots(app);
    let title = match roots.as_slice() {
        [root] => format!("TREE · {}", app.title(root)),
        [] => "TREE".to_owned(),
        [root, ..] => match app.left_under(root) {
            Some(crate::app::Left::Mission(name)) => {
                format!("TREE · left by {}", app.mission_called(name))
            }
            Some(from) => format!("TREE · left by {}", from.title()),
            None if app.to_close(root) => "TREE · to close".to_owned(),
            None if app.mission_shown(root).is_some() => "TREE · missions".to_owned(),
            None if root.outside_missions() => {
                "TREE · no mission · launched before 0.25.0".to_owned()
            }
            None => "TREE · on their own".to_owned(),
        },
    };
    let empty = roots.is_empty() && !app.filter.is_empty() && app.count_of(&app.filter) == 0;
    app.zoom.area = area;
    let level = app.level();
    let title = match (level, app.zoom.on.last().and_then(|id| app.agent(id))) {
        (Level::Zoom, Some(on)) => format!("TREE · {} · zoom", app.title(on)),
        (Level::Overview, _) => format!("{title} · overview"),
        _ => title,
    };
    let inside = boxed(buffer, area, &title, frame);
    if inside.width < 10 || inside.height < 2 {
        return;
    }
    let out = match level {
        Level::Overview => {
            let under = why(app, buffer, inside);
            upright(app, buffer, under, level)
        }
        Level::Outline => outline(app, buffer, inside),
        Level::Cards => cards(app, buffer, inside),
        Level::Zoom if app.sheet().is_some() => match app.draw_sheet(buffer, inside) {
            Some(under) => upright(app, buffer, under, level),
            None => Out::default(),
        },
        Level::Zoom => {
            let under = app.draw_no_action(buffer, inside);
            upright(app, buffer, under, level)
        }
    };
    if empty {
        let under = Rect {
            y: inside.y + 1,
            height: inside.height - 1,
            ..inside
        };
        nobody(app, buffer, under);
    }
    // What is not in this tree, in full then in fewer words: first who the
    // filter shows elsewhere, else what is hidden. A zoom hides nothing.
    let missing = match (level, tree::elsewhere(app), app.hidden()) {
        (Level::Zoom, _, _) | (_, 0, 0) => None,
        (_, 0, hidden) => Some((
            format!(" {} hidden · . show ", app.hidden_words()),
            format!(" {hidden} hidden · . show "),
        )),
        (_, more, _) => Some((
            format!(" {more} more in another tree · v lists all "),
            format!(" {more} more · v lists all "),
        )),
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

/// The agents not whole on screen on one side, and how many of them wait for
/// the person.
#[derive(Clone, Copy, Default)]
struct Gone {
    agents: usize,
    waits: usize,
}

impl Gone {
    fn add(&mut self, app: &App, agent: &UiAgent) {
        self.agents += 1;
        self.waits += usize::from(app.status(agent).waits_for_you());
    }

    /// What the frame says of it, in the first words that fit in `room`.
    fn words(self, mark: &str, room: u16) -> Option<String> {
        let waits = match self.waits {
            0 => String::new(),
            n => format!(" · {}", Status::Waits(n).words()),
        };
        [" more", ""]
            .iter()
            .map(|more| format!(" {mark} {}{more}{waits} ", self.agents))
            .find(|text| self.agents > 0 && text.width() <= usize::from(room))
    }

    fn style(self) -> ratatui::style::Style {
        let color = if self.waits > 0 {
            theme::RED
        } else {
            theme::LAVENDER
        };
        bold(color)
    }
}

/// What a view leaves out of sight, each agent on one side.
#[derive(Clone, Copy, Default)]
struct Out {
    above: Gone,
    below: Gone,
    left: Gone,
    right: Gone,
}

impl Out {
    /// The agents of `plan` not whole in a view of `width` by `height` whose
    /// corner is at `left`, `top`.
    fn of(app: &App, plan: &layout::Plan, corner: (i32, i32), view: (i32, i32)) -> Self {
        let ((left, top), (width, height)) = (corner, view);
        let mut out = Self::default();
        for node in &plan.nodes {
            let side = if node.x < left {
                &mut out.left
            } else if node.x + node.width > left + width {
                &mut out.right
            } else if node.y < top {
                &mut out.above
            } else if node.end() > top + height {
                &mut out.below
            } else {
                continue;
            };
            side.add(app, node.agent);
        }
        out
    }

    /// The columns its words take on the lower edge.
    fn low(self) -> u16 {
        [self.below, self.left, self.right]
            .iter()
            .filter_map(|gone| gone.words("▾", u16::MAX))
            .map(|text| u16::try_from(text.width()).unwrap_or(0) + 1)
            .sum()
    }
}

/// How many agents are out of sight, on the edges of the frame; returns the
/// width taken on the lower one, where `kept` is left free when it can be.
fn edges(buffer: &mut Buffer, area: Rect, left: u16, kept: u16, out: Out) -> u16 {
    let long = |text: &str| u16::try_from(text.width()).unwrap_or(0);
    // Over the end of a long title: the count matters more.
    if let Some(text) = out.above.words("▴", area.width.saturating_sub(12)) {
        let width = long(&text);
        let x = area.right() - width - 2;
        put(buffer, x, area.y, width, &text, out.above.style());
    }
    let mut taken = 0;
    for (mark, gone) in [("▾", out.below), ("◂", out.left), ("▸", out.right)] {
        let from = left + taken + 2;
        let room = area.width.saturating_sub(from + 1);
        let words = gone.words(mark, room.saturating_sub(kept));
        let Some(text) = words.or_else(|| gone.words(mark, room)) else {
            continue;
        };
        let (x, y, width) = (area.x + from, area.bottom() - 1, long(&text));
        put(buffer, x, y, width, &text, gone.style());
        taken += width + 1;
    }
    taken
}

/// Says on the first line why the cards are not shown, when volee chose so;
/// returns what is left under it.
fn why(app: &App, buffer: &mut Buffer, inside: Rect) -> Rect {
    let words = app.why_overview().filter(|_| app.demo.is_none());
    let Some(words) = words.filter(|_| inside.height > 4) else {
        return inside;
    };
    put(
        buffer,
        inside.x + 1,
        inside.y,
        inside.width.saturating_sub(2),
        &words,
        fg(theme::YELLOW),
    );
    Rect {
        y: inside.y + 1,
        height: inside.height - 1,
        ..inside
    }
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
        Level::Cards | Level::Outline => "- overview",
    };
    // The selected card says its own; on lines there is no card to say them.
    let mut keys = match level {
        Level::Overview => gestures(app, "+ cards"),
        Level::Outline => gestures(app, "+ zoom"),
        Level::Zoom if app.on_a_line() => gestures(app, "+ zoom"),
        Level::Cards | Level::Zoom => Vec::new(),
    };
    keys.extend([(less, Do::ZoomOut), ("0 auto", Do::ZoomAuto)]);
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
    keys.extend(agent.map_or(Some(("o detail", Do::Open)), |agent| opens(app, agent)));
    keys.push(("↵ open", Do::View));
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

pub(crate) fn subagent_line(app: &App, drone: &Drone) -> (String, String, ratatui::style::Color) {
    let what = drone.task.clone().map_or_else(
        || drone.kind.clone(),
        |task| format!("{}: {task}", drone.kind),
    );
    match (drone.ended_at, drone.end) {
        (None, _) => (
            what,
            format!("{} {}", app.spinner("●"), age(app.now - drone.started_at)),
            theme::BLUE.into(),
        ),
        (Some(end), DroneEnd::Done) => (
            what,
            format!("✓ {}", age(app.now - end)),
            theme::GREEN.into(),
        ),
        (Some(end), DroneEnd::Failed) => {
            (what, format!("✗ {}", age(app.now - end)), theme::RED.into())
        }
    }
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
        return if drone.end == DroneEnd::Failed {
            "✗"
        } else {
            idle
        };
    }
    if !app.animates() {
        return idle;
    }
    app.moving(STEADY_FPS);
    let odd = (app.beat() / 4 + i64::try_from(line).unwrap_or(0)) % 2 == 1;
    if odd { idle } else { lit }
}

fn outline(app: &mut App, buffer: &mut Buffer, inside: Rect) -> Out {
    let rows = tree::rows(app);
    let visible = usize::from(inside.height.saturating_sub(1));
    let at = rows.iter().position(|r| r.id == app.selected).unwrap_or(0);
    let skip = (at + 1).saturating_sub(visible);
    // The fixed columns on the right, narrower ones dropped on a small view.
    let roomy = inside.width >= 66;
    let right = if roomy { 33 } else { 21 };
    // The mark of an opinion is on the left of the state: without the role between
    // them, the name leaves its column too.
    let name_width = inside.width.saturating_sub(right + 4 + u16::from(!roomy));
    let out = Out {
        above: gone(app, &rows[..skip]),
        below: gone(app, rows.get(skip + visible..).unwrap_or_default()),
        ..Out::default()
    };
    let mut hits = Vec::new();
    for (line, row) in rows.iter().skip(skip).take(visible).enumerate() {
        let y = inside.y + 1 + u16::try_from(line).unwrap_or(0);
        let x = put(
            buffer,
            inside.x + 3,
            y,
            name_width,
            &row.links,
            fg(theme::FAINT),
        );
        let room = (inside.x + 3 + name_width).saturating_sub(x);
        let column = inside.right().saturating_sub(right);
        if let Some(agent) = row.id.as_deref().and_then(|id| app.agent(id)) {
            let selected = row.id == app.selected;
            let status = app.status(agent);
            if selected {
                put(buffer, inside.x + 1, y, 1, "▸", bold(theme::LAVENDER));
            }
            let lead = app.leads(agent);
            let working = status == Status::Working;
            let (mark, mark_color) = if lead {
                ("◆", theme::MAUVE.into())
            } else {
                let mark = if working { app.spinner("●") } else { "●" };
                let call = app.call_of(agent, status);
                (mark, call.unwrap_or_else(|| color(status)))
            };
            put(buffer, x, y, 1, mark, fg(mark_color));
            let style = if selected {
                bold(theme::LAVENDER)
            } else {
                fg(theme::TEXT)
            };
            put(
                buffer,
                x + 2,
                y,
                room.saturating_sub(2),
                &app.title(agent),
                style,
            );
            counted(app, buffer, (x, y), room, agent);
            let mut at = column;
            if roomy {
                put(buffer, at, y, 11, role_in(app, agent), fg(theme::DIM));
                at += 12;
            }
            // The same short words as the All view for a preparation.
            let words = app.preparing_least(agent);
            let words = words.unwrap_or_else(|| app.words(agent, status));
            let text = format!("{} {words}", glyph(app, status));
            if app.opinion_of(agent).is_some() {
                put(buffer, at - 1, y, 1, "◐", fg(theme::YELLOW));
            }
            put(buffer, at, y, 15, &text, fg(color(status)));
            put(
                buffer,
                inside.right().saturating_sub(5),
                y,
                4,
                &agent
                    .context_percent
                    .map_or_else(String::new, |_| percent(agent)),
                fg(theme::DIM),
            );
            hits.push((
                Rect::new(inside.x, y, inside.width, 1),
                agent.session_id.clone(),
            ));
        } else if let Some(subagent) = subagent_of(app, row) {
            let (what, state, state_color) = subagent_line(app, subagent);
            let mark = subagent_mark(app, subagent, line);
            put(buffer, x, y, 1, mark, fg(state_color));
            let width = inside.right().saturating_sub(x + 2 + 11);
            put(buffer, x + 2, y, width, &what, fg(theme::DIM));
            put(
                buffer,
                inside.right().saturating_sub(10),
                y,
                9,
                &state,
                fg(state_color),
            );
        }
    }
    app.hits.extend(hits);
    out
}

/// Where a mission is in its actions, after its name and whole or not at all.
fn counted(app: &App, buffer: &mut Buffer, (x, y): (u16, u16), room: u16, agent: &UiAgent) {
    let said = app.title(agent).width() + 4;
    let free = usize::from(room).saturating_sub(said + 2);
    let counts = app.counts_of(agent, free);
    if counts.width() <= free {
        let x = x + u16::try_from(said).unwrap_or(0);
        put(buffer, x, y, room, &counts, fg(theme::DIM));
    }
}

/// The agents with a row, or a row of a subagent, among `rows`.
fn gone(app: &App, rows: &[Row]) -> Gone {
    let id = |row: &Row| {
        let under = row.subagent.as_ref().map(|(id, _)| id.clone());
        row.id.clone().or(under)
    };
    let ids: BTreeSet<String> = rows.iter().filter_map(id).collect();
    let mut gone = Gone::default();
    for agent in ids.iter().filter_map(|id| app.agent(id)) {
        gone.add(app, agent);
    }
    gone
}

fn subagent_of<'a>(app: &'a App, row: &Row) -> Option<&'a Drone> {
    let (id, index) = row.subagent.as_ref()?;
    app.agent(id)?.drones.get(*index)
}

// ---- cards -----------------------------------------------------------------

/// Drones listed under a card before "+N more".
const SUBAGENTS: usize = 5;

pub(crate) fn size(app: &App, agent: &UiAgent) -> (i32, i32) {
    match agent.place {
        Place::Worker if app.mission_shown(agent).is_some() => (30, 10),
        Place::Lead => (44, 6),
        Place::Mission => (32, 5),
        Place::Worker | Place::Own => (25, 9),
    }
}

pub(crate) fn below(app: &App, agent: &UiAgent) -> i32 {
    let n = tree::drones(app, agent).len() + usize::from(tree::folded(app, agent) > 0);
    i32::try_from(n.min(SUBAGENTS + 1)).unwrap_or(0)
}

/// The part of the virtual canvas on screen.
pub(super) struct Window {
    area: Rect,
    left: i32,
    top: i32,
}

impl Window {
    pub(super) fn put(
        &self,
        buffer: &mut Buffer,
        x: i32,
        y: i32,
        symbol: &str,
        style: ratatui::style::Style,
    ) {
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
    fn link(
        &self,
        buffer: &mut Buffer,
        x: i32,
        y: i32,
        symbol: &str,
        style: ratatui::style::Style,
    ) {
        self.put(buffer, x, y, symbol, style);
        if let Some(cell) = self.on_screen(x, y, 1, 1) {
            crate::select::map::mark(cell);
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

/// The links above every agent: dotted between cards, plain lines at the
/// levels where they turn.
fn links(app: &App, window: &Window, buffer: &mut Buffer, nodes: &[Node], dotted: bool) {
    let style = fg(theme::FAINT);
    let whole = |node: &&Node| growth(app, node).is_none();
    // Which sides of each cell the links leave by, and where they turn.
    let mut cells: BTreeMap<Point, u8> = BTreeMap::new();
    let mut turns: BTreeSet<Point> = BTreeSet::new();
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
        turns.extend(&node.via[1..node.via.len() - 1]);
    }
    for (&(x, y), &sides) in &cells {
        let symbol = match (dotted, sides) {
            (true, _) if turns.contains(&(x, y)) => "•",
            (true, sides) if sides & (LEFT | RIGHT) == 0 => "┊",
            (true, _) => "┈",
            (false, sides) => joint(sides),
        };
        window.link(buffer, x, y, symbol, style);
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

/// Every sixth cell of the link carries a dot, one cell further each step.
fn flow(app: &App, window: &Window, buffer: &mut Buffer, points: &[Point]) {
    app.moving(STEADY_FPS);
    let step = app.beat();
    for (index, &(x, y)) in points.iter().enumerate() {
        if (i64::try_from(index).unwrap_or(0) - step).rem_euclid(6) == 0 {
            window.put(buffer, x, y, "•", fg(theme::BLUE));
        }
    }
}

/// The cells a message crosses: up to the ancestor both ends share, then down.
fn route(all: &[Node], from: &str, to: &str) -> Option<Vec<Point>> {
    let find = |id: &str| all.iter().find(|n| n.agent.session_id == id);
    let chain = |id: &str| {
        let mut chain: Vec<&Node> = find(id).into_iter().collect();
        // A loop in the records cannot hang the interface.
        while chain.len() < 8 {
            let Some(parent) = chain
                .last()
                .and_then(|n| n.agent.parent.as_deref())
                .and_then(find)
            else {
                break;
            };
            chain.push(parent);
        }
        chain
    };
    let (mut up, mut down) = (chain(from), chain(to));
    let shared = up.iter().position(|a| {
        down.iter()
            .any(|b| b.agent.session_id == a.agent.session_id)
    })?;
    let meet = up[shared].agent.session_id.clone();
    up.truncate(shared + 1);
    let end = down.iter().position(|b| b.agent.session_id == meet)?;
    down.truncate(end + 1);
    let mut points = Vec::new();
    for pair in up.windows(2) {
        points.extend(pair[0].path().into_iter().rev());
    }
    for pair in down.windows(2).rev() {
        points.extend(pair[0].path());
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

fn cards(app: &mut App, buffer: &mut Buffer, inside: Rect) -> Out {
    let view_width = i32::from(inside.width) - 2;
    let plan = layout::cards(app, view_width);
    let canvas = plan.width;
    // Centred when it fits; else scrolled so the selection is in view.
    let selected = app.selected.as_deref().and_then(|id| plan.find(id));
    let left = if canvas <= view_width {
        -(view_width - canvas) / 2
    } else {
        selected.map_or(0, |n| {
            (n.x + n.width / 2 - view_width / 2).clamp(0, canvas - view_width)
        })
    };
    let height = i32::from(inside.height);
    let top = selected.map_or(0, |n| (n.end() - height).max(0).min(n.y));
    let hits = drawn(app, buffer, &window(inside, left, top), &plan, true);
    let out = Out::of(app, &plan, (left, top), (view_width, height));
    app.hits.extend(hits);
    // What is out of the window is said at its edge.
    let middle = inside.y + inside.height / 2;
    if left > 0 {
        put(buffer, inside.x, middle, 1, "◂", bold(theme::LAVENDER));
    }
    if left + view_width < canvas {
        put(
            buffer,
            inside.right() - 1,
            middle,
            1,
            "▸",
            bold(theme::LAVENDER),
        );
    }
    out
}

fn window(inside: Rect, left: i32, top: i32) -> Window {
    Window {
        area: Rect::new(inside.x + 1, inside.y, inside.width - 2, inside.height),
        left,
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
    let hits = drawn(app, buffer, &window(inside, 0, top), &plan, false);
    let out = Out::of(app, &plan, (0, top), (width, height));
    app.hits.extend(hits);
    out
}

/// Draws a plan, and returns where each agent went.
fn drawn(
    app: &App,
    buffer: &mut Buffer,
    window: &Window,
    plan: &layout::Plan,
    dotted: bool,
) -> Vec<(Rect, String)> {
    let nodes = &plan.nodes;
    let linked = nodes.len() == 1 || nodes.iter().any(|n| !n.via.is_empty());
    links(app, window, buffer, nodes, dotted);
    if linked && app.animates() {
        for message in &app.motion.packets {
            if let Some(points) = route(nodes, &message.from, &message.to) {
                packet(app, window, buffer, &points, message);
            }
        }
    }
    let mut hits = Vec::new();
    for (at, node) in nodes.iter().enumerate() {
        // A new card waits for its link, then draws its border.
        let root = linked && at == 0;
        let wait = if linked { EDGE_MS } else { 0 };
        match app.age_of(&node.agent.session_id).map(|age| age - wait) {
            Some(age) if !root && age < 0 => continue,
            Some(age) if !root && age < REVEAL_MS && node.look != Look::Line => {
                reveal(app, window, buffer, node, age);
                continue;
            }
            _ => match node.look {
                Look::Card => card(app, window, buffer, node),
                Look::Line => super::zoom::line(app, window, buffer, node),
                Look::Large | Look::Whole => super::zoom::card(app, window, buffer, node),
            },
        }
        if let Some(rect) = window.on_screen(node.x, node.y, node.width, node.height) {
            hits.push((rect, node.agent.session_id.clone()));
        }
    }
    hits
}

/// The border of a new card drawing itself clockwise, bright at its head.
fn reveal(app: &App, window: &Window, buffer: &mut Buffer, node: &Node, age: i64) {
    app.moving(FAST_FPS);
    let (right, bottom) = (node.width - 1, node.height - 1);
    let mut border: Vec<(Point, &str)> = vec![((0, 0), "╭")];
    border.extend((1..right).map(|x| ((x, 0), "─")));
    border.push(((right, 0), "╮"));
    border.extend((1..bottom).map(|y| ((right, y), "│")));
    border.push(((right, bottom), "╯"));
    border.extend((1..right).rev().map(|x| ((x, bottom), "─")));
    border.push(((0, bottom), "╰"));
    border.extend((1..bottom).rev().map(|y| ((0, y), "│")));
    let count =
        usize::try_from(age).unwrap_or(0) * border.len() / usize::try_from(REVEAL_MS).unwrap_or(1);
    let lead = app.leads(node.agent);
    let color = if lead { theme::MAUVE } else { theme::BLUE };
    for (index, &((x, y), symbol)) in border.iter().take(count).enumerate() {
        let (symbol, color) = if index + 3 >= count {
            ("●", theme::TEXT)
        } else {
            (symbol, color)
        };
        window.put(buffer, node.x + x, node.y + y, symbol, fg(color));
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

#[allow(clippy::too_many_lines)] // One card, read from top to bottom.
fn card(app: &App, window: &Window, buffer: &mut Buffer, node: &Node) {
    let agent = node.agent;
    let status = app.status(agent);
    let width = u16::try_from(node.width).unwrap_or(0);
    let height = u16::try_from(node.height).unwrap_or(0);
    let mut own = Buffer::empty(Rect::new(0, 0, width, height));
    let selected = Some(&agent.session_id) == app.selected.as_ref();
    let frame = if selected {
        Frame::Focused
    } else if status.waits_for_you() {
        Frame::Waiting
    } else {
        Frame::Plain
    };
    let big = matches!(agent.place, Place::Lead | Place::Mission);
    let title = match (&agent.model, big) {
        (Some(model), true) => format!("{} · {model}", app.title(agent)),
        _ => app.title(agent),
    };
    let whole = own.area;
    let inside = aside(&mut own, whole, &title, frame);
    if let Some(call) = app.call_of(agent, status) {
        border(&mut own, call);
    }
    let text = width.saturating_sub(4);
    let mut y = inside.y;
    let mut line = |own: &mut Buffer, content: &str, style| {
        if y < inside.bottom() {
            put(own, 2, y, text, content, style);
            y += 1;
        }
    };
    let node_above = crate::missions::facts::is_node(agent);
    let state = match status {
        _ if node_above && !app.to_close(agent) => {
            format!("{} {}", glyph(app, status), app.summary(agent))
        }
        Status::Waits(1) => "◉ 1 worker waits".to_owned(),
        Status::Waits(n) => format!("◉ {n} workers wait"),
        _ => {
            let age = match agent.preparation {
                Some(_) => String::new(), // It counts by the second.
                None => since(app, agent),
            };
            let next = app.next_of(agent).filter(|_| status == Status::Result);
            if let Some(next) = next {
                format!("{} {} · {next}", glyph(app, status), status.said())
            } else if status == Status::AsksAbove && !app.to_close(agent) {
                let words = app.words(agent, status);
                format!("{} {words} · {age}", glyph(app, status))
            } else if age.is_empty() || app.to_close(agent) {
                format!("{} {}", glyph(app, status), app.words(agent, status))
            } else {
                format!("{} {} · {age}", glyph(app, status), status.said())
            }
        }
    };
    line(&mut own, &state, fg(color(status)));
    if let Some(card) = app.opinion_of(agent) {
        let about = card.about.as_deref().unwrap_or("your opinion");
        line(&mut own, &format!("◐ {about}"), fg(theme::YELLOW));
    }
    let context = format!(
        "ctx {} {}",
        gauge(agent.context_percent, if big { 12 } else { 8 }),
        percent(agent)
    );
    let card = app.mission_shown(agent);
    let counts = app.counts_of(agent, usize::from(text));
    let goal = card.and_then(|card| card.objective.as_deref()?.lines().next());
    if node_above {
        line(&mut own, goal.unwrap_or_default(), fg(theme::TEXT));
        line(&mut own, &counts, fg(theme::DIM));
    } else if big {
        let what = if agent.place == Place::Lead {
            leads_what(app, agent)
        } else {
            let under = app.under(&agent.session_id);
            let mut repos: Vec<&str> = under.iter().filter_map(|a| a.repo.as_deref()).collect();
            repos.sort_unstable();
            repos.dedup();
            if repos.is_empty() {
                place_of(agent)
            } else {
                repos.join(", ")
            }
        };
        line(&mut own, &what, fg(theme::TEXT));
        line(&mut own, &context, fg(theme::DIM));
        if agent.place == Place::Lead {
            line(&mut own, &place_of(agent), fg(theme::DIM));
        }
    } else {
        if card.is_some() {
            line(&mut own, goal.unwrap_or_default(), fg(theme::TEXT));
            if !counts.is_empty() {
                line(&mut own, &counts, fg(theme::DIM));
            }
        }
        let place = app
            .branch_of(agent)
            .map_or_else(|| place_of(agent), str::to_owned);
        line(&mut own, &place, fg(theme::TEXT));
        // No model is known before the agent starts: what it waits for is.
        let step = agent.preparation.as_ref().map(crate::prepare::step);
        let model = step.as_deref().or(agent.model.as_deref());
        line(&mut own, model.unwrap_or("model ?"), fg(theme::DIM));
        if app.animates() {
            // Live while the agent works, faded as soon as it stops.
            let curve = if status == Status::Working {
                theme::BLUE
            } else {
                theme::FAINT
            };
            line(&mut own, &app.activity(&agent.session_id), fg(curve));
        }
        line(&mut own, &context, fg(theme::DIM));
        line(&mut own, &app.changes_of(agent, text), fg(theme::TEXT));
        let doing = app
            .decision(&agent.session_id)
            .map(|d| d.summary.clone())
            .or_else(|| agent.waits_for_person.as_ref().map(|w| w.why.clone()))
            .or_else(|| agent.asks_above.as_ref().map(|a| a.why.clone()))
            .or_else(|| agent.doing.clone())
            .or_else(|| agent.waiting_for.clone())
            // Nothing in progress: what the agent is for.
            .or_else(|| agent.description.as_ref().map(|d| d.text.clone()))
            .unwrap_or_default();
        line(&mut own, &doing, fg(theme::DIM));
    }
    if selected {
        // The title of the selection in the selection's color.
        put(
            &mut own,
            2,
            0,
            text,
            &format!(" {title} "),
            bold(theme::LAVENDER),
        );
        offer(app, &mut own);
    }
    window.blit(buffer, &own, node.x, node.y);
    if let Some(outer) = window.on_screen(node.x, node.y, node.width, node.height) {
        let inner = window.on_screen(node.x + 1, node.y + 1, node.width - 2, node.height - 2);
        crate::select::map::framed(outer, inner.unwrap_or_default());
    }
    subagents_below(app, window, buffer, node);
}

/// Repaints the border of a card drawn aside, its title left as it is.
pub(super) fn border(own: &mut Buffer, color: ratatui::style::Color) {
    let area = own.area;
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            let edge =
                y == area.y || y == area.bottom() - 1 || x == area.x || x == area.right() - 1;
            let cell = &mut own[(x, y)];
            if edge && "╭╮╰╯─│┏┓┗┛━┃".contains(cell.symbol()) {
                cell.set_fg(color);
            }
        }
    }
}

fn subagents_below(app: &App, window: &Window, buffer: &mut Buffer, node: &Node) {
    let listed = tree::drones(app, node.agent);
    let folded = tree::folded(app, node.agent);
    let width = u16::try_from(node.width).unwrap_or(0);
    // The fold is a line of its own after the last drone listed.
    let lines = listed.len() + usize::from(folded > 0);
    for line in 0..lines.min(SUBAGENTS + 1) {
        let mut own = Buffer::empty(Rect::new(0, 0, width, 1));
        let index = listed.get(line).unwrap_or(&0);
        if line == listed.len() {
            let text = format!("╰─ {folded} finished");
            put(
                &mut own,
                2,
                0,
                width.saturating_sub(2),
                &text,
                fg(theme::DIM),
            );
        } else if line == SUBAGENTS && listed.len() > SUBAGENTS + 1 {
            let more = format!("╰─ +{} more", listed.len() - SUBAGENTS);
            put(
                &mut own,
                2,
                0,
                width.saturating_sub(2),
                &more,
                fg(theme::DIM),
            );
        } else if let Some(subagent) = node.agent.drones.get(*index) {
            let (_, state, state_color) = subagent_line(app, subagent);
            // A card is narrow: the task says more than the kind.
            let what = subagent.task.as_deref().unwrap_or(&subagent.kind);
            put(&mut own, 2, 0, 3, "╰─", fg(theme::FAINT));
            let mark = subagent_mark(app, subagent, line);
            put(&mut own, 4, 0, 1, mark, fg(state_color));
            let room = width.saturating_sub(6 + 9);
            put(&mut own, 6, 0, room, what, fg(theme::DIM));
            put(
                &mut own,
                width.saturating_sub(8),
                0,
                8,
                &state,
                fg(state_color),
            );
        }
        let y = node.y + node.height + i32::try_from(line).unwrap_or(0);
        window.blit(buffer, &own, node.x, y);
    }
}
