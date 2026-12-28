//! How much the Tree shows: every agent on a line, cards, or one agent whole.
//!
//! volee chooses between lines and cards by what fits, until the person does
//! with `+` and `-`; `0` lets volee choose again. The zoom on one agent is the
//! person's alone, and is not kept from one start to the next.

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;

use crate::app::App;
use crate::draw::CARDS;
use crate::drawer::Shape;
use crate::kept::Detail;
use crate::layout::{self, Way};
use crate::tree;

/// What the Tree is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    /// One line per agent.
    Overview,
    /// The indented tree with what each agent launched, in a narrow terminal.
    Outline,
    Cards,
    /// A lead with its missions, a mission with its workers, or one agent with
    /// all it launched.
    Zoom,
}

/// What the zoom remembers.
#[derive(Clone, Debug, Default)]
pub(crate) struct Zoom {
    /// The agents zoomed on, one inside the other: the last is on screen.
    pub(crate) on: Vec<String>,
    /// The first line shown.
    pub(crate) top: i32,
    /// Where the Tree was last drawn, its frame included.
    pub(crate) area: Rect,
    /// Until when `+` and `-` wait: the level just changed by itself, and they
    /// would change another one than the person saw.
    pub(crate) waits: i64,
    /// Until when volee opens.
    pub(crate) opening: i64,
    /// The actions of the mission zoomed on.
    pub(crate) sheet: crate::missions::sheet::Sheet,
}

/// How long volee opens after it has the first agents: the daemon gives the
/// roles a moment later, and only then is the first level the right one.
pub(crate) const OPENING_MS: i64 = 1_000;

impl App {
    /// The level on screen and what it is about; none while volee opens, when
    /// there is no level the person had time to read.
    pub(crate) fn depth(&self) -> Option<(Level, Option<String>)> {
        (self.now >= self.zoom.opening && self.uncovered(Shape::Tree))
            .then(|| (self.level(), self.zoom.on.last().cloned()))
    }

    /// Whether `key` changes the level, just after it changed by itself.
    pub(crate) fn zoom_waits(&self, key: KeyEvent) -> bool {
        self.uncovered(Shape::Tree)
            && self.now < self.zoom.waits
            && matches!(key.code, KeyCode::Char('+' | '=' | '-' | '_'))
    }

    /// The columns and the lines the agents have, for the arrows: what the
    /// frame, its margins and the line that says why leave.
    pub(crate) fn room(&self) -> (i32, i32) {
        let area = self.zoom.area;
        // What the last zoom had above its agents is not over the tree.
        let zoomed = self.level() == Level::Zoom;
        let above = if zoomed {
            i32::from(self.zoom.sheet.rows)
        } else {
            0
        };
        let taken = 2 + i32::from(self.why_overview().is_some()) + above;
        (i32::from(area.width) - 4, i32::from(area.height) - taken)
    }

    /// Whether the selected agent of the zoom is drawn on one line, with no
    /// card to say its keys.
    pub(crate) fn on_a_line(&self) -> bool {
        let plan = layout::plan(self, Level::Zoom, self.room().0);
        let node = self.selected.as_deref().and_then(|id| plan.find(id));
        node.is_some_and(|node| node.look == layout::Look::Line)
    }

    /// The first line of a level that goes up and down: where it was left,
    /// moved only as much as the selected agent needs to be on screen.
    pub(crate) fn settle_top(&self, level: Level, width: i32, height: i32) -> i32 {
        let plan = layout::plan(self, level, width);
        let most = (plan.height - height).max(0);
        let top = self.zoom.top.clamp(0, most);
        let Some(node) = self.selected.as_deref().and_then(|id| plan.find(id)) else {
            return top;
        };
        let (start, end) = (node.y, node.end());
        let settled = if end - start > height {
            // Too tall: anywhere inside it.
            if end <= top || start >= top + height {
                start
            } else {
                top
            }
        } else if start < top {
            start
        } else {
            top.max(end - height)
        };
        settled.clamp(0, most)
    }

    /// What the Tree is drawn as now.
    pub(crate) fn level(&self) -> Level {
        if !self.zoom.on.is_empty() {
            return Level::Zoom;
        }
        let area = self.zoom.area;
        let detailed = if area.width < CARDS && area.width > 0 {
            Level::Outline
        } else {
            Level::Cards
        };
        let fits = match detailed {
            _ if area.width == 0 => true,
            Level::Outline => {
                tree::rows(self).len() <= usize::from(self.zoom.area.height.saturating_sub(2))
            }
            _ => layout::cards_width(self) <= i32::from(area.width) - 4,
        };
        match self.kept.detail {
            Some(Detail::Overview) => Level::Overview,
            None if !fits => Level::Overview,
            _ => detailed,
        }
    }

    /// Why volee shows the overview by itself, and the key that shows more;
    /// nothing once the person chose a level.
    pub(crate) fn why_overview(&self) -> Option<String> {
        if self.kept.detail.is_some() || self.level() != Level::Overview {
            return None;
        }
        let agents = match crate::rows::tree(self).len() {
            1 => "1 agent".to_owned(),
            count => format!("{count} agents"),
        };
        // `level` gives up the cards for the width, the list for the height.
        Some(if self.zoom.area.width < CARDS {
            format!("{agents}, too tall with details here: + shows them")
        } else {
            format!("{agents}, too wide as cards here: + shows the cards")
        })
    }

    /// `+` and `-`: whether there is more, or less, to show.
    pub(crate) fn can_zoom(&self, closer: bool) -> Result<(), String> {
        self.on_the_tree()?;
        match (self.level(), closer) {
            (Level::Overview, false) => Err("This is the whole tree: + shows more.".to_owned()),
            (Level::Overview, true) | (_, false) => Ok(()),
            (_, true) => {
                let agent = self
                    .selected_agent()
                    .filter(|a| self.stands(a))
                    .ok_or("Select an agent first.")?;
                if self.zoom.on.last() == Some(&agent.session_id) {
                    return Err("This is all of it: - or esc goes back.".to_owned());
                }
                Ok(())
            }
        }
    }

    /// `0`: whether the person chose something to give back.
    pub(crate) fn can_zoom_auto(&self) -> Result<(), String> {
        self.on_the_tree()?;
        if self.kept.detail.is_none() && self.zoom.on.is_empty() {
            return Err("volee already chooses what fits.".to_owned());
        }
        Ok(())
    }

    fn on_the_tree(&self) -> Result<(), String> {
        if !self.uncovered(Shape::Tree) {
            return Err("The zoom is in the tree: v goes there.".to_owned());
        }
        if crate::act::draw::takes_view(self) {
            return Err("esc goes back to the tree first.".to_owned());
        }
        Ok(())
    }

    pub(crate) fn zoom_in(&mut self) {
        if self.level() == Level::Overview {
            self.kept.detail = Some(Detail::Cards);
        } else if let Some(on) = self.selected.clone() {
            self.zoom.on.push(on);
            self.zoom.top = 0;
            self.zoom.sheet.at = None;
        }
        self.zone = crate::app::Zone::View;
    }

    pub(crate) fn zoom_out(&mut self) {
        if self.zoom.on.is_empty() {
            self.kept.detail = Some(Detail::Overview);
        } else {
            self.zoom.on.pop();
            self.zoom.top = 0;
        }
    }

    pub(crate) fn zoom_auto(&mut self) {
        self.kept.detail = None;
        self.zoom.on.clear();
    }

    /// The agents on screen in a zoom, from top to bottom.
    pub(crate) fn zoomed(&self) -> Vec<String> {
        let Some(on) = self.zoom.on.last().and_then(|id| self.agent(id)) else {
            return Vec::new();
        };
        tree::zoomed(self, on)
            .into_iter()
            .map(|a| a.session_id.clone())
            .collect()
    }

    /// The mission the selection is of, and that line.
    pub(crate) fn mission_selected(&self) -> Option<(String, String)> {
        let agent = self.selected_agent()?;
        let card = self.mission_of(agent)?;
        Some((card.name.clone(), agent.session_id.clone()))
    }

    /// Stays on it when that line left the list.
    pub(crate) fn follow_selected(&mut self, on: Option<(String, String)>) {
        let Some((mission, was)) = on.filter(|(_, was)| self.selected.as_ref() == Some(was)) else {
            return;
        };
        let there = self.agent(&was).is_some_and(|a| self.shown(a));
        if there || self.decision(&was).is_some() {
            return;
        }
        if let Some(now) = self.line_of(&mission).filter(|a| self.shown(a)) {
            self.selected = Some(now.session_id.clone());
        }
    }

    /// The missions zoomed on, and the line each one is.
    pub(crate) fn missions_zoomed(&self) -> Vec<(String, String)> {
        let on = self.zoom.on.iter().filter_map(|id| {
            let card = self.mission_shown(self.agent(id)?)?;
            Some((card.name.clone(), id.clone()))
        });
        on.collect()
    }

    /// Stays on them when another agent went on with one: its line is now that
    /// agent's, or one above both.
    pub(crate) fn follow_missions(&mut self, missions: Vec<(String, String)>) {
        for (mission, was) in missions {
            let Some(now) = self.line_of(&mission).map(|a| a.session_id.clone()) else {
                continue;
            };
            for id in self.zoom.on.iter_mut().filter(|id| **id == was) {
                id.clone_from(&now);
            }
            self.drawers.follow(&was, &now);
            if self.selected.as_ref() == Some(&was) {
                self.selected = Some(now);
            }
        }
    }

    /// Leaves a zoom that has not the selection any more.
    pub(crate) fn settle_zoom(&mut self) {
        // The selection of a drawer is not that of the tree under it.
        if self.drawer().is_some() {
            return;
        }
        while let Some(on) = self.zoom.on.last() {
            let there = self.agent(on).is_some_and(|a| self.stands(a));
            if there
                && self
                    .zoomed()
                    .iter()
                    .any(|id| Some(id) == self.selected.as_ref())
            {
                return;
            }
            self.zoom.on.pop();
            self.zoom.top = 0;
        }
    }

    /// An arrow in the overview or a zoom, or the wheel: through what does not
    /// fit of the selected agent, then to the one that is there on screen.
    pub(crate) fn walk(&mut self, way: Way) {
        let level = self.level();
        if matches!(way, Way::Up | Way::Down) && self.walk_actions(way == Way::Down) {
            return;
        }
        let (width, height) = self.room();
        let top = self.settle_top(level, width, height);
        let plan = layout::plan(self, level, width);
        let Some(node) = self.selected.as_deref().and_then(|id| plan.find(id)) else {
            self.selected = plan.nodes.first().map(|n| n.agent.session_id.clone());
            return;
        };
        let (start, end) = (node.y, node.end());
        let mut to = (top, None);
        if way == Way::Down && end > top + height {
            to.0 += 1;
        } else if way == Way::Up && start < top {
            to.0 -= 1;
        } else if let Some(next) = plan.next(&node.agent.session_id, way) {
            to.1 = Some(next.to_owned());
            if let Some(next) = plan.find(next).filter(|n| n.end() - n.y > height) {
                to.0 = if way == Way::Up {
                    next.end() - height
                } else {
                    next.y
                };
            }
        }
        self.zoom.top = to.0;
        if to.1.is_some() {
            self.selected = to.1;
        }
    }
}

#[cfg(test)]
mod tests;
