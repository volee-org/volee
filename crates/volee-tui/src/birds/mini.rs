//! The swallow at its smallest: drawn by hand, because computed shapes turn to mush at this size.
//!
//! On the fine grid a character holds 2 by 4 pixels and only two colours, so every drawing below
//! is made in blocks of 2 by 4. On the coarse one, a character holds two pixels, of any colours.
//! The breast is the lamp: it takes the colour of the state.

use super::look::{LAMP_AWAKE, Look, Pose, Rank};
use super::paint::{
    CLEAR, CREAM, DARK, Fineness, GOLD, Grid, Ink, WHITE, deep_ramp, hue, mix, ramp,
};

type Art = &'static [&'static str];

const SIT: Art = &[
    "........hhhh....",
    ".......hhhhhcc..",
    ".......hhhkkcc..",
    "......hhhhhkccyy",
    "....hhhhccccLLy.",
    "...hhhccccLLLL..",
    "..hhhcccccLLLL..",
    ".hhhccccccLLL...",
    ".hhcccsswwww....",
    "hhccccsswwww....",
    "hcccss..wwwv....",
    "cc.ss...wwvv....",
];
const REACH: Art = &[
    "................",
    ".........hhhh...",
    ".......hhhhhhc..",
    "......hhhhhkkc..",
    "hh..hhhhhccckcyy",
    "hhhhhhccccccLLyy",
    ".chhhcccccLLLL..",
    "..cccccccwLLLL..",
    "...ccsssswwwLL..",
    "....ssss.www....",
    "................",
    "................",
];
const PECK: Art = &[
    "................",
    "hh..............",
    "chhh............",
    ".cchhh..........",
    "..ccchhhh.......",
    "....cchhhhhhhh..",
    "....ccccchhkkc..",
    ".....sccccckkyy.",
    "......wwwLLLLyy.",
    ".......wwLLLL...",
    "................",
    "................",
];
const SLEEP: Art = &[
    "................",
    "................",
    ".....hhhhhh.....",
    "...hhhhhhhhhh...",
    "..hhhhcccccchh..",
    "..hhccccccccccc.",
    ".hhccccsssssccc.",
    ".hccssssssssssc.",
    ".ccsssssssskkkk.",
    "cccsssssssssww..",
    "cc.ssssssssswww.",
    "c...ssssss.www..",
];
const PROUD: Art = &[
    "..........yy....",
    ".......hhhyy....",
    "......hhkky.....",
    "......hhhk......",
    "......hhLLLL....",
    ".....hhcLLLLL...",
    "....hhccLLLLLL..",
    "....hhccLLLLLL..",
    "....hcssLLLLL...",
    "...hhcs.wwww....",
    "...hcss.wwww....",
    "..hcs....wv.....",
];
const LOW: Art = &[
    "..h..h...h......",
    "..hh.hh.hh.h....",
    ".h.hhhhhhhhh..h.",
    ".hhhhcccchhhhhh.",
    "...hccccccckhk..",
    ".hhhccccccchkh..",
    "...hcsscccckhk..",
    ".hhccssscLLLLLy.",
    "...ccsssLLLLLyy.",
    "..cc.sssLLLLL...",
    ".cc..sss.ww.....",
    "cc...sss........",
];
const CALL_UP: Art = &[
    "hh............hh",
    "chh..........hhc",
    "cchh........hhcc",
    ".cchh......hhcc.",
    "..cchhhhhhhhcc..",
    "..cchhhhhhhhcc..",
    "..ccccWWkkyycc..",
    "....ccWWkkyyyy..",
    "....LLLLLLLL....",
    "....LLLLLLLL....",
    "....wwLLLLww....",
    "....wwwwwwww....",
    ".....swwwws.....",
    "......wwww......",
];
const CALL_DOWN: Art = &[
    "................",
    "................",
    "................",
    ".....hhhhhh.....",
    "....hhhhhhhh....",
    "..hhhhhhhhhhhh..",
    ".hhhccWWkkyyhhh.",
    "hhccccWWkkyyyyhh",
    "hccsLLLLLLLLschh",
    "cc..LLLLLLLL..cc",
    "cc..wwLLLLww..cc",
    "c...wwwwwwww...c",
    ".....swwwws.....",
    "......wwww......",
];

/// The same, one pixel per step.
const HALF_SIT: Art = &[
    "....hhh.", "...hhkcy", "..hhcLL.", ".hccLLL.", "hccswww.", "c.s.ww..",
];
const HALF_REACH: Art = &[
    "........", "....hhh.", "h.hhhhkc", "chhcccLy", ".cccLLL.", "..sswL..",
];
const HALF_PECK: Art = &[
    "hh......", "chhh....", ".cchhhh.", "..cccckc", "...swLLy", "....wLL.",
];
// Feathers all around the closed eye: on the edge of the body, it is lost in the night.
const HALF_SLEEP: Art = &[
    "........", "...hhhh.", ".hhhhccc", "hhccckkc", "ccsscccc", "c.sswww.",
];
const HALF_PROUD: Art = &[
    "....hhy.", "...hhk..", "...hLLL.", "..hcLLL.", "..hcwLL.", ".hs.ww..",
];
const HALF_LOW: Art = &[
    "h.h.h.h.", ".hhhhhh.", "h.ccckh.", ".hcscLLy", ".csswLL.", "cs.s.w..",
];
const HALF_UP: Art = &[
    "h......h", "ch....hc", ".chhhhc.", "..cWky..", "..LLLL..", "..wLLw..", "...ww...",
];
const HALF_DOWN: Art = &[
    "........", "........", "..hhhh..", "hhcWkyhh", "ccLLLLcc", "c.wLLw.c", "...ww...",
];

/// Whether a bird this small is drawn by hand.
pub(crate) fn wants(o: &Look) -> bool {
    o.size.0 <= 45 && !o.air
}

pub(crate) fn draw(o: &Look, fine: Fineness) -> Grid {
    let art = match (fine, o.pose) {
        (Fineness::Octant, Pose::Peck) => PECK,
        (Fineness::Octant, Pose::Reach) => REACH,
        (Fineness::Octant, Pose::Sleep) => SLEEP,
        (Fineness::Octant, Pose::Proud) => PROUD,
        (Fineness::Octant, Pose::Low) => LOW,
        (Fineness::Octant, Pose::Up) => CALL_UP,
        (Fineness::Octant, Pose::Down | Pose::Mid) => CALL_DOWN,
        (Fineness::Octant, Pose::Sit) => SIT,
        (Fineness::Half, Pose::Peck) => HALF_PECK,
        (Fineness::Half, Pose::Reach) => HALF_REACH,
        (Fineness::Half, Pose::Sleep) => HALF_SLEEP,
        (Fineness::Half, Pose::Proud) => HALF_PROUD,
        (Fineness::Half, Pose::Low) => HALF_LOW,
        (Fineness::Half, Pose::Up) => HALF_UP,
        (Fineness::Half, Pose::Down | Pose::Mid) => HALF_DOWN,
        (Fineness::Half, Pose::Sit) => HALF_SIT,
    };
    let d = deep_ramp(o.coat);
    let lamp = lamp(o, d[3]);
    let map: [(char, Ink); 11] = [
        ('h', d[4]),
        ('c', d[3]),
        ('s', d[2]),
        ('L', lamp),
        ('w', CREAM[3]),
        ('v', CREAM[2]),
        ('k', DARK),
        ('W', WHITE),
        ('y', GOLD[3]),
        ('o', GOLD[2]),
        ('t', hue::YELLOW),
    ];
    let mut g = Grid::new(fine, 12, 14, 6, 11, o.dir);
    let (k, high) = (g.k, art.len() as i32);
    // A bird that leans has no feet to show: its belly is in the nest.
    let leans = matches!(o.pose, Pose::Reach | Pose::Peck) && g.fine();
    let down = if leans { 2 } else { 0 };
    for (j, row) in art.iter().enumerate() {
        for (i, ch) in row.chars().enumerate() {
            if let Some(&(_, c)) = map.iter().find(|(q, _)| *q == ch) {
                g.put(i as i32 - 4 * k, j as i32 - high + down, c);
            }
        }
    }
    if let Some(c) = o.scarf.filter(|_| o.pose != Pose::Sleep) {
        // The whole breast: at this size, a scarf is a colour.
        let c = ramp(c)[3];
        for p in &mut g.px {
            if *p == lamp {
                *p = c;
            }
        }
    }
    if o.cap {
        // The first step of the head: there is no room for more.
        let first = (g.ay - high + down).max(0) * g.w;
        for p in
            g.px.iter_mut()
                .skip(first as usize)
                .take((g.w * k) as usize)
        {
            if *p != CLEAR {
                *p = CREAM[4];
            }
        }
    }
    if o.rank == Rank::Lead {
        let top = f64::from(-high) / g.kf();
        for (x, y, c) in [
            (0., 0., d[4]),
            (-1., -1., hue::YELLOW),
            (1., -1., hue::YELLOW),
        ] {
            g.dot(x, top + y, c);
        }
    }
    g.beak = (3., f64::from(-high) / g.kf() + 3.);
    g.top = f64::from(-high) / g.kf();
    g
}

/// The colour of the breast. A bird that is only awake keeps its own.
fn lamp(o: &Look, coat: Ink) -> Ink {
    if o.lamp == LAMP_AWAKE {
        mix(coat, CREAM[3], 0.55)
    } else {
        o.lamp
    }
}
