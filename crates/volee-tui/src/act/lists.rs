//! The two windows that are a list, Journal and Worktrees (ADR 0071): the line
//! under the cursor, the word that filters, and what one line says in full.
//! What the person left there is found again when the window opens again.

use std::path::PathBuf;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;

use super::draw::Line;
use super::trees::{Group, Stop};
use super::{Effect, Mode};
use crate::app::{App, Zone};
use crate::draw::{fit, put};
use crate::drawer::{Drawer, Press};
use crate::theme::{self, bold, fg};

/// Where the person is in a list.
#[derive(Clone, Debug)]
pub(crate) struct Place<K> {
    /// What the line under the cursor shows.
    pub(crate) on: Option<K>,
    /// Its row, for when it leaves the list: the one that takes its place.
    pub(crate) at: usize,
    /// Only the lines this word is in.
    pub(crate) word: String,
    /// The first line on screen.
    from: usize,
}

impl<K> Default for Place<K> {
    fn default() -> Self {
        Self {
            on: None,
            at: 0,
            word: String::new(),
            from: 0,
        }
    }
}

/// Both lists. Nothing here is read from the daemon.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lists {
    /// The entry, by its id.
    pub(crate) journal: Place<i64>,
    /// The worktree, or the fold of its group.
    pub(crate) trees: Place<(Group, Option<PathBuf>)>,
    /// The closed mission.
    pub(crate) history: Place<super::history::Key>,
    /// How many lines the last drawing had room for.
    rows: usize,
}

/// A line opened to be read in full.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    /// An entry of the journal, by its id.
    Done(i64),
    /// A worktree.
    Tree(PathBuf),
    /// A closed mission.
    Past(super::history::Key),
}

/// Whether `word` is in one of `texts`, whatever the case; no word is in all.
pub(super) fn has<'a>(word: &str, texts: impl IntoIterator<Item = &'a str>) -> bool {
    let word = word.trim().to_lowercase();
    word.is_empty()
        || texts
            .into_iter()
            .any(|text| text.to_lowercase().contains(&word))
}

/// `text` in a column of `width`, cut with an ellipsis or filled with blanks.
pub(crate) fn column(text: &str, width: usize) -> String {
    let mut text = fit(text, width);
    let blanks = width.saturating_sub(text.width());
    text.extend(std::iter::repeat_n(' ', blanks));
    text
}

impl App {
    /// Which of the two lists has the keys.
    fn list_in_front(&self) -> Option<Drawer> {
        let requests = matches!(
            self.drawer(),
            Some(Drawer::Messages | Drawer::ToReview) | None
        );
        let list = !requests;
        self.drawer().filter(|_| list && self.zone == Zone::View)
    }

    /// The word that filters the list on screen.
    pub(crate) fn list_word(&self) -> &str {
        match self.drawer() {
            Some(Drawer::Journal) => &self.act.lists.journal.word,
            Some(Drawer::Worktrees) => &self.act.lists.trees.word,
            Some(Drawer::History) => &self.act.lists.history.word,
            _ => "",
        }
    }

    /// The same, while it is typed.
    pub(super) fn list_word_mut(&mut self) -> Option<&mut String> {
        match self.drawer()? {
            Drawer::Journal => Some(&mut self.act.lists.journal.word),
            Drawer::Worktrees => Some(&mut self.act.lists.trees.word),
            Drawer::History => Some(&mut self.act.lists.history.word),
            Drawer::Messages | Drawer::ToReview => None,
        }
    }

    fn list_len(&self) -> usize {
        match self.drawer() {
            Some(Drawer::Journal) => self.journal_lines().len(),
            Some(Drawer::Worktrees) => self.tree_stops().len(),
            Some(Drawer::History) => self.history_lines().len(),
            _ => 0,
        }
    }

    /// The row under the cursor.
    pub(crate) fn list_at(&self) -> usize {
        match self.drawer() {
            Some(Drawer::Journal) => self.journal_at(),
            Some(Drawer::History) => self.history_at(),
            _ => self.tree_at(),
        }
    }

    /// Puts the cursor on the row `at`, or on the last one.
    pub(crate) fn list_to(&mut self, at: usize) {
        let at = at.min(self.list_len().saturating_sub(1));
        if self.drawn(Drawer::Journal) {
            let on = self.journal_lines().get(at).map(|entry| entry.id);
            self.act.lists.journal.on = on;
            self.act.lists.journal.at = at;
        } else if self.drawn(Drawer::Worktrees) {
            self.act.lists.trees.on = self.tree_key(at);
            self.act.lists.trees.at = at;
        } else if self.drawn(Drawer::History) {
            let on = self
                .history_lines()
                .get(at)
                .map(|card| super::history::key_of(card));
            self.act.lists.history.on = on;
            self.act.lists.history.at = at;
        }
    }

    /// Keeps the cursor on what is under it now: the line it was on may have
    /// left the list.
    pub(crate) fn note_place(&mut self) {
        if self.list_len() > 0 {
            self.list_to(self.list_at());
        }
    }

    fn list_by(&mut self, rows: usize, down: bool) {
        let at = self.list_at();
        self.list_to(if down {
            at.saturating_add(rows)
        } else {
            at.saturating_sub(rows)
        });
    }

    /// Half of what is on screen, as `ctrl+d` moves everywhere.
    fn half(&self) -> usize {
        (self.act.lists.rows / 2).max(1)
    }

    /// Ends the typing of the word, which stays.
    pub(crate) fn leave_find(&mut self) {
        if matches!(self.act.mode, Mode::Find { .. }) {
            self.act.mode = Mode::None;
        }
    }

    /// The keys of the two lists, of their word and of a line opened there.
    /// `None` for a key that is not theirs.
    #[allow(clippy::option_option)] // As every key handler here.
    pub(super) fn list_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        if let Mode::Find { was } = &self.act.mode {
            let was = was.clone();
            self.find_key(key, was);
            return Some(None);
        }
        if let Mode::Entry(entry) = self.act.mode.clone() {
            return self.entry_key(key, &entry);
        }
        let list = self.list_in_front()?;
        if self.act.mode != Mode::None {
            return None;
        }
        if key.modifiers == KeyModifiers::CONTROL {
            let down = match key.code {
                KeyCode::Char('d') => true,
                KeyCode::Char('u') => false,
                _ => return None,
            };
            self.list_by(self.half(), down);
            return Some(None);
        }
        if !(key.modifiers - KeyModifiers::SHIFT).is_empty() {
            return None;
        }
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => self.list_by(1, false),
            KeyCode::Down | KeyCode::Char('j') => self.list_by(1, true),
            KeyCode::Char('g') => self.list_to(0),
            KeyCode::Char('G') => self.list_to(usize::MAX),
            KeyCode::Char('/') => {
                let was = self.list_word().to_owned();
                self.act.mode = Mode::Find { was };
            }
            KeyCode::Enter => return Some(self.open_line()),
            KeyCode::Char('y') if list == Drawer::History => return Some(self.copy_link()),
            KeyCode::Char('c') if list == Drawer::History => return Some(self.take_up()),
            // Nothing folds in the Journal nor in History, and what is under them
            // does not move.
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l')
                if list != Drawer::Worktrees => {}
            KeyCode::Left | KeyCode::Char('h') => self.fold_trees(true),
            KeyCode::Right | KeyCode::Char('l') => self.fold_trees(false),
            KeyCode::Char(c) if list == Drawer::Worktrees && super::is_tree_key(c) => {
                return Some(self.worktree_key(c));
            }
            _ => return None,
        }
        Some(None)
    }

    /// A key while the word is typed: the list follows each letter.
    fn find_key(&mut self, key: KeyEvent, was: String) {
        let chord = !(key.modifiers - KeyModifiers::SHIFT).is_empty();
        match key.code {
            KeyCode::Enter => {
                self.act.mode = Mode::None;
                self.note_place();
            }
            KeyCode::Esc => {
                self.act.mode = Mode::None;
                if let Some(word) = self.list_word_mut() {
                    *word = was;
                }
            }
            KeyCode::Up => self.list_by(1, false),
            KeyCode::Down => self.list_by(1, true),
            KeyCode::Char('u') if key.modifiers == KeyModifiers::CONTROL => {
                if let Some(word) = self.list_word_mut() {
                    word.clear();
                }
            }
            KeyCode::Backspace => {
                if let Some(word) = self.list_word_mut() {
                    word.pop();
                }
            }
            KeyCode::Char(c) if !chord => {
                if let Some(word) = self.list_word_mut() {
                    word.push(c);
                }
            }
            _ => {}
        }
    }

    /// `↵`: the line in full, or what is folded under it. All that was kept of a
    /// closed mission is read then.
    fn open_line(&mut self) -> Option<Effect> {
        let entry = if self.drawn(Drawer::Journal) {
            let entry = self.journal_lines().get(self.journal_at()).copied();
            entry.map(|entry| Entry::Done(entry.id))
        } else if self.drawn(Drawer::History) {
            let card = self.history_on();
            card.map(|card| Entry::Past(super::history::key_of(card)))
        } else {
            self.worktree().map(|row| Entry::Tree(row.path.clone()))
        };
        match entry {
            Some(entry) => {
                self.note_place();
                self.act.scroll = 0;
                let read = match &entry {
                    Entry::Past(key) => {
                        let kept = self.past_kept(key);
                        if self.act.past.as_ref().is_none_or(|(of, _)| of != key) {
                            self.act.past = None;
                        }
                        kept.then(|| Effect::Call(super::Call::Past(key.0.clone(), key.1)))
                    }
                    _ => None,
                };
                self.act.mode = Mode::Entry(entry);
                read
            }
            None if self.drawn(Drawer::Worktrees) => {
                self.fold_trees(false);
                None
            }
            None => None,
        }
    }

    /// Whether the daemon kept more of the mission of `key` than its line.
    fn past_kept(&self, key: &super::history::Key) -> bool {
        let closed = self.snapshot.missions.iter();
        let mut closed = closed.filter(|card| &super::history::key_of(card) == key);
        closed.any(|card| card.closed_on.is_some() && card.history.is_some())
    }

    /// `y`: the address of the closed mission under the cursor goes to the
    /// clipboard, or the person is told why there is none.
    fn copy_link(&mut self) -> Option<Effect> {
        match self.history_link() {
            Ok(address) => Some(Effect::Copy(address)),
            Err(why) => {
                self.note = Some(why);
                None
            }
        }
    }

    /// Whether the line that is open is still in its list, under the cursor.
    fn still_there(&self, entry: &Entry) -> bool {
        match entry {
            Entry::Done(id) => self.act.journal.iter().any(|line| line.id == *id),
            Entry::Tree(path) => self.worktree().is_some_and(|row| &row.path == path),
            Entry::Past(key) => self.past_there(key),
        }
    }

    /// Closes the line that is open once it left its list: its keys would act
    /// on the one that took its place.
    pub(crate) fn settle_entry(&mut self) {
        if matches!(&self.act.mode, Mode::Entry(entry) if !self.still_there(entry)) {
            self.act.mode = Mode::None;
        }
    }

    /// A key on a line that is open.
    #[allow(clippy::option_option)] // As every key handler here.
    fn entry_key(&mut self, key: KeyEvent, entry: &Entry) -> Option<Option<Effect>> {
        let scroll = self.act.scroll;
        let half = u16::try_from(self.half()).unwrap_or(u16::MAX);
        if key.modifiers == KeyModifiers::CONTROL {
            self.act.scroll = match key.code {
                KeyCode::Char('d') => scroll.saturating_add(half),
                KeyCode::Char('u') => scroll.saturating_sub(half),
                _ => return None,
            };
            return Some(None);
        }
        if !(key.modifiers - KeyModifiers::SHIFT).is_empty() {
            return Some(None);
        }
        match key.code {
            KeyCode::Esc | KeyCode::Enter => self.act.mode = Mode::None,
            KeyCode::Char('q') => {
                self.act.mode = Mode::None;
                self.closed_by_a_key();
            }
            KeyCode::Up | KeyCode::Char('k') => self.act.scroll = scroll.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.act.scroll = scroll.saturating_add(1),
            KeyCode::Char('g') => self.act.scroll = 0,
            KeyCode::Char('G') => self.act.scroll = u16::MAX,
            // What the daemon answers opens over the list only.
            KeyCode::Char('s') if matches!(entry, Entry::Tree(_)) && self.still_there(entry) => {
                self.act.mode = Mode::None;
                return Some(self.worktree_key('s'));
            }
            // Those of all the worktrees are for the list.
            KeyCode::Char(c @ ('c' | 'd' | 'e' | 'E' | 'p' | super::BUILDS))
                if matches!(entry, Entry::Tree(_)) && self.still_there(entry) =>
            {
                return Some(self.worktree_key(c));
            }
            KeyCode::Char('y') if matches!(entry, Entry::Past(_)) => {
                return Some(self.copy_link());
            }
            KeyCode::Char('?') => return None,
            _ => {}
        }
        Some(None)
    }

    /// A click on a row: it is chosen, and opens when it was already.
    pub(crate) fn list_click(&mut self, row: usize) {
        self.leave_find();
        if self.list_at() == row {
            // What it reads is asked once the click is done.
            if let Some(read) = self.open_line() {
                self.then = Some(read);
            }
        } else {
            self.list_to(row);
        }
    }

    /// The wheel while a list is open: it moves the list, or the text of a line
    /// that is open, and never the agent under them. `false` with no list.
    pub(crate) fn list_wheel(&mut self, down: bool) -> bool {
        const LINES: u16 = 3;
        if self.list_in_front().is_none() {
            return false;
        }
        match self.act.mode {
            _ if self.overlay.is_some() => {}
            Mode::None | Mode::Find { .. } => self.list_by(usize::from(LINES), down),
            Mode::Entry(_) if down => {
                self.act.scroll = self.act.scroll.saturating_add(LINES);
            }
            Mode::Entry(_) => self.act.scroll = self.act.scroll.saturating_sub(LINES),
            _ => {}
        }
        true
    }

    /// The keys that do the same in both lists, after `first`, for the bottom
    /// border: `filter` only where there is something to filter.
    pub(super) fn list_keys(&self, first: &str) -> String {
        if matches!(self.act.mode, Mode::Find { .. }) {
            return "↵ keep   ↑↓ choose   ctrl+u all of them   esc as it was".to_owned();
        }
        if self.act.mode != Mode::None {
            // The window over it has the keys, and says its own.
            return String::new();
        }
        let mut keys: Vec<&str> = Vec::new();
        keys.extend(Some(first).filter(|first| !first.is_empty()));
        let many = self.list_len();
        if many > 0 || !self.list_word().is_empty() {
            keys.push("/ filter");
        }
        if many > 1 {
            keys.extend(["j k choose", "g G ends"]);
        }
        keys.join("   ")
    }

    /// The first line of a list: `said`, the word that filters, and how many
    /// lines are out of sight.
    fn head(&self, buffer: &mut Buffer, room: Rect, said: &str, out: (usize, usize)) {
        let mut sides = String::new();
        if out.0 > 0 {
            sides = format!("▴ {}", out.0);
        }
        if out.1 > 0 {
            let gap = if sides.is_empty() { "" } else { "  " };
            sides = format!("{sides}{gap}▾ {}", out.1);
        }
        let wide = u16::try_from(sides.width()).unwrap_or(0).min(room.width);
        put(
            buffer,
            room.right() - wide,
            room.y,
            wide,
            &sides,
            fg(theme::DIM),
        );
        let left = room.width.saturating_sub(wide + 2);
        let end = put(buffer, room.x, room.y, left, said, bold(theme::MAUVE));
        let typing = matches!(self.act.mode, Mode::Find { .. });
        let word = self.list_word();
        if typing || !word.is_empty() {
            let word = format!("/ {word}{}", if typing { "▏" } else { "" });
            let at = end + 2;
            let left = (room.x + left).saturating_sub(at);
            put(buffer, at, room.y, left, &word, bold(theme::YELLOW));
        }
    }
}

/// How many lines say more of the one under the cursor, and the one that parts
/// them from the list. None on a screen too small for both.
fn foot_of(room: Rect) -> u16 {
    if room.height >= 10 { 4 } else { 0 }
}

/// A line of a list, and the row of the cursor it is, if it is one.
pub(super) type Row = (Line, Option<usize>);

/// Draws a list in `room`: `said` above it, the lines around the cursor, and
/// `foot` under it. `none` is what an empty list says.
pub(super) fn draw(
    app: &mut App,
    buffer: &mut Buffer,
    room: Rect,
    said: &str,
    none: &str,
    lines: &[Row],
    foot: &[Line],
) {
    if room.height < 2 {
        return;
    }
    let under = foot_of(room);
    let list = Rect {
        y: room.y + 1,
        height: room.height - 1 - under,
        ..room
    };
    let visible = usize::from(list.height);
    app.act.lists.rows = visible;
    let at = app.list_at();
    let on = lines.iter().position(|(_, row)| *row == Some(at));
    let from = from_of(app).map_or(0, |from| follow(lines, on.unwrap_or(0), *from, visible));
    if let Some(kept) = from_of(app) {
        *kept = from;
    }
    // Headings are no lines of the list: only what can be chosen is counted.
    let count = |lines: &[Row]| lines.iter().filter(|(_, row)| row.is_some()).count();
    let until = (from + visible).min(lines.len());
    app.head(
        buffer,
        room,
        said,
        (count(&lines[..from]), count(&lines[until..])),
    );
    if lines.is_empty() {
        let word = app.list_word().trim();
        let none = if word.is_empty() {
            none.to_owned()
        } else {
            format!("Nothing here has « {word} ».")
        };
        put(
            buffer,
            list.x + 2,
            list.y,
            list.width.saturating_sub(2),
            &none,
            fg(theme::DIM),
        );
        return;
    }
    for (y, ((text, style), row)) in (list.y..list.bottom()).zip(&lines[from..until]) {
        let chosen = row.is_some() && *row == Some(at);
        // The first two columns are for the cursor.
        let x = list.x + 2;
        let width = list.right().saturating_sub(x);
        let style = if chosen {
            bold(theme::LAVENDER)
        } else {
            *style
        };
        put(buffer, x, y, width, text, style);
        if chosen {
            // Right before the words, however far in they start.
            let before = text.len() - text.trim_start_matches(' ').len();
            let before = u16::try_from(before).unwrap_or(0);
            put(buffer, list.x + before, y, 1, "▸", bold(theme::LAVENDER));
        }
        if let Some(row) = row {
            let line = Rect::new(list.x, y, list.width, 1);
            app.presses.push((line, Press::Row(*row)));
        }
    }
    if under == 0 {
        return;
    }
    let line = "─".repeat(usize::from(room.width));
    put(
        buffer,
        room.x,
        list.bottom(),
        room.width,
        &line,
        fg(theme::FAINT),
    );
    let most = usize::from(under - 1);
    for (index, (text, style)) in foot.iter().take(most).enumerate() {
        let y = list.bottom() + 1 + u16::try_from(index).unwrap_or(0);
        let more = index + 1 == most && foot.len() > most;
        let text = if more {
            // Cut by its end, so that what is left out is said.
            let text = fit(text, usize::from(room.width).saturating_sub(2));
            format!("{} …", text.trim_end_matches('…').trim_end())
        } else {
            text.clone()
        };
        put(buffer, room.x, y, room.width, &text, *style);
    }
}

/// The first line on screen of the list that is open.
fn from_of(app: &mut App) -> Option<&mut usize> {
    match app.drawer()? {
        Drawer::Journal => Some(&mut app.act.lists.journal.from),
        Drawer::Worktrees => Some(&mut app.act.lists.trees.from),
        Drawer::History => Some(&mut app.act.lists.history.from),
        Drawer::Messages | Drawer::ToReview => None,
    }
}

/// The first line to draw: the one of the last drawing, unless the line `on` or
/// its headings would be out of sight.
fn follow(lines: &[Row], on: usize, from: usize, visible: usize) -> usize {
    let above = lines[..on.min(lines.len())].iter().rev();
    let headings = above.take_while(|(_, row)| row.is_none()).count();
    let most = lines.len().saturating_sub(visible);
    let low = (on + 1).saturating_sub(visible);
    // Its headings too, when they fit with it.
    let high = (on - headings).max(low);
    from.min(most).clamp(low, high)
}

impl App {
    /// The row of a worktree or of a fold, by what it shows: the row itself,
    /// else the fold it went into, else the line that took its place.
    pub(crate) fn tree_at(&self) -> usize {
        let stops = self.tree_stops();
        let find = |stop: &Stop| stops.iter().position(|known| known == stop);
        let rows = &self.act.worktrees.rows;
        let place = &self.act.lists.trees;
        let found = place.on.as_ref().and_then(|(group, path)| match path {
            None => find(&Stop::Fold(group.clone())),
            Some(path) => {
                let at = rows.iter().position(|row| &row.path == path)?;
                find(&Stop::Row(at)).or_else(|| find(&Stop::Fold(self.group_of(&rows[at]))))
            }
        });
        found.unwrap_or_else(|| self.instead(place.at, stops.len()))
    }

    /// The row the cursor is on when its line is not in a list of `many`: the
    /// one that took its place, or the first that has the word being typed.
    pub(super) fn instead(&self, at: usize, many: usize) -> usize {
        if matches!(self.act.mode, Mode::Find { .. }) {
            return 0;
        }
        at.min(many.saturating_sub(1))
    }

    /// What the row `at` of the worktrees shows.
    pub(super) fn tree_key(&self, at: usize) -> Option<(Group, Option<PathBuf>)> {
        Some(match self.tree_stops().get(at)? {
            Stop::Fold(group) => (group.clone(), None),
            Stop::Row(at) => {
                let row = self.act.worktrees.rows.get(*at)?;
                (self.group_of(row), Some(row.path.clone()))
            }
        })
    }
}

#[cfg(test)]
mod tests;
