//! The Journal: what was done, newest first, and by whom.

use std::fmt::Write as _;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use volee_proto::act::JournalLine;

use super::draw::{Line, blank, framed, honest, text_width, wrapped};
use super::lists::{self, Row, column};
use crate::app::App;
use crate::draw::age;
use crate::theme::{self, fg};

/// From this many columns on, a line says who did it and in which repository;
/// under it, those two are said under the list.
const WIDE: u16 = 90;

/// Who did it: volee by itself, an agent the person let do it, or the person.
fn by(entry: &JournalLine) -> &'static str {
    match (entry.automatic, entry.kind.as_str()) {
        // A mission an agent closed because the person asked it to.
        (true, "close") => "agent",
        // A question the lead answered for the person (ADR 0031), and
        // what it did as the person asked it (ADR 0036).
        (true, "answer" | "tidy" | "aside") => "lead",
        (true, "merge") if entry.message.contains("by agent ") => "lead",
        (true, _) => "auto",
        // Nothing proves who did it: the message says from where (ADR 0066).
        (false, "setting") => "",
        (false, "rename") if !entry.message.ends_with(", by you") => "agent",
        (false, _) => "you",
    }
}

/// What was done, in a word. A merge volee holds has a kind for each reason (ADR 0075).
fn what(entry: &JournalLine) -> &str {
    if is_held(entry) { "held" } else { &entry.kind }
}

/// A merge the rules allow that did not go yet: nothing was tried, so nothing failed.
fn is_held(entry: &JournalLine) -> bool {
    entry.kind.starts_with(volee_proto::reread::HELD)
}

fn repo(entry: &JournalLine) -> &str {
    entry.repo.rsplit('/').next().unwrap_or_default()
}

/// Who, what, where and when, on one line.
fn facts(entry: &JournalLine, now: i64) -> String {
    let when = format!("{} ago", age(now - entry.at));
    let facts = [by(entry), what(entry), repo(entry), &entry.branch, &when];
    let facts = facts.into_iter().filter(|fact| !fact.is_empty());
    honest(&facts.collect::<Vec<_>>().join(" · "))
}

impl App {
    /// The entries the word shows, newest first.
    pub(super) fn journal_lines(&self) -> Vec<&JournalLine> {
        let word = &self.act.lists.journal.word;
        let entries = self.act.journal.iter();
        entries
            .filter(|entry| {
                let failed = if entry.ok || is_held(entry) {
                    ""
                } else {
                    "failed"
                };
                let texts = [
                    by(entry),
                    &entry.kind,
                    repo(entry),
                    &entry.branch,
                    &entry.message,
                    failed,
                ];
                lists::has(word, texts)
            })
            .collect()
    }

    /// The row of the entry the cursor is on, whatever came above it.
    pub(super) fn journal_at(&self) -> usize {
        let lines = self.journal_lines();
        let place = &self.act.lists.journal;
        let found = lines.iter().position(|entry| Some(entry.id) == place.on);
        found.unwrap_or_else(|| self.instead(place.at, lines.len()))
    }

    /// Its keys, for the bottom border.
    pub(super) fn journal_keys(&self) -> String {
        let some = !self.journal_lines().is_empty();
        self.list_keys(if some { "↵ all of it" } else { "" })
    }
}

/// The list, in the room of its window.
pub(super) fn view(app: &mut App, buffer: &mut Buffer, room: Rect) {
    let now = app.now;
    let entries = app.journal_lines();
    let lines: Vec<Row> = entries
        .iter()
        .enumerate()
        .map(|(row, entry)| {
            let mark = match (entry.ok, is_held(entry)) {
                (true, _) => "✓",
                (false, true) => "·",
                (false, false) => "✗",
            };
            let mut line = format!(
                "{mark} {} {} ",
                column(&age(now - entry.at), 7),
                column(what(entry), 8)
            );
            if room.width >= WIDE {
                let _ = write!(
                    line,
                    "{} {} ",
                    column(by(entry), 5),
                    column(repo(entry), 14)
                );
            }
            let branch = if room.width >= WIDE { 26 } else { 18 };
            let _ = write!(line, "{} ", column(&honest(&entry.branch), branch));
            line += &honest(&entry.message).replace('\n', " ");
            let color = if entry.ok || is_held(entry) {
                theme::TEXT
            } else {
                theme::RED
            };
            ((line, fg(color)), Some(row))
        })
        .collect();
    let mut foot: Vec<Line> = Vec::new();
    if let Some(entry) = entries.get(app.journal_at()) {
        foot.push((facts(entry, now), fg(theme::DIM)));
        let width = usize::from(room.width);
        wrapped(&mut foot, &entry.message, width, fg(theme::TEXT));
    }
    let (all, shown) = (app.act.journal.len(), entries.len());
    let said = match (all, shown) {
        (0, _) => String::new(),
        (1, 1) => "1 entry".to_owned(),
        (all, shown) if all == shown => format!("{all} entries"),
        (all, shown) => format!("{shown} of {all} entries"),
    };
    let none = "Nothing was done yet.";
    lists::draw(app, buffer, room, &said, none, &lines, &foot);
}

/// One entry in full.
pub(super) fn entry(app: &mut App, buffer: &mut Buffer, area: Rect, id: i64) {
    let Some(entry) = app.act.journal.iter().find(|entry| entry.id == id) else {
        return;
    };
    let width = text_width(area);
    let mut lines: Vec<Line> = Vec::new();
    wrapped(&mut lines, &facts(entry, app.now), width, fg(theme::DIM));
    if !entry.ok && !is_held(entry) {
        wrapped(&mut lines, "It did not work.", width, fg(theme::RED));
    }
    blank(&mut lines);
    wrapped(&mut lines, &entry.message, width, fg(theme::TEXT));
    let title = format!("{} {}", what(entry), honest(&entry.branch));
    let footer = ["↑↓ scroll   esc back to the list"];
    let from = usize::from(app.act.scroll);
    let (_, from) = framed(buffer, area, title.trim_end(), &lines, &footer, from);
    app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_journal_says_you_only_of_what_is_known_to_be_yours() {
        let by = |kind: &str, message: &str| {
            super::by(&volee_proto::act::JournalLine {
                id: 1,
                at: 0,
                repo: String::new(),
                branch: String::new(),
                kind: kind.to_owned(),
                ok: true,
                automatic: false,
                message: message.to_owned(),
            })
        };
        assert_eq!(by("setting", "lead.answers: off → on, in config.lua"), "");
        assert_eq!(by("rename", "renamed from a to b, by boss"), "agent");
        assert_eq!(by("rename", "renamed from a to b, by you"), "you");
        assert_eq!(by("merge", "merged"), "you");
    }
}
