//! The window of `A`: the agents that were cut and can go on (ADR 0052), each
//! with how it ended. One is resumed alone, or all those nothing holds back,
//! after a yes that says how many.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use volee_proto::again::{Again, Hold};
use volee_proto::ui::Place;

use super::draw::{Line, blank, framed, honest, text_width, wrapped};
use super::{Call, Effect, Mode};
use crate::app::{App, Connection};
use crate::theme::{self, bold, fg};

/// One of them, as the person was shown it.
pub(crate) type Named = (String, String);

fn named(row: &Again) -> Named {
    (row.session_id.clone(), row.name.clone())
}

/// Ready, then to choose, then what cannot.
fn rank(row: &Again) -> u8 {
    match row.hold {
        None => 0,
        Some(Hold::Ask(_)) => 1,
        Some(Hold::Cannot(_)) => 2,
    }
}

impl App {
    /// How many can be resumed.
    pub(crate) fn to_resume(&self) -> usize {
        self.snapshot.again.iter().filter(|r| r.possible()).count()
    }

    fn cut(&self) -> Vec<&Again> {
        let mut rows: Vec<&Again> = self.snapshot.again.iter().collect();
        rows.sort_by_key(|row| rank(row));
        rows
    }

    /// The row the cursor is on: the one that took its place when it left.
    fn cut_at(&self, on: Option<&str>) -> usize {
        let rows = self.cut();
        let at = |id| rows.iter().position(|row| row.session_id == id);
        on.and_then(at)
            .unwrap_or_else(|| self.act.again_row.min(rows.len().saturating_sub(1)))
    }

    /// The session the cursor is on.
    pub(crate) fn cut_under(&self, on: Option<&str>) -> Option<&str> {
        let row = self.cut().into_iter().nth(self.cut_at(on))?;
        Some(&row.session_id)
    }

    pub(crate) fn open_again(&mut self) {
        self.act.scroll = 0;
        self.act.again_row = 0;
        self.act.mode = Mode::Again {
            on: self.cut_under(None).map(str::to_owned),
            ask: Vec::new(),
        };
    }

    /// Keeps the cursor on its session when the list changes, else on its row.
    pub(crate) fn settle_again(&mut self) {
        let Mode::Again { on, .. } = &self.act.mode else {
            return;
        };
        let at = self.cut_at(on.as_deref());
        let under = self.cut_under(on.as_deref()).map(str::to_owned);
        self.act.again_row = at;
        if let Mode::Again { on, .. } = &mut self.act.mode {
            *on = under;
        }
    }

    /// A key of the window.
    pub(super) fn again_key(
        &mut self,
        code: KeyCode,
        on: Option<String>,
        ask: Vec<Named>,
    ) -> Option<Effect> {
        let offline = matches!(self.connection, Connection::Offline(_));
        if !ask.is_empty() {
            match code {
                KeyCode::Char('y') if !offline => return self.resume(ask, true),
                KeyCode::Esc | KeyCode::Char('n' | 'q') => {
                    self.act.mode = Mode::Again {
                        on,
                        ask: Vec::new(),
                    };
                    self.act.scroll = 0;
                }
                code => {
                    self.scrolled(code);
                }
            }
            return None;
        }
        let rows: Vec<Again> = self.cut().into_iter().cloned().collect();
        let at = self.cut_at(on.as_deref());
        let last = rows.len().saturating_sub(1);
        let to = match code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.act.mode = Mode::None;
                return None;
            }
            KeyCode::Up | KeyCode::Char('k') => at.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => (at + 1).min(last),
            KeyCode::Char('g') => 0,
            KeyCode::Char('G') => last,
            KeyCode::Enter | KeyCode::Char('x' | 'a') if offline => {
                self.say(crate::can::UNREACHABLE.to_owned());
                return None;
            }
            KeyCode::Enter => {
                let row = rows.get(at)?;
                if row.possible() {
                    return self.resume(vec![named(row)], false);
                }
                self.say(format!("{} {}.", row.name, row.words()));
                return None;
            }
            KeyCode::Char('x') => {
                let row = rows.get(at)?;
                // The next one takes its place.
                let next = rows.get(at + 1).or_else(|| rows.get(at.checked_sub(1)?));
                self.act.mode = Mode::Again {
                    on: next.map(|row| row.session_id.clone()),
                    ask,
                };
                return Some(Effect::Call(Call::LeaveEnded(row.session_id.clone())));
            }
            KeyCode::Char('a') => {
                let ask: Vec<Named> = rows.iter().filter(|r| r.ready()).map(named).collect();
                if ask.is_empty() {
                    self.say("Choose them one by one: volee is sure of none.".to_owned());
                } else {
                    self.act.scroll = 0;
                    self.act.mode = Mode::Again { on, ask };
                }
                return None;
            }
            _ => return None,
        };
        self.act.again_row = to;
        self.act.mode = Mode::Again {
            on: rows.get(to).map(|row| row.session_id.clone()),
            ask: Vec::new(),
        };
        None
    }

    fn resume(&mut self, these: Vec<Named>, all: bool) -> Option<Effect> {
        if self.act.resuming {
            self.say("One resume at a time: this one is not over.".to_owned());
            return None;
        }
        self.act.resuming = true;
        self.act.mode = Mode::None;
        self.act.busy = Some("working… resuming");
        Some(Effect::Again(these, all))
    }
}

/// "worker api · refunds".
fn who(app: &App, row: &Again) -> String {
    let role = match row.place {
        Place::Lead => "lead",
        Place::Mission => "coordinator",
        Place::Worker => "worker",
        Place::Own => "session",
    };
    let mission = row.mission.as_ref().filter(|m| **m != row.name);
    let mission = mission.map_or_else(String::new, |m| {
        format!(" · {}", honest(app.mission_called(m)))
    });
    format!("{role} {}{mission}", honest(&row.name))
}

pub(super) fn window(
    app: &mut App,
    buffer: &mut Buffer,
    area: Rect,
    on: Option<&str>,
    ask: &[Named],
) {
    let width = text_width(area);
    let mut lines: Vec<Line> = Vec::new();
    let plural = |n: usize| if n == 1 { "agent" } else { "agents" };
    if !ask.is_empty() {
        let n = ask.len();
        let said = format!(
            "{n} Claude Code {} will start, in the background, each on its own conversation, in \
             its directory. They rest at their prompt until you write to them.",
            if n == 1 { "session" } else { "sessions" }
        );
        wrapped(&mut lines, &said, width, fg(theme::DIM));
        blank(&mut lines);
        for (_, name) in ask {
            lines.push((format!("  {}", honest(name)), fg(theme::TEXT)));
        }
        let title = format!("resume {n} {}?", plural(n));
        let keys = format!("y resume {n}   esc back");
        let footer = [keys.as_str()];
        let from = usize::from(app.act.scroll);
        let (whole, from) = framed(buffer, area, &title, &lines, &footer, from);
        app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
        app.read_to_the_end(whole);
        return;
    }
    let rows = app.cut();
    let ready = rows.iter().filter(|row| row.ready()).count();
    let at = app.cut_at(on);
    if rows.is_empty() {
        lines.push(("Nothing is left to resume.".to_owned(), fg(theme::GREEN)));
    }
    let mut group = None;
    let mut cursor = 0;
    for (index, row) in rows.iter().enumerate() {
        if group != Some(rank(row)) {
            if group.is_some() {
                blank(&mut lines);
            }
            group = Some(rank(row));
            let head = match row.hold {
                None => "CUT · resumed with a",
                Some(Hold::Ask(_)) => "YOU CHOOSE · volee cannot tell that it was cut",
                Some(Hold::Cannot(_)) => "CANNOT GO ON",
            };
            wrapped(&mut lines, head, width, bold(theme::MAUVE));
        }
        let chosen = index == at;
        let color = if chosen { theme::LAVENDER } else { theme::TEXT };
        if chosen {
            cursor = lines.len();
        }
        let mark = if chosen { "▸" } else { " " };
        wrapped(
            &mut lines,
            &format!("{mark} {}", who(app, row)),
            width,
            if chosen { bold(color) } else { fg(color) },
        );
        let ended = row.ended_at.map_or_else(String::new, |then| {
            format!(", {} ago", crate::draw::age(app.now - then))
        });
        let words = format!("    {}{ended}", honest(&row.words()));
        wrapped(&mut lines, &words, width, fg(theme::DIM));
    }
    let mut keys = String::new();
    if !rows.is_empty() {
        if rows[at].possible() {
            keys.push_str("↵ resume it   ");
        }
        if ready > 0 {
            keys = format!("{keys}a resume the {ready} cut   ");
        }
        keys.push_str("x leave it ended   ");
    }
    keys.push_str("esc");
    let title = match app.to_resume() {
        0 => "to resume".to_owned(),
        n => format!("to resume · {n}"),
    };
    let footer = [keys.as_str()];
    // The chosen one stays in sight, with its reason.
    let seen = usize::from(area.height.saturating_sub(8));
    let from = (cursor + 2).saturating_sub(seen);
    framed(buffer, area, &title, &lines, &footer, from);
}

#[cfg(test)]
#[path = "again_tests.rs"]
mod tests;
