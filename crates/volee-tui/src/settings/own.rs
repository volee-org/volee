//! The person's own instructions per role (ADR 0078), as the window of the
//! settings lists them: one row, the general files and those of each project,
//! with how long each is, and `e` opens the one shown. volee writes none: with
//! no file, the row says where one would go. Their words are never read into
//! the interface, only counted.

use std::path::{Path, PathBuf};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use super::draw::{Line, paragraph, row};
use crate::launch::{Kind, own};
use crate::theme::{self, bold, fg};

/// The name of the row.
pub(super) const NAME: &str = "your instructions";

/// One file of the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct File {
    /// Where it is.
    pub(super) path: PathBuf,
    /// What it is for: a role, or a role in a project.
    pub(super) what: String,
    /// How many lines it has; `None` when it is not text volee can read.
    pub(super) lines: Option<usize>,
}

/// The files of the person, and where they are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Files {
    /// The folder a launch reads them from; `None` when it is not known.
    pub(super) folder: Option<PathBuf>,
    /// The general ones first, then those of each project by name.
    pub(super) list: Vec<File>,
    /// The one the arrows are on.
    pub(super) at: usize,
}

/// The file at `path`, when there is one that holds something.
fn file(path: PathBuf, what: String) -> Option<File> {
    let bytes = std::fs::read(&path).ok()?;
    let lines = match String::from_utf8(bytes) {
        Ok(text) if text.trim().is_empty() => return None,
        Ok(text) => Some(text.lines().count()),
        Err(_) => None,
    };
    Some(File { path, what, lines })
}

/// Reads which files there are beside `config.lua`, in `config`. Their words
/// are counted and dropped.
pub(crate) fn read(config: Option<&Path>) -> Files {
    let Some(folder) = config.map(|config| config.join(own::FOLDER)) else {
        return Files::default();
    };
    let mut files = Vec::new();
    for kind in [Kind::Lead, Kind::Mission, Kind::Worker] {
        let role = own::role(kind).to_owned();
        files.extend(file(own::file(&folder, kind, None), role));
    }
    let mut projects: Vec<String> = std::fs::read_dir(folder.join("projects"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    projects.sort();
    for project in projects {
        for kind in [Kind::Mission, Kind::Worker] {
            let what = format!("{} in {project}", own::role(kind));
            files.extend(file(own::file(&folder, kind, Some(&project)), what));
        }
    }
    Files {
        folder: Some(folder),
        list: files,
        at: 0,
    }
}

fn long(lines: Option<usize>) -> String {
    match lines {
        Some(1) => "1 line".to_owned(),
        Some(lines) => format!("{lines} lines"),
        None => "not text".to_owned(),
    }
}

impl Files {
    /// Whether the window has the row: the folder is known.
    pub(super) const fn listed(&self) -> bool {
        self.folder.is_some()
    }

    /// The file the arrows are on.
    pub(super) fn shown(&self) -> Option<&File> {
        self.list
            .get(self.at.min(self.list.len().saturating_sub(1)))
    }

    /// The next file, or the one before.
    pub(super) fn step(&mut self, forward: bool) {
        let count = self.list.len();
        if count > 1 {
            let at = self.at.min(count - 1);
            self.at = if forward {
                (at + 1) % count
            } else {
                (at + count - 1) % count
            };
        }
    }

    /// Where a first file would go, for somebody who has none.
    pub(super) fn would_go(&self) -> String {
        let folder = self.folder.clone().unwrap_or_default();
        own::file(&folder, Kind::Worker, None).display().to_string()
    }

    /// The row: the file the arrows are on, and how many there are.
    pub(super) fn draw_row(&self, buffer: &mut Buffer, at: Rect, here: bool) {
        let count = self.list.len();
        let (value, style) = match self.shown() {
            Some(file) => (
                format!("{} · {}", file.what, long(file.lines)),
                bold(theme::TEXT),
            ),
            None => ("none".to_owned(), bold(theme::DIM)),
        };
        let source = match count {
            0 => String::new(),
            1 => "1 file".to_owned(),
            _ => format!("{} of {count}", self.at.min(count - 1) + 1),
        };
        row(
            buffer,
            at,
            &Line {
                name: NAME,
                value: &value,
                style,
                source: (&source, fg(theme::FAINT)),
                here,
                dim: false,
                change: count > 1,
                after: "",
            },
        );
    }

    /// What the row is, every file with its size, and where one would go.
    pub(super) fn detail(&self, buffer: &mut Buffer, mut room: Rect, beside: bool) {
        let mut say = |text: &str, most: usize, style: Style| {
            let took = paragraph(buffer, room, text, most, style);
            let down = (took + u16::from(beside)).min(room.height);
            room.y += down;
            room.height -= down;
        };
        if beside {
            say(NAME, 1, bold(theme::LAVENDER));
        }
        let most = if beside { usize::MAX } else { 2 };
        if self.list.is_empty() {
            let text = format!(
                "None yet, and volee creates none. Write one yourself, for example {}",
                self.would_go()
            );
            say(&text, most, fg(theme::TEXT));
        }
        if beside || self.list.is_empty() {
            say(
                "What you write for a role, read at each launch and put first in the brief: \
                 lead.md, coordinator.md, worker.md, and projects/<project>/ for one project. \
                 An agent that runs keeps what it started with.",
                if beside { usize::MAX } else { 3 },
                fg(theme::DIM),
            );
        }
        let shown = self.at.min(self.list.len().saturating_sub(1));
        // On a small screen the one shown comes first, then those after it.
        let from = if beside { 0 } else { shown };
        for (index, file) in self.list.iter().enumerate().skip(from) {
            let text = format!("{}  {}", file.what, long(file.lines));
            let style = if index == shown {
                bold(theme::TEXT)
            } else {
                fg(theme::TEXT)
            };
            let took = paragraph(buffer, room, &text, 1, style);
            room.y += took;
            room.height = room.height.saturating_sub(took);
        }
        if let Some(file) = self.shown().filter(|_| beside) {
            room.y += u16::from(room.height > 0);
            room.height = room.height.saturating_sub(1);
            let text = file.path.display().to_string();
            paragraph(buffer, room, &text, 3, fg(theme::DIM));
        }
    }
}
