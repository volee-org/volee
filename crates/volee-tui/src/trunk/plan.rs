//! The slots: which side, how tall, how wide, and who is reduced.

use super::links::{self, Trunk};
use super::{Apart, Heading, Kept, Plan, Side, Slot, Team, Who};

/// The height of a slot: a frame around one line, up to all a card can say with
/// what it runs.
const LOW: i32 = 3;
const TALL: i32 = 13;

/// The widths of a card, when the view allows them.
const COORDINATOR: (i32, i32) = (32, 52);
const WORKER: (i32, i32) = (30, 60);
/// A lead is as wide as this, and has another row rather than less than that.
const LEAD: (i32, i32) = (28, 64);
/// Columns between two leads.
const APART: i32 = 2;

/// How far from the trunk the first card starts: the link has the cells between.
pub(super) const START: i32 = 3;
/// Columns between two cards of a branch, where its link passes.
pub(super) const GAP: i32 = 3;
/// How much further from the trunk the workers under their coordinator are.
pub(super) const INDENT: i32 = 3;

/// Lengths of lists, as cells.
fn cells(n: usize) -> i32 {
    // Nobody has that many agents: the largest number is as good as any.
    i32::try_from(n).unwrap_or(i32::MAX / 1024)
}

/// One branch to place. `Branch::team` is `None` for the sessions on their own.
struct Branch<'a, 'w> {
    team: Option<&'w Team<'a>>,
    coordinator: Option<&'a str>,
    workers: &'w [&'a str],
    folded: bool,
    /// What is said over it: it is the first of those nothing links.
    apart: Option<Apart>,
}

impl<'a, 'w> Branch<'a, 'w> {
    fn of(team: &'w Team<'a>) -> Self {
        Self {
            team: Some(team),
            coordinator: team.coordinator,
            workers: &team.workers,
            folded: false,
            apart: None,
        }
    }

    /// The workers that have a slot.
    fn shown(&self) -> &'w [&'a str] {
        if self.folded { &[] } else { self.workers }
    }

    /// How many slots it has on top of each other.
    fn rows(&self, widths: &Widths) -> i32 {
        let workers = cells(self.shown().len());
        match (self.coordinator, widths.beside) {
            (None, _) => cells_up(workers, widths.free),
            (Some(_), 0) => 1 + workers,
            (Some(_), columns) => cells_up(workers, columns).max(1),
        }
    }
}

fn cells_up(n: i32, by: i32) -> i32 {
    (n + by - 1) / by
}

/// How wide the cards are, and how many workers are side by side.
#[derive(Clone, Copy, Debug)]
struct Widths {
    /// Workers in a row beside their coordinator; 0 when they go under it.
    beside: i32,
    /// Workers in a row where there is no coordinator.
    free: i32,
    coordinator: i32,
    worker: i32,
}

/// Every way to share the columns `room` of a side, the one with most workers in
/// a row last. There is always one.
fn widths(room: i32, sides: &[Vec<Branch>; 2]) -> Vec<Widths> {
    let all = || sides.iter().flatten();
    let headed = all().any(|b| b.coordinator.is_some() && !b.shown().is_empty());
    let most = cells(all().map(|b| b.shown().len()).max().unwrap_or(0)).max(1);
    let of = |beside: i32, coordinator: i32, worker: i32| {
        let worker = worker.clamp(1, WORKER.1);
        Widths {
            beside,
            free: ((room + GAP) / (worker + GAP)).max(1),
            coordinator: coordinator.clamp(1, COORDINATOR.1),
            worker,
        }
    };
    let mut ways = Vec::new();
    for columns in 1..=most {
        let head = if headed { COORDINATOR.0 + GAP } else { 0 };
        let left = room - head - columns * (WORKER.0 + GAP) + GAP;
        if left < 0 {
            break;
        }
        // What is left is shared; what the coordinator cannot use goes to the workers.
        let coordinator = if headed {
            (COORDINATOR.0 + left / (columns + 1)).min(COORDINATOR.1)
        } else {
            room
        };
        let taken = if headed { coordinator + GAP } else { 0 };
        let worker = (room - taken + GAP) / columns - GAP;
        ways.push(of(columns, coordinator, worker));
    }
    if ways.is_empty() {
        ways.push(of(0, room, if headed { room - INDENT } else { room }));
    }
    ways
}

/// The sizes of a plan.
#[derive(Clone, Copy, Debug)]
struct Size {
    widths: Widths,
    high: i32,
    /// Rows between two branches.
    between: i32,
}

impl Size {
    /// The rows over a branch that is set apart: its heading, and one more free
    /// row before it when the view has rows to give.
    fn over(&self, b: &Branch) -> i32 {
        match b.apart {
            Some(_) => 1 + self.between.min(1),
            None => 0,
        }
    }
}

/// The leads on their rows.
struct Crown {
    /// How many are side by side.
    across: i32,
    rows: i32,
    /// Whether a row under each row of leads joins them to the trunk.
    bar: i32,
}

impl Crown {
    fn of(leads: i32, width: i32) -> Self {
        let fit = (width + APART) / (LEAD.0 + APART);
        // On more rows, the trunk goes up between two halves.
        let across = if leads <= fit.max(1) {
            leads
        } else {
            let half = (side_room(width) + START) / (LEAD.0 + APART);
            half.max(1) * 2
        };
        Self {
            across,
            rows: if leads == 0 {
                0
            } else {
                cells_up(leads, across)
            },
            bar: i32::from(leads > 1),
        }
    }

    /// The row where the branches start.
    fn under(&self, high: i32, between: i32) -> i32 {
        match (self.rows, self.bar) {
            (0, _) => 0,
            (rows, 0) => rows * high + between,
            (rows, bar) => rows * (high + bar),
        }
    }

    /// The slots, without a branch under them yet.
    fn slots<'a>(&self, leads: &[&'a str], width: i32, high: i32) -> Vec<Slot<'a>> {
        let trunk = width / 2;
        let put = |(i, &id): (usize, &&'a str)| {
            let (row, at) = (cells(i) / self.across, cells(i) % self.across);
            let (x, wide) = if self.rows == 1 {
                let wide = ((width + APART) / self.across - APART).clamp(1, LEAD.1);
                let all = self.across * (wide + APART) - APART;
                ((width - all) / 2 + at * (wide + APART), wide)
            } else {
                let half = self.across / 2;
                let room = side_room(width) + START - APART;
                let wide = ((room + APART) / half - APART).clamp(1, LEAD.1);
                if at < half {
                    let from = (half - at) * (wide + APART) - 1;
                    (trunk - from, wide)
                } else {
                    (trunk + APART + (at - half) * (wide + APART), wide)
                }
            };
            Slot {
                id,
                x,
                y: row * (high + self.bar),
                width: wide,
                height: high,
                side: None,
                above: None,
                link: Vec::new(),
                hides: Vec::new(),
                branch: 0,
                first: false,
            }
        };
        leads.iter().enumerate().map(put).collect()
    }
}

/// The columns a side has for its cards.
fn side_room(width: i32) -> i32 {
    let trunk = width / 2;
    (trunk.min(width - 1 - trunk) + 1 - START).max(1)
}

/// The teams that have a branch.
pub(crate) fn branches<'a, 'w>(who: &'w Who<'a>) -> impl Iterator<Item = &'w Team<'a>> {
    let teams = who.teams.iter();
    teams.filter(|t| t.coordinator.is_some() || !t.workers.is_empty())
}

impl Kept {
    /// Gives a side to every team that has none: the one with fewer agents, the
    /// largest team first. It is the rule of the great oak of the birds. A team
    /// that comes goes under those of its side, and nobody else moves.
    ///
    /// The sessions on their own do not count for a team: they come and go, or get a
    /// role, and the missions that came meanwhile would all be on the other side for
    /// good.
    pub(crate) fn seat(&mut self, who: &Who) {
        let mut weights = [0usize; 2];
        let mut new: Vec<&Team> = Vec::new();
        for team in branches(who) {
            match self.side_of(team.key) {
                Some(side) => weights[index(side)] += 1 + team.workers.len(),
                None => new.push(team),
            }
        }
        new.sort_by_key(|t| std::cmp::Reverse(t.workers.len()));
        // With as much on both sides, the half the sessions on their own are not on.
        let beside = self.alone.filter(|_| !who.alone.is_empty());
        let mut turn = beside.map_or(Side::Right, Side::other);
        let mut lighter = |weights: &mut [usize; 2], own: usize| {
            let side = match weights[1].cmp(&weights[0]) {
                std::cmp::Ordering::Less => Side::Right,
                std::cmp::Ordering::Greater => Side::Left,
                std::cmp::Ordering::Equal => turn,
            };
            turn = side.other();
            weights[index(side)] += own;
            side
        };
        for team in new {
            // Two coordinators of one mission are on the same side.
            if self.side_of(team.key).is_some() {
                continue;
            }
            let keys = match lighter(&mut weights, 1 + team.workers.len()) {
                Side::Left => &mut self.left,
                Side::Right => &mut self.right,
            };
            keys.push(team.key.to_owned());
        }
        if self.alone.is_none() && !who.alone.is_empty() {
            self.alone = Some(lighter(&mut weights, 1 + who.alone.len()));
        }
    }
}

/// The branches of both sides, each from the top; the sessions on their own are
/// under all the others.
fn share<'a, 'w>(who: &'w Who<'a>, kept: &Kept) -> [Vec<Branch<'a, 'w>>; 2] {
    let mut kept = kept.clone();
    kept.seat(who);
    let mut sides = [&kept.left, &kept.right].map(|keys| {
        let teams = keys
            .iter()
            .flat_map(|key| branches(who).filter(move |t| t.key == key));
        let mut all = teams.map(Branch::of).collect::<Vec<_>>();
        // Those nobody leads go under those that hang from the trunk, and say so:
        // between two linked ones they read as a link that is missing.
        let led = |b: &Branch| {
            let lead = b.team.and_then(|team| team.lead);
            lead.is_some_and(|lead| who.leads.contains(&lead))
        };
        if !who.leads.is_empty() {
            all.sort_by_key(|b| !led(b));
            if let Some(first) = all.iter_mut().find(|b| !led(b)) {
                first.apart = Some(Apart::NoLead);
            }
        }
        all
    });
    if let (Some(side), false) = (kept.alone, who.alone.is_empty()) {
        sides[index(side)].push(Branch {
            team: None,
            coordinator: None,
            workers: &who.alone,
            folded: false,
            apart: Some(Apart::Alone),
        });
    }
    sides
}

fn index(side: Side) -> usize {
    match side {
        Side::Left => 0,
        Side::Right => 1,
    }
}

/// The view, and the crown over the branches.
struct View {
    width: i32,
    height: i32,
    crown: Crown,
}

impl View {
    /// The rows a side takes, the crown included.
    fn rows(&self, side: &[Branch], scale: &Size) -> i32 {
        let rows: i32 = side.iter().map(|b| b.rows(&scale.widths)).sum();
        let gaps = (cells(side.len()) - 1).max(0) * scale.between;
        let said: i32 = side.iter().map(|b| scale.over(b)).sum();
        self.crown.under(scale.high, scale.between) + rows * scale.high + gaps + said
    }

    fn fits(&self, side: &[Branch], scale: &Size) -> bool {
        side.is_empty() || self.rows(side, scale) <= self.height
    }

    /// The sizes that give the most room to a card, among those with which nobody
    /// is under the view: for each way to share the width, the tallest slots.
    fn best(&self, sides: &[Vec<Branch>; 2]) -> Option<Size> {
        let heights = (LOW..=TALL).rev().map(|high| (high, 1)).chain([(LOW, 0)]);
        let workers = sides.iter().flatten().any(|b| !b.shown().is_empty());
        let ways = widths(side_room(self.width), sides).into_iter();
        let sized = ways.filter_map(|widths| {
            let scale = |(high, between)| Size {
                widths,
                high,
                between,
            };
            let fits = |scale: &Size| sides.iter().all(|side| self.fits(side, scale));
            heights.clone().map(scale).find(fits)
        });
        // Of two alike, the last: more workers side by side.
        sized.max_by_key(|scale| {
            let width = if workers {
                scale.widths.worker
            } else {
                scale.widths.coordinator
            };
            (scale.high * width, scale.between)
        })
    }

    /// The smallest slots, with as many workers side by side as there can be.
    fn least(&self, sides: &[Vec<Branch>; 2]) -> Size {
        let ways = widths(side_room(self.width), sides);
        Size {
            // There is always one.
            widths: ways[ways.len() - 1],
            high: LOW,
            between: 0,
        }
    }

    /// Reduces the team at rest for longest among those that give rows back to a
    /// side that lacks some. Says whether there was one.
    fn fold(&self, sides: &mut [Vec<Branch>; 2]) -> bool {
        let least = self.least(sides);
        let short = sides.each_ref().map(|side| !self.fits(side, &least));
        let all = sides.iter_mut().zip(short).filter(|(_, short)| *short);
        let resting = all.flat_map(|(side, _)| side.iter_mut()).filter_map(|b| {
            let since = b.team?.rest?;
            let gains = b.coordinator.is_some() && b.rows(&least.widths) > 1;
            gains.then_some((since, b))
        });
        let Some((_, longest)) = resting.min_by_key(|(since, _)| *since) else {
            return false;
        };
        longest.folded = true;
        true
    }
}

/// Where everybody goes in a view of `width` by `height` cells. `kept` gives
/// the teams their sides; one it does not know has the side it would be given.
pub(crate) fn plan<'a>(who: &Who<'a>, kept: &Kept, width: i32, height: i32) -> Plan<'a> {
    let view = View {
        width,
        height,
        crown: Crown::of(cells(who.leads.len()), width),
    };
    let mut sides = share(who, kept);
    let scale = if sides.iter().all(Vec::is_empty) {
        // The leads alone: a row joins those of a row to nothing.
        let rows = view.crown.rows.max(1);
        let high = ((height + view.crown.bar) / rows - view.crown.bar).clamp(LOW, TALL);
        Size {
            high,
            ..view.least(&sides)
        }
    } else {
        loop {
            if let Some(best) = view.best(&sides) {
                break best;
            }
            if !view.fold(&mut sides) {
                break view.least(&sides);
            }
        }
    };
    let mut slots = view.crown.slots(&who.leads, width, scale.high);
    let trunk = Trunk::of(width / 2, &slots);
    let mut branch = 0;
    let mut headings = Vec::new();
    for (side, branches) in [Side::Left, Side::Right].into_iter().zip(&sides) {
        let mut y = view.crown.under(scale.high, scale.between);
        for b in branches {
            branch += 1;
            y += scale.over(b);
            let from = slots.len();
            hang(b, side, y, branch, &scale, &trunk, &mut slots);
            if let Some(what) = b.apart {
                let own = &slots[from..];
                let left = own.iter().map(|slot| slot.x).min().unwrap_or(0);
                let right = own.iter().map(Slot::right).max().unwrap_or(left);
                headings.push(Heading {
                    what,
                    x: left,
                    y: y - 1,
                    width: right - left,
                });
            }
            y += b.rows(&scale.widths) * scale.high + scale.between;
        }
    }
    Plan {
        headings,
        trunk: links::trunk(&trunk, &slots),
        height: slots.iter().map(Slot::bottom).max().unwrap_or(0),
        high: scale.high,
        slots,
    }
}

/// The slots of one branch, from the row `top`.
fn hang<'a>(
    b: &Branch<'a, '_>,
    side: Side,
    top: i32,
    branch: usize,
    scale: &Size,
    trunk: &Trunk<'a>,
    slots: &mut Vec<Slot<'a>>,
) {
    let widths = &scale.widths;
    let lead = b.team.and_then(|t| t.lead).filter(|id| trunk.has(id));
    let slot = |id, from, y, width| Slot {
        id,
        x: match side {
            Side::Left => trunk.x - from - width + 1,
            Side::Right => trunk.x + from,
        },
        y,
        width,
        height: scale.high,
        side: Some(side),
        above: b.coordinator.or(lead),
        link: Vec::new(),
        hides: Vec::new(),
        branch,
        first: false,
    };
    // How far the first column of workers is, how many there are, and the first row.
    let (from, across, first) = match (b.coordinator, widths.beside) {
        (None, _) => (START, widths.free, top),
        (Some(_), 0) => (START + INDENT, 1, top + scale.high),
        (Some(_), beside) => (START + widths.coordinator + GAP, beside, top),
    };
    if let Some(id) = b.coordinator {
        let mut own = slot(id, START, top, widths.coordinator);
        own.above = lead;
        own.first = true;
        own.link = trunk.branch(lead, side, top + 1);
        if b.folded {
            own.hides = b.workers.to_vec();
        }
        slots.push(own);
    }
    for (i, &id) in b.shown().iter().enumerate() {
        let (row, column) = (cells(i) / across, cells(i) % across);
        let step = widths.worker + GAP;
        let y = first + row * scale.high;
        let mut own = slot(id, from + column * step, y, widths.worker);
        own.first = b.coordinator.is_none() && column == 0;
        own.link = match (b.coordinator, widths.beside) {
            (None, _) => trunk.branch(lead, side, y + 1),
            (Some(_), 0) => trunk.under(side, first, y + 1),
            (Some(_), _) => trunk.beside(side, from - GAP, top + 1, y + 1),
        };
        if !own.link.is_empty() && column > 0 {
            // It passes behind the cards nearer to the trunk.
            let gaps = (1..=column).map(|c| from + c * step - GAP);
            let gaps = gaps.flat_map(|at| at..at + GAP);
            own.link.extend(gaps.map(|d| trunk.at(side, d, y + 1)));
        }
        slots.push(own);
    }
}
