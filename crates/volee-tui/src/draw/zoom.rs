//! The zoom of the Tree: one mission or one agent over the whole view, with
//! all it launched, one block of lines per agent.

use std::ops::Range;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{Drone, Place, UiAgent};

use super::cards::{gauge, subagent_line, subagent_mark};
use super::{changes, color, glyph, panel, percent, place_of, put, role, since, windows};
use crate::app::{App, Status};
use crate::theme::{self, bold, fg};
use crate::tree;

/// One line: what is at the left, and at the right edge.
#[derive(Default)]
struct Line {
    left: Vec<(String, Style)>,
    right: Option<(String, Style)>,
}

impl Line {
    fn of(text: impl Into<String>, style: Style) -> Self {
        Self {
            left: vec![(text.into(), style)],
            right: None,
        }
    }
}

/// One agent, from its name to the last thing it launched.
fn block(app: &App, agent: &UiAgent, width: u16) -> Vec<Line> {
    let dim = fg(theme::DIM);
    let selected = Some(&agent.session_id) == app.selected.as_ref();
    let status = app.status(agent);
    let lead = matches!(agent.place, Place::Lead | Place::Mission);
    let (mark, mark_color) = if lead {
        ("◆", theme::MAUVE.into())
    } else if status == Status::Working {
        (app.spinner("●"), color(status))
    } else {
        (glyph(app, status), color(status))
    };
    let name = if selected {
        bold(theme::LAVENDER)
    } else {
        bold(theme::TEXT)
    };
    let mut lines = vec![Line {
        left: vec![
            (format!("{mark} "), fg(mark_color)),
            (App::name(agent), name),
            (format!("  {}", role(agent)), dim),
        ],
        right: Some((
            format!("{} {}", app.words(agent, status), since(app, agent)),
            fg(color(status)),
        )),
    }];
    let inner = usize::from(width.saturating_sub(4));
    let mut said = |label: &str, text: &str, style: Style| {
        for (at, part) in windows::wrap(text, inner.saturating_sub(10))
            .into_iter()
            .enumerate()
        {
            let label = if at == 0 { label } else { "" };
            lines.push(Line {
                left: vec![(format!("  {label:<10}"), dim), (part, style)],
                right: None,
            });
        }
    };
    let text = fg(theme::TEXT);
    // What it is for, whole: the mission's goal, then its own.
    if agent.place == Place::Mission
        && let Some(goal) = &agent.objective
    {
        said("goal", goal, text);
    }
    if let Some(what) = &agent.description {
        said("task", &what.text, text);
    }
    let mut label = "now";
    for (line, line_color) in panel::about(app, agent) {
        // The goal is above already.
        if !line.starts_with("Mission: ") {
            said(label, &line, fg(line_color));
            label = "";
        }
    }
    let base = agent
        .base
        .as_ref()
        .filter(|base| agent.branch.as_ref().is_some_and(|on| on != *base));
    let mut branch = place_of(agent);
    if let Some(on) = &agent.branch {
        branch = format!("{branch} · {on}");
    }
    if let Some(base) = base {
        branch = format!("{branch} → {base}");
    }
    said("branch", &branch, text);
    // Finished work said them above.
    if status != Status::Finished {
        said("changes", &changes(agent), text);
    }
    said(
        "context",
        &format!(
            "{} {}  {}",
            gauge(agent.context_percent, 12),
            percent(agent),
            agent.model.as_deref().unwrap_or_default()
        ),
        dim,
    );
    launched(app, agent, &mut lines);
    lines
}

/// All it launched, running then ended, the newest first: nothing is folded.
fn launched(app: &App, agent: &UiAgent, lines: &mut Vec<Line>) {
    if agent.drones.is_empty() {
        return;
    }
    let mut drones: Vec<&Drone> = agent.drones.iter().collect();
    drones.sort_by_key(|d| (d.ended_at.is_some(), -d.ended_at.unwrap_or(d.started_at)));
    let running = drones.iter().filter(|d| d.ended_at.is_none()).count();
    lines.push(Line::of(
        format!(
            "  LAUNCHED · {running} running · {} ended",
            drones.len() - running
        ),
        bold(theme::MAUVE),
    ));
    for (at, drone) in drones.into_iter().enumerate() {
        let (what, state, state_color) = subagent_line(app, drone);
        lines.push(Line {
            left: vec![
                (
                    format!("  {} ", subagent_mark(app, drone, at)),
                    fg(state_color),
                ),
                (what, fg(theme::TEXT)),
            ],
            right: Some((state, fg(state_color))),
        });
        if let Some(last) = &drone.last {
            lines.push(Line::of(format!("      {last}"), fg(theme::DIM)));
        }
    }
}

fn blocks(app: &App, width: u16) -> Vec<(String, Vec<Line>)> {
    let Some(on) = app.zoom.on.last().and_then(|id| app.agent(id)) else {
        return Vec::new();
    };
    tree::subtree(app, on)
        .into_iter()
        .map(|agent| (agent.session_id.clone(), block(app, agent, width)))
        .collect()
}

/// The lines each agent takes, a blank one between two.
pub(crate) fn places(app: &App, width: u16) -> Vec<(String, Range<usize>)> {
    let mut from = 0;
    blocks(app, width)
        .into_iter()
        .map(|(id, lines)| {
            let place = from..from + lines.len();
            from = place.end + 1;
            (id, place)
        })
        .collect()
}

/// Draws the zoom in `inside`, where [`App::zoom_step`] left it.
pub(super) fn draw(app: &mut App, buffer: &mut Buffer, inside: Rect) {
    let width = inside.width.saturating_sub(2);
    let height = usize::from(inside.height);
    let places = places(app, width);
    let total = places.last().map_or(0, |(_, lines)| lines.end);
    let mut top = app.zoom.top.min(total.saturating_sub(height));
    // Agents above may have grown: the selected one stays on screen.
    if let Some((_, lines)) = places
        .iter()
        .find(|(id, _)| Some(id) == app.selected.as_ref())
        && (lines.end <= top || lines.start >= top + height)
    {
        top = lines.start.min(total.saturating_sub(height));
    }
    app.zoom.top = top;
    let mut hits = Vec::new();
    for ((id, lines), (_, place)) in blocks(app, width).into_iter().zip(&places) {
        for (line, at) in lines.into_iter().zip(place.clone()) {
            let Some(row) = at.checked_sub(top).filter(|row| *row < height) else {
                continue;
            };
            let y = inside.y + u16::try_from(row).unwrap_or(0);
            if Some(&id) == app.selected.as_ref() {
                put(buffer, inside.x, y, 1, "▎", fg(theme::LAVENDER));
            }
            let right = line.right.map_or(0, |(text, style)| {
                let long = u16::try_from(text.width()).unwrap_or(0).min(width);
                put(buffer, inside.right() - 1 - long, y, long, &text, style);
                long + 1
            });
            let mut x = inside.x + 2;
            let end = inside.right().saturating_sub(1 + right);
            for (text, style) in line.left {
                x = put(buffer, x, y, end.saturating_sub(x), &text, style);
            }
            hits.push((Rect::new(inside.x, y, inside.width, 1), id.clone()));
        }
    }
    app.hits.extend(hits);
    let edge = inside.right();
    if top > 0 {
        put(buffer, edge, inside.y, 1, "▴", bold(theme::LAVENDER));
    }
    if top + height < total {
        let last = inside.bottom() - 1;
        put(buffer, edge, last, 1, "▾", bold(theme::LAVENDER));
    }
}
