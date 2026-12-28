//! The Worktrees view: grouped by mission, the old ones folded, and `C`, which
//! removes in one go all that can go (ADR 0035). What goes and what stays, and
//! why, is in the window that asks; the daemon judges each one again.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::PathBuf;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use volee_proto::act::{Acted, WorktreeRow};

use super::draw::{Line, blank, framed, honest, text_width, wrapped};
use super::{Call, Effect, Mode};
use crate::app::App;
use crate::can::Do;
use crate::draw::{boxed, put};
use crate::theme::{self, bold, fg};

/// The worktrees of one mission, or those that share a reason to be there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    Mission(String),
    /// An agent of no mission is listed there.
    Own,
    /// Nobody works there any more.
    Old,
    Main,
}

impl Group {
    fn title(&self) -> &str {
        match self {
            Self::Mission(name) => name,
            Self::Own => "agents on their own",
            Self::Old => "no agent any more",
            Self::Main => "main checkouts",
        }
    }
}

/// A line the cursor can be on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// A folded group.
    Fold(Group),
    /// A row of the list.
    Row(usize),
}

/// A worktree the person was asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Going {
    pub(crate) repo: PathBuf,
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) proof: String,
    /// volee did not note that it made it: the person says that it goes.
    pub(crate) not_noted: bool,
}

/// The removals `C` started, one after the other.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tidying {
    left: VecDeque<Going>,
    /// The one being removed.
    now: String,
    pub(crate) of: usize,
    pub(crate) removed: usize,
    kept: Vec<String>,
}

impl Tidying {
    /// Those not asked yet.
    pub(crate) fn names(&self) -> impl Iterator<Item = String> {
        self.left.iter().map(|one| one.name.clone())
    }

    /// How many are not asked yet.
    pub(crate) fn left(&self) -> usize {
        self.left.len()
    }
}

/// The branch, or the folder of a worktree without one.
pub(crate) fn name_of(row: &WorktreeRow) -> String {
    row.branch.clone().unwrap_or_else(|| {
        let folder = row.path.file_name().unwrap_or_default();
        folder.to_string_lossy().into_owned()
    })
}

/// Why its work counts as landed, for a worktree a yes of the person removes.
fn proof_of(row: &WorktreeRow) -> Option<&str> {
    match (&row.kept_because, &row.if_agreed) {
        (None, _) => row.delivered.as_deref(),
        (Some(_), agreed) => agreed.as_deref(),
    }
}

impl App {
    /// Its name on screen: that of a mission is the one it is called by now.
    fn group_title<'a>(&'a self, group: &'a Group) -> &'a str {
        match group {
            Group::Mission(name) => self.mission_called(name),
            _ => group.title(),
        }
    }

    fn group_of(&self, row: &WorktreeRow) -> Group {
        if row.main {
            return Group::Main;
        }
        let inside = |agent: &&volee_proto::ui::UiAgent| agent.cwd.starts_with(&row.path);
        let mut listed = self.snapshot.agents.iter().filter(inside).peekable();
        let someone = !row.agents.is_empty() || listed.peek().is_some();
        // Where its agent is now says more than what it was launched for.
        match listed
            .find_map(|agent| agent.mission.clone())
            .or_else(|| row.mission.clone())
        {
            Some(mission) => Group::Mission(mission),
            None if someone => Group::Own,
            None => Group::Old,
        }
    }

    /// The groups in their order, each with its rows and whether it is folded.
    pub(crate) fn tree_groups(&self) -> Vec<(Group, Vec<usize>, bool)> {
        let mut groups: Vec<(Group, Vec<usize>, bool)> = Vec::new();
        for (at, row) in self.act.worktrees.rows.iter().enumerate() {
            let group = self.group_of(row);
            match groups.iter_mut().find(|(known, ..)| *known == group) {
                Some((_, rows, _)) => rows.push(at),
                None => groups.push((group, vec![at], false)),
            }
        }
        groups.sort_by(|a, b| a.0.cmp(&b.0));
        let current = groups
            .iter()
            .any(|(group, ..)| matches!(group, Group::Mission(_) | Group::Own));
        for (group, rows, folded) in &mut groups {
            // Out of the way of the work that goes on, when there is some.
            let usual = match group {
                Group::Old => current,
                Group::Main => current && rows.len() > 1,
                _ => false,
            };
            *folded = self.act.folds.get(group).copied().unwrap_or(usual);
        }
        groups
    }

    pub(crate) fn tree_stops(&self) -> Vec<Stop> {
        let groups = self.tree_groups().into_iter();
        groups
            .flat_map(|(group, rows, folded)| {
                if folded {
                    vec![Stop::Fold(group)]
                } else {
                    rows.into_iter().map(Stop::Row).collect()
                }
            })
            .collect()
    }

    /// The worktree under the cursor of the list.
    pub(crate) fn worktree(&self) -> Option<&WorktreeRow> {
        match self.tree_stops().get(self.act.cursor)? {
            Stop::Row(at) => self.act.worktrees.rows.get(*at),
            Stop::Fold(_) => None,
        }
    }

    /// What the cursor is on, to find it again when the list changed.
    pub(crate) fn tree_place(&self) -> Option<(Group, Option<PathBuf>)> {
        Some(match self.tree_stops().get(self.act.cursor)? {
            Stop::Fold(group) => (group.clone(), None),
            Stop::Row(at) => {
                let row = self.act.worktrees.rows.get(*at)?;
                (self.group_of(row), Some(row.path.clone()))
            }
        })
    }

    /// Puts the cursor back: on the same worktree, else on the fold it went
    /// into, else on the line that took its place.
    pub(crate) fn back_to_place(&mut self, place: Option<(Group, Option<PathBuf>)>) {
        let stops = self.tree_stops();
        let find = |stop: &Stop| stops.iter().position(|known| known == stop);
        let rows = &self.act.worktrees.rows;
        let found = place.and_then(|(group, path)| match path {
            None => find(&Stop::Fold(group)),
            Some(path) => {
                let at = rows.iter().position(|row| row.path == path)?;
                find(&Stop::Row(at)).or_else(|| find(&Stop::Fold(self.group_of(&rows[at]))))
            }
        });
        let bottom = stops.len().saturating_sub(1);
        self.act.cursor = found.unwrap_or_else(|| self.act.cursor.min(bottom));
    }

    /// `←` folds the group of the line, `→` unfolds it.
    pub(crate) fn fold_trees(&mut self, fold: bool) {
        let Some((group, _)) = self.tree_place() else {
            return;
        };
        self.act.folds.insert(group.clone(), fold);
        let stops = self.tree_stops();
        let first = self
            .tree_groups()
            .into_iter()
            .find(|(known, ..)| *known == group)
            .and_then(|(_, rows, _)| rows.first().copied());
        let at = stops.iter().position(|stop| match stop {
            Stop::Fold(known) => *known == group,
            Stop::Row(at) => !fold && Some(*at) == first,
        });
        self.act.cursor = at.unwrap_or(self.act.cursor);
    }

    /// The worktrees a yes removes, in the order of the screen.
    pub(crate) fn can_go(&self) -> Vec<Going> {
        let rows = self.tree_groups().into_iter().flat_map(|(_, rows, _)| rows);
        rows.filter_map(|at| {
            let row = &self.act.worktrees.rows[at];
            Some(Going {
                repo: row.repo.clone(),
                path: row.path.clone(),
                name: format!("{} {}", row.repo_name, name_of(row)),
                proof: proof_of(row)?.to_owned(),
                not_noted: row.kept_because.is_some(),
            })
        })
        .collect()
    }

    /// `C`: asks once for all that can go.
    pub(crate) fn ask_tidy_all(&mut self) {
        let stay = self.tree_groups().into_iter().flat_map(|(_, rows, _)| rows);
        let stay = stay
            .map(|at| &self.act.worktrees.rows[at])
            .filter(|row| !row.main && proof_of(row).is_none())
            .map(|row| {
                let why = row.kept_because.clone().unwrap_or_default();
                (format!("{} {}", row.repo_name, name_of(row)), why)
            })
            .collect();
        self.act.scroll = 0;
        self.act.mode = Mode::TidyAll {
            go: self.can_go(),
            stay,
        };
    }

    /// The person said yes to these.
    pub(crate) fn tidy_all(&mut self, go: Vec<Going>) -> Option<Effect> {
        self.act.tidying = Some(Tidying {
            of: go.len(),
            left: go.into(),
            ..Tidying::default()
        });
        self.tidy_next()
    }

    fn tidy_next(&mut self) -> Option<Effect> {
        let tidying = self.act.tidying.as_mut()?;
        let next = tidying.left.pop_front()?;
        tidying.now = next.name;
        self.act.busy = Some("working… removing the worktrees");
        self.act.removing = Some(next.path.clone());
        Some(Effect::Call(Call::Tidy(
            next.repo,
            next.path,
            next.not_noted,
        )))
    }

    /// One of them was judged: the next one, or what came of them all.
    pub(crate) fn tidied_one(&mut self, acted: &Acted) -> Option<Effect> {
        let tidying = self.act.tidying.as_mut()?;
        if acted.ok {
            tidying.removed += 1;
        } else {
            let why = acted.message.strip_prefix("Kept: ");
            let why = why.unwrap_or(&acted.message);
            tidying.kept.push(format!("{}: {why}", tidying.now));
        }
        self.tidy_next()
    }

    /// Ends what `C` started: what was removed, and what stayed and why.
    pub(crate) fn tidied_all(&mut self) -> Option<Acted> {
        let done = self.act.tidying.take()?;
        let many = |n: usize| if n == 1 { "" } else { "s" };
        let mut message = format!(
            "Removed {} worktree{}; every branch is kept.",
            done.removed,
            many(done.removed)
        );
        if !done.kept.is_empty() {
            let _ = write!(message, "\nKept {}:", done.kept.len());
            for kept in &done.kept {
                let _ = write!(message, "\n  {kept}");
            }
        }
        let unasked = done.left.len();
        if unasked > 0 {
            let _ = write!(message, "\n{unasked} not looked at.");
        }
        Some(Acted {
            ok: done.kept.is_empty() && unasked == 0,
            message,
        })
    }
}

/// The window of `C`.
pub(super) fn ask(
    app: &mut App,
    buffer: &mut Buffer,
    area: Rect,
    go: &[Going],
    stay: &[(String, String)],
) {
    let width = text_width(area);
    let mut lines: Vec<Line> = Vec::new();
    let reading = app.act.worktrees.rows.iter().any(|row| row.unread);
    let said = "Their branches stay. The daemon reads each one again before it removes it.";
    wrapped(&mut lines, said, width, fg(theme::DIM));
    if reading {
        let said = "The list is still being read: more may go once it is.";
        wrapped(&mut lines, said, width, fg(theme::YELLOW));
    }
    // First what volee is not sure of: nobody says yes to it unseen.
    let heads = [
        (
            true,
            "GOES IF YOU SAY SO · volee did not note that it made".to_owned(),
        ),
        (
            false,
            format!("GOES · {}", go.iter().filter(|g| !g.not_noted).count()),
        ),
    ];
    for (not_noted, head) in heads {
        let these: Vec<&Going> = go.iter().filter(|g| g.not_noted == not_noted).collect();
        if these.is_empty() {
            continue;
        }
        let head = if not_noted {
            format!("{head} {}", if these.len() == 1 { "it" } else { "them" })
        } else {
            head
        };
        blank(&mut lines);
        wrapped(&mut lines, &head, width, bold(theme::MAUVE));
        for one in these {
            wrapped(
                &mut lines,
                &format!("  {}", one.name),
                width,
                fg(theme::TEXT),
            );
            wrapped(
                &mut lines,
                &format!("    {}", one.proof),
                width,
                fg(theme::GREEN),
            );
        }
    }
    if !stay.is_empty() {
        blank(&mut lines);
        let head = format!("STAYS · {}", stay.len());
        lines.push((head, bold(theme::MAUVE)));
        for (name, why) in stay {
            wrapped(&mut lines, &format!("  {name}"), width, fg(theme::TEXT));
            wrapped(&mut lines, &format!("    {why}"), width, fg(theme::DIM));
        }
    }
    let keys = format!("y remove {}   ↑↓ scroll   esc cancel", go.len());
    let footer = [keys.as_str()];
    let title = format!(
        "remove {} worktree{}?",
        go.len(),
        if go.len() == 1 { "" } else { "s" }
    );
    let from = usize::from(app.act.scroll);
    let (whole, from) = framed(buffer, area, &title, &lines, &footer, from);
    app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
    app.read_to_the_end(whole);
}

/// The title: what is going on, else what can be done.
fn title(app: &App) -> String {
    let list = &app.act.worktrees;
    let left = list.rows.iter().filter(|row| row.unread).count();
    if let Some(tidying) = &app.act.tidying {
        let at = tidying.of - tidying.left.len();
        return format!("WORKTREES · removing {at} of {}", tidying.of);
    }
    if let Some(words) = app.cleaning_words() {
        return format!("WORKTREES · {words}");
    }
    if left > 0 {
        return format!("WORKTREES · {left} of {} still being read", list.rows.len());
    }
    match app.can_go().len() {
        0 => "WORKTREES".to_owned(),
        n => format!("WORKTREES · {n} can go"),
    }
}

/// The view.
pub(super) fn view(app: &App, buffer: &mut Buffer, area: Rect) {
    // What is said of a row that is still read is not all, or is old.
    let list = &app.act.worktrees;
    let title = title(app) + &super::builds::free(app);
    let inside = boxed(buffer, area, &title, super::draw::frame_of(app));
    if inside.height < 5 {
        return;
    }
    let width = inside.width.saturating_sub(4);
    if list.rows.is_empty() {
        let said = if app.act.worktrees_read {
            let error = list.errors.first();
            error.map_or("No repository is known yet.", String::as_str)
        } else {
            "reading the worktrees…"
        };
        let (x, y) = (inside.x + 2, inside.y + 1);
        put(buffer, x, y, width, said, fg(theme::DIM));
        return;
    }
    let stops = app.tree_stops();
    let on = stops.get(app.act.cursor);
    let mut lines: Vec<(Line, bool)> = Vec::new();
    for (group, rows, folded) in app.tree_groups() {
        let rows_of = || rows.iter().map(|at| &list.rows[*at]);
        let mut head = format!(
            "{} {}",
            if folded { "▹" } else { "▾" },
            honest(app.group_title(&group))
        );
        if folded {
            let _ = write!(head, " · {}", rows.len());
            let going = rows_of().filter(|row| proof_of(row).is_some()).count();
            if going > 0 {
                let _ = write!(head, " · {going} can go");
            }
        }
        let selected = on == Some(&Stop::Fold(group.clone()));
        let color = if selected {
            theme::LAVENDER
        } else {
            theme::MAUVE
        };
        lines.push(((head, bold(color)), selected));
        if folded {
            continue;
        }
        let mut repo = None;
        for at in rows {
            let row = &list.rows[at];
            if repo != Some(&row.repo) {
                repo = Some(&row.repo);
                let name = format!("  {}", honest(&row.repo_name));
                lines.push(((name, fg(theme::BLUE)), false));
            }
            let selected = on == Some(&Stop::Row(at));
            lines.push((line(app, row, selected), selected));
        }
    }
    let visible = usize::from(inside.height - 3);
    let cursor = lines.iter().position(|line| line.1).unwrap_or(0);
    let skip = (cursor + 1).saturating_sub(visible);
    for (y, ((line, style), _)) in lines.iter().skip(skip).take(visible).enumerate() {
        let y = inside.y + u16::try_from(y).unwrap_or(0);
        put(buffer, inside.x + 1, y, width + 1, line, *style);
    }
    if let Some(row) = app.worktree() {
        let (x, y) = (inside.x + 2, inside.bottom() - 2);
        let mut said = row.path.display().to_string();
        if let Some(weight) = app.weight(&row.path) {
            said = format!("{} · {said}", super::builds::weight_of(weight));
        }
        put(buffer, x, y, width, &said, fg(theme::DIM));
    }
    let keys = keys(app, on, width);
    let (x, y) = (inside.x + 2, inside.bottom() - 1);
    let said = app.act.busy.unwrap_or(&keys);
    put(buffer, x, y, width, said, fg(theme::LAVENDER));
}

/// The keys of the line the cursor is on.
fn keys(app: &App, on: Option<&Stop>, width: u16) -> String {
    let all = match app.can_go().len() {
        1 => "C remove the one that can go".to_owned(),
        n => format!("C remove the {n} that can go"),
    };
    let heavy = format!("F free room in {}", app.heavy(None).len());
    if !app.on_a_list() {
        "tab goes to this list".to_owned()
    } else if matches!(on, Some(Stop::Fold(_))) {
        let mut keys = "→ unfold".to_owned();
        if app.can_press(Do::RowsRemove).is_ok() {
            let _ = write!(keys, "   {all}");
        }
        if app.can_press(Do::RowsClean).is_ok() {
            let _ = write!(keys, "   {heavy}");
        }
        keys
    } else {
        app.key_line(
            &[
                ("d diff", Do::RowDiff),
                ("e editor", Do::RowEdit),
                ("c remove", Do::RowRemove),
                ("s set aside", Do::RowAside),
                ("p prepare", Do::RowPrepare),
                (&all, Do::RowsRemove),
                ("f free room", Do::RowClean),
                (&heavy, Do::RowsClean),
            ],
            "   ",
            width,
        )
    }
}

fn line(app: &App, row: &WorktreeRow, selected: bool) -> Line {
    let mut state = String::new();
    if row.ahead > 0 {
        let _ = write!(state, "↑{} ", row.ahead);
    }
    if row.dirty {
        state.push_str("dirty ");
    }
    if let Some(number) = row.pull_request {
        let _ = write!(state, "PR #{number} ");
    }
    if !row.main && super::draw::is_guess(row.base_source.as_deref()) {
        let base = super::draw::shown_base(row.base.as_deref(), row.base_source.as_deref());
        let _ = write!(state, "into {base} ");
    }
    let removing = app.act.removing.as_ref() == Some(&row.path);
    let (said, color) = match (&row.kept_because, proof_of(row)) {
        _ if removing => ("working…".to_owned(), theme::YELLOW),
        (None, Some(proof)) if row.unread => (format!("reading… can go: {proof}"), theme::DIM),
        (None, Some(proof)) => (format!("can go: {proof}"), theme::GREEN),
        (Some(_), Some(proof)) => (format!("can go if you say so: {proof}"), theme::GREEN),
        (Some(why), None) => (why.clone(), theme::DIM),
        (None, None) => (String::new(), theme::DIM),
    };
    let style = if selected {
        bold(theme::LAVENDER)
    } else {
        fg(color)
    };
    let branch = row.branch.as_deref().unwrap_or("(detached)");
    let mark = if selected { "▸" } else { " " };
    // A column of its own once something was weighed.
    let weight = app.weight(&row.path);
    let weight = match weight.map(|weight| super::builds::short(weight.bytes)) {
        _ if app.act.disk.trees.is_empty() => String::new(),
        said => format!("{:>4} ", said.unwrap_or_default()),
    };
    let line = format!(
        "{mark} {branch:<24.24} {weight}{state:<12} {}",
        honest(&said)
    );
    (line, style)
}
