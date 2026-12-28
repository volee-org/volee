//! The same flock in words: for a window too small for a tree, or a terminal
//! without true color.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::flock;
use crate::app::App;
use crate::birds::{Flock, Member, Mission};
use crate::draw::{color, put};
use crate::theme::{self, badge, bold, fg};

enum Row<'a> {
    Head(&'a str, u16),
    Bird(&'a Member, u16),
}

/// The levels of the tree: a lead, its coordinators, their workers.
fn rows(flock: &Flock) -> Vec<Row<'_>> {
    let mut rows: Vec<Row<'_>> = Vec::new();
    for lead in &flock.leads {
        rows.push(Row::Bird(lead, 0));
        for mission in flock
            .missions
            .iter()
            .filter(|m| under(flock, m) == Some(&lead.id))
        {
            missions(&mut rows, mission, 2);
        }
    }
    for mission in flock.missions.iter().filter(|m| under(flock, m).is_none()) {
        missions(&mut rows, mission, 0);
    }
    rows
}

/// The lead of a mission, when it has a row.
fn under<'a>(flock: &Flock, mission: &'a Mission) -> Option<&'a String> {
    let lead = mission.lead.as_ref();
    lead.filter(|id| flock.leads.iter().any(|l| l.id == **id))
}

fn missions<'a>(rows: &mut Vec<Row<'a>>, mission: &'a Mission, level: u16) {
    rows.push(match (&mission.coordinator, mission.name.as_str()) {
        (Some(chief), _) => Row::Bird(chief, level),
        (None, "") => Row::Head("outside a mission", level),
        (None, name) => Row::Head(name, level),
    });
    for worker in &mission.workers {
        rows.push(Row::Bird(&worker.member, level + 2));
    }
}

fn flock_of(app: &mut App) -> Flock {
    let mut slots = std::mem::take(&mut app.aviary.slots);
    let flock = flock::of(app, &mut slots);
    app.aviary.slots = slots;
    flock
}

/// The sessions, from top to bottom.
pub(super) fn ids(app: &mut App) -> Vec<String> {
    let flock = flock_of(app);
    rows(&flock)
        .iter()
        .filter_map(|row| match row {
            Row::Bird(member, _) => Some(member.id.clone()),
            Row::Head(..) => None,
        })
        .collect()
}

pub(super) fn draw(app: &mut App, buffer: &mut Buffer) {
    let area = buffer.area;
    let flock = flock_of(app);
    let rows = rows(&flock);
    let room = usize::from(area.height.saturating_sub(1));
    let on = rows
        .iter()
        .position(|row| matches!(row, Row::Bird(m, _) if Some(&m.id) == app.selected.as_ref()))
        .unwrap_or(0);
    let from = (on + 1).saturating_sub(room);
    if rows.is_empty() {
        let words = "no agent: nobody in the tree";
        put(
            buffer,
            area.x + 1,
            area.y,
            area.width.saturating_sub(1),
            words,
            fg(theme::DIM),
        );
    }
    let mut hits = Vec::new();
    for (row, y) in rows.iter().skip(from).take(room).zip(area.y..) {
        match row {
            Row::Head(name, level) => {
                put(
                    buffer,
                    area.x + 2 + level,
                    y,
                    area.width.saturating_sub(2 + level),
                    name,
                    bold(theme::MAUVE),
                );
            }
            Row::Bird(member, indent) => {
                let Some(agent) = app.agent(&member.id) else {
                    continue;
                };
                let status = app.status(agent);
                let picked = app.selected.as_ref() == Some(&member.id);
                let mark = if picked { "▸" } else { " " };
                put(buffer, area.x, y, 1, mark, bold(theme::LAVENDER));
                let x = area.x + 2 + indent;
                let left = |x: u16| area.right().saturating_sub(x);
                let x = put(buffer, x, y, left(x), status.glyph(), fg(color(status))) + 1;
                let style = if picked {
                    bold(theme::LAVENDER)
                } else {
                    fg(theme::TEXT)
                };
                let x = put(buffer, x, y, left(x).min(30), &member.name, style) + 2;
                put(
                    buffer,
                    x,
                    y,
                    left(x),
                    &app.words(agent, status),
                    fg(color(status)),
                );
                hits.push((Rect::new(area.x, y, area.width, 1), member.id.clone()));
            }
        }
    }
    app.hits = hits;
    let list = Rect::new(area.x, area.y, area.width, area.height - 1);
    crate::select::map::bare(list);
    crate::select::map::bare(Rect::new(area.x, area.bottom() - 1, area.width, 1));
    bottom(app, buffer);
}

fn bottom(app: &mut App, buffer: &mut Buffer) {
    let area = buffer.area;
    let y = area.bottom() - 1;
    let left = |x: u16| area.right().saturating_sub(x);
    let mut x = put(buffer, area.x, y, 7, " BIRDS ", badge(theme::MAUVE)) + 1;
    let waiting = app.asks_waiting().len();
    if waiting > 0 && app.asks.is_none() {
        let mark = format!(" ● {waiting} FOR YOU · {} ", app.asks_opener());
        let end = put(buffer, x, y, left(x), &mark, badge(theme::RED));
        app.watch.at = Some(Rect::new(x, y, end - x, 1));
        x = end + 1;
    }
    let wide = area.width >= 100;
    if let Some(said) = app.birds_opinion(wide) {
        x = put(buffer, x, y, left(x), &said, bold(theme::YELLOW)) + 2;
    }
    let missing = app.grounded();
    if missing > 0 {
        x = put(
            buffer,
            x,
            y,
            left(x),
            &format!("+{missing} in the list"),
            fg(theme::PEACH),
        ) + 2;
    }
    let news = app.birds_news(wide, None);
    let said = news.unwrap_or_else(|| app.birds_said());
    put(buffer, x, y, left(x), &said, fg(theme::TEXT));
}
