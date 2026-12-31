//! What is on screen (ADR 0071): one screen, drawn as a tree or as a list, and
//! at most one of the three windows over it, which are called drawers here.
//!
//! `App::open_drawer` opens one and `App::close_drawer` closes it: nothing
//! else changes which one is open, and `App::drawer` says it. Its frame and
//! the room inside are `frame`: the drawers draw only what they show.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use unicode_width::UnicodeWidthStr;

use crate::act::Mode;
use crate::app::{App, Effect, Zone};
use crate::draw::{put, windows};
use crate::sift::{Filter, Named};
use crate::theme::{self, fg};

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
            Self::List => "List",
        }
    }
}

/// A window over the tree or the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawer {
    /// What waits for the person.
    Messages,
    /// The finished work, one line each.
    ToReview,
    /// What was done, newest first.
    Journal,
    /// The worktrees of the known repositories.
    Worktrees,
    /// The closed missions, one line each.
    History,
}

impl Drawer {
    /// In the order they are named everywhere.
    pub(crate) const ALL: [Self; 5] = [
        Self::Messages,
        Self::ToReview,
        Self::Journal,
        Self::Worktrees,
        Self::History,
    ];

    /// Its title.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Messages => "Messages",
            Self::ToReview => "To review",
            Self::Journal => "Journal",
            Self::Worktrees => "Worktrees",
            Self::History => "History",
        }
    }

    /// The key that opens it, and closes it.
    pub(crate) fn key(self) -> char {
        match self {
            Self::Messages => 'M',
            Self::ToReview => 'R',
            Self::Journal => 'J',
            Self::Worktrees => 'W',
            Self::History => 'H',
        }
    }
}

/// The drawer that is open, and what it is over. Only this module changes them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Drawers {
    open: Option<Drawer>,
    under: Under,
    /// When a window was last closed.
    closed_at: Option<i64>,
}

/// What the tree or the list had when a drawer opened over it: a drawer moves the
/// selection for its own list, and closing it gives this back. The scroll, the
/// folds, the filter and the level are not touched meanwhile.
#[derive(Clone, Debug, Default)]
struct Under {
    selected: Option<String>,
    zone: Zone,
}

impl Drawers {
    /// The agent `was` goes on in the session `now`.
    pub(crate) fn follow(&mut self, was: &str, now: &str) {
        if self.under.selected.as_deref() == Some(was) {
            self.under.selected = Some(now.to_owned());
        }
    }

    /// Who is selected under the drawer.
    pub(crate) fn selected_under(&self) -> Option<&str> {
        self.open.and(self.under.selected.as_deref())
    }
}

/// What a click on something the screen always has does. Filled by the last
/// drawing, the one on top last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    /// The same as this key.
    Key(KeyCode),
    Shape(Shape),
    Drawer(Drawer),
    Sift(Filter),
    /// The list of the filters of one kind.
    Names(Named),
    /// A line of the list of filters.
    Line(usize),
    /// The request of this agent, in Messages.
    Request(String),
    /// A row of the Journal or of Worktrees.
    Row(usize),
    /// The sign of a row of the list that folds.
    Fold(String),
    /// A tab of the tree, by the session of its lead.
    Tab(String),
    /// Closes the drawer.
    Close,
    /// Nothing: what is there takes the click from what is under it.
    Nothing,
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
    /// Messages starts on the request of the agent selected in the tree, or on the
    /// one it was closed on when nobody else was selected since.
    pub(crate) fn open_drawer(&mut self, drawer: Drawer) -> Option<Effect> {
        self.note_the_line();
        if self.drawers.open.is_none() {
            self.drawers.under = Under {
                selected: self.selected.clone(),
                zone: self.zone,
            };
        } else {
            self.selected.clone_from(&self.drawers.under.selected);
        }
        // Only the list has headings: elsewhere, what one heads.
        if let Some(section) = self.selected.as_deref().and_then(crate::rows::heads) {
            let first = self.section(section);
            let first = first.first().map(|a| a.session_id.clone());
            self.selected = first;
        }
        self.drawers.open = Some(drawer);
        if matches!(drawer, Drawer::Messages | Drawer::ToReview) {
            self.back_on_the_line();
        }
        self.opened = true;
        self.zone = Zone::View;
        self.entered()
    }

    /// The key of `drawer`: opens it, or closes it when it is open.
    pub(crate) fn toggle_drawer(&mut self, drawer: Drawer) -> Option<Effect> {
        if self.drawn(drawer) {
            self.close_drawer();
            return None;
        }
        self.open_drawer(drawer)
    }

    /// Closes the drawer: what is under it is as it was when it opened.
    pub(crate) fn close_drawer(&mut self) {
        self.note_the_line();
        if self.drawers.open.take().is_none() {
            return;
        }
        self.leave_find();
        let under = std::mem::take(&mut self.drawers.under);
        self.selected = under.selected;
        self.zone = under.zone;
        self.closed_by_a_key();
        self.settle_zoom();
    }

    /// To call when a window closes: for a moment, a `q` that comes again is the
    /// one that closed it.
    pub(crate) fn closed_by_a_key(&mut self) {
        self.drawers.closed_at = Some(self.now);
    }

    pub(crate) fn closed_a_moment_ago(&self) -> bool {
        let at = self.drawers.closed_at;
        at.is_some_and(|at| (0..TWICE_MS).contains(&(self.now - at)))
    }

    /// `v`: the tree is a list, or the list a tree.
    pub(crate) fn turn_over(&mut self) {
        // A heading is a line of the list only.
        if let Some(section) = self.selected.as_deref().and_then(crate::rows::heads) {
            let first = self.section(section);
            self.selected = first.first().map(|a| a.session_id.clone());
        }
        self.turn_into(match self.shape {
            Shape::Tree => Shape::List,
            Shape::List => Shape::Tree,
        });
    }

    /// The keys that do the same on the tree, on the list and in every drawer:
    /// the drawers, and who waits next. `None` where another window has the keys.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(crate) fn everywhere(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        let work = matches!(self.act.mode, Mode::Work(_));
        let free = work || matches!(self.act.mode, Mode::None);
        if !free || !(key.modifiers - KeyModifiers::SHIFT).is_empty() {
            return None;
        }
        let KeyCode::Char(c) = key.code else {
            return None;
        };
        let drawer = Drawer::ALL.into_iter().find(|drawer| drawer.key() == c);
        // A work has the place of the tree and of the drawers: they come back.
        let back = matches!(c, 'n' | 'N') || c == 'u' && self.can_undo();
        if work && (drawer.is_some() || back) {
            self.close();
        }
        if let Some(drawer) = drawer {
            return Some(if work {
                self.open_drawer(drawer)
            } else {
                self.toggle_drawer(drawer)
            });
        }
        match c {
            'n' => Some(self.next_waiting(true)),
            'N' => Some(self.next_waiting(false)),
            // The last answer, while it did not leave: from any screen.
            'u' if self.can_undo() => {
                self.undo();
                Some(None)
            }
            _ => None,
        }
    }

    /// Who needs the person, in the order `n` goes: those that wait, then those
    /// that would like an opinion. An opinion has a line of its own. Finished work
    /// holds nobody up: it is in To review, which `n` never walks.
    pub(crate) fn queue(&self) -> Vec<String> {
        self.to_answer()
    }

    /// `n` and `N`: the next one of them or the one before, in Messages.
    fn next_waiting(&mut self, forward: bool) -> Option<Effect> {
        let queue = self.queue();
        let Some(last) = queue.len().checked_sub(1) else {
            let key = Drawer::ToReview.key();
            self.say(match self.to_review().len() {
                0 => "Nothing waits for you, and nothing is to review.".to_owned(),
                many => format!("Nothing waits for you. {key} has {many} to review."),
            });
            return None;
        };
        let at = queue
            .iter()
            .position(|id| Some(id) == self.selected.as_ref());
        // After an answer, the next one is what took its place.
        let at = at.filter(|_| self.flown().is_none());
        if at.is_none() && forward && self.flown().is_some() {
            let next = self.after_answer()?;
            self.come_to(Some(next));
            return None;
        }
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % (last + 1),
            (Some(0) | None, false) => last,
            (Some(at), false) => at - 1,
            (None, true) => 0,
        };
        self.go_to(&queue[next])
    }

    /// Selects the agent of `line` in the tree, and opens Messages on what it
    /// asks, or To review on what it finished. A `line` is a session, or an
    /// opinion, which is never selected in the tree.
    pub(crate) fn go_to(&mut self, line: &str) -> Option<Effect> {
        if self.drawer().is_none()
            && let Some(session) = self.whose_line(line)
            && let Some(agent) = self.agent(&session)
        {
            if !self.stands(agent) {
                self.filter.clear();
            }
            self.selected = Some(session);
            self.settle_zoom();
        }
        let window = self.window_of(line);
        let effect = if self.drawn(window) && !self.talking() {
            None
        } else {
            self.open_drawer(window)
        };
        if let Some(line) = self.inbox_line(line) {
            self.come_to(Some(line));
        }
        effect
    }

    /// What a click at `at` does on what the screen always has.
    pub(crate) fn press_at(&self, at: Position) -> Option<Press> {
        let mut presses = self.presses.iter().rev();
        let found = presses.find(|(area, _)| area.contains(at));
        found.map(|(_, press)| press.clone())
    }

    /// Does what was clicked.
    pub(crate) fn do_press(&mut self, press: Press) -> Option<Effect> {
        let effect = match press {
            // It would be typed in what is being written.
            Press::Key(_) if self.writes() => None,
            Press::Key(code) => return self.key(KeyEvent::new(code, KeyModifiers::NONE)),
            Press::Shape(shape) => {
                if self.shape != shape {
                    self.turn_over();
                }
                None
            }
            Press::Drawer(drawer) => self.toggle_drawer(drawer),
            Press::Sift(filter) => {
                self.toggle_sift(filter);
                None
            }
            Press::Tab(id) => {
                self.show_tab(&id);
                None
            }
            Press::Names(named) => {
                self.open_sift(Some(named));
                None
            }
            Press::Line(line) => {
                self.sift_click(line);
                None
            }
            Press::Request(session) => self.go_to(&session),
            Press::Row(row) => {
                self.list_click(row);
                None
            }
            Press::Fold(id) => {
                self.fold_or_open(&id);
                None
            }
            Press::Close => {
                self.close_drawer();
                None
            }
            Press::Nothing => None,
        };
        self.settle_zoom();
        self.arm();
        effect
    }

    /// Runs `act` on the tree or the list, as if no drawer were over it: the
    /// drawer has its own selection.
    pub(crate) fn beneath<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let Some(drawer) = self.drawers.open.take() else {
            return act(self);
        };
        let under = std::mem::take(&mut self.drawers.under);
        let selected = std::mem::replace(&mut self.selected, under.selected);
        let zone = std::mem::replace(&mut self.zone, under.zone);
        let done = act(self);
        self.drawers.open = Some(drawer);
        self.drawers.under = Under {
            selected: std::mem::replace(&mut self.selected, selected),
            zone: std::mem::replace(&mut self.zone, zone),
        };
        done
    }

    /// Draws the agents as a tree or as a list, and remembers it.
    pub(crate) fn turn_into(&mut self, shape: Shape) {
        self.shape = shape;
        self.kept.shape = Some(shape);
        self.opened = true;
        // Where the wheel went in one says nothing of the other.
        self.zoom.turned = None;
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
        if self.drawers.open.is_none() {
            self.drawers.under = Under {
                selected: self.selected.clone(),
                zone: self.zone,
            };
        }
        self.drawers.open = Some(drawer);
    }
}

/// Two `q` closer than this are one: it closes a window, and does not leave
/// volee.
const TWICE_MS: i64 = 700;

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
/// is left out whole, the last keys first. What a click does there goes to
/// `presses`.
pub(crate) fn frame(
    buffer: &mut Buffer,
    area: Rect,
    drawer: Drawer,
    keys: &str,
    presses: &mut Vec<(Rect, Press)>,
) -> Rect {
    let at = place(area);
    windows::open_at(buffer, at, drawer.name());
    // Beside it, a click goes back to the tree; inside, what is under gets none.
    let beside = Rect::new(
        area.x,
        area.y + 1,
        area.width,
        area.height.saturating_sub(2),
    );
    presses.push((beside, Press::Close));
    presses.push((at, Press::Nothing));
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
        let on = Rect::new(x, at.y, columns(&words), 1);
        presses.push((on, Press::Drawer(other)));
        x += columns(&words) + 1;
    }
    if close_at >= x {
        border_keys(buffer, close_at, at.y, columns(closes), closes);
        let on = Rect::new(close_at, at.y, columns(closes), 1);
        presses.push((on, Press::Close));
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
        let room = frame(&mut buffer, area, drawer, keys, &mut Vec::new());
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
