//! An agent of the Tree on one line, for the overview, and as a larger card,
//! for the zoom: what it is for, and what runs.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{Drone, DroneEnd, Place, UiAgent};

use super::cards::{Window, border, leads_what, offer, subagent_line, subagent_mark};
use super::{Frame, aside, color, glyph, place_of, put, since};
use crate::app::App;
use crate::layout::{Look, Node};
use crate::theme::{self, bold, fg};
use crate::tree;

/// How many things it launched still run.
pub(crate) fn running(agent: &UiAgent) -> usize {
    agent.drones.iter().filter(|d| d.ended_at.is_none()).count()
}

/// `◆ mission  ●` or `● worker ▷2`: a mark, a name, and what
/// runs. The name of one that waits for the person is in red too.
pub(super) fn line(app: &App, window: &Window, buffer: &mut Buffer, node: &Node) {
    let agent = node.agent;
    let status = app.status(agent);
    let state = app.call_of(agent, status).unwrap_or_else(|| color(status));
    let state = (glyph(app, status), fg(state));
    let selected = Some(&agent.session_id) == app.selected.as_ref();
    let mut after = Vec::new();
    let mark = if app.leads(agent) {
        after.push((format!("  {}", state.0), state.1));
        ("◆", fg(theme::MAUVE))
    } else {
        state
    };
    let runs = running(agent);
    if runs > 0 {
        after.push((format!(" ▷{runs}"), fg(theme::BLUE)));
    }
    if let Some(next) = app.next_of(agent) {
        after.push((format!(" {next}"), fg(theme::DIM)));
    }
    let width = u16::try_from(node.width).unwrap_or(0);
    let kept: usize = after.iter().map(|(text, _)| text.width()).sum();
    let kept = u16::try_from(kept).unwrap_or(0);
    // The mark of the selection is before it.
    let mut own = Buffer::empty(Rect::new(0, 0, width + 1, 1));
    let name = if selected {
        put(&mut own, 0, 0, 1, "▸", bold(theme::LAVENDER));
        bold(theme::LAVENDER)
    } else if status.waits_for_you() {
        bold(color(status))
    } else {
        fg(theme::TEXT)
    };
    put(&mut own, 1, 0, 1, mark.0, mark.1);
    let room = width.saturating_sub(2 + kept);
    let mut x = put(&mut own, 3, 0, room, &app.title(agent), name);
    for (text, style) in after {
        x = put(&mut own, x, 0, (width + 1).saturating_sub(x), &text, style);
    }
    window.blit(buffer, &own, node.x - 1, node.y);
}

/// One line of a larger card: what is at the left, and at the right edge.
struct Said {
    left: (String, Style),
    /// The mark before it.
    mark: Option<(&'static str, Style)>,
    right: Option<(String, Style)>,
}

impl Said {
    fn of(text: impl Into<String>, style: Style) -> Self {
        Self {
            left: (text.into(), style),
            mark: None,
            right: None,
        }
    }
}

/// The workers a mission names on its card in the zoom on its lead.
const CREW: usize = 6;

/// In the zoom on a lead, what the card of a mission says of it: what it is
/// for, where it is, and who works there, who has no card of their own.
fn of_a_lead(app: &App, agent: &UiAgent) -> Vec<Said> {
    let on = app.zoom.on.last().and_then(|id| app.agent(id));
    let under = on.is_some_and(|on| on.place == Place::Lead && on.session_id != agent.session_id);
    if !under {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let goal = app.mission_shown(agent);
    let goal = goal.and_then(|card| card.objective.as_deref()?.lines().next());
    lines.extend(goal.map(|goal| Said::of(goal, fg(theme::TEXT))));
    let counts = app.counts_of(agent, 26);
    if !counts.is_empty() {
        lines.push(Said::of(counts, fg(theme::DIM)));
    }
    let crew = tree::subtree(app, agent).split_off(1);
    // One more is named rather than counted.
    let named = if crew.len() == CREW + 1 {
        CREW + 1
    } else {
        CREW
    };
    for worker in crew.iter().take(named) {
        let status = app.status(worker);
        let style = fg(color(status));
        lines.push(Said {
            left: (app.title(worker), fg(theme::TEXT)),
            mark: Some((glyph(app, status), style)),
            right: Some((app.words(worker, status), style)),
        });
    }
    if crew.len() > named {
        let more = format!("+{} more", crew.len() - named);
        lines.push(Said::of(more, fg(theme::DIM)));
    }
    lines
}

/// What a larger card says. All that runs is listed; what ended is counted.
fn said(app: &App, agent: &UiAgent, look: Look) -> Vec<Said> {
    let status = app.status(agent);
    let mut state = format!("{} {}", glyph(app, status), app.words(agent, status));
    let age = since(app, agent);
    if agent.preparation.is_none() && !age.is_empty() {
        state = format!("{state} · {age}");
    }
    let mut lines = vec![Said::of(state, fg(color(status)))];
    // One line: the rest is in the card that `o` opens.
    let task = agent
        .description
        .as_ref()
        .map(|d| d.text.clone())
        .or_else(|| agent.doing.clone())
        .unwrap_or_else(|| place_of(agent));
    lines.push(Said::of(task, fg(theme::TEXT)));
    if agent.place == Place::Lead {
        lines.push(Said::of(leads_what(app, agent), fg(theme::DIM)));
    }
    lines.extend(of_a_lead(app, agent));
    let changes = app.changes_of(agent, 26);
    if !changes.is_empty() {
        lines.push(Said::of(changes, fg(theme::TEXT)));
    }
    let mut runs: Vec<&Drone> = agent
        .drones
        .iter()
        .filter(|d| d.ended_at.is_none())
        .collect();
    runs.sort_by_key(|d| -d.started_at);
    for (at, drone) in runs.iter().enumerate() {
        let (what, state, style) = subagent_line(app, drone);
        // A card is narrow: the task says more than the kind.
        let what = match (&drone.task, look) {
            (Some(task), Look::Large) => task.clone(),
            _ => what,
        };
        // The mark says that it runs.
        let age = state.split_once(' ').map_or("", |(_, age)| age);
        lines.push(Said {
            left: (what, fg(theme::DIM)),
            mark: Some((subagent_mark(app, drone, at), fg(style))),
            right: Some((age.to_owned(), fg(style))),
        });
        if let Some(last) = drone.last.as_ref().filter(|_| look == Look::Whole) {
            lines.push(Said::of(format!("  {last}"), fg(theme::DIM)));
        }
    }
    let ended = agent.drones.len() - runs.len();
    let failed = agent
        .drones
        .iter()
        .filter(|d| d.ended_at.is_some() && d.end == DroneEnd::Failed)
        .count();
    if ended > failed {
        lines.push(Said::of(
            format!("✓ {} done", ended - failed),
            fg(theme::GREEN),
        ));
    }
    if failed > 0 {
        lines.push(Said::of(format!("✗ {failed} failed"), fg(theme::RED)));
    }
    lines
}

/// The lines a larger card takes, its frame included.
pub(crate) fn height(app: &App, agent: &UiAgent, look: Look) -> i32 {
    2 + i32::try_from(said(app, agent, look).len()).unwrap_or(0)
}

pub(super) fn card(app: &App, window: &Window, buffer: &mut Buffer, node: &Node) {
    let agent = node.agent;
    let status = app.status(agent);
    let selected = Some(&agent.session_id) == app.selected.as_ref();
    let size = |of: i32| u16::try_from(of).unwrap_or(0);
    let (width, height) = (size(node.width), size(node.height));
    let mut own = Buffer::empty(Rect::new(0, 0, width, height));
    let whole = own.area;
    let frame = if selected {
        Frame::Focused
    } else if status.waits_for_you() {
        Frame::Waiting
    } else {
        Frame::Plain
    };
    let name = app.title(agent);
    aside(&mut own, whole, &name, frame);
    if let Some(call) = app.call_of(agent, status) {
        border(&mut own, call);
    }
    let room = width.saturating_sub(4);
    if selected {
        let title = format!(" {name} ");
        put(&mut own, 2, 0, room, &title, bold(theme::LAVENDER));
        offer(app, &mut own);
    }
    for (y, line) in (1..height).zip(said(app, agent, node.look)) {
        let right = line.right.map_or(0, |(text, style)| {
            let long = size(i32::try_from(text.width()).unwrap_or(0)).min(room);
            put(&mut own, width - 2 - long, y, long, &text, style);
            long + 2
        });
        let mut x = 2;
        if let Some((mark, style)) = line.mark {
            put(&mut own, x, y, 1, mark, style);
            x += 2;
        }
        let end = (width - 2).saturating_sub(right);
        let (text, style) = line.left;
        put(&mut own, x, y, end.saturating_sub(x), &text, style);
    }
    window.blit(buffer, &own, node.x, node.y);
    if let Some(outer) = window.on_screen(node.x, node.y, node.width, node.height) {
        let inner = window.on_screen(node.x + 1, node.y + 1, node.width - 2, node.height - 2);
        crate::select::map::framed(outer, inner.unwrap_or_default());
    }
}
