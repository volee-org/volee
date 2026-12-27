//! The action panel under the view, there only while the selection waits for
//! the person or left something to read, and the side panel under the rail:
//! what is known of the selection.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde_json::Value;
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{DecisionKind, Place, UiAgent};

use super::{Frame, boxed, color, percent, place_named, place_of, put, role_in, since};
use crate::act;
use crate::app::{App, Status, TO_CLOSE};
use crate::can::Do;
use crate::theme::{self, fg};

/// What is said of an agent that was stopped for a change of its settings, and not
/// seen since (ADR 0067).
pub(crate) const OUT_OF_SIGHT: &str = "Stopped for a change of its settings, and not seen since.";
/// Where the person says what became of it.
pub(crate) const OUT_OF_SIGHT_DOES: &str =
    "Its settings (, then tab) say where to look, and x there lets it go.";

/// The keys that answer a held request from the panel.
fn held_keys(app: &App, kind: DecisionKind) -> String {
    match kind {
        // The lists keep their own keys: nothing is decided from them.
        _ if app.on_a_list() => "1 Tree, or 3 Messages, to decide".to_owned(),
        DecisionKind::Permission => app
            .offered(&[
                ("y allow once", Do::Allow),
                ("a always", Do::AllowAlways),
                ("n deny", Do::Deny),
                ("r reason", Do::Deny),
                ("t terminal", Do::Terminal),
                ("o whole", Do::Open),
            ])
            .join("  "),
        DecisionKind::Question => app
            .offered(&[
                ("o answer here", Do::Open),
                ("↵ answer in its view", Do::View),
                ("x it does not wait for me", Do::NotWaiting),
            ])
            .join("  "),
    }
}

/// What `↵` does for an agent blocked on a question volee no longer holds
/// (the hold ended, or the hook never reached volee): the answer is given in
/// its own terminal, and `↵` opens it there.
pub(crate) fn expired_question(app: &App, agent: &UiAgent) -> Option<String> {
    (app.status(agent) == Status::Question && app.decision(&agent.session_id).is_none()).then(
        || {
            if agent.background {
                "volee no longer holds this question: answer it in the agent's terminal. \
             ↵ opens the agent here (claude attach)."
            } else {
                "volee no longer holds this question: answer it in the agent's terminal. \
             ↵ opens the agent here."
            }
            .to_owned()
        },
    )
}

/// Whether the selection has something for the person: a request, a word it
/// waits for, an error, work or a result to read, or the closed missions. The
/// panel opens for that, by itself, and tells: the keys do the same with and
/// without it, and none answers a request before the person could see it
/// ([`App::armed`]).
pub(crate) fn serves(app: &App) -> bool {
    if app.selected.as_deref() == Some(crate::app::CLOSED) {
        return true;
    }
    app.selected_agent().is_some_and(|agent| {
        let status = app.status(agent);
        app.decision(&agent.session_id).is_some() || status.waits_for_you() || status.is_to_read()
    })
}

/// The frame, whose it is, and the keys.
const AROUND: usize = 4;

/// The lines the panel takes across `width` columns to say all it has.
pub(super) fn lines(app: &App, width: u16) -> u16 {
    let long = |count: usize| u16::try_from(count).unwrap_or(u16::MAX);
    if app.selected.as_deref() == Some(crate::app::CLOSED) {
        // A frame and the key.
        return long(app.closed_missions().len() + 3);
    }
    app.selected_agent().map_or(0, |agent| {
        let said = told(app, agent, width.saturating_sub(4), usize::MAX);
        long(said.len().max(1) + AROUND)
    })
}

/// What the panel says of `agent` in lines of `width`, before it is cut to its
/// `room`.
fn told(
    app: &App,
    agent: &UiAgent,
    width: u16,
    room: usize,
) -> Vec<(String, ratatui::style::Color)> {
    let mut lines = about(app, agent);
    for (line, _) in &mut lines {
        *line = act::draw::honest(line);
    }
    if app.status(agent) == Status::Result {
        lines = result_in(app, agent, lines, usize::from(width), room);
    }
    wrap_advice(lines, width)
}

/// What the selection waits for or does, one entry per line, and how each
/// line is painted.
#[allow(clippy::too_many_lines)] // One arm per state.
pub(crate) fn about(app: &App, agent: &UiAgent) -> Vec<(String, ratatui::style::Color)> {
    if let Some(lines) = crate::prepare::panel(agent) {
        return lines;
    }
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
                    lines.push((format!("{head:<5} {line}"), theme::TEXT.into()));
                }
                if let Some(why) = held.tool_input.get("description").and_then(Value::as_str) {
                    lines.push((format!("      {why}"), theme::DIM.into()));
                }
            }
            DecisionKind::Question => {
                let questions = held.questions.as_array().map_or(&[][..], Vec::as_slice);
                for question in questions {
                    let text = question.get("question").and_then(Value::as_str);
                    lines.push((text.unwrap_or(&held.summary).to_owned(), theme::TEXT.into()));
                    let options: Vec<&str> = question
                        .get("options")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|o| o.get("label").and_then(Value::as_str))
                        .collect();
                    if !options.is_empty() {
                        lines.push((format!("  {}", options.join("  ·  ")), theme::DIM.into()));
                    }
                }
            }
        }
        let keys = held_keys(app, held.kind);
        lines.push((keys, theme::LAVENDER.into()));
        return lines;
    }
    let lost = agent.change.as_ref().filter(|change| change.is_lost());
    match status {
        Status::Waiting if lost.is_some() => {
            lines.push((OUT_OF_SIGHT.to_owned(), theme::RED.into()));
            lines.push((OUT_OF_SIGHT_DOES.to_owned(), theme::TEXT.into()));
        }
        Status::Permission | Status::Question | Status::Waiting => {
            let what = agent.waiting_for.clone().unwrap_or_else(|| status.words());
            lines.push((
                format!("Waits for {what}, in its terminal."),
                theme::RED.into(),
            ));
            if let Some(doing) = &agent.doing {
                lines.push((doing.clone(), theme::TEXT.into()));
            }
            if let Some(line) = expired_question(app, agent) {
                lines.push((line, theme::YELLOW.into()));
            }
            // Why volee cannot hold this one, when it knows.
            if let Some(lead) = &agent.hooks_lead {
                for sentence in lead.split_inclusive(". ") {
                    lines.push((sentence.trim_end().to_owned(), theme::YELLOW.into()));
                }
            }
        }
        Status::InWords { declared } => {
            let why = agent.waits_for_person.as_ref().map(|w| w.why.as_str());
            let head = if declared { "Waits" } else { "Seems to wait" };
            lines.push((
                format!("{head} for you: {}", why.unwrap_or_default()),
                theme::RED.into(),
            ));
        }
        Status::Working => {
            let doing = agent.doing.clone().unwrap_or_else(|| "working".to_owned());
            lines.push((doing, theme::TEXT.into()));
        }
        Status::Waits(_) => {
            let waiting: Vec<String> = app
                .under(&agent.session_id)
                .into_iter()
                .filter(|a| app.status(a).waits_for_you())
                .map(|a| app.title(a))
                .collect();
            lines.push((
                format!("Under it, waiting for you: {}", waiting.join(", ")),
                theme::RED.into(),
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
                        app.work_of(agent, u16::MAX),
                        found.files,
                        found.ahead
                    ),
                    theme::GREEN.into(),
                ));
            }
            if !agent.alive {
                lines.push((
                    "Its process ended; what it left stays to read until merged.".to_owned(),
                    theme::DIM.into(),
                ));
                lines.extend(whereabouts(agent).map(|said| (said, theme::DIM.into())));
            }
        }
        Status::Result => {
            let action = app.mission_of(agent).and_then(|c| app.result_to_read(c));
            if let Some(action) = action {
                lines.push((format!("✓ {}", action.goal), theme::GREEN.into()));
                let said = action.result.as_deref().unwrap_or_default().lines();
                let mut said = said.filter(|line| !line.trim().is_empty());
                let first = said.by_ref().take(3);
                lines.extend(first.map(|line| (line.to_owned(), theme::TEXT.into())));
                if said.next().is_some() {
                    lines.push((MORE.to_owned(), theme::DIM.into()));
                }
            }
        }
        Status::Idle | Status::Merged if crate::missions::facts::is_node(agent) => {
            lines.push((app.summary(agent), theme::DIM.into()));
        }
        Status::Idle | Status::Merged => {
            if agent.changes.is_some_and(|c| c.merged) && agent.merged_commit.is_some() {
                lines.push((app.work_of(agent, u16::MAX), theme::GREEN.into()));
            }
            lines.push((
                "Waits for its next instruction.".to_owned(),
                theme::DIM.into(),
            ));
        }
        Status::Failed => lines.push(("Ended with an error.".to_owned(), theme::RED.into())),
        Status::Gone => {
            lines.push(("Its process ended.".to_owned(), theme::DIM.into()));
            lines.extend(whereabouts(agent).map(|said| (said, theme::DIM.into())));
        }
    }
    lines.extend(mission_lines(app, agent));
    lines
}

/// The mission it works for, or is: its goal, and how far it is.
fn mission_lines(app: &App, agent: &UiAgent) -> Vec<(String, ratatui::style::Color)> {
    let mut lines = Vec::new();
    let card = app.mission_shown(agent);
    let objective = card.and_then(|card| card.objective.as_ref());
    if let Some(objective) = objective.or(agent.objective.as_ref()) {
        let first = objective.lines().next().unwrap_or_default();
        lines.push((format!("Mission: {first}"), theme::DIM.into()));
        let counts = app.counts_of(agent, 60);
        lines.extend((!counts.is_empty()).then(|| (counts, theme::DIM.into())));
    }
    lines
}

/// Said under what is cut.
const MORE: &str = "… (o opens the whole of it)";

/// Where the role comes from, said under the selection: `worker of checkout ·
/// linked by you`, or why a session has none.
pub(super) fn role_line(app: &App, agent: &UiAgent) -> String {
    if agent.outside_missions() {
        return format!(
            "{} · no mission: launched before 0.25.0",
            role_in(app, agent)
        );
    }
    match (agent.role_source, agent.place) {
        (Some(source), _) => format!("{} · {}", role_in(app, agent), source.words()),
        (None, Place::Own) if app.left_by(agent).is_none() => {
            "on its own · no lead or mission is tied to it".to_owned()
        }
        (None, _) => role_in(app, agent).to_owned(),
    }
}

/// What is known of a work nothing proves: who went on with it, else how much
/// of it the default branch has.
fn whereabouts(agent: &UiAgent) -> Option<String> {
    if let Some(taken) = &agent.taken_over {
        return Some(format!("Its work is {}.", taken.words()));
    }
    let percent = agent.lines_landed.filter(|percent| *percent > 0)?;
    Some(format!(
        "{percent}% of its lines are in the default branch: a hint, not a proof."
    ))
}

/// What closed or went away above it, when it was left there.
pub(super) fn left_by(app: &App, agent: &UiAgent) -> Option<String> {
    let mission = app.left_by(agent);
    let mission = mission.map(|name| format!("left by the mission {}", app.mission_called(name)));
    mission.or_else(|| {
        let lead = agent.former_lead.as_ref()?;
        Some(format!("left by the former lead {lead}"))
    })
}

/// `repo shop-api · branch feat/orders · worker of checkout`.
fn whose(app: &App, agent: &UiAgent) -> String {
    let mut parts = vec![place_named(agent)];
    parts.extend(
        app.branch_of(agent)
            .map(|branch| format!("branch {branch}")),
    );
    parts.push(match (&agent.mission, agent.place) {
        (Some(_), _) if app.mission_shown(agent).is_some() => app.who_works(agent),
        (None, _) if agent.outside_missions() => format!("{} · no mission", role_in(app, agent)),
        (Some(mission), Place::Worker) => {
            format!("{} of {}", role_in(app, agent), app.mission_called(mission))
        }
        _ => match &agent.may_be {
            Some(launch) => {
                let mut launch = launch.clone();
                launch.mission = launch.mission.map(|m| app.mission_called(&m).to_owned());
                format!("may be {}, not proven: L says what it is", launch.what())
            }
            None => left_by(app, agent).unwrap_or_else(|| role_in(app, agent).to_owned()),
        },
    });
    parts.extend(agent.role_source.map(|source| source.words().to_owned()));
    parts.extend(
        agent
            .role_notice
            .as_ref()
            .map(volee_proto::notice::NoticeView::words),
    );
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

/// The closed missions, the newest first, when their line is selected.
fn closed(app: &App, buffer: &mut Buffer, area: Rect) {
    let missions = app.closed_missions();
    let title = app
        .closed_words(usize::MAX)
        .replacen("closed (", "closed missions (", 1);
    let inside = boxed(buffer, area, &title, Frame::Plain);
    let room = usize::from(inside.height.saturating_sub(1));
    for (index, mission) in missions.iter().take(room).enumerate() {
        let y = inside.y + u16::try_from(index).unwrap_or(0);
        let card = mission.card;
        let left = match mission.agents.len() {
            0 => String::new(),
            1 => "1 agent has work to look at · ".to_owned(),
            n => format!("{n} agents have work to look at · "),
        };
        let line = format!(
            "{:<10}  {:<20} {left}{}",
            card.and_then(|m| m.closed_on.as_deref()).unwrap_or("-"),
            mission.title(),
            card.and_then(|m| m.summary.as_deref()).unwrap_or_default()
        );
        let width = inside.width.saturating_sub(2);
        put(buffer, inside.x + 1, y, width, &line, fg(theme::TEXT));
    }
    if inside.height > 0 {
        let keys = if app.closed_unfolded() {
            "↵ fold them in the rail"
        } else {
            "↵ unfold them in the rail"
        };
        let width = inside.width.saturating_sub(2);
        put(
            buffer,
            inside.x + 1,
            inside.bottom() - 1,
            width,
            keys,
            fg(theme::LAVENDER),
        );
    }
}

/// A result in `room` lines of `width`: what is known of its mission goes
/// first, and what is cut of the result itself is said.
fn result_in(
    app: &App,
    agent: &UiAgent,
    mut lines: Vec<(String, ratatui::style::Color)>,
    width: usize,
    room: usize,
) -> Vec<(String, ratatui::style::Color)> {
    let mut below = mission_lines(app, agent).len();
    if lines.len() > room {
        lines.truncate(lines.len().saturating_sub(below));
        below = 0;
    }
    let cut = |(line, _): &(String, _)| line.width() > width;
    if lines.iter().any(cut) && !lines.iter().any(|(line, _)| line == MORE) {
        let mission = if lines.len() < room { below } else { 0 };
        lines.truncate((lines.len() - mission).min(room.saturating_sub(1)));
        lines.push((MORE.to_owned(), theme::DIM.into()));
    }
    lines
}

/// What to do about hooks that do not reach volee is advice: all of it is
/// read, so it wraps in `width` columns instead of being cut at the edge.
fn wrap_advice(
    lines: Vec<(String, ratatui::style::Color)>,
    width: u16,
) -> Vec<(String, ratatui::style::Color)> {
    let advice = ratatui::style::Color::from(theme::YELLOW);
    lines
        .into_iter()
        .flat_map(|(line, line_color)| {
            if line_color == advice {
                super::windows::wrap(&line, usize::from(width))
                    .into_iter()
                    .map(|part| (part, line_color))
                    .collect()
            } else {
                vec![(line, line_color)]
            }
        })
        .collect()
}

/// What the selection offers now, on one line.
fn keys(app: &App, status: Status, width: u16) -> String {
    // "view in Rex" only where it applies.
    let there = app.there().map(|there| format!("p view in {there}"));
    let there = (there.as_deref().unwrap_or_default(), Do::There);
    if status == Status::Finished {
        let keys = [
            ("d diff", Do::Diff),
            ("o read the work", Do::Open),
            ("space a z set aside", Do::SetAside),
            ("f ask for a fix", Do::Fix),
            ("w write", Do::Write),
            ("↵ view", Do::View),
            there,
        ];
        app.key_line(&keys, "   ", width)
    } else {
        // `o` opens what came of an action before the card.
        let result = app.selected_agent().is_some_and(|a| app.has_result(a))
            || app.can(Do::ReadResult).is_ok();
        let open = if result {
            "o Whole result"
        } else {
            "o Open its card"
        };
        let aside = if app.on_one_over() {
            "space a z Close what is over"
        } else {
            "space a z Set aside"
        };
        let keys = [
            ("↵ View", Do::View),
            there,
            ("w Write", Do::Write),
            ("x It does not wait for me", Do::NotWaiting),
            ("d Diff", Do::Diff),
            ("L Link", Do::Link),
            (open, Do::Open),
            (aside, Do::SetAside),
            ("space a c Close mission", Do::CloseMission),
            ("/ Filter", Do::Filter),
        ];
        app.key_line(&keys, "    ", width)
    }
}

/// Its state, whole.
fn said(app: &App, agent: &UiAgent, status: Status) -> String {
    if app.to_close(agent) {
        return TO_CLOSE.to_owned();
    }
    app.preparing(agent).unwrap_or_else(|| status.said())
}

/// The panel; returns the id of a permission whose whole text it shows.
pub(super) fn action(app: &App, buffer: &mut Buffer, area: Rect) -> Option<String> {
    if app.selected.as_deref() == Some(crate::app::CLOSED) {
        closed(app, buffer, area);
        return None;
    }
    let Some(agent) = app.selected_agent() else {
        boxed(buffer, area, "", Frame::Plain);
        return None;
    };
    let status = app.status(agent);
    let title = format!(
        "▸ {} · {} · {}",
        role_in(app, agent),
        app.title(agent),
        said(app, agent, status)
    );
    let frame = if status.waits_for_you() {
        Frame::Waiting
    } else {
        Frame::Plain
    };
    let inside = boxed(buffer, area, &title, frame);
    if inside.height < 2 {
        return None;
    }
    let age = if app.demo.is_some() {
        "DEMO only".to_owned()
    } else {
        since(app, agent)
    };
    if !age.is_empty() && area.width > 50 {
        let text = format!(" {age} ");
        let width = u16::try_from(text.width()).unwrap_or(0);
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
    // The last two lines say whose it is and what to press.
    let room = usize::from(inside.height.saturating_sub(2));
    let mut lines = told(app, agent, width, room);
    // Cut lines count as not read.
    let whole = lines.len() <= room
        && lines
            .iter()
            .all(|(line, _)| line.width() <= usize::from(width));
    let held = app
        .decision(&agent.session_id)
        .filter(|held| whole && held.kind == DecisionKind::Permission)
        // A tool with more than one field is read in its window.
        .filter(|held| held.tool_input.get("command").is_some())
        .map(|held| held.id.clone());
    if lines.len() > room {
        lines.truncate(room.saturating_sub(1));
        lines.push((MORE.to_owned(), theme::DIM.into()));
    }
    for (index, (line, line_color)) in lines.iter().enumerate() {
        let y = inside.y + u16::try_from(index).unwrap_or(0);
        put(buffer, inside.x + 1, y, width, line, fg(*line_color));
    }
    // Where the last message is, while that is news; in full, the column
    // beside the rail cuts it.
    let mut at = 0;
    if let Some(letter) = crate::write::news(agent, app.now) {
        let said = format!("✉ {}   ", letter.words());
        let color = fg(crate::write::color(letter));
        put(
            buffer,
            inside.x + 1,
            inside.bottom() - 2,
            width,
            &said,
            color,
        );
        at = u16::try_from(said.width()).unwrap_or(width).min(width);
    }
    put(
        buffer,
        inside.x + 1 + at,
        inside.bottom() - 2,
        width - at,
        &whose(app, agent),
        fg(theme::DIM),
    );
    let keys = keys(app, status, width);
    put(
        buffer,
        inside.x + 1,
        inside.bottom() - 1,
        width,
        &keys,
        fg(theme::LAVENDER),
    );
    held
}

#[allow(clippy::too_many_lines)] // One line per fact.
pub(super) fn side(app: &App, buffer: &mut Buffer, area: Rect) {
    let Some(agent) = app.selected_agent() else {
        boxed(buffer, area, "", Frame::Plain);
        return;
    };
    let title = format!("{} · {}", role_in(app, agent), app.title(agent));
    let inside = boxed(buffer, area, &title, Frame::Plain);
    let status = app.status(agent);
    let age = since(app, agent);
    let mut lines: Vec<(&str, String, ratatui::style::Color)> = vec![
        ("repo", place_of(agent), theme::TEXT.into()),
        (
            "branch",
            app.branch_of(agent).unwrap_or_default().to_owned(),
            theme::TEXT.into(),
        ),
        (
            "model",
            agent.model.clone().unwrap_or_else(|| "?".to_owned()),
            theme::TEXT.into(),
        ),
        ("ctx", percent(agent), theme::TEXT.into()),
        (
            "state",
            format!(
                "{} {} {age}",
                super::glyph(app, status),
                app.words(agent, status)
            ),
            color(status),
        ),
        (
            "mission",
            app.mission_named(agent).to_owned(),
            theme::TEXT.into(),
        ),
        ("role", role_line(app, agent), theme::TEXT.into()),
        (
            "told",
            agent
                .role_notice
                .as_ref()
                .map(volee_proto::notice::NoticeView::words)
                .unwrap_or_default(),
            if agent
                .role_notice
                .as_ref()
                .is_some_and(|n| n.state == volee_proto::notice::NoticeState::Waiting)
            {
                theme::YELLOW.into()
            } else {
                theme::DIM.into()
            },
        ),
        (
            "report",
            agent
                .report
                .as_ref()
                .map(volee_proto::report::ReportView::words)
                .unwrap_or_default(),
            match agent.report.as_ref().map(|r| r.state) {
                Some(volee_proto::notice::NoticeState::Waiting) => theme::YELLOW.into(),
                Some(volee_proto::notice::NoticeState::NotDelivered) => theme::RED.into(),
                _ => theme::DIM.into(),
            },
        ),
        (
            "message",
            agent
                .letter
                .as_ref()
                .map(volee_proto::letters::Letter::words)
                .unwrap_or_default(),
            agent
                .letter
                .as_ref()
                .map_or(theme::DIM.into(), crate::write::color),
        ),
        (
            "changes",
            app.changes_of(agent, inside.width.saturating_sub(10)),
            theme::TEXT.into(),
        ),
        (
            "where",
            if !agent.alive {
                String::new()
            } else if agent.background {
                "background".to_owned()
            } else {
                app.panes
                    .get(&agent.session_id)
                    .map_or("a terminal", |multiplexer| multiplexer)
                    .to_owned()
            },
            theme::TEXT.into(),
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
    for subagent in &agent.drones {
        if y >= inside.bottom() || subagent.ended_at.is_some() {
            continue;
        }
        let what = subagent
            .task
            .clone()
            .unwrap_or_else(|| subagent.kind.clone());
        put(
            buffer,
            inside.x + 1,
            y,
            1,
            super::windows::mark(subagent),
            fg(theme::BLUE),
        );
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
