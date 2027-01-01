//! What a work is, at the top of the review window (ADR 0090): what was
//! asked, what the agent says it did, what volee checked itself. Each line
//! says whose word it is, and the three are never mixed: what an agent says of
//! its own work is its word, and no proof.
//!
//! `v` opens the whole request, as it was written.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use volee_proto::change::{Piece, RemarkState, Told, Voice, Whose, WorkSummary, Writer, from};
use volee_proto::said::Said;

use super::Window;
use crate::app::{App, Effect};
use crate::draw::windows::{foot, window as small_window, wrap};
use crate::draw::{Counts, age, put};
use crate::theme::{self, bold, fg};

/// The lines the three parts take on a wide screen.
pub(super) const ROWS: u16 = 3;
/// The widest the whole request is opened.
const REQUEST: u16 = 96;

/// What the window knows of the summary of the work it shows.
#[derive(Clone, Debug, Default)]
pub(super) enum Known {
    /// Not asked of the daemon yet, or not answered.
    #[default]
    Waiting,
    Read(Box<WorkSummary>),
    /// Why it is not read.
    Failed(String),
}

/// The whole request, open over the window.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Request {
    /// Its first line shown.
    top: usize,
}

fn size(columns: usize) -> u16 {
    u16::try_from(columns).unwrap_or(u16::MAX)
}

/// Whose request a text is and when: the one rule of `Told::whose`, in the
/// words To review says it with.
fn whose(told: &Told, now: i64) -> String {
    let ago = told
        .at
        .map(|at| format!("{} ago", age(now.saturating_sub(at))));
    let whose = told.whose();
    let says = whose.says(ago.as_deref());
    // An agent's words may be said again in the person's language.
    let said_again = told.line.as_ref().filter(|_| !told.own_words());
    match (whose, said_again) {
        (Whose::Agent(_), Some(line)) => format!("{says}, summed up in {}", line.language),
        _ => says,
    }
}

/// How what an agent said is introduced: its word, and whether a line says it
/// again in short.
fn says(told: &Told, name: &str) -> String {
    let who = match &told.by {
        Writer::Agent { name } => name.as_str(),
        Writer::Person => "you",
        Writer::Unknown if told.voice == Voice::Agent => name,
        Writer::Unknown => return "volee cannot tell who wrote it:".to_owned(),
    };
    let verb = if who == "you" { "say" } else { "says" };
    match &told.line {
        Some(_) if !told.own_words() => format!("{who} {verb}, in short:"),
        _ => format!("{who} {verb}:"),
    }
}

/// A sentence of a report on one line: the marks of its code are taken off,
/// the names stay. The whole report, on `v`, keeps them.
fn plain(text: &str) -> String {
    text.replace('`', "")
}

/// One line of what volee checked: a fact of another voice says so.
fn fact(piece: &Piece) -> String {
    match piece.voice {
        Voice::Volee => piece.text.clone(),
        voice => format!("{} ({})", piece.text, voice.label()),
    }
}

/// The same on the one line of the top: the file to start with by its name,
/// since its folder is in the tree under it.
fn brief(piece: &Piece, summary: &WorkSummary) -> String {
    let mut text = fact(piece);
    // How to declare a check is said where the proof is read whole, on `v`.
    let said = text.split_once(" (").map(|(said, _how)| said.len());
    if let (true, Some(end)) = (piece.from == from::CHECK, said) {
        text.truncate(end);
    }
    let start = summary
        .facts
        .start
        .as_deref()
        .filter(|_| piece.from == from::ORDER);
    match start.and_then(|path| Some((path, path.rsplit('/').next()?))) {
        Some((path, name)) => text.replace(path, name),
        None => text,
    }
}

/// The sign of a proof, and its colour: green only for what was tested on
/// this very result.
fn proof(summary: &WorkSummary) -> Option<(&'static str, Style)> {
    let proof = summary.facts.proof.as_ref()?;
    Some(match proof.key.as_str() {
        "tested" => ("✓", fg(theme::GREEN)),
        "failed" => ("✗", fg(theme::RED)),
        _ => ("○", fg(theme::YELLOW)),
    })
}

/// The pieces of a line, each in its style, written until `end`.
fn write(buffer: &mut Buffer, mut x: u16, y: u16, end: u16, pieces: &[(String, Style)]) -> u16 {
    for (text, style) in pieces {
        if x >= end {
            break;
        }
        x = put(buffer, x, y, end - x, text, *style);
    }
    x
}

fn label(word: &str) -> (String, Style) {
    (format!("{word:<9}"), bold(theme::DIM))
}

/// ASKED, DONE and TO KNOW, one line each.
fn three(
    summary: &WorkSummary,
    name: &str,
    now: i64,
    said: &Said,
    advice: bool,
) -> [Vec<(String, Style)>; 3] {
    let (text, dim, faint) = (fg(theme::TEXT), fg(theme::DIM), fg(theme::FAINT));
    let asked = match &summary.asked {
        Some(asked) => vec![
            label("ASKED"),
            (said.quoted(asked.shown()), text),
            (format!("   {}", whose(asked, now)), dim),
        ],
        None => vec![
            label("ASKED"),
            ("volee has no request for this agent".to_owned(), faint),
        ],
    };
    let done = match summary.done.first() {
        Some(done) => vec![
            label("DONE"),
            (format!("{} ", says(done, name)), dim),
            (plain(done.shown()), text),
        ],
        None => vec![
            label("DONE"),
            ("it said nothing volee can read".to_owned(), faint),
        ],
    };
    let mut know = vec![label("TO KNOW"), ("volee checked: ".to_owned(), dim)];
    if summary.know.is_empty() {
        know.push(("nothing could be read".to_owned(), faint));
    }
    // How far the reading is stands on the line under these, as it moves.
    let facts = summary
        .know
        .iter()
        .filter(|piece| piece.from != from::MARKS)
        // The file to start with is not advised when it is not on the screen.
        .filter(|piece| advice || piece.from != from::ORDER);
    for (at, piece) in facts.enumerate() {
        if at > 0 {
            know.push(("   ·   ".to_owned(), faint));
        }
        if let (0, Some((sign, style))) = (at, proof(summary)) {
            know.push((format!("{sign} "), style));
        }
        know.push((brief(piece, summary), text));
    }
    [asked, done, know]
}

/// The one line of a narrow screen: what volee checked first, then the start
/// of what the agent says.
fn short(summary: &WorkSummary, name: &str) -> Vec<(String, Style)> {
    let (text, dim, faint) = (fg(theme::TEXT), fg(theme::DIM), fg(theme::FAINT));
    let mut line = Vec::new();
    if let (Some((sign, style)), Some(proof)) = (proof(summary), &summary.facts.proof) {
        line.push((format!("{sign} "), style));
        // "unknown" alone would read as an unknown work.
        let word = match proof.key.as_str() {
            "unknown" => "not checked",
            _ => proof.word(),
        };
        line.push((word.to_owned(), text));
        line.push((" · ".to_owned(), faint));
    }
    let files = summary.facts.counts.files;
    let word = if files == 1 { "file" } else { "files" };
    line.push((format!("{files} {word}"), text));
    line.push((" · ".to_owned(), faint));
    match summary.done.first() {
        Some(done) => {
            line.push((format!("{} ", says(done, name)), dim));
            line.push((plain(done.shown()), text));
        }
        None => line.push(("it said nothing volee can read".to_owned(), faint)),
    }
    line
}

impl Window {
    /// What the work is about, in one line: the one of its summary, else the
    /// one volee has for its agent.
    pub(super) fn subject(&self, agent: Option<&volee_proto::ui::UiAgent>) -> Option<String> {
        let read = match &self.summary {
            Known::Read(summary) => summary.subject.as_ref(),
            _ => None,
        };
        let known = read.or_else(|| agent.and_then(|agent| agent.description.as_ref()));
        known
            .map(|subject| subject.text.trim().to_owned())
            .filter(|text| !text.is_empty())
    }

    /// The lines the summary takes at the top of the window.
    pub(super) fn summary_rows(wide: bool) -> u16 {
        if wide { ROWS } else { 1 }
    }

    /// `v`: the whole request, when there is one to open.
    pub(super) fn open_request(&mut self) {
        match &self.summary {
            Known::Read(summary) if summary.asked.is_some() => {
                self.request = Some(Request::default());
            }
            Known::Read(_) => {
                self.said = Some("volee has no request for this agent.".to_owned());
            }
            Known::Waiting => self.said = Some("The summary is not read yet.".to_owned()),
            Known::Failed(why) => self.said = Some(format!("The summary was not read: {why}")),
        }
    }

    /// A key while the whole request is open.
    pub(super) fn request_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let Some(request) = &mut self.request else {
            return None;
        };
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => request.top = request.top.saturating_add(1),
            KeyCode::Up | KeyCode::Char('k') => request.top = request.top.saturating_sub(1),
            KeyCode::PageDown | KeyCode::Char(' ') => request.top = request.top.saturating_add(10),
            KeyCode::PageUp => request.top = request.top.saturating_sub(10),
            KeyCode::Home | KeyCode::Char('g') => request.top = 0,
            KeyCode::Char('y') => {
                let Known::Read(summary) = &self.summary else {
                    return None;
                };
                let whole = summary.asked.as_ref().map(|asked| asked.whole.clone())?;
                self.said = Some("The request is copied.".to_owned());
                return Some(Effect::Copy(whole));
            }
            _ => self.request = None,
        }
        None
    }
}

/// Draws the summary in the first lines of `inside` and gives what is left
/// of it under them.
pub(super) fn under(
    app: &App,
    window: &Window,
    buffer: &mut Buffer,
    inside: Rect,
    wide: bool,
) -> Rect {
    // Where the work is, when there is something to say: approved, back
    // after an approval, every file read.
    let mut inside = inside;
    if let Some((words, style)) = window.state_line(app.now, !wide) {
        let width = inside.width.saturating_sub(2);
        put(buffer, inside.x + 1, inside.y, width, &words, style);
        inside.y += 1;
        inside.height = inside.height.saturating_sub(1);
    }
    let taken = draw(app, window, buffer, inside, wide);
    Rect {
        y: inside.y + taken,
        height: inside.height.saturating_sub(taken),
        ..inside
    }
}

/// Draws the summary in the first lines of `inside` and says how many it took.
fn draw(app: &App, window: &Window, buffer: &mut Buffer, inside: Rect, wide: bool) -> u16 {
    let rows = Window::summary_rows(wide).min(inside.height);
    let (x, end) = (inside.x + 1, inside.right().saturating_sub(1));
    let faint = fg(theme::FAINT);
    let summary = match &window.summary {
        Known::Read(summary) => summary,
        Known::Waiting => {
            let words = "waiting for the daemon to say what this work is…";
            put(buffer, x, inside.y, end.saturating_sub(x), words, faint);
            return rows;
        }
        Known::Failed(why) => {
            let words = format!("What this work is was not read: {why}");
            put(
                buffer,
                x,
                inside.y,
                end.saturating_sub(x),
                &words,
                fg(theme::YELLOW),
            );
            return rows;
        }
    };
    let counts = summary.facts.counts;
    let counts = [Counts::new(counts.added, counts.removed)];
    // The key of the whole request, where the first line ends.
    let key = if wide {
        "v the whole request"
    } else {
        "v the work"
    };
    let key_at = end.saturating_sub(size(key.width()) + 1);
    crate::draw::windows::keys(buffer, key_at, inside.y, size(key.width()), key);
    let first_end = key_at.saturating_sub(2);
    if !wide {
        write(
            buffer,
            x,
            inside.y,
            first_end,
            &short(summary, &window.name),
        );
        return rows;
    }
    // The quotation marks are those of the person's language.
    let language = app.snapshot.language.as_ref();
    let said = Said::for_language(language.and_then(|language| language.told()));
    // While only what changed since the approval is shown, the file to start
    // with may not be there: the size and the proof still speak of the whole.
    let start = summary.facts.start.as_deref();
    let advice = window.since.is_none()
        || window.tree.is_none()
        || start.is_none_or(|start| window.files().iter().any(|file| file.path == start));
    let lines = three(summary, &window.name, app.now, &said, advice);
    for (at, line) in lines.iter().enumerate() {
        let y = inside.y + size(at);
        if y >= inside.y + rows {
            break;
        }
        let end = if at == 0 { first_end } else { end };
        write(buffer, x, y, end, line);
        let row = Rect::new(x, y, end.saturating_sub(x), 1);
        crate::draw::counts::mark(buffer, row, &counts);
    }
    rows
}

/// The lines of the whole request, and on a narrow screen the rest of the
/// summary under it, which has one line there.
fn request_lines(
    summary: &WorkSummary,
    name: &str,
    width: usize,
    rest: bool,
) -> Vec<(String, Style)> {
    let (text, dim, faint) = (fg(theme::TEXT), fg(theme::DIM), fg(theme::FAINT));
    let mut lines: Vec<(String, Style)> = Vec::new();
    let Some(asked) = &summary.asked else {
        return lines;
    };
    let written = asked.whole.lines().count();
    for line in asked.whole.lines() {
        if line.trim().is_empty() {
            lines.push((String::new(), text));
            continue;
        }
        lines.extend(wrap(line, width).into_iter().map(|line| (line, text)));
    }
    lines.push((String::new(), text));
    let count = if written == 1 {
        "1 line".to_owned()
    } else {
        format!("{written} lines")
    };
    let how = if asked.cut {
        "volee keeps only this start of it"
    } else if asked.own_words() {
        "exactly as you wrote it"
    } else {
        "exactly as it was written"
    };
    lines.push((format!("{count} · {how}"), faint));
    if !rest {
        return lines;
    }
    for done in &summary.done {
        lines.push((String::new(), text));
        let who = match &done.by {
            Writer::Agent { name } => name.as_str(),
            _ => name,
        };
        lines.push((
            format!("DONE  what {who} said · its word, not a proof"),
            dim,
        ));
        for line in done.whole.lines().filter(|line| !line.trim().is_empty()) {
            lines.extend(wrap(line, width).into_iter().map(|line| (line, text)));
        }
    }
    lines.push((String::new(), text));
    lines.push(("TO KNOW  what volee checked itself".to_owned(), dim));
    for piece in &summary.know {
        lines.extend(
            wrap(&fact(piece), width)
                .into_iter()
                .map(|line| (line, text)),
        );
    }
    for note in &summary.notes {
        lines.extend(wrap(note, width).into_iter().map(|line| (line, faint)));
    }
    lines
}

/// What the agent left open, its commits and the remarks of the person: what
/// stood beside the diff before the summary came on top.
fn work_lines(window: &Window, width: usize) -> Vec<(String, Style)> {
    let (text, dim) = (fg(theme::TEXT), fg(theme::DIM));
    let mut lines: Vec<(String, Style)> = Vec::new();
    let title = |lines: &mut Vec<(String, Style)>, words: String| {
        lines.push((String::new(), text));
        lines.push((words, dim));
    };
    if let Some(work) = &window.work {
        if !work.open_points.is_empty() {
            title(&mut lines, "LEFT OPEN  what volee noticed".to_owned());
            let points = work.open_points.iter();
            let wrapped = points.flat_map(|point| wrap(&format!("· {point}"), width));
            lines.extend(wrapped.map(|line| (line, text)));
        }
        if !work.commits.is_empty() {
            title(&mut lines, format!("COMMITS · {}", work.commits.len()));
            lines.extend(work.commits.iter().map(|commit| (commit.clone(), text)));
        }
    }
    if !window.remarks.is_empty() {
        title(&mut lines, format!("REMARKS · {}", window.remarks.len()));
        for remark in &window.remarks {
            let state = match remark.state {
                RemarkState::Draft => "draft",
                RemarkState::Sent => "sent",
                RemarkState::Answered => "answered",
                RemarkState::Closed => "closed",
                RemarkState::Unknown => "?",
            };
            let place = super::remarks::place(&remark.anchor);
            lines.push((format!("{} {place}  {state}", remark.number), text));
        }
    }
    lines
}

/// The whole request over the window, when `v` opened it.
pub(super) fn draw_request(app: &App, window: &mut Window, buffer: &mut Buffer, area: Rect) {
    let (Some(request), Known::Read(summary)) = (window.request, &window.summary) else {
        return;
    };
    let Some(asked) = &summary.asked else {
        return;
    };
    let width = REQUEST.min(area.width.saturating_sub(4));
    let inner = usize::from(width.saturating_sub(6));
    // Whose words they are comes first, on a line of its own.
    let mut lines = vec![
        (whose(asked, app.now), fg(theme::DIM)),
        (String::new(), fg(theme::DIM)),
    ];
    // The whole report under the request, and what stood beside the diff.
    lines.extend(request_lines(summary, &window.name, inner, true));
    lines.extend(work_lines(window, inner));
    let most = area.height.saturating_sub(6);
    let rows = size(lines.len()).min(most);
    // "you asked" only for what is proven the person's: a launch is not.
    let title = match asked.whose() {
        Whose::YourWords | Whose::AskedByYou => format!("What you asked {}", window.name),
        Whose::Agent(name) | Whose::Launched { wrote: Some(name) } => {
            format!("What {name} asked {}", window.name)
        }
        Whose::Launched { wrote: None } | Whose::Unknown => {
            format!("What {} was asked", window.name)
        }
    };
    let room = small_window(buffer, area, width, rows + 2, &title);
    let shown = usize::from(room.height.saturating_sub(2));
    let top = request.top.min(lines.len().saturating_sub(shown));
    if let Some(request) = &mut window.request {
        request.top = top;
    }
    for (at, (line, style)) in lines.iter().skip(top).take(shown).enumerate() {
        let y = room.y + size(at);
        put(
            buffer,
            room.x + 2,
            y,
            room.width.saturating_sub(4),
            line,
            *style,
        );
    }
    let more = lines.len() > shown;
    let keys = if more {
        "j k scroll   y copy   esc close"
    } else {
        "y copy   esc close"
    };
    foot(buffer, room, keys);
}
