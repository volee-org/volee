//! The head of the agent's bird on its card: one line, three columns, before the
//! first words. It ties the card to the same agent among the birds and in Messages
//! (ADR 0054). Its colors are those the daemon chose (ADR 0062): the screen picks
//! none. It never moves and says nothing of a state. Without true colors it is
//! absent, and so it is on a card too narrow for it.

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Style};
use volee_proto::ui::UiAgent;

use crate::app::App;

/// The columns of the head and of the blank after it.
pub(super) const WIDE: u16 = 4;
/// The columns of text a card keeps beside it, at least.
const LEAST: u16 = 12;

/// Whether a card with `text` columns of words has the head.
pub(super) fn shown(app: &App, text: u16) -> bool {
    !app.look.colorless && app.aviary.fineness().is_some() && text > LEAST
}

/// Its nape in the color of its mission, its eye on its own color, its beak. A
/// pale cap is the same as on its bird: its coat is worn twice in its mission.
pub(super) fn draw(app: &App, own: &mut Buffer, (x, y): (u16, u16), agent: &UiAgent) {
    let worn = app.feathers(agent);
    let coat = Color::from_u32(worn.coat);
    let nape = worn.scarf.map_or(coat, Color::from_u32);
    let cap = Color::Rgb(0xf5, 0xf0, 0xe6);
    let back = match (worn.cap, worn.scarf.is_some()) {
        (true, _) => ("▀", Style::new().fg(cap).bg(nape)),
        (false, true) => ("▄", Style::new().fg(nape).bg(coat)),
        (false, false) => ("█", Style::new().fg(coat)),
    };
    let eye = Style::new().fg(Color::Rgb(0x14, 0x10, 0x1f)).bg(coat);
    let beak = Style::new().fg(Color::Rgb(0xf9, 0xd5, 0x8c));
    for (at, (symbol, style)) in [back, ("•", eye), ("▸", beak)].into_iter().enumerate() {
        let x = x + u16::try_from(at).unwrap_or(0);
        if x < own.area.right() && y < own.area.bottom() {
            own[(x, y)].set_symbol(symbol).set_style(style);
        }
    }
}
