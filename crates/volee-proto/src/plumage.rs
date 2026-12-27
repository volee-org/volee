//! How one agent looks, the same everywhere in the interface (ADR 0062).
//!
//! The daemon chooses it once, when it first knows the agent, and records it.
//! There is no red: red says that an agent waits for the person, and nobody
//! wears it.

use serde::{Deserialize, Deserializer, Serialize};

use crate::ui::{Place, Snapshot};

/// A colour an agent can wear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)] // The names say it all.
pub enum Hue {
    Blue,
    Green,
    Yellow,
    Mauve,
    Teal,
    Pink,
    Peach,
    Lavender,
    Sky,
}

impl Hue {
    /// Every colour, in the order that breaks a tie.
    pub const ALL: [Self; 9] = [
        Self::Blue,
        Self::Green,
        Self::Yellow,
        Self::Mauve,
        Self::Teal,
        Self::Pink,
        Self::Peach,
        Self::Lavender,
        Self::Sky,
    ];
}

/// What an agent wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Plumage {
    /// Its own colour. Mauve is for a lead.
    pub coat: Hue,
    /// The colour of its mission. The coordinator wears it; its workers carry
    /// it too, for what shows their mission behind them. `None` without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scarf: Option<Hue>,
    /// A pale cap: the coats that can be told apart in its mission were all
    /// taken, and it wears one of them again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cap: bool,
}

/// What an agent is, as far as its colours go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rank {
    /// It wears mauve, and nothing of a mission.
    Lead,
    /// It wears the pair of its mission.
    Coordinator,
    /// Nobody coordinates the mission in a session of its own (ADR 0061): its
    /// pair is kept, and the first agent of the mission takes its coat.
    Nobody,
    /// Every other agent.
    Worker,
}

/// Somebody whose colours are chosen already, listed or not: an agent that
/// ended keeps its own until its mission is closed.
#[derive(Clone, Copy, Debug)]
pub struct Wearer<'a> {
    /// Its mission, when it has one.
    pub mission: Option<&'a str>,
    /// What it is.
    pub rank: Rank,
    /// What it wears.
    pub worn: Plumage,
}

/// The coat and the scarf of the first missions: two of them never look alike.
const PAIRS: [(Hue, Hue); 6] = [
    (Hue::Sky, Hue::Peach),
    (Hue::Pink, Hue::Teal),
    (Hue::Lavender, Hue::Yellow),
    (Hue::Green, Hue::Pink),
    (Hue::Yellow, Hue::Blue),
    (Hue::Peach, Hue::Green),
];

/// The colours of one more agent of `mission`, beside those of `others`.
/// Nobody else's change, and the same question has the same answer.
#[must_use]
pub fn choose(mission: Option<&str>, rank: Rank, others: &[Wearer<'_>]) -> Plumage {
    if rank == Rank::Lead {
        return Plumage {
            coat: Hue::Mauve,
            scarf: None,
            cap: false,
        };
    }
    let group: Vec<&Wearer<'_>> = others
        .iter()
        .filter(|w| w.mission == mission && w.rank != Rank::Lead)
        .collect();
    let mut reserved = vec![Hue::Mauve];
    let mut kept = None;
    let mut scarf = None;
    if mission.is_some() {
        let pair = group.iter().find(|w| w.rank != Rank::Worker);
        let coat = match (pair, group.iter().find_map(|w| w.worn.scarf)) {
            (pair, Some(worn)) => {
                scarf = Some(worn);
                pair.map(|w| w.worn.coat)
            }
            // The mission has no colour yet.
            (_, None) => {
                let (coat, chosen) = free_pair(others);
                scarf = Some(chosen);
                Some(coat)
            }
        };
        reserved.extend(coat);
        reserved.extend(scarf);
        // The coat of the pair goes to who coordinates, else to the first agent.
        let coordinated = group.iter().any(|w| w.rank == Rank::Coordinator);
        let worn = |hue: &Hue| {
            let wears = |w: &&&Wearer<'_>| w.rank != Rank::Nobody && w.worn.coat == *hue;
            group.iter().any(|w| wears(&w))
        };
        let first = rank != Rank::Worker || pair.is_some();
        kept = coat.filter(|hue| first && !coordinated && !worn(hue));
    }
    let (coat, cap) = kept.map_or_else(|| coat_beside(&group, &reserved), |hue| (hue, false));
    Plumage { coat, scarf, cap }
}

/// The farthest coat nobody of the group wears; then the same ones again with a
/// cap; then the one that is worn the least.
fn coat_beside(group: &[&Wearer<'_>], reserved: &[Hue]) -> (Hue, bool) {
    let worn = |hue: Hue, cap: bool| {
        let same = |w: &&&Wearer<'_>| w.worn.coat == hue && w.worn.cap == cap;
        group.iter().filter(same).count()
    };
    for cap in [false, true] {
        let mut taken = reserved.to_vec();
        taken.extend(Hue::ALL.into_iter().filter(|hue| worn(*hue, cap) > 0));
        if let Some(coat) = farthest(&taken) {
            return (coat, cap);
        }
    }
    let least = Hue::ALL
        .into_iter()
        .filter(|hue| !reserved.contains(hue))
        .min_by_key(|hue| worn(*hue, true));
    (least.unwrap_or(Hue::Blue), true)
}

/// The colour whose nearest taken one is the farthest; the first of
/// [`Hue::ALL`] when two are as far.
fn farthest(taken: &[Hue]) -> Option<Hue> {
    let near = |hue: Hue| {
        let gaps = taken.iter().map(|other| gap(hue, *other));
        gaps.fold(f64::INFINITY, f64::min)
    };
    let mut best = None::<(f64, Hue)>;
    for hue in Hue::ALL.into_iter().filter(|hue| !taken.contains(hue)) {
        let far = near(hue);
        if best.is_none_or(|(most, _)| far > most) {
            best = Some((far, hue));
        }
    }
    best.map(|(_, hue)| hue)
}

/// The colours of one more mission: the first free pair, and past them the
/// scarf the fewest missions wear, with the coat the fewest of them wear that is
/// the farthest from it.
fn free_pair(others: &[Wearer<'_>]) -> (Hue, Hue) {
    // One line per mission: its scarf, and the coat of its pair.
    let mut missions: Vec<(&str, Hue, Option<Hue>)> = Vec::new();
    for w in others {
        let (Some(name), Some(scarf)) = (w.mission, w.worn.scarf) else {
            continue;
        };
        let coat = (w.rank != Rank::Worker).then_some(w.worn.coat);
        match missions.iter_mut().find(|(known, ..)| *known == name) {
            Some((_, _, known)) => *known = known.or(coat),
            None => missions.push((name, scarf, coat)),
        }
    }
    let scarves = |hue: Hue| missions.iter().filter(|(_, worn, _)| *worn == hue).count();
    let coats = |hue: Hue| {
        let same = |(_, _, worn): &&(&str, Hue, Option<Hue>)| *worn == Some(hue);
        missions.iter().filter(same).count()
    };
    let free = |(coat, scarf): &&(Hue, Hue)| scarves(*scarf) == 0 && coats(*coat) == 0;
    if let Some(pair) = PAIRS.iter().find(free) {
        return *pair;
    }
    let wearable = || Hue::ALL.into_iter().filter(|hue| *hue != Hue::Mauve);
    let scarf = wearable().min_by_key(|hue| scarves(*hue));
    let scarf = scarf.unwrap_or(Hue::Peach);
    let paired = |coat: Hue| {
        let same = |(_, s, c): &(&str, Hue, Option<Hue>)| (*s, *c) == (scarf, Some(coat));
        missions.iter().any(same)
    };
    let mut best = None::<((bool, usize), f64, Hue)>;
    for coat in wearable().filter(|hue| *hue != scarf) {
        let (worn, far) = ((paired(coat), coats(coat)), gap(coat, scarf));
        if best.is_none_or(|(least, most, _)| worn < least || (worn == least && far > most)) {
            best = Some((worn, far, coat));
        }
    }
    (best.map_or(Hue::Sky, |(_, _, coat)| coat), scarf)
}

/// How far two colours are for the eye: the distance between them in `OKLab`, as
/// the Catppuccin Mocha palette draws them. Two that are 0.05 apart are hard to
/// tell at a glance.
#[must_use]
pub fn gap(one: Hue, other: Hue) -> f64 {
    let (a, b) = (oklab(one), oklab(other));
    let square = |at: usize| (a[at] - b[at]).powi(2);
    (square(0) + square(1) + square(2)).sqrt()
}

/// The red, green and blue of a colour in Catppuccin Mocha.
fn rgb(hue: Hue) -> [u8; 3] {
    match hue {
        Hue::Blue => [0x89, 0xb4, 0xfa],
        Hue::Green => [0xa6, 0xe3, 0xa1],
        Hue::Yellow => [0xf9, 0xe2, 0xaf],
        Hue::Mauve => [0xcb, 0xa6, 0xf7],
        Hue::Teal => [0x94, 0xe2, 0xd5],
        Hue::Pink => [0xf5, 0xc2, 0xe7],
        Hue::Peach => [0xfa, 0xb3, 0x87],
        Hue::Lavender => [0xb4, 0xbe, 0xfe],
        Hue::Sky => [0x89, 0xdc, 0xeb],
    }
}

/// A colour in `OKLab` (Björn Ottosson, 2020).
fn oklab(hue: Hue) -> [f64; 3] {
    let [red, green, blue] = rgb(hue).map(|byte| {
        let part = f64::from(byte) / 255.0;
        if part <= 0.040_45 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    let sum = |by: [f64; 3], of: [f64; 3]| by[0] * of[0] + by[1] * of[1] + by[2] * of[2];
    let light = [red, green, blue];
    let cones = [
        sum([0.412_221_470_8, 0.536_332_536_3, 0.051_445_994_5], light).cbrt(),
        sum([0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6], light).cbrt(),
        sum([0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5], light).cbrt(),
    ];
    [
        sum([0.210_454_255_3, 0.793_617_785, -0.004_072_046_8], cones),
        sum([1.977_998_495_1, -2.428_592_205, 0.450_593_709_9], cones),
        sum([0.025_904_037_1, 0.782_771_766_2, -0.808_675_766], cones),
    ]
}

/// Dresses every agent of a machine that is only drawn and wears nothing yet, as
/// the daemon does: each in its turn.
pub fn dress(machine: &mut Snapshot) {
    let mut worn: Vec<(Option<String>, Rank, Plumage)> = machine
        .agents
        .iter()
        .filter_map(|a| Some((a.mission.clone(), Rank::of(a.place), a.plumage?)))
        .collect();
    let mut wear = |mission: &Option<String>, rank: Rank| {
        let others: Vec<Wearer<'_>> = worn
            .iter()
            .map(|(mission, rank, worn)| Wearer {
                mission: mission.as_deref(),
                rank: *rank,
                worn: *worn,
            })
            .collect();
        let chosen = choose(mission.as_deref(), rank, &others);
        worn.push((mission.clone(), rank, chosen));
        chosen
    };
    let open = machine.missions.iter().filter(|m| m.closed_on.is_none());
    for mission in open.filter(|m| m.no_session) {
        wear(&Some(mission.name.clone()), Rank::Nobody);
    }
    for agent in machine.agents.iter_mut().filter(|a| a.plumage.is_none()) {
        agent.plumage = Some(wear(&agent.mission, Rank::of(agent.place)));
    }
}

impl Rank {
    /// The rank of an agent in that place.
    #[must_use]
    pub fn of(place: Place) -> Self {
        match place {
            Place::Lead => Self::Lead,
            Place::Mission => Self::Coordinator,
            _ => Self::Worker,
        }
    }
}

/// Reads a plumage of a daemon newer than this client: one it cannot draw is
/// none at all, and the interface falls back to its own rule. The rest of the
/// agent is read.
pub(crate) fn known<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Plumage>, D::Error> {
    let said = Option::<serde_json::Value>::deserialize(from)?;
    Ok(said.and_then(|value| serde_json::from_value(value).ok()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::UiAgent;

    fn read(plumage: Option<&str>) -> Option<Plumage> {
        let mut agent = serde_json::to_value(UiAgent::default()).unwrap();
        assert!(agent.get("plumage").is_none(), "nothing said when unknown");
        if let Some(plumage) = plumage {
            agent["plumage"] = serde_json::from_str(plumage).unwrap();
        }
        serde_json::from_value::<UiAgent>(agent).unwrap().plumage
    }

    #[test]
    fn a_plumage_travels_in_lowercase() {
        let worn = Plumage {
            coat: Hue::Sky,
            scarf: Some(Hue::Peach),
            cap: false,
        };
        let said = serde_json::to_string(&worn).unwrap();
        assert_eq!(said, r#"{"coat":"sky","scarf":"peach"}"#);
        assert_eq!(read(Some(&said)), Some(worn));
    }

    #[test]
    fn an_older_daemon_and_a_newer_one_both_leave_the_agent_readable() {
        assert_eq!(read(None), None);
        assert_eq!(read(Some("null")), None);
        assert_eq!(read(Some(r#"{"coat":"ultraviolet"}"#)), None);
        assert_eq!(read(Some(r#"{"coat":"sky","scarf":"ultraviolet"}"#)), None);
        // A field it does not know changes nothing.
        let more = read(Some(r#"{"coat":"sky","cap":true,"boots":"red"}"#)).unwrap();
        assert!(more.cap && more.scarf.is_none());
    }

    /// Chooses one after the other, and gives what each wears.
    fn all(asked: &[(Option<&'static str>, Rank)]) -> Vec<Plumage> {
        let mut worn: Vec<Wearer<'_>> = Vec::new();
        for (mission, rank) in asked {
            let chosen = choose(*mission, *rank, &worn);
            worn.push(Wearer {
                mission: *mission,
                rank: *rank,
                worn: chosen,
            });
        }
        worn.into_iter().map(|w| w.worn).collect()
    }

    const CART: Option<&str> = Some("cart");

    #[test]
    fn mauve_is_for_a_lead_and_for_nobody_else() {
        let mut asked = vec![(None, Rank::Lead), (None, Rank::Lead)];
        asked.extend([(None, Rank::Worker); 12]);
        asked.push((CART, Rank::Coordinator));
        asked.extend([(CART, Rank::Worker); 20]);
        let worn = all(&asked);
        assert!(worn[..2].iter().all(|p| p.coat == Hue::Mauve && !p.cap));
        assert!(worn[..14].iter().all(|p| p.scarf.is_none()));
        assert!(worn[2..].iter().all(|p| p.coat != Hue::Mauve));
    }

    #[test]
    fn a_worker_wears_the_coat_farthest_from_those_of_its_mission() {
        let mut asked = vec![(CART, Rank::Coordinator)];
        asked.extend([(CART, Rank::Worker); 6]);
        let worn = all(&asked);
        assert_eq!((worn[0].coat, worn[0].scarf), (Hue::Sky, Some(Hue::Peach)));
        let mut taken = vec![Hue::Mauve, Hue::Sky, Hue::Peach];
        for worker in &worn[1..] {
            assert_eq!(worker.scarf, Some(Hue::Peach), "the colour of its mission");
            assert!(!worker.cap && !taken.contains(&worker.coat));
            let near = |hue: Hue| {
                let gaps = taken.iter().map(|t| gap(hue, *t));
                gaps.fold(f64::INFINITY, f64::min)
            };
            let free = || Hue::ALL.into_iter().filter(|hue| !taken.contains(hue));
            assert!(free().all(|hue| near(hue) <= near(worker.coat)));
            taken.push(worker.coat);
        }
    }

    #[test]
    fn from_the_seventh_worker_on_the_same_coats_come_with_a_cap() {
        let mut asked = vec![(CART, Rank::Coordinator)];
        asked.extend([(CART, Rank::Worker); 14]);
        let worn = all(&asked);
        let of = |from: usize| worn[from..from + 6].iter().map(|p| p.coat);
        assert!(worn[1..7].iter().all(|p| !p.cap));
        assert!(worn[7..].iter().all(|p| p.cap));
        assert!(of(1).eq(of(7)), "in the same order");
        // Past twelve, somebody wears what another one does.
        assert!(worn[1..13].iter().any(|p| *p == worn[13]));
    }

    #[test]
    fn two_missions_never_wear_the_same_pair() {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
        let asked: Vec<_> = names
            .iter()
            .map(|name| (Some(*name), Rank::Coordinator))
            .collect();
        let worn = all(&asked);
        for (at, one) in worn.iter().enumerate() {
            assert_ne!(Some(one.coat), one.scarf);
            assert!(worn[..at].iter().all(|other| other != one));
            assert!(at >= 6 || worn[..at].iter().all(|o| o.coat != one.coat));
            assert!(at >= 8 || worn[..at].iter().all(|o| o.scarf != one.scarf));
        }
    }

    #[test]
    fn the_first_agent_of_a_mission_nobody_coordinates_wears_its_coat() {
        let worn = all(&[
            (CART, Rank::Nobody),
            (CART, Rank::Worker),
            (CART, Rank::Worker),
            (Some("docs"), Rank::Nobody),
            (Some("docs"), Rank::Worker),
            // A coordinator that comes later takes nobody's coat.
            (CART, Rank::Coordinator),
        ]);
        assert_eq!(worn[1], worn[0]);
        assert_eq!(worn[4], worn[3]);
        assert_ne!(worn[2].coat, worn[1].coat);
        assert_ne!((worn[4].coat, worn[4].scarf), (worn[1].coat, worn[1].scarf));
        assert!(worn[1].coat != worn[5].coat && worn[2].coat != worn[5].coat);
        assert_eq!(worn[5].scarf, worn[0].scarf);
    }

    #[test]
    fn a_mission_of_workers_only_has_one_scarf() {
        let worn = all(&[(CART, Rank::Worker), (CART, Rank::Worker)]);
        assert!(worn[0].scarf.is_some() && worn[0].scarf == worn[1].scarf);
        assert_ne!(worn[0].coat, worn[1].coat);
        assert_ne!(Some(worn[0].coat), worn[0].scarf);
    }

    #[test]
    fn the_distance_is_the_one_of_the_eye() {
        // The lightness, first: every coat is a pale colour.
        for hue in Hue::ALL {
            assert!((0.7..1.0).contains(&oklab(hue)[0]), "{hue:?}");
            assert!(gap(hue, hue).abs() < f64::EPSILON);
        }
        assert!(gap(Hue::Blue, Hue::Lavender) < gap(Hue::Blue, Hue::Peach));
        assert!(gap(Hue::Sky, Hue::Teal) < gap(Hue::Sky, Hue::Pink));
    }
}
