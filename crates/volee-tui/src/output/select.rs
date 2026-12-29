//! Selecting in what a command wrote, from the keyboard, with the keys of ADR 0073.
//!
//! The rows are frozen when the selection starts: what arrives meanwhile is counted
//! under the text, as when the person went up, and is read again once they leave.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::Shown;
use super::draw::chop;
use crate::app::{App, Effect};
use crate::draw::put;
use crate::select::map::Joint;
use crate::theme::{self, fg};
use crate::visual::{Kind, Move, Text, Visual};

/// A selection being made in the window.
#[derive(Clone, Debug)]
pub(crate) struct Selecting {
    visual: Visual,
    /// The rows as they were on screen when it began.
    rows: Vec<String>,
    /// The first row shown.
    top: usize,
}

impl Selecting {
    /// Begins on the last row shown of `shown`, laid out in `width` columns.
    fn begin(shown: &Shown, width: usize, kind: Kind) -> Option<Self> {
        let (first, height) = shown.view;
        let mut text = Text::default();
        let mut rows = Vec::new();
        // The row each line starts at.
        let mut starts = Vec::new();
        for line in shown.rows() {
            starts.push(rows.len());
            let chopped = chop(&line.text, width.max(1));
            let last = chopped.len() - 1;
            for (at, row) in chopped.into_iter().enumerate() {
                text.plain(row, (at < last).then_some(Joint::Cut));
                rows.push(row.to_owned());
            }
        }
        let last = rows.len().checked_sub(1)?;
        let cursor = match shown.top {
            // Gone up: the last row of the screen.
            Some(_) => {
                let line = first.saturating_sub(shown.dropped).min(starts.len() - 1);
                (starts[line] + height.saturating_sub(1)).min(last)
            }
            None => last,
        };
        let visual = Visual::new(text, 0..rows.len(), cursor, kind)?;
        let top = (cursor + 1).saturating_sub(height.max(1));
        Some(Self { visual, rows, top })
    }

    /// The first row to show for the cursor to be in `height` rows.
    fn top_for(&self, height: usize) -> usize {
        let row = self.visual.cursor().row;
        let height = height.max(1);
        if row < self.top {
            row
        } else if row >= self.top + height {
            row + 1 - height
        } else {
            self.top
        }
    }

    /// Keeps the cursor in the `height` rows shown.
    fn follow(&mut self, height: usize) {
        self.top = self.top_for(height);
    }

    /// What the line under the text says.
    pub(super) fn under(&self) -> String {
        let count = self.visual.count();
        let kind = match self.visual.kind() {
            Kind::Characters => "VISUAL",
            Kind::Lines => "VISUAL LINE",
        };
        let lines = if count.lines == 1 { "line" } else { "lines" };
        format!(
            "{kind} · {} {lines}, {} characters · y copy · esc leaves",
            count.lines, count.characters
        )
    }

    /// Draws the rows in `text`, what is selected lit and the cursor on it.
    pub(super) fn draw(&self, buffer: &mut Buffer, text: Rect) {
        let lit = Style::new().add_modifier(Modifier::REVERSED);
        let cursor = self.visual.cursor().row;
        // The window may have another height than when the cursor last moved.
        let top = self.top_for(usize::from(text.height));
        for (y, row) in (text.y..text.bottom()).zip(top..self.rows.len()) {
            put(
                buffer,
                text.x,
                y,
                text.width,
                &self.rows[row],
                fg(theme::TEXT),
            );
            let mut light = |columns: std::ops::Range<usize>, style: Style| {
                for column in columns {
                    let x = u16::try_from(column).ok().map(|column| text.x + column);
                    if let Some(cell) = x.filter(|x| *x < text.right()) {
                        buffer[(cell, y)].set_style(style);
                    }
                }
            };
            if let Some(columns) = self.visual.lit(row) {
                light(columns, lit);
            }
            if row == cursor {
                light(self.visual.cursor_columns(), fg(theme::LAVENDER).patch(lit));
            }
        }
    }
}

impl App {
    /// `v` or `V` in the window: begins a selection, when there is a text.
    pub(super) fn output_select(&mut self, kind: Kind) {
        let width = self.output.wide;
        let Some(selecting) = Selecting::begin(&self.output, width, kind) else {
            return;
        };
        // Nothing moves under it: what arrives is counted.
        if self.output.top.is_none() {
            self.output.seen = self.output.count();
            self.output.top = Some(self.output.view.0);
        }
        self.output.selecting = Some(selecting);
    }

    /// A key while a selection is made. Nothing else of the window is done meanwhile.
    pub(super) fn output_selecting_key(&mut self, code: KeyCode, ctrl: bool) -> Option<Effect> {
        let height = self.output.view.1;
        let selecting = self.output.selecting.as_mut()?;
        let to = match code {
            KeyCode::Esc => {
                self.output.selecting = None;
                return None;
            }
            KeyCode::Char('y') => {
                let copied = selecting.visual.copied();
                let lines = selecting.visual.count().lines;
                self.output.selecting = None;
                if copied.is_empty() {
                    return None;
                }
                let lines = if lines == 1 {
                    "1 line".to_owned()
                } else {
                    format!("{lines} lines")
                };
                self.output.copied = Some(format!("Copied {lines}."));
                return Some(Effect::Copy(copied));
            }
            KeyCode::Char('v') if !ctrl => {
                selecting.visual.select(Kind::Characters);
                return None;
            }
            KeyCode::Char('V') => {
                selecting.visual.select(Kind::Lines);
                return None;
            }
            KeyCode::Char('o') if !ctrl => {
                selecting.visual.swap();
                selecting.follow(height);
                return None;
            }
            KeyCode::Left => Move::of('h', false),
            KeyCode::Right => Move::of('l', false),
            KeyCode::Up => Move::of('k', false),
            KeyCode::Down => Move::of('j', false),
            KeyCode::PageUp => Move::of('u', true),
            KeyCode::PageDown => Move::of('d', true),
            KeyCode::Home => Move::of('g', false),
            KeyCode::End => Move::of('G', false),
            KeyCode::Char(c) => Move::of(c, ctrl),
            _ => None,
        };
        if let Some(to) = to {
            selecting.visual.go(to, height);
            selecting.follow(height);
        }
        None
    }
}
