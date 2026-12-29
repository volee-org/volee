//! The trunk and its branches: the links from each lead to its missions and from
//! each mission to its agents, and the dots that run along them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ratatui::buffer::Buffer;
use ratatui::style::Color;

use super::coat::{coat, faint};
use super::face::Face;
use super::{DOWN, LEFT, RIGHT, UP, Window, flow, grow, side};
use crate::app::{App, Status};
use crate::motion::EDGE_MS;
use crate::theme::{self, fg};
use crate::trunk::{Plan, Point, Slot};

/// Where the links pass, once the cards are known: a card may be shorter than its
/// slot, and the link starts under the card.
pub(super) struct Branches<'a> {
    /// The cells to each agent, from who is above it.
    ways: HashMap<&'a str, Vec<Point>>,
    /// The column of the link that goes down from under a card.
    drops: HashMap<&'a str, i32>,
    /// The cells of the trunk itself.
    trunk: BTreeSet<Point>,
}

/// A cell of a link.
struct Cell<'a> {
    /// The sides it is left by.
    sides: u8,
    /// Whose link passes there, and whether it is the only one.
    of: &'a str,
    alone: bool,
}

impl<'a> Branches<'a> {
    pub(super) fn of(plan: &Plan<'a>, faces: &HashMap<&'a str, Face<'a>>) -> Self {
        let mut trunk: BTreeSet<Point> = plan.trunk.iter().copied().collect();
        let mut drops = HashMap::new();
        let mut ways = HashMap::new();
        for slot in &plan.slots {
            let Some(&(x, y)) = slot.link.first() else {
                continue;
            };
            let mut way = Vec::new();
            let above = slot.above.and_then(|id| plan.slot(id));
            if let Some(above) = above.filter(|a| a.bottom() == y && a.x <= x && x < a.right()) {
                drops.insert(above.id, x);
                let height = faces.get(above.id).map_or(above.height, Face::height);
                way.extend((above.y + height..y).map(|y| (x, y)));
                if above.side.is_none() {
                    trunk.extend(way.iter().copied());
                }
            }
            way.extend(&slot.link);
            ways.insert(slot.id, way);
        }
        Self { ways, drops, trunk }
    }

    /// Where a link goes down from under the card of `id`.
    pub(super) fn drop(&self, id: &str) -> Option<i32> {
        self.drops.get(id).copied()
    }

    /// The cells from who is above `id` to its card.
    pub(super) fn way(&self, id: &str) -> &[Point] {
        self.ways.get(id).map_or(&[], Vec::as_slice)
    }

    /// The links, brighter for those of `lit` when there are any, and the dots.
    pub(super) fn draw(
        &self,
        app: &App,
        window: &Window,
        buffer: &mut Buffer,
        plan: &Plan<'a>,
        lit: &HashSet<&'a str>,
    ) {
        let bright: HashSet<Point> = lit.iter().flat_map(|id| self.way(id)).copied().collect();
        // The link of an agent that just came grows before anything else is there.
        let growing = |slot: &&Slot<'a>| {
            app.age_of(slot.id)
                .filter(|age| *age < EDGE_MS && !self.way(slot.id).is_empty())
        };
        let mut cells: BTreeMap<Point, Cell<'a>> = BTreeMap::new();
        let mut trunk: BTreeMap<Point, u8> = BTreeMap::new();
        for slot in plan.slots.iter().filter(|slot| growing(slot).is_none()) {
            let way = self.way(slot.id);
            for &at in way {
                let cell = cells.entry(at).or_insert(Cell {
                    sides: 0,
                    of: slot.id,
                    alone: true,
                });
                cell.alone &= cell.of == slot.id;
            }
            for pair in way.windows(2) {
                let [from, to] = [pair[0], pair[1]];
                // Behind a card, the link stops and starts again.
                if (from.0 - to.0).abs() + (from.1 - to.1).abs() != 1 {
                    continue;
                }
                let both = self.trunk.contains(&from) && self.trunk.contains(&to);
                for (at, other) in [(from, to), (to, from)] {
                    if let Some(cell) = cells.get_mut(&at) {
                        cell.sides |= side(at, other);
                    }
                    if both {
                        *trunk.entry(at).or_default() |= side(at, other);
                    }
                }
            }
        }
        let hue = |id: &str| app.agent(id).map(coat);
        for (&(x, y), cell) in &cells {
            if self.trunk.contains(&(x, y)) {
                let sides = trunk.get(&(x, y)).copied().unwrap_or(0);
                let color = if bright.contains(&(x, y)) {
                    theme::LAVENDER
                } else {
                    theme::FAINT
                };
                window.link(buffer, x, y, heavy(sides), fg(color));
                continue;
            }
            // Where several pass, it is the branch of who is above them.
            let slot = plan.slot(cell.of);
            let whose = slot.filter(|_| !cell.alone).and_then(|slot| slot.above);
            let color: Option<Color> = hue(whose.unwrap_or(cell.of));
            let color = color.unwrap_or_else(|| theme::FAINT.into());
            let style = fg(if lit.is_empty() || bright.contains(&(x, y)) {
                color
            } else {
                faint(color)
            });
            window.link(buffer, x, y, dotted(cell.sides), style);
        }
        for slot in &plan.slots {
            if let Some(age) = growing(&slot) {
                grow(app, window, buffer, self.way(slot.id), age);
            }
        }
        if app.animates() {
            // Dots run down to each agent at work, over the links of all of them.
            let busy = busy(app, plan);
            for slot in plan.slots.iter().filter(|slot| growing(slot).is_none()) {
                if busy.contains(slot.id) {
                    flow(app, window, buffer, self.way(slot.id));
                }
            }
        }
    }
}

/// Who works, or has somebody at work further along its branch.
fn busy<'a>(app: &App, plan: &Plan<'a>) -> BTreeSet<&'a str> {
    let works = |id: &str| {
        let agent = app.agent(id);
        agent.is_some_and(|agent| app.own_status(agent) == Status::Working)
    };
    let mut busy = BTreeSet::new();
    for slot in &plan.slots {
        if works(slot.id) || slot.hides.iter().any(|id| works(id)) {
            busy.insert(slot.id);
            busy.extend(slot.above);
        }
    }
    busy
}

/// A cell of a branch.
fn dotted(sides: u8) -> &'static str {
    match (sides & (UP | DOWN), sides & (LEFT | RIGHT)) {
        (0, _) => "┈",
        (_, 0) => "┊",
        _ => "•",
    }
}

/// A cell of the trunk, by the sides the trunk leaves it by.
fn heavy(sides: u8) -> &'static str {
    const UP_DOWN: u8 = UP | DOWN;
    match (sides & UP_DOWN, sides & (LEFT | RIGHT)) {
        (_, 0) => "┃",
        (0, _) => "━",
        (UP, LEFT) => "┛",
        (UP, RIGHT) => "┗",
        (UP, _) => "┻",
        (DOWN, LEFT) => "┓",
        (DOWN, RIGHT) => "┏",
        (DOWN, _) => "┳",
        (_, LEFT) => "┫",
        (_, RIGHT) => "┣",
        _ => "╋",
    }
}
