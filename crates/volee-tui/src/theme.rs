//! The colors: Catppuccin Mocha on the terminal's own background. Lavender
//! is the selection, red waits for you, green is done, blue works, mauve
//! names a section.

use ratatui::style::{Color, Modifier, Style};

pub(crate) const TEXT: Color = Color::Rgb(0xcd, 0xd6, 0xf4);
pub(crate) const DIM: Color = Color::Rgb(0x93, 0x99, 0xb2);
pub(crate) const FAINT: Color = Color::Rgb(0x58, 0x5b, 0x70);
pub(crate) const LAVENDER: Color = Color::Rgb(0xb4, 0xbe, 0xfe);
pub(crate) const MAUVE: Color = Color::Rgb(0xcb, 0xa6, 0xf7);
pub(crate) const RED: Color = Color::Rgb(0xf3, 0x8b, 0xa8);
pub(crate) const GREEN: Color = Color::Rgb(0xa6, 0xe3, 0xa1);
pub(crate) const BLUE: Color = Color::Rgb(0x89, 0xb4, 0xfa);
pub(crate) const PEACH: Color = Color::Rgb(0xfa, 0xb3, 0x87);
pub(crate) const YELLOW: Color = Color::Rgb(0xf9, 0xe2, 0xaf);
pub(crate) const BASE: Color = Color::Rgb(0x1e, 0x1e, 0x2e);

/// The color between `from` and `to`, `at` being 0 to 1.
#[allow(clippy::many_single_char_names)] // Red, green, blue, twice.
pub(crate) fn mix(from: Color, to: Color, at: f32) -> Color {
    let (Color::Rgb(r, g, b), Color::Rgb(x, y, z)) = (from, to) else {
        return to;
    };
    let one = |a: u8, b: u8| {
        let value = f32::from(a) + (f32::from(b) - f32::from(a)) * at.clamp(0.0, 1.0);
        // Between two bytes.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let byte = value.round() as u8;
        byte
    };
    Color::Rgb(one(r, x), one(g, y), one(b, z))
}

pub(crate) fn fg(color: Color) -> Style {
    Style::new().fg(color)
}

pub(crate) fn bold(color: Color) -> Style {
    Style::new().fg(color).add_modifier(Modifier::BOLD)
}

/// A filled badge, such as the mode on the status line.
pub(crate) fn badge(color: Color) -> Style {
    Style::new().fg(BASE).bg(color).add_modifier(Modifier::BOLD)
}
