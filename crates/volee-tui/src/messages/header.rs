//! The two tabs of Messages, and what was just answered.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::Click;
use super::spans::{Span, cut, fill, high_ground, low_ground, soft, span, width, write};
use crate::app::App;
use crate::theme::{self, badge, bold, fg};

/// `n` of something, in words.
pub(crate) fn many(n: usize, one: &str, several: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { several })
}

/// The line of the tabs.
pub(crate) fn tabs(app: &mut App, buffer: &mut Buffer, area: Rect) {
    fill(buffer, area, low_ground());
    let small = area.width < 70;
    let lines = app.messages();
    let to_read = lines
        .iter()
        .filter(|id| app.item(id).is_some_and(|item| !item.waits()))
        .count();
    let waiting = lines.len() - to_read;
    let between = app.talk.on;
    let mut mine: Vec<Span> = Vec::new();
    let color = if waiting > 0 {
        theme::YELLOW
    } else {
        theme::GREEN
    };
    mine.push(if small {
        span(format!(" {waiting}"), bold(color))
    } else if waiting == 0 {
        span("  nothing waits for you", bold(color))
    } else {
        let words = many(waiting, "waits for you", "wait for you");
        span(format!("  {words}"), bold(color))
    });
    if to_read > 0 {
        let joint = if area.width < 100 { ", " } else { " · " };
        mine.push(span(format!("{joint}{to_read} to read"), fg(theme::DIM)));
    }
    let mut theirs: Vec<Span> = Vec::new();
    if let Some(page) = &app.talk.page {
        let messages = &page.said.messages;
        let written = messages.iter().filter(|m| !m.by_volee).count();
        let lost = messages
            .iter()
            .filter(|m| m.state == volee_proto::between::Delivery::Failed)
            .count();
        theirs.push(if small {
            span(format!(" {written}"), fg(theme::DIM))
        } else {
            let words = many(written, "message", "messages");
            span(format!("  {words}"), fg(theme::DIM))
        });
        if lost > 0 {
            theirs.push(span(
                match area.width {
                    0..70 => format!(" ✗{lost}"),
                    70..100 => format!("  ✗ {lost}"),
                    _ => format!(" · {lost} not delivered"),
                },
                bold(theme::RED),
            ));
        }
    }
    let mut x = area.x;
    let tabs = [("For you", mine, false), ("Between agents", theirs, true)];
    for (title, words, on) in tabs {
        let here = between == on;
        let mut spans = vec![span(
            title,
            bold(if here { theme::TEXT } else { theme::DIM }),
        )];
        spans.extend(words);
        let columns = u16::try_from(width(&spans)).unwrap_or(u16::MAX);
        let tab = Rect::new(x, area.y, columns.saturating_add(4), 1).intersection(area);
        if tab.width < 5 {
            break;
        }
        if here {
            fill(buffer, tab, high_ground());
            write(
                buffer,
                x,
                area.y,
                tab.right(),
                &[span("▌", bold(theme::LAVENDER))],
            );
        }
        write(buffer, x + 2, area.y, tab.right(), &spans);
        app.inbox.hits.push((tab, Click::Tab(on)));
        x = tab.right() + 1;
    }
}

/// The line that says what was just answered, and whether it can be taken back.
pub(crate) fn answered(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let Some(said) = app.said().cloned() else {
        return;
    };
    let small = area.width < 70;
    let undo = app.can_undo();
    fill(buffer, area, theme::mix(theme::BASE, theme::GREEN, 0.15));
    let color = app
        .agent(&said.session)
        .map_or_else(|| theme::TEXT.into(), |agent| app.color_of(agent));
    let name = cut(&said.name, usize::from(area.width) / 3);
    let head = vec![
        span("✓ ", bold(theme::GREEN)),
        span(name, bold(color)),
        span(": ", soft()),
    ];
    let mut tail = Vec::new();
    if undo {
        tail.push(span("  ", soft()));
        tail.push(span(" u ", badge(theme::LAVENDER)));
        tail.push(span(
            match (small, area.width) {
                (true, _) => " undo".to_owned(),
                (_, 0..100) => " undo, 3 seconds: it waits".to_owned(),
                _ => " undo, for 3 seconds: it waits meanwhile, nothing was sent yet".to_owned(),
            },
            soft(),
        ));
    }
    let room = usize::from(area.width).saturating_sub(width(&head) + width(&tail) + 2);
    let mut spans = head;
    spans.push(span(cut(&said.words, room), bold(theme::TEXT)));
    spans.extend(tail);
    write(buffer, area.x + 1, area.y, area.right(), &spans);
    if undo {
        app.inbox.hits.push((area, Click::Undo));
    }
}
