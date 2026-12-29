//! The window of what an agent launched, drawn in the frame of every window.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use volee_proto::output::Reading;
use volee_proto::ui::Drone;

use super::{Shown, listed, no_output, source, state};
use crate::app::App;
use crate::draw::put;
use crate::draw::windows::{foot, open_at};
use crate::launched;
use crate::theme::{self, bold, fg};

/// The most rows of the list: the others are reached with `tab`.
const LIST: usize = 6;
/// The most rows of a whole command.
const COMMAND: usize = 3;

/// `text` cut in rows of `width` columns at most, one at least.
pub(super) fn chop(text: &str, width: usize) -> Vec<&str> {
    let mut rows = Vec::new();
    let (mut start, mut used) = (0, 0);
    for (at, character) in text.char_indices() {
        let wide = character.width().unwrap_or(0);
        if used + wide > width && at > start {
            rows.push(&text[start..at]);
            (start, used) = (at, 0);
        }
        used += wide;
    }
    rows.push(&text[start..]);
    rows
}

/// The rows of the text to show in `height` rows of `width` columns, and the
/// first line they come from, counted from the first one read.
fn rows(shown: &Shown, width: usize, height: usize) -> (Vec<(&str, bool)>, usize) {
    let lines: Vec<_> = shown.rows().collect();
    let chopped = |at: usize| {
        let line = lines[at];
        let rows = chop(
            &line.text,
            width.saturating_sub(usize::from(line.cut)).max(1),
        );
        let last = rows.len() - 1;
        let cut = line.cut;
        rows.into_iter()
            .enumerate()
            .map(move |(row, text)| (text, cut && row == last))
    };
    if let Some(top) = shown.top {
        let first = top.saturating_sub(shown.dropped).min(lines.len());
        let all = (first..lines.len())
            .flat_map(chopped)
            .take(height)
            .collect();
        return (all, first + shown.dropped);
    }
    // The end, and as many lines before it as the room holds.
    let (mut first, mut filled) = (lines.len(), 0);
    while first > 0 && filled < height {
        first -= 1;
        filled += chopped(first).count();
    }
    let all: Vec<_> = (first..lines.len()).flat_map(chopped).collect();
    let over = all.len().saturating_sub(height);
    (all[over..].to_vec(), first + shown.dropped)
}

/// One line of the list.
fn entry(app: &App, buffer: &mut Buffer, at: Rect, drone: &Drone, chosen: bool) {
    let (stands, hue) = launched::state(app, drone);
    let mark = if chosen { "▸ " } else { "  " };
    let end = at.x + at.width;
    let x = put(buffer, at.x, at.y, at.width, mark, bold(theme::LAVENDER));
    let room = usize::from(end - x).saturating_sub(stands.width() + 2);
    let style = if chosen {
        bold(theme::TEXT)
    } else {
        fg(theme::TEXT)
    };
    let name = launched::name(drone);
    let x = put(
        buffer,
        x,
        at.y,
        u16::try_from(room).unwrap_or(0),
        &name,
        style,
    );
    put(
        buffer,
        x + 2,
        at.y,
        end.saturating_sub(x + 2),
        &stands,
        fg(hue),
    );
}

/// The list, around the one chosen. Returns the row after it.
fn list(app: &App, buffer: &mut Buffer, room: Rect, all: &[&Drone], chosen: Option<usize>) -> u16 {
    let mut y = room.y;
    let most = LIST.min(usize::from(room.height) / 4).max(1);
    let first = chosen
        .unwrap_or(0)
        .saturating_sub(most - 1)
        .min(all.len().saturating_sub(most));
    for (place, drone) in all.iter().enumerate().skip(first).take(most) {
        let line = Rect::new(room.x, y, room.width, 1);
        entry(app, buffer, line, drone, Some(place) == chosen);
        y += 1;
    }
    if all.len() > most {
        let more = format!("  {} of {}", chosen.map_or(0, |at| at + 1), all.len());
        put(buffer, room.x, y, room.width, &more, fg(theme::FAINT));
        y += 1;
    }
    y + 1
}

/// The whole command, how it stands and when it last wrote, from row `y`.
/// Returns the row after them.
fn about(app: &App, buffer: &mut Buffer, room: Rect, mut y: u16, drone: Option<&Drone>) -> u16 {
    let wide = usize::from(room.width);
    let said = app.output.said.as_ref();
    // The whole command: this window is where the person reads it.
    let command = said.and_then(|said| said.command.clone());
    let command = command
        .or_else(|| drone.map(launched::name))
        .unwrap_or_default();
    let flat = command.split_whitespace().collect::<Vec<_>>().join(" ");
    let whole = chop(&flat, wide.saturating_sub(2).max(1));
    for (row, text) in whole.iter().take(COMMAND).enumerate() {
        let lead = if row == 0 { "$ " } else { "  " };
        let x = put(buffer, room.x, y, room.width, lead, fg(theme::FAINT));
        let goes_on = row + 1 == COMMAND && whole.len() > COMMAND;
        let text = if goes_on {
            format!("{text}…")
        } else {
            (*text).to_owned()
        };
        put(buffer, x, y, room.width - 2, &text, bold(theme::TEXT));
        y += 1;
    }
    let stands = drone.map_or_else(
        || "volee no longer lists it".to_owned(),
        |drone| state(app.now, drone),
    );
    let hue = drone
        .and_then(launched::end)
        .map_or(theme::BLUE.into(), |(_, hue)| hue);
    let running = drone.is_some_and(|drone| drone.ended_at.is_none());
    let x = put(buffer, room.x, y, room.width, &stands, fg(hue));
    let mut x = x;
    for part in said
        .map(|said| source(app.now, said, running))
        .into_iter()
        .flatten()
    {
        let rest = room.right().saturating_sub(x);
        x = put(buffer, x, y, rest, &format!(" · {part}"), fg(theme::DIM));
    }
    y += 1;
    put(
        buffer,
        room.x,
        y,
        room.width,
        &"─".repeat(wide),
        fg(theme::FAINT),
    );
    y + 1
}

/// What it writes, or why nothing is read, in `text`. Returns what the line
/// under it says, and the first line and the height shown when lines are.
fn written(
    app: &App,
    buffer: &mut Buffer,
    text: Rect,
    drone: Option<&Drone>,
) -> (String, Option<(usize, usize)>) {
    let (wide, high) = (usize::from(text.width), usize::from(text.height));
    let said = app.output.said.as_ref();
    let mut says = |lines: &[String], style| {
        for (y, line) in (text.y..text.bottom()).zip(lines) {
            put(buffer, text.x, y, text.width, line, style);
        }
    };
    if let Some(why) = &app.output.why {
        says(&crate::draw::windows::wrap(why, wide), fg(theme::YELLOW));
        return (String::new(), None);
    }
    let Some(said) = said else {
        says(&["reading…".to_owned()], fg(theme::FAINT));
        return (String::new(), None);
    };
    if let Some(why) = said.none {
        says(&no_output(why, said.runs, drone), fg(theme::DIM));
        return (String::new(), None);
    }
    if said.reading == Reading::NotText {
        says(&["What it writes is not text.".to_owned()], fg(theme::DIM));
        return (String::new(), None);
    }
    if let Some(selecting) = &app.output.selecting {
        selecting.draw(buffer, text);
        return (selecting.under(), None);
    }
    let (shown, first) = rows(&app.output, wide, high);
    if shown.is_empty() {
        says(&["It wrote nothing yet.".to_owned()], fg(theme::DIM));
    }
    for (y, (line, cut)) in (text.y..text.bottom()).zip(&shown) {
        let x = put(buffer, text.x, y, text.width, line, fg(theme::TEXT));
        if *cut {
            put(buffer, x, y, 1, "…", fg(theme::FAINT));
        }
    }
    let running = drone.is_some_and(|drone| drone.ended_at.is_none());
    let mut under = match (app.output.top, app.output.arrived()) {
        (None, _) if running => "follows the end".to_owned(),
        (None, _) => "the end".to_owned(),
        (Some(_), 0) => "G goes back to the end".to_owned(),
        (Some(_), 1) => "↓ 1 new line · G goes back to the end".to_owned(),
        (Some(_), new) => format!("↓ {new} new lines · G goes back to the end"),
    };
    if let Some(copied) = &app.output.copied {
        under = format!("{copied} {under}");
    }
    if said.left_out > 0 && first == 0 {
        let left_out = said.left_out.div_ceil(1024);
        under = format!("{under} · the first {left_out} KB were left out");
    }
    (under, Some((first, high)))
}

/// Draws the window over `area`.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let width = area.width.saturating_sub(4).min(160);
    let height = area.height.saturating_sub(2);
    let at = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    let who = app.agent(&app.output.session);
    let title = who.map_or_else(
        || " launched ".to_owned(),
        |agent| {
            format!(
                " launched by {} ",
                volee_proto::mission::display_name(agent)
            )
        },
    );
    let inside = open_at(buffer, at, title.as_str());
    if inside.width < 24 || inside.height < 8 {
        return;
    }
    let room = Rect::new(
        inside.x + 2,
        inside.y + 1,
        inside.width - 4,
        inside.height - 3,
    );
    let all = who.map(listed).unwrap_or_default();
    let chosen = all.iter().position(|drone| drone.id == app.output.id);
    let drone = chosen.map(|at| all[at]);
    let y = list(app, buffer, room, &all, chosen);
    let y = about(app, buffer, room, y, drone);
    let bottom = room.bottom();
    let text = Rect::new(room.x, y, room.width, bottom.saturating_sub(y + 1));
    let (under, view) = written(app, buffer, text, drone);
    let selecting = app.output.selecting.is_some();
    put(
        buffer,
        room.x,
        bottom - 1,
        room.width,
        &under,
        fg(theme::FAINT),
    );
    let keys = if selecting {
        "h j k l w b move   v V kind   y copy   esc leave"
    } else if all.len() > 1 {
        "tab next   ↑↓ read   v select   G end   o conversation   esc back"
    } else {
        "↑↓ read   v select   G end   o conversation   esc back"
    };
    foot(buffer, inside, keys);
    app.output.wide = usize::from(text.width);
    if let Some(view) = view {
        app.output.view = view;
    }
}
