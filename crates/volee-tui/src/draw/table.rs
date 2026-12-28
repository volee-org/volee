//! The indented list of agents: only the name moves with the depth, the
//! columns stay.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::UiAgent;

use super::{
    Frame, boxed, changes_within, color, fit, glyph, nobody, percent, place_of, put, role_in, since,
};
use crate::app::{App, Status, Zone};
use crate::rows::{self, Item};
use crate::theme::{self, bold, fg};

/// What a column says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Role,
    State,
    Since,
    Repository,
    Branch,
    Model,
    Context,
    Changes,
    Where,
}

impl Column {
    fn title(self) -> &'static str {
        match self {
            Self::Role => "ROLE",
            Self::State => "STATE",
            Self::Since => "SINCE",
            Self::Repository => "REPOSITORY",
            Self::Branch => "BRANCH",
            Self::Model => "MODEL",
            Self::Context => "CTX",
            Self::Changes => "CHANGES",
            Self::Where => "WHERE",
        }
    }

    fn text(self, app: &App, agent: &UiAgent, width: u16) -> (String, Style) {
        let dim = fg(theme::DIM);
        let text = fg(theme::TEXT);
        let status = app.status(agent);
        match self {
            Self::Role => (role_in(app, agent).to_owned(), dim),
            Self::State => {
                let mut words = app.words(agent, status);
                if words.width() > usize::from(width) {
                    words = app.preparing_least(agent).unwrap_or(words);
                }
                (words, fg(color(status)))
            }
            Self::Since => (since(app, agent), dim),
            Self::Repository => (place_of(agent), text),
            Self::Branch => (app.branch_of(agent).unwrap_or_default().to_owned(), text),
            Self::Model => (agent.model.clone().unwrap_or_default(), dim),
            Self::Context if crate::missions::facts::is_node(agent) => (String::new(), dim),
            Self::Context => (percent(agent), dim),
            Self::Changes => (app.changes_of(agent, width), text),
            // Its name says which mission it is already.
            Self::Where if app.mission_shown(agent).is_some() => {
                (app.counts_of(agent, usize::from(width)), dim)
            }
            Self::Where if agent.background => ("background".to_owned(), dim),
            Self::Where => {
                let mission = agent.mission.as_deref().or(app.left_by(agent));
                let mission = mission.map(|name| app.mission_called(name));
                let mission = mission.or(agent.former_lead.as_deref());
                (mission.unwrap_or_default().to_owned(), dim)
            }
        }
    }
}

/// The width STATE needs to say its words whole, a column apart.
fn state_width(app: &App, items: &[Item]) -> u16 {
    let agents = items.iter().filter_map(|item| app.agent(&item.id));
    let widest = agents.map(|agent| app.words(agent, app.status(agent)).width() + 1);
    u16::try_from(widest.max().unwrap_or(0)).unwrap_or(u16::MAX)
}

/// The width CHANGES needs to say `+212 −118 ↑3 dirty` whole: no more than what is
/// there, for the names and the repositories.
fn changes_width(app: &App, items: &[Item]) -> u16 {
    let agents = items.iter().filter_map(|item| app.agent(&item.id));
    let widest = agents.map(|agent| changes_within(agent, 14).width() + 1);
    u16::try_from(widest.max().unwrap_or(0).clamp(15, 22)).unwrap_or(15)
}

/// Widens STATE to its words, with the room the others leave.
fn widen_state(columns: &mut [(Column, u16)], needs: u16, room: u16) {
    let free = room.saturating_sub(width(columns));
    for state in columns.iter_mut().filter(|c| c.0 == Column::State) {
        state.1 = needs.min(state.1 + free).max(state.1);
    }
}

/// The columns of All in `room` columns, and the width of the name.
fn columns(app: &App, items: &[Item], room: u16) -> (u16, Vec<(Column, u16)>) {
    let mut columns = vec![
        (Column::Role, 11),
        (Column::State, 13),
        (Column::Since, 8),
        (Column::Repository, 16),
        (Column::Branch, 20),
        (Column::Model, 11),
        (Column::Context, 6),
        (Column::Changes, changes_width(app, items)),
        (Column::Where, 20),
    ];
    let in_words = name_width(app, items, fold_words).clamp(32, 56);
    // The mission is above the row, already: its column goes first, for words.
    if width(&columns) + in_words > room {
        columns.retain(|c| c.0 != Column::Where);
    }
    let wanted = name_width(app, items, fold_short).clamp(18, 40);
    // The optional ones are dropped next, then the others get tighter.
    drop_until(
        &mut columns,
        room.saturating_sub(wanted),
        &[Column::Role, Column::Branch, Column::Model],
    );
    for (column, tight) in [
        (Column::Repository, 11),
        (Column::Context, 5),
        (Column::Since, 7),
        (Column::Repository, 9),
        (Column::State, 11),
        // `dirty` is cut before a name is.
        (Column::Changes, 15),
    ] {
        if width(&columns) + wanted <= room {
            break;
        }
        for found in columns.iter_mut().filter(|c| c.0 == column) {
            found.1 = tight;
        }
    }
    // A row without its name says nothing: the rest goes before it.
    drop_until(
        &mut columns,
        room.saturating_sub(LEAST),
        &[
            Column::Changes,
            Column::Context,
            Column::Since,
            Column::Repository,
            Column::State,
        ],
    );
    let least = room.saturating_sub(wanted);
    widen_state(&mut columns, state_width(app, items), least);
    (room.saturating_sub(width(&columns)).min(in_words), columns)
}

fn width(columns: &[(Column, u16)]) -> u16 {
    columns.iter().map(|c| c.1).sum()
}

/// Drops `order`, one by one, until the others fit in `room`.
fn drop_until(columns: &mut Vec<(Column, u16)>, room: u16, order: &[Column]) {
    for column in order {
        if width(columns) <= room {
            return;
        }
        columns.retain(|c| c.0 != *column);
    }
}

/// The least the names take, marks included.
const LEAST: u16 = 18;

/// The words of a row that is no agent.
fn heading(app: &App, id: &str) -> &'static str {
    if let Some(section) = rows::heads(id) {
        return section.title();
    }
    let closed = app.closed_missions();
    let lead = |m: &crate::app::ClosedMission<'_>| matches!(m.from, crate::app::Left::Lead(_));
    let with_agents = || closed.iter().filter(|m| !m.agents.is_empty());
    if with_agents().all(lead) {
        "FORMER LEADS"
    } else if with_agents().any(lead) {
        "CLOSED MISSIONS, FORMER LEADS"
    } else {
        "CLOSED MISSIONS"
    }
}

/// The width of the longest name with its indent, its marks and one space.
fn name_width(app: &App, items: &[Item], fold: fn(&Item) -> String) -> u16 {
    // A heading has the whole line.
    let widest = items.iter().filter_map(|item| {
        let name = app.title(app.agent(&item.id)?);
        Some(2 * item.depth + 4 + name.width() + fold(item).width() + 1)
    });
    u16::try_from(widest.max().unwrap_or(0)).unwrap_or(u16::MAX)
}

/// What a folded row says of what it hides.
fn fold_words(item: &Item) -> String {
    let agents = |n: usize| if n == 1 { "agent" } else { "agents" };
    match (item.hidden, item.waiting) {
        (0, _) => String::new(),
        (hidden, 0) => format!(" · {hidden} {}", agents(hidden)),
        (hidden, waiting) => {
            let verb = if waiting == 1 { "waits" } else { "wait" };
            format!(" · {hidden} {}, {waiting} {verb}", agents(hidden))
        }
    }
}

/// The same, where the name leaves no room for words.
fn fold_short(item: &Item) -> String {
    match item.hidden {
        0 => String::new(),
        hidden => format!(" +{hidden}"),
    }
}

/// Draws the name of a row: its indent, its fold, its state, what it hides.
fn name(app: &App, buffer: &mut Buffer, x: u16, y: u16, width: u16, item: &Item) {
    let selected = Some(&item.id) == app.selected.as_ref();
    // However deep, a name keeps a few letters.
    let indent = u16::try_from(2 * item.depth).unwrap_or(u16::MAX);
    let indent = indent.min(width.saturating_sub(12));
    let x = x + indent;
    let room = width.saturating_sub(indent);
    let fold = match item.fold {
        Some(true) => "▸",
        Some(false) => "▾",
        None => " ",
    };
    put(buffer, x, y, room.min(1), fold, fg(theme::MAUVE));
    // A heading has no state to put the mark beside: its words have it, unless
    // somebody waits.
    let is_agent = app.agent(&item.id).is_some();
    let asked = item.opinion && !is_agent && item.waiting == 0;
    if item.opinion && is_agent {
        put(buffer, x + 1, y, room.min(1), "◐", fg(theme::YELLOW));
    }
    let words_style = if item.waiting > 0 {
        bold(app.pulse(theme::RED.into(), 1_000))
    } else if asked {
        fg(theme::YELLOW)
    } else {
        fg(theme::DIM)
    };
    let (label, label_style, at) = if let Some(agent) = app.agent(&item.id) {
        let status = app.status(agent);
        let lead = app.leads(agent);
        let (mark, mark_color): (&str, Color) = if item.waiting > 0 {
            ("◉", app.pulse(theme::RED.into(), 1_000))
        } else if lead && !status.waits_for_you() {
            ("◆", theme::MAUVE.into())
        } else if status == Status::Working {
            (app.spinner("●"), color(status))
        } else {
            (
                glyph(app, status),
                app.call_of(agent, status).unwrap_or_else(|| color(status)),
            )
        };
        put(
            buffer,
            x + 2,
            y,
            room.saturating_sub(2).min(1),
            mark,
            fg(mark_color),
        );
        let style = if selected {
            bold(theme::LAVENDER)
        } else if item.context {
            fg(theme::DIM)
        } else {
            fg(theme::TEXT)
        };
        (app.title(agent), style, 4)
    } else {
        let style = if selected {
            bold(theme::LAVENDER)
        } else {
            bold(theme::MAUVE)
        };
        (heading(app, &item.id).to_owned(), style, 2)
    };
    // What is hidden is said in words if they fit, and the name is cut first.
    let room = room.saturating_sub(at + 1);
    let mut words = fold_words(item);
    if label.width() + words.width() > usize::from(room) {
        words = fold_short(item);
    }
    if asked {
        words.push_str(" ◐");
    }
    let said = u16::try_from(words.width()).unwrap_or(0).min(room);
    let label = fit(&label, usize::from(room - said));
    let after = put(buffer, x + at, y, room - said, &label, label_style);
    put(buffer, after, y, said, &words, words_style);
}

/// Draws the rows of `items` that fit, the selection among them, under a line
/// of titles; returns how many are drawn.
fn table(
    app: &mut App,
    buffer: &mut Buffer,
    inside: Rect,
    items: &[Item],
    (name_width, columns): (u16, &[(Column, u16)]),
) -> u16 {
    let left = inside.x + 2;
    let mut x = left + name_width;
    put(
        buffer,
        left + 4,
        inside.y,
        name_width.saturating_sub(5),
        "NAME",
        bold(theme::MAUVE),
    );
    for (column, width) in columns {
        let room = width.saturating_sub(1);
        let title = match column.title() {
            "REPOSITORY" if room < 10 => "REPO",
            title => title,
        };
        put(buffer, x, inside.y, room, title, bold(theme::MAUVE));
        x += width;
    }
    let top = inside.y + 2;
    let visible = usize::from(inside.bottom().saturating_sub(top));
    let at = items
        .iter()
        .position(|i| Some(&i.id) == app.selected.as_ref())
        .unwrap_or(0);
    let skip = (at + 1).saturating_sub(visible);
    let mut hits = Vec::new();
    let mut y = top;
    for item in items.iter().skip(skip).take(visible) {
        if Some(&item.id) == app.selected.as_ref() {
            put(buffer, inside.x, y, 1, "▸", bold(theme::LAVENDER));
        }
        // A heading has no other column.
        let room = match app.agent(&item.id) {
            Some(_) => name_width,
            None => inside.width.saturating_sub(2),
        };
        name(app, buffer, left, y, room, item);
        if let Some(agent) = app.agent(&item.id) {
            let mut x = left + name_width;
            for (column, width) in columns {
                let room = width.saturating_sub(1);
                let (text, style) = column.text(app, agent, room);
                let style = if item.context { fg(theme::DIM) } else { style };
                put(buffer, x, y, room, &text, style);
                x += width;
            }
        }
        // A parent shown for the filter is not one of its matches.
        if !item.context {
            hits.push((Rect::new(inside.x, y, inside.width, 1), item.id.clone()));
        }
        y += 1;
    }
    app.hits.extend(hits);
    y - top
}

/// Every agent, under the one that leads it.
pub(super) fn all(app: &mut App, buffer: &mut Buffer, area: Rect) {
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
    let taught = if app.newcomer() && count > 0 {
        crate::teach::first_sessions(usize::from(inside.width.saturating_sub(4).min(90)))
    } else {
        Vec::new()
    };
    // The list keeps three rows at least; the lines take what is left.
    let under = u16::try_from(taught.len() + 1).unwrap_or(0);
    let teaches = !taught.is_empty() && inside.height >= under + 5;
    let list = Rect {
        height: inside.height - if teaches { under } else { 0 },
        ..inside
    };
    let items = rows::all(app);
    let (width, columns) = columns(app, &items, inside.width.saturating_sub(3));
    let drawn = table(app, buffer, list, &items, (width, &columns));
    if items.is_empty() && !app.filter.is_empty() {
        let top = (inside.y + 2).min(inside.bottom());
        let height = inside.bottom() - top;
        let rows = Rect {
            y: top,
            height,
            ..inside
        };
        nobody(app, buffer, rows);
    }
    if teaches {
        let width = inside.width.saturating_sub(2);
        for (y, line) in (inside.y + 3 + drawn..).zip(&taught) {
            put(buffer, inside.x + 2, y, width, line, fg(theme::DIM));
        }
    }
}
