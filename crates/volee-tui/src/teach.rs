//! What a new user is taught: the tree drawn while there is no agent, and the
//! lines under All until a lead or a mission exists. Static text, nothing is
//! stored: what a person sees follows from what exists (the guided start,
//! section 3).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use volee_proto::ui::Place;

use crate::app::App;
use crate::can::Do;
use crate::draw::{put, windows};
use crate::gestures;
use crate::theme::{self, bold, fg};

/// The one line glossary, on screen here and in the documentation. A mission
/// is "one goal, several repositories; its coordinator splits it".
pub(crate) const LEAD: &str = "you talk to it, it hands out work";
pub(crate) const WORKER: &str = "one task, one repository, its own branch";

/// The hierarchy, when there is room for it.
const DRAWING: [&str; 13] = [
    "                                you",
    "                                 │",
    "                  ╔ ◆ LEAD ══════╧════════════════════╗",
    "                  ║ you talk to it, it hands out work ║",
    "                  ╚══════╤═════════════════════╤═══════╝",
    "         ┌ ▣ MISSION ────┴────────┐     ╭ worker ────────────────╮",
    "         │ one goal, several      │     │ one task, one          │",
    "         │ repositories; its      │     │ repository, its own    │",
    "         │ coordinator splits it  │     │ branch                 │",
    "         └──┬──────────────────┬──┘     ╰────────────────────────╯",
    "      ╭ worker ────╮     ╭ worker ────╮",
    "      │ in api     │     │ in web     │",
    "      ╰────────────╯     ╰────────────╯",
];

/// The columns the drawing and the text under it need.
const DRAWING_WIDTH: u16 = 92;

/// The same, as an outline for a small terminal.
fn outline() -> Vec<String> {
    vec![
        "you".to_owned(),
        format!("╰─ ◆ LEAD         {LEAD}"),
        "   ├─ ▣ MISSION   one goal, several repositories;".to_owned(),
        "   │  │           its coordinator splits it".to_owned(),
        "   │  ╰─ worker    in api, in web".to_owned(),
        format!("   ╰─ worker      {WORKER}"),
    ]
}

fn start(width: usize) -> Vec<String> {
    let new = crate::leader::sequence(crate::leader::Act::NewWorker);
    let mut lines = windows::wrap(
        "Nothing waits for you. What will show up here: a permission to give, a question \
         to answer, a piece of finished work to read.",
        width.min(84),
    );
    lines.push(String::new());
    lines.extend(windows::wrap(
        &format!(
            "To start: run claude in a repository, as you always do, or press {new} to \
             start an agent volee follows. A lead and missions can wait."
        ),
        width.min(84),
    ));
    lines.push(String::new());
    // On one line at 80 columns: the box has no room for two there.
    lines.extend(windows::wrap(
        "M Messages, R To review, J Journal, W Worktrees, H History; esc closes.",
        width.min(84),
    ));
    lines
}

/// The box of the Tree while no session is open.
pub(crate) fn empty_tree(app: &App, buffer: &mut Buffer, body: Rect) {
    let mut art: Vec<String> = DRAWING.iter().map(|&line| line.to_owned()).collect();
    let fixed = 11; // blanks, the text, the keys and the frame
    if body.width < DRAWING_WIDTH + 4 || body.height < 13 + fixed {
        art = outline();
    }
    let mut lines: Vec<(String, bool)> = vec![(String::new(), false)];
    lines.extend(art.into_iter().map(|line| (line, true)));
    lines.push((String::new(), false));
    let width = usize::from(body.width.saturating_sub(8).min(88));
    lines.extend(start(width).into_iter().map(|line| (line, false)));
    lines.push((String::new(), false));
    let menu = |act, word: &str| format!("{} {word}", crate::leader::sequence(act));
    let (new, setup, demo) = (
        menu(crate::leader::Act::NewWorker, "start an agent"),
        menu(crate::leader::Act::Setup, "setup"),
        menu(crate::leader::Act::Demo, "demo"),
    );
    let keys = format!("{} keys", gestures::HELP.label());
    let mut offered = app.offered(&[(&new, Do::New), (&setup, Do::Setup), (&demo, Do::Demo)]);
    offered.push(&keys);
    lines.push((offered.join("      "), false));
    let height = u16::try_from(lines.len() + 3).unwrap_or(u16::MAX);
    let title = "no agent yet · how volee arranges them";
    let inside = windows::alone(buffer, body, 94, height, title);
    for (index, (line, drawn)) in lines.iter().enumerate() {
        let y = inside.y + u16::try_from(index).unwrap_or(u16::MAX - inside.y);
        if y >= inside.bottom() {
            return;
        }
        let x = inside.x + 2;
        let width = inside.width.saturating_sub(3);
        if *drawn {
            painted(buffer, x, y, width, line);
        } else {
            put(buffer, x, y, width, line, fg(theme::TEXT));
        }
    }
}

/// Whether the word `worker` starts at this cell.
fn worker(buffer: &Buffer, x: u16, y: u16) -> bool {
    let end = x.saturating_add(6).min(buffer.area.right());
    let word: String = (x..end).map(|x| buffer[(x, y)].symbol()).collect();
    word == "worker"
}

/// A line of the drawing: the links faint, each role like a card's title, with the
/// sign and the frame its card has in the tree.
fn painted(buffer: &mut Buffer, x: u16, y: u16, width: u16, line: &str) {
    put(buffer, x, y, width, line, fg(theme::TEXT));
    let mut role = false;
    for column in x..x.saturating_add(width).min(buffer.area.right()) {
        let symbol = buffer[(column, y)].symbol().to_owned();
        if symbol == "◆" || symbol == "▣" || symbol == "w" && !role && worker(buffer, column, y)
        {
            role = true;
        }
        let edge = symbol.chars().all(|c| "╭╮╰╯─│┬┴├╔╗╚╝═║╧╤┌┐└┘".contains(c));
        if edge && !symbol.trim().is_empty() {
            role = false;
            buffer[(column, y)].set_style(fg(theme::FAINT));
        } else if role {
            buffer[(column, y)].set_style(bold(theme::MAUVE));
            // The word ends at the two spaces before its line of the glossary.
            if symbol == " " && buffer[(column - 1, y)].symbol() == " " {
                role = false;
            }
        }
    }
}

/// The lines under the list of a new user, cut to `width` columns, the last
/// one on lines of its own. The key sequence is read from the menu.
pub(crate) fn first_sessions(width: usize) -> Vec<String> {
    let start = crate::leader::sequence(crate::leader::Act::NewWorker);
    let link = gestures::LINK.label();
    let mut lines = windows::wrap(
        "These are your Claude Code sessions, started as usual. When one needs you it turns \
         red: M answers it, ↵ shows its screen.",
        width,
    );
    lines.extend(windows::wrap(
        &format!(
            "{start} starts an agent that volee can follow; {link} puts a session under a \
             lead or a mission."
        ),
        width,
    ));
    lines
}

impl App {
    /// Whether no lead and no mission exists yet, open or closed: the view
    /// opens on All and says what these sessions are.
    pub(crate) fn newcomer(&self) -> bool {
        self.snapshot.missions.is_empty()
            && !self
                .snapshot
                .agents
                .iter()
                .any(|a| matches!(a.place, Place::Lead | Place::Mission))
    }
}

#[cfg(test)]
mod tests {
    use unicode_width::UnicodeWidthStr;

    use super::*;

    #[test]
    fn the_drawing_says_the_glossary() {
        let drawn = DRAWING.join(" ");
        for word in LEAD.split(' ') {
            assert!(drawn.contains(word), "{word}");
        }
        assert!(DRAWING.iter().all(|l| l.chars().count() < 70));
    }

    #[test]
    fn the_three_lines_fit_a_narrow_box() {
        for width in [40, 74, 90] {
            assert!(first_sessions(width).iter().all(|l| l.width() <= width));
        }
    }
}
