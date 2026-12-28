//! Selecting text with the mouse (ADR 0048).
//!
//! volee reads the mouse, so the terminal cannot select: volee does it. This
//! layer sits between the terminal and the interface. It works on the last
//! screen drawn and knows nothing of what that screen is about, so it is the
//! same in every view and over another program's screen.
//!
//! A press is held back until the button comes up: without a move it is the
//! click it always was, with one it was a selection. Meanwhile the panel is
//! shown as it was at the press, so that what is copied is what is seen.

mod address;
pub(crate) mod desk;
pub(crate) mod map;
pub(crate) mod text;

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;
use ratatui::style::Modifier;

use map::Map;
use text::{Picture, Range, Region, before};

/// How far apart two presses are still a double click.
const DOUBLE_MS: i64 = 400;
/// Two presses this close are one: the contact of a button that bounces.
const BOUNCE_MS: i64 = 30;
/// How long after it was shown an address read over several rows can be asked
/// for: once it could be read, and while the bottom line still says it.
const AGREED_MS: std::ops::RangeInclusive<i64> = 500..=5_000;
/// What a right click on an address says. Some terminals call ctrl+click one,
/// and keep the ctrl to themselves.
const RIGHT: &str = "this terminal sent a right click: alt+click opens an address";

/// What a mouse event comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    /// Nothing more to do.
    Kept,
    /// It is the interface's.
    Pass(MouseEvent),
    /// This was selected.
    Copy(String),
    /// This web address was asked for.
    Open(String),
    /// Why nothing was opened.
    Say(Cow<'static, str>),
}

/// What a selection grows by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Character,
    Word,
    Line,
}

/// The button is down.
#[derive(Debug)]
struct Held {
    down: MouseEvent,
    picture: Picture,
    region: Option<Region>,
    unit: Unit,
    /// What the press alone selects.
    anchor: Option<Range>,
    range: Option<Range>,
    /// The pointer left the cell of the press: this is no click.
    moved: bool,
    /// The press is the bounce of the one before, whose click was done.
    again: bool,
    /// The address this click was told it would open.
    agreed: Option<String>,
}

/// An address read over several rows that nothing proves: what is lit is it,
/// and the same click again opens it. It holds as long as it stays lit.
#[derive(Debug)]
struct Offer {
    address: String,
    at: Position,
    when: i64,
}

/// What was selected, still lit.
#[derive(Debug)]
struct Lit {
    picture: Picture,
    region: Region,
    cells: Vec<Position>,
}

#[derive(Clone, Copy, Debug)]
struct Tap {
    at: Position,
    when: i64,
    count: u8,
}

/// The selection, across the frames.
#[derive(Debug, Default)]
pub(crate) struct Select {
    drawn: Option<Picture>,
    held: Option<Held>,
    lit: Option<Lit>,
    offer: Option<Offer>,
    tap: Option<Tap>,
    /// What the release of the right button comes to.
    right: Option<Act>,
}

fn place(mouse: MouseEvent) -> Position {
    Position::new(mouse.column, mouse.row)
}

/// Whether the click asks for the address under it.
fn asks(mouse: MouseEvent) -> bool {
    mouse
        .modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

/// Whether the pointer is where it was, but for a hand that trembles.
fn near(a: Position, b: Position) -> bool {
    a.x.abs_diff(b.x) <= 1 && a.y.abs_diff(b.y) <= 1
}

impl Held {
    /// Whether the pointer going to `at` makes a selection of the press. A
    /// click on an address is held to less: next to nothing can be selected
    /// that close, and the address is what was asked for.
    fn leaves(&self, at: Position) -> bool {
        let from = place(self.down);
        self.moved
            || if asks(self.down) {
                !near(from, at)
            } else {
                from != at
            }
    }

    /// Takes the pointer to `at`: the selection goes there, and stops at the
    /// edges of its panel.
    fn reach(&mut self, at: Position) {
        let (Some(region), Some(anchor)) = (self.region, self.anchor) else {
            return;
        };
        let area = region.area;
        let at = if at.y < area.y {
            Position::new(area.x, area.y)
        } else if at.y >= area.bottom() {
            Position::new(area.right() - 1, area.bottom() - 1)
        } else {
            Position::new(at.x.clamp(area.x, area.right() - 1), at.y)
        };
        let at = self.picture.whole(region, at);
        let (from, to) = match self.unit {
            Unit::Character => None,
            Unit::Word => self.picture.word_at(region, at),
            Unit::Line => self.picture.line_at(region, at),
        }
        .unwrap_or((at, at));
        let first = if before(from, anchor.0) {
            from
        } else {
            anchor.0
        };
        let last = if before(anchor.1, to) { to } else { anchor.1 };
        self.range = Some((first, last));
    }
}

impl Select {
    /// The mouse did something.
    pub(crate) fn mouse(&mut self, mouse: MouseEvent, now: i64) -> Act {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => self.press(mouse, now),
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(held) = &mut self.held
                    && held.leaves(place(mouse))
                {
                    held.moved = true;
                    held.reach(place(mouse));
                }
                Act::Kept
            }
            MouseEventKind::Up(MouseButton::Left) => self.release(Some(place(mouse)), now),
            // On macOS a terminal may report ctrl+click as the right button.
            MouseEventKind::Down(MouseButton::Right) if self.held.is_none() => {
                self.right(mouse, now)
            }
            MouseEventKind::Drag(MouseButton::Right) if self.right.is_some() => Act::Kept,
            MouseEventKind::Up(MouseButton::Right) if self.right.is_some() => {
                self.right.take().unwrap_or(Act::Kept)
            }
            // No button is down any more: its release was lost, outside the
            // window for one.
            MouseEventKind::Moved if self.held.is_some() => self.release(None, now),
            MouseEventKind::Moved => Act::Kept,
            // What scrolls would no longer be what is being selected.
            _ if self.held.is_some() => Act::Kept,
            _ => {
                self.unlit();
                Act::Pass(mouse)
            }
        }
    }

    /// Nothing is lit any more, and what was offered goes with it.
    fn unlit(&mut self) {
        self.lit = None;
        self.offer = None;
    }

    /// What this click was told it would open, if it is the same click and
    /// what it was told is still in sight. The offer ends either way.
    fn agreed(&mut self, mouse: MouseEvent, now: i64) -> Option<String> {
        let still = self.lit.take().is_some();
        let offer = self.offer.take()?;
        (still
            && asks(mouse)
            && near(offer.at, place(mouse))
            && AGREED_MS.contains(&(now - offer.when)))
        .then_some(offer.address)
    }

    /// Opens the address under `at`, or says why not. One that may be the rows
    /// of a program read together is lit and said first: it opens when
    /// `agreed` is that very address.
    fn ask(
        &mut self,
        picture: Picture,
        region: Region,
        at: Position,
        agreed: Option<&str>,
        now: i64,
    ) -> Act {
        let found = picture.address_at(region, at);
        let split = matches!(&found, Err(why) if *why == address::SPLIT);
        let Some(join) = split.then(|| picture.joined(region, at)).flatten() else {
            return opened(found);
        };
        let address = match text::checked(&join.address) {
            Ok(address) => address,
            Err(why) => return Act::Say(why.into()),
        };
        if agreed == Some(address.as_str()) {
            return Act::Open(address);
        }
        let said = format!("the same click again opens all that is lit: {address}");
        self.lit = Some(Lit {
            picture,
            region,
            cells: join.cells,
        });
        self.offer = Some(Offer {
            address,
            at,
            when: now,
        });
        Act::Say(said.into())
    }

    /// The right button on an address: the click of a terminal that calls
    /// ctrl+click so. Anywhere else it is the interface's.
    fn right(&mut self, mouse: MouseEvent, now: i64) -> Act {
        let at = place(mouse);
        let Some((picture, region)) = self.drawn.as_ref().and_then(|picture| {
            let region = picture.region(at)?;
            Some((picture.clone(), region))
        }) else {
            return Act::Pass(mouse);
        };
        if !asks(mouse) && picture.address_at(region, at).is_err() {
            return Act::Pass(mouse);
        }
        let agreed = self.agreed(mouse, now);
        self.right = Some(if asks(mouse) {
            self.ask(picture, region, at, agreed.as_deref(), now)
        } else {
            Act::Say(RIGHT.into())
        });
        Act::Kept
    }

    fn press(&mut self, mouse: MouseEvent, now: i64) -> Act {
        self.right = None;
        let at = place(mouse);
        let bounce = self
            .tap
            .filter(|tap| near(tap.at, at) && (0..=BOUNCE_MS).contains(&(now - tap.when)));
        // A bounce answers nothing, and what was just offered stays.
        let agreed = if bounce.is_some() && self.offer.is_some() {
            None
        } else {
            self.agreed(mouse, now)
        };
        let Some(picture) = self.drawn.clone() else {
            return Act::Pass(mouse);
        };
        let again = self
            .tap
            .filter(|tap| tap.at == at && (0..=DOUBLE_MS).contains(&(now - tap.when)));
        let count =
            bounce.map_or_else(|| again.map_or(1, |tap| tap.count % 3 + 1), |tap| tap.count);
        self.tap = Some(Tap {
            at,
            when: now,
            count,
        });
        let unit = match count {
            _ if asks(mouse) => Unit::Character,
            2 => Unit::Word,
            3 => Unit::Line,
            _ => Unit::Character,
        };
        let region = picture.region(at);
        let range = region.and_then(|region| match unit {
            Unit::Character => None,
            Unit::Word => picture.word_at(region, at),
            Unit::Line => picture.line_at(region, at),
        });
        let anchor = range.or_else(|| {
            let at = picture.whole(region?, at);
            Some((at, at))
        });
        self.held = Some(Held {
            down: mouse,
            picture,
            region,
            unit,
            anchor,
            range,
            moved: false,
            again: bounce.is_some(),
            agreed,
        });
        Act::Kept
    }

    fn release(&mut self, at: Option<Position>, now: i64) -> Act {
        let Some(mut held) = self.held.take() else {
            return Act::Kept;
        };
        if let Some(at) = at
            && held.leaves(at)
        {
            held.reach(at);
        }
        if held.moved {
            // A press after a drag starts over.
            self.tap = None;
            self.unlit();
        }
        if held.again && !held.moved && held.unit == Unit::Character {
            return Act::Kept;
        }
        if let (Some(region), Some(range)) = (held.region, held.range) {
            let text = held.picture.text(region, range);
            if text.is_empty() {
                return Act::Kept;
            }
            self.lit = Some(Lit {
                cells: held.picture.cells(region, range),
                picture: held.picture,
                region,
            });
            return Act::Copy(text);
        }
        if held.moved || held.unit != Unit::Character {
            // From a frame, or a double click on a blank: the first one was
            // the click.
            return Act::Kept;
        }
        if !asks(held.down) {
            return Act::Pass(held.down);
        }
        match held.region {
            Some(region) => {
                let at = place(held.down);
                self.ask(held.picture, region, at, held.agreed.as_deref(), now)
            }
            None => Act::Say("no web address here".into()),
        }
    }

    /// A key or a paste came: it ends the selection. While the button is down
    /// the panel is a still picture, which no key may act on: `true` drops
    /// the key.
    pub(crate) fn typed(&mut self) -> bool {
        self.unlit();
        self.held.take().is_some()
    }

    /// The screen has another size: nothing of what was drawn holds.
    pub(crate) fn resized(&mut self) {
        *self = Self::default();
    }

    /// Whether something is selected, or about to be.
    #[cfg(test)]
    pub(crate) fn any(&self) -> bool {
        self.held.is_some() || self.lit.is_some()
    }

    /// Shows the selection on a screen just drawn.
    pub(crate) fn show(&mut self, buffer: &mut Buffer, map: Map) {
        let drawn = Picture {
            buffer: buffer.clone(),
            map,
        };
        // A panel that went away takes its selection with it.
        let gone = |region: Region| !drawn.map.has(region.panel);
        if self.held.as_ref().and_then(|h| h.region).is_some_and(gone) {
            self.held = None;
        }
        if self.lit.as_ref().is_some_and(|lit| gone(lit.region)) {
            self.lit = None;
        }
        if let Some(held) = &self.held
            && let Some(region) = held.region
        {
            let area = region.panel.outer;
            for y in area.top()..area.bottom() {
                for x in area.left()..area.right() {
                    let at = Position::new(x, y);
                    // Not what a window just opened over it.
                    if drawn.map.top(at) == Some(region.panel)
                        && held.picture.map.top(at) == Some(region.panel)
                    {
                        buffer[at] = held.picture.buffer[at].clone();
                    }
                }
            }
            if let Some(range) = held.range {
                light(buffer, &held.picture.cells(region, range), &drawn, region);
            }
        }
        let moved = self.lit.as_ref().is_some_and(|lit| {
            lit.cells.iter().any(|at| {
                drawn.buffer[*at].symbol() != lit.picture.buffer[*at].symbol()
                    || drawn.map.top(*at) != Some(lit.region.panel)
            })
        });
        if moved {
            self.lit = None;
        }
        if self.lit.is_none() {
            self.offer = None;
        }
        if let Some(lit) = &self.lit {
            light(buffer, &lit.cells, &drawn, lit.region);
        }
        self.drawn = Some(drawn);
    }
}

/// Opens the address found, if it is a safe one.
fn opened(found: Result<String, address::Why>) -> Act {
    match found.and_then(|address| text::checked(&address).map_err(Cow::Borrowed)) {
        Ok(address) => Act::Open(address),
        Err(why) => Act::Say(why),
    }
}

/// Inverts `cells`, where they are still the panel's.
fn light(buffer: &mut Buffer, cells: &[Position], drawn: &Picture, region: Region) {
    for at in cells {
        if drawn.map.top(*at) == Some(region.panel) {
            let cell = &mut buffer[*at];
            cell.modifier.toggle(Modifier::REVERSED);
        }
    }
}
