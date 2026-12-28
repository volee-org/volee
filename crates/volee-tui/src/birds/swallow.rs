//! The swallow: a scythe wing, a forked tail, a lamp on its throat and a ring on its leg.

use super::look::{Eye, LAMP_AWAKE, LAMP_FLYING, Look, Pose, Rank, Size, blank, lit, twig};
use super::paint::{
    CREAM, DARK, Ell, Fineness, GOLD, Grid, Ink, Ramp, Tone, WHITE, deep_ramp, hue, mix, ramp,
    round,
};

type P = (f64, f64);

pub(crate) fn draw(o: &Look, fine: Fineness) -> Grid {
    if o.air {
        flying(o, fine)
    } else {
        perched(o, fine)
    }
}

#[allow(clippy::too_many_lines)] // One stroke after the other, as below.
fn flying(o: &Look, fine: Fineness) -> Grid {
    let (s, u) = (o.size, o.size.u());
    let mut g = blank(s, o.dir, fine);
    let (r, d) = (ramp(o.coat), deep_ramp(o.coat));
    let beat = f64::from(o.beat % 2);
    let y0 = -7. * u;
    // The forked tail.
    let up = [
        (-5. * u, y0 + 0.4 * u),
        (-10. * u, y0 - 0.6 * u),
        (-17. * u, y0 - 3.2 * u),
    ];
    g.brush(&up, 2.6 * u, 1., |_, _| d[3]);
    let low = [
        (-5. * u, y0 + 0.8 * u),
        (-10. * u, y0 + 1.6 * u),
        (-16. * u, y0 + 2.6 * u),
    ];
    g.brush(&low, 2.6 * u, 1., |_, _| d[2]);
    if g.fine() {
        g.hair((-6. * u, y0 + 0.5 * u), (-15. * u, y0 - 2.4 * u), d[1], &[]);
        g.hair((-6. * u, y0 + 1.1 * u), (-14. * u, y0 + 2.2 * u), d[1], &[]);
        for (a, b) in [(-10., -0.7), (-11., -1.), (-10., 1.5), (-11., 1.8)] {
            g.pixel_on(a * u, y0 + b * u, CREAM[3], &[]);
        }
    }
    wing(
        &mut g,
        o.pose,
        u,
        y0,
        &[d[0], d[0], d[1], d[1], d[1]],
        d[1],
        true,
    );
    let belly = Ell {
        part: 2,
        bias: 0.1,
        ..Ell::default()
    };
    g.ell(0., y0, 7. * u, 2.9 * u, Tone::Lit(CREAM), belly);
    let back = |bias| Ell {
        part: 1,
        bias,
        ..Ell::default()
    };
    g.ell(-0.4 * u, y0 - u, 7.2 * u, 2.5 * u, Tone::Lit(d), back(0.2));
    g.ell(
        6.2 * u,
        y0 - 0.9 * u,
        3. * u,
        2.7 * u,
        Tone::Lit(d),
        back(0.25),
    );
    g.ell(
        6.9 * u,
        y0 + 0.9 * u,
        2. * u,
        1.3 * u,
        Tone::Lit(r),
        lit(0.2),
    );
    g.plumage(&d, Some(5. * u));
    wing(&mut g, o.pose, u, y0, &d, r[4], false);
    g.dot(9. * u, y0 - 0.8 * u, DARK);
    g.dot(9. * u + 1., y0 - 0.5 * u, GOLD[2]);
    if !s.small() {
        g.dot(9. * u, y0, GOLD[2]);
    }
    if o.cap {
        g.cap(
            (6.2 * u, y0 - 0.9 * u),
            (3. * u, 2.7 * u),
            y0 - 2. * u,
            CREAM[2],
        );
    }
    eye(&mut g, 6.8 * u, y0 - 2. * u, s, o.eye);
    if let Some(c) = o.scarf {
        let k = ramp(c);
        g.ell(
            3.6 * u,
            y0 - 0.1 * u,
            1.3 * u,
            3. * u,
            Tone::Lit(k),
            lit(0.),
        );
        let tail = [
            (3. * u, y0 - 2. * u),
            (-2. * u, y0 - 3.6 * u + beat),
            (-6. * u, y0 - 3.4 * u - beat),
        ];
        g.brush(&tail, 2. * u, 1.4 * u, |_, _| k[3]);
    }
    if o.rank == Rank::Lead {
        crest(&mut g, 5. * u, y0 - 3.4 * u, u, &r, -1.);
    }
    g.outline(r[0]);
    g.beak = (10. * u, y0);
    g.top = round(y0 - 4. * u);
    g
}

/// An open wing in the air; the far one is drawn before the body, darker.
fn wing(g: &mut Grid, pose: Pose, u: f64, y0: f64, c: &Ramp, edge: Ink, far: bool) {
    let down = pose == Pose::Down;
    let shape: [P; 4] = match pose {
        Pose::Down => [(3., 0.), (2., 5.), (-2., 8.6), (-8.5, 10.6)],
        Pose::Mid => [(3., -1.), (1., -4.6), (-5., -6.6), (-13., -6.2)],
        _ => [(3., -1.), (1.5, -7.), (-3., -11.5), (-9.5, -14.)],
    };
    let (dx, dy) = match (far, down) {
        (false, _) => (0., 0.),
        (true, true) => (3.4, -1.),
        (true, false) => (3.4, 1.4),
    };
    let p = shape.map(|(x, y)| ((x + dx) * u, y0 + (y + dy) * u));
    g.brush(&p, 5.4 * u, 1., |t, under| {
        let lit = if down { under < 0. } else { under < -0.6 * u };
        if t > 0.72 {
            c[2]
        } else if lit && !far {
            edge
        } else {
            c[3]
        }
    });
    if !g.fine() {
        return;
    }
    let (from, to) = if down { (-0.2, -1.4) } else { (0.5, 2.2) };
    for i in 0..6 {
        let i = f64::from(i);
        let t = (0.22 + i * 0.13) * 3.;
        let q = t.floor().min(2.);
        let (e, n) = (t - q, q as usize);
        let x = p[n].0 + (p[n + 1].0 - p[n].0) * e;
        let y = p[n].1 + (p[n + 1].1 - p[n].1) * e;
        let end = (x - (3.4 - i * 0.35) * u, y + to * u);
        g.hair((x - 0.6 * u, y + from * u), end, c[1], &[]);
    }
}

/// Where the parts of a perched bird are, in units of its size, from the centre of its body; the
/// tail is from its feet.
struct Stance {
    tilt: f64,
    head: P,
    shoulder: P,
    tail: P,
    /// Beak up (-1), level (0) or down (1).
    lift: f64,
}

fn stance(pose: Pose) -> Stance {
    let (tilt, head, shoulder, tail, lift) = match pose {
        Pose::Reach => (-0.42, (5.6, -2.9), (2.5, -2.4), (-12.6, -4.4), 0.),
        Pose::Peck => (-0.12, (6.6, 0.6), (3., -1.6), (-14., -8.8), 0.),
        Pose::Sleep => (-0.12, (1.9, -3.7), (0.4, -2.6), (-8.6, 0.6), 0.),
        Pose::Proud => (-1.05, (2.1, -7.6), (0.9, -4.6), (-8.6, 1.4), -1.),
        Pose::Low => (-0.34, (5.2, -2.2), (2., -2.8), (-11.4, -2.6), 1.),
        _ => (-0.72, (3.7, -5.6), (1.8, -3.2), (-10.6, -0.2), 0.),
    };
    Stance {
        tilt,
        head,
        shoulder,
        tail,
        lift,
    }
}

#[allow(clippy::too_many_lines)] // One drawing, read from the far side to the near one.
fn perched(o: &Look, fine: Fineness) -> Grid {
    let (s, u) = (o.size, o.size.u());
    let small = s.small();
    let mut g = blank(s, o.dir, fine);
    let (r, d) = (ramp(o.coat), deep_ramp(o.coat));
    let (hi, k, beat) = (r[4], g.kf(), f64::from(o.beat % 2));
    let flap = matches!(o.pose, Pose::Up | Pose::Mid | Pose::Down);
    let peck = o.pose == Pose::Peck;
    let sleep = o.pose == Pose::Sleep;
    let proud = o.pose == Pose::Proud;
    let st = stance(o.pose);
    let kk = if small { 0.74 } else { 1. };
    let leg = if sleep || small {
        1
    } else if s.big() {
        3
    } else {
        2
    };
    let legf = f64::from(leg);
    let bx = -0.6 * u;
    let by = -legf - if sleep { 4.3 } else { 4.4 } * u + if small { 0.5 } else { 0. };
    let (hs, bs, hk) = if small {
        (1.3, 0.9, 0.92)
    } else {
        (1., 1., 1.)
    };
    let (hx, hy) = (st.head.0 * hk * u, by + st.head.1 * u * hk);
    let (sx, sy) = (st.shoulder.0 * u, by + st.shoulder.1 * u);
    let (tx, ty) = (st.tail.0 * u * kk, st.tail.1 * u);
    // The throat is a lamp: it takes the colour of the state.
    let throat = if o.lamp == LAMP_AWAKE || o.lamp == LAMP_FLYING {
        r
    } else {
        deep_ramp(o.lamp)
    };

    // The tail.
    if sleep {
        let a = [
            (-3. * u, by + 1.5 * u),
            (tx * 0.7, -1.5 * u),
            (tx - 0.5 * u, ty + 1.6 * u),
        ];
        g.brush(&a, 3. * u, 1., |_, _| d[2]);
        let b = [
            (-3. * u, by + 2.5 * u),
            (tx * 0.6, -0.4 * u),
            (tx + 2.4 * u, ty + 2.6 * u),
        ];
        g.brush(&b, 2.4 * u, 1., |_, _| d[1]);
    } else {
        let (p, q, e, f) = if peck {
            (0., 0.4, -1.5, 0.6)
        } else {
            (2. * u, -0.4, 1.8, 2.4)
        };
        let a = [
            (-4. * u * kk, by + p),
            (tx * 0.8, ty * 0.8 + q * u),
            (tx - 2. * u * kk, ty + e * u),
        ];
        g.brush(&a, 2.5 * u, 1., |_, _| d[2]);
        let (m, n) = if peck { (1.6, 1.6) } else { (0.8, 3.) };
        let b = [
            (-4. * u * kk, by + f * u),
            (tx * 0.72, ty + m * u),
            (tx + 1.4 * u, ty + n * u),
        ];
        g.brush(&b, 2.3 * u, 1., |_, _| d[1]);
        if g.fine() {
            let (a, b, c, e) = if peck {
                (0.6, -1., 0.2, 1.6)
            } else {
                (-0.2, 1.2, 0.4, 1.4)
            };
            g.hair(
                (tx * 0.6, ty * 0.7 + a * u),
                (tx - u, ty + b * u),
                d[3],
                &[],
            );
            g.pixel_on(tx * 0.86, ty + c * u, CREAM[3], &[]);
            g.pixel_on(tx * 0.86 - 1. / k, ty + c * u, CREAM[3], &[]);
            g.pixel_on(tx * 0.8, ty + e * u, CREAM[2], &[]);
        }
    }
    let shank = ((u * k / 1.6).floor() as i32).max(1);
    if !sleep {
        legs(&mut g, u, leg, shank);
    }
    if flap {
        let far = [d[0], d[1], d[1], d[1], d[2]];
        raised(&mut g, sx + 2.4 * u, sy, u, o.pose, &far, d[2], true);
    }
    if proud {
        // The far wing, half open.
        let p = [
            (2.4 * u, sy + 1.4 * u),
            (6.6 * u, sy + 3.4 * u),
            (8.6 * u, sy + 7.6 * u),
        ];
        g.brush(&p, 3.6 * u, 1., |t, _| d[if t > 0.6 { 1 } else { 2 }]);
    }
    // The body; asleep, it is a ball.
    let back = Tone::Lit(d);
    if sleep {
        let ball = Ell {
            part: 1,
            bias: 0.05,
            ..Ell::default()
        };
        g.ell(-0.2 * u, by, 6. * u, 5. * u, back, ball);
        let belly = Ell {
            only: &[1],
            part: 2,
            bias: 0.05,
            ..Ell::default()
        };
        g.ell(
            2.6 * u,
            by + 1.8 * u,
            3.8 * u,
            3.4 * u,
            Tone::Lit(CREAM),
            belly,
        );
    } else {
        let body = Ell {
            turn: st.tilt,
            part: 1,
            bias: 0.1,
            ..Ell::default()
        };
        g.ell(
            bx,
            by,
            6.6 * u * bs,
            if small { 4.2 } else { 3.7 } * u,
            back,
            body,
        );
        let belly = Ell {
            turn: st.tilt - 0.08,
            only: &[1],
            part: 2,
            bias: 0.22,
            ..Ell::default()
        };
        let ry = if small { 3.5 } else { 2.9 } * u;
        g.ell(
            bx + 1.5 * u,
            by + 0.7 * u,
            6. * u * bs,
            ry,
            Tone::Lit(CREAM),
            belly,
        );
        let neck = Ell {
            part: 1,
            bias: 0.1,
            ..Ell::default()
        };
        let (nx, ny) = (
            f64::midpoint(hx, sx) + 0.4 * u,
            f64::midpoint(hy, sy) + 0.4 * u,
        );
        g.ell(nx, ny, 2.9 * u, 3. * u, back, neck);
    }
    g.plumage(&d, None);
    let head = Ell {
        part: 1,
        bias: 0.3,
        ..Ell::default()
    };
    g.ell(hx, hy, 3.5 * u * hs, 3.1 * u * hs, back, head);
    if o.cap {
        g.cap(
            (hx, hy),
            (3.5 * u * hs, 3.1 * u * hs),
            hy - 1.1 * u * hs,
            CREAM[2],
        );
    }
    if !sleep {
        // Wide enough to be seen across the tree.
        let lamp = Ell {
            only: &[1, 2],
            bias: 0.3,
            ..Ell::default()
        };
        let x = hx + if proud { 1.8 } else { 1.4 } * u;
        let (y, wide) = if small { (1.15, 1.1) } else { (1., 1.) };
        g.ell(
            x,
            hy + 2.6 * u * y,
            2.8 * u * wide,
            2.2 * u,
            Tone::Lit(throat),
            lamp,
        );
        if !small {
            g.dot(hx + 2.8 * u, hy - 1.6 * u, r[3]);
        }
    }
    if let Some(c) = o.scarf {
        scarf(
            &mut g,
            u,
            hx - 0.6 * u,
            hy + 3.4 * u * if small { 1.1 } else { 1. },
            c,
            beat,
        );
    }
    // The beak: up when proud, down when stuck, tucked away when asleep.
    let (kx, ky) = (round(hx + 3.2 * u * hs), round(hy + 0.3 * u) + st.lift);
    if !sleep {
        beak(
            &mut g,
            s,
            (hx, hy),
            hs,
            (kx, ky),
            st.lift,
            mix(o.coat, WHITE, 0.72),
        );
    }
    if sleep && g.fine() {
        // Low on the cheek, clear of the wing: the head is seen from the side.
        fine_eye(&mut g, hx + 1.4 * u, hy + 0.6 * u, s, Eye::Closed);
    } else if sleep {
        let ink = [('k', DARK)];
        if s.big() {
            g.stamp(hx + 0.4 * u, hy, &["k..k", ".kk."], &ink);
        } else if small {
            g.stamp(hx + 0.6 * u, hy, &["kk"], &ink);
        } else {
            g.stamp(hx + 0.4 * u, hy, &["k.k", ".k."], &ink);
        }
    } else {
        let (a, b) = if small { (0.4, 1.4) } else { (0.7, 1.1) };
        eye(&mut g, hx + a * u, hy - b * u, s, o.eye);
        if g.fine() {
            // The dark band under the throat.
            let to = (hx + 0.4 * u * hs, hy + 4.7 * u);
            g.hair((hx - 1.6 * u * hs, hy + 2.3 * u * hs), to, d[1], &[1, 2]);
        }
    }
    if flap {
        raised(&mut g, sx - 0.6 * u, sy + 0.8 * u, u, o.pose, &d, hi, false);
    } else {
        folded(&mut g, o.pose, u, kk, (sx, sy), by, &d, hi);
    }
    if !sleep {
        ring(&mut g, s, leg, shank, o.lamp);
    }
    if o.rank == Rank::Lead {
        crest(
            &mut g,
            hx - 0.6 * u,
            hy - 2.4 * u,
            u,
            &r,
            if sleep { 1. } else { 0. },
        );
    }
    if o.twig {
        twig(&mut g, kx + 1., ky + 1., s);
    }
    if o.ruffled {
        g.ruffle(&d, bx + u, by - u, u, o.beat);
    }
    g.outline(r[0]);
    g.beak = (kx + 1., ky);
    g.top = round(hy - 3. * u * hs);
    g
}

/// Thin legs; on the fine grid, toes on the wood.
fn legs(g: &mut Grid, u: f64, leg: i32, shank: i32) {
    for x in [round(-1.4 * u), round(1.4 * u)] {
        if g.fine() {
            let (x, e) = (x + 0.5, 1. / g.kf());
            for k in 0..=(leg + 1) * g.k {
                for q in 0..shank {
                    let c = GOLD[if q > 0 { 2 } else { 1 }];
                    g.pixel(x + f64::from(q) * e, -f64::from(k) * e - e, c);
                }
            }
            for q in [-2, -1, 1, 2, 3, 4] {
                g.pixel(x + f64::from(q) * e, -e, GOLD[if q > 0 { 2 } else { 1 }]);
            }
        } else {
            for k in 1..=leg {
                g.dot(x, -f64::from(k), GOLD[1]);
            }
            g.dot(x + 1., -1., GOLD[1]);
        }
    }
}

/// The ring on the near leg, the same colour as the throat.
fn ring(g: &mut Grid, s: Size, leg: i32, shank: i32, lamp: Ink) {
    let x = round(1.4 * s.u());
    let l = f64::from(leg);
    if g.fine() {
        let (x, e) = (x + 0.5, 1. / g.kf());
        for q in -1..=shank {
            for k in 1..=(leg * g.k - g.k).max(2) {
                let c = if q < 0 { mix(lamp, WHITE, 0.5) } else { lamp };
                g.pixel(x + f64::from(q) * e, -l + 0.5 - f64::from(k) * e + e, c);
            }
        }
        return;
    }
    g.dot(x, -l, lamp);
    if !s.small() {
        g.dot(x + 1., -l, mix(lamp, WHITE, 0.4));
        g.dot(x - 1., -l, lamp);
        if s.big() {
            g.dot(x, -l - 1., lamp);
            g.dot(x + 1., -l - 1., lamp);
        }
    }
}

fn scarf(g: &mut Grid, u: f64, x: f64, y: f64, c: Ink, beat: f64) {
    let k = ramp(c);
    let end = |t: f64, _: f64| k[if t > 0.7 { 2 } else { 3 }];
    let back = [
        (x - 2. * u, y - u),
        (x - 5.6 * u, y + 0.6 * u + beat),
        (x - 7.4 * u, y + 3.2 * u),
    ];
    g.brush(&back, 2.2 * u, 1.6 * u, end);
    g.brush(
        &[(x + u, y), (x + 2.6 * u, y + 4.6 * u + beat)],
        2.4 * u,
        2. * u,
        end,
    );
    let knot = [
        (x - 2.6 * u, y - 1.6 * u),
        (x + 0.4 * u, y + 0.7 * u),
        (x + 3.4 * u, y + 0.3 * u),
    ];
    g.brush(&knot, 3. * u, 2.6 * u, |_, under| {
        k[if under < 0. { 4 } else { 3 }]
    });
}

fn beak(g: &mut Grid, s: Size, head: P, hs: f64, tip: P, lift: f64, moonlight: Ink) {
    let ((hx, hy), (kx, ky), u) = (head, tip, s.u());
    if g.fine() {
        // A short wedge, light above, dark along the mouth.
        let b0 = hx + 2.6 * u * hs;
        let (long, high) = (2. + 1.1 * u, 0.75 + 0.45 * u);
        g.poly(
            &[
                (b0, ky - high * 0.5),
                (b0 + long * 0.7, ky - high * 0.1 + lift * 0.4),
                (b0 + long + 0.4, ky + 0.6 + lift * 0.8),
                (b0 + long * 0.6, ky + high * 0.8 + lift * 0.3),
                (b0, ky + high),
            ],
            |x, y| {
                GOLD[if y < ky + 0.3 + lift * 0.4 * (x - b0) / long {
                    3
                } else {
                    2
                }]
            },
        );
        let mouth = (b0 + long * 0.8, ky + 0.5 + lift * 0.5);
        g.hair((b0 + 0.4, ky + 0.45), mouth, GOLD[1], &[]);
        // Moonlight on the crown.
        let to = (hx + 1.4 * u * hs, hy - 2.7 * u * hs);
        g.hair((hx - 1.6 * u * hs, hy - 2.5 * u * hs), to, moonlight, &[]);
        return;
    }
    g.dot(kx, ky, if s.small() { GOLD[3] } else { DARK });
    g.dot(kx + 1., ky + if lift < 0. { -1. } else { 0. }, GOLD[2]);
    if !s.small() {
        g.dot(kx, ky + 1., GOLD[1]);
        if s.big() {
            g.dot(kx + 2., ky + 1., GOLD[2]);
            g.dot(kx + 1., ky + 1., GOLD[1]);
        }
    }
}

/// The folded scythe wing, with a moonlit edge.
#[allow(clippy::too_many_arguments)]
fn folded(g: &mut Grid, pose: Pose, u: f64, kk: f64, shoulder: P, by: f64, d: &Ramp, hi: Ink) {
    let (sx, sy) = shoulder;
    let p: [P; 3] = match pose {
        Pose::Peck => [
            (sx, sy + 0.8 * u),
            (-3. * u, sy + 0.2 * u),
            (-13. * u * kk, sy - 1.6 * u),
        ],
        Pose::Reach => [
            (sx - 0.2 * u, sy + 0.7 * u),
            (-3.4 * u, sy + 2. * u),
            (-12. * u * kk, by + 0.4 * u),
        ],
        Pose::Sleep => [
            // Along the back: it leaves the face free.
            (u, by - 0.6 * u),
            (-3. * u, by + u),
            (-8.4 * u * kk, by + 3.4 * u),
        ],
        Pose::Proud => [
            (sx - u, sy + 0.8 * u),
            (-5.4 * u, sy + 3. * u),
            (-9.6 * u * kk, by + 4. * u),
        ],
        // It hangs below the branch.
        Pose::Low => [
            (sx - 0.4 * u, sy + 1.2 * u),
            (-2.6 * u, by + 1.6 * u),
            (-5.4 * u, by + 7.4 * u),
        ],
        _ => [
            (sx - 0.3 * u, sy + 0.6 * u),
            (-3.8 * u, sy + 3.8 * u),
            (-10.6 * u * kk, by + 3.6 * u),
        ],
    };
    g.brush(&p, 5. * u, 1., |t, _| d[if t > 0.75 { 1 } else { 2 }]);
    let p2 = p.map(|(x, y)| (x - 0.4 * u, y - 1.1 * u));
    g.brush(&p2, 2. * u, 0.9, |t, _| d[if t > 0.8 { 2 } else { 3 }]);
    let p3 = p.map(|(x, y)| (x - 0.6 * u, y - 1.9 * u));
    g.brush(
        &p3,
        (0.9 * u).max(1.),
        0.8,
        |t, _| if t > 0.7 { d[3] } else { hi },
    );
    quills(g, &p, u, d, 5.);
}

/// A wing raised from the branch: the bird calls.
#[allow(clippy::too_many_arguments)]
fn raised(g: &mut Grid, x: f64, y: f64, u: f64, pose: Pose, c: &Ramp, edge: Ink, far: bool) {
    let s = if far { 1. } else { -1. };
    let p: [P; 4] = if pose == Pose::Up {
        [(0., 0.), (s * 2.4, -5.5), (s * 4., -9.5), (s * 9., -13.)]
    } else {
        [(0., 0.), (s * 4.6, -2.), (s * 8.6, 0.6), (s * 12., 5.)]
    };
    g.brush(
        &p.map(|(a, b)| (x + a * u, y + b * u)),
        4.6 * u,
        1.,
        |t, under| {
            if t > 0.75 {
                c[2]
            } else if under < -0.6 * u {
                edge
            } else {
                c[3]
            }
        },
    );
}

/// The crest of a lead: three feathers with a gold tip.
fn crest(g: &mut Grid, x: f64, y: f64, u: f64, r: &Ramp, droop: f64) {
    for (i, (a, b)) in [(-6.4, -2.2), (-5., -4.8), (-1.8, -6.4)]
        .into_iter()
        .enumerate()
    {
        let p = [
            (x + (i as f64 - 1.) * 0.9 * u, y + u),
            (x + a * 0.45 * u, y + b * 0.7 * u),
            (x + a * u, y + (b + droop * 1.6) * u),
        ];
        g.brush(
            &p,
            2.2,
            1.2,
            |t, _| if t > 0.68 { hue::YELLOW } else { r[3] },
        );
    }
}

/// Fine grid only: quills along a wing, from the shoulder to the tip.
fn quills(g: &mut Grid, p: &[P], u: f64, c: &Ramp, w0: f64) {
    if !g.fine() {
        return;
    }
    let grain = u * g.kf();
    let n = if grain < 1.4 {
        2
    } else if grain < 2.4 {
        3
    } else {
        5
    };
    let last = (p.len() - 1) as f64;
    // A point of the wing, and the direction across it.
    let at = |t: f64| {
        let q = (t * last).clamp(0., last - 1e-6);
        let (i, f) = (q as usize, q.fract());
        let ((a, b), (c, d)) = (p[i], p[i + 1]);
        let l = (c - a).hypot(d - b).max(f64::MIN_POSITIVE);
        (a + (c - a) * f, b + (d - b) * f, -(d - b) / l, (c - a) / l)
    };
    let side = if at(0.6).3 < 0. { -1. } else { 1. }; // Away from the light.
    let half = |t: f64| f64::midpoint(w0 * u * (1. - t), t);
    for i in 0..n {
        let t0 = 0.2 + 0.14 * f64::from(i);
        let t1 = (t0 + 0.4).min(0.96);
        let ((x0, y0, a0, b0), (x1, y1, a1, b1)) = (at(t0), at(t1));
        let (o0, o1) = (half(t0) * 0.05 * side, half(t1) * 0.8 * side);
        g.hair(
            (x0 + a0 * o0, y0 + b0 * o0),
            (x1 + a1 * o1, y1 + b1 * o1),
            c[1],
            &[],
        );
    }
}

const OPEN: [&[&str]; 4] = [
    &[".kk.", "kwkk", "kkkk", ".kk."],
    &[".kkk.", "kwwkk", "kwkkk", "kkkik", ".kkk."],
    &[
        "..kkk..", ".kkkkk.", "kwwwkkk", "kwwkkkk", "kkkkkik", ".kkiik.", "..kkk..",
    ],
    &[
        "...kkkk..",
        ".kkkkkkk.",
        ".kwwwkkkk",
        "kkwwwkkkk",
        "kkwwkkkkk",
        "kkkkkkikk",
        "kkkkkiikk",
        ".kkkiikk.",
        "...kkk...",
    ],
];
const CLOSED: [&[&str]; 4] = [
    &["k..k", ".kk."],
    &["k...k", ".kkk."],
    &["k.....k", ".k...k.", "..kkk.."],
    &["k.......k", "kk.....kk", ".kkkkkkk.", "...kkk..."],
];
const HAPPY: [&[&str]; 4] = [
    &[".kk.", "k..k"],
    &[".kkk.", "k...k"],
    &["..kkk..", ".kk.kk.", "k.....k"],
    &["...kkk...", ".kkkkkkk.", "kk.....kk", "k.......k"],
];
const CROSS: [&[&str]; 4] = [
    &["k..k", ".kk.", ".kk.", "k..k"],
    &["k...k", ".k.k.", "..k..", ".k.k.", "k...k"],
    &["kk...kk", ".kk.kk.", "..kkk..", ".kk.kk.", "kk...kk"],
    &["kk...kk", ".kk.kk.", "..kkk..", ".kk.kk.", "kk...kk"],
];

/// An eye drawn for the fine grid.
pub(crate) fn fine_eye(g: &mut Grid, x: f64, y: f64, s: Size, eye: Eye) {
    let grain = s.u() * g.kf() * if s.small() { 1.25 } else { 1. };
    let n = if grain < 1.55 {
        0
    } else if grain < 2.3 {
        1
    } else if grain < 3.4 {
        2
    } else {
        3
    };
    let map = [('k', DARK), ('w', WHITE), ('i', 0x6f63b4)];
    let rows = match eye {
        Eye::Open | Eye::Wide => OPEN[n],
        Eye::Closed => CLOSED[n],
        Eye::Happy => HAPPY[n],
        Eye::Cross => CROSS[n],
    };
    if eye == Eye::Wide {
        // The white all around.
        let l = rows[0].len() + 2;
        let ends = format!(".{}.", "w".repeat(l - 2));
        let mut white = vec!["w".repeat(l); l];
        white[0].clone_from(&ends);
        white[l - 1] = ends;
        g.punch(x, y, &white, &map);
    }
    g.punch(x, y, rows, &map);
}

fn eye(g: &mut Grid, x: f64, y: f64, s: Size, eye: Eye) {
    if g.fine() {
        fine_eye(g, x + if s.small() { 0.8 } else { 0.7 }, y + 0.9, s, eye);
        return;
    }
    let map = [('k', DARK), ('w', WHITE)];
    let (dx, dy, rows): (f64, f64, &[&str]) = match (eye, s.big(), s.small()) {
        (Eye::Closed, true, _) => (-1., 1., &["k..k", ".kk."]),
        (Eye::Closed, _, true) => (0., 1., &["kk"]),
        (Eye::Closed, ..) => (-1., 1., &["k.k", ".k."]),
        (Eye::Happy, true, _) => (-1., 0., &[".kk.", "k..k"]),
        (Eye::Happy | Eye::Cross, _, true) => (0., 0., &["kk"]),
        (Eye::Happy, ..) => (-1., 0., &[".k.", "k.k"]),
        (Eye::Cross, ..) => (-0.5, 0., &["k.k", ".k.", "k.k"]),
        (Eye::Wide, true, _) => (-1., -1., &["wkkw", "kwwk", "kwkk", "kkkk", ".kk."]),
        (Eye::Open, true, _) => (-1., -1., &[".kk.", "kwwk", "kwkk", ".kk."]),
        (Eye::Wide, ..) => (0., 0., &["wk", "kk", "kk"]),
        (Eye::Open, ..) => (0., 0., &["wk", "kk"]),
    };
    g.stamp(x + dx, y + dy, rows, &map);
}
