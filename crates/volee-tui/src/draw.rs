//! The screen, as a function of the state. Everything is written straight
//! into a buffer, so that the loop can compare it with the one on the
//! terminal and write nothing when they are equal.

mod bars;
pub(crate) mod cards;
pub(crate) mod counts;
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
use volee_proto::ui::{OnMission, Place, UiAgent};
use volee_proto::weight::CacheState;

pub(crate) use bars::leaving_words;
pub(crate) use counts::Counts;

use crate::act;
use crate::app::{App, CLOSED, Connection, Section, Status, Zone};
use crate::drawer::Shape;
use crate::select::map;
use crate::theme::{self, badge, bold, fg};

/// Under this many columns the rail opens over the view.
pub(crate) const NARROW: u16 = 100;
/// From this many columns on, the rail is wider.
const WIDE: u16 = 160;
/// From this many lines on, there is more room under the rail.
const TALL: u16 = 48;

/// Draws the whole screen.
pub fn draw(app: &mut App, buffer: &mut Buffer) {
    let area = buffer.area;
    app.width = area.width;
    app.hits.clear();
    app.inbox.hits.clear();
    app.presses.clear();
    app.still();
    map::clear();
    windows::none_open();
    // Under every panel: the lines of the top, the body, the last line.
    let top = bars::height(app);
    if area.height > top + 1 {
        for y in (0..top).chain([area.height - 1]) {
            map::bare(Rect::new(area.x, area.y + y, area.width, 1));
        }
        let body = area.height - top - 1;
        map::bare(Rect::new(area.x, area.y + top, area.width, body));
    }
    let palette = app.look.palette();
    theme::activate(palette);
    screen(app, buffer);
    crate::popup::draw(app, buffer);
    let popup = app.popup.as_ref().map(crate::popup::Popup::pane);
    let live = app.live.as_ref().map(crate::live::LiveView::pane);
    let conversation = app.live.as_ref().and_then(|view| view.window);
    // The top line stays lit over a drawer, which is not a question.
    let drawer = app.drawer();
    let drawer = drawer.map(|_| crate::drawer::place(bars::around(app, area)));
    let lit_line = (drawer.is_some() && drawer == windows::open())
        .then(|| buffer.content[..usize::from(area.width)].to_vec());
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
    if let Some(line) = lit_line {
        buffer.content[..line.len()].clone_from_slice(&line);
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
    let top = bars::height(app);
    let last = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    let body = Rect::new(area.x, area.y + top, area.width, area.height - top - 1);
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
        && app.shape == Shape::Tree
        && !asked
        && !kept
        && app.connection != Connection::Connecting
    {
        // Nothing under a window: two frames one inside the other are noise.
        if app.snapshot.error.is_none() && app.snapshot.updated_at.is_some() {
            if app.overlay.is_none() && app.drawer().is_none() {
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
        app.beneath(|app| main(app, buffer, body));
    }
    if let Some(drawer) = app.drawer().filter(|_| app.setup.is_none()) {
        // What came of an action, or a work, takes the place of the tree.
        if !act::draw::takes_view(app) {
            // What is under it takes no click.
            app.hits.clear();
            app.inbox.hits.clear();
            app.presses.clear();
            let around = bars::around(app, area);
            act::draw::drawer(app, buffer, around, drawer);
        }
    }
    bars::top(app, buffer, area);
    let setup = app
        .setup
        .as_ref()
        .filter(|_| app.overlay.is_none() && !matches!(app.connection, Connection::Offline(_)));
    match setup {
        Some(wizard) => bars::setup(wizard, buffer, last),
        None => bars::bottom(app, buffer, last),
    }
    let under = windows::open();
    if app.setup.is_none() {
        act::draw::overlay(app, buffer, area);
    }
    if app.overlay.is_some() {
        windows::overlay(app, buffer, area);
    }
    if windows::open() != under {
        // A window over them has the clicks.
        app.presses.clear();
    }
    if app.filtering {
        app.presses.clear();
        crate::sift::draw(app, buffer, area);
    }
}

/// The rail and the request of the selected agent on the left, the tree or the
/// list beside them. The room of each depends on the size of the screen alone.
fn main(app: &mut App, buffer: &mut Buffer, body: Rect) {
    let mut view = body;
    if body.width >= NARROW {
        let width = if body.width >= WIDE { 34 } else { 28 };
        let height = if body.height >= TALL { 17 } else { 14 }.min(body.height / 2);
        let left = Rect::new(body.x, body.y, width, body.height - height);
        rail(app, buffer, left);
        let under = Rect::new(body.x, left.bottom(), width, height);
        panel::under(app, buffer, under);
        view = Rect::new(left.right(), body.y, body.width - width, body.height);
    }
    if act::draw::takes_view(app) {
        act::draw::view(app, buffer, view);
        return;
    }
    match app.shape {
        Shape::List => table::all(app, buffer, view),
        Shape::Tree => cards::tree(app, buffer, view),
    }
    crate::sift::border(app, buffer, view);
}

fn size(columns: usize) -> u16 {
    u16::try_from(columns).unwrap_or(u16::MAX)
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

/// What the tree and the list say when the filter shows nobody, and how to leave
/// it: nothing would tell it from a machine where nobody is.
fn nobody(app: &App, buffer: &mut Buffer, inside: Rect) {
    let leave = if app.filtering {
        ""
    } else {
        "esc shows everybody"
    };
    for (y, words) in (inside.y..inside.bottom()).zip(["The filter shows nobody.", leave]) {
        let width = inside.width.saturating_sub(4);
        put(buffer, inside.x + 3, y, width, words, fg(theme::DIM));
    }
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

pub(crate) fn color(status: Status) -> ratatui::style::Color {
    match status {
        Status::Permission
        | Status::Question
        | Status::Waiting
        | Status::InWords { .. }
        | Status::Interrupted
        | Status::Waits(_)
        | Status::Failed => theme::RED.into(),
        Status::AsksAbove | Status::Quota | Status::Stuck => theme::YELLOW.into(),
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
        let mark = held(app, &agents).filter(|_| folded);
        lines.push(Line::Head(section, folded, agents.len(), mark));
        if !folded {
            lines.extend(agents.iter().map(|a| Line::Agent(a.session_id.clone())));
            if !closed.is_empty() {
                let unfolded = app.closed_unfolded();
                let left: Vec<_> = closed.iter().flat_map(|m| &m.agents).copied().collect();
                lines.push(Line::Closed(
                    unfolded,
                    held(app, &left).filter(|_| !unfolded),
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
            Line::Head(section, ..) => app.selected.as_deref() == Some(section.id()),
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
            Line::Closed(unfolded, held, words) => {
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
                if let Some((sign, color)) = held {
                    put(buffer, inside.right() - 2, y, 1, sign, fg(*color));
                }
                hits.push((Rect::new(inside.x, y, inside.width, 1), CLOSED.to_owned()));
            }
            Line::Head(section, folded, count, held) => {
                let mark = if *folded { "▸" } else { "▾" };
                let kept = if held.is_some() { 9 } else { 4 };
                let room = usize::from(inside.width.saturating_sub(kept));
                let mut text = format!("{mark} {}", section.title_in(room));
                if *folded && *count > 0 {
                    text = format!("{text} {count}");
                }
                // Chosen like a line: the mark of the selection before it, its name lit.
                let selected = focused && app.selected.as_deref() == Some(section.id());
                if selected {
                    put(buffer, inside.x, y, 1, "▸", bold(theme::LAVENDER));
                }
                let hue = if selected {
                    theme::LAVENDER
                } else {
                    theme::MAUVE
                };
                let x = put(buffer, inside.x + 1, y, inside.width - 1, &text, bold(hue));
                hits.push((
                    Rect::new(inside.x, y, inside.width, 1),
                    section.id().to_owned(),
                ));
                for x in x + 1..inside.right().saturating_sub(1) {
                    buffer[(x, y)].set_symbol("─").set_style(fg(theme::FAINT));
                }
                let rule = inside.right().saturating_sub(x + 2);
                map::mark(Rect::new(x + 1, y, rule, 1));
                if let Some((sign, color)) = held {
                    put(
                        buffer,
                        inside.right() - 3,
                        y,
                        3,
                        &format!(" {sign} "),
                        fg(*color),
                    );
                }
            }
            Line::Agent(id) | Line::Left(id) => {
                // Under its mission, two columns further.
                let indent = if matches!(line, Line::Left(_)) { 2 } else { 0 };
                let Some(agent) = app.agent(id) else {
                    continue;
                };
                let selected = Some(id) == app.selected.as_ref();
                let status = app.status(agent);
                let sign = cards::role::Role::of(app, agent).sign();
                let lead = sign.is_some();
                let mark = sign.unwrap_or_else(|| glyph(app, status));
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
                let title = app.title(agent);
                let room = inside.width.saturating_sub(8 + indent);
                // The state keeps its column, its marks are on its left: the
                // opinion first, and the letter where the name leaves room.
                let mut marks: Vec<_> = app
                    .seeks_opinion(agent)
                    .then_some(("◐", theme::YELLOW.into()))
                    .into_iter()
                    .chain(letter_mark(agent).map(|color| ("✉", color)))
                    .collect();
                if size(title.width()) + 4 > room {
                    marks.truncate(1);
                }
                let taken = 2 * size(marks.len());
                let end = put(
                    buffer,
                    inside.x + 5 + indent,
                    y,
                    room.saturating_sub(taken),
                    &title,
                    name_style,
                );
                for (at, (sign, color)) in (0..).zip(&marks) {
                    put(buffer, inside.right() - 4 - 2 * at, y, 1, sign, fg(*color));
                }
                // Whole after the name, or not at all.
                if let Some(next) = app.next_of(agent)
                    && end + 1 + size(next.width()) + taken < inside.right() - 2
                {
                    let x = inside.right() - 3 - taken - size(next.width());
                    put(buffer, x, y, size(next.width()), &next, fg(theme::DIM));
                }
                let (badge, badge_color) = if app.calls(agent) {
                    ("◉", app.pulse(theme::RED.into(), 1_000))
                } else if status == Status::Working || app.at_work(agent).is_some() {
                    (app.spinner("●"), color(Status::Working))
                } else if status == Status::AsksAbove {
                    (status.glyph(), color(status))
                } else {
                    ("○", color(status))
                };
                put(buffer, inside.right() - 2, y, 1, badge, fg(badge_color));
                hits.push((Rect::new(inside.x, y, inside.width, 1), id.clone()));
            }
        }
    }
    app.hits.extend(hits);
}

/// A sign and its color.
type Mark = (&'static str, ratatui::style::Color);

/// What a fold that hides `agents` says: one waits, else one would like an
/// opinion.
fn held(app: &App, agents: &[&UiAgent]) -> Option<Mark> {
    match agents.iter().map(|agent| app.wanted(agent)).min() {
        Some(0) => Some(("◉", app.pulse(theme::RED.into(), 1_000))),
        Some(1) => Some(("◐", theme::YELLOW.into())),
        _ => None,
    }
}

/// The color of the `✉` of an agent, when a letter for it did not arrive.
fn letter_mark(agent: &UiAgent) -> Option<ratatui::style::Color> {
    use volee_proto::notice::NoticeState::{NotDelivered, Waiting};
    let letter = agent.letter.as_ref();
    if let Some(letter) = letter.filter(|l| l.state != LetterState::Arrived) {
        return Some(crate::write::color(letter));
    }
    let report = agent.report.as_ref().map(|r| r.state);
    if report == Some(Waiting) || agent.role_notice.as_ref().map(|n| n.state) == Some(Waiting) {
        return Some(theme::YELLOW.into());
    }
    (report == Some(NotDelivered)).then(|| theme::RED.into())
}

enum Line {
    Blank,
    /// The last one is what it hides, folded, that wants the person.
    Head(Section, bool, usize, Option<Mark>),
    Agent(String),
    /// An agent a closed mission left, under that mission.
    Left(String),
    /// The count of closed missions, whether they are unfolded, and what is
    /// hidden there.
    Closed(bool, Option<Mark>, String),
    Note(String, ratatui::style::Color),
}

/// The branch a merged work went into: its base, unless it is known to have
/// gone elsewhere.
pub(crate) fn merged_into(agent: &UiAgent) -> Option<&str> {
    agent.merged_into.as_deref().or(agent.base.as_deref())
}

/// What a worktree holds that no commit has, in the words volee has for it
/// everywhere: "dirty" said nothing to who does not live in git.
pub(crate) const UNCOMMITTED: &str = "not committed";

/// What git says of a work, in a few words, and the counts that are in
/// them: who draws the words gives the counts to [`counts::mark`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Work {
    pub(crate) text: String,
    pub(crate) counts: Option<Counts>,
}

impl Work {
    /// The counts to color where the words are drawn.
    pub(crate) fn known(&self) -> &[Counts] {
        self.counts.as_slice()
    }
}

impl PartialEq<&str> for Work {
    fn eq(&self, text: &&str) -> bool {
        self.text == *text
    }
}

impl From<&str> for Work {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl From<String> for Work {
    fn from(text: String) -> Self {
        Self { text, counts: None }
    }
}

/// `+212 −18 ↑3`, `merged → main e632641`, `no commit`, or nothing outside a
/// repository.
pub(crate) fn changes(agent: &UiAgent) -> Work {
    let Some(changes) = agent.changes else {
        return Work::default();
    };
    // The numbers of the branch are the mission's, and shown there.
    match agent.on_mission {
        Some(OnMission::Delivered) if agent.alive => return "delivered, can end".into(),
        Some(OnMission::Shared) if changes.dirty => return UNCOMMITTED.into(),
        Some(OnMission::Shared) => return Work::default(),
        _ => {}
    }
    // Merged, it has nothing left against its base: say that, not that it
    // did nothing. A pull request merged by squash leaves commits ahead.
    let merged = changes
        .merged
        .then(|| agent.merged_commit.as_ref().zip(merged_into(agent)))
        .flatten();
    if let Some((commit, base)) = merged {
        let left = if changes.dirty { " not committed" } else { "" };
        return format!("merged → {base} {commit}{left}").into();
    }
    if changes.files == 0 && changes.ahead == 0 {
        return if changes.dirty {
            UNCOMMITTED.into()
        } else {
            "no commit".into()
        };
    }
    let counts = Counts::of(&changes);
    let mut text = counts.text();
    if changes.ahead > 0 {
        text = format!("{text} ↑{}", changes.ahead);
    }
    if changes.dirty {
        text.push(' ');
        text.push_str(UNCOMMITTED);
    }
    Work {
        text,
        counts: Some(counts),
    }
}

/// [`changes`] in a column of `width`: a merged work that does not fit
/// leaves out its commit rather than the branch it went into.
pub(crate) fn changes_within(agent: &UiAgent, width: u16) -> Work {
    let full = changes(agent);
    let commit = agent
        .merged_commit
        .as_ref()
        .map(|commit| format!(" {commit}"));
    match commit {
        Some(commit) if full.text.width() > usize::from(width) => {
            full.text.replace(&commit, "").into()
        }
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

/// How full its context is: a share of the window that matters, and its tokens
/// alone when that window is not known. Never a share of a guessed window
/// (ADR 0079, 5.8).
pub(crate) fn percent(agent: &UiAgent) -> String {
    match (agent.context_percent, agent.context_tokens) {
        (Some(share), _) => format!("{share}%"),
        (None, Some(count)) => volee_proto::weight::tokens(count),
        (None, None) => "?".to_owned(),
    }
}

/// Whether anything is known of the size of its context.
pub(crate) fn weighs(agent: &UiAgent) -> bool {
    agent.context_percent.is_some() || agent.context_tokens.is_some()
}

/// The state of its cache in one quiet word, when it is known.
pub(crate) fn cache_word(app: &App, agent: &UiAgent) -> Option<&'static str> {
    let state = agent.cache?.at(app.now);
    (state != CacheState::Unknown).then(|| state.word())
}

/// Its size and the state of its cache, for a card: `38% cold`, `152k warm`.
pub(crate) fn weight(app: &App, agent: &UiAgent) -> String {
    match cache_word(app, agent) {
        Some(word) => format!("{} {word}", percent(agent)),
        None => percent(agent),
    }
}

/// The same for the detail of an agent, with the window and where it was read:
/// `38% of 400k, the auto-compact window (Claude Code's default) · 152k`.
pub(crate) fn context_line(agent: &UiAgent) -> String {
    let count = agent.context_tokens.map(volee_proto::weight::tokens);
    match (agent.context_percent, agent.context_window, count) {
        (Some(share), Some(window), Some(count)) => {
            format!("{share}% of {} · {count} tokens", window.words())
        }
        (Some(share), _, _) => format!("{share}%"),
        (None, _, Some(count)) => format!("{count} tokens, window not known: no share"),
        (None, _, None) => "?".to_owned(),
    }
}

/// The facts of its conversation that have a line of their own in the detail:
/// the cache, the last resume, the compactions, the instruction files.
pub(crate) fn weight_facts(app: &App, agent: &UiAgent) -> [(&'static str, String); 4] {
    let cache = agent.cache.map(|cache| cache.words(app.now));
    let resumed = agent.resumed.map(|resumed| resumed.words());
    let compacted = agent.compacted.map(|compacted| {
        let ago = age(app.now - compacted.last_at);
        format!("{}, {ago} ago", compacted.words())
    });
    let loaded = agent.instructions.map(|count| match count {
        1 => "1 instruction file".to_owned(),
        n => format!("{n} instruction files"),
    });
    [
        ("cache", cache.unwrap_or_default()),
        ("resumed", resumed.unwrap_or_default()),
        ("compacted", compacted.unwrap_or_default()),
        ("loaded", loaded.unwrap_or_default()),
    ]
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
    if app.second(agent) {
        return "coordinator";
    }
    role(agent)
}
