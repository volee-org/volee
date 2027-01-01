//! What every window over the screen is made of, and the simplest of them:
//! help, the card of an agent, where an agent is, and the first run.
//!
//! A window is told from a panel by its frame, which is double and of a color
//! no panel has, by its title written as a label, and by the screen that fades
//! behind it. All of them are opened by [`window`] or [`open_at`]: nothing else
//! draws that frame.

use std::cell::Cell;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;

use super::{Frame, age, boxed, context_line, panel, place_of, put, rail, since, weight_facts};
use crate::app::{App, Overlay};
use crate::launched;
use crate::select::map;
use crate::theme::{self, bold, fg};
use volee_proto::ui::{DescribedBy, Drone, DroneSource, UiAgent};

thread_local! {
    // The window drawn last, which is on top; of the thread that draws.
    static OPEN: Cell<Option<(Rect, bool)>> = const { Cell::new(None) };
}

/// To call before a screen is drawn.
pub(crate) fn none_open() {
    OPEN.set(None);
}

/// Where the window on top is.
pub(crate) fn open() -> Option<Rect> {
    OPEN.get().map(|(at, _)| at)
}

/// The same, when the screen behind it fades.
pub(crate) fn fades() -> Option<Rect> {
    OPEN.get().filter(|(_, fades)| *fades).map(|(at, _)| at)
}

/// Leaves the screen behind the window its colors: they are what is chosen.
pub(crate) fn keep_the_colors() {
    OPEN.set(open().map(|at| (at, false)));
}

/// The title of a window, and whether it asks to confirm a loss: the only
/// windows in red.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Title<'a> {
    text: &'a str,
    loss: bool,
}

impl<'a> Title<'a> {
    /// Of a window that asks to confirm a loss when `loss` is true.
    pub(crate) fn asks(text: &'a str, loss: bool) -> Self {
        Self { text, loss }
    }
}

impl<'a> From<&'a str> for Title<'a> {
    fn from(text: &'a str) -> Self {
        Self::asks(text, false)
    }
}

impl<'a> From<&'a String> for Title<'a> {
    fn from(text: &'a String) -> Self {
        Self::asks(text, false)
    }
}

/// Opens a window at `at`, cleared and framed; returns all of its inside.
pub(crate) fn open_at<'a>(buffer: &mut Buffer, at: Rect, title: impl Into<Title<'a>>) -> Rect {
    let title = title.into();
    for y in at.y..at.bottom() {
        for x in at.x..at.right() {
            buffer[(x, y)].reset();
        }
    }
    OPEN.set(Some((at, true)));
    let frame = if title.loss {
        Frame::Loss
    } else {
        Frame::Window
    };
    boxed(buffer, at, title.text, frame)
}

/// The empty lines above and below `rows` lines in a frame `most` high: none
/// when there is no room for them.
fn air(rows: u16, most: u16) -> (u16, u16) {
    match most.saturating_sub(rows.saturating_add(2)) {
        0 => (0, 0),
        1 => (1, 0),
        _ => (1, 1),
    }
}

/// Opens a window in the middle of `area` for `rows` lines, its keys
/// included, `width` wide at most with its frame. Returns the room of these
/// lines: fewer of them when `area` is too small.
pub(crate) fn window<'a>(
    buffer: &mut Buffer,
    area: Rect,
    width: u16,
    rows: u16,
    title: impl Into<Title<'a>>,
) -> Rect {
    placed(buffer, area, rows, title, |height| {
        middle(area, width, height)
    })
}

/// The same in the bottom right of `area`, over its last line: the screen
/// stays in sight beside it.
pub(crate) fn in_the_corner<'a>(
    buffer: &mut Buffer,
    area: Rect,
    width: u16,
    rows: u16,
    title: impl Into<Title<'a>>,
) -> Rect {
    placed(buffer, area, rows, title, |height| {
        Rect::new(
            area.right().saturating_sub(width + 1),
            area.bottom().saturating_sub(height + 1),
            width,
            height,
        )
    })
}

fn placed<'a>(
    buffer: &mut Buffer,
    area: Rect,
    rows: u16,
    title: impl Into<Title<'a>>,
    at: impl Fn(u16) -> Rect,
) -> Rect {
    let most = area.height.saturating_sub(2);
    let (above, below) = air(rows, most);
    let height = rows.saturating_add(2 + above + below).min(most);
    let inside = open_at(buffer, at(height), title);
    Rect::new(
        inside.x,
        inside.y + above,
        inside.width,
        inside.height.saturating_sub(above + below),
    )
}

/// `width` by `height` at most, in the middle of `area`.
fn middle(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width.saturating_sub(2));
    let height = height.min(area.height.saturating_sub(2));
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

/// A panel in the middle of a screen that shows nothing else: not a window.
pub(crate) fn alone(buffer: &mut Buffer, area: Rect, width: u16, height: u16, title: &str) -> Rect {
    boxed(buffer, middle(area, width, height), title, Frame::Focused)
}

/// Where the keys end in `j k choose`: after the first word, and after the words of
/// one sign that follow it, as long as something says what they do.
fn keys_end(one: &str) -> usize {
    let mut end = one.find(' ').unwrap_or(one.len());
    while let Some((next, _)) = one.get(end + 1..).and_then(|rest| rest.split_once(' '))
        && next.chars().count() == 1
    {
        end += 1 + next.len();
    }
    end
}

/// Writes the keys of a window, `y remove   esc cancel`: each key stands out,
/// what it does does not.
pub(crate) fn keys(buffer: &mut Buffer, x: u16, y: u16, width: u16, keys: &str) {
    let end = x.saturating_add(width);
    let mut at = x;
    let mut rest = keys;
    while !rest.is_empty() && at < end {
        let gap = rest.len() - rest.trim_start_matches(' ').len();
        let (blank, words) = rest.split_at(gap);
        let one = words.find("  ").unwrap_or(words.len());
        let (one, after) = words.split_at(one);
        let (key, does) = one.split_at(keys_end(one));
        at = put(buffer, at, y, end - at, blank, Style::new());
        at = put(buffer, at, y, end - at, key, bold(theme::LAVENDER));
        at = put(buffer, at, y, end - at, does, fg(theme::DIM));
        rest = after;
    }
}

/// Writes them on the last line of a window's `room`.
pub(crate) fn foot(buffer: &mut Buffer, room: Rect, words: &str) {
    let width = room.width.saturating_sub(4);
    if room.height > 0 {
        keys(buffer, room.x + 2, room.bottom() - 1, width, words);
    }
}

/// As much of the start of `text` as `width` columns hold, one character at
/// least, then the rest. A character can take two columns, or none.
pub(crate) fn split_columns(text: &str, width: usize) -> (&str, &str) {
    let mut end = 0;
    for (at, c) in text.char_indices() {
        let next = at + c.len_utf8();
        if end > 0 && text[..next].width() > width {
            break;
        }
        end = next;
    }
    text.split_at(end)
}

/// `text` cut into lines of `width` columns, at spaces where possible. A line
/// that goes on ends with a mark of no width, for the selection.
pub(crate) fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        // One of an agent's own would join what is not one line.
        let paragraph = paragraph.trim_end_matches([map::SPACE, map::CUT]);
        let mut line = String::new();
        for mut word in paragraph.split(' ') {
            if !line.is_empty() && line.width() + 1 + word.width() > width {
                line.push(map::SPACE);
                lines.push(std::mem::take(&mut line));
            }
            if width > 0 {
                let (mut head, mut rest) = split_columns(word, width);
                while !rest.is_empty() {
                    lines.push(format!("{head}{}", map::CUT));
                    word = rest;
                    (head, rest) = split_columns(word, width);
                }
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}

fn write(buffer: &mut Buffer, inside: Rect, lines: &[(String, Style)]) {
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
        Some(Overlay::Help) if app.live.is_some() => conversation_help(app, buffer, area),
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
            let mut lines = Vec::new();
            for line in &report.lines {
                lines.extend(wrap(line, text).into_iter().map(|l| (l, fg(theme::TEXT))));
            }
            said(buffer, area, width, &report.title, &lines, "esc close");
        }
        Some(Overlay::Update(file)) => update(buffer, area, &file),
        Some(Overlay::Themes(picker)) => crate::picker::draw(app, &picker, buffer, area),
        Some(Overlay::Wait(window)) => crate::saver::draw(app, window, buffer, area),
        Some(Overlay::Sound(window)) => crate::chime::draw(&window, buffer, area),
        Some(Overlay::Settings(window)) => crate::settings::draw(app, &window, buffer, area),
        Some(Overlay::AgentSettings(window)) => {
            crate::settings::agent::draw(app, &window, buffer, area);
        }
        Some(Overlay::Practice(window)) => {
            crate::settings::practice::draw(app, &window, buffer, area);
        }
        Some(Overlay::PracticeQuestion(question)) => {
            crate::settings::practice::draw_question(question, buffer, area);
        }
        Some(Overlay::LanguageQuestion(question)) => {
            crate::language::once::draw(app, &question, buffer, area);
        }
        Some(Overlay::Advice(advice)) => {
            crate::settings::practice::advice::draw(&advice, buffer, area);
        }
        Some(Overlay::Link(form)) => crate::link::draw(&form, buffer, area),
        Some(Overlay::Output) => crate::output::draw(app, buffer, area),
        Some(Overlay::Review) => crate::review::draw(app, buffer, area),
        Some(Overlay::Diff(choice)) => crate::act::diff::draw(&choice, buffer, area),
        Some(Overlay::Leader(path)) => crate::leader::draw(app, &path, buffer, area),
        None => {}
    }
}

/// A window of `lines` with its keys under them. When they do not all fit, the
/// lines come first: the last line of the screen says how to close it.
fn said(
    buffer: &mut Buffer,
    area: Rect,
    width: u16,
    title: &str,
    lines: &[(String, Style)],
    keys: &str,
) {
    let rows = u16::try_from(lines.len()).unwrap_or(u16::MAX);
    let room = window(buffer, area, width, rows.saturating_add(2), title);
    write(buffer, room, lines);
    if room.height > rows {
        foot(buffer, room, keys);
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
    let mut lines = vec![(
        "Update the Claude Code connection?".to_owned(),
        bold(theme::YELLOW),
    )];
    lines.push((String::new(), fg(theme::TEXT)));
    lines.extend(wrap(&body, text).into_iter().map(|l| (l, fg(theme::TEXT))));
    let keys = "[Enter] yes   [n] no, do not ask again   [esc] later";
    said(buffer, area, width, "Claude Code connection", &lines, keys);
}

/// The keys of the birds' screen.
fn birds_help(app: &App, buffer: &mut Buffer, area: Rect) {
    let (head, text) = (bold(theme::MAUVE), fg(theme::TEXT));
    let asks = format!(
        "  {:<12} what waits for you, an opinion too, while shown",
        app.asks_opener()
    );
    let lines: Vec<(String, Style)> = [
        ("KEYS", head),
        ("  ↑↓←→ hjkl   choose a bird", text),
        (
            "  ↵  i         open the agent here; i: to write to it",
            text,
        ),
        ("  p  ⇧↵        go to it in your multiplexer", text),
        ("  m            the whole message of the bubble", text),
        (asks.as_str(), text),
        (
            "  u            take the last answer back, for 5 seconds",
            text,
        ),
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
        ("  ,            the settings of volee", text),
        ("  S            the settings of the agent selected", text),
        ("  b  q  esc    back to what was there", text),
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
        ("  an egg in the nest       finished: nobody waits", text),
        ("  a chick, half a shell    its work is in the base", text),
        ("  a little one in a nest   something it launched", text),
        (
            "  an envelope              a message to another agent",
            text,
        ),
        ("  a V in the sky           its mission was closed", text),
    ]
    .into_iter()
    .map(|(line, style)| (line.to_owned(), style))
    .collect();
    listed(buffer, area, "birds", app.help_scroll, "", lines);
}

/// The keys of a conversation, and whose they are.
fn conversation_help(app: &App, buffer: &mut Buffer, area: Rect) {
    let (head, text) = (bold(theme::MAUVE), fg(theme::TEXT));
    let key = |key: &str, does: &str| (format!("  {key:<12} {does}"), text);
    let title = |words: &str| (words.to_owned(), head);
    let back = app.back_key().to_string();
    let lines = vec![
        title("NORMAL: THE KEYS ARE VOLEE'S"),
        key("i", "write to the agent (INSERT)"),
        key("j k  ↓ ↑", "scroll back in what it wrote, line by line"),
        key("ctrl+u/d", "the same, half a screen"),
        key("n", "what waits for you elsewhere"),
        key("d", "the diff of its work"),
        key("O", "what it launched, and what it writes"),
        key("x", "it does not wait for you: sets a guess aside"),
        key("S", "its settings: model, effort, permissions"),
        key(",", "the settings of volee"),
        key("] [", "the next agent, the one before"),
        key("f", "the whole screen, or a window: it is remembered"),
        key("q  esc", "close: the agent goes on"),
        title("INSERT: EVERY KEY GOES TO THE AGENT"),
        key(&back, "stop writing (NORMAL); again: close"),
        key("esc", "no way out: the agent's, it interrupts its turn"),
        key("ctrl+c", "the agent's too, as in its own terminal"),
        title("IN BOTH"),
        key(
            &app.requests_key().to_string(),
            "what waits for you, over the conversation",
        ),
        key("wheel", "move in what it wrote before"),
        key("mouse", "drag: copy a text   ctrl+click: open an address"),
    ];
    let note = "In NORMAL, a text typed in one go acts on nothing.";
    listed(buffer, area, "conversation", app.help_scroll, note, lines);
}

fn help(app: &App, buffer: &mut Buffer, area: Rect) {
    let note = "What just came takes no key for a moment.";
    listed(buffer, area, "keys", app.help_scroll, note, help_lines());
}

/// The lines of the help: a heading, or keys in the first columns and what
/// they do after them.
#[allow(clippy::too_many_lines)] // One list of lines.
pub(crate) fn help_lines() -> Vec<(String, Style)> {
    let line = |act, what: &str| format!("  {:<12} {what}", crate::leader::sequence(act));
    let new = line(
        crate::leader::Act::NewWorker,
        "new mission (a m: with a coordinator, a l: lead)",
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
    [
        ("EVERYWHERE", head),
        (
            "  ↑↓←→ hjkl   move (along the links)   g G  first, last",
            text,
        ),
        (
            "  ↵  p  ⇧↵     read the agent here; p ⇧↵: in your multiplexer",
            text,
        ),
        (
            "  i            write to it here (? there: its own keys)",
            text,
        ),
        (
            "  o  b         open: its request, work or card; b: the birds",
            text,
        ),
        (
            "  M  R         Messages: who waits. To review: finished work",
            text,
        ),
        (
            "  J  W  H      Journal, Worktrees, History: open, close",
            text,
        ),
        (
            "  n  N         who waits for you: the next, the one before",
            text,
        ),
        (
            "  v tab ← →    tree or list; the rail, other part; fold, unfold",
            text,
        ),
        (
            "  s  ] [ 1-9   sort the list; tree: next lead, one before, tab N",
            text,
        ),
        (
            "  + -  . /     tree: closer, whole; show ended sessions; filter",
            text,
        ),
        (
            "  mouse        drag: copy a text   ctrl+click: open an address",
            text,
        ),
        (
            "  w  L  A  x   write; link; resume the cut; not waiting for me",
            text,
        ),
        (
            "  Z P          ignore a project; list them (z there takes back)",
            text,
        ),
        (
            "  ! U          answer an advice; U: let a held action go",
            text,
        ),
        (
            "  space  ,  S  the menu; the settings of volee; S: of the agent",
            text,
        ),
        (new.as_str(), text),
        (close.as_str(), text),
        (end.as_str(), text),
        (theme_line.as_str(), text),
        ("  q  ctrl+c    quit (the daemon keeps running)", text),
        ("A PERMISSION OR A QUESTION", head),
        (
            "  ↑↓ 1-9       in Messages: choose an answer; space ticks",
            text,
        ),
        (
            "  ↵  i         send what is chosen; answer in your own words",
            text,
        ),
        (
            "  u            take the last answer back, for 5 seconds",
            text,
        ),
        (
            "  ctrl-d -u    scroll what is long   h l  its questions",
            text,
        ),
        (
            "  e  x  c      an opinion: see it, set it aside; the context",
            text,
        ),
        ("FINISHED WORK", head),
        (
            "  R ↑↓ a v r   To review: a explains; v the request; r: a review",
            text,
        ),
        (
            "  d ↵ x z      review window (inside: ? D diff); x seen; z later",
            text,
        ),
        (
            "  f m K        fix; merge; risk: again a level up, then rules'",
            text,
        ),
        ("  e E          editor: the file, the worktree", text),
        ("WHAT AN AGENT LAUNCHED", head),
        (
            "  O tab ↑↓ G   what it launched, writes; next one; back; the end",
            text,
        ),
        ("WORKTREES, HISTORY", head),
        (
            "  c C s        Worktrees: remove, all; set aside what none took",
            text,
        ),
        (
            "  z Z  p       Worktrees: free its builds, all; its setup",
            text,
        ),
        (
            "  y  c         History: copy the link; take up what it left",
            text,
        ),
        ("ACTIONS (+ on a mission)", head),
        (
            "  ↑↓  o  s     one action; its whole result; start it",
            text,
        ),
        (
            "  a V y        one more; its version, release; y: close once out",
            text,
        ),
    ]
    .into_iter()
    .map(|(line, style)| (line.to_owned(), style))
    .collect()
}

/// A window of keys, as tall as they need, `note` before its last line.
fn listed(
    buffer: &mut Buffer,
    area: Rect,
    title: &str,
    scroll: usize,
    note: &str,
    mut lines: Vec<(String, Style)>,
) {
    if !note.is_empty() {
        lines.push((note.to_owned(), fg(theme::DIM)));
    }
    // In a terminal too small for the whole list, it scrolls: the last line
    // says so.
    let most = usize::from(area.height.saturating_sub(4));
    let scrolls = lines.len() + 1 > most;
    let shown = if scrolls {
        most.saturating_sub(1)
    } else {
        lines.len()
    };
    let from = scroll.min(lines.len() - shown);
    let gap = usize::from(!scrolls && lines.len() + 2 <= most);
    let rows = u16::try_from(shown + gap + 1).unwrap_or(u16::MAX);
    let room = window(buffer, area, 70, rows, title);
    let wide = room.width.saturating_sub(4);
    for ((line, style), y) in lines.iter().skip(from).take(shown).zip(room.y..) {
        // `  key   what it does`: the key stands out.
        let named = line.strip_prefix("  ").and_then(|rest| rest.find("  "));
        let (key, does) = line.split_at(named.map_or(0, |at| at + 2));
        let x = put(buffer, room.x + 2, y, wide, key, bold(theme::LAVENDER));
        put(buffer, x, y, (room.x + 2 + wide) - x, does, *style);
    }
    let more = if scrolls {
        "↑↓ jk more keys   esc close"
    } else {
        "esc close"
    };
    foot(buffer, room, more);
}

/// The mission of an agent, with the name its branch has when that is another one.
fn mission_line(app: &App, agent: &UiAgent) -> String {
    let called = app.mission_named(agent);
    match agent.mission.as_deref() {
        Some(name) if name != called => format!("{called} (opened as {name})"),
        _ => called.to_owned(),
    }
}

#[allow(clippy::too_many_lines)] // One line per field, in reading order.
/// The other name of an agent, when Claude Code or the person gave its session
/// one there.
pub(crate) fn session_name(agent: &UiAgent) -> Option<String> {
    let now = agent.session_name.as_ref()?;
    Some(format!("called {now} in Claude Code"))
}

#[allow(clippy::too_many_lines)] // One line per field.
fn card(app: &App, buffer: &mut Buffer, area: Rect) {
    let Some(agent) = app.selected_agent() else {
        return;
    };
    let width = area.width.saturating_sub(10).min(110);
    let text = usize::from(width.saturating_sub(6));
    let status = app.status(agent);
    let weight = weight_facts(app, agent);
    let fields = [
        (
            "about",
            agent
                .description
                .as_ref()
                .map(|d| d.text.clone())
                .unwrap_or_default(),
        ),
        ("role", panel::role_line(app, agent)),
        ("", panel::left_by(app, agent).unwrap_or_default()),
        ("name", session_name(agent).unwrap_or_default()),
        (
            "told",
            agent
                .role_notice
                .as_ref()
                .map(volee_proto::notice::NoticeView::words)
                .unwrap_or_default(),
        ),
        (
            "state",
            match app.at_work(agent) {
                Some(words) => {
                    format!("{} {words}", super::glyph(app, crate::app::Status::Working))
                }
                None => format!(
                    "{} {} {}",
                    super::glyph(app, status),
                    status.words(),
                    since(app, agent)
                ),
            },
        ),
        ("mission", mission_line(app, agent)),
        ("repo", place_of(agent)),
        (
            "branch",
            app.branch_of(agent).unwrap_or_default().to_owned(),
        ),
        (
            "base",
            crate::act::draw::shown_base(agent.base.as_deref(), agent.base_source.as_deref()),
        ),
        ("changes", app.work_of(agent, u16::MAX).text),
        (
            "model",
            agent.model.clone().unwrap_or_else(|| "?".to_owned()),
        ),
        ("ctx", context_line(agent)),
        (weight[0].0, weight[0].1.clone()),
        (weight[1].0, weight[1].1.clone()),
        (weight[2].0, weight[2].1.clone()),
        (weight[3].0, weight[3].1.clone()),
        ("directory", agent.cwd.display().to_string()),
        (
            "process",
            agent.pid.map(|p| p.to_string()).unwrap_or_default(),
        ),
        ("session", agent.session_id.clone()),
    ];
    let mut lines = Vec::new();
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
            d.stays
                || d.ended_at
                    .is_some_and(|end| app.now - end <= crate::app::SUBAGENT_LINGER_MS)
        };
        let shown: Vec<&Drone> = ended.iter().copied().filter(recent).take(3).collect();
        for drone in &shown {
            lines.extend(drone_lines(app, drone));
        }
        // The daemon only counts the oldest ones.
        let more = usize::try_from(agent.more_ended).unwrap_or(usize::MAX);
        let folded = more.saturating_add(ended.len() - shown.len());
        if folded > 0 {
            lines.push((format!("  {folded} finished"), fg(theme::DIM)));
        }
    }
    said(buffer, area, width, &App::name(agent), &lines, "esc close");
    // What its work added and removed, in their colors.
    if let Some(at) = open() {
        let known = app.work_of(agent, u16::MAX);
        super::counts::mark(buffer, at, known.known());
    }
}

/// The lines of a drone in the sheet: one with what it is and how it stands,
/// then its last line when it has one.
fn drone_lines(app: &App, drone: &Drone) -> Vec<(String, Style)> {
    let (state, tone) = match drone.ended_at.zip(launched::end(drone)) {
        None => (
            format!("running {}", age(app.now - drone.started_at)),
            theme::BLUE.into(),
        ),
        Some((at, (how, tone))) => (format!("{how} {} ago", age(app.now - at)), tone),
    };
    let name = launched::name(drone);
    let what = if drone.kind.trim() == name {
        format!("{} {name}", mark(drone))
    } else {
        format!("{} {} {name}", mark(drone), drone.kind)
    };
    let mut lines = vec![(format!("{what}  ·  {state}"), fg(tone))];
    // How it ended is said above, and these words may quote the whole command.
    let told = |last: &&String| drone.how.is_some() && last.starts_with("Background command ");
    if let Some(last) = drone.last.as_ref().filter(|last| !told(last)) {
        lines.push((format!("    {last}"), fg(theme::DIM)));
    }
    lines
}

/// The mark of a drone in a list that does not blink.
pub(super) fn mark(drone: &Drone) -> &'static str {
    if launched::failed(drone) {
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
    let inside = alone(buffer, body, 80, height, title);
    write(buffer, inside, &lines);
}

#[cfg(test)]
mod tests;
