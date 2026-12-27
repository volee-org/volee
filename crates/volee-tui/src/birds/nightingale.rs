//! The mechanical nightingale: enamelled plates, rivets, a screen for a face, a key in its back.

use super::look::{Eye, Look, Pose, Rank, Size, blank, lit, twig};
use super::paint::{
    CREAM, Ell, Fineness, GOLD, Grid, Ink, Ramp, STEEL, Tone, WHITE, mix, ramp, round,
};

const GLASS: Ink = 0x0d0b16;

// One stroke after the other, from the back to the front.
#[allow(clippy::too_many_lines)]
pub(crate) fn draw(o: &Look, fine: Fineness) -> Grid {
    let (s, u) = (o.size, o.size.u());
    let mut g = blank(s, o.dir, fine);
    let r = ramp(o.coat);
    let beat = f64::from(o.beat % 2);
    let flap = matches!(o.pose, Pose::Up | Pose::Mid | Pose::Down);
    let peck = o.pose == Pose::Peck;
    let sleep = o.pose == Pose::Sleep;
    let leg = if sleep {
        1
    } else if s.small() {
        2
    } else if s.big() {
        5
    } else {
        3
    };
    let by = -f64::from(leg) - 4.2 * u;
    let hx = 3.4 * u + if peck { 1.8 * u } else { 0. };
    let bow = if peck {
        3. * u
    } else if sleep {
        1.6 * u
    } else {
        0.
    };
    let hy = by - 5.6 * u + bow + if s.big() { -0.5 } else { 0. };
    if flap {
        let far = [r[0], r[1], r[1], r[2], r[2]];
        plates(&mut g, 2. * u, by - 1.5 * u, u, o.pose, &far, true);
    }
    // The tail: three slats.
    for (k, c) in [STEEL[3], r[2], STEEL[1]].into_iter().enumerate() {
        let k = k as f64;
        let a = by - 2.6 * u + k * 1.9 * u - if peck { 2. * u } else { 0. };
        let x = -5. * u;
        g.poly(
            &[
                (x, a + u),
                (x - (6.6 - k * 1.3) * u, a - (2.4 - k) * u),
                (x - (6.9 - k * 1.3) * u, a + 1.5 * u - (2.4 - k) * u),
                (x, a + 2.7 * u),
            ],
            |_, _| c,
        );
    }
    if !(flap && o.air) {
        legs(&mut g, u, leg);
    }
    key(&mut g, o, by);
    // The body: an enamelled shell over a steel belly, a seam, rivets.
    let shell = Ell {
        power: 2.6,
        part: 1,
        ..Ell::default()
    };
    g.ell(-0.6 * u, by, 6.2 * u, 4.6 * u, Tone::Lit(r), shell);
    let belly = Ell {
        only: &[1],
        part: 2,
        bias: 0.1,
        ..Ell::default()
    };
    g.ell(
        1.6 * u,
        by + 1.9 * u,
        4.7 * u,
        3. * u,
        Tone::Lit(STEEL),
        belly,
    );
    if !s.small() {
        g.dot(-4.8 * u, by + 1.6 * u, r[4]);
        g.dot(4. * u, by + 2. * u, STEEL[1]);
        g.dot(0.2 * u, by + 3. * u, STEEL[1]);
        let (dx, dy) = (round(2.4 * u), round(by + 0.4 * u));
        let dial: &[&str] = if s.big() {
            &[".gg.", "gkkg", "gkkg", ".gg."]
        } else {
            &["gg", "gg"]
        };
        g.stamp(dx, dy, dial, &[('g', GOLD[3]), ('k', o.lamp)]);
        if !s.big() {
            g.dot(dx + beat, dy + 1., GOLD[1]);
        }
    }
    if flap {
        plates(&mut g, -1.4 * u, by - 1.6 * u, u, o.pose, &r, false);
    } else {
        rest(&mut g, -u, by - u, u, &r);
    }
    neck(&mut g, o, hx, by, peck, beat);
    let (bx, bly) = (hx + 4.6 * u, hy + 0.8 * u);
    let beak = [
        (bx - 1., bly - 1.6 * u),
        (bx + 3.4 * u, bly + 0.4 * u),
        (bx - 1., bly + 1.9 * u),
    ];
    g.poly(&beak, |_, y| GOLD[if y < bly { 3 } else { 2 }]);
    let casing = Ell {
        power: 3.2,
        bias: 0.1,
        ..Ell::default()
    };
    g.ell(hx, hy, 5. * u, 4.1 * u, Tone::Lit(r), casing);
    if o.cap {
        g.cap((hx, hy), (5. * u, 4.1 * u), hy - 2.2 * u, CREAM[2]);
    }
    let screen = Ell {
        power: 4.,
        ..Ell::default()
    };
    g.ell(
        hx + 0.9 * u,
        hy + 0.35 * u,
        3.7 * u,
        2.5 * u,
        Tone::Flat(GLASS),
        screen,
    );
    for x in [hx - 1.1 * u, hx + 2.1 * u] {
        lit_eye(&mut g, x.floor(), round(hy - 0.8 * u), s, o.eye, o.lamp);
    }
    let top = round(hy - 4.1 * u);
    crown(&mut g, o, hx, top);
    if o.twig {
        twig(&mut g, bx + 2. * u, bly + 1., s);
    }
    if o.ruffled {
        loose_springs(&mut g, s, hx, by, top);
    }
    g.outline(r[0]);
    g.beak = (bx + 2. * u, bly);
    g.top = top;
    g
}

/// Legs with a knee and a clamp.
fn legs(g: &mut Grid, u: f64, leg: i32) {
    for x in [round(-2.6 * u), round(1.2 * u)] {
        for k in 1..=leg {
            let knee = leg > 2 && k == (leg + 1) / 2 + 1;
            g.dot(
                x - f64::from(knee),
                -f64::from(k),
                STEEL[if k == 1 { 3 } else { 2 }],
            );
        }
        g.dot(x + 1., -1., STEEL[3]);
        g.dot(x - 1., -1., STEEL[1]);
    }
}

/// The key of its back: it turns while the bird works.
fn key(g: &mut Grid, o: &Look, by: f64) {
    let (s, u) = (o.size, o.size.u());
    let (x, y) = (round(-5. * u), round(by - 4. * u));
    g.line(x + 1., y + 1., x - 1., y - 1., |_| GOLD[2]);
    if o.rank == Rank::Chick {
        return;
    }
    let map = [
        ('h', GOLD[4]),
        ('g', GOLD[3]),
        ('o', GOLD[2]),
        ('d', GOLD[1]),
    ];
    let (half, quarter) = (o.beat % 2, o.beat % 4);
    if s.tiny() {
        let rows: &[&str] = if half == 0 {
            &["gg", "go"]
        } else {
            &[".g", ".o"]
        };
        g.stamp(x - 2., y - 2., rows, &map);
    } else if s.small() {
        let rows: &[&str] = if half == 0 {
            &["gg.", "g.o", ".oo"]
        } else {
            &[".g.", ".g.", ".o."]
        };
        g.stamp(x - 3., y - 4., rows, &map);
    } else if s.big() {
        let rows: &[&str] = match quarter {
            0 => &[
                ".hgg...", "hg.go..", "gg..ggo", ".gggg.o", "..og..o", "..ooood",
            ],
            2 => &[
                "..h....", "..g....", "...g...", "...g...", "....o..", "....o..",
            ],
            _ => &[
                "..hg...", "..gg...", "..gg...", "...go..", "...go..", "...oo..",
            ],
        };
        g.stamp(x - 6., y - 7., rows, &map);
    } else {
        let rows: &[&str] = match quarter {
            0 => &["hgg..", "g.go.", "ggo.o", ".o..o", "..ood"],
            2 => &[".h...", ".g...", "..g..", "..o..", "...o."],
            _ => &[".hg..", ".gg..", "..go.", "..go.", "..oo."],
        };
        g.stamp(x - 4., y - 5., rows, &map);
    }
}

fn neck(g: &mut Grid, o: &Look, hx: f64, by: f64, peck: bool, beat: f64) {
    let u = o.size.u();
    let bow = if peck { 1.4 * u } else { 0. };
    let Some(c) = o.scarf else {
        let y = by - 3.4 * u + bow;
        g.ell(
            hx - 0.6 * u,
            y,
            2.3 * u,
            1.3 * u,
            Tone::Lit(STEEL),
            lit(-0.3),
        );
        return;
    };
    let k = ramp(c);
    let (nx, ny) = (hx - 0.4 * u, by - 2.5 * u + bow);
    g.poly(
        &[
            (nx - 4. * u, ny),
            (nx - 9.4 * u, ny - 1.2 * u + beat),
            (nx - 9. * u, ny + 1.6 * u + beat),
            (nx - 4. * u, ny + 2.2 * u),
        ],
        |x, _| k[if x < nx - 7.6 * u { 2 } else { 3 }],
    );
    let knot = Ell {
        power: 3.,
        bias: 0.15,
        ..Ell::default()
    };
    g.ell(nx, ny, 5. * u, 1.9 * u, Tone::Lit(k), knot);
}

fn lit_eye(g: &mut Grid, x: f64, y: f64, s: Size, eye: Eye, lamp: Ink) {
    let map = [
        ('e', lamp),
        ('h', mix(lamp, WHITE, 0.65)),
        ('k', mix(lamp, GLASS, 0.55)),
    ];
    if s.big() {
        let rows: &[&str] = match eye {
            Eye::Open => &["hee", "hee", "eee", "kkk"],
            Eye::Closed => &["...", "...", "eee", "kkk"],
            Eye::Happy => &[".e.", "eee", "e.e"],
            Eye::Wide => &["hee", "hee", "eee", "eee"],
            Eye::Cross => &["e.e", ".e.", "e.e"],
        };
        g.stamp(x, y - 1., rows, &map);
    } else if s.small() {
        let rows: &[&str] = match eye {
            Eye::Open => &["h", "e"],
            Eye::Closed => &[".", "e"],
            Eye::Happy => &["e", "."],
            Eye::Wide => &["h", "h"],
            Eye::Cross => &["e", "k"],
        };
        g.stamp(x + 0.5, y, rows, &map);
    } else {
        let rows: &[&str] = match eye {
            Eye::Open => &["he", "ee", "kk"],
            Eye::Closed => &["..", "ee", "kk"],
            Eye::Happy => &["ee", "ke"],
            Eye::Wide => &["he", "he", "ee"],
            Eye::Cross => &["e.", ".e", "e."],
        };
        g.stamp(x, y, rows, &map);
    }
}

/// Three gold blades for a lead, an antenna for the others.
fn crown(g: &mut Grid, o: &Look, hx: f64, top: f64) {
    let u = o.size.u();
    if o.rank == Rank::Lead {
        for (i, (a, x, y)) in [(-2.6, -5.8, -2.2), (-0.6, -3.2, -5.), (1.6, 0.6, -6.4)]
            .into_iter()
            .enumerate()
        {
            g.poly(
                &[
                    (hx + (a - 1.1) * u, top + 1.),
                    (hx + x * u - 0.5, top + y * u * 0.72),
                    (hx + (a + 1.1) * u, top + 1.),
                ],
                |_, _| GOLD[if i == 0 { 2 } else { 3 }],
            );
        }
        g.dot(hx + 0.4 * u, top - 4.6 * u, o.lamp);
        return;
    }
    let (x, n) = (round(hx - 1.4 * u), if o.size.small() { 1 } else { 2 });
    for k in 1..=n {
        g.dot(x, top - f64::from(k), STEEL[2]);
    }
    let y = top - f64::from(n);
    if o.size.small() {
        g.dot(x, y - 1., o.lamp);
    } else {
        let map = [('h', mix(o.lamp, WHITE, 0.6)), ('l', o.lamp)];
        g.stamp(x - 1., y - 2., &["hl", "ll"], &map);
    }
}

fn loose_springs(g: &mut Grid, s: Size, hx: f64, by: f64, top: f64) {
    let u = s.u();
    let mut spring = |x: f64, y: f64, n: i32, side: f64| {
        for k in 0..n {
            let (kf, lean) = (f64::from(k), side * f64::from(k >> 1));
            let (edge, c) = if k % 2 == 1 {
                (1., STEEL[4])
            } else {
                (-1., STEEL[2])
            };
            g.dot(x + lean + edge, y - kf, c);
            g.dot(x + lean, y - kf, STEEL[3]);
        }
    };
    spring(-u, by - 5. * u, round(5. * u) as i32, -1.);
    if !s.small() {
        spring(hx + 1.5 * u, top - 1., round(4. * u) as i32, 1.);
    }
    g.line(-6. * u, by + 2. * u, -9. * u, by + 5. * u, |_| STEEL[3]);
}

/// The folded wing: three plates on a rivet.
fn rest(g: &mut Grid, x: f64, y: f64, u: f64, r: &Ramp) {
    for (dy, long, tone) in [(0., 6.2, 3), (1.7, 5.1, 2), (3.3, 3.6, 1)] {
        g.poly(
            &[
                (x + 1.6 * u, y + dy * u - 0.7 * u),
                (x + 1.6 * u, y + dy * u + 1.2 * u),
                (x - long * u + 1., y + dy * u + 1.6 * u),
                (x - long * u, y + dy * u),
            ],
            |_, _| r[tone],
        );
    }
    g.dot(x + u, y, GOLD[3]);
}

/// The open wing: three blades.
fn plates(g: &mut Grid, x: f64, y: f64, u: f64, pose: Pose, r: &Ramp, far: bool) {
    let side = if far { -1. } else { 1. };
    let dir = match pose {
        Pose::Up => -1.,
        Pose::Down => 1.,
        _ => 0.,
    };
    let thick = u.max(0.8);
    for (i, (dx, long)) in [(3.2, 9.), (5.6, 8.2), (7.6, 6.)].into_iter().enumerate() {
        let n = i as f64;
        let root = x - side * (n * 1.9 - 1.) * u;
        let tip = if pose == Pose::Mid {
            (x - side * (6. + 3. * (2. - n)) * u, y + (n * 1.7 - 1.) * u)
        } else {
            (x - side * dx * u * 1.05, y + dir * long * u)
        };
        g.brush(
            &[(root * 0.4 + x * 0.6, y), tip],
            2.9 * thick,
            2.1 * thick,
            |t, _| {
                r[if t > 0.8 {
                    4
                } else if i % 2 == 1 {
                    2
                } else {
                    3
                }]
            },
        );
    }
    if !far {
        g.dot(x, y, GOLD[3]);
    }
}
