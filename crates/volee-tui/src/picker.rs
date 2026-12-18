//! The theme picker (`space u t`): the whole screen takes the colors of the line the
//! cursor is on; `↵` keeps them, `esc` goes back.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use crate::app::{App, Effect, Overlay};
use crate::draw::{Frame, boxed, put, windows::wrap};
use crate::theme::{self, Background, Look, bold, fg};

const WIDTH: u16 = 54;

/// Where the cursor is, and what to go back to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picker {
    at: usize,
    theme: String,
    background: Background,
}

impl App {
    /// Opens the picker on the theme in use.
    pub fn choose_theme(&mut self) {
        let at = self.look.position();
        self.overlay = Some(Overlay::Themes(Picker {
            at,
            theme: self.look.theme.clone(),
            background: self.look.background,
        }));
    }

    pub(crate) fn picker_key(&mut self, mut picker: Picker, code: KeyCode) -> Option<Effect> {
        match code {
            KeyCode::Char('b') => {
                self.look.toggle_background();
                return None;
            }
            KeyCode::Enter => return Some(self.keep_theme(&picker)),
            KeyCode::Esc => {
                self.look.theme = picker.theme;
                self.look.background = picker.background;
                self.overlay = None;
                return None;
            }
            KeyCode::Char('q') => return Some(Effect::Quit),
            _ => {}
        }
        let to = self.look.moved(picker.at, code)?;
        let themes = self.look.themes();
        picker.at = to;
        self.look.theme.clone_from(&themes[to].id);
        self.overlay = Some(Overlay::Themes(picker));
        None
    }

    /// `config.lua` wins over the picker: only the background is kept then.
    fn keep_theme(&mut self, picker: &Picker) -> Effect {
        self.overlay = None;
        let mut theme = Some(self.look.theme.clone());
        if let Some(set) = self.look.config.clone() {
            self.look.theme.clone_from(&picker.theme);
            self.note = Some(format!(
                "theme not kept: config.lua sets theme = \"{set}\", which wins"
            ));
            theme = None;
        }
        Effect::KeepLook(theme::settings::Settings {
            theme,
            background: self.look.background,
        })
    }
}

/// The window, in the middle: the screen around it still shows the colors.
pub(crate) fn draw(app: &App, picker: &Picker, buffer: &mut Buffer, area: Rect) {
    let themes = app.look.themes();
    let width = WIDTH.min(area.width);
    let inner = usize::from(width.saturating_sub(4));
    let mut foot = Vec::new();
    let background = app.look.background_words();
    foot.extend(wrap(&format!("b  background: {background}"), inner));
    // Said of the theme kept, not of the one looked at.
    let kept = Look {
        theme: picker.theme.clone(),
        ..app.look.clone()
    };
    if let Some(said) = kept.refused() {
        foot.extend(wrap(&said, inner));
    }
    if let Some(set) = &app.look.config {
        let said = format!("config.lua sets theme = \"{set}\": it wins, ↵ will not keep yours.");
        foot.extend(wrap(&said, inner));
    }
    foot.push("↑↓ look   ↵ keep   esc back".to_owned());

    // Borders, a blank line above and below the list.
    let extra = u16::try_from(foot.len() + 4).unwrap_or(u16::MAX);
    let lines = theme::rows(&themes);
    let rows = u16::try_from(lines.len())
        .unwrap_or(u16::MAX)
        .min(area.height.saturating_sub(extra));
    let height = (rows + extra).min(area.height);
    let at = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    for y in at.y..at.bottom() {
        for x in at.x..at.right() {
            buffer[(x, y)].reset();
        }
    }
    let inside = boxed(buffer, at, "theme", Frame::Focused);
    let shown = usize::from(rows);
    // The list scrolls to keep the cursor in it.
    let cursor = lines
        .iter()
        .position(|row| row.index == Some(picker.at))
        .unwrap_or(0);
    let first = cursor.saturating_sub(shown.saturating_sub(1));
    for (y, row) in (inside.y + 1..).zip(lines.iter().skip(first).take(shown)) {
        let here = row.index == Some(picker.at);
        if here {
            put(buffer, inside.x + 1, y, 1, "▸", bold(theme::LAVENDER));
        }
        let style = if here {
            bold(theme::LAVENDER)
        } else if !row.available {
            fg(theme::DIM)
        } else {
            fg(theme::TEXT)
        };
        let kept = match row.index.and_then(|i| themes.get(i)) {
            Some(theme) if theme.id == picker.theme => " ✓",
            _ => "",
        };
        let name = match row.text.split_once(" · ") {
            Some((head, why)) if row.index.is_some() && !row.available => {
                format!("{head}{kept} · {why}")
            }
            _ => format!("{}{kept}", row.text),
        };
        put(
            buffer,
            inside.x + 3,
            y,
            inside.width.saturating_sub(4),
            &name,
            style,
        );
    }
    let below = inside.y + 2 + rows;
    for (y, line) in (below..inside.bottom()).zip(&foot) {
        put(
            buffer,
            inside.x + 1,
            y,
            inside.width.saturating_sub(2),
            line,
            fg(theme::DIM),
        );
    }
}
