//! What a nest holds, and the nest itself: a bowl that grows with the commits, the little ones an
//! agent launched, its egg while its work waits to be read, the shell once it is merged.
//!
//! [`lay`] gives every drawing of a nest in the order they are painted; [`Drawing::paint`] makes
//! one, and the same key is always the same drawing. On the fine grid the little ones are drawn in blocks of 2 by
//! 4 pixels, one character and two colours, so [`lay`] keeps them on those blocks. On the
//! coarse one they have drawings of their own: the open beak, the red cross and the closed eyes
//! have to be read there too.

use super::look::{Plumage, Size};
use super::paint::{
    CLEAR, CREAM, DARK, Fineness, GOLD, Grid, Ink, Ramp, STEEL, WHITE, deep_ramp, hash, hue, mix,
    ramp, round,
};

/// From the shadow between two straws to the light on the rim.
pub(crate) const STRAW: Ramp = [0x2c1c1d, 0x573a30, 0x87603f, 0xb98d56, 0xe3c17e];
/// Around the straw and the little ones.
const EDGE: Ink = 0x1a1220;
/// Commits after which a nest does not change any more.
pub(crate) const FULL: i32 = 20;

/// How a little one feels: what the program does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Mood {
    /// It runs, beak open.
    Calls,
    /// It runs, between two calls.
    Waits,
    /// It is over: eyes closed, low in the nest.
    Sleeps,
    /// It failed: red, a cross for the eyes.
    Failed,
}

/// One thing in a nest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Held {
    Little {
        coat: Ink,
        /// The pale cap of the agent it is, or of the one that launched it.
        cap: bool,
        mood: Mood,
    },
    /// Work to read.
    Egg { coat: Ink, cracked: bool },
    /// Merged work: the lower half of the shell stays, teeth up.
    Shell { coat: Ink },
}

/// How big what a nest holds is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Cut {
    Large,
    Medium,
    Small,
}

/// Room of a nest, in steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Room {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) cut: Cut,
}

/// The nest that goes with a bird of this size.
pub(crate) fn room(size: Size) -> Room {
    let u = size.u();
    if size.0 >= 90 {
        Room {
            w: round(23. * u.min(1.12)) as i32,
            h: round(7.2 * u.min(1.12)) as i32,
            cut: Cut::Large,
        }
    } else if size.0 >= 62 {
        Room {
            w: round(24. * u) as i32,
            h: 5,
            cut: Cut::Medium,
        }
    } else {
        let wide = size.0 >= 50;
        Room {
            w: if wide { 11 } else { 8 },
            h: if wide { 4 } else { 3 },
            cut: Cut::Small,
        }
    }
}

/// How many of `held`, from the first, a nest shows; the others are a number on it. An egg takes
/// more room than a little one. `tiny`: the bird is of the smallest size.
pub(crate) fn shown(size: Size, tiny: bool, held: &[Held]) -> usize {
    let small = room(size).cut == Cut::Small;
    // In tenths.
    let most = match (small, tiny) {
        (true, true) => 10,
        (true, false) => 20,
        _ => 40,
    };
    let cost = |h: &Held| match h {
        Held::Little { .. } => 10,
        _ if small => 10,
        _ => 14,
    };
    if held.iter().map(cost).sum::<i32>() <= most + 5 {
        return held.len();
    }
    let mut sum = 0;
    held.iter()
        .take_while(|h| {
            sum += cost(h);
            sum <= most + 1
        })
        .count()
}

type Art = &'static [&'static str];
/// Large, medium, small; then calls, waits, sleeps, failed.
type Family = [[Art; 4]; 3];

// Seen from the side: a wide open beak above a round head.
const SWALLOW: Family = [
    [
        &[
            "..yy....yy..",
            "..yyrrrryy..",
            "..yyrrrryy..",
            "....yyyy....",
            "..hhhccccc..",
            ".hhhccckWcc.",
            ".hhccckkkcc.",
            ".hccccckkcc.",
            ".sccccccccc.",
            ".sscbbbbbc..",
            "..ssbbbbbb..",
            "..ssbbbbbb..",
        ],
        &[
            "............",
            "............",
            "............",
            "....hh......",
            "..hhhhccc...",
            ".hhhccckWc..",
            ".hhccckkkcyy",
            ".hccccckkcyy",
            ".scccccccoo.",
            ".sscbbbbbc..",
            "..ssbbbbbb..",
            "..ssbbbbbb..",
        ],
        &[
            "............",
            "............",
            "............",
            "............",
            "............",
            "............",
            "...hhhhcc...",
            "..hhccccccc.",
            ".hccccccccc.",
            ".scckkkkcyy.",
            ".sscccccccc.",
            "..ssssccc...",
        ],
        &[
            "............",
            "............",
            "............",
            "............",
            "...hhhhc....",
            "..hhccccccc.",
            "..hckcckccc.",
            "..hcckkcccc.",
            "..scckkccccy",
            "..sckcckccyy",
            "..sscccccyy.",
            "...sssbbb...",
        ],
    ],
    [
        &[
            "yy..yy..", "yyrryy..", ".yrry...", "..yy....", ".hhccc..", "hhcckWc.", "hccckkc.",
            "sccccc..", "ssbbbb..", ".sbbbb..",
        ],
        &[
            "........", "........", "..hh....", ".hhcc...", "hhcckW..", "hccckkyy", "hccccccy",
            "sccccc..", "ssbbbb..", ".sbbbb..",
        ],
        &[
            "........", "........", "........", "........", "........", ".hhhcc..", "hhccccc.",
            "hckkkcyy", "sccccccy", ".ssscc..",
        ],
        &[
            "........", "........", "........", ".hhcc...", "hckckc..", "hcckcc..", "hckckcyy",
            "sccccccy", ".sssbb..", "........",
        ],
    ],
    [
        &[
            "yrry..", ".yy...", "hhcc..", "hckk..", "cckk..", "scbb..", ".sbb..",
        ],
        &[
            "......", "......", ".hhc..", "hckk..", "cckkyy", "scbb..", ".sbb..",
        ],
        &[
            "......", "......", "......", ".hhc..", "hcccc.", "skkcyy", ".ssc..",
        ],
        &[
            "......", "......", ".hcc..", "kcck..", "ckkcyy", "kccky.", ".ss...",
        ],
    ],
];
// From the front: two eyes.
const POMPON: Family = [
    [
        &[
            "....h.......",
            ".....hh.....",
            "...hhccc....",
            "..hhccccccc.",
            ".hhccccccccc",
            ".hckWbbbkWcc",
            ".hckkbbbkkcc",
            ".hcbbyyybbcc",
            ".scbbrrrbbcc",
            ".scbbyyybbc.",
            "..sbbbbbbb..",
            "...sbbbbb...",
        ],
        &[
            "....h.......",
            ".....hh.....",
            "...hhccc....",
            "..hhccccccc.",
            ".hhccccccccc",
            ".hckWbbbkWcc",
            ".hckkbbbkkcc",
            ".hcbbyyybbcc",
            ".scbbbobbbcc",
            ".scbbbbbbbc.",
            "..sbbbbbbb..",
            "...sbbbbb...",
        ],
        &[
            "............",
            "............",
            "............",
            "............",
            ".....h......",
            "...hhccc....",
            "..hhcccccc..",
            ".hhccccccccc",
            ".hckkbbbkkcc",
            ".scbbbyybbcc",
            ".scbbbbbbbc.",
            "..sbbbbbbb..",
        ],
        &[
            "............",
            "............",
            "............",
            "...hhccc....",
            "..hhccccccc.",
            ".hhccccccccc",
            ".hckbkbkbkcc",
            ".hcbkbbbkbcc",
            ".sckbkbkbkcc",
            ".scbbbyybbc.",
            "..sbbbbbbb..",
            "...sbbbbb...",
        ],
    ],
    [
        &[
            "...h....", "..hhc...", ".hhcccc.", "hhcccccc", "hkbbbbkc", "hkbyybkc", "scbrrbbc",
            "scbyybbc", ".sbbbbc.", "..sbbb..",
        ],
        &[
            "...h....", "..hhc...", ".hhcccc.", "hhcccccc", "hkbbbbkc", "hkbyybkc", "scboobbc",
            "scbbbbbc", ".sbbbbc.", "..sbbb..",
        ],
        &[
            "........", "........", "........", "..hhc...", ".hhcccc.", "hhcccccc", "hkkbbkkc",
            "scbyybbc", ".sbbbbc.", "..sbbb..",
        ],
        &[
            "........", "........", "..hhc...", ".hhcccc.", "hkbkkbkc", "hckbbkcc", "hkbkkbkc",
            "scbyybbc", ".sbbbbc.", "..sbbb..",
        ],
    ],
    [
        &[
            "......", ".hhc..", "hcccc.", "kbbkc.", "cyybc.", "srrbc.", ".sbb..",
        ],
        &[
            "......", ".hhc..", "hcccc.", "kbbkc.", "cyybc.", "sbbbc.", ".sbb..",
        ],
        &[
            "......", "......", "......", ".hhc..", "hcccc.", "kkbkk.", ".sbb..",
        ],
        &[
            "......", "......", ".hhc..", "kckcc.", "ckbyc.", "kbkbc.", ".sbb..",
        ],
    ],
];
// Clockwork: a dark screen, two lamps.
const NIGHTINGALE: Family = [
    [
        &[
            "......l.....",
            "......m.yy..",
            "..hhhhhcyy..",
            ".hhcccccccc.",
            ".hcnnnnnnncy",
            ".hcnlLnlLncy",
            ".hcnllnllnc.",
            ".hcnnnnnnnyy",
            ".scnnnnnnncy",
            ".sccccccccc.",
            "..mmmmmmmm..",
            "..mmmmmmmm..",
        ],
        &[
            "......l.....",
            "......m.....",
            "..hhhhhccc..",
            ".hhcccccccc.",
            ".hcnnnnnnnc.",
            ".hcnlLnlLncy",
            ".hcnllnllnyy",
            ".hcnnnnnnnoo",
            ".scnnnnnnnc.",
            ".sccccccccc.",
            "..mmmmmmmm..",
            "..mmmmmmmm..",
        ],
        &[
            "............",
            "............",
            "............",
            "............",
            "..hhhhhccc..",
            ".hhcccccccc.",
            ".hcnnnnnnnc.",
            ".hcnnnnnnncy",
            ".hcnllnllnyy",
            ".scnnnnnnnc.",
            ".sccccccccc.",
            "..mmmmmmmm..",
        ],
        &[
            "............",
            "........m...",
            "......mm....",
            ".hhhhhccm...",
            ".hhcccccccc.",
            ".hcnnnnnnnc.",
            ".hclnlnlnlc.",
            ".hcnlnnnlnyy",
            ".hclnlnlnloo",
            ".scnnnnnnnc.",
            ".sccccccccc.",
            "..mmmmmmmm..",
        ],
    ],
    [
        &[
            "...l.yy.", "...m.y..", ".hhhccc.", "hcccccc.", "hnnnnnc.", "hnlnlncy", "hnlnlnyy",
            "snnnnnc.", "sccccc..", ".mmmm...",
        ],
        &[
            "...l....", "...m....", ".hhhccc.", "hcccccc.", "hnnnnnc.", "hnlnlncy", "hnlnlnyy",
            "snnnnnc.", "sccccc..", ".mmmm...",
        ],
        &[
            "........", "........", "........", ".hhhccc.", "hcccccc.", "hnnnnnc.", "hnlnlnyy",
            "snnnnnc.", "sccccc..", ".mmmm...",
        ],
        &[
            "........", ".....m..", ".hhhmcc.", "hcccccc.", "hlnnnlc.", "hnlnlny.", "hlnnnlyy",
            "snnnnnc.", "sccccc..", ".mmmm...",
        ],
    ],
    [
        &[
            "...yy.", ".hhc..", "hnnnc.", "nlnlc.", "nlnlyy", "sccc..", ".mm...",
        ],
        &[
            "......", ".hhc..", "hnnnc.", "nlnlc.", "nlnlyy", "sccc..", ".mm...",
        ],
        &[
            "......", "......", ".hhc..", "hnnnc.", "nnnnc.", "nlnlyy", ".mm...",
        ],
        &[
            "......", "......", ".hhc..", "lnlnc.", "nlnnyy", "lnlnc.", ".mm...",
        ],
    ],
];

// One pixel per step, drawn for it. Beak, eyes and cross come first; the body is what is left.
const HALF_SWALLOW: Family = [
    [
        &[".y.y..", ".yry..", ".hhc..", "hhckc.", "hcccc.", ".sbb.."],
        &["......", "......", ".hhc..", "hhckc.", "hccccy", ".sbb.."],
        &["......", "......", "......", ".hhc..", "hkkccy", ".sccc."],
        &["......", ".hhc..", "hkckc.", "hckccy", "hkckcy", ".sss.."],
    ],
    [
        &["y.y.", "yry.", "hhc.", "hck.", "sbb."],
        &["....", "....", "hhc.", "hcky", "sbb."],
        &["....", "....", "....", "hhc.", "kkcy"],
        &["....", "....", "kck.", "ckcy", "kck."],
    ],
    [
        &["yry", "hhc", "hck", "sbb"],
        &["...", "hh.", "hky", "sbb"],
        &["...", "...", "hhc", "kky"],
        &["...", "kck", "ckc", "kck"],
    ],
];
// Asleep, a closed eye is two pixels wide; where there is no room for two, the head is turned.
const HALF_POMPON: Family = [
    [
        &["..h...", ".hhc..", "hhccc.", "hkykc.", "cbrbc.", ".sbb.."],
        &["..h...", ".hhc..", "hhccc.", "hkbkc.", "cbybc.", ".sbb.."],
        &["......", ".hhc..", "hhccc.", "hbbbc.", "kkbkk.", "bbybb."],
        &["......", ".hhc..", "hkckc.", "hckcc.", "ckckc.", ".sss.."],
    ],
    [
        &[".h..", "hhc.", "kyk.", "brb.", ".b.."],
        &[".h..", "hhc.", "kbk.", "byb.", ".b.."],
        &["....", "hhc.", "hbb.", "bkk.", "bby."],
        &["....", ".hc.", "kck.", "ckc.", "kck."],
    ],
    [
        &["hhc", "kyk", "brb", ".b."],
        &["hhc", "kbk", "byb", ".b."],
        &["...", "hhc", "bkk", "bby"],
        &["...", "kck", "ckc", "kck"],
    ],
];
// A dark screen and a beak on the side would touch the next robin where the room is small: there,
// its coat goes around its eyes and its beak is in front.
const HALF_NIGHTINGALE: Family = [
    [
        &["..l...", "hhhcc.", "hnnncy", "hlnlc.", "snnncy", ".mmm.."],
        &["..l...", "hhhcc.", "hnnnc.", "hlnlcy", "snnnc.", ".mmm.."],
        &["......", "......", "hhhcc.", "hnnnc.", "hlnlcy", ".mmm.."],
        &["......", "..m...", "hhhcc.", "hlnlc.", "hnlncy", "hlnlc."],
    ],
    [
        &[".l..", "hhc.", "lnl.", "cyc.", "sss."],
        &[".m..", "hhc.", "lnl.", "ccc.", "sss."],
        &["....", "....", "hhc.", "lnl.", "sss."],
        &["....", "....", "lnl.", "nln.", "lnl."],
    ],
    [
        &[".l.", "hhc", "lnl", "cyc"],
        &[".m.", "hhc", "lnl", "ccc"],
        &["...", "...", "hhc", "lnl"],
        &["...", "lnl", "nln", "lnl"],
    ],
];

/// A grid with room for `w` by `h` pixels, anchored under the middle of them.
fn frame(fine: Fineness, w: i32, h: i32) -> Grid {
    let k = fine.grain();
    let (w, h) = (w / k + 4, h / k + 4);
    Grid::new(fine, w, h, w / 2, h - 2, 1)
}

/// Surround what is painted with one pixel, and leave the top free on the coarse grid: there it
/// would be as thick as a straw.
fn border(g: &mut Grid, c: Ink) {
    if g.fine() {
        g.outline(c);
        return;
    }
    let src = g.px.clone();
    let on = |i: i32, j: i32| {
        i >= 0 && j >= 0 && i < g.w && j < g.h && src[(j * g.w + i) as usize] != CLEAR
    };
    for j in 0..g.h {
        for i in 0..g.w {
            if !on(i, j) && on(i, j - 1) {
                g.px[(j * g.w + i) as usize] = c;
            }
        }
    }
}

/// A little one; `dir` 1 looks to the right.
pub(crate) fn little(
    fine: Fineness,
    plumage: Plumage,
    cut: Cut,
    (coat, cap): (Ink, bool),
    mood: Mood,
    dir: i32,
) -> Grid {
    let family = match (fine, plumage) {
        (Fineness::Octant, Plumage::Swallow) => &SWALLOW,
        (Fineness::Octant, Plumage::Pompon) => &POMPON,
        (Fineness::Octant, Plumage::Nightingale) => &NIGHTINGALE,
        (Fineness::Half, Plumage::Swallow) => &HALF_SWALLOW,
        (Fineness::Half, Plumage::Pompon) => &HALF_POMPON,
        (Fineness::Half, Plumage::Nightingale) => &HALF_NIGHTINGALE,
    };
    let art = family[cut as usize][mood as usize];
    let asleep = mood == Mood::Sleeps;
    let own = if plumage == Plumage::Swallow {
        deep_ramp(coat)
    } else {
        ramp(coat)
    };
    let (r, led) = match mood {
        Mood::Failed => (ramp(hue::RED), hue::RED),
        Mood::Sleeps => (own.map(|c| mix(c, 0x3b3a66, 0.35)), 0x4a5a8c),
        _ => (own, hue::GREEN),
    };
    let map = [
        ('h', r[4]),
        ('c', r[3]),
        ('s', r[2]),
        ('b', CREAM[if asleep { 2 } else { 3 }]),
        ('k', DARK),
        ('W', WHITE),
        ('y', GOLD[if asleep { 2 } else { 3 }]),
        ('o', GOLD[2]),
        ('r', 0xd8455f),
        ('n', 0x0d0b16),
        ('l', led),
        ('L', mix(led, WHITE, 0.6)),
        ('m', STEEL[2]),
    ];
    let (w, h) = (art[0].len() as i32, art.len() as i32);
    let mut g = frame(fine, w, h);
    // The cap is on the head, under a beak that calls: its first line, or two when there is room. Where
    // nothing would be left of its colour, there is none.
    let feather = |ch: char| matches!(ch, 'h' | 'c' | 's');
    let tall = if g.fine() && cut == Cut::Large { 2 } else { 1 };
    let top = art.iter().position(|row| row.contains(feather));
    let left = |top: &usize| art.iter().skip(top + tall).any(|row| row.contains(feather));
    let top = top.filter(|_| cap).filter(left).unwrap_or(art.len());
    for (j, row) in art.iter().enumerate() {
        for (i, ch) in row.chars().enumerate() {
            if let Some(&(_, c)) = map.iter().find(|(q, _)| *q == ch) {
                let capped = (top..top + tall).contains(&j) && feather(ch);
                let c = if capped { CREAM[4] } else { c };
                let i = if dir > 0 { i as i32 } else { w - 1 - i as i32 };
                g.put(i - w / 2, j as i32 - h, c);
            }
        }
    }
    if g.fine() {
        g.outline(EDGE);
    }
    g
}

/// A dark line behind a little one that looks towards `dir`, on the coarse grid.
fn dark_back(g: &mut Grid, dir: i32) {
    let wide = g.w as usize;
    for row in g.px.chunks_mut(wide) {
        let on = |c: &Ink| *c != CLEAR;
        let back = if dir > 0 {
            row.iter().position(on).and_then(|i| i.checked_sub(1))
        } else {
            row.iter()
                .rposition(on)
                .map(|i| i + 1)
                .filter(|i| *i < wide)
        };
        if let Some(i) = back {
            row[i] = EDGE;
        }
    }
}

/// The shape of a bowl, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shape {
    /// From its foot to its rim.
    pub(crate) rim: i32,
    /// Half of its width, had it no curve.
    half: f64,
    /// Half of its width at the rim.
    pub(crate) inside: f64,
}

impl Shape {
    pub(crate) fn of(fine: Fineness, size: Size, twigs: i32) -> Self {
        let (m, k) = (room(size), f64::from(fine.grain()));
        let share = f64::from(twigs.clamp(0, FULL)) / f64::from(FULL);
        let mut s = Self {
            rim: round(f64::from(m.h) * k * (0.62 + 0.38 * share)) as i32,
            half: f64::from(m.w) * k / 2.,
            inside: 0.,
        };
        s.inside = s.wide(1.);
        s
    }

    /// Half of the width, from the foot (0) to the rim (1).
    fn wide(&self, q: f64) -> f64 {
        self.half * (1. - (1. - q).powf(2.4) * 0.8).sqrt() * (0.86 + 0.14 * q)
    }
}

/// A nest of `twigs`, one for each commit; `seed` gives each agent a nest of its own.
pub(crate) fn bowl(fine: Fineness, size: Size, twigs: i32, seed: i32) -> Grid {
    let (m, k) = (room(size), fine.grain());
    let shape = Shape::of(fine, size, twigs);
    let twigs = twigs.clamp(0, FULL);
    let mut g = frame(fine, m.w * k + 14, m.h * k + 10);
    match fine {
        Fineness::Octant => weave(&mut g, shape, size.0 >= 62, twigs, seed),
        Fineness::Half => coarse_weave(&mut g, shape, twigs, seed),
    }
    border(&mut g, EDGE);
    g
}

/// Short straws that follow the bowl, one light straw per commit, a rim, and a few loose ends.
fn weave(g: &mut Grid, shape: Shape, many: bool, n: i32, seed: i32) {
    let Shape { rim, half, .. } = shape;
    let wide = |q: f64| shape.wide(q);
    let high = f64::from(rim);
    let mut put = |x: f64, y: f64, c: Ink| g.put(round(x) as i32, round(y) as i32, c);
    for j in 0..rim {
        let q = (f64::from(j) + 0.5) / high;
        let l = wide(q);
        let mut i = -(l.floor() as i32);
        while f64::from(i) < l {
            let a = f64::from(i) / l;
            let bent = round(f64::from(j) + a * a * 2.2) as i32;
            let row = bent >> 1;
            let z = hash(seed * 7 + row * 131 + (i + row * 5 + 400) / 7 * 17);
            let light = 0.42 - a * 0.34 + q * 0.32 + (z - 0.5) * 0.75;
            let tone = match (bent & 1 == 1, light) {
                (true, v) if v > 0.72 => 3,
                (true, v) if v > 0.3 => 2,
                (true, _) => 1,
                (false, v) if v > 0.85 => 2,
                (false, v) if v > 0.4 => 1,
                (false, _) => 0,
            };
            put(f64::from(i), f64::from(-1 - j), STRAW[tone]);
            i += 1;
        }
    }
    for i in 0..n {
        let q = 0.12 + 0.86 * f64::from(i * 7 % FULL) / f64::from(FULL);
        let (j, l) = (q * high, wide(q));
        let long = half * (0.34 + hash(seed + i * 3) * 0.26);
        let x0 = (hash(seed * 3 + i * 11) * 2. - 1.) * (l - long * 0.5);
        let slope = (hash(i * 5 + seed) - 0.5) * 0.5;
        let mut s = -long / 2.;
        while s <= long / 2. {
            let (x, at) = (x0 + s, s);
            s += 1.;
            let y = j + at * slope - (x / l).powi(2) * 1.6;
            if x.abs() > l + 1. || y < 0. || y > high + 1. {
                continue;
            }
            put(
                x,
                -1. - y,
                STRAW[if at.abs() > long * 0.34 { 3 } else { 4 }],
            );
            if y > 1. {
                put(x, -y, STRAW[1]);
            }
        }
    }
    let l = wide(1.);
    let mut i = -(l.floor() as i32);
    while f64::from(i) < l {
        let (x, a) = (f64::from(i), f64::from(i) / l);
        let z = hash(seed + (i + 400) / 5 * 29);
        let y = -1. - high + round(-a * a * 1.6 - f64::from(z > 0.7));
        put(x, y, STRAW[if z > 0.34 { 4 } else { 3 }]);
        put(x, y + 1., STRAW[if z > 0.55 { 3 } else { 2 }]);
        i += 1;
    }
    let ends = if many {
        2 + round(3. * f64::from(n) / f64::from(FULL)) as i32
    } else {
        1
    };
    for i in 0..ends {
        for s in [-1, 1] {
            let z = hash(seed * 5 + i * 7 + s);
            let q = 0.45 + z * 0.5;
            let (x, long) = (wide(q), 2. + z * 3.);
            let mut e = 0.;
            while e < long {
                let y = -1. - q * high - e * (0.5 + z * 0.5);
                let tone = if e > long - 2. { 4 } else { 2 };
                put(f64::from(s) * (x + e), y, STRAW[tone]);
                e += 1.;
            }
        }
    }
}

/// The same bowl with one pixel per step: rows of straw broken by shadows, a bright rim, and one
/// short light straw per commit, so that it still fills up.
fn coarse_weave(g: &mut Grid, shape: Shape, n: i32, seed: i32) {
    let rim = shape.rim;
    let wide = |q: f64| shape.wide(q);
    let high = f64::from(rim);
    for j in 0..rim {
        let l = round(wide((f64::from(j) + 0.5) / high)) as i32;
        for i in -l..l {
            // A shadow every five steps, further along on each row.
            let gap = (i + j * 2 + seed + 400) % 5 == 0;
            let lit = i < l / 3 && (j + rim) & 1 == 0;
            let tone = if gap {
                0
            } else if lit {
                2
            } else {
                1
            };
            g.put(i, -1 - j, STRAW[tone]);
        }
    }
    for i in 0..n {
        let j = i * 7 % FULL * rim / FULL;
        let l = round(wide((f64::from(j) + 0.5) / high)) as i32;
        let long = if l > 6 { 3 } else { 2 };
        let x = -l + (hash(seed * 131 + i * i * 7 + i) * f64::from(2 * l - long + 1)) as i32;
        for s in 0..long {
            g.put(x + s, -1 - j, STRAW[if s == 0 { 4 } else { 3 }]);
        }
    }
    let l = round(wide(1.)) as i32;
    for i in -l..l {
        let z = hash(seed + (i + 400) / 3 * 29);
        g.put(i, -1 - rim, STRAW[if z > 0.3 { 4 } else { 3 }]);
    }
    // One loose end on each side; it points up.
    g.put(-l - 1, -2 - rim, STRAW[3]);
    g.put(l, -1 - rim + (seed & 1), STRAW[2]);
}

/// The far side of the rim, behind the little ones: it closes the bowl.
fn far_side(fine: Fineness, shape: Shape, seed: i32) -> Grid {
    let inside = shape.inside;
    if fine == Fineness::Half {
        let l = inside.floor() as i32 - 1;
        let mut g = frame(fine, 2 * l, 3);
        for i in -l..l {
            let end = i < 2 - l || i > l - 3;
            let z = hash(seed + ((i + 300) >> 1) * 13);
            g.put(i, -1, STRAW[usize::from(end)]);
            if !end {
                g.put(i, -2, STRAW[if z > 0.5 { 2 } else { 1 }]);
            }
        }
        return g;
    }
    let l = inside.floor() as i32 - 1;
    let mut g = frame(fine, 2 * l + 2, 7);
    for i in -l..l {
        let a = f64::from(i) / f64::from(l);
        let top = round(3.4 - 2. * (1. - a * a).sqrt()) as i32;
        let z = hash(seed + (i + 300) / 4 * 13);
        g.put(i, top - 6, STRAW[if z > 0.5 { 2 } else { 1 }]);
        for j in top + 1..7 {
            g.put(i, j - 6, STRAW[0]);
        }
    }
    g
}

/// Half of the width and half of the height of an egg, in steps.
fn egg_size(size: Size) -> (f64, f64) {
    let s = match room(size).cut {
        Cut::Large => size.u().min(1.35),
        Cut::Medium => 0.78,
        Cut::Small => 0.56,
    };
    (3.7 * s, 4.9 * s)
}

/// How many pixels high the drawing of an egg is, with its outline.
fn egg_high(fine: Fineness, size: Size) -> i32 {
    let cut = room(size).cut;
    if fine == Fineness::Half && cut != Cut::Large {
        return HALF_EGGS[cut as usize - 1].len() as i32;
    }
    let ry = egg_size(size).1 * f64::from(fine.grain());
    (ry * 2.).ceil() as i32 + if fine == Fineness::Half { 1 } else { 4 }
}

/// The eggs of the coarse grid that an ellipse does not draw well: medium, then small.
const HALF_EGGS: [Art; 2] = [
    &[
        "..ww..", ".wwwb.", "wtwwbb", "wwbbtb", "bbbbvv", ".bbvv.", "..vv..",
    ],
    &[".wb.", "wtbb", "bbtv", "bbvv", ".vv."],
];

/// Work to read: white, with specks of the colour of its agent.
pub(crate) fn egg(fine: Fineness, size: Size, coat: Ink, cracked: bool) -> Grid {
    let mut g = bare_egg(fine, size, coat, cracked);
    if g.fine() {
        g.outline(EGG_EDGE);
        return g;
    }
    // On the coarse grid only its sides: enough to tell it from a pale bird that sits against it.
    let src = g.px.clone();
    for q in 1..src.len() - 1 {
        if src[q] == CLEAR && (src[q - 1] != CLEAR || src[q + 1] != CLEAR) {
            g.px[q] = EGG_EDGE;
        }
    }
    g
}

/// The line around an egg.
const EGG_EDGE: Ink = 0x2a2036;

fn bare_egg(fine: Fineness, size: Size, coat: Ink, cracked: bool) -> Grid {
    let kf = f64::from(fine.grain());
    let r = ramp(coat);
    let cut = room(size).cut;
    if fine == Fineness::Half && cut != Cut::Large {
        return small_egg(HALF_EGGS[cut as usize - 1], &r, cracked);
    }
    let (rx, ry) = egg_size(size);
    let (rx, ry) = (rx * kf, ry * kf);
    let (w, h) = ((rx * 2.).ceil() as i32 + 4, egg_high(fine, size));
    let mut g = frame(fine, w, h);
    // The middle, from the anchor: its widest place is a little under it.
    let cx = f64::from(w) / 2. - f64::from(w >> 1);
    let cy = -1. - ry + if g.fine() { 0. } else { 1. };
    for b in 1 - h..=0 {
        for a in -(w >> 1)..w - (w >> 1) {
            let y = (f64::from(b) + 0.5 - cy) / ry;
            let taper = if y < 0. { 1. - y * y * 0.22 } else { 1. };
            let x = (f64::from(a) + 0.5 - cx) / (rx * taper);
            if x * x + y * y > 1. {
                continue;
            }
            let v = -x * 0.5 - y * 0.72;
            let c = if v > 0.5 {
                CREAM[4]
            } else if v > -0.18 {
                CREAM[3]
            } else if v > -0.55 {
                CREAM[2]
            } else {
                CREAM[1]
            };
            g.put(a, b, c);
        }
    }
    let fine_specks = [
        (-0.42, -0.28, 2),
        (0.3, -0.5, 1),
        (0.45, 0.02, 2),
        (-0.05, 0.02, 1),
        (-0.5, 0.25, 1),
        (0.12, -0.18, 1),
    ];
    let count = if size.0 >= 90 { 6 } else { 4 };
    let mut over = |a: i32, b: i32, c: Ink| {
        let q = ((g.ay + b) * g.w + g.ax + a) as usize;
        if g.px.get(q).is_some_and(|p| *p != CLEAR) {
            g.px[q] = c;
        }
    };
    if fine == Fineness::Octant {
        for (x, y, far) in &fine_specks[..count] {
            for j in -2..=2_i32 {
                for i in -2..=2_i32 {
                    if i * i + j * j <= *far {
                        let a = round(f64::from(w) / 2. + x * rx + f64::from(i)) as i32;
                        let b = round(f64::from(h - 1) + cy + y * ry + f64::from(j)) as i32;
                        let c = r[if j > 0 { 2 } else { 3 }];
                        over(a - (w >> 1), b + 1 - h, c);
                    }
                }
            }
        }
    } else {
        // One pixel each: three on a big egg, two on the others.
        for (x, y) in &[(-0.45, -0.2), (0.45, 0.1), (0.1, -0.55)][..count / 2] {
            over(
                (x * rx + cx).floor() as i32,
                (cy + y * ry).floor() as i32,
                r[3],
            );
        }
    }
    if cracked {
        for i in 1..w - 1 {
            let b = if fine == Fineness::Octant {
                let tooth = f64::from((i % 6 - 3).abs()) - 1.5;
                round(f64::from(h - 1) + cy - 1. + tooth) as i32 + 1 - h
            } else {
                cy.floor() as i32 + (i & 1)
            };
            over(i - (w >> 1), b, 0x5a4658);
        }
    }
    g
}

fn small_egg(art: Art, r: &Ramp, cracked: bool) -> Grid {
    let (w, h) = (art[0].len() as i32, art.len() as i32);
    let mut g = frame(Fineness::Half, w, h);
    for (j, row) in art.iter().enumerate() {
        for (i, ch) in row.chars().enumerate() {
            let (i, j) = (i as i32, j as i32);
            let c = match ch {
                _ if cracked && ch != '.' && j == h / 2 - (i & 1) => 0x5a4658,
                'w' => CREAM[4],
                'b' => CREAM[3],
                'v' => CREAM[2],
                't' => r[3],
                _ => continue,
            };
            g.put(i - w / 2, j - h + 1, c);
        }
    }
    g
}

/// Half of a shell: the lower one stays in the nest, the `upper` one can be set aside.
pub(crate) fn shell(fine: Fineness, size: Size, coat: Ink, upper: bool) -> Grid {
    let mut g = bare_egg(fine, size, coat, false);
    if g.fine() {
        g.outline(EGG_EDGE);
    }
    let h = egg_high(fine, size);
    let (rx, _) = egg_size(size);
    let w = (rx * 2. * f64::from(fine.grain())).ceil() as i32 + 4;
    let middle = round(f64::from(h) * 0.5) as i32 + 1 - h;
    for q in 0..g.px.len() {
        let (i, j) = (q as i32 % g.w - g.ax, q as i32 / g.w - g.ay);
        let line = if fine == Fineness::Octant {
            middle - 1 + [0, 1, 2, 3, 2, 1][((i + (w >> 1) + 600) % 6) as usize]
        } else {
            middle + ((i + 600) & 1)
        };
        let out = if upper { j > line } else { j < line };
        if out {
            g.px[q] = CLEAR;
        } else if g.px[q] != CLEAR && j == line {
            g.px[q] = if upper { CREAM[2] } else { WHITE };
        }
    }
    if upper {
        // It rests on its teeth.
        g.ay += middle + 2;
    }
    g
}

/// A nest to paint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Nest {
    /// Where its foot is, in steps: on the wood.
    pub(crate) at: (f64, f64),
    pub(crate) size: Size,
    /// The bird of this nest is of the smallest size.
    pub(crate) tiny: bool,
    pub(crate) twigs: i32,
    pub(crate) seed: i32,
    /// 1 when the tree goes to the right there, -1 to the left.
    pub(crate) dir: i32,
    /// The bird sits in it, not beside it: what it holds moves aside.
    pub(crate) sat_in: bool,
    /// From 0, nothing, to 1.
    pub(crate) grown: f64,
}

/// One drawing of a nest: two equal ones are the same pixels, so the painter can keep them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Drawing {
    /// The far side of the rim.
    Back { size: Size, twigs: i32, seed: i32 },
    /// The bowl; `grown` in hundredths, 100 once it is made.
    Front {
        size: Size,
        twigs: i32,
        seed: i32,
        grown: u8,
    },
    Little {
        plumage: Plumage,
        cut: Cut,
        coat: Ink,
        cap: bool,
        mood: Mood,
        dir: i32,
        /// Its own agent is right behind it, in the same coat.
        apart: bool,
    },
    Egg {
        size: Size,
        coat: Ink,
        cracked: bool,
    },
    /// The lower half stays; the `upper` one is what jumps away, or is set aside.
    Shell { size: Size, coat: Ink, upper: bool },
}

impl Drawing {
    /// Make it.
    pub(crate) fn paint(self, fine: Fineness) -> Grid {
        match self {
            Self::Back { size, twigs, seed } => far_side(fine, Shape::of(fine, size, twigs), seed),
            Self::Front {
                size,
                twigs,
                seed,
                grown,
            } => {
                let g = bowl(fine, size, twigs, seed);
                if grown >= 100 {
                    g
                } else {
                    rising(g, room(size).h, f64::from(grown) / 100.)
                }
            }
            Self::Little {
                plumage,
                cut,
                coat,
                cap,
                mood,
                dir,
                apart,
            } => {
                let mut g = little(fine, plumage, cut, (coat, cap), mood, dir);
                if apart {
                    dark_back(&mut g, dir);
                }
                g
            }
            Self::Egg {
                size,
                coat,
                cracked,
            } => egg(fine, size, coat, cracked),
            Self::Shell { size, coat, upper } => shell(fine, size, coat, upper),
        }
    }
}

/// A drawing, and where its anchor goes, in steps.
pub(crate) type Placed = (Drawing, f64, f64);

/// How far under the rim an egg and a shell go. On the coarse grid, a crack and two rows of a shell
/// have to stay over it.
fn depths(fine: Fineness, cut: Cut, high: f64) -> (i32, i32) {
    match (fine, cut) {
        (Fineness::Octant, _) => (round(high * 0.34) as i32, round(high * 0.16) as i32),
        (Fineness::Half, Cut::Large) => (round(high * 0.24) as i32, 1),
        (Fineness::Half, Cut::Medium) => (1, 0),
        (Fineness::Half, Cut::Small) => (0, -1),
    }
}

/// Every drawing of a nest, in the order they are painted. `held` is what is shown, already cut by
/// [`shown`]; `turned` says, for the one of this rank, whether it looks to the right.
pub(crate) fn lay(
    fine: Fineness,
    nest: &Nest,
    plumage: Plumage,
    held: &[Held],
    turned: impl Fn(usize) -> bool,
) -> Vec<Placed> {
    let k = fine.grain();
    let (size, seed) = (nest.size, nest.seed);
    let twigs = nest.twigs.clamp(0, FULL);
    let foot = (
        round(nest.at.0) as i32 * k,
        round(nest.at.1 * f64::from(k)) as i32,
    );
    let steps =
        |d: Drawing, x: i32, y: i32| (d, f64::from(x) / f64::from(k), f64::from(y) / f64::from(k));
    let front = |grown| Drawing::Front {
        size,
        twigs,
        seed,
        grown,
    };
    if nest.grown < 1. {
        let grown = (nest.grown.max(0.) * 100.) as u8;
        return vec![steps(front(grown), foot.0, foot.1)];
    }
    let shape = Shape::of(fine, size, twigs);
    let edge = foot.1 - shape.rim;
    let cut = room(size).cut;
    let below = if fine == Fineness::Octant { 3 } else { 1 };
    let mut out = vec![steps(
        Drawing::Back { size, twigs, seed },
        foot.0,
        edge + below,
    )];
    let pitch = match (fine, cut) {
        (Fineness::Octant, Cut::Large) => 11,
        (Fineness::Octant, Cut::Medium) => 8,
        (Fineness::Octant, Cut::Small) => 5,
        (Fineness::Half, Cut::Large) => 6,
        (Fineness::Half, _) => 4,
    };
    let egg_wide = round(egg_size(size).0 * 2. * f64::from(k) + 1.) as i32;
    let wide = |h: &Held| match h {
        Held::Little { .. } => pitch,
        _ => egg_wide,
    };
    let all = f64::from(held.iter().map(wide).sum::<i32>());
    let aside = if nest.sat_in {
        (shape.inside - all / 2. - f64::from(!nest.tiny)).max(0.)
    } else {
        0.
    };
    let mut from = aside - all / 2.;
    let (egg_deep, shell_deep) = depths(fine, cut, f64::from(egg_high(fine, size)));
    // In its nest, an agent is right behind its little ones. The last is painted first: the dark
    // back of one never hides the beak of the one before.
    let apart = nest.sat_in && fine == Fineness::Half;
    let mut little_ones = Vec::new();
    for (z, h) in held.iter().enumerate() {
        let w = f64::from(wide(h));
        let x = foot.0 + nest.dir * round(from + w / 2.) as i32;
        from += w;
        let into = match h {
            Held::Little { .. } if apart => &mut little_ones,
            _ => &mut out,
        };
        into.push(match *h {
            Held::Little { coat, cap, mood } => {
                let d = Drawing::Little {
                    plumage,
                    cut,
                    coat,
                    cap,
                    mood,
                    dir: match fine {
                        Fineness::Octant => i32::from(turned(z)) * 2 - 1,
                        // Without an outline, two of them face to face would be one.
                        Fineness::Half => nest.dir,
                    },
                    apart,
                };
                if fine == Fineness::Octant {
                    // On the characters: two colours are enough there.
                    let low = i32::from(mood == Mood::Failed && cut == Cut::Large);
                    steps(d, x & !1, (edge + 1).div_euclid(4) * 4 + low)
                } else {
                    steps(d, x, edge - 1)
                }
            }
            Held::Egg { coat, cracked } => {
                let d = Drawing::Egg {
                    size,
                    coat,
                    cracked,
                };
                steps(d, x, edge + egg_deep)
            }
            Held::Shell { coat } => {
                let d = Drawing::Shell {
                    size,
                    coat,
                    upper: false,
                };
                steps(d, x, edge + shell_deep)
            }
        });
    }
    out.extend(little_ones.into_iter().rev());
    out.push(steps(front(100), foot.0, foot.1));
    out
}

/// A bowl that is being made: only its lower rows.
fn rising(mut g: Grid, high: i32, grown: f64) -> Grid {
    let whole = high * g.k + if g.fine() { 12 } else { 4 };
    let hidden = round(f64::from(whole) * (1. - grown)) as i32;
    let end = (g.ay + 1 - whole + hidden).clamp(0, g.h) * g.w;
    g.px[..end as usize].fill(CLEAR);
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cream egg against a pale yellow bird would be one stain without it.
    #[test]
    fn an_egg_on_the_coarse_grid_has_dark_sides_and_its_shell_does_not() {
        for u in [45, 60, 100, 150] {
            let of = |cracked| egg(Fineness::Half, Size(u), hue::YELLOW, cracked);
            for g in [of(false), of(true)] {
                for row in g.px.chunks(g.w as usize) {
                    let on: Vec<usize> = (0..row.len()).filter(|i| row[*i] != CLEAR).collect();
                    if let (Some(a), Some(b)) = (on.first(), on.last()) {
                        assert_eq!((row[*a], row[*b]), (EGG_EDGE, EGG_EDGE), "{u}");
                    }
                }
            }
            let shell = shell(Fineness::Half, Size(u), hue::YELLOW, false);
            assert!(!shell.px.contains(&EGG_EDGE), "{u}");
        }
    }

    const SIZES: [Size; 8] = [
        Size(44),
        Size(50),
        Size(58),
        Size(62),
        Size(74),
        Size(90),
        Size(116),
        Size(150),
    ];
    const FINES: [Fineness; 2] = [Fineness::Half, Fineness::Octant];

    fn painted(g: &Grid) -> usize {
        g.px.iter().filter(|c| **c != CLEAR).count()
    }

    /// The four moods are four drawings for each plumage, at each size, on both grids.
    #[test]
    fn a_mood_is_read_from_the_drawing() {
        let moods = [Mood::Calls, Mood::Waits, Mood::Sleeps, Mood::Failed];
        for fine in FINES {
            for plumage in Plumage::ALL {
                for cut in [Cut::Large, Cut::Medium, Cut::Small] {
                    let all =
                        moods.map(|m| little(fine, plumage, cut, (hue::BLUE, false), m, 1).px);
                    for i in 0..4 {
                        for j in 0..i {
                            assert_ne!(all[i], all[j], "{fine:?} {plumage:?} {cut:?} {i} {j}");
                        }
                    }
                }
            }
        }
    }

    /// The cap is on the head only: the beak above it, and the colour below, are still there.
    #[test]
    fn a_cap_is_seen_on_a_little_one_and_leaves_its_colour() {
        let moods = [Mood::Calls, Mood::Waits, Mood::Sleeps, Mood::Failed];
        for fine in FINES {
            for plumage in Plumage::ALL {
                for (cut, mood) in [Cut::Large, Cut::Medium, Cut::Small]
                    .into_iter()
                    .flat_map(|cut| moods.map(|mood| (cut, mood)))
                {
                    let what = format!("{fine:?} {plumage:?} {cut:?} {mood:?}");
                    let one = |cap| little(fine, plumage, cut, (hue::BLUE, cap), mood, 1);
                    let (bare, capped) = (one(false), one(true));
                    let both = bare.px.iter().zip(&capped.px);
                    let moved: Vec<_> = both.filter(|(a, b)| a != b).collect();
                    let roomy = cut == Cut::Large && mood != Mood::Failed;
                    assert!(!roomy || !moved.is_empty(), "{what}");
                    assert!(moved.iter().all(|(_, b)| **b == CREAM[4]), "{what}");
                    let other = little(fine, plumage, cut, (hue::PEACH, true), mood, 1);
                    let told = mood == Mood::Failed || other.px != capped.px;
                    assert!(told, "{what}: its colour is gone");
                }
            }
        }
    }

    /// Whole characters on the fine grid, and no row that would move the others when it is turned.
    #[test]
    fn a_little_one_is_as_wide_on_each_row() {
        let fine = [&SWALLOW, &POMPON, &NIGHTINGALE];
        let coarse = [&HALF_SWALLOW, &HALF_POMPON, &HALF_NIGHTINGALE];
        for art in fine.iter().chain(&coarse).copied().flatten().flatten() {
            let wide = art[0].len();
            assert!(art.iter().all(|r| r.len() == wide), "{art:?}");
        }
        for art in fine.iter().copied().flatten().flatten() {
            assert_eq!(art[0].len() % 2, 0, "{art:?}");
        }
    }

    /// More commits: a higher bowl and more straw, never less.
    #[test]
    fn a_nest_grows_with_the_commits() {
        for fine in FINES {
            for size in SIZES {
                let (few, many) = (Shape::of(fine, size, 0), Shape::of(fine, size, FULL));
                assert!(many.rim >= few.rim, "{fine:?} {size:?}");
                assert_ne!(bowl(fine, size, 1, 3).px, bowl(fine, size, 12, 3).px);
                assert_eq!(bowl(fine, size, FULL, 3).px, bowl(fine, size, 99, 3).px);
            }
        }
    }

    /// Everything a nest holds is over its rim, inside of it, and nothing is lost on the way.
    #[test]
    fn what_a_nest_holds_shows_over_its_rim() {
        let coat = hue::PEACH;
        let mood = Mood::Failed;
        for fine in FINES {
            for size in SIZES {
                for held in [
                    vec![Held::Egg {
                        coat,
                        cracked: true,
                    }],
                    vec![Held::Shell { coat }],
                    vec![
                        Held::Little {
                            coat,
                            cap: false,
                            mood
                        };
                        4
                    ],
                ] {
                    let n = shown(size, false, &held);
                    let nest = Nest {
                        at: (40., 40.),
                        size,
                        tiny: false,
                        twigs: 9,
                        seed: 5,
                        dir: 1,
                        sat_in: false,
                        grown: 1.,
                    };
                    let all = lay(fine, &nest, Plumage::Swallow, &held[..n], |_| true);
                    assert_eq!(all.len(), n + 2);
                    let shape = Shape::of(fine, size, 9);
                    let k = f64::from(fine.grain());
                    for (d, x, y) in &all[1..=n] {
                        let g = d.paint(fine);
                        let top = (0..g.h)
                            .find(|j| (0..g.w).any(|i| g.px[(j * g.w + i) as usize] != CLEAR));
                        let top = y * k + f64::from(top.expect("a drawing") - g.ay);
                        let over = 40. * k - f64::from(shape.rim) - top;
                        assert!(over >= 2., "{fine:?} {size:?} {d:?}: {over}");
                        assert!((x - 40.).abs() * k < shape.inside, "{d:?}");
                    }
                }
            }
        }
    }

    /// A nest that is being made shows a little more at each step.
    #[test]
    fn a_nest_is_made_from_its_foot() {
        for fine in FINES {
            let part = |grown| {
                painted(
                    &Drawing::Front {
                        size: Size(100),
                        twigs: 8,
                        seed: 4,
                        grown,
                    }
                    .paint(fine),
                )
            };
            assert_eq!(part(0), 0);
            assert!(part(30) < part(60) && part(60) < part(100));
        }
    }
}
