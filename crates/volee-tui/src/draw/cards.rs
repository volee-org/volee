//! The Tree view: cards joined by dotted links when there is room, the same
//! tree as an indented outline otherwise.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use volee_proto::ui::{Place, Subagent, UiAgent};

use super::{CARDS, Frame, age, boxed, changes, color, percent, place_of, put, role, since};
use crate::app::{App, Status, Zone};
use crate::theme::{self, bold, fg};
use crate::tree::{self, Row};

pub(super) fn tree(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let frame = if app.zone == Zone::View {
        Frame::Focused
    } else {
        Frame::Plain
    };
    let roots = tree::roots(app);
    let title = match roots.as_slice() {
        [root] => format!("TREE · {}", App::name(root)),
        [] => "TREE".to_owned(),
        _ => "TREE · on their own".to_owned(),
    };
    app.outline = area.width < CARDS;
    let inside = boxed(buffer, area, &title, frame);
    if inside.width < 10 || inside.height < 2 {
        return;
    }
    if app.outline {
        outline(app, buffer, inside);
    } else {
        cards(app, buffer, inside);
    }
    let hidden = app.hidden();
    if hidden > 0 {
        let text = format!(" {hidden} hidden · . show ");
        let width = u16::try_from(text.len()).unwrap_or(0);
        if area.width > width + 4 {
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

fn subagent_line(app: &App, subagent: &Subagent) -> (String, String, ratatui::style::Color) {
    let what = subagent.task.clone().map_or_else(
        || subagent.kind.clone(),
        |task| format!("{}: {task}", subagent.kind),
    );
    match subagent.ended_at {
        None => (
            what,
            format!("● {}", age(app.now - subagent.started_at)),
            theme::BLUE,
        ),
        Some(end) => (what, format!("✓ {}", age(app.now - end)), theme::GREEN),
    }
}

fn outline(app: &mut App, buffer: &mut Buffer, inside: Rect) {
    let rows = tree::rows(app);
    let visible = usize::from(inside.height.saturating_sub(1));
    let at = rows.iter().position(|r| r.id == app.selected).unwrap_or(0);
    let skip = (at + 1).saturating_sub(visible);
    // The fixed columns on the right, narrower ones dropped on a small view.
    let roomy = inside.width >= 66;
    let right = if roomy { 33 } else { 21 };
    let name_width = inside.width.saturating_sub(right + 3);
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
            let lead = matches!(agent.place, Place::Lead | Place::Mission);
            put(
                buffer,
                x,
                y,
                1,
                if lead { "◆" } else { "●" },
                fg(if lead { theme::MAUVE } else { color(status) }),
            );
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
                &App::name(agent),
                style,
            );
            let mut at = column;
            if roomy {
                put(buffer, at, y, 11, role(agent), fg(theme::DIM));
                at += 12;
            }
            let text = format!("{} {}", status.glyph(), status.words());
            put(buffer, at, y, 16, &text, fg(color(status)));
            put(
                buffer,
                inside.right().saturating_sub(5),
                y,
                4,
                &percent(agent),
                fg(theme::DIM),
            );
            hits.push((
                Rect::new(inside.x, y, inside.width, 1),
                agent.session_id.clone(),
            ));
        } else if let Some(subagent) = subagent_of(app, row) {
            let (what, state, state_color) = subagent_line(app, subagent);
            put(buffer, x, y, 1, "◇", fg(state_color));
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
}

fn subagent_of<'a>(app: &'a App, row: &Row) -> Option<&'a Subagent> {
    let (id, index) = row.subagent.as_ref()?;
    app.agent(id)?.subagents.get(*index)
}

// ---- cards -----------------------------------------------------------------

const GAP: i32 = 2;
/// Rows between a card and its children: the links.
const LINK: i32 = 3;
/// Subagents listed under a card before "+N more".
const SUBAGENTS: usize = 5;

struct Node<'a> {
    agent: &'a UiAgent,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    /// Lines of subagents under the card.
    below: i32,
    children: Vec<Node<'a>>,
}

fn card_size(agent: &UiAgent) -> (i32, i32) {
    match agent.place {
        Place::Lead => (44, 6),
        Place::Mission => (32, 5),
        Place::Worker | Place::Own => (25, 9),
    }
}

fn below(app: &App, agent: &UiAgent) -> i32 {
    let n = tree::subagents(app, agent).len();
    i32::try_from(n.min(SUBAGENTS + 1)).unwrap_or(0)
}

/// The width of the subtree under `agent`.
fn span(app: &App, agent: &UiAgent, depth: usize) -> i32 {
    let own = card_size(agent).0;
    if depth > 6 {
        return own;
    }
    let children = tree::children(app, agent);
    let wide: i32 = children
        .iter()
        .map(|c| span(app, c, depth + 1) + GAP)
        .sum::<i32>()
        - GAP;
    own.max(wide)
}

fn place<'a>(app: &'a App, agent: &'a UiAgent, left: i32, y: i32, depth: usize) -> Node<'a> {
    let (width, height) = card_size(agent);
    let total = span(app, agent, depth);
    let below = below(app, agent);
    let mut node = Node {
        agent,
        x: left + (total - width) / 2,
        y,
        width,
        height,
        below,
        children: Vec::new(),
    };
    if depth > 6 {
        return node;
    }
    let children = tree::children(app, agent);
    let wide: i32 = children
        .iter()
        .map(|c| span(app, c, depth + 1) + GAP)
        .sum::<i32>()
        - GAP;
    let mut x = left + (total - wide) / 2;
    let child_y = y + height + below + LINK;
    for child in children {
        node.children.push(place(app, child, x, child_y, depth + 1));
        x += span(app, child, depth + 1) + GAP;
    }
    node
}

/// Sessions on their own, side by side in as many rows as needed.
fn rows_of<'a>(app: &'a App, agents: &[&'a UiAgent], width: i32) -> Vec<Node<'a>> {
    let mut nodes = Vec::new();
    let (mut x, mut y, mut tallest) = (0, 0, 0);
    for &agent in agents {
        let (w, h) = card_size(agent);
        if x > 0 && x + w > width {
            x = 0;
            y += tallest + 1;
            tallest = 0;
        }
        let below = below(app, agent);
        nodes.push(Node {
            agent,
            x,
            y,
            width: w,
            height: h,
            below,
            children: Vec::new(),
        });
        x += w + GAP;
        tallest = tallest.max(h + below);
    }
    nodes
}

fn flatten<'n, 'a>(node: &'n Node<'a>, into: &mut Vec<&'n Node<'a>>) {
    into.push(node);
    for child in &node.children {
        flatten(child, into);
    }
}

/// The part of the virtual canvas on screen.
struct Window {
    area: Rect,
    left: i32,
    top: i32,
}

impl Window {
    fn put(&self, buffer: &mut Buffer, x: i32, y: i32, symbol: &str, style: ratatui::style::Style) {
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
    fn blit(&self, buffer: &mut Buffer, from: &Buffer, x: i32, y: i32) {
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

    fn on_screen(&self, x: i32, y: i32, width: i32, height: i32) -> Option<Rect> {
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

fn links(window: &Window, buffer: &mut Buffer, node: &Node) {
    if node.children.is_empty() {
        return;
    }
    let style = fg(theme::FAINT);
    let centre = |n: &Node| n.x + n.width / 2;
    let from = centre(node);
    let bar = node.children[0].y - 2;
    for y in node.y + node.height + node.below..bar {
        window.put(buffer, from, y, "┊", style);
    }
    let first = node
        .children
        .iter()
        .map(centre)
        .min()
        .unwrap_or(from)
        .min(from);
    let last = node
        .children
        .iter()
        .map(centre)
        .max()
        .unwrap_or(from)
        .max(from);
    for x in first..=last {
        window.put(buffer, x, bar, "┈", style);
    }
    window.put(buffer, from, bar, "•", style);
    for child in &node.children {
        window.put(buffer, centre(child), bar, "•", style);
        window.put(buffer, centre(child), bar + 1, "┊", style);
        links(window, buffer, child);
    }
}

fn cards(app: &mut App, buffer: &mut Buffer, inside: Rect) {
    let view_width = i32::from(inside.width) - 2;
    let roots = tree::roots(app);
    let (nodes, canvas) = match roots.as_slice() {
        [root] => (vec![place(app, root, 0, 0, 0)], span(app, root, 0)),
        many => (rows_of(app, many, view_width), view_width),
    };
    let mut all = Vec::new();
    for node in &nodes {
        flatten(node, &mut all);
    }
    // Centred when it fits; else scrolled so the selection is in view.
    let selected = all
        .iter()
        .find(|n| Some(&n.agent.session_id) == app.selected.as_ref());
    let left = if canvas <= view_width {
        -(view_width - canvas) / 2
    } else {
        selected.map_or(0, |n| {
            (n.x + n.width / 2 - view_width / 2).clamp(0, canvas - view_width)
        })
    };
    let height = i32::from(inside.height);
    let top = selected.map_or(0, |n| (n.y + n.height + n.below - height).max(0).min(n.y));
    let window = Window {
        area: Rect::new(inside.x + 1, inside.y, inside.width - 2, inside.height),
        left,
        top,
    };
    if roots.len() == 1 {
        for node in &nodes {
            links(&window, buffer, node);
        }
    }
    let mut hits = Vec::new();
    for node in &all {
        card(app, &window, buffer, node);
        if let Some(rect) = window.on_screen(node.x, node.y, node.width, node.height) {
            hits.push((rect, node.agent.session_id.clone()));
        }
    }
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
}

fn gauge(percent: Option<u8>, cells: usize) -> String {
    let filled = percent.map_or(0, |p| (usize::from(p) * cells + 50) / 100);
    format!("{}{}", "▰".repeat(filled), "▱".repeat(cells - filled))
}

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
        (Some(model), true) => format!("{} · {model}", App::name(agent)),
        _ => App::name(agent),
    };
    let whole = own.area;
    let inside = boxed(&mut own, whole, &title, frame);
    let text = width.saturating_sub(4);
    let mut y = inside.y;
    let mut line = |own: &mut Buffer, content: &str, style| {
        if y < inside.bottom() {
            put(own, 2, y, text, content, style);
            y += 1;
        }
    };
    let state = match status {
        Status::Waits(1) => "◉ 1 worker waits".to_owned(),
        Status::Waits(n) => format!("◉ {n} workers wait"),
        _ => {
            let age = since(app, agent);
            if age.is_empty() {
                format!("{} {}", status.glyph(), status.words())
            } else {
                format!("{} {} · {age}", status.glyph(), status.words())
            }
        }
    };
    line(&mut own, &state, fg(color(status)));
    let context = format!(
        "ctx {} {}",
        gauge(agent.context_percent, if big { 12 } else { 8 }),
        percent(agent)
    );
    if big {
        let under = app.under(&agent.session_id);
        let what = if agent.place == Place::Lead {
            let missions = under.iter().filter(|a| a.place == Place::Mission).count();
            let workers = under.iter().filter(|a| a.place == Place::Worker).count();
            format!("missions {missions}  workers {workers}")
        } else {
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
        line(
            &mut own,
            &agent.branch.clone().unwrap_or_else(|| place_of(agent)),
            fg(theme::TEXT),
        );
        line(
            &mut own,
            agent.model.as_deref().unwrap_or("model ?"),
            fg(theme::DIM),
        );
        line(&mut own, &context, fg(theme::DIM));
        line(&mut own, &changes(agent), fg(theme::TEXT));
        let doing = app
            .decision(&agent.session_id)
            .map(|d| d.summary.clone())
            .or_else(|| agent.doing.clone())
            .or_else(|| agent.waiting_for.clone())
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
    }
    window.blit(buffer, &own, node.x, node.y);
    subagents_below(app, window, buffer, node);
}

fn subagents_below(app: &App, window: &Window, buffer: &mut Buffer, node: &Node) {
    let listed = tree::subagents(app, node.agent);
    let width = u16::try_from(node.width).unwrap_or(0);
    for (line, index) in listed.iter().take(SUBAGENTS + 1).enumerate() {
        let mut own = Buffer::empty(Rect::new(0, 0, width, 1));
        if line == SUBAGENTS && listed.len() > SUBAGENTS + 1 {
            let more = format!("╰─ +{} more", listed.len() - SUBAGENTS);
            put(
                &mut own,
                2,
                0,
                width.saturating_sub(2),
                &more,
                fg(theme::DIM),
            );
        } else if let Some(subagent) = node.agent.subagents.get(*index) {
            let (_, state, state_color) = subagent_line(app, subagent);
            // A card is narrow: the task says more than the kind.
            let what = subagent.task.as_deref().unwrap_or(&subagent.kind);
            put(&mut own, 2, 0, 3, "╰─", fg(theme::FAINT));
            put(&mut own, 4, 0, 1, "◇", fg(state_color));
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
