//! What an agent is, said by a word, a sign and the shape of its frame, never by a
//! color: the colors say who it is and how it stands (ADRs 0062 and 0071).

use volee_proto::ui::{Place, UiAgent};

use crate::app::App;
use crate::tree;

/// What a card, a line of the rail or a row of the list stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// The person talks to it: a double frame, the widest card.
    Lead,
    /// One goal: a single frame with square corners.
    Mission,
    /// One task under a lead or a mission: a light frame, and no word.
    Worker,
    /// A session nothing is above: a dashed frame, linked to nothing.
    Own,
}

/// The corners from the top left, then the flat edge and the upright one.
pub(crate) type Edges = [&'static str; 6];

/// The frame of a selected mission or worker: the thickest of all.
const CHOSEN: Edges = ["┏", "┓", "┗", "┛", "━", "┃"];
const CHOSEN_OWN: Edges = ["┏", "┓", "┗", "┛", "╍", "╏"];

/// Every cell a frame may be drawn with: what is repainted is one of them.
pub(crate) const FRAMES: &str = "╭╮╰╯─│┏┓┗┛━┃╔╗╚╝═║┌┐└┘╌╎╍╏";

impl Role {
    pub(crate) fn of(app: &App, agent: &UiAgent) -> Self {
        if agent.place == Place::Lead {
            Self::Lead
        } else if app.is_mission(agent) {
            Self::Mission
        } else if tree::parent_of(app, agent).is_none() {
            Self::Own
        } else {
            Self::Worker
        }
    }

    /// The sign before its name, on a card, the rail, the list and the overview.
    pub(crate) fn sign(self) -> Option<&'static str> {
        match self {
            Self::Lead => Some("◆"),
            Self::Mission => Some("▣"),
            Self::Worker | Self::Own => None,
        }
    }

    /// The word before its name, where there is room for the whole name too.
    pub(crate) fn word(self) -> Option<&'static str> {
        match self {
            Self::Lead => Some("LEAD"),
            Self::Mission => Some("MISSION"),
            Self::Worker | Self::Own => None,
        }
    }

    pub(crate) fn edges(self, selected: bool) -> Edges {
        match (self, selected) {
            (Self::Own, true) => CHOSEN_OWN,
            (Self::Mission | Self::Worker, true) => CHOSEN,
            // A lead keeps its double frame, which nothing else has: selected, it
            // is in the color of the selection.
            (Self::Lead, _) => ["╔", "╗", "╚", "╝", "═", "║"],
            (Self::Mission, false) => ["┌", "┐", "└", "┘", "─", "│"],
            (Self::Worker, false) => ["╭", "╮", "╰", "╯", "─", "│"],
            (Self::Own, false) => ["╭", "╮", "╰", "╯", "╌", "╎"],
        }
    }
}
