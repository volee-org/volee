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
use super::lists::{self, Row, column};
use super::{Call, Effect, Mode};
use crate::app::App;
use crate::can::Do;
use crate::theme::{self, bold, fg};

/// The worktrees of one mission, or those that share a reason to be there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    Mission(String),
    /// A closed mission left it, with work nothing proves to be in its base:
    /// it is nowhere else until the person decides.
    Left(String),
    /// An agent of no mission is listed there.
    Own,
    /// Nobody works there any more.
    Old,
    Main,
}

impl Group {
    fn title(&self) -> &str {
        match self {
            Self::Mission(name) | Self::Left(name) => name,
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

/// What is said of a worktree: whether it can go, and why or why not.
fn verdict(row: &WorktreeRow) -> String {
    match (&row.kept_because, proof_of(row)) {
        (None, Some(proof)) if row.unread => format!("reading… can go: {proof}"),
        (None, Some(proof)) => format!("can go: {proof}"),
        (Some(_), Some(proof)) => format!("can go if you say so: {proof}"),
        (Some(why), None) => why.clone(),
        (None, None) => String::new(),
    }
}

impl App {
    /// Whether the word of the list is in what a worktree says.
    fn has_the_word(&self, group: &Group, row: &WorktreeRow) -> bool {
        let word = &self.act.lists.trees.word;
        if word.trim().is_empty() {
            return true;
        }
        let (name, path, said) = (name_of(row), row.path.to_string_lossy(), verdict(row));
        let title = self.group_title(group);
        let texts = [
            title.as_str(),
            group.title(),
            &row.repo_name,
            &name,
            &path,
            &said,
        ];
        lists::has(
            word,
            texts
                .into_iter()
                .chain(row.agents.iter().map(String::as_str)),
        )
    }

    /// Its name on screen: that of a mission is the one it is called by now.
    fn group_title(&self, group: &Group) -> String {
        match group {
            Group::Mission(name) => self.mission_called(name).to_owned(),
            Group::Left(name) => format!("left by {}", self.mission_called(name)),
            _ => group.title().to_owned(),
        }
    }

    pub(crate) fn group_of(&self, row: &WorktreeRow) -> Group {
        if row.main {
            return Group::Main;
        }
        let inside = |agent: &&volee_proto::ui::UiAgent| agent.cwd.starts_with(&row.path);
        let mut listed = self.snapshot.agents.iter().filter(inside).peekable();
        let someone = !row.agents.is_empty() || listed.peek().is_some();
        // What a closed mission left, while nobody of an open one works there.
        let open = |agent: &&volee_proto::ui::UiAgent| agent.mission.is_some();
        let left = self.snapshot.agents.iter().filter(inside);
        let left = left
            .filter(|agent| self.put_away(agent))
            .find_map(|a| self.left_by(a));
        if let Some(mission) = left
            && !self.snapshot.agents.iter().filter(inside).any(|a| open(&a))
        {
            return Group::Left(mission.to_owned());
        }
        // Where its agent is now says more than what it was launched for.
        match listed
            .find_map(|agent| agent.mission.clone())
            .or_else(|| self.mission_by_name(row))
            .or_else(|| row.mission.clone())
        {
            Some(mission) => Group::Mission(mission),
            None if someone => Group::Own,
            None => Group::Old,
        }
    }

    /// The mission of those the daemon found in a worktree: it follows the links
    /// of a path, which git names by where they lead. A name that agents of two
    /// missions have says nothing.
    fn mission_by_name(&self, row: &WorktreeRow) -> Option<String> {
        row.agents.iter().find_map(|name| {
            // A worktree names its agent as its session is called.
            let named = |agent: &&volee_proto::ui::UiAgent| {
                agent.alive && (Self::name(agent) == *name || agent.is_called(name))
            };
            let mut found = self.snapshot.agents.iter().filter(named);
            let mission = found.next()?.mission.as_ref()?;
            found
                .all(|agent| agent.mission.as_ref() == Some(mission))
                .then(|| mission.clone())
        })
    }

    /// The groups in their order, each with its rows and whether it is folded:
    /// of those the word shows, which it never folds.
    pub(crate) fn tree_groups(&self) -> Vec<(Group, Vec<usize>, bool)> {
        let mut groups: Vec<(Group, Vec<usize>, bool)> = Vec::new();
        for (at, row) in self.act.worktrees.rows.iter().enumerate() {
            let group = self.group_of(row);
            if !self.has_the_word(&group, row) {
                continue;
            }
            match groups.iter_mut().find(|(known, ..)| *known == group) {
                Some((_, rows, _)) => rows.push(at),
                None => groups.push((group, vec![at], false)),
            }
        }
        groups.sort_by(|a, b| a.0.cmp(&b.0));
        let current = groups
            .iter()
            .any(|(group, ..)| matches!(group, Group::Mission(_) | Group::Own));
        let filtered = !self.act.lists.trees.word.trim().is_empty();
        for (group, rows, folded) in &mut groups {
            if filtered {
                continue;
            }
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
        match self.tree_stops().get(self.tree_at())? {
            Stop::Row(at) => self.act.worktrees.rows.get(*at),
            Stop::Fold(_) => None,
        }
    }

    /// What the cursor is on, to tell when another line comes under it.
    pub(crate) fn tree_place(&self) -> Option<(Group, Option<PathBuf>)> {
        self.tree_key(self.tree_at())
    }

    /// `←` folds the group of the line, `→` unfolds it.
    pub(crate) fn fold_trees(&mut self, fold: bool) {
        let Some((group, _)) = self.tree_place() else {
            return;
        };
        if !self.act.lists.trees.word.trim().is_empty() {
            return;
        }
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
        if let Some(at) = at {
            self.list_to(at);
        }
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

/// The first line: what is going on, else what can be done.
fn title(app: &App) -> String {
    let list = &app.act.worktrees;
    let left = list.rows.iter().filter(|row| row.unread).count();
    if let Some(tidying) = &app.act.tidying {
        let at = tidying.of - tidying.left.len();
        return format!("removing {at} of {}", tidying.of);
    }
    if let Some(words) = app.cleaning_words() {
        return words;
    }
    if let Some(busy) = app.act.busy {
        return busy.to_owned();
    }
    if list.rows.is_empty() {
        return String::new();
    }
    if left > 0 {
        return format!("{left} of {} still being read", list.rows.len());
    }
    let shown: usize = app
        .tree_groups()
        .iter()
        .map(|(_, rows, _)| rows.len())
        .sum();
    let all = list.rows.len();
    let many = if shown == all {
        format!("{all} worktree{}", if all == 1 { "" } else { "s" })
    } else {
        format!("{shown} of {all} worktrees")
    };
    match app.can_go().len() {
        0 => many,
        n => format!("{many} · {n} can go"),
    }
}

/// The list, in the room of its window.
pub(super) fn view(app: &mut App, buffer: &mut Buffer, room: Rect) {
    let said = title(app) + &super::builds::free(app);
    let said = said.trim_start_matches(" · ").to_owned();
    let none = if app.act.worktrees_read {
        let error = app.act.worktrees.errors.first();
        error.map_or("No repository is known yet.", String::as_str)
    } else {
        "reading the worktrees…"
    };
    let none = none.to_owned();
    let rows = rows(app, room.width);
    let foot = foot(app);
    lists::draw(app, buffer, room, &said, &none, &rows, &foot);
}

/// The groups, their repositories and their worktrees.
fn rows(app: &App, width: u16) -> Vec<Row> {
    let list = &app.act.worktrees;
    let mut lines: Vec<Row> = Vec::new();
    // The rows of the cursor, in the order of `tree_stops`.
    let mut stop = 0..;
    for (group, rows, folded) in app.tree_groups() {
        let mut head = honest(&app.group_title(&group));
        if folded {
            let _ = write!(head, " · {}", rows.len());
            let going = rows
                .iter()
                .filter(|at| proof_of(&list.rows[**at]).is_some());
            let going = going.count();
            if going > 0 {
                let _ = write!(head, " · {going} can go");
            }
            let line = (format!("▹ {head}"), bold(theme::MAUVE));
            lines.push((line, stop.next()));
            continue;
        }
        lines.push(((format!("▾ {head}"), bold(theme::MAUVE)), None));
        let mut repo = None;
        for at in rows {
            let row = &list.rows[at];
            if repo != Some(&row.repo) {
                repo = Some(&row.repo);
                let name = format!("  {}", honest(&row.repo_name));
                lines.push(((name, fg(theme::BLUE)), None));
            }
            lines.push((line(app, row, width), stop.next()));
        }
    }
    lines
}

/// What the line under the list says of the one the cursor is on.
fn foot(app: &App) -> Vec<Line> {
    let list = &app.act.worktrees;
    let Some(row) = app.worktree() else {
        let Some((group, None)) = app.tree_place() else {
            return Vec::new();
        };
        let mut groups = app.tree_groups().into_iter();
        let rows = groups.find(|(known, ..)| *known == group);
        let rows = rows.map(|(_, rows, _)| rows).unwrap_or_default();
        let names = rows.iter().map(|at| name_of(&list.rows[*at]));
        let names = names.collect::<Vec<_>>().join(", ");
        return vec![(honest(&names), fg(theme::DIM))];
    };
    let path = honest(&row.path.display().to_string());
    let mut foot = vec![(path, fg(theme::TEXT))];
    let more = more_of(app, row).join(" · ");
    if !more.is_empty() {
        foot.push((more, fg(theme::DIM)));
    }
    let (said, color) = said(app, row);
    foot.push((honest(&said), fg(color)));
    foot
}

/// What the line of a worktree has no room for.
fn more_of(app: &App, row: &WorktreeRow) -> Vec<String> {
    let mut more = Vec::new();
    if let Some(base) = row.base.as_deref().filter(|_| !row.main) {
        let base = super::draw::shown_base(Some(base), row.base_source.as_deref());
        more.push(format!("against {}", honest(&base)));
    }
    if !row.agents.is_empty() {
        more.push(format!("in it: {}", honest(&row.agents.join(", "))));
    }
    if let Some(weight) = app.weight(&row.path) {
        more.push(super::builds::weight_of(weight));
    }
    more
}

/// One worktree in full, with the keys that act on it.
pub(super) fn entry(app: &mut App, buffer: &mut Buffer, area: Rect) {
    let Some(row) = app.worktree() else {
        return;
    };
    let width = text_width(area);
    let mut lines: Vec<Line> = Vec::new();
    let path = honest(&row.path.display().to_string());
    wrapped(&mut lines, &path, width, fg(theme::TEXT));
    let mission = row.mission.as_deref();
    let mission = mission.map(|name| format!("mission {}", app.mission_called(name)));
    let state = state(row);
    let state = Some(state.trim().to_owned()).filter(|state| !state.is_empty());
    let facts = mission.into_iter().chain(state).chain(more_of(app, row));
    for fact in facts {
        wrapped(&mut lines, &honest(&fact), width, fg(theme::DIM));
    }
    let builds = app.weight(&row.path).map(|weight| weight.builds.clone());
    for build in builds.unwrap_or_default() {
        let size = super::builds::at_most(build.bytes, build.capped);
        let line = format!("  {} · {size}", honest(&build.folder));
        wrapped(&mut lines, &line, width, fg(theme::PEACH));
    }
    blank(&mut lines);
    let (said, color) = said(app, row);
    wrapped(&mut lines, &honest(&said), width, fg(color));
    if let Some(why) = &row.unproven {
        wrapped(&mut lines, &honest(why), width, fg(theme::DIM));
    }
    let title = format!("{} {}", honest(&row.repo_name), honest(&name_of(row)));
    let wide = u16::try_from(width).unwrap_or(u16::MAX);
    let keys = app.key_line(ONE, "   ", wide);
    let footer = [keys.as_str(), "↑↓ scroll   esc back to the list"];
    let footer = &footer[usize::from(keys.is_empty())..];
    let from = usize::from(app.act.scroll);
    let (_, from) = framed(buffer, area, &title, &lines, footer, from);
    app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
}

/// The keys of one worktree.
const ONE: &[(&str, Do)] = &[
    ("d diff", Do::RowDiff),
    ("e editor", Do::RowEdit),
    ("c remove", Do::RowRemove),
    ("s set aside", Do::RowAside),
    ("z free room", Do::RowClean),
    ("p prepare", Do::RowPrepare),
];

impl App {
    /// The keys of the line the cursor is on, for the bottom border.
    pub(super) fn tree_keys(&self) -> String {
        if matches!(self.act.mode, Mode::Find { .. }) {
            return self.list_keys("");
        }
        let on = self.tree_stops().get(self.tree_at()).cloned();
        let first = match on {
            Some(Stop::Row(_)) => "↵ all of it",
            Some(Stop::Fold(_)) => "↵ unfold",
            None => return self.list_keys(""),
        };
        let all = match self.can_go().len() {
            1 => "C remove the one that can go".to_owned(),
            n => format!("C remove the {n} that can go"),
        };
        let heavy = format!("Z free room in {}", self.heavy(None).len());
        let mut keys = vec![first];
        if matches!(on, Some(Stop::Row(_))) {
            keys.extend(self.offered(ONE));
        }
        keys.extend(self.offered(&[(&all, Do::RowsRemove), (&heavy, Do::RowsClean)]));
        self.list_keys(&keys.join("   "))
    }
}

/// What git says of a worktree, in a few words.
fn state(row: &WorktreeRow) -> String {
    let mut state = String::new();
    if row.ahead > 0 {
        let _ = write!(state, "↑{} ", row.ahead);
    }
    if row.dirty {
        state.push_str(crate::draw::UNCOMMITTED);
        state.push(' ');
    }
    if let Some(number) = row.pull_request {
        let _ = write!(state, "PR #{number} ");
    }
    if !row.main && super::draw::is_guess(row.base_source.as_deref()) {
        let base = super::draw::shown_base(row.base.as_deref(), row.base_source.as_deref());
        let _ = write!(state, "into {base} ");
    }
    state
}

/// What is said of it, and its color.
fn said(app: &App, row: &WorktreeRow) -> (String, theme::Role) {
    if app.act.removing.as_ref() == Some(&row.path) {
        return ("working…".to_owned(), theme::YELLOW);
    }
    // What is said of a row that is still read is not all, or is old.
    let color = match proof_of(row) {
        Some(_) if row.unread && row.kept_because.is_none() => theme::DIM,
        Some(_) => theme::GREEN,
        None => theme::DIM,
    };
    (verdict(row), color)
}

fn line(app: &App, row: &WorktreeRow, width: u16) -> Line {
    let (said, color) = said(app, row);
    let branch = honest(row.branch.as_deref().unwrap_or("(detached)"));
    // What git says of it has twelve columns. When it needs more, the branch
    // gives them back, down to what it has on a narrow screen: the reason a
    // worktree stays is what the person must read, and it starts where it did.
    let state = state(row);
    let over = state.chars().count().saturating_sub(STATE);
    let wide: usize = if width >= 90 { 36 } else { 24 };
    let branch = column(&branch, wide.saturating_sub(over).max(24));
    // A column of its own once something was weighed.
    let weight = app.weight(&row.path);
    let weight = match weight.map(|weight| super::builds::short(weight.bytes)) {
        _ if app.act.disk.trees.is_empty() => String::new(),
        said => format!("{:>4} ", said.unwrap_or_default()),
    };
    let line = format!("  {branch} {weight}{state:<STATE$} {}", honest(&said));
    (line, fg(color))
}

/// The columns of what git says of a worktree, in its row.
const STATE: usize = 12;

#[cfg(test)]
mod tests {
    use volee_proto::act::WorktreeRow;

    use super::line;
    use crate::app::App;

    /// The reason a worktree stays starts at the same column whatever git
    /// says of it: "not committed" is longer than the column it is in.
    #[test]
    fn the_reason_a_worktree_stays_keeps_its_columns_when_it_is_not_committed() {
        let app = App::new("volee-dev");
        let why = "it holds files git ignores: lab/ (3 files, 6.1 KB)";
        let row = |ahead: u32, dirty: bool| WorktreeRow {
            branch: Some("mission/refunds-api".to_owned()),
            kept_because: Some(why.to_owned()),
            ahead,
            dirty,
            ..WorktreeRow::default()
        };
        let at = |row: &WorktreeRow| {
            let (text, _) = line(&app, row, 120);
            assert!(text.contains("mission/refunds-api"), "{text}");
            text.chars().count() - why.chars().count()
        };
        let quiet = at(&row(0, false));
        assert_eq!(at(&row(0, true)), quiet);
        assert_eq!(at(&row(1, true)), quiet);
        let (text, _) = line(&app, &row(1, true), 120);
        assert!(text.contains("↑1 not committed"), "{text}");
        assert!(text.ends_with(why), "{text}");
    }
}
