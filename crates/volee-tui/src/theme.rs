//! The colors. The drawing code names a role (`theme::RED` waits for you,
//! `theme::GREEN` is done, `theme::BLUE` works, `theme::LAVENDER` is the
//! selection, `theme::MAUVE` names a section) and the active [`Palette`]
//! gives it a color while the screen is drawn. No other module holds a color,
//! except the live view, which shows an agent's own.
//!
//! - [`palettes`]: the themes volee ships, with their licences.
//! - [`rex`]: the themes of an installed Rex.app, read at run time.
//! - [`settings`]: the choice, kept in `tui.json` beside `config.lua`.

pub mod palettes;
pub mod rex;
pub mod settings;

use std::cell::Cell;
use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use volee_live::Colours;
use volee_proto::plumage::Hue;

pub use settings::Background;

/// The theme that follows the terminal's light or dark background.
pub const AUTO: &str = "auto";

/// Whether a background is dark or light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    /// Light text on a dark background.
    #[default]
    Dark,
    /// Dark text on a light background.
    Light,
}

/// The colors of a theme, one per role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Which background it is made for.
    pub appearance: Appearance,
    pub(crate) text: Color,
    pub(crate) dim: Color,
    pub(crate) faint: Color,
    pub(crate) lavender: Color,
    pub(crate) mauve: Color,
    pub(crate) red: Color,
    pub(crate) green: Color,
    pub(crate) blue: Color,
    pub(crate) peach: Color,
    pub(crate) yellow: Color,
    pub(crate) base: Color,
}

impl Default for Palette {
    fn default() -> Self {
        palettes::CLASSIC
    }
}

/// A color by what it says, not by what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Text,
    Dim,
    Faint,
    Lavender,
    Mauve,
    Red,
    Green,
    Blue,
    Peach,
    Yellow,
    Base,
}

pub(crate) const TEXT: Role = Role::Text;
pub(crate) const DIM: Role = Role::Dim;
pub(crate) const FAINT: Role = Role::Faint;
pub(crate) const LAVENDER: Role = Role::Lavender;
pub(crate) const MAUVE: Role = Role::Mauve;
pub(crate) const RED: Role = Role::Red;
pub(crate) const GREEN: Role = Role::Green;
pub(crate) const BLUE: Role = Role::Blue;
pub(crate) const PEACH: Role = Role::Peach;
pub(crate) const YELLOW: Role = Role::Yellow;
pub(crate) const BASE: Role = Role::Base;

thread_local! {
    // Of the thread that draws; [`activate`] sets it before each drawing.
    static ACTIVE: Cell<Palette> = const { Cell::new(palettes::CLASSIC) };
}

/// What the roles stand for from now on, on this thread.
pub(crate) fn activate(palette: Palette) {
    ACTIVE.set(palette);
}

impl From<Role> for Color {
    fn from(role: Role) -> Self {
        let p = ACTIVE.get();
        match role {
            Role::Text => p.text,
            Role::Dim => p.dim,
            Role::Faint => p.faint,
            Role::Lavender => p.lavender,
            Role::Mauve => p.mauve,
            Role::Red => p.red,
            Role::Green => p.green,
            Role::Blue => p.blue,
            Role::Peach => p.peach,
            Role::Yellow => p.yellow,
            Role::Base => p.base,
        }
    }
}

/// Whether the active theme is drawn on a light ground.
pub(crate) fn on_light() -> bool {
    ACTIVE.get().appearance == Appearance::Light
}

/// The color of an agent, in the active theme: the one place that turns a
/// [`Hue`] into a color, for its name, its card and its portrait. A theme has
/// no teal, pink or sky of its own: they are those of the birds, darker on a
/// light ground so that a name stays readable.
pub(crate) fn hue(hue: Hue) -> Color {
    let light = on_light();
    let own = |dark: u32, on_light: u32| Color::from_u32(if light { on_light } else { dark });
    match hue {
        Hue::Blue => BLUE.into(),
        Hue::Green => GREEN.into(),
        Hue::Yellow => YELLOW.into(),
        Hue::Mauve => MAUVE.into(),
        Hue::Peach => PEACH.into(),
        Hue::Lavender => LAVENDER.into(),
        Hue::Teal => own(0x0094_e2d5, 0x0017_9299),
        Hue::Pink => own(0x00f5_c2e7, 0x00ea_76cb),
        Hue::Sky => own(0x0089_dceb, 0x0004_a5e5),
    }
}

/// The color between `from` and `to`, `at` being 0 to 1.
#[allow(clippy::many_single_char_names)] // Red, green, blue, twice.
pub(crate) fn mix(from: impl Into<Color>, to: impl Into<Color>, at: f32) -> Color {
    let (from, to) = (from.into(), to.into());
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

/// How far two colors are in brightness, from 1 (the same) to 21 (black on
/// white), as WCAG 2 counts it; `None` when only the terminal knows one of
/// them.
pub(crate) fn contrast(one: impl Into<Color>, other: impl Into<Color>) -> Option<f32> {
    let light = |color: Color| {
        let Color::Rgb(r, g, b) = color else {
            return None;
        };
        let part = |byte: u8| {
            let value = f32::from(byte) / 255.0;
            if value <= 0.039_28 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        Some(0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b))
    };
    let (one, other) = (light(one.into())?, light(other.into())?);
    Some((one.max(other) + 0.05) / (one.min(other) + 0.05))
}

/// `color`, or the nearest to it that can be read on `ground`: moved toward
/// white on a dark theme and toward black on a light one, which keeps its
/// hue, until its [`contrast`] is `least`. A color only the terminal knows is
/// left as it is.
pub(crate) fn readable(color: impl Into<Color>, ground: impl Into<Color>, least: f32) -> Color {
    let (color, ground) = (color.into(), ground.into());
    if contrast(color, ground).is_none() {
        return color;
    }
    let far = if on_light() {
        Color::Rgb(0, 0, 0)
    } else {
        Color::Rgb(0xff, 0xff, 0xff)
    };
    let mut nearest = color;
    for step in 0..=16_u8 {
        nearest = mix(color, far, f32::from(step) / 16.0);
        if contrast(nearest, ground).is_none_or(|ratio| ratio >= least) {
            break;
        }
    }
    nearest
}

pub(crate) fn fg(color: impl Into<Color>) -> Style {
    Style::new().fg(color.into())
}

pub(crate) fn bold(color: impl Into<Color>) -> Style {
    fg(color).add_modifier(Modifier::BOLD)
}

/// A filled badge, such as the mode on the status line.
pub(crate) fn badge(color: impl Into<Color>) -> Style {
    Style::new()
        .fg(BASE.into())
        .bg(color.into())
        .add_modifier(Modifier::BOLD)
}

/// Gives the theme's own background to every cell that has none, and its text
/// color to text that has none, but where `foreign` says that another
/// program's screen is: it keeps its own colors.
pub(crate) fn paint(buffer: &mut Buffer, palette: &Palette, foreign: impl Fn(Position) -> bool) {
    let area = buffer.area;
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let at = Position::new(x, y);
            if foreign(at) {
                continue;
            }
            let cell = &mut buffer[(x, y)];
            if cell.bg == Color::Reset {
                cell.bg = palette.base;
            }
            if cell.fg == Color::Reset {
                cell.fg = palette.text;
            }
        }
    }
}

/// How far a color behind a window goes toward the ground.
const FADED: f32 = 0.6;

/// Fades every cell but those of `lit` toward the ground, for the window that
/// is there. A terminal told to show no color dims them itself. `ground` says
/// which palette is under a cell: the colors of another program's screen fade
/// toward what that screen is drawn on.
pub(crate) fn fade(
    buffer: &mut Buffer,
    lit: Rect,
    colorless: bool,
    ground: impl Fn(Position) -> Palette,
) {
    // The last line speaks for the window: it stays as it is.
    let mut area = buffer.area;
    area.height = area.height.saturating_sub(1);
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let at = Position::new(x, y);
            if lit.contains(at) {
                continue;
            }
            let palette = ground(at);
            let cell = &mut buffer[(x, y)];
            let text = exact(cell.fg).unwrap_or(match cell.fg {
                Color::Reset => palette.text,
                // One of the sixteen the terminal alone knows.
                _ => palette.dim,
            });
            cell.fg = mix(text, palette.base, FADED);
            if cell.bg != Color::Reset {
                let under = exact(cell.bg).unwrap_or(palette.dim);
                cell.bg = mix(under, palette.base, FADED);
            }
            cell.modifier.remove(Modifier::BOLD);
            if colorless {
                cell.modifier.insert(Modifier::DIM);
            }
        }
    }
}

/// Takes every color away, for a terminal told to show none. Left there, each
/// would be written as an empty sequence, which also ends bold and the rest.
/// A label is then told by its reversed ground.
pub(crate) fn uncolor(buffer: &mut Buffer) {
    for cell in &mut buffer.content {
        if cell.bg != Color::Reset && cell.modifier.contains(Modifier::BOLD) {
            cell.modifier.insert(Modifier::REVERSED);
        }
        cell.fg = Color::Reset;
        cell.bg = Color::Reset;
    }
}

/// The red, green and blue of a color, unless only the terminal knows them.
fn exact(color: Color) -> Option<Color> {
    let Color::Indexed(n) = color else {
        return matches!(color, Color::Rgb(..)).then_some(color);
    };
    let level = |n: u8| if n == 0 { 0 } else { 55 + n * 40 };
    match n {
        0..=15 => None,
        16..=231 => {
            let n = n - 16;
            Some(Color::Rgb(level(n / 36), level(n / 6 % 6), level(n % 6)))
        }
        232..=255 => {
            let gray = 8 + (n - 232) * 10;
            Some(Color::Rgb(gray, gray, gray))
        }
    }
}

/// A theme that can be chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    /// What `tui.json`, `config.lua` and `theme set` write.
    pub id: String,
    /// What the picker shows.
    pub name: String,
    /// The colors when the terminal is dark.
    pub dark: Palette,
    /// The colors when the terminal is light; the same as `dark` unless the
    /// theme follows the terminal.
    pub light: Palette,
    /// Why it cannot be chosen, when it cannot. Its colors are then the
    /// default ones.
    pub unavailable: Option<&'static str>,
}

/// One line of a list of themes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The theme it stands for; `None` for the line that says Rex is missing.
    pub index: Option<usize>,
    /// What is written: the name and, when it cannot be chosen, why.
    pub text: String,
    /// Whether it can be chosen.
    pub available: bool,
}

/// The lines of a list of themes. Without Rex, its three entries are one
/// greyed line that cannot be chosen; with Rex, each stays as it is.
#[must_use]
pub fn rows(themes: &[Theme]) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut said = false;
    for (index, theme) in themes.iter().enumerate() {
        if theme.unavailable == Some(rex::NOT_FOUND) {
            if !said {
                said = true;
                rows.push(Row {
                    index: None,
                    text: "Rex themes · Rex.app not found".to_owned(),
                    available: false,
                });
            }
            continue;
        }
        let text = theme.unavailable.map_or_else(
            || theme.name.clone(),
            |why| format!("{} · {why}", theme.name),
        );
        rows.push(Row {
            index: Some(index),
            text,
            available: theme.unavailable.is_none(),
        });
    }
    rows
}

impl Theme {
    /// A theme with one palette, whatever the terminal.
    pub(crate) fn one(id: &str, name: &str, palette: Palette) -> Self {
        Self::pair(id, name, palette, palette)
    }

    pub(crate) fn pair(id: &str, name: &str, dark: Palette, light: Palette) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            dark,
            light,
            unavailable: None,
        }
    }

    /// Listed, but not to be chosen.
    pub(crate) fn missing(id: &str, name: &str, why: &'static str) -> Self {
        Self {
            unavailable: Some(why),
            ..Self::pair(id, name, palettes::CLASSIC, palettes::LATTE)
        }
    }

    /// Its colors on a terminal of this appearance.
    pub fn palette(&self, terminal: Appearance) -> Palette {
        match terminal {
            Appearance::Dark => self.dark,
            Appearance::Light => self.light,
        }
    }
}

/// Every theme that can be chosen, the default first: what volee ships, then
/// what an installed Rex.app has.
pub fn all(rex: &[Theme]) -> Vec<Theme> {
    let mut themes = vec![Theme::pair(
        AUTO,
        "Follow the terminal",
        palettes::CLASSIC,
        palettes::LATTE,
    )];
    themes.extend(
        palettes::SHIPPED
            .iter()
            .map(|(id, name, palette)| Theme::one(id, name, *palette)),
    );
    themes.extend_from_slice(rex);
    themes
}

/// The theme being looked at, and what decides how it is drawn.
#[derive(Clone, Debug)]
pub struct Look {
    /// The themes of an installed Rex.app, empty without one.
    pub rex: Vec<Theme>,
    /// The theme chosen with the picker, or `config.lua`'s.
    pub theme: String,
    /// What `config.lua` sets, unless one was chosen over it.
    pub config: Option<String>,
    /// Whose background is shown.
    pub background: Background,
    /// What the terminal said of its own background.
    pub terminal: Appearance,
    /// The colors it said, when it did.
    pub told: Option<Colours>,
    /// Whether the terminal is told to show no color (`NO_COLOR`).
    pub colorless: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            rex: Vec::new(),
            theme: AUTO.to_owned(),
            config: None,
            background: Background::default(),
            terminal: Appearance::default(),
            told: None,
            colorless: false,
        }
    }
}

impl Look {
    /// From `config.lua`'s `theme` and the choice kept by the picker.
    pub fn new(
        config: Option<String>,
        saved: &settings::Settings,
        rex: Vec<Theme>,
        terminal: Appearance,
    ) -> Self {
        let theme = config
            .clone()
            .or_else(|| saved.theme.clone())
            .unwrap_or_else(|| AUTO.to_owned());
        Self {
            rex,
            theme,
            config,
            background: saved.background,
            terminal,
            told: None,
            colorless: false,
        }
    }

    /// Every theme that can be chosen.
    pub fn themes(&self) -> Vec<Theme> {
        all(&self.rex)
    }

    /// The colors to draw with; a theme that is not known, or not available,
    /// follows the terminal.
    pub fn palette(&self) -> Palette {
        let themes = self.themes();
        themes
            .iter()
            .find(|theme| theme.id == self.theme && theme.unavailable.is_none())
            .unwrap_or(&themes[0])
            .palette(self.terminal)
    }

    /// Colors close to the terminal's own, for what another program shows.
    pub(crate) fn on_terminal(&self) -> Palette {
        if self.painted() {
            all(&[])[0].palette(self.terminal)
        } else {
            self.palette()
        }
    }

    /// The text and the ground another program's screen is drawn with where it chooses
    /// none: the terminal's own, and the theme's for a `themed` one while the theme
    /// paints its ground.
    pub(crate) fn colours(&self, themed: bool) -> Colours {
        let palette = if themed && self.painted() {
            self.palette()
        } else if let Some(told) = self.told {
            return told;
        } else {
            // Close to the terminal's: it did not say.
            self.on_terminal()
        };
        let bytes = |color| match color {
            Color::Rgb(r, g, b) => Some((r, g, b)),
            _ => None,
        };
        match (bytes(palette.text), bytes(palette.base)) {
            (Some(text), Some(ground)) => Colours { text, ground },
            _ => Colours::default(),
        }
    }

    /// What to say when the theme chosen cannot be had.
    pub fn refused(&self) -> Option<String> {
        let themes = self.themes();
        let why = match themes.iter().find(|theme| theme.id == self.theme) {
            Some(theme) => theme.unavailable?,
            None => "unknown",
        };
        Some(format!(
            "theme \"{}\": {why}, following the terminal",
            self.theme
        ))
    }

    /// The line of the theme in use, the first when it cannot be had.
    pub(crate) fn position(&self) -> usize {
        self.themes()
            .iter()
            .position(|t| t.id == self.theme && t.unavailable.is_none())
            .unwrap_or(0)
    }

    /// Where `key` moves the cursor of a list of themes from `at`, what cannot
    /// be chosen passed over; `None` for another key.
    pub(crate) fn moved(&self, at: usize, key: KeyCode) -> Option<usize> {
        let can: Vec<usize> = self
            .themes()
            .iter()
            .enumerate()
            .filter(|(_, theme)| theme.unavailable.is_none())
            .map(|(at, _)| at)
            .collect();
        let (first, last) = (*can.first()?, *can.last()?);
        Some(match key {
            KeyCode::Up | KeyCode::Char('k') => {
                can.iter().rev().find(|i| **i < at).map_or(last, |i| *i)
            }
            KeyCode::Down | KeyCode::Char('j') => {
                can.iter().find(|i| **i > at).map_or(first, |i| *i)
            }
            KeyCode::Char('g') => first,
            KeyCode::Char('G') => last,
            _ => return None,
        })
    }

    /// The other background.
    pub(crate) fn toggle_background(&mut self) {
        self.background = match self.background {
            Background::Terminal => Background::Theme,
            Background::Theme => Background::Terminal,
        };
    }

    /// Whose background is on screen, in words.
    pub(crate) fn background_words(&self) -> String {
        if self.background == Background::Theme {
            "the theme's".to_owned()
        } else if self.painted() {
            let terminal = match self.terminal {
                Appearance::Dark => "dark",
                Appearance::Light => "light",
            };
            format!("the theme's · this theme needs it on a {terminal} terminal")
        } else {
            "the terminal's · b if the text is hard to read".to_owned()
        }
    }

    /// Whether the theme's background is painted: asked for, or needed because
    /// a light theme cannot be read on a dark terminal, and the reverse.
    pub fn painted(&self) -> bool {
        self.background == Background::Theme || self.palette().appearance != self.terminal
    }
}

/// Asks the terminal whether its background is dark (OSC 11, then
/// `COLORFGBG`, then dark), and its text and its ground when it says them. Call it
/// before the terminal is read for keys.
pub fn detect(colorfgbg: Option<&str>) -> (Appearance, Option<Colours>) {
    let mut options = terminal_colorsaurus::QueryOptions::default();
    // A terminal that does not know the question still answers at once the
    // one sent with it; this bounds a slow link. An answer that comes later is read as
    // keys, so a loaded machine gets time.
    options.timeout = Duration::from_secs(1);
    let Ok(said) = terminal_colorsaurus::color_palette(options) else {
        return (from_colorfgbg(colorfgbg), None);
    };
    let appearance = match said.theme_mode() {
        terminal_colorsaurus::ThemeMode::Light => Appearance::Light,
        terminal_colorsaurus::ThemeMode::Dark => Appearance::Dark,
    };
    let colours = Colours {
        text: said.foreground.scale_to_8bit(),
        ground: said.background.scale_to_8bit(),
    };
    (appearance, Some(colours))
}

/// `COLORFGBG` is `fg;bg` in ANSI numbers; 7 and 15 are the light
/// backgrounds.
fn from_colorfgbg(value: Option<&str>) -> Appearance {
    match value.and_then(|v| v.rsplit(';').next()) {
        Some("7" | "15") => Appearance::Light,
        _ => Appearance::Dark,
    }
}

#[cfg(test)]
mod tests;
