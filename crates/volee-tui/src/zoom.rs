//! How much the Tree shows: every agent on a line, cards on their trunk, or one
//! agent whole.
//!
//! The cards are there until the person chooses lines with `-`, at every size of
//! terminal: volee never changes the level by itself. The zoom on one agent is
//! not kept from one start to the next.

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;

use crate::app::{App, Section};
use crate::drawer::Shape;
use crate::kept::Detail;
use crate::layout;
use crate::tree;
use crate::trunk::sides::ALONE;
use crate::trunk::{self, Kept, Way, Who};

/// What the Tree is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    /// One line per agent.
    Overview,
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
    /// Who was selected when the wheel last moved the view: until a key of the
    /// tree, or until another one is selected, nothing brings the view back to it.
    pub(crate) turned: Option<String>,
    /// Where the Tree was last drawn, its frame included.
    pub(crate) area: Rect,
    /// Until when `+` and `-` wait: the level just changed by itself, and they
    /// would change another one than the person saw.
    pub(crate) waits: i64,
    /// The side of the trunk each mission has, for the cards and for the birds.
    pub(crate) sides: Kept,
    /// The sides of the file, as this window read them or wrote them last.
    pub(crate) written: Kept,
    /// The branches of the birds that the tree of this snapshot has not: no side can
    /// be given to them.
    pub(crate) apart: Vec<String>,
    /// The mission at rest whose agents are shown, because one was selected.
    pub(crate) open: Option<String>,
    /// The actions of the mission zoomed on.
    pub(crate) sheet: crate::missions::sheet::Sheet,
}

/// The cards of the Tree, where they go.
pub(crate) struct Cards<'a> {
    pub(crate) plan: trunk::Plan<'a>,
    pub(crate) open: Option<String>,
    /// The branches that still have to be given a side.
    pub(crate) new: Vec<String>,
}

/// What is on the canvas at a level: the arrows and the scrolling read what is
/// drawn.
enum Canvas<'a> {
    Cards(trunk::Plan<'a>),
    Lines(layout::Plan<'a>),
}

impl<'a> Canvas<'a> {
    fn height(&self) -> i32 {
        match self {
            Self::Cards(plan) => plan.height,
            Self::Lines(plan) => plan.height,
        }
    }

    /// The rows of an agent, from the first one to the one after the last.
    fn span(&self, id: &str) -> Option<(i32, i32)> {
        match self {
            Self::Cards(plan) => plan.slot(id).map(|slot| (slot.y, slot.bottom())),
            Self::Lines(plan) => plan.find(id).map(|node| (node.y, node.end())),
        }
    }

    fn next(&self, id: &str, way: Way) -> Option<&str> {
        match self {
            Self::Cards(plan) => plan.walk(id, way),
            Self::Lines(plan) => plan.next(id, way),
        }
    }

    /// Everybody with a place on it, in the order of the drawing.
    fn ids(&self) -> Vec<&'a str> {
        match self {
            Self::Cards(plan) => plan.slots.iter().map(|slot| slot.id).collect(),
            Self::Lines(plan) => plan
                .nodes
                .iter()
                .map(|node| node.agent.session_id.as_str())
                .collect(),
        }
    }
}

/// The first line on screen in a view of `height`: `top`, moved only as much as
/// `span` needs to be there.
fn settled(top: i32, whole: i32, span: Option<(i32, i32)>, height: i32) -> i32 {
    let most = (whole - height).max(0);
    let top = top.clamp(0, most);
    let Some((start, end)) = span else {
        return top;
    };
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

impl App {
    /// The level on screen and what it is about.
    pub(crate) fn depth(&self) -> Option<(Level, Option<String>)> {
        self.uncovered(Shape::Tree)
            .then(|| (self.level(), self.zoom.on.last().cloned()))
    }

    /// Whether `key` changes the level, just after it changed by itself.
    pub(crate) fn zoom_waits(&self, key: KeyEvent) -> bool {
        self.uncovered(Shape::Tree)
            && self.now < self.zoom.waits
            && matches!(key.code, KeyCode::Char('+' | '=' | '-' | '_'))
    }

    /// The columns and the lines the agents have, for the arrows: what the
    /// frame, its margins and the actions of a mission leave.
    pub(crate) fn room(&self) -> (i32, i32) {
        let area = self.zoom.area;
        // What the last zoom had above its agents is not over the tree.
        let zoomed = self.level() == Level::Zoom;
        let above = if zoomed {
            i32::from(self.zoom.sheet.rows)
        } else {
            0
        };
        let taken = 2 + above;
        (i32::from(area.width) - 4, i32::from(area.height) - taken)
    }

    /// The cards within `width` columns, for a view of `height` lines.
    pub(crate) fn trunk(&self, width: i32, height: i32) -> Cards<'_> {
        let mut shown = tree::shown(self);
        let open = self.opened(&shown.who);
        for team in &mut shown.who.teams {
            if Some(team.key) == open.as_deref() {
                team.rest = None;
            }
        }
        let sides = shown.spread.as_ref().unwrap_or(&self.zoom.sides);
        let new = if shown.spread.is_some() {
            Vec::new()
        } else {
            let alone = (!shown.who.alone.is_empty()).then_some(ALONE);
            let keys = trunk::branches(&shown.who).map(|team| team.key);
            self.without_a_side(keys.chain(alone))
        };
        Cards {
            plan: trunk::plan(&shown.who, sides, width, height),
            new,
            open,
        }
    }

    /// The mission whose agents stay on screen though they rest: that of the
    /// selected one, and of its coordinator once it is there.
    fn opened(&self, who: &Who) -> Option<String> {
        let id = self.selected.as_deref()?;
        let team = who.teams.iter().find(|team| {
            team.workers.contains(&id)
                || team.coordinator == Some(id) && self.zoom.open.as_deref() == Some(team.key)
        });
        team.map(|team| team.key.to_owned())
    }

    /// The first line of the cards in a view of `height` lines.
    pub(crate) fn settled(&self, cards: &Cards, height: i32) -> i32 {
        let slot = self.in_view().and_then(|id| cards.plan.slot(id));
        let span = slot.map(|slot| (slot.y, slot.bottom()));
        settled(self.zoom.top, cards.plan.height, span, height)
    }

    fn canvas(&self, level: Level, (width, height): (i32, i32)) -> Canvas<'_> {
        match level {
            Level::Cards => Canvas::Cards(self.trunk(width.max(1), height.max(1)).plan),
            Level::Overview | Level::Zoom => Canvas::Lines(layout::plan(self, level, width)),
        }
    }

    /// The agents that have a place on the canvas, in the order of the drawing:
    /// those a mission at rest stands for are not among them.
    pub(crate) fn on_the_canvas(&self) -> Vec<String> {
        let level = self.level();
        if level == Level::Zoom {
            return self.zoomed();
        }
        let canvas = self.canvas(level, self.room());
        canvas.ids().into_iter().map(str::to_owned).collect()
    }

    /// Whether the selected agent of the zoom is drawn on one line, with no
    /// card to say its keys.
    pub(crate) fn on_a_line(&self) -> bool {
        let plan = layout::plan(self, Level::Zoom, self.room().0);
        let node = self.selected.as_deref().and_then(|id| plan.find(id));
        node.is_some_and(|node| node.look == layout::Look::Line)
    }

    /// The first line of the overview or of a zoom: where it was left, moved only
    /// as much as the selected agent needs to be on screen.
    pub(crate) fn settle_top(&self, level: Level, width: i32, height: i32) -> i32 {
        let plan = layout::plan(self, level, width);
        let node = self.in_view().and_then(|id| plan.find(id));
        let span = node.map(|node| (node.y, node.end()));
        settled(self.zoom.top, plan.height, span, height)
    }

    /// What the Tree is drawn as now.
    pub(crate) fn level(&self) -> Level {
        match self.kept.detail {
            _ if !self.zoom.on.is_empty() => Level::Zoom,
            Some(Detail::Overview) => Level::Overview,
            _ => Level::Cards,
        }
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

    fn on_the_tree(&self) -> Result<(), String> {
        if !self.uncovered(Shape::Tree) {
            let words = if self.drawer().is_some() {
                "The zoom is in the tree: esc, then v goes there."
            } else {
                "The zoom is in the tree: v goes there."
            };
            return Err(words.to_owned());
        }
        if crate::act::draw::takes_view(self) {
            return Err("esc goes back to the tree first.".to_owned());
        }
        Ok(())
    }

    /// Why `.`, about to be switched on, changes nothing on screen: the cards
    /// never show what an agent launched once it is over.
    pub(crate) fn unhides_nothing(&self) -> Option<String> {
        let cards =
            self.level() == Level::Cards && self.on_the_tree().is_ok() && self.overlay.is_none();
        let ended = self.hidden_parts().0;
        // The rail lists the closed missions then, when it is there.
        let unfolds = self.width >= crate::draw::NARROW
            && !self.folded.contains(&Section::Missions)
            && !self.closed_unfolded()
            && !self.closed_missions().is_empty();
        (cards && !self.show_hidden && ended == 0 && !unfolds)
            .then(|| "No ended session is hidden. The cards show only what still runs.".to_owned())
    }

    pub(crate) fn zoom_in(&mut self) {
        if self.level() == Level::Overview {
            self.kept.detail = Some(Detail::Cards);
            self.zoom.top = 0;
        } else if let Some(agent) = self.selected_agent() {
            // First those it works with, then the agent alone.
            let team = tree::chief_of(self, agent).filter(|_| self.zoom.on.is_empty());
            let on = team.unwrap_or(agent).session_id.clone();
            self.zoom.on.push(on);
            self.zoom.top = 0;
            self.zoom.sheet.at = None;
        }
        self.zone = crate::app::Zone::View;
    }

    pub(crate) fn zoom_out(&mut self) {
        if self.zoom.on.is_empty() {
            self.kept.detail = Some(Detail::Overview);
            self.zoom.top = 0;
        } else {
            self.zoom.on.pop();
            self.zoom.top = 0;
        }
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
        let there = self.agent(&was).is_some_and(|a| self.stands(a));
        if there || self.decision(&was).is_some() {
            return;
        }
        if let Some(now) = self.line_of(&mission).filter(|a| self.stands(a)) {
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
        // The tree may have them now.
        self.zoom.apart.clear();
        // The selection of a drawer is not that of the tree under it.
        if self.drawer().is_some() {
            return;
        }
        // Before the zoom: the tab of the selection is the one shown.
        self.settle_tab();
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

    /// The selected agent, when the view has to show it: not after the wheel.
    fn in_view(&self) -> Option<&str> {
        let selected = self.selected.as_deref()?;
        (self.zoom.turned.as_deref() != Some(selected)).then_some(selected)
    }

    /// Whether nothing is open over the tree or the list: the keys are theirs.
    pub(crate) fn nothing_over(&self) -> bool {
        self.drawer().is_none()
            && self.overlay.is_none()
            && self.act.mode == crate::act::Mode::None
            && self.live.is_none()
            && self.asks.is_none()
            && self.popup.is_none()
    }

    /// The wheel in the Tree: it scrolls, and never moves the selection. Nothing
    /// moves while all is on the screen.
    pub(crate) fn turn_tree(&mut self, down: bool) {
        const LINES: i32 = 3;
        let (width, height) = self.room();
        let whole = self.canvas(self.level(), (width, height)).height();
        let by = if down { LINES } else { -LINES };
        let top = settled(self.zoom.top + by, whole, None, height);
        if top != self.zoom.top {
            self.zoom.top = top;
            self.zoom.turned.clone_from(&self.selected);
        }
    }

    /// An arrow in the Tree: through what does not fit of the
    /// selected agent, then to the one that is there on screen.
    pub(crate) fn walk(&mut self, way: Way) {
        if matches!(way, Way::Up | Way::Down) && self.walk_actions(way == Way::Down) {
            return;
        }
        let (top, to) = self.step_to(way);
        self.zoom.top = top;
        if to.is_some() {
            self.selected = to;
        }
    }

    /// The first line on screen after an arrow, and who it goes to.
    fn step_to(&self, way: Way) -> (i32, Option<String>) {
        let (width, height) = self.room();
        let canvas = self.canvas(self.level(), (width, height));
        let selected = self.selected.as_deref();
        let Some((id, (start, end))) = selected.and_then(|id| Some((id, canvas.span(id)?))) else {
            let first = canvas.ids().first().map(|id| (*id).to_owned());
            return (self.zoom.top, first);
        };
        let top = settled(self.zoom.top, canvas.height(), Some((start, end)), height);
        if way == Way::Down && end > top + height {
            return (top + 1, None);
        }
        if way == Way::Up && start < top {
            return (top - 1, None);
        }
        let Some(next) = canvas.next(id, way) else {
            return (top, None);
        };
        // One that does not fit is read from the end the arrow comes by.
        let top = match canvas.span(next) {
            Some((start, end)) if end - start > height => {
                if way == Way::Up {
                    end - height
                } else {
                    start
                }
            }
            _ => top,
        };
        (top, Some(next.to_owned()))
    }
}

#[cfg(test)]
mod tests;
