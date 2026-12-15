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
    let height = 22.min(area.height.saturating_sub(2));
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
    let mut lines = body(form, setup, place, room);
    // The keys stay on screen, whatever else does not fit.
    let keys = if form.current() == Field::Repositories {
        "tab next field   ←→ move   space tick   ↵ launch   esc cancel"
    } else {
        "tab next field   ←→ change   ↵ launch   esc cancel"
    };
    lines.truncate(usize::from(inside.height.saturating_sub(1)));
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

/// The three things that can be launched, the chosen one in brackets.
fn tabs(chosen: Kind) -> String {
    [Kind::Worker, Kind::Mission, Kind::Lead]
        .map(|kind| {
            if kind == chosen {
                format!("[{}]", kind.word())
            } else {
                format!(" {} ", kind.word())
            }
        })
        .join("  ")
}

#[allow(clippy::too_many_lines)] // One dialog, field by field.
fn body(form: &Form, setup: &Setup, place: Where, room: usize) -> Vec<(String, Style)> {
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
    let mut lines = vec![
        (
            format!("{} {}", marked(Field::Kind), tabs(form.kind)),
            style(Field::Kind),
        ),
        (String::new(), fg(theme::TEXT)),
    ];
    for field in form.fields() {
        lines.push(match field {
            Field::Kind => continue,
            Field::Repository => {
                let label = if form.kind == Kind::Lead {
                    "directory"
                } else {
                    "repository"
                };
                let value = form
                    .repos
                    .get(form.repo)
                    .map_or_else(|| "none".to_owned(), |r| r.name.clone());
                line(field, label, pick(&value))
            }
            Field::Name => line(field, "name", typed(field, &form.name)),
            Field::Task => {
                let label = match form.kind {
                    Kind::Mission => "objective",
                    Kind::Lead => "first task",
                    Kind::Worker => "task",
                };
                line(field, label, typed(field, &form.task))
            }
            Field::Under => line(field, "under", pick(&under)),
            Field::Repositories => {
                // The ticks around the one the arrows are on.
                let from = form.tick.saturating_sub(2);
                let ticks = form
                    .repos
                    .iter()
                    .zip(&form.ticked)
                    .enumerate()
                    .skip(from)
                    .map(|(i, (repo, ticked))| {
                        let tick = if *ticked { "x" } else { " " };
                        let here = if i == form.tick && form.current() == field {
                            "›"
                        } else {
                            ""
                        };
                        format!("{here}[{tick}] {}", repo.name)
                    })
                    .collect::<Vec<_>>()
                    .join("  ");
                line(field, "repositories", ticks)
            }
            Field::Model => line(
                field,
                if form.kind == Kind::Mission {
                    "coordinator"
                } else {
                    "model"
                },
                pick(MODELS[form.model]),
            ),
            Field::Effort => line(field, "effort", pick(EFFORTS[form.effort])),
            Field::WorkerModel => line(
                field,
                "its workers",
                pick(form.worker_models()[form.worker_model]),
            ),
            Field::WorkerEffort => line(
                field,
                "their effort",
                pick(form.worker_efforts()[form.worker_effort]),
            ),
        });
    }
    lines.extend(will_run(form, setup, place, room));
    if let Some(why) = &form.refused {
        lines.push((why.clone(), fg(theme::RED)));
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
        Where::Background => "no multiplexer here: a Claude background session".to_owned(),
    };
    lines.push((format!("WILL RUN  {place_line}"), bold(theme::MAUVE)));
    match plan(&form.request(), setup, "…", place) {
        Ok(plan) => {
            let mut command = plan.shown();
            if plan.place == Where::Background {
                command = command.replacen(" -", " --bg -", 1);
            }
            let chars: Vec<char> = command.chars().collect();
            let width = room.saturating_sub(2).max(1);
            lines.extend(chars.chunks(width).take(3).map(|c| {
                (
                    format!("  {}", c.iter().collect::<String>()),
                    fg(theme::DIM),
                )
            }));
        }
        Err(why) => lines.push((format!("  ({why})"), fg(theme::DIM))),
    }
    lines
}
