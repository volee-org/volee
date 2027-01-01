//! The review window on screen: the tree, the diff of one file in one column
//! or in two, the work beside them where there is room, in the frame of every
//! window (ADR 0060).
//!
//! Only the lines in sight are drawn. Added and removed lines have a ground of
//! their own and their sign, so that a screen without colors still tells them
//! apart; the words that changed stand out on it.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use unicode_width::UnicodeWidthStr;
use volee_proto::change::{FileChange, Line, LineKind, Remark, RemarkState, Status};

use super::diff::{self, At, Row};
use super::syntax::{self, Kind, Painted, Piece, Side};
use super::tree;
use super::tree::Stop;
use super::{Got, Read, TWO_COLUMNS, WIDE, Window, remarks, summary};
use crate::app::App;
use crate::draw::windows::{foot, open_at, window as small_window, wrap};
use crate::draw::{Counts, put};
use crate::theme::{self, bold, fg};

/// The columns of the tree beside the diff.
const TREE: u16 = 44;
/// The columns of the work beside the diff.
const WORK: u16 = 40;
/// The smallest inside the window is drawn in.
const LEAST: (u16, u16) = (40, 6);

fn size(columns: usize) -> u16 {
    u16::try_from(columns).unwrap_or(u16::MAX)
}

/// A ground between the one of the theme and `role`, when both are colors
/// volee knows: a theme that follows the terminal has none, and the signs and
/// the color of the text say it alone.
pub(super) fn tint(role: theme::Role, at: f32) -> Option<Color> {
    let (base, to): (Color, Color) = (theme::BASE.into(), role.into());
    matches!((base, to), (Color::Rgb(..), Color::Rgb(..))).then(|| theme::mix(base, to, at))
}

/// How one kind of line is drawn.
#[derive(Clone, Copy)]
pub(super) struct Look {
    /// The ground of the whole line.
    pub(super) ground: Option<Color>,
    pub(super) text: Style,
    /// The words that changed.
    pub(super) word: Style,
    sign: Style,
    /// Its code takes the colours of its kinds. Not where the color of the
    /// text is what says that the line was added or removed.
    coloured: bool,
}

/// The least contrast of a colour of code with the ground of its line: what
/// WCAG 2 asks of body text (AA). A color of the theme under it is moved
/// until it is there ([`theme::readable`]).
pub(super) const CONTRAST: f32 = 4.5;

/// How a part of a line that is of `kind` is drawn in a line that looks
/// like `look`: the color of its kind in the theme, on the ground of the line.
pub(super) fn ink(kind: Kind, look: Look) -> Style {
    if !look.coloured {
        return look.text;
    }
    let ground = look.ground.unwrap_or_else(|| theme::BASE.into());
    let style = look.text.fg(theme::readable(kind.role(), ground, CONTRAST));
    if kind == Kind::Comment {
        style.add_modifier(Modifier::ITALIC)
    } else {
        style
    }
}

pub(super) fn look(kind: LineKind) -> Look {
    let (role, sign) = match kind {
        LineKind::Added => (theme::GREEN, theme::GREEN),
        LineKind::Removed => (theme::RED, theme::RED),
        LineKind::Context | LineKind::Unknown => {
            let text = fg(theme::DIM);
            return Look {
                ground: None,
                text,
                word: text,
                sign: fg(theme::FAINT),
                coloured: true,
            };
        }
    };
    let ground = tint(role, 0.16);
    let stands_out = Modifier::BOLD;
    match (ground, tint(role, 0.42)) {
        (Some(ground), Some(word)) => Look {
            ground: Some(ground),
            text: fg(theme::TEXT).bg(ground),
            word: fg(theme::TEXT).bg(word).add_modifier(stands_out),
            sign: fg(sign).bg(ground),
            coloured: true,
        },
        // No ground: the color of the text says it, and the words are underlined.
        _ => Look {
            ground: None,
            text: fg(role),
            word: fg(role).add_modifier(stands_out | Modifier::UNDERLINED),
            sign: fg(sign),
            coloured: false,
        },
    }
}

/// Gives `ground` to a whole line.
fn fill(buffer: &mut Buffer, x: u16, y: u16, width: u16, ground: Option<Color>) {
    let Some(ground) = ground else {
        return;
    };
    let area = buffer.area;
    if y >= area.bottom() {
        return;
    }
    for x in x..x.saturating_add(width).min(area.right()) {
        buffer[(x, y)].set_bg(ground);
    }
}

/// The text of a line of code from `x`, the words that changed standing out
/// and the rest in the colours of what it is, which `kinds` says.
fn code(
    buffer: &mut Buffer,
    (x, y, room): (u16, u16, u16),
    line: &Line,
    look: Look,
    kinds: &[Piece],
) {
    let end = x.saturating_add(room);
    let mut at = x;
    let mut cut = false;
    let mark = |byte: u32| (diff::changed_at(line, byte), syntax::kind_at(kinds, byte));
    for (piece, (changed, kind)) in diff::pieces_by(line, mark) {
        if at >= end {
            cut = true;
            break;
        }
        // A word that changed keeps the text color, on its stronger ground.
        let style = match (changed, kind) {
            (true, _) => look.word,
            (false, Some(kind)) => ink(kind, look),
            (false, None) => look.text,
        };
        at = put(buffer, at, y, end - at, &piece, style);
    }
    if cut && room > 0 {
        put(buffer, end - 1, y, 1, "…", look.text);
        return;
    }
    if let Some(after) = diff::after(line) {
        let from = at.saturating_add(2);
        put(
            buffer,
            from,
            y,
            end.saturating_sub(from),
            &after,
            fg(theme::FAINT),
        );
    }
}

fn number(value: Option<u32>, digits: usize) -> String {
    value.map_or_else(|| " ".repeat(digits), |value| format!("{value:>digits$}"))
}

/// The sign of a line, the true minus where a line was removed.
fn sign(kind: LineKind) -> &'static str {
    match kind {
        LineKind::Added => "+",
        LineKind::Removed => "−",
        LineKind::Context | LineKind::Unknown => " ",
    }
}

fn line_of(read: &Read, at: At) -> Option<&Line> {
    read.diff.hunks.get(at.hunk)?.lines.get(at.line)
}

/// One line of the diff in one column: both numbers, the sign, the text.
fn one_column(buffer: &mut Buffer, at: Rect, read: &Read, line: &Line, painted: Option<&Painted>) {
    let digits = diff::digits(&read.diff);
    let look = look(line.kind);
    fill(buffer, at.x, at.y, at.width, look.ground);
    let numbers = look
        .ground
        .map_or(fg(theme::FAINT), |ground| fg(theme::FAINT).bg(ground));
    let end = at.right();
    let first = end.saturating_sub(at.x + 1);
    let mut x = put(
        buffer,
        at.x + 1,
        at.y,
        first,
        &number(line.old, digits),
        numbers,
    );
    x = put(
        buffer,
        x + 1,
        at.y,
        end.saturating_sub(x + 1),
        &number(line.new, digits),
        numbers,
    );
    x = put(
        buffer,
        x + 1,
        at.y,
        end.saturating_sub(x + 1),
        sign(line.kind),
        look.sign,
    );
    let kinds = painted.map_or(&[][..], |painted| painted.pieces_in_one_column(line));
    let room = end.saturating_sub(x + 1);
    code(buffer, (x + 1, at.y, room), line, look, kinds);
}

/// One side of two columns: the number, the sign, the text; nothing where
/// the line faces nothing.
fn one_side(
    buffer: &mut Buffer,
    at: Rect,
    read: &Read,
    line: Option<&Line>,
    (old, painted): (bool, Option<&Painted>),
) {
    let Some(line) = line else {
        return;
    };
    let digits = diff::digits(&read.diff);
    let look = look(line.kind);
    fill(buffer, at.x, at.y, at.width, look.ground);
    let numbers = look
        .ground
        .map_or(fg(theme::FAINT), |ground| fg(theme::FAINT).bg(ground));
    let end = at.right();
    let shown = if old { line.old } else { line.new };
    let first = end.saturating_sub(at.x + 1);
    let mut x = put(
        buffer,
        at.x + 1,
        at.y,
        first,
        &number(shown, digits),
        numbers,
    );
    x = put(
        buffer,
        x + 1,
        at.y,
        end.saturating_sub(x + 1),
        sign(line.kind),
        look.sign,
    );
    let side = if old { Side::Old } else { Side::New };
    let kinds = painted.map_or(&[][..], |painted| painted.pieces(line, side));
    let room = end.saturating_sub(x + 1);
    code(buffer, (x + 1, at.y, room), line, look, kinds);
}

/// Where the two sides are in a line of `at`: the old one, the line between
/// them, the new one.
fn sides(at: Rect) -> (Rect, u16, Rect) {
    let half = at.width.saturating_sub(1) / 2;
    let left = Rect::new(at.x, at.y, half, 1);
    let between = at.x + half;
    let right = Rect::new(between + 1, at.y, at.width.saturating_sub(half + 1), 1);
    (left, between, right)
}

/// One row of the diff, on the line `at`.
fn row(buffer: &mut Buffer, at: Rect, read: &Read, row: &Row, painted: Option<&Painted>) {
    match row {
        Row::Hunk(hunk) => {
            let ground = tint(theme::TEXT, 0.08);
            fill(buffer, at.x, at.y, at.width, ground);
            let style = ground.map_or(fg(theme::BLUE), |ground| fg(theme::BLUE).bg(ground));
            if let Some(hunk) = read.diff.hunks.get(*hunk) {
                let room = at.width.saturating_sub(2);
                put(buffer, at.x + 1, at.y, room, &diff::heading(hunk), style);
            }
        }
        Row::Line { at: on, .. } => {
            if let Some(line) = line_of(read, *on) {
                one_column(buffer, at, read, line, painted);
            }
        }
        Row::Pair { old, new, .. } => {
            let (left, between, right) = sides(at);
            one_side(
                buffer,
                left,
                read,
                old.and_then(|on| line_of(read, on)),
                (true, painted),
            );
            put(buffer, between, at.y, 1, "│", fg(theme::FAINT));
            one_side(
                buffer,
                right,
                read,
                new.and_then(|on| line_of(read, on)),
                (false, painted),
            );
        }
        Row::Note(note) => {
            let room = at.width.saturating_sub(3);
            put(buffer, at.x + 2, at.y, room, note, fg(theme::DIM));
        }
        Row::Rest(lines) => {
            let words = format!("… {lines} more lines of this file: ↵ loads them");
            let room = at.width.saturating_sub(3);
            put(buffer, at.x + 2, at.y, room, &words, fg(theme::LAVENDER));
        }
    }
}

/// The color of the letter that says how a file changed.
fn letter(status: Status) -> Style {
    bold(match status {
        Status::Added => theme::GREEN,
        Status::Modified => theme::YELLOW,
        Status::Deleted => theme::RED,
        Status::Renamed | Status::Copied => theme::BLUE,
        Status::TypeChanged => theme::PEACH,
        Status::Unknown => theme::DIM,
    })
}

/// `+12 −2` ending at `end`; returns where it starts.
fn counts_at(buffer: &mut Buffer, end: u16, y: u16, counts: &(String, String), dim: bool) -> u16 {
    let (plus, minus) = counts;
    let both = usize::from(!plus.is_empty() && !minus.is_empty());
    let from = end.saturating_sub(size(plus.width() + both + minus.width()));
    // On the ground they are written on: the selected file has its own.
    let ground = buffer[(from.min(buffer.area.right().saturating_sub(1)), y)].bg;
    let (green, red) = if dim {
        (fg(theme::FAINT), fg(theme::FAINT))
    } else {
        let tone = fg(theme::DIM);
        let style = |added| crate::draw::counts::style(added, 1, tone, ground);
        (style(true), style(false))
    };
    let x = put(buffer, from, y, end.saturating_sub(from), plus, green);
    let x = x + size(both);
    put(buffer, x, y, end.saturating_sub(x), minus, red);
    from
}

/// The mark of the cursor at the left of a line, brighter in the column the
/// keys move in.
fn cursor(buffer: &mut Buffer, x: u16, y: u16, here: bool) {
    let style = if here {
        bold(theme::LAVENDER)
    } else {
        fg(theme::FAINT)
    };
    put(buffer, x, y, 1, "▌", style);
}

/// One line of the tree.
fn tree_row(buffer: &mut Buffer, at: Rect, window: &Window, row: &tree::Row) {
    let end = at.right().saturating_sub(1);
    match row {
        tree::Row::Blank => {}
        tree::Row::Title { title, count } => {
            let room = at.width.saturating_sub(1);
            let x = put(buffer, at.x + 1, at.y, room, title, bold(theme::MAUVE));
            let count = format!(" · {count}");
            put(
                buffer,
                x,
                at.y,
                end.saturating_sub(x),
                &count,
                fg(theme::FAINT),
            );
        }
        tree::Row::Folder {
            path,
            folded,
            files,
            added,
            removed,
            ..
        } => {
            let sign = if *folded { "▸" } else { "▾" };
            let mut name_end = end;
            let mut said = String::new();
            if *folded {
                let counts = tree::counts(Some(*added), Some(*removed), false);
                name_end = counts_at(buffer, end, at.y, &counts, false).saturating_sub(1);
                let word = if *files == 1 { "file" } else { "files" };
                said = format!(" · {files} {word}");
            }
            let from = at.x + 2;
            let folder = format!("{sign} {path}/");
            let room = name_end.saturating_sub(from + size(said.width()));
            let x = put(buffer, from, at.y, room, &folder, fg(theme::DIM));
            put(
                buffer,
                x,
                at.y,
                name_end.saturating_sub(x),
                &said,
                fg(theme::FAINT),
            );
        }
        tree::Row::File { at: place, whole } => file_row(buffer, at, window, *place, *whole),
    }
}

/// The line of a file: how it changed, its name, its lines.
fn file_row(buffer: &mut Buffer, at: Rect, window: &Window, place: usize, whole: bool) {
    let Some(file) = window.files().get(place) else {
        return;
    };
    let end = at.right().saturating_sub(1);
    let shown = window.file == Some(place);
    let folded = file.group.folded();
    if shown {
        // The ground stays under what is written after it.
        let ground = tint(theme::LAVENDER, 0.14);
        fill(buffer, at.x + 1, at.y, at.width.saturating_sub(1), ground);
    }
    let counts = tree::counts(file.added, file.removed, file.binary);
    let mut from = counts_at(buffer, end, at.y, &counts, folded);
    // A remark is on it, or in it.
    if window.remarked(&file.path) {
        from = from.saturating_sub(2);
        put(buffer, from, at.y, 1, "✎", fg(theme::YELLOW));
    }
    // Read or not: a sign, and a colour with it. A folded file keeps its
    // own sign until it is read.
    let (mark, tone) = match (file.read, folded) {
        (true, _) => ("✓ ", fg(theme::GREEN)),
        (false, true) => ("▸ ", fg(theme::FAINT)),
        (false, false) => ("○ ", fg(theme::FAINT)),
    };
    let mut x = put(buffer, at.x + 4, at.y, 2, mark, tone);
    let status = if folded {
        fg(theme::FAINT)
    } else {
        letter(file.status)
    };
    x = put(
        buffer,
        x,
        at.y,
        1,
        &file.status.letter().to_string(),
        status,
    ) + 1;
    let name = match (shown, folded || file.read) {
        (true, _) => bold(theme::TEXT),
        (false, true) => fg(theme::DIM),
        (false, false) => fg(theme::TEXT),
    };
    let room = from.saturating_sub(x + 1);
    put(buffer, x, at.y, room, &tree::name(file, whole), name);
}

/// The tree in `room`, in `columns` columns that follow each other. Notes
/// where its lines are, for the mouse.
fn tree_column(window: &mut Window, buffer: &mut Buffer, room: Rect, columns: u16, here: bool) {
    let rows = window.lines_of_the_tree();
    let height = usize::from(room.height);
    let fits = height * usize::from(columns.max(1));
    window.view.tree = room;
    window.view.tree_height = fits;
    window.view.tree_rows.clear();
    if fits == 0 {
        return;
    }
    let on = window
        .at
        .as_ref()
        .and_then(|at| rows.iter().position(|row| row.stop().as_ref() == Some(at)));
    if let Some(on) = on.filter(|_| window.tree_follows) {
        if on < window.tree_top {
            // Its title comes with the first file of a group.
            window.tree_top = on.saturating_sub(2);
        } else if on >= window.tree_top + fits {
            window.tree_top = on + 1 - fits;
        }
    }
    window.tree_top = window.tree_top.min(rows.len().saturating_sub(fits));
    let wide = room.width / columns.max(1);
    for (place, row) in rows.iter().enumerate().skip(window.tree_top).take(fits) {
        let shown = place - window.tree_top;
        let column = size(shown / height);
        let at = Rect::new(
            room.x + column * wide,
            room.y + size(shown % height),
            wide.saturating_sub(u16::from(column + 1 < columns)),
            1,
        );
        if column > 0 && shown.is_multiple_of(height) {
            // The line between two columns.
            for y in room.y..room.bottom() {
                put(buffer, at.x - 1, y, 1, "│", fg(theme::FAINT));
            }
        }
        tree_row(buffer, at, window, row);
        if Some(place) == on {
            cursor(buffer, at.x, at.y, here);
        }
        if let Some(stop) = row.stop() {
            window.view.tree_rows.push((at, stop));
        }
    }
}

/// What the first line of the tree says of its order.
fn tree_heading(window: &Window, buffer: &mut Buffer, at: Rect) {
    let room = at.width.saturating_sub(1);
    let x = put(buffer, at.x + 1, at.y, room, "FILES", bold(theme::MAUVE));
    let (order, other) = if window.plain {
        ("plain tree", "reading order")
    } else {
        ("in reading order", "plain tree")
    };
    let end = at.right();
    let x = put(
        buffer,
        x + 2,
        at.y,
        end.saturating_sub(x + 2),
        order,
        fg(theme::FAINT),
    );
    let x = put(
        buffer,
        x,
        at.y,
        end.saturating_sub(x),
        " · ",
        fg(theme::FAINT),
    );
    let x = put(
        buffer,
        x,
        at.y,
        end.saturating_sub(x),
        "T",
        bold(theme::LAVENDER),
    );
    put(
        buffer,
        x + 1,
        at.y,
        end.saturating_sub(x + 1),
        other,
        fg(theme::FAINT),
    );
}

/// Where the cursor is among the files and the changes: `file 10 of 12 ·
/// change 2 of 4`, shorter where there is little room.
fn place_words(window: &Window, short: bool) -> String {
    let mut words = Vec::new();
    if let Some((at, of)) = window.place() {
        words.push(if short {
            format!("file {at}/{of}")
        } else {
            format!("file {at} of {of}")
        });
    }
    if let Some(rows) = window.rows().filter(|rows| !rows.changes.is_empty()) {
        let at = rows.change_at(window.line).max(1);
        let of = rows.changes.len();
        words.push(if short {
            format!("chg {at}/{of}")
        } else {
            format!("change {at} of {of}")
        });
    }
    words.join(" · ")
}

/// A commit as it is written short.
fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// The first line of the diff: the file, its lines, where the cursor is.
/// The colours of the code of the file shown, when they are ready: `Err`
/// while they are being computed, and the lines are plain until then.
fn colours(window: &Window) -> Option<Result<std::sync::Arc<Painted>, ()>> {
    let file = window.shown()?;
    if window.folded(file) {
        return None;
    }
    let Some(Got::Read(read)) = window.read.get(&file.path) else {
        return None;
    };
    Some(syntax::colours(read.colours, &read.diff, &window.cwd).ok_or(()))
}

fn diff_heading(window: &Window, buffer: &mut Buffer, at: Rect) {
    let Some(file) = window.shown() else {
        return;
    };
    let end = at.right().saturating_sub(1);
    let mut right = place_words(window, false);
    if window.two
        && let Some(tree) = &window.tree
    {
        let sides = format!("before, at {} │ after, at {}", tree.base, short(&tree.to));
        right = format!("{right}      {sides}");
    }
    let from = end.saturating_sub(size(right.width()));
    put(
        buffer,
        from,
        at.y,
        end.saturating_sub(from),
        &right,
        fg(theme::FAINT),
    );
    let room = from.saturating_sub(2);
    let status = file.status.letter().to_string();
    let mut x = put(buffer, at.x + 1, at.y, 1, &status, letter(file.status)) + 1;
    if let Some(old) = &file.old_path {
        let was = format!("{old} → ");
        x = put(
            buffer,
            x,
            at.y,
            room.saturating_sub(x),
            &was,
            fg(theme::DIM),
        );
    }
    let folder = file.folder();
    if !folder.is_empty() {
        let folder = format!("{folder}/");
        x = put(
            buffer,
            x,
            at.y,
            room.saturating_sub(x),
            &folder,
            fg(theme::DIM),
        );
    }
    x = put(
        buffer,
        x,
        at.y,
        room.saturating_sub(x),
        file.name(),
        bold(theme::TEXT),
    );
    let counts = tree::counts(file.added, file.removed, file.binary);
    let width = size(counts.0.width() + counts.1.width() + 1);
    if x + 3 + width < from {
        x += 3 + width;
        counts_at(buffer, x, at.y, &counts, false);
    }
    plain_word(window, buffer, (x + 3, at.y), from);
}

/// The same on a narrow screen: the file between the one before and the one
/// after, which `tab` goes to.
fn strip(window: &Window, buffer: &mut Buffer, at: Rect) {
    let Some(file) = window.shown() else {
        return;
    };
    let end = at.right().saturating_sub(1);
    let right = place_words(window, true);
    let from = end.saturating_sub(size(right.width()));
    put(
        buffer,
        from,
        at.y,
        end.saturating_sub(from),
        &right,
        fg(theme::FAINT),
    );
    let room = from.saturating_sub(2);
    let order = window.order();
    let now = order.iter().position(|place| Some(*place) == window.file);
    let beside = |by: isize| {
        let to = now?.checked_add_signed(by)?;
        window.files().get(*order.get(to)?).map(FileChange::name)
    };
    let mut x = at.x + 1;
    if let Some(before) = beside(-1) {
        // A long name is cut, and never touches the one in the middle.
        let words = format!("‹ {before}");
        let most = room.saturating_sub(x).min(22);
        x = put(buffer, x, at.y, most, &words, fg(theme::FAINT)) + 3;
    }
    let status = file.status.letter().to_string();
    x = put(buffer, x, at.y, 1, &status, letter(file.status)) + 1;
    x = put(
        buffer,
        x,
        at.y,
        room.saturating_sub(x),
        &tree::name(file, false),
        bold(theme::TEXT),
    );
    let counts = tree::counts(file.added, file.removed, file.binary);
    let width = size(counts.0.width() + counts.1.width() + 1);
    if x + 1 + width < room {
        x = counts_at(buffer, x + 1 + width, at.y, &counts, false) + width;
    }
    // Why the code has no colours comes before the name of the next file,
    // where there is no room for both.
    let why = colours(window).and_then(|painted| painted.ok()?.why);
    let word = why.map_or(0, |why| size(why.words().width()) + 3);
    if let Some(after) = beside(1) {
        let words = format!("   {after} ›");
        if word == 0 || x + size(words.width()) + word < from {
            let most = room.saturating_sub(x);
            x = put(buffer, x, at.y, most, &words, fg(theme::FAINT));
        }
    }
    plain_word(window, buffer, (x + 3, at.y), from);
}

/// Why the code of the file shown has no colours, when it has none: from
/// `x` on the line `y`, if the words fit before `end`.
fn plain_word(window: &Window, buffer: &mut Buffer, (x, y): (u16, u16), end: u16) {
    let why = colours(window).and_then(|painted| painted.ok()?.why);
    if let Some(why) = why
        && x + size(why.words().width()) < end
    {
        put(buffer, x, y, end - x, why.words(), fg(theme::DIM));
    }
}

/// Words in the place of the lines of a diff.
fn says(buffer: &mut Buffer, room: Rect, lines: &[String], style: Style) {
    let mut y = room.y;
    for line in lines {
        for wrapped in wrap(line, usize::from(room.width.saturating_sub(4))) {
            if y >= room.bottom() {
                return;
            }
            put(
                buffer,
                room.x + 2,
                y,
                room.width.saturating_sub(3),
                &wrapped,
                style,
            );
            y += 1;
        }
    }
}

/// The lines of the diff in `room`, or what is said in their place.
///
/// Says whether the colours of its code are still being computed: the lines
/// are plain until a later frame.
fn diff_lines(window: &mut Window, buffer: &mut Buffer, room: Rect, here: bool) -> bool {
    window.view.text = room;
    let painted = colours(window);
    let waits = matches!(painted, Some(Err(())));
    let painted = painted.and_then(Result::ok);
    let painted = painted.as_deref();
    let Some(file) = window.shown() else {
        if window.tree.is_some() {
            let none = "This change has no file.".to_owned();
            says(buffer, room, &[none], fg(theme::DIM));
        }
        return false;
    };
    if window.folded(file) {
        let why = file
            .reason
            .clone()
            .unwrap_or_else(|| file.group.title().to_lowercase());
        let lines = [
            format!("Folded: {why}. Nobody reads these as a rule."),
            "↵ shows its diff all the same.".to_owned(),
        ];
        says(buffer, room, &lines, fg(theme::DIM));
        return false;
    }
    let read = match window.read.get(&file.path) {
        None => {
            let waits = format!("reading {} from the daemon…", file.path);
            says(buffer, room, &[waits], fg(theme::FAINT));
            return false;
        }
        Some(Got::Failed(why)) => {
            let lines = [
                format!("This file was not read: {why}"),
                "↵ asks again.".to_owned(),
            ];
            says(buffer, room, &lines, fg(theme::YELLOW));
            return false;
        }
        Some(Got::Read(read)) => read,
    };
    let rows = read.rows(window.two);
    let height = usize::from(room.height);
    let count = rows.rows.len();
    let line = window.line.min(count.saturating_sub(1));
    let mut top = window.top.min(count.saturating_sub(height.min(count)));
    if line < top {
        top = line;
    } else if height > 0 && line >= top + height {
        top = line + 1 - height;
    }
    for (place, of) in rows.rows.iter().enumerate().skip(top).take(height) {
        let at = Rect::new(room.x, room.y + size(place - top), room.width, 1);
        row(buffer, at, read, of, painted);
        if place == line {
            cursor(buffer, at.x, at.y, here);
        }
        // A remark is on this line: the bottom line says it under the cursor.
        let lines = match of {
            Row::Line { at, .. } => [Some(*at), None],
            Row::Pair { old, new, .. } => [*old, *new],
            _ => [None, None],
        };
        let mut lines = lines.into_iter().flatten();
        let remarked = lines.any(|on| {
            line_of(read, on).is_some_and(|line| window.remark_on(&file.path, line).is_some())
        });
        if remarked {
            put(buffer, at.x, at.y, 1, "✎", bold(theme::YELLOW));
        }
    }
    (window.line, window.top) = (line, top);
    waits
}

/// What the bottom line says of the remark under the cursor.
pub(super) fn remark_words(remark: &Remark) -> String {
    let (state, then) = match remark.state {
        RemarkState::Draft => ("a draft", "   c changes it, s sends the drafts"),
        RemarkState::Sent => ("sent", ""),
        RemarkState::Answered => ("answered", ""),
        RemarkState::Closed => ("closed", ""),
        RemarkState::Unknown => ("in a state this volee does not know", ""),
    };
    let text = remark.text.replace('\n', " ");
    format!("Remark {}, {state}: {text}{then}", remark.number)
}

/// A title of the column of the work.
fn title(buffer: &mut Buffer, room: Rect, y: &mut u16, words: &str) -> bool {
    if *y + 1 >= room.bottom() {
        return false;
    }
    put(buffer, room.x, *y, room.width, words, bold(theme::MAUVE));
    *y += 1;
    true
}

/// The work beside the diff: the closing words of the agent, what it left
/// open, its commits, and what comes after the reading.
fn work_column(window: &Window, buffer: &mut Buffer, room: Rect) {
    let wide = usize::from(room.width);
    let mut y = room.y;
    let write = |buffer: &mut Buffer, y: &mut u16, lines: Vec<String>, most: usize, style| {
        for line in lines.into_iter().take(most) {
            if *y >= room.bottom() {
                return;
            }
            put(buffer, room.x, *y, room.width, &line, style);
            *y += 1;
        }
        *y += 1;
    };
    let count = window.remarks.len();
    if count > 0 && title(buffer, room, &mut y, &format!("REMARKS · {count}")) {
        let mut lines: Vec<String> = window
            .remarks
            .iter()
            .map(|remark| {
                let state = match remark.state {
                    RemarkState::Draft => "draft",
                    RemarkState::Sent => "sent",
                    RemarkState::Answered => "answered",
                    RemarkState::Closed => "closed",
                    RemarkState::Unknown => "?",
                };
                let place = remarks::place(&remark.anchor);
                // The end of a path is its name: it is what stays.
                let most = wide.saturating_sub(state.len() + 6);
                let skip = place.chars().count().saturating_sub(most);
                let place: String = place.chars().skip(skip).collect();
                format!("{} {place}  {state}", remark.number)
            })
            .collect();
        let drafts = window.drafts();
        lines.truncate(8);
        if drafts > 0 {
            // It asks first: what is written here is what the key starts.
            lines.push(if drafts == 1 {
                "s asks to send the draft".to_owned()
            } else {
                format!("s asks to send the {drafts} drafts")
            });
        }
        write(buffer, &mut y, lines, 9, fg(theme::TEXT));
    }
    let Some(work) = &window.work else {
        return;
    };
    if !work.summary.trim().is_empty() && title(buffer, room, &mut y, "THE WORK") {
        write(
            buffer,
            &mut y,
            wrap(work.summary.trim(), wide),
            10,
            fg(theme::TEXT),
        );
    }
    if !work.open_points.is_empty() && title(buffer, room, &mut y, "LEFT OPEN") {
        let points = work.open_points.iter();
        let wrapped = points.flat_map(|point| wrap(&format!("· {point}"), wide));
        write(buffer, &mut y, wrapped.collect(), 6, fg(theme::TEXT));
    }
    let commits = format!("COMMITS · {}", work.commits.len());
    if !work.commits.is_empty() && title(buffer, room, &mut y, &commits) {
        write(buffer, &mut y, work.commits.clone(), 8, fg(theme::DIM));
    }
    if window.tool && title(buffer, room, &mut y, "THEN") {
        crate::draw::windows::keys(buffer, room.x, y, room.width, "D your diff tool");
    }
}

/// What the line under the title says of the whole change, or what the
/// window waits for.
fn status(window: &Window, short: bool) -> (String, Style) {
    if let Some(why) = &window.why {
        let words = format!("The change was not read: {why}   ↵ asks again");
        return (words, fg(theme::YELLOW));
    }
    let Some(tree) = &window.tree else {
        let words = format!(
            "waiting for the daemon to read the change of {}…",
            window.name
        );
        return (words, fg(theme::FAINT));
    };
    let counts = &tree.counts;
    let read = counts.files.saturating_sub(counts.folded);
    let files = if read == 1 { "file" } else { "files" };
    let mut parts = vec![if counts.read == 0 {
        format!("{read} {files} to read")
    } else {
        let done = counts.read.min(read);
        let cells: u32 = if short { 6 } else { 12 };
        // A file read always shows one cell, and the last one waits for all.
        let full = match done {
            done if done >= read => cells,
            done => (done * cells / read.max(1)).clamp(1, cells - 1),
        };
        let bar: String = (0..cells)
            .map(|cell| if cell < full { '▰' } else { '▱' })
            .collect();
        if short {
            format!("{done} of {read} read {bar}")
        } else {
            format!("{done} of {read} {files} read {bar}")
        }
    }];
    // What waits for `s`, before what a short line would cut.
    let drafts = window.drafts();
    if drafts > 0 {
        parts.push(format!("{} to send", remarks::counted(drafts)));
    }
    let first = parts.len();
    if counts.folded > 0 {
        parts.push(format!("{} folded", counts.folded));
    }
    // The count of the daemon holds the files it names, and those of the change too.
    let edited = usize::try_from(counts.edited)
        .unwrap_or(0)
        .max(tree.uncommitted.len());
    if short {
        // What the daemon has to say comes before the rest, which it would cut.
        if !tree.notes.is_empty() {
            parts.truncate(first);
            parts.extend(tree.notes.iter().cloned());
        } else if edited > 0 {
            // The frame has the lines; what is not in the change is said here.
            parts.push(format!("{edited} edited, not committed, not in it"));
        }
        return (parts.join(" · "), fg(theme::TEXT));
    }
    if counts.binary > 0 {
        parts.push(format!("{} binary", counts.binary));
    }
    if tree.left_out > 0 {
        parts.push(format!("{} more files are not listed", tree.left_out));
    }
    if tree.uncounted {
        parts.push("lines not counted".to_owned());
    }
    if edited > 0 {
        let files = if edited == 1 { "file" } else { "files" };
        parts.push(format!(
            "{edited} {files} edited and not committed: not in this change"
        ));
    }
    parts.extend(tree.notes.iter().cloned());
    (parts.join(" · "), fg(theme::TEXT))
}

/// What is written on the frame after the name of the window.
fn frame_words(app: &App, window: &Window, short: bool) -> String {
    let mut words = vec![window.name.clone()];
    let agent = app.agent(&window.session);
    if !short {
        if let Some(mission) = agent.and_then(|agent| agent.mission.as_deref()) {
            words.push(format!("mission {mission}"));
        }
        if let Some(repo) = agent.and_then(|agent| agent.repo.as_deref()) {
            words.push(repo.to_owned());
        }
        let base = window.tree.as_ref().map(|tree| tree.base.clone());
        let base = base.or_else(|| window.base.clone());
        if let (Some(branch), Some(base)) = (&window.branch, base) {
            words.push(format!("{branch} → {base}"));
        }
        if let Some(work) = &window.work {
            let count = work.commits.len();
            let commits = if count == 1 { "commit" } else { "commits" };
            words.push(format!("{count} {commits}"));
        }
    }
    if let Some(tree) = &window.tree {
        words.push(Counts::new(tree.counts.added, tree.counts.removed).text());
    }
    words.join(" · ")
}

/// The keys of the window, over it.
fn help(buffer: &mut Buffer, area: Rect) {
    const LINES: [&str; 17] = [
        "tab  ⇧tab     the next file that is read, the one before",
        "] [           the next change, the one before; goes on in the next file",
        "↑ ↓  j k      one line; in the tree, one file",
        "pgup pgdn     one screen     g G  home end  the first line, the last",
        "t             the tree: ↑ ↓ choose a file, ↵ opens it, t comes back",
        "← →  h l      in the tree: fold a folder, unfold it",
        "T             every file by its path, or the reading order",
        "u             old and new side by side, or one column",
        "space         mark the file read, until it changes; again takes the mark away",
        "c  C          a remark on this line, or on the file; C on the whole change",
        "s             send every remark as one fix request: it shows it and asks first",
        "↵             show a folded file; load the rest of a long diff",
        "D             your own diff tool, when one is installed",
        "v             the whole request, as it was written; y copies it",
        "wheel         moves the column it is over",
        "click         a file: shows it     a line: puts the cursor there",
        "esc  q        close",
    ];
    let inside = small_window(
        buffer,
        area,
        82,
        size(LINES.len()) + 2,
        "keys of the review",
    );
    for (y, line) in (inside.y..inside.bottom()).zip(LINES) {
        let (keys, does) =
            line.split_at(line.char_indices().nth(14).map_or(line.len(), |(at, _)| at));
        let x = put(buffer, inside.x + 2, y, 14, keys, bold(theme::LAVENDER));
        let room = inside.right().saturating_sub(x + 1);
        put(buffer, x.max(inside.x + 16), y, room, does, fg(theme::TEXT));
    }
    foot(buffer, inside, "any key closes");
}

/// Draws the window over `area`: the whole screen but its first and last
/// lines.
pub(crate) fn draw(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let at = Rect::new(
        area.x,
        area.y + 1,
        area.width,
        area.height.saturating_sub(2),
    );
    let inside = open_at(buffer, at, "Review");
    let mut window = std::mem::take(&mut *app.review);
    window.view = super::View::default();
    if inside.width >= LEAST.0 && inside.height >= LEAST.1 {
        window.settle(area.width);
        whole(app, &mut window, buffer, at, inside, area.width);
    }
    if window.help {
        help(buffer, at);
    }
    remarks::draw(&mut window, buffer, at);
    summary::draw_request(app, &mut window, buffer, at);
    *app.review = window;
}

/// The colours of the code on screen are being computed beside the drawing:
/// a frame clock, so that they are shown as soon as they are there.
fn waits_for_colours(app: &App) {
    app.moving(COLOURS_FPS);
}

/// How often the window looks whether its colours are ready.
const COLOURS_FPS: u8 = 20;

/// Everything in the frame.
fn whole(app: &App, window: &mut Window, buffer: &mut Buffer, at: Rect, inside: Rect, width: u16) {
    let wide = width >= WIDE;
    // On the frame: whose work, and how to leave.
    let from = at.x + 12;
    let close = "esc close";
    let closes = at.right().saturating_sub(size(close.width()) + 4);
    let words = format!(" {} ", frame_words(app, window, !wide));
    put(
        buffer,
        from,
        at.y,
        closes.saturating_sub(from + 1),
        &words,
        fg(theme::TEXT),
    );
    // What the whole change added and removed, in their colors.
    let whole = window.tree.as_ref().map(|tree| tree.counts);
    let whole = whole.map(|counts| Counts::new(counts.added, counts.removed));
    let frame = Rect::new(from, at.y, closes.saturating_sub(from + 1), 1);
    crate::draw::counts::mark(buffer, frame, whole.as_slice());
    let close_words = format!(" {close} ");
    put(
        buffer,
        closes,
        at.y,
        size(close_words.width()),
        &close_words,
        fg(theme::DIM),
    );
    window.view.close = Rect::new(closes, at.y, size(close_words.width()), 1);

    // What the work is, before how far its reading is.
    let inside = summary::under(app, window, buffer, inside, wide);

    let (words, style) = status(window, !wide);
    let in_tree = window.on_the_tree(width);
    let mut room = inside.width.saturating_sub(2);
    if !wide {
        let other = if in_tree { "t diff" } else { "t tree" };
        let x = inside.right().saturating_sub(size(other.width()) + 1);
        crate::draw::windows::keys(buffer, x, inside.y, size(other.width()), other);
        room = x.saturating_sub(inside.x + 2);
    }
    put(buffer, inside.x + 1, inside.y, room, &words, style);

    let top = inside.y + 1;
    let height = inside.height.saturating_sub(1);
    if !wide {
        let room = Rect::new(inside.x, top, inside.width, height);
        if narrow(window, buffer, room, in_tree) {
            waits_for_colours(app);
        }
        return;
    }
    // The line under the words, and one between two columns.
    let rule = "─".repeat(usize::from(inside.width));
    put(buffer, inside.x, top, inside.width, &rule, fg(theme::FAINT));
    let tree_wide = TREE.min(inside.width / 3);
    // The work comes beside the diff once the daemon read it.
    let beside = window.work.is_some() || !window.remarks.is_empty();
    let with_work = width >= TWO_COLUMNS && !window.two && beside;
    let work_wide = if with_work { WORK } else { 0 };
    let between = |buffer: &mut Buffer, x: u16| {
        put(buffer, x, top, 1, "┬", fg(theme::FAINT));
        for y in top + 1..inside.bottom() {
            put(buffer, x, y, 1, "│", fg(theme::FAINT));
        }
    };
    let below = Rect::new(inside.x, top + 1, inside.width, height.saturating_sub(1));
    let tree = Rect::new(below.x, below.y, tree_wide, below.height);
    between(buffer, tree.right());
    tree_heading(window, buffer, Rect { height: 1, ..tree });
    let files = Rect::new(
        tree.x,
        tree.y + 2,
        tree.width,
        tree.height.saturating_sub(2),
    );
    tree_column(window, buffer, files, 1, in_tree);
    // The wheel moves the tree from anywhere in its column.
    window.view.tree = tree;

    let after = if with_work { work_wide + 1 } else { 0 };
    let diff = Rect::new(
        tree.right() + 1,
        below.y,
        below.width.saturating_sub(tree_wide + 1 + after),
        below.height,
    );
    diff_heading(window, buffer, Rect { height: 1, ..diff });
    let lines = Rect::new(
        diff.x,
        diff.y + 2,
        diff.width,
        diff.height.saturating_sub(2),
    );
    if diff_lines(window, buffer, lines, !in_tree) {
        waits_for_colours(app);
    }
    if with_work {
        between(buffer, diff.right());
        let work = Rect::new(
            diff.right() + 2,
            below.y,
            work_wide.saturating_sub(2),
            below.height,
        );
        work_column(window, buffer, work);
    }
}

/// A narrow screen: the diff alone under the file it is of, or the tree in
/// two columns.
fn narrow(window: &mut Window, buffer: &mut Buffer, room: Rect, in_tree: bool) -> bool {
    if in_tree {
        let rule = "─".repeat(usize::from(room.width));
        put(buffer, room.x, room.y, room.width, &rule, fg(theme::FAINT));
        let files = Rect::new(
            room.x,
            room.y + 1,
            room.width,
            room.height.saturating_sub(1),
        );
        let columns = if room.width >= 90 { 2 } else { 1 };
        tree_column(window, buffer, files, columns, true);
        return false;
    }
    strip(window, buffer, Rect { height: 1, ..room });
    let lines = Rect::new(
        room.x,
        room.y + 1,
        room.width,
        room.height.saturating_sub(1),
    );
    diff_lines(window, buffer, lines, true)
}

/// The keys the bottom line writes while the window is open: only those
/// that act on this screen.
pub(crate) fn keys(app: &App) -> String {
    let window = &*app.review;
    let wide = app.width >= WIDE;
    if window.help {
        return "any key closes".to_owned();
    }
    if let Some(keys) = remarks::keys(window) {
        return keys;
    }
    if window.request.is_some() {
        return "j k scroll   y copy   esc close".to_owned();
    }
    let tree_order = if window.plain {
        "T reading order"
    } else {
        "T plain tree"
    };
    // What `space` does to the file it would act on.
    let on_the_tree = window.on_the_tree(app.width);
    let file = if on_the_tree {
        match window.at {
            Some(Stop::File(place)) => window.files().get(place),
            _ => None,
        }
    } else {
        window.shown()
    };
    // Written only where there is a file to mark.
    let space = file.map(|file| {
        if file.read {
            "space not read"
        } else {
            "space read"
        }
    });
    if on_the_tree {
        let mut keys = vec!["j k file", "↵ open"];
        keys.extend(space);
        keys.extend(file.map(|_| "c remark"));
        keys.push("← → fold");
        // `T` works on a narrow screen too, and is in the keys of `?`.
        if wide {
            keys.push(tree_order);
        }
        keys.extend(["t diff", "? keys", "esc close"]);
        return keys.join("   ");
    }
    // The long words where they fit beside the name of the window.
    let drafts = window.drafts();
    let send = (
        format!("s send {}", remarks::counted(drafts)),
        format!("s send {drafts}"),
    );
    let line = |long: bool| {
        let mut keys = if long {
            vec!["tab next file", "] [ next, previous change"]
        } else {
            vec!["tab file", "] [ change"]
        };
        keys.extend(space);
        keys.extend(file.map(|_| "c remark"));
        if drafts > 0 {
            keys.push(if long { &send.0 } else { &send.1 });
        }
        keys.push("t tree");
        if app.width >= TWO_COLUMNS {
            keys.push(if window.side {
                "u one column"
            } else {
                "u side by side"
            });
        }
        if wide {
            keys.push(tree_order);
        }
        if window.tool {
            keys.push(if long {
                "D your diff tool"
            } else {
                "D diff tool"
            });
        }
        keys.extend(["? keys", "esc close"]);
        keys.join("   ")
    };
    let long = line(wide);
    if wide && long.chars().count() + 10 > usize::from(app.width) {
        return line(false);
    }
    long
}
