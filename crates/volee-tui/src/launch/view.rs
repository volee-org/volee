//! The dialog as drawn: the fields, then what will run.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;

use super::form::Field;
use super::subject::Tone;
use super::{Form, Kind, Setup, Where, plan};
use crate::draw::{put, windows};
use crate::missions::choice;
use crate::select::map;
use crate::theme::{self, bold, fg};

/// Draws the dialog over the screen.
pub(crate) fn draw(form: &Form, setup: &Setup, buffer: &mut Buffer, area: Rect) {
    const WIDTH: u16 = 92;
    // The frame, and two columns on each side.
    let room = usize::from(WIDTH.min(area.width.saturating_sub(2)).saturating_sub(6));
    // One line says what will run on a screen of this size.
    let small = area.width <= 100;
    let said = |explained| {
        if form.whole {
            whole(form, setup, room)
        } else {
            wrapped(body(form, setup, room, explained, small), room)
        }
    };
    let mut lines = said(true);
    // An empty line above the keys, when there is room; it is no smaller for
    // a form that says less.
    let rows = u16::try_from(lines.len() + 2).unwrap_or(u16::MAX).max(20);
    let inside = windows::window(buffer, area, WIDTH, rows, title(form.kind));
    // The keys stay on screen, whatever else does not fit.
    let tall = usize::from(inside.height.saturating_sub(1));
    // A sentence that does not fit goes on the next line, never cut.
    if lines.len() > tall {
        lines = said(false);
    }
    lines.truncate(tall);
    let keys = match form.current() {
        _ if form.whole => "↵ launch   esc back to the fields",
        Field::Path if form.kind == Kind::Mission && !form.adds_path() => {
            "path of one more repository   ↵ launch   tab next field   esc cancel"
        }
        Field::Path if form.kind == Kind::Mission => {
            "tab complete, then add   ↑↓ suggestion   ↵ add   esc cancel"
        }
        _ if form.adds_path() => "tab next field   ↵ add the typed path   esc cancel",
        Field::Repositories => "tab next field   ←→ move   space tick   ↵ launch   esc cancel",
        Field::Path => "tab complete, then next field   ↑↓ suggestion   ↵ launch   esc cancel",
        Field::Remember | Field::Questions => "tab next field   space tick   ↵ launch   esc cancel",
        Field::Subject | Field::Task | Field::Name => "tab next field   ↵ launch   esc cancel",
        _ => "tab next field   ←→ change   ↵ launch   esc cancel",
    };
    let of_the_subject = form.keys_of_the_subject(usize::from(inside.width.saturating_sub(4)));
    let of_the_subject = of_the_subject.filter(|_| !form.whole && !form.adds_path());
    let keys = of_the_subject.as_deref().unwrap_or(keys);
    for (y, (line, style)) in (inside.y..).zip(lines) {
        let (line, effect) = line.split_once(EFFECT).unwrap_or((&line, ""));
        put(
            buffer,
            inside.x + 2,
            y,
            inside.width.saturating_sub(4),
            line,
            style,
        );
        let start = u16::try_from(line.width()).unwrap_or(u16::MAX);
        let left = inside.width.saturating_sub(4).saturating_sub(start);
        let dim = fg(theme::DIM);
        put(
            buffer,
            (inside.x + 2).saturating_add(start),
            y,
            left,
            effect,
            dim,
        );
    }
    windows::foot(buffer, inside, keys);
}

/// Before what an answer does, which is dim.
const EFFECT: char = '\u{1}';

/// What is said of the subject, in the place of what will run.
fn subject(form: &Form, room: usize) -> Vec<(String, Style)> {
    let mut lines = vec![(String::new(), fg(theme::TEXT))];
    for (words, tone) in form.about_the_subject(room) {
        lines.push(match tone {
            Tone::Same => (words, bold(theme::MAUVE)),
            Tone::Doubt => (words, bold(theme::YELLOW)),
            Tone::Dim => (words, fg(theme::DIM)),
            Tone::Fact => (words, fg(theme::YELLOW)),
            Tone::Answer { chosen, effect } => {
                let style = if chosen {
                    bold(theme::LAVENDER)
                } else {
                    fg(theme::TEXT)
                };
                (format!("{words}{EFFECT}{effect}"), style)
            }
        });
    }
    lines
}

/// Each line cut at spaces to `room` columns; what follows the first line is
/// indented two columns past the line's own indentation.
fn wrapped(lines: Vec<(String, Style)>, room: usize) -> Vec<(String, Style)> {
    let mut out = Vec::new();
    for (line, style) in lines {
        if line.width() <= room || line.contains(EFFECT) {
            out.push((line, style));
            continue;
        }
        let indent = line.chars().take_while(|c| *c == ' ').count();
        let mut first = true;
        let mut current = " ".repeat(indent);
        let mut empty = true;
        for word in line.trim_start().split(' ') {
            if !empty && current.width() + 1 + word.width() > room {
                // It goes on: a command is copied in one piece.
                current.push(map::SPACE);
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

/// What the window makes.
fn title(kind: Kind) -> &'static str {
    match kind {
        Kind::Worker | Kind::Mission => "new mission",
        Kind::Lead => "new lead",
    }
}

/// What it costs and what it does, two lines at most.
fn about(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Worker => &["One agent does it all. No branch is shown until it writes something."],
        Kind::Mission => &[
            "The coordinator splits it, starts one agent per action and reports.",
            "Each agent spends your quota.",
        ],
        Kind::Lead => &[
            "Take a lead to ask rather than launch: \"fix the menu, then the refunds\".",
            "One lead is enough. You can launch missions yourself with or without it.",
        ],
    }
}

/// `value`, then the first of `said` that leaves the line whole in `room`.
fn with_words(value: &str, said: &[String], room: usize) -> String {
    let fits = |words: &&String| value.width() + 3 + words.width() + 16 <= room;
    let words = said.iter().filter(|words| !words.is_empty()).find(fits);
    words.map_or_else(|| value.to_owned(), |words| format!("{value}   {words}"))
}

/// What is said of the effort: the words that asked for it, what it costs.
fn effort_words(form: &Form) -> [String; 2] {
    if choice::EFFORTS[form.effort] != "max" {
        return [String::new(), String::new()];
    }
    let cost = "costs far more of your quota · ← high".to_owned();
    if form.measured {
        return [String::new(), cost];
    }
    let asked = choice::asked_for_depth(&form.task);
    [format!("{asked} · {cost}"), cost]
}

#[allow(clippy::too_many_lines)] // One field per arm, read from top to bottom.
fn body(
    form: &Form,
    setup: &Setup,
    room: usize,
    explained: bool,
    small: bool,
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
        let ends = text.char_indices().map(|(at, _)| &text[at..]);
        let tail = ends.into_iter().find(|tail| tail.width() <= width);
        let tail = tail.unwrap_or_default();
        let cursor = if form.current() == field { "▏" } else { "" };
        format!("{tail}{cursor}")
    };
    let under = form
        .under
        .checked_sub(1)
        .and_then(|at| form.unders().get(at).map(|u| u.1.clone()))
        .unwrap_or_else(|| "nobody".to_owned());
    let mut lines = Vec::new();
    for field in form.fields() {
        match field {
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
            Field::Name => {
                let proposed = !form.named && !form.name.is_empty();
                let said = if proposed { "from your words" } else { "" };
                let value = with_words(&typed(field, &form.name), &[said.to_owned()], room);
                lines.push(line(field, "name", value));
            }
            Field::Agents => {
                let (value, said) = if form.kind == Kind::Mission {
                    ("a coordinator", "it starts one agent per action")
                } else {
                    ("one", "or a coordinator that starts several")
                };
                let value = with_words(&pick(value), &[said.to_owned()], room);
                lines.push(line(field, "agents", value));
            }
            Field::Task => {
                let lead = form.kind == Kind::Lead;
                let label = if lead { "first task" } else { "what" };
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
            Field::Model => {
                let label = if form.kind == Kind::Mission {
                    "coordinator"
                } else {
                    "model"
                };
                let follows = form.follows_the_words() && !form.modelled;
                let proposed = form.choice_of_words().filter(|_| follows);
                let asked = !form.task.trim().is_empty() || form.kind == Kind::Mission;
                let why = proposed.filter(|_| asked).map(|c| choice::why(&c));
                let model = pick(form.models.get(form.model).map_or("default", |m| m));
                // The reason, and the one key that keeps the person's own.
                let said = match (&why, form.own) {
                    (Some(why), _) => vec![format!("{why} · d keeps your own"), why.clone()],
                    (None, true) => vec![
                        "your own, as you asked · d follows the task again".to_owned(),
                        "your own · d follows the task".to_owned(),
                    ],
                    (None, false) => Vec::new(),
                };
                let value = with_words(&model, &said, room);
                lines.push(line(field, label, value));
            }
            Field::Effort => {
                let effort = pick(choice::EFFORTS[form.effort]);
                let value = with_words(&effort, &effort_words(form), room);
                lines.push(line(field, "effort", value));
            }
            Field::WorkerModel => {
                lines.push(line(
                    field,
                    "its agents",
                    pick(form.worker_models()[form.worker_model]),
                ));
            }
            Field::Questions => {
                let tick = if form.questions { "x" } else { " " };
                let said = [
                    "for a vague task: it asks you its questions, each with an advised answer, \
                     then works"
                        .to_owned(),
                    "it asks its questions first, each with an advised answer".to_owned(),
                    "it asks you first, with advised answers".to_owned(),
                    "it asks before it works".to_owned(),
                ];
                let value = with_words(&format!("[{tick}] first"), &said, room);
                lines.push(line(field, "questions", value));
            }
            // Below, in the place of what will run.
            Field::Subject => {}
            Field::WorkerEffort => {
                lines.push(line(
                    field,
                    "their effort",
                    pick(form.worker_efforts()[form.worker_effort]),
                ));
            }
        }
    }
    // What volee says of this launch, each line with its reason: an advice,
    // never a refusal, and nothing where the person said "never".
    for advice in form.advice() {
        lines.push((format!("  ! {}", advice.line()), fg(theme::YELLOW)));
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
            lines.extend(
                about(form.kind)
                    .iter()
                    .map(|l| ((*l).to_owned(), fg(theme::DIM))),
            );
        }
    }
    if form.found().is_some() {
        lines.extend(subject(form, room));
    }
    if !form.hides_the_command() {
        lines.extend(will_run(form, setup, room, small));
    }
    if form.subject.held {
        let asks = "Looking whether an open mission has this subject…".to_owned();
        lines.push((asks, fg(theme::DIM)));
    }
    if let Some(why) = &form.refused {
        lines.extend(why.lines().map(|line| (line.to_owned(), fg(theme::RED))));
    }
    lines
}

/// Where it will run and the command, so that the person sees both before.
fn will_run(form: &Form, setup: &Setup, room: usize, small: bool) -> Vec<(String, Style)> {
    let mut lines = vec![(String::new(), fg(theme::TEXT))];
    let planned = planned(form, setup);
    // The person's own instructions this launch reads: names and sizes.
    let own = super::whole_brief(&form.request(), setup).map(|(own, _)| own);
    if let Ok(own) = own
        && !own.is_empty()
    {
        let own = format!("YOURS     your instructions first: {}", own.join(", "));
        lines.push((own, fg(theme::DIM)));
    }
    let shown = planned.map(|plan| plan.shown().replacen(" -", " --bg -", 1));
    if small {
        let run = shown.unwrap_or_else(|why| format!("({why})"));
        let width = room.saturating_sub(10).max(1);
        lines.extend(
            wrap_command(&run, width, 1)
                .into_iter()
                .map(|line| (format!("WILL RUN  {line}"), fg(theme::DIM))),
        );
        lines.push((format!("          {WHOLE}"), fg(theme::DIM)));
        return lines;
    }
    lines.push((
        "WILL RUN  opens here, in volee: a Claude background session".to_owned(),
        bold(theme::MAUVE),
    ));
    match shown {
        Ok(command) => {
            let width = room.saturating_sub(2).max(1);
            let command = wrap_command(&command, width, 3).into_iter();
            lines.extend(command.map(|line| (format!("  {line}"), fg(theme::DIM))));
            lines.push((format!("  {WHOLE}"), fg(theme::DIM)));
        }
        Err(why) => lines.push((format!("  ({why})"), fg(theme::DIM))),
    }
    lines
}

/// The key that shows all of it: no field takes it.
const WHOLE: &str = "ctrl+o the whole command";

/// All that will run, each word whole.
fn whole(form: &Form, setup: &Setup, room: usize) -> Vec<(String, Style)> {
    let mut lines = vec![
        (
            "WILL RUN  opens here, in volee: a Claude background session".to_owned(),
            bold(theme::MAUVE),
        ),
        (String::new(), fg(theme::TEXT)),
    ];
    match planned(form, setup) {
        Ok(plan) => {
            let words = plan.argv.iter().map(|word| volee_mux::shell::quote(word));
            let command: Vec<String> = words.collect();
            let command = command.join(" ").replacen(" -", " --bg -", 1);
            let command = wrap_command(&command, room.max(1), usize::MAX);
            lines.extend(command.into_iter().map(|line| (line, fg(theme::TEXT))));
        }
        Err(why) => lines.push((format!("({why})"), fg(theme::DIM))),
    }
    lines
}

/// The launch as it would be now.
fn planned(form: &Form, setup: &Setup) -> Result<super::Plan, String> {
    // Nothing is refused while a field is only empty: the command is shown
    // with a stand-in, and a refusal is said only for a name that was typed.
    let mut request = form.request();
    if request.name.is_empty() {
        "name".clone_into(&mut request.name);
    }
    if request.task.trim().is_empty() {
        "…".clone_into(&mut request.task);
    }
    plan(&request, setup, "…", Where::Background)
}

/// `command` cut between its words into at most `lines` lines of `width`
/// columns; a word wider than a line is cut, and what does not fit ends in `…`.
fn wrap_command(command: &str, width: usize, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in command.split(' ') {
        let mut word = word.to_owned();
        loop {
            let used = current.width();
            let len = word.width();
            let gap = usize::from(used > 0);
            if used + gap + len <= width {
                if gap == 1 {
                    current.push(' ');
                }
                current.push_str(&word);
                break;
            }
            if used > 0 {
                current.push(map::SPACE);
                out.push(std::mem::take(&mut current));
            } else {
                // A word wider than a line.
                let (head, rest) = windows::split_columns(&word, width);
                out.push(format!("{head}{}", map::CUT));
                word = rest.to_owned();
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
            let last_words = map::unmarked(last).0;
            *last = format!("{}…", windows::split_columns(last_words, keep).0);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_of_two_columns_takes_two() {
        let lines = wrap_command("claude 日本語日本語 now", 8, 9);
        assert!(lines.iter().all(|line| line.width() <= 8), "{lines:?}");
        let whole: String = lines.iter().map(|line| map::unmarked(line).0).collect();
        assert_eq!(whole.replace(' ', ""), "claude日本語日本語now");
        let cut = wrap_command("日本語 日本語", 6, 1);
        assert_eq!(cut, ["日本…"]);
        let lines = wrapped(vec![("  日本語 日本語".to_owned(), Style::new())], 10);
        assert!(
            lines.iter().all(|(line, _)| line.width() <= 10),
            "{lines:?}"
        );
        assert_eq!(lines.len(), 2);
    }
}
