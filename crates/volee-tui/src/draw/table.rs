//! The list of agents (ADR 0071, point 16): only the name moves with the depth,
//! every other column is at the same place on every row.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;
use volee_proto::ui::{Drone, DroneSource, UiAgent};

use super::cards::coat::coat;
use super::cards::face::{counts, doing, plain, purpose, question};
use super::cards::role::Role;
use super::cards::{Out, edges, subagent_mark};
use super::panel::left_by;
use super::{Frame, age, boxed, color, fit, glyph, nobody, percent, place_of, put, since};
use crate::app::{App, Status, Zone};
use crate::can::Do;
use crate::drawer::Press;
use crate::kept::Sort;
use crate::launched;
use crate::rows::{self, Item, Line, Roll, Shows};
use crate::theme::{self, bold, fg};

/// What a column says, after the name, the state and since when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Does,
    Repository,
    Changes,
    Branch,
    Context,
    Curve,
    Model,
}

/// The columns that leave when the screen gets narrow, the last ones first.
const MORE: [Column; 7] = [
    Column::Does,
    Column::Repository,
    Column::Changes,
    Column::Branch,
    Column::Context,
    Column::Curve,
    Column::Model,
];

/// The least columns for what an agent does: under that nobody reads it.
const DOES: u16 = 24;
/// The columns of the curve of activity.
const CURVE: u16 = 21;
/// The least letters of a name, beside a state said in all its words.
const NAME: usize = 6;
/// The same where even that is too much.
const LEAST: usize = 4;
/// The most letters of the name of who has the question of an agent, in its state:
/// a long one would take the room of the other columns.
const ASKED: usize = 16;
/// Under these columns the state is said in fewer words and the gaps are smaller.
const NARROW: u16 = 60;

fn size(text: &str) -> u16 {
    u16::try_from(text.width()).unwrap_or(u16::MAX)
}

impl Column {
    fn title(self) -> &'static str {
        match self {
            Self::Does => "WHAT IT DOES",
            Self::Repository => "REPOSITORY",
            Self::Changes => "CHANGES",
            Self::Branch => "BRANCH",
            Self::Context => "CTX",
            Self::Curve => "ACTIVITY",
            Self::Model => "MODEL",
        }
    }

    /// The least and the most it takes, the gap after it included.
    fn bounds(self) -> (u16, u16) {
        match self {
            Self::Does => (DOES + 1, u16::MAX),
            Self::Repository => (11, 19),
            // Its numbers are never cut.
            Self::Changes => (16, 30),
            Self::Branch => (16, 27),
            Self::Context => (5, 5),
            Self::Curve => (CURVE + 1, CURVE + 1),
            Self::Model => (10, 15),
        }
    }

    /// What it says of an agent in `width` columns.
    fn text(self, app: &App, item: &Item, agent: &UiAgent, width: u16) -> (String, Style) {
        let dim = fg(theme::DIM);
        let text = fg(theme::TEXT);
        match self {
            Self::Does => does(app, item, agent, usize::from(width)),
            Self::Repository => (place_of(agent), text),
            Self::Changes => (app.changes_of(agent, width).text, text),
            Self::Branch => (app.branch_of(agent).unwrap_or_default().to_owned(), dim),
            Self::Context if crate::missions::facts::is_node(agent) => (String::new(), dim),
            Self::Context => (percent(agent), dim),
            // Live while the agent works, faded as soon as it stops.
            Self::Curve => {
                let hue = if app.own_status(agent) == Status::Working {
                    theme::BLUE
                } else {
                    theme::FAINT
                };
                (app.activity(&agent.session_id), fg(hue))
            }
            Self::Model => (agent.model.clone().unwrap_or_default(), dim),
        }
    }
}

/// The first line its card would say (ADR 0071, point 13): what it wants from the
/// person, then what it does; for a lead and a mission, what it is for and how far
/// those under it are.
fn does(app: &App, item: &Item, agent: &UiAgent, width: usize) -> (String, Style) {
    if let Some(question) = question(app, agent) {
        return (plain(&question), fg(theme::TEXT));
    }
    if item.waiting > 0 {
        let words = match item.waiting {
            1 => "1 under it waits for you".to_owned(),
            n => format!("{n} under it wait for you"),
        };
        return (words, fg(theme::RED));
    }
    if let Some(card) = app.opinion_of(agent) {
        let about = card.about.as_deref().unwrap_or(&card.text);
        return (format!("◐ {}", plain(about)), fg(theme::YELLOW));
    }
    // Nothing above the row says it any more.
    if let Some(left) = left_by(app, agent) {
        return (left, fg(theme::DIM));
    }
    let goal = || purpose(app, agent);
    let now = || doing(app, agent);
    let words = if app.is_mission(agent) {
        goal().or_else(now)
    } else {
        now().or_else(goal)
    };
    let mut words = plain(&words.unwrap_or_default());
    if app.leads(agent) {
        let counts = counts(app, agent, width);
        if words.is_empty() {
            words = counts;
        } else if !counts.is_empty() && words.width() + 3 + counts.width() <= width {
            words = format!("{words} · {counts}");
        }
    }
    (words, fg(theme::DIM))
}

/// How the state is said, in all its words then in fewer. The sign is never
/// alone, and the opinion asked for is beside the state, never in its place.
fn state(app: &App, agent: &UiAgent, brief: bool) -> String {
    if let Some(working) = app.at_work(agent) {
        return format!("{} {working}", glyph(app, Status::Working));
    }
    let status = app.status(agent);
    let sign = glyph(app, status);
    let over = app.to_close(agent);
    // With who has the question, as on its card.
    let words = if status == Status::AsksAbove && !over {
        format!("asked {}", middle(&app.above_it(agent), ASKED))
    } else {
        app.words(agent, status)
    };
    let short = match status {
        _ if over => None,
        // The sign is that of one that waits for the person: only the word tells.
        Status::AsksAbove => Some("asked".to_owned()),
        _ if agent.preparation.is_some() => app.preparing_least(agent),
        Status::Waiting | Status::InWords { declared: true } => Some("waits".to_owned()),
        // Still said to be a guess.
        Status::InWords { declared: false } => Some("may wait".to_owned()),
        _ => None,
    };
    let words = short.filter(|_| brief).unwrap_or(words);
    format!("{sign} {words}")
}

/// How something an agent runs stands, in words and in its color: how it ended, as
/// everywhere else, and in fewer words only that it failed, without the exit code.
fn run_state(drone: &Drone, brief: bool) -> (String, Style) {
    let Some((words, hue)) = launched::end(drone) else {
        return ("runs".to_owned(), fg(theme::BLUE));
    };
    if brief && launched::failed(drone) {
        return ("failed".to_owned(), fg(hue));
    }
    (words, fg(hue))
}

/// The columns the longest state takes, with the room of `◐` after it: no column
/// moves when an opinion is asked for or given.
fn state_width(app: &App, lines: &[Line], brief: bool) -> u16 {
    let long = |line: &Line| match &line.shows {
        Shows::Row(item) => {
            let agent = app.agent(&item.id)?;
            Some(size(&state(app, agent, brief)) + 2)
        }
        // The sign of what runs changes, never its width.
        Shows::Run { drone, .. } => Some(2 + size(&run_state(drone, brief).0)),
    };
    lines.iter().filter_map(long).max().unwrap_or(0).max(6)
}

/// Where the columns of a list are.
struct Columns {
    name: u16,
    state: u16,
    since: u16,
    /// Whether the state is said in fewer words.
    brief: bool,
    more: Vec<(Column, u16)>,
}

impl Columns {
    /// Those that fit in `room`. The name, the state and since when are always
    /// there; the others come in the order of [`MORE`], and none comes before one
    /// that did not fit.
    fn of(app: &App, lines: &[Line], room: u16) -> Self {
        let gap = if room < NARROW { 1 } else { 2 };
        let wanted = lines.iter().filter_map(|line| Name::of(app, line));
        let wanted: Vec<Name> = wanted.collect();
        let whole = wanted.iter().map(Name::whole).max().unwrap_or(0) + 1;
        let least = wanted.iter().map(Name::least).max().unwrap_or(0) + 1;
        let since = 6 + gap;
        let mut brief = false;
        let mut state = state_width(app, lines, false) + gap;
        if state + since + least.min(18) > room {
            brief = true;
            state = state_width(app, lines, true) + gap;
        }
        let most = match room {
            140.. => 46,
            88.. => 32,
            // What they do is read on 80 columns too.
            _ => 28,
        };
        let left = room.saturating_sub(state + since);
        let mut name = whole.min(most).min(left);
        let mut left = left - name;
        let mut more = Vec::new();
        for column in MORE {
            if column == Column::Curve && !app.animates() {
                continue;
            }
            let (low, high) = column.bounds();
            let mut width = low;
            if column != Column::Does {
                let texts = lines.iter().filter_map(|line| match &line.shows {
                    Shows::Row(item) => {
                        let agent = app.agent(&item.id)?;
                        Some(size(&column.text(app, item, agent, low - 1).0) + 1)
                    }
                    Shows::Run { .. } => None,
                });
                width = texts.max().unwrap_or(0).clamp(low, high);
            }
            if width > left {
                break;
            }
            left -= width;
            more.push((column, width));
        }
        // What is left goes to the words, else to the names.
        if let Some((_, width)) = more.first_mut() {
            *width += left;
        } else {
            name = whole.min(name + left);
        }
        Self {
            name,
            state,
            since,
            brief,
            more,
        }
    }
}

/// The parts of a name: who it is under, whether it folds, what it is called and
/// what its fold hides.
struct Name<'a> {
    guide: &'a str,
    mark: &'static str,
    /// The sign of a lead or of a mission, as on its card.
    leads: Option<&'static str>,
    label: String,
    style: Style,
    hides: Vec<(String, Style)>,
    /// Whether the last of them is about opinions. It is in no width: the columns
    /// would move when one is asked for.
    asks: bool,
    /// What an agent runs loses its end, never its middle.
    run: bool,
}

impl<'a> Name<'a> {
    /// Nothing for a heading, which has the whole line.
    fn of(app: &App, line: &'a Line<'_>) -> Option<Self> {
        let guide = line.guide.as_str();
        let leaf = if guide.is_empty() { "  " } else { "─ " };
        let item = match &line.shows {
            Shows::Row(item) => item,
            Shows::Run { drone, .. } => {
                let style = if launched::failed(drone) {
                    fg(theme::RED)
                } else {
                    fg(theme::DIM)
                };
                return Some(Self {
                    guide,
                    mark: leaf,
                    leads: None,
                    label: plain(&launched::name(drone)),
                    style,
                    hides: Vec::new(),
                    asks: false,
                    run: true,
                });
            }
        };
        let agent = app.agent(&item.id)?;
        let selected = Some(&item.id) == app.selected.as_ref();
        let style = match (selected, item.context) {
            (true, _) => bold(coat(agent)),
            (_, true) => fg(theme::FAINT),
            _ => fg(coat(agent)),
        };
        Some(Self {
            guide,
            mark: mark(item).unwrap_or(leaf),
            leads: Role::of(app, agent).sign(),
            label: app.title(agent),
            style,
            hides: hides(app, item),
            asks: item.opinions > 0,
            run: false,
        })
    }

    /// The columns of what the fold hides; `gap` between its parts.
    fn hidden(&self, gap: usize) -> usize {
        Self::long(&self.hides, gap)
    }

    /// The same without the opinions.
    fn lasting(&self, gap: usize) -> usize {
        let kept = self.hides.len().saturating_sub(usize::from(self.asks));
        Self::long(&self.hides[..kept], gap)
    }

    fn long(parts: &[(String, Style)], gap: usize) -> usize {
        let long: usize = parts.iter().map(|(text, _)| text.width()).sum();
        match parts.len() {
            0 => 0,
            n => 1 + long + (n - 1) * gap,
        }
    }

    fn sign(&self) -> usize {
        if self.leads.is_some() { 2 } else { 0 }
    }

    /// The columns of all of it.
    fn whole(&self) -> u16 {
        let long = self.guide.width() + 2 + self.sign() + self.label.width() + self.lasting(1);
        u16::try_from(long).unwrap_or(u16::MAX)
    }

    /// The columns under which the name itself is hard to read.
    fn least(&self) -> u16 {
        let name = self.label.width().min(NAME);
        let long = self.guide.width() + 2 + name + self.lasting(0);
        u16::try_from(long).unwrap_or(u16::MAX)
    }

    /// Draws it in `width` columns, a blank kept at the end; returns the column of
    /// the sign that folds. When room is short, the sign of what it is goes first,
    /// then the middle of the name, then the start of the lines before it: what a
    /// fold hides is never cut.
    fn draw(&self, buffer: &mut Buffer, x: u16, y: u16, width: u16) -> u16 {
        let columns = |of: usize| u16::try_from(of).unwrap_or(u16::MAX);
        let room = usize::from(width.saturating_sub(1));
        let label = self.label.width();
        let guide = self.guide.width();
        let fits = |least: usize, sign: usize, gap: usize| {
            guide + 2 + sign + label.min(least) + self.hidden(gap) <= room
        };
        let gap = usize::from(fits(NAME, 0, 1));
        let sign = if fits(NAME, self.sign(), gap) {
            self.sign()
        } else {
            0
        };
        let taken = 2 + sign + self.hidden(gap);
        // Far down, a third of the room is still for the name.
        let kept = label.min(LEAST.max(room / 3));
        let guide = guide.min(room.saturating_sub(taken + kept));
        let left = room.saturating_sub(guide + taken);
        let faint = fg(theme::FAINT);
        let end = x + width.saturating_sub(1);
        let mut at = put(
            buffer,
            x,
            y,
            columns(guide),
            &ending(self.guide, guide),
            faint,
        );
        let folds = at;
        let hue = if self.mark == "─ " {
            faint
        } else {
            fg(theme::MAUVE)
        };
        at = put(buffer, at, y, 2.min(end.saturating_sub(at)), self.mark, hue);
        if let Some(what) = self.leads.filter(|_| sign > 0) {
            at = put(buffer, at, y, 2, &format!("{what} "), self.style);
        }
        let label = if self.run {
            fit(&self.label, left)
        } else {
            middle(&self.label, left)
        };
        at = put(buffer, at, y, columns(left), &label, self.style);
        for (nth, (text, style)) in self.hides.iter().enumerate() {
            at += if nth == 0 { 1 } else { columns(gap) };
            at = put(buffer, at, y, end.saturating_sub(at), text, *style);
        }
        folds
    }
}

/// The last `width` columns of the lines before a name, after the sign that says
/// some are missing.
fn ending(guide: &str, width: usize) -> String {
    let long = guide.chars().count();
    if long <= width {
        return guide.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let end = guide.chars().skip(long + 1 - width);
    std::iter::once('…').chain(end).collect()
}

/// `text` in `width` columns, without its middle when it is longer: its start and
/// its end tell it apart from the others. No character is cut in two, whatever
/// number of columns the terminal gives it.
fn middle(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    let clean: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    // Shorter, there is no room for both ends.
    if clean.width() <= width || width < 5 {
        return fit(&clean, width);
    }
    let end = (width - 1) * 2 / 5;
    let start = width - 1 - end;
    let within = |room: usize| {
        let mut used = 0;
        move |part: &&str| {
            used += part.width();
            used <= room
        }
    };
    let head: String = clean.graphemes(true).take_while(within(start)).collect();
    let tail: Vec<&str> = clean
        .graphemes(true)
        .rev()
        .take_while(within(end))
        .collect();
    let tail: String = tail.into_iter().rev().collect();
    format!("{head}…{tail}")
}

/// The sign of a row that folds.
fn mark(item: &Item) -> Option<&'static str> {
    item.fold.map(|folded| if folded { "▸ " } else { "▾ " })
}

/// What a fold hides: how many agents, else how many things its agent runs, and
/// how many of them wait or would like an opinion. A sign is with each number.
fn hides(app: &App, item: &Item) -> Vec<(String, Style)> {
    let mut parts = Vec::new();
    if item.hidden > 0 {
        parts.push((format!("+{}", item.hidden), fg(theme::DIM)));
    }
    if item.runs > 0 {
        parts.push((format!("▷{}", item.runs), fg(theme::BLUE)));
    }
    if item.waiting > 0 {
        let red = app.pulse(theme::RED.into(), 1_000);
        parts.push((format!("◉{}", item.waiting), bold(red)));
    }
    if item.opinions > 0 {
        parts.push((format!("◐{}", item.opinions), bold(theme::YELLOW)));
    }
    parts
}

/// The words of a row that is no agent.
fn heading(id: &str) -> &'static str {
    if let Some(section) = rows::heads(id) {
        return section.title();
    }
    // Nothing of a closed mission is listed: History has them (ADR 0082).
    "FORMER LEADS"
}

/// What a folded heading says of what it hides: it has the whole line. The mark of
/// an opinion is there only when nobody waits.
fn fold_words(item: &Item) -> String {
    if item.hidden == 0 {
        return String::new();
    }
    let agents = if item.hidden == 1 { "agent" } else { "agents" };
    let mut words = format!(" · {} {agents}", item.hidden);
    if item.waiting > 0 {
        words = format!("{words}, {}", Status::Waits(item.waiting).words());
    }
    let mark = if item.waiting > 0 { "" } else { "◐ " };
    match item.opinions {
        0 => words,
        1 => format!("{words}, {mark}1 opinion"),
        n => format!("{words}, {mark}{n} opinions"),
    }
}

/// What a click does on the rows drawn.
#[derive(Default)]
struct Clicks {
    rows: Vec<(Rect, String)>,
    folds: Vec<(Rect, Press)>,
}

/// Draws the title of each column.
fn titles(buffer: &mut Buffer, left: u16, y: u16, columns: &Columns) {
    let style = bold(theme::MAUVE);
    let mut x = left;
    put(
        buffer,
        x + 2,
        y,
        columns.name.saturating_sub(3),
        "NAME",
        style,
    );
    x += columns.name;
    put(
        buffer,
        x,
        y,
        columns.state.saturating_sub(1),
        "STATE",
        style,
    );
    x += columns.state;
    put(
        buffer,
        x,
        y,
        columns.since.saturating_sub(1),
        "SINCE",
        style,
    );
    x += columns.since;
    for (column, width) in &columns.more {
        put(buffer, x, y, width.saturating_sub(1), column.title(), style);
        x += width;
    }
}

/// Draws one agent, or its heading, on the line `y`.
fn row(
    app: &App,
    buffer: &mut Buffer,
    (inside, y): (Rect, u16),
    (line, item): (&Line, &Item),
    columns: &Columns,
    clicks: &mut Clicks,
) {
    let left = inside.x + 1;
    if Some(&item.id) == app.selected.as_ref() {
        put(buffer, inside.x, y, 1, "▌", bold(theme::LAVENDER));
    }
    let agent = app.agent(&item.id);
    let folds = if let (Some(agent), Some(name)) = (agent, Name::of(app, line)) {
        let folds = name.draw(buffer, left, y, columns.name);
        let status = app.status(agent);
        let gray = |style: Style| {
            if item.context {
                fg(theme::FAINT)
            } else {
                style
            }
        };
        let mut x = left + columns.name;
        // Since when its coordinator rests says nothing of the mission.
        let busy = app.at_work(agent).is_some();
        let shown = if busy { Status::Working } else { status };
        let hue = app.call_of(agent, status).unwrap_or_else(|| color(shown));
        let words = state(app, agent, columns.brief);
        let room = columns.state.saturating_sub(1);
        let end = put(buffer, x, y, room, &words, gray(fg(hue)));
        if app.opinion_of(agent).is_some() {
            let room = (x + room).saturating_sub(end + 1);
            put(buffer, end + 1, y, room, "◐", gray(bold(theme::YELLOW)));
        }
        x += columns.state;
        let room = columns.since.saturating_sub(1);
        if !busy {
            put(buffer, x, y, room, &since(app, agent), gray(fg(theme::DIM)));
        }
        x += columns.since;
        for (column, width) in &columns.more {
            let room = width.saturating_sub(1);
            let (text, style) = column.text(app, item, agent, room);
            put(buffer, x, y, room, &text, gray(style));
            if matches!(column, Column::Changes) {
                let known = app.changes_of(agent, room);
                super::counts::mark(buffer, Rect::new(x, y, room, 1), known.known());
            }
            x += width;
        }
        folds
    } else {
        // A heading has no other column.
        let selected = Some(&item.id) == app.selected.as_ref();
        let style = if selected {
            bold(theme::LAVENDER)
        } else {
            bold(theme::MAUVE)
        };
        let end = inside.right();
        let folds = put(buffer, left, y, end - left, &line.guide, fg(theme::FAINT));
        let sign = mark(item).unwrap_or("  ");
        let x = put(buffer, folds, y, end - folds, sign, fg(theme::MAUVE));
        let words = fold_words(item);
        let room = (end - x).saturating_sub(size(&words));
        let x = put(buffer, x, y, room, heading(&item.id), style);
        let style = if item.waiting > 0 {
            bold(app.pulse(theme::RED.into(), 1_000))
        } else if item.opinions > 0 {
            fg(theme::YELLOW)
        } else {
            fg(theme::DIM)
        };
        put(buffer, x, y, end - x, &words, style);
        folds
    };
    // The keys pass over a parent kept for who the filter shows; a click chooses it,
    // as in the tree. A heading is nobody then.
    if agent.is_some() || !item.context {
        let whole = Rect::new(inside.x, y, inside.width, 1);
        clicks.rows.push((whole, item.id.clone()));
    }
    if item.fold.is_some() {
        let sign = Rect::new(folds, y, 2, 1).intersection(inside);
        clicks.folds.push((sign, Press::Fold(item.id.clone())));
    }
}

/// What the name of something an agent runs leaves to say: its last line, else that
/// name whole when its column cut it, else what kind of thing it is when neither the
/// name nor the sign tells.
fn more_of(drone: &Drone, cut: bool) -> String {
    let last = drone.last.as_deref().map(plain);
    if let Some(last) = last.filter(|last| !last.is_empty()) {
        return last;
    }
    let name = plain(&launched::name(drone));
    let kind = plain(&drone.kind);
    match drone.source {
        _ if cut => name,
        DroneSource::Subagent if kind != name => kind,
        DroneSource::Program => "left on its own".to_owned(),
        _ => String::new(),
    }
}

/// Draws something an agent runs on the line `y`.
fn run(
    app: &App,
    buffer: &mut Buffer,
    (inside, y): (Rect, u16),
    line: &Line,
    (drone, nth): (&Drone, usize),
    columns: &Columns,
) {
    let left = inside.x + 1;
    let name = Name::of(app, line);
    let cut = name.is_some_and(|name| {
        name.draw(buffer, left, y, columns.name);
        name.whole() >= columns.name
    });
    let sign = subagent_mark(app, drone, nth);
    let (words, style) = run_state(drone, columns.brief);
    let mut x = left + columns.name;
    let room = columns.state.saturating_sub(1);
    put(buffer, x, y, room, &format!("{sign} {words}"), style);
    x += columns.state;
    let when = drone.ended_at.unwrap_or(drone.started_at);
    let room = columns.since.saturating_sub(1);
    put(buffer, x, y, room, &age(app.now - when), fg(theme::DIM));
    x += columns.since;
    if let Some((_, width)) = columns.more.first() {
        let words = more_of(drone, cut);
        put(buffer, x, y, width - 1, &words, fg(theme::DIM));
    }
}

/// The agents of the rows out of sight, on each side, those in a fold included.
fn out(app: &App, lines: &[Line], from: usize, to: usize) -> Out {
    let mut out = Out::default();
    for (at, line) in lines.iter().enumerate() {
        let side = if at < from {
            &mut out.above
        } else if at >= to {
            &mut out.below
        } else {
            continue;
        };
        let Shows::Row(item) = &line.shows else {
            continue;
        };
        side.agents += item.hidden;
        side.waits += item.waiting;
        side.opinions += item.opinions;
        if let Some(agent) = app.agent(&item.id).filter(|_| !item.context) {
            side.agents += 1;
            side.waits += usize::from(app.own_status(agent).waits_for_you());
            side.opinions += usize::from(app.opinion_of(agent).is_some());
        }
    }
    out
}

/// The order of the list and its key, on the lower edge of the frame, in the
/// first words that leave their room to the agents out of sight; returns the
/// columns taken.
fn order(app: &App, buffer: &mut Buffer, area: Rect, low: u16) -> (u16, Option<Rect>) {
    let words = match app.kept.sort {
        Sort::Urgency => ["most urgent first", "urgent"],
        Sort::Latest => ["latest first", "latest"],
        Sort::Name => ["by name", "name"],
    };
    let room = area.width.saturating_sub(4 + low);
    let fits = words.into_iter().find(|words| size(words) + 4 <= room);
    let Some(words) = fits else {
        return (0, None);
    };
    let (x, y) = (area.x + 2, area.bottom() - 1);
    // Under a window the key is not for the list.
    let key = if app.can_press(Do::Sort).is_ok() {
        " s "
    } else {
        " "
    };
    let end = put(buffer, x, y, 3, key, bold(theme::LAVENDER));
    let end = put(buffer, end, y, room, &format!("{words} "), fg(theme::DIM));
    (end - area.x, Some(Rect::new(x, y, end - x, 1)))
}

/// Every agent, under the one that leads it.
pub(super) fn all(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let frame = if app.zone == Zone::View {
        Frame::Focused
    } else {
        Frame::Plain
    };
    let count = app.urgent().len();
    let inside = boxed(buffer, area, &format!("LIST · {count}"), frame);
    if inside.height < 2 || inside.width < 10 {
        return;
    }
    let taught = if app.newcomer() && count > 0 {
        crate::teach::first_sessions(usize::from(inside.width.saturating_sub(4).min(90)))
    } else {
        Vec::new()
    };
    // The list keeps three rows at least; the lines take what is left.
    let under = u16::try_from(taught.len() + 1).unwrap_or(0);
    let teaches = !taught.is_empty() && inside.height >= under + 4;
    let height = inside.height - if teaches { under } else { 0 };
    let visible = usize::from(height - 1);
    let mut clicks = Clicks::default();
    let (from, drawn, sorts) = {
        let app = &*app;
        let lines = rows::lines(app);
        let columns = Columns::of(app, &lines, inside.width - 1);
        titles(buffer, inside.x + 1, inside.y, &columns);
        let from = app.first_line(&lines, visible);
        let shown = lines.iter().skip(from).take(visible);
        for (y, line) in (inside.y + 1..).zip(shown) {
            match &line.shows {
                Shows::Row(item) => {
                    row(
                        app,
                        buffer,
                        (inside, y),
                        (line, item),
                        &columns,
                        &mut clicks,
                    );
                }
                Shows::Run { of, drone, nth } => {
                    run(app, buffer, (inside, y), line, (drone, *nth), &columns);
                    let whole = Rect::new(inside.x, y, inside.width, 1);
                    clicks.rows.push((whole, (*of).to_owned()));
                }
            }
        }
        if lines.is_empty() && !app.filter.is_empty() {
            let top = inside.y + 1;
            let height = inside.bottom() - top;
            let rows = Rect {
                y: top,
                height,
                ..inside
            };
            nobody(app, buffer, rows);
        }
        let to = lines.len().min(from + visible);
        let out = out(app, &lines, from, to);
        let (left, sorts) = order(app, buffer, area, out.low());
        edges(buffer, area, left, 0, out);
        bare_edges(buffer, area, left, (from > 0, to < lines.len()), out);
        (from, to - from, sorts)
    };
    app.roll = Roll {
        top: from,
        room: visible,
    };
    app.hits.extend(clicks.rows);
    app.presses.extend(clicks.folds);
    let key = Press::Key(ratatui::crossterm::event::KeyCode::Char('s'));
    app.presses.extend(sorts.map(|area| (area, key)));
    if teaches {
        let width = inside.width.saturating_sub(2);
        let under = inside.y + 2 + u16::try_from(drawn).unwrap_or(0);
        for (y, line) in (under..inside.bottom()).zip(&taught) {
            put(buffer, inside.x + 2, y, width, line, fg(theme::DIM));
        }
    }
}

/// Says that lines are out of sight when none of them is an agent: they are never
/// left out in silence.
fn bare_edges(buffer: &mut Buffer, area: Rect, left: u16, more: (bool, bool), out: Out) {
    let style = bold(theme::LAVENDER);
    if more.0 && out.above.agents == 0 && area.width > 12 {
        put(buffer, area.right() - 5, area.y, 3, " ▴ ", style);
    }
    if more.1 && out.below.agents == 0 && area.width > left + 6 {
        put(
            buffer,
            area.x + left + 2,
            area.bottom() - 1,
            3,
            " ▾ ",
            style,
        );
    }
}

#[cfg(test)]
mod tests;
