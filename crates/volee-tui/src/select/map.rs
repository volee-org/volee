//! Where the last drawing put its panels, and how their lines follow one
//! another. The drawing notes it as it goes; the selection reads it to stay
//! inside one panel, without the frames, and to give a line that was cut to
//! fit back in one piece.

use std::cell::RefCell;
use std::sync::Arc;

use ratatui::layout::{Position, Rect};
use unicode_width::UnicodeWidthStr;

/// Ends a line that goes on under itself, cut at a space: neither it nor
/// [`CUT`] takes a column, and [`crate::draw::put`] writes neither.
pub(crate) const SPACE: char = '\u{200b}';
/// Ends a line cut in the middle of a word.
pub(crate) const CUT: char = '\u{2060}';

/// How a line goes on under itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Joint {
    /// Cut at a space.
    Space,
    /// Cut inside a word, blanks around the cut being the panel's.
    Cut,
    /// A terminal's own wrap: the two rows are one, cell for cell.
    Exact,
}

/// A room of its own: its frame, and what is inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Panel {
    pub(super) outer: Rect,
    pub(super) inner: Rect,
}

/// Everything noted during one drawing; what came last is on top.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Map {
    panels: Vec<Panel>,
    joints: Vec<(Position, Joint)>,
    /// What volee drew inside a panel that is not its text, with the number of
    /// panels noted before it: one that came later covers it.
    marks: Vec<(usize, Rect)>,
    /// The panels that show the screen of a program, and the column after the
    /// last one of that screen: it may be narrower than its panel.
    screens: Vec<(Panel, u16)>,
    /// Where the program says a cell leads.
    links: Vec<(Position, Arc<str>)>,
}

impl Map {
    /// The panel on top at `at`.
    pub(super) fn top(&self, at: Position) -> Option<Panel> {
        let holds = |panel: &&Panel| panel.outer.contains(at);
        self.panels.iter().rev().find(holds).copied()
    }

    pub(super) fn has(&self, panel: Panel) -> bool {
        self.panels.contains(&panel)
    }

    pub(super) fn marked(&self, at: Position) -> bool {
        let above = self.panels.iter().rposition(|p| p.outer.contains(at));
        let under = above.map_or(0, |index| index + 1);
        self.marks
            .iter()
            .any(|(panels, mark)| *panels >= under && mark.contains(at))
    }

    /// How the row `y` of `panel` goes on, when it does.
    pub(super) fn joint(&self, panel: Panel, y: u16) -> Option<Joint> {
        self.joints
            .iter()
            .rev()
            .find(|(at, _)| at.y == y && panel.inner.contains(*at) && self.top(*at) == Some(panel))
            .map(|(_, joint)| *joint)
    }

    /// The column after the last one a line of `panel` can reach.
    pub(super) fn edge(&self, panel: Panel) -> u16 {
        let of = |(screen, _): &&(Panel, u16)| *screen == panel;
        let screen = self.screens.iter().rev().find(of);
        screen.map_or(panel.inner.right(), |(_, edge)| *edge)
    }

    /// Where the program says the cell `at` of `panel` leads.
    pub(super) fn link(&self, panel: Panel, at: Position) -> Option<&Arc<str>> {
        let link = self.links.iter().rev().find(|(cell, _)| *cell == at)?;
        (panel.inner.contains(at) && self.top(at) == Some(panel)).then_some(&link.1)
    }
}

thread_local! {
    // Of the thread that draws, like the palette.
    static DRAWN: RefCell<Map> = RefCell::default();
}

/// Starts a drawing over.
pub(crate) fn clear() {
    DRAWN.take();
}

/// What the drawing that just ended noted.
pub(crate) fn taken() -> Map {
    DRAWN.take()
}

/// Notes a panel with a frame around it.
pub(crate) fn framed(outer: Rect, inner: Rect) {
    DRAWN.with_borrow_mut(|map| map.panels.push(Panel { outer, inner }));
}

/// Notes a panel with no frame.
pub(crate) fn bare(area: Rect) {
    framed(area, area);
}

/// Notes a panel with no frame that shows the screen of a program, `columns`
/// wide.
pub(crate) fn screen(area: Rect, columns: u16) {
    bare(area);
    let edge = area.x + columns.min(area.width);
    let panel = Panel {
        outer: area,
        inner: area,
    };
    DRAWN.with_borrow_mut(|map| map.screens.push((panel, edge)));
}

/// Notes that the program says the cell at `x`, `y` leads to `target` (OSC 8).
pub(crate) fn link(x: u16, y: u16, target: &Arc<str>) {
    let link = (Position::new(x, y), Arc::clone(target));
    DRAWN.with_borrow_mut(|map| map.links.push(link));
}

/// Notes something of volee's own inside a panel that shows another
/// program's screen.
pub(crate) fn mark(area: Rect) {
    DRAWN.with_borrow_mut(|map| map.marks.push((map.panels.len(), area)));
}

/// Notes that the line whose last cell is at `x`, `y` goes on under itself.
pub(crate) fn joint(x: u16, y: u16, joint: Joint) {
    DRAWN.with_borrow_mut(|map| map.joints.push((Position::new(x, y), joint)));
}

/// `text` without the mark that says how it goes on, and what that mark was.
pub(crate) fn unmarked(text: &str) -> (&str, Option<Joint>) {
    if let Some(text) = text.strip_suffix(SPACE) {
        (text, Some(Joint::Space))
    } else if let Some(text) = text.strip_suffix(CUT) {
        (text, Some(Joint::Cut))
    } else {
        (text, None)
    }
}

/// Notes the joint of a line written up to the column `end`, unless it was
/// shortened to fit.
pub(crate) fn wrote(end: u16, y: u16, text: &str, width: u16, how: Option<Joint>) {
    if let Some(how) = how
        && end > 0
        && text.width() <= usize::from(width)
    {
        joint(end - 1, y, how);
    }
}
