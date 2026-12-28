//! All that depends on the size of a bird.

/// The size under which birds sit in their nests and are drawn by hand.
const TINY: f64 = 0.45;

/// Up to the next even number: names fall on a line of characters, two steps high.
pub(super) fn even(v: f64) -> f64 {
    let v = v.ceil();
    if v.rem_euclid(2.) == 1. { v + 1. } else { v }
}

/// The width and the height of a nest for a bird of this size.
pub(crate) fn nest_size(u: f64) -> (f64, f64) {
    let round = super::super::paint::round;
    if u >= 0.9 {
        (round(23. * u.min(1.12)), round(7.2 * u.min(1.12)))
    } else if u >= 0.62 {
        (round(24. * u), 5.)
    } else if u >= 0.5 {
        (11., 4.)
    } else {
        (8., 3.)
    }
}

/// Lengths for a worker of size `u`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Gauge {
    pub(super) u: f64,
    /// A coordinator, its nest when it is folded, a lead.
    pub(super) uc: f64,
    pub(super) un: f64,
    pub(super) ul: f64,
    pub(super) tiny: bool,
    /// From the feet to the middle of the nest, to the end of the perch; whether it sits in it.
    pub(super) nest: f64,
    pub(super) end: f64,
    pub(super) inside: bool,
    /// The same for a folded coordinator.
    pub(super) nest_c: f64,
    pub(super) end_c: f64,
    pub(super) inside_c: bool,
    /// Half a coordinator, towards the trunk and away from it.
    pub(super) back_c: f64,
    pub(super) front_c: f64,
    /// A worker behind its feet, above them, and its name below.
    pub(super) tail: f64,
    pub(super) tall: f64,
    pub(super) name: f64,
    /// From a perch down to the wood that carries it.
    pub(super) drop: f64,
    /// Half the trunk.
    pub(super) half: f64,
    /// The leads on the crown: how many, and the distance between two.
    pub(super) leads: u32,
    pub(super) apart: f64,
}

impl Gauge {
    pub(super) fn new(w: f64, u: f64, folded: bool, leads: u32) -> Self {
        let tiny = u <= TINY;
        let uc = if tiny { u } else { (u * 1.16).min(1.5) };
        let ul = if tiny { 0.52 } else { (u * 1.34).min(1.75) };
        // Several leads share the width.
        let apart = |ul: f64| (20. * ul).max(15.);
        let mut ul = ul;
        let room = ((w - 5.2) / apart(0.52)).floor().max(1.) as u32;
        let leads = leads.clamp(1, room);
        while leads > 1 && ul > 0.52 && apart(ul) * f64::from(leads) + 10. * ul > w {
            ul = (ul - 0.02).max(0.52);
        }
        // Large birds stand beside their nest, small ones sit in it.
        let nest = |v: f64| {
            let inside = v < 0.62;
            let wide = nest_size(v).0 / 2.;
            let at = match (inside, tiny) {
                (true, true) => 7. * v,
                (true, false) => 5.6 * v + 0.4,
                _ => 5. * v + wide,
            };
            (at, at + wide + if tiny { 1. } else { 1.5 }, inside)
        };
        let n = nest(u);
        let un = if folded { uc.max(0.64) } else { uc };
        let c = nest(un);
        Self {
            u,
            uc,
            un,
            ul,
            tiny,
            nest: n.0,
            end: n.1,
            inside: n.2,
            nest_c: c.0,
            end_c: c.1,
            inside_c: c.2,
            back_c: if tiny { 5. } else { 11. * uc + 1. },
            front_c: if tiny { 4. } else { 8. * uc + 2. * u },
            tail: if tiny { 4.2 } else { 11.5 * u },
            tall: if tiny { 6. } else { 15.5 * u } + 1.5 + if n.2 { 1.5 } else { 0. },
            name: 2.4 * u + 1.4,
            drop: 2.4 * u + 4.6,
            half: 4.2 * (w / 190.).clamp(0.55, 1.2) * u.clamp(0.8, 1.25),
            leads,
            apart: apart(ul),
        }
    }

    /// The feet of the leads.
    pub(super) fn crown(&self) -> f64 {
        21.5 * self.ul + 2.5
    }

    /// From the middle of the trunk to the last lead.
    pub(super) fn spread(&self) -> f64 {
        f64::from(self.leads - 1) / 2. * self.apart
    }

    /// Half the crown: nobody sits under it without room for the leads.
    pub(super) fn wide(&self) -> f64 {
        15. * self.ul + self.spread()
    }

    /// Whether somebody this far from the trunk is under the crown.
    pub(super) fn under(&self, x: f64) -> bool {
        x < self.wide() - 1.
    }

    /// Half the wood where a coordinator stands.
    pub(super) fn wood(&self) -> f64 {
        (2.9 * self.u).max(1.)
    }

    /// How far apart two workers of one row are.
    pub(super) fn pace(&self) -> f64 {
        self.tail + self.end + 1.5
    }

    /// Between a coordinator and the tail of its first worker.
    pub(super) fn gap(&self) -> f64 {
        if self.tiny { 0.8 } else { 2.5 * self.u + 1. }
    }

    /// Between the last perch of a row and the edge of the window.
    pub(super) fn margin(&self) -> f64 {
        4. * self.u + if self.tiny { 0.4 } else { 1.5 }
    }

    /// The radius and the length of a cut.
    pub(super) fn stump(&self, folded: bool, age: u32) -> (f64, f64) {
        let v = if folded { self.uc } else { self.u };
        let r = (3.3 * v).clamp(1.7, (self.half * 1.15).clamp(1.7, 4.4));
        let l = if age > 0 { 0.5 + 0.5 * v } else { 1. + 1.7 * v };
        (r, l)
    }
}

/// Every size that is tried, from the largest.
pub(super) fn sizes() -> impl Iterator<Item = f64> {
    // Taken away one by one, as the prototype did: the same numbers to the last digit.
    std::iter::successors(Some(1.5), |u| Some(u - 0.02)).take_while(|u| *u >= 0.4)
}
