//! What the worktrees weigh, and `z` and `Z`: removing the builds of those no
//! agent is in (ADR 0053). The daemon judges each folder again.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use volee_git::sensitive::human;
use volee_proto::act::{Acted, WorktreeRow};
use volee_proto::disk::{Build, CleanParams, TreeWeight};

use super::draw::{Line, blank, framed, honest, text_width, wrapped};
use super::trees::name_of;
use super::{Call, Effect, Mode};
use crate::app::App;
use crate::drawer::Drawer;
use crate::theme::{self, bold, fg};

/// A worktree whose builds the person was asked about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Heavy {
    name: String,
    builds: Vec<Build>,
    /// What is asked of the daemon: these folders and no other.
    pub(crate) asked: CleanParams,
}

/// A size in four columns: `3.1G`, `120M`; nothing under a megabyte.
pub(super) fn short(bytes: u64) -> String {
    let mega = bytes / 1_000_000;
    match mega {
        0 => String::new(),
        1..1_000 => format!("{mega}M"),
        1_000..10_000 => format!("{}.{}G", mega / 1_000, mega % 1_000 / 100),
        _ => format!("{}G", mega / 1_000),
    }
}

/// `at most 1.2 GB`: files shared with a store of the machine are counted
/// whole, and removing them gives nothing back.
pub(super) fn at_most(bytes: u64, capped: bool) -> String {
    let size = human(bytes);
    if capped {
        format!("more than {size}")
    } else {
        format!("at most {size}")
    }
}

/// The weight of a worktree, for the line under the list.
pub(super) fn weight_of(weight: &TreeWeight) -> String {
    let mut said = at_most(weight.bytes, weight.capped);
    let builds: u64 = weight.builds.iter().map(|build| build.bytes).sum();
    if builds > 0 {
        let _ = write!(said, ", {} of builds", human(builds));
    }
    said
}

/// What is free, for the title of the view.
pub(super) fn free(app: &App) -> String {
    match app.act.disk.free {
        Some(free) => format!(" · {} free", human(free)),
        None => String::new(),
    }
}

impl App {
    /// What the worktree at `path` weighs, once it is weighed.
    pub(super) fn weight(&self, path: &Path) -> Option<&TreeWeight> {
        self.act.disk.trees.iter().find(|tree| tree.path == path)
    }

    /// Asks what the worktrees weigh, one reading at a time.
    pub(super) fn weigh(&mut self) -> Option<Effect> {
        if self.act.weighing || !self.drawn(Drawer::Worktrees) {
            return None;
        }
        self.act.weighing = true;
        Some(Effect::Call(Call::Disk))
    }

    /// Why the builds of this worktree are not removed, when they are not.
    pub(crate) fn why_not_cleaned(&self, row: &WorktreeRow) -> Option<String> {
        if row.main {
            return Some("volee removes nothing from a main checkout.".to_owned());
        }
        if !row.agents.is_empty() {
            return Some(format!(
                "Not while {} is in it: its builds are in use.",
                row.agents.join(", ")
            ));
        }
        match self.weight(&row.path) {
            None => Some("It is not weighed yet: try again in a moment.".to_owned()),
            Some(weight) if weight.builds.is_empty() => {
                Some("It holds no build that removing would give room for.".to_owned())
            }
            Some(_) => None,
        }
    }

    /// The worktrees no agent is in that hold builds, the heaviest first; only
    /// the one at `only` when it is some.
    pub(crate) fn heavy(&self, only: Option<&Path>) -> Vec<Heavy> {
        let mut found: Vec<(u64, Heavy)> = self
            .act
            .worktrees
            .rows
            .iter()
            .filter(|row| only.is_none_or(|only| only == row.path))
            .filter(|row| self.why_not_cleaned(row).is_none())
            .filter_map(|row| {
                let builds = self.weight(&row.path)?.builds.clone();
                let heavy = Heavy {
                    name: format!("{} {}", row.repo_name, name_of(row)),
                    asked: CleanParams {
                        repo: row.repo.clone(),
                        path: row.path.clone(),
                        folders: builds.iter().map(|build| build.folder.clone()).collect(),
                    },
                    builds,
                };
                Some((heavy.bytes(), heavy))
            })
            .collect();
        found.sort_by_key(|(bytes, _)| std::cmp::Reverse(*bytes));
        found.into_iter().map(|(_, heavy)| heavy).collect()
    }

    /// `z` and `Z`: shows what would go, and asks.
    pub(super) fn ask_clean(&mut self, only: Option<&Path>) {
        self.act.scroll = 0;
        self.act.mode = Mode::Clean(self.heavy(only));
    }
}

/// The builds a yes removes, one worktree after the other.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cleaning {
    left: VecDeque<CleanParams>,
    of: usize,
    kept: bool,
    said: Vec<String>,
}

impl Cleaning {
    /// How many are not asked yet.
    pub(crate) fn left(&self) -> usize {
        self.left.len()
    }

    /// The worktrees of those.
    pub(crate) fn names(&self) -> impl Iterator<Item = String> {
        let folders = self.left.iter().map(|one| one.path.file_name());
        folders.map(|name| name.unwrap_or_default().to_string_lossy().into_owned())
    }
}

impl App {
    /// The person said yes to these.
    pub(super) fn clean_all(&mut self, these: Vec<Heavy>) -> Option<Effect> {
        if self.act.cleaning.is_some() {
            self.say("One at a time: builds are still being removed.".to_owned());
            return None;
        }
        self.act.cleaning = Some(Cleaning {
            of: these.len(),
            left: these.into_iter().map(|one| one.asked).collect(),
            ..Cleaning::default()
        });
        self.clean_next()
    }

    fn clean_next(&mut self) -> Option<Effect> {
        let next = self.act.cleaning.as_mut()?.left.pop_front()?;
        self.act.busy = Some("working… removing builds");
        Some(Effect::Call(Call::Clean(next)))
    }

    /// The builds of one worktree went, or stayed: the next one.
    pub(crate) fn cleaned_one(&mut self, acted: &Acted) -> Option<Effect> {
        let cleaning = self.act.cleaning.as_mut()?;
        cleaning.kept |= !acted.ok;
        cleaning.said.push(acted.message.clone());
        self.clean_next()
    }

    /// Ends what the yes started: what came of each worktree.
    pub(crate) fn cleaned_all(&mut self) -> Option<Acted> {
        let mut done = self.act.cleaning.take()?;
        let unasked = done.left.len();
        if unasked > 0 {
            done.said.push(format!("{unasked} not looked at."));
        }
        Some(Acted {
            ok: !done.kept && unasked == 0,
            message: done.said.join("\n"),
        })
    }

    /// What is being removed, for the title of the view.
    pub(super) fn cleaning_words(&self) -> Option<String> {
        let cleaning = self.act.cleaning.as_ref()?;
        let at = cleaning.of - cleaning.left.len();
        Some(format!("removing the builds of {at} of {}", cleaning.of))
    }
}

impl Heavy {
    fn bytes(&self) -> u64 {
        self.builds.iter().map(|build| build.bytes).sum()
    }
}

/// The window of `z` and `Z`.
pub(super) fn ask(app: &mut App, buffer: &mut Buffer, area: Rect, these: &[Heavy]) {
    let width = text_width(area);
    let mut lines: Vec<Line> = Vec::new();
    let all: u64 = these.iter().map(Heavy::bytes).sum();
    let many: usize = these.iter().map(|one| one.builds.len()).sum();
    let of = match these {
        [one] => honest(&one.name),
        these => format!("{} worktrees no agent is in", these.len()),
    };
    let what = format!(
        "{many} build folder{} of {of}: at most {}.",
        if many == 1 { "" } else { "s" },
        human(all)
    );
    wrapped(&mut lines, &what, width, fg(theme::TEXT));
    let stays = "The code, the commits and the branches stay.";
    wrapped(&mut lines, stays, width, fg(theme::TEXT));
    let said = "Each folder goes whole, with anything else that was put in it. The next build \
                there starts from nothing; packages are installed again.";
    wrapped(&mut lines, said, width, fg(theme::DIM));
    for one in these {
        blank(&mut lines);
        wrapped(&mut lines, &honest(&one.name), width, bold(theme::TEXT));
        for build in &one.builds {
            let size = at_most(build.bytes, build.capped);
            let line = format!("  {} · {size}", honest(&build.folder));
            wrapped(&mut lines, &line, width, fg(theme::PEACH));
        }
    }
    let footer = ["y remove them   ↑↓ scroll   esc cancel"];
    let title = format!("free at most {}?", human(all));
    let from = usize::from(app.act.scroll);
    let (whole, from) = framed(buffer, area, &title, &lines, &footer, from);
    app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
    app.read_to_the_end(whole);
}

#[cfg(test)]
mod tests;
