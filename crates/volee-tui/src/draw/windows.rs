//! The windows over the screen: help, the card of an agent, the rail on a
//! narrow screen, where an agent is, and the first run.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{Frame, age, boxed, changes, panel, percent, place_of, put, rail, role_in, since};
use crate::app::{App, Overlay};
use crate::select::map;
use crate::theme::{self, bold, fg};
use volee_proto::ui::{DescribedBy, Drone, DroneEnd, DroneSource};

/// A centred window, cleared, `width` by `height` at most.
pub(crate) fn window(
    buffer: &mut Buffer,
    area: Rect,
    width: u16,
    height: u16,
    title: &str,
) -> Rect {
    let width = width.min(area.width.saturating_sub(2));
    let height = height.min(area.height.saturating_sub(2));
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
    boxed(buffer, at, title, Frame::Focused)
}

/// `text` cut into lines of `width` columns, at spaces where possible. A line
/// that goes on ends with a mark of no width, for the selection.
pub(crate) fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        // One of an agent's own would join what is not one line.
        let paragraph = paragraph.trim_end_matches([map::SPACE, map::CUT]);
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let mut word = word.to_owned();
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                line.push(map::SPACE);
                lines.push(std::mem::take(&mut line));
            }
            while word.chars().count() > width && width > 0 {
                let mut head: String = word.chars().take(width).collect();
                head.push(map::CUT);
                word = word.chars().skip(width).collect();
                lines.push(head);
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&word);
        }
        lines.push(line);
    }
    lines
}

fn write(buffer: &mut Buffer, inside: Rect, lines: &[(String, ratatui::style::Style)]) {
    for (index, (line, style)) in lines.iter().enumerate() {
        let y = inside.y + u16::try_from(index).unwrap_or(u16::MAX - inside.y);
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

pub(crate) fn overlay(app: &mut App, buffer: &mut Buffer, area: Rect) {
    match app.overlay.clone() {
        Some(Overlay::Help) if app.birds_shown() => birds_help(app, buffer, area),
        Some(Overlay::Help) => help(app, buffer, area),
        Some(Overlay::Card) => card(app, buffer, area),
        Some(Overlay::Rail) => {
            let width = 34.min(area.width);
            let at = Rect::new(area.x, area.y + 3, width, area.height.saturating_sub(4));
            for y in at.y..at.bottom() {
                for x in at.x..at.right() {
                    buffer[(x, y)].reset();
                }
            }
            rail(app, buffer, at);
        }
        Some(Overlay::New(form)) => {
            crate::launch::draw(&form, &app.launching, buffer, area);
        }
        Some(Overlay::Told(report)) => {
            let width: u16 = 90;
            let text = usize::from(width.min(area.width.saturating_sub(2)).saturating_sub(6));
            let mut lines = vec![(String::new(), fg(theme::TEXT))];
            for line in &report.lines {
                lines.extend(wrap(line, text).into_iter().map(|l| (l, fg(theme::TEXT))));
            }
            lines.push((String::new(), fg(theme::TEXT)));
            lines.push(("esc close".to_owned(), fg(theme::DIM)));
            let height = u16::try_from(lines.len() + 2).unwrap_or(u16::MAX);
            let inside = window(buffer, area, width, height, &report.title);
            write(buffer, inside, &lines);
        }
        Some(Overlay::Update(file)) => update(buffer, area, &file),
        Some(Overlay::Themes(picker)) => crate::picker::draw(app, &picker, buffer, area),
        Some(Overlay::Sound(window)) => crate::chime::draw(app, &window, buffer, area),
        Some(Overlay::Link(form)) => crate::link::draw(&form, buffer, area),
        Some(Overlay::Diff(choice)) => crate::act::diff::draw(&choice, buffer, area),
        Some(Overlay::Leader(path)) => crate::leader::draw(app, &path, buffer, area),
        None => {}
    }
}

/// The question that asks to update the connection to Claude Code.
fn update(buffer: &mut Buffer, area: Rect, file: &std::path::Path) {
    let width: u16 = 78;
    let text = usize::from(width.min(area.width.saturating_sub(2)).saturating_sub(6));
    let body = format!(
        "volee changed how it hears a question: Claude Code now shows its dialog while volee \
         holds the card, and whichever you answer first wins. That needs a new set of hooks in \
         {}. Only volee's own entries change.",
        file.display()
    );
    let mut lines = vec![(String::new(), fg(theme::TEXT))];
    lines.push((
        "Update the Claude Code connection?".to_owned(),
        bold(theme::YELLOW),
    ));
    lines.push((String::new(), fg(theme::TEXT)));
    lines.extend(wrap(&body, text).into_iter().map(|l| (l, fg(theme::TEXT))));
    lines.push((String::new(), fg(theme::TEXT)));
    lines.push((
        "[Enter] yes   [n] no, do not ask again   [esc] later".to_owned(),
        bold(theme::TEXT),
    ));
    let height = u16::try_from(lines.len() + 2).unwrap_or(u16::MAX);
    let inside = window(buffer, area, width, height, "Claude Code connection");
    write(buffer, inside, &lines);
}

/// The keys of the birds' screen.
fn birds_help(app: &App, buffer: &mut Buffer, area: Rect) {
    let (head, text) = (bold(theme::MAUVE), fg(theme::TEXT));
    let asks = format!(
        "  {:<12} what waits for you, while its badge shows",
        app.requests_key().to_string()
    );
    let lines: Vec<(String, ratatui::style::Style)> = [
        ("KEYS", head),
        ("  ↑↓←→ hjkl   choose a bird", text),
        ("  ↵            open the agent here", text),
        ("  p  ⇧↵        go to it in your multiplexer", text),
        (asks.as_str(), text),
        (
            "  f            feathers: swallow, pompon, nightingale",
            text,
        ),
        (
            "  x            pixels: auto, octants, half blocks, words",
            text,
        ),
        (
            "  r            the film: what happened since you were last here",
            text,
        ),
        ("  b  q  esc    back to the views", text),
        ("THE FILM", head),
        ("  space  0     pause, from the start", text),
        ("  ←  →         the moment before, the next one", text),
        (
            "  ↵            open the message or the agent of the moment",
            text,
        ),
        ("  +  -         a longer time, a shorter one", text),
        ("WHAT A BIRD SAYS", head),
        (
            "  it weaves its nest       at work; a twig for each commit",
            text,
        ),
        ("  it sleeps, z             at rest", text),
        ("  red, it flaps            waits for you", text),
        ("  its feathers on end      failed", text),
        ("  an egg in the nest       finished, to read", text),
        ("  a chick, half a shell    its work is in the base", text),
        ("  a chick on the branch    something it launched", text),
        (
            "  an envelope              a message to another agent",
            text,
        ),
        ("  a V in the sky           its mission was closed", text),
    ]
    .into_iter()
    .map(|(line, style)| (line.to_owned(), style))
    .collect();
    keys(buffer, area, "birds", app.help_scroll, lines);
}

#[allow(clippy::too_many_lines)] // One list of lines.
fn help(app: &App, buffer: &mut Buffer, area: Rect) {
    let scroll = app.help_scroll;
    let back = format!(
        "  {:<12} in the view: back to volee",
        app.back_key().to_string()
    );
    let asks = format!(
        "  {:<12} in the view: what waits for you (with its badge)",
        app.requests_key().to_string()
    );
    let line = |act, what: &str| format!("  {:<12} {what}", crate::leader::sequence(act));
    let new = line(
        crate::leader::Act::NewWorker,
        "new worker (a m mission, a l lead)",
    );
    let close = line(
        crate::leader::Act::CloseMission,
        "close the mission of the agent selected",
    );
    let end = line(
        crate::leader::Act::EndAgent,
        "end the agent selected (asks first)",
    );
    let theme_line = line(crate::leader::Act::Theme, "theme; u s: setup");
    let head = bold(theme::MAUVE);
    let text = fg(theme::TEXT);
    let lines: Vec<(String, ratatui::style::Style)> = [
        ("EVERYWHERE", head),
        (
            "  ↑↓←→ hjkl   move (along the links)   g G  first, last",
            text,
        ),
        (
            "  ↵  p  ⇧↵     view the agent here; p ⇧↵: in your multiplexer",
            text,
        ),
        (back.as_str(), text),
        (asks.as_str(), text),
        (
            "  o  b         open: all volee knows of the agent; b: the birds",
            text,
        ),
        (
            "  1-5          Tree, All, Messages, Journal, Worktrees",
            text,
        ),
        (
            "  tab esc      next zone, rail   ← →  fold, tabs of Messages",
            text,
        ),
        (
            "  + - 0  . /   Tree: closer, whole, auto; show ended, filter",
            text,
        ),
        (
            "  mouse        drag: copy a text   ctrl+click: open an address",
            text,
        ),
        (
            "  w  L  A      write to the agent; link it; resume the cut ones",
            text,
        ),
        (
            "  Z  P  z      ignore a project, list projects, take back",
            text,
        ),
        (
            "  space        the menu: agents, git, interface, search",
            text,
        ),
        (new.as_str(), text),
        (close.as_str(), text),
        (end.as_str(), text),
        (theme_line.as_str(), text),
        ("  q  ctrl+c    quit (the daemon keeps running)", text),
        ("A PERMISSION OR A QUESTION", head),
        ("  o            read the whole of it, answer it", text),
        ("  y a n        allow once, always, deny", text),
        (
            "  r t          deny with a reason, leave it to the terminal",
            text,
        ),
        ("FINISHED WORK", head),
        (
            "  o d r        read it, open the diff, ask for a review",
            text,
        ),
        ("  f m R        ask for a fix, merge, set the risk", text),
        ("  e E          editor: the file, the worktree", text),
        (
            "  c C          Worktrees: remove it, all that can go (← → fold)",
            text,
        ),
        ("  s            Worktrees: set aside work nobody took", text),
        (
            "  f F  p       Worktrees: free its builds, all; its setup",
            text,
        ),
        (
            "No key decides in the first half second.         esc closes",
            fg(theme::DIM),
        ),
    ]
    .into_iter()
    .map(|(line, style)| (line.to_owned(), style))
    .collect();
    keys(buffer, area, "keys", scroll, lines);
}

/// A window of keys, as tall as they need.
fn keys(
    buffer: &mut Buffer,
    area: Rect,
    title: &str,
    scroll: usize,
    lines: Vec<(String, ratatui::style::Style)>,
) {
    // In a terminal too small for the whole list, it scrolls: the window
    // keeps its last line to say so.
    let room = usize::from(area.height.saturating_sub(4));
    let lines = if lines.len() > room && room > 2 {
        let shown = room - 1;
        let from = scroll.min(lines.len() - shown);
        let mut part: Vec<_> = lines.into_iter().skip(from).take(shown).collect();
        part.push(("↑↓ jk   more keys   esc closes".to_owned(), fg(theme::DIM)));
        part
    } else {
        lines
    };
    let height = u16::try_from(lines.len() + 2).unwrap_or(u16::MAX);
    let inside = window(buffer, area, 70, height, title);
    write(buffer, inside, &lines);
}

#[allow(clippy::too_many_lines)] // One line per field, in reading order.
fn card(app: &App, buffer: &mut Buffer, area: Rect) {
    let Some(agent) = app.selected_agent() else {
        return;
    };
    let width = area.width.saturating_sub(10).min(110);
    let text = usize::from(width.saturating_sub(6));
    let status = app.status(agent);
    let fields = [
        (
            "about",
            agent
                .description
                .as_ref()
                .map(|d| d.text.clone())
                .unwrap_or_default(),
        ),
        ("role", role_in(app, agent).to_owned()),
        (
            "state",
            format!(
                "{} {} {}",
                super::glyph(app, status),
                status.words(),
                since(app, agent)
            ),
        ),
        ("mission", agent.mission.clone().unwrap_or_default()),
        ("repo", place_of(agent)),
        ("branch", agent.branch.clone().unwrap_or_default()),
        (
            "base",
            crate::act::draw::shown_base(agent.base.as_deref(), agent.base_source.as_deref()),
        ),
        ("changes", changes(agent)),
        (
            "model",
            agent.model.clone().unwrap_or_else(|| "?".to_owned()),
        ),
        ("ctx", percent(agent)),
        ("directory", agent.cwd.display().to_string()),
        (
            "process",
            agent.pid.map(|p| p.to_string()).unwrap_or_default(),
        ),
        ("session", agent.session_id.clone()),
    ];
    let mut lines = vec![(String::new(), fg(theme::TEXT))];
    for (key, value) in fields {
        if !value.is_empty() {
            for (index, part) in wrap(&value, text.saturating_sub(11))
                .into_iter()
                .enumerate()
            {
                let key = if index == 0 { key } else { "" };
                lines.push((format!("{key:<10} {part}"), fg(theme::TEXT)));
            }
            // A line no model wrote says where it comes from.
            if key == "about"
                && agent
                    .description
                    .as_ref()
                    .is_some_and(|d| d.by == DescribedBy::Excerpt)
            {
                lines.push((
                    format!("{:<10} first sentence of its task, no model", ""),
                    fg(theme::DIM),
                ));
            }
        }
    }
    lines.push((String::new(), fg(theme::TEXT)));
    for (line, color) in panel::about(app, agent) {
        lines.extend(wrap(&line, text).into_iter().map(|l| (l, fg(color))));
    }
    if let Some(objective) = &agent.objective {
        lines.push((String::new(), fg(theme::TEXT)));
        lines.extend(
            wrap(objective, text)
                .into_iter()
                .map(|l| (l, fg(theme::DIM))),
        );
    }
    if !agent.drones.is_empty() {
        lines.push((String::new(), fg(theme::TEXT)));
        lines.push(("LAUNCHED".to_owned(), bold(theme::MAUVE)));
        for drone in agent.drones.iter().rev().filter(|d| d.ended_at.is_none()) {
            lines.extend(drone_lines(app, drone));
        }
        // What ended stays listed for a while, then folds.
        let ended: Vec<&Drone> = agent
            .drones
            .iter()
            .rev()
            .filter(|d| d.ended_at.is_some())
            .collect();
        let recent = |d: &&Drone| {
            d.ended_at
                .is_some_and(|end| app.now - end <= crate::app::SUBAGENT_LINGER_MS)
        };
        let shown: Vec<&Drone> = ended.iter().copied().filter(recent).take(3).collect();
        for drone in &shown {
            lines.extend(drone_lines(app, drone));
        }
        if ended.len() > shown.len() {
            lines.push((
                format!("  {} finished", ended.len() - shown.len()),
                fg(theme::DIM),
            ));
        }
    }
    let height = u16::try_from(lines.len() + 2).unwrap_or(u16::MAX);
    let inside = window(buffer, area, width, height, &App::name(agent));
    write(buffer, inside, &lines);
}

/// The lines of a drone in the sheet: one with what it is and how it stands,
/// then its last line when it has one.
fn drone_lines(app: &App, drone: &Drone) -> Vec<(String, ratatui::style::Style)> {
    let (state, tone) = match (drone.ended_at, drone.end) {
        (None, _) => (
            format!("running {}", age(app.now - drone.started_at)),
            theme::BLUE,
        ),
        (Some(end), DroneEnd::Done) => (format!("done {} ago", age(app.now - end)), theme::GREEN),
        (Some(end), DroneEnd::Failed) => (format!("failed {} ago", age(app.now - end)), theme::RED),
    };
    let task = drone.task.as_deref().unwrap_or_default();
    let what = format!("{} {} {task}", mark(drone), drone.kind);
    let mut lines = vec![(format!("{what}  ·  {state}"), fg(tone))];
    if let Some(last) = &drone.last {
        lines.push((format!("    {last}"), fg(theme::DIM)));
    }
    lines
}

/// The mark of a drone in a list that does not blink.
pub(super) fn mark(drone: &Drone) -> &'static str {
    if drone.end == DroneEnd::Failed && drone.ended_at.is_some() {
        return "✗";
    }
    match drone.source {
        DroneSource::Subagent => "◇",
        DroneSource::Command => "▷",
        DroneSource::Monitor => "◎",
        DroneSource::Program => "▫",
    }
}

/// Before the first listing, or when it failed.
pub(super) fn first_run(app: &App, buffer: &mut Buffer, body: Rect) {
    let (title, line) = match &app.snapshot.error {
        None => ("starting", "The daemon is reading Claude Code's sessions…"),
        Some(error) => ("no agent yet", error.as_str()),
    };
    let mut lines = vec![(String::new(), fg(theme::TEXT))];
    lines.extend(wrap(line, 74).into_iter().map(|l| (l, fg(theme::TEXT))));
    lines.push((String::new(), fg(theme::TEXT)));
    lines.push(("? keys    q quit".to_owned(), fg(theme::DIM)));
    let height = u16::try_from(lines.len() + 3).unwrap_or(u16::MAX);
    let inside = window(buffer, body, 80, height, title);
    write(buffer, inside, &lines);
}
