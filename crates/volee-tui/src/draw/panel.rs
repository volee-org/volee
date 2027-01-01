//! What is said of the selected agent under the rail, in a place that is always
//! there: its request, or what it left to read, then what is known of it. Nothing
//! is answered there: `M` opens it in Messages (ADR 0071).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use serde_json::Value;
use unicode_width::UnicodeWidthStr;
use volee_proto::letters::Letter;
use volee_proto::notice::{NoticeState, NoticeView};
use volee_proto::report::ReportView;
use volee_proto::ui::{DecisionKind, Place, UiAgent};

use super::windows::wrap;
use super::{Frame, boxed, color, context_line, place_of, put, role_in, since, size, weight_facts};
use crate::act;
use crate::app::{App, Status, TO_CLOSE};
use crate::can::Do;
use crate::drawer::Press;
use crate::theme::{self, fg};

/// An agent whose turn was cut, and that did not go on.
pub(crate) const INTERRUPTED: &str = "Interrupted: it did not go on after what you told it.";
/// What is said of an agent that was stopped for a change of its settings, and not
/// seen since (ADR 0067).
pub(crate) const OUT_OF_SIGHT: &str = "Stopped for a change of its settings, and not seen since.";
/// Where the person says what became of it.
pub(crate) const OUT_OF_SIGHT_DOES: &str =
    "Its settings (, then tab) say where to look, and x there lets it go.";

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

/// What the selection waits for or does, one entry per line, and how each
/// line is painted.
#[allow(clippy::too_many_lines)] // One arm per state.
pub(crate) fn about(app: &App, agent: &UiAgent) -> Vec<(String, Color)> {
    if let Some(lines) = crate::prepare::panel(agent) {
        return lines;
    }
    let status = app.status(agent);
    let mut lines = Vec::new();
    // A heavy lead, or one in its fresh conversation: one quiet line (ADR 0080).
    lines.extend(crate::fresh::line(app, agent).map(|line| (line, theme::DIM.into())));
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
        return lines;
    }
    let lost = agent.change.as_ref().filter(|change| change.is_lost());
    if let Some(said) = app.held_says(agent) {
        lines.extend(said.map(|line| (line, theme::YELLOW.into())));
    }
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
            // A question nobody above answered is no guess.
            let asked = agent.unanswered_above;
            let head = if declared { "Waits" } else { "Seems to wait" };
            lines.push((
                format!("{head} for you: {}", why.unwrap_or_default()),
                theme::RED.into(),
            ));
            if let Some(asked) = asked {
                let said = crate::messages::unanswered_above(&app.above_it(agent), asked.long);
                lines.push((said, theme::RED.into()));
            }
        }
        Status::Interrupted => lines.push((INTERRUPTED.to_owned(), theme::RED.into())),
        Status::AsksAbove => {
            let why = agent.asks_above.as_ref().map(|w| w.why.as_str());
            let who = app.above_it(agent);
            lines.push((
                format!("Asked {who}: {}", why.unwrap_or_default()),
                theme::YELLOW.into(),
            ));
        }
        Status::Working => {
            let doing = crate::launched::now(agent).unwrap_or_else(|| "working".to_owned());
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
                // The size of the change is one of the facts under it.
                let of = |n: u32, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
                lines.push((
                    format!(
                        "{} · {}{pr}",
                        of(found.files, "file"),
                        of(found.ahead, "commit")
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
                    lines.push((CUT.to_owned(), theme::DIM.into()));
                }
            }
        }
        Status::Idle | Status::Merged if crate::missions::facts::is_node(agent) => {
            lines.push((app.summary(agent), theme::DIM.into()));
        }
        Status::Idle | Status::Merged => {
            if agent.changes.is_some_and(|c| c.merged) && agent.merged_commit.is_some() {
                lines.push((app.work_of(agent, u16::MAX).text, theme::GREEN.into()));
            }
            let rests = match app.at_work(agent) {
                Some(_) => "Its coordinator waits for its next instruction.",
                None => "Waits for its next instruction.",
            };
            lines.push((rests.to_owned(), theme::DIM.into()));
        }
        Status::Stuck => {
            if let Some(action) = app.stuck_on(agent) {
                lines.push((format!("! {}", action.goal), theme::YELLOW.into()));
                let said = "Stuck, not done: it stopped after two tries, and said:";
                lines.push((said.to_owned(), theme::DIM.into()));
                let said = action.result.as_deref().unwrap_or_default().lines();
                let said = said.filter(|line| !line.trim().is_empty()).take(3);
                lines.extend(said.map(|line| (line.to_owned(), theme::TEXT.into())));
            }
        }
        Status::Failed => lines.push(("Ended with an error.".to_owned(), theme::RED.into())),
        Status::Quota => {
            let why = agent.quota.map_or("the quota", |quota| quota.words());
            lines.push((format!("Waits for {why}."), theme::YELLOW.into()));
            let said = "It did not fail: nothing is asked of you.";
            lines.push((said.to_owned(), theme::DIM.into()));
        }
        Status::Gone => {
            lines.push(("Its process ended.".to_owned(), theme::DIM.into()));
            lines.extend(whereabouts(agent).map(|said| (said, theme::DIM.into())));
        }
    }
    lines.extend(mission_lines(app, agent));
    lines
}

/// The mission it works for, or is: its goal, and how far it is.
fn mission_lines(app: &App, agent: &UiAgent) -> Vec<(String, Color)> {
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

/// Where the role comes from, said under the selection: `worker of checkout ·
/// linked by you`, or why a session has none.
pub(super) fn role_line(app: &App, agent: &UiAgent) -> String {
    if agent.outside_missions() {
        return format!(
            "{} · no mission: launched before 0.25.0",
            role_in(app, agent)
        );
    }
    if let Some(launch) = &agent.may_be {
        let mut launch = launch.clone();
        launch.mission = launch.mission.map(|m| app.mission_called(&m).to_owned());
        return format!("may be {}, not proven: L says what it is", launch.what());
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

/// For a mission nobody leads and a session on its own, who started it and how it
/// gets a lead: nothing links its card in the tree, and this says that it is so on
/// purpose. Nothing for a lead, nor under one.
pub(super) fn without_a_lead(app: &App, agent: &UiAgent) -> Option<(String, String)> {
    let apart = agent.place != Place::Lead
        && app.left_by(agent).is_none()
        && crate::tree::parent_of(app, agent).is_none();
    if !apart {
        return None;
    }
    let first = app
        .mission_shown(agent)
        .and_then(|card| card.actions.first());
    let by = match first.map(|action| &action.by) {
        Some(asker) => match &asker.name {
            Some(name) if asker.session.is_some() => format!("by {name}"),
            _ => "by you".to_owned(),
        },
        None if agent.launch.is_some() => "from volee".to_owned(),
        None => "outside volee".to_owned(),
    };
    Some((by, "none · L gives it one".to_owned()))
}

/// How a line of it is written.
type Said = (String, Color);

/// What is known of `agent`, a fact per line.
fn facts(app: &App, agent: &UiAgent, width: usize) -> Vec<Said> {
    let text = Color::from(theme::TEXT);
    let dim = Color::from(theme::DIM);
    let place = if !agent.alive {
        String::new()
    } else if agent.background {
        "background".to_owned()
    } else {
        let pane = app.panes.get(&agent.session_id);
        pane.map_or("a terminal", |multiplexer| multiplexer)
            .to_owned()
    };
    let told = agent.role_notice.as_ref();
    let told_color = if told.is_some_and(|n| n.state == NoticeState::Waiting) {
        theme::YELLOW.into()
    } else {
        dim
    };
    let report = agent.report.as_ref();
    let report_color = match report.map(|r| r.state) {
        Some(NoticeState::Waiting) => theme::YELLOW.into(),
        Some(NoticeState::NotDelivered) => theme::RED.into(),
        _ => dim,
    };
    let letter = agent.letter.as_ref();
    let left = left_by(app, agent).unwrap_or_default();
    let changes = u16::try_from(width.saturating_sub(FACT)).unwrap_or(u16::MAX);
    let weight = weight_facts(app, agent);
    let started = without_a_lead(app, agent).unwrap_or_default();
    let facts = [
        ("repo", place_of(agent), text),
        (
            "branch",
            app.branch_of(agent).unwrap_or_default().to_owned(),
            text,
        ),
        ("changes", app.changes_of(agent, changes).text, text),
        // Whether its finished work is what its check passed on (ADR 0079).
        (
            "proof",
            (agent.proof.as_ref()).map_or_else(String::new, |proof| proof.short().to_owned()),
            match agent.proof.as_ref().map(|proof| proof.key.as_str()) {
                Some("tested") => theme::GREEN.into(),
                Some("failed") => theme::RED.into(),
                _ => theme::PEACH.into(),
            },
        ),
        ("mission", app.mission_named(agent).to_owned(), text),
        (
            "left by",
            left.strip_prefix("left by ").unwrap_or_default().to_owned(),
            text,
        ),
        ("role", role_line(app, agent), text),
        ("started", started.0, text),
        ("lead", started.1, text),
        ("model", agent.model.clone().unwrap_or_default(), text),
        ("ctx", context_line(agent), text),
        (weight[0].0, weight[0].1.clone(), text),
        (weight[1].0, weight[1].1.clone(), text),
        (weight[2].0, weight[2].1.clone(), text),
        (weight[3].0, weight[3].1.clone(), text),
        ("where", place, text),
        (
            "told",
            told.map(NoticeView::words).unwrap_or_default(),
            told_color,
        ),
        (
            "report",
            report.map(ReportView::words).unwrap_or_default(),
            report_color,
        ),
        (
            "message",
            letter.map(Letter::words).unwrap_or_default(),
            letter.map_or(dim, crate::write::color),
        ),
    ];
    let mut lines: Vec<Said> = facts
        .into_iter()
        .filter(|(_, value, _)| !value.is_empty())
        .map(|(key, value, color)| (format!("{key:<FACT$}{value}"), color))
        .collect();
    let running = agent.drones.iter().filter(|drone| drone.ended_at.is_none());
    lines.extend(running.map(|drone| {
        let what = crate::launched::name(drone);
        let line = format!("{} {what}", super::windows::mark(drone));
        (line, Color::from(theme::BLUE))
    }));
    lines
}

/// What is written where the rest does not fit.
const CUT: &str = "… M shows the whole of it";

/// The columns of the name of a fact.
const FACT: usize = 9;

/// What the selected agent asks of the person, whole: nothing when it asks
/// nothing and left nothing to read.
fn asks(app: &App, agent: &UiAgent, status: Status) -> Vec<Said> {
    let mut lines = Vec::new();
    if status.waits_for_you()
        || status.is_to_read()
        || status == Status::Stuck
        || status == Status::AsksAbove
        || app.decision(&agent.session_id).is_some()
        || app.may_set_aside(agent).is_some()
    {
        lines = about(app, agent);
    } else if let Some(line) = crate::fresh::line(app, agent) {
        // At rest too: it is where a heavy lead stands (ADR 0080).
        lines.push((line, theme::DIM.into()));
    }
    if let Some(card) = app.opinion_of(agent) {
        let about = card.about.as_deref().unwrap_or("your opinion");
        lines.push((format!("◐ {about}"), theme::YELLOW.into()));
        lines.push((card.text.clone(), theme::TEXT.into()));
    }
    lines
}

/// The box under the rail.
pub(super) fn under(app: &mut App, buffer: &mut Buffer, area: Rect) {
    if app.selected.as_deref() == Some(crate::app::CLOSED) {
        closed(app, buffer, area);
        return;
    }
    let Some(agent) = app.selected_agent() else {
        boxed(buffer, area, "", Frame::Plain);
        return;
    };
    let status = app.status(agent);
    let frame = if status.waits_for_you() {
        Frame::Waiting
    } else {
        Frame::Plain
    };
    let session = agent.session_id.clone();
    let inside = boxed(buffer, area, &app.title(agent), frame);
    let width = usize::from(inside.width.saturating_sub(2));
    let age = if app.demo.is_some() {
        String::new()
    } else {
        since(app, agent)
    };
    let said = if app.to_close(agent) {
        TO_CLOSE.to_owned()
    } else {
        app.preparing(agent).unwrap_or_else(|| status.said())
    };
    let head = if let Some(words) = app.at_work(agent) {
        let sign = super::glyph(app, Status::Working);
        (format!("{sign} {words}"), color(Status::Working))
    } else if age.is_empty() {
        (
            format!("{} {said}", super::glyph(app, status)),
            color(status),
        )
    } else {
        let sign = super::glyph(app, status);
        (format!("{sign} {said} · {age}"), color(status))
    };
    let mut lines: Vec<Said> = vec![head];
    if let Some(letter) = crate::write::news(agent, app.now) {
        let words = format!("✉ {}", letter.words());
        lines.push((words, crate::write::color(letter)));
    }
    let asked = asks(app, agent, status);
    let waits = !asked.is_empty();
    for (line, color) in asked {
        let line = act::draw::honest(&line);
        lines.extend(wrap(&line, width).into_iter().map(|part| (part, color)));
    }
    let room = usize::from(inside.height);
    if lines.len() > room {
        lines.truncate(room.saturating_sub(1));
        lines.push((CUT.to_owned(), theme::DIM.into()));
    } else {
        // What is known of it, with the room its request leaves.
        lines.extend(facts(app, agent, width));
        lines.truncate(room);
    }
    let verb = if status.waits_for_you() {
        "M answer"
    } else if waits && app.window_of(&agent.session_id) == crate::drawer::Drawer::ToReview {
        // Finished work holds nobody up: it has a window of its own.
        "R review"
    } else if waits {
        "M read"
    } else {
        ""
    };
    let mut keys = vec![("x not waiting", Do::NotWaiting), ("↵ open", Do::View)];
    // The settings before the diff, which the bottom line of its work says too;
    // after everything when it asks: what it asks comes first.
    let settings = (super::cards::SETTINGS, Do::Tune);
    keys.extend((!waits).then_some(settings));
    keys.push(("d diff", Do::Diff));
    keys.extend(super::cards::opens(app, agent));
    keys.extend(waits.then_some(settings));
    let keys = app.key_line(
        &keys,
        "  ",
        area.width.saturating_sub(6 + size(verb.width())),
    );
    let keys = format!("{verb}  {keys}");
    for ((line, color), y) in lines.iter().zip(inside.y..) {
        put(buffer, inside.x + 1, y, size(width), line, fg(*color));
    }
    // What its work added and removed, in their colors.
    let known = app.changes_of(agent, u16::MAX);
    super::counts::mark(buffer, inside, known.known());
    let keys = keys.trim();
    if !keys.is_empty() {
        let words = format!(" {keys} ");
        let (x, y) = (area.x + 1, area.bottom() - 1);
        super::windows::keys(buffer, x, y, area.width.saturating_sub(2), &words);
    }
    if waits {
        app.presses.push((area, Press::Request(session)));
    }
}

/// The closed missions, the newest first, when their line is selected.
fn closed(app: &App, buffer: &mut Buffer, area: Rect) {
    let title = app.closed_words(usize::from(area.width.saturating_sub(6)));
    let inside = boxed(buffer, area, &title, Frame::Plain);
    let width = inside.width.saturating_sub(2);
    let mut lines: Vec<Said> = Vec::new();
    for mission in app.closed_missions() {
        let day = mission.card.and_then(|m| m.closed_on.as_deref());
        let head = format!("{} {}", day.unwrap_or("-"), mission.title());
        lines.push((head, theme::TEXT.into()));
        let left = match mission.agents.len() {
            0 => mission.card.and_then(|m| m.summary.clone()),
            1 => Some("1 agent has work to look at".to_owned()),
            n => Some(format!("{n} agents have work to look at")),
        };
        lines.extend(left.map(|left| (format!("  {left}"), theme::DIM.into())));
    }
    let room = usize::from(inside.height);
    if lines.len() > room {
        lines.truncate(room.saturating_sub(1));
        lines.push(("…".to_owned(), theme::DIM.into()));
    }
    for ((line, color), y) in lines.iter().zip(inside.y..) {
        put(buffer, inside.x + 1, y, width, line, fg(*color));
    }
    let keys = if app.closed_unfolded() {
        " ↵ fold them "
    } else {
        " ↵ unfold them "
    };
    let (x, y) = (area.x + 1, area.bottom() - 1);
    super::windows::keys(buffer, x, y, area.width.saturating_sub(2), keys);
}
