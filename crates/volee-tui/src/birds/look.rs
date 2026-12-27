//! What a bird looks like: who it is, how it stands, what its lamp says.

use super::paint::{CREAM, DARK, Ell, Fineness, Grid, Ink, Tone, WHITE, WOOD, hue};
use super::{chick, mini, nightingale, pompon, swallow};

/// The three plumages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Plumage {
    /// A round ball of feathers with an antenna.
    Pompon,
    /// A mechanical nightingale: enamel, rivets and a wind-up key.
    Nightingale,
    /// A swallow with a lamp on its throat and a ring on its leg.
    #[default]
    Swallow,
}

impl Plumage {
    /// The three, in the order the key goes through them.
    pub const ALL: [Self; 3] = [Self::Swallow, Self::Pompon, Self::Nightingale];

    /// The next one, for the key of the screen.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Swallow => Self::Pompon,
            Self::Pompon => Self::Nightingale,
            Self::Nightingale => Self::Swallow,
        }
    }

    /// The one called `name`.
    pub fn called(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// Its name, as the settings and the screen write it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pompon => "pompon",
            Self::Nightingale => "nightingale",
            Self::Swallow => "swallow",
        }
    }
}

/// Whose bird it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Rank {
    /// The biggest, with a crest.
    Lead,
    /// A scarf in the colour of its mission.
    Coordinator,
    /// Small, in its own colour.
    Worker,
    /// What an agent launched.
    Chick,
}

/// A size, in hundredths: 100 is a worker when there is room for everybody.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Size(pub(crate) u16);

impl Size {
    pub(crate) fn u(self) -> f64 {
        f64::from(self.0) / 100.
    }
    pub(crate) const fn big(self) -> bool {
        self.0 >= 145
    }
    pub(crate) const fn small(self) -> bool {
        self.0 < 90
    }
    pub(crate) const fn tiny(self) -> bool {
        self.0 < 66
    }
}

/// How it stands or flies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Pose {
    /// Upright: awake, nothing to do.
    Sit,
    /// Leaning over its nest, between two twigs.
    Reach,
    /// Bent down into its nest.
    Peck,
    /// A ball.
    Sleep,
    /// Chest out, beak up: it has finished.
    Proud,
    /// Head down, a wing hanging: it is stuck.
    Low,
    /// Wings up, in the air or calling from the branch.
    Up,
    /// Wings level.
    Mid,
    /// Wings down.
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Eye {
    Open,
    Closed,
    Happy,
    Wide,
    Cross,
}

/// Everything a drawing of a bird depends on: two equal looks are the same drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::struct_excessive_bools)] // Any of them goes with any other.
pub(crate) struct Look {
    pub(crate) size: Size,
    pub(crate) coat: Ink,
    pub(crate) pose: Pose,
    pub(crate) eye: Eye,
    /// The colour of the state.
    pub(crate) lamp: Ink,
    pub(crate) rank: Rank,
    pub(crate) scarf: Option<Ink>,
    /// A pale cap: from the seventh worker of a mission on, a coat is worn twice.
    pub(crate) cap: bool,
    /// 1 to the right, -1 to the left.
    pub(crate) dir: i32,
    /// A slow beat, 0 to 3: the key turns, the scarf moves.
    pub(crate) beat: i32,
    /// In the air, not calling from its branch.
    pub(crate) air: bool,
    pub(crate) twig: bool,
    pub(crate) ruffled: bool,
}

/// The lamp of a bird that is only awake.
pub(crate) const LAMP_AWAKE: Ink = hue::LAVENDER;
/// The lamp of a bird in the air.
pub(crate) const LAMP_FLYING: Ink = hue::SKY;

/// Draw it.
pub(crate) fn draw(plumage: Plumage, look: &Look, fine: Fineness) -> Grid {
    if look.rank == Rank::Chick {
        return chick::draw(plumage, look, fine);
    }
    match plumage {
        Plumage::Pompon => pompon::draw(look, fine),
        Plumage::Nightingale => nightingale::draw(look, fine),
        Plumage::Swallow if mini::wants(look) => mini::draw(look, fine),
        Plumage::Swallow => swallow::draw(look, fine),
    }
}

/// A grid big enough for any bird of this size.
pub(crate) fn blank(size: Size, dir: i32, fine: Fineness) -> Grid {
    let up = |x: f64| (x * size.u()).ceil() as i32;
    Grid::new(
        fine,
        up(44.) + 10,
        up(42.) + 14,
        up(22.) + 5,
        up(30.) + 9,
        dir,
    )
}

pub(crate) fn lit(bias: f64) -> Ell {
    Ell {
        bias,
        ..Ell::default()
    }
}

/// The twig a working bird carries.
pub(crate) fn twig(g: &mut Grid, x: f64, y: f64, size: Size) {
    let n = if size.small() { 2. } else { 3. };
    g.line(x - n + 1., y + 1., x + n + 1., y - 1., |_| WOOD[4]);
    g.dot(x + n, y - 2., WOOD[3]);
    g.dot(x - n, y + 1., WOOD[2]);
}

/// An egg: work to read. Cracked, the version is about to be out.
pub(crate) fn egg(fine: Fineness, size: Size, coat: Ink, cracked: bool) -> Grid {
    let mut g = Grid::new(fine, 16, 18, 8, 14, 1);
    let r = super::paint::ramp(coat);
    if size.0 < 50 {
        let shell = [('w', WHITE), ('c', CREAM[3]), ('v', CREAM[2]), ('p', r[3])];
        g.stamp(-2., -5., &[".wc.", "wpcv", "wccv", ".cv."], &shell);
        return g;
    }
    let s = if size.small() { 0.72 } else { 1. };
    let shell = Tone::Lit(CREAM);
    g.ell(0., -3.9 * s, 3.1 * s, 4. * s, shell, lit(0.2));
    g.ell(0., -3. * s, 3.5 * s, 3.1 * s, shell, lit(0.));
    g.dot(-2. * s, -3. * s, r[3]);
    g.dot(1., -5. * s, r[3]);
    g.dot(s, -2. * s, r[2]);
    if !size.small() {
        g.dot(0., -4., r[3]);
        g.dot(-1., -6., WHITE);
    }
    if cracked {
        g.stamp(-3. * s, -5. * s, &["k.k.k.", ".k.k.k"], &[('k', 0x5a4658)]);
    }
    g.outline(0x2a2036);
    g
}

/// The half of the shell that jumps when the egg hatches.
pub(crate) fn shell(fine: Fineness, size: Size) -> Grid {
    let mut g = Grid::new(fine, 14, 10, 7, 8, 1);
    let k = if size.small() { 2 } else { 3 };
    g.ell(
        0.,
        -1.,
        f64::from(k) + 0.5,
        f64::from(k),
        Tone::Lit(CREAM),
        lit(0.),
    );
    for i in (-k..=k).filter(|i| i % 2 != 0) {
        g.dot(f64::from(i), f64::from(1 - k), super::paint::CLEAR);
    }
    g.outline(0x2a2036);
    g
}

/// The envelope a bird carries to another.
pub(crate) fn letter(fine: Fineness) -> Grid {
    let mut g = Grid::new(fine, 11, 9, 5, 4, 1);
    let fold = 0xb7a2b4;
    g.stamp(
        -3.,
        -2.,
        &["wwwwwww", "wgwwwgw", "wwgrgww", "wwwrwww", "vvvvvvv"],
        &[
            ('w', 0xfff6ec),
            ('g', fold),
            ('r', hue::RED),
            ('v', 0xd3c0c8),
        ],
    );
    if g.fine() {
        g.hair((-3., -2.), (0.5, 1.2), fold, &[]);
        g.hair((3.9, -2.), (0.5, 1.2), fold, &[]);
    }
    g.outline(DARK);
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::birds::flock::State;
    use crate::birds::paint::CLEAR;

    /// One bird at rest for each state, as the scene draws them, without their colour.
    fn posture(size: Size, state: State, fine: Fineness) -> Grid {
        let (pose, eye) = match state {
            State::Awake | State::Published => (Pose::Sit, Eye::Open),
            State::Working => (Pose::Reach, Eye::Open),
            State::Resting => (Pose::Sleep, Eye::Closed),
            State::Waiting => (Pose::Up, Eye::Wide),
            State::Finished => (Pose::Proud, Eye::Happy),
            State::Blocked => (Pose::Low, Eye::Cross),
        };
        let look = Look {
            size,
            coat: 0x0089_b4fa,
            pose,
            eye,
            lamp: state.lamp(),
            rank: Rank::Worker,
            scarf: None,
            cap: false,
            dir: 1,
            beat: 0,
            air: false,
            twig: false,
            ruffled: state == State::Blocked,
        };
        draw(Plumage::Swallow, &look, fine)
    }

    #[test]
    fn the_states_of_a_swallow_differ_by_their_outline_at_every_size() {
        let states = [
            State::Awake,
            State::Working,
            State::Resting,
            State::Waiting,
            State::Finished,
            State::Blocked,
        ];
        for fine in [Fineness::Half, Fineness::Octant] {
            for size in [40, 60, 68, 74, 90, 100, 120, 150] {
                for (i, a) in states.iter().enumerate() {
                    for b in &states[i + 1..] {
                        let one = posture(Size(size), *a, fine);
                        let two = posture(Size(size), *b, fine);
                        let inked = one.px.iter().filter(|c| **c != CLEAR).count();
                        let apart = one
                            .px
                            .iter()
                            .zip(&two.px)
                            .filter(|(p, q)| (**p == CLEAR) != (**q == CLEAR))
                            .count();
                        assert!(
                            apart * 5 > inked,
                            "{a:?} and {b:?} look alike at {size} ({fine:?}): {apart} of {inked}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_bird_that_turns_is_its_own_mirror() {
        let look = |dir| Look {
            size: Size(100),
            coat: 0x0089_b4fa,
            pose: Pose::Sit,
            eye: Eye::Closed,
            lamp: LAMP_AWAKE,
            rank: Rank::Worker,
            scarf: None,
            cap: false,
            dir,
            beat: 0,
            air: false,
            twig: false,
            ruffled: false,
        };
        for plumage in Plumage::ALL {
            let count = |dir| {
                let g = draw(plumage, &look(dir), Fineness::Octant);
                g.px.iter().filter(|c| **c != CLEAR).count()
            };
            assert_eq!(count(1), count(-1));
        }
    }
}
