//! Pompon: a ball of feathers, two round eyes, an antenna with a lamp.

use super::look::{Eye, Look, Pose, Rank, Size, blank, twig};
use super::paint::{
    CREAM, DARK, Ell, Fineness, GOLD, Grid, Ramp, Tone, WHITE, hue, mix, ramp, round,
};

// One stroke after the other, from the back to the front.
#[allow(clippy::too_many_lines)]
pub(crate) fn draw(o: &Look, fine: Fineness) -> Grid {
    let (s, u) = (o.size, o.size.u());
    let mut g = blank(s, o.dir, fine);
    let r = ramp(o.coat);
    let beat = f64::from(o.beat % 2);
    let flap = matches!(o.pose, Pose::Up | Pose::Mid | Pose::Down);
    let air = flap && o.air || o.pose == Pose::Mid;
    let peck = o.pose == Pose::Peck;
    let sleep = o.pose == Pose::Sleep;
    let leg = if s.small() {
        1
    } else if s.big() {
        3
    } else {
        2
    };
    let ry = 6.7 * u * if sleep { 0.9 } else { 1. };
    let rx = 7.5 * u * if sleep { 1.05 } else { 1. };
    let cy = -f64::from(if sleep { 1 } else { leg }) - ry + 0.6;
    let fx = if peck { 1.3 * u } else { 0. };
    let fy = if peck {
        2.1 * u
    } else if sleep {
        1.1 * u
    } else {
        0.
    };
    // The tail, cocked like a wren's.
    let ty = if peck { -2.2 * u } else { 0. };
    g.poly(
        &[
            (-5. * u, cy - 0.5 * u),
            (-10.6 * u, cy - 4.4 * u + ty),
            (-12.4 * u, cy - 1.6 * u + ty),
            (-5.5 * u, cy + 4. * u),
        ],
        |x, y| {
            r[if y < cy - 1.8 * u + ty - x * 0.1 - u {
                2
            } else {
                1
            }]
        },
    );
    if flap {
        let (x, y, turn) = match o.pose {
            Pose::Up => (7.6 * u, cy - 5.4 * u, 0.62),
            Pose::Mid => (9. * u, cy - u, 1.45),
            _ => (8. * u, cy + 2.6 * u, 2.3),
        };
        let far = Tone::Lit([r[0], r[1], r[1], r[2], r[2]]);
        g.ell(
            x,
            y,
            2.5 * u,
            5.2 * u,
            far,
            Ell {
                turn,
                ..Ell::default()
            },
        );
    }
    legs(&mut g, o, leg, cy + ry, sleep, air);
    // The body: one ball, slightly heavier at the bottom.
    let body = Tone::Lit(r);
    g.ell(
        0.,
        cy,
        rx,
        ry,
        body,
        Ell {
            part: 1,
            ..Ell::default()
        },
    );
    let low = Ell {
        part: 1,
        bias: -0.22,
        ..Ell::default()
    };
    g.ell(0., cy + 1.6 * u, rx * 1.03, ry - 1.6 * u, body, low);
    // The face and the belly, cream.
    let face = Ell {
        only: &[1],
        part: 2,
        bias: 0.16,
        ..Ell::default()
    };
    g.ell(
        2.4 * u + fx,
        cy + 0.9 * u + fy * 0.7,
        6. * u,
        5.7 * u,
        Tone::Lit(CREAM),
        face,
    );
    if !s.small() {
        let brow = Ell {
            only: &[2],
            ..Ell::default()
        };
        let y = cy - 5.2 * u + fy * 0.7;
        g.ell(2.7 * u + fx, y, 1.3 * u, 2.6 * u, Tone::Flat(r[3]), brow);
    }
    if o.cap {
        // Its face is as pale: a line of its coat parts them.
        g.cap((0., cy), (rx, ry), cy - 2.2 * u + fy, r[1]);
    }
    if let Some(c) = o.scarf {
        let k = ramp(c);
        let sag = move |x: f64| -0.045 / u * (x - 1.5 * u).powi(2);
        g.fill(
            |x, y| {
                let m = cy + 3. * u + fy * 0.5 + sag(x);
                ((y - m).abs() <= 1.15 * (u * 0.95).max(1.)).then_some(())
            },
            |x, y, ()| {
                k[if y < cy + 2.6 * u + fy * 0.5 + sag(x) {
                    4
                } else {
                    3
                }]
            },
            &[1, 2],
            0,
        );
        let (sx, sy) = (-6.4 * u, cy + 1.4 * u);
        g.poly(
            &[
                (sx + 1., sy - 1.),
                (sx - 4.6 * u, sy - 0.5 * u + beat),
                (sx - 4.4 * u, sy + 2.6 * u + beat),
                (sx + 1., sy + 1.8 * u),
            ],
            |x, _| k[if x < sx - 3. * u { 2 } else { 3 }],
        );
    }
    near_wing(&mut g, o, &r, cy, flap);
    let eyes = [0.1 * u + fx - 0.4, 5. * u + fx - 0.4];
    let ey = cy - 1.7 * u + fy;
    let (bx, bb) = (2.2 * u + fx, cy + 0.5 * u + fy);
    face_eyes(&mut g, eyes, ey, s, o.eye);
    beak_and_cheeks(&mut g, s, eyes, ey, bx, bb);
    if o.twig {
        twig(&mut g, bx + 1., bb + 2., s);
    }
    let top = round(cy - ry + if peck { 1. } else { 0. });
    match o.rank {
        Rank::Lead => crest(&mut g, u, top, &r, sleep),
        Rank::Chick => {}
        _ => antenna(&mut g, o, top, if peck { 2. } else { 0. }, &r),
    }
    if !sleep && o.ruffled {
        g.ruffle(&r, 0., cy, u, o.beat);
    }
    g.outline(r[0]);
    g.beak = (bx + 2., bb);
    g.top = top;
    g
}

fn legs(g: &mut Grid, o: &Look, leg: i32, bottom: f64, sleep: bool, air: bool) {
    let u = o.size.u();
    if !sleep && !air {
        for x in [round(-2.4 * u), round(1.6 * u)] {
            for k in 1..=leg {
                g.dot(x, -f64::from(k), GOLD[2]);
            }
            g.dot(x + 1., -1., GOLD[2]);
            if !o.size.small() {
                g.dot(x - 1., -1., GOLD[1]);
            }
        }
    }
    if air {
        g.dot(-2.4 * u, bottom, GOLD[2]);
        g.dot(0., bottom, GOLD[2]);
    }
}

fn near_wing(g: &mut Grid, o: &Look, r: &Ramp, cy: f64, flap: bool) {
    let u = o.size.u();
    if flap {
        let (x, y, turn) = match o.pose {
            Pose::Up => (-7.4 * u, cy - 5.6 * u, -0.55),
            Pose::Mid => (-8.6 * u, cy - 0.6 * u, -1.4),
            _ => (-7.4 * u, cy + 3.2 * u, -2.35),
        };
        let o = Ell {
            turn,
            bias: 0.15,
            ..Ell::default()
        };
        g.ell(x, y, 2.9 * u, 5.8 * u, Tone::Lit(*r), o);
        return;
    }
    let wy = cy + 1.2 * u;
    let folded = Tone::Lit([r[0], r[1], r[1], r[2], r[3]]);
    let e = Ell {
        turn: 0.28,
        bias: 0.1,
        ..Ell::default()
    };
    g.ell(-3.9 * u, wy, 3.1 * u, 4.1 * u, folded, e);
    if !o.size.small() {
        g.dot(-4.6 * u, wy + 1.5 * u, r[1]);
        g.dot(-3.2 * u, wy + 2.2 * u, r[1]);
        g.dot(-5.6 * u, wy + 0.4 * u, r[1]);
    }
}

fn beak_and_cheeks(g: &mut Grid, s: Size, eyes: [f64; 2], ey: f64, bx: f64, bb: f64) {
    let gold = [('y', GOLD[3]), ('o', GOLD[2])];
    if s.big() {
        g.stamp(bx, bb, &["yyyy", ".oo.", ".o.."], &gold);
    } else if s.small() {
        g.stamp(bx + 0.4, bb, &["y", "o"], &gold);
    } else if s.0 > 110 {
        g.stamp(bx, bb, &["yyy", ".o."], &gold);
    } else {
        g.stamp(bx, bb, &["yy", ".o"], &gold);
    }
    if !s.small() {
        let pink = 0xf2a7b5;
        let y = ey + if s.big() { 5. } else { 3. };
        g.dot(eyes[0] - 1., y, pink);
        g.dot(eyes[0], y, pink);
        g.dot(eyes[1] + 1., y, pink);
        if s.big() {
            g.dot(eyes[1] + 2., y, pink);
        }
    }
}

fn crest(g: &mut Grid, u: f64, top: f64, r: &Ramp, sleep: bool) {
    let y = ramp(hue::YELLOW);
    let feathers = [
        (-3.2, -3.4, -6.4, -3.8),
        (-1.2, -5.2, -3.2, -7.),
        (1.2, -4.8, 1.2, -7.6),
    ];
    for (i, (a, b, c, d)) in feathers.into_iter().enumerate() {
        let tip = top + d * u * 0.75 + if sleep { 2. } else { 0. };
        g.brush(
            &[
                ((i as f64 - 1.) * 1.5 * u, top + 2.),
                (a * u, top + b * u * 0.6),
                (c * u, tip),
            ],
            2.6,
            1.6,
            |t, _| {
                if t > 0.62 {
                    y[3]
                } else {
                    r[if t > 0.3 { 3 } else { 2 }]
                }
            },
        );
    }
}

fn antenna(g: &mut Grid, o: &Look, top: f64, lean: f64, r: &Ramp) {
    let n = if o.size.small() { 2. } else { 3. };
    g.line(lean, top, lean - 1., top - n, |_| r[2]);
    if o.size.tiny() {
        g.dot(lean - 1., top - 1., o.lamp);
        g.dot(lean - 1., top - 2., super::paint::CLEAR);
    } else if o.size.small() {
        g.dot(lean - 1., top - n - 1., o.lamp);
    } else {
        let map = [('h', mix(o.lamp, WHITE, 0.6)), ('l', o.lamp)];
        g.stamp(lean - 2., top - n - 2., &["hl", "ll"], &map);
    }
}

/// Two round eyes with a catch light.
fn face_eyes(g: &mut Grid, eyes: [f64; 2], y: f64, s: Size, eye: Eye) {
    if s.tiny() {
        for x in [eyes[0], round(eyes[0]) + 3.] {
            if matches!(eye, Eye::Open | Eye::Wide) {
                g.dot(x, y, DARK);
            }
            g.dot(x, y + 1., DARK);
        }
        return;
    }
    let map = [
        ('k', DARK),
        ('w', WHITE),
        ('v', if s.small() { 0xa79bd6 } else { 0x5b4a8a }),
    ];
    let (dx, dy, rows): (f64, f64, &[&str]) = match (eye, s.big(), s.small()) {
        (Eye::Closed, true, _) => (-1., 2., &["k...k", ".kkk."]),
        (Eye::Closed | Eye::Happy, _, true) => (0., 1., &["kk"]),
        (Eye::Closed, ..) => (-0.5, 1., &["k.k", ".k."]),
        (Eye::Happy, true, _) => (-1., 1., &[".kkk.", "k...k"]),
        (Eye::Happy, ..) => (-0.5, 0., &[".k.", "k.k"]),
        (Eye::Cross, true, _) => (-1., 0., &["k..k", ".kk.", ".kk.", "k..k"]),
        (Eye::Cross, _, true) => (0., 0., &["kk", "kk"]),
        (Eye::Cross, ..) => (-0.5, 0., &["k.k", ".k.", "k.k"]),
        (Eye::Wide, true, _) => (
            -1.,
            -1.,
            &[".kkk.", "kwwkk", "kwwkk", "kkkkk", "kkkvk", ".kkk."],
        ),
        (Eye::Open, true, _) => (-1., 0., &[".kkk.", "kwwkk", "kwkkk", "kkkvk", ".kkk."]),
        (Eye::Wide, _, true) => (0., 0., &["vk", "kk", "kk"]),
        (Eye::Open, _, true) => (0., 0., &["vk", "kk"]),
        (Eye::Wide, ..) => (-0.5, -1., &[".k.", "kwk", "kwk", "kkk", ".k."]),
        (Eye::Open, ..) => (-0.5, 0., &[".k.", "kwk", "kkk", ".k."]),
    };
    for x in eyes {
        g.stamp(x + dx, y + dy, rows, &map);
    }
}
