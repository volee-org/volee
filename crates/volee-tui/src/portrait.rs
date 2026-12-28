//! The portrait of an agent: its bird of the tree, cropped like a photo, and
//! the one color it has everywhere (ADR 0062).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Style};
use volee_proto::plumage::Hue;
use volee_proto::ui::{Place, UiAgent};

use crate::app::App;
use crate::birds::{
    Canvas, Cell, Dress, Fineness, Ink, Plumage, Rank, Size, State, blend, hue, portrait, ramp,
};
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

    /// What its bird wears, in the tree and in its photo. Its scarf is the color of its mission,
    /// also when it is only a worker of it.
    pub(crate) fn feathers(&self, agent: &UiAgent) -> Dress {
        let worn = agent.plumage;
        Dress {
            coat: inked(self.hue_of(agent)),
            scarf: worn.and_then(|worn| worn.scarf).map(inked),
            cap: worn.is_some_and(|worn| worn.cap),
        }
    }

    /// The same in its photo: only a coordinator has its scarf around its neck.
    pub(crate) fn pictured(&self, agent: &UiAgent) -> Dress {
        let worn = self.feathers(agent);
        Dress {
            scarf: worn.scarf.filter(|_| agent.place == Place::Mission),
            ..worn
        }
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

/// All a photo depends on: two equal ones are the same photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Shot {
    plumage: Plumage,
    dress: Dress,
    state: State,
    lead: bool,
    crop: Crop,
    fine: Fineness,
    /// The color behind the bird.
    ground: Ink,
}

/// More photos than any screen shows at once.
const KEPT: usize = 512;

thread_local! {
    // Of the thread that draws. A photo never changes: only its number counts.
    static SHOTS: RefCell<HashMap<Shot, Rc<[Cell]>>> = RefCell::default();
}

/// The characters of a photo, line by line, drawn once.
fn photo(shot: Shot) -> Rc<[Cell]> {
    SHOTS.with_borrow_mut(|shots| {
        if let Some(cells) = shots.get(&shot) {
            return Rc::clone(cells);
        }
        if shots.len() >= KEPT {
            shots.clear();
        }
        let cells: Rc<[Cell]> = take(shot).into();
        shots.insert(shot, Rc::clone(&cells));
        cells
    })
}

/// Three feathers with a golden tip, closer than those of the tree so that they
/// are in the photo: `y` is gold, `h` the coat.
const CREST: [&[&str]; 2] = [
    &[
        "....yy....",
        "yy..yhh...",
        ".yhh.hhh..",
        "..hhhhhhh.",
        "yyhhhhhhh.",
        ".hhhhhhh..",
    ],
    &["yy.yy..", ".hhhhh.", "yhhhhh."],
];

const CROWN: &[&str] = &["y.y.y", "yyyyy", "yyyyy"];

/// One pixel of the fine grid.
fn pixel(canvas: &mut Canvas, k: i32, x: i32, y: i32, ink: Ink) {
    let at = |place: i32| (f64::from(place) + 0.5) / f64::from(k);
    canvas.pixel(at(x), at(y), ink);
}

/// The scarf at the bottom of the photo, under an eye at `x`: what shows of it,
/// as the drawing has its own lower than that.
fn scarf(canvas: &mut Canvas, k: i32, (x, high): (i32, i32), bust: bool, ink: Ink) {
    let tones = ramp(ink);
    let folds = match (k, bust) {
        (1, _) => 1,
        (_, true) => 3,
        (_, false) => 2,
    };
    // Under the head, then behind it.
    let neck = x - k.min(2);
    let front = neck + if bust { 5 } else { 3 } * k / 2;
    for fold in 0..folds {
        for column in (neck - 3 * k).max(0)..front {
            let back = i32::from(column <= neck - 3 * k / 2 && k > 1);
            let tone = tones[if fold == 0 { 4 } else { 3 }];
            pixel(canvas, k, column, high - folds + fold - back, tone);
        }
    }
    if k > 1 {
        for column in 0..(neck - 3).max(0) {
            pixel(canvas, k, column, high - 1, tones[2]);
        }
    }
}

/// Takes the photo: the head in the middle, whatever the posture.
fn take(shot: Shot) -> Vec<Cell> {
    let (cols, rows) = shot.crop.size();
    let (cols, rows) = (i32::from(cols), i32::from(rows));
    let k = shot.fine.grain();
    let (wide, high) = (cols * k, rows * 2 * k);
    let bust = shot.crop == Crop::Bust;
    let pixels = usize::try_from(wide * high).unwrap_or(0);
    let mut canvas = Canvas::new(shot.fine, cols, rows, vec![shot.ground; pixels]);
    let size = Size(if bust { 58 } else { 42 });
    // The scarf and the crest are drawn here, where they fit in the photo.
    let bare = Dress {
        scarf: None,
        ..shot.dress
    };
    let bird = portrait(
        shot.plumage,
        bare,
        shot.state,
        Rank::Worker,
        size,
        shot.fine,
    );
    // Where the eye goes, on the fine grid.
    let (x, y) = match (shot.plumage, bust) {
        (Plumage::Swallow, true) => (9, 7),
        // One line higher, its closed eye does not share its characters with its breast.
        (Plumage::Swallow, false) if shot.state == State::Resting => (6, 4),
        (Plumage::Swallow, false) => (6, 5),
        (Plumage::Pompon, true) => (8, 4),
        (Plumage::Pompon, false) => (5, 3),
        (Plumage::Nightingale, true) => (7, 6),
        (Plumage::Nightingale, false) => (4, 4),
    };
    let lower = match (shot.lead, bust) {
        (true, true) => 2,
        (true, false) => 1,
        (false, _) => 0,
    };
    let (x, y) = (x, y + lower);
    let grain = f64::from(k);
    // The drawing already wears the color of its state.
    let coat = match shot.state {
        State::Waiting => hue::RED,
        _ => shot.dress.coat,
    };
    if shot.lead {
        // The nightingale wears a crown of gold on its helmet.
        let wide = shot.plumage == Plumage::Nightingale;
        let art = if wide {
            CROWN
        } else {
            CREST[usize::from(!bust)]
        };
        let (left, top) = match (bust, wide) {
            (true, false) => (x - 10, y - 9),
            (true, true) => (x - 3, y - 8),
            (false, false) => (x - 6, y - 6),
            (false, true) => (x - 2, y - 6),
        };
        for (row, line) in (top..).zip(art) {
            for (column, mark) in (left..).zip(line.chars()) {
                let ink = match mark {
                    'y' => hue::YELLOW,
                    'h' => ramp(coat)[3],
                    _ => continue,
                };
                pixel(&mut canvas, k, column * k / 2, row * k / 2, ink);
            }
        }
    }
    let at = |place: i32, eye: i32, anchor: i32| f64::from(place * k / 2 - eye + anchor) / grain;
    let (eye_x, eye_y) = bird.eye;
    canvas.blit(
        &bird.grid,
        at(x, eye_x, bird.grid.ax),
        at(y, eye_y, bird.grid.ay),
    );
    if let Some(ink) = shot.dress.scarf {
        scarf(&mut canvas, k, (x * k / 2, high), bust, ink);
    }
    canvas.cells().collect()
}

fn ink(color: Color) -> Option<Ink> {
    let Color::Rgb(r, g, b) = color else {
        return None;
    };
    Some(u32::from_be_bytes([0, r, g, b]))
}

impl App {
    /// The photo of `agent`, when this terminal can show one.
    fn shot(&self, agent: &UiAgent, crop: Crop) -> Option<Shot> {
        let fine = self.aviary.fineness().filter(|_| !self.look.colorless)?;
        // Two pixels in a character are not enough for a head on two lines.
        if fine == Fineness::Half && crop == Crop::Head {
            return None;
        }
        let worn = self.feathers(agent);
        let base = ink(theme::BASE.into()).unwrap_or(0x0018_1825);
        Some(Shot {
            plumage: self.aviary.taste.plumage,
            dress: self.pictured(agent),
            state: self.bird_state(agent),
            lead: agent.place == Place::Lead,
            crop,
            fine,
            ground: blend(worn.scarf.unwrap_or(worn.coat), base, 0.62),
        })
    }
}

/// The theme's own color, as for a name; else the one of the birds.
fn inked(worn: Hue) -> Ink {
    ink(theme::hue(worn)).unwrap_or_else(|| pictured(worn))
}

/// The color of a bird of the tree.
fn pictured(worn: Hue) -> Ink {
    match worn {
        Hue::Blue => hue::BLUE,
        Hue::Green => hue::GREEN,
        Hue::Yellow => hue::YELLOW,
        Hue::Mauve => hue::MAUVE,
        Hue::Teal => hue::TEAL,
        Hue::Pink => hue::PINK,
        Hue::Peach => hue::PEACH,
        Hue::Lavender => hue::LAVENDER,
        Hue::Sky => hue::SKY,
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
    if let Some(shot) = app.shot(agent, crop) {
        let cells = photo(shot);
        let row = usize::from(part) * usize::from(width);
        for (cell, column) in cells.iter().skip(row).zip(x..x + width) {
            let shown = |ink: Ink| mix(Color::from_u32(ink), theme::BASE, dim);
            buffer[(column, y)]
                .set_char(cell.ch)
                .set_style(Style::new().fg(shown(cell.fg)).bg(shown(cell.bg)));
        }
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

    fn shot(state: State, crop: Crop, fine: Fineness, plumage: Plumage) -> Shot {
        Shot {
            plumage,
            dress: Dress {
                coat: hue::BLUE,
                scarf: None,
                cap: false,
            },
            state,
            lead: false,
            crop,
            fine,
            ground: 0x0030_3048,
        }
    }

    #[test]
    fn the_head_is_in_the_photo_whatever_the_state() {
        let states = [
            State::Awake,
            State::Working,
            State::Resting,
            State::Waiting,
            State::Finished,
            State::Blocked,
        ];
        for plumage in Plumage::ALL {
            for crop in [Crop::Bust, Crop::Head] {
                let (width, height) = crop.size();
                let photos =
                    states.map(|state| photo(shot(state, crop, Fineness::Octant, plumage)));
                for (at, cells) in photos.iter().enumerate() {
                    assert_eq!(cells.len(), usize::from(width * height));
                    let bare = |cell: &&Cell| cell.ch == ' ' && cell.bg == 0x0030_3048;
                    let empty = cells.iter().filter(bare).count();
                    assert!(empty * 2 < cells.len(), "{plumage:?} {crop:?} {at}: a wall");
                    // Asleep and calling are told from the others at a glance.
                    // Some others are the same face: the words say the state.
                    for (after, other) in photos.iter().enumerate().filter(|(n, _)| *n != at) {
                        if [2, 3].contains(&at) {
                            assert_ne!(cells, other, "{plumage:?} {crop:?} {at} {after}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_cap_is_in_the_photo_whatever_the_state() {
        for plumage in Plumage::ALL {
            for state in [
                State::Awake,
                State::Working,
                State::Resting,
                State::Waiting,
                State::Finished,
                State::Blocked,
                State::Published,
            ] {
                for (crop, fine) in [
                    (Crop::Bust, Fineness::Octant),
                    (Crop::Head, Fineness::Octant),
                    (Crop::Bust, Fineness::Half),
                ] {
                    let bare = shot(state, crop, fine, plumage);
                    let mut capped = bare;
                    capped.dress.cap = true;
                    let what = format!("{plumage:?} {state:?} {crop:?} {fine:?}");
                    assert_ne!(photo(bare), photo(capped), "{what}");
                }
            }
        }
    }

    #[test]
    fn a_photo_is_drawn_once_and_the_crest_the_scarf_and_the_ground_are_in_it() {
        let plain = shot(
            State::Working,
            Crop::Bust,
            Fineness::Octant,
            Plumage::Swallow,
        );
        assert!(Rc::ptr_eq(&photo(plain), &photo(plain)));
        let mut scarf = plain;
        scarf.dress.scarf = Some(hue::PINK);
        let lead = Shot {
            lead: true,
            ..plain
        };
        let ground = Shot { ground: 0, ..plain };
        for other in [scarf, lead, ground] {
            assert_ne!(photo(other), photo(plain));
        }
        for fine in [Fineness::Half, Fineness::Octant] {
            assert_eq!(photo(Shot { fine, ..lead }).len(), 24);
        }
    }

    /// The photos as characters, to look at them: `cargo nextest run -p
    /// volee-tui photos_to_look_at --run-ignored only --no-capture`.
    #[test]
    #[ignore = "it is for the eyes"]
    #[allow(clippy::print_stdout)]
    fn photos_to_look_at() {
        let paint = |ink: Ink| {
            let [_, r, g, b] = ink.to_be_bytes();
            format!("{r};{g};{b}")
        };
        let states = [
            State::Awake,
            State::Working,
            State::Resting,
            State::Waiting,
            State::Finished,
            State::Blocked,
        ];
        for plumage in Plumage::ALL {
            for (crop, fine) in [
                (Crop::Bust, Fineness::Octant),
                (Crop::Head, Fineness::Octant),
                (Crop::Bust, Fineness::Half),
                (Crop::Head, Fineness::Half),
            ] {
                for (lead, scarf, cap) in [
                    (false, None, false),
                    (false, Some(hue::PEACH), false),
                    (true, None, false),
                    (false, None, true),
                ] {
                    let photos = states.map(|state| {
                        let mut shot = shot(state, crop, fine, plumage);
                        shot.lead = lead;
                        shot.dress.scarf = scarf;
                        shot.dress.cap = cap;
                        photo(shot)
                    });
                    let (width, height) = crop.size();
                    for row in 0..usize::from(height) {
                        for cells in &photos {
                            let from = row * usize::from(width);
                            for cell in &cells[from..from + usize::from(width)] {
                                print!(
                                    "\x1b[38;2;{};48;2;{}m{}",
                                    paint(cell.fg),
                                    paint(cell.bg),
                                    cell.ch
                                );
                            }
                            print!("\x1b[0m  ");
                        }
                        println!();
                    }
                    println!();
                }
            }
        }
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
