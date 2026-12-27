//! The portrait of an agent: its bird of the tree, cropped like a photo, and
//! the one color it has everywhere (ADR 0062).

use ratatui::buffer::Buffer;
use ratatui::style::Color;
use volee_proto::plumage::Hue;
use volee_proto::ui::{Place, UiAgent};

use crate::app::App;
use crate::birds::State;
use crate::draw::put;
use crate::theme::{self, bold, mix};

/// How much of the bird is in the photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Crop {
    /// Head and chest, on three lines.
    Bust,
    /// The head, on two.
    Head,
}

impl Crop {
    /// Its columns and its lines.
    pub(crate) const fn size(self) -> (u16, u16) {
        match self {
            Self::Bust => (8, 3),
            Self::Head => (5, 2),
        }
    }
}

/// Without a color of its own yet, a worker takes the one of its place in its
/// mission, and a coordinator the one of its mission.
fn by_place(mission: usize, slot: Option<usize>) -> Hue {
    const COATS: [Hue; 7] = [
        Hue::Blue,
        Hue::Green,
        Hue::Yellow,
        Hue::Teal,
        Hue::Pink,
        Hue::Peach,
        Hue::Lavender,
    ];
    const CHIEFS: [Hue; 5] = [Hue::Sky, Hue::Pink, Hue::Lavender, Hue::Green, Hue::Peach];
    match slot {
        Some(slot) => COATS[(mission * 3 + slot) % COATS.len()],
        None => CHIEFS[mission % CHIEFS.len()],
    }
}

impl App {
    /// The color of `agent`, everywhere on the screen.
    pub(crate) fn color_of(&self, agent: &UiAgent) -> Color {
        theme::hue(self.hue_of(agent))
    }

    fn hue_of(&self, agent: &UiAgent) -> Hue {
        if let Some(worn) = agent.plumage {
            return worn.coat;
        }
        if agent.place == Place::Lead {
            return Hue::Mauve;
        }
        let mut missions: Vec<&str> = Vec::new();
        for other in &self.snapshot.agents {
            if let Some(name) = other.mission.as_deref()
                && !missions.contains(&name)
            {
                missions.push(name);
            }
        }
        let mission = missions
            .iter()
            .position(|name| Some(*name) == agent.mission.as_deref())
            .unwrap_or(missions.len());
        let slot = (agent.place != Place::Mission).then(|| {
            let same = self.snapshot.agents.iter().filter(|other| {
                other.mission == agent.mission
                    && !matches!(other.place, Place::Mission | Place::Lead)
            });
            same.take_while(|other| other.session_id != agent.session_id)
                .count()
        });
        by_place(mission, slot)
    }

    /// The color behind `agent`: the one of its mission, else its own.
    pub(crate) fn ground_of(&self, agent: &UiAgent) -> Color {
        let scarf = agent.plumage.and_then(|worn| worn.scarf);
        scarf.map_or_else(|| self.color_of(agent), theme::hue)
    }
}

/// The face of an agent in characters, for a terminal that cannot show better.
fn face(state: State) -> &'static str {
    match state {
        State::Awake | State::Working => "•>",
        State::Resting => "->",
        State::Waiting => "O>",
        State::Finished | State::Published => "^>",
        State::Blocked => "x>",
    }
}

/// The first letters of the parts of a name.
fn initials(name: &str) -> String {
    let parts = name.split(|c: char| !c.is_alphanumeric());
    let first = parts.filter_map(|part| part.chars().next());
    first.take(2).flat_map(char::to_uppercase).collect()
}

/// Draws the portrait of `session` with its corner at `at`, `dim` of the way to
/// the ground of the screen.
pub(crate) fn draw(
    app: &App,
    buffer: &mut Buffer,
    at: (u16, u16),
    session: &str,
    crop: Crop,
    dim: f32,
) {
    for part in 0..crop.size().1 {
        line(app, buffer, (at.0, at.1 + part), session, crop, part, dim);
    }
}

/// Draws the line `part` of that portrait at `at`: a list that scrolls shows
/// some of them only.
pub(crate) fn line(
    app: &App,
    buffer: &mut Buffer,
    at: (u16, u16),
    session: &str,
    crop: Crop,
    part: u16,
    dim: f32,
) {
    let Some(agent) = app.agent(session) else {
        return;
    };
    let (width, _) = crop.size();
    let (x, y) = at;
    if x + width > buffer.area.right() || y >= buffer.area.bottom() {
        return;
    }
    let ground = mix(app.ground_of(agent), theme::BASE, 0.75);
    let ground = mix(ground, theme::BASE, dim);
    let color = mix(app.color_of(agent), theme::BASE, dim);
    for column in x..x + width {
        buffer[(column, y)].set_symbol(" ").set_bg(ground);
    }
    let words = match part {
        0 => face(app.bird_state(agent)).to_owned(),
        1 => initials(&app.title(agent)),
        _ => return,
    };
    let middle = x + (width - 2) / 2;
    put(buffer, middle, y, 2, &words, bold(color).bg(ground));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_known_by_its_first_letters() {
        assert_eq!(initials("cards-v2"), "CV");
        assert_eq!(initials("lead"), "L");
        assert_eq!(initials("--"), "");
    }

    #[test]
    fn a_worker_never_takes_the_color_of_the_lead() {
        for mission in 0..9 {
            for slot in 0..9 {
                assert_ne!(by_place(mission, Some(slot)), Hue::Mauve);
            }
            assert_ne!(by_place(mission, None), Hue::Mauve);
        }
    }
}
