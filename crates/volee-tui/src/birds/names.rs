//! The names, on the lines the tree keeps for them. A name can be read or it is not there: the
//! bottom line says the one of the bird chosen, in full.

use unicode_width::{UnicodeWidthChar as _, UnicodeWidthStr as _};

use super::flock::State;
use super::look::Rank;
use super::oak::{Name, Seat};
use super::paint::{Ink, hue, round};
use super::scene::{Bird, Scene};

/// A name, where it is written.
pub(crate) struct Label<'a> {
    /// `None`: the mission of a coordinator that is not there.
    pub(crate) bird: Option<&'a Bird>,
    pub(crate) text: String,
    pub(crate) ink: Ink,
    pub(crate) x: i32,
    pub(crate) row: i32,
    /// On dark wood, as on a plate.
    pub(crate) plate: bool,
    /// It waits for the person, or somebody folded in its nest does.
    pub(crate) calls: bool,
}

impl Label<'_> {
    pub(crate) fn wide(&self) -> i32 {
        self.text.width() as i32
    }
}

/// A name that has less room than this is not cut: what is left would say nothing.
pub(super) const LEAST: usize = 8;

/// The columns a mission may take past its room, away from the trunk, to have its whole name.
const LEAN: usize = 2;

/// How far a name goes to be on no wood: a mission nobody coordinates away from the trunk, any other name
/// to either side, where it is still under its bird.
const ASIDE: (i32, i32) = (20, 4);

/// A name that looks for its place.
struct Tag<'a> {
    name: &'a Name,
    bird: Option<&'a Bird>,
    /// Its whole name first, then shorter ones.
    forms: Vec<&'a str>,
    /// It says which mission this is.
    sign: bool,
    mission: Option<usize>,
    ink: Ink,
    calls: bool,
}

pub(crate) fn labels(scene: &Scene) -> Vec<Label<'_>> {
    let mut tags: Vec<Tag<'_>> = scene
        .names()
        .filter(|n| !scene.is_taken(n))
        .filter_map(|n| tag(scene, n))
        .collect();
    // Who is chosen, then who needs the person, then the ranks.
    tags.sort_by_key(|t| {
        let picked = t
            .bird
            .is_some_and(|b| scene.selected.as_ref() == Some(&b.id));
        (!t.name.first, !picked, !t.calls)
    });
    // One mission says its names one way: whole, or all without what they share.
    let tight: Vec<usize> = tags
        .iter()
        .filter(|t| !t.sign && t.forms[0].width() > room(t.name))
        .filter_map(|t| t.mission)
        .collect();
    let mut out: Vec<Label<'_>> = Vec::new();
    for t in &tags {
        let short = t.mission.is_some_and(|m| tight.contains(&m));
        let most = room(t.name);
        let forms = if t.sign || !short {
            &t.forms[..]
        } else {
            &t.forms[1..]
        };
        let leans = leaning(scene, &tags, t);
        let whole = match leans {
            Some(_) => t.forms.first(),
            None => forms.iter().find(|f| f.width() <= most),
        };
        let text = match (whole, forms.last()) {
            (Some(text), _) => (*text).to_owned(),
            (None, Some(last)) if most >= LEAST => ends(last, most),
            _ => continue,
        };
        // Two names cut into the same one would lie.
        if out.iter().any(|l| l.text == text) && text.contains('…') {
            continue;
        }
        let wide = text.width() as i32;
        let centred = round(t.name.x - f64::from(wide) / 2.) as i32;
        let x = leans.unwrap_or(centred);
        let x = x.min(scene.plan.w - wide).max(0);
        let free = |&(x, row): &(i32, i32)| {
            let meets =
                |l: &Label<'_>| l.row == row && x < l.x + l.wide() + 1 && x + wide > l.x - 1;
            row < scene.rows() && !out.iter().any(meets)
        };
        let place = beside_wood(scene, &tags, t, x, wide).filter(free);
        let Some((x, row)) = place.or(Some((x, t.name.row)).filter(free)) else {
            continue;
        };
        out.push(Label {
            bird: t.bird,
            text,
            ink: t.ink,
            x,
            row,
            plate: t.name.plate,
            calls: t.calls,
        });
    }
    out
}

/// Where the whole name of a mission starts when only a column or two are missing: it ends on the
/// trunk's side where its room does, and goes past it on the other, if no other name is there.
fn leaning(scene: &Scene, tags: &[Tag<'_>], t: &Tag<'_>) -> Option<i32> {
    let (wide, most) = (t.forms[0].width(), room(t.name));
    if !t.sign || !(most + 1..=most + LEAN).contains(&wide) {
        return None;
    }
    let past = (wide - most) as f64;
    let trunk = f64::from(scene.plan.w) / 2.;
    let away = if t.name.x < trunk { -1. } else { 1. };
    let x = round(t.name.x + away * past / 2. - wide as f64 / 2.) as i32;
    let end = x + wide as i32;
    let free = tags
        .iter()
        .filter(|o| o.name.id != t.name.id && o.name.row == t.name.row)
        .all(|o| {
            // The most it can take there.
            let half = o.forms[0].width().min(room(o.name)) as f64 / 2.;
            f64::from(end) + 1. < o.name.x - half || f64::from(x) - 1. > o.name.x + half
        });
    (free && x >= 0 && end <= scene.plan.w).then_some(x)
}

/// Where a name that would start at `x` on wood or on a scarf goes: where the fewest letters are on some,
/// none as a rule, then the nearest. The tree and the birds stay. `None`: it is well where it is, or
/// nowhere is better. Where the others are when nothing moved them is what counts, so that no choice of
/// the person moves a name.
fn beside_wood(
    scene: &Scene,
    tags: &[Tag<'_>],
    t: &Tag<'_>,
    x: i32,
    wide: i32,
) -> Option<(i32, i32)> {
    let plan = scene.named();
    if t.name.plate || plan.on_wood(x, t.name.row, wide).0 == 0 {
        return None;
    }
    let away = if t.name.x < f64::from(plan.w) / 2. {
        -1
    } else {
        1
    };
    let (rows, out, back) = match t.bird {
        None => (0..=5, ASIDE.0, ASIDE.1),
        Some(_) if t.sign => (0..=2, ASIDE.0 / 2, ASIDE.1),
        Some(_) => (0..=0, ASIDE.1, ASIDE.1),
    };
    let named = |&(x, row): &(i32, i32)| {
        let (left, right) = (f64::from(x) - 1., f64::from(x + wide) + 1.);
        tags.iter().any(|o| {
            let half = o.forms[0].width().min(room(o.name)) as f64 / 2.;
            let there = o.name.row == row && o.name.id != t.name.id;
            there && left < o.name.x + half && right > o.name.x - half
        })
    };
    let near = |&(x, row): &(i32, i32)| {
        let sides = (f64::from(x) - 1., f64::from(x + wide) + 1.);
        let rows = (f64::from(row * 2), f64::from(row * 2 + 2));
        let others = plan.seats.iter().filter(|(id, _)| **id != t.name.id);
        others
            .map(|(_, s)| nearness(s, sides, rows))
            .max()
            .unwrap_or(0)
    };
    let inside = |&(x, row): &(i32, i32)| x >= 0 && x + wide <= plan.w && row < scene.rows();
    let on = plan.on_wood(x, t.name.row, wide).0;
    let places =
        rows.flat_map(|down| (-back..=out).map(move |n| (x + away * n, t.name.row + down)));
    // What a place must be under: at first, better than where it is.
    let (mut least, mut best) = ((on, 0, i32::MIN, i32::MIN), None);
    for (at, row) in places.filter(inside) {
        let (all, _) = plan.on_wood(at, row, wide);
        let (_, touched) = plan.on_wood(at - 1, row, wide + 2);
        let far = (at - x).abs() + (row - t.name.row) * 2;
        // This is done for each frame. Who is near takes the longest to know, and only makes a place
        // worse: it is not asked where a better one is known.
        if (all, touched, far, at) >= least || named(&(at, row)) {
            continue;
        }
        let near = near(&(at, row));
        let cost = (all + 3 * near, touched, far, at);
        if near < 2 && cost < least {
            (least, best) = (cost, Some((at, row)));
        }
    }
    best
}

/// How near a bird is: 0 out of its reach, 1 where only a crest, a wing or what its nest holds may come, 2
/// where it is, itself or its nest. Its head and its nest are away from the trunk, its tail towards it,
/// lower.
fn nearness(s: &Seat, (left, right): (f64, f64), (top, low): (f64, f64)) -> usize {
    let u = s.size;
    let front = s
        .nest
        .map_or(9. * u, |n| ((n.x - s.x).abs() + 12. * n.size).max(9. * u));
    let meets = |from: f64, to: f64, high: f64, deep: f64| {
        let ends = (s.x + f64::from(s.dir) * from, s.x + f64::from(s.dir) * to);
        let (from, to) = (ends.0.min(ends.1), ends.0.max(ends.1));
        left < to && right > from && low > s.y - high && top < s.y + deep
    };
    let tail = |far: f64, high: f64| meets(-far * u, -2. * u, high, 5. * u);
    let head = meets(-5. * u, 2. * u, 14.5 * u, 1.) || meets(2. * u, 9. * u, 17. * u, 1.);
    if head || meets(0., front, 9. * u, 1.) || tail(12., 9. * u) {
        2
    } else {
        let above = meets(-6. * u, 10. * u, 23.5 * u, 1.) || meets(0., front, 14. * u, 1.);
        usize::from(above || tail(18., 12. * u))
    }
}

fn room(name: &Name) -> usize {
    usize::try_from(name.most).unwrap_or(0)
}

fn tag<'a>(scene: &'a Scene, name: &'a Name) -> Option<Tag<'a>> {
    let signs = |n: usize| scene.signs[n].iter().map(String::as_str).collect();
    if let Some(b) = scene.birds.iter().find(|b| b.id == name.id && !b.parting) {
        let sign = b.mission.filter(|_| b.rank == Rank::Coordinator);
        let folded = |w: &&Bird| w.group == b.group && !w.parting && scene.has_no_name(w);
        let mut team = scene.birds.iter().filter(folded);
        let calls =
            b.state == State::Waiting || sign.is_some() && team.any(|w| w.state == State::Waiting);
        return says_something(&b.name).then(|| Tag {
            name,
            bird: Some(b),
            forms: sign.map_or_else(|| vec![b.name.as_str(), &b.short], signs),
            sign: sign.is_some(),
            mission: b.mission,
            ink: if calls { hue::RED } else { ink_of(b) },
            calls,
        });
    }
    // A mission without its coordinator still has its name.
    let n = scene.missions().iter().position(|m| m.id == name.id)?;
    let mission = &scene.missions()[n];
    let calls = folded_calls(scene, &mission.id);
    let mut folded = scene
        .birds
        .iter()
        .filter(|b| b.group == mission.id && !b.parting && scene.has_no_name(b));
    if mission.name.is_empty() {
        // Sessions outside a mission, all in one nest: nothing else says who they are.
        let one = folded.next()?;
        let alone = folded.next().is_none() && says_something(&one.name);
        return Some(Tag {
            name,
            bird: None,
            forms: if alone {
                vec![&*one.name, &*one.short]
            } else {
                vec!["no mission"]
            },
            sign: false,
            mission: Some(n),
            ink: if calls { hue::RED } else { hue::SOFT },
            calls,
        });
    }
    says_something(&mission.name).then(|| Tag {
        name,
        bird: None,
        forms: signs(n),
        sign: true,
        mission: Some(n),
        ink: if calls { hue::RED } else { mission.ribbon() },
        calls,
    })
}

/// Somebody folded in the nest of this bough waits for the person.
fn folded_calls(scene: &Scene, group: &str) -> bool {
    let mut team = scene
        .birds
        .iter()
        .filter(|b| b.group == group && !b.parting);
    team.any(|b| b.state == State::Waiting && scene.has_no_name(b))
}

/// A name with no letter and no digit, as `_`, is written under no bird.
fn says_something(name: &str) -> bool {
    name.chars().any(char::is_alphanumeric)
}

/// The colour of what a bird needs.
fn ink_of(b: &Bird) -> Ink {
    match (b.rank, b.state) {
        (_, State::Waiting) => hue::RED,
        (_, State::Blocked) => hue::PEACH,
        (Rank::Coordinator, _) => b.scarf.unwrap_or(hue::SOFT),
        (_, State::Finished) => hue::YELLOW,
        (_, State::Published) => hue::TEAL,
        _ => hue::SOFT,
    }
}

/// `text` in at most `most` columns.
pub(crate) fn shorten(text: &str, most: usize) -> String {
    if text.width() <= most {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 1;
    for c in text.chars() {
        used += c.width().unwrap_or(0);
        if used > most {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}

/// The start and the end of `name` in `most` characters.
fn ends(name: &str, most: usize) -> String {
    let mut end = String::new();
    for c in name.chars().rev() {
        if end.width() + c.width().unwrap_or(0) > (most - 1).div_ceil(2) {
            break;
        }
        end.insert(0, c);
    }
    let start = shorten(name, most - end.width());
    start + &end
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::birds::demo::small_flock;

    /// Too small for one nest each: the sessions outside a mission still say who they are.
    #[test]
    fn folded_sessions_outside_a_mission_have_a_name() {
        for (many, name) in [(1, "alone0"), (3, "no mission")] {
            let mut flock = crate::birds::demo::missions(5);
            let mut own = flock.missions[4].clone();
            (own.id, own.name) = ("own".to_owned(), String::new());
            (own.coordinator, own.lead) = (None, None);
            let one = own.workers[0].clone();
            let session = |n: usize| {
                let mut w = one.clone();
                w.member.id = format!("alone{n}");
                w.member.name = format!("alone{n}");
                w
            };
            own.workers = (0..many).map(session).collect();
            flock.missions[4] = own;
            let s = Scene::new(80, 24, flock).expect("a tree");
            assert!(s.birds.iter().any(|b| b.group == "own" && b.folded));
            let all = labels(&s);
            assert!(all.iter().any(|l| l.text == name), "{name}");
        }
    }

    /// `share-comment` has 12 columns at 80x24 and takes 13, on the side of the sky.
    #[test]
    fn a_mission_short_of_a_column_has_its_whole_name() {
        let named = |name: &str| {
            let mut flock = small_flock();
            name.clone_into(&mut flock.missions[0].name);
            Scene::new(80, 24, flock).expect("a tree")
        };
        let id = small_flock().missions[0].coordinator.clone();
        let id = id.expect("one").id;
        let of = |s: &Scene| {
            let all = labels(s);
            let mine = all.iter().find(|l| l.bird.is_some_and(|b| b.id == id));
            let mine = mine.map(|l| (l.text.clone(), l.x));
            (mine.expect("its name"), all.len())
        };
        let s = named("basket");
        let place = s.named().names.iter().find(|n| n.id == id);
        let place = place.expect("its place").clone();
        let mut many = None;
        for past in 0..=LEAN + 1 {
            let name = format!("m-{}", "a".repeat(room(&place) + past - 2));
            let ((text, x), all) = of(&named(&name));
            assert_eq!(text == name, past <= LEAN, "{past} past: {text}");
            assert_eq!(all, *many.get_or_insert(all), "nobody loses its name");
            // The side of the trunk is where it was.
            let half = f64::from(place.most) / 2.;
            if place.x < 40. {
                assert!(f64::from(x + text.width() as i32) <= place.x + half + 1.);
            } else {
                assert!(f64::from(x) >= place.x - half - 1.);
            }
        }
    }

    #[test]
    fn a_long_name_can_keep_its_end() {
        assert_eq!(ends("refunds-api", 6), "re…api");
        assert_eq!(ends("refunds-web", 6), "re…web");
        assert!(ends("検索サービス", 6).width() <= 6);
        assert_eq!(shorten("检索服务", 5), "检索…");
    }
}
