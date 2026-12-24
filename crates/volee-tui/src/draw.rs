//! The screen, as a function of the state. Everything is written straight
//! into a buffer, so that the loop can compare it with the one on the
//! terminal and write nothing when they are equal.

mod cards;
mod panel;
pub(crate) mod windows;

use std::fmt::Write as _;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{DecisionKind, Place, UiAgent};

use crate::act;
use crate::app::{App, CLOSED, Connection, Section, Status, View, Zone};
use crate::can::Do;
use crate::theme::{self, badge, bold, fg};

/// Under this many columns the rail opens over the view.
pub(crate) const NARROW: u16 = 100;
/// From this many columns on, the rail is wider and the Tree has a column of
/// what waits beside it.
pub(crate) const WIDE: u16 = 150;
/// From this many columns of view on, the Tree is drawn as cards.
pub(crate) const CARDS: u16 = 100;
/// The width of the column of what waits.
const COLUMN: u16 = 38;

/// Draws the whole screen.
pub fn draw(app: &mut App, buffer: &mut Buffer) {
    let area = buffer.area;
    app.width = area.width;
    app.hits.clear();
    app.talk_hits.clear();
    app.still();
    app.act.whole = None;
    let palette = app.look.palette();
    theme::activate(palette);
    screen(app, buffer);
    crate::popup::draw(app, buffer);
    crate::guard::draw(app, buffer);
    if app.look.painted() {
        // Another program's screen keeps its own colors.
        let popup = app.popup.as_ref().map(crate::popup::Popup::pane);
        let live = app.live.as_ref().map(crate::live::LiveView::pane);
        let others: Vec<Rect> = popup.into_iter().chain(live).collect();
        // A window over that screen is volee's own: it is painted.
        let over = app.watch.over.filter(|_| app.live.is_some());
        theme::paint(buffer, &palette, &others, over);
    }
}

fn screen(app: &mut App, buffer: &mut Buffer) {
    let area = buffer.area;
    if area.width < 30 || area.height < 10 {
        put(
            buffer,
            area.x,
            area.y,
            area.width,
            "volee: too small",
            fg(theme::TEXT),
        );
        return;
    }
    if app.live.is_some() {
        crate::live::draw::draw(app, buffer);
        return;
    }
    top(app, buffer, area);
    let status_y = area.bottom() - 1;
    let body = Rect::new(area.x, area.y + 3, area.width, area.height - 4);
    let asked = !app.snapshot.decisions.is_empty();
    let kept = !app.closed_missions().is_empty();
    if let Some(wizard) = &app.setup {
        let home = app.host.as_ref().map(|h| h.home()).unwrap_or_default();
        let context = crate::setup::view::Context {
            home: &home,
            command: &app.command,
            look: &app.look,
        };
        crate::setup::view::draw(wizard, &context, buffer, body);
    } else if app.snapshot.agents.is_empty()
        && app.view == View::Tree
        && !asked
        && !kept
        && app.connection != Connection::Connecting
    {
        // Nothing under a window: two frames one inside the other are noise.
        if app.snapshot.error.is_none() && app.snapshot.updated_at.is_some() {
            if app.overlay.is_none() {
                crate::teach::empty_tree(app, buffer, body);
            }
        } else {
            windows::first_run(app, buffer, body);
        }
    } else if app.connection == Connection::Connecting {
        put(
            buffer,
            3,
            body.y + 1,
            body.width.saturating_sub(3),
            "waiting for the daemon…",
            fg(theme::DIM),
        );
    } else {
        main(app, buffer, body);
    }
    status(app, buffer, Rect::new(area.x, status_y, area.width, 1));
    if app.setup.is_none() {
        act::draw::overlay(app, buffer, area);
    }
    if app.overlay.is_some() {
        windows::overlay(app, buffer, area);
    }
}

fn main(app: &mut App, buffer: &mut Buffer, body: Rect) {
    let panel_height = panel_height(body.height);
    let upper = Rect::new(body.x, body.y, body.width, body.height - panel_height);
    let lower = Rect::new(body.x, upper.bottom(), body.width, panel_height);
    let mut view = upper;
    if body.width >= NARROW {
        let width = if body.width >= WIDE { 32 } else { 26 };
        let left = Rect::new(upper.x, upper.y, width, upper.height);
        view = Rect::new(
            left.right() + 1,
            upper.y,
            upper.width - width - 1,
            upper.height,
        );
        rail_and_side(app, buffer, left);
        if app.view == View::Tree && body.width >= WIDE && !act::draw::takes_view(app) {
            let column = Rect::new(view.right() - COLUMN, view.y, COLUMN, view.height);
            view.width -= COLUMN;
            columns(app, buffer, column);
        }
    }
    if act::draw::takes_view(app) {
        act::draw::view(app, buffer, view);
    } else if app.view == View::All {
        all(app, buffer, view);
    } else {
        cards::tree(app, buffer, view);
    }
    // The whole request is in the panel: the keys may decide from here.
    if let Some(id) = panel::action(app, buffer, lower) {
        app.act.whole = Some(id);
    }
}

fn panel_height(body: u16) -> u16 {
    match body {
        0..=14 => 5,
        15..=21 => 7,
        22..=35 => 9,
        _ => 8,
    }
}

/// Writes `text` from `x`, cut with an ellipsis to `width` columns; returns
/// the column after it.
pub(crate) fn put(
    buffer: &mut Buffer,
    x: u16,
    y: u16,
    width: u16,
    text: &str,
    style: Style,
) -> u16 {
    let area = buffer.area;
    if width == 0 || y >= area.bottom() || x >= area.right() {
        return x;
    }
    let width = width.min(area.right() - x);
    let fitted = fit(text, usize::from(width));
    buffer.set_stringn(x, y, &fitted, usize::from(width), style);
    x + u16::try_from(fitted.width()).unwrap_or(width).min(width)
}

/// `text` on one line of at most `width` columns, without control characters:
/// names and commands come from agents.
pub(crate) fn fit(text: &str, width: usize) -> String {
    let clean: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if clean.width() <= width {
        return clean;
    }
    let mut cut = String::new();
    let mut used = 0;
    for c in clean.chars() {
        let w = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used + w + 1 > width {
            break;
        }
        used += w;
        cut.push(c);
    }
    cut.push('…');
    cut
}

/// How a frame is drawn: thick and lavender around what the arrows move in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Frame {
    Focused,
    Plain,
    Waiting,
}

/// A box with a title in its top edge; returns the inside.
pub(crate) fn boxed(buffer: &mut Buffer, area: Rect, title: &str, frame: Frame) -> Rect {
    if area.width < 2 || area.height < 2 {
        return Rect::new(area.x, area.y, 0, 0);
    }
    let (glyphs, style) = match frame {
        Frame::Focused => (["┏", "┓", "┗", "┛", "━", "┃"], fg(theme::LAVENDER)),
        Frame::Plain => (["╭", "╮", "╰", "╯", "─", "│"], fg(theme::FAINT)),
        Frame::Waiting => (["╭", "╮", "╰", "╯", "─", "│"], fg(theme::RED)),
    };
    let [tl, tr, bl, br, h, v] = glyphs;
    let right = area.right() - 1;
    let bottom = area.bottom() - 1;
    for x in area.x + 1..right {
        buffer[(x, area.y)].set_symbol(h).set_style(style);
        buffer[(x, bottom)].set_symbol(h).set_style(style);
    }
    for y in area.y + 1..bottom {
        buffer[(area.x, y)].set_symbol(v).set_style(style);
        buffer[(right, y)].set_symbol(v).set_style(style);
    }
    buffer[(area.x, area.y)].set_symbol(tl).set_style(style);
    buffer[(right, area.y)].set_symbol(tr).set_style(style);
    buffer[(area.x, bottom)].set_symbol(bl).set_style(style);
    buffer[(right, bottom)].set_symbol(br).set_style(style);
    if !title.is_empty() && area.width > 6 {
        let title_style = if frame == Frame::Plain {
            bold(theme::MAUVE)
        } else {
            style.add_modifier(ratatui::style::Modifier::BOLD)
        };
        put(
            buffer,
            area.x + 2,
            area.y,
            area.width - 4,
            &format!(" {title} "),
            title_style,
        );
    }
    Rect::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2)
}

fn top(app: &App, buffer: &mut Buffer, area: Rect) {
    let width = area.width;
    let mut x = put(buffer, area.x + 2, area.y, 7, "VOLEE", bold(theme::MAUVE)) + 3;
    for (index, view) in View::ALL.iter().enumerate() {
        let label = format!("{} {}", index + 1, view.name());
        let (label, style) = if *view == app.view {
            (format!("[{label}]"), bold(theme::LAVENDER))
        } else {
            (format!(" {label} "), fg(theme::DIM))
        };
        x = put(buffer, x, area.y, width.saturating_sub(x), &label, style) + 1;
    }
    let mut right = match &app.connection {
        Connection::Online if app.demo.is_some() => vec!["demo".to_owned()],
        Connection::Online => vec!["daemon ok".to_owned()],
        Connection::Connecting => vec!["connecting".to_owned()],
        Connection::Offline(_) => vec!["daemon unreachable".to_owned()],
    };
    if width < NARROW + 10 && app.demo.is_none() {
        right.clear();
    }
    right.extend(app.inside.map(str::to_owned));
    let right = right.join(" · ");
    let at = width.saturating_sub(u16::try_from(right.width()).unwrap_or(0) + 2);
    if at > x {
        put(buffer, at, area.y, width - at, &right, fg(theme::DIM));
    }
    counters(app, buffer, Rect::new(area.x, area.y + 1, width, 1));
    for x in area.x..area.right() {
        buffer[(x, area.y + 2)]
            .set_symbol("─")
            .set_style(fg(theme::FAINT));
    }
}

#[allow(clippy::too_many_lines)] // One line, read from left to right.
fn counters(app: &App, buffer: &mut Buffer, area: Rect) {
    if !banner(app, buffer, area) {
        counts(app, buffer, area);
    }
}

/// What takes the place of the counts; `false` when nothing does.
fn banner(app: &App, buffer: &mut Buffer, area: Rect) -> bool {
    match &app.connection {
        Connection::Offline(since) => {
            let text = format!(
                "daemon unreachable since {} ago · shown: the last picture · reconnecting",
                age(app.now - since)
            );
            put(
                buffer,
                area.x + 1,
                area.y,
                area.width - 1,
                &text,
                bold(theme::RED),
            );
            return true;
        }
        Connection::Connecting => return true,
        Connection::Online => {}
    }
    // An old window is told, whatever else the line would say (ADR 0029).
    if let Some(stale) = &app.stale {
        let text = stale.line(area.width.saturating_sub(10));
        let x = put(
            buffer,
            area.x + 1,
            area.y,
            7,
            " STALE ",
            badge(theme::YELLOW),
        ) + 1;
        put(
            buffer,
            x,
            area.y,
            area.right().saturating_sub(x),
            &text,
            bold(theme::YELLOW),
        );
        return true;
    }
    if app.setup.as_ref().is_some_and(|s| s.nothing_written()) {
        put(
            buffer,
            area.x + 1,
            area.y,
            area.width - 1,
            "setup · nothing has been written",
            fg(theme::DIM),
        );
        return true;
    }
    if app.demo.is_some() {
        put(
            buffer,
            area.x + 1,
            area.y,
            area.width - 1,
            "DEMO · invented agents · no daemon, no Claude, no quota · q leaves",
            bold(theme::YELLOW),
        );
        return true;
    }
    if let Some(error) = &app.snapshot.error {
        put(
            buffer,
            area.x + 1,
            area.y,
            area.width - 1,
            error,
            fg(theme::PEACH),
        );
        return true;
    }
    false
}

/// What waits for the person and what is finished and unread, first in the
/// header; returns where it ends.
fn for_you(app: &App, buffer: &mut Buffer, area: Rect) -> u16 {
    let waiting = app
        .snapshot
        .agents
        .iter()
        .filter(|a| a.alive && app.status(a).waits_for_you())
        .count();
    let to_read = app
        .snapshot
        .agents
        .iter()
        .filter(|a| app.own_status(a) == Status::Finished)
        .count();
    let mut x = area.x + 1;
    x = if waiting == 0 && to_read > 0 {
        put(
            buffer,
            x,
            area.y,
            area.width,
            &format!("✓ {to_read} to read"),
            bold(theme::GREEN),
        )
    } else if waiting == 0 {
        put(
            buffer,
            x,
            area.y,
            area.width,
            "✓ nothing waits for you",
            fg(theme::GREEN),
        )
    } else {
        let verb = if waiting == 1 { "waits" } else { "wait" };
        put(
            buffer,
            x,
            area.y,
            area.width,
            &format!("◉ {waiting} {verb} for you"),
            bold(app.pulse(theme::RED.into(), 1_400)),
        )
    };
    if waiting > 0 && to_read > 0 {
        let words = format!(" · {to_read} to read");
        x = put(buffer, x, area.y, area.width, &words, fg(theme::GREEN));
    }
    x
}

fn counts(app: &App, buffer: &mut Buffer, area: Rect) {
    let agents: Vec<&UiAgent> = app.snapshot.agents.iter().filter(|a| a.alive).collect();
    let mut x = for_you(app, buffer, area);
    if app.snapshot.agents.is_empty() {
        put(
            buffer,
            x,
            area.y,
            area.right().saturating_sub(x),
            " · no session open",
            fg(theme::GREEN),
        );
        return;
    }
    // Outside the first start, the sessions nobody ranked are counted, with
    // the key that ranks them.
    let without = app.without_role().len();
    if without > 0 && !app.newcomer() {
        let mut band = format!("◇ {without} without a role");
        if app.can_press(Do::Link).is_ok() {
            let _ = write!(band, "  ·  {} links them", crate::gestures::LINK.label());
        }
        x = put(buffer, x + 3, area.y, area.width, &band, fg(theme::MAUVE));
    }
    let place = |place: Place| agents.iter().filter(|a| a.place == place).count();
    let subagents = agents
        .iter()
        .flat_map(|a| &a.drones)
        .filter(|s| s.ended_at.is_none())
        .count();
    let own = agents.iter().filter(|a| a.place == Place::Own).count();
    let pull_requests = agents
        .iter()
        .filter(|a| a.changes.is_some_and(|c| c.pull_request.is_some()))
        .count();
    let parts: Vec<String> = [
        ("leads", place(Place::Lead)),
        ("missions", place(Place::Mission)),
        ("workers", place(Place::Worker)),
        ("launched", subagents),
        ("on their own", own),
        ("PR", pull_requests),
    ]
    .into_iter()
    .filter(|(_, n)| *n > 0)
    .map(|(name, n)| format!("{name} {n}"))
    .collect();
    // Whole counters only: one that does not fit is left out, never cut.
    let room = usize::from(area.right().saturating_sub(x + 5));
    let mut shown = String::new();
    for part in &parts {
        let next = if shown.is_empty() {
            part.clone()
        } else {
            format!("{shown}  ·  {part}")
        };
        if next.chars().count() > room {
            break;
        }
        shown = next;
    }
    put(
        buffer,
        x + 5,
        area.y,
        area.right().saturating_sub(x + 5),
        &shown,
        fg(theme::DIM),
    );
}

/// The rail, and on a wide screen the panel of the selection under it.
fn rail_and_side(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let closed = app.closed_missions().len();
    let closed = match closed {
        0 => 0,
        n if app.closed_unfolded() => 1 + 2 * n,
        _ => 1,
    };
    let entries: usize = Section::ALL
        .iter()
        .map(|s| app.section(*s).len() + if *s == Section::Missions { closed } else { 0 })
        .filter(|n| *n > 0)
        .map(|n| n + 2)
        .sum();
    let side = app.width >= WIDE && area.height >= 26;
    let height = if side {
        u16::try_from(entries + 3)
            .unwrap_or(u16::MAX)
            .clamp(12, area.height - 14)
    } else {
        area.height
    };
    rail(app, buffer, Rect::new(area.x, area.y, area.width, height));
    if side {
        panel::side(
            app,
            buffer,
            Rect::new(area.x, area.y + height, area.width, area.height - height),
        );
    }
}

pub(crate) fn color(status: Status) -> ratatui::style::Color {
    match status {
        Status::Permission
        | Status::Question
        | Status::Waiting
        | Status::Waits(_)
        | Status::Failed => theme::RED.into(),
        Status::Finished => theme::GREEN.into(),
        Status::Working => theme::BLUE.into(),
        Status::Idle | Status::Merged | Status::Gone => theme::DIM.into(),
    }
}

/// The glyph of a status; an agent at work spins.
pub(crate) fn glyph(app: &App, status: Status) -> &'static str {
    if status == Status::Working {
        app.spinner(status.glyph())
    } else {
        status.glyph()
    }
}

// One row per kind of line, read from top to bottom.
#[allow(clippy::too_many_lines)]
pub(crate) fn rail(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let focused = app.zone == Zone::Rail || app.overlay == Some(crate::app::Overlay::Rail);
    let frame = if focused {
        Frame::Focused
    } else {
        Frame::Plain
    };
    let inside = boxed(buffer, area, "RAIL", frame);
    if inside.width < 4 {
        return;
    }
    put(
        buffer,
        area.x + 2,
        area.bottom() - 1,
        area.width - 4,
        " ? keys ",
        fg(theme::DIM),
    );
    // Which line the selection is on, to scroll to it.
    let mut lines: Vec<Line> = Vec::new();
    for section in Section::ALL {
        let agents = app.section(section);
        let closed = if section == Section::Missions {
            app.closed_missions()
        } else {
            Vec::new()
        };
        if agents.is_empty() && closed.is_empty() {
            continue;
        }
        if !lines.is_empty() {
            lines.push(Line::Blank);
        }
        let folded = app.folded.contains(&section);
        lines.push(Line::Head(section, folded, agents.len()));
        if !folded {
            lines.extend(agents.iter().map(|a| Line::Agent(a.session_id.clone())));
            if !closed.is_empty() {
                let unfolded = app.closed_unfolded();
                lines.push(Line::Closed(unfolded, closed.len()));
                for mission in closed.iter().filter(|_| unfolded) {
                    let day = mission.closed_on.as_deref().unwrap_or_default();
                    lines.push(Line::Note(
                        format!("{day} {}", mission.name),
                        theme::TEXT.into(),
                    ));
                    let summary = mission.summary.clone().unwrap_or_default();
                    lines.push(Line::Note(format!("  {summary}"), theme::DIM.into()));
                }
            }
        }
    }
    let at = lines
        .iter()
        .position(|l| match l {
            Line::Agent(id) => Some(id) == app.selected.as_ref(),
            Line::Closed(..) => app.selected.as_deref() == Some(CLOSED),
            _ => false,
        })
        .unwrap_or(0);
    let skip = (at + 1).saturating_sub(usize::from(inside.height));
    let mut hits = Vec::new();
    for (row, line) in lines
        .iter()
        .skip(skip)
        .take(usize::from(inside.height))
        .enumerate()
    {
        let y = inside.y + u16::try_from(row).unwrap_or(0);
        match line {
            Line::Blank => {}
            Line::Note(text, note_color) => {
                put(
                    buffer,
                    inside.x + 5,
                    y,
                    inside.width.saturating_sub(6),
                    text,
                    fg(*note_color),
                );
            }
            Line::Closed(unfolded, count) => {
                let selected = app.selected.as_deref() == Some(CLOSED);
                if selected {
                    put(buffer, inside.x, y, 1, "▸", bold(theme::LAVENDER));
                }
                let mark = if *unfolded { "▾" } else { "▸" };
                put(
                    buffer,
                    inside.x + 3,
                    y,
                    inside.width.saturating_sub(4),
                    &format!("{mark} closed ({count})"),
                    if selected {
                        bold(theme::LAVENDER)
                    } else {
                        fg(theme::DIM)
                    },
                );
                hits.push((Rect::new(inside.x, y, inside.width, 1), CLOSED.to_owned()));
            }
            Line::Head(section, folded, count) => {
                let mark = if *folded { "▸" } else { "▾" };
                let mut text = format!("{mark} {}", section.title());
                if *folded && *count > 0 {
                    text = format!("{text} {count}");
                }
                let x = put(
                    buffer,
                    inside.x + 1,
                    y,
                    inside.width - 1,
                    &text,
                    bold(theme::MAUVE),
                );
                for x in x + 1..inside.right().saturating_sub(1) {
                    buffer[(x, y)].set_symbol("─").set_style(fg(theme::FAINT));
                }
            }
            Line::Agent(id) => {
                let Some(agent) = app.agent(id) else {
                    continue;
                };
                let selected = Some(id) == app.selected.as_ref();
                let status = app.status(agent);
                let lead = matches!(agent.place, Place::Lead | Place::Mission);
                let mark = if lead { "◆" } else { glyph(app, status) };
                if selected {
                    put(buffer, inside.x, y, 1, "▸", bold(theme::LAVENDER));
                }
                let name_style = if selected {
                    bold(theme::LAVENDER)
                } else {
                    fg(theme::TEXT)
                };
                put(
                    buffer,
                    inside.x + 3,
                    y,
                    1,
                    mark,
                    fg(if lead {
                        theme::MAUVE.into()
                    } else {
                        color(status)
                    }),
                );
                put(
                    buffer,
                    inside.x + 5,
                    y,
                    inside.width.saturating_sub(8),
                    &App::name(agent),
                    name_style,
                );
                let (badge, badge_color) = if app.calls(agent) {
                    ("◉", app.pulse(theme::RED.into(), 1_000))
                } else if status == Status::Working {
                    (app.spinner("●"), color(status))
                } else {
                    ("○", color(status))
                };
                put(buffer, inside.right() - 2, y, 1, badge, fg(badge_color));
                let waits = |state: Option<volee_proto::notice::NoticeState>| {
                    state == Some(volee_proto::notice::NoticeState::Waiting)
                };
                if waits(agent.role_notice.as_ref().map(|n| n.state))
                    || waits(agent.report.as_ref().map(|r| r.state))
                {
                    put(buffer, inside.right() - 4, y, 1, "✉", fg(theme::YELLOW));
                } else if agent.report.as_ref().map(|r| r.state)
                    == Some(volee_proto::notice::NoticeState::NotDelivered)
                {
                    put(buffer, inside.right() - 4, y, 1, "✉", fg(theme::RED));
                }
                hits.push((Rect::new(inside.x, y, inside.width, 1), id.clone()));
            }
        }
    }
    app.hits.extend(hits);
}

enum Line {
    Blank,
    Head(Section, bool, usize),
    Agent(String),
    /// The count of closed missions, and whether they are unfolded.
    Closed(bool, usize),
    Note(String, ratatui::style::Color),
}

/// The column beside the Tree: what waits for you, and what to read.
fn columns(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let frame = if app.zone == Zone::Column {
        Frame::Focused
    } else {
        Frame::Plain
    };
    let inside = boxed(buffer, area, "FOR YOU", frame);
    let (waiting, finished) = app.column();
    let width = inside.width.saturating_sub(2);
    let mut y = inside.y;
    let mut hits = Vec::new();
    let groups = [
        ("◉ WAITING FOR YOU", theme::RED, waiting),
        ("✓ TO READ", theme::GREEN, finished),
    ];
    for (title, title_color, agents) in groups {
        if y >= inside.bottom() {
            break;
        }
        put(
            buffer,
            inside.x + 1,
            y,
            width,
            &format!("{title} · {}", agents.len()),
            bold(title_color),
        );
        y += 1;
        for agent in agents {
            if y + 1 >= inside.bottom() {
                break;
            }
            let selected =
                app.zone == Zone::Column && app.selected.as_ref() == Some(&agent.session_id);
            let style = if selected {
                bold(theme::LAVENDER)
            } else {
                fg(theme::TEXT)
            };
            let status = app.status(agent);
            put(buffer, inside.x + 1, y, 13, &App::name(agent), style);
            put(
                buffer,
                inside.x + 15,
                y,
                13,
                &status.words(),
                fg(color(status)),
            );
            let since = agent.since.map(|at| age(app.now - at)).unwrap_or_default();
            put(buffer, inside.x + 29, y, 7, &since, fg(theme::DIM));
            let detail = if status.waits_for_you() {
                app.decision(&agent.session_id)
                    .map(|d| d.summary.clone())
                    .or_else(|| {
                        panel::expired_question(app, agent)
                            .map(|_| "answer in its terminal (↵)".to_owned())
                    })
                    .or_else(|| agent.doing.clone())
                    .or_else(|| agent.waiting_for.clone())
                    .unwrap_or_default()
            } else {
                changes(agent)
            };
            put(
                buffer,
                inside.x + 3,
                y + 1,
                width.saturating_sub(2),
                &detail,
                fg(theme::DIM),
            );
            hits.push((
                Rect::new(inside.x, y, inside.width, 2),
                agent.session_id.clone(),
            ));
            y += 2;
        }
        y += 1;
    }
    app.hits.extend(hits);
}

/// The branch a merged work went into: its base, unless it is known to have
/// gone elsewhere.
pub(crate) fn merged_into(agent: &UiAgent) -> Option<&str> {
    agent.merged_into.as_deref().or(agent.base.as_deref())
}

/// `+212 −18 ↑3`, `merged → main e632641`, `no commit`, or nothing outside a
/// repository.
pub(crate) fn changes(agent: &UiAgent) -> String {
    let Some(changes) = agent.changes else {
        return String::new();
    };
    // Merged, it has nothing left against its base: say that, not that it
    // did nothing. A pull request merged by squash leaves commits ahead.
    let merged = changes
        .merged
        .then(|| agent.merged_commit.as_ref().zip(merged_into(agent)))
        .flatten();
    if let Some((commit, base)) = merged {
        let dirty = if changes.dirty { " dirty" } else { "" };
        return format!("merged → {base} {commit}{dirty}");
    }
    if changes.files == 0 && changes.ahead == 0 {
        return if changes.dirty {
            "dirty".to_owned()
        } else {
            "no commit".to_owned()
        };
    }
    let mut text = format!("+{} −{}", changes.insertions, changes.deletions);
    if changes.ahead > 0 {
        text = format!("{text} ↑{}", changes.ahead);
    }
    if changes.dirty {
        text.push_str(" dirty");
    }
    text
}

/// [`changes`] in a column of `width`: a merged work that does not fit
/// leaves out its commit rather than the branch it went into.
pub(crate) fn changes_within(agent: &UiAgent, width: u16) -> String {
    let full = changes(agent);
    let commit = agent
        .merged_commit
        .as_ref()
        .map(|commit| format!(" {commit}"));
    match commit {
        Some(commit) if full.width() > usize::from(width) => full.replace(&commit, ""),
        _ => full,
    }
}

/// An age in minutes, hours or days: the only times shown.
pub(crate) fn age(millis: i64) -> String {
    let minutes = millis.max(0) / 60_000;
    match minutes {
        0 => "<1 m".to_owned(),
        1..=59 => format!("{minutes} min"),
        60..=1439 => format!("{} h", minutes / 60),
        _ => format!("{} d", minutes / 1440),
    }
}

pub(crate) fn since(app: &App, agent: &UiAgent) -> String {
    agent.since.map(|at| age(app.now - at)).unwrap_or_default()
}

pub(crate) fn percent(agent: &UiAgent) -> String {
    agent
        .context_percent
        .map_or_else(|| "?".to_owned(), |p| format!("{p}%"))
}

/// One line per agent, the most urgent first.
#[allow(clippy::too_many_lines)] // One table, read from top to bottom.
fn all(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let frame = if app.zone == Zone::View {
        Frame::Focused
    } else {
        Frame::Plain
    };
    let count = app.urgent().len();
    let inside = boxed(buffer, area, &format!("ALL · {count}"), frame);
    if area.width > 40 {
        put(
            buffer,
            area.right() - 22,
            area.y,
            20,
            " most urgent first ",
            fg(theme::DIM),
        );
    }
    if inside.height < 3 {
        return;
    }
    let room = inside.width.saturating_sub(4);
    // Columns in the order shown; the optional ones are dropped first.
    let mut columns: Vec<(&str, u16, bool)> = vec![
        ("NAME", 18, true),
        ("ROLE", 11, false),
        ("STATE", 13, true),
        ("SINCE", 8, true),
        ("REPOSITORY", 16, true),
        ("BRANCH", 20, false),
        ("MODEL", 11, false),
        ("CTX", 6, true),
        ("CHANGES", 15, true),
        ("WHERE", 20, false),
    ];
    let order = ["WHERE", "ROLE", "BRANCH", "MODEL"];
    let width = |c: &[(&str, u16, bool)]| c.iter().map(|c| c.1).sum::<u16>();
    for name in order {
        if width(&columns) <= room {
            break;
        }
        columns.retain(|c| c.0 != name);
    }
    if width(&columns) < room {
        // What is left goes to the name.
        columns[0].1 += (room - width(&columns)).min(14);
    }
    let mut x = inside.x + 4;
    for (title, w, _) in &columns {
        put(buffer, x, inside.y, *w, title, bold(theme::MAUVE));
        x = x.saturating_add(*w);
    }
    let agents = app.urgent();
    let taught = if app.newcomer() && !agents.is_empty() {
        crate::teach::first_sessions(usize::from(inside.width.saturating_sub(4).min(90)))
    } else {
        Vec::new()
    };
    // The list keeps three rows at least; the lines take what is left.
    let under = u16::try_from(taught.len() + 1).unwrap_or(0);
    let under = if inside.height >= under + 5 && !taught.is_empty() {
        under
    } else {
        0
    };
    let visible = usize::from(inside.height - 2 - under);
    let at = agents
        .iter()
        .position(|a| Some(&a.session_id) == app.selected.as_ref())
        .unwrap_or(0);
    let skip = (at + 1).saturating_sub(visible);
    let mut hits = Vec::new();
    for (row, agent) in agents.iter().skip(skip).take(visible).enumerate() {
        let y = inside.y + 2 + u16::try_from(row).unwrap_or(0);
        let selected = Some(&agent.session_id) == app.selected.as_ref();
        let status = app.status(agent);
        if selected {
            put(buffer, inside.x, y, 1, "▸", bold(theme::LAVENDER));
        }
        put(
            buffer,
            inside.x + 2,
            y,
            1,
            glyph(app, status),
            fg(app.call_of(agent, status).unwrap_or_else(|| color(status))),
        );
        let mut x = inside.x + 4;
        for (title, w, _) in &columns {
            let (text, style) = match *title {
                "NAME" => (
                    App::name(agent),
                    if selected {
                        bold(theme::LAVENDER)
                    } else {
                        fg(theme::TEXT)
                    },
                ),
                "ROLE" => (role(agent).to_owned(), fg(theme::DIM)),
                "STATE" => (status.words(), fg(color(status))),
                "SINCE" => (since(app, agent), fg(theme::DIM)),
                "REPOSITORY" => (place_of(agent), fg(theme::TEXT)),
                "BRANCH" => (agent.branch.clone().unwrap_or_default(), fg(theme::TEXT)),
                "MODEL" => (agent.model.clone().unwrap_or_default(), fg(theme::DIM)),
                "CTX" => (percent(agent), fg(theme::DIM)),
                "CHANGES" => (changes_within(agent, w.saturating_sub(1)), fg(theme::TEXT)),
                _ => (
                    if agent.background {
                        "background".to_owned()
                    } else {
                        agent.mission.clone().unwrap_or_default()
                    },
                    fg(theme::DIM),
                ),
            };
            put(
                buffer,
                x,
                y,
                w.saturating_sub(1).min(inside.right().saturating_sub(x)),
                &text,
                style,
            );
            x = x.saturating_add(*w);
        }
        hits.push((
            Rect::new(inside.x, y, inside.width, 1),
            agent.session_id.clone(),
        ));
    }
    app.hits.extend(hits);
    if under > 0 {
        let rows = u16::try_from(app.urgent().len().min(visible)).unwrap_or(0);
        let top = inside.y + 3 + rows;
        for (row, line) in taught.iter().enumerate() {
            let y = top + u16::try_from(row).unwrap_or(0);
            let width = inside.width.saturating_sub(2);
            put(buffer, inside.x + 2, y, width, line, fg(theme::DIM));
        }
    }
}

/// The repository, or the directory of a session outside any.
pub(crate) fn place_of(agent: &UiAgent) -> String {
    agent.repo.clone().unwrap_or_else(|| {
        agent
            .cwd
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    })
}

pub(crate) fn role(agent: &UiAgent) -> &'static str {
    match agent.place {
        Place::Lead => "lead",
        Place::Mission => "mission",
        Place::Worker => "worker",
        Place::Own => "on its own",
    }
}

/// The status line while the setup is open.
fn setup_status(wizard: &crate::setup::Wizard, buffer: &mut Buffer, area: Rect) {
    let x = put(
        buffer,
        area.x + 1,
        area.y,
        12,
        " SETUP ",
        badge(theme::YELLOW),
    ) + 2;
    let (subject, keys) = crate::setup::view::status(wizard);
    let x = put(buffer, x, area.y, area.width / 2, &subject, fg(theme::TEXT)) + 2;
    let width = u16::try_from(keys.width()).unwrap_or(0);
    let at = area.right().saturating_sub(width + 2).max(x);
    put(
        buffer,
        at,
        area.y,
        area.right().saturating_sub(at),
        keys,
        fg(theme::DIM),
    );
}

#[allow(clippy::too_many_lines)] // One line, its keys chosen from top to bottom.
fn status(app: &App, buffer: &mut Buffer, area: Rect) {
    if let Some(wizard) = &app.setup
        && app.overlay.is_none()
        && !matches!(app.connection, Connection::Offline(_))
    {
        setup_status(wizard, buffer, area);
        return;
    }
    let acting = act::draw::status(app).filter(|_| app.overlay.is_none());
    // A new user's line carries four keys at most.
    let newcomer = app.newcomer()
        && !app.snapshot.agents.is_empty()
        && app.overlay.is_none()
        && !app.filtering
        && app.filter.is_empty()
        && acting.is_none();
    let asked = app.selected.as_deref().and_then(|id| app.decision(id));
    let (mode, mode_color) = match (&app.connection, &app.overlay) {
        (Connection::Offline(_), _) => ("OFFLINE".to_owned(), theme::RED.into()),
        (_, Some(crate::app::Overlay::Told(_))) => ("SEE".to_owned(), theme::YELLOW.into()),
        (_, Some(crate::app::Overlay::New(_))) => ("NEW".to_owned(), theme::YELLOW.into()),
        (_, Some(crate::app::Overlay::Themes(_))) => ("THEME".to_owned(), theme::YELLOW.into()),
        (_, Some(crate::app::Overlay::Sound(_))) => ("SOUND".to_owned(), theme::YELLOW.into()),
        (_, Some(crate::app::Overlay::Leader(_))) => ("MENU".to_owned(), theme::YELLOW.into()),
        (_, Some(crate::app::Overlay::Link(_))) => ("LINK".to_owned(), theme::YELLOW.into()),
        (_, Some(crate::app::Overlay::Diff(_))) => ("DIFF".to_owned(), theme::YELLOW.into()),
        (_, Some(crate::app::Overlay::Update(_))) => ("UPDATE".to_owned(), theme::YELLOW.into()),
        _ if app.filtering => ("FILTER".to_owned(), theme::YELLOW.into()),
        _ => acting.map_or_else(
            || match asked {
                _ if app.demo.is_some() => ("DEMO".to_owned(), theme::YELLOW.into()),
                Some(_) if newcomer => ("DECIDE".to_owned(), theme::RED.into()),
                _ => (app.view.name().to_uppercase(), theme::LAVENDER.into()),
            },
            |(mode, color, _)| (mode.to_owned(), color),
        ),
    };
    let mut x = put(
        buffer,
        area.x + 1,
        area.y,
        12,
        &format!(" {mode} "),
        badge(mode_color),
    ) + 2;
    // An answer takes the line until the next key, and what volee is doing
    // until it is done, unless a window already says it.
    let doing = app
        .act
        .busy
        .filter(|_| matches!(app.act.mode, act::Mode::None) && app.view != View::Worktrees);
    if let Some(note) = app.note.as_deref().or(doing) {
        let room = area.right().saturating_sub(x);
        put(buffer, x, area.y, room, note, fg(theme::YELLOW));
        return;
    }
    let subject = if app.filtering || !app.filter.is_empty() {
        format!("/{}{}", app.filter, if app.filtering { "▏" } else { "" })
    } else if app.snapshot.agents.is_empty() {
        "no agent".to_owned()
    } else {
        app.selected_agent().map(App::name).unwrap_or_default()
    };
    x = put(buffer, x, area.y, area.width / 3, &subject, fg(theme::TEXT)) + 2;
    let mut keys: Vec<String> = Vec::new();
    if let Some((_, _, hint)) = acting {
        keys.push(hint.to_owned());
    } else if matches!(app.overlay, Some(crate::app::Overlay::Leader(_))) {
        keys.push("esc close   ⌫ back".to_owned());
    } else if matches!(
        app.overlay,
        Some(crate::app::Overlay::Themes(_) | crate::app::Overlay::Sound(_))
    ) {
        keys.push("↵ keep   esc back".to_owned());
    } else if app.overlay.is_some() {
        keys.push("esc close".to_owned());
    } else if app.filtering {
        keys.push("↵ keep   esc clear".to_owned());
    } else if let Some(held) = asked
        && (newcomer || app.demo.is_some())
    {
        // Four keys: the demo's `q` takes the place of `↵`.
        let (line, ends): (&[(&str, Do)], &[&str]) = match held.kind {
            DecisionKind::Permission if app.demo.is_some() => (
                &[("y allow", Do::Allow), ("n deny", Do::Deny)],
                &["? help", "q quit"],
            ),
            DecisionKind::Permission => (
                &[
                    ("y allow", Do::Allow),
                    ("n deny", Do::Deny),
                    ("↵ view", Do::View),
                ],
                &["? help"],
            ),
            DecisionKind::Question => (
                &[("o answer", Do::Open), ("↵ view", Do::View)],
                &["? help", "q quit"],
            ),
        };
        let line = app.offered(line);
        keys.extend(line.iter().chain(ends).map(|&key| key.to_owned()));
    } else if app.snapshot.agents.is_empty() && app.view == View::Tree {
        let new = format!(
            "{} new",
            crate::leader::sequence(crate::leader::Act::NewWorker)
        );
        let setup = format!(
            "{} setup",
            crate::leader::sequence(crate::leader::Act::Setup)
        );
        let line = app.offered(&[(&new, Do::New), (&setup, Do::Setup)]);
        keys.extend(line.into_iter().map(str::to_owned));
        keys.extend([
            format!("{} help", crate::gestures::HELP.label()),
            "q quit".to_owned(),
        ]);
    } else if newcomer {
        keys.extend(
            app.offered(&[("↵ view", Do::View)])
                .into_iter()
                .map(str::to_owned),
        );
        keys.extend([
            format!("{} menu", crate::gestures::MENU.label()),
            "? help".to_owned(),
            "q quit".to_owned(),
        ]);
    } else {
        let hidden = app.hidden();
        if hidden > 0 {
            keys.push(format!(". {hidden} hidden"));
        }
        if !app.snapshot.agents.is_empty() {
            let there = app.there().map(|there| format!("p view in {there}"));
            let mut line = vec![
                ("↵ view", Do::View),
                (there.as_deref().unwrap_or_default(), Do::There),
                ("o open", Do::Open),
            ];
            if area.width >= if app.there().is_some() { 110 } else { 90 } {
                line.push(("/ filter", Do::Filter));
            }
            keys.extend(app.offered(&line).into_iter().map(str::to_owned));
        }
        keys.push(format!("{} menu", crate::gestures::MENU.label()));
        keys.push("? help".to_owned());
        keys.push("q quit".to_owned());
    }
    let mut keys = keys.join("   ");
    if app.demo.is_some() {
        keys = keys.replace("q quit", "q leave");
    }
    let width = u16::try_from(keys.width()).unwrap_or(0);
    let at = area.right().saturating_sub(width + 2).max(x);
    put(
        buffer,
        at,
        area.y,
        area.right().saturating_sub(at),
        &keys,
        fg(theme::DIM),
    );
}
