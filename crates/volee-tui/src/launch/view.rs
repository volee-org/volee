//! The dialog as drawn: the fields, then what will run.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::form::Field;
use super::{EFFORTS, Form, Kind, MODELS, Setup, Where, plan};
use crate::draw::{Frame, boxed, put};
use crate::theme::{self, bold, fg};

/// Draws the dialog over the screen. `place` is where volee runs.
pub(crate) fn draw(form: &Form, setup: &Setup, place: Where, buffer: &mut Buffer, area: Rect) {
    let width = 92.min(area.width.saturating_sub(2));
    let height = 24.min(area.height.saturating_sub(2));
    let at = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    for y in at.y..at.bottom() {
        for x in at.x..at.right() {
            buffer[(x, y)].reset();
        }
    }
    let inside = boxed(buffer, at, "new", Frame::Focused);
    let room = usize::from(inside.width.saturating_sub(4));
    // The keys stay on screen, whatever else does not fit.
    let tall = usize::from(inside.height.saturating_sub(1));
    // A sentence that does not fit goes on the next line, never cut.
    let mut lines = wrapped(body(form, setup, place, room, true), room);
    if lines.len() > tall {
        lines = wrapped(body(form, setup, place, room, false), room);
    }
    lines.truncate(tall);
    let keys = match form.current() {
        Field::Path if form.kind == Kind::Mission && !form.adds_path() => {
            "path of one more repository   ↵ launch   tab next field   esc cancel"
        }
        Field::Path if form.kind == Kind::Mission => {
            "tab complete, then add   ↑↓ suggestion   ↵ add   esc cancel"
        }
        _ if form.adds_path() => "tab next field   ↵ add the typed path   esc cancel",
        Field::Repositories => "tab next field   ←→ move   space tick   ↵ launch   esc cancel",
        Field::Path => "tab complete, then next field   ↑↓ suggestion   ↵ launch   esc cancel",
        Field::Remember => "tab next field   space tick   ↵ launch   esc cancel",
        Field::Name => "tab next field   shift+tab back to the kind   ↵ launch   esc cancel",
        _ => "tab next field   ←→ change   ↵ launch   esc cancel",
    };
    for (y, (line, style)) in (inside.y..).zip(lines) {
        put(
            buffer,
            inside.x + 2,
            y,
            inside.width.saturating_sub(4),
            &line,
            style,
        );
    }
    put(
        buffer,
        inside.x + 2,
        inside.bottom().saturating_sub(1),
        inside.width.saturating_sub(4),
        keys,
        fg(theme::DIM),
    );
}

/// Each line cut at spaces to `room` columns; what follows the first line is
/// indented two columns past the line's own indentation.
fn wrapped(lines: Vec<(String, Style)>, room: usize) -> Vec<(String, Style)> {
    let mut out = Vec::new();
    for (line, style) in lines {
        if line.chars().count() <= room {
            out.push((line, style));
            continue;
        }
        let indent = line.chars().take_while(|c| *c == ' ').count();
        let mut first = true;
        let mut current = " ".repeat(indent);
        let mut empty = true;
        for word in line.trim_start().split(' ') {
            if !empty && current.chars().count() + 1 + word.chars().count() > room {
                out.push((
                    std::mem::replace(&mut current, " ".repeat(indent + 2)),
                    style,
                ));
                first = false;
                empty = true;
            }
            if !empty {
                current.push(' ');
            }
            current.push_str(word);
            empty = false;
        }
        if !first || !empty {
            out.push((current, style));
        }
    }
    out
}

/// The three things that can be launched, each with its line.
fn choices(form: &Form, room: usize) -> Vec<(String, Style)> {
    [
        (
            Kind::Worker,
            "one task in one repository, on its own branch.",
            " Say it in one sentence.",
        ),
        (
            Kind::Mission,
            "one goal over several repositories. A coordinator splits it.",
            "",
        ),
        (
            Kind::Lead,
            "a session you talk to. It starts the others and edits nothing.",
            "",
        ),
    ]
    .map(|(kind, line, more)| {
        let chosen = kind == form.kind;
        let pointer = if chosen && form.current() == Field::Kind {
            "▸"
        } else {
            " "
        };
        let dot = if chosen { "●" } else { "○" };
        let mut text = format!("{pointer} {dot} {:<9}{line}", kind.word());
        if text.chars().count() + more.len() <= room {
            text.push_str(more);
        }
        let style = if chosen {
            bold(theme::LAVENDER)
        } else {
            fg(theme::DIM)
        };
        (text, style)
    })
    .into()
}

/// What the chosen kind costs and when to take it, two lines at most.
fn about(kind: Kind) -> [&'static str; 2] {
    match kind {
        Kind::Worker => [
            "One session, the cheapest: take it when the task fits in one sentence.",
            "It gets volee's hooks. The repository's files are not changed.",
        ],
        Kind::Mission => [
            "You launch the mission; its coordinator launches one worker per task and reports.",
            "Each worker spends your quota.",
        ],
        Kind::Lead => [
            "Take a lead to ask rather than launch: \"fix the menu, then the refunds\".",
            "One lead is enough. You can launch workers yourself with or without it.",
        ],
    }
}

#[allow(clippy::too_many_lines)] // One field per arm, read from top to bottom.
fn body(
    form: &Form,
    setup: &Setup,
    place: Where,
    room: usize,
    explained: bool,
) -> Vec<(String, Style)> {
    let marked = |field: Field| if form.current() == field { "▸" } else { " " };
    let style = |field: Field| {
        if form.current() == field {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        }
    };
    let line = |field: Field, label: &str, value: String| {
        (
            format!("{} {label:<13}{value}", marked(field)),
            style(field),
        )
    };
    let pick = |value: &str| format!("‹ {value} ›");
    // The end of a long text stays visible where it is typed.
    let typed = |field: Field, text: &str| {
        let width = room.saturating_sub(16);
        let count = text.chars().count();
        let tail: String = text.chars().skip(count.saturating_sub(width)).collect();
        let cursor = if form.current() == field { "▏" } else { "" };
        format!("{tail}{cursor}")
    };
    let under = form
        .under
        .checked_sub(1)
        .and_then(|at| form.unders().get(at).map(|u| u.1.clone()))
        .unwrap_or_else(|| "nobody".to_owned());
    let mut lines = choices(form, room);
    lines.push((String::new(), fg(theme::TEXT)));
    for field in form.fields() {
        match field {
            Field::Kind => {}
            Field::Repository => {
                let label = if form.kind == Kind::Lead {
                    "directory"
                } else {
                    "repository"
                };
                let value = match form.choice() {
                    None => pick("choose"),
                    Some(at) => match form.repos.get(at) {
                        Some(repo) => format!(
                            "{}   {}",
                            pick(&repo.name),
                            volee_config::with_tilde(&repo.path, &form.home)
                        ),
                        None => pick("a path"),
                    },
                };
                lines.push(line(field, label, value));
            }
            Field::Path => {
                lines.push(line(field, "path", typed(field, form.typed())));
                for (index, suggestion) in form.suggestions.iter().enumerate() {
                    let pointer = if index == form.suggestion { "›" } else { " " };
                    let what = if suggestion.repository {
                        "git repository"
                    } else {
                        "not a repository"
                    };
                    lines.push((
                        format!("               {pointer} {:<36}  {what}", suggestion.text),
                        fg(theme::DIM),
                    ));
                }
            }
            Field::Remember => {
                let tick = if form.remember { "x" } else { " " };
                let what = match (form.kind, form.typed_path()) {
                    (Kind::Worker, Some(path)) => {
                        let name = volee_config::repo_name(&path, |_| false);
                        format!("remember this repository as \"{name}\"")
                    }
                    (Kind::Worker, None) => "remember this repository".to_owned(),
                    _ => "remember the repositories added by their path".to_owned(),
                };
                lines.push((format!("{} [{tick}] {what}", marked(field)), style(field)));
            }
            Field::Name => lines.push(line(field, "name", typed(field, &form.name))),
            Field::Task => {
                let label = match form.kind {
                    Kind::Mission => "goal",
                    Kind::Lead => "first task",
                    Kind::Worker => "task",
                };
                lines.push(line(field, label, typed(field, &form.task)));
            }
            Field::Under => lines.push(line(field, "under", pick(&under))),
            Field::Repositories => {
                // The ticks around the one the arrows are on.
                let from = form.tick.saturating_sub(2);
                let here = |i: usize| {
                    if i == form.tick && form.current() == field {
                        "›"
                    } else {
                        ""
                    }
                };
                let mut ticks: Vec<String> = form
                    .repos
                    .iter()
                    .zip(&form.ticked)
                    .enumerate()
                    .skip(from)
                    .map(|(i, (repo, ticked))| {
                        let tick = if *ticked { "x" } else { " " };
                        format!("{}[{tick}] {}", here(i), repo.name)
                    })
                    .collect();
                ticks.push(format!("{}+ a path", here(form.repos.len())));
                if from > 0 {
                    ticks.insert(0, format!("+{from}"));
                }
                lines.push(line(field, "repositories", ticks.join("  ")));
            }
            Field::Model => lines.push(line(
                field,
                if form.kind == Kind::Mission {
                    "coordinator"
                } else {
                    "model"
                },
                pick(MODELS[form.model]),
            )),
            Field::Effort => lines.push(line(field, "effort", pick(EFFORTS[form.effort]))),
            Field::WorkerModel => {
                lines.push(line(
                    field,
                    "its workers",
                    pick(form.worker_models()[form.worker_model]),
                ));
            }
            Field::WorkerEffort => {
                lines.push(line(
                    field,
                    "their effort",
                    pick(form.worker_efforts()[form.worker_effort]),
                ));
            }
        }
    }
    if explained {
        lines.push((String::new(), fg(theme::TEXT)));
        if form.kind != Kind::Mission && form.choice().is_none() {
            lines.push((
                "Nothing is chosen for you: with no repository picked, ↵ launches nothing."
                    .to_owned(),
                fg(theme::DIM),
            ));
        } else {
            lines.extend(about(form.kind).map(|l| (l.to_owned(), fg(theme::DIM))));
        }
    }
    lines.extend(will_run(form, setup, place, room));
    if let Some(why) = &form.refused {
        lines.extend(why.lines().map(|line| (line.to_owned(), fg(theme::RED))));
    }
    lines
}

/// Where it will run and the command, so that the person sees both before.
fn will_run(form: &Form, setup: &Setup, place: Where, room: usize) -> Vec<(String, Style)> {
    let mut lines = Vec::new();
    lines.push((String::new(), fg(theme::TEXT)));
    let place_line = match place {
        Where::Tab(name) => {
            let name = if name == "rex" { "Rex" } else { name };
            format!("in a new {name} tab")
        }
        Where::Background => "opens here, in volee: a Claude background session".to_owned(),
    };
    lines.push((format!("WILL RUN  {place_line}"), bold(theme::MAUVE)));
    // Nothing is refused while a field is only empty: the command is shown
    // with a stand-in, and a refusal is said only for a name that was typed.
    let mut request = form.request();
    if request.name.is_empty() {
        "name".clone_into(&mut request.name);
    }
    if request.task.trim().is_empty() {
        "…".clone_into(&mut request.task);
    }
    match plan(&request, setup, "…", place) {
        Ok(plan) => {
            let mut command = plan.shown();
            if plan.place == Where::Background {
                command = command.replacen(" -", " --bg -", 1);
            }
            let width = room.saturating_sub(2).max(1);
            lines.extend(
                wrap_command(&command, width, 3)
                    .into_iter()
                    .map(|line| (format!("  {line}"), fg(theme::DIM))),
            );
        }
        Err(why) => lines.push((format!("  ({why})"), fg(theme::DIM))),
    }
    lines
}

/// `command` cut between its words into at most `lines` lines of `width`
/// columns; a word wider than a line is cut, and what does not fit ends in `…`.
fn wrap_command(command: &str, width: usize, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in command.split(' ') {
        let mut word = word.to_owned();
        loop {
            let used = current.chars().count();
            let len = word.chars().count();
            let gap = usize::from(used > 0);
            if used + gap + len <= width {
                if gap == 1 {
                    current.push(' ');
                }
                current.push_str(&word);
                break;
            }
            if used > 0 {
                out.push(std::mem::take(&mut current));
            } else {
                // A word wider than a line.
                out.push(word.chars().take(width).collect());
                word = word.chars().skip(width).collect();
                if word.is_empty() {
                    break;
                }
            }
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    if out.len() > lines {
        out.truncate(lines);
        if let Some(last) = out.last_mut() {
            let keep = width.saturating_sub(1);
            *last = last.chars().take(keep).collect::<String>() + "…";
        }
    }
    out
}
