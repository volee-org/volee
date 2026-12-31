//! A conversation on screen: a window whose title says which agent it is, the
//! pane, the keys on its bottom border, and the last line of the screen, that says
//! in words whose the keys are. In a small terminal, or when the person chose so,
//! it has the whole screen: the last line gives the keys there, and the title says
//! whose they are. A pane larger than the room is cut around its cursor, keeping
//! the bottom; a smaller one is framed. A Rex pane is made as big as the view
//! (ADR 0026); a tmux pane is never resized.
//!
//! A pane taller than the room folds its runs of blank rows into one line
//! first (the rule of ADR 0017): Claude Code pins its prompt to the bottom of
//! a tall pane, and the bottom alone would show none of its reply.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use unicode_width::UnicodeWidthStr;
use volee_live::{Cell, Frame, History};

use super::{LiveView, Phase, Placed, ViewMode};
use crate::app::{App, Status};
use crate::draw::{Frame as Box, boxed, color, fit, place_named, put, role_in};
use crate::messages::fitted;
use crate::missions::facts::title_of;
use crate::select::map::{self, Joint};
use crate::theme::{self, badge, bold, fg};

/// Under this size a conversation has the whole screen.
const SMALL: (u16, u16) = (100, 30);

/// How long what is in sight around a conversation is not drawn again.
const BEHIND_MS: i64 = 1_000;

/// What was drawn behind a conversation, and when.
#[derive(Clone, Debug)]
pub(crate) struct Behind {
    buffer: Buffer,
    at: i64,
}

/// The window of a conversation on `screen`: about 95 % of it, over the bottom
/// line, which is the conversation's too. None when it has the whole screen.
fn window_on(screen: Rect, full: bool) -> Option<Rect> {
    if full || screen.width < SMALL.0 || screen.height < SMALL.1 {
        return None;
    }
    let share = |of: u16| u16::try_from(u32::from(of) * 95 / 100).unwrap_or(of);
    let above = screen.height - 1;
    let (width, height) = (share(screen.width), share(above));
    Some(Rect::new(
        screen.x + (screen.width - width) / 2,
        screen.y + (above - height) / 2,
        width,
        height,
    ))
}

/// The room of the agent's screen in its conversation. The one place that says
/// it: the terminal of the agent is given this size, and is drawn there.
pub(crate) fn room(screen: Rect, full: bool) -> Rect {
    match window_on(screen, full) {
        Some(at) => Rect::new(at.x + 1, at.y + 1, at.width - 2, at.height - 2),
        None => Rect::new(
            screen.x,
            screen.y + 1,
            screen.width,
            screen.height.saturating_sub(2),
        ),
    }
}

/// The color of the frame and of the label: whose the keys are.
fn tint(view: &LiveView) -> theme::Role {
    match (view.on(), view.mode) {
        (false, _) => theme::RED,
        (true, ViewMode::Insert) => theme::GREEN,
        (true, ViewMode::Normal) => theme::MAUVE,
    }
}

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

/// A line of the view: a row of the pane, or a run of blank ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Row(u16),
    Blank { first: u16, rows: u16 },
}

impl Line {
    fn first(self) -> u16 {
        match self {
            Self::Row(row) | Self::Blank { first: row, .. } => row,
        }
    }
}

/// Fewer blank rows than this are shown as they are.
const FOLD: u16 = 3;

fn blank(frame: &Frame, row: u16) -> bool {
    frame.row(row).iter().all(|c| {
        matches!(c.text.as_str(), "" | " ")
            && c.style.bg == volee_live::Color::Default
            && !c.style.inverse
    })
}

/// The pane's rows as lines, runs of blank ones folded when they do not all
/// fit in `height`. The cursor's row is never folded.
fn lines(frame: &Frame, height: u16) -> Vec<Line> {
    if frame.rows <= height {
        return (0..frame.rows).map(Line::Row).collect();
    }
    let cursor = frame.cursor.map(|c| c.1);
    let empty = |row: u16| Some(row) != cursor && blank(frame, row);
    let mut lines = Vec::new();
    let mut row = 0;
    while row < frame.rows {
        let run = (row..frame.rows).take_while(|r| empty(*r)).count();
        let run = u16::try_from(run).unwrap_or(0);
        if run >= FOLD {
            lines.push(Line::Blank {
                first: row,
                rows: run,
            });
            row += run;
        } else {
            lines.extend((row..=row + run.min(frame.rows - row - 1)).map(Line::Row));
            row += run + 1;
        }
    }
    lines
}

/// Writes `lines` of the pane, from its column `from`, into `area`.
fn pane(buffer: &mut Buffer, frame: &Frame, lines: &[Line], area: Rect, from: u16) {
    map::screen(area, frame.columns.saturating_sub(from));
    for (line, y) in lines.iter().zip(0..area.height) {
        let cells = match *line {
            Line::Row(row) => frame.row(row),
            Line::Blank { rows, .. } => {
                let text = format!("⋯ {rows} blank rows ⋯");
                put(
                    buffer,
                    area.x,
                    area.y + y,
                    area.width,
                    &text,
                    fg(theme::DIM),
                );
                map::mark(Rect::new(area.x, area.y + y, area.width, 1));
                continue;
            }
        };
        let shown = area.width.min(frame.columns.saturating_sub(from));
        for x in 0..shown {
            let at = usize::from(from + x);
            let cell = &cells[at];
            if let Some(link) = &cell.link {
                map::link(area.x + x, area.y + y, link);
            }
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
        let beyond = usize::from(from + area.width);
        if cells
            .get(beyond..)
            .is_some_and(|rest| rest.iter().any(|c| !matches!(c.text.as_str(), "" | " ")))
        {
            let at = (area.right() - 1, area.y + y);
            buffer[at].set_symbol("›").set_style(fg(theme::DIM));
            map::mark(Rect::new(at.0, at.1, 1, 1));
        }
        // The two rows are one line, when all of it is in sight.
        if let Line::Row(row) = *line
            && from == 0
            && shown == frame.columns
            && y + 1 < area.height
            && frame.wrapped.contains(&row)
        {
            map::joint(area.x + shown - 1, area.y + y, Joint::Exact);
        }
    }
}

/// The label of the mode.
fn mode_label(view: &LiveView) -> &'static str {
    match view.mode {
        ViewMode::Normal => " NORMAL ",
        ViewMode::Insert => " INSERT ",
    }
}

fn rule(buffer: &mut Buffer, y: u16, width: u16, style: Style) {
    for x in 0..width {
        buffer[(x, y)].set_symbol("━").set_style(style);
    }
}

/// Writes what is in sight around the window, and the window's frame. What is
/// behind is drawn on a copy, once a second at most: nothing of it is used, and
/// an agent that writes does not draw the Tree or the birds each time.
fn around(app: &App, view: &mut LiveView, buffer: &mut Buffer, at: Rect) {
    let old = view.behind.as_ref();
    let fresh = old.is_some_and(|behind| {
        behind.buffer.area == buffer.area && (0..BEHIND_MS).contains(&(app.now - behind.at))
    });
    if !fresh {
        let mut copy = app.clone();
        (copy.live, copy.asks, copy.popup, copy.overlay) = (None, None, None, None);
        copy.act.put_aside();
        let mut drawn = Buffer::empty(buffer.area);
        crate::draw::screen(&mut copy, &mut drawn);
        // It noted its own panels, over which nothing can be selected.
        map::clear();
        crate::draw::windows::none_open();
        view.behind = Some(std::boxed::Box::new(Behind {
            buffer: drawn,
            at: app.now,
        }));
    }
    if let Some(behind) = &view.behind {
        buffer.content.clone_from(&behind.buffer.content);
    }
    crate::draw::windows::open_at(buffer, at, "");
    let style = fg(tint(view));
    for y in [at.y, at.bottom() - 1] {
        for x in at.x..at.right() {
            buffer[(x, y)].set_style(style);
        }
    }
    for y in at.y..at.bottom() {
        for x in [at.x, at.right() - 1] {
            buffer[(x, y)].set_style(style);
        }
    }
}

/// What the top line says after the name, within `room`: the role, the mission
/// and its action in progress, the repository, the branch and the multiplexer.
/// What does not fit goes whole, from the end.
fn about(app: &App, view: &LiveView, room: u16) -> String {
    let mut head = Vec::new();
    let mut goal = None;
    let mut titled = false;
    let mut tail = Vec::new();
    if let Some(agent) = app.agent(view.agent_session()) {
        let role = role_in(app, agent);
        if role != view.name {
            head.push(role.to_owned());
        }
        let name = agent.mission.as_ref();
        let card = name.and_then(|name| app.snapshot.missions.iter().find(|c| &c.name == name));
        if let Some(card) = card {
            let title = title_of(card);
            // The session of a coordinator keeps its name when its mission is given
            // another one: the new one is not said yet then.
            let said = title == view.name || card.shown.is_none() && card.name == view.name;
            let action = card.actions.iter().find(|a| Some(a.id) == agent.action);
            goal = action.map(|action| {
                let goal = action.goal.lines().next().unwrap_or_default();
                if said {
                    goal.to_owned()
                } else {
                    format!("{title}: {goal}")
                }
            });
            if !said {
                head.push(title);
                titled = true;
            }
        }
        tail.push(place_named(agent));
        // A branch nobody works on says nothing: the base has no base.
        let away = agent.base.is_some() && agent.base != agent.branch;
        let branch = app.branch_of(agent).filter(|_| agent.wrote || away);
        tail.extend(branch.map(|branch| format!("branch {branch}")));
    }
    if !view.own && !view.multiplexer.is_empty() {
        tail.push(format!("in {}", view.multiplexer));
    }
    // The action gives way after what follows it, and what follows comes back
    // when an action too long left the room.
    let mut with = head.clone();
    if let Some(goal) = goal {
        // It says the title of its mission too.
        with.truncate(with.len() - usize::from(titled));
        with.push(goal);
    }
    for (first, least) in [(&with, with.len()), (&head, 0)] {
        let mut parts: Vec<&str> = first.iter().chain(&tail).map(String::as_str).collect();
        while parts.len() >= least.max(1) {
            let line: String = parts.iter().flat_map(|part| ["  ·  ", part]).collect();
            if line.width() <= usize::from(room) {
                return line;
            }
            parts.pop();
        }
    }
    String::new()
}

/// The least of a name that is shown before what is beside it gives way.
const NAME: u16 = 12;

/// The first line: the state, the name, what the agent is about, and the first of
/// `infos` that has the room. Each says less than the one before.
fn header(app: &App, view: &LiveView, buffer: &mut Buffer, infos: &[String]) {
    let (mut x, y, width) = if let Some(at) = view.window {
        (at.x + 2, at.y, at.right() - 1)
    } else {
        let width = buffer.area.width;
        rule(buffer, 0, width, fg(tint(view)));
        // No frame around it: the mode is said here too.
        let x = if view.on() {
            put(buffer, 1, 0, width, mode_label(view), badge(tint(view)))
        } else {
            2
        };
        (x, 0, width)
    };
    let agent = app.agent(view.agent_session());
    let (glyph, words, tint) = match (&view.phase, agent) {
        (Phase::Left(_), _) => ("◌", "left".to_owned(), theme::DIM.into()),
        (Phase::Gone(_), _) => ("◌", "gone".to_owned(), theme::DIM.into()),
        (Phase::Unreachable(_), _) => ("?", "unreachable".to_owned(), theme::RED.into()),
        (Phase::Elsewhere(_), _) => ("?", "no view".to_owned(), theme::RED.into()),
        (_, Some(agent)) => {
            let status = app.status(agent);
            (status.glyph(), status.words(), color(status))
        }
        // A terminal of volee's own is not always an agent of the daemon yet.
        (_, None) if view.own => ("▸", "terminal".to_owned(), theme::GREEN.into()),
        (_, None) if view.went_elsewhere() => {
            ("◌", "goes on elsewhere".to_owned(), theme::DIM.into())
        }
        (_, None) => ("◌", "gone".to_owned(), theme::DIM.into()),
    };
    x = put(
        buffer,
        x,
        y,
        width.saturating_sub(x),
        &format!(" {glyph} {words}"),
        fg(tint),
    );
    x = put(buffer, x, y, width.saturating_sub(x), "  ", Style::new());
    let room = width.saturating_sub(x);
    // One blank and two of the border around it, and one after the name.
    let takes = |info: &str| if info.is_empty() { 1 } else { wide(info) + 6 };
    let least = wide(&view.name).min(NAME);
    let info = infos
        .iter()
        .find(|info| takes(info) + least <= room)
        .map_or("", String::as_str);
    let kept = takes(info);
    let name = fit(&view.name, usize::from(room.saturating_sub(kept)));
    x = put(buffer, x, y, room, &name, bold(theme::TEXT));
    // What it is about gives way to that the screen is cut, or old.
    let about = about(app, view, width.saturating_sub(x + kept));
    put(
        buffer,
        x,
        y,
        width.saturating_sub(x),
        &format!("{about} "),
        fg(theme::DIM),
    );
    if !info.is_empty() {
        let right = format!(" {info} ");
        let at = width.saturating_sub(wide(&right) + 2);
        put(buffer, at, y, wide(&right), &right, fg(theme::DIM));
    }
}

/// Where the way back leads: the setup when it is what opened the view.
fn back_to(app: &App) -> &'static str {
    if app.setup.is_some() {
        "the setup"
    } else {
        "volee"
    }
}

fn wide(text: &str) -> u16 {
    u16::try_from(text.width()).unwrap_or(u16::MAX)
}

/// Whether another window has the keys, over the conversation.
fn under_a_window(app: &App) -> bool {
    app.asks.is_some() || app.overlay.is_some() || app.popup.is_some()
}

/// The keys that do something now, each with its rank: the first ones are the last to
/// go. In a narrow window the diff goes first, then the history, then the settings of
/// the agent, then the list of keys: the way to write and the way out stay. Where every key is the agent's, the
/// way out comes first, then that `esc` is none: it cuts the turn of an agent at work.
fn offered(app: &App, view: &LiveView, room: u16) -> Vec<(u8, String)> {
    if under_a_window(app) {
        return Vec::new();
    }
    if view.bereft() {
        // Every letter is a text there.
        let most = usize::from(room.saturating_sub(40));
        let closes = match app.opens_again(view, most) {
            Some(again) => format!("esc closes, then {again}"),
            None if app.setup.is_some() => "esc closes, back to the setup".to_owned(),
            None => "esc closes".to_owned(),
        };
        return vec![(0, closes)];
    }
    let out = (0, format!("esc back to {}", back_to(app)));
    if !view.on() {
        let again = matches!(view.phase, Phase::Unreachable(_));
        let again = again.then(|| (1, "r try again".to_owned()));
        return again.into_iter().chain([out]).collect();
    }
    if view.typing() {
        let back = app.back_key();
        let agent = app.agent(view.agent_session());
        let works = agent.is_some_and(|agent| app.status(agent) == Status::Working);
        let esc = if works {
            "esc interrupts the agent"
        } else {
            "esc goes to the agent"
        };
        return vec![
            (0, format!("{back} stop writing")),
            (1, esc.to_owned()),
            (2, format!("{back} again closes")),
        ];
    }
    let mut keys = vec![(0, "i write".to_owned())];
    let history = view.frame.as_ref().map(|frame| &frame.history);
    if history.is_some_and(|history| !matches!(history, History::None(_))) {
        keys.push((3, "j k scroll back".to_owned()));
    }
    let agent = app.agent(view.agent_session());
    if agent.is_some_and(|agent| app.has_a_diff(agent).is_ok()) {
        keys.push((4, "d diff".to_owned()));
    }
    if agent.is_some() {
        let settings = crate::gestures::TUNE.label();
        keys.push((2, format!("{settings} settings")));
    }
    keys.push(out);
    keys.push((1, "? all keys".to_owned()));
    keys
}

/// Writes them on the bottom border of the window.
fn border(app: &App, view: &LiveView, buffer: &mut Buffer, at: Rect) {
    let room = at.width.saturating_sub(6);
    let keys = fitted(offered(app, view, room), room);
    if keys.is_empty() {
        return;
    }
    let (x, y) = (at.x + 2, at.bottom() - 1);
    let keys = format!(" {keys} ");
    put(buffer, x, y, room + 2, &keys, fg(theme::DIM));
    crate::draw::windows::keys(buffer, x, y, room + 2, &keys);
}

/// Whose the keys are, for the title of a conversation that has the whole screen: its
/// last line gives the keys.
fn whose(app: &App, view: &LiveView) -> Option<&'static str> {
    if view.window.is_some() || under_a_window(app) {
        return None;
    }
    Some(match (view.on(), view.typing(), &view.phase) {
        (false, ..) => "nothing you type is sent",
        (_, true, Phase::Opening) => "what you type waits for it",
        (_, true, _) => "every key goes to it",
        (_, false, _) => "your keys are volee's",
    })
}

/// The mode and its color, then where the person is, in one sentence around the name
/// of the agent.
fn mode_words(
    app: &App,
    view: &LiveView,
) -> (&'static str, theme::Role, &'static str, &'static str) {
    const NONE: &str = "nothing you type is sent to ";
    let opening = view.phase == Phase::Opening;
    match view.phase {
        _ if app.asks.is_some() => ("FOR YOU", theme::RED, "keys answer here, none goes to ", ""),
        Phase::Opening | Phase::Live => {
            let (mode, tint) = if view.typing() {
                ("INSERT", theme::GREEN)
            } else {
                ("NORMAL", theme::MAUVE)
            };
            let (before, after) = match (view.typing(), opening) {
                _ if app.overlay.is_some() => ("a window over ", ": it has your keys"),
                (true, true) => ("opening ", ": what you type waits for it"),
                (true, false) => ("writing to ", ": every key goes to it"),
                (false, true) => ("opening ", ": your keys are volee's"),
                (false, false) => ("reading ", ": your keys are volee's"),
            };
            (mode, tint, before, after)
        }
        Phase::Left(_) => ("LEFT", theme::RED, NONE, ""),
        Phase::Gone(_) => ("GONE", theme::RED, NONE, ""),
        Phase::Unreachable(_) | Phase::Elsewhere(_) => ("VIEW", theme::RED, NONE, ""),
    }
}

/// A popup has every key and every click: the bottom line says so, and nothing else.
fn popup_line(app: &App, buffer: &mut Buffer, y: u16) -> bool {
    let Some((popup, (words, style))) = app.popup.as_ref().zip(crate::popup::sentence(app)) else {
        return false;
    };
    let mode = format!(" {} ", popup.mode());
    let x = put(buffer, 1, y, 12, &mode, badge(theme::YELLOW)) + 2;
    let note = app.note.as_deref().filter(|_| app.now < app.note_until);
    let (words, style) = note.map_or((words.as_str(), style), |note| (note, fg(theme::YELLOW)));
    let room = buffer.area.right().saturating_sub(x + 1);
    put(buffer, x, y, room, words, style);
    true
}

/// The last line of the screen: the mode, where the person is, and the badge of what
/// waits elsewhere. Without a window around the conversation it gives the keys
/// instead. On a narrow screen the badge and the keys stay, the words go. Under a
/// popup, that every key is the popup's.
fn bottom(app: &mut App, buffer: &mut Buffer) {
    let Some(view) = &app.live else {
        return;
    };
    let area = buffer.area;
    let y = area.bottom() - 1;
    for x in area.left()..area.right() {
        buffer[(x, y)].reset();
    }
    map::bare(Rect::new(area.x, y, area.width, 1));
    if popup_line(app, buffer, y) {
        app.watch.at = None;
        return;
    }
    let (mode, tint, before, after) = mode_words(app, view);
    let x = put(buffer, 1, y, 12, &format!(" {mode} "), badge(tint)) + 2;
    let room = area.right().saturating_sub(x + 2);
    let waiting = if app.asks.is_some() {
        0
    } else {
        app.asks_waiting().len()
    };
    let mark = format!(" ● {waiting} FOR YOU ");
    let opens = match app.asks_opener() {
        key if key.is_empty() => key,
        key if wide(&mark) + wide(&key) + 7 > room => String::new(),
        key => format!(" {key} opens"),
    };
    let news = app
        .asks_news()
        .map_or_else(String::new, |news| format!("  {news}"));
    // What the badge leaves, and its gap.
    let left = if waiting == 0 {
        room
    } else {
        room.saturating_sub(wide(&mark) + wide(&opens) + 3)
    };
    let offers = if view.window.is_none() {
        offered(app, view, left)
    } else {
        Vec::new()
    };
    let note = app.note.as_ref().filter(|_| app.now < app.note_until);
    let beside = left.saturating_sub(wide(&news));
    let (mut says, mut keys) = (String::new(), String::new());
    if let Some(note) = note {
        // What was just said has the line for itself when it needs it.
        if waiting == 0 || wide(note) <= beside {
            says = fit(note, usize::from(left));
            keys = fitted(offers, left.saturating_sub(wide(&says) + 3));
        }
        if wide(&says) + wide(&keys) + 3 > left {
            keys.clear();
        }
    } else if offers.is_empty() {
        // The sentence with its name cut when it must be; nothing when the name would
        // be lost.
        let name = beside.checked_sub(wide(before) + wide(after));
        if let Some(most) = name.filter(|most| *most >= wide(&view.name).min(NAME)) {
            says = format!("{before}{}{after}", fit(&view.name, usize::from(most)));
        }
    } else {
        let stay = offers.iter().filter(|(rank, _)| *rank == 0).cloned();
        let least = wide(&fitted(stay.collect(), left));
        keys = fitted(offers, beside.max(least));
        if wide(&keys) > left {
            keys.clear();
        }
    }
    // Said for a few seconds, in what the rest leaves.
    let after = if says.is_empty() && keys.is_empty() {
        left + 3
    } else {
        left.saturating_sub(wide(&says) + wide(&keys))
    };
    let news = if after < 10 {
        String::new()
    } else {
        fit(&news, usize::from(after))
    };
    let mut x = put(buffer, x, y, room, &says, fg(theme::TEXT));
    if !keys.is_empty() {
        x += if says.is_empty() { 0 } else { 3 };
        crate::draw::windows::keys(buffer, x, y, wide(&keys), &keys);
        x += wide(&keys);
    }
    if waiting == 0 {
        app.watch.at = None;
        return;
    }
    if !says.is_empty() || !keys.is_empty() {
        x += 3;
    }
    let left = |x: u16| area.right().saturating_sub(x);
    let from = x;
    x = put(buffer, x, y, left(x), &mark, badge(theme::RED));
    x = put(buffer, x, y, left(x), &opens, fg(theme::RED));
    app.watch.at = Some(Rect::new(from, y, x.saturating_sub(from), 1));
    put(buffer, x, y, left(x), &news, bold(theme::RED));
}

/// A window over the last screen, saying why nothing moves any more.
fn ended(app: &App, view: &mut LiveView, buffer: &mut Buffer, body: Rect) {
    if view.bereft() {
        super::unsent::draw(view, buffer, body);
        return;
    }
    let back = app.back_key();
    let to = back_to(app);
    let (title, why, keys) = match &view.phase {
        Phase::Left(why) => ("the agent left the pane", why, format!("↵ back to {to}")),
        Phase::Gone(why) if view.own => ("the program ended", why, format!("↵ back to {to}")),
        Phase::Gone(why) => ("the pane is gone", why, format!("↵ back to {to}")),
        Phase::Unreachable(why) => (
            "cannot read this pane",
            why,
            format!("r try again     ↵ or {back} back to {to}"),
        ),
        // It is only under a text.
        Phase::Elsewhere(_) | Phase::Opening | Phase::Live => return,
    };
    let width = body.width.saturating_sub(4).min(76);
    let inner = usize::from(width.saturating_sub(6));
    let mut lines = crate::draw::windows::wrap(why, inner);
    lines.push(String::new());
    lines.push(format!("{} is not typed into any more.", view.name));
    if view.unsent() {
        lines.push(super::NOT_SENT.to_owned());
    }
    lines.push(String::new());
    let rows = u16::try_from(lines.len() + 1).unwrap_or(u16::MAX);
    let inside = crate::draw::windows::window(buffer, body, width, rows, title);
    crate::draw::windows::foot(buffer, inside, &keys);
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

/// Writes a screen whose terminal is as big as `room`, nothing folded: while
/// a new size is on its way, what is around the cursor. Returns where it went
/// and its cursor.
pub(crate) fn exact(
    buffer: &mut Buffer,
    frame: &Frame,
    room: Rect,
) -> (Placed, Option<(u16, u16)>) {
    let top = from_the_end(frame.rows, room.height, frame.cursor.map(|c| c.1));
    let shown: Vec<Line> = (top..frame.rows)
        .take(usize::from(room.height))
        .map(Line::Row)
        .collect();
    let width = room.width.min(frame.columns);
    pane(buffer, frame, &shown, Rect { width, ..room }, 0);
    let cursor = frame.cursor.and_then(|(x, y)| {
        let y = y.checked_sub(top).filter(|y| *y < room.height)?;
        (x < width).then_some((room.x + x, room.y + y))
    });
    let placed = Placed {
        at: (room.x, room.y),
        column: 0,
        rows: shown.iter().map(|line| line.first()).collect(),
        width,
    };
    (placed, cursor)
}

/// Why the terminal is smaller than the room it has.
fn smaller(view: &LiveView) -> String {
    if view.multiplexer == "Rex" {
        return "its pane is smaller: Rex has not given volee its size".to_owned();
    }
    if view.takes_the_size() {
        return "its terminal is smaller: its new size is on its way".to_owned();
    }
    let whose = view.multiplexer;
    format!("its pane is smaller: volee does not resize a {whose} pane")
}

/// That some of its screen is out of sight, and the key that shows more of it: the one
/// that works now, or that there is none.
fn cut_words(app: &App, view: &LiveView) -> Vec<String> {
    let part = "part of its screen".to_owned();
    let more = if under_a_window(app) {
        return vec![part];
    } else if view.takes_the_size() && view.multiplexer != "Rex" {
        "its new size is on its way".to_owned()
    } else if view.window.is_none() {
        "no room for more".to_owned()
    } else if view.typing() {
        format!("{} f shows more", app.back_key())
    } else {
        "f shows more".to_owned()
    };
    vec![format!("{part} · {more}"), part]
}

/// What the title says at its end, each time shorter: whose the keys are when nothing
/// else says it, and what is out of sight, its screen being `cut` or not.
fn told(app: &App, view: &LiveView, cut: bool) -> Vec<String> {
    let mut infos = match (&view.phase, &view.frame) {
        (Phase::Left(_) | Phase::Gone(_), Some(_)) => vec!["last screen".to_owned()],
        (Phase::Opening, None) => vec!["opening…".to_owned()],
        _ if cut => cut_words(app, view),
        _ => Vec::new(),
    };
    let below = match view.frame.as_ref().map(|frame| &frame.history) {
        Some(History::Kept { below, .. }) if view.on() => *below,
        _ => 0,
    };
    if below > 0 {
        let far = format!("{below} lines below");
        infos = infos.iter().map(|info| format!("{far} · {info}")).collect();
        infos.push(far);
    }
    if let Some(whose) = whose(app, view) {
        let first = infos.first().map(|info| format!("{whose} · {info}"));
        infos.insert(0, first.unwrap_or_else(|| whose.to_owned()));
    }
    infos
}

/// Draws the view in its window, and notes where the pane went.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer) {
    app.watch_asks();
    let Some(mut view) = app.live.take() else {
        return;
    };
    let area = buffer.area;
    view.window = window_on(area, app.kept.full);
    match view.window {
        Some(at) => around(app, &mut view, buffer, at),
        None => view.behind = None,
    }
    let body = room(area, app.kept.full);
    view.placed = Placed::default();
    view.cursor = None;
    let mut cut = false;
    if let Some(frame) = &view.frame {
        let (columns, rows) = (frame.columns, frame.rows);
        let framed = columns + 2 <= body.width && rows + 2 <= body.height;
        let (room, from, lines) = if framed {
            let outer = Rect::new(
                body.x + (body.width - columns - 2) / 2,
                body.y + (body.height - rows - 2) / 2,
                columns + 2,
                rows + 2,
            );
            boxed(buffer, outer, "", Box::Plain);
            if outer.bottom() < body.bottom() {
                let note = smaller(&view);
                put(
                    buffer,
                    outer.x + 1,
                    outer.bottom(),
                    body.right() - outer.x - 1,
                    &note,
                    fg(theme::DIM),
                );
            }
            let room = Rect::new(outer.x + 1, outer.y + 1, columns, rows);
            (room, 0, lines(frame, rows))
        } else {
            let mut lines = lines(frame, body.height);
            let total = u16::try_from(lines.len()).unwrap_or(u16::MAX);
            let room = Rect::new(
                body.x,
                body.y,
                columns.min(body.width),
                total.min(body.height),
            );
            let cursor = frame.cursor.and_then(|(_, y)| {
                let at = lines.iter().position(|line| *line == Line::Row(y))?;
                u16::try_from(at).ok()
            });
            let from = from_the_start(columns, room.width, frame.cursor.map(|c| c.0));
            let top = usize::from(from_the_end(total, room.height, cursor));
            lines = lines.split_off(top);
            let below = lines.split_off(usize::from(room.height).min(lines.len()));
            // A run of blank rows folded in sight hides nothing.
            let above = lines.first().map_or(0, |line| line.first());
            cut = above > 0 || !below.is_empty() || columns > room.width;
            (room, from, lines)
        };
        pane(buffer, frame, &lines, room, from);
        view.cursor = frame.cursor.filter(|_| view.typing()).and_then(|(x, y)| {
            let x = x.checked_sub(from).filter(|x| *x < room.width)?;
            let y = lines.iter().position(|line| *line == Line::Row(y))?;
            Some((room.x + x, room.y + u16::try_from(y).ok()?))
        });
        view.placed = Placed {
            at: (room.x, room.y),
            column: from,
            rows: lines.iter().map(|line| line.first()).collect(),
            width: room.width,
        };
    }
    header(app, &view, buffer, &told(app, &view, cut));
    if let Some(at) = view.window {
        border(app, &view, buffer, at);
    }
    ended(app, &mut view, buffer, body);
    if app.asks.is_some() || app.overlay.is_some() {
        view.cursor = None;
    }
    app.live = Some(view);
    bottom(app, buffer);
    crate::asks::draw(app, buffer, body);
    if app.overlay.is_some() {
        crate::draw::windows::overlay(app, buffer, area);
    }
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
    fn blank_rows_fold_only_when_the_pane_does_not_fit() {
        let cell = |text: &str| Cell {
            text: text.to_owned(),
            ..Cell::default()
        };
        let frame = Frame {
            columns: 1,
            rows: 9,
            cells: ["a", " ", " ", " ", "b", " ", " ", " ", " "]
                .map(cell)
                .to_vec(),
            cursor: Some((0, 7)),
            ..Frame::default()
        };
        let blank = |first, rows| Line::Blank { first, rows };
        assert_eq!(
            lines(&frame, 5),
            vec![
                Line::Row(0),
                blank(1, 3),
                Line::Row(4),
                Line::Row(5),
                Line::Row(6),
                Line::Row(7),
                Line::Row(8),
            ]
        );
        assert_eq!(lines(&frame, 9).len(), 9);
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
