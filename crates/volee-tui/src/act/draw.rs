//! The screens of stage 3: the request window, the finished work, the small
//! windows that confirm, and the Messages, Journal and Worktrees views.

// Each screen is written from top to bottom, in one function.
#![allow(clippy::too_many_lines, clippy::single_match_else)]

use std::fmt::Write as _;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use serde_json::Value;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use volee_proto::between::Delivery;
use volee_proto::ui::{DecisionCard, DecisionKind, UiAgent};

use super::{Mode, asked};
use crate::app::{App, Status, View, Zone};
use crate::can::Do;
use crate::draw::windows::{self, Title, window, wrap};
use crate::draw::{Frame, age, boxed, fit, place_named, place_of, put, role};
use crate::end::Target;
use crate::theme::{self, bold, fg};

pub(crate) type Line = (String, Style);

/// Text that came from an agent, as it really is: a character that would
/// hide or reorder what is read is written out.
pub(crate) fn honest(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push('\n'),
            '\t' => out.push_str("    "),
            '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}' => {
                let _ = write!(out, "\\u{{{:04x}}}", u32::from(c));
            }
            c if c.is_control() => {
                let _ = write!(out, "\\x{:02x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn wrapped(lines: &mut Vec<Line>, text: &str, width: usize, style: Style) {
    for paragraph in honest(text).lines() {
        // Indentation says something in a command: it stays.
        let rest = paragraph.trim_start_matches(' ');
        let indent = " ".repeat((paragraph.len() - rest.len()).min(width / 2));
        let cut = wrap(rest, width.saturating_sub(indent.len()));
        if cut.is_empty() {
            lines.push((String::new(), style));
        }
        lines.extend(
            cut.into_iter()
                .map(|line| (format!("{indent}{line}"), style)),
        );
    }
}

pub(crate) fn blank(lines: &mut Vec<Line>) {
    lines.push((String::new(), fg(theme::TEXT)));
}

fn title_line(lines: &mut Vec<Line>, title: &str) {
    lines.push((title.to_owned(), bold(theme::MAUVE)));
}

/// Writes `lines` from the line `from`, two columns in.
fn write_from(buffer: &mut Buffer, inside: Rect, lines: &[Line], from: usize, rows: u16) {
    for (row, (line, style)) in lines.iter().skip(from).take(usize::from(rows)).enumerate() {
        let y = inside.y + u16::try_from(row).unwrap_or(0);
        put(
            buffer,
            inside.x + 2,
            y,
            inside.width.saturating_sub(4),
            line,
            *style,
        );
    }
}

/// `m:ss` left of a held question.
fn countdown(millis: i64) -> String {
    let seconds = millis.max(0) / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// What a request asks to do, every field of it.
fn request_text(card: &DecisionCard) -> String {
    if let Some(command) = card.tool_input.get("command").and_then(Value::as_str) {
        return command.to_owned();
    }
    match card.tool_input.as_object() {
        Some(fields) if !fields.is_empty() => fields
            .iter()
            .filter(|(key, _)| key.as_str() != "description")
            .map(|(key, value)| match value {
                Value::String(text) => format!("{key}: {text}"),
                other => format!("{key}: {other}"),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => card.summary.clone(),
    }
}

/// Whose the request is: its name, and the line under the title.
fn whose(app: &App, card: &DecisionCard) -> (String, String) {
    match app.agent(&card.session_id) {
        Some(agent) => {
            let mut parts = vec![place_named(agent)];
            parts.extend(
                app.branch_of(agent)
                    .map(|branch| format!("branch {branch}")),
            );
            parts.push(role(agent).to_owned());
            parts.extend(agent.mission.clone().map(|m| format!("of {m}")));
            (App::name(agent), parts.join(" · "))
        }
        None => (
            card.asked_by
                .clone()
                .unwrap_or_else(|| card.session_id.chars().take(8).collect()),
            String::new(),
        ),
    }
}

/// A window of `lines` with `footer` always in sight under them: its keys, and
/// before them what is said of them. Returns whether the last line is on
/// screen.
pub(crate) fn framed<'a>(
    buffer: &mut Buffer,
    area: Rect,
    title: impl Into<Title<'a>>,
    lines: &[Line],
    footer: &[&str],
    from: usize,
) -> (bool, usize) {
    let width = area.width.saturating_sub(6).min(96);
    let sentences = footer.iter().take_while(|words| words.ends_with('.'));
    let sentences = sentences.count();
    // An empty line under the sentences, the first to go.
    let least = lines.len() + footer.len() + 1;
    let gap = usize::from(sentences > 0 && least + 5 <= usize::from(area.height));
    let height = u16::try_from(least + gap).unwrap_or(u16::MAX);
    let inside = window(buffer, area, width, height, title);
    let footer_rows = u16::try_from(footer.len() + gap).unwrap_or(0);
    let rows = inside.height.saturating_sub(footer_rows + 1);
    let max = lines.len().saturating_sub(usize::from(rows));
    let from = from.min(max);
    write_from(buffer, inside, lines, from, rows);
    if from < max {
        let more = format!("↓ {} more lines (j)", max - from);
        put(
            buffer,
            inside.x + 2,
            inside.y + rows,
            inside.width.saturating_sub(4),
            &more,
            bold(theme::YELLOW),
        );
    }
    let under = inside.bottom().saturating_sub(footer_rows).max(inside.y);
    let wide = inside.width.saturating_sub(4);
    let (said, keys) = footer.split_at(sentences);
    let empty = std::iter::repeat_n(&"", gap);
    let shown = said.iter().chain(empty).chain(keys);
    for (index, (words, y)) in shown.zip(under..inside.bottom()).enumerate() {
        if index < sentences {
            put(buffer, inside.x + 2, y, wide, words, fg(theme::DIM));
        } else {
            windows::keys(buffer, inside.x + 2, y, wide, words);
        }
    }
    (from >= max && rows > 0, from)
}

pub(crate) fn text_width(area: Rect) -> usize {
    usize::from(area.width.saturating_sub(6).min(96).saturating_sub(6))
}

pub(crate) fn typed_box(lines: &mut Vec<Line>, text: &str, width: usize) {
    let shown = format!("{text}▏");
    for line in shown.split('\n') {
        // The end of a long line is what is being typed: it wraps.
        let chars: Vec<char> = honest(line).chars().collect();
        for piece in chars.chunks(width.max(3) - 2) {
            lines.push((
                format!("│ {}", piece.iter().collect::<String>()),
                fg(theme::TEXT),
            ));
        }
    }
}

fn permission(app: &mut App, buffer: &mut Buffer, area: Rect, card: &DecisionCard) {
    let width = text_width(area);
    let (name, under) = whose(app, card);
    let mut lines = Vec::new();
    wrapped(&mut lines, &under, width, fg(theme::DIM));
    blank(&mut lines);
    title_line(&mut lines, &card.tool_name.to_uppercase());
    wrapped(&mut lines, &request_text(card), width, fg(theme::TEXT));
    if let Some(why) = card.tool_input.get("description").and_then(Value::as_str) {
        wrapped(&mut lines, why, width, fg(theme::DIM));
    }
    if let Some(first) = card.suggestions.first() {
        blank(&mut lines);
        title_line(&mut lines, "IF YOU ALLOW ALWAYS");
        wrapped(&mut lines, &first.label, width, fg(theme::TEXT));
    }
    let answers = app.offered(&[
        ("y allow once", Do::Allow),
        ("a allow always", Do::AllowAlways),
        ("n deny", Do::Deny),
        ("r deny with a reason", Do::Deny),
    ]);
    let mut others = app.offered(&[
        ("t answer in its terminal", Do::Terminal),
        ("↵ view the agent", Do::View),
    ]);
    others.push("esc later");
    let footer = [
        "The terminal shows its own dialog too: the first answer wins.",
        &answers.join("   "),
        &others.join("   "),
    ];
    let what = if card.tool_name == "Bash" {
        "wants to run a command".to_owned()
    } else {
        format!("wants to use {}", card.tool_name)
    };
    let left = (card.expires_at - app.now).max(0);
    let title = format!("{name} {what} · terminal asks in {}", age(left));
    let from = usize::from(app.act.scroll);
    let (whole, from) = framed(buffer, area, &title, &lines, &footer, from);
    app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
    app.act.whole = whole.then(|| card.id.clone());
}

fn question(app: &App, buffer: &mut Buffer, area: Rect, card: &DecisionCard) {
    let width = text_width(area);
    let (name, under) = whose(app, card);
    let Some(form) = app.act.form.as_ref() else {
        return;
    };
    let questions = asked(card);
    let Some(current) = questions.get(form.step) else {
        return;
    };
    let mut lines = Vec::new();
    wrapped(&mut lines, &under, width, fg(theme::DIM));
    blank(&mut lines);
    if questions.len() > 1 {
        title_line(
            &mut lines,
            &format!(
                "QUESTION {} of {} {}",
                form.step + 1,
                questions.len(),
                current.header
            ),
        );
    }
    wrapped(&mut lines, &current.question, width, fg(theme::TEXT));
    blank(&mut lines);
    let mut cursor_line = 0;
    for (at, (label, description)) in current.options.iter().enumerate() {
        let here = form.cursor == at && form.typing.is_none();
        if here {
            cursor_line = lines.len();
        }
        let mark = if here { "▸" } else { " " };
        let tick = match (current.multi, form.ticked.contains(&at)) {
            (false, _) => "",
            (true, true) => "[x] ",
            (true, false) => "[ ] ",
        };
        let style = if here {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        wrapped(
            &mut lines,
            &format!("{mark} {} {tick}{label}", at + 1),
            width,
            style,
        );
        if !description.is_empty() {
            wrapped(
                &mut lines,
                &format!("    {description}"),
                width,
                fg(theme::DIM),
            );
        }
    }
    let other = current.options.len();
    match &form.typing {
        Some(text) => {
            title_line(&mut lines, "YOUR ANSWER");
            typed_box(&mut lines, text, width);
            cursor_line = lines.len().saturating_sub(1);
        }
        None => {
            let here = form.cursor == other;
            if here {
                cursor_line = lines.len();
            }
            let style = if here {
                bold(theme::LAVENDER)
            } else {
                fg(theme::TEXT)
            };
            let mark = if here { "▸" } else { " " };
            lines.push((format!("{mark} {} Other answer…", other + 1), style));
        }
    }
    let keys = match (&form.typing, current.multi, card.expires_at > 0) {
        (Some(_), _, _) => "↵ send   ^u clear   esc back to the choices",
        (None, true, true) => "space tick   ↵ send   t answer in its terminal   esc later",
        (None, true, false) => "space tick   ↵ send   esc later",
        (None, false, true) => "↵ send   1-9 go to a line   t answer in its terminal   esc later",
        (None, false, false) => "↵ send   1-9 go to a line   esc later",
    };
    let footer = [keys];
    let title = if card.expires_at > 0 {
        format!(
            "{name} asks · the terminal asks in {}",
            countdown(card.expires_at - app.now)
        )
    } else {
        format!("{name} asks · it waits for your answer")
    };
    // Keep what the cursor is on in sight.
    let height = usize::from(area.height.saturating_sub(2));
    let rows = height.saturating_sub(footer.len() + 3);
    let from = (cursor_line + 2).saturating_sub(rows);
    framed(buffer, area, &title, &lines, &footer, from);
}

/// What is put away, what stays, and how to take it up again.
fn aside_window(buffer: &mut Buffer, area: Rect, aside: &volee_proto::act::Aside) {
    let width = text_width(area);
    let mut lines = Vec::new();
    let path = aside.path.display().to_string();
    wrapped(&mut lines, &path, width, fg(theme::TEXT));
    let many = if aside.ahead == 1 { "" } else { "s" };
    let base = aside.base.as_deref().unwrap_or("its base");
    let work = match aside.ahead {
        0 => "Nothing proves that its work landed.".to_owned(),
        n => format!(
            "{n} commit{many} that {base} does not have. Nothing proves that this work landed."
        ),
    };
    wrapped(&mut lines, &work, width, fg(theme::YELLOW));
    if let Some(taken) = &aside.taken_over {
        let said = format!("It is {}.", taken.words());
        wrapped(&mut lines, &said, width, fg(theme::GREEN));
    }
    let tip: String = aside.tip.chars().take(8).collect();
    let said = format!(
        "The worktree goes, and its line with it. The branch {} stays at {tip}: no commit is \
         lost. The daemon checks again first.",
        aside.branch
    );
    wrapped(&mut lines, &said, width, fg(theme::TEXT));
    if let Some(mission) = &aside.closes {
        let said = format!("The mission {mission}, which was only that, is closed with it.");
        wrapped(&mut lines, &said, width, fg(theme::TEXT));
    }
    let back = format!("To take it up again (the Journal keeps it): {}", aside.back);
    wrapped(&mut lines, &back, width, fg(theme::DIM));
    let title = "set this work aside?";
    small(buffer, area, title, &lines, "y set aside   esc cancel");
}

pub(crate) fn small<'a>(
    buffer: &mut Buffer,
    area: Rect,
    title: impl Into<Title<'a>>,
    lines: &[Line],
    footer: &str,
) {
    let footer = [footer];
    // The end of a long text is what is being typed.
    let rows = usize::from(area.height.saturating_sub(2)).saturating_sub(footer.len() + 3);
    let from = lines.len().saturating_sub(rows);
    if from == 0 || rows < 2 {
        framed(buffer, area, title, lines, &footer, from);
        return;
    }
    // What does not fit above is counted.
    let mut shown = vec![(format!("↑ {} more lines", from + 1), bold(theme::YELLOW))];
    shown.extend_from_slice(&lines[from + 1..]);
    framed(buffer, area, title, &shown, &footer, 0);
}

/// The message being written: what will come of it, what came of the last one.
fn write_window(app: &App, buffer: &mut Buffer, area: Rect, session: &str) {
    let width = text_width(area);
    let mut lines = Vec::new();
    let agent = app.agent(session);
    let fate = agent.map_or("volee no longer sees this session.", |agent| {
        crate::write::fate(&app.snapshot, agent)
    });
    wrapped(&mut lines, fate, width, fg(theme::DIM));
    if let Some(letter) = agent.and_then(|agent| agent.letter.as_ref()) {
        let from = letter.from.as_ref();
        let whose = from.map_or_else(|| "Your last message".to_owned(), |f| format!("From {f}"));
        let first = honest(letter.text.lines().next().unwrap_or_default());
        let known = format!("{whose}: {}", letter.words());
        blank(&mut lines);
        wrapped(&mut lines, &known, width, fg(crate::write::color(letter)));
        let shown: String = first.chars().take(width.saturating_sub(4)).collect();
        lines.push((format!("  {shown}"), fg(theme::DIM)));
    }
    blank(&mut lines);
    typed_box(&mut lines, app.drafts.text(session), width);
    let mut keys = "↵ send  ^j new line  ^u clear".to_owned();
    if agent.and_then(crate::write::takeable).is_some() {
        keys.push_str("  ^r last one back");
    }
    keys.push_str("  esc keep it");
    let name = agent.map(App::name).unwrap_or_default();
    small(buffer, area, &format!("write to {name}"), &lines, &keys);
}

/// The window over the screen, when this module has one open.
pub(crate) fn overlay(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let width = text_width(area);
    match app.act.mode.clone() {
        Mode::None | Mode::Work(_) | Mode::Next(_) => {}
        Mode::Ask(ask) => crate::missions::window::draw_ask(app, buffer, area, &ask),
        Mode::Release(mission) => {
            crate::missions::window::draw_release(app, buffer, area, &mission);
        }
        Mode::Request(_) => {
            let Some(card) = app.request().cloned() else {
                return;
            };
            match card.kind {
                DecisionKind::Permission => permission(app, buffer, area, &card),
                DecisionKind::Question => {
                    question(app, buffer, area, &card);
                    app.act.whole = Some(card.id);
                }
            }
        }
        Mode::Message { message, when } => {
            let mut lines = Vec::new();
            let mission = message.mission.as_ref();
            let mission = mission.map_or_else(String::new, |m| format!(" · {}", honest(m)));
            let known = crate::talk::delivery(&message);
            let head = format!("{when}{mission} · {known}");
            wrapped(&mut lines, &head, width, fg(theme::DIM));
            blank(&mut lines);
            wrapped(&mut lines, &message.text, width, fg(theme::TEXT));
            if message.cut {
                blank(&mut lines);
                lines.push((
                    "The end of this message is not kept here.".into(),
                    fg(theme::DIM),
                ));
            }
            let footer = ["↑↓ scroll   esc back"];
            let title = format!(
                "{} → {}",
                honest(&message.from.name),
                honest(&message.to.name)
            );
            let from = usize::from(app.act.scroll);
            let (_, from) = framed(buffer, area, &title, &lines, &footer, from);
            // Scrolled past the end, the next `k` moves at once.
            app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
        }
        Mode::Reason { text, .. } => {
            let mut lines = Vec::new();
            wrapped(
                &mut lines,
                "Claude reads this as the reason of your refusal.",
                width,
                fg(theme::DIM),
            );
            typed_box(&mut lines, &text, width);
            small(
                buffer,
                area,
                "deny with a reason",
                &lines,
                "↵ deny   ^u clear   esc back",
            );
        }
        Mode::Gone {
            title, lines, text, ..
        } => {
            let mut shown = Vec::new();
            for line in &lines {
                wrapped(&mut shown, line, width, fg(theme::YELLOW));
            }
            let words = "What you wrote is kept here until you close it.";
            wrapped(&mut shown, words, width, fg(theme::DIM));
            typed_box(&mut shown, &text, width);
            small(buffer, area, &title, &shown, "esc close");
        }
        Mode::Merge { session, tip, base } => {
            let Some(work) = app.act.work.as_ref() else {
                return;
            };
            let branch = work.branch.clone().unwrap_or_default();
            let base = base.clone().unwrap_or_default();
            let guessed = is_guess(work.base_source.as_deref());
            let how = work.pull_request.map_or_else(
                || "a merge commit on this machine".to_owned(),
                |n| format!("pull request #{n}"),
            );
            let mut lines = Vec::new();
            let mut first = format!("{how} · tip {}", &tip[..tip.len().min(7)]);
            if let Some(risk) = &work.risk {
                let _ = write!(first, " · risk {}", risk.level);
            }
            wrapped(&mut lines, &first, width, fg(theme::TEXT));
            let findings = work.review.findings.len();
            if findings > 0 {
                wrapped(
                    &mut lines,
                    &format!("The review found {findings} thing(s). It is an opinion, not a gate."),
                    width,
                    fg(theme::YELLOW),
                );
            }
            if guessed {
                wrapped(
                    &mut lines,
                    &format!(
                        "Nothing says this work goes into {base}: it is volee's guess. \
                         Set repos.<name>.base in config.lua to choose."
                    ),
                    width,
                    fg(theme::YELLOW),
                );
            }
            blank(&mut lines);
            wrapped(
                &mut lines,
                "No branch is deleted. The journal records the result.",
                width,
                fg(theme::DIM),
            );
            let name = app.agent(&session).map(App::name).unwrap_or_default();
            let title = format!("merge {branch} into {base}? ({name})");
            small(buffer, area, &title, &lines, "y merge   esc cancel");
        }
        Mode::Fix { session, text } => {
            let name = app.agent(&session).map(App::name).unwrap_or_default();
            let mut lines = Vec::new();
            wrapped(
                &mut lines,
                "Sent as your own request, to the session itself, never typed into its terminal.",
                width,
                fg(theme::DIM),
            );
            typed_box(&mut lines, &text, width);
            small(
                buffer,
                area,
                &format!("ask {name} for a fix"),
                &lines,
                "↵ send   ^u clear   esc cancel",
            );
        }
        Mode::Prepare(open) => crate::prepare::draw(app, buffer, area, &open),
        Mode::Write { session, .. } => write_window(app, buffer, area, &session),
        Mode::Again { on, ask } => super::again::window(app, buffer, area, on.as_deref(), &ask),
        Mode::Clean(these) => super::builds::ask(app, buffer, area, &these),
        Mode::CloseOver { looked, .. } => {
            super::over::window(app, buffer, area, looked.as_deref());
        }
        Mode::TidyAll { go, stay } => super::trees::ask(app, buffer, area, &go, &stay),
        Mode::Tidy {
            path,
            branch,
            agreed,
            ..
        } => {
            let mut lines = Vec::new();
            wrapped(
                &mut lines,
                &path.display().to_string(),
                width,
                fg(theme::TEXT),
            );
            let yours = agreed.is_some();
            if let Some(proof) = agreed {
                let said = format!(
                    "volee did not note that it made this worktree, so it asks you. Its work \
                     landed: {proof}."
                );
                wrapped(&mut lines, &said, width, fg(theme::YELLOW));
            }
            let landed = if yours { "" } else { "Its work landed. " };
            let said =
                format!("{landed}The branch {branch} is kept; the daemon checks again first.");
            wrapped(&mut lines, &said, width, fg(theme::DIM));
            small(
                buffer,
                area,
                "remove this worktree?",
                &lines,
                "y remove   esc cancel",
            );
        }
        Mode::Aside(aside) => aside_window(buffer, area, &aside),
        Mode::Ignore {
            path,
            name,
            sessions,
            ..
        } => {
            let mut lines = Vec::new();
            wrapped(
                &mut lines,
                &path.display().to_string(),
                width,
                fg(theme::DIM),
            );
            wrapped(
                &mut lines,
                &format!(
                    "{sessions} session(s) of {name} are hidden and their events are ignored: \
                     nothing is held for you, Claude Code asks in its own terminal. \
                     P lists the ignored projects, z there takes one back."
                ),
                width,
                fg(theme::TEXT),
            );
            small(
                buffer,
                area,
                &format!("ignore the project {name}?"),
                &lines,
                "y ignore   esc cancel",
            );
        }
        Mode::Projects => {
            let rows = &app.act.projects.projects;
            let mut lines: Vec<Line> = Vec::new();
            if rows.is_empty() {
                lines.push((
                    "No project yet: sessions give them.".to_owned(),
                    fg(theme::DIM),
                ));
            }
            for (at, row) in rows.iter().enumerate() {
                let mark = if at == app.act.project_row {
                    "▸"
                } else {
                    " "
                };
                let below = if row.ignored {
                    rows.iter()
                        .filter(|other| other.path != row.path && other.path.starts_with(&row.path))
                        .count()
                } else {
                    0
                };
                let state = if row.ignored && below > 0 {
                    format!(
                        "ignored · {}/ and every project under it ({below} known)",
                        row.name
                    )
                } else if row.ignored {
                    match &row.reason {
                        Some(reason) => format!("ignored · {reason}"),
                        None => "ignored".to_owned(),
                    }
                } else {
                    format!("{} session(s)", row.sessions)
                };
                let color = if row.ignored { theme::DIM } else { theme::TEXT };
                lines.push((
                    format!("{mark} {:<18} {state}   {}", row.name, row.path.display()),
                    fg(color),
                ));
            }
            small(
                buffer,
                area,
                "projects",
                &lines,
                &format!(
                    "{}   esc close",
                    app.offered(&[("Z ignore", Do::RowIgnore), ("z take back", Do::RowRestore)])
                        .join("   ")
                ),
            );
        }
        Mode::CloseMission { name, text, plan } => {
            close_mission(app, buffer, area, &name, &text, plan.as_deref());
        }
        Mode::End {
            session, target, ..
        } => end(app, buffer, area, &session, &target),
        Mode::Editors(_) => {
            let lines: Vec<Line> = app
                .act
                .settings
                .editors
                .iter()
                .take(9)
                .enumerate()
                .map(|(at, editor)| (format!("{}  {}", at + 1, editor.name), fg(theme::TEXT)))
                .collect();
            small(buffer, area, "open with", &lines, "1-9 open   esc cancel");
        }
    }
}

/// What ends unfinished when `agent` is ended.
fn lost_with(app: &App, agent: &UiAgent) -> Option<&'static str> {
    let running = agent.drones.iter().any(|d| d.ended_at.is_none());
    match app.own_status(agent) {
        Status::Working => Some("It is working: its turn stops here."),
        Status::Permission | Status::Question | Status::Waiting => {
            Some("It waits for you: what it asks is dropped.")
        }
        _ if agent.runs_a_subagent() => Some("A subagent of it is working: it stops too."),
        _ if running => Some("What it launched and still runs may stop with it."),
        _ => None,
    }
}

fn end(app: &App, buffer: &mut Buffer, area: Rect, session: &str, target: &Target) {
    let Some(agent) = app.agent(session) else {
        return;
    };
    let width = text_width(area);
    let mut lines = Vec::new();
    let how = match target {
        Target::Pane { multiplexer, pid } => format!(
            "Its Claude Code process (pid {pid}, in {multiplexer}) is told to quit. \
             Nothing is typed into its pane."
        ),
        Target::Background { id, .. } => {
            format!("Its background session is stopped: claude stop {id}.")
        }
    };
    wrapped(&mut lines, &how, width, fg(theme::TEXT));
    let lost = lost_with(app, agent);
    if let Some(lost) = lost {
        wrapped(&mut lines, lost, width, fg(theme::YELLOW));
    }
    if !app.under(session).is_empty() {
        wrapped(
            &mut lines,
            "What it launched goes on.",
            width,
            fg(theme::TEXT),
        );
    }
    blank(&mut lines);
    wrapped(
        &mut lines,
        "Its worktree and branch stay, with what is not committed. Nothing is merged or \
         removed, and claude --resume takes the conversation up again.",
        width,
        fg(theme::DIM),
    );
    small(
        buffer,
        area,
        Title::asks(&format!("end {}?", App::name(agent)), lost.is_some()),
        &lines,
        "y end   esc cancel",
    );
}

/// The works nothing proves, and what becomes of each: why for all when that
/// fits in `room` rows, else for the one the keys are on, and as many of the
/// others as fit around it.
fn undecided(plan: &crate::close::Plan, mission: &str, width: usize, room: usize) -> Vec<Line> {
    let all = plan.undecided();
    let one = |at: usize, whole: bool| {
        let (note, open) = all[at];
        let (mark, color) = if at == plan.on {
            ("▸", theme::LAVENDER)
        } else {
            (" ", theme::TEXT)
        };
        let fate = open.fate().words(mission);
        let mut lines = Vec::new();
        if whole {
            let why = format!("{}: {}.", note.name, note.why);
            wrapped(&mut lines, &why, width, fg(theme::YELLOW));
            wrapped(&mut lines, &format!("{mark} {fate}"), width, fg(color));
        } else {
            // The name is cut first, and keeps a few letters.
            let room = width.saturating_sub(4);
            let fate = fit(&fate, room.saturating_sub(note.name.width().min(12)));
            let name = fit(&note.name, room.saturating_sub(fate.width()));
            lines.push((format!("  {name}: {fate}"), fg(color)));
        }
        lines
    };
    let whole: Vec<Line> = (0..all.len()).flat_map(|at| one(at, true)).collect();
    if whole.len() <= room || all.is_empty() {
        return whole;
    }
    let on = plan.on.min(all.len() - 1);
    // Two rows count those out of sight.
    let around = room.saturating_sub(one(on, true).len() + 2);
    let first = on
        .saturating_sub(around / 2)
        .min(all.len().saturating_sub(around + 1));
    let last = (first + around).min(all.len() - 1);
    let more = |count: usize, mark: &str| {
        (count > 0).then(|| (format!("  {mark} {count} more"), fg(theme::DIM)))
    };
    let mut lines: Vec<Line> = more(first, "↑").into_iter().collect();
    lines.extend((first..=last).flat_map(|at| one(at, at == on)));
    lines.extend(more(all.len() - 1 - last, "↓"));
    lines
}

fn close_mission(
    app: &App,
    buffer: &mut Buffer,
    area: Rect,
    name: &str,
    typed: &str,
    plan: Option<&crate::close::Plan>,
) {
    let width = text_width(area);
    let mut lines = Vec::new();
    let Some(plan) = plan else {
        wrapped(
            &mut lines,
            "Looking at what closing it would do…",
            width,
            fg(theme::DIM),
        );
        small(
            buffer,
            area,
            &format!("close mission {name}?"),
            &lines,
            "esc cancel",
        );
        return;
    };
    let mut said = plan.expected();
    said.kept.retain(|note| note.open.is_none());
    for line in said.lines().into_iter().skip(1) {
        let style = if line.starts_with("Not touched")
            || line.starts_with("Kept")
            || line.starts_with("Keeps")
            || line.starts_with("Needs your confirmation")
        {
            fg(theme::YELLOW)
        } else {
            fg(theme::TEXT)
        };
        wrapped(&mut lines, &line, width, style);
    }
    let mut after = Vec::new();
    if !plan.resumed {
        blank(&mut after);
        wrapped(
            &mut after,
            "The mission is marked closed, with today's date and this line:",
            width,
            fg(theme::TEXT),
        );
        typed_box(&mut after, typed, width);
        wrapped(
            &mut after,
            "No other branch is deleted. A worker that stays is listed under this mission.",
            width,
            fg(theme::DIM),
        );
    }
    // What follows, the keys and the line above them, the frame, and a line of
    // the screen on each side.
    let taken = lines.len() + after.len() + 6;
    let room = usize::from(area.height).saturating_sub(taken);
    lines.extend(undecided(plan, name, width, room));
    let keys = match plan.undecided().len() {
        0 => "",
        1 => "tab what becomes of it   ",
        _ => "↑↓ tab what becomes of each   ",
    };
    if lines.is_empty() {
        wrapped(
            &mut lines,
            "Nothing is running or left to tidy.",
            width,
            fg(theme::TEXT),
        );
    }
    if plan.resumed {
        small(
            buffer,
            area,
            &format!("tidy what {name} left?"),
            &lines,
            &format!("{keys}↵ tidy   esc cancel"),
        );
        return;
    }
    // What an agent was doing, files the person gave up, or what they asked for
    // and nobody did.
    let loss = !plan.undone.is_empty()
        || plan.tidy.iter().any(|tidy| tidy.consented)
        || plan
            .stop
            .iter()
            .filter_map(|stop| app.agent(&stop.session))
            .any(|agent| lost_with(app, agent).is_some());
    lines.extend(after);
    small(
        buffer,
        area,
        Title::asks(&format!("close mission {name}?"), loss),
        &lines,
        &format!("{keys}↵ close   ^u clear   esc cancel"),
    );
}

/// Whether volee picked the base itself: nothing says where the work goes.
pub(crate) fn is_guess(source: Option<&str>) -> bool {
    source == Some("guess")
}

/// The base as shown: a guess says so.
pub(crate) fn shown_base(base: Option<&str>, source: Option<&str>) -> String {
    match base {
        Some(base) if is_guess(source) => format!("{base} (guess)"),
        base => base.unwrap_or_default().to_owned(),
    }
}

/// Whether this module draws the view area.
pub(crate) fn takes_view(app: &App) -> bool {
    matches!(
        app.act.mode,
        Mode::Work(_) | Mode::Merge { .. } | Mode::Fix { .. } | Mode::Next(_)
    ) || matches!(app.view, View::Messages | View::Journal | View::Worktrees)
}

pub(super) fn frame_of(app: &App) -> Frame {
    if app.zone == Zone::View {
        Frame::Focused
    } else {
        Frame::Plain
    }
}

/// The view area.
pub(crate) fn view(app: &mut App, buffer: &mut Buffer, area: Rect) {
    match &app.act.mode {
        Mode::Work(session) | Mode::Merge { session, .. } | Mode::Fix { session, .. } => {
            let session = session.clone();
            work(app, buffer, area, &session);
        }
        Mode::Next(next) => {
            let next = next.clone();
            crate::missions::window::draw_next(app, buffer, area, &next);
        }
        _ => match app.view {
            View::Messages if app.talk.on => between(app, buffer, area),
            View::Messages => messages(app, buffer, area),
            View::Journal => journal(app, buffer, area),
            View::Worktrees => super::trees::view(app, buffer, area),
            View::Tree | View::All => {}
        },
    }
}

/// The keys of the finished-work card, the least useful ones dropped first
/// when the card is narrow; `esc` always says what it does.
fn work_keys(mut keys: Vec<&str>, width: usize) -> String {
    let end = "esc close";
    while !keys.is_empty() && keys.join("  ").chars().count() + 2 + end.len() > width {
        // Edit and risk go first, then the review.
        let drop = ["R risk", "e/E edit", "r review"]
            .into_iter()
            .find_map(|k| keys.iter().position(|x| *x == k));
        match drop {
            Some(at) => {
                keys.remove(at);
            }
            None => {
                keys.pop();
            }
        }
    }
    keys.push(end);
    keys.join("  ")
}

fn work(app: &mut App, buffer: &mut Buffer, area: Rect, session: &str) {
    let name = app
        .agent(session)
        .map_or_else(|| session.chars().take(8).collect(), App::name);
    let loaded = app.act.work.as_ref().filter(|w| w.session_id == session);
    // After a merge the work is merged, not finished: no `m`.
    let merged = app
        .agent(session)
        .is_some_and(|a| a.changes.is_some_and(|c| c.merged));
    let state = if merged { "merged" } else { "finished" };
    let title = loaded.map_or_else(
        || format!("▸ {state} · {name}"),
        |w| {
            format!(
                "▸ {state} · {name} · {} → {}",
                w.branch.clone().unwrap_or_default(),
                shown_base(w.base.as_deref(), w.base_source.as_deref())
            )
        },
    );
    let inside = boxed(buffer, area, &title, Frame::Focused);
    if inside.height < 3 {
        return;
    }
    let width = usize::from(inside.width.saturating_sub(4));
    let Some(work) = loaded else {
        put(
            buffer,
            inside.x + 2,
            inside.y + 1,
            inside.width.saturating_sub(4),
            "reading what was done…",
            fg(theme::DIM),
        );
        return;
    };
    let mut lines = Vec::new();
    title_line(&mut lines, "SUMMARY");
    wrapped(&mut lines, &work.summary, width, fg(theme::TEXT));
    blank(&mut lines);
    match &work.risk {
        Some(risk) => {
            let color = match risk.level.as_str() {
                "high" => theme::RED,
                "medium" => theme::YELLOW,
                _ => theme::GREEN,
            };
            let by = if risk.overridden {
                format!(" (set by you, the rules said {})", risk.computed)
            } else {
                String::new()
            };
            lines.push((
                format!("RISK {}{by}", risk.level.to_uppercase()),
                bold(color),
            ));
            for reason in &risk.reasons {
                wrapped(&mut lines, &format!("· {reason}"), width, fg(theme::TEXT));
            }
        }
        None => title_line(&mut lines, "RISK unknown"),
    }
    blank(&mut lines);
    title_line(&mut lines, "AI REVIEW · an opinion, never a gate");
    review(&mut lines, work, width);
    if !work.open_points.is_empty() {
        blank(&mut lines);
        title_line(&mut lines, "LEFT OPEN");
        for point in &work.open_points {
            wrapped(&mut lines, &format!("· {point}"), width, fg(theme::PEACH));
        }
    }
    blank(&mut lines);
    let (added, removed) = work
        .files
        .iter()
        .fold((0, 0), |(a, r), f| (a + f.insertions, r + f.deletions));
    title_line(
        &mut lines,
        &format!(
            "FILES {} · +{added} −{removed} · {}",
            work.files.len(),
            work.tests
        ),
    );
    if let Some(error) = &work.diff_error {
        wrapped(&mut lines, error, width, fg(theme::RED));
    }
    let mut cursor_line = 0;
    for (at, file) in work.files.iter().enumerate() {
        let here = at == app.act.cursor;
        if here {
            cursor_line = lines.len();
        }
        let mark = if here { "▸" } else { " " };
        let style = if here {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        lines.push((
            format!(
                "{mark} {} {}  +{} −{}",
                file.status,
                honest(&file.path),
                file.insertions,
                file.deletions
            ),
            style,
        ));
    }
    if !work.commits.is_empty() {
        blank(&mut lines);
        title_line(&mut lines, "COMMITS");
        for commit in &work.commits {
            wrapped(&mut lines, commit, width, fg(theme::DIM));
        }
    }
    if !work.plan.is_empty() {
        blank(&mut lines);
        title_line(&mut lines, "PLAN");
        for step in &work.plan {
            wrapped(&mut lines, step, width, fg(theme::DIM));
        }
    }
    let busy = app.act.busy;
    let rows = inside.height.saturating_sub(2);
    let max = lines.len().saturating_sub(usize::from(rows));
    let follow = if app.act.cursor == 0 {
        0
    } else {
        (cursor_line + 1).saturating_sub(usize::from(rows))
    };
    let from = (follow + usize::from(app.act.scroll)).min(max);
    write_from(buffer, inside, &lines, from, rows);
    if from < max {
        put(
            buffer,
            inside.x + 2,
            inside.y + rows,
            inside.width.saturating_sub(4),
            &format!("↓ {} more lines (j)", max - from),
            fg(theme::DIM),
        );
    }
    let keys = busy.map_or_else(
        || {
            let keys = app.offered(&[
                ("d diff", Do::Diff),
                ("r review", Do::Review),
                ("f fix", Do::Fix),
                ("m merge", Do::Merge),
                ("e/E edit", Do::Edit),
                ("R risk", Do::Risk),
                ("↵ view", Do::View),
            ]);
            work_keys(keys, width)
        },
        str::to_owned,
    );
    let keys = keys.as_str();
    put(
        buffer,
        inside.x + 2,
        inside.bottom() - 1,
        inside.width.saturating_sub(4),
        keys,
        fg(theme::LAVENDER),
    );
}

fn review(lines: &mut Vec<Line>, work: &volee_proto::act::WorkView, width: usize) {
    let review = &work.review;
    let said = match review.status.as_str() {
        "none" => "not asked yet (r asks)",
        "disabled" => "switched off (review.enabled in config.lua)",
        "pending" | "running" => "running…",
        "skipped" => "skipped by the rules",
        "failed" => "failed (r asks again)",
        "done" if review.findings.is_empty() => "found nothing",
        other => other,
    };
    let model = review
        .model
        .as_ref()
        .map_or_else(String::new, |m| format!(" · {m}"));
    wrapped(lines, &format!("{said}{model}"), width, fg(theme::TEXT));
    if let Some(message) = &review.message {
        wrapped(lines, message, width, fg(theme::DIM));
    }
    for finding in &review.findings {
        let at = finding
            .line
            .map_or_else(String::new, |line| format!(":{line}"));
        let severity = finding.severity.as_deref().unwrap_or("note");
        wrapped(
            lines,
            &format!("{severity}  {}{at}  {}", finding.file, finding.summary),
            width,
            fg(theme::YELLOW),
        );
    }
}

fn messages(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let inside = boxed(
        buffer,
        area,
        "MESSAGES  [For you]  Between agents",
        frame_of(app),
    );
    if inside.height < 3 {
        return;
    }
    let width = inside.width.saturating_sub(4);
    let ids = app.messages();
    if ids.is_empty() {
        put(
            buffer,
            inside.x + 2,
            inside.y + 1,
            width,
            "Nothing waits for you, nothing to read.",
            fg(theme::DIM),
        );
        return;
    }
    // Heading or message, then what a click on it selects.
    let mut rows: Vec<(String, Color, Option<String>)> = Vec::new();
    let mut reading = false;
    let finished: Vec<String> = app
        .column()
        .1
        .iter()
        .map(|a| a.session_id.clone())
        .collect();
    let waiting = ids.len() - finished.len();
    rows.push((
        format!("◉ WAITING FOR YOU · {waiting}"),
        theme::RED.into(),
        None,
    ));
    for id in &ids {
        if !reading && finished.contains(id) {
            reading = true;
            rows.push((String::new(), theme::DIM.into(), None));
            rows.push((
                format!("✓ TO READ · {}", finished.len()),
                theme::GREEN.into(),
                None,
            ));
        }
        let card = app.decision(id);
        let (name, what, place, since) = match app.agent(id) {
            Some(agent) => {
                let what = match card {
                    Some(card) => card.summary.clone(),
                    None if reading => app.left_to_read(agent),
                    None => agent
                        .waits_for_person
                        .as_ref()
                        .map(|w| w.why.clone())
                        .or_else(|| agent.waiting_for.clone())
                        .unwrap_or_default(),
                };
                (
                    app.title(agent),
                    what,
                    place_of(agent),
                    agent.since.map(|at| age(app.now - at)).unwrap_or_default(),
                )
            }
            None => match card {
                Some(card) => (
                    card.asked_by.clone().unwrap_or_default(),
                    card.summary.clone(),
                    String::new(),
                    age(app.now - card.created_at),
                ),
                None => continue,
            },
        };
        let line = format!("{name:<18.18} {since:<7} {place:<14.14} {}", honest(&what));
        rows.push((line, theme::TEXT.into(), Some(id.clone())));
    }
    let visible = usize::from(inside.height - 2);
    let at = rows
        .iter()
        .position(|row| row.2.is_some() && row.2 == app.selected)
        .unwrap_or(0);
    let skip = (at + 1).saturating_sub(visible);
    let mut hits = Vec::new();
    for (row, (text, color, id)) in rows.iter().skip(skip).take(visible).enumerate() {
        let y = inside.y + u16::try_from(row).unwrap_or(0);
        match id {
            None => {
                put(buffer, inside.x + 1, y, width, text, bold(*color));
            }
            Some(id) => {
                let selected = Some(id) == app.selected.as_ref();
                if selected {
                    put(buffer, inside.x + 1, y, 1, "▸", bold(theme::LAVENDER));
                }
                let style = if selected {
                    bold(theme::LAVENDER)
                } else {
                    fg(*color)
                };
                put(
                    buffer,
                    inside.x + 3,
                    y,
                    width.saturating_sub(2),
                    text,
                    style,
                );
                hits.push((Rect::new(inside.x, y, inside.width, 1), id.clone()));
            }
        }
    }
    let keys = app.key_line(
        &[
            ("o open: decide, or read the work", Do::Open),
            ("↵ view the agent", Do::View),
        ],
        "   ",
        width,
    );
    let keys = with_more(&keys, "→ between agents", width);
    put(
        buffer,
        inside.x + 2,
        inside.bottom() - 1,
        width,
        &keys,
        fg(theme::LAVENDER),
    );
    app.hits.extend(hits);
}

/// `keys`, then one more when the line has room for it.
fn with_more(keys: &str, more: &str, width: u16) -> String {
    let whole = if keys.is_empty() {
        more.to_owned()
    } else {
        format!("{keys}   {more}")
    };
    if whole.width() <= usize::from(width) {
        whole
    } else {
        keys.to_owned()
    }
}

/// The second tab of Messages: what the agents wrote to one another.
fn between(app: &mut App, buffer: &mut Buffer, area: Rect) {
    use crate::talk::{Row, first_line};
    let inside = boxed(
        buffer,
        area,
        "MESSAGES  For you  [Between agents]",
        frame_of(app),
    );
    if inside.height < 3 {
        return;
    }
    let width = inside.width.saturating_sub(4);
    let foot = inside.bottom() - 1;
    let keys = |buffer: &mut Buffer, text: &str| {
        put(buffer, inside.x + 2, foot, width, text, fg(theme::LAVENDER));
    };
    let page = match &app.talk.page {
        Some(page) if !page.said.messages.is_empty() => page,
        page => {
            let said = match (&app.talk.why, page) {
                (Some(why), _) => why.clone(),
                (None, None) => "Reading the messages…".to_owned(),
                (None, Some(page)) if page.said.days > 0 => format!(
                    "No agent wrote to another in the last {} days.",
                    page.said.days
                ),
                (None, Some(_)) => "No agent wrote to another yet.".to_owned(),
            };
            let mut lines = Vec::new();
            wrapped(&mut lines, &said, usize::from(width), fg(theme::DIM));
            let under = Rect::new(inside.x, inside.y + 1, inside.width, inside.height - 2);
            write_from(buffer, under, &lines, 0, under.height);
            keys(buffer, "← for you");
            return;
        }
    };
    let messages = &page.said.messages;
    let rows = page.rows(app.now);
    let chosen = app.talk_at();
    let at = rows
        .iter()
        .position(|row| matches!(row, Row::Message(place) if Some(*place) == chosen))
        .unwrap_or(0);
    let visible = usize::from(inside.height - 2);
    let skip = (at + 1).saturating_sub(visible);
    // The thread of the first line stays in sight when its own line is not.
    let pinned = rows[..=skip]
        .iter()
        .rposition(|row| matches!(row, Row::Thread(_)))
        .filter(|thread| *thread < skip && visible > 1);
    let longest = messages
        .iter()
        .flat_map(|m| [m.from.name.width(), m.to.name.width()])
        .max()
        .unwrap_or(0);
    let name = longest.min(usize::from(width) / 5).max(8);
    let mut hits = Vec::new();
    for (line, row) in (skip..rows.len()).take(visible).enumerate() {
        let y = inside.y + u16::try_from(line).unwrap_or(0);
        let row = match pinned {
            Some(thread) if line == 0 => &rows[thread],
            _ => &rows[row],
        };
        let place = match row {
            Row::Thread(title) => {
                put(
                    buffer,
                    inside.x + 1,
                    y,
                    width,
                    &honest(title),
                    bold(theme::MAUVE),
                );
                continue;
            }
            Row::Day(day) => {
                put(buffer, inside.x + 3, y, width - 2, day, fg(theme::FAINT));
                continue;
            }
            Row::Message(place) => *place,
        };
        let message = &messages[place];
        let selected = Some(place) == chosen;
        let style = |color| {
            if selected {
                bold(theme::LAVENDER)
            } else {
                fg(color)
            }
        };
        if selected {
            put(buffer, inside.x + 1, y, 1, "▸", bold(theme::LAVENDER));
        }
        let (mark, color) = match (message.state, message.by_volee) {
            (Delivery::Failed, _) => ("not delivered · ", theme::YELLOW),
            (_, true) => ("volee · ", theme::DIM),
            _ => ("", theme::TEXT),
        };
        let party = |who: &str| fitted(&honest(who).replace('\n', " "), name);
        let mut x = inside.x + 3;
        let end = inside.right().saturating_sub(1);
        for (text, style) in [
            (format!("{}  ", page.time(place)), style(theme::DIM)),
            (party(&message.from.name), style(theme::TEXT)),
            (" → ".to_owned(), style(theme::DIM)),
            (format!("{}  ", party(&message.to.name)), style(theme::TEXT)),
            (
                format!("{mark}{}", honest(first_line(message))),
                style(color),
            ),
        ] {
            put(buffer, x, y, end.saturating_sub(x), &text, style);
            x += u16::try_from(text.width()).unwrap_or(0);
            if x >= end {
                break;
            }
        }
        hits.push((Rect::new(inside.x, y, inside.width, 1), place));
    }
    let mut foot_line = "↵ read it   ← for you".to_owned();
    if let Some(why) = &app.talk.why {
        foot_line = with_more(&foot_line, &format!("not up to date: {why}"), width);
    } else if page.said.more {
        let last = format!("the last {} only", messages.len());
        foot_line = with_more(&foot_line, &last, width);
    }
    keys(buffer, &foot_line);
    app.talk_hits = hits;
}

/// `text` in exactly `width` columns, cut with `…`.
fn fitted(text: &str, width: usize) -> String {
    let mut out = String::new();
    let whole = text.width() <= width;
    for c in text.chars() {
        let next = c.width().unwrap_or(0);
        if out.width() + next > width - usize::from(!whole) {
            break;
        }
        out.push(c);
    }
    if !whole {
        out.push('…');
    }
    let pad = width.saturating_sub(out.width());
    out + &" ".repeat(pad)
}

fn journal(app: &App, buffer: &mut Buffer, area: Rect) {
    let inside = boxed(buffer, area, "JOURNAL", frame_of(app));
    if inside.height < 5 {
        return;
    }
    let width = inside.width.saturating_sub(4);
    let entries = &app.act.journal;
    if entries.is_empty() {
        put(
            buffer,
            inside.x + 2,
            inside.y + 1,
            width,
            "Nothing was done yet.",
            fg(theme::DIM),
        );
        return;
    }
    // The last three lines say the whole of the selected entry.
    let visible = usize::from(inside.height - 4);
    let cursor = app.act.cursor.min(entries.len() - 1);
    let skip = (cursor + 1).saturating_sub(visible);
    for (row, entry) in entries.iter().skip(skip).take(visible).enumerate() {
        let y = inside.y + u16::try_from(row).unwrap_or(0);
        let selected = skip + row == cursor;
        let repo = entry.repo.rsplit('/').next().unwrap_or_default();
        // Who did it: volee by itself, or the person.
        let by = match (entry.automatic, entry.kind.as_str()) {
            // A mission an agent closed because the person asked it to.
            (true, "close") => "agent",
            // A question the lead answered for the person (ADR 0031), and
            // what it did as the person asked it (ADR 0036).
            (true, "answer" | "tidy" | "aside") => "lead",
            (true, "merge") if entry.message.contains("by agent ") => "lead",
            (true, _) => "auto",
            (false, _) => "you",
        };
        let line = format!(
            "{} {:<7} {:<8.8} {by:<5} {repo:<12.12} {:<18.18} {}",
            if entry.ok { "✓" } else { "✗" },
            age(app.now - entry.at),
            entry.kind,
            entry.branch,
            honest(&entry.message).replace('\n', " ")
        );
        let style = match (selected, entry.ok) {
            (true, _) => bold(theme::LAVENDER),
            (false, true) => fg(theme::TEXT),
            (false, false) => fg(theme::RED),
        };
        if selected {
            put(buffer, inside.x, y, 1, "▸", bold(theme::LAVENDER));
        }
        put(buffer, inside.x + 2, y, width, &line, style);
    }
    let mut whole = Vec::new();
    wrapped(
        &mut whole,
        &entries[cursor].message,
        usize::from(width),
        fg(theme::DIM),
    );
    let under = Rect::new(inside.x, inside.bottom() - 3, inside.width, 3);
    write_from(buffer, under, &whole, 0, 3);
}

/// The mode, its color and its keys for the status line.
pub(crate) fn status(app: &App) -> Option<(&'static str, Color, &'static str)> {
    let typing = app.act.form.as_ref().is_some_and(|f| f.typing.is_some());
    Some(match &app.act.mode {
        Mode::None => return None,
        Mode::Request(_) if typing => ("INSERT", theme::YELLOW.into(), "↵ send   esc back"),
        Mode::Request(_) => match app.request().map(|c| c.kind) {
            Some(DecisionKind::Question) => ("ANSWER", theme::RED.into(), "esc later   ? help"),
            _ => ("DECIDE", theme::RED.into(), "esc later   ? help"),
        },
        Mode::Reason { .. } | Mode::Fix { .. } => {
            ("INSERT", theme::YELLOW.into(), "↵ send   esc back")
        }
        Mode::Write { .. } => ("INSERT", theme::YELLOW.into(), "↵ send   esc keep it"),
        Mode::Prepare(open) if open.typing() => ("INSERT", theme::YELLOW.into(), "↵ done"),
        Mode::Prepare(_) => ("PREPARE", theme::YELLOW.into(), "esc close"),
        Mode::Next(_) => ("RESULT", theme::GREEN.into(), "esc later   ? help"),
        Mode::Ask(_) => ("INSERT", theme::YELLOW.into(), "↵ send   esc back"),
        Mode::Work(_) => ("REVIEW", theme::GREEN.into(), "esc back   ? help   q quit"),
        Mode::Gone { .. } => ("KEPT", theme::YELLOW.into(), "esc close"),
        Mode::Message { .. } => ("MESSAGE", theme::LAVENDER.into(), "esc back"),
        Mode::Projects => ("PROJECTS", theme::LAVENDER.into(), "esc close"),
        Mode::CloseOver {
            looked: Some(looked),
            ..
        } if !super::over::some_go(looked) => ("CLOSE", theme::LAVENDER.into(), "esc close"),
        Mode::Again { ask, .. } if ask.is_empty() => {
            ("RESUME", theme::LAVENDER.into(), "esc close")
        }
        Mode::Again { .. }
        | Mode::Merge { .. }
        | Mode::Tidy { .. }
        | Mode::Aside(_)
        | Mode::TidyAll { .. }
        | Mode::Clean(_)
        | Mode::End { .. }
        | Mode::Release(_)
        | Mode::CloseOver { .. }
        | Mode::Ignore { .. } => ("CONFIRM", theme::YELLOW.into(), "y yes   esc no"),
        Mode::CloseMission { .. } => ("CONFIRM", theme::YELLOW.into(), "↵ close   esc cancel"),
        Mode::Editors(_) => ("OPEN", theme::LAVENDER.into(), "esc cancel"),
    })
}

#[cfg(test)]
mod key_tests {
    use super::work_keys;

    const ALL: [&str; 7] = [
        "d diff", "r review", "f fix", "m merge", "e/E edit", "R risk", "↵ view",
    ];

    #[test]
    fn a_narrow_card_keeps_the_merge_and_esc_always_has_its_verb() {
        assert!(work_keys(ALL.to_vec(), 80).contains("m merge"));
        for width in [30, 40, 60, 90] {
            let keys = work_keys(ALL.to_vec(), width);
            assert!(keys.ends_with("esc close"), "{keys}");
            assert!(keys.chars().count() <= width.max(9), "{keys}");
        }
    }
}
