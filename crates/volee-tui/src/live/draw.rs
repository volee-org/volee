//! The view on screen: a header, the pane, a bottom line that says where the
//! keys go. A pane larger than the room is cut around its cursor, keeping the
//! bottom; a smaller one is framed. The pane itself is never resized.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use unicode_width::UnicodeWidthStr;
use volee_live::{Cell, Frame};

use super::{LiveView, Phase, Placed};
use crate::app::App;
use crate::draw::{Frame as Box, boxed, color, place_of, put, role};
use crate::theme::{self, badge, bold, fg};

/// The pane's first cell shown, on one axis: the end, unless the cursor is
/// before it.
fn from_the_end(pane: u16, room: u16, cursor: Option<u16>) -> u16 {
    let hidden = pane.saturating_sub(room);
    cursor.map_or(hidden, |c| hidden.min(c))
}

/// The pane's first column shown: the start, unless the cursor is beyond.
fn from_the_start(pane: u16, room: u16, cursor: Option<u16>) -> u16 {
    let hidden = pane.saturating_sub(room);
    cursor.map_or(0, |c| (c + 2).saturating_sub(room).min(hidden))
}

fn term(color: volee_live::Color) -> Color {
    match color {
        volee_live::Color::Default => Color::Reset,
        volee_live::Color::Indexed(i) => Color::Indexed(i),
        volee_live::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}

fn style_of(cell: &Cell) -> Style {
    let s = cell.style;
    let mut style = Style::new().fg(term(s.fg)).bg(term(s.bg));
    for (on, modifier) in [
        (s.bold, Modifier::BOLD),
        (s.dim, Modifier::DIM),
        (s.italic, Modifier::ITALIC),
        (s.underline, Modifier::UNDERLINED),
        (s.inverse, Modifier::REVERSED),
        (s.strike, Modifier::CROSSED_OUT),
        (s.hidden, Modifier::HIDDEN),
    ] {
        if on {
            style = style.add_modifier(modifier);
        }
    }
    style
}

/// What to write in a cell so that the terminal advances exactly as the
/// pane's did: the emulator and the width tables may disagree, on `⚠️` for
/// one.
fn symbol(cell: &Cell) -> &str {
    let width = if cell.wide { 2 } else { 1 };
    if cell.text.width() == width {
        return &cell.text;
    }
    let base = cell.text.chars().next().map_or(0, char::len_utf8);
    let base = &cell.text[..base];
    if base.width() == width {
        base
    } else if cell.wide {
        "  "
    } else {
        " "
    }
}

/// Writes the pane from `from` into `area`.
fn pane(buffer: &mut Buffer, frame: &Frame, area: Rect, from: (u16, u16)) {
    for y in 0..area.height.min(frame.rows.saturating_sub(from.1)) {
        let cells = frame.row(from.1 + y);
        let shown = area.width.min(frame.columns.saturating_sub(from.0));
        for x in 0..shown {
            let at = usize::from(from.0 + x);
            let cell = &cells[at];
            let target = &mut buffer[(area.x + x, area.y + y)];
            // The second half of a wide character: nothing is written there,
            // unless its first half is out of sight.
            if cell.text.is_empty() {
                target.set_symbol(" ").set_style(style_of(cell));
                continue;
            }
            let cut = cell.wide && x + 1 >= shown;
            target
                .set_symbol(if cut { " " } else { symbol(cell) })
                .set_style(style_of(cell));
        }
        // Something is beyond the right edge.
        let beyond = usize::from(from.0 + area.width);
        if cells
            .get(beyond..)
            .is_some_and(|rest| rest.iter().any(|c| !matches!(c.text.as_str(), "" | " ")))
        {
            buffer[(area.right() - 1, area.y + y)]
                .set_symbol("›")
                .set_style(fg(theme::DIM));
        }
    }
}

fn rule(buffer: &mut Buffer, y: u16, width: u16) {
    for x in 0..width {
        buffer[(x, y)]
            .set_symbol("━")
            .set_style(fg(theme::LAVENDER));
    }
}

fn header(app: &App, view: &LiveView, buffer: &mut Buffer, info: &str) {
    let width = buffer.area.width;
    rule(buffer, 0, width);
    let mut x = 2;
    let agent = app.agent(&view.session);
    let (glyph, words, tint) = match (&view.phase, agent) {
        (Phase::Gone(_), _) => ("◌", "gone".to_owned(), theme::DIM),
        (Phase::Unreachable(_), _) => ("?", "unreachable".to_owned(), theme::RED),
        (_, Some(agent)) => {
            let status = app.status(agent);
            (status.glyph(), status.words(), color(status))
        }
        (_, None) => ("◌", "gone".to_owned(), theme::DIM),
    };
    x = put(
        buffer,
        x,
        0,
        width.saturating_sub(x),
        &format!(" {glyph} {words}"),
        fg(tint),
    );
    x = put(buffer, x, 0, width.saturating_sub(x), "  ", Style::new());
    x = put(
        buffer,
        x,
        0,
        width.saturating_sub(x),
        &view.name,
        bold(theme::TEXT),
    );
    let mut about = Vec::new();
    if let Some(agent) = agent {
        about.push(place_of(agent));
        about.extend(agent.branch.clone());
        if view.multiplexer.is_empty() {
            about.push(role(agent).to_owned());
        }
    }
    about.extend((!view.multiplexer.is_empty()).then(|| view.multiplexer.to_owned()));
    let about = about
        .iter()
        .fold(String::new(), |line, part| line + " · " + part);
    x = put(
        buffer,
        x,
        0,
        width.saturating_sub(x),
        &format!("{about} "),
        fg(theme::DIM),
    );
    let right = format!(" {info} ");
    let wide = u16::try_from(right.width()).unwrap_or(0);
    let at = width.saturating_sub(wide + 2);
    if !info.is_empty() && at > x {
        put(buffer, at, 0, wide, &right, fg(theme::DIM));
    }
}

fn bottom(app: &App, view: &LiveView, buffer: &mut Buffer) {
    let area = buffer.area;
    let y = area.bottom() - 1;
    let back = app.back_key();
    let (mode, tint, says, keys) = match view.phase {
        Phase::Opening => (
            "OPENING",
            theme::YELLOW,
            format!("keys wait for {}", view.name),
            format!("{back} back to the tree"),
        ),
        Phase::Live => (
            "LIVE",
            theme::GREEN,
            format!("keys go to {}", view.name),
            format!("{back} back to the tree"),
        ),
        Phase::Left(_) | Phase::Gone(_) => (
            if matches!(view.phase, Phase::Left(_)) {
                "LEFT"
            } else {
                "GONE"
            },
            theme::RED,
            "nothing you type is sent".to_owned(),
            format!("esc or {back} back to the tree"),
        ),
        Phase::Unreachable(_) => (
            "VIEW",
            theme::RED,
            "nothing you type is sent".to_owned(),
            format!("{back} back to the tree"),
        ),
    };
    let x = put(buffer, 1, y, 12, &format!(" {mode} "), badge(tint)) + 2;
    let wide = u16::try_from(keys.width()).unwrap_or(0);
    let at = area.right().saturating_sub(wide + 2);
    put(
        buffer,
        x,
        y,
        at.saturating_sub(x + 1),
        &says,
        fg(theme::TEXT),
    );
    if at > x {
        put(buffer, at, y, wide, &keys, fg(theme::DIM));
    }
}

/// A window over the last screen, saying why nothing moves any more.
fn ended(app: &App, view: &LiveView, buffer: &mut Buffer, body: Rect) {
    let back = app.back_key();
    let (title, why, keys) = match &view.phase {
        Phase::Left(why) => (
            "the agent left the pane",
            why,
            "↵ back to the tree".to_owned(),
        ),
        Phase::Gone(why) => ("the pane is gone", why, "↵ back to the tree".to_owned()),
        Phase::Unreachable(why) => (
            "cannot read this pane",
            why,
            format!("r try again     ↵ or {back} back to the tree"),
        ),
        Phase::Opening | Phase::Live => return,
    };
    let width = body.width.saturating_sub(4).min(76);
    let inner = usize::from(width.saturating_sub(6));
    let mut lines = vec![String::new()];
    lines.extend(crate::draw::windows::wrap(why, inner));
    lines.push(String::new());
    lines.push(format!("{} is not typed into any more.", view.name));
    lines.push(String::new());
    lines.push(keys);
    let height = u16::try_from(lines.len() + 3)
        .unwrap_or(u16::MAX)
        .min(body.height);
    let area = Rect::new(
        body.x + (body.width - width) / 2,
        body.y + (body.height - height) / 2,
        width,
        height,
    );
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            buffer[(x, y)].reset();
        }
    }
    let inside = boxed(buffer, area, title, Box::Focused);
    for (line, y) in lines.iter().zip(inside.y..inside.bottom()) {
        put(
            buffer,
            inside.x + 2,
            y,
            inside.width.saturating_sub(4),
            line,
            fg(theme::TEXT),
        );
    }
}

/// Draws the view over the whole screen, and notes where the pane went.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer) {
    let Some(mut view) = app.live.take() else {
        return;
    };
    let area = buffer.area;
    let body = Rect::new(0, 1, area.width, area.height - 2);
    view.placed = Placed::default();
    view.cursor = None;
    let mut info = if view.phase == Phase::Opening {
        "opening…".to_owned()
    } else {
        String::new()
    };
    if let Some(frame) = &view.frame {
        let (columns, rows) = (frame.columns, frame.rows);
        let framed = columns + 2 <= body.width && rows + 2 <= body.height;
        let (room, from) = if framed {
            let outer = Rect::new(
                body.x + (body.width - columns - 2) / 2,
                body.y + (body.height - rows - 2) / 2,
                columns + 2,
                rows + 2,
            );
            boxed(buffer, outer, "", Box::Plain);
            info = format!("{columns}x{rows}");
            if outer.bottom() < body.bottom() {
                let note = format!("the pane is {columns}x{rows}: volee never resizes it");
                put(
                    buffer,
                    outer.x + 1,
                    outer.bottom(),
                    body.width - outer.x - 1,
                    &note,
                    fg(theme::DIM),
                );
            }
            (Rect::new(outer.x + 1, outer.y + 1, columns, rows), (0, 0))
        } else {
            let room = Rect::new(
                body.x,
                body.y,
                columns.min(body.width),
                rows.min(body.height),
            );
            let from = (
                from_the_start(columns, room.width, frame.cursor.map(|c| c.0)),
                from_the_end(rows, room.height, frame.cursor.map(|c| c.1)),
            );
            let cut: Vec<String> = [
                (from.1 > 0).then(|| format!("↑{}", from.1)),
                (from.0 > 0).then(|| format!("←{}", from.0)),
                (columns - from.0 > room.width)
                    .then(|| format!("→{}", columns - from.0 - room.width)),
                (rows - from.1 > room.height).then(|| format!("↓{}", rows - from.1 - room.height)),
            ]
            .into_iter()
            .flatten()
            .collect();
            info = if cut.is_empty() {
                format!("{columns}x{rows}")
            } else {
                format!("{columns}x{rows} · cut {}", cut.join(" "))
            };
            (room, from)
        };
        pane(buffer, frame, room, from);
        view.placed = Placed {
            at: (room.x, room.y),
            from,
            size: (room.width, room.height),
        };
        view.cursor = frame.cursor.filter(|_| view.typing()).and_then(|(x, y)| {
            let x = x.checked_sub(from.0).filter(|x| *x < room.width)?;
            let y = y.checked_sub(from.1).filter(|y| *y < room.height)?;
            Some((room.x + x, room.y + y))
        });
        if matches!(view.phase, Phase::Left(_) | Phase::Gone(_)) {
            "last screen".clone_into(&mut info);
        }
    }
    header(app, &view, buffer, &info);
    bottom(app, &view, buffer);
    ended(app, &view, buffer, body);
    app.live = Some(view);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_larger_pane_keeps_its_bottom_and_follows_the_cursor() {
        // Rows: the end, unless the cursor is above what would show.
        assert_eq!(from_the_end(50, 28, Some(45)), 22);
        assert_eq!(from_the_end(50, 28, Some(3)), 3);
        assert_eq!(from_the_end(20, 28, None), 0);
        // Columns: the start, unless the cursor is beyond.
        assert_eq!(from_the_start(200, 100, Some(32)), 0);
        assert_eq!(from_the_start(200, 100, Some(150)), 52);
        assert_eq!(from_the_start(200, 100, Some(199)), 100);
    }

    #[test]
    fn a_character_the_tables_disagree_on_does_not_shift_the_line() {
        let cell = |text: &str, wide| Cell {
            text: text.to_owned(),
            wide,
            ..Cell::default()
        };
        assert_eq!(symbol(&cell("⚠\u{fe0f}", false)), "⚠");
        assert_eq!(symbol(&cell("漢", true)), "漢");
        assert_eq!(symbol(&cell("e\u{301}", false)), "e\u{301}");
    }
}
