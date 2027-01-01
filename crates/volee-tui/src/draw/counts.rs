//! The lines a work added and removed, `+212 −18`: written and colored here,
//! the same on every screen.
//!
//! No screen writes these two numbers itself, and none chooses their color.
//! [`Counts`] is the only place that knows how they are written, and a screen
//! that shows them either asks for its spans or, once its line is drawn, calls
//! [`mark`] with the numbers it wrote. What was added takes the green of the
//! theme; what was removed a red quieter than the red of who waits, never
//! bold and never on a ground of its own. Both are moved until they read on
//! the ground they are on (ADR 0088, points 8 and 11). A count of zero says
//! nothing and keeps the tone of its line, and so does the rest of the line.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use volee_proto::ui::Changes;

use crate::theme;

/// The least contrast of a count with its ground: what WCAG 2 asks of body
/// text (AA), as for the colours of code.
pub(crate) const LEAST: f32 = 4.5;

/// The color of what was added.
const ADDED: Option<theme::Role> = Some(theme::GREEN);

/// The color of what was removed, or none: it keeps the tone of its line then.
/// The one exception to "red is for who waits and for what failed" (ADR 0088,
/// point 11): `None` here takes it back, everywhere at once.
const REMOVED: Option<theme::Role> = Some(theme::RED);

/// How far the color of what was removed goes toward the secondary text: red
/// in full is for who waits and for what failed.
const QUIET: f32 = 0.45;

/// The lines a work added and removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    added: u32,
    removed: u32,
}

impl Counts {
    pub(crate) const fn new(added: u32, removed: u32) -> Self {
        Self { added, removed }
    }

    /// Those of what git says of a branch.
    pub(crate) const fn of(changes: &Changes) -> Self {
        Self::new(changes.insertions, changes.deletions)
    }

    /// `+212`.
    pub(crate) fn plus(self) -> String {
        format!("+{}", self.added)
    }

    /// `−18`, with the minus sign: never the hyphen of a name or of an option.
    pub(crate) fn minus(self) -> String {
        format!("−{}", self.removed)
    }

    /// `+212 −18`, as every screen writes it.
    pub(crate) fn text(self) -> String {
        format!("{} {}", self.plus(), self.minus())
    }

    /// The same in three parts, each with its style, for a line made of
    /// spans: `tone` is the style of the line and `ground` what it is on.
    pub(crate) fn spans(self, tone: Style, ground: Color) -> [(String, Style); 3] {
        [
            (self.plus(), style(true, self.added, tone, ground)),
            (" ".to_owned(), tone),
            (self.minus(), style(false, self.removed, tone, ground)),
        ]
    }
}

/// The color of a count of lines `added`, or removed, on `ground`; none when
/// it keeps the tone of its line. Where the ground is the terminal's own, the
/// color of the theme as it is.
pub(crate) fn ink(added: bool, ground: Color) -> Option<Color> {
    let role = if added { ADDED } else { REMOVED }?;
    let (color, dim): (Color, Color) = (role.into(), theme::DIM.into());
    let rgb = |color| matches!(color, Color::Rgb(..));
    let color = if added || !rgb(color) || !rgb(dim) {
        color
    } else {
        theme::mix(color, dim, QUIET)
    };
    Some(theme::readable(color, ground, LEAST))
}

/// The style of a count of `lines` on a line written in `tone`.
pub(crate) fn style(added: bool, lines: u32, tone: Style, ground: Color) -> Style {
    let ground = if ground == Color::Reset {
        theme::BASE.into()
    } else {
        ground
    };
    match ink(added, ground).filter(|_| lines > 0) {
        Some(color) => tone.fg(color).remove_modifier(Modifier::BOLD),
        None => tone,
    }
}

/// Colors, in `area`, the counts a screen just wrote there: `known` are the
/// numbers it wrote, and nothing else is touched.
pub(crate) fn mark(buffer: &mut Buffer, area: Rect, known: &[Counts]) {
    let area = area.intersection(buffer.area);
    for y in area.top()..area.bottom() {
        let row: Vec<char> = (area.left()..area.right())
            .map(|x| {
                let mut symbol = buffer[(x, y)].symbol().chars();
                match (symbol.next(), symbol.next()) {
                    (Some(one), None) => one,
                    _ => ' ',
                }
            })
            .collect();
        for counts in known {
            let text: Vec<char> = counts.text().chars().collect();
            let plus = counts.plus().chars().count();
            let mut from = 0;
            while let Some(at) = find(&row[from..], &text).map(|at| at + from) {
                from = at + text.len();
                let digit = |c: Option<&char>| c.is_some_and(char::is_ascii_digit);
                if at > 0 && digit(row.get(at - 1)) || digit(row.get(from)) {
                    continue;
                }
                let parts = [(0..plus, true), (plus + 1..text.len(), false)];
                for (cells, added) in parts {
                    let lines = if added { counts.added } else { counts.removed };
                    for cell in cells {
                        let x = area.left() + u16::try_from(at + cell).unwrap_or(u16::MAX);
                        let cell = &mut buffer[(x, y)];
                        let new = style(added, lines, cell.style(), cell.bg);
                        cell.set_style(new);
                    }
                }
            }
        }
    }
}

/// Where `text` starts in `row`.
fn find(row: &[char], text: &[char]) -> Option<usize> {
    row.windows(text.len()).position(|window| window == text)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::theme::palettes::SHIPPED;
    use crate::theme::{Appearance, Palette, fg};

    /// One line of text in `style`, then its counts marked: the color of each
    /// of its cells.
    fn marked(text: &str, style: Style, known: &[Counts]) -> (Buffer, Vec<Color>) {
        let width = u16::try_from(text.chars().count()).expect("a short line");
        let area = Rect::new(0, 0, width, 1);
        let mut buffer = Buffer::empty(area);
        buffer.set_string(0, 0, text, style);
        mark(&mut buffer, area, known);
        let colors = (0..width).map(|x| buffer[(x, 0)].fg).collect();
        (buffer, colors)
    }

    /// The colors of `part` of `text`, which is in it once.
    fn of<'a>(text: &str, colors: &'a [Color], part: &str) -> &'a [Color] {
        let bytes = text.find(part).expect("the part is in the text");
        let from = text[..bytes].chars().count();
        &colors[from..from + part.chars().count()]
    }

    #[test]
    fn added_is_green_and_the_rest_keeps_its_tone() {
        theme::activate(Palette::default());
        let (text, base): (Color, Color) = (theme::TEXT.into(), theme::BASE.into());
        let counts = Counts::new(27590, 9009);
        let line = format!("{} ↑259 not committed", counts.text());
        assert_eq!(line, "+27590 −9009 ↑259 not committed");
        let (_, colors) = marked(&line, fg(theme::TEXT), &[counts]);
        let all = |part: &str, color: Color| of(&line, &colors, part).iter().all(|c| *c == color);
        assert!(all("+27590", theme::readable(theme::GREEN, base, LEAST)));
        assert!(all("−9009", ink(false, base).unwrap_or(text)));
        assert!(
            all(" ↑259 not committed", text),
            "the rest is as it was written"
        );
    }

    #[test]
    fn a_count_of_zero_keeps_the_tone_of_its_line() {
        theme::activate(Palette::default());
        let (dim, base): (Color, Color) = (theme::DIM.into(), theme::BASE.into());
        let counts = Counts::new(84, 0);
        let line = counts.text();
        let (_, colors) = marked(&line, fg(theme::DIM), &[counts]);
        let added = of(&line, &colors, "+84");
        assert!(added.iter().all(|c| Some(*c) == ink(true, base)));
        assert!(of(&line, &colors, "−0").iter().all(|c| *c == dim));
        let spans = counts.spans(fg(theme::DIM), base);
        assert_eq!(spans[2], ("−0".to_owned(), fg(theme::DIM)));
    }

    #[test]
    fn a_count_is_never_bold_and_has_no_ground_of_its_own() {
        theme::activate(Palette::default());
        let counts = Counts::new(12, 3);
        let tone = fg(theme::TEXT).add_modifier(Modifier::BOLD);
        let (buffer, _) = marked(&counts.text(), tone, &[counts]);
        for x in 0..6 {
            let cell = &buffer[(x, 0)];
            let bold = cell.modifier.contains(Modifier::BOLD);
            // The space between the two is the line's, and so is what keeps
            // the tone of the line.
            let toned = x == 3 || x > 3 && ink(false, Color::Reset).is_none();
            assert_eq!(bold, toned, "{x}");
            assert_eq!(cell.bg, Color::Reset, "{x}");
        }
    }

    /// Only the numbers a screen wrote are colored: a sentence of an agent, a
    /// line of a diff, a date or "three more" are not counts.
    #[test]
    fn only_the_counts_that_were_written_are_colored() {
        theme::activate(Palette::default());
        let text: Color = theme::TEXT.into();
        let known = [Counts::new(12, 3)];
        for line in [
            "+3 more",
            "+2 ›",
            "+12 in the list",
            "+12 -3",
            "3 files changed, 12 insertions(+), 3 deletions(-)",
            "-   let total = price - 3;",
            "+   let total = price + 12;",
            "2027-01-01 +0100",
            "x = a +12 - 3",
            "+12−3",
            // Other numbers, with the same signs.
            "+13 −3",
            "+12 −4",
            "+112 −3",
            "+12 −30",
            "merged → main e632641",
            "↑3 not committed",
        ] {
            let (_, colors) = marked(line, fg(theme::TEXT), &known);
            assert!(colors.iter().all(|c| *c == text), "{line} has no count");
        }
        // And nothing at all where no count was written.
        let (_, colors) = marked("+12 −3", fg(theme::TEXT), &[]);
        assert!(colors.iter().all(|c| *c == text));
    }

    /// ADR 0088, point 8, for these two colors: on the plain ground of every
    /// shipped theme and on the ground of a selected line.
    #[test]
    fn both_counts_are_readable_on_the_plain_and_the_selected_ground_of_every_theme() {
        for (id, _, palette) in SHIPPED {
            theme::activate(palette);
            let base: Color = theme::BASE.into();
            // The selected file of the review.
            let selected = theme::mix(theme::BASE, theme::LAVENDER, 0.14);
            for ground in [base, selected] {
                let counts = Counts::new(212, 18);
                let tone = fg(theme::TEXT).bg(ground);
                let (buffer, _) = marked(&counts.text(), tone, &[counts]);
                for x in [0, 5] {
                    let ratio = theme::contrast(buffer[(x, 0)].fg, ground).expect("RGB themes");
                    assert!(ratio >= LEAST, "{id}: a count is at {ratio:.2}");
                }
                for (_, style) in counts.spans(tone, ground) {
                    let ratio = theme::contrast(style.fg.expect("a color"), ground);
                    assert!(ratio.expect("RGB themes") >= LEAST, "{id}");
                }
            }
        }
        theme::activate(Palette::default());
    }

    #[test]
    fn a_theme_of_the_terminal_keeps_its_own_green_and_red() {
        let palette = Palette {
            appearance: Appearance::Dark,
            text: Color::Indexed(7),
            dim: Color::Indexed(8),
            faint: Color::Indexed(8),
            lavender: Color::Indexed(12),
            mauve: Color::Indexed(13),
            red: Color::Indexed(1),
            green: Color::Indexed(2),
            blue: Color::Indexed(4),
            peach: Color::Indexed(3),
            yellow: Color::Indexed(11),
            base: Color::Reset,
        };
        theme::activate(palette);
        let counts = Counts::new(12, 3);
        let (_, colors) = marked(&counts.text(), fg(theme::TEXT), &[counts]);
        assert_eq!(colors[0], Color::Indexed(2));
        let removed = REMOVED.map_or(Color::Indexed(7), |_| Color::Indexed(1));
        assert_eq!(colors[4], removed);
        theme::activate(Palette::default());
    }

    /// The red of a removed count is never the red of who waits: quieter, on
    /// every shipped theme, and still readable.
    #[test]
    fn what_was_removed_is_quieter_than_the_red_of_who_waits() {
        for (id, _, palette) in SHIPPED {
            theme::activate(palette);
            let (red, base): (Color, Color) = (theme::RED.into(), theme::BASE.into());
            let Some(quiet) = ink(false, base) else {
                continue;
            };
            assert_ne!(quiet, red, "{id}");
            let ratio = theme::contrast(quiet, base).expect("RGB themes");
            assert!(ratio >= LEAST, "{id}: {ratio:.2}");
            // Nearer to the secondary text than the red is.
            let parts = |color: Color| match color {
                Color::Rgb(red, green, blue) => [red, green, blue],
                _ => [0; 3],
            };
            let dim = parts(theme::DIM.into());
            let far = |color: Color| -> u32 {
                let each = parts(color).into_iter().zip(dim);
                each.map(|(one, other)| u32::from(one.abs_diff(other)))
                    .sum()
            };
            assert!(far(quiet) < far(red), "{id}");
        }
        theme::activate(Palette::default());
    }

    /// Every `+12 −3` drawn on `buffer`, as the ink of what was added, that of
    /// what was removed and the ground they stand on.
    fn drawn(buffer: &Buffer) -> Vec<(Color, Color, Color)> {
        let area = buffer.area;
        let mut found = Vec::new();
        for y in area.top()..area.bottom() {
            let row: Vec<char> = (area.left()..area.right())
                .map(|x| buffer[(x, y)].symbol().chars().next().unwrap_or(' '))
                .collect();
            let digits = |from: usize| {
                row[from..]
                    .iter()
                    .take_while(|c| c.is_ascii_digit())
                    .count()
            };
            for at in 0..row.len() {
                if row[at] != '+' || digits(at + 1) == 0 {
                    continue;
                }
                // `+12`, one space, `−3`: a count of zero keeps the tone of its line.
                let minus = at + 1 + digits(at + 1) + 1;
                if row.get(minus) != Some(&'−') || digits(minus + 1) == 0 {
                    continue;
                }
                let zero = |from: usize| row[from..from + digits(from)].iter().all(|c| *c == '0');
                if zero(at + 1) || zero(minus + 1) {
                    continue;
                }
                let x = |at: usize| area.left() + u16::try_from(at).expect("a screen");
                let (plus, less) = (&buffer[(x(at), y)], &buffer[(x(minus), y)]);
                // A file folded on one line in the tree of a review (a lock
                // file, generated code) is written faint whole: nobody reads it.
                let faint: Color = theme::FAINT.into();
                if plus.fg == faint && less.fg == faint {
                    continue;
                }
                found.push((plus.fg, less.fg, plus.bg));
            }
        }
        found
    }

    /// A count drawn through the shared type is green for what was added and
    /// the quieter red for what was removed, on every screen that shows one:
    /// a card, a line of To review, the review window and a box of the parts
    /// of an explanation. A caller that writes its line in one style, and
    /// does not mark its counts, fails here.
    #[test]
    fn a_count_keeps_its_two_colours_on_the_screens_that_draw_one() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut app = crate::demo::app("volee", crate::fixture::NOW);
        app.act.settings.animations = false;
        let press = |app: &mut crate::app::App, code: KeyCode| {
            app.now += crate::act::GUARD_MS;
            app.key(KeyEvent::new(code, KeyModifiers::NONE));
        };
        let seen = |app: &mut crate::app::App, what: &str, must: &str| {
            let mut buffer = Buffer::empty(Rect::new(0, 0, 200, 60));
            crate::draw::draw(app, &mut buffer);
            let text: String = buffer
                .content()
                .iter()
                .map(ratatui::buffer::Cell::symbol)
                .collect();
            assert!(text.contains(must), "{what}: {must} is not on the screen");
            let counts = drawn(&buffer);
            assert!(!counts.is_empty(), "{what}: no count is drawn");
            for (plus, less, ground) in counts {
                // The exact ink follows the ground and the tone of the line (a
                // selected line, a line behind a window): what must hold
                // everywhere is two inks, the first one a green.
                let _ = ground;
                assert_ne!(plus, less, "{what}: one style for the two counts");
                assert_ne!(less, theme::RED.into(), "{what}: the red of who waits");
                if let Color::Rgb(red, green, blue) = plus {
                    assert!(green > red && green > blue, "{what}: {plus:?} is no green");
                }
            }
        };
        seen(&mut app, "the cards", "VOLEE");
        press(&mut app, KeyCode::Char('R'));
        seen(&mut app, "To review", "To review");
        press(&mut app, KeyCode::Char('d'));
        seen(&mut app, "the review window", "Review");
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Enter);
        seen(&mut app, "the parts of an explanation", "THE PARTS TOUCHED");
    }

    /// Every file of the interface under `folder`, but its tests.
    fn sources(folder: &Path, found: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(folder).expect("the sources are there") {
            let path = entry.expect("an entry").path();
            let name = path.file_name().and_then(|name| name.to_str());
            let name = name.unwrap_or_default().to_owned();
            if path.is_dir() {
                if name != "snapshots" {
                    sources(&path, found);
                }
            } else if path.extension().is_some_and(|end| end == "rs") && !name.ends_with("tests.rs")
            {
                let text = std::fs::read_to_string(&path).expect("a source file");
                found.push((path.display().to_string(), text));
            }
        }
    }

    /// The counts are written here and nowhere else: a screen that formats a
    /// number after the minus sign itself would choose its own color, or none.
    #[test]
    fn no_screen_writes_a_count_itself() {
        let mut found = Vec::new();
        sources(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut found,
        );
        assert!(found.len() > 100, "the sources were read");
        let own = Path::new("draw").join("counts.rs");
        for (path, text) in found {
            if path.ends_with(&own.display().to_string()) {
                continue;
            }
            let code = text.split("#[cfg(test)]").next().unwrap_or_default();
            for (number, line) in code.lines().enumerate() {
                let comment = line.trim_start().starts_with("//");
                let formats = line.contains("−{");
                assert!(
                    comment || !formats,
                    "{path}:{}: a count is written with draw::Counts, which colors it",
                    number + 1
                );
            }
        }
    }
}
