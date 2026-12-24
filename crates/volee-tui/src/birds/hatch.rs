//! What comes out of an egg once the work is in its base: a hatchling that keeps half of its shell
//! on its head. A launched chick never has one, so the two are told apart without a colour.

use super::look::Size;
use super::paint::{CREAM, DARK, Fineness, Grid, Ink, WHITE, ramp};

/// One pixel for each step: enlarged on the fine grid.
const LARGE: &[&str] = &[
    "...www...",
    "..wwwwv..",
    ".wwwwwvv.",
    ".wcwcwcv.",
    ".hccWkcc.",
    "hhcckkkoo",
    "hccckkkoo",
    "hhccccoo.",
    "hhcccccc.",
    "hccccccc.",
    "hccccccc.",
    ".scccccs.",
];
/// Made for the fine grid, for a window with little room.
const SMALL: &[&str] = &[
    "....www.....",
    "..wwwwwww...",
    ".wwwwwwwvv..",
    ".wcwwcwwcv..",
    ".hccccWkkc..",
    ".hccccckkcoo",
    ".hccccckkooo",
    "hhcccccccoo.",
    "hhccccccccc.",
    "hccccccccc..",
    "hccccccccc..",
    "hccccccccc..",
    ".sccccccs...",
];
/// The same on the coarse grid.
const COARSE: &[&str] = &[
    ".www.", "wwwwv", "wcwcv", "hcckoo", "hccoo", "hcccc", "scccs",
];

pub(crate) fn draw(fine: Fineness, size: Size, coat: Ink, dir: i32) -> Grid {
    let mut g = Grid::new(fine, 16, 17, 8, 14, dir);
    let r = ramp(coat);
    let map = [
        ('w', CREAM[4]),
        ('v', CREAM[2]),
        ('h', r[4]),
        ('c', r[3]),
        ('s', r[2]),
        ('k', DARK),
        ('W', WHITE),
        ('o', 0x00fa_9a4b),
    ];
    if !size.small() {
        g.stamp(-4., -12., LARGE, &map);
    } else if g.fine() {
        g.punch(0., -4., SMALL, &map);
    } else {
        g.stamp(-2., -7., COARSE, &map);
    }
    g.outline(r[0]);
    g
}
