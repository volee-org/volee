//! A message as a bubble beside the portrait of its writer, and the lines a
//! story and a conversation are made of.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use volee_proto::between::{AgentMessage, Delivery, Party};
use volee_proto::letters::{Letter, LetterState};

use super::Click;
use super::spans::{Span, cut, fill, lines, soft, span, width, write, write_right};
use super::steps::{Node, rest, title};
use crate::act::draw::honest;
use crate::app::App;
use crate::portrait::{self, Crop};
use crate::theme::{self, badge, bold, fg, mix};

/// How far the words are from the left of the portrait.
pub(crate) const BESIDE_A_FACE: u16 = 6;

/// One line of the screen, before it is known where it goes. Columns are
/// counted from the left of the story.
#[derive(Clone, Debug, Default)]
pub(crate) struct Row {
    /// What a click on it chooses.
    pub(crate) node: Option<Node>,
    /// Under the cursor.
    pub(crate) on: bool,
    /// Where its ground starts and ends.
    pub(crate) ground: Option<(u16, u16, Color)>,
    /// Words, and where they start and must end.
    pub(crate) words: Vec<(u16, u16, Vec<Span>)>,
    /// The line of a portrait: where, whose, how much of it, which line.
    pub(crate) face: Option<(u16, String, Crop, u16)>,
}

impl Row {
    pub(crate) fn say(mut self, from: u16, to: u16, spans: Vec<Span>) -> Self {
        self.words.push((from, to, spans));
        self
    }
}

/// Draws `rows` from the line `skip` in `area`.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect, rows: &[Row], skip: usize) {
    let shown = rows.iter().skip(skip).take(usize::from(area.height));
    for (y, row) in (area.y..area.bottom()).zip(shown) {
        let line = Rect::new(area.x, y, area.width, 1);
        if let Some((from, to, color)) = row.ground {
            fill(buffer, Rect::new(area.x + from, y, to - from, 1), color);
            if row.on {
                let mark = [span("▌", bold(theme::LAVENDER))];
                let at = area.x + from.saturating_sub(1);
                write(buffer, at, y, area.right(), &mark);
            }
        }
        for (from, to, spans) in &row.words {
            let end = area.right().min(area.x + to);
            write(buffer, area.x + from, y, end, spans);
        }
        if let Some((x, session, crop, part)) = &row.face {
            portrait::line(app, buffer, (area.x + x, y), session, *crop, *part, 0.0);
        }
        if let Some(node) = &row.node {
            app.inbox.hits.push((line, Click::Node(node.clone())));
        }
    }
    let mark = |buffer: &mut Buffer, y, arrow: &str| {
        write_right(
            buffer,
            area.right(),
            y,
            &[span(arrow, badge(theme::LAVENDER))],
        );
    };
    if skip > 0 {
        mark(buffer, area.y, "↑");
    }
    if skip + usize::from(area.height) < rows.len() {
        mark(buffer, area.bottom() - 1, "↓");
    }
}

/// How far to scroll `len` lines so that `chosen` is on screen, moving as
/// little as possible from `skip`.
pub(crate) fn follow(skip: usize, len: usize, height: usize, chosen: (usize, usize)) -> usize {
    let (from, to) = chosen;
    let skip = if to - from + 2 > height {
        from
    } else {
        // One line of what is around it stays in sight.
        skip.min(from.saturating_sub(1))
            .max((to + 1).saturating_sub(height))
    };
    skip.min(len.saturating_sub(height))
}

/// The color of who wrote or received a message: the one of the agent, when
/// volee knows it.
pub(crate) fn color(app: &App, party: &Party) -> Color {
    let agent = party.session_id.as_deref().and_then(|id| app.agent(id));
    agent.map_or_else(|| theme::DIM.into(), |agent| app.color_of(agent))
}

/// What is known of the delivery, when it is worth a word.
fn known(message: &AgentMessage, whole: bool) -> Option<Span> {
    match message.state {
        Delivery::Failed => Some(span("✗ not delivered", bold(theme::RED))),
        Delivery::Sent if whole => Some(span("sent, no proof yet", fg(theme::PEACH))),
        Delivery::Sent | Delivery::Delivered => None,
    }
}

/// How a bubble is shown.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shown {
    /// Where it starts and ends.
    pub(crate) from: u16,
    pub(crate) to: u16,
    pub(crate) on: bool,
    /// How many lines of the rest of the text are written; the others are
    /// said to be there.
    pub(crate) most: usize,
}

/// The bubble of a message of an agent.
pub(crate) fn bubble(app: &App, message: &AgentMessage, when: &str, shown: Shown) -> Vec<Row> {
    let Shown { from, to, on, most } = shown;
    let left = from + BESIDE_A_FACE;
    let its = color(app, &message.from);
    let ground = mix(its, theme::BASE, if on { 0.78 } else { 0.9 });
    let node = Some(Node::Message(message.id.clone()));
    let row = || Row {
        node: node.clone(),
        on,
        ground: Some((left, to, ground)),
        ..Row::default()
    };
    let (start, end) = (left + 1, to.saturating_sub(1));
    let room = usize::from(end.saturating_sub(start));
    let whole = most > 1;
    let state = known(message, whole);
    let after = when.chars().count() + 2;
    let names = room.saturating_sub(after + 3);
    let (writer, reader) = (flat(&message.from.name), flat(&message.to.name));
    let each = |name: &str, other: &str| {
        let other = other.chars().count().min(names / 2);
        cut(name, names.saturating_sub(other).max(4))
    };
    let mut head = vec![
        span(each(&writer, &reader), bold(its)),
        span(" → ", fg(theme::DIM)),
        span(each(&reader, &writer), fg(color(app, &message.to))),
    ];
    let mut out = Vec::new();
    let mut under = None;
    if let Some(state) = state {
        if width(&head) + 2 + state.0.chars().count() + after <= room {
            head.push(span("  ", soft()));
            head.push(state);
        } else {
            under = Some(state);
        }
    }
    let when_at = end.saturating_sub(u16::try_from(when.chars().count()).unwrap_or(0));
    out.push(
        row()
            .say(start, when_at, head)
            .say(when_at, end, vec![span(when, fg(theme::DIM))]),
    );
    out.extend(under.map(|state| row().say(start, end, vec![state])));
    for line in lines(&honest(title(message)), room) {
        out.push(row().say(start, end, vec![span(line, bold(theme::TEXT))]));
    }
    let rest = rest(message);
    if !rest.is_empty() {
        if whole {
            let all = lines(&honest(rest), room);
            let left_out = all.len().saturating_sub(most);
            for line in all.into_iter().take(most) {
                out.push(row().say(start, end, vec![span(line, soft())]));
            }
            if left_out > 0 {
                let words = format!("↵ reads the {left_out} other lines");
                out.push(row().say(start, end, vec![span(words, fg(theme::LAVENDER))]));
            }
        } else {
            // Only what fits is worth cleaning.
            let part: String = rest.chars().take(room + 1).collect();
            let line = cut(&honest(&part), room);
            out.push(row().say(start, end, vec![span(line, fg(theme::DIM))]));
        }
    }
    if whole && message.cut {
        let words = "The end of this message is not kept here.";
        out.push(row().say(start, end, vec![span(words, fg(theme::DIM))]));
    }
    face(&mut out, from, message.from.session_id.as_deref());
    out
}

/// Puts the portrait of `session` beside the first lines.
fn face(rows: &mut Vec<Row>, from: u16, session: Option<&str>) {
    let Some(session) = session else {
        return;
    };
    let crop = Crop::Head;
    let (_, height) = crop.size();
    while rows.len() < usize::from(height) {
        let mut more = rows.last().cloned().unwrap_or_default();
        more.words.clear();
        rows.push(more);
    }
    for (row, part) in rows.iter_mut().zip(0..height) {
        row.face = Some((from, session.to_owned(), crop, part));
    }
}

/// A name on one line.
pub(crate) fn flat(name: &str) -> String {
    honest(name).replace('\n', " ")
}

/// A report of volee, which is nobody: a plain line.
pub(crate) fn report(message: &AgentMessage, shown: Shown) -> Vec<Row> {
    let left = shown.from + BESIDE_A_FACE;
    let room = usize::from(shown.to.saturating_sub(left + 9));
    let mark = if shown.on {
        bold(theme::LAVENDER)
    } else {
        fg(theme::FAINT)
    };
    let text = honest(message.text.trim());
    let all = if shown.most > 1 {
        lines(&text, room)
    } else {
        vec![cut(&text, room)]
    };
    let mut rows = Vec::new();
    for (at, line) in all.into_iter().take(shown.most.max(1)).enumerate() {
        let row = Row {
            node: Some(Node::Message(message.id.clone())),
            ..Row::default()
        };
        let head = if at == 0 { "┄ volee  " } else { "         " };
        let spans = vec![span(head, mark), span(line, fg(theme::DIM))];
        rows.push(row.say(left, shown.to, spans));
    }
    if message.state == Delivery::Failed {
        let words = vec![span("✗ not delivered", bold(theme::RED))];
        rows.push(Row::default().say(left + 9, shown.to, words));
    }
    rows
}

/// What the person wrote to an agent: no bird, a label.
pub(crate) fn from_you(app: &App, letter: &Letter, when: &str, shown: Shown) -> Vec<Row> {
    let left = shown.from + BESIDE_A_FACE;
    let (start, end) = (left + 1, shown.to.saturating_sub(1));
    let room = usize::from(end.saturating_sub(start));
    let ground = mix(theme::LAVENDER, theme::BASE, 0.85);
    let row = || Row {
        ground: Some((left, shown.to, ground)),
        ..Row::default()
    };
    let to = app
        .agent(&letter.session_id)
        .map_or_else(|| theme::DIM.into(), |agent| app.color_of(agent));
    let state = match letter.state {
        LetterState::Arrived => "",
        LetterState::NotArrived => "  ✗ not delivered",
        LetterState::Waiting => "  volee holds it",
        LetterState::Sent => "  sent, no proof yet",
    };
    let when_at = end.saturating_sub(u16::try_from(when.chars().count()).unwrap_or(0));
    let head = vec![
        span("you", bold(theme::LAVENDER)),
        span(" → ", fg(theme::DIM)),
        span(cut(&flat(&letter.to), room / 2), fg(to)),
        span(state, fg(crate::write::color(letter))),
    ];
    let mut rows = vec![
        row()
            .say(
                shown.from,
                left,
                vec![span(" you ", badge(theme::LAVENDER))],
            )
            .say(start, when_at, head)
            .say(when_at, end, vec![span(when, fg(theme::DIM))]),
    ];
    for line in lines(&honest(&letter.text), room) {
        rows.push(row().say(start, end, vec![span(line, soft())]));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_stays_on_screen_and_the_rest_moves_as_little_as_it_can() {
        assert_eq!(follow(0, 5, 10, (3, 4)), 0, "it all fits");
        assert_eq!(follow(10, 50, 10, (12, 14)), 10, "already there");
        assert_eq!(follow(10, 50, 10, (4, 6)), 3, "a line above it");
        assert_eq!(follow(0, 50, 10, (20, 22)), 13, "a line under it");
        assert_eq!(follow(0, 50, 10, (48, 50)), 40, "never past the end");
        assert_eq!(follow(9, 50, 10, (20, 45)), 20, "taller than the screen");
    }
}
