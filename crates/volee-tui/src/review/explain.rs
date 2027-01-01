//! The explanation of a change, on `a` in the review window (ADRs 0086 and
//! 0092): what changes, why, what to look at first and what is not in it,
//! the parts touched drawn by volee from facts, and one path drawn by the AI
//! with each of its links looked for in the code.
//!
//! Nothing is asked before `↵`: the three things to ask come first, each
//! with what it costs. Every fixed sentence inside the pane comes from
//! [`volee_proto::said`], in the person's language; the frame and the bottom
//! line stay English.

use std::fmt::Write as _;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_width::UnicodeWidthStr;
use volee_proto::change::{
    FileChange, Link, LinkChange, Part, PartKind, Parts, PartsParams, Status,
};
use volee_proto::explain::{
    Ask, ExplainAsk, ExplainView, Explanation, Flow, MOST_DIFF_BYTES, State,
};
use volee_proto::said::Said;

use super::Window;
use crate::act::Call;
use crate::app::{App, Effect};
use crate::draw::put;
use crate::draw::windows::{open_at, wrap};
use crate::theme::{self, bold, fg};

/// From this width the text and the drawings stand side by side.
const SIDE_BY_SIDE: u16 = 160;
/// The columns of the text when the drawings are beside it.
const TEXT: u16 = 82;
/// From this width a step of the flow is drawn as two boxes.
const BOXES: usize = 100;

/// One line of the pane.
type Line = (String, Style);

/// What `a` opened, over the diff.
#[derive(Clone, Debug, Default)]
pub(super) struct Pane {
    /// What the daemon holds for this work; `None` until it answered.
    view: Option<Box<ExplainView>>,
    /// Why the daemon could not be asked.
    why: Option<String>,
    /// The parts the change touches, or why they were not read.
    parts: Option<Result<Box<Parts>, String>>,
    parts_asked: bool,
    /// The first files of each part, as the window knows them.
    inside: Vec<(String, Vec<String>)>,
    /// The three things to ask are shown over a written explanation.
    asking: bool,
    /// The one of the three the cursor is on.
    choice: usize,
    /// What is shown: the text, then each drawing.
    tab: usize,
    /// The place to look at the cursor is on.
    place: usize,
    /// The step of the flow the cursor is on.
    step: usize,
    /// The first line shown.
    top: usize,
    /// The view is read again every second while the session writes.
    following: bool,
    /// How wide the pane was drawn: from [`SIDE_BY_SIDE`], the text and the
    /// drawings are side by side.
    columns: u16,
}

/// What one tab of the pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Text,
    Parts,
    Flow,
}

fn size(columns: usize) -> u16 {
    u16::try_from(columns).unwrap_or(u16::MAX)
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// A title of the pane: the word the session gave in the person's language,
/// else the one of volee's table.
fn title(said: &Said, explanation: Option<&Explanation>, key: &str) -> String {
    let given = explanation.and_then(|explanation| explanation.words.get(key));
    let word = given.filter(|word| !word.trim().is_empty()).cloned();
    word.or_else(|| said.word(key).map(str::to_owned))
        .unwrap_or_default()
}

impl Pane {
    fn wide(&self) -> bool {
        self.columns >= SIDE_BY_SIDE
    }

    fn explanation(&self) -> Option<&Explanation> {
        self.view.as_ref()?.explanation.as_ref()
    }

    fn state(&self) -> Option<State> {
        self.view.as_ref().map(|view| view.state)
    }

    /// The language the fixed sentences are said in.
    fn said(&self) -> Said {
        let Some(view) = &self.view else {
            return Said::for_language(None);
        };
        let asked = self
            .explanation()
            .map(|explanation| explanation.language_asked.as_str())
            .filter(|asked| !asked.is_empty());
        Said::for_language(Some(asked.unwrap_or(&view.language)))
    }

    /// The three things to ask are what is shown.
    fn asks(&self) -> bool {
        match self.state() {
            Some(State::Nothing | State::Failed) => true,
            Some(State::Written) => self.asking,
            _ => false,
        }
    }

    /// The parts are worth a drawing: a small change has none.
    fn drawn_parts(&self) -> Option<&Parts> {
        match &self.parts {
            Some(Ok(parts)) if parts.worth_drawing() => Some(parts),
            _ => None,
        }
    }

    /// The counts of lines the boxes of the parts hold, to colour them as
    /// every screen does.
    fn counts(&self) -> Vec<crate::draw::Counts> {
        let parts = self.drawn_parts().map_or(&[][..], |parts| &parts.parts[..]);
        parts
            .iter()
            .filter(|part| part.files > 0)
            .map(|part| crate::draw::Counts::new(part.added, part.removed))
            .collect()
    }

    fn flow(&self) -> Option<&Flow> {
        self.explanation()?.flow.as_ref()
    }

    /// The tabs there are, in their order.
    fn tabs(&self) -> Vec<Tab> {
        let mut tabs = vec![Tab::Text];
        if self.drawn_parts().is_some() {
            tabs.push(Tab::Parts);
        }
        if self.flow().is_some() {
            tabs.push(Tab::Flow);
        }
        tabs
    }

    fn tab(&self) -> Tab {
        let tabs = self.tabs();
        tabs.get(self.tab).copied().unwrap_or(Tab::Text)
    }

    /// The three asks, with what the daemon estimates for each.
    fn offers(&self) -> Vec<(Ask, Option<&volee_proto::explain::Estimate>)> {
        let estimates = self.view.as_ref().map(|view| view.estimates.as_slice());
        let estimates = estimates.unwrap_or_default();
        Ask::ALL
            .into_iter()
            .map(|ask| (ask, estimates.iter().find(|estimate| estimate.ask == ask)))
            .collect()
    }
}

impl Window {
    /// The explanation is what the window shows.
    pub(crate) fn explaining(&self) -> bool {
        self.explain.is_some()
    }

    /// The explanation is open and the daemon was not asked about it yet.
    pub(super) fn explain_waits(&self) -> bool {
        self.explain
            .as_ref()
            .is_some_and(|pane| pane.view.is_none() && pane.why.is_none())
    }

    /// `a`: opens the explanation. What the daemon holds is read; nothing is
    /// asked of a session.
    pub(super) fn open_explain(&mut self) -> Option<Effect> {
        if self.tree.is_none() {
            self.said = Some("The change is not read yet: there is nothing to explain.".to_owned());
            return None;
        }
        self.explain = Some(Box::default());
        Some(Effect::Call(Call::Explain(self.session.clone())))
    }

    /// `r`: the AI review. The same pane, opened on the three things to ask
    /// with the review alone chosen: nothing leaves before `↵`.
    pub(super) fn open_pane(&mut self, review: bool) -> Option<Effect> {
        let asked = self.open_explain()?;
        if !review {
            return Some(asked);
        }
        self.explain = Some(Box::new(Pane {
            asking: true,
            choice: 2,
            ..Pane::default()
        }));
        Some(asked)
    }

    /// A key while the explanation is open.
    pub(super) fn explain_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let session = self.session.clone();
        let pane = self.explain.as_mut()?;
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let written = pane.state() == Some(State::Written) && pane.explanation().is_some();
        match key.code {
            KeyCode::Char('x') if control && pane.state() == Some(State::Writing) => {
                return Some(Effect::Call(Call::ExplainStop(session)));
            }
            _ if control => return None,
            KeyCode::Esc | KeyCode::Char('q') if pane.asking => pane.asking = false,
            KeyCode::Esc | KeyCode::Char('q') => self.explain = None,
            _ if pane.asks() => return pane.ask_key(key.code, &session, written),
            _ if !written => {}
            KeyCode::Char('a') => (pane.asking, pane.choice) = (true, 0),
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Tab => {
                let last = pane.tabs().len().saturating_sub(1);
                // Side by side, the drawings are one column.
                pane.tab = if pane.wide() {
                    last
                } else {
                    (pane.tab + 1).min(last)
                };
                pane.top = 0;
            }
            KeyCode::Char('h') | KeyCode::Left | KeyCode::BackTab => {
                pane.tab = if pane.wide() {
                    0
                } else {
                    pane.tab.saturating_sub(1)
                };
                pane.top = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => pane.move_cursor(1),
            KeyCode::Up | KeyCode::Char('k') => pane.move_cursor(-1),
            KeyCode::PageDown | KeyCode::Char(' ') => pane.top += 10,
            KeyCode::PageUp => pane.top = pane.top.saturating_sub(10),
            KeyCode::Char('y') => return pane.mermaid().map(Effect::Copy),
            KeyCode::Enter => {
                let (file, line) = pane.under_the_cursor()?;
                self.explain = None;
                self.go_to(&file, line);
            }
            _ => {}
        }
        None
    }

    /// Shows the line `line` of `file` in the diff, when the change has it.
    pub(super) fn go_to(&mut self, file: &str, line: u32) {
        let files = self.files();
        let at = files
            .iter()
            .position(|change| change.path == file)
            .or_else(|| files.iter().position(|change| change.path.ends_with(file)));
        let Some(at) = at else {
            self.said = Some(format!("{file} is not in this change."));
            return;
        };
        let path = self.files()[at].path.clone();
        self.unfolded.insert(path);
        self.open(at, super::Land::Settled);
        self.focus = super::Focus::Diff;
        self.in_tree = false;
        self.goto = Some(line);
        self.arrive();
    }

    /// Puts the cursor on the line that was asked for, once the diff of its
    /// file is read. A line the change did not touch is said.
    pub(super) fn arrive(&mut self) {
        let (Some(line), Some(read)) = (self.goto, self.diff()) else {
            return;
        };
        let hunks = read.diff.hunks.iter().enumerate();
        let found = hunks
            .flat_map(|(hunk, lines)| {
                let lines = lines.lines.iter().enumerate();
                lines.map(move |(at, line)| (super::diff::At { hunk, line: at }, line.new))
            })
            .find(|(_, new)| *new == Some(line))
            .and_then(|(at, _)| self.rows()?.find(at));
        self.goto = None;
        match found {
            Some(row) => {
                self.line = row;
                self.keep_in_sight();
            }
            None => {
                self.said = Some(format!(
                    "Line {line} is not in the diff of this file: the change did not touch it."
                ));
            }
        }
    }

    /// The daemon answered about the explanation. Says what is to be asked
    /// next: the view again while the session writes, the parts once.
    pub(super) fn explained(&mut self, read: Result<Box<ExplainView>, String>) -> Option<Effect> {
        let session = self.session.clone();
        let (from, to) = self
            .tree
            .as_ref()
            .map(|tree| (tree.from.clone(), tree.to.clone()))?;
        let Some(pane) = self.explain.as_mut() else {
            // Closed while the session wrote: the review says when it is there.
            if let Ok(view) = read
                && view.state == State::Written
            {
                self.said = Some("The explanation is written: a shows it.".to_owned());
            }
            return None;
        };
        match read {
            Ok(view) => {
                pane.why = None;
                if view.state != State::Written {
                    pane.asking = false;
                }
                pane.view = Some(view);
            }
            Err(why) => {
                pane.why = Some(why);
                pane.following = false;
                return None;
            }
        }
        let writing = pane.state() == Some(State::Writing);
        if writing && !std::mem::replace(&mut pane.following, true) {
            return Some(Effect::Call(Call::ExplainFollow(session)));
        }
        if !writing {
            pane.following = false;
        }
        if pane.state() == Some(State::Written) && !std::mem::replace(&mut pane.parts_asked, true) {
            let params = PartsParams {
                session_id: session,
                from: Some(from),
                to: Some(to),
            };
            return Some(Effect::Call(Call::Parts(Box::new(params))));
        }
        None
    }

    /// The daemon answered about the parts the change touches.
    pub(super) fn parts_read(&mut self, read: Result<Box<Parts>, String>) {
        let inside = match &read {
            Ok(parts) => files_by_part(parts, self.files()),
            Err(_) => Vec::new(),
        };
        if let Some(pane) = self.explain.as_mut() {
            pane.inside = inside;
            pane.parts = Some(read);
        }
    }
}

impl Pane {
    /// A key while the three things to ask are shown. Only `↵` asks.
    fn ask_key(&mut self, code: KeyCode, session: &str, written: bool) -> Option<Effect> {
        match code {
            KeyCode::Down | KeyCode::Char('j') => self.choice = (self.choice + 1).min(2),
            KeyCode::Up | KeyCode::Char('k') => self.choice = self.choice.saturating_sub(1),
            KeyCode::Char(digit @ '1'..='3') => self.choice = usize::from(digit as u8 - b'1'),
            KeyCode::Enter => {
                let ask = Ask::ALL[self.choice.min(2)];
                let params = ExplainAsk {
                    session_id: session.to_owned(),
                    ask,
                    again: written,
                };
                self.asking = false;
                return Some(Effect::Call(Call::ExplainAsk(Box::new(params))));
            }
            _ => {}
        }
        None
    }

    fn move_cursor(&mut self, by: isize) {
        let moved =
            |at: usize, count: usize| at.saturating_add_signed(by).min(count.saturating_sub(1));
        match self.tab() {
            Tab::Text => {
                let places = self.explanation().map_or(0, |e| e.places.len());
                self.place = moved(self.place, places);
            }
            Tab::Flow => {
                let steps = self.flow().map_or(0, |flow| flow.steps.len());
                self.step = moved(self.step, steps);
            }
            Tab::Parts if self.wide() => {
                let steps = self.flow().map_or(0, |flow| flow.steps.len());
                self.step = moved(self.step, steps);
            }
            Tab::Parts => self.top = self.top.saturating_add_signed(by),
        }
    }

    /// The file and the line `↵` goes to.
    fn under_the_cursor(&self) -> Option<(String, u32)> {
        match self.tab() {
            Tab::Text => {
                let place = self.explanation()?.places.get(self.place)?;
                Some((place.file.clone(), place.line))
            }
            Tab::Flow => {
                let step = self.flow()?.steps.get(self.step)?;
                Some((step.file.clone(), step.line))
            }
            Tab::Parts if self.wide() => {
                let step = self.flow()?.steps.get(self.step)?;
                Some((step.file.clone(), step.line))
            }
            Tab::Parts => None,
        }
    }

    /// The drawings as Mermaid text: the flow, then the parts.
    fn mermaid(&self) -> Option<String> {
        let name = |text: &str| text.replace('"', "'");
        let mut text = String::new();
        if let Some(flow) = self.flow() {
            text.push_str("flowchart LR\n");
            let mut nodes: Vec<&str> = Vec::new();
            for step in &flow.steps {
                for label in [step.from.as_str(), step.to.as_str()] {
                    if !nodes.contains(&label) {
                        nodes.push(label);
                    }
                }
            }
            for (at, label) in nodes.iter().enumerate() {
                let _ = writeln!(text, "  n{at}[\"{}\"]", name(label));
            }
            for step in &flow.steps {
                let at = |label: &str| nodes.iter().position(|known| *known == label);
                let (Some(from), Some(to)) = (at(&step.from), at(&step.to)) else {
                    continue;
                };
                let arrow = if step.found { "-->" } else { "-.->" };
                let _ = writeln!(text, "  n{from} {arrow}|\"{}\"| n{to}", name(&step.verb));
            }
        }
        if let Some(parts) = self.drawn_parts() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str("flowchart TD\n");
            for part in &parts.parts {
                let _ = writeln!(text, "  {0}[\"{0}\"]", name(&part.name));
            }
            for link in &parts.links {
                let arrow = match link.change {
                    LinkChange::Added => "-.->",
                    _ => "-->",
                };
                let _ = writeln!(text, "  {} {arrow} {}", name(&link.from), name(&link.to));
            }
        }
        (!text.is_empty()).then_some(text)
    }
}

/// The lines of a text wrapped to `width`, each with `indent` before it.
fn wrapped(text: &str, width: usize, indent: &str, style: Style) -> Vec<Line> {
    let room = width.saturating_sub(indent.width()).max(8);
    let lines = wrap(text.trim(), room).into_iter();
    lines
        .map(|line| (format!("{indent}{line}"), style))
        .collect()
}

/// What stands above an explanation: whose opinion it is, of which commit,
/// what it cost and in which language it is.
fn head(
    app: &App,
    view: &ExplainView,
    explanation: &Explanation,
    said: &Said,
    width: usize,
) -> Vec<Line> {
    let dim = fg(theme::DIM);
    let of = view.of.as_deref().map(short).unwrap_or_default();
    let whose = if view.current {
        said.of_commit(of)
    } else {
        said.not_current(of)
    };
    let cost = &explanation.cost;
    let first = format!(
        "{} · {whose} · {} · {}",
        said.opinion(),
        said.seconds(u64::from(cost.seconds)),
        said.tokens_read(cost.read_tokens)
    );
    let chosen = app
        .snapshot
        .language
        .as_ref()
        .is_some_and(|language| language.chosen);
    let language = match (&explanation.language_back, explanation.language_differs) {
        (Some(back), true) => said.came_back(&explanation.language_asked, back),
        _ => said.language(&explanation.language_asked, chosen),
    };
    let mut lines = wrapped(
        &first,
        width,
        "",
        if view.current { dim } else { fg(theme::YELLOW) },
    );
    lines.extend(wrapped(
        &format!("{language} · {}", said.code_names()),
        width,
        "",
        dim,
    ));
    if let Some(line) = said.no_table() {
        lines.extend(wrapped(&line, width, "", dim));
    }
    if explanation.with_review {
        lines.extend(wrapped(&said.with_review(), width, "", dim));
    }
    lines
}

/// The text of an explanation, and the line its chosen place is on.
fn text_lines(
    explanation: &Explanation,
    said: &Said,
    width: usize,
    place: usize,
) -> (Vec<Line>, usize) {
    let (text, dim, heading) = (fg(theme::TEXT), fg(theme::DIM), bold(theme::MAUVE));
    let head = |key: &str| title(said, Some(explanation), key).to_uppercase();
    let mut lines: Vec<Line> = Vec::new();
    let mut chosen = 0;
    if let Some(plain) = &explanation.plain {
        lines.push((said.plain_text(), dim));
        lines.extend(wrapped(plain, width, "", text));
        return (lines, 0);
    }
    for (key, body) in [("what", &explanation.what), ("why", &explanation.why)] {
        if body.trim().is_empty() {
            continue;
        }
        lines.push((String::new(), text));
        lines.push((head(key), heading));
        lines.extend(wrapped(body, width, "", text));
    }
    if !explanation.places.is_empty() {
        lines.push((String::new(), text));
        lines.push((
            format!("{}   {}", head("look_first"), said.opens_line()),
            heading,
        ));
        for (at, spot) in explanation.places.iter().enumerate() {
            let here = at == place;
            if here {
                chosen = lines.len();
            }
            let mark = if here { "▸" } else { " " };
            let style = if here { bold(theme::LAVENDER) } else { text };
            lines.push((
                format!("{mark} {} {}:{}", at + 1, spot.file, spot.line),
                style,
            ));
            lines.extend(wrapped(&spot.says, width, "    ", dim));
        }
    }
    if explanation.places_dropped > 0 {
        let dropped = said.places_dropped(u64::from(explanation.places_dropped));
        lines.extend(wrapped(&dropped, width, "  ", dim));
    }
    if !explanation.not_in_it.trim().is_empty() {
        lines.push((String::new(), text));
        lines.push((head("not_in_it"), heading));
        lines.extend(wrapped(&explanation.not_in_it, width, "", text));
    }
    (lines, chosen)
}

/// One box of a drawing.
struct Cell {
    /// Written in its top border; `None` for a box that only holds a name.
    title: Option<String>,
    /// What is written inside, one line each.
    lines: Vec<String>,
    /// A heavy frame: the part is touched.
    heavy: bool,
}

/// The columns inside the two boxes of a row, and those of the link between
/// them.
#[derive(Clone, Copy)]
struct Widths {
    from: usize,
    link: usize,
    to: usize,
}

impl Widths {
    /// The boxes of two parts: both hold counts.
    fn parts(width: usize) -> Self {
        if width >= BOXES {
            Self {
                from: 24,
                link: 21,
                to: 24,
            }
        } else {
            Self {
                from: 22,
                link: 19,
                to: 22,
            }
        }
    }

    /// The boxes of a step: a name, then the longer name it leads to.
    fn flow(width: usize) -> Self {
        if width >= BOXES {
            Self {
                from: 20,
                link: 21,
                to: 28,
            }
        } else {
            Self {
                from: 18,
                link: 19,
                to: 24,
            }
        }
    }

    /// The columns a row takes, its cursor included.
    fn row(self) -> usize {
        2 + self.from + 2 + self.link + self.to + 2
    }
}

/// The end of `text` that fits in `most` columns, said to be cut.
fn end_of(text: &str, most: usize) -> String {
    if text.width() <= most {
        return text.to_owned();
    }
    let kept: Vec<char> = text.chars().rev().take(most.saturating_sub(1)).collect();
    std::iter::once('…').chain(kept.into_iter().rev()).collect()
}

/// A box, `inner` columns inside.
fn frame(cell: &Cell, inner: usize) -> Vec<String> {
    let (tl, tr, bl, br, h, v) = if cell.heavy {
        ('┏', '┓', '┗', '┛', '━', '┃')
    } else {
        ('┌', '┐', '└', '┘', '─', '│')
    };
    let line = |count: usize| h.to_string().repeat(count);
    let top = match &cell.title {
        Some(name) => {
            let name: String = name.chars().take(inner.saturating_sub(3)).collect();
            let rest = inner.saturating_sub(name.width() + 3);
            format!("{tl}{h} {name} {}{tr}", line(rest))
        }
        None => format!("{tl}{}{tr}", line(inner)),
    };
    let mut rows = vec![top];
    let blank = [String::new()];
    let inside = if cell.lines.is_empty() {
        &blank[..]
    } else {
        &cell.lines[..]
    };
    for text in inside {
        let text: String = text.chars().take(inner.saturating_sub(2)).collect();
        let pad = inner.saturating_sub(text.width() + 1);
        rows.push(format!("{v} {text}{}{v}", " ".repeat(pad)));
    }
    rows.push(format!("{bl}{}{br}", line(inner)));
    rows
}

/// Two boxes and the link from the first to the second, with its word:
/// dotted when it is not an established one. `mark` is said beside the link
/// when there is room in `width`, under it otherwise. The parts and the flow
/// are both drawn by this.
fn linked(
    (from, to): (&Cell, &Cell),
    (verb, dotted): (&str, bool),
    widths: Widths,
    here: bool,
    mark: &str,
    width: usize,
) -> Vec<String> {
    let (left, right) = (frame(from, widths.from), frame(to, widths.to));
    let dash = if dotted { '┈' } else { '─' };
    // A word too long for the link is cut, and says so.
    let room = widths.link.saturating_sub(6);
    let verb: String = if verb.chars().count() > room {
        let kept: String = verb.chars().take(room.saturating_sub(1)).collect();
        format!("{}…", kept.trim_end())
    } else {
        verb.to_owned()
    };
    let tail = widths.link.saturating_sub(verb.width() + 5);
    let arrow = format!("{dash}{dash} {verb} {}▶", dash.to_string().repeat(tail));
    let mut lines = Vec::new();
    for at in 0..left.len().max(right.len()) {
        let cursor = if here && at == 1 { "▸ " } else { "  " };
        let left = left
            .get(at)
            .cloned()
            .unwrap_or_else(|| " ".repeat(widths.from + 2));
        let right = right.get(at).cloned().unwrap_or_default();
        let between = if at == 1 {
            arrow.clone()
        } else {
            " ".repeat(widths.link)
        };
        lines.push(format!("{cursor}{left}{between}{right}"));
    }
    if mark.is_empty() {
        return lines;
    }
    if widths.row() + 2 + mark.width() <= width {
        let pad = widths.row().saturating_sub(lines[1].width());
        let _ = write!(lines[1], "{}  {mark}", " ".repeat(pad));
    } else {
        let under = " ".repeat(2 + widths.from + 2 + 3);
        lines.push(format!("{under}{mark}"));
    }
    lines
}

/// The last `count` names of a path.
fn last(path: &str, count: usize) -> &str {
    let mut cuts = path.rmatch_indices('/');
    cuts.nth(count.saturating_sub(1))
        .map_or(path, |(at, _)| &path[at + 1..])
}

/// What is said of `path` beside a row: the whole path when it fits there,
/// its end when that does, and the whole path, which then goes under.
fn beside(widths: Widths, width: usize, path: &str, says: &dyn Fn(&str) -> String) -> String {
    [path, last(path, 3), last(path, 2)]
        .into_iter()
        .map(says)
        .find(|mark| widths.row() + 2 + mark.width() <= width)
        .unwrap_or_else(|| says(path))
}

/// How many links of the parts are drawn; the rest is counted.
const MOST_LINKS: usize = 6;

/// The first files of each part of `parts`, with how each changed: what the
/// window already knows, no call is made for it.
fn files_by_part(parts: &Parts, files: &[FileChange]) -> Vec<(String, Vec<String>)> {
    let mut known: Vec<(String, Vec<String>)> = Vec::new();
    for file in files {
        // The part of a file is the one with the longest folder that holds it.
        let part = parts
            .parts
            .iter()
            .filter(|part| {
                part.path.is_empty()
                    || file
                        .path
                        .strip_prefix(part.path.as_str())
                        .is_some_and(|rest| rest.starts_with('/'))
            })
            .max_by_key(|part| part.path.len());
        // A file in no part is kept under an empty name.
        let (name, folder) = part.map_or(("", ""), |part| (part.name.as_str(), part.path.as_str()));
        let sign = match file.status {
            Status::Added | Status::Copied => "+",
            Status::Deleted => "−",
            Status::Renamed => "→",
            _ => "~",
        };
        let inside = file
            .path
            .strip_prefix(folder)
            .map_or(file.path.as_str(), |rest| rest.trim_start_matches('/'));
        let label = format!("{sign} {inside}");
        match known.iter_mut().find(|(known, _)| known == name) {
            Some((_, labels)) if labels.len() < 3 => labels.push(label),
            Some(_) => {}
            None => known.push((name.to_owned(), vec![label])),
        }
    }
    known
}

/// The box of one part: its counts, and the first time it is drawn what the
/// change does to it and its first files.
fn part_cell(
    parts: &Parts,
    name: &str,
    inner: usize,
    first: bool,
    inside: &[(String, Vec<String>)],
    word: &dyn Fn(&str) -> String,
) -> Cell {
    let Some(part) = parts.parts.iter().find(|part| part.name == name) else {
        return Cell {
            title: Some(name.to_owned()),
            lines: Vec::new(),
            heavy: false,
        };
    };
    let files = if part.files == 1 {
        word("file")
    } else {
        word("files")
    };
    let mut counts = format!("{} {files}", part.files);
    if part.files > 0 {
        // As every screen writes them: `counts::mark` colours them after.
        let changed = crate::draw::Counts::new(part.added, part.removed);
        let _ = write!(counts, "  {}", changed.text());
    }
    let mut lines = vec![counts];
    if first {
        if part.new {
            lines.push(format!("+ {}", word("added")));
        }
        if part.gone {
            lines.push(format!("− {}", word("removed")));
        }
        let names = inside.iter().find(|(known, _)| known == name);
        for label in names.map_or(&[][..], |(_, labels)| &labels[..]) {
            // The sign, then the end of the path: the name is what is read.
            let (sign, path) = label.split_once(' ').unwrap_or(("", label));
            let room = inner.saturating_sub(3 + sign.width());
            lines.push(format!("{sign} {}", end_of(path, room)));
        }
        if lines.len() < 2 && !inside.is_empty() && !part.path.is_empty() {
            lines.push(end_of(&part.path, inner.saturating_sub(2)));
        }
    }
    Cell {
        title: Some(part.name.clone()),
        lines,
        heavy: part.files > 0,
    }
}

/// The file that declares what the part `name` needs.
fn manifest(parts: &Parts, name: &str) -> Option<String> {
    let part = parts.parts.iter().find(|part| part.name == name)?;
    let file = match part.kind {
        PartKind::Cargo => "Cargo.toml",
        PartKind::Npm => "package.json",
        PartKind::Unknown => return None,
    };
    Some(if part.path.is_empty() {
        file.to_owned()
    } else {
        format!("{}/{file}", part.path)
    })
}

/// The parts no drawn link names, each alone, then the files of the change
/// that are in no part.
fn alone_lines(
    parts: &Parts,
    drawn: &[&str],
    inside: &[(String, Vec<String>)],
    said: &Said,
    word: &dyn Fn(&str) -> String,
    width: usize,
) -> Vec<Line> {
    let text = fg(theme::TEXT);
    let widths = Widths::parts(width);
    let mut lines: Vec<Line> = Vec::new();
    // The parts no drawn link names, each alone.
    let alone: Vec<&Part> = parts
        .parts
        .iter()
        .filter(|part| !drawn.contains(&part.name.as_str()))
        .collect();
    let mut cells: Vec<Cell> = alone
        .iter()
        .map(|part| part_cell(parts, &part.name, widths.from, true, inside, word))
        .collect();
    // The files of the change that are in no part: a box of their own, so
    // that the drawing leaves nothing of the change out.
    if parts.outside > 0 {
        let files = if parts.outside == 1 {
            word("file")
        } else {
            word("files")
        };
        let mut lines = vec![format!("{} {files}", parts.outside)];
        if let Some((_, labels)) = inside.iter().find(|(name, _)| name.is_empty()) {
            let room = widths.from.saturating_sub(4);
            lines.extend(labels.iter().map(|label| {
                let (sign, path) = label.split_once(' ').unwrap_or(("", label));
                format!("{sign} {}", end_of(path, room))
            }));
        }
        cells.push(Cell {
            title: Some(said.outside_the_parts()),
            lines,
            heavy: true,
        });
    }
    let per_row = (width.saturating_sub(2) / (widths.from + 4)).max(1);
    for row in cells.chunks(per_row) {
        let boxes: Vec<Vec<String>> = row.iter().map(|cell| frame(cell, widths.from)).collect();
        let tallest = boxes.iter().map(Vec::len).max().unwrap_or(0);
        for at in 0..tallest {
            let mut line = String::from("  ");
            for rows in &boxes {
                let cell = rows.get(at).cloned().unwrap_or_default();
                let pad = (widths.from + 4).saturating_sub(cell.width());
                line.push_str(&cell);
                line.push_str(&" ".repeat(pad));
            }
            lines.push((line, text));
        }
    }
    lines
}

/// The parts the change touches and their links: facts from git and the
/// manifests, drawn by volee. One row for each link, what this change adds
/// or removes first, then the parts that no drawn link names.
fn parts_lines(
    parts: &Parts,
    inside: &[(String, Vec<String>)],
    explanation: Option<&Explanation>,
    said: &Said,
    width: usize,
) -> Vec<Line> {
    // `inside` is empty when there is no room for the files of each part.
    let (text, dim, heading) = (fg(theme::TEXT), fg(theme::DIM), bold(theme::MAUVE));
    let word = |key: &str| title(said, explanation, key);
    let mut lines: Vec<Line> = vec![(word("parts").to_uppercase(), heading)];
    lines.extend(wrapped(&said.drawn_by_volee(), width, "", dim));
    lines.push((String::new(), text));
    let widths = Widths::parts(width);
    let mut arrows: Vec<&Link> = parts.links.iter().collect();
    arrows.sort_by_key(|link| link.change == LinkChange::Kept);
    let mut drawn: Vec<&str> = Vec::new();
    for link in arrows.iter().take(MOST_LINKS) {
        let (first_from, first_to) = (
            !drawn.contains(&link.from.as_str()),
            !drawn.contains(&link.to.as_str()) && link.to != link.from,
        );
        drawn.extend([link.from.as_str(), link.to.as_str()]);
        let (from, to) = (
            part_cell(parts, &link.from, widths.from, first_from, inside, &word),
            part_cell(parts, &link.to, widths.to, first_to, inside, &word),
        );
        let (verb, dotted, mark, style) = match link.change {
            LinkChange::Added => {
                let declared = manifest(parts, &link.from)
                    .map(|file| {
                        beside(widths, width, &file, &|file| {
                            format!("{} {file}", word("added_in"))
                        })
                    })
                    .unwrap_or_default();
                (word("new_link"), true, declared, text)
            }
            LinkChange::Removed => (word("removed"), true, String::new(), fg(theme::YELLOW)),
            _ => (
                word("depends_on"),
                false,
                String::new(),
                if from.heavy || to.heavy { text } else { dim },
            ),
        };
        let rows = linked((&from, &to), (&verb, dotted), widths, false, &mark, width);
        lines.extend(rows.into_iter().map(|row| (row, style)));
    }
    if arrows.len() > MOST_LINKS {
        let more = u64::try_from(arrows.len() - MOST_LINKS).unwrap_or(u64::MAX);
        lines.push((format!("  {}", said.and_more(more)), dim));
    }
    lines.extend(alone_lines(parts, &drawn, inside, said, &word, width));
    lines.push((String::new(), text));
    let legend = format!(
        "━━ {}   ─▶ {}   ┈▶ {}",
        word("touched"),
        word("depends_on"),
        word("link_added")
    );
    lines.extend(wrapped(&legend, width, "", dim));
    if !inside.is_empty() {
        let signs = format!(
            "+ − ~ → {}, {}, {}, {}",
            word("added"),
            word("removed"),
            word("changed"),
            word("renamed")
        );
        lines.extend(wrapped(&signs, width, "", dim));
    }
    for note in &parts.notes {
        lines.extend(wrapped(note, width, "", dim));
    }
    lines
}

/// The one path the session drew, each link found or not in the code, and
/// the line its chosen step is on.
fn flow_lines(
    flow: &Flow,
    explanation: &Explanation,
    said: &Said,
    of: &str,
    width: usize,
    chosen: usize,
) -> (Vec<Line>, usize) {
    let (text, dim, heading) = (fg(theme::TEXT), fg(theme::DIM), bold(theme::MAUVE));
    let mut lines: Vec<Line> = Vec::new();
    lines.push((flow.title.to_uppercase(), heading));
    lines.push((said.ai_drawing(), dim));
    let total = u64::try_from(flow.steps.len()).unwrap_or(u64::MAX);
    let found = u64::from(flow.found);
    let mut counted = said.links_found(found, total, of);
    if total > found {
        counted = format!("{counted} · {}", said.not_found_dotted(total - found));
    }
    lines.extend(wrapped(&counted, width, "", text));
    if flow.steps_left > 0 {
        let given = total + u64::from(flow.steps_left);
        lines.extend(wrapped(&said.steps_drawn(given, total), width, "", dim));
    }
    if flow.parts > 1 {
        lines.extend(wrapped(
            &said.one_path(u64::from(flow.parts)),
            width,
            "",
            dim,
        ));
    }
    if !flow.other_paths.is_empty() {
        let shown = u64::try_from(flow.other_paths.len()).unwrap_or(u64::MAX);
        let others = shown + u64::from(flow.paths_left);
        let mut paths = format!(
            "{} {}",
            said.other_paths(others),
            flow.other_paths.join(" · ")
        );
        if flow.paths_left > 0 {
            paths = format!("{paths} · {}", said.and_more(u64::from(flow.paths_left)));
        }
        lines.extend(wrapped(&paths, width, "", dim));
    }
    lines.push((String::new(), text));
    let not_found = title(said, Some(explanation), "not_found");
    let widths = Widths::flow(width);
    let mut row = 0;
    for (at, step) in flow.steps.iter().enumerate() {
        let here = at == chosen;
        if here {
            row = lines.len();
        }
        let sign = if step.found {
            "✓".to_owned()
        } else {
            format!("✗ {not_found}")
        };
        // Beside the boxes when there is room, the end of the path when
        // there is less, under them otherwise.
        let mark = beside(widths, width, &step.file, &|file| {
            format!("{sign} {file}:{}", step.line)
        });
        let style = match (here, step.found) {
            (true, _) => bold(theme::LAVENDER),
            (false, true) => text,
            (false, false) => fg(theme::YELLOW),
        };
        let name = |text: &str| Cell {
            title: None,
            lines: vec![text.to_owned()],
            heavy: false,
        };
        let rows = linked(
            (&name(&step.from), &name(&step.to)),
            (&step.verb, !step.found),
            widths,
            here,
            &mark,
            width,
        );
        lines.extend(rows.into_iter().map(|row| (row, style)));
    }
    lines.push((String::new(), text));
    lines.extend(wrapped(&said.what_found_means(of), width, "", dim));
    (lines, row)
}

/// The three things to ask, each with what it costs, and what is said before
/// anything is asked.
fn ask_lines(pane: &Pane, view: &ExplainView, said: &Said, width: usize) -> Vec<Line> {
    let (text, dim, heading) = (fg(theme::TEXT), fg(theme::DIM), bold(theme::MAUVE));
    let mut lines: Vec<Line> = Vec::new();
    if let Some(message) = view
        .message
        .as_ref()
        .filter(|_| view.state != State::Failed)
    {
        lines.extend(wrapped(message, width, "", fg(theme::YELLOW)));
    }
    match view.state {
        State::Failed => {
            let why = view.message.as_deref().unwrap_or_default();
            lines.extend(wrapped(&said.failed(why), width, "", fg(theme::RED)));
        }
        State::Nothing => {
            let none = format!("{} {}", said.none_yet(), said.nothing_spent());
            lines.extend(wrapped(&none, width, "", text));
        }
        _ => {}
    }
    let setting = format!(
        "{} · , {}",
        said.setting(&view.when),
        said.hint("changes when it is written")
    );
    lines.extend(wrapped(&setting, width, "", dim));
    lines.push((String::new(), text));
    lines.extend(wrapped(
        &format!(
            "{}   {}",
            said.ask_title().to_uppercase(),
            said.price_first()
        ),
        width,
        "",
        heading,
    ));
    for (at, (ask, estimate)) in pane.offers().into_iter().enumerate() {
        lines.push((String::new(), text));
        let here = at == pane.choice;
        let mark = if here { "▸" } else { " " };
        let style = if here {
            bold(theme::LAVENDER)
        } else {
            bold(theme::TEXT)
        };
        lines.push((format!("{mark} {} {}", at + 1, said.ask(ask)), style));
        let mut gives = said.ask_gives(ask);
        if let Some(estimate) = estimate {
            let costs = said.estimate(
                u64::from(estimate.seconds),
                estimate.read_tokens,
                estimate.written_tokens,
            );
            gives = if gives.is_empty() {
                costs
            } else {
                format!("{gives} · {costs}")
            };
        }
        lines.extend(wrapped(&gives, width, "    ", dim));
        // Where its figures come from: the trial of volee, or this machine.
        if let Some(estimate) = estimate {
            let from = said.estimate_from(u64::from(estimate.sessions));
            lines.extend(wrapped(&from, width, "    ", fg(theme::FAINT)));
        }
    }
    lines.push((String::new(), text));
    let tip = view.tip.as_deref().map(short).unwrap_or_default();
    let spends = format!("{} {}", said.what_it_spends(), said.read_only_and_kept(tip));
    lines.extend(wrapped(&spends, width, "", dim));
    lines.push((String::new(), text));
    let language = format!(
        "{} · , {}",
        said.will_be_in(&view.language),
        said.hint("to change it")
    );
    lines.extend(wrapped(&language, width, "", dim));
    lines.push((String::new(), text));
    let first = if pane.choice == 0 {
        "ask for both"
    } else {
        "ask"
    };
    let keys = format!(
        "↵ {}   1-3 {}   esc {}",
        said.hint(first),
        said.hint("choose"),
        said.hint("back to the diff")
    );
    lines.push((keys, dim));
    lines
}

/// The frames of the sign that turns while the session writes.
const TURNING: [&str; 8] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧"];

/// What the pane says while the session writes.
fn writing_lines(view: &ExplainView, said: &Said, now: i64, width: usize) -> Vec<Line> {
    let since = view.since.unwrap_or(now);
    let seconds = u64::try_from(now.saturating_sub(since) / 1000).unwrap_or(0);
    let frame = TURNING[usize::try_from(now / 125).unwrap_or(0) % TURNING.len()];
    let mut lines = wrapped(
        &format!("{frame} {}", said.writing(seconds)),
        width,
        "",
        fg(theme::TEXT),
    );
    let keys = format!(
        "esc {}   ctrl+x {}",
        said.hint("back to the diff"),
        said.hint("stop the writing")
    );
    lines.push((keys, fg(theme::DIM)));
    lines
}

/// Writes `lines` from `top` in `room`; says how many are below.
fn write(buffer: &mut Buffer, room: Rect, lines: &[Line], top: usize) {
    let shown = lines.iter().skip(top).take(usize::from(room.height));
    for (at, (line, style)) in shown.enumerate() {
        put(buffer, room.x, room.y + size(at), room.width, line, *style);
    }
}

/// The first line to show so that the line `chosen` is in sight.
fn in_sight(top: usize, chosen: usize, height: usize, count: usize) -> usize {
    let most = count.saturating_sub(height);
    let top = if chosen < top {
        chosen.saturating_sub(1)
    } else if chosen + 3 > top + height {
        (chosen + 3).saturating_sub(height)
    } else {
        top
    };
    top.min(most)
}

/// The explanation in place of the diff, when `a` opened it.
pub(super) fn draw(app: &App, window: &mut Window, buffer: &mut Buffer, at: Rect) {
    let Some(mut pane) = window.explain.take() else {
        return;
    };
    let inside = open_at(buffer, at, "Review");
    let agent = app.agent(&window.session);
    let subject = window.subject(agent).unwrap_or_else(|| window.name.clone());
    let words = format!(" {subject} ══ Explanation ");
    let back = " esc back to the diff ";
    let room = at.width.saturating_sub(size(back.width()) + 18);
    put(buffer, at.x + 12, at.y, room, &words, bold(theme::TEXT));
    let x = at.right().saturating_sub(size(back.width()) + 3);
    put(buffer, x, at.y, size(back.width()), back, fg(theme::DIM));
    let room = Rect::new(
        inside.x + 1,
        inside.y,
        inside.width.saturating_sub(2),
        inside.height,
    );
    whole(app, &mut pane, buffer, room);
    window.explain = Some(pane);
}

fn whole(app: &App, pane: &mut Pane, buffer: &mut Buffer, room: Rect) {
    let width = usize::from(room.width);
    let (text, dim) = (fg(theme::TEXT), fg(theme::DIM));
    if let Some(why) = &pane.why {
        let said = pane.said();
        write(
            buffer,
            room,
            &wrapped(&said.failed(why), width, "", fg(theme::RED)),
            0,
        );
        return;
    }
    let Some(view) = pane.view.clone() else {
        put(buffer, room.x, room.y, room.width, "…", dim);
        return;
    };
    let said = pane.said();
    if pane.asks() {
        let lines = ask_lines(pane, &view, &said, width);
        let chosen = lines.iter().position(|(line, _)| line.starts_with('▸'));
        pane.top = in_sight(
            0,
            chosen.unwrap_or(0) + 2,
            usize::from(room.height),
            lines.len(),
        );
        write(buffer, room, &lines, pane.top);
        return;
    }
    match view.state {
        State::TooLarge => {
            let kb = view.diff_bytes.div_ceil(1024);
            let large = said.too_large(kb, MOST_DIFF_BYTES / 1024);
            write(buffer, room, &wrapped(&large, width, "", text), 0);
            return;
        }
        State::Writing => {
            app.moving(8);
            let mut lines = writing_lines(&view, &said, app.now, width);
            // What volee still holds is of an older commit, and says so: it
            // is not what is being written.
            if let Some(explanation) = &view.explanation {
                let of = view.of.as_deref().map(short).unwrap_or_default();
                let older = format!("{} · {}", said.opinion(), said.not_current(of));
                lines.push((older, dim));
                let column = width.min(BOXES);
                lines.extend(text_lines(explanation, &said, column, usize::MAX).0);
            }
            write(buffer, room, &lines, 0);
            return;
        }
        _ => {}
    }
    let Some(explanation) = &view.explanation else {
        return;
    };
    pane.columns = room.width;
    if pane.wide() {
        side_by_side(app, pane, buffer, room, &view, explanation, &said);
    } else {
        tabbed(app, pane, buffer, room, &view, explanation, &said);
    }
}

/// What each key does, in the person's language.
fn hints(said: &Said, keys: &[(&str, &str)]) -> String {
    let keys = keys
        .iter()
        .map(|(key, what)| format!("{key} {}", said.hint(what)));
    keys.collect::<Vec<_>>().join("   ")
}

/// The text on the left, the drawings beside it.
fn side_by_side(
    app: &App,
    pane: &mut Pane,
    buffer: &mut Buffer,
    room: Rect,
    view: &ExplainView,
    explanation: &Explanation,
    said: &Said,
) {
    let of = view.of.as_deref().map(short).unwrap_or_default();
    let text_hints = hints(
        said,
        &[
            ("j k", "a place"),
            ("↵", "go to it"),
            ("l", "the diagrams"),
            ("a", "ask again"),
        ],
    );
    let drawing_hints = hints(
        said,
        &[
            ("h", "the text"),
            ("j k", "a part, a step"),
            ("↵", "go to that line"),
            ("y", "copy as Mermaid text"),
        ],
    );
    let body = Rect::new(room.x, room.y, room.width, room.height.saturating_sub(2));
    let foot = room.bottom().saturating_sub(1);
    let height = usize::from(body.height);
    let (text, dim) = (fg(theme::TEXT), fg(theme::DIM));
    let width = usize::from(room.width);
    let _ = (text, width);
    // The text on the left, the drawings beside it.
    let left = Rect::new(body.x, body.y, TEXT, body.height);
    let mut lines = head(app, view, explanation, said, usize::from(TEXT));
    let (more, chosen) = text_lines(
        explanation,
        said,
        usize::from(TEXT),
        if pane.tab() == Tab::Text {
            pane.place
        } else {
            usize::MAX
        },
    );
    let chosen = chosen + lines.len();
    lines.extend(more);
    let on_text = pane.tab() == Tab::Text;
    let top = if on_text {
        in_sight(pane.top, chosen, height, lines.len())
    } else {
        0
    };
    write(buffer, left, &lines, top);
    for y in body.y..room.bottom() {
        put(buffer, left.right() + 1, y, 1, "│", fg(theme::FAINT));
    }
    let right = Rect::new(
        left.right() + 4,
        body.y,
        room.width.saturating_sub(TEXT + 4),
        body.height,
    );
    let wide = usize::from(right.width);
    let (flow, chosen) = match &explanation.flow {
        Some(flow) => flow_lines(
            flow,
            explanation,
            said,
            of,
            wide,
            if on_text { usize::MAX } else { pane.step },
        ),
        None => (
            vec![(
                title(said, Some(explanation), "no_flow").to_uppercase(),
                dim,
            )],
            0,
        ),
    };
    let mut drawn: Vec<Line> = Vec::new();
    if let Some(parts) = pane.drawn_parts() {
        // The files of each part are in its box when both drawings still fit.
        let mut boxes = parts_lines(parts, &pane.inside, Some(explanation), said, wide);
        if boxes.len() + 1 + flow.len() > height {
            boxes = parts_lines(parts, &[], Some(explanation), said, wide);
        }
        drawn.extend(boxes);
        drawn.push((String::new(), text));
    }
    let row = drawn.len() + chosen;
    drawn.extend(flow);
    let top = if on_text {
        0
    } else {
        in_sight(pane.top, row, height, drawn.len())
    };
    write(buffer, right, &drawn, top);
    crate::draw::counts::mark(buffer, right, &pane.counts());
    if on_text {
        pane.top = top;
    }
    put(buffer, left.x, foot, left.width, &text_hints, dim);
    put(buffer, right.x, foot, right.width, &drawing_hints, dim);
}

/// One tab at a time, and a line that names them.
fn tabbed(
    app: &App,
    pane: &mut Pane,
    buffer: &mut Buffer,
    room: Rect,
    view: &ExplainView,
    explanation: &Explanation,
    said: &Said,
) {
    let of = view.of.as_deref().map(short).unwrap_or_default();
    let text_hints = hints(
        said,
        &[
            ("j k", "a place"),
            ("↵", "go to it"),
            ("l", "the diagrams"),
            ("a", "ask again"),
        ],
    );
    let drawing_hints = hints(
        said,
        &[
            ("h", "the text"),
            ("j k", "a part, a step"),
            ("↵", "go to that line"),
            ("y", "copy as Mermaid text"),
        ],
    );
    let body = Rect::new(room.x, room.y, room.width, room.height.saturating_sub(2));
    let foot = room.bottom().saturating_sub(1);
    let height = usize::from(body.height);
    let (text, dim) = (fg(theme::TEXT), fg(theme::DIM));
    let width = usize::from(room.width);
    let _ = (text, width);
    // One tab at a time, and a line that names them.
    let tabs = pane.tabs();
    let (lines, chosen) = match pane.tab() {
        Tab::Text => {
            let mut lines = head(app, view, explanation, said, width);
            let (more, chosen) = text_lines(explanation, said, width, pane.place);
            let chosen = chosen + lines.len();
            lines.extend(more);
            (lines, chosen)
        }
        Tab::Parts => {
            // The files of each part are in its box when the drawing still fits.
            let parts = pane.drawn_parts().map(|parts| {
                let boxes = parts_lines(parts, &pane.inside, Some(explanation), said, width);
                if boxes.len() > height {
                    parts_lines(parts, &[], Some(explanation), said, width)
                } else {
                    boxes
                }
            });
            (parts.unwrap_or_default(), pane.top)
        }
        Tab::Flow => match &explanation.flow {
            Some(flow) => flow_lines(flow, explanation, said, of, width, pane.step),
            None => (Vec::new(), 0),
        },
    };
    pane.top = match pane.tab() {
        Tab::Parts => pane.top.min(lines.len().saturating_sub(height)),
        _ => in_sight(pane.top, chosen, height, lines.len()),
    };
    write(buffer, body, &lines, pane.top);
    if pane.tab() == Tab::Parts {
        crate::draw::counts::mark(buffer, body, &pane.counts());
    }
    let names: Vec<String> = tabs
        .iter()
        .enumerate()
        .map(|(at, tab)| {
            let name = match tab {
                Tab::Text => said.hint("the text"),
                Tab::Parts => title(said, Some(explanation), "parts"),
                Tab::Flow => explanation
                    .flow
                    .as_ref()
                    .map(|flow| flow.title.clone())
                    .unwrap_or_default(),
            };
            let mark = if at == pane.tab.min(tabs.len() - 1) {
                "▸ "
            } else {
                ""
            };
            format!("{mark}{name}")
        })
        .collect();
    let place = format!(
        "{}/{}   h l   {}",
        pane.tab.min(tabs.len() - 1) + 1,
        tabs.len(),
        names.join(" · ")
    );
    put(
        buffer,
        room.x,
        foot.saturating_sub(1),
        room.width,
        &place,
        fg(theme::LAVENDER),
    );
    let keys = if pane.tab() == Tab::Text {
        text_hints
    } else {
        drawing_hints
    };
    put(buffer, room.x, foot, room.width, &keys, dim);
}

/// The keys of the bottom line while the explanation is open.
pub(super) fn keys(window: &Window) -> Option<String> {
    let pane = window.explain.as_ref()?;
    Some(
        match pane.state() {
            _ if pane.asks() => "↵ ask   1-3 choose   esc back to the diff",
            Some(State::Writing) => "esc back to the diff, it goes on   ctrl+x stop it",
            Some(State::Written) if pane.wide() => {
                "j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again   esc back to the diff"
            }
            Some(State::Written) => {
                "j k place   ↵ go to it   h l text, parts, flow   y copy as Mermaid   a ask again"
            }
            _ => "esc back to the diff",
        }
        .to_owned(),
    )
}

impl App {
    /// Opens the review window of `session` on its explanation: the change
    /// is read as `d` reads it, then what the daemon holds of the
    /// explanation. Nothing is asked of a session before `↵`.
    pub(crate) fn open_review_explained(&mut self, session: &str) -> Option<Effect> {
        let effect = self.open_review(session);
        if self.overlay == Some(crate::app::Overlay::Review) {
            self.review.explain = Some(Box::default());
        }
        effect
    }

    /// The daemon answered about the explanation of the work of `session`.
    pub(crate) fn change_explained(
        &mut self,
        session: &str,
        read: Result<Box<ExplainView>, String>,
    ) -> Option<Effect> {
        if session != self.review.session || self.overlay != Some(crate::app::Overlay::Review) {
            return None;
        }
        let effect = self.review.explained(read);
        self.review_says();
        effect
    }

    /// The daemon answered about the parts the work of `session` touches.
    pub(crate) fn change_parts_read(&mut self, session: &str, read: Result<Box<Parts>, String>) {
        if session == self.review.session {
            self.review.parts_read(read);
        }
    }
}
