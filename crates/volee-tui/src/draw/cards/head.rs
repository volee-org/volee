//! A TRIAL, shown to the person before anything is decided: the head of the agent's
//! bird on its card, so that the same agent is known in the tree, the list and the
//! view of the birds (ADR 0054). Its colors are those the daemon chose (ADR 0062).
//! Still, never animated, and absent without true colors. `VOLEE_TRIAL_HEAD` chooses
//! it for a capture: `1` on the frame, `2` inside the card; unset, there is none.

use std::sync::OnceLock;

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Style};
use volee_proto::ui::UiAgent;

use crate::app::App;
use crate::portrait::{self, Crop};

/// Where the head is tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trial {
    None,
    /// One line, three columns, before the first words of the card.
    Frame,
    /// The photo of Messages, two lines, inside the card.
    Inside,
}

pub(super) fn trial(app: &App) -> Trial {
    static ASKED: OnceLock<Trial> = OnceLock::new();
    let asked = *ASKED.get_or_init(|| match std::env::var("VOLEE_TRIAL_HEAD").as_deref() {
        Ok("1") => Trial::Frame,
        Ok("2") => Trial::Inside,
        _ => Trial::None,
    });
    if app.look.colorless || app.aviary.fineness().is_none() {
        return Trial::None;
    }
    asked
}

/// The columns of the head on a frame, and of the blank after it.
pub(super) const ON_FRAME: u16 = 4;

/// Its nape in the color of its mission, its eye on its own color, its beak.
pub(super) fn on_frame(app: &App, own: &mut Buffer, x: u16, agent: &UiAgent) {
    let row = 1;
    let worn = app.feathers(agent);
    let coat = Color::from_u32(worn.coat);
    let nape = worn.scarf.map_or(coat, Color::from_u32);
    let cap = Color::Rgb(0xf5, 0xf0, 0xe6);
    let (back, back_style) = match (worn.cap, worn.scarf.is_some()) {
        (true, _) => ("▀", Style::new().fg(cap).bg(nape)),
        (false, true) => ("▄", Style::new().fg(nape).bg(coat)),
        (false, false) => ("█", Style::new().fg(coat)),
    };
    let eye = Style::new().fg(Color::Rgb(0x14, 0x10, 0x1f)).bg(coat);
    let beak = Style::new().fg(Color::Rgb(0xf9, 0xd5, 0x8c));
    for (at, (symbol, style)) in [(back, back_style), ("•", eye), ("▸", beak)]
        .into_iter()
        .enumerate()
    {
        let x = x + u16::try_from(at).unwrap_or(0);
        if x < own.area.right() {
            own[(x, row)].set_symbol(symbol).set_style(style);
        }
    }
}

/// The photo of Messages: the head on two lines where the terminal draws eight
/// pixels in a character, else head and chest on three.
fn crop(app: &App) -> Crop {
    match app.aviary.fineness() {
        Some(crate::birds::Fineness::Octant) => Crop::Head,
        _ => Crop::Bust,
    }
}

/// The columns the photo takes at the right of the first rows of a card, and how
/// many rows; nothing when the card is too small for it.
pub(super) fn inside_of(app: &App, width: u16, height: u16) -> Option<(u16, u16)> {
    let (wide, high) = crop(app).size();
    (width >= 28 && height >= high + 2).then_some((wide + 1, high))
}

/// The photo at the top right, inside the frame.
pub(super) fn inside(app: &App, own: &mut Buffer, agent: &UiAgent) {
    let area = own.area;
    let Some((wide, _)) = inside_of(app, area.width, area.height) else {
        return;
    };
    let at = (area.right() - 1 - wide, 1);
    portrait::draw(app, own, at, &agent.session_id, crop(app), 0.0);
}
