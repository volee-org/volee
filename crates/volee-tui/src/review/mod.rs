//! The review window: the work of an agent read as a pull request is read
//! (ADR 0086). The tree of the change on the left, the diff of one file drawn
//! by volee beside it, file by file and change by change, by keyboard and by
//! mouse.
//!
//! The window opens at once and says what it waits for: the tree is asked of
//! the daemon when it opens (`change.tree`), and the diff of a file when that
//! file is shown (`change.file`), one request at a time. Nothing here reads
//! git. Two things outlive the window, and the daemon keeps both: what the
//! person marked read (`space`, `change.mark`), which comes back with the
//! tree, and their remarks ([`remarks`]), drafts until `s` sends them.

mod diff;
mod draw;
mod end;
mod explain;
mod remarks;
pub(crate) mod sample;
mod summary;
mod syntax;
#[cfg(test)]
mod tests;
mod tree;

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use volee_proto::act::WorkView;
use volee_proto::change::{
    ChangeTree, FileChange, FileDiff, FileParams, MarkParams, Marked, TreeParams,
};

use crate::act::{Call, Open};
use crate::app::{App, Effect, Overlay};

pub(crate) use draw::{draw, keys};
pub(crate) use remarks::{Answer, Asked};
use tree::Stop;

/// From this many columns on, the tree stays beside the diff. Under it the
/// diff is alone, and `t` shows the tree in its place (ADR 0086, point 10).
pub(crate) const WIDE: u16 = 120;
/// From this many columns on, the work is written beside the diff, and `u`
/// puts the old and the new side by side. Under it `u` is refused: each side
/// would have fewer than fifty columns of text.
pub(crate) const TWO_COLUMNS: u16 = 160;
/// How many diffs are kept once read: the oldest goes first.
const KEPT: usize = 24;
/// How many lines one notch of the wheel moves.
const WHEEL: usize = 3;

/// What `u` answers on a screen too narrow.
fn too_narrow(width: u16) -> String {
    format!("too narrow for two columns: they need {TWO_COLUMNS} columns, this screen has {width}")
}

/// Which column the keys move in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Focus {
    #[default]
    Diff,
    Tree,
}

/// The diff of one file, laid out both ways.
#[derive(Clone, Debug)]
pub(crate) struct Read {
    diff: FileDiff,
    one: diff::Rows,
    two: diff::Rows,
    /// What names the colours of its lines ([`syntax::key`]).
    colours: u64,
}

impl Read {
    fn of(diff: FileDiff) -> Self {
        Self {
            one: diff::unified(&diff),
            two: diff::side_by_side(&diff),
            colours: syntax::key(&diff),
            diff,
        }
    }

    fn rows(&self, two: bool) -> &diff::Rows {
        if two { &self.two } else { &self.one }
    }
}

/// What the daemon answered about a file.
#[derive(Clone, Debug)]
enum Got {
    Read(Box<Read>),
    Failed(String),
}

/// Where the cursor goes in a file that was just opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Land {
    /// It is where it has to be.
    #[default]
    Settled,
    /// On its first change.
    First,
    /// On its last change.
    Last,
}

/// Where things were drawn last, for the mouse and for the size of a page.
#[derive(Clone, Debug, Default)]
pub(crate) struct View {
    /// The lines of the tree, each with where the cursor stops on it.
    tree_rows: Vec<(Rect, Stop)>,
    /// The whole column of the tree.
    tree: Rect,
    /// The lines of the diff: the first is the row `top`.
    text: Rect,
    /// The words that close the window, on its frame.
    close: Rect,
    /// How many lines of the tree fit.
    tree_height: usize,
}

/// The whole state of the window.
#[derive(Clone, Debug, Default)]
#[allow(clippy::struct_excessive_bools)] // Each is one fact, true or not by itself.
pub(crate) struct Window {
    /// The agent whose work is read.
    pub(crate) session: String,
    name: String,
    branch: Option<String>,
    base: Option<String>,
    cwd: PathBuf,
    /// A diff tool of the person is there: `D` opens it.
    pub(crate) tool: bool,
    /// The person went to their diff tool: the window comes back after it.
    away: bool,
    tree: Option<ChangeTree>,
    /// Why the tree is not read.
    why: Option<String>,
    asked_tree: bool,
    /// The closing words of the agent, its commits and what it left open.
    work: Option<Box<WorkView>>,
    /// They were asked of the daemon.
    work_asked: bool,
    /// What the work is, in three parts: asked, done, to know.
    summary: summary::Known,
    summary_asked: bool,
    /// The whole request is open over the window.
    request: Option<summary::Request>,
    /// The choices that end the review are open over the window.
    end: Option<end::End>,
    /// The explanation is shown in place of the diff.
    explain: Option<Box<explain::Pane>>,
    /// The line of the file shown to go to, once its diff is read.
    goto: Option<u32>,
    /// What was chosen, on its way to the daemon.
    approving: Option<end::Choice>,
    /// The merge of today was chosen: the window closes for its confirmation.
    leaves_to_merge: bool,
    /// The work is back after an approval: what it is is asked first, so that
    /// the window opens on what changed since.
    back: bool,
    /// The approved commit, when only what changed after it is shown.
    since: Option<String>,
    /// Every file by its path, not the reading order.
    plain: bool,
    folds: tree::Folds,
    /// The folded files the person opened all the same, by their path.
    unfolded: BTreeSet<String>,
    /// Where the cursor of the tree is.
    at: Option<Stop>,
    /// The file whose diff is shown.
    file: Option<usize>,
    read: HashMap<String, Got>,
    kept: VecDeque<String>,
    /// The file asked of the daemon, with the first line asked.
    asked: Option<(String, u32)>,
    /// The rest of a diff the person asked for: its file and its first line.
    rest: Option<(String, u32)>,
    land: Land,
    pub(crate) focus: Focus,
    /// The person asked for two columns.
    side: bool,
    /// Two columns are drawn: asked for, and the screen is wide enough.
    two: bool,
    /// On a narrow screen, the tree is shown in the place of the diff.
    in_tree: bool,
    /// The row of the diff the cursor is on.
    line: usize,
    /// The first row of the diff shown.
    top: usize,
    tree_top: usize,
    /// The tree keeps its cursor in sight: the wheel lets go of it.
    tree_follows: bool,
    /// The keys of the window are shown over it.
    help: bool,
    /// The files whose mark is being written by the daemon, by their path.
    marking: BTreeSet<String>,
    /// The remarks of the person on this change: drafts, and those sent.
    remarks: Vec<volee_proto::change::Remark>,
    /// They were asked of the daemon.
    remarks_asked: bool,
    /// The daemon said what they are: none is not "not read yet".
    remarks_read: bool,
    /// A remark is being written, in its box.
    writing: Option<remarks::Writing>,
    /// One is on its way to the daemon: it comes back in its box if it is
    /// not kept.
    keeping: Option<remarks::Writing>,
    /// Where the send of the drafts is: asked, shown, leaving.
    send: Option<remarks::Send>,
    /// What the window answers to the last key: the bottom line takes it.
    said: Option<String>,
    view: View,
}

impl Window {
    fn files(&self) -> &[FileChange] {
        self.tree.as_ref().map_or(&[], |tree| &tree.files)
    }

    /// The file whose diff is shown.
    fn shown(&self) -> Option<&FileChange> {
        self.files().get(self.file?)
    }

    /// Whether `file` is folded on one line: nobody reads it, unless they ask.
    fn folded(&self, file: &FileChange) -> bool {
        file.group.folded() && !self.unfolded.contains(&file.path)
    }

    /// The diff of the file shown, once it is read.
    fn diff(&self) -> Option<&Read> {
        match self.read.get(&self.shown()?.path)? {
            Got::Read(read) => Some(read),
            Got::Failed(_) => None,
        }
    }

    fn rows(&self) -> Option<&diff::Rows> {
        self.diff().map(|read| read.rows(self.two))
    }

    fn lines_of_the_tree(&self) -> Vec<tree::Row> {
        self.tree
            .as_ref()
            .map_or_else(Vec::new, |tree| tree::rows(tree, self.plain, &self.folds))
    }

    /// The files `tab` walks through, in the order of the tree.
    fn order(&self) -> Vec<usize> {
        self.tree
            .as_ref()
            .map_or_else(Vec::new, |tree| tree::reading(tree, self.plain))
    }

    /// The place of the file shown among those that are read, from 1, and
    /// how many they are.
    fn place(&self) -> Option<(usize, usize)> {
        let order = self.order();
        let at = order.iter().position(|at| Some(*at) == self.file)?;
        Some((at + 1, order.len()))
    }

    /// Sets whether the file at `path` is read, and keeps the count of the
    /// tree: the files read among those that are not folded.
    fn set_read(&mut self, path: &str, read: bool) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        let Some(file) = tree.files.iter_mut().find(|file| file.path == path) else {
            return;
        };
        if file.read == read {
            return;
        }
        file.read = read;
        if !file.group.folded() {
            let count = &mut tree.counts.read;
            *count = if read {
                count.saturating_add(1)
            } else {
                count.saturating_sub(1)
            };
        }
    }

    /// `space`: marks read the file under the cursor of the tree, or the one
    /// whose diff is shown, or takes its mark away. It is shown at once; the
    /// daemon keeps it, and what it answers undoes it when it could not.
    fn mark(&mut self, on_the_tree: bool) -> Option<MarkParams> {
        let place = if on_the_tree {
            let Some(Stop::File(place)) = self.at else {
                self.said = Some("Choose a file: a folder is not marked read.".to_owned());
                return None;
            };
            Some(place)
        } else {
            self.file
        };
        let file = self.files().get(place?)?;
        let params = MarkParams {
            session_id: self.session.clone(),
            path: file.path.clone(),
            contents: file.contents(),
            read: !file.read,
        };
        if file.edited && params.read {
            self.said = Some(format!(
                "{} is edited and not committed: a mark would not hold. Mark it once it is \
                 committed.",
                file.name()
            ));
            return None;
        }
        if !self.marking.insert(params.path.clone()) {
            self.said = Some("The mark of this file is being written: one moment.".to_owned());
            return None;
        }
        self.set_read(&params.path, params.read);
        Some(params)
    }

    /// Whether the tree is what the keys move in, and what is in sight.
    fn on_the_tree(&self, width: u16) -> bool {
        if width >= WIDE {
            self.focus == Focus::Tree
        } else {
            self.in_tree
        }
    }

    /// Two columns only where the screen has room for them: a screen that
    /// was made narrower goes back to one, with the cursor on the same line.
    fn settle(&mut self, width: u16) {
        let two = self.side && width >= TWO_COLUMNS;
        if two == self.two {
            return;
        }
        let on = self.rows().and_then(|rows| rows.rows.get(self.line)?.at());
        self.two = two;
        if let Some(on) = on
            && let Some(line) = self.rows().and_then(|rows| rows.find(on))
        {
            self.top = line.saturating_sub(self.line.saturating_sub(self.top));
            self.line = line;
        }
    }

    /// Shows the file `at` of the tree; its diff is asked for if it is not
    /// there.
    fn open(&mut self, at: usize, land: Land) {
        let Some(file) = self.files().get(at) else {
            return;
        };
        // A file reached under a folded folder shows where it is.
        if let Some(key) = tree::folder_of(file, self.plain)
            && self.folds.folded(&key)
        {
            self.folds.turn(&key);
        }
        self.file = Some(at);
        self.at = Some(Stop::File(at));
        self.tree_follows = true;
        (self.line, self.top) = (0, 0);
        self.land = land;
        self.landed();
    }

    /// Puts the cursor where the file was opened for, once its diff is read.
    fn landed(&mut self) {
        let Some(rows) = self.rows() else {
            return;
        };
        let to = match self.land {
            Land::Settled => return,
            Land::First => rows.changes.first(),
            Land::Last => rows.changes.last(),
        };
        self.line = to.copied().unwrap_or(0);
        self.land = Land::Settled;
        self.keep_in_sight();
    }

    /// Keeps a few lines around the cursor in sight, after a key moved it.
    fn keep_in_sight(&mut self) {
        const AROUND: usize = 3;
        let height = usize::from(self.view.text.height);
        if height == 0 {
            return;
        }
        let around = AROUND.min(height.saturating_sub(1) / 2);
        if self.line < self.top + around {
            self.top = self.line.saturating_sub(around);
        } else if self.line + around >= self.top + height {
            self.top = self.line + around + 1 - height;
        }
    }

    /// The next file that is read, or the one before; `false` at the end.
    fn turn_file(&mut self, forward: bool, land: Land) -> bool {
        let order = self.order();
        let now = order.iter().position(|at| Some(*at) == self.file);
        let to = match (now, forward) {
            (None, _) => order.first(),
            (Some(now), true) => order.get(now + 1),
            (Some(now), false) => now.checked_sub(1).and_then(|at| order.get(at)),
        };
        let Some(to) = to.copied() else {
            return false;
        };
        self.open(to, land);
        true
    }

    /// The next change, or the one before: in this file, else in the next
    /// file that is read.
    fn turn_change(&mut self, forward: bool) {
        let Some(rows) = self.rows() else {
            // Not read yet, or folded: the file after it, at its first change.
            let land = if forward { Land::First } else { Land::Last };
            if !self.turn_file(forward, land) {
                self.said = Some(Self::no_more(forward));
            }
            return;
        };
        let to = if forward {
            rows.changes.iter().find(|start| **start > self.line)
        } else {
            rows.changes.iter().rev().find(|start| **start < self.line)
        };
        if let Some(to) = to.copied() {
            self.line = to;
            return;
        }
        let land = if forward { Land::First } else { Land::Last };
        if !self.turn_file(forward, land) {
            self.said = Some(Self::no_more(forward));
        }
    }

    fn no_more(forward: bool) -> String {
        if forward {
            "This is the last change of the last file.".to_owned()
        } else {
            "This is the first change of the first file.".to_owned()
        }
    }

    /// Moves the cursor of the diff by `by` rows.
    fn move_line(&mut self, by: isize) {
        let Some(count) = self.rows().map(|rows| rows.rows.len()) else {
            return;
        };
        let last = count.saturating_sub(1);
        self.line = self.line.saturating_add_signed(by).min(last);
    }

    /// Moves the cursor of the tree to the stop `by` further.
    fn move_stop(&mut self, by: isize) {
        let stops: Vec<Stop> = self
            .lines_of_the_tree()
            .iter()
            .filter_map(tree::Row::stop)
            .collect();
        if stops.is_empty() {
            return;
        }
        let now = self
            .at
            .as_ref()
            .and_then(|at| stops.iter().position(|stop| stop == at));
        let to = match now {
            None => 0,
            Some(now) => now.saturating_add_signed(by).min(stops.len() - 1),
        };
        self.stop_on(stops[to].clone());
    }

    /// Puts the cursor of the tree on `stop`: a file shows its diff.
    fn stop_on(&mut self, stop: Stop) {
        self.tree_follows = true;
        match stop {
            Stop::File(at) if self.file != Some(at) => self.open(at, Land::First),
            stop => self.at = Some(stop),
        }
    }

    /// `↵`, `→` and `←` on the line of the tree under the cursor.
    fn turn_stop(&mut self, code: KeyCode) {
        match self.at.clone() {
            Some(Stop::Folder(key)) if code != KeyCode::Left => {
                self.folds.turn(&key);
                // The cursor stays on what it opened: its first file.
                let rows = self.lines_of_the_tree();
                let folder = rows.iter().position(
                    |row| matches!(row, tree::Row::Folder { key: own, .. } if *own == key),
                );
                let first = folder.and_then(|at| rows.get(at + 1)?.stop());
                if let Some(first) = first {
                    self.stop_on(first);
                }
            }
            Some(Stop::File(at)) if code == KeyCode::Left => {
                let key = self
                    .files()
                    .get(at)
                    .and_then(|file| tree::folder_of(file, self.plain));
                if let Some(key) = key {
                    self.folds.turn(&key);
                    self.at = Some(Stop::Folder(key));
                }
            }
            Some(Stop::File(at)) if code == KeyCode::Enter => {
                if let Some(path) = self.files().get(at).map(|file| file.path.clone()) {
                    self.unfolded.insert(path);
                }
                self.focus = Focus::Diff;
                self.in_tree = false;
            }
            _ => {}
        }
    }

    /// `↵` on the diff: asks again for what was not read, shows a folded
    /// file, or loads what was cut.
    fn enter(&mut self) {
        if self.tree.is_none() {
            self.why = None;
            return;
        }
        let Some(file) = self.shown() else {
            return;
        };
        let path = file.path.clone();
        if self.folded(file) {
            self.unfolded.insert(path);
            return;
        }
        if matches!(self.read.get(&path), Some(Got::Failed(_))) {
            self.read.remove(&path);
            self.kept.retain(|kept| *kept != path);
            return;
        }
        let rest = self.diff().and_then(|read| {
            let row = read.rows(self.two).rows.get(self.line);
            read.diff
                .rest
                .filter(|_| matches!(row, Some(diff::Row::Rest(_))))
        });
        if let Some(rest) = rest {
            self.rest = Some((path, rest.offset));
        }
    }

    /// Keeps what the daemon read of the file at `path`.
    fn keep(&mut self, path: &str, got: Got) {
        if !self.read.contains_key(path) {
            self.kept.push_back(path.to_owned());
        }
        self.read.insert(path.to_owned(), got);
        let shown = self.shown().map(|file| file.path.clone());
        while self.kept.len() > KEPT {
            let Some(oldest) = self.kept.pop_front() else {
                break;
            };
            if Some(&oldest) == shown.as_ref() {
                self.kept.push_back(oldest);
                continue;
            }
            self.read.remove(&oldest);
        }
    }

    /// One notch of the wheel over the tree, or over the diff.
    fn wheel(&mut self, over_the_tree: bool, down: bool) {
        if over_the_tree {
            let last = self
                .lines_of_the_tree()
                .len()
                .saturating_sub(self.view.tree_height.max(1));
            self.tree_follows = false;
            self.tree_top = if down {
                (self.tree_top + WHEEL).min(last)
            } else {
                self.tree_top.saturating_sub(WHEEL)
            };
            return;
        }
        let Some(count) = self.rows().map(|rows| rows.rows.len()) else {
            return;
        };
        let height = usize::from(self.view.text.height).max(1);
        let last = count.saturating_sub(height);
        self.top = if down {
            (self.top + WHEEL).min(last)
        } else {
            self.top.saturating_sub(WHEEL)
        };
        // The cursor comes along: the next key goes on from what is read.
        self.line = self.line.clamp(self.top, self.top + height - 1);
        self.line = self.line.min(count.saturating_sub(1));
    }
}

/// Whether a program is installed. A test never looks at the machine.
fn installed(name: &str) -> bool {
    !cfg!(test) && crate::run::on_path(name)
}

impl App {
    /// Whether the person has a diff tool of their own: one they named in
    /// `diff`, or delta or lazygit on this machine.
    fn their_diff_tool(&self) -> bool {
        let settings = &self.act.settings;
        let named = settings.diff_set || !matches!(settings.diff.as_str(), "" | "delta");
        named || installed("delta") || installed("lazygit")
    }

    /// Opens the review window on the work of the agent of `session`. It
    /// opens at once, and asks the daemon for the tree of the change.
    pub(crate) fn open_review(&mut self, session: &str) -> Option<Effect> {
        let Some(agent) = self.agent(session) else {
            self.say("This agent is no longer listed: there is no work to read.".to_owned());
            return None;
        };
        let work = self.act.work.as_ref().filter(|w| w.session_id == session);
        let window = Window {
            session: session.to_owned(),
            name: volee_proto::mission::display_name(agent),
            branch: agent.branch.clone(),
            base: agent.base.clone(),
            cwd: agent.cwd.clone(),
            tool: self.their_diff_tool(),
            work: work.cloned().map(Box::new),
            back: agent
                .to_review
                .as_ref()
                .and_then(|to_review| to_review.why.as_deref())
                .is_some_and(|why| why.starts_with("back in To review")),
            tree_follows: true,
            ..Window::default()
        };
        *self.review = window;
        self.overlay = Some(Overlay::Review);
        self.next_review()
    }

    fn close_review(&mut self) {
        self.overlay = None;
        *self.review = Window::default();
    }

    /// Comes back to the window after the person's diff tool, once nothing
    /// is over the screen.
    pub(crate) fn back_to_the_review(&mut self) {
        if self.review.away && self.popup.is_none() && self.overlay.is_none() {
            self.review.away = false;
            self.overlay = Some(Overlay::Review);
        }
    }

    /// What to ask of the daemon now, if anything: the tree first, then the
    /// diff of the file shown, one request at a time, and last the closing
    /// words of the agent when the work was not open under the window.
    pub(super) fn next_review(&mut self) -> Option<Effect> {
        let window = &mut *self.review;
        if window.tree.is_none() {
            if window.asked_tree || window.why.is_some() {
                return None;
            }
            if window.back && !std::mem::replace(&mut window.summary_asked, true) {
                return Some(Effect::Call(Call::Summary(window.session.clone())));
            }
            window.asked_tree = true;
            return Some(Effect::Call(Call::ChangeTree(TreeParams {
                session_id: window.session.clone(),
                since: window.since.clone(),
                ..TreeParams::default()
            })));
        }
        if window.asked.is_some() {
            return None;
        }
        // The rest of a diff the person asked for, else the file shown.
        let wanted = window.rest.take().or_else(|| {
            let file = window.shown()?;
            let read = window.folded(file) || window.read.contains_key(&file.path);
            (!read).then(|| (file.path.clone(), 0))
        });
        let Some((path, offset)) = wanted else {
            // What the work is once the first file is there, then the remarks
            // and the work.
            if !std::mem::replace(&mut window.summary_asked, true) {
                return Some(Effect::Call(Call::Summary(window.session.clone())));
            }
            if !std::mem::replace(&mut window.remarks_asked, true) {
                let params = volee_proto::change::RemarksParams {
                    session_id: window.session.clone(),
                };
                return Some(Effect::Call(Call::Remarks(Box::new(Asked::Read(params)))));
            }
            if window.work.is_some() || std::mem::replace(&mut window.work_asked, true) {
                return None;
            }
            return Some(Effect::Call(Call::Work(window.session.clone())));
        };
        let tree = window.tree.as_ref()?;
        let params = FileParams {
            session_id: window.session.clone(),
            path: path.clone(),
            from: Some(tree.from.clone()),
            to: Some(tree.to.clone()),
            offset,
            ..FileParams::default()
        };
        window.asked = Some((path, offset));
        Some(Effect::Call(Call::ChangeFile(Box::new(params))))
    }

    /// A key in the window. What it answers is said on the bottom line, until
    /// the next key.
    pub(crate) fn review_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let effect = self.review_pressed(key);
        self.review_says();
        effect
    }

    /// What the window answered goes where every answer is read.
    fn review_says(&mut self) {
        if let Some(said) = self.review.said.take() {
            self.note = Some(said);
        }
    }

    fn review_pressed(&mut self, key: KeyEvent) -> Option<Effect> {
        let width = self.width;
        let window = &mut *self.review;
        window.said = None;
        window.settle(width);
        // Any key closes the keys and does nothing else: a key pressed to leave
        // them never marks a file, writes a remark or sends.
        if std::mem::take(&mut window.help) {
            return None;
        }
        // A remark being written takes every key, and so does the send.
        if window.writing.is_some() {
            return window.remark_key(key);
        }
        if window.send.is_some() {
            return window.send_key(key);
        }
        if window.request.is_some() || window.end.is_some() || window.explain.is_some() {
            return self.over_the_review(key);
        }
        let tree = window.on_the_tree(width);
        let page = isize::try_from(usize::from(window.view.text.height).max(2) - 1).unwrap_or(1);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.close_review();
                return None;
            }
            KeyCode::Char('?') => window.help = true,
            KeyCode::Tab => {
                if !window.turn_file(true, Land::First) {
                    window.said = Some("This is the last file.".to_owned());
                }
            }
            KeyCode::BackTab => {
                if !window.turn_file(false, Land::First) {
                    window.said = Some("This is the first file.".to_owned());
                }
            }
            KeyCode::Char(']') => window.turn_change(true),
            KeyCode::Char('[') => window.turn_change(false),
            KeyCode::Char('t') => {
                if width >= WIDE {
                    window.focus = match window.focus {
                        Focus::Diff => Focus::Tree,
                        Focus::Tree => Focus::Diff,
                    };
                } else {
                    window.in_tree = !window.in_tree;
                }
                window.tree_follows = true;
            }
            KeyCode::Char('T') => {
                window.plain = !window.plain;
                window.tree_follows = true;
                // A folded folder the cursor was on is not in the other tree.
                if matches!(window.at, Some(Stop::Folder(_))) {
                    window.at = window.file.map(Stop::File);
                }
            }
            KeyCode::Char('u') => {
                if !window.side && width < TWO_COLUMNS {
                    window.said = Some(too_narrow(width));
                } else {
                    window.side = !window.side;
                    window.settle(width);
                }
            }
            KeyCode::Char('D') => return self.their_diff(),
            KeyCode::Char('v') => window.open_request(),
            KeyCode::Char('d') => window.open_end(),
            KeyCode::Char(key @ ('a' | 'r')) => return window.open_pane(key == 'r'),
            KeyCode::Char('w') => window.turn_since(),
            KeyCode::Char('c') => window.remark(tree, false),
            KeyCode::Char('C') => window.remark(tree, true),
            // It asks first, always: nothing leaves on this key.
            KeyCode::Char('s') => return window.ask_send(),
            KeyCode::Char(' ') => {
                if let Some(mark) = window.mark(tree) {
                    return Some(Effect::Call(Call::ChangeMark(Box::new(mark))));
                }
            }
            KeyCode::Enter if window.tree.is_none() => window.enter(),
            KeyCode::Up | KeyCode::Char('k') if tree => window.move_stop(-1),
            KeyCode::Down | KeyCode::Char('j') if tree => window.move_stop(1),
            KeyCode::Enter | KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l') if tree => {
                window.turn_stop(match key.code {
                    KeyCode::Char('h') => KeyCode::Left,
                    KeyCode::Char('l') => KeyCode::Right,
                    code => code,
                });
            }
            KeyCode::Up | KeyCode::Char('k') => window.move_line(-1),
            KeyCode::Down | KeyCode::Char('j') => window.move_line(1),
            KeyCode::PageUp => window.move_line(-page),
            KeyCode::PageDown => window.move_line(page),
            KeyCode::Home | KeyCode::Char('g') => window.move_line(isize::MIN),
            KeyCode::End | KeyCode::Char('G') => window.move_line(isize::MAX),
            KeyCode::Enter => window.enter(),
            _ => {}
        }
        self.review.keep_in_sight();
        // The remark of the line the cursor came to, when nothing else is said.
        let window = &mut *self.review;
        if window.said.is_none() && window.writing.is_none() {
            window.said = window.remark_here().map(draw::remark_words);
        }
        self.next_review()
    }

    /// `D`: the person's own diff tool, in the popup of ADR 0039. The window
    /// comes back when the tool is closed.
    fn their_diff(&mut self) -> Option<Effect> {
        let window = &mut *self.review;
        if !window.tool {
            window.said = Some(
                "No diff tool of yours is installed: `diff` in config.lua names one.".to_owned(),
            );
            return None;
        }
        let base = window.tree.as_ref().map(|tree| tree.base.clone());
        let Some(base) = base.or_else(|| window.base.clone()) else {
            window.said = Some("The branch this work goes into is not known.".to_owned());
            return None;
        };
        window.away = true;
        Some(Effect::Open(Open::Diff {
            dir: window.cwd.clone(),
            base,
            branch: window.branch.clone(),
            name: window.name.clone(),
        }))
    }

    /// The mouse in the window: the wheel moves the column it is over, a
    /// click on a file shows it, a click on a line puts the cursor there.
    pub(crate) fn review_mouse(&mut self, mouse: MouseEvent) -> Option<Effect> {
        let width = self.width;
        let window = &mut *self.review;
        let at = Position::new(mouse.column, mouse.row);
        let over_the_tree = window.view.tree.contains(at);
        // A box is over the window: nothing under it takes the mouse, and
        // no click closes what is being written.
        if window.writing.is_some() || window.send.is_some() {
            return None;
        }
        match mouse.kind {
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown if !window.help => {
                window.settle(width);
                window.wheel(over_the_tree, mouse.kind == MouseEventKind::ScrollDown);
            }
            MouseEventKind::Down(MouseButton::Left) => {
                window.said = None;
                if std::mem::take(&mut window.help) {
                    return None;
                }
                if window.view.close.contains(at) {
                    self.close_review();
                    return None;
                }
                window.settle(width);
                let rows = window.view.tree_rows.iter();
                let stop = rows.rev().find(|(row, _)| row.contains(at));
                if let Some((_, stop)) = stop.cloned() {
                    let folder = matches!(stop, Stop::Folder(_));
                    window.stop_on(stop);
                    if folder {
                        window.turn_stop(KeyCode::Enter);
                    }
                } else if window.view.text.contains(at) {
                    let row = window.top + usize::from(at.y - window.view.text.y);
                    if window.rows().is_some_and(|rows| row < rows.rows.len()) {
                        window.line = row;
                        window.focus = Focus::Diff;
                    }
                }
            }
            _ => {}
        }
        self.next_review()
    }

    /// The daemon answered about the tree of the change of `session`.
    pub(crate) fn change_tree_read(
        &mut self,
        session: &str,
        read: Result<Box<ChangeTree>, String>,
    ) -> Option<Effect> {
        let window = &mut *self.review;
        // The window was closed meanwhile, or shows another agent.
        if session != window.session || !window.asked_tree {
            return None;
        }
        window.asked_tree = false;
        match read {
            Ok(tree) => {
                window.folds.all = tree.folders_folded;
                window.tree = Some(*tree);
                // The first file that is read is shown; a change of folded
                // files only shows the first of them, folded.
                if !window.turn_file(true, Land::First) && !window.files().is_empty() {
                    window.open(0, Land::First);
                }
            }
            Err(why) => window.why = Some(why),
        }
        // Opened on the explanation: what the daemon holds of it is read first.
        if window.tree.is_some() && window.explain_waits() {
            return Some(Effect::Call(Call::Explain(window.session.clone())));
        }
        self.next_review()
    }

    /// The daemon said what the work of `session` is, or why it cannot.
    pub(crate) fn change_summary_read(
        &mut self,
        session: &str,
        read: Result<Box<volee_proto::change::WorkSummary>, String>,
    ) -> Option<Effect> {
        let window = &mut *self.review;
        if session != window.session || !window.summary_asked {
            return None;
        }
        let first = matches!(window.summary, summary::Known::Waiting);
        window.summary = match read {
            Ok(summary) => summary::Known::Read(summary),
            Err(why) => summary::Known::Failed(why),
        };
        // Back after an approval: only what changed since is shown first. When
        // the whole change was read before this was known, it is read again,
        // once: `w` gives the whole change back.
        if first && window.since.is_none() && window.can_show_since() {
            window.since = window
                .approved()
                .map(|approved| approved.approval.commit.clone());
            if window.tree.is_some() || window.asked_tree {
                window.read_again();
            }
        }
        self.next_review()
    }

    /// The daemon answered about the diff of one file.
    pub(crate) fn change_file_read(
        &mut self,
        asked: &FileParams,
        read: Result<Box<FileDiff>, String>,
    ) -> Option<Effect> {
        let window = &mut *self.review;
        let same_change = window.tree.as_ref().is_some_and(|tree| {
            asked.from.as_deref() == Some(&tree.from) && asked.to.as_deref() == Some(&tree.to)
        });
        if asked.session_id != window.session || !same_change {
            return None;
        }
        if window.asked == Some((asked.path.clone(), asked.offset)) {
            window.asked = None;
        }
        match (read, asked.offset) {
            (Ok(diff), 0) => window.keep(&asked.path, Got::Read(Box::new(Read::of(*diff)))),
            (Ok(more), _) => {
                if let Some(Got::Read(read)) = window.read.get_mut(&asked.path) {
                    diff::join(&mut read.diff, *more);
                    **read = Read::of(std::mem::take(&mut read.diff));
                }
            }
            (Err(why), 0) => window.keep(&asked.path, Got::Failed(why)),
            (Err(why), _) => window.said = Some(format!("The rest was not read: {why}")),
        }
        window.landed();
        window.arrive();
        self.review_says();
        self.next_review()
    }

    /// The daemon answered about a file marked read. What was shown at once
    /// is undone when the mark was not kept, and the person is told why.
    pub(crate) fn change_marked(
        &mut self,
        asked: &MarkParams,
        marked: Result<Marked, String>,
    ) -> Option<Effect> {
        let window = &mut *self.review;
        // The window was closed meanwhile, or shows another agent: the mark
        // is with the daemon, and the next tree says it.
        if asked.session_id != window.session || !window.marking.remove(&asked.path) {
            return None;
        }
        let said = match marked {
            // Kept: the daemon may still have something to say, such as where
            // marks it could not read were moved.
            Ok(Marked { ok: true, note, .. }) => {
                // Marks that could not be read were moved out of the way by
                // this one: what the tree said of them is over.
                if let Some(tree) = &mut window.tree {
                    tree.notes
                        .retain(|note| !note.starts_with(volee_proto::change::MARKS_NOT_READ));
                }
                note
            }
            refused => {
                window.set_read(&asked.path, !asked.read);
                let why = match refused {
                    Ok(Marked { note, .. }) => {
                        note.unwrap_or_else(|| "the daemon refused".to_owned())
                    }
                    Err(why) => why,
                };
                let what = if asked.read {
                    "Not marked read"
                } else {
                    "Still marked read"
                };
                Some(format!("{what}: {why}"))
            }
        };
        if said.is_some() {
            self.note = said;
        }
        None
    }

    /// The daemon read the work of an agent: the window keeps it when it is
    /// the one it shows.
    pub(crate) fn review_work(&mut self, work: &WorkView) {
        if self.overlay == Some(Overlay::Review) && work.session_id == self.review.session {
            self.review.work = Some(Box::new(work.clone()));
        }
    }
}
