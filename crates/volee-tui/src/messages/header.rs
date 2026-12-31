//! The two parts of Messages, on its first line.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::Click;
use super::items::Kind;
use super::spans::{Span, fill, high_ground, span, width, write, write_right};
use crate::app::App;
use crate::draw::put;
use crate::drawer::Drawer;
use crate::theme::{self, bold, fg};

/// `n` of something, in words.
pub(crate) fn many(n: usize, one: &str, several: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { several })
}

/// What « For you » holds: what waits, the actions nobody has, the opinions. The
/// finished work left it: one faint word says where it is, and its key.
fn counts(app: &App) -> Vec<Span> {
    let (mut waits, mut nobodys, mut opinions) = (0, 0, 0);
    for line in app.to_answer() {
        match app.item(&line).map(|item| item.kind) {
            Some(Kind::Unassigned) => nobodys += 1,
            Some(Kind::Opinion) => opinions += 1,
            // Seen in the list: it calls nobody.
            Some(Kind::AsksAbove | Kind::ToRead) | None => {}
            Some(_) => waits += 1,
        }
    }
    let mut spans = Vec::new();
    let mut add = |words: String, style| {
        let joint = if spans.is_empty() { "  " } else { " · " };
        spans.push(span(joint, fg(theme::DIM)));
        spans.push(span(words, style));
    };
    if waits > 0 {
        add(format!("{waits} to answer"), bold(theme::RED));
    }
    if nobodys > 0 {
        add(format!("{nobodys} nobody does"), bold(theme::YELLOW));
    }
    if opinions > 0 {
        add(many(opinions, "opinion", "opinions"), bold(theme::YELLOW));
    }
    if spans.is_empty() {
        spans.push(span("  nothing waits", fg(theme::GREEN)));
    }
    let to_review = app.to_review().len();
    if to_review > 0 {
        let key = Drawer::ToReview.key();
        let words = format!(" · {key} {to_review} to review");
        spans.push(span(words, fg(theme::DIM)));
    }
    spans
}

/// The first line of To review: how much is there, and, at the right end, the
/// window that has what waits, with its key.
fn review(app: &App, buffer: &mut Buffer, area: Rect) -> Rect {
    let finished = app.to_review().len();
    let head = match finished {
        0 => span("  nothing to review", fg(theme::GREEN)),
        n => span(format!("  {n} to review"), bold(theme::GREEN)),
    };
    let quiet = span(" · finished work holds nobody up", fg(theme::DIM));
    let left = [head, quiet];
    let waits = app.queue().len();
    let messages = Drawer::Messages;
    let mut right = vec![span(messages.key().to_string(), bold(theme::LAVENDER))];
    right.push(match waits {
        0 => span(format!(" {}", messages.name()), fg(theme::DIM)),
        n => span(format!(" {} {n}", messages.name()), bold(theme::RED)),
    });
    // With no room for both, the count alone.
    let fits = width(&left) + width(&right) + 2 <= usize::from(area.width);
    let shown = if fits { &left[..] } else { &left[..1] };
    write(buffer, area.x, area.y, area.right(), shown);
    if fits {
        write_right(buffer, area.right(), area.y, &right);
    }
    under(buffer, area)
}

/// The line under the first one; returns the room left.
fn under(buffer: &mut Buffer, area: Rect) -> Rect {
    let rule = "─".repeat(usize::from(area.width));
    if area.height > 1 {
        let y = area.y + 1;
        put(buffer, area.x, y, area.width, &rule, fg(theme::FAINT));
    }
    let taken = 2.min(area.height);
    Rect {
        y: area.y + taken,
        height: area.height - taken,
        ..area
    }
}

/// What « Between agents » holds.
fn between(app: &App) -> Vec<Span> {
    let Some(page) = &app.talk.page else {
        return Vec::new();
    };
    let messages = &page.said.messages;
    let written = messages.iter().filter(|m| !m.by_volee).count();
    let failed = volee_proto::between::Delivery::Failed;
    let lost = messages.iter().filter(|m| m.state == failed).count();
    let words = many(written, "message", "messages");
    let mut spans = vec![span(format!("  {words}"), fg(theme::DIM))];
    if lost > 0 {
        spans.push(span(format!(" · {lost} not delivered"), bold(theme::RED)));
    }
    spans
}

/// Draws the two parts and the line under them; returns the room left.
pub(crate) fn tabs(app: &mut App, buffer: &mut Buffer, area: Rect) -> Rect {
    if app.drawn(Drawer::ToReview) {
        return review(app, buffer, area);
    }
    let on = app.talk.on;
    let mut parts = [
        ("For you", counts(app), false),
        ("Between agents", between(app), true),
    ];
    let titles = |parts: &[(&str, Vec<Span>, bool)]| -> usize {
        let each = parts.iter().map(|part| part.0.len() + width(&part.1) + 5);
        each.sum()
    };
    // The part on screen says what it holds last.
    let other = usize::from(!on);
    for at in [other, usize::from(on)] {
        if titles(&parts) > usize::from(area.width) {
            parts[at].1.clear();
        }
    }
    let mut x = area.x;
    for (title, words, between) in parts {
        let here = on == between;
        let color = if here { theme::TEXT } else { theme::DIM };
        let mut spans = vec![span(title, bold(color))];
        spans.extend(words);
        let columns = u16::try_from(width(&spans) + 4).unwrap_or(u16::MAX);
        let tab = Rect::new(x, area.y, columns, 1).intersection(area);
        if tab.width < 5 {
            break;
        }
        if here {
            fill(buffer, tab, high_ground());
            let mark = [span("▌", bold(theme::LAVENDER))];
            write(buffer, x, area.y, tab.right(), &mark);
        }
        write(buffer, x + 2, area.y, tab.right(), &spans);
        app.inbox.hits.push((tab, Click::Tab(between)));
        x = tab.right() + 1;
    }
    let key = [
        span("tab", bold(theme::LAVENDER)),
        span(" the other part", fg(theme::DIM)),
    ];
    let used = u16::try_from(width(&key)).unwrap_or(u16::MAX);
    if x + used <= area.right() {
        write_right(buffer, area.right(), area.y, &key);
    }
    under(buffer, area)
}
