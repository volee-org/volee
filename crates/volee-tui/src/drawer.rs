//! What is on screen (ADR 0071): one screen, drawn as a tree or as a list, and
//! at most one of the three windows over it, which are called drawers here.
//!
//! [`App::open_drawer`] opens one and [`App::close_drawer`] closes it: nothing
//! else changes which one is open, and [`App::drawer`] says it. Its frame and
//! the room inside are [`frame`]: the drawers draw only what they show.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;

use crate::app::{App, Effect, Zone};
use crate::draw::{put, windows};
use crate::theme::{self, bold, fg};

/// How the only screen shows the agents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Lead, missions, workers, subagents.
    #[default]
    Tree,
    /// One line per agent.
    List,
}

impl Shape {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Tree => "Tree",
            Self::List => "All",
        }
    }
}

/// A window over the tree or the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawer {
    /// What waits for the person, then what is to read.
    Messages,
    /// What was done, newest first.
    Journal,
    /// The worktrees of the known repositories.
    Worktrees,
}

impl Drawer {
    /// In the order they are named everywhere.
    pub(crate) const ALL: [Self; 3] = [Self::Messages, Self::Journal, Self::Worktrees];

    /// Its title.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Messages => "Messages",
            Self::Journal => "Journal",
            Self::Worktrees => "Worktrees",
        }
    }

    /// The key that opens it, and closes it.
    pub(crate) fn key(self) -> char {
        match self {
            Self::Messages => 'M',
            Self::Journal => 'J',
            Self::Worktrees => 'W',
        }
    }
}

/// The drawer that is open. Only this module changes it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Drawers {
    open: Option<Drawer>,
}

impl App {
    /// The drawer over the tree or the list, if one is.
    pub(crate) fn drawer(&self) -> Option<Drawer> {
        self.drawers.open
    }

    /// Whether `drawer` is open.
    pub(crate) fn drawn(&self, drawer: Drawer) -> bool {
        self.drawer() == Some(drawer)
    }

    /// Whether the screen is of this shape, with no drawer over it: the keys
    /// are those of the tree, or of the list.
    pub(crate) fn uncovered(&self, shape: Shape) -> bool {
        self.shape == shape && self.drawer().is_none()
    }

    /// The name of what is on screen.
    pub(crate) fn named(&self) -> &'static str {
        self.drawer().map_or(self.shape.name(), Drawer::name)
    }

    /// Opens `drawer`, in the place of another one, and reads what it shows.
    pub(crate) fn open_drawer(&mut self, drawer: Drawer) -> Option<Effect> {
        self.drawers.open = Some(drawer);
        self.opened = true;
        self.zone = Zone::View;
        self.entered()
    }

    /// Closes the drawer: the tree or the list is under it.
    pub(crate) fn close_drawer(&mut self) {
        self.drawers.open = None;
    }

    /// Draws the agents as a tree or as a list, and remembers it.
    pub(crate) fn turn_into(&mut self, shape: Shape) {
        self.shape = shape;
        self.kept.shape = Some(shape);
        self.opened = true;
    }

    /// The shape and the drawer, to compare what is on screen.
    #[cfg(test)]
    pub(crate) fn whats_on(&self) -> (Shape, Option<Drawer>) {
        (self.shape, self.drawer())
    }

    /// The tree or the list with no drawer, as if volee had opened there.
    #[cfg(test)]
    pub(crate) fn put_shape(&mut self, shape: Shape) {
        self.shape = shape;
        self.drawers.open = None;
    }

    /// The drawer on screen, with nothing read and nothing selected for it.
    #[cfg(test)]
    pub(crate) fn put_drawer(&mut self, drawer: Drawer) {
        self.drawers.open = Some(drawer);
    }
}

/// Under these sizes a drawer has the whole screen, but its first and its last
/// line.
const SMALL: (u16, u16) = (100, 30);

/// From this many columns on, a drawer stops growing: a longer line is harder to
/// read.
const LARGE: u16 = 160;

/// Where a drawer is on a screen of `area`, its frame included.
pub(crate) fn place(area: Rect) -> Rect {
    if area.width < SMALL.0 || area.height < SMALL.1 {
        let height = area.height.saturating_sub(2);
        return Rect::new(area.x, area.y + 1, area.width, height);
    }
    let (width, height) = if area.width >= LARGE {
        (156, area.height.saturating_sub(4).min(40))
    } else {
        (area.width - 8, area.height - 4)
    };
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

/// The room for what a drawer shows, in the frame at `at`: two columns of air on
/// each side, and no line lost.
pub(crate) fn room(at: Rect) -> Rect {
    Rect::new(
        at.x + 3.min(at.width),
        at.y + 1.min(at.height),
        at.width.saturating_sub(6),
        at.height.saturating_sub(2),
    )
}

/// Draws the frame of `drawer` over a screen of `area`, and returns the room
/// inside: its title and the two others with their keys on the top border,
/// `keys` (`j choose   ↵ open`) on the bottom one. What does not fit on a border
/// is left out whole, the last keys first.
#[cfg_attr(not(test), expect(dead_code, reason = "drawn in the next step"))]
pub(crate) fn frame(buffer: &mut Buffer, area: Rect, drawer: Drawer, keys: &str) -> Rect {
    let at = place(area);
    windows::open_at(buffer, at, drawer.name());
    let end = at.right().saturating_sub(2);
    let mut x = at.x + 2 + columns(drawer.name()) + 3;
    let closes = " esc close ";
    let close_at = end.saturating_sub(columns(closes));
    for other in Drawer::ALL.into_iter().filter(|other| *other != drawer) {
        let words = format!(" {} {} ", other.key(), other.name());
        if x + columns(&words) + 1 > close_at {
            break;
        }
        border_keys(buffer, x, at.y, columns(&words), &words);
        x += columns(&words) + 1;
    }
    if close_at >= x {
        border_keys(buffer, close_at, at.y, columns(closes), closes);
    }
    let mut keys = keys.trim();
    let most = usize::from(at.width.saturating_sub(6));
    while keys.width() > most {
        keys = keys.rfind("   ").map_or("", |cut| keys[..cut].trim_end());
    }
    if !keys.is_empty() && at.height > 1 {
        let words = format!(" {keys} ");
        border_keys(buffer, at.x + 2, at.bottom() - 1, columns(&words), &words);
    }
    room(at)
}

fn columns(text: &str) -> u16 {
    u16::try_from(text.width()).unwrap_or(u16::MAX)
}

/// Keys and what they do, on a border.
fn border_keys(buffer: &mut Buffer, x: u16, y: u16, width: u16, words: &str) {
    put(buffer, x, y, width, words, fg(theme::DIM));
    windows::keys(buffer, x, y, width, words);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four sizes every screen is tried at.
    const SIZES: [(u16, u16); 4] = [(280, 84), (200, 56), (120, 40), (80, 24)];

    fn drawn(size: (u16, u16), drawer: Drawer, keys: &str) -> (Vec<String>, Rect, Rect) {
        let area = Rect::new(0, 0, size.0, size.1);
        let mut buffer = Buffer::empty(area);
        let room = frame(&mut buffer, area, drawer, keys);
        let lines = (0..area.height)
            .map(|y| (0..area.width).map(|x| buffer[(x, y)].symbol()).collect())
            .collect();
        (lines, place(area), room)
    }

    #[test]
    fn a_drawer_leaves_the_first_and_the_last_line_at_every_size() {
        let sizes = SIZES
            .map(|(width, height)| place(Rect::new(0, 0, width, height)))
            .map(|at| (at.width, at.height, at.x, at.y));
        assert_eq!(
            sizes,
            [
                (156, 40, 62, 22),
                (156, 40, 22, 8),
                (112, 36, 4, 2),
                (80, 22, 0, 1)
            ]
        );
        for width in 30..300 {
            for height in 10..90 {
                let area = Rect::new(0, 0, width, height);
                let (at, room) = (place(area), room(place(area)));
                assert!(at.y >= 1 && at.bottom() < area.bottom(), "{width}x{height}");
                assert!(at.right() <= area.right(), "{width}x{height}");
                assert_eq!(at.intersection(room), room, "{width}x{height}");
                assert!(!room.is_empty(), "{width}x{height}");
            }
        }
    }

    #[test]
    fn the_border_names_the_three_drawers_and_how_to_close() {
        for size in SIZES {
            for drawer in Drawer::ALL {
                let (lines, at, _) = drawn(size, drawer, "j choose   ↵ open");
                let top = &lines[usize::from(at.y)];
                for other in Drawer::ALL {
                    let key = format!("{} {}", other.key(), other.name());
                    assert!(top.contains(other.name()), "{size:?}: {top}");
                    assert_eq!(top.contains(&key), other != drawer, "{size:?}: {top}");
                }
                assert!(top.contains("esc close"), "{size:?}: {top}");
                let foot = &lines[usize::from(at.bottom() - 1)];
                assert!(foot.contains(" j choose   ↵ open "), "{size:?}: {foot}");
            }
        }
    }

    #[test]
    fn a_key_that_does_not_fit_is_left_out_whole() {
        let many = (0..30).map(|n| format!("k{n} does-{n}"));
        let many: Vec<String> = many.collect();
        let (lines, at, _) = drawn((80, 24), Drawer::Journal, &many.join("   "));
        let foot = &lines[usize::from(at.bottom() - 1)];
        let shown = foot.split("   ").count();
        assert!(foot.contains(&format!(" {} ", many[..shown].join("   "))));
        assert!(foot.starts_with('╚') && foot.ends_with('╝'), "{foot}");
    }

    #[test]
    fn what_covers_the_screen_changes_neither_its_shape_nor_what_is_remembered() {
        let mut app = App::new("volee");
        app.turn_into(Shape::List);
        for drawer in Drawer::ALL {
            app.open_drawer(drawer);
            assert!(app.drawn(drawer) && !app.uncovered(Shape::List));
            assert_eq!(app.kept.shape, Some(Shape::List));
        }
        app.close_drawer();
        assert!(app.uncovered(Shape::List) && !app.uncovered(Shape::Tree));
    }
}
