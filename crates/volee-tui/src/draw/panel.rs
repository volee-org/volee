//! The action panel under the view, and the side panel under the rail: what
//! the selection does or waits for.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde_json::Value;
use volee_proto::ui::{DecisionKind, Place, UiAgent};

use super::{Frame, boxed, changes, color, percent, place_of, put, role, since};
use crate::app::{App, Status};
use crate::theme::{self, fg};

/// What the selection waits for or does, one entry per line, and how each
/// line is painted.
pub(crate) fn about(app: &App, agent: &UiAgent) -> Vec<(String, ratatui::style::Color)> {
    let status = app.status(agent);
    let mut lines = Vec::new();
    if let Some(held) = app.decision(&agent.session_id) {
        match held.kind {
            DecisionKind::Permission => {
                let asked = held
                    .tool_input
                    .get("command")
                    .or_else(|| held.tool_input.get("file_path"))
                    .and_then(Value::as_str)
                    .map_or_else(|| held.summary.clone(), str::to_owned);
                for (index, line) in asked.lines().enumerate() {
                    let head = if index == 0 {
                        held.tool_name.as_str()
                    } else {
                        ""
                    };
                    lines.push((format!("{head:<5} {line}"), theme::TEXT));
                }
                if let Some(why) = held.tool_input.get("description").and_then(Value::as_str) {
                    lines.push((format!("      {why}"), theme::DIM));
                }
            }
            DecisionKind::Question => {
                let questions = held.questions.as_array().map_or(&[][..], Vec::as_slice);
                for question in questions {
                    let text = question.get("question").and_then(Value::as_str);
                    lines.push((text.unwrap_or(&held.summary).to_owned(), theme::TEXT));
                    let options: Vec<&str> = question
                        .get("options")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|o| o.get("label").and_then(Value::as_str))
                        .collect();
                    if !options.is_empty() {
                        lines.push((format!("  {}", options.join("  ·  ")), theme::DIM));
                    }
                }
            }
        }
        lines.push((
            "Answer in its terminal (↵ see) or on the web page.".to_owned(),
            theme::DIM,
        ));
        return lines;
    }
    match status {
        Status::Permission | Status::Question | Status::Waiting => {
            let what = agent.waiting_for.clone().unwrap_or_else(|| status.words());
            lines.push((format!("Waits for {what}, in its terminal."), theme::RED));
            if let Some(doing) = &agent.doing {
                lines.push((doing.clone(), theme::TEXT));
            }
        }
        Status::Working => {
            let doing = agent.doing.clone().unwrap_or_else(|| "working".to_owned());
            lines.push((doing, theme::TEXT));
        }
        Status::Waits(_) => {
            let waiting: Vec<String> = app
                .under(&agent.session_id)
                .into_iter()
                .filter(|a| app.status(a).waits_for_you())
                .map(App::name)
                .collect();
            lines.push((
                format!("Under it, waiting for you: {}", waiting.join(", ")),
                theme::RED,
            ));
        }
        Status::Finished => {
            if let Some(found) = agent.changes {
                let pr = found
                    .pull_request
                    .map_or_else(String::new, |n| format!(" · PR #{n}"));
                lines.push((
                    format!(
                        "{} in {} files · {} commits{pr}",
                        changes(agent),
                        found.files,
                        found.ahead
                    ),
                    theme::GREEN,
                ));
            }
        }
        Status::Idle => lines.push(("Waits for its next instruction.".to_owned(), theme::DIM)),
        Status::Failed => lines.push(("Ended with an error.".to_owned(), theme::RED)),
        Status::Gone => lines.push(("Its process ended.".to_owned(), theme::DIM)),
    }
    if let Some(objective) = &agent.objective {
        let first = objective.lines().next().unwrap_or_default();
        lines.push((format!("Mission: {first}"), theme::DIM));
    }
    lines
}

/// `shop-api · feat/orders · worker of checkout-v2`.
fn whose(agent: &UiAgent) -> String {
    let mut parts = vec![place_of(agent)];
    parts.extend(agent.branch.clone());
    parts.push(match (&agent.mission, agent.place) {
        (Some(mission), Place::Worker) => format!("worker of {mission}"),
        _ => role(agent).to_owned(),
    });
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

pub(super) fn action(app: &App, buffer: &mut Buffer, area: Rect) {
    let Some(agent) = app.selected_agent() else {
        boxed(buffer, area, "", Frame::Plain);
        return;
    };
    let status = app.status(agent);
    let title = format!(
        "▸ {} · {} · {}",
        role(agent),
        App::name(agent),
        status.words()
    );
    let frame = if status.waits_for_you() {
        Frame::Waiting
    } else {
        Frame::Plain
    };
    let inside = boxed(buffer, area, &title, frame);
    if inside.height < 2 {
        return;
    }
    let age = since(app, agent);
    if !age.is_empty() && area.width > 50 {
        let text = format!(" {age} ");
        let width = u16::try_from(text.len()).unwrap_or(0);
        put(
            buffer,
            area.right() - width - 2,
            area.y,
            width,
            &text,
            fg(color(status)),
        );
    }
    let width = inside.width.saturating_sub(2);
    let mut lines = about(app, agent);
    // The last two lines say whose it is and what to press.
    let room = usize::from(inside.height.saturating_sub(2));
    if lines.len() > room {
        lines.truncate(room.saturating_sub(1));
        lines.push(("… (o opens the whole of it)".to_owned(), theme::DIM));
    }
    for (index, (line, line_color)) in lines.iter().enumerate() {
        let y = inside.y + u16::try_from(index).unwrap_or(0);
        put(buffer, inside.x + 1, y, width, line, fg(*line_color));
    }
    put(
        buffer,
        inside.x + 1,
        inside.bottom() - 2,
        width,
        &whose(agent),
        fg(theme::DIM),
    );
    put(
        buffer,
        inside.x + 1,
        inside.bottom() - 1,
        width,
        "↵ See its terminal    o Open its card    / Filter",
        fg(theme::LAVENDER),
    );
}

pub(super) fn side(app: &App, buffer: &mut Buffer, area: Rect) {
    let Some(agent) = app.selected_agent() else {
        boxed(buffer, area, "", Frame::Plain);
        return;
    };
    let title = format!("{} · {}", role(agent), App::name(agent));
    let inside = boxed(buffer, area, &title, Frame::Plain);
    let status = app.status(agent);
    let age = since(app, agent);
    let mut lines: Vec<(&str, String, ratatui::style::Color)> = vec![
        ("repo", place_of(agent), theme::TEXT),
        (
            "branch",
            agent.branch.clone().unwrap_or_default(),
            theme::TEXT,
        ),
        (
            "model",
            agent.model.clone().unwrap_or_else(|| "?".to_owned()),
            theme::TEXT,
        ),
        ("ctx", percent(agent), theme::TEXT),
        (
            "state",
            format!("{} {} {age}", status.glyph(), status.words()),
            color(status),
        ),
        (
            "mission",
            agent.mission.clone().unwrap_or_default(),
            theme::TEXT,
        ),
        ("changes", changes(agent), theme::TEXT),
        (
            "where",
            if agent.background {
                "background".to_owned()
            } else {
                "a terminal".to_owned()
            },
            theme::TEXT,
        ),
    ];
    lines.retain(|(_, value, _)| !value.is_empty());
    for (index, (key, value, value_color)) in lines.iter().enumerate() {
        let y = inside.y + u16::try_from(index).unwrap_or(0);
        if y >= inside.bottom() {
            return;
        }
        put(buffer, inside.x + 1, y, 8, key, fg(theme::DIM));
        put(
            buffer,
            inside.x + 10,
            y,
            inside.width.saturating_sub(10),
            value,
            fg(*value_color),
        );
    }
    let mut y = inside.y + u16::try_from(lines.len()).unwrap_or(0) + 1;
    for subagent in &agent.subagents {
        if y >= inside.bottom() || subagent.ended_at.is_some() {
            continue;
        }
        let what = subagent
            .task
            .clone()
            .unwrap_or_else(|| subagent.kind.clone());
        put(buffer, inside.x + 1, y, 1, "◇", fg(theme::BLUE));
        put(
            buffer,
            inside.x + 3,
            y,
            inside.width.saturating_sub(4),
            &what,
            fg(theme::TEXT),
        );
        y += 1;
    }
}
