//! The screen, as a function of the state. Everything is written straight
//! into a buffer, so that the loop can compare it with the one on the
//! terminal and write nothing when they are equal.

pub(crate) mod cards;
pub(crate) mod panel;
pub(crate) mod sentences;
mod table;
pub(crate) mod windows;
pub(crate) mod zoom;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use volee_proto::letters::LetterState;
use volee_proto::ui::{DecisionKind, OnMission, Place, UiAgent};

use crate::act;
use crate::app::{App, CLOSED, Connection, Section, Status, View, Zone};
use crate::can::Do;
use crate::select::map;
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
    app.inbox.hits.clear();
    app.still();
    app.act.whole = None;
    map::clear();
    windows::none_open();
    // Under every panel: the lines of the header, the body, the last line.
    if area.height > 4 {
        for y in [0, 1, area.height - 1] {
            map::bare(Rect::new(area.x, area.y + y, area.width, 1));
        }
        map::bare(Rect::new(area.x, area.y + 3, area.width, area.height - 4));
    }
    let palette = app.look.palette();
    theme::activate(palette);
    screen(app, buffer);
    crate::popup::draw(app, buffer);
    let popup = app.popup.as_ref().map(crate::popup::Popup::pane);
    let live = app.live.as_ref().map(crate::live::LiveView::pane);
    let conversation = app.live.as_ref().and_then(|view| view.window);
    if let Some(lit) = windows::fades() {
        let terminal = app.look.on_terminal();
        theme::fade(buffer, lit, app.look.colorless, |at| {
            if live.is_some_and(|pane| pane.contains(at)) {
                terminal
            } else {
                palette
            }
        });
    }
    crate::guard::draw(app, buffer);
    if app.look.painted() {
        // Another program's screen keeps its own colors, and a window over it
        // is volee's own.
        let over = windows::open().filter(|at| Some(*at) != conversation);
        theme::paint(buffer, &palette, |at| {
            popup.is_some_and(|pane| pane.contains(at))
                || live.is_some_and(|pane| pane.contains(at))
                    && !over.is_some_and(|window| window.contains(at))
        });
    }
    if app.look.colorless {
        theme::uncolor(buffer);
    }
}

pub(crate) fn screen(app: &mut App, buffer: &mut Buffer) {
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
    if app.birds_shown() {
        crate::aviary::draw(app, buffer);
        return;
    }
    app.inbox.low = top(app, buffer, area);
    let status_y = area.bottom() - 1;
    let body = Rect::new(area.x, area.y + 3, area.width, area.height - 4);
    let asked = app.cards().next().is_some();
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
    // What came of an action takes the place of the panel on a small screen.
    let reads = matches!(app.act.mode, act::Mode::Next(_)) && body.height < 36;
    let chrome = crate::layout::chrome(app.view, !reads && panel::serves(app));
    let panel_height = if chrome.panel {
        panel::lines(app, body.width).min(panel_most(body.height))
    } else {
        0
    };
    app.zoom.panel = panel_height;
    let upper = Rect::new(body.x, body.y, body.width, body.height - panel_height);
    let lower = Rect::new(body.x, upper.bottom(), body.width, panel_height);
    let mut view = upper;
    if chrome.rail && body.width >= NARROW {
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
        table::all(app, buffer, view);
    } else {
        cards::tree(app, buffer, view);
    }
    // The whole request is in the panel: the keys may decide from here.
    if !chrome.panel {
        return;
    }
    if let Some(id) = panel::action(app, buffer, lower) {
        app.act.whole = Some(id);
    }
}

fn size(columns: usize) -> u16 {
    u16::try_from(columns).unwrap_or(u16::MAX)
}

/// The most lines the panel takes of `body`: what is longer opens with `o`.
fn panel_most(body: u16) -> u16 {
    (body * 2 / 5).max(5)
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
    let (text, joint) = map::unmarked(text);
    let fitted = fit(text, usize::from(width));
    buffer.set_stringn(x, y, &fitted, usize::from(width), style);
    let end = x + u16::try_from(fitted.width()).unwrap_or(width).min(width);
    map::wrote(end, y, text, width, joint);
    end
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

/// How a frame is drawn: thick and lavender around what the arrows move in,
/// double around a window, which no panel is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Frame {
    Focused,
    Plain,
    Waiting,
    /// A window over the screen.
    Window,
    /// A window that asks to confirm a loss.
    Loss,
}

const DOUBLE: [&str; 6] = ["╔", "╗", "╚", "╝", "═", "║"];

/// A box with a title in its top edge, noted as a panel; returns the inside.
pub(crate) fn boxed(buffer: &mut Buffer, area: Rect, title: &str, frame: Frame) -> Rect {
    let inside = aside(buffer, area, title, frame);
    map::framed(area, inside);
    inside
}

/// The same box on a buffer that is not the screen: whoever copies it there
/// notes where it went.
pub(crate) fn aside(buffer: &mut Buffer, area: Rect, title: &str, frame: Frame) -> Rect {
    if area.width < 2 || area.height < 2 {
        return Rect::new(area.x, area.y, 0, 0);
    }
    let (glyphs, style) = match frame {
        Frame::Focused => (["┏", "┓", "┗", "┛", "━", "┃"], fg(theme::LAVENDER)),
        Frame::Plain => (["╭", "╮", "╰", "╯", "─", "│"], fg(theme::FAINT)),
        Frame::Waiting => (["╭", "╮", "╰", "╯", "─", "│"], fg(theme::RED)),
        Frame::Window => (DOUBLE, fg(theme::MAUVE)),
        Frame::Loss => (DOUBLE, fg(theme::RED)),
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
        let title_style = match frame {
            Frame::Plain => bold(theme::MAUVE),
            Frame::Window => badge(theme::MAUVE),
            Frame::Loss => badge(theme::RED),
            Frame::Focused | Frame::Waiting => style.add_modifier(ratatui::style::Modifier::BOLD),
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

/// The three lines of the header; whether a banner took the second one.
fn top(app: &App, buffer: &mut Buffer, area: Rect) -> bool {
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
    let line = Rect::new(area.x, area.y + 1, width, 1);
    let bannered = banner(app, buffer, line);
    if app.view == View::Messages && app.setup.is_none() {
        // Its tabs and its counts go there.
        if bannered {
            return true;
        }
        let words = wrong(app).join(" · ");
        if words.is_empty() {
            return false;
        }
        put(
            buffer,
            line.x + 1,
            line.y,
            width,
            &words,
            bold(theme::YELLOW),
        );
        return true;
    }
    if !bannered {
        counts(app, buffer, line);
    }
    for x in area.x..area.right() {
        buffer[(x, area.y + 2)]
            .set_symbol("─")
            .set_style(fg(theme::FAINT));
    }
    bannered
}

/// What is wrong on this machine, said as long as it is.
fn wrong(app: &App) -> Vec<String> {
    let disk = app.snapshot.disk_low;
    let disk = disk.map(|free| format!("only {free} GB free"));
    disk.into_iter()
        .chain(app.snapshot.unreadable.clone())
        .collect()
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
    let (waiting, to_read) = app.counts();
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
    } else if waiting == 0 && app.to_start() > 0 {
        let words = format!("○ {} next", app.to_start());
        put(buffer, x, area.y, area.width, &words, bold(theme::TEXT))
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
    for words in wrong(app) {
        let words = format!(" · {words}");
        x = put(buffer, x, area.y, area.width, &words, bold(theme::YELLOW));
    }
    // A right of the person's, which nothing proves that they gave (ADR 0066): said
    // as long as it is on, with what takes it back: the key, or their own file.
    if app.snapshot.lead_answers {
        let row = volee_proto::settings::find(&app.snapshot.settings, "lead.answers");
        let theirs = row.is_some_and(|r| r.source == volee_proto::settings::Source::ConfigLua);
        let how = if theirs {
            "in config.lua".to_owned()
        } else {
            format!("{} changes it", crate::gestures::SETTINGS.label())
        };
        let words = format!(" · the lead answers for you ({how})");
        x = put(buffer, x, area.y, area.width, &words, fg(theme::PEACH));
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
    let again = app.to_resume();
    if again > 0 {
        let mut band = format!("↺ {again} to resume");
        if app.can_press(Do::Again).is_ok() {
            band.push_str(" · A");
        }
        x = put(buffer, x + 3, area.y, area.width, &band, bold(theme::PEACH));
    }
    // Outside the first start, the sessions nobody ranked are counted, with
    // the key that ranks them.
    let without = app.without_role().len();
    if without > 0 && !app.newcomer() {
        let mut band = format!("◇ {without} without a role");
        let room = usize::from(area.right().saturating_sub(x + 3));
        if app.can_press(Do::Link).is_ok() {
            let links = format!("{band}  ·  {} links them", crate::gestures::LINK.label());
            // Whole or not at all: next to the agents to resume, it is long.
            if links.chars().count() <= room {
                band = links;
            }
        }
        x = put(buffer, x + 3, area.y, area.width, &band, fg(theme::MAUVE));
    }
    let leads = agents.iter().filter(|a| a.place == Place::Lead).count();
    // Those the rail lists, whether their agents still run or not.
    let missions = app.snapshot.agents.iter().filter(|a| app.listed(a));
    let missions = missions.filter(|a| app.section_of(a) == Some(Section::Missions));
    let missions = missions.count();
    let worker = |a: &&&UiAgent| a.place == Place::Worker && app.mission_shown(a).is_none();
    let workers = agents.iter().filter(worker).count();
    let subagents = agents
        .iter()
        .flat_map(|a| &a.drones)
        .filter(|s| s.ended_at.is_none())
        .count();
    let own = agents
        .iter()
        .filter(|a| a.place == Place::Own && app.left_under(a).is_none())
        .count();
    let pull_requests = agents
        .iter()
        .filter(|a| a.changes.is_some_and(|c| c.pull_request.is_some()))
        .count();
    let parts: Vec<String> = [
        ("leads", leads),
        ("missions", missions),
        ("workers", workers),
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
    let closed = app.closed_missions();
    let closed = match closed.len() {
        0 => 0,
        n if app.closed_unfolded() => {
            1 + 2 * n + closed.iter().map(|m| m.agents.len()).sum::<usize>()
        }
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
        | Status::InWords { .. }
        | Status::Waits(_)
        | Status::Failed => theme::RED.into(),
        Status::Finished | Status::Result => theme::GREEN.into(),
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
                lines.push(Line::Closed(
                    unfolded,
                    app.closed_words(usize::from(inside.width.saturating_sub(6))),
                ));
                for mission in closed.iter().filter(|_| unfolded) {
                    let day = mission.card.and_then(|m| m.closed_on.as_deref());
                    let named = format!("{} {}", day.unwrap_or_default(), mission.title());
                    lines.push(Line::Note(named.trim().to_owned(), theme::TEXT.into()));
                    if let Some(card) = mission.card {
                        let summary = card.summary.clone().unwrap_or_default();
                        lines.push(Line::Note(format!("  {summary}"), theme::DIM.into()));
                    }
                    let agents = mission.agents.iter();
                    lines.extend(agents.map(|a| Line::Left(a.session_id.clone())));
                }
            }
        }
    }
    let at = lines
        .iter()
        .position(|l| match l {
            Line::Agent(id) | Line::Left(id) => Some(id) == app.selected.as_ref(),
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
            Line::Closed(unfolded, words) => {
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
                    &format!("{mark} {words}"),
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
                let room = usize::from(inside.width.saturating_sub(4));
                let mut text = format!("{mark} {}", section.title_in(room));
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
                let rule = inside.right().saturating_sub(x + 2);
                map::mark(Rect::new(x + 1, y, rule, 1));
            }
            Line::Agent(id) | Line::Left(id) => {
                // Under its mission, two columns further.
                let indent = if matches!(line, Line::Left(_)) { 2 } else { 0 };
                let Some(agent) = app.agent(id) else {
                    continue;
                };
                let selected = Some(id) == app.selected.as_ref();
                let status = app.status(agent);
                let lead = app.leads(agent);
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
                    inside.x + 3 + indent,
                    y,
                    1,
                    mark,
                    fg(if lead {
                        theme::MAUVE.into()
                    } else {
                        color(status)
                    }),
                );
                let end = put(
                    buffer,
                    inside.x + 5 + indent,
                    y,
                    inside.width.saturating_sub(8 + indent),
                    &app.title(agent),
                    name_style,
                );
                // Whole after the name, or not at all.
                if let Some(next) = app.next_of(agent)
                    && end + 1 + size(next.width()) < inside.right() - 2
                {
                    let x = inside.right() - 3 - size(next.width());
                    put(buffer, x, y, size(next.width()), &next, fg(theme::DIM));
                }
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
                let letter = agent.letter.as_ref();
                let letter = letter.filter(|l| l.state != LetterState::Arrived);
                if let Some(letter) = letter {
                    let color = crate::write::color(letter);
                    put(buffer, inside.right() - 4, y, 1, "✉", fg(color));
                } else if waits(agent.role_notice.as_ref().map(|n| n.state))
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
    /// An agent a closed mission left, under that mission.
    Left(String),
    /// The count of closed missions, and whether they are unfolded.
    Closed(bool, String),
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
            put(buffer, inside.x + 1, y, 13, &app.title(agent), style);
            put(
                buffer,
                inside.x + 15,
                y,
                13,
                &app.words(agent, status),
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
                app.left_to_read(agent)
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
    // The numbers of the branch are the mission's, and shown there.
    match agent.on_mission {
        Some(OnMission::Delivered) if agent.alive => return "delivered, can end".to_owned(),
        Some(OnMission::Shared) if changes.dirty => return "not committed".to_owned(),
        Some(OnMission::Shared) => return String::new(),
        _ => {}
    }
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

/// The same, saying which of the two it is, for a line of several names.
pub(crate) fn place_named(agent: &UiAgent) -> String {
    let word = if agent.repo.is_some() {
        "repo"
    } else {
        "folder"
    };
    format!("{word} {}", place_of(agent))
}

pub(crate) fn role(agent: &UiAgent) -> &'static str {
    match agent.place {
        Place::Lead => "lead",
        Place::Mission => "mission",
        // Launched by volee and nothing written yet (ADR 0061).
        Place::Worker if agent.launch.is_some() && !agent.wrote && !agent.outside_missions() => {
            "agent"
        }
        Place::Worker => "worker",
        Place::Own => "on its own",
    }
}

/// The same, for an agent of the list: the stopped coordinator of a closed
/// mission has no record any more, and was still its coordinator.
pub(crate) fn role_in(app: &App, agent: &UiAgent) -> &'static str {
    if agent.place == Place::Own && app.left_by(agent).is_some() {
        return "mission";
    }
    if app.is_mission(agent) {
        return "mission";
    }
    role(agent)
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
        (_, Some(crate::app::Overlay::Wait(_))) => ("BIRDS".to_owned(), theme::YELLOW.into()),
        (_, Some(crate::app::Overlay::Settings(_) | crate::app::Overlay::AgentSettings(_))) => {
            ("SETTINGS".to_owned(), theme::YELLOW.into())
        }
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
    let here = app.message_keys(area.right().saturating_sub(x + 2));
    let subject = if app.filtering || !app.filter.is_empty() {
        format!("/{}{}", app.filter, if app.filtering { "▏" } else { "" })
    } else if matches!(app.overlay, Some(crate::app::Overlay::Settings(_))) {
        // They are of volee, not of the agent selected.
        "volee".to_owned()
    } else if here.is_some() || app.conversing() {
        // The request on screen says whose it is, and a conversation whose two.
        String::new()
    } else if let act::Mode::Write { session, .. } = &app.act.mode {
        // Not always the agent selected: a message can be answered.
        let agent = app
            .snapshot
            .agents
            .iter()
            .find(|a| a.session_id == *session);
        agent.map(|agent| app.title(agent)).unwrap_or_default()
    } else if app.snapshot.agents.is_empty() {
        "no agent".to_owned()
    } else {
        app.selected_agent()
            .map(|agent| app.title(agent))
            .unwrap_or_default()
    };
    let named = x;
    // Without the panel, where the last message is is said here.
    let news = app
        .selected_agent()
        .filter(|_| here.is_none() && acting.is_none() && !panel::serves(app))
        .and_then(|agent| crate::write::news(agent, app.now));
    let news = news.map(|letter| (format!("✉ {}", letter.words()), crate::write::color(letter)));
    x = put(buffer, x, area.y, area.width / 3, &subject, fg(theme::TEXT)) + 2;
    let mut keys: Vec<String> = Vec::new();
    if let Some((_, _, hint)) = acting {
        keys.push(hint.to_owned());
    } else if matches!(app.overlay, Some(crate::app::Overlay::Leader(_))) {
        keys.push("esc close   ⌫ back".to_owned());
    } else if matches!(
        app.overlay,
        Some(
            crate::app::Overlay::Themes(_)
                | crate::app::Overlay::Sound(_)
                | crate::app::Overlay::Wait(_)
        )
    ) {
        keys.push("↵ keep   esc back".to_owned());
    } else if app.overlay.is_some() {
        keys.push("esc close".to_owned());
    } else if app.filtering {
        keys.push("↵ keep   esc clear".to_owned());
    } else if let Some(here) = here {
        keys.push(here);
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
    if let Some((words, color)) = news {
        // The view shows which agent is selected: its name leaves the room.
        let long = size(words.width());
        let from = if x + long + 2 > at {
            for column in named..at {
                buffer[(column, area.y)].reset();
            }
            named
        } else {
            x
        };
        let room = at.saturating_sub(from + 2);
        put(buffer, from, area.y, room, &words, fg(color));
    }
    put(
        buffer,
        at,
        area.y,
        area.right().saturating_sub(at),
        &keys,
        fg(theme::DIM),
    );
}
