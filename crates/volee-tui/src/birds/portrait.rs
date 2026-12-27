//! One bird alone, standing still: for a photo of it outside of the tree.

use super::flock::State;
use super::look::{self, Eye, Look, Plumage, Pose, Rank, Size};
use super::paint::{CLEAR, DARK, Fineness, Grid, Ink, hue, mix};
use super::swallow;

/// What it wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Dress {
    pub(crate) coat: Ink,
    pub(crate) scarf: Option<Ink>,
    pub(crate) cap: bool,
}

/// The drawing, and where its eye is, in pixels of the grid: between both when
/// it shows two.
#[derive(Debug, Clone)]
pub(crate) struct Portrait {
    pub(crate) grid: Grid,
    pub(crate) eye: (i32, i32),
}

/// Draws it as the scene does at its first tick, on nothing.
pub(crate) fn portrait(
    plumage: Plumage,
    dress: Dress,
    state: State,
    rank: Rank,
    size: Size,
    fine: Fineness,
) -> Portrait {
    let look = still(plumage, dress, state, rank, size);
    let grid = draw(plumage, &look, fine);
    // What changes with the eye is the eye.
    let other = if look.eye == Eye::Closed {
        Eye::Open
    } else {
        Eye::Closed
    };
    let blink = draw(plumage, &Look { eye: other, ..look }, fine);
    let moved = |(at, ink): (usize, &Ink)| (blink.px[at] != *ink).then_some(at);
    // The swallow sleeps with its eye closed, whatever is asked: it is the
    // darkest line of the drawing.
    let dark = |(at, ink): (usize, &Ink)| (*ink == DARK).then_some(at);
    let eye = middle(&grid, grid.px.iter().enumerate().filter_map(moved))
        .or_else(|| middle(&grid, grid.px.iter().enumerate().filter_map(dark)))
        .or_else(|| {
            let painted = |(at, ink): (usize, &Ink)| (*ink != CLEAR).then_some(at);
            middle(&grid, grid.px.iter().enumerate().filter_map(painted))
        })
        .unwrap_or((grid.ax, grid.ay));
    Portrait { grid, eye }
}

/// The middle of the pixels at these places.
fn middle(grid: &Grid, places: impl Iterator<Item = usize>) -> Option<(i32, i32)> {
    let (mut n, mut x, mut y) = (0, 0, 0);
    for at in places {
        let at = at as i32;
        n += 1;
        x += at % grid.w;
        y += at / grid.w;
    }
    (n > 0).then(|| ((2 * x + n) / (2 * n), (2 * y + n) / (2 * n)))
}

/// Computed even at the size the tree draws by hand: a photo shows the head
/// alone, and there is room for its eye.
fn draw(plumage: Plumage, look: &Look, fine: Fineness) -> Grid {
    match plumage {
        Plumage::Swallow if look.rank != Rank::Chick => swallow::draw(look, fine),
        _ => look::draw(plumage, look, fine),
    }
}

/// The posture of a state, as `Scene::look` gives it to a bird on its branch;
/// one that works stands straight, so that its head is where the others are.
fn still(plumage: Plumage, dress: Dress, state: State, rank: Rank, size: Size) -> Look {
    let swallow = plumage == Plumage::Swallow && rank != Rank::Chick;
    let (pose, eye) = match state {
        State::Awake | State::Published | State::Working => (Pose::Sit, Eye::Open),
        State::Resting => (Pose::Sleep, Eye::Closed),
        State::Waiting => (Pose::Up, Eye::Wide),
        State::Finished if swallow => (Pose::Proud, Eye::Happy),
        State::Finished => (Pose::Sit, Eye::Happy),
        State::Blocked if swallow => (Pose::Low, Eye::Cross),
        State::Blocked => (Pose::Sit, Eye::Cross),
    };
    let coat = match state {
        State::Waiting => hue::RED,
        State::Resting if swallow => mix(dress.coat, 0x565a92, 0.5),
        State::Blocked if swallow => mix(dress.coat, 0x7f8198, 0.6),
        _ => dress.coat,
    };
    Look {
        size,
        coat,
        pose,
        eye,
        lamp: state.lamp(),
        rank,
        scarf: dress.scarf,
        cap: dress.cap,
        dir: 1,
        beat: 0,
        air: false,
        twig: false,
        ruffled: state == State::Blocked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cap_changes_the_top_of_the_head_and_nothing_under_the_eye() {
        for plumage in Plumage::ALL {
            for size in [58, 100, 150] {
                let dress = |cap| Dress {
                    coat: 0x0089_b4fa,
                    scarf: None,
                    cap,
                };
                let one = |cap| {
                    let (state, rank) = (State::Awake, Rank::Worker);
                    portrait(
                        plumage,
                        dress(cap),
                        state,
                        rank,
                        Size(size),
                        Fineness::Octant,
                    )
                };
                let (bare, capped) = (one(false), one(true));
                let both = bare.grid.px.iter().zip(&capped.grid.px);
                let moved = both.enumerate().filter(|(_, (a, b))| a != b);
                let rows: Vec<i32> = moved.map(|(at, _)| at as i32 / bare.grid.w).collect();
                assert!(rows.len() > 8, "{plumage:?} {size}: {}", rows.len());
                assert!(
                    rows.iter().all(|row| *row <= bare.eye.1),
                    "{plumage:?} {size}"
                );
            }
        }
    }

    const STATES: [State; 7] = [
        State::Awake,
        State::Working,
        State::Resting,
        State::Waiting,
        State::Finished,
        State::Blocked,
        State::Published,
    ];

    #[test]
    fn the_eye_is_on_the_head_in_every_state_at_every_size() {
        let dress = Dress {
            coat: 0x0089_b4fa,
            scarf: None,
            cap: false,
        };
        for plumage in Plumage::ALL {
            for state in STATES {
                for size in [42, 58, 78, 100, 150] {
                    for fine in [Fineness::Half, Fineness::Octant] {
                        // Two pixels a step are too few for a head on two lines.
                        if fine == Fineness::Half && size < 58 {
                            continue;
                        }
                        let said = format!("{plumage:?} {state:?} {size} {fine:?}");
                        let size = Size(size);
                        let photo = portrait(plumage, dress, state, Rank::Worker, size, fine);
                        let (grid, (x, y)) = (&photo.grid, photo.eye);
                        assert!(
                            (0..grid.w).contains(&x) && (0..grid.h).contains(&y),
                            "{said}"
                        );
                        let near = |x: i32, y: i32| grid.px[(y * grid.w + x) as usize] != CLEAR;
                        assert!(near(x, y), "{said}: nothing is painted at its eye");
                        // It looks to the right, and stands under its head;
                        // asleep it is a ball.
                        let ball = state == State::Resting;
                        assert!(ball || x >= grid.ax, "{said}: the eye is behind");
                        assert!(y < grid.ay, "{said}: the eye is under the branch");
                    }
                }
            }
        }
    }
}
