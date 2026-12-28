//! « For you », drawn: the list on the left and the whole request on the right,
//! or one above the other when the screen is narrow.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use unicode_width::UnicodeWidthStr;

use super::Click;
use super::header::{self, many};
use super::items::{Item, Kind, SETTLED};
use super::spans::{
    Line, Span, cut, fill, high_ground, lines, low_ground, soft, span, width, write, write_right,
};
use crate::act::Mode;
use crate::act::draw::{honest, wrapped};
use crate::app::App;
use crate::draw::{age, place_of, put, role_in};
use crate::portrait::{self, Crop};
use crate::select::map;
use crate::theme::{self, badge, bold, fg, mix};

/// From this many columns on, the request is beside the list.
const BESIDE: u16 = 110;
/// A line of text longer than this is hard to read.
const WIDEST: u16 = 112;
/// What waits for longer than this is said in orange.
const OLD_MS: i64 = 3_600_000;

/// How much room a request takes, from airy to tight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Room {
    /// What the agent says of its command is cut to a line, which says where the
    /// rest is. Neither a question nor what an answer does ever is.
    Cut,
    /// No portrait.
    Tight,
    /// A small portrait, and no empty line.
    Close,
    Small,
    Wide,
    Airy,
}

const ROOMS: [Room; 5] = [
    Room::Airy,
    Room::Wide,
    Room::Small,
    Room::Close,
    Room::Tight,
];

impl Kind {
    /// Its mark, its color and what the agent did.
    fn look(self) -> (&'static str, Color, &'static str) {
        match self {
            Self::Question => ("?", theme::YELLOW.into(), "question"),
            Self::Lapsed => ("?", theme::YELLOW.into(), "question, still open"),
            Self::Elsewhere => ("?", theme::YELLOW.into(), "asks in its terminal"),
            Self::InWords { declared: true } => ("?", theme::YELLOW.into(), "waits for you"),
            Self::InWords { declared: false } => {
                ("?", theme::YELLOW.into(), "seems to wait for you")
            }
            Self::Permission => ("!", theme::PEACH.into(), "permission"),
            Self::Failed => ("✗", theme::PEACH.into(), "stopped"),
            Self::Unstarted => ("?", theme::YELLOW.into(), "did not start yet"),
            Self::ToRead => ("✓", theme::GREEN.into(), "finished"),
        }
    }
}

/// Draws the screen in `area`, under its tabs.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect) {
    app.arm();
    let area = typing(app, buffer, area);
    if area.height < 3 {
        return;
    }
    let ids = app.messages();
    let items: Vec<Item> = ids.iter().filter_map(|id| app.item(id)).collect();
    if items.is_empty() && !app.inbox.unfolded {
        nothing(
            app,
            buffer,
            Rect {
                height: area.height - 1,
                ..area
            },
        );
        let last = Rect::new(area.x + 1, area.bottom() - 1, area.width - 2, 1);
        settled_line(app, buffer, last);
        return;
    }
    if area.width >= BESIDE {
        beside(app, buffer, area, &items);
    } else {
        above(app, buffer, area, &items);
    }
}

fn chosen<'a>(app: &App, items: &'a [Item]) -> Option<&'a Item> {
    items
        .iter()
        .find(|item| Some(&item.session) == app.selected.as_ref())
}

/// The list on the left, the request on the right.
fn beside(app: &mut App, buffer: &mut Buffer, area: Rect, items: &[Item]) {
    let left = (area.width * 9 / 25).clamp(46, 64);
    let list = Rect::new(area.x, area.y, left, area.height);
    map::bare(list);
    rows(app, buffer, list, items);
    let right = Rect::new(
        area.x + left + 1,
        area.y,
        (area.width - left - 2).min(WIDEST),
        area.height,
    );
    let Some(item) = chosen(app, items) else {
        let inside = frame(buffer, right, mix(theme::DIM, theme::BASE, 0.4));
        fold(app, buffer, inside, items.is_empty());
        return;
    };
    let text = right.width.saturating_sub(6);
    let whole = fitting(app, item, text, area.height.saturating_sub(4));
    let height = u16::try_from(whole.len() + 4)
        .unwrap_or(u16::MAX)
        .min(area.height);
    let color = color_of(app, &item.session);
    frame(buffer, Rect { height, ..right }, color);
    let inside = Rect::new(right.x + 3, right.y + 2, text, height.saturating_sub(3));
    request(app, buffer, inside, item, &whole);
    let at = items.iter().position(|other| other == item).unwrap_or(0);
    let y = right.y + height + 1;
    if let Some(next) = items.get(at + 1)
        && area.bottom() > y + 6
    {
        after(app, buffer, Rect::new(right.x, y, right.width, 6), next);
    }
}

/// The request that comes after this one, in short.
fn after(app: &mut App, buffer: &mut Buffer, area: Rect, item: &Item) {
    put(
        buffer,
        area.x + 1,
        area.y,
        area.width,
        "Next",
        bold(theme::DIM),
    );
    let card = Rect::new(area.x, area.y + 1, area.width, 5);
    frame(buffer, card, theme::FAINT.into());
    let (x, end) = (area.x + 12, card.right() - 2);
    portrait::draw(
        app,
        buffer,
        (area.x + 2, card.y + 1),
        &item.session,
        Crop::Bust,
        0.35,
    );
    let color = mix(color_of(app, &item.session), theme::BASE, 0.3);
    let (_, _, what) = item.kind.look();
    let room = usize::from(end.saturating_sub(x));
    let head = [
        span(cut(&item.name, room / 2), fg(color)),
        span(format!("  {what} · {}", waited(app, item)), fg(theme::DIM)),
    ];
    write(buffer, x, card.y + 1, end, &head);
    put(
        buffer,
        x,
        card.y + 2,
        end - x,
        &cut(&item.ask, room),
        soft(),
    );
    put(
        buffer,
        x,
        card.y + 3,
        end - x,
        &cut(&item.why, room),
        fg(theme::DIM),
    );
    app.hits.push((area, item.session.clone()));
}

/// The list above, the request under it.
fn above(app: &mut App, buffer: &mut Buffer, area: Rect, items: &[Item]) {
    let all = items.len()
        + 1
        + if app.inbox.unfolded {
            app.settled().len()
        } else {
            0
        };
    let most = usize::from(area.height.saturating_sub(16).max(6)).min(usize::from(area.height) / 2);
    let shown = u16::try_from(all.min(most)).unwrap_or(1);
    let list = Rect {
        height: shown,
        ..area
    };
    map::bare(list);
    let lines = list_lines(app, items);
    let at = lines
        .iter()
        .position(|line| line.is(app.selected.as_deref()))
        .unwrap_or(0);
    let room = usize::from(shown);
    let skip = (at + 2)
        .saturating_sub(room)
        .min(lines.len().saturating_sub(room))
        .min(at);
    for (row, line) in lines.iter().skip(skip).take(room).enumerate() {
        let y = list.y + u16::try_from(row).unwrap_or(0);
        draw_line(app, buffer, Rect::new(list.x, y, list.width, 1), line);
    }
    if skip + room < lines.len() {
        put(
            buffer,
            list.right() - 1,
            list.bottom() - 1,
            1,
            "↓",
            fg(theme::DIM),
        );
    }
    let rule = list.bottom();
    for x in area.left()..area.right() {
        buffer[(x, rule)]
            .set_symbol("─")
            .set_style(fg(theme::FAINT));
    }
    let under = Rect::new(
        area.x + 2,
        rule + 1,
        area.width.saturating_sub(3),
        area.bottom().saturating_sub(rule + 1),
    );
    map::bare(under);
    match chosen(app, items) {
        Some(item) => {
            let whole = fitting(app, item, under.width, under.height);
            request(app, buffer, under, item, &whole);
        }
        None => fold(app, buffer, under, items.is_empty()),
    }
}

/// What is on the right when no request is chosen.
fn fold(app: &mut App, buffer: &mut Buffer, area: Rect, none: bool) {
    if none {
        nothing(app, buffer, area);
        return;
    }
    let line = app
        .settled()
        .into_iter()
        .find(|line| app.selected == Some(format!("{SETTLED}{}", line.id)))
        .cloned();
    let Some(line) = line else {
        let words = if app.inbox.unfolded {
            "↵ folds what was settled in the last day."
        } else {
            "↵ shows what was settled in the last day."
        };
        put(buffer, area.x + 1, area.y + 1, area.width, words, soft());
        return;
    };
    let mut y = area.y + 1;
    let head = format!(
        "{} ago · {} · {}",
        age(app.now - line.at),
        line.repo,
        line.branch
    );
    put(buffer, area.x + 1, y, area.width - 2, &head, fg(theme::DIM));
    y += 2;
    for text in lines(&honest(&line.message), usize::from(area.width) - 2) {
        if y >= area.bottom() {
            break;
        }
        put(
            buffer,
            area.x + 1,
            y,
            area.width - 2,
            &text,
            bold(theme::TEXT),
        );
        y += 1;
    }
    if y + 1 < area.bottom() {
        let words = "It is settled: nothing to do.";
        put(
            buffer,
            area.x + 1,
            y + 1,
            area.width - 2,
            words,
            fg(theme::DIM),
        );
    }
}

/// One line of the list.
enum Row<'a> {
    Item(&'a Item),
    Fold,
    /// Its id, when, what, and how it ended.
    Settled(String, String, String, &'static str),
}

impl Row<'_> {
    fn is(&self, selected: Option<&str>) -> bool {
        selected == Some(self.id())
    }

    fn id(&self) -> &str {
        match self {
            Self::Item(item) => &item.session,
            Self::Fold => SETTLED,
            Self::Settled(id, ..) => id,
        }
    }
}

fn list_lines<'a>(app: &App, items: &'a [Item]) -> Vec<Row<'a>> {
    let mut lines: Vec<Row> = items.iter().map(Row::Item).collect();
    lines.push(Row::Fold);
    lines.extend(settled_rows(app));
    lines
}

fn settled_rows<'a>(app: &App) -> Vec<Row<'a>> {
    if !app.inbox.unfolded {
        return Vec::new();
    }
    let rows = app.settled().into_iter().map(|line| {
        let how = match line.kind.as_str() {
            "allow" => "allowed",
            "deny" => "denied",
            "merge" => "merged",
            _ => "answered",
        };
        Row::Settled(
            format!("{SETTLED}{}", line.id),
            age(app.now - line.at),
            honest(&line.message).replace('\n', " "),
            how,
        )
    });
    rows.collect()
}

/// The list with its headings, two lines per request when there is room.
fn rows(app: &mut App, buffer: &mut Buffer, area: Rect, items: &[Item]) {
    let settled = settled_rows(app);
    let double = (items.len() * 3 + settled.len() + 8) <= usize::from(area.height);
    let each: u16 = if double { 2 } else { 1 };
    let (waiting, to_read): (Vec<&Item>, Vec<&Item>) = items.iter().partition(|item| item.waits());
    // Everything, one under the other, before it is known what shows.
    let mut all: Vec<(u16, Entry)> = Vec::new();
    let mut y = 0;
    let first = if waiting.is_empty() {
        vec![span("Nobody waits for you", bold(theme::GREEN))]
    } else {
        let words = many(
            waiting.len(),
            "request waits for you",
            "requests wait for you",
        );
        vec![span(words, bold(theme::YELLOW))]
    };
    let second = vec![
        span(format!("{} to read", to_read.len()), bold(theme::GREEN)),
        span(", when you want", fg(theme::DIM)),
    ];
    for (head, group) in [(first, waiting), (second, to_read)] {
        if group.is_empty() && y > 0 {
            continue;
        }
        all.push((y, Entry::Head(head)));
        y += 2;
        for item in group {
            all.push((y, Entry::Row(Row::Item(item))));
            y += if double { 3 } else { 1 };
        }
        if !double {
            y += 1;
        }
    }
    all.push((y, Entry::Row(Row::Fold)));
    y += 1;
    for row in settled {
        all.push((y, Entry::Row(row)));
        y += 1;
    }
    let at = all.iter().find_map(|(y, entry)| match entry {
        Entry::Row(row) if row.is(app.selected.as_deref()) => Some(*y),
        _ => None,
    });
    let skip = (at.unwrap_or(0) + each + 1)
        .saturating_sub(area.height)
        .min(y.saturating_sub(area.height));
    for (y, entry) in all {
        let Some(row) = y.checked_sub(skip).filter(|row| *row < area.height) else {
            continue;
        };
        match entry {
            Entry::Head(spans) => {
                write(buffer, area.x + 2, area.y + row, area.right(), &spans);
            }
            Entry::Row(line) => {
                let high = if matches!(line, Row::Item(_)) {
                    each
                } else {
                    1
                };
                let high = high.min(area.height - row);
                let at = Rect::new(area.x + 1, area.y + row, area.width - 2, high);
                draw_line(app, buffer, at, &line);
            }
        }
    }
    if y.saturating_sub(skip) > area.height {
        put(
            buffer,
            area.right() - 1,
            area.bottom() - 1,
            1,
            "↓",
            fg(theme::DIM),
        );
    }
}

enum Entry<'a> {
    Head(Vec<Span>),
    Row(Row<'a>),
}

/// One line of the list, or two for a request.
fn draw_line(app: &mut App, buffer: &mut Buffer, area: Rect, line: &Row) {
    let on = line.is(app.selected.as_deref());
    if on {
        fill(buffer, area, high_ground());
        for y in area.top()..area.bottom() {
            put(buffer, area.x, y, 1, "▌", bold(theme::LAVENDER));
        }
    }
    let end = area.right().saturating_sub(1);
    let room = usize::from(area.width);
    match line {
        Row::Fold => {
            let mark = if app.inbox.unfolded { "▾" } else { "▸" };
            let words = format!("{mark} Settled in the last day · {}", app.settled().len());
            let color = if on { theme::TEXT } else { theme::DIM };
            put(
                buffer,
                area.x + 2,
                area.y,
                area.width - 2,
                &words,
                bold(color),
            );
            app.inbox.hits.push((area, Click::Settled));
            return;
        }
        Row::Settled(_, when, what, how) => {
            let start = write_right(buffer, end, area.y, &[span(*how, fg(theme::GREEN))]);
            let used = when.chars().count() + 4 + usize::from(end.saturating_sub(start));
            let spans = [
                span(format!("{when}  "), fg(theme::DIM)),
                span(cut(what, room.saturating_sub(used + 3)), soft()),
            ];
            write(buffer, area.x + 2, area.y, start.saturating_sub(1), &spans);
        }
        Row::Item(item) => {
            let (glyph, color, _) = item.kind.look();
            let double = area.height > 1;
            let waited = waited(app, item);
            let old = span(waited.clone(), age_style(app, item));
            let aside = if double {
                0
            } else {
                waited.chars().count() + 1
            };
            let title = cut(&item.title, room.saturating_sub(6 + aside));
            let strong = on || item.waits();
            let style = if strong {
                bold(theme::TEXT)
            } else {
                fg(theme::TEXT)
            };
            let spans = [span(format!("{glyph} "), bold(color)), span(title, style)];
            write(buffer, area.x + 2, area.y, end, &spans);
            if double {
                let name = cut(&item.name, room.saturating_sub(8 + waited.chars().count()));
                let spans = [
                    span(name, fg(color_of(app, &item.session))),
                    span(" · ", fg(theme::DIM)),
                    old,
                ];
                write(buffer, area.x + 4, area.y + 1, end, &spans);
            } else {
                write_right(buffer, end, area.y, &[old]);
            }
        }
    }
    app.hits.push((area, line.id().to_owned()));
}

/// The line that folds what was settled, alone.
fn settled_line(app: &mut App, buffer: &mut Buffer, area: Rect) {
    draw_line(app, buffer, area, &Row::Fold);
}

fn waited(app: &App, item: &Item) -> String {
    item.since.map(|at| age(app.now - at)).unwrap_or_default()
}

fn age_style(app: &App, item: &Item) -> ratatui::style::Style {
    let old = item.waits() && item.since.is_some_and(|at| app.now - at > OLD_MS);
    fg(if old { theme::PEACH } else { theme::DIM })
}

fn color_of(app: &App, session: &str) -> Color {
    app.agent(session)
        .map_or_else(|| theme::DIM.into(), |agent| app.color_of(agent))
}

/// A thin frame in one color; returns the inside.
fn frame(buffer: &mut Buffer, area: Rect, color: Color) -> Rect {
    if area.width < 2 || area.height < 2 {
        return Rect::new(area.x, area.y, 0, 0);
    }
    let style = fg(color);
    let (right, bottom) = (area.right() - 1, area.bottom() - 1);
    for x in area.x + 1..right {
        buffer[(x, area.y)].set_symbol("─").set_style(style);
        buffer[(x, bottom)].set_symbol("─").set_style(style);
    }
    for y in area.y + 1..bottom {
        buffer[(area.x, y)].set_symbol("│").set_style(style);
        buffer[(right, y)].set_symbol("│").set_style(style);
    }
    for ((x, y), corner) in [
        ((area.x, area.y), "╭"),
        ((right, area.y), "╮"),
        ((area.x, bottom), "╰"),
        ((right, bottom), "╯"),
    ] {
        buffer[(x, y)].set_symbol(corner).set_style(style);
    }
    let inside = Rect::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2);
    map::framed(area, inside);
    inside
}

/// The request as airy as `height` allows.
fn fitting(app: &App, item: &Item, width: u16, height: u16) -> Vec<Line> {
    for room in ROOMS {
        let lines = whole(app, item, usize::from(width), room);
        if lines.len() <= usize::from(height) {
            return lines;
        }
    }
    whole(app, item, usize::from(width), Room::Cut)
}

/// Writes the lines of the request from where it is scrolled to, and notes
/// whether all of it is on screen.
fn request(app: &mut App, buffer: &mut Buffer, area: Rect, item: &Item, all: &[Line]) {
    let height = usize::from(area.height);
    app.inbox.scroll = app.inbox.scroll.min(all.len().saturating_sub(height));
    let skip = app.inbox.scroll;
    for (row, line) in all.iter().skip(skip).take(height).enumerate() {
        let y = area.y + u16::try_from(row).unwrap_or(0);
        let at = Rect::new(area.x, y, area.width, 1);
        if let Some(ground) = line.ground {
            fill(buffer, at, ground);
        }
        write(buffer, area.x + line.indent, y, area.right(), &line.spans);
        if !line.right.is_empty() {
            write_right(buffer, area.right(), y, &line.right);
        }
        if let Some(crop) = line.face
            && y + crop.size().1 <= area.bottom()
        {
            portrait::draw(app, buffer, (area.x, y), &item.session, crop, 0.0);
        }
        if let Some(click) = &line.click {
            app.inbox.hits.push((at, click.clone()));
        }
    }
    if all.len() > skip + height {
        let more = [span(" ↓ J more ", badge(theme::DIM))];
        write_right(buffer, area.right(), area.bottom() - 1, &more);
    } else {
        // Its end is on screen: what was above it was read on the way.
        app.act.whole.clone_from(&item.card);
    }
}

/// What is asked, and every answer with what it does.
#[allow(clippy::too_many_lines)] // Written from top to bottom.
fn whole(app: &App, item: &Item, width: usize, room: Room) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let text = |out: &mut Vec<Line>, words: &str, style| {
        for line in lines(words, width) {
            out.push(Line::of(vec![span(line, style)]));
        }
    };
    let blank = |out: &mut Vec<Line>| out.push(Line::default());
    head(app, item, width, room, &mut out);
    if let Some((step, of)) = item.step {
        let words = format!("Question {step} of {of}");
        out.push(Line::of(vec![span(words, fg(theme::DIM))]));
    }
    text(&mut out, &item.ask, bold(theme::TEXT));
    if room >= Room::Wide && !item.why.is_empty() {
        blank(&mut out);
    }
    if room == Room::Cut && item.kind == Kind::Permission && lines(&item.why, width).len() > 1 {
        let opens = " whole request";
        let left = width.saturating_sub(opens.width() + 3);
        out.push(Line::of(vec![
            span(cut(&item.why, left), soft()),
            span("  o", bold(theme::LAVENDER)),
            span(opens, fg(theme::DIM)),
        ]));
    } else {
        text(&mut out, &item.why, soft());
    }
    if let Some(command) = &item.command {
        if room >= Room::Wide {
            blank(&mut out);
        }
        // As in the window of the request: its indentation says something.
        let mut written = Vec::new();
        let strong = bold(theme::TEXT);
        wrapped(&mut written, command, width.saturating_sub(4), strong);
        for (at, (line, style)) in written.into_iter().enumerate() {
            let mark = if at == 0 { " $ " } else { "   " };
            out.push(Line {
                ground: Some(low_ground()),
                ..Line::of(vec![span(mark, fg(theme::DIM)), span(line, style)])
            });
        }
        if let Some(effect) = &item.effect {
            let color: Color = match effect.level {
                super::effect::Level::Low => theme::GREEN.into(),
                super::effect::Level::Medium => theme::PEACH.into(),
                super::effect::Level::High => theme::RED.into(),
            };
            let words = format!("Risk: {}. {}", effect.level.word(), effect.words);
            let said = lines(&words, width.saturating_sub(2));
            for (at, line) in said.into_iter().enumerate() {
                let mark = if at == 0 { "▲ " } else { "  " };
                out.push(Line::of(vec![span(mark, fg(color)), span(line, fg(color))]));
            }
        } else {
            let words = "volee does not know what this does: read it before you allow it.";
            text(&mut out, words, fg(theme::DIM));
        }
    }
    if room >= Room::Small {
        blank(&mut out);
    }
    if room >= Room::Wide {
        let words = if item.waits() {
            "Your answer"
        } else {
            "And then?"
        };
        out.push(Line::of(vec![span(words, bold(theme::LAVENDER))]));
        if room == Room::Airy {
            blank(&mut out);
        }
    }
    choices(item, width, room, &mut out);
    let reply = match (item.kind, item.card.is_some()) {
        (Kind::Permission, _) => Some("Deny, and say why in your own words"),
        (Kind::Question | Kind::Lapsed, true) if item.takes_words() => {
            Some("Answer in your own words")
        }
        (Kind::ToRead | Kind::InWords { .. }, _) => Some("Write to it"),
        (Kind::Elsewhere | Kind::Failed, _) if item.takes_words() => {
            Some("Write there, in its conversation")
        }
        _ => None,
    };
    if let Some(reply) = reply {
        out.push(Line {
            click: Some(Click::Reply(item.session.clone())),
            ..Line::of(vec![
                span(" i ", bold(theme::TEXT).bg(theme::FAINT.into())),
                span("  ", soft()),
                span(reply, soft()),
            ])
        });
    }
    // The digits of a question are its answers: this one is a letter only.
    let ended = app
        .agent(&item.session)
        .filter(|_| item.kind == Kind::Lapsed);
    if ended.is_some_and(|agent| app.may_set_aside(agent).is_some()) {
        out.push(Line::of(vec![
            span(" x ", bold(theme::TEXT).bg(theme::FAINT.into())),
            span("  ", soft()),
            span("It does not wait for me", soft()),
        ]));
    }
    out
}

/// What there is to say next to the state: how much changed, or how long volee
/// still holds the request.
fn beside_state(app: &App, item: &Item) -> Vec<Span> {
    if let Some((plus, minus, rest)) = &item.delta {
        vec![
            span(format!("{plus} "), fg(theme::GREEN)),
            span(minus.clone(), fg(theme::RED)),
            span(format!(" · {rest}"), fg(theme::DIM)),
        ]
    } else if let Some(ends) = item.ends {
        let left = (ends - app.now).max(0) / 1_000;
        let left = if left >= 60 {
            format!("{} min", left / 60)
        } else {
            format!("{left} s")
        };
        vec![span(
            format!("its terminal asks in {left}"),
            fg(theme::PEACH),
        )]
    } else {
        Vec::new()
    }
}

/// What the agent is, in short, then with its mission and its repository.
fn role_of(app: &App, item: &Item) -> (String, String) {
    match app.agent(&item.session) {
        Some(agent) => {
            let role = role_in(app, agent);
            let mission = agent
                .mission
                .as_ref()
                .filter(|_| role != "mission")
                .map(|name| format!(", mission {}", app.mission_called(name)))
                .unwrap_or_default();
            (
                role.to_owned(),
                format!("{role}{mission} · {}", place_of(agent)),
            )
        }
        None => (
            "no agent of the list".to_owned(),
            "no agent of the list".to_owned(),
        ),
    }
}

/// Who asks, since when, and for which work.
fn head(app: &App, item: &Item, width: usize, room: Room, out: &mut Vec<Line>) {
    let color = color_of(app, &item.session);
    let (glyph, tint, what) = item.kind.look();
    let state = vec![
        span(format!("{glyph} "), bold(tint)),
        span(what, bold(tint)),
        span(format!(" · {}", waited(app, item)), age_style(app, item)),
    ];
    let side = beside_state(app, item);
    let (role, long) = role_of(app, item);
    let name = |room: usize| vec![span(cut(&item.name, room), bold(color))];
    if room < Room::Close {
        let mut spans = name(width.saturating_sub(self::width(&state) + 4));
        spans.push(span("   ", soft()));
        spans.extend(state);
        out.push(Line::of(spans));
        return;
    }
    let crop = if room >= Room::Wide {
        Crop::Bust
    } else {
        Crop::Head
    };
    let indent = crop.size().0 + 2;
    let inner = width.saturating_sub(usize::from(indent));
    let fits = |words: &str| words.width() <= inner;
    let line = |spans: Vec<Span>, right: Vec<Span>| Line {
        indent,
        right,
        ..Line::of(spans)
    };
    if crop == Crop::Bust {
        let here = self::width(&state) + self::width(&side) + 3 <= inner;
        out.push(Line {
            face: Some(crop),
            ..line(name(inner), Vec::new())
        });
        let place = span(if fits(&long) { long } else { role }, fg(theme::DIM));
        out.push(line(
            if here || side.is_empty() {
                vec![place]
            } else {
                side.clone()
            },
            Vec::new(),
        ));
        let mut last = state;
        if here && !side.is_empty() {
            last.push(span("   ", soft()));
            last.extend(side);
        }
        out.push(line(last, Vec::new()));
    } else {
        let title = name(inner);
        let beside = self::width(&title) + self::width(&state) + 2 <= inner;
        let place = long.width() + self::width(&side) + 2 <= inner;
        let place = vec![span(if place { long } else { role }, fg(theme::DIM))];
        let last = self::width(&place) + self::width(&side) + 2 <= inner;
        out.push(Line {
            face: Some(crop),
            ..line(title, if beside { state.clone() } else { Vec::new() })
        });
        out.push(if beside {
            line(place, if last { side } else { Vec::new() })
        } else {
            line(state, Vec::new())
        });
    }
    if room >= Room::Small {
        out.push(Line::default());
    }
}

fn choices(item: &Item, width: usize, room: Room, out: &mut Vec<Line>) {
    for (at, choice) in item.choices.iter().enumerate() {
        let click = Some(Click::Choice(item.session.clone(), at));
        let tick = match choice.ticked {
            Some(true) => "[x] ",
            Some(false) => "[ ] ",
            None => "",
        };
        let label = lines(&choice.label, width.saturating_sub(5 + tick.len()));
        let advised = choice.advised && choice.label.width() + 17 < width;
        for (row, line) in label.into_iter().enumerate() {
            let mut spans = if row == 0 {
                // No digit answers past nine.
                let digit = if item.first + at <= 9 {
                    format!(" {} ", item.first + at)
                } else {
                    "   ".to_owned()
                };
                vec![span(digit, badge(theme::LAVENDER)), span("  ", soft())]
            } else {
                vec![span("     ", soft())]
            };
            let mark = if row == 0 {
                tick
            } else {
                &"    "[..tick.len()]
            };
            spans.push(span(mark, bold(theme::LAVENDER)));
            spans.push(span(line, bold(theme::TEXT)));
            if row == 0 && advised {
                spans.push(span("  advised", fg(theme::GREEN)));
            }
            out.push(Line {
                click: click.clone(),
                ..Line::of(spans)
            });
        }
        if !choice.effect.is_empty() {
            let effect = lines(&choice.effect, width.saturating_sub(7));
            for (row, line) in effect.into_iter().enumerate() {
                let mark = if row == 0 { "     → " } else { "       " };
                out.push(Line {
                    click: click.clone(),
                    ..Line::of(vec![span(mark, fg(theme::DIM)), span(line, fg(theme::DIM))])
                });
            }
        }
        if room == Room::Airy {
            out.push(Line::default());
        }
    }
    if item.choices.iter().any(|choice| choice.ticked.is_some()) {
        let ready = item
            .choices
            .iter()
            .any(|choice| choice.ticked == Some(true));
        let words = if ready {
            "sends what is ticked"
        } else {
            "sends, once something is ticked"
        };
        out.push(Line::of(vec![
            span(" ↵ ", bold(theme::TEXT).bg(theme::FAINT.into())),
            span("  ", soft()),
            span(words, soft()),
        ]));
    }
}

/// Nobody waits for the person, and nothing is to read.
fn nothing(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let working = app
        .snapshot
        .agents
        .iter()
        .filter(|agent| app.own_status(agent) == crate::app::Status::Working)
        .count();
    let others = app.snapshot.agents.iter().filter(|a| a.alive).count();
    let resting = others.saturating_sub(working);
    let agents = match (working, resting) {
        (0, 0) => "No agent runs now.".to_owned(),
        (0, n) => format!("{} at rest.", many(n, "agent is", "agents are")),
        (n, 0) => format!("{}.", many(n, "agent works", "agents work")),
        (n, m) => format!(
            "{}, {}.",
            many(n, "agent works", "agents work"),
            many(m, "is at rest", "are at rest")
        ),
    };
    let settled = app.settled();
    let day = settled.first().map(|last| {
        format!(
            "{} in the last day, the last one {} ago.",
            many(settled.len(), "request settled", "requests settled"),
            age(app.now - last.at)
        )
    });
    let mut words = vec![
        ("Nothing waits for you.".to_owned(), bold(theme::GREEN)),
        (String::new(), soft()),
        (agents, fg(theme::TEXT)),
        (String::new(), soft()),
    ];
    words.extend(day.map(|day| (day, soft())));
    let sounds = "You can look away: this screen fills when an agent needs you.";
    words.push((sounds.to_owned(), soft()));
    let mut y = area.y + area.height.saturating_sub(12) / 2;
    let lead = app
        .snapshot
        .agents
        .iter()
        .find(|agent| agent.place == volee_proto::ui::Place::Lead && agent.alive)
        .map(|agent| agent.session_id.clone());
    if let Some(lead) = lead
        && area.height > 11
    {
        let x = area.x + (area.width / 2).saturating_sub(4);
        portrait::draw(app, buffer, (x, y), &lead, Crop::Bust, 0.0);
        y += 4;
    }
    for (text, style) in words {
        if text.is_empty() {
            y += 1;
        }
        for line in lines(&text, usize::from(area.width.saturating_sub(2))) {
            if y >= area.bottom() {
                return;
            }
            let wide = u16::try_from(width(&[span(line.clone(), style)])).unwrap_or(0);
            let x = area.x + area.width.saturating_sub(wide) / 2;
            put(buffer, x, y, area.right() - x, &line, style);
            y += 1;
        }
    }
}

/// The answer being written, under the request it answers; returns what is
/// left of `area`.
fn typing(app: &App, buffer: &mut Buffer, area: Rect) -> Rect {
    let Some((title, text)) = app.reply_typed() else {
        return area;
    };
    let room = usize::from(area.width.saturating_sub(6));
    let mut written = lines(&format!("{text}▏"), room);
    let most = usize::from(area.height / 3).max(1);
    written.drain(..written.len().saturating_sub(most));
    let height = u16::try_from(written.len() + 2).unwrap_or(3);
    if area.height < height + 3 {
        return area;
    }
    let strip = Rect::new(area.x, area.bottom() - height, area.width, height);
    frame(buffer, strip, theme::YELLOW.into());
    put(
        buffer,
        strip.x + 2,
        strip.y,
        strip.width - 4,
        &format!(" {title} "),
        bold(theme::YELLOW),
    );
    for (row, line) in written.iter().enumerate() {
        let y = strip.y + 1 + u16::try_from(row).unwrap_or(0);
        put(
            buffer,
            strip.x + 3,
            y,
            strip.width - 5,
            line,
            fg(theme::TEXT),
        );
    }
    Rect {
        height: area.height - height,
        ..area
    }
}

impl App {
    /// What is being typed at the bottom of « For you »: to whom, and the words.
    pub(crate) fn reply_typed(&self) -> Option<(String, String)> {
        if !self.on_the_inbox() {
            return None;
        }
        let (id, text, verb) = match &self.act.mode {
            Mode::Request(id) => {
                let form = self.act.form.as_ref().filter(|form| form.id == *id)?;
                (id, form.typing.clone()?, "answer")
            }
            Mode::Reason { id, text } => (id, text.clone(), "deny, and say why to"),
            _ => return None,
        };
        let cards = self.snapshot.decisions.iter();
        let card = cards
            .chain(self.snapshot.lapsed.iter().map(|late| &late.card))
            .find(|card| card.id == *id)?;
        let name = match self.agent(&card.session_id) {
            Some(agent) => self.title(agent),
            None => card.asked_by.clone().unwrap_or_default(),
        };
        Some((format!("{verb} {name}"), text))
    }
}

/// The tabs and the last answer, over `area`; returns where the rest goes.
pub(crate) fn top(app: &mut App, buffer: &mut Buffer, area: Rect) -> Rect {
    let low = u16::from(app.inbox.low);
    let y = area.y.saturating_sub(2) + low;
    let line = |y| Rect::new(area.x, y, area.width, 1);
    header::tabs(app, buffer, line(y));
    header::answered(app, buffer, line(y + 1));
    Rect {
        y: area.y + low,
        height: area.height.saturating_sub(low),
        ..area
    }
}
