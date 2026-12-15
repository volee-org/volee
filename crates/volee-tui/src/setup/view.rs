//! The setup as drawn (mockups 49, 50, 51 and 58): one window over the body,
//! its keys on its last line, whatever else does not fit.

use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr as _;
use volee_config::{starting_config, with_tilde};
use volee_setup::{Detection, Multiplexer, Repository};

use super::{Hooks, Item, Prompt, Step, Task, Wizard, hooks_of};
use crate::draw::{Frame, boxed, put, windows};
use crate::theme::settings::FILE;
use crate::theme::{self, Look, bold, fg};

/// How many sessions and repositories the first screen lists.
const SESSIONS: usize = 4;
const REPOSITORIES: usize = 5;

type Lines = Vec<(String, Style)>;

/// What the drawing needs besides the setup itself.
pub(crate) struct Context<'a> {
    pub(crate) home: &'a Path,
    pub(crate) command: &'a str,
    pub(crate) hook_events: usize,
    /// The themes and the one on screen.
    pub(crate) look: &'a Look,
}

/// The width of the sample of a theme, at the right of the list.
const SAMPLE_WIDTH: u16 = 34;

/// Where the sample starts in a window of `width` columns; `None` when the
/// window has no room for it.
fn sample_from(width: u16) -> Option<u16> {
    let from = width.saturating_sub(SAMPLE_WIDTH).min(52);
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
    dim(&mut lines, "Change it at any time with T.");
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

/// The `config.lua` the proposal would write.
pub(crate) fn config_text(wizard: &Wizard, home: &Path, command: &str) -> String {
    starting_config(&wizard.listed(), home, wizard.review(), command)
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
    let inside = boxed(buffer, at, title, Frame::Focused);
    if inside.height < 3 {
        return;
    }
    let keys = footer(wizard, context, keys);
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
    let at = inside
        .bottom()
        .saturating_sub(u16::try_from(keys.len()).unwrap_or(1));
    write(buffer, inside, at, &keys);
    if wizard.step == Step::Theme
        && let Some(from) = sample_from(inside.width)
    {
        let x = inside.x + from;
        let area = Rect::new(x, inside.y + 1, SAMPLE_WIDTH, inside.height - 1);
        write(buffer, area, area.y, &sample());
    }
    match &wizard.prompt {
        Some(Prompt::Path {
            text,
            suggestions,
            at,
            refused,
        }) => {
            let mut lines: Lines = vec![(String::new(), fg(theme::TEXT))];
            lines.push((format!("path   {text}▏"), bold(theme::LAVENDER)));
            for (index, suggestion) in suggestions.iter().enumerate() {
                let mark = if index == *at { "▸" } else { " " };
                let what = if suggestion.repository {
                    "git repository"
                } else {
                    "not a repository"
                };
                lines.push((
                    format!("     {mark} {} {what}", column(&suggestion.text, 40)),
                    fg(theme::DIM),
                ));
            }
            if let Some(why) = refused {
                lines.push((why.clone(), fg(theme::RED)));
            }
            blank(&mut lines);
            dim(
                &mut lines,
                "tab complete   ↑↓ suggestion   ↵ add   esc cancel",
            );
            popup(buffer, body, "add a path", &lines);
        }
        Some(Prompt::Whole(whole)) => {
            let mut lines: Lines = whole.iter().map(|l| (l.clone(), fg(theme::TEXT))).collect();
            let room = usize::from(body.height.saturating_sub(5));
            if lines.len() > room {
                lines.truncate(room);
                lines.push(("…".to_owned(), fg(theme::DIM)));
            }
            dim(&mut lines, "any key closes");
            popup(buffer, body, "the whole file", &lines);
        }
        _ => {}
    }
}

fn popup(buffer: &mut Buffer, body: Rect, title: &str, lines: &Lines) {
    let height = u16::try_from(lines.len() + 2).unwrap_or(u16::MAX);
    let inside = windows::window(buffer, body, 90, height, title);
    write(buffer, inside, inside.y, lines);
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
fn footer(wizard: &Wizard, context: &Context<'_>, keys: Lines) -> Lines {
    let question = |mut lines: Lines| {
        lines.push(("y yes   any other key no".to_owned(), bold(theme::YELLOW)));
        lines
    };
    match &wizard.prompt {
        Some(Prompt::Write) => {
            let count = wizard.tasks().len();
            let what = if count == 1 { "file" } else { "files" };
            question(vec![(
                format!("Write {count} {what}?"),
                bold(theme::YELLOW),
            )])
        }
        Some(Prompt::Hooks { name, path, on }) => {
            let file = format!("{}/.claude/settings.local.json", tilde(path, context));
            let mut lines = vec![(
                if *on {
                    format!("Write volee's hooks of {name} in {file}?")
                } else {
                    format!("Remove volee's hooks of {name} from {file}?")
                },
                bold(theme::YELLOW),
            )];
            if *on {
                lines.push((
                    format!(
                        "+ {} events posted to volee, and a token in clear in that file",
                        context.hook_events
                    ),
                    fg(theme::TEXT),
                ));
                let ignored = wizard
                    .rows()
                    .get(wizard.cursor)
                    .is_some_and(|r| r.hooks_file_ignored == Some(true));
                if !ignored {
                    lines.push((
                        "! git does not ignore that file: the token could be committed".to_owned(),
                        fg(theme::PEACH),
                    ));
                }
            }
            question(lines)
        }
        Some(Prompt::Forget(name)) => question(vec![(
            format!("Forget {name}? The repository itself is not touched."),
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

/// The title, the lines, the line of the cursor and the keys of a step.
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
            dim(
                &mut keys,
                "↵ colors   + add a path   c check again   s with Claude   D demo   esc skip",
            );
            (
                "welcome to volee · what it found",
                found_lines(found, context, (wide, room)),
                0,
                keys,
            )
        }
        Step::Theme => {
            let width = u16::try_from(wide + 2).unwrap_or(u16::MAX);
            let names = sample_from(width).map_or(wide, |from| usize::from(from) - 4);
            let (lines, cursor) = themes(wizard, context, names);
            dim(
                &mut keys,
                "↑↓ look   ↵ keep   b background   ← back   esc skip",
            );
            ("the colors of volee", lines, cursor, keys)
        }
        Step::Proposal => {
            let (lines, cursor) = proposal(wizard, found, context, wide);
            dim(
                &mut keys,
                "space take/leave   o whole diff   ↵ write ticked   ← back   esc none",
            );
            (
                "what volee would write · space takes or leaves a line",
                lines,
                cursor,
                keys,
            )
        }
        Step::Done => {
            dim(&mut keys, "↵ see your sessions");
            ("done", done(wizard, found, context), 0, keys)
        }
        Step::Repositories => {
            let (lines, cursor) = repositories(wizard, found, context);
            dim(
                &mut keys,
                "+ add   space hooks on/off (shows the change first)   x forget",
            );
            dim(
                &mut keys,
                "c check again   s set up with Claude       esc close",
            );
            ("setup · repositories", lines, cursor, keys)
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

#[allow(clippy::too_many_lines)] // The screen, read from top to bottom.
fn found_lines(found: &Detection, context: &Context<'_>, (wide, room): (usize, usize)) -> Lines {
    // What the path columns get; the others have a fixed width.
    let path = wide.saturating_sub(62).clamp(16, 36);
    let mut lines = Lines::new();
    text(
        &mut lines,
        "volee watches your Claude Code agents and puts what needs you on one screen.",
    );
    text(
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
    let (some, multiplexers) = multiplexer_line(&found.multiplexers);
    fact(&mut lines, mark(some), "multiplexer", &multiplexers);
    let present: Vec<&str> = found
        .tools
        .iter()
        .filter(|t| t.found)
        .map(|t| t.name.as_str())
        .collect();
    if !present.is_empty() {
        fact(&mut lines, "✓", &present.join(", "), "ok");
    }
    for tool in found.tools.iter().filter(|t| !t.found) {
        let without = match tool.name.as_str() {
            "gh" => "not found: no pull requests or checks on screen (optional)",
            "delta" => "not found: diffs are shown plain (optional)",
            _ => "not found: volee reads diffs and merges with it",
        };
        fact(&mut lines, "○", &tool.name, without);
    }
    if found.configuration.exists {
        fact(&mut lines, "✓", "configuration", "config.lua");
    } else {
        fact(&mut lines, "○", "configuration", "no config.lua: defaults");
    }
    for problem in &found.problems {
        fact(&mut lines, "✗", "not read", problem);
    }
    blank(&mut lines);
    head(
        &mut lines,
        format!(
            "{}volee's hooks",
            column("SESSIONS ALREADY OPEN", path + 36)
        ),
    );
    let sessions = &found.sessions;
    if let Some(problem) = &sessions.problem {
        dim(&mut lines, format!("  not listed: {problem}"));
    } else if sessions.list.is_empty() {
        dim(&mut lines, "  none");
    }
    for session in sessions.list.iter().take(SESSIONS) {
        text(
            &mut lines,
            format!(
                "  {}{}{}{}",
                column(session.name.as_deref().unwrap_or("-"), 16),
                path_column(&tilde(Path::new(&session.directory), context), path),
                column(session.status, 18),
                session.hooks
            ),
        );
    }
    if let Some(more) = sessions.list.len().checked_sub(SESSIONS).filter(|n| *n > 0) {
        dim(&mut lines, format!("  and {more} more"));
    }
    blank(&mut lines);
    head(
        &mut lines,
        format!(
            "{}{}seen because",
            column("REPOSITORIES", path + 14),
            column("default branch", 18)
        ),
    );
    if found.repositories.is_empty() {
        dim(&mut lines, "  none seen: + adds one by its path");
    }
    // As many as the window holds, with the line that counts the rest.
    let shown = room.saturating_sub(lines.len() + 1).max(REPOSITORIES);
    for repository in found.repositories.iter().take(shown) {
        text(
            &mut lines,
            format!(
                "  {}{}{}{}",
                column(&repository.name, 12),
                path_column(&tilde(&repository.path, context), path),
                column(repository.default_branch.as_deref().unwrap_or("-"), 18),
                repository.seen.first().map_or("", String::as_str)
            ),
        );
    }
    if let Some(more) = found
        .repositories
        .len()
        .checked_sub(shown)
        .filter(|n| *n > 0)
    {
        dim(&mut lines, format!("  and {more} more"));
    }
    lines
}

fn checkbox(ticked: bool) -> &'static str {
    if ticked { "[x]" } else { "[ ]" }
}

/// What the hooks file of a repository is now, and whether git leaves it out.
fn file_note(repository: &Repository) -> String {
    let local = repository.settings.get(1);
    let mut note = match local {
        Some(file) if file.exists && file.others > 0 => {
            let what = if file.others == 1 { "hook" } else { "hooks" };
            format!("{} {what} of yours kept", file.others)
        }
        Some(file) if file.exists => "added to the file".to_owned(),
        _ => "new file".to_owned(),
    };
    match repository.hooks_file_ignored {
        Some(true) => note.push_str(" · ignored ✓"),
        Some(false) => note.push_str(" · NOT ignored"),
        None => note.push_str(" · ignore unknown"),
    }
    note
}

/// A hooks file git would commit, token included.
fn hooks_unsafe(repository: &Repository) -> bool {
    repository.hooks_file_ignored != Some(true)
}

/// What the ticks of one repository line would do, in a few words.
fn does(repository: &Repository, listed: Option<bool>, hooks: Option<bool>) -> String {
    let mut parts = Vec::new();
    if listed == Some(true) {
        parts.push("config.lua");
    }
    if hooks == Some(true) {
        parts.push("hooks");
    }
    if !parts.is_empty() {
        let mut done = parts.join(" + ");
        if repository.hooks_file_ignored != Some(true) {
            match hooks {
                Some(true) => done.push_str(" · hooks (!)"),
                Some(false) if repository.sessions > 0 => {
                    done.push_str(" · hooks off (!)");
                }
                _ => {}
            }
        }
        return done;
    }
    match (hooks, repository.sessions) {
        (Some(false), n) if n > 0 && repository.hooks_file_ignored != Some(true) => {
            "hooks off (!)".to_owned()
        }
        // Why it is there, and why it is left out.
        (Some(_), 0) => match repository.seen.first() {
            Some(seen) => format!("no session there · {seen}"),
            None => "no session there".to_owned(),
        },
        _ => repository.seen.first().cloned().unwrap_or_default(),
    }
}

#[allow(clippy::too_many_lines)] // One item per arm, read from top to bottom.
fn proposal(
    wizard: &Wizard,
    found: &Detection,
    context: &Context<'_>,
    wide: usize,
) -> (Lines, usize) {
    let mut lines = Lines::new();
    let mut cursor = 0;
    let mut repositories_said = false;
    let mut writes_config = false;
    for (row, group) in wizard.groups().iter().enumerate() {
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
        let Some((item, ticked)) = group.first().and_then(|i| wizard.items.get(*i)) else {
            continue;
        };
        match item {
            Item::Theme => {
                let file = Path::new(&found.configuration.file).with_file_name(FILE);
                let name = wizard
                    .chosen_theme()
                    .and_then(|c| c.theme.clone())
                    .unwrap_or_default();
                lines.push((
                    format!(
                        "{pointer} {} {}theme {name}",
                        checkbox(*ticked),
                        path_column(&tilde(&file, context), 49)
                    ),
                    style,
                ));
            }
            Item::Config => {
                writes_config = *ticked;
                let file = tilde(Path::new(&found.configuration.file), context);
                lines.push((
                    format!(
                        "{pointer} {} {}new file",
                        checkbox(*ticked),
                        path_column(&file, 49)
                    ),
                    style,
                ));
                dim(
                    &mut lines,
                    "      lists the repositories ticked below (o shows the file)",
                );
            }
            Item::Review => {
                blank(&mut lines);
                if selected {
                    cursor = lines.len();
                }
                lines.push((
                    format!(
                        "{pointer} {} review every finished work with Claude (haiku, uses your quota)",
                        checkbox(*ticked)
                    ),
                    style,
                ));
            }
            Item::Repository(at) | Item::Hooks(at) => {
                let Some(repository) = found.repositories.get(*at) else {
                    continue;
                };
                if !repositories_said {
                    blank(&mut lines);
                    if selected {
                        cursor = lines.len();
                    }
                    head(
                        &mut lines,
                        "REPOSITORIES  one tick: listed in config.lua, hooks written",
                    );
                    repositories_said = true;
                }
                let state = |wanted: fn(&Item) -> bool| {
                    group
                        .iter()
                        .filter_map(|i| wizard.items.get(*i))
                        .find(|(item, _)| wanted(item))
                        .map(|(_, ticked)| *ticked)
                };
                let listed = state(|item| matches!(item, Item::Repository(_)));
                let hooks = state(|item| matches!(item, Item::Hooks(_)));
                let all = group
                    .iter()
                    .filter_map(|i| wizard.items.get(*i))
                    .all(|(_, ticked)| *ticked);
                let any = listed == Some(true) || hooks == Some(true);
                let boxed = if all {
                    "[x]"
                } else if any {
                    "[~]"
                } else {
                    "[ ]"
                };
                // Without the file, its repositories go nowhere.
                let orphan = listed.is_some() && !writes_config && hooks != Some(true);
                let style = if selected || !orphan {
                    style
                } else {
                    fg(theme::DIM)
                };
                let path = wide.saturating_sub(48).clamp(16, 36);
                lines.push((
                    format!(
                        "{pointer} {boxed} {}{}{}",
                        column(&repository.name, 14),
                        path_column(&tilde(&repository.path, context), path),
                        does(repository, listed, hooks)
                    ),
                    style,
                ));
                // What the hooks are, under the line the arrows are on.
                if selected && let Some(on) = hooks {
                    let file = format!(
                        "{}/.claude/settings.local.json",
                        tilde(&repository.path, context)
                    );
                    // The note first: a long path loses its start, not the note.
                    let note = file_note(repository);
                    let room = wide.saturating_sub(note.width() + 12).max(20);
                    dim(
                        &mut lines,
                        format!("      {note} · {}", path_column(&file, room).trim_end()),
                    );
                    if hooks_unsafe(repository) {
                        lines.push((
                            "      ! git does not ignore this file, which would hold a token"
                                .to_owned(),
                            fg(theme::PEACH),
                        ));
                    }
                    if on {
                        dim(
                            &mut lines,
                            format!(
                                "      + hooks: {} events posted to http://127.0.0.1:{}",
                                context.hook_events, found.configuration.hook_port
                            ),
                        );
                        dim(&mut lines, "      + a token, in clear in that file");
                    }
                    if hooks_of(found, repository) == Hooks::OtherPort {
                        dim(
                            &mut lines,
                            "      volee's hooks of another daemon are replaced",
                        );
                    }
                }
            }
        }
    }
    for repository in &found.repositories {
        if let Hooks::Here | Hooks::Elsewhere(_) = hooks_of(found, repository) {
            dim(
                &mut lines,
                format!("✓ {} has volee's hooks already", repository.name),
            );
        }
    }
    blank(&mut lines);
    dim(
        &mut lines,
        "Nothing else is touched. ~/.claude is only read.",
    );
    dim(
        &mut lines,
        "Sessions already open read their hooks when they next start.",
    );
    (lines, cursor)
}

#[allow(clippy::too_many_lines)] // The screen, read from top to bottom.
fn done(wizard: &Wizard, found: &Detection, context: &Context<'_>) -> Lines {
    let mut lines = Lines::new();
    let mut hooked = Vec::new();
    let mut written = Vec::new();
    for (task, outcome) in &wizard.wrote {
        match (task, outcome) {
            (Task::Theme(chosen), Ok(())) => {
                let file = Path::new(&found.configuration.file).with_file_name(FILE);
                let name = chosen.theme.as_deref().unwrap_or_default();
                text(
                    &mut lines,
                    format!(
                        "✓ wrote {} theme {name}",
                        path_column(&tilde(&file, context), 45)
                    ),
                );
            }
            (Task::Theme(_), Err(why)) => {
                lines.push((format!("✗ {FILE}: {why}"), fg(theme::RED)));
            }
            (Task::Config { repositories, .. }, Ok(())) => {
                let count = repositories.len();
                let what = if count == 1 {
                    "repository"
                } else {
                    "repositories"
                };
                let file = tilde(Path::new(&found.configuration.file), context);
                text(
                    &mut lines,
                    format!("✓ wrote {} {count} {what}", path_column(&file, 45)),
                );
            }
            (Task::Config { .. }, Err(why)) => {
                lines.push((format!("✗ config.lua: {why}"), fg(theme::RED)));
            }
            (Task::Hooks { name, path }, Ok(())) => {
                hooked.push(name.as_str());
                written.push(path);
            }
            (Task::Hooks { name, .. }, Err(why)) => {
                lines.push((format!("✗ hooks in {name}: {why}"), fg(theme::RED)));
            }
        }
    }
    if !hooked.is_empty() {
        text(&mut lines, format!("✓ hooks in {}", list(&hooked)));
    }
    let left: Vec<&str> = wizard
        .items
        .iter()
        .filter_map(|(item, ticked)| match item {
            Item::Hooks(at) if !ticked => found.repositories.get(*at).map(|r| r.name.as_str()),
            _ => None,
        })
        .collect();
    if !left.is_empty() {
        let were = if left.len() == 1 {
            "left as it was"
        } else {
            "left as they were"
        };
        dim(&mut lines, format!("○ {} {were}", list(&left)));
    }
    // The sessions that started before the hooks of their repository.
    let early: Vec<_> = found
        .sessions
        .list
        .iter()
        .filter(|session| {
            let directory = Path::new(&session.directory);
            session.hooks != "yes"
                && session.status != "ended"
                // A worktree has not got the local settings of its
                // repository: restarting there would change nothing.
                && !session.directory.contains("/.claude/worktrees/")
                && written.iter().any(|path| directory.starts_with(path))
        })
        .collect();
    if !early.is_empty() {
        blank(&mut lines);
        head(
            &mut lines,
            "TO DO ONCE  these sessions started before the hooks:",
        );
        for session in early {
            let what = if session.status == "waits for you" {
                "it waits for you: answer it first, in its terminal"
            } else {
                "quit claude there, then: claude --continue"
            };
            text(
                &mut lines,
                format!(
                    "  {}{}{what}",
                    column(session.name.as_deref().unwrap_or("-"), 12),
                    path_column(&tilde(Path::new(&session.directory), context), 30)
                ),
            );
        }
    }
    blank(&mut lines);
    text(
        &mut lines,
        "Agents you start with + have the hooks already.",
    );
    blank(&mut lines);
    if !hooked.is_empty() {
        text(
            &mut lines,
            format!(
                "Undo      {} doctor --remove --project <repository>",
                context.command
            ),
        );
    }
    text(
        &mut lines,
        "Again     S, on any screen: this setup, with what has changed",
    );
    lines
}

fn hooks_word(found: &Detection, repository: &Repository) -> &'static str {
    match hooks_of(found, repository) {
        Hooks::Here | Hooks::Elsewhere(_) => "yes",
        Hooks::OtherPort => "other port",
        Hooks::No => "no",
    }
}

fn repositories(wizard: &Wizard, found: &Detection, context: &Context<'_>) -> (Lines, usize) {
    let mut lines = Lines::new();
    let mut cursor = 0;
    blank(&mut lines);
    head(
        &mut lines,
        format!(
            "  {}{}{}{}SESSIONS",
            column("NAME", 11),
            column("PATH", 28),
            column("FROM", 15),
            column("HOOKS", 12)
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
        let name = column(&repository.name, 11);
        let path = path_column(&tilde(&repository.path, context), 28);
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
                format!(
                    "{pointer} {name}{path}{}{}{sessions}",
                    column(from, 15),
                    column(hooks_word(found, repository), 12)
                )
            }
            None => format!(
                "{pointer} {name}{path}{}",
                repository.seen.first().map_or("", String::as_str)
            ),
        };
        lines.push((line, style));
    }
    if rows.is_empty() {
        dim(&mut lines, "  none yet");
    }
    blank(&mut lines);
    text(&mut lines, "Add a repository");
    dim(&mut lines, "  here                   +, then type its path");
    dim(
        &mut lines,
        format!(
            "  or in a shell          {} repos add <path>",
            context.command
        ),
    );
    dim(
        &mut lines,
        "  or by hand             repos = { name = { path = \"~/…\" } } in config.lua",
    );
    blank(&mut lines);
    dim(
        &mut lines,
        "volee never rewrites your config.lua. What you add here goes in repos.json beside it.",
    );
    (lines, cursor)
}

/// The status line: where in the setup, and its main keys.
pub(crate) fn status(wizard: &Wizard) -> (String, &'static str) {
    // A popup owns the keyboard: say what its keys do, not the step's.
    let popup_keys = match wizard.prompt {
        Some(Prompt::Whole(_)) => Some("any key closes"),
        Some(Prompt::Path { .. }) => Some("↵ add   esc cancel"),
        _ => None,
    };
    let (place, keys) = step_status(wizard);
    (place, popup_keys.unwrap_or(keys))
}

fn step_status(wizard: &Wizard) -> (String, &'static str) {
    match wizard.step {
        Step::Looking => ("looking".to_owned(), "esc skip"),
        Step::Found => ("1 of 3 · found".to_owned(), "↵ next   esc skip"),
        Step::Theme => ("2 of 3 · colors".to_owned(), "↵ keep   esc skip"),
        Step::Proposal => {
            let count = wizard.tasks().len();
            let what = if count == 1 { "file" } else { "files" };
            (
                format!("3 of 3 · {count} {what} to write"),
                "↵ write   esc write nothing",
            )
        }
        Step::Done => ("done".to_owned(), "↵ close"),
        Step::Repositories => (
            wizard
                .rows()
                .get(wizard.cursor)
                .map(|r| r.name.clone())
                .unwrap_or_default(),
            "+ add   space hooks   esc close",
        ),
    }
}
