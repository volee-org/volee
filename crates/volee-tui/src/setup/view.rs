//! The setup as drawn: one window over the body, its keys on its last line,
//! whatever else does not fit.

use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr as _;
use volee_config::{starting_config, with_tilde};
use volee_setup::{Detection, Multiplexer};

use super::{Item, Prompt, Step, Task, Wizard};
use crate::draw::{Frame, boxed, put, windows};
use crate::theme::settings::FILE;
use crate::theme::{self, Look, bold, fg};

type Lines = Vec<(String, Style)>;

/// What the drawing needs besides the setup itself.
pub(crate) struct Context<'a> {
    pub(crate) home: &'a Path,
    pub(crate) command: &'a str,
    /// The themes and the one on screen.
    pub(crate) look: &'a Look,
}

/// The width of the sample of a theme, at the right of the list.
const SAMPLE_WIDTH: u16 = 34;

/// Where the sample starts in a window of `width` columns; `None` when the
/// window has no room for it.
fn sample_from(width: u16) -> Option<u16> {
    let from = width.saturating_sub(SAMPLE_WIDTH + 2).min(52);
    (from >= 38).then_some(from)
}

/// The themes, the one on screen marked.
fn themes(wizard: &Wizard, context: &Context<'_>, names: usize) -> (Lines, usize) {
    let mut lines = Lines::new();
    let mut cursor = 0;
    blank(&mut lines);
    let at = wizard.theme.as_ref().map_or(0, |step| step.at);
    for row in theme::rows(&context.look.themes()) {
        let selected = row.index == Some(at);
        let pointer = if selected { "▸" } else { " " };
        let style = if selected {
            cursor = lines.len();
            bold(theme::LAVENDER)
        } else if !row.available {
            fg(theme::DIM)
        } else {
            fg(theme::TEXT)
        };
        // The sample is at the right of the longest names.
        lines.push((
            format!("{pointer} {}", crate::draw::fit(&row.text, names)),
            style,
        ));
    }
    blank(&mut lines);
    dim(
        &mut lines,
        format!("background: {}", context.look.background_words()),
    );
    dim(
        &mut lines,
        format!(
            "Change it at any time with {}.",
            crate::leader::sequence(crate::leader::Act::Theme)
        ),
    );
    (lines, cursor)
}

/// What the colors say, as the views use them.
fn sample() -> Lines {
    vec![
        ("◆ checkout          mission".to_owned(), fg(theme::MAUVE)),
        (
            "◉ api-orders           permission".to_owned(),
            fg(theme::RED),
        ),
        ("● web-checkout         working".to_owned(), fg(theme::BLUE)),
        (
            "✓ docs-api             finished".to_owned(),
            fg(theme::GREEN),
        ),
        ("○ try-ratatui          idle".to_owned(), fg(theme::DIM)),
        ("! a warning".to_owned(), fg(theme::PEACH)),
        ("y yes   any other key no".to_owned(), bold(theme::YELLOW)),
    ]
}

/// The `config.lua` that would be written: nothing in it but where to start.
pub(crate) fn config_text(home: &Path, command: &str) -> String {
    starting_config(&[], home, true, command)
}

fn blank(lines: &mut Lines) {
    lines.push((String::new(), fg(theme::TEXT)));
}

fn text(lines: &mut Lines, line: impl Into<String>) {
    lines.push((line.into(), fg(theme::TEXT)));
}

fn dim(lines: &mut Lines, line: impl Into<String>) {
    lines.push((line.into(), fg(theme::DIM)));
}

fn head(lines: &mut Lines, line: impl Into<String>) {
    lines.push((line.into(), bold(theme::MAUVE)));
}

fn tilde(path: &Path, context: &Context<'_>) -> String {
    with_tilde(path, context.home)
}

/// `name` padded or cut to `width` columns.
fn column(name: &str, width: usize) -> String {
    let fitted = crate::draw::fit(name, width.saturating_sub(1));
    format!("{fitted:<width$}")
}

/// A path in `width` columns: what is cut is its start, the end names it.
fn path_column(path: &str, width: usize) -> String {
    let room = width.saturating_sub(1);
    let mut shown = path.to_owned();
    let mut rest = path;
    while shown.width() > room
        && let Some((_, after)) = rest.split_once('/')
    {
        rest = after;
        shown = format!("…/{rest}");
    }
    column(&shown, width)
}

/// `a`, `a and b`, `a, b and c`.
fn list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Draws the setup over `body`.
pub(crate) fn draw(wizard: &Wizard, context: &Context<'_>, buffer: &mut Buffer, body: Rect) {
    // The whole height of the body: the proposal needs every line of it.
    let width = 96.min(body.width.saturating_sub(4));
    let at = Rect::new(
        body.x + (body.width - width) / 2,
        body.y,
        width,
        body.height,
    );
    for y in at.y..at.bottom() {
        for x in at.x..at.right() {
            buffer[(x, y)].reset();
        }
    }
    let (title, lines, cursor, keys) = content(
        wizard,
        context,
        (
            usize::from(at.width.saturating_sub(4)),
            usize::from(at.height.saturating_sub(4)),
        ),
    );
    // A sentence is wrapped at the window's width, never cut in a word.
    let (lines, cursor) = wrap_lines(lines, cursor, usize::from(at.width.saturating_sub(4)));
    let inside = boxed(buffer, at, title, Frame::Focused);
    if inside.height < 3 {
        return;
    }
    // Nor what is said above the keys: its end is often what to do.
    let (keys, _) = wrap_lines(
        footer(wizard, keys),
        0,
        usize::from(at.width.saturating_sub(4)),
    );
    let room = usize::from(inside.height).saturating_sub(keys.len() + 1);
    // The line the arrows are on stays visible.
    let skip = (cursor + 3)
        .saturating_sub(room)
        .min(lines.len().saturating_sub(room));
    let mut shown: Lines = lines.iter().skip(skip).take(room).cloned().collect();
    // Said, not cut: what is out of sight, and which way.
    if lines.len() > skip + room
        && let Some(last) = shown.last_mut()
    {
        *last = (
            format!("  ↓ {} more below", lines.len() - skip - room + 1),
            fg(theme::DIM),
        );
    }
    if skip > 0
        && let Some(first) = shown.first_mut()
    {
        *first = (format!("  ↑ {} more above", skip + 1), fg(theme::DIM));
    }
    write(buffer, inside, inside.y, &shown);
    if wizard.step == Step::Language {
        quiet_hint(buffer, inside);
    }
    let at = inside
        .bottom()
        .saturating_sub(u16::try_from(keys.len()).unwrap_or(1));
    write(buffer, inside, at, &keys);
    if wizard.step == Step::Theme
        && let Some(from) = sample_from(inside.width)
    {
        let x = inside.x + from;
        // `write` keeps two columns of margin on each side: the text gets the
        // whole of SAMPLE_WIDTH.
        let area = Rect::new(x - 2, inside.y + 1, SAMPLE_WIDTH + 4, inside.height - 1);
        write(buffer, area, area.y, &sample());
    }
    if let Some(Prompt::Whole(whole)) = &wizard.prompt {
        let mut lines: Lines = whole.iter().map(|l| (l.clone(), fg(theme::TEXT))).collect();
        // The frame, a line of the screen on each side, the keys and the `…`.
        let room = usize::from(body.height.saturating_sub(6));
        if lines.len() > room {
            lines.truncate(room);
            lines.push(("…".to_owned(), fg(theme::DIM)));
        }
        let rows = u16::try_from(lines.len() + 2).unwrap_or(u16::MAX);
        let inside = windows::window(buffer, body, 90, rows, "the whole file");
        write(buffer, inside, inside.y, &lines);
        // No key stands out: any of them will do.
        let last = inside.bottom().saturating_sub(1);
        let wide = inside.width.saturating_sub(4);
        put(
            buffer,
            inside.x + 2,
            last,
            wide,
            "any key closes",
            fg(theme::DIM),
        );
    }
}

/// The hint beside the field of the language is grey, as in the window asked
/// once: a line has one style here, and the field is bright.
fn quiet_hint(buffer: &mut Buffer, inside: Rect) {
    let hint = crate::language::HINT;
    let wide = u16::try_from(hint.chars().count()).unwrap_or(u16::MAX);
    for y in inside.y..inside.bottom() {
        let row: String = (inside.x..inside.right())
            .map(|x| buffer[(x, y)].symbol().to_owned())
            .collect();
        let Some(byte) = row.find(hint) else { continue };
        let from = inside.x + u16::try_from(row[..byte].chars().count()).unwrap_or(0);
        for x in from..(from + wide).min(inside.right()) {
            let cell = &mut buffer[(x, y)];
            cell.set_style(fg(theme::DIM));
            cell.modifier.remove(ratatui::style::Modifier::BOLD);
        }
        return;
    }
}

/// Wraps the lines of prose that are wider than `wide`, on word boundaries and
/// with their own indentation; lines laid out in columns are left alone.
/// Returns the lines and where the line that was `cursor` is now.
fn wrap_lines(lines: Lines, cursor: usize, wide: usize) -> (Lines, usize) {
    use unicode_width::UnicodeWidthStr;
    let mut out = Lines::new();
    let mut at = 0;
    for (index, (line, style)) in lines.into_iter().enumerate() {
        if index == cursor {
            at = out.len();
        }
        let indent = line.len() - line.trim_start().len();
        let columns = line.trim_start().contains("  ");
        if line.width() <= wide.saturating_sub(2) || wide < indent + 12 {
            out.push((line, style));
            continue;
        }
        if columns {
            // `label   value`: the value wraps under itself; anything with more
            // than two columns is left alone.
            let body = line.trim_start();
            let gap = body.find("  ").unwrap_or(0);
            let value_at = indent + gap + body[gap..].len() - body[gap..].trim_start().len();
            let value = &line[value_at..];
            if value.contains("  ") || value_at > 24 || wide < value_at + 16 {
                out.push((line, style));
                continue;
            }
            let room = wide.saturating_sub(2 + value_at);
            let mut current = String::new();
            let mut first = true;
            let mut push = |current: &mut String, first: &mut bool| {
                let lead = if *first {
                    line[..value_at].to_owned()
                } else {
                    " ".repeat(value_at)
                };
                out.push((format!("{lead}{current}"), style));
                current.clear();
                *first = false;
            };
            for word in value.split_whitespace() {
                if !current.is_empty() && current.width() + 1 + word.width() > room {
                    push(&mut current, &mut first);
                }
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(word);
            }
            if !current.is_empty() {
                push(&mut current, &mut first);
            }
            continue;
        }
        let pad = " ".repeat(indent);
        let room = wide.saturating_sub(2 + indent);
        let mut current = String::new();
        for word in line.split_whitespace() {
            if !current.is_empty() && current.width() + 1 + word.width() > room {
                out.push((format!("{pad}{current}"), style));
                current.clear();
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        if !current.is_empty() {
            out.push((format!("{pad}{current}"), style));
        }
    }
    (out, at)
}

fn write(buffer: &mut Buffer, inside: Rect, from: u16, lines: &Lines) {
    for (index, (line, style)) in lines.iter().enumerate() {
        let y = from.saturating_add(u16::try_from(index).unwrap_or(u16::MAX));
        if y >= inside.bottom() {
            return;
        }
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

/// The last lines of the window: the keys, or the question `y` answers.
fn footer(wizard: &Wizard, keys: Lines) -> Lines {
    let question = |mut lines: Lines| {
        lines.push(("y yes   any other key no".to_owned(), bold(theme::YELLOW)));
        lines
    };
    match &wizard.prompt {
        Some(Prompt::Write) => {
            let count = wizard.tasks().len();
            let count = format!("Write {count} {}?", plural(count, "change", "changes"));
            let mut lines = vec![(count, bold(theme::YELLOW))];
            // The files, by name: what is asked is what gets written.
            for task in wizard.tasks() {
                let file = match task {
                    Task::Config => "config.lua: a new file, for you to fill",
                    Task::Review(false) => "settings.json: no automatic review",
                    Task::Review(true) => "settings.json: the automatic review",
                    Task::Practice(position) => {
                        let line = format!("  {}", super::practice::file_line(position));
                        lines.push((line, fg(theme::DIM)));
                        continue;
                    }
                    Task::Language(kept) => {
                        let line = format!("  {}", super::language::file_line(kept.as_deref()));
                        lines.push((line, fg(theme::DIM)));
                        continue;
                    }
                    Task::Agents => "~/.claude/settings.json: volee's own hooks, nothing else",
                    Task::Theme(_) => "tui.json: the colors",
                    Task::Lazygit => "tui.json: the diff offered first",
                    _ => continue,
                };
                lines.push((format!("  {file}"), fg(theme::DIM)));
            }
            question(lines)
        }
        Some(Prompt::Add { name, .. }) => question(vec![(
            format!("List {name}? Only its name and path are written."),
            bold(theme::YELLOW),
        )]),
        Some(Prompt::Forget(name)) => question(vec![(
            format!("Forget {name}? The repository itself is not touched."),
            bold(theme::YELLOW),
        )]),
        Some(Prompt::Connect) => question(vec![(
            "Connect volee to the AIs found, in their own settings?".to_owned(),
            bold(theme::YELLOW),
        )]),
        _ => match &wizard.note {
            Some(note) => {
                let mut lines = vec![(note.clone(), fg(theme::YELLOW))];
                lines.extend(keys);
                lines
            }
            None => keys,
        },
    }
}

fn plural<'a>(count: usize, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 { one } else { many }
}

/// The title, the lines, the line of the cursor and the keys of a step.
#[allow(clippy::too_many_lines)] // one arm per step
fn content(
    wizard: &Wizard,
    context: &Context<'_>,
    (wide, room): (usize, usize),
) -> (&'static str, Lines, usize, Lines) {
    let mut keys = Lines::new();
    let Some(found) = &wizard.found else {
        let mut lines = Lines::new();
        blank(&mut lines);
        text(&mut lines, "Looking at this machine, read only…");
        dim(&mut keys, "esc skip   q quit");
        return ("welcome to volee", lines, 0, keys);
    };
    match wizard.step {
        Step::Looking | Step::Found => {
            dim(&mut keys, "↵ colors   c check again   D demo   esc skip");
            (
                "welcome to volee · what it found",
                found_lines(found, wizard, context),
                0,
                keys,
            )
        }
        Step::Theme => {
            let width = u16::try_from(wide + 2).unwrap_or(u16::MAX);
            let names = sample_from(width).map_or(wide, |from| usize::from(from) - 6);
            let (lines, cursor) = themes(wizard, context, names);
            dim(
                &mut keys,
                "↑↓ look   ↵ keep   b background   ← back   esc skip",
            );
            ("the colors of volee", lines, cursor, keys)
        }
        Step::Language => {
            let (lines, cursor) = super::language::lines(wizard, (wide, room));
            keys.push((super::language::keys(wizard), fg(theme::DIM)));
            ("the language of the AI · asked first", lines, cursor, keys)
        }
        Step::Practice => {
            let (lines, cursor) = super::practice::lines(wizard, (wide, room));
            dim(&mut keys, "↑↓ choose   ↵ keep   ← back   esc skip");
            ("good practice · asked once", lines, cursor, keys)
        }
        Step::Choices => {
            let (lines, cursor) = choices(wizard, found, context);
            dim(
                &mut keys,
                "space take/leave   o the files   ↵ write ticked   ← back   esc none",
            );
            (
                "your choices · space takes or leaves a line",
                lines,
                cursor,
                keys,
            )
        }
        Step::Ai => {
            let (lines, cursor) = ais(wizard);
            dim(
                &mut keys,
                if wizard.refused {
                    "↵ start it again   t open Claude Code there   m by hand   c check again   esc skip"
                } else {
                    "↑↓ choose   ↵ open its session   m by hand   c check again   esc skip"
                },
            );
            ("choose your AI", lines, cursor, keys)
        }
        Step::Following => {
            dim(
                &mut keys,
                if wizard.reopen.is_some() {
                    "↵ back into the session   n show the result now   esc close, the session goes on"
                } else {
                    "↵ show the result now   esc close, the session goes on"
                },
            );
            ("your AI is working", following(wizard), 0, keys)
        }
        Step::Projects => {
            let (lines, cursor) = projects(wizard, context);
            dim(
                &mut keys,
                "space take/leave   Z ignore   ↵ validate   ← back   esc skip",
            );
            (
                "your projects · space takes or leaves one",
                lines,
                cursor,
                keys,
            )
        }
        Step::Sessions => {
            let (lines, cursor) = sessions(wizard, context, wide);
            dim(
                &mut keys,
                "space take/leave   ←/→ role   tab mission   e name   m model   ↵ apply all   esc skip",
            );
            (
                "your sessions · what is known, what the AI proposes",
                lines,
                cursor,
                keys,
            )
        }
        Step::Done => {
            dim(&mut keys, "↵ go to volee");
            ("you're set", done(wizard, found, context), 0, keys)
        }
        Step::Known => {
            let (lines, cursor) = known(wizard, found, context);
            dim(
                &mut keys,
                "space list a seen project   x forget   g connect the AIs   s choose an AI",
            );
            dim(
                &mut keys,
                "c check again                          esc close",
            );
            ("setup · projects", lines, cursor, keys)
        }
    }
}

fn mark(found: bool) -> &'static str {
    if found { "✓" } else { "○" }
}

fn fact(lines: &mut Lines, sign: &str, label: &str, value: &str) {
    let color = match sign {
        "✓" => theme::TEXT,
        "✗" => theme::RED,
        _ => theme::DIM,
    };
    lines.push((format!("{sign} {label:<16}{value}"), fg(color)));
}

fn multiplexer_line(multiplexers: &[Multiplexer]) -> (bool, String) {
    let parts: Vec<String> = multiplexers
        .iter()
        .filter(|m| m.runs_in || m.installed)
        .map(|m| {
            if m.runs_in {
                format!("{} (volee runs in it)", m.name)
            } else {
                format!("{} installed", m.name)
            }
        })
        .collect();
    if parts.is_empty() {
        (
            false,
            "none: agents volee starts run in the background".to_owned(),
        )
    } else {
        (true, parts.join(" · "))
    }
}

/// What an AI is to volee, in a few words.
fn ai_words(ai: &volee_setup::Ai) -> String {
    let mut parts = Vec::new();
    if ai.usable {
        parts.push("volee works with it".to_owned());
    } else if let Some(why) = &ai.why_not {
        parts.push(why.clone());
    }
    if ai.projects > 0 {
        parts.push(format!(
            "its marks in {} {}",
            ai.projects,
            plural(ai.projects, "project", "projects")
        ));
    }
    if ai.history > 0 {
        parts.push(format!(
            "worked in {} {}",
            ai.history,
            plural(ai.history, "place", "places")
        ));
    }
    parts.join(" · ")
}

fn found_lines(found: &Detection, wizard: &Wizard, context: &Context<'_>) -> Lines {
    let mut lines = Lines::new();
    text(
        &mut lines,
        "volee is the control tower for your coding agents: a coding agent orchestrator for your terminal that shows who needs you.",
    );
    blank(&mut lines);
    text(
        &mut lines,
        "Connected to your agents, it lets you answer their permissions and questions from here, and shows you finished work with its diff, a review and the merge.",
    );
    blank(&mut lines);
    dim(
        &mut lines,
        "It looked at this machine, read only. No AI was used.",
    );
    blank(&mut lines);
    let claude = &found.claude;
    match &claude.version {
        Some(version) if claude.supported => {
            let mode = match claude.permission_mode.as_deref() {
                Some(mode @ "auto") => {
                    format!(" · permission mode {mode}: few permission requests")
                }
                Some(mode) => format!(" · permission mode {mode}"),
                None => String::new(),
            };
            fact(&mut lines, "✓", "Claude Code", &format!("{version}{mode}"));
        }
        Some(version) => fact(
            &mut lines,
            "✗",
            "Claude Code",
            &format!("{version}: {} or later is needed", claude.minimum),
        ),
        None => fact(&mut lines, "✗", "Claude Code", &claude.how),
    }
    for ai in found.ais.iter().filter(|ai| ai.id != "claude") {
        fact(&mut lines, mark(ai.usable), ai.name, &ai_words(ai));
    }
    let (some, multiplexers) = multiplexer_line(&found.multiplexers);
    fact(&mut lines, mark(some), "multiplexer", &multiplexers);
    let present: Vec<&str> = found
        .tools
        .iter()
        .filter(|t| t.found && t.name != "lazygit")
        .map(|t| t.name.as_str())
        .collect();
    if !present.is_empty() {
        fact(&mut lines, "✓", &present.join(", "), "ok");
    }
    if found.tools.iter().any(|t| t.found && t.name == "lazygit") {
        fact(
            &mut lines,
            "✓",
            "lazygit",
            "d can open it, beside volee's own diff",
        );
    }
    for tool in found.tools.iter().filter(|t| !t.found) {
        let without = match tool.name.as_str() {
            "gh" => "not found: no pull requests or checks on screen (optional)",
            "delta" => "not found: diffs are shown plain (optional)",
            _ => "not found: volee reads diffs and merges with it",
        };
        fact(&mut lines, "○", &tool.name, without);
    }
    let seen = wizard.candidates().len();
    let listed = wizard.known().len();
    let projects = match (seen, listed) {
        (0, 0) => "none yet".to_owned(),
        (n, 0) => format!("{n} where an AI left its marks or worked"),
        (0, n) => format!("{n} listed"),
        (n, l) => format!("{l} listed, {n} more where an AI left its marks or worked"),
    };
    fact(&mut lines, mark(seen + listed > 0), "projects", &projects);
    if found.configuration.exists {
        fact(
            &mut lines,
            "✓",
            "configuration",
            &tilde(Path::new(&found.configuration.file), context),
        );
    }
    for problem in &found.problems {
        fact(&mut lines, "✗", "not read", problem);
    }
    lines
}

fn checkbox(ticked: bool) -> &'static str {
    if ticked { "[x]" } else { "[ ]" }
}

/// The names of the AIs volee would connect to.
fn connect_names(wizard: &Wizard) -> String {
    let names: Vec<&str> = match &wizard.agents {
        Ok(links) if !links.is_empty() => links
            .iter()
            .filter(|link| !link.connected)
            .map(|link| link.name.as_str())
            .collect(),
        _ => wizard
            .ais()
            .iter()
            .filter(|ai| ai.usable)
            .map(|ai| ai.name)
            .collect(),
    };
    list(&names)
}

fn choices(wizard: &Wizard, found: &Detection, context: &Context<'_>) -> (Lines, usize) {
    let mut lines = Lines::new();
    let mut cursor = 0;
    blank(&mut lines);
    for (row, (item, ticked)) in wizard.items.iter().enumerate() {
        let selected = row == wizard.cursor;
        if selected {
            cursor = lines.len();
        }
        let pointer = if selected { "▸" } else { " " };
        let style = if selected {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        let (what, more) = match item {
            Item::Agents => (
                format!("connect volee to {}", connect_names(wizard)),
                "volee sees when a session waits for you, and you answer from here",
            ),
            Item::Review => (
                "review every finished work with Claude (haiku, uses your quota)".to_owned(),
                "off: you ask for a review on a finished work when you want one",
            ),
            Item::Lazygit => (
                "lazygit is here: offer it first when you press d on a change".to_owned(),
                "off: volee's own diff first. d asks each time, and remembers the last one",
            ),
            Item::Theme => (
                format!(
                    "colors {}",
                    wizard
                        .chosen_theme()
                        .and_then(|c| c.theme.clone())
                        .unwrap_or_default()
                ),
                "kept in tui.json beside config.lua; T changes it at any time",
            ),
        };
        lines.push((format!("{pointer} {} {what}", checkbox(*ticked)), style));
        dim(&mut lines, format!("        {more}"));
    }
    if let Err(why) = &wizard.agents {
        blank(&mut lines);
        lines.push((
            format!("! volee could not read whether it is connected: {why}"),
            fg(theme::PEACH),
        ));
    } else if !wizard.to_connect() && found.ais.iter().any(|ai| ai.usable) {
        blank(&mut lines);
        dim(
            &mut lines,
            "✓ volee is connected to the AIs it works with already",
        );
    }
    blank(&mut lines);
    if !found.configuration.exists {
        let file = tilde(Path::new(&found.configuration.file), context);
        text(&mut lines, format!("{file}  new file, for you to fill"));
    }
    if let Some(review) = wizard.review_is_written() {
        let at = review.lines.first();
        let at = at.map_or_else(String::new, |line| format!(", line {}", line.number));
        text(
            &mut lines,
            format!(
                "config.lua says {} = {}{at}: kept. The settings (,) change it later",
                review.key,
                review.on()
            ),
        );
    }
    dim(
        &mut lines,
        "Nothing else is touched. Your projects, branches and code stay as they are.",
    );
    (lines, cursor)
}

fn ais(wizard: &Wizard) -> (Lines, usize) {
    let mut lines = Lines::new();
    let mut cursor = 0;
    for line in wizard
        .wrote
        .iter()
        .filter_map(|(task, outcome)| match (task, outcome) {
            (_, Err(why)) => Some((format!("✗ {why}"), fg(theme::RED))),
            (Task::Config, Ok(())) => Some(("✓ config.lua written".to_owned(), fg(theme::DIM))),
            (Task::Review(on), Ok(())) => {
                let how = if *on { "on" } else { "off" };
                Some((format!("✓ automatic review: {how}"), fg(theme::DIM)))
            }
            (Task::Practice(position), Ok(())) => Some((
                format!("✓ good practice: {}", position.says()),
                fg(theme::DIM),
            )),
            (Task::Language(kept), Ok(())) => Some(super::language::wrote(kept.as_deref())),
            (Task::Agents, Ok(())) => Some(("✓ volee is connected".to_owned(), fg(theme::DIM))),
            (Task::Lazygit, Ok(())) => {
                Some(("✓ lazygit is offered first".to_owned(), fg(theme::DIM)))
            }
            (Task::Theme(_), Ok(())) => Some(("✓ colors kept".to_owned(), fg(theme::DIM))),
            (Task::Project { .. } | Task::Ignore { .. } | Task::Roles(_), Ok(())) => None,
        })
    {
        lines.push(line);
    }
    blank(&mut lines);
    text(
        &mut lines,
        "An AI can look at your disk with you and list your projects in volee.",
    );
    text(
        &mut lines,
        "It asks when it is not sure, and proposes: nothing is written until you press Enter.",
    );
    blank(&mut lines);
    head(&mut lines, "THE AIS OF THIS MACHINE");
    for (row, ai) in wizard.ais().iter().enumerate() {
        let selected = row == wizard.cursor;
        if selected {
            cursor = lines.len();
        }
        let pointer = if selected { "▸" } else { " " };
        let style = if selected {
            bold(theme::LAVENDER)
        } else if ai.usable {
            fg(theme::TEXT)
        } else {
            fg(theme::DIM)
        };
        lines.push((
            format!(
                "{pointer} {} {}{}",
                mark(ai.usable),
                column(ai.name, 14),
                ai_words(ai)
            ),
            style,
        ));
    }
    blank(&mut lines);
    text(
        &mut lines,
        "↵ opens a session here, in volee. It lists your folders and reads only",
    );
    text(
        &mut lines,
        "the files that describe a project (README, CLAUDE.md, package.json...).",
    );
    text(
        &mut lines,
        "volee refuses the rest with a hook, whatever your own settings allow.",
    );
    text(
        &mut lines,
        "It does see the names of your files, and reads those files whole.",
    );
    text(
        &mut lines,
        "Settings imposed by an organisation can turn hooks off.",
    );
    text(
        &mut lines,
        "m does this step by hand, with no AI. The session has no tool to edit",
    );
    text(
        &mut lines,
        "files; Claude Code asks before a command, unless your settings allow",
    );
    text(
        &mut lines,
        "it. volee follows the session here. It uses your account's quota.",
    );
    text(
        &mut lines,
        "It starts in an empty folder of volee's own: Claude Code asks once if you trust it.",
    );
    dim(&mut lines, "m  no AI: tick the projects yourself");
    (lines, cursor)
}

fn following(wizard: &Wizard) -> Lines {
    let mut lines = Lines::new();
    blank(&mut lines);
    for line in &wizard.told {
        text(&mut lines, line.clone());
    }
    blank(&mut lines);
    let state = match wizard.session {
        Some("working") => "working",
        Some("waits for you") => "waits for you: ↵ opens it here",
        Some("idle") => "idle",
        Some(_) => "ended",
        None if wizard.seen_session => "ended",
        None if wizard.unlisted_looks >= 3 => "running: Claude Code does not list it yet",
        None => "starting",
    };
    head(&mut lines, "THE SESSION");
    text(&mut lines, format!("  {state}"));
    blank(&mut lines);
    head(&mut lines, "PROJECTS LISTED SO FAR");
    if wizard.listed.is_empty() {
        dim(&mut lines, "  none yet");
    }
    for (name, _) in wizard.listed.iter().take(8) {
        text(&mut lines, format!("  {name}"));
    }
    if wizard.listed.len() > 8 {
        dim(
            &mut lines,
            format!("  and {} more", wizard.listed.len() - 8),
        );
    }
    blank(&mut lines);
    dim(
        &mut lines,
        "The session hands over the whole list at once; nothing is written until you validate it.",
    );
    dim(
        &mut lines,
        "When it ends, volee shows the list here: one line per project, one Enter.",
    );
    if wizard.reopen.is_some() {
        dim(
            &mut lines,
            "↵ goes back into the session, i writes there; ctrl+q twice comes back here.",
        );
    }
    lines
}

/// What an ignored line says when the folder holds other projects: the
/// ignore covers all of them. A repository with nothing under it says nothing.
fn covers(wizard: &Wizard, repository: &volee_setup::Repository) -> Option<String> {
    if !wizard.is_ignored(repository) {
        return None;
    }
    let below = wizard.known_under(&repository.path);
    (below > 0).then(|| {
        format!(
            "{}/ and every project under it ({below} known)",
            repository.name
        )
    })
}

fn projects(wizard: &Wizard, context: &Context<'_>) -> (Lines, usize) {
    let mut lines = Lines::new();
    let mut cursor = 0;
    blank(&mut lines);
    let candidates = wizard.candidates();
    if candidates.is_empty() {
        dim(
            &mut lines,
            "No project seen: no repository holds the mark of an AI, and none has a session.",
        );
        dim(
            &mut lines,
            format!(
                "List one from a shell: {} repos add <path>",
                context.command
            ),
        );
    }
    for (row, repository) in candidates.iter().enumerate() {
        let selected = row == wizard.cursor;
        if selected {
            cursor = lines.len();
        }
        let pointer = if selected { "▸" } else { " " };
        let style = if selected {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        lines.push((
            format!(
                "{pointer} {} {}{}{}",
                if wizard.is_ignored(repository) {
                    "[✗]"
                } else {
                    checkbox(wizard.ticked(repository))
                },
                column(&repository.name, 14),
                path_column(&tilde(&repository.path, context), 34),
                repository.seen.last().map_or("", String::as_str)
            ),
            style,
        ));
        if let Some(says) = covers(wizard, repository) {
            lines.push((format!("      {says}"), fg(theme::DIM)));
        }
    }
    blank(&mut lines);
    if candidates.is_empty() {
        dim(&mut lines, "↵ goes on: there is nothing to list here.");
    } else {
        dim(
            &mut lines,
            "↵ lists the ticked, and ignores the [✗]: their sessions are hidden.",
        );
    }
    (lines, cursor)
}

/// The roles: the registry's lines, then the AI's, one line each.
#[allow(clippy::too_many_lines)] // one screen, drawn top to bottom
fn sessions(wizard: &Wizard, context: &Context<'_>, wide: usize) -> (Lines, usize) {
    use volee_setup::roles::{Role, Source};
    let mut lines = Lines::new();
    let mut cursor = 0;
    let Some(step) = &wizard.sessions else {
        return (lines, cursor);
    };
    let mut at = 0;
    let pointer = |selected: bool| if selected { "▸" } else { " " };
    let style = |selected: bool| {
        if selected {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        }
    };
    blank(&mut lines);
    if let Some(lead) = &step.lead {
        let selected = at == wizard.cursor;
        if selected {
            cursor = lines.len();
        }
        head(&mut lines, "YOU HAVE NO LEAD YET");
        let name = if lead.editing {
            format!("{}▏", lead.name)
        } else {
            lead.name.clone()
        };
        lines.push((
            format!(
                "{} {} Create your lead  {}  model {}  in {}",
                pointer(selected),
                checkbox(lead.ticked),
                column(&name, 14),
                super::sessions::MODELS[lead.model % super::sessions::MODELS.len()]
                    .unwrap_or("default"),
                tilde(&lead.dir, context)
            ),
            style(selected),
        ));
        dim(
            &mut lines,
            "      The session you talk to: it hands out the work and edits nothing.",
        );
        dim(
            &mut lines,
            "      Its first turn is a tidy-up proposal: it deletes nothing without your yes.",
        );
        blank(&mut lines);
        at += 1;
    }
    let mut section = None;
    for row in &step.rows {
        let from = row.line.source;
        if section != Some(from) {
            section = Some(from);
            head(
                &mut lines,
                match from {
                    Source::Registry => "ALREADY STATED BY YOUR TOOLS · ticked",
                    Source::Ai => "PROPOSED BY THE AI · change what is wrong",
                    Source::Linked => "LINKED BY YOU · kept as they are",
                },
            );
        }
        let selected = at == wizard.cursor;
        if selected {
            cursor = lines.len();
        }
        let role = match (selected, row.line.role) {
            (true, role) => format!("‹ {} ›", role.word()),
            (false, role) => role.word().to_owned(),
        };
        let under = match (row.line.role, &row.line.under) {
            (Role::Worker | Role::Coordinator, Some(under)) => format!("mission {under}"),
            _ => String::new(),
        };
        let harness = if row.line.harness.is_empty() || row.line.harness == "claude" {
            String::new()
        } else {
            format!(" [{}]", row.line.harness)
        };
        let mark = match from {
            Source::Registry => "◆ stated".to_owned(),
            Source::Ai => "AI".to_owned(),
            Source::Linked => "you".to_owned(),
        };
        let head_line = format!(
            "{} {} {}{}{}{}",
            pointer(selected),
            checkbox(row.ticked),
            column(&format!("{}{harness}", row.line.session), 29),
            column(&role, 15),
            column(&under, 18),
            mark
        );
        lines.push((head_line, style(selected)));
        let why = match (&row.ai_said, from) {
            (Some((was, _)), _) => format!("      the AI said {}: {}", was.word(), row.line.note),
            (None, Source::Ai) => format!("      why: {}", row.line.note),
            (None, Source::Registry | Source::Linked) => String::new(),
        };
        if !why.is_empty() && wide >= 60 {
            lines.push((why, fg(theme::DIM)));
        }
        at += 1;
    }
    blank(&mut lines);
    dim(
        &mut lines,
        "Unticked stays WITHOUT a role: link it later. \"on its own\" is a role, not a gap.",
    );
    dim(
        &mut lines,
        "Roles are recorded by volee, in its own file. Your other tools' files are only read.",
    );
    (lines, cursor)
}

#[allow(clippy::too_many_lines)] // the facts, one after the other
fn done(wizard: &Wizard, found: &Detection, context: &Context<'_>) -> Lines {
    let mut lines = Lines::new();
    // What failed is said first, in red; what is set follows from the machine.
    for (task, outcome) in &wizard.wrote {
        let Err(why) = outcome else { continue };
        let line = match task {
            Task::Ignore { name, .. } => format!("✗ ignoring {name}: {why}"),
            Task::Theme(_) | Task::Lazygit => format!("✗ {FILE}: {why}"),
            Task::Config => format!("✗ config.lua: {why}"),
            Task::Review(_) => format!("✗ the automatic review: {why}"),
            Task::Practice(_) => format!("✗ good practice: {why}"),
            Task::Language(_) => format!("✗ the language of the AI: {why}"),
            Task::Agents => format!("✗ connecting the agents: {why}"),
            Task::Project { name, .. } => format!("✗ {name}: {why}"),
            Task::Roles(_) => format!("✗ recording the roles: {why}"),
        };
        lines.push((line, fg(theme::RED)));
    }
    let name = Path::new(&context.command).file_name().map_or_else(
        || context.command.to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    blank(&mut lines);
    head(&mut lines, "WHAT IS SET");
    let look = context.look;
    let theme_name = look
        .themes()
        .get(look.position())
        .map_or_else(String::new, |t| t.name.clone());
    fact(&mut lines, "✓", "Theme", &theme_name);
    let ais: Vec<&str> = found
        .ais
        .iter()
        .filter(|ai| ai.usable)
        .map(|ai| ai.name)
        .collect();
    if ais.is_empty() {
        fact(&mut lines, "○", "AI", "none volee works with yet");
    } else {
        fact(&mut lines, "✓", "AI", &list(&ais));
    }
    let known = wizard.known();
    if wizard.busy {
        fact(&mut lines, "○", "Projects", "reading…");
    } else if known.is_empty() {
        fact(
            &mut lines,
            "○",
            "Projects",
            &format!(
                "none yet: {} lists them from the interface",
                crate::leader::sequence(crate::leader::Act::Setup)
            ),
        );
    } else {
        let names: Vec<&str> = known.iter().take(4).map(|r| r.name.as_str()).collect();
        let more = known.len().saturating_sub(names.len());
        let tail = if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        };
        fact(
            &mut lines,
            "✓",
            "Projects",
            &format!("{}{tail}", list(&names)),
        );
    }
    if let Some(lead) = &wizard.lead_started {
        fact(
            &mut lines,
            "✓",
            "Lead",
            &format!("{lead} takes stock: write to it in its terminal"),
        );
    }
    let connected = matches!(&wizard.agents, Ok(all) if !all.is_empty() && all.iter().all(|link| link.connected));
    if connected {
        fact(&mut lines, "✓", "Agents", "volee is connected to them");
    } else {
        fact(
            &mut lines,
            "○",
            "Agents",
            &format!("not connected: {name} agents setup connects them"),
        );
    }
    blank(&mut lines);
    head(&mut lines, "FOUR GESTURES");
    for gesture in crate::gestures::lines() {
        text(&mut lines, format!("  {gesture}"));
    }
    blank(&mut lines);
    dim(
        &mut lines,
        format!("Undo   {name} agents remove, and {name} repos rm <name>"),
    );
    dim(
        &mut lines,
        format!(
            "Again  {}, on any screen: this setup, with what has changed",
            crate::leader::sequence(crate::leader::Act::Setup)
        ),
    );
    lines
}

fn known(wizard: &Wizard, found: &Detection, context: &Context<'_>) -> (Lines, usize) {
    let mut lines = Lines::new();
    let mut cursor = 0;
    blank(&mut lines);
    head(
        &mut lines,
        format!(
            "  {}{}{}SESSIONS",
            column("NAME", 12),
            column("PATH", 34),
            column("FROM", 14)
        ),
    );
    let rows = wizard.rows();
    let mut seen_said = false;
    for (index, repository) in rows.iter().enumerate() {
        let selected = index == wizard.cursor;
        let pointer = if selected { "▸" } else { " " };
        let style = if selected {
            bold(theme::LAVENDER)
        } else {
            fg(theme::TEXT)
        };
        if repository.listed_in.is_none() && !seen_said {
            blank(&mut lines);
            head(&mut lines, "SEEN, NOT IN THE LIST");
            seen_said = true;
        }
        if selected {
            cursor = lines.len();
        }
        let name = column(&repository.name, 12);
        let path = path_column(&tilde(&repository.path, context), 34);
        let line = match repository.listed_in {
            Some(from) => {
                let from = if from == volee_config::REPOS_FILE {
                    "added here"
                } else {
                    from
                };
                let sessions = if repository.exists {
                    repository.sessions.to_string()
                } else {
                    "missing".to_owned()
                };
                format!("{pointer} {name}{path}{}{sessions}", column(from, 14))
            }
            None => format!(
                "{pointer} {name}{path}{}",
                repository.seen.last().map_or("", String::as_str)
            ),
        };
        lines.push((line, style));
    }
    if rows.is_empty() {
        dim(&mut lines, "  none yet");
    }
    blank(&mut lines);
    let connected = match &wizard.agents {
        Ok(all) if !all.is_empty() && all.iter().all(|link| link.connected) => {
            "connected".to_owned()
        }
        Ok(all) if all.is_empty() => "none to connect".to_owned(),
        Ok(_) => "not connected: g connects it".to_owned(),
        Err(why) => format!("not read ({why})"),
    };
    text(&mut lines, format!("AIs     {connected}"));
    for problem in &found.problems {
        lines.push((format!("✗ not read: {problem}"), fg(theme::RED)));
    }
    if found.configuration.exists {
        dim(
            &mut lines,
            "volee never rewrites your config.lua. What you list here goes in repos.json beside it.",
        );
    }
    (lines, cursor)
}

/// The status line: where in the setup, and its main keys.
pub(crate) fn status(wizard: &Wizard) -> (String, &'static str) {
    // A popup owns the keyboard: say what its keys do, not the step's.
    let popup_keys = match wizard.prompt {
        Some(Prompt::Whole(_)) => Some("any key closes"),
        _ => None,
    };
    let (place, keys) = step_status(wizard);
    (place, popup_keys.unwrap_or(keys))
}

fn step_status(wizard: &Wizard) -> (String, &'static str) {
    // The question of good practice is one more step when this setup asks it.
    let more = usize::from(wizard.practice.is_some());
    // And the language of the AI, asked first.
    let first = usize::from(wizard.language.is_some());
    let of = 4 + more + first;
    match wizard.step {
        Step::Looking => ("looking".to_owned(), "esc skip"),
        Step::Found => (
            format!(
                "{} of {of} · found",
                1 + usize::from(wizard.language.is_some())
            ),
            "↵ next   esc skip",
        ),
        Step::Language => (
            format!("1 of {of} · the language of the AI"),
            "↵ keep   esc pass",
        ),
        Step::Theme => (
            format!("{} of {of} · colors", 2 + first),
            "↵ keep   esc skip",
        ),
        Step::Practice => (
            format!("{} of {of} · good practice", 3 + first),
            "↵ keep   esc skip",
        ),
        Step::Choices => {
            let count = wizard.tasks().len();
            (
                format!(
                    "{} of {of} · {count} {} to write",
                    3 + more + first,
                    plural(count, "change", "changes")
                ),
                "↵ write   esc write nothing",
            )
        }
        Step::Ai => (
            format!("{of} of {of} · your AI"),
            "↵ open its session   m by hand",
        ),
        Step::Following if wizard.reopen.is_some() => (
            "your AI is working".to_owned(),
            "↵ back into it   n result   esc close",
        ),
        Step::Following => ("your AI is working".to_owned(), "↵ result   esc close"),
        Step::Projects => ("your projects".to_owned(), "↵ validate   esc skip"),
        Step::Sessions => {
            let count = wizard
                .sessions
                .as_ref()
                .map_or(0, super::sessions::SessionsStep::count);
            (
                format!("your sessions · {count} to record"),
                "↵ apply all   esc skip",
            )
        }
        Step::Done => ("you're set".to_owned(), "↵ go to volee"),
        Step::Known => (
            wizard
                .rows()
                .get(wizard.cursor)
                .map(|r| r.name.clone())
                .unwrap_or_default(),
            "space list   x forget   esc close",
        ),
    }
}
