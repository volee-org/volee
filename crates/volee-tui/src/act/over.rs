//! The missions that are over: one key looks at what closing each would do,
//! and one yes closes those that lose nothing. The others stay, with why.

use super::draw::{Line, blank, framed, text_width, wrapped};
use super::{Mode, loses_nothing};
use crate::app::{App, Effect};
use crate::close::Plan;
use crate::missions::facts::{proposals, runs_again, title_of};
use crate::theme::{self, bold, fg};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use volee_proto::ui::Snapshot;
use volee_proto::work::Step;

/// What closing one mission would do, or why it cannot be closed.
pub(crate) type Looked = (String, Result<Plan, Vec<String>>);

/// Those one yes closes, and the others, each with why it stays.
fn sorted(looked: &[Looked]) -> (Vec<&Plan>, Vec<(&str, Vec<String>)>) {
    let (mut go, mut stay) = (Vec::new(), Vec::new());
    for (name, found) in looked {
        match found {
            // It was over: nobody was to run in it any more.
            Ok(plan) if !plan.stop.is_empty() => {
                let runs = plan
                    .stop
                    .iter()
                    .map(|stop| format!("Its agent {} runs: closing would stop it.", stop.name));
                stay.push((name.as_str(), runs.collect()));
            }
            Ok(plan) if loses_nothing(plan) => go.push(plan),
            Ok(plan) => {
                let said = plan.expected().lines().into_iter().skip(1);
                // What it would stop or remove is no reason to stay.
                let why = said
                    .filter(|line| !line.starts_with("Would "))
                    .collect::<Vec<_>>();
                let alone = || vec!["What it holds is for you to judge.".to_owned()];
                stay.push((name.as_str(), if why.is_empty() { alone() } else { why }));
            }
            Err(why) => stay.push((name.as_str(), why.clone())),
        }
    }
    (go, stay)
}

/// Judges one again right before it closes: `read` is what the person agreed to,
/// `now` what the daemon says then, and `found` what closing it would do. Why it
/// stays open, if it does.
pub(crate) fn again(
    now: &Snapshot,
    read: &Plan,
    found: Result<Plan, Vec<String>>,
) -> Result<Plan, String> {
    let name = read.mission.as_str();
    let mut open = now.missions.iter().filter(|c| c.closed_on.is_none());
    let Some(card) = open.find(|c| c.name == name) else {
        return Err("it is closed already".to_owned());
    };
    if let Some(who) = runs_again(now, name) {
        return Err(who);
    }
    if card
        .actions
        .iter()
        .any(|a| a.state == Step::Doing || a.on_its_way())
    {
        return Err("an action was started".to_owned());
    }
    // An agent that was just started again shows by its programs first.
    if found
        .as_ref()
        .is_ok_and(|plan| plan.programs.len() > read.programs.len())
    {
        return Err("its agent is back, or a program of it runs".to_owned());
    }
    let looked = [(name.to_owned(), found)];
    if let Some((_, why)) = sorted(&looked).1.first() {
        return Err(why.join(" "));
    }
    let [(_, found)] = looked;
    let plan = found.map_err(|why| why.join(" "))?;
    if plan.expected().lines() != read.expected().lines() {
        return Err("what closing it does is not what you read any more".to_owned());
    }
    Ok(plan)
}

/// Whether a yes would close one of them.
pub(super) fn some_go(looked: &[Looked]) -> bool {
    !sorted(looked).0.is_empty()
}

/// What is said of one that is not closed after all.
pub(crate) fn stays_open(name: &str, why: &str) -> String {
    format!("{name} stays open: {}.", why.trim_end_matches('.'))
}

impl App {
    /// `␣ a z` on a mission that is to close: all of them at once.
    pub(crate) fn ask_close_over(&mut self) -> Effect {
        let names = self.over();
        self.close();
        self.act.scroll = 0;
        self.act.mode = Mode::CloseOver {
            names: names.clone(),
            looked: None,
        };
        self.act.look = self.act.look.wrapping_add(1);
        Effect::PlanOver(self.act.look, names)
    }

    /// The machine was looked at: the window can say what goes.
    /// Only the window that asked for this look: another may be open since.
    pub(crate) fn can_close_over(&mut self, look: u32, found: Vec<Looked>) {
        if let Mode::CloseOver { looked, .. } = &mut self.act.mode
            && look == self.act.look
        {
            *looked = Some(found);
        }
    }

    pub(crate) fn over_key(&mut self, code: KeyCode, looked: Option<&[Looked]>) -> Option<Effect> {
        match code {
            KeyCode::Esc | KeyCode::Char('q') => self.act.mode = Mode::None,
            KeyCode::Char('y') => {
                let plans: Vec<Plan> = sorted(looked?).0.into_iter().cloned().collect();
                if plans.is_empty() {
                    return None;
                }
                self.act.mode = Mode::None;
                // One may have gone on while the window was read.
                let (mut go, mut left) = (Vec::new(), Vec::new());
                for plan in plans {
                    match self.went_on(&plan.mission) {
                        Some(why) => left.push(stays_open(plan.named(), &why)),
                        None => go.push(plan),
                    }
                }
                if go.is_empty() {
                    self.told("close", &left.join("\n"));
                    return None;
                }
                self.act.busy = Some("closing the missions, tidying what is done…");
                for plan in &go {
                    self.acts_on(&plan.mission);
                }
                return Some(Effect::CloseOver(go, left));
            }
            code => {
                self.scrolled(code);
            }
        }
        None
    }

    /// A mission as the window names it, with what was proposed and never
    /// chosen.
    fn over_line(&self, name: &str) -> String {
        let Some(card) = self.card(name) else {
            return self.mission_called(name).to_owned();
        };
        match proposals(card) {
            0 => title_of(card),
            n => format!("{} · {n} proposed, never chosen", title_of(card)),
        }
    }
}

pub(super) fn window(app: &mut App, buffer: &mut Buffer, area: Rect, looked: Option<&[Looked]>) {
    let width = text_width(area);
    let mut lines: Vec<Line> = Vec::new();
    let Some(looked) = looked else {
        let said = "Looking at what closing them would do…";
        wrapped(&mut lines, said, width, fg(theme::DIM));
        framed(
            buffer,
            area,
            "close what is over?",
            &lines,
            &["esc cancel"],
            0,
        );
        return;
    };
    let (go, stay) = sorted(looked);
    if !go.is_empty() {
        let said = "Each is marked closed, with today's date.";
        wrapped(&mut lines, said, width, fg(theme::DIM));
        blank(&mut lines);
        lines.push((format!("CLOSES · {}", go.len()), bold(theme::MAUVE)));
    }
    for plan in &go {
        let name = format!("  {}", app.over_line(&plan.mission));
        wrapped(&mut lines, &name, width, fg(theme::TEXT));
        for said in plan.expected().lines().into_iter().skip(1) {
            wrapped(&mut lines, &format!("    {said}"), width, fg(theme::DIM));
        }
    }
    if !stay.is_empty() {
        if !go.is_empty() {
            blank(&mut lines);
        }
        lines.push((format!("STAYS OPEN · {}", stay.len()), bold(theme::MAUVE)));
        for (name, why) in &stay {
            let name = format!("  {}", app.over_line(name));
            wrapped(&mut lines, &name, width, fg(theme::TEXT));
            for why in why {
                wrapped(&mut lines, &format!("    {why}"), width, fg(theme::YELLOW));
            }
        }
        let alone = crate::leader::sequence(crate::leader::Act::CloseMission);
        let said = format!("{alone} closes one of these, and asks about what it holds.");
        blank(&mut lines);
        wrapped(&mut lines, &said, width, fg(theme::DIM));
    }
    let many = |n: usize| if n == 1 { "" } else { "s" };
    let (title, keys) = match go.len() {
        0 => (
            "nothing to close at once".to_owned(),
            "↑↓ scroll   esc close".to_owned(),
        ),
        n => (
            format!("close {n} mission{}?", many(n)),
            format!("y close {n}   ↑↓ scroll   esc cancel"),
        ),
    };
    let from = usize::from(app.act.scroll);
    let (whole, from) = framed(buffer, area, &title, &lines, &[keys.as_str()], from);
    app.act.scroll = u16::try_from(from).unwrap_or(u16::MAX);
    app.read_to_the_end(whole);
}
