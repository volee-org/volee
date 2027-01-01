//! « For you », drawn: the list on the left and the request on the right, or
//! the list on one line over the request when the window is small.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use unicode_width::UnicodeWidthStr;

use super::header::{self, many};
use super::items::{Item, Kind};
use super::outbox::{Way, seconds};
use super::request::{self, age_style, color_of, waited};
use super::spans::{Span, cut, fill, high_ground, lines, soft, span, width, write, write_right};
use crate::act::Mode;
use crate::app::{App, Status};
use crate::draw::put;
use crate::portrait::{self, Crop};
use crate::select::map;
use crate::theme::{self, bold, fg};

/// From this many columns on, the list is beside the request; and from this
/// many, it is as wide as it gets.
const BESIDE: u16 = 90;
const WIDE: u16 = 130;
/// Where the name starts in the list, past the portrait.
const NAME: u16 = 8;
/// The columns of a bird at work, on the empty screen.
const BIRD: u16 = 18;

/// The groups and the answered ones, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Waits,
    Nobodys,
    Opinions,
    Above,
    ToRead,
    Answered,
}

impl Group {
    fn of(kind: Kind) -> Self {
        match kind {
            Kind::ToRead => Self::ToRead,
            Kind::Unassigned => Self::Nobodys,
            Kind::Opinion => Self::Opinions,
            Kind::AsksAbove => Self::Above,
            _ => Self::Waits,
        }
    }

    fn title(self) -> (&'static str, Style) {
        match self {
            Self::Waits => ("TO ANSWER", bold(theme::RED)),
            Self::Nobodys => ("NOBODY DOES IT", bold(theme::YELLOW)),
            Self::Opinions => ("YOUR OPINION", bold(theme::YELLOW)),
            Self::Above => ("ANOTHER AGENT ANSWERS", bold(theme::DIM)),
            Self::ToRead => ("FINISHED", bold(theme::GREEN)),
            Self::Answered => ("ANSWERED", bold(theme::DIM)),
        }
    }
}

/// A request in the list, or an answer that was given.
struct Entry {
    line: String,
    session: String,
    name: String,
    group: Group,
    glyph: (&'static str, Color),
    under: (String, Style),
    /// For finished work, what stands in the place of `under`.
    work: Option<Work>,
    /// For finished work, what it is about: its title, with its agent under.
    subject: Option<String>,
    /// What an approval says of it: approved, or back and why.
    state: Option<Span>,
    right: Vec<Span>,
    on: bool,
    /// How much it is dimmed.
    dim: f32,
}

/// What the line of a finished work says under its name: the size of its
/// change, then the proof of its check (ADR 0079, 5.4).
struct Work {
    counts: crate::draw::Counts,
    files: String,
    proof: Option<Span>,
    /// The proof in one word, where the agreed words have no room.
    short: Option<Span>,
}

impl Work {
    fn of(app: &App, item: &Item) -> Option<Self> {
        let (counts, rest) = item.delta.as_ref()?;
        let (proof, short) = request::proof(app, item).unzip();
        Some(Self {
            counts: *counts,
            files: rest.split(" · ").next().unwrap_or_default().to_owned(),
            proof,
            short,
        })
    }

    /// In `room` columns: the files leave first, then the long words of the
    /// proof. The size and the proof stay.
    fn spans(&self, room: usize) -> Vec<Span> {
        let dim = fg(theme::DIM);
        let size = request::counts_spans(self.counts);
        let files = span(format!(" · {}", self.files), dim);
        let with = |files: Option<&Span>, proof: Option<&Span>| {
            let mut all = size.clone();
            all.extend(files.cloned());
            if let Some(proof) = proof {
                all.extend([span(" · ", dim), proof.clone()]);
            }
            all
        };
        let ways = [
            with(Some(&files), self.proof.as_ref()),
            with(None, self.proof.as_ref()),
            with(None, self.short.as_ref()),
        ];
        let fits = ways.iter().find(|spans| width(spans) <= room);
        fits.unwrap_or(&ways[2]).clone()
    }
}

/// Draws Messages in `area`: its two parts, then the one on screen.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let area = header::tabs(app, buffer, area);
    if app.talking() {
        let open = match &app.act.mode {
            Mode::Message { message, .. } => Some(message.clone()),
            _ => None,
        };
        match open {
            Some(message) => super::conversation::draw(app, buffer, area, &message),
            None => super::story::draw(app, buffer, area),
        }
        return;
    }
    app.arm();
    if area.height < 4 || area.width < 20 {
        return;
    }
    let entries = entries(app);
    if app.line_here().is_none() || app.inbox_item().is_none() && app.flown().is_none() {
        let quiet = held(app).len();
        let list = entries.len().min(3) * 2 + 2 + quiet * 2;
        let none = entries.is_empty() && quiet == 0;
        let list = u16::try_from(if none { 0 } else { list }).unwrap_or(0);
        let list = if area.height > list + 8 { list } else { 0 };
        let upper = Rect {
            height: area.height - list,
            ..area
        };
        nothing(app, buffer, upper);
        if list > 0 {
            let wide = area.width.min(60);
            let x = area.x + (area.width - wide) / 2;
            let under = Rect::new(x, upper.bottom(), wide, list);
            rows(app, buffer, under, &entries);
        }
        return;
    }
    if area.width < BESIDE {
        strip(app, buffer, Rect { height: 1, ..area }, &entries);
        let under = Rect {
            y: area.y + 2,
            height: area.height - 2,
            ..area
        };
        request::draw(app, buffer, under);
        return;
    }
    // To review titles each work by its subject, with its agent, its size
    // and the proof of its check under it: it takes more room where there is.
    let review = app.drawn(crate::drawer::Drawer::ToReview);
    let left = match area.width {
        width if width >= WIDE + 20 && review => 58,
        width if width >= WIDE => 44,
        _ => 34,
    };
    let list = Rect {
        width: left,
        ..area
    };
    map::bare(list);
    rows(app, buffer, list, &entries);
    for y in area.top()..area.bottom() {
        put(buffer, area.x + left + 1, y, 1, "│", fg(theme::FAINT));
    }
    let right = Rect {
        x: area.x + left + 3,
        width: area.width - left - 3,
        ..area
    };
    request::draw(app, buffer, right);
}

/// The lines of the list, then the last answers.
fn entries(app: &App) -> Vec<Entry> {
    let here = app.line_here().map(str::to_owned);
    let flown = app.flown().map(|given| given.id.clone());
    let items = app
        .requests()
        .into_iter()
        .filter_map(|line| app.item(&line));
    let entry = |item: Item| {
        let (glyph, color, _) = item.kind.look();
        let on = flown.is_none() && Some(&item.line) == here.as_ref();
        // A finished work is titled by what it is about: its agent comes under.
        let by_subject = item.kind == Kind::ToRead && app.has_parts(&item.session);
        // Why it is there: the request beside says what can be done.
        let under = if item.there.is_empty() {
            item.title.clone()
        } else {
            item.there.clone()
        };
        Entry {
            right: vec![span(waited(app, &item), age_style(app, &item))],
            group: Group::of(item.kind),
            glyph: (glyph, color),
            work: Work::of(app, &item).filter(|_| item.kind == Kind::ToRead),
            subject: by_subject.then(|| item.title.clone()),
            state: super::summary::state(app, &item.session).filter(|_| by_subject),
            under: (under, soft()),
            on,
            dim: 0.0,
            line: item.line,
            session: item.session,
            name: item.name,
        }
    };
    let mut all: Vec<Entry> = items.map(entry).collect();
    for given in app.inbox.out.last() {
        let green = theme::GREEN.into();
        let (glyph, right) = match given.way {
            Way::Waits(due) => {
                let left = format!("{} s", seconds(due - app.now));
                let yellow = theme::YELLOW.into();
                (("◷", yellow), span(left, bold(theme::YELLOW)))
            }
            Way::Left => (("◷", theme::YELLOW.into()), span("◷", fg(theme::YELLOW))),
            Way::Arrived(_) => (("✓", green), span("✓", bold(theme::GREEN))),
            Way::Aside(_) => (("·", theme::DIM.into()), span("aside", fg(theme::DIM))),
        };
        let words = if matches!(given.way, Way::Aside(_)) {
            "set aside, nothing was sent".to_owned()
        } else {
            given.words.clone()
        };
        all.push(Entry {
            line: given.line.clone(),
            session: given.session.clone(),
            name: given.name.clone(),
            group: Group::Answered,
            glyph,
            work: None,
            subject: None,
            state: None,
            under: (words, fg(theme::DIM)),
            right: vec![right],
            on: flown.as_ref() == Some(&given.id),
            dim: 0.45,
        });
    }
    all
}

/// What the heading of finished work says beside its count: nothing there is a
/// question.
const NOBODY_WAITS: &str = "nobody waits for an answer";

/// The reports volee holds (ADR 0079, 5.3), one quiet line for each agent they
/// are for: why, and the key that sends them now. They ask the person nothing,
/// and are counted nowhere.
fn held(app: &App) -> Vec<String> {
    let key = crate::leader::sequence(crate::leader::Act::SendReports);
    let agents = app.snapshot.agents.iter();
    agents
        .filter_map(|agent| {
            let report = agent.report.as_ref()?;
            let held = report.held?;
            Some(format!(
                "⏸ {} for {} held: {} · {key} on it sends now",
                many(report.waiting.max(1), "report", "reports"),
                App::name(agent),
                held.words(app.now),
            ))
        })
        .collect()
}

/// A line of the list.
enum Row {
    Blank,
    Title(Group, usize),
    /// Words under a heading, where they have no room beside it.
    Note(&'static str),
    /// A line that says something and asks nothing.
    Quiet(String),
    /// An entry, and which of its two lines.
    Of(usize, u16),
}

/// The list in `area`, scrolled so that the current one is whole in it.
fn rows(app: &mut App, buffer: &mut Buffer, area: Rect, entries: &[Entry]) {
    let height = usize::from(area.height);
    // An empty line between two of them when all of them have one.
    let airy = entries.len() * 3 + 8 <= height;
    let mut all: Vec<Row> = Vec::new();
    let mut group = None;
    for (at, entry) in entries.iter().enumerate() {
        if group != Some(entry.group) {
            if group.is_some() && !matches!(all.last(), Some(Row::Blank)) {
                all.push(Row::Blank);
            }
            group = Some(entry.group);
            let many = entries.iter().filter(|e| e.group == entry.group).count();
            all.push(Row::Title(entry.group, many));
            let beside = format!("FINISHED · {many} · {NOBODY_WAITS}").width() + 1;
            if entry.group == Group::ToRead && beside > usize::from(area.width) {
                all.push(Row::Note(NOBODY_WAITS));
            }
        }
        all.extend([Row::Of(at, 0), Row::Of(at, 1)]);
        if entry.state.is_some() {
            all.push(Row::Of(at, 2));
        }
        if airy {
            all.push(Row::Blank);
        }
    }
    let quiet = held(app);
    if !quiet.is_empty() && !matches!(all.last(), Some(Row::Blank) | None) {
        all.push(Row::Blank);
    }
    let room = usize::from(area.width.saturating_sub(1));
    for words in &quiet {
        all.extend(lines(words, room).into_iter().map(Row::Quiet));
    }
    let on = |row: &Row| matches!(row, Row::Of(at, _) if entries[*at].on);
    let last = all.iter().rposition(on).unwrap_or(0);
    let skip = (last + 1).saturating_sub(height);
    let hidden = all.len() > skip + height;
    for (at, row) in all.iter().skip(skip).take(height).enumerate() {
        let y = area.y + u16::try_from(at).unwrap_or(0);
        // What is below is said on the last line.
        if hidden && at + 1 == height && !on(row) {
            let below = all[skip + at..].iter();
            let below = below.filter(|row| matches!(row, Row::Of(_, 0))).count();
            if below > 0 {
                let words = format!("↓ {below} more");
                put(
                    buffer,
                    area.x + 1,
                    y,
                    area.width - 1,
                    &words,
                    fg(theme::DIM),
                );
                continue;
            }
        }
        match row {
            Row::Blank => {}
            Row::Title(group, many) => {
                let (title, style) = group.title();
                let words = if *group == Group::Answered {
                    title.to_owned()
                } else {
                    format!("{title} · {many}")
                };
                let x = put(buffer, area.x + 1, y, area.width - 1, &words, style);
                let beside = format!(" · {NOBODY_WAITS}");
                let wide = u16::try_from(beside.width()).unwrap_or(u16::MAX);
                if *group == Group::ToRead && x.saturating_add(wide) < area.right() {
                    put(buffer, x, y, area.right() - x, &beside, fg(theme::DIM));
                }
            }
            Row::Note(words) => {
                put(buffer, area.x + 1, y, area.width - 1, words, fg(theme::DIM));
            }
            Row::Quiet(words) => {
                put(buffer, area.x + 1, y, area.width - 1, words, fg(theme::DIM));
            }
            Row::Of(at, part) => {
                let line = Rect::new(area.x, y, area.width, 1);
                entry(app, buffer, line, &entries[*at], *part);
            }
        }
    }
}

fn entry(app: &mut App, buffer: &mut Buffer, area: Rect, entry: &Entry, part: u16) {
    if entry.on {
        fill(buffer, area, high_ground());
        put(buffer, area.x, area.y, 1, "▌", bold(theme::LAVENDER));
    }
    let at = (area.x + 2, area.y);
    portrait::line(app, buffer, at, &entry.session, Crop::Head, part, entry.dim);
    let x = area.x + NAME;
    let end = area.right();
    if part == 0 {
        let from = write_right(buffer, end - 1, area.y, &entry.right);
        let room = usize::from(from.saturating_sub(x + 3));
        let color = color_of(app, &entry.session);
        let style = if entry.on { bold(color) } else { fg(color) };
        let (glyph, tint) = entry.glyph;
        let title = entry.subject.as_deref().unwrap_or(&entry.name);
        let spans = [
            span(format!("{glyph} "), fg(tint)),
            span(cut(title, room), style),
        ];
        write(buffer, x, area.y, from, &spans);
    } else {
        let room = usize::from(end.saturating_sub(x + 1));
        if let Some(state) = entry.state.as_ref().filter(|_| part == 2) {
            write(
                buffer,
                x,
                area.y,
                end,
                &[span(cut(&state.0, room), state.1)],
            );
        } else if let Some(work) = &entry.work {
            // Its agent, small, then the size and the proof in what is left.
            let mut spans = Vec::new();
            if entry.subject.is_some() {
                let name = cut(&entry.name, room.min(18));
                spans.push(span(format!("{name} · "), fg(theme::DIM)));
            }
            let left = room.saturating_sub(width(&spans));
            spans.extend(work.spans(left));
            // The size and the proof before the name, where all do not fit:
            // the name is beside, over the three parts.
            if width(&spans) > room {
                spans = work.spans(room);
            }
            write(buffer, x, area.y, end, &spans);
        } else {
            let (words, style) = &entry.under;
            write(buffer, x, area.y, end, &[span(cut(words, room), *style)]);
        }
    }
    if entry.group != Group::Answered {
        app.hits.push((area, entry.line.clone()));
    }
}

/// The list over a conversation, on one line.
pub(crate) fn line_of_the_list(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let lines = app.asks_lines();
    let mut entries = entries(app);
    entries.retain(|entry| entry.on || lines.contains(&entry.line));
    strip(app, buffer, area, &entries);
}

/// The list on one line: a mark each, and the name of the one on screen.
fn strip(app: &mut App, buffer: &mut Buffer, area: Rect, entries: &[Entry]) {
    let on = entries.iter().position(|entry| entry.on).unwrap_or(0);
    let several = app.lines_here().len() > 1;
    // In To review the arrows go to the next work: `n` goes to who waits.
    let next = if app.drawn(crate::drawer::Drawer::ToReview) {
        "↓"
    } else {
        "n"
    };
    let key = [
        span(next, bold(theme::LAVENDER)),
        span(" next", fg(theme::DIM)),
    ];
    let end = if several {
        write_right(buffer, area.right(), area.y, &key).saturating_sub(2)
    } else {
        area.right()
    };
    let wide = |entry: &Entry| {
        let mut spans = vec![span(entry.glyph.0, fg(entry.glyph.1))];
        if entry.on {
            let color = color_of(app, &entry.session);
            let room = usize::from(area.width) / 3;
            spans.push(span(format!(" {}", cut(&entry.name, room)), bold(color)));
        }
        spans
    };
    let all: Vec<Vec<Span>> = entries.iter().map(wide).collect();
    let columns = |spans: &Vec<Span>| u16::try_from(width(spans) + 3).unwrap_or(u16::MAX);
    // Those before the current one go first when all do not fit.
    let room = end.saturating_sub(area.x + 2);
    let mut from = 0;
    while from < on && all[from..=on].iter().map(columns).sum::<u16>() > room {
        from += 1;
    }
    let mut x = area.x;
    if from > 0 {
        x = put(buffer, x, area.y, 2, "… ", fg(theme::DIM));
    }
    for (at, spans) in all.iter().enumerate().skip(from) {
        let cell = Rect::new(x, area.y, columns(spans) - 1, 1);
        if cell.right() + 2 > end {
            put(buffer, x, area.y, end - x, "…", fg(theme::DIM));
            break;
        }
        if at == on {
            fill(buffer, cell, high_ground());
        }
        write(buffer, x + 1, area.y, cell.right(), spans);
        if entries[at].group != Group::Answered {
            app.hits.push((cell, entries[at].line.clone()));
        }
        x = cell.right() + 1;
    }
}

/// Nobody waits for the person, and nothing is to read.
fn nothing(app: &App, buffer: &mut Buffer, area: Rect) {
    map::bare(area);
    let working: Vec<(String, String)> = app
        .snapshot
        .agents
        .iter()
        .filter(|agent| app.own_status(agent) == Status::Working)
        .map(|agent| (agent.session_id.clone(), App::name(agent)))
        .collect();
    let answered = app.inbox.out.last().next().is_some();
    let review = app.drawn(crate::drawer::Drawer::ToReview);
    let title = if review {
        "Nothing is to review."
    } else if answered {
        "You have answered everything."
    } else {
        "Nobody waits for you."
    };
    let under = match working.len() {
        0 => "No agent works now.".to_owned(),
        n => format!("{}.", many(n, "agent works", "agents work")),
    };
    let sounds = if review {
        "Finished work comes here, one line each: it holds nobody up."
    } else {
        "You can look away: this window fills when an agent needs you."
    };
    let words = [
        (title, bold(theme::GREEN)),
        (under.as_str(), fg(theme::TEXT)),
        (sounds, soft()),
    ];
    let birds = area.height > 11 && !working.is_empty();
    let columns = usize::from(area.width);
    let texts: Vec<(String, Style)> = words
        .into_iter()
        .flat_map(|(text, style)| {
            let lines = lines(text, columns.saturating_sub(2)).into_iter();
            lines.map(move |line| (line, style))
        })
        .collect();
    let rows = u16::try_from(texts.len()).unwrap_or(0) + if birds { 6 } else { 0 };
    let mut y = area.y + area.height.saturating_sub(rows) / 2;
    let middle = |wide: usize| {
        let wide = u16::try_from(wide).unwrap_or(area.width).min(area.width);
        area.x + (area.width - wide) / 2
    };
    if birds {
        let fit = usize::from(area.width / BIRD).max(1);
        let shown = working.len().min(fit);
        let start = middle(shown * usize::from(BIRD));
        for (at, (session, name)) in working.iter().take(shown).enumerate() {
            let x = start + u16::try_from(at).unwrap_or(0) * BIRD;
            let wide = Crop::Bust.size().0;
            let on = (x + (BIRD - wide) / 2, y);
            portrait::draw(app, buffer, on, session, Crop::Bust, 0.0);
            let name = cut(name, usize::from(BIRD) - 2);
            let used = u16::try_from(name.width()).unwrap_or(0);
            let from = x + (BIRD.saturating_sub(used)) / 2;
            put(buffer, from, y + 4, BIRD, &name, fg(color_of(app, session)));
        }
        y += 6;
    }
    for (line, style) in texts {
        if y >= area.bottom() {
            return;
        }
        let x = middle(line.width());
        put(buffer, x, y, area.right() - x, &line, style);
        y += 1;
    }
}
