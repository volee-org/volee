//! History: the closed missions, the newest first, one line each. They are
//! nowhere on the screen of the work in progress: this is their page.
//!
//! One line says the day, the name, the project, the version or the pull request
//! and who did it. `↵` opens all that was kept of it, read from the daemon then.

use std::fmt::Write as _;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use volee_proto::history::Closed;
use volee_proto::ui::MissionCard;

use super::draw::{Line, blank, framed, honest, text_width, wrapped};
use super::lists::{self, Row, column};
use crate::app::{App, Effect};
use crate::theme::{self, bold, fg};

/// What tells a closed mission from another: its name, and when it was closed.
pub(crate) type Key = (String, i64);

/// From this many columns on, a line says the project and who did it; under
/// it, those two are said under the list.
const WIDE: u16 = 100;

/// What a mission closed by a volee that kept nothing of it says instead.
const ONLY_A_LINE: &str = "Closed by a volee that kept only this line of it.";

pub(crate) fn key_of(card: &MissionCard) -> Key {
    (card.name.clone(), card.closed_at.unwrap_or_default())
}

/// The names of its repositories: `shop`, `shop, api`.
fn project(card: &MissionCard) -> String {
    let repos = card.history.as_ref().map(|closed| closed.repos.join(", "));
    repos.unwrap_or_default()
}

/// The release or the pull request, else the version it prepared.
fn mark(card: &MissionCard) -> &str {
    let mark = card.history.as_ref().and_then(Closed::mark);
    mark.unwrap_or_default()
}

/// Who did it: `basket`, `basket +2`. All of them are named under the list.
fn who(card: &MissionCard) -> String {
    let by = card.history.as_ref().map(|closed| closed.by.as_slice());
    match by.unwrap_or_default() {
        [] => String::new(),
        [one] => one.clone(),
        [first, more @ ..] => format!("{first} +{}", more.len()),
    }
}

/// Where, what and who, on one line: what a narrow list leaves out.
fn facts(card: &MissionCard) -> String {
    let Some(closed) = &card.history else {
        return ONLY_A_LINE.to_owned();
    };
    let mut facts = Vec::new();
    if !closed.repos.is_empty() {
        facts.push(closed.repos.join(", "));
    }
    let links: Vec<&str> = closed.links.iter().map(|l| l.label.as_str()).collect();
    match (links.is_empty(), &closed.version) {
        (false, _) => facts.push(links.join(" ")),
        (true, Some(version)) => facts.push(format!("{version}, not released")),
        (true, None) => {}
    }
    if !closed.by.is_empty() {
        facts.push(format!("by {}", closed.by.join(", ")));
    }
    let who = closed.closed_by.as_deref().unwrap_or("you");
    facts.push(format!("closed by {who}"));
    honest(&facts.join(" · "))
}

/// What a closed mission left, when it did: said wherever it is shown.
fn left(closed: &Closed) -> Option<String> {
    let many = closed.left.len();
    (many > 0).then(|| {
        format!(
            "Left in Worktrees (W): {}. {} not proven to be in its base: you decide there.",
            closed.left.join(", "),
            if many == 1 {
                "Its work is"
            } else {
                "Their work is"
            },
        )
    })
}

impl App {
    /// The closed missions the word shows, the newest first.
    pub(crate) fn history_lines(&self) -> Vec<&MissionCard> {
        let word = &self.act.lists.history.word;
        let closed = self.snapshot.missions.iter();
        closed
            .filter(|card| card.closed_on.is_some())
            .filter(|card| {
                let (project, who) = (project(card), facts(card));
                let texts = [
                    card.name.as_str(),
                    card.called(),
                    card.closed_on.as_deref().unwrap_or_default(),
                    card.summary.as_deref().unwrap_or_default(),
                    card.objective.as_deref().unwrap_or_default(),
                    &project,
                    &who,
                ];
                lists::has(word, texts)
            })
            .collect()
    }

    /// How many missions are closed, whatever the word shows.
    pub(crate) fn history_len(&self) -> usize {
        let closed = |card: &&MissionCard| card.closed_on.is_some();
        self.snapshot.missions.iter().filter(closed).count()
    }

    /// The row of the mission the cursor is on, whatever came above it.
    pub(super) fn history_at(&self) -> usize {
        let lines = self.history_lines();
        let place = &self.act.lists.history;
        let on = |card: &&MissionCard| Some(&key_of(card)) == place.on.as_ref();
        let found = lines.iter().position(on);
        found.unwrap_or_else(|| self.instead(place.at, lines.len()))
    }

    /// The mission the cursor is on.
    pub(super) fn history_on(&self) -> Option<&MissionCard> {
        self.history_lines().get(self.history_at()).copied()
    }

    /// The closed mission of `key`, while the daemon still sends it.
    fn past(&self, key: &Key) -> Option<&MissionCard> {
        let closed = self.snapshot.missions.iter();
        closed
            .filter(|card| card.closed_on.is_some())
            .find(|card| &key_of(card) == key)
    }

    /// Whether the mission of `key` is still listed.
    pub(super) fn past_there(&self, key: &Key) -> bool {
        self.past(key).is_some()
    }

    /// The address of the mission the cursor is on, to copy, or why there is
    /// none.
    pub(super) fn history_link(&self) -> Result<String, String> {
        let card = self.history_on().ok_or("No closed mission here.")?;
        let address = card.history.as_ref().and_then(Closed::address);
        address.map(str::to_owned).ok_or_else(|| {
            let why = match (&card.history, mark(card)) {
                (None, _) => "it was closed before volee kept one".to_owned(),
                (_, "") => "it had no release and no pull request".to_owned(),
                (_, mark) => format!("its repository has no remote that gives {mark} one"),
            };
            format!("No link for {}: {why}.", card.called())
        })
    }

    /// Whether the mission of `name` left agents that are still there: its close
    /// can be taken up again.
    fn left_something(&self, name: &str) -> bool {
        volee_proto::mission::resumed(&self.snapshot, name)
            && !volee_proto::mission::parts(&self.snapshot, name).is_empty()
    }

    /// `c`: takes up the close of the mission under the cursor, for what it left.
    pub(super) fn take_up(&mut self) -> Option<Effect> {
        let card = self.history_on()?;
        let (name, called) = (card.name.clone(), card.called().to_owned());
        if !self.left_something(&name) {
            self.note = Some(format!("{called} left nothing to take up."));
            return None;
        }
        self.close_named(&name, false)
    }

    /// Its keys, for the bottom border.
    pub(super) fn history_keys(&self) -> String {
        let on = self.history_on();
        let left = on.is_some_and(|card| self.left_something(&card.name));
        self.list_keys(match (on.is_some(), left) {
            (true, true) => "↵ the whole result   y copy the link   c take up what it left",
            (true, false) => "↵ the whole result   y copy the link",
            (false, _) => "",
        })
    }
}

/// The list, in the room of its window.
pub(super) fn view(app: &mut App, buffer: &mut Buffer, room: Rect) {
    let missions = app.history_lines();
    let wide = room.width >= WIDE;
    let names = missions.iter().map(|card| card.called().chars().count());
    let name = names
        .max()
        .unwrap_or(0)
        .clamp(8, if wide { 28 } else { 20 });
    let lines: Vec<Row> = missions
        .iter()
        .enumerate()
        .map(|(row, card)| {
            let day = card.closed_on.as_deref().unwrap_or_default();
            let mut line = format!("{} {} ", column(day, 10), column(card.called(), name));
            if wide {
                let _ = write!(line, "{} ", column(&project(card), 14));
            }
            let _ = write!(line, "{} ", column(mark(card), 8));
            if wide {
                let _ = write!(line, "{} ", column(&who(card), 16));
            }
            line += &honest(card.summary.as_deref().unwrap_or_default()).replace('\n', " ");
            ((line, fg(theme::TEXT)), Some(row))
        })
        .collect();
    let mut foot: Vec<Line> = Vec::new();
    if let Some(card) = missions.get(app.history_at()) {
        let width = usize::from(room.width);
        match card.history.as_ref().and_then(left) {
            Some(left) => wrapped(&mut foot, &left, width, fg(theme::YELLOW)),
            None => wrapped(&mut foot, &facts(card), width, fg(theme::DIM)),
        }
        let summary = card.summary.as_deref().unwrap_or_default();
        wrapped(&mut foot, summary, width, fg(theme::TEXT));
    }
    let (all, shown) = (app.history_len(), missions.len());
    let said = match (all, shown) {
        (0, _) => String::new(),
        (1, 1) => "1 closed mission".to_owned(),
        (all, shown) if all == shown => format!("{all} closed missions"),
        (all, shown) => format!("{shown} of {all} closed missions"),
    };
    let none = "No mission was closed yet. One that is leaves the tree and comes here.";
    lists::draw(app, buffer, room, &said, none, &lines, &foot);
}

/// All that was kept of one mission.
pub(super) fn entry(app: &mut App, buffer: &mut Buffer, area: Rect, key: &Key) {
    let Some(card) = app.past(key) else {
        return;
    };
    let width = text_width(area);
    let mut lines: Vec<Line> = Vec::new();
    wrapped(&mut lines, &facts(card), width, fg(theme::DIM));
    blank(&mut lines);
    let summary = card.summary.as_deref().unwrap_or_default();
    wrapped(&mut lines, summary, width, bold(theme::TEXT));
    let objective = card.objective.as_deref().unwrap_or_default();
    if !objective.is_empty() && objective.lines().next() != Some(summary) {
        blank(&mut lines);
        lines.push(("WHAT IT WAS FOR".to_owned(), bold(theme::MAUVE)));
        wrapped(&mut lines, objective, width, fg(theme::TEXT));
    }
    // The whole of it once it is read, the line the snapshot has until then.
    let read = app.act.past.as_ref().filter(|(of, _)| of == key);
    let whole = match read {
        Some((_, Ok(closed))) => Some(closed),
        _ => card.history.as_ref(),
    };
    if let Some(closed) = whole {
        if let Some(left) = left(closed) {
            blank(&mut lines);
            wrapped(&mut lines, &left, width, fg(theme::YELLOW));
        }
        if !closed.links.is_empty() {
            blank(&mut lines);
            lines.push(("WHERE TO READ IT".to_owned(), bold(theme::MAUVE)));
            for link in &closed.links {
                let address = link.url.as_deref().unwrap_or("no address known");
                wrapped(
                    &mut lines,
                    &format!("{}  {address}", link.label),
                    width,
                    fg(theme::TEXT),
                );
            }
        }
        if let Some(report) = &closed.report {
            blank(&mut lines);
            lines.push(("WHEN IT WAS CLOSED".to_owned(), bold(theme::MAUVE)));
            wrapped(&mut lines, report, width, fg(theme::TEXT));
        }
        if !closed.actions.is_empty() {
            blank(&mut lines);
            lines.push(("WHAT WAS DONE".to_owned(), bold(theme::MAUVE)));
        }
        for (at, action) in closed.actions.iter().enumerate() {
            let goal = format!("{}. {}", at + 1, action.goal);
            wrapped(&mut lines, &goal, width, bold(theme::TEXT));
            let by = action.by.as_deref().map(|by| format!(" ({by})"));
            match &action.result {
                Some(result) => {
                    let result = format!("{result}{}", by.unwrap_or_default());
                    for line in honest(&result).lines() {
                        wrapped(&mut lines, &format!("   {line}"), width, fg(theme::TEXT));
                    }
                }
                None => lines.push(("   Nobody said it was done.".to_owned(), fg(theme::DIM))),
            }
        }
    }
    match read {
        _ if card.history.is_none() => {}
        None => {
            blank(&mut lines);
            lines.push(("Reading the rest…".to_owned(), fg(theme::DIM)));
        }
        Some((_, Err(why))) => {
            blank(&mut lines);
            let why = format!("The rest could not be read: {why}");
            wrapped(&mut lines, &why, width, fg(theme::RED));
        }
        Some((_, Ok(_))) => {}
    }
    let day = card.closed_on.as_deref().unwrap_or_default();
    let title = format!("{}, closed {day}", card.called());
    let footer = ["↑↓ scroll   y copy the link   esc back to the list"];
    let from = usize::from(app.act.scroll);
    let (_, from) = framed(buffer, area, title.trim_end(), &lines, &footer, from);
    app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
}

#[cfg(test)]
mod tests;
