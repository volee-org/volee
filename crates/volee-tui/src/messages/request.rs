//! One request, whole: who asks, what is asked, every answer, and what `Enter`
//! does now. Drawn the same on « For you » and over a conversation.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use unicode_width::UnicodeWidthStr;

use super::answer::READ_MS;
use super::effect::Level;
use super::items::{Chosen, Go, Item, Kind};
use super::outbox::{Given, UNDO_MS, Way, seconds};
use super::spans::{
    Line, Span, cut, fill, high_ground, lines, low_ground, soft, span, width, write, write_right,
};
use super::{Click, header::many};
use crate::act::Mode;
use crate::act::draw::wrapped;
use crate::app::App;
use crate::draw::{age, place_of, put, role_in};
use crate::markdown;
use crate::portrait::{self, Crop};
use crate::select::map;
use crate::theme::{self, badge, bold, fg, mix};

/// What the agent said last is beside its request from this width on.
const BESIDE: u16 = 96;
/// The columns it has there.
const CONTEXT: u16 = 36;
/// What waits for longer than this is said in orange.
const OLD_MS: i64 = 3_600_000;
/// The lines of an answer being written that are shown at once.
const WRITTEN: usize = 8;

/// How much room a request takes, from tight to airy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Room {
    /// Its name on one line, and no empty line.
    Tight,
    /// A small portrait.
    Close,
    Wide,
    /// An empty line between two answers, and what each one does.
    Airy,
}

const ROOMS: [Room; 4] = [Room::Airy, Room::Wide, Room::Close, Room::Tight];

impl Kind {
    /// Its mark, its color and what the agent did.
    pub(super) fn look(self) -> (&'static str, Color, &'static str) {
        let red = theme::RED.into();
        match self {
            Self::Question => ("◉", red, "asks you a question"),
            Self::Lapsed => ("◉", red, "asked you a question, still open"),
            Self::Permission => ("◉", red, "asks you a permission"),
            Self::Elsewhere => ("◉", red, "asks in its own terminal"),
            Self::InWords { declared: true } => ("◉", red, "waits for you"),
            Self::InWords { declared: false } => ("◉", red, "seems to wait for you"),
            Self::Interrupted => ("◉", red, "was interrupted"),
            Self::AsksAbove => ("◉", theme::YELLOW.into(), "asked the agent above it"),
            Self::Failed => ("◉", red, "stopped"),
            Self::Unstarted => ("◉", red, "did not start yet"),
            Self::ToRead => ("✓", theme::GREEN.into(), "has finished"),
            Self::Unassigned => ("◌", theme::YELLOW.into(), "has an action nobody does"),
            Self::Beside => (
                "◉",
                theme::PEACH.into(),
                "launched a mission that waits for you",
            ),
            Self::Opinion => ("◐", theme::YELLOW.into(), "asks your opinion, and goes on"),
        }
    }
}

pub(super) fn waited(app: &App, item: &Item) -> String {
    item.since.map(|at| age(app.now - at)).unwrap_or_default()
}

pub(super) fn age_style(app: &App, item: &Item) -> Style {
    let old = item.waits() && item.since.is_some_and(|at| app.now - at > OLD_MS);
    fg(if old { theme::PEACH } else { theme::DIM })
}

pub(super) fn color_of(app: &App, session: &str) -> Color {
    app.agent(session)
        .map_or_else(|| theme::TEXT.into(), |agent| app.color_of(agent))
}

/// Draws what is in front of the person in `area`; `false` when nothing is.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect) -> bool {
    app.inbox.long = false;
    app.inbox.covered = false;
    app.inbox.context_drawn = false;
    if let Some(given) = app.flown().cloned() {
        answered(app, buffer, area, &given);
        return true;
    }
    let Some(item) = app.inbox_item() else {
        return false;
    };
    let said = app.context_of(&item).filter(|_| app.asks.is_none());
    let beside = area.width >= BESIDE;
    let shown = app.inbox.context.unwrap_or(beside);
    let Some(said) = said.filter(|_| shown) else {
        request(app, buffer, area, &item);
        return true;
    };
    app.inbox.context_drawn = true;
    if !beside {
        app.inbox.covered = true;
        let title = format!("The context of {}", item.name);
        put(
            buffer,
            area.x,
            area.y,
            area.width,
            &title,
            bold(theme::TEXT),
        );
        let back = [
            span("c", bold(theme::LAVENDER)),
            span(" back to the request", fg(theme::DIM)),
        ];
        let used = u16::try_from(title.width() + width(&back) + 2).unwrap_or(u16::MAX);
        if used <= area.width {
            write_right(buffer, area.right(), area.y, &back);
        }
        let under = Rect {
            y: area.y + 2,
            height: area.height.saturating_sub(2),
            ..area
        };
        context(app, buffer, under, &item, &said);
        return true;
    }
    let left = Rect {
        width: area.width - CONTEXT - 3,
        ..area
    };
    let right = Rect {
        x: area.right() - CONTEXT,
        width: CONTEXT,
        ..area
    };
    for y in area.top()..area.bottom() {
        put(buffer, right.x - 2, y, 1, "│", fg(theme::FAINT));
    }
    request(app, buffer, left, &item);
    context(app, buffer, right, &item, &said);
    true
}

/// The lines that what is in front of the person takes on `width` columns, when
/// it has all the room it wants.
pub(crate) fn rows(app: &App, width: u16) -> Option<u16> {
    let columns = usize::from(width.max(12));
    let many = if let Some(given) = app.flown() {
        lines(&given.words, columns).len() + 13
    } else {
        let item = app.inbox_item()?;
        whole(app, &item, columns, Room::Wide).len() + enter(app, &item, columns).len() + 1
    };
    Some(u16::try_from(many).unwrap_or(u16::MAX))
}

/// What the agent said last, as it said it, and its work.
fn context(app: &App, buffer: &mut Buffer, area: Rect, item: &Item, said: &str) {
    map::bare(area);
    let columns = usize::from(area.width);
    let mut all: Vec<Line> = vec![title("ITS LAST MESSAGE"), Line::default()];
    for row in markdown::page(said, columns, soft()).rows {
        all.push(Line::of(row.spans()));
    }
    let agent = app.agent(&item.session);
    let work = agent.and_then(|agent| agent.changes);
    let mut under: Vec<Line> = Vec::new();
    if let Some(work) = work.filter(|work| work.files > 0 || work.ahead > 0) {
        under.push(Line::default());
        under.push(title("ITS WORK"));
        let mut size: Vec<Span> = counts_spans(crate::draw::Counts::of(&work));
        size.push(span(
            format!(" · {}", many(work.files as usize, "file", "files")),
            fg(theme::DIM),
        ));
        under.push(Line::of(size));
    }
    let height = usize::from(area.height);
    let room = height.saturating_sub(under.len() + 1);
    if all.len() > room {
        all.truncate(room.saturating_sub(1));
        all.push(Line::of(vec![
            span("…  ", fg(theme::DIM)),
            span("o", bold(theme::LAVENDER)),
            span(" shows the rest", fg(theme::DIM)),
        ]));
    }
    all.append(&mut under);
    for (row, line) in all.iter().take(height).enumerate() {
        let y = area.y + u16::try_from(row).unwrap_or(0);
        write(buffer, area.x, y, area.right(), &line.spans);
    }
}

fn title(words: &str) -> Line {
    Line::of(vec![span(words, bold(theme::MAUVE))])
}

/// Under that many rows, a finished work keeps them all for its three parts.
const SMALL: u16 = 30;

/// The request in `area`: as airy as it can be, else scrolled, with what `Enter`
/// does always under it.
fn request(app: &mut App, buffer: &mut Buffer, area: Rect, item: &Item) {
    map::bare(area);
    if area.height < 3 || area.width < 12 {
        return;
    }
    let columns = usize::from(area.width);
    let mut enter = enter(app, item, columns);
    // On a small screen the three parts of a finished work come before the
    // sentence on where a change is read: the line of keys says it.
    if area.height < SMALL && item.kind == Kind::ToRead && app.has_parts(&item.session) {
        enter.clear();
    }
    let foot = u16::try_from(enter.len()).unwrap_or(1).min(area.height - 1);
    let body = Rect {
        height: area.height - foot,
        ..area
    };
    let height = usize::from(body.height);
    let mut all = Vec::new();
    for room in ROOMS {
        all = whole(app, item, columns, room);
        // An empty line before what `Enter` does, but when it is tight.
        let gap = usize::from(room != Room::Tight);
        if all.len() + gap <= height {
            break;
        }
    }
    let long = all.len() > height;
    let height = if long { height - 1 } else { height };
    app.inbox.long = long;
    let last = all.len().saturating_sub(height);
    let mut skip = app.inbox.scroll.min(last);
    if std::mem::take(&mut app.inbox.follow) {
        let chosen = if item.own {
            item.choices.len()
        } else {
            item.at.unwrap_or(0)
        };
        let on = |line: &Line| line.choice == Some(chosen);
        if let Some(first) = all.iter().position(on) {
            let end = all.iter().rposition(on).unwrap_or(first) + 1;
            skip = skip.max(end.saturating_sub(height)).min(first);
        }
    }
    app.inbox.scroll = skip;
    let parts: std::collections::BTreeSet<usize> = all.iter().filter_map(|l| l.part).collect();
    for (row, line) in all.iter().skip(skip).take(height).enumerate() {
        let y = body.y + u16::try_from(row).unwrap_or(0);
        app.inbox.seen.extend(line.part);
        draw_line(app, buffer, Rect::new(body.x, y, body.width, 1), line, item);
    }
    // Its end was on screen, and what is above it was read on the way.
    if parts.is_subset(&app.inbox.seen) {
        app.inbox.read = true;
    }
    if long {
        let y = body.bottom() - 1;
        let more = all.len().saturating_sub(skip + height);
        let words = if more > 0 {
            format!("↓ {}   ", many(more, "more line", "more lines"))
        } else {
            "↑ the beginning is above   ".to_owned()
        };
        let line = [
            span(words, bold(theme::YELLOW)),
            span("ctrl-d", bold(theme::LAVENDER)),
            span(" ", soft()),
            span("ctrl-u", bold(theme::LAVENDER)),
        ];
        write(buffer, body.x, y, body.right(), &line);
    }
    for (row, line) in enter.iter().take(usize::from(foot)).enumerate() {
        let y = body.bottom() + u16::try_from(row).unwrap_or(0);
        draw_line(app, buffer, Rect::new(body.x, y, body.width, 1), line, item);
    }
}

fn draw_line(app: &mut App, buffer: &mut Buffer, at: Rect, line: &Line, item: &Item) {
    if let Some(ground) = line.ground {
        fill(buffer, at, ground);
    }
    write(buffer, at.x + line.indent, at.y, at.right(), &line.spans);
    if !line.right.is_empty() {
        write_right(buffer, at.right(), at.y, &line.right);
    }
    if let Some((crop, part)) = line.face {
        portrait::line(app, buffer, (at.x, at.y), &item.session, crop, part, 0.0);
    }
    if let Some(click) = &line.click {
        app.inbox.hits.push((at, click.clone()));
    }
}

/// What the agent is, with its mission.
fn role_of(app: &App, session: &str) -> String {
    match app.agent(session) {
        Some(agent) => {
            let role = role_in(app, agent);
            let mission = agent.mission.as_ref().filter(|_| role != "mission");
            match mission {
                Some(name) => format!("{role} of {}", app.mission_called(name)),
                None => format!("{role} · {}", place_of(agent)),
            }
        }
        None if session.is_empty() => "in a terminal".to_owned(),
        None => "not in the list".to_owned(),
    }
}

/// The proof of the check of finished work (ADR 0079, 5.4): its agreed words,
/// and one word for where they have no room. Nothing while the daemon says
/// nothing of it. Green only for what the check passed on, red for a check
/// that failed.
pub(super) fn proof(app: &App, item: &Item) -> Option<(Span, Span)> {
    let agent = app.agent(&item.session)?;
    let proof = agent.proof.as_ref().filter(|_| item.kind == Kind::ToRead)?;
    let style = fg(crate::act::draw::proof_color(&proof.key));
    // "unknown" alone would read as an unknown work: the review window says
    // the same.
    let (word, short) = match proof.word() {
        "unknown" => ("not checked", "not checked"),
        word => (word, proof.short()),
    };
    // Its sign first, as in the review window: a colour alone says nothing.
    let sign = match proof.key.as_str() {
        "tested" => "✓",
        "failed" => "✗",
        "changed" => "≠",
        _ => "○",
    };
    Some((
        span(format!("{sign} {word}"), style),
        span(format!("{sign} {short}"), style),
    ))
}

/// What a work added and removed, in their colors, on the ground of Messages.
pub(super) fn counts_spans(counts: crate::draw::Counts) -> Vec<Span> {
    counts.spans(fg(theme::DIM), Color::Reset).into()
}

/// How much changed, or that the agent's terminal asks as well (ADRs 0010 and
/// 0027), in `room` columns. Near the end, how long volee still holds it. A
/// question held by hooks written before 0.20 has no dialog: the card does not
/// tell it apart.
fn beside_state(app: &App, item: &Item, room: usize) -> Vec<Span> {
    if let Some((counts, rest)) = &item.delta {
        let mut spans = counts_spans(*counts);
        spans.push(span(format!(" · {rest}"), fg(theme::DIM)));
        // The proof of the check, in its agreed words where they fit.
        if let Some((proof, short)) = proof(app, item) {
            let left = room.saturating_sub(width(&spans) + 3);
            let said = if width(std::slice::from_ref(&proof)) <= left {
                proof
            } else {
                short
            };
            spans.extend([span(" · ", fg(theme::DIM)), said]);
        }
        return spans;
    }
    let Some(ends) = item.ends else {
        return Vec::new();
    };
    let left = (ends - app.now).max(0) / 1_000;
    let words = if left < 60 {
        [
            format!("volee lets go of it in {left} s"),
            format!("{left} s left"),
        ]
    } else {
        [
            "its terminal asks too: the first answer wins".to_owned(),
            "its terminal asks too".to_owned(),
        ]
    };
    let fits = words.into_iter().find(|words| words.width() <= room);
    let said = fits.map(|words| span(words, fg(theme::PEACH)));
    said.into_iter().collect()
}

/// Lines beside a portrait, which starts on the first one.
fn beside_face(crop: Crop, texts: Vec<Vec<Span>>) -> Vec<Line> {
    let (columns, rows) = crop.size();
    let many = texts.len().max(usize::from(rows));
    let mut texts = texts.into_iter();
    (0..many)
        .map(|row| {
            let part = u16::try_from(row).unwrap_or(u16::MAX);
            Line {
                indent: columns + 2,
                face: (part < rows).then_some((crop, part)),
                ..Line::of(texts.next().unwrap_or_default())
            }
        })
        .collect()
}

/// Who asks, what it is, since when and for how long.
fn head(app: &App, item: &Item, width: usize, room: Room) -> Vec<Line> {
    let color = color_of(app, &item.session);
    let (glyph, tint, what) = item.kind.look();
    let since = waited(app, item);
    let mut state = vec![span(format!("{glyph} {what}"), bold(tint))];
    if !since.is_empty() {
        state.push(span(format!(" · {since}"), age_style(app, item)));
    }
    let name = |room: usize| span(cut(&item.name, room), bold(color));
    if room == Room::Tight {
        let left = width.saturating_sub(self::width(&state) + 3);
        let mut line = vec![name(left), span("   ", soft())];
        line.extend(state);
        let used = self::width(&line);
        // The size of a finished work and the proof of its check are said
        // whole: "tested" alone does not say on what. Where they do not fit
        // beside its state they take a line of their own.
        let whole = beside_state(app, item, width);
        let alone = item.kind == Kind::ToRead && used + self::width(&whole) + 2 > width;
        if alone && !whole.is_empty() && self::width(&whole) <= width {
            return vec![Line::of(line), Line::of(whole)];
        }
        let side = beside_state(app, item, width.saturating_sub(used + 2));
        let right = if used + self::width(&side) + 2 <= width {
            side
        } else {
            Vec::new()
        };
        return vec![Line {
            right,
            ..Line::of(line)
        }];
    }
    let crop = if room == Room::Close {
        Crop::Head
    } else {
        Crop::Bust
    };
    let inner = width.saturating_sub(usize::from(crop.size().0) + 2);
    let mut first = vec![name(inner)];
    let role = format!(" · {}", role_of(app, &item.session));
    if self::width(&first) + role.width() <= inner {
        first.push(span(role, fg(theme::DIM)));
    }
    let taken = if crop == Crop::Bust {
        0
    } else {
        self::width(&state) + 3
    };
    let side = beside_state(app, item, inner.saturating_sub(taken));
    let mut texts = vec![first, state];
    if !side.is_empty() {
        if crop == Crop::Bust {
            texts.push(side);
        } else if self::width(&texts[1]) + self::width(&side) + 3 <= inner {
            texts[1].push(span("   ", soft()));
            texts[1].extend(side);
        }
    }
    beside_face(crop, texts)
}

/// All of it but what `Enter` does, from top to bottom.
fn whole(app: &App, item: &Item, width: usize, room: Room) -> Vec<Line> {
    let mut out = head(app, item, width, room);
    let airy = room >= Room::Wide;
    let blank = |out: &mut Vec<Line>, when: bool| {
        if when {
            out.push(Line::default());
        }
    };
    if item.tabs.len() > 1 {
        blank(&mut out, airy);
        tabs(item, width, &mut out);
    }
    blank(&mut out, room >= Room::Close);
    // A finished work: what it is, in three parts, or its whole request.
    if app.inbox.whole && item.kind == Kind::ToRead && app.has_parts(&item.session) {
        out.extend(super::summary::whole_request(app, item, width));
        return out;
    }
    if let Some(parts) = super::summary::parts(app, item, width) {
        out.extend(parts);
        return out;
    }
    // The parts of the text: all of them are on screen before an answer leaves.
    let mut part = 0;
    let mut read = |out: &mut Vec<Line>, line: Line| {
        out.push(Line {
            part: Some(part),
            ..line
        });
        part += 1;
    };
    // Over a conversation, the window has that question for a title.
    if item.kind != Kind::Beside || app.asks.is_none() {
        for row in markdown::page(&item.ask, width, bold(theme::TEXT)).rows {
            read(&mut out, Line::of(row.spans()));
        }
        blank(&mut out, airy && !item.facts.is_empty());
    }
    for line in facts(item, width) {
        read(&mut out, line);
    }
    if item.recap() {
        recap(item, width, airy, &mut out);
        return out;
    }
    if let Some(command) = &item.command {
        blank(&mut out, airy);
        // Its own indentation says something.
        let mut written = Vec::new();
        let strong = bold(theme::YELLOW);
        wrapped(&mut written, command, width.saturating_sub(4), strong);
        for (at, (line, style)) in written.into_iter().enumerate() {
            let mark = if at == 0 { " $ " } else { "   " };
            read(
                &mut out,
                Line {
                    ground: Some(low_ground()),
                    ..Line::of(vec![span(mark, fg(theme::DIM)), span(line, style)])
                },
            );
        }
    }
    if !item.why.is_empty() {
        blank(&mut out, airy);
        for row in markdown::page(&item.why, width, soft()).rows {
            read(&mut out, Line::of(row.spans()));
        }
    }
    if let Some(effect) = &item.effect {
        let color: Color = match effect.level {
            Level::Low => theme::GREEN.into(),
            Level::Medium => theme::PEACH.into(),
            Level::High => theme::RED.into(),
        };
        blank(&mut out, airy);
        for line in lines(&effect.words, width) {
            read(&mut out, Line::of(vec![span(line, fg(color))]));
        }
    }
    if let Some(look) = &item.look {
        blank(&mut out, airy);
        let under = Style::default().underlined();
        for (at, line) in lines(look, width.saturating_sub(3)).into_iter().enumerate() {
            let key = if at == 0 { "e  " } else { "   " };
            let line = span(line, fg(theme::BLUE).patch(under));
            read(
                &mut out,
                Line::of(vec![span(key, bold(theme::LAVENDER)), line]),
            );
        }
    }
    blank(&mut out, room >= Room::Close);
    for (at, _) in item.choices.iter().enumerate() {
        let start = out.len();
        choice(item, at, width, room, &mut out);
        // An answer nobody saw is one too.
        read_from(&mut out[start..], &mut part);
        blank(&mut out, room == Room::Airy && item.kind != Kind::Beside);
    }
    own_words(app, item, width, &mut out);
    out
}

/// The columns of the labels of the facts.
const LABEL: usize = 13;
/// The most columns the name of a mission takes in them.
const NAMED: usize = 24;
/// The most lines one of them takes: a long reason is cut, and whole in the command.
const TOLD: usize = 3;

/// What a launch that waits is about: the labels in one column, the names in
/// another.
fn facts(item: &Item, width: usize) -> Vec<Line> {
    let widths = item.facts.iter().map(|fact| fact.name.width());
    let most = NAMED.min(width / 3);
    let named = widths.max().unwrap_or(0).min(most) + 2;
    let mut out = Vec::new();
    for fact in &item.facts {
        let style = if fact.strong {
            fg(theme::YELLOW)
        } else {
            fg(theme::TEXT)
        };
        let start = if fact.name.is_empty() {
            LABEL
        } else {
            LABEL + named
        };
        let room = width.saturating_sub(start).max(1);
        let mut told = lines(&fact.words, room);
        if told.len() > TOLD {
            told.truncate(TOLD);
            if let Some(last) = told.last_mut() {
                *last = format!(
                    "{}…",
                    cut(last, room.saturating_sub(1)).trim_end_matches('…')
                );
            }
        }
        if told.is_empty() {
            told.push(String::new());
        }
        for (row, words) in told.into_iter().enumerate() {
            let mut spans = Vec::new();
            if row == 0 {
                let label = format!("{:<LABEL$}", fact.label);
                spans.push(span(label, fg(theme::DIM)));
                if !fact.name.is_empty() {
                    let name = cut(&fact.name, named - 2);
                    let gap = " ".repeat(named.saturating_sub(name.width()));
                    spans.extend([span(name, bold(theme::TEXT)), span(gap, soft())]);
                }
            } else {
                spans.push(span(" ".repeat(start), soft()));
            }
            spans.push(span(words, style));
            out.push(Line::of(spans));
        }
    }
    out
}

fn read_from(lines: &mut [Line], part: &mut usize) {
    if let Some(first) = lines.first_mut() {
        first.part = Some(*part);
        *part += 1;
    }
}

/// The questions asked together, and which of them have an answer.
fn tabs(item: &Item, width: usize, out: &mut Vec<Line>) {
    let of = item.tabs.len();
    let mut spans = vec![span(
        if item.recap() {
            format!("{of} questions")
        } else {
            format!("Question {} of {of}", item.step + 1)
        },
        bold(theme::TEXT),
    )];
    let room = width.saturating_sub(self::width(&spans) + 8);
    let each = (room / of).saturating_sub(4).max(1);
    for (at, tab) in item.tabs.iter().enumerate() {
        let (mark, style) = if at == item.step {
            ("●", bold(theme::LAVENDER))
        } else if tab.answer.is_some() {
            ("✓", fg(theme::GREEN))
        } else {
            ("○", fg(theme::DIM))
        };
        let words = if each >= 6 {
            format!("   {mark} {}", cut(&tab.title, each))
        } else {
            format!("  {mark}")
        };
        spans.push(span(words, style));
    }
    let keys = vec![span("h l", bold(theme::LAVENDER)), span(" ", soft())];
    let fits = self::width(&spans) + self::width(&keys) < width;
    out.push(Line {
        right: if fits { keys } else { Vec::new() },
        ..Line::of(spans)
    });
}

/// The answers to every question, before they leave together.
fn recap(item: &Item, width: usize, airy: bool, out: &mut Vec<Line>) {
    for (at, tab) in item.tabs.iter().enumerate() {
        if airy {
            out.push(Line::default());
        }
        let click = Some(Click::Part(item.line.clone(), at));
        for line in lines(&tab.question, width) {
            out.push(Line {
                click: click.clone(),
                ..Line::of(vec![span(line, soft())])
            });
        }
        let (words, style) = match &tab.answer {
            Some(answer) => (answer.as_str(), bold(theme::TEXT)),
            None => ("no answer yet", fg(theme::PEACH)),
        };
        for (row, line) in lines(words, width.saturating_sub(2))
            .into_iter()
            .enumerate()
        {
            let mark = if row == 0 { "→ " } else { "  " };
            out.push(Line {
                click: click.clone(),
                part: (row == 0).then_some(1_000 + at),
                ..Line::of(vec![span(mark, fg(theme::DIM)), span(line, style)])
            });
        }
    }
}

/// One answer: its digit, its words, and what it does when it is the one chosen.
fn choice(item: &Item, at: usize, width: usize, room: Room, out: &mut Vec<Line>) {
    let choice = &item.choices[at];
    let on = item.at == Some(at) && !item.own;
    let ground = on.then(high_ground);
    let tick = match choice.ticked {
        Some(true) => "[x] ",
        Some(false) => "[ ] ",
        None => "",
    };
    let digit = match item.first + at {
        // No digit chooses past nine: the arrows do.
        digit @ ..=9 => digit.to_string(),
        _ => " ".to_owned(),
    };
    let indent = 5 + tick.len();
    let style = if on {
        bold(theme::LAVENDER)
    } else {
        bold(theme::TEXT)
    };
    let advised = choice.advised && choice.label.width() + indent + 9 <= width;
    let line = |spans: Vec<Span>| Line {
        ground,
        choice: Some(at),
        click: Some(Click::Choice(item.line.clone(), at)),
        ..Line::of(spans)
    };
    // Short effects are beside their answers, in one column.
    let widest = item.choices.iter().map(|one| one.label.width()).max();
    let column = widest.unwrap_or(0) + 4;
    let fits = |one: &super::items::Choice| indent + column + one.effect.width() <= width;
    let aside = item.kind == Kind::Beside && item.choices.iter().all(fits);
    let label = lines(&choice.label, width.saturating_sub(indent));
    for (row, words) in label.into_iter().enumerate() {
        let mut spans = if row == 0 {
            vec![
                span(if on { " ▸ " } else { "   " }, bold(theme::LAVENDER)),
                span(format!("{digit} "), bold(theme::LAVENDER)),
                span(tick, bold(theme::LAVENDER)),
            ]
        } else {
            vec![span(" ".repeat(indent), soft())]
        };
        spans.push(span(words, style));
        if row == 0 && advised {
            spans.push(span("  advised", fg(theme::GREEN)));
        }
        if aside {
            let gap = " ".repeat(column.saturating_sub(choice.label.width()));
            spans.push(span(gap + &choice.effect, fg(theme::DIM)));
        }
        out.push(line(spans));
    }
    if choice.effect.is_empty() || aside {
        return;
    }
    let none = item.at.is_none() && !item.own;
    let effect = lines(&choice.effect, width.saturating_sub(indent));
    let shown = if room == Room::Airy || on || none && choice.advised {
        effect
    } else {
        Vec::new()
    };
    for words in shown {
        let spans = vec![
            span(" ".repeat(indent), soft()),
            span(words, fg(theme::DIM)),
        ];
        out.push(line(spans));
    }
}

/// The line of the person's own words, or the words.
fn own_words(app: &App, item: &Item, width: usize, out: &mut Vec<Line>) {
    if !item.takes_words() {
        return;
    }
    let offer = match (item.kind, item.card.is_some()) {
        (Kind::Permission, _) => "deny it, and say why in your own words",
        (Kind::Question | Kind::Lapsed, true) | (Kind::Opinion, _) => "answer in your own words",
        (Kind::Elsewhere | Kind::Failed, _) => "write there, in its conversation",
        _ => "write to it",
    };
    let writes = matches!(app.act.mode, Mode::Words(_));
    let on = item.own;
    let line = |spans: Vec<Span>| Line {
        ground: on.then(high_ground),
        choice: Some(item.choices.len()),
        click: Some(Click::Reply(item.line.clone())),
        ..Line::of(spans)
    };
    let mark = span(if on { " ▸ " } else { "   " }, bold(theme::LAVENDER));
    let several = item.several();
    let ticked = item.beside().is_some();
    let tick = if ticked { "[x] " } else { "[ ] " };
    let tick = if several { tick } else { "" };
    let key = span(format!("i {tick}"), bold(theme::LAVENDER));
    let indent = 5 + tick.len();
    if item.words.is_empty() && !writes {
        out.push(line(vec![mark, key, span(offer, soft())]));
        return;
    }
    let cursor = if writes { "▏" } else { "" };
    let mut written = lines(
        &format!("{}{cursor}", item.words),
        width.saturating_sub(indent),
    );
    // The end of a long text is what is being written.
    let above = written.len().saturating_sub(WRITTEN);
    written.drain(..above);
    if above > 0 {
        let words = format!("↑ {}", many(above, "line above", "lines above"));
        written.insert(0, words);
    }
    let style = if on { fg(theme::TEXT) } else { fg(theme::DIM) };
    for (row, words) in written.into_iter().enumerate() {
        let start = if row == 0 {
            vec![mark.clone(), key.clone()]
        } else {
            vec![span(" ".repeat(indent), soft())]
        };
        let mut spans = start;
        spans.push(span(words, style));
        out.push(line(spans));
    }
}

/// What `Enter` does now, or why it does nothing.
fn enter(app: &App, item: &Item, width: usize) -> Vec<Line> {
    let told = |words: &str| {
        let lines = lines(words, width).into_iter();
        lines
            .map(|line| Line::of(vec![span(line, fg(theme::DIM))]))
            .collect::<Vec<_>>()
    };
    if !app.armed_for(&item.page(), READ_MS) {
        return told("This just came: read it first.");
    }
    let chosen = item.chosen();
    if chosen == Chosen::Nothing && item.kind == Kind::ToRead && app.has_parts(&item.session) {
        return told(super::summary::ONE_PLACE);
    }
    if chosen == Chosen::Nothing {
        return told(if item.several() {
            "Tick one answer or several: nothing leaves without ↵."
        } else if item.choices.is_empty() {
            "Write your answer: nothing leaves without ↵."
        } else if item.kind == Kind::ToRead {
            // In To review the arrows go from one work to the next.
            "↵ opens its changes, as d does. A digit chooses what to do with it."
        } else {
            "Choose with ↓ or a digit: nothing leaves without ↵."
        });
    }
    let does = match &chosen {
        Chosen::One(at) => Some(item.choices[*at].go),
        _ => None,
    };
    let here = matches!(
        does,
        Some(
            Go::Read
                | Go::Open
                | Go::Later
                | Go::Seen
                | Go::Resume
                | Go::NotWaiting(_)
                | Go::Launch
                | Go::Give
                | Go::Drop
                | Go::Join(_)
                | Go::Beside
                | Go::Release
        )
    );
    if !here && item.card.is_some() && !app.inbox.read {
        return told("Read it to its end before you send: ctrl-d goes down.");
    }
    let quoted = |words: String, room: usize| format!("“{}”", cut(&words, room));
    let button = |verb: &str, words: String| {
        let head = span(format!(" ↵ {verb} "), badge(theme::LAVENDER));
        let room = width.saturating_sub(head.0.width() + 4);
        let mut spans = vec![head];
        if !words.is_empty() && room > 6 {
            spans.push(span("  ", soft()));
            spans.push(span(quoted(words, room), fg(theme::TEXT)));
        }
        Line {
            click: Some(Click::Send(item.line.clone())),
            ..Line::of(spans)
        }
    };
    if here {
        let label = item.said();
        return vec![button(&label, String::new())];
    }
    if item.recap() {
        return vec![button("Send your answers", String::new())];
    }
    if item.tabs.len() > 1 {
        return vec![button("Keep, and go on", item.said())];
    }
    let mut out = Vec::new();
    if app.leaves_at_once(item) {
        let words = "Its time is almost over: your answer leaves at once, and is not taken back.";
        for line in lines(words, width) {
            out.push(Line::of(vec![span(line, fg(theme::PEACH))]));
        }
    }
    out.push(button("Send", item.said()));
    out
}

/// What `Enter` goes to after an answer.
fn goes_on(app: &App, columns: usize) -> Line {
    let next = app.after_answer().and_then(|line| app.item(&line));
    match next {
        Some(next) => {
            let head = span(" ↵ Next ", badge(theme::LAVENDER));
            let title = cut(&next.title, columns.saturating_sub(next.name.width() + 14));
            Line {
                click: Some(Click::Next),
                ..Line::of(vec![
                    head,
                    span("  ", soft()),
                    span(next.name.clone(), bold(color_of(app, &next.session))),
                    span(format!("  {title}"), soft()),
                ])
            }
        }
        None => Line::of(vec![span(
            "Nothing else waits for you.",
            fg(mix(theme::GREEN, theme::TEXT, 0.2)),
        )]),
    }
}

/// What the person just answered, and what became of it.
fn answered(app: &mut App, buffer: &mut Buffer, area: Rect, given: &Given) {
    map::bare(area);
    let columns = usize::from(area.width);
    let now = app.now;
    let color = color_of(app, &given.session);
    let inner = columns.saturating_sub(10);
    let mut name = vec![span(cut(&given.name, inner), bold(color))];
    let role = format!(" · {}", role_of(app, &given.session));
    if width(&name) + role.width() <= inner {
        name.push(span(role, fg(theme::DIM)));
    }
    let state = match given.way {
        Way::Waits(_) => ("◷ your answer leaves", bold(theme::YELLOW)),
        Way::Left => ("◷ your answer is on its way", bold(theme::YELLOW)),
        Way::Arrived(_) => ("✓ has your answer", bold(theme::GREEN)),
        Way::Aside(_) => ("goes on without an answer", bold(theme::DIM)),
    };
    let mut all = beside_face(Crop::Bust, vec![name, vec![span(state.0, state.1)]]);
    all.push(Line::default());
    let words = format!("Your answer: “{}”", given.words);
    let mut words = lines(&words, columns);
    let most = usize::from(area.height).saturating_sub(10).max(1);
    if words.len() > most {
        words.truncate(most);
        if let Some(last) = words.last_mut() {
            *last = format!("{}…", cut(last, columns.saturating_sub(2)));
        }
    }
    all.extend(
        words
            .into_iter()
            .map(|line| Line::of(vec![span(line, bold(theme::TEXT))])),
    );
    all.push(Line::default());
    match given.way {
        Way::Waits(due) => {
            let left = (due - now).clamp(0, UNDO_MS);
            let wide = columns.saturating_sub(30).clamp(4, 30);
            let full = usize::try_from(left).unwrap_or(0) * wide / 5_000;
            let mut spans = vec![
                span("█".repeat(full), fg(theme::YELLOW)),
                span("─".repeat(wide - full), fg(theme::FAINT)),
                span(format!("  leaves in {} s", seconds(left)), fg(theme::TEXT)),
            ];
            spans.push(span("   ", soft()));
            spans.push(span("u", bold(theme::LAVENDER)));
            spans.push(span(" undo", fg(theme::DIM)));
            all.push(Line {
                click: Some(Click::Undo),
                ..Line::of(spans)
            });
        }
        Way::Left => all.push(Line::of(vec![span("It left.", fg(theme::DIM))])),
        Way::Arrived(_) => {
            let words = "It cannot be taken back any more. To change your mind, write to it: o.";
            all.push(Line::of(vec![span("It arrived.", bold(theme::GREEN))]));
            for line in lines(words, columns) {
                all.push(Line::of(vec![span(line, fg(theme::DIM))]));
            }
        }
        Way::Aside(_) => {}
    }
    // Which one `u` takes back, when several wait.
    let waiting = app.on_their_way();
    if waiting > 1
        && let Some((name, _)) = app.leaving()
    {
        let words = format!("{waiting} answers wait to leave: u takes back the one to {name}.");
        for line in lines(&words, columns) {
            all.push(Line::of(vec![span(line, fg(theme::YELLOW))]));
        }
    }
    all.push(Line::default());
    all.push(goes_on(app, columns));
    for (row, line) in all.iter().take(usize::from(area.height)).enumerate() {
        let y = area.y + u16::try_from(row).unwrap_or(0);
        let at = Rect::new(area.x, y, area.width, 1);
        write(buffer, at.x + line.indent, y, at.right(), &line.spans);
        if let Some((crop, part)) = line.face {
            // It waits as long as the answer did not arrive.
            let dim = if matches!(given.way, Way::Arrived(_)) {
                0.0
            } else {
                0.35
            };
            portrait::line(app, buffer, (at.x, y), &given.session, crop, part, dim);
        }
        if let Some(click) = &line.click {
            app.inbox.hits.push((at, click.clone()));
        }
    }
}
