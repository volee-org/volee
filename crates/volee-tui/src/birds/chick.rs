//! Chicks: what an agent launched, near its bird.

use super::look::{Eye, Look, Plumage, Pose, blank, lit};
use super::paint::{
    CREAM, DARK, Ell, Fineness, GOLD, Grid, STEEL, Tone, WHITE, deep_ramp, mix, ramp,
};
use super::swallow;

pub(crate) fn draw(plumage: Plumage, o: &Look, fine: Fineness) -> Grid {
    if o.size.0 < 100 {
        smallest(plumage, o, fine)
    } else {
        round_one(plumage, o, fine)
    }
}

/// Six steps wide, for a crowded or a small screen.
fn smallest(plumage: Plumage, o: &Look, fine: Fineness) -> Grid {
    let mut g = Grid::new(fine, 12, 12, 6, 9, o.dir);
    let r = if plumage == Plumage::Swallow {
        deep_ramp(o.coat)
    } else {
        ramp(o.coat)
    };
    let asleep = o.pose == Pose::Sleep || o.eye == Eye::Closed;
    if plumage == Plumage::Nightingale {
        g.stamp(
            -3.,
            -6.,
            &[".hhcc.", "hnnnnc", "cenneg", ".ssss.", ".f..f."],
            &[
                ('h', r[4]),
                ('c', r[3]),
                ('s', r[2]),
                ('n', 0x0d0b16),
                ('e', if asleep { 0x3b3f66 } else { o.lamp }),
                ('g', GOLD[3]),
                ('f', STEEL[2]),
            ],
        );
    } else {
        let face = if plumage == Plumage::Swallow {
            "scccwk"
        } else {
            "scwkwk"
        };
        g.stamp(
            -3.,
            -6.,
            &[".hhcc.", "hcwwww", face, "sswwyw", ".f..f."],
            &[
                ('h', r[4]),
                ('c', r[3]),
                ('s', r[2]),
                ('w', CREAM[3]),
                ('k', if asleep { CREAM[1] } else { DARK }),
                ('y', GOLD[3]),
                ('f', GOLD[2]),
            ],
        );
    }
    g.outline(r[0]);
    g.beak = (3., -3.);
    g.top = -7.;
    g
}

fn round_one(plumage: Plumage, o: &Look, fine: Fineness) -> Grid {
    let mut g = blank(o.size, o.dir, fine);
    let r = ramp(mix(o.coat, 0xfff0c8, 0.35));
    let asleep = o.pose == Pose::Sleep;
    let closed = asleep || o.eye == Eye::Closed;
    let calling = o.beat % 4 == 1 && !asleep;
    if plumage == Plumage::Nightingale {
        let case = Ell {
            power: 2.8,
            ..Ell::default()
        };
        g.ell(-0.2, -4.6, 4.2, 3.7, Tone::Lit(ramp(o.coat)), case);
        g.ell(
            0.8,
            -5.,
            2.9,
            2.,
            Tone::Flat(0x0d0b16),
            Ell {
                power: 4.,
                ..Ell::default()
            },
        );
        let e = o.lamp;
        if closed {
            g.stamp(-1., -5., &["ee.ee"], &[('e', e)]);
        } else {
            g.stamp(
                -1.,
                -6.,
                &["h..h", "e..e"],
                &[('e', e), ('h', mix(e, WHITE, 0.6))],
            );
        }
        g.dot(4., -5., GOLD[3]);
        g.dot(4., -4., GOLD[2]);
        g.dot(-1., -9., STEEL[3]);
        g.dot(-1., -10., e);
        if !o.air {
            g.dot(-2., -1., STEEL[2]);
            g.dot(1., -1., STEEL[2]);
        }
        let turn = f64::from(o.beat % 2);
        g.dot(-5., -4. - turn, GOLD[3]);
        g.dot(-5., -5. + turn * 2., GOLD[2]);
    } else {
        let swallow = plumage == Plumage::Swallow;
        let b = if swallow { deep_ramp(o.coat) } else { r };
        g.ell(0., -4.4, 4.1, 3.6, Tone::Lit(b), lit(0.));
        g.ell(1.3, -3.4, 2.9, 2.6, Tone::Lit(CREAM), lit(0.1));
        if swallow {
            g.dot(-5., -3., b[2]);
            g.dot(-6., -2., b[1]);
            g.dot(-5., -2., b[1]);
            g.ell(1.2, -6., 2.6, 1.8, Tone::Lit(b), lit(0.3));
        }
        if !o.air {
            g.dot(-1., -1., GOLD[2]);
            g.dot(1., -1., GOLD[2]);
        }
        let ink = [('k', DARK), ('w', WHITE)];
        if closed {
            g.stamp(0., -5., &[if swallow { "kk" } else { "k.kk" }], &ink);
        } else if swallow && g.fine() {
            swallow::fine_eye(&mut g, 2., -4.9, o.size, Eye::Open);
        } else if swallow {
            g.stamp(1., -6., &["wk", "kk"], &ink);
        } else {
            g.stamp(-1., -6., &["w", "k"], &ink);
            g.stamp(3., -6., &["w", "k"], &ink);
            g.dot(-1., -5., DARK);
        }
        if swallow {
            g.dot(4., if calling { -6. } else { -5. }, GOLD[3]);
            g.dot(4., -4., GOLD[2]);
        } else {
            g.dot(1., -4., GOLD[3]);
            if calling {
                g.dot(1., -3., 0xd86a72);
            }
        }
        g.dot(-1., -8., b[3]);
        g.dot(-2., -9., b[4]);
        if o.air || o.pose == Pose::Up {
            g.dot(-5., -6., b[3]);
            g.dot(-6., -7., b[4]);
            g.dot(-4., -5., b[2]);
        }
    }
    g.outline(r[0]);
    g.beak = (4., -4.);
    g.top = -9.;
    g
}
