//! A terminal emulator (`alacritty_terminal`) turns what a multiplexer says
//! of a screen into cells. Nothing else of volee knows which emulator it is.

use std::sync::Arc;

use alacritty_terminal::Term;
use alacritty_terminal::event::{EventListener, VoidListener};
use alacritty_terminal::grid::{Dimensions, Row, Scroll};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell as Raw, Flags};
use alacritty_terminal::term::{Config, TermMode};
use alacritty_terminal::vte::ansi::{Color as Ansi, NamedColor, Processor, StdSyncHandler};

use crate::place::Place;

/// A colour of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    /// The terminal's own foreground or background.
    #[default]
    Default,
    /// One of the 256.
    Indexed(u8),
    /// A true colour.
    Rgb(u8, u8, u8),
}

/// The attributes of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // The attributes of a terminal cell.
pub struct Style {
    /// The text colour.
    pub fg: Color,
    /// The background.
    pub bg: Color,
    /// Bold.
    pub bold: bool,
    /// Faint.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined, in any of its forms.
    pub underline: bool,
    /// Foreground and background swapped.
    pub inverse: bool,
    /// Struck through.
    pub strike: bool,
    /// Not shown.
    pub hidden: bool,
}

/// One cell. The second half of a wide character has no text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    /// The character and what combines with it.
    pub text: String,
    /// How it is drawn.
    pub style: Style,
    /// The character takes this cell and the next.
    pub wide: bool,
    /// Where the program says this text leads (OSC 8), which may differ from
    /// what it reads.
    pub link: Option<Arc<str>>,
}

/// How far back the conversation can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum History {
    /// The program reads the mouse and moves in its own history: a scroll
    /// reaches it as turns of the wheel.
    Program,
    /// The terminal kept the lines that scrolled off its top.
    Kept {
        /// How many of them are above what is shown.
        above: u32,
        /// How many lines are below it: 0 when it follows the end.
        below: u32,
    },
    /// There is nothing to move in; why, in words for the person.
    None(&'static str),
}

impl Default for History {
    fn default() -> Self {
        Self::None("The agent's screen was not read yet.")
    }
}

/// The visible screen of a pane.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// The pane's width.
    pub columns: u16,
    /// The pane's height.
    pub rows: u16,
    /// `rows * columns` cells, row by row.
    pub cells: Vec<Cell>,
    /// Where the cursor is, column then row, when the pane shows one.
    pub cursor: Option<(u16, u16)>,
    /// Whether the program reads the mouse.
    pub mouse: bool,
    /// The rows the terminal itself went on from: their line did not end.
    pub wrapped: Vec<u16>,
    /// How far back it can be read, and where this frame is in it.
    pub history: History,
    /// The program does not read its terminal yet: what is typed waits, and is
    /// lost if it ends before. Only a terminal of volee's own knows it.
    pub waits: bool,
}

impl Frame {
    /// The cells of one row.
    pub fn row(&self, row: u16) -> &[Cell] {
        let width = usize::from(self.columns);
        let from = usize::from(row) * width;
        self.cells.get(from..from + width).unwrap_or_default()
    }
}

pub(crate) struct Size(pub(crate) usize, pub(crate) usize);

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.1
    }
    fn screen_lines(&self) -> usize {
        self.1
    }
    fn columns(&self) -> usize {
        self.0
    }
}

fn color(color: Ansi) -> Color {
    match color {
        Ansi::Named(NamedColor::Foreground | NamedColor::Background) => Color::Default,
        Ansi::Named(named) => u8::try_from(named as usize).map_or(Color::Default, Color::Indexed),
        Ansi::Indexed(index) => Color::Indexed(index),
        Ansi::Spec(rgb) => Color::Rgb(rgb.r, rgb.g, rgb.b),
    }
}

/// The screen a terminal of `columns` by `rows` shows after reading `bytes`.
#[cfg(test)]
pub(crate) fn render(bytes: &[u8], columns: u16, rows: u16, cursor: Cursor) -> Frame {
    if columns == 0 || rows == 0 {
        return Frame::default();
    }
    frame_of(&Page::new(bytes, columns, rows, 0).term, cursor)
}

/// A screen and the rows above it, after reading some bytes. The cursor is left
/// where they put it.
pub(crate) struct Page {
    term: Term<VoidListener>,
}

impl Page {
    /// Keeps at most `history` rows above the screen.
    pub(crate) fn new(bytes: &[u8], columns: u16, rows: u16, history: usize) -> Self {
        let config = Config {
            scrolling_history: history,
            ..Config::default()
        };
        let size = Size(usize::from(columns.max(1)), usize::from(rows.max(1)));
        let mut term = Term::new(config, &size, VoidListener);
        let mut parser: Processor<StdSyncHandler> = Processor::new();
        parser.advance(&mut term, bytes);
        Self { term }
    }

    /// How many rows are above the screen.
    pub(crate) fn above(&self) -> usize {
        self.term.grid().history_size()
    }

    /// Whether the row of index `n`, 0 being the oldest, shows these cells.
    pub(crate) fn same(&self, n: usize, cells: &[Cell]) -> bool {
        let grid = self.term.grid();
        let Ok(line) =
            i32::try_from(n).and_then(|n| i32::try_from(self.above()).map(|above| n - above))
        else {
            return false;
        };
        if line >= i32::try_from(grid.screen_lines()).unwrap_or(0) || cells.len() != grid.columns()
        {
            return false;
        }
        let row = &grid[Line(line)];
        cells
            .iter()
            .enumerate()
            .all(|(column, cell)| *cell == cell_of(&row[Column(column)]))
    }

    /// The screen as it was `offset` rows higher.
    pub(crate) fn frame(&mut self, offset: usize, cursor: Cursor) -> Frame {
        scroll_to(&mut self.term, offset);
        frame_of(&self.term, cursor)
    }

    /// The frame where `place` is, told again where that is.
    pub(crate) fn settle(&mut self, place: &mut Place, cursor: Cursor) -> Frame {
        let above = self.above();
        let offset = if place.at_the_end() {
            0
        } else {
            place.target(place.find(above, &|n, row| self.same(n, row)), above)
        };
        let frame = self.frame(offset, cursor);
        place.shown(offset, above, (0..frame.rows).map(|row| frame.row(row)));
        frame
    }
}

/// Shows what is `offset` rows above the end.
pub(crate) fn scroll_to<L: EventListener>(term: &mut Term<L>, offset: usize) {
    term.scroll_display(Scroll::Bottom);
    term.scroll_display(Scroll::Delta(i32::try_from(offset).unwrap_or(i32::MAX)));
}

/// Why there is nothing to move in: the program draws the whole screen.
pub(crate) const WHOLE_SCREEN: &str =
    "This program draws the whole screen itself: volee has no history of it to show.";

/// [`History::Kept`], from rows counted by the emulator or the multiplexer.
pub(crate) fn kept(above: usize, below: usize) -> History {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    History::Kept {
        above: count(above),
        below: count(below),
    }
}

/// How far back a terminal of ours can be read.
fn history_of<L: EventListener>(term: &Term<L>) -> History {
    if term.mode().intersects(TermMode::MOUSE_MODE) {
        return History::Program;
    }
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return History::None(WHOLE_SCREEN);
    }
    let offset = term.grid().display_offset();
    kept(term.grid().history_size() - offset, offset)
}

fn cell_of(cell: &Raw) -> Cell {
    let flags = cell.flags;
    let mut text = String::new();
    if !flags.intersects(Flags::WIDE_CHAR_SPACER) {
        // A tab leaves itself in the cell it was typed in.
        text.push(if cell.c == '\t' { ' ' } else { cell.c });
        text.extend(cell.zerowidth().into_iter().flatten());
    }
    Cell {
        text,
        style: Style {
            fg: color(cell.fg),
            bg: color(cell.bg),
            bold: flags.contains(Flags::BOLD),
            dim: flags.contains(Flags::DIM),
            italic: flags.contains(Flags::ITALIC),
            underline: flags.intersects(Flags::ALL_UNDERLINES),
            inverse: flags.contains(Flags::INVERSE),
            strike: flags.contains(Flags::STRIKEOUT),
            hidden: flags.contains(Flags::HIDDEN),
        },
        wide: flags.contains(Flags::WIDE_CHAR),
        link: cell.hyperlink().map(|link| Arc::from(link.uri())),
    }
}

/// What `term` shows, as cells.
pub(crate) fn frame_of<L: EventListener>(term: &Term<L>, cursor: Cursor) -> Frame {
    let grid = term.grid();
    let columns = u16::try_from(grid.columns()).unwrap_or(u16::MAX);
    let rows = u16::try_from(grid.screen_lines()).unwrap_or(u16::MAX);
    if columns == 0 || rows == 0 {
        return Frame::default();
    }
    // What is shown is this many rows above the end.
    let offset = i32::try_from(grid.display_offset()).unwrap_or(0);
    let mut cells = Vec::with_capacity(usize::from(columns) * usize::from(rows));
    let mut wrapped = Vec::new();
    for row in 0..i32::from(rows) {
        let line: &Row<Raw> = &grid[Line(row - offset)];
        let last = &line[Column(usize::from(columns) - 1)];
        if last.flags.contains(Flags::WRAPLINE) && row + 1 < i32::from(rows) {
            wrapped.extend(u16::try_from(row));
        }
        cells.extend((0..usize::from(columns)).map(|column| cell_of(&line[Column(column)])));
    }
    let at = |column: usize, row: i32| {
        let column = u16::try_from(column).unwrap_or(0).min(columns - 1);
        let row = u16::try_from(row.max(0)).unwrap_or(0).min(rows - 1);
        (column, row)
    };
    let cursor = match cursor {
        Cursor::Hidden => None,
        Cursor::InBytes => Some(at(grid.cursor.point.column.0, grid.cursor.point.line.0)),
    }
    // It goes down with the screen it is on, out of sight at the end.
    .and_then(|(column, row)| {
        let row = u16::try_from(i32::from(row) + offset).ok()?;
        (row < rows).then_some((column, row))
    });
    Frame {
        columns,
        rows,
        cells,
        cursor,
        mouse: term.mode().intersects(TermMode::MOUSE_MODE),
        wrapped,
        history: history_of(term),
        waits: false,
    }
}

/// What is known of the cursor besides the bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Cursor {
    /// The pane shows none.
    Hidden,
    /// Where the bytes left it.
    InBytes,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(frame: &Frame, row: u16) -> String {
        frame.row(row).iter().map(|c| c.text.as_str()).collect()
    }

    #[test]
    fn colours_wide_characters_and_the_cursor_come_through() {
        let bytes = "\x1b[38;2;10;20;30mab\x1b[0m\r\n漢x\x1b[1;2H".as_bytes();
        let frame = render(bytes, 6, 2, Cursor::InBytes);
        assert_eq!(text(&frame, 0), "ab    ");
        assert_eq!(frame.row(0)[0].style.fg, Color::Rgb(10, 20, 30));
        assert_eq!(text(&frame, 1), "漢x   ");
        assert!(frame.row(1)[0].wide && frame.row(1)[1].text.is_empty());
        assert_eq!(frame.cursor, Some((1, 0)));
    }

    #[test]
    fn what_scrolls_off_is_forgotten_and_the_screen_stays() {
        let frame = render(b"one\r\ntwo\r\nthree", 8, 2, Cursor::Hidden);
        assert_eq!(text(&frame, 0), "two     ");
        assert_eq!(text(&frame, 1), "three   ");
        assert_eq!(frame.cursor, None);
    }

    #[test]
    fn a_line_the_terminal_wrapped_is_told_from_one_that_ended() {
        let frame = render(b"abcdef\r\nghij\r\nk", 4, 4, Cursor::Hidden);
        assert_eq!(text(&frame, 1), "ef  ");
        assert_eq!(frame.wrapped, [0]);
        assert!(!frame.mouse);
        assert!(render(b"\x1b[?1000h", 4, 4, Cursor::Hidden).mouse);
    }

    #[test]
    fn the_target_of_a_link_comes_with_its_text() {
        let bytes = b"\x1b]8;;https://a.fr/b\x1b\\ab\x1b]8;;\x1b\\c";
        let frame = render(bytes, 4, 1, Cursor::Hidden);
        let link = |column: usize| frame.row(0)[column].link.as_deref();
        assert_eq!(
            (link(0), link(1)),
            (Some("https://a.fr/b"), Some("https://a.fr/b"))
        );
        assert_eq!(link(2), None);
    }

    #[test]
    fn a_line_as_wide_as_the_pane_adds_no_blank_line() {
        let frame = render(b"abcd\r\nefgh", 4, 2, Cursor::InBytes);
        assert_eq!(
            (text(&frame, 0), text(&frame, 1)),
            ("abcd".into(), "efgh".into())
        );
        assert_eq!(frame.cursor, Some((3, 1)));
    }
}
