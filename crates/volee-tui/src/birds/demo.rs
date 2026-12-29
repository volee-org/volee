//! Invented agents: nothing here comes from a real machine.

use super::flock::{Fate, Flock, Little, Member, Mission, State, Worker};
use super::look::{Eye, Look, Plumage, Pose, Rank, Size, draw};
use super::paint::{CLEAR, Fineness, Ink, WOOD, hue, mix};
use super::painter::Line;
use super::scene::Scene;

fn member(id: &str, name: &str, state: State, commits: u32) -> Member {
    Member {
        id: id.into(),
        name: name.into(),
        state,
        words: None,
        commits,
        dress: None,
    }
}

fn little(id: &str, name: &str, fate: Fate) -> Little {
    Little {
        id: id.into(),
        name: name.into(),
        fate,
        since: None,
    }
}

fn mission(name: &str, workers: &[(&str, State, u32)]) -> Mission {
    Mission {
        id: name.into(),
        name: name.into(),
        coordinator: Some(member(&format!("coord-{name}"), name, State::Awake, 0)),
        led: true,
        workers: workers
            .iter()
            .map(|&(n, s, c)| Worker {
                member: member(&format!("{name}/{n}"), n, s, c),
                launched: Vec::new(),
                slot: 0,
            })
            .enumerate()
            .map(|(slot, w)| Worker { slot, ..w })
            .collect(),
        launched: Vec::new(),
        slot: 0,
        lead: Some("lead".into()),
        side: None,
    }
}

/// Four missions, thirteen birds: the flock of the first drawings.
pub fn small_flock() -> Flock {
    numbered(small())
}

fn numbered(mut flock: Flock) -> Flock {
    for (slot, mission) in flock.missions.iter_mut().enumerate() {
        mission.slot = slot;
    }
    flock
}

fn small() -> Flock {
    use State::{Blocked, Finished, Resting, Working};
    let mut docs = mission("docs", &[("guide", Working, 11)]);
    docs.workers[0].launched = vec![
        little("docs/guide/1", "proofread", Fate::Running),
        little("docs/guide/2", "screenshots", Fate::Ended),
    ];
    Flock {
        leads: vec![member("lead", "lead", State::Awake, 0)],
        missions: vec![
            mission(
                "basket",
                &[("basket-api", Working, 9), ("basket-tests", Finished, 18)],
            ),
            mission("search", &[("index", Working, 6), ("filters", Resting, 12)]),
            mission(
                "sign-in",
                &[("sessions", Blocked, 7), ("second-factor", Working, 14)],
            ),
            docs,
        ],
    }
}

/// Six missions, thirty birds.
pub fn crowd() -> Flock {
    numbered(many())
}

fn many() -> Flock {
    use State::{Blocked, Finished, Resting, Working};
    let states = [
        Working, Working, Finished, Resting, Working, Working, Blocked, Working, Finished,
    ];
    let missions = [
        ("basket", &["api", "tests", "prices", "stock"][..]),
        ("search", &["index", "filters", "sorting", "synonyms"]),
        ("sign-in", &["sessions", "text-code", "email", "rights"]),
        ("docs", &["guide", "captures", "english", "examples"]),
        ("payment", &["cards", "invoices", "taxes", "credits"]),
        ("mobile", &["menu", "photos", "offline"]),
    ];
    Flock {
        leads: vec![member("lead", "lead", State::Awake, 0)],
        missions: missions
            .iter()
            .enumerate()
            .map(|(i, (name, workers))| {
                let workers: Vec<(&str, State, u32)> = workers
                    .iter()
                    .enumerate()
                    .map(|(j, w)| {
                        (
                            *w,
                            states[(i * 4 + j * 5) % 9],
                            3 + (i as u32 * 5 + j as u32 * 3) % 8,
                        )
                    })
                    .collect();
                mission(name, &workers)
            })
            .collect(),
    }
}

/// The first `n` missions of the crowd, not all as many: four workers, then two, then three.
pub fn missions(n: usize) -> Flock {
    let mut flock = crowd();
    flock.missions.truncate(n);
    for (i, mission) in flock.missions.iter_mut().enumerate() {
        mission.workers.truncate([4, 2, 3][i % 3]);
    }
    if let Some(worker) = flock
        .missions
        .first_mut()
        .and_then(|m| m.workers.get_mut(1))
    {
        worker.launched = vec![little("launched/1", "Explore", Fate::Running)];
    }
    flock
}

/// The crowd, with names as people give them: the version is in each.
pub fn long_names(n: usize) -> Flock {
    let mut flock = crowd();
    flock.missions.truncate(n);
    for (i, mission) in flock.missions.iter_mut().enumerate() {
        mission.name = format!("{}-0-2{}-2", ["volee", "search", "sign-in"][i % 3], 4 + i);
        let names = ["garde", "repris", "oiseaux", "fenetres"];
        for (worker, name) in mission.workers.iter_mut().zip(names) {
            worker.member.name = format!("{name}-0-2{}-2", 4 + i);
        }
    }
    flock
}

/// Flocks that are not the usual one, with their names.
pub fn shapes() -> Vec<(&'static str, Flock)> {
    use State::{Finished, Resting, Working};
    let lead = |id: &str| member(id, id, State::Awake, 0);
    let mut two = missions(4);
    two.leads = vec![lead("lead"), lead("night-lead")];
    two.missions[1].lead = Some("night-lead".into());
    two.missions[3].lead = Some("night-lead".into());
    let mut none = missions(2);
    none.leads.clear();
    let mut alone = missions(2);
    alone.missions[0].workers.clear();
    if let Some(chief) = &mut alone.missions[1].coordinator {
        chief.state = Resting;
    }
    let eight: Vec<(String, State, u32)> = (1..=8)
        .map(|n| {
            (
                format!("chapter-{n}"),
                [Working, Resting, Finished][n % 3],
                n as u32,
            )
        })
        .collect();
    let eight: Vec<(&str, State, u32)> =
        eight.iter().map(|(n, s, c)| (n.as_str(), *s, *c)).collect();
    let eight = Flock {
        leads: vec![lead("lead")],
        missions: vec![mission("handbook", &eight)],
    };
    let mut own = missions(3);
    let last = &mut own.missions[2];
    (last.name, last.coordinator, last.lead) = (String::new(), None, None);
    let mut left = missions(2);
    left.missions[0].coordinator = None;
    vec![
        ("two-leads", two),
        ("no-lead", none),
        ("a-coordinator-alone", alone),
        ("eight-workers", numbered(eight)),
        ("on-their-own", own),
        ("no-coordinator", left),
    ]
}

fn worker<'a>(flock: &'a mut Flock, id: &str) -> Option<&'a mut Member> {
    flock
        .missions
        .iter_mut()
        .flat_map(|m| &mut m.workers)
        .map(|w| &mut w.member)
        .find(|m| m.id == id)
}

/// The bottom line of the demo: who is selected, or how many they are.
pub fn line(scene: &Scene) -> Line {
    let count = |state: State, words: &str, ink: Ink| {
        let n = scene
            .birds
            .iter()
            .filter(|b| b.state == state && !b.parting)
            .count();
        (n > 0).then(|| (format!("{n} {words}"), ink))
    };
    let picked = scene
        .birds
        .iter()
        .find(|b| scene.selected.as_deref() == Some(b.id.as_str()));
    let unseen = scene.unseated();
    let n = scene.birds.iter().filter(|b| !b.parting).count();
    Line {
        idle: scene.news().is_none(),
        said: match picked {
            None if scene.news().is_some() => scene.news().unwrap_or_default().to_owned(),
            Some(b) => format!("{}  {}", b.name, b.state.words()),
            None if unseen > 0 => format!("{n} agents, {unseen} out of sight"),
            None => format!("{n} agents"),
        },
        counts: [
            count(State::Waiting, "waiting", hue::RED),
            count(State::Finished, "finished", hue::YELLOW),
            count(State::Blocked, "blocked", hue::PEACH),
        ]
        .into_iter()
        .flatten()
        .collect(),
        badge: None,
        head: None,
        whole: "m whole message".to_owned(),
        answer: "n answer".to_owned(),
    }
}

/// Three real messages: accents, a long word, a link, paragraphs.
pub fn long_messages(scene: &mut Scene, flock: &Flock) {
    let texts = [
        "La requête est prête : l'index est créé, la page passe de 840 ms à 95 ms. Détail et \
         chiffres : https://github.com/volee-org/volee/pull/205/files#diff-0123456789abcdef0123456789abcdef\n\n\
         Reste un cas que je n'ai pas prouvé, les noms anticonstitutionnellement longs : je le \
         reprends après ta relecture.",
        "Done: three tests added, all green.\n\n- the route refuses an empty basket\n- the price is \
         read once\n- the old field still works for the mobile application",
        "Peux-tu relire la page avant ce soir ?",
    ];
    for (mission, text) in flock.missions.iter().zip(texts) {
        if let (Some(worker), Some(chief)) = (mission.workers.first(), &mission.coordinator) {
            scene.mail(Some("m"), &worker.member.id, &chief.id, Some(text));
        }
    }
}

/// How long the little story lasts, in ticks.
pub const STORY: u32 = 520;

/// What happens at tick `t` of the story: a message, a question, a commit, a finished work, a
/// version. `flock` is what the scene was told last.
pub fn story(scene: &mut Scene, flock: &mut Flock, t: u32) {
    let ids: Vec<String> = flock
        .missions
        .iter()
        .flat_map(|m| m.workers.iter().map(|w| w.member.id.clone()))
        .collect();
    let working = |flock: &mut Flock, skip: usize| {
        ids.iter()
            .filter(|id| worker(flock, id).is_some_and(|m| m.state == State::Working))
            .nth(skip)
            .cloned()
    };
    match t {
        10 => {
            let to = format!("coord-{}", flock.missions[0].name);
            scene.message(&ids[0], &to, "The route is ready, three tests added.");
        }
        105 => {
            let from = format!("coord-{}", flock.missions[1].name);
            scene.message(&from, "lead", "The index is four times faster.");
        }
        200 => {
            if let Some(id) = working(flock, 2) {
                if let Some(m) = worker(flock, &id) {
                    m.state = State::Waiting;
                }
                scene.update(flock.clone());
                scene.select(Some(&id));
                scene.call(&id, "Text message or application for the code?");
            }
        }
        270 => {
            let waiting: Vec<String> = ids
                .iter()
                .filter(|id| worker(flock, id).is_some_and(|m| m.state == State::Waiting))
                .cloned()
                .collect();
            for id in waiting {
                if let Some(m) = worker(flock, &id) {
                    m.state = State::Working;
                }
                scene.update(flock.clone());
                scene.tell(None, &id, None, "Thank you, I go on.");
            }
            scene.select(None);
        }
        284 => {
            for w in &mut flock.missions[0].workers {
                w.member.state = State::Finished;
            }
            scene.update(flock.clone());
        }
        // Its work is in the base: the eggs hatch. Then the mission is closed.
        300 => {
            for w in &mut flock.missions[0].workers {
                w.member.state = State::Published;
            }
            scene.update(flock.clone());
        }
        345 => {
            let mission = flock.missions[0].id.clone();
            scene.leave(&mission, "Basket is out. Off we go!");
        }
        468 => {
            for w in &mut flock.missions[0].workers {
                w.member.state = State::Working;
                w.member.commits = 1;
            }
            scene.update(flock.clone());
        }
        _ if t % 40 == 24 => {
            if let Some(id) = working(flock, (t / 40) as usize % 3)
                && let Some(m) = worker(flock, &id)
            {
                m.commits += 1;
                scene.update(flock.clone());
            }
        }
        _ => {}
    }
}

/// Every state of a plumage at every size, on a plain ground: width, height and pixels. To look at
/// the drawings themselves, before any terminal.
pub fn sheet(plumage: Plumage, fine: Fineness) -> (usize, usize, Vec<Ink>) {
    let k = fine.grain();
    let (w, h) = (270 * k, 178 * k);
    let mut px = vec![0x1e1e36; (w * h) as usize];
    let rows = [
        (100, Rank::Worker, 30),
        (120, Rank::Coordinator, 66),
        (150, Rank::Lead, 108),
        (74, Rank::Worker, 132),
        (60, Rank::Worker, 154),
        (40, Rank::Worker, 170),
    ];
    let columns = [
        (Pose::Sit, Eye::Open, State::Awake, hue::BLUE),
        (Pose::Reach, Eye::Open, State::Working, hue::YELLOW),
        (Pose::Peck, Eye::Open, State::Working, hue::YELLOW),
        (Pose::Sleep, Eye::Closed, State::Resting, hue::MAUVE),
        (Pose::Proud, Eye::Happy, State::Finished, hue::GREEN),
        (Pose::Low, Eye::Cross, State::Blocked, hue::TEAL),
        (Pose::Up, Eye::Wide, State::Waiting, hue::RED),
    ];
    for (size, rank, y) in rows {
        for (i, (pose, eye, state, coat)) in columns.into_iter().enumerate() {
            let coat = match state {
                State::Resting => mix(coat, 0x565a92, 0.42),
                State::Blocked => mix(coat, 0x7f8198, 0.5),
                _ => coat,
            };
            let look = Look {
                size: Size(size),
                coat,
                pose,
                eye,
                lamp: state.lamp(),
                rank,
                scarf: (rank == Rank::Coordinator).then_some(hue::PEACH),
                cap: false,
                dir: 1,
                beat: 0,
                air: false,
                twig: state == State::Working,
                ruffled: state == State::Blocked,
            };
            let x = 22 + i as i32 * 38;
            for q in -10 * k..10 * k {
                for j in 0..k {
                    px[((y * k + j) * w + x * k + q) as usize] = WOOD[2];
                }
            }
            let g = draw(plumage, &look, fine);
            for (q, &c) in g.px.iter().enumerate() {
                let (i, j) = (q as i32 % g.w, q as i32 / g.w);
                let (px_x, px_y) = (x * k - g.ax + i, y * k - g.ay + j);
                if c != CLEAR && px_x >= 0 && px_x < w && px_y >= 0 && px_y < h {
                    px[(px_y * w + px_x) as usize] = c;
                }
            }
        }
    }
    (w as usize, h as usize, px)
}
