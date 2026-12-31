//! The rules of the trunk, over many teams and sizes, and a few plans drawn as
//! text to be looked at.

use std::collections::{HashMap, HashSet};

use super::lines::{Known, What, said};
use super::{Kept, Plan, Point, Side, Slot, Team, Way, Who, plan};

/// Numbers that look random and are the same at every run (xorshift).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(n).unwrap()).unwrap()
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

/// One team of a [`Crowd`].
#[derive(Clone)]
struct Crew {
    key: String,
    lead: Option<usize>,
    headed: bool,
    workers: Vec<String>,
    rest: Option<i64>,
}

impl Crew {
    fn new(key: &str, headed: bool, workers: usize) -> Self {
        Self {
            key: key.to_owned(),
            lead: Some(0),
            headed,
            workers: (0..workers).map(|w| format!("{key}w{w}")).collect(),
            rest: None,
        }
    }
}

/// Who is there, with names of its own.
#[derive(Clone)]
struct Crowd {
    leads: Vec<String>,
    teams: Vec<Crew>,
    alone: Vec<String>,
}

impl Crowd {
    /// Teams with a coordinator or not, and their workers.
    fn new(leads: usize, teams: &[(bool, usize)], alone: usize) -> Self {
        let teams = teams.iter().enumerate();
        Self {
            leads: (0..leads).map(|i| format!("lead{i}")).collect(),
            teams: teams
                .map(|(i, &(headed, n))| Crew::new(&format!("t{i}"), headed, n))
                .collect(),
            alone: (0..alone).map(|i| format!("own{i}")).collect(),
        }
    }

    fn any(dice: &mut Dice) -> Self {
        let teams: Vec<_> = (0..dice.below(14))
            .map(|_| (!dice.one_in(6), dice.below(8)))
            .collect();
        let few = if dice.one_in(3) { 6 } else { 2 };
        let alone = if dice.one_in(2) { dice.below(6) } else { 0 };
        let mut crowd = Self::new(dice.below(few), &teams, alone);
        let leads = crowd.leads.len();
        for team in &mut crowd.teams {
            // One past the last: a team that hangs from nobody.
            team.lead = (!dice.one_in(9)).then_some(dice.below(leads + 1));
            team.rest = dice
                .one_in(2)
                .then(|| i64::try_from(dice.below(99)).unwrap());
        }
        crowd
    }

    fn who<'a>(&'a self) -> Who<'a> {
        let team = |t: &'a Crew| {
            let Crew { key, lead, .. } = t;
            Team {
                key,
                lead: lead.and_then(|i| self.leads.get(i)).map(String::as_str),
                // A key is a mission's: its coordinator may have the same name.
                coordinator: t.headed.then_some(key),
                workers: t.workers.iter().map(String::as_str).collect(),
                rest: t.rest,
            }
        };
        Who {
            leads: self.leads.iter().map(String::as_str).collect(),
            teams: self.teams.iter().map(team).collect(),
            alone: self.alone.iter().map(String::as_str).collect(),
        }
    }
}

fn on(slot: &Slot, (x, y): Point) -> bool {
    (slot.x..slot.right()).contains(&x) && (slot.y..slot.bottom()).contains(&y)
}

fn meet(a: &Slot, b: &Slot) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

fn close(a: Point, b: Point) -> bool {
    a.0.abs_diff(b.0) + a.1.abs_diff(b.1) == 1
}

/// Whether a cell touches a slot from outside.
fn touches(slot: &Slot, (x, y): Point) -> bool {
    [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
        .into_iter()
        .any(|p| on(slot, p))
}

/// The sides once everybody has one.
fn seated(who: &Who, kept: &Kept) -> Kept {
    let mut kept = kept.clone();
    kept.seat(who);
    kept
}

/// Many crowds, each in several views.
fn many(mut check: impl FnMut(&Who, &Plan, i32, i32)) {
    let mut dice = Dice(0x9e37_79b9);
    for _ in 0..400 {
        let crowd = Crowd::any(&mut dice);
        let who = crowd.who();
        for _ in 0..6 {
            let width = 40 + i32::try_from(dice.below(261)).unwrap();
            let height = 6 + i32::try_from(dice.below(110)).unwrap();
            let plan = plan(&who, &Kept::default(), width, height);
            check(&who, &plan, width, height);
        }
    }
}

/// Every agent of a crowd.
fn everybody<'a>(who: &Who<'a>) -> Vec<&'a str> {
    let teams = who.teams.iter();
    let teams = teams.flat_map(|t| t.coordinator.into_iter().chain(t.workers.iter().copied()));
    let leads = who.leads.iter().copied();
    leads
        .chain(teams)
        .chain(who.alone.iter().copied())
        .collect()
}

#[test]
fn everybody_is_shown_once_and_nothing_overlaps_nor_leaves_by_the_sides() {
    many(|who, plan, width, height| {
        let mut shown: Vec<&str> = plan
            .slots
            .iter()
            .flat_map(|s| std::iter::once(s.id).chain(s.hides.iter().copied()))
            .collect();
        let mut there = everybody(who);
        shown.sort_unstable();
        there.sort_unstable();
        assert_eq!(shown, there);
        for (i, a) in plan.slots.iter().enumerate() {
            assert!(
                a.x >= 0 && a.right() <= width && a.width >= 11,
                "{width}: {a:?}"
            );
            assert!(a.y >= 0 && a.bottom() <= plan.height, "{a:?}");
            assert_eq!(a.height, plan.high);
            for b in &plan.slots[i + 1..] {
                assert!(!meet(a, b), "{width}x{height}: {a:?} {b:?}");
            }
            for &p in a.link.iter().chain(&plan.trunk) {
                assert!((0..width).contains(&p.0) && (0..plan.height).contains(&p.1));
                assert!(
                    !plan.slots.iter().any(|s| on(s, p)),
                    "{width}x{height}: {p:?} {a:?}"
                );
            }
        }
    });
}

#[test]
fn a_link_goes_from_who_is_above_to_the_card() {
    many(|_, plan, _, _| {
        for slot in &plan.slots {
            let Some(above) = slot.above.and_then(|id| plan.slot(id)) else {
                assert_eq!(slot.link, [] as [Point; 0]);
                continue;
            };
            assert!(touches(above, slot.link[0]), "{slot:?}");
            assert!(touches(slot, *slot.link.last().unwrap()), "{slot:?}");
            assert_eq!(
                slot.link.iter().collect::<HashSet<_>>().len(),
                slot.link.len()
            );
            for pair in slot.link.windows(2) {
                if close(pair[0], pair[1]) {
                    continue;
                }
                // Behind the cards of its own row, and nothing else.
                assert_eq!(pair[0].1, pair[1].1, "{slot:?}");
                let (from, to) = (pair[0].0.min(pair[1].0), pair[0].0.max(pair[1].0));
                for x in from + 1..to {
                    let over = plan.slots.iter().find(|s| on(s, (x, pair[0].1)));
                    assert_eq!(over.map(|s| (s.branch, s.y)), Some((slot.branch, slot.y)));
                }
            }
        }
    });
}

#[test]
fn links_of_two_branches_share_only_the_trunk() {
    many(|_, plan, _, _| {
        let trunk: HashSet<Point> = plan.trunk.iter().copied().collect();
        let mut owner = HashMap::new();
        for slot in &plan.slots {
            for p in slot.link.iter().filter(|p| !trunk.contains(p)) {
                assert_eq!(*owner.entry(*p).or_insert(slot.branch), slot.branch);
            }
        }
        // The trunk is one piece, from the crown down.
        for p in plan.trunk.iter().filter(|p| p.1 > plan.trunk[0].1) {
            assert!(
                trunk.contains(&(p.0, p.1 - 1))
                    || trunk.contains(&(p.0 - 1, p.1))
                    || trunk.contains(&(p.0 + 1, p.1)),
                "{p:?}"
            );
        }
    });
}

#[test]
fn the_leads_are_on_top_and_one_alone_is_over_the_trunk() {
    many(|who, plan, width, _| {
        let crown: Vec<&Slot> = plan.slots.iter().filter(|s| s.side.is_none()).collect();
        assert_eq!(crown.len(), who.leads.len());
        let under = crown.iter().map(|s| s.bottom()).max().unwrap_or(0);
        assert!(plan.slots.iter().all(|s| s.side.is_none() || s.y >= under));
        if let [lead] = crown.as_slice() {
            assert!(
                (lead.x + lead.right() - width).abs() <= 1,
                "{width}: {lead:?}"
            );
        }
    });
}

#[test]
fn a_mission_is_on_one_side_its_coordinator_next_to_the_trunk() {
    many(|who, plan, width, _| {
        for team in &who.teams {
            let Some(chief) = team.coordinator.and_then(|id| plan.slot(id)) else {
                continue;
            };
            let from = |s: &Slot| match s.side.unwrap() {
                Side::Left => width / 2 - s.right() + 1,
                Side::Right => s.x - width / 2,
            };
            assert_eq!(from(chief), 3);
            for worker in team.workers.iter().filter(|_| !chief.reduced()) {
                let slot = plan.slot(worker).unwrap();
                assert_eq!(slot.side, chief.side);
                assert!(from(slot) > from(chief) && slot.y >= chief.y);
            }
        }
        // The rows of a branch are never among those of another one of its side.
        for side in [Side::Left, Side::Right] {
            let mut rows: Vec<(i32, usize)> = plan
                .slots
                .iter()
                .filter(|s| s.side == Some(side))
                .map(|s| (s.y, s.branch))
                .collect();
            rows.sort_unstable();
            assert!(rows.is_sorted_by_key(|(_, branch)| *branch), "{rows:?}");
        }
    });
}

#[test]
fn workers_go_under_their_coordinator_when_the_side_is_narrow() {
    let crowd = Crowd::new(1, &[(true, 2)], 0);
    let who = crowd.who();
    let narrow = plan(&who, &Kept::default(), 120, 50);
    let (chief, worker) = (narrow.slot("t0").unwrap(), narrow.slot("t0w0").unwrap());
    assert_eq!((worker.x - chief.x, worker.y), (3, chief.bottom()));
    let wide = plan(&who, &Kept::default(), 140, 50);
    let (chief, worker) = (wide.slot("t0").unwrap(), wide.slot("t0w0").unwrap());
    assert_eq!((worker.x - chief.right(), worker.y), (3, chief.y));
}

#[test]
fn a_new_team_goes_to_the_lighter_side_the_largest_first() {
    let crowd = Crowd::new(1, &[(true, 1), (true, 4), (true, 2), (true, 1)], 2);
    let kept = seated(&crowd.who(), &Kept::default());
    // 5 agents on the right, then 3 and 2 on the left. At 5 each, the turn is to the
    // right, and those on their own go to the left.
    assert_eq!(kept.right, ["t1", "t3"]);
    assert_eq!(kept.left, ["t2", "t0"]);
    assert_eq!(kept.alone, Some(Side::Left));
}

#[test]
fn at_equal_weights_the_side_is_the_other_one() {
    let crowd = Crowd::new(1, &[(true, 1); 4], 0);
    let kept = seated(&crowd.who(), &Kept::default());
    assert_eq!(kept.right, ["t0", "t2"]);
    assert_eq!(kept.left, ["t1", "t3"]);
}

#[test]
fn who_comes_goes_under_and_who_goes_gives_its_room_back() {
    let mut dice = Dice(7);
    for _ in 0..300 {
        let mut crowd = Crowd::any(&mut dice);
        crowd.alone.clear();
        let kept = seated(&crowd.who(), &Kept::default());
        let before = plan(&crowd.who(), &kept, 200, 300);
        // Room enough: only the sizes may change, not the order.
        let mut more = crowd.clone();
        more.teams.push(Crew::new("new", true, dice.below(5)));
        let grown = seated(&more.who(), &kept);
        let after = plan(&more.who(), &kept, 200, 300);
        assert_eq!(plan(&more.who(), &grown, 200, 300), after);
        let but_new = |keys: &[String]| -> Vec<String> {
            keys.iter().filter(|k| *k != "new").cloned().collect()
        };
        assert_eq!(but_new(&grown.left), kept.left);
        assert_eq!(but_new(&grown.right), kept.right);
        let last = [&grown.left, &grown.right].map(|side| side.last());
        assert!(last.iter().flatten().any(|key| *key == "new"));
        // With cards of the same size, nobody has moved.
        let pairs = || before.slots.iter().map(|s| (s, after.slot(s.id).unwrap()));
        // But those nobody leads: they stay under the missions of a lead.
        let apart = !after.headings.is_empty();
        if !apart && pairs().all(|(a, b)| (a.width, a.height) == (b.width, b.height)) {
            assert!(pairs().all(|(a, b)| (a.x, a.y) == (b.x, b.y)));
        }
        assert_eq!(plan(&crowd.who(), &grown, 200, 300), before);
    }
}

#[test]
fn the_same_people_in_the_same_view_have_the_same_places() {
    many(|who, before, width, height| {
        assert_eq!(
            &plan(who, &seated(who, &Kept::default()), width, height),
            before
        );
        // Whether a team could be reduced changes nothing while nobody has to be.
        if before.slots.iter().all(|s| !s.reduced()) && before.height <= height {
            let mut busy = who.clone();
            busy.teams.iter_mut().for_each(|t| t.rest = None);
            assert_eq!(
                &plan(&busy, &seated(who, &Kept::default()), width, height),
                before
            );
        }
    });
}

/// The rows two plans have between their branches.
fn between(plan: &Plan) -> Vec<i32> {
    let mut gaps = Vec::new();
    for side in [Side::Left, Side::Right] {
        let mut last: Option<(usize, i32)> = None;
        for slot in plan.slots.iter().filter(|s| s.side == Some(side)) {
            if let Some((branch, bottom)) = last
                && branch != slot.branch
            {
                // A heading has a row of its own, and one more when rows are free.
                let headed = plan
                    .headings
                    .iter()
                    .any(|h| h.y == slot.y - 1 && (h.x..h.x + h.width).contains(&slot.x));
                let gap = slot.y - bottom;
                gaps.push(match (headed, gap) {
                    (false, gap) => gap,
                    (true, 1) => 0,
                    (true, gap) => gap - 2,
                });
            }
            let bottom = last.filter(|l| l.0 == slot.branch).map_or(0, |l| l.1);
            last = Some((slot.branch, slot.bottom().max(bottom)));
        }
    }
    gaps
}

#[test]
fn slots_are_as_tall_as_the_view_allows() {
    many(|_, plan, _, height| {
        assert!((3..=13).contains(&plan.high));
        let gaps = between(plan);
        if plan.high > 3 {
            assert!(plan.height <= height);
            assert!(gaps.iter().all(|g| *g == 1), "{gaps:?}");
        }
        assert!(gaps.iter().all(|g| *g == gaps[0] && (0..=1).contains(g)));
        // One row more for each would not fit, with the same columns.
        let tops: HashSet<i32> = plan.slots.iter().map(|s| s.y).collect();
        if plan.height <= height && plan.high < 13 && !tops.is_empty() {
            let tall = |side: Option<Side>| {
                let ys = plan
                    .slots
                    .iter()
                    .filter(|s| s.side.is_none() || s.side == side);
                let rows: HashSet<i32> = ys.map(|s| s.y).collect();
                i32::try_from(rows.len()).unwrap()
            };
            let end = |side| {
                let own = plan
                    .slots
                    .iter()
                    .filter(|s| s.side.is_none() || s.side == side);
                own.map(Slot::bottom).max().unwrap_or(0)
            };
            let sides = [Some(Side::Left), Some(Side::Right)];
            assert!(
                sides
                    .iter()
                    .any(|s| end(*s) + tall(*s) > height
                        || plan.high == 3 && gaps.first() == Some(&0)),
                "{height}: {plan:?}"
            );
        }
    });
}

#[test]
fn cards_are_as_wide_as_suggested_where_there_is_room() {
    many(|_, plan, width, _| {
        for slot in plan.slots.iter().filter(|s| s.side.is_some()) {
            assert!(slot.width <= 60);
            assert!(
                slot.width >= 30 || width < 2 * (2 + 3 + 30) + 2,
                "{width}: {slot:?}"
            );
        }
    });
}

#[test]
fn teams_at_rest_are_reduced_the_longest_first_and_only_as_many_as_needed() {
    let mut crowd = Crowd::new(1, &[(true, 4); 6], 0);
    for (i, team) in crowd.teams.iter_mut().enumerate() {
        team.rest = [None, Some(50), Some(10), Some(30), None, Some(20)][i];
    }
    let who = crowd.who();
    let all = Kept {
        right: (0..6).map(|i| format!("t{i}")).collect(),
        ..Kept::default()
    };
    let mut before = 0;
    for height in (10..130).rev() {
        let plan = plan(&who, &all, 120, height);
        let reduced: Vec<&str> = plan
            .slots
            .iter()
            .filter(|s| s.reduced())
            .map(|s| s.id)
            .collect();
        let mut order = vec!["t2", "t5", "t3", "t1"];
        order.truncate(reduced.len());
        order.sort_unstable();
        assert_eq!(reduced, order, "{height}");
        assert!(reduced.len() >= before);
        before = reduced.len();
        // 3 rows for the lead, then 3 for each card.
        let rows = |n: usize| 3 + 3 * (30 - 4 * n);
        let needed = (0..4).find(|n| rows(*n) <= usize::try_from(height).unwrap());
        assert_eq!(reduced.len(), needed.unwrap_or(4), "{height}");
    }
    assert_eq!(before, 4);
}

#[test]
fn a_reduced_team_is_shown_by_its_coordinator() {
    let mut crowd = Crowd::new(1, &[(true, 5), (true, 5)], 0);
    crowd.teams[0].rest = Some(1);
    let who = crowd.who();
    let plan = plan(&who, &Kept::default(), 100, 18);
    let chief = plan.slot("t0").unwrap();
    assert!(chief.reduced());
    assert_eq!(chief.hides.len(), 5);
    assert_eq!(plan.slot("t0w3"), Some(chief));
    assert!(!plan.slot("t1").unwrap().reduced());
}

#[test]
fn a_plan_too_tall_is_scrolled_up_and_down_only() {
    many(|who, plan, _, height| {
        if plan.height <= height {
            return;
        }
        assert_eq!(plan.high, 3);
        // On a side that is too tall, whoever could give rows back did.
        for side in [Side::Left, Side::Right] {
            let own = || plan.slots.iter().filter(|s| s.side == Some(side));
            if own().map(Slot::bottom).max().unwrap_or(0) <= height {
                continue;
            }
            for team in who.teams.iter().filter(|t| t.rest.is_some()) {
                let Some(chief) = team.coordinator.and_then(|id| plan.slot(id)) else {
                    continue;
                };
                let under = own().any(|s| s.branch == chief.branch && s.y > chief.y);
                assert!(chief.side != Some(side) || chief.reduced() || !under);
            }
        }
    });
}

const WAYS: [Way; 4] = [Way::Up, Way::Down, Way::Left, Way::Right];

#[test]
fn every_agent_is_reached_from_any_other() {
    many(|_, plan, width, height| {
        // From each one to the first, and from the first to each one.
        let Some(first) = plan.slots.first() else {
            return;
        };
        let ids: Vec<&str> = plan.slots.iter().map(|s| s.id).collect();
        let next = |id: &str| {
            WAYS.into_iter()
                .filter_map(|w| plan.walk(id, w))
                .collect::<Vec<_>>()
        };
        let steps: HashMap<&str, Vec<&str>> = ids.iter().map(|id| (*id, next(id))).collect();
        let mut back: HashMap<&str, Vec<&str>> = HashMap::new();
        for (from, all) in &steps {
            for to in all {
                assert_ne!(from, to);
                back.entry(to).or_default().push(from);
            }
        }
        for graph in [&steps, &back] {
            let mut seen = HashSet::from([first.id]);
            let mut left = vec![first.id];
            while let Some(id) = left.pop() {
                for to in graph.get(id).into_iter().flatten() {
                    if seen.insert(to) {
                        left.push(to);
                    }
                }
            }
            assert_eq!(seen.len(), ids.len(), "{width}x{height}: {plan:?}");
        }
    });
}

#[test]
fn arrows_go_where_they_point() {
    many(|_, plan, _, _| {
        for slot in &plan.slots {
            for way in WAYS {
                let Some(to) = plan.walk(slot.id, way).and_then(|id| plan.slot(id)) else {
                    continue;
                };
                match way {
                    // Off the crown, to that side of the trunk.
                    Way::Left | Way::Right if slot.side.is_none() && to.side.is_some() => {
                        assert_eq!(to.side == Some(Side::Left), way == Way::Left);
                    }
                    Way::Up => assert!(to.y < slot.y),
                    Way::Down => assert!(to.y > slot.y),
                    // Under its coordinator, a worker is a little further out.
                    Way::Left => assert!(to.x < slot.x || to.right() < slot.right()),
                    Way::Right => assert!(to.x > slot.x || to.right() > slot.right()),
                }
                if matches!(way, Way::Up | Way::Down) {
                    assert!(to.side == slot.side || to.side.is_none() || slot.side.is_none());
                }
            }
        }
    });
}

#[test]
fn arrows_follow_the_branches() {
    use Way::{Down, Left, Right, Up};
    let crowd = Crowd::new(1, &[(true, 6), (true, 3), (true, 0)], 0);
    let who = crowd.who();
    // t0 on the right; t1 then t2 on the left; two workers in a row.
    let plan = plan(&who, &Kept::default(), 280, 40);
    let go = |id: &str, ways: &[Way]| {
        ways.iter().fold(id.to_owned(), |id, w| {
            plan.walk(&id, *w).unwrap_or("nobody").to_owned()
        })
    };
    assert_eq!(go("lead0", &[Down]), "t0");
    assert_eq!(go("lead0", &[Left]), "t1");
    assert_eq!(go("lead0", &[Right]), "t0");
    assert_eq!(go("lead0", &[Up]), "nobody");
    assert_eq!(go("t0", &[Right]), "t0w0");
    assert_eq!(go("t0", &[Right, Right]), "t0w1");
    assert_eq!(go("t0w1", &[Right]), "nobody");
    assert_eq!(go("t0w1", &[Down]), "t0w3");
    assert_eq!(go("t0w3", &[Left, Left]), "t0");
    assert_eq!(go("t0w3", &[Down]), "t0w5");
    assert_eq!(go("t0w5", &[Down]), "nobody");
    assert_eq!(go("t0", &[Left]), "t1");
    assert_eq!(go("t1", &[Left]), "t1w0");
    // Row by row: the second row of t1 has only its third worker.
    assert_eq!(go("t2", &[Up]), "t1w2");
    assert_eq!(go("t2", &[Up, Up]), "t1w0");
    assert_eq!(go("t1w1", &[Up]), "lead0");
}

// ---- what a card says --------------------------------------------------------

/// The ranking as it was decided, written apart from the code: what each thing is,
/// and how many lines of it there are up to there.
fn ranked(known: &Known) -> Vec<(What, usize)> {
    let mut all = Vec::new();
    let asks = known.question > 0;
    if asks {
        all.push((What::Question, 1));
    }
    if known.feedback {
        all.push((What::Feedback, 1));
    }
    if known.question > 1 {
        all.push((What::Question, 2));
    }
    let goal = known.mission && known.purpose > 0 && !asks;
    if goal {
        all.push((What::Goal, 1));
    }
    let late = goal || asks;
    if known.doing > 0 && !late {
        all.push((What::Doing, 1));
    }
    if known.diff {
        all.push((What::Diff, 1));
    }
    if known.doing > 0 && late && known.mission {
        all.push((What::Doing, 1));
    }
    if known.counts {
        all.push((What::Counts, 1));
    }
    if known.doing > 1 && (known.mission || !asks) {
        all.push((What::Doing, 2));
    }
    if known.purpose > 0 && !goal {
        all.push((What::Purpose, 1));
    }
    for (what, there) in [
        (What::Branch, known.branch),
        (What::Gauge, known.percent),
        (What::Model, known.model),
        (What::Curve, known.curve),
    ] {
        if there {
            all.push((what, 1));
        }
    }
    if known.purpose > 1 {
        let what = if goal { What::Goal } else { What::Purpose };
        all.push((what, 2));
    }
    all
}

/// Everything that can be known, in every mix.
fn every(mut check: impl FnMut(&Known)) {
    for bits in 0..2048u32 {
        let bit = |n: u32| bits >> n & 1 == 1;
        let texts = [0, 1, 3].map(|q| [0, 1, 2].map(|d| [0, 1, 3, 5].map(|p| (q, d, p))));
        for (question, doing, programs) in texts.into_iter().flatten().flatten() {
            check(&Known {
                mission: bit(0),
                question,
                feedback: bit(10),
                doing,
                purpose: usize::from(bit(1)) + usize::from(bit(9)),
                counts: bit(2),
                diff: bit(3),
                percent: bit(4),
                branch: bit(5),
                model: bit(6),
                curve: bit(7),
                programs: if bit(8) { programs } else { 0 },
            });
        }
    }
}

#[test]
fn what_is_left_out_always_comes_after_what_is_kept() {
    every(|known| {
        for rows in 3..=13 {
            let card = said(known, rows);
            let mut missing = false;
            for (what, lines) in ranked(known) {
                let own = card.inside.iter().find(|(w, _)| *w == what);
                let there = own.is_some_and(|(_, n)| *n >= lines);
                assert!(!(there && missing), "{rows}: {what:?} {known:?} {card:?}");
                // A question that lost its second line is still there.
                missing |= !there;
            }
        }
    });
}

#[test]
fn a_question_is_never_left_out_and_no_row_is_lost() {
    every(|known| {
        let whole = said(known, 99);
        for rows in 3..=13 {
            let card = said(known, rows);
            assert_eq!(card.has(What::Question), known.question > 0);
            // At three rows, only a question goes before an opinion asked for.
            let alone = rows == 3 && known.question > 0;
            assert_eq!(card.has(What::Feedback), known.feedback && !alone);
            assert!(card.height() + card.under <= rows);
            assert!(card.inside.iter().all(|(_, lines)| *lines > 0));
            assert_eq!(card.under + card.counted, known.programs);
            assert!(card.under <= 3);
            // A short card is a tall one cut from below.
            let what = |card: &super::lines::Said| -> Vec<What> {
                card.inside.iter().map(|(w, _)| *w).collect()
            };
            assert!(what(&whole).starts_with(&what(&card)));
            // The percentage is said once.
            assert!(!(card.has(What::Gauge) && card.beside_percent().is_some()));
            if card.height() + card.under < rows && card != whole {
                // One row is free under what it runs, and only there.
                assert_eq!(card.height() + card.under, rows - 1, "{rows}: {known:?}");
                assert!(rows > 6 && card.under > 0, "{rows}: {known:?}");
            }
        }
    });
}

#[test]
fn a_row_is_free_under_what_runs_unless_a_program_or_a_question_needs_it() {
    use What::{Diff, Doing, Feedback, Purpose, Question};
    every(|known| {
        for rows in 7..=13 {
            let card = said(known, rows);
            if card.under == 0 || card.height() + card.under < rows {
                continue;
            }
            // Every row is taken: a program would have been left out.
            let one_less = Known {
                programs: card.under - 1,
                ..*known
            };
            assert_eq!(
                said(&one_less, rows).inside,
                card.inside,
                "{rows} {known:?}"
            );
        }
    });
    let agent = Known {
        question: 2,
        feedback: true,
        doing: 1,
        purpose: 1,
        diff: true,
        programs: 1,
        ..Known::default()
    };
    let of = |known: &Known, rows| (said(known, rows).inside, said(known, rows).under);
    // Six rows are full, and the seventh is the free one.
    let six = (vec![(Question, 2), (Feedback, 1)], 1);
    assert_eq!(of(&agent, 6), six);
    assert_eq!(of(&agent, 7), six);
    let eight = (vec![(Question, 2), (Feedback, 1), (Diff, 1)], 1);
    assert_eq!(of(&agent, 8), eight);
    let works = Known {
        question: 0,
        feedback: false,
        ..agent
    };
    let all = vec![(Doing, 1), (Diff, 1), (Purpose, 1)];
    assert_eq!(of(&works, 6), (all.clone(), 1));
    assert_eq!(of(&works, 7), (all, 1));
    // The last line that fits is a second program: it takes the row.
    let two = Known {
        doing: 2,
        programs: 2,
        ..works
    };
    assert_eq!(of(&two, 7), (vec![(Doing, 2), (Diff, 1)], 2));
}

#[test]
fn more_rows_never_say_less() {
    every(|known| {
        for rows in 3..13 {
            let (less, more) = (said(known, rows), said(known, rows + 1));
            assert!(more.under >= less.under);
            for (what, lines) in &less.inside {
                let own = more.inside.iter().find(|(w, _)| w == what);
                assert!(own.is_some_and(|(_, n)| n >= lines), "{known:?} {rows}");
            }
        }
    });
}

#[test]
fn the_percentage_never_goes_before_what_the_agent_does() {
    use What::{Branch, Counts, Diff, Doing, Gauge, Purpose};
    let agent = Known {
        doing: 1,
        purpose: 1,
        percent: true,
        branch: true,
        ..Known::default()
    };
    let of = |known: &Known, rows| {
        let card = said(known, rows);
        let what: Vec<What> = card.inside.iter().map(|(w, _)| *w).collect();
        (what, card.beside_percent())
    };
    // Right of the diff, whatever else there is.
    let diff = Known {
        diff: true,
        counts: true,
        ..agent
    };
    assert_eq!(of(&diff, 4), (vec![Doing, Diff], Some(Diff)));
    assert_eq!(of(&diff, 5), (vec![Doing, Diff, Counts], Some(Diff)));
    // Without a diff, right of the count.
    let counts = Known {
        diff: false,
        ..diff
    };
    assert_eq!(of(&counts, 3), (vec![Doing], None));
    assert_eq!(of(&counts, 4), (vec![Doing, Counts], Some(Counts)));
    // Without either, on its own line, after what it is for and where.
    assert_eq!(of(&agent, 5), (vec![Doing, Purpose, Branch], None));
    let own = vec![Doing, Purpose, Branch, Gauge];
    assert_eq!(of(&agent, 6), (own, None));
}

#[test]
fn a_card_at_every_height() {
    use What::{
        Branch, Counts, Curve, Diff, Doing, Feedback, Gauge, Goal, Model, Purpose, Question,
    };
    let worker = Known {
        doing: 2,
        purpose: 2,
        diff: true,
        percent: true,
        branch: true,
        model: true,
        curve: true,
        programs: 5,
        ..Known::default()
    };
    let of = |known: &Known, rows| {
        let card = said(known, rows);
        let what: Vec<What> = card.inside.iter().map(|(w, _)| *w).collect();
        (what, card.under, card.counted)
    };
    assert_eq!(of(&worker, 3), (vec![Doing], 0, 5));
    assert_eq!(of(&worker, 4), (vec![Doing], 1, 4));
    assert_eq!(of(&worker, 5), (vec![Doing, Diff], 1, 4));
    assert_eq!(said(&worker, 6).inside, [(Doing, 2), (Diff, 1)]);
    assert_eq!(of(&worker, 7), (vec![Doing, Diff], 2, 3));
    assert_eq!(of(&worker, 8), (vec![Doing, Diff], 3, 2));
    // From here a row is free under what it runs.
    assert_eq!(of(&worker, 9), (vec![Doing, Diff], 3, 2));
    assert_eq!(of(&worker, 10), (vec![Doing, Diff, Purpose], 3, 2));
    let most = vec![Doing, Diff, Purpose, Branch, Gauge, Model];
    assert_eq!(of(&worker, 13), (most, 3, 2));
    let quiet = Known {
        programs: 0,
        ..worker
    };
    let all = vec![Doing, Diff, Purpose, Branch, Gauge, Model, Curve];
    assert_eq!(of(&quiet, 13), (all, 0, 0));
    let mission = Known {
        mission: true,
        counts: true,
        branch: false,
        programs: 0,
        ..worker
    };
    assert_eq!(of(&mission, 3), (vec![Goal], 0, 0));
    assert_eq!(of(&mission, 5), (vec![Goal, Diff, Doing], 0, 0));
    assert_eq!(of(&mission, 6), (vec![Goal, Diff, Doing, Counts], 0, 0));
    let asks = Known {
        question: 3,
        ..worker
    };
    assert_eq!(said(&asks, 3).inside, [(Question, 1)]);
    assert_eq!(said(&asks, 4).inside, [(Question, 2)]);
    assert_eq!(of(&asks, 6), (vec![Question, Diff], 1, 4));
    let opinion = Known {
        feedback: true,
        ..worker
    };
    assert_eq!(of(&opinion, 3), (vec![Feedback], 0, 5));
    assert_eq!(of(&opinion, 4), (vec![Feedback, Doing], 0, 5));
    assert_eq!(of(&opinion, 6), (vec![Feedback, Doing, Diff], 1, 4));
    let both = Known {
        feedback: true,
        ..asks
    };
    assert_eq!(said(&both, 3).inside, [(Question, 1)]);
    assert_eq!(said(&both, 4).inside, [(Question, 1), (Feedback, 1)]);
    assert_eq!(said(&both, 5).inside, [(Question, 2), (Feedback, 1)]);
}

// ---- drawings ----------------------------------------------------------------

/// A plan as text: frames with the name inside, links and trunk.
fn drawn(plan: &Plan, width: i32) -> String {
    let at = |n: i32| usize::try_from(n).unwrap();
    let mut rows = vec![vec![' '; at(width)]; at(plan.height)];
    let mut put = |(x, y): Point, c: char| rows[at(y)][at(x)] = c;
    for slot in &plan.slots {
        for &p in &slot.link {
            put(p, '·');
        }
    }
    for &p in &plan.trunk {
        put(p, '┃');
    }
    for slot in &plan.slots {
        let (right, bottom) = (slot.right() - 1, slot.bottom() - 1);
        for x in slot.x..=right {
            put((x, slot.y), '─');
            put((x, bottom), '─');
        }
        for y in slot.y..=bottom {
            put((slot.x, y), '│');
            put((right, y), '│');
        }
        put((slot.x, slot.y), '╭');
        put((right, slot.y), '╮');
        put((slot.x, bottom), '╰');
        put((right, bottom), '╯');
        let hides = slot.hides.len();
        let name = if hides > 0 {
            format!("{} +{hides}", slot.id)
        } else {
            slot.id.to_owned()
        };
        for (x, c) in (slot.x + 2..right).zip(name.chars()) {
            put((x, slot.y + 1), c);
        }
    }
    let lines = rows
        .iter()
        .map(|r| r.iter().collect::<String>().trim_end().to_owned());
    lines.collect::<Vec<_>>().join("\n")
}

#[test]
fn a_wide_view_drawn() {
    let crowd = Crowd::new(1, &[(true, 3), (true, 2), (true, 1)], 1);
    insta::assert_snapshot!(drawn(&plan(&crowd.who(), &Kept::default(), 210, 21), 210));
}

#[test]
fn a_narrow_view_drawn() {
    let mut crowd = Crowd::new(1, &[(true, 2), (true, 2), (true, 3), (false, 1)], 1);
    for (i, since) in [30, 20, 10].into_iter().enumerate() {
        // t2 is at rest for longest, but its side fits.
        crowd.teams[i].rest = Some(since);
    }
    insta::assert_snapshot!(drawn(&plan(&crowd.who(), &Kept::default(), 80, 23), 80));
}

#[test]
fn several_leads_drawn() {
    let mut crowd = Crowd::new(3, &[(true, 1), (true, 1), (false, 2)], 0);
    crowd.teams[1].lead = Some(2);
    insta::assert_snapshot!(drawn(&plan(&crowd.who(), &Kept::default(), 140, 20), 140));
}

/// `cargo nextest run --release -p volee-tui trunk::tests::the_cost --run-ignored only
/// --no-capture` says what a plan costs.
#[test]
#[ignore = "a measure, to be read in a release build"]
fn the_cost_of_a_plan() {
    let mut teams = vec![(true, 1); 6];
    teams.extend([(true, 2); 6]);
    let mut crowd = Crowd::new(1, &teams, 0);
    for (i, team) in crowd.teams.iter_mut().enumerate() {
        team.rest = (i % 2 == 0).then(|| i64::try_from(i).unwrap());
    }
    let who = crowd.who();
    for (width, height) in [(280, 84), (200, 56), (120, 40)] {
        let from = std::time::Instant::now();
        for _ in 0..10_000 {
            std::hint::black_box(plan(
                std::hint::black_box(&who),
                &Kept::default(),
                width,
                height,
            ));
        }
        println!("{width}x{height}: {:?} a plan", from.elapsed() / 10_000);
    }
}

#[test]
fn a_lineage_is_what_is_under_a_lead_or_the_way_up_to_it() {
    let mut crowd = Crowd::new(2, &[(true, 2), (true, 1), (false, 1)], 1);
    crowd.teams[1].lead = Some(1);
    let of = |crowd: &Crowd, id: &str| -> Vec<String> {
        let who = crowd.who();
        let plan = plan(&who, &Kept::default(), 200, 56);
        let mut found: Vec<String> = plan.lineage(id).into_iter().map(str::to_owned).collect();
        found.sort();
        found
    };
    let expected = ["lead0", "t0", "t0w0", "t0w1", "t2w0"];
    assert_eq!(of(&crowd, "lead0"), expected);
    assert_eq!(of(&crowd, "lead1"), ["lead1", "t1", "t1w0"]);
    assert_eq!(of(&crowd, "t0"), ["lead0", "t0"]);
    assert_eq!(of(&crowd, "t1w0"), ["lead1", "t1", "t1w0"]);
    assert_eq!(of(&crowd, "t2w0"), ["lead0", "t2w0"]);
    let nobody: [&str; 0] = [];
    assert_eq!(of(&crowd, "own0"), nobody);
    assert_eq!(of(&crowd, "nobody"), nobody);
    // Nobody leads that one: there is nothing to follow.
    crowd.teams[1].lead = None;
    assert_eq!(of(&crowd, "t1w0"), nobody);
    // With one lead, the tree says it.
    let alone = Crowd::new(1, &[(true, 2)], 0);
    assert_eq!(of(&alone, "lead0"), nobody);
    assert_eq!(of(&alone, "t0w0"), nobody);
}

/// The same rule in the cards: the first mission of somebody who has sessions on their own
/// takes the half they are not on, whichever it is, and they do not move.
#[test]
fn the_first_mission_is_on_the_half_the_sessions_on_their_own_are_not_on() {
    for own in [None, Some(Side::Left), Some(Side::Right)] {
        let before = Kept {
            alone: own,
            ..Kept::default()
        };
        let alone = seated(&Crowd::new(1, &[], 2).who(), &before);
        let own = alone.alone.expect("they have a side");
        let kept = seated(&Crowd::new(1, &[(true, 1)], 2).who(), &alone);
        assert_eq!(kept.alone, Some(own));
        assert_eq!(kept.side_of("t0"), Some(own.other()));
        // With nobody on their own, the right half first, as before.
        let free = seated(&Crowd::new(1, &[(true, 1)], 0).who(), &before);
        assert_eq!(free.side_of("t0"), Some(Side::Right));
    }
}

/// What a real machine did: eight sessions on their own, three of them that become the
/// coordinators of a mission one after the other, then the others its agents.
#[test]
fn missions_that_come_one_by_one_beside_sessions_on_their_own_are_on_both_sides() {
    let mut kept = Kept::default();
    let steps: [(&[(bool, usize)], usize); 5] = [
        (&[], 8),
        (&[(true, 0)], 7),
        (&[(true, 0), (true, 0)], 6),
        (&[(true, 0), (true, 0), (true, 0)], 5),
        (&[(true, 0), (true, 0), (true, 5)], 0),
    ];
    for (teams, alone) in steps {
        kept = seated(&Crowd::new(1, teams, alone).who(), &kept);
    }
    assert_eq!(
        (kept.left.as_slice(), kept.right.as_slice()),
        (
            ["t0".to_owned(), "t2".to_owned()].as_slice(),
            ["t1".to_owned()].as_slice()
        )
    );
    // Whoever has a side keeps it, however many sessions come on their own.
    let more = seated(&Crowd::new(1, steps[4].0, 30).who(), &kept);
    assert_eq!(more, kept);
}
