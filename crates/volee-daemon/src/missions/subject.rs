//! One subject is one mission (ADR 0093). The rule is in `volee_core::subject`;
//! this module says what is compared, and what becomes of the launch. All of it
//! runs under the lock that guards the names, on what [`ground`] read before.

mod answers;
mod ground;
mod kept;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use volee_core::subject::{self as rule, Answer as Judgement, Match, Side, Values};
use volee_mux::shell::quote;
use volee_proto::paths::command_name;
use volee_proto::records::LaunchRecord;
use volee_proto::subject::{Candidate, Judged, More, Opened, Said, Waiting};
use volee_proto::ui::Place;
use volee_proto::work::{Asker, Origin, Step, one_line, undone};

use super::acts::{self, Did, Here};
use super::{Names, add, closed_list, led, may_lead, split};
use crate::delegation::{Caller, person_only};
use crate::server::Shared;
use crate::ui::LaunchStore;

pub(crate) use answers::{answer, list, opened, sweep};
pub(crate) use ground::{Ground, read};
pub(crate) use kept::Kept;
use kept::Refused;

/// What a launch says of itself when its client knows this rule. One that does
/// not is only refused, in words.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ask {
    pub(crate) more: More,
    pub(crate) because: Option<String>,
    pub(crate) yes: Option<u32>,
    pub(crate) subject: Option<Said>,
}

/// What the rule says of a launch.
#[derive(Debug)]
pub(crate) enum Gate {
    /// Its mission opens.
    Opens(Opens),
    /// It does not, and what its client is told.
    Stops(Box<Stopped>),
}

/// What comes with a mission that opens.
#[derive(Debug, Default)]
pub(crate) struct Opens {
    /// What the agent that launches is told.
    pub(crate) said: Vec<String>,
    /// For the Journal.
    pub(crate) noted: Option<String>,
    /// What waited, and the person said yes to.
    pub(crate) yes: Option<Box<Waiting>>,
}

impl Opens {
    /// Writes it in the Journal of `mission`, and returns what the client is told.
    pub(crate) fn say(self, shared: &Shared, mission: &str, by: &Asker) -> Vec<String> {
        if let Some(text) = &self.noted {
            acts::noted(shared, mission, text, by);
        }
        self.said
    }
}

/// A launch that opens nothing.
#[derive(Debug)]
pub(crate) struct Stopped {
    pub(crate) opened: Opened,
    /// For the Journal: the mission it is about, and what happened.
    pub(crate) noted: Option<(String, String)>,
}

impl Stopped {
    /// Writes it in the Journal, and returns what its client is told.
    pub(crate) fn say(self, shared: &Shared, by: &Asker) -> Opened {
        if let Some((mission, text)) = &self.noted {
            acts::noted(shared, mission, text, by);
            crate::ui::launches_changed(shared);
        }
        self.opened
    }

    /// What a client that does not know this rule is told.
    pub(crate) fn in_words(self) -> String {
        match self.opened {
            Opened::Joined(answer) => answer.message,
            Opened::Unsure { message, .. } | Opened::Waits { message, .. } => message,
            Opened::Alone { .. } => "this launch has its mission already".to_owned(),
        }
    }
}

fn values() -> Values {
    Values::default()
}

fn within() -> i64 {
    i64::try_from(values().reworded_within.as_millis()).unwrap_or(i64::MAX)
}

pub(super) fn kept(store: &LaunchStore, now: i64) -> Result<Kept, String> {
    Kept::read(store, now, within())
}

/// Where a launch works: each repository it names.
pub(crate) fn dirs_of(record: &LaunchRecord, ask: Option<&Ask>) -> Vec<PathBuf> {
    let more = ask.map_or(&[][..], |ask| &ask.more.repos);
    let mut dirs = vec![record.cwd.clone()];
    dirs.extend(more.iter().filter(|dir| **dir != record.cwd).cloned());
    dirs
}

/// The open missions a launch is compared with, in one repository.
struct Around<'a> {
    missions: Vec<(&'a LaunchRecord, rule::Mission)>,
}

/// What the whole launch is, once each repository was looked at.
#[derive(Debug, Default)]
struct Found<'a> {
    /// The one it has the subject of.
    same: Option<(&'a LaunchRecord, Match)>,
    /// Those it may be the subject of.
    unsure: Vec<(&'a LaunchRecord, Match)>,
    /// The finished ones of that subject.
    finished: Vec<&'a LaunchRecord>,
}

struct Court<'a> {
    ground: &'a Ground,
    around: Vec<Around<'a>>,
    names: Names,
}

fn name_of(mission: &LaunchRecord) -> &str {
    mission.mission.as_deref().unwrap_or(&mission.name)
}

/// What a mission is for, in one line.
fn objective_of(mission: &LaunchRecord) -> String {
    one_line(mission.objective.as_deref().unwrap_or_default())
}

impl<'a> Court<'a> {
    /// `but`: the mission that the launch itself opened, when it is asked again.
    fn new(here: &'a Here<'a>, ground: &'a Ground, but: &str) -> Result<Self, String> {
        let names = here.store.names()?;
        let is_open = |l: &&LaunchRecord| {
            l.kind == Place::Mission
                && l.id != but
                && closed_list(l).is_none()
                && !here.store.is_closing(name_of(l))
        };
        let open: Vec<&LaunchRecord> = here.launches.iter().filter(is_open).collect();
        let around = ground.projects.iter().map(|project| {
            let side = |mission: &'a LaunchRecord| {
                let seen = project.of(mission)?;
                let landed = seen.landed || was_merged(here, mission);
                let actions = mission.actions.iter().map(|action| rule::Action {
                    number: action.id,
                    goal: action.goal.clone(),
                });
                let side = Side {
                    repository: project.root.display().to_string(),
                    name: name_of(mission).to_owned(),
                    shown: names.given(name_of(mission)),
                    objective: objective_of(mission),
                    actions: actions.collect(),
                    changed: seen.changed,
                };
                let finished = is_over(mission) && landed;
                Some((mission, rule::Mission { side, finished }))
            };
            Around {
                missions: open.iter().copied().filter_map(side).collect(),
            }
        });
        let around = around.collect();
        Ok(Self {
            ground,
            around,
            names,
        })
    }

    fn called(&self, mission: &LaunchRecord) -> String {
        let name = name_of(mission);
        self.names.now(name).unwrap_or_else(|| name.to_owned())
    }

    /// Judges the short line `words`, asked under `name`, in each repository. A
    /// mission that is the same in one and is not in another is unsure: joining
    /// it would lose the work of that other one in silence.
    fn judge(&self, name: &str, words: &str) -> Found<'a> {
        let mut found = Found::default();
        let mut same: Vec<(&LaunchRecord, Match)> = Vec::new();
        for (project, around) in self.ground.projects.iter().zip(&self.around) {
            let launch = Side {
                repository: project.root.display().to_string(),
                name: name.to_owned(),
                objective: words.to_owned(),
                ..Side::default()
            };
            let missions: Vec<rule::Mission> =
                around.missions.iter().map(|(_, m)| m.clone()).collect();
            let judged = rule::judge(&launch, &missions, &project.areas, &values());
            let of = |one: Match| {
                let (mission, _) = around.missions.get(one.index)?;
                Some((*mission, one))
            };
            match judged.answer {
                Judgement::Same(one) => same.extend(of(one)),
                Judgement::Unsure(several) => {
                    found.unsure.extend(several.into_iter().filter_map(of));
                }
                Judgement::Other(_) => {}
            }
            let finished = judged.finished.into_iter().filter_map(of);
            found.finished.extend(finished.map(|(mission, _)| mission));
        }
        let first = same.first().map(|(mission, _)| mission.id.clone());
        let everywhere = same.len() == self.around.len()
            && same.iter().all(|(m, _)| Some(&m.id) == first.as_ref());
        if everywhere {
            found.same = same.into_iter().next();
            found.unsure.clear();
        } else {
            found.unsure.splice(0..0, same);
        }
        let mut known: Vec<String> = Vec::new();
        found.unsure.retain(|(mission, _)| {
            let new = !known.contains(&mission.id);
            known.push(mission.id.clone());
            new
        });
        found.finished.dedup_by(|a, b| a.id == b.id);
        found
    }

    /// Whether a mission of these repositories is, or was, called `name`.
    fn is_called(&self, name: &str) -> bool {
        let mut all = self.around.iter().flat_map(|around| &around.missions);
        all.any(|(_, m)| m.side.name == name || m.side.shown.iter().any(|shown| shown == name))
    }

    fn candidate(&self, mission: &LaunchRecord, one: &Match) -> Candidate {
        Candidate {
            launch: mission.id.clone(),
            name: self.called(mission),
            objective: objective_of(mission),
            fact: format!("{}: {}", one.decides.mission, one.decides.fact),
        }
    }

    /// The other open missions of the repositories of the launch.
    fn open(&self) -> Vec<&'a LaunchRecord> {
        let mut all: Vec<&LaunchRecord> = Vec::new();
        for (mission, side) in self.around.iter().flat_map(|around| &around.missions) {
            if !side.finished && all.iter().all(|known| known.id != mission.id) {
                all.push(mission);
            }
        }
        all
    }
}

/// Whether nothing asked is left in `mission`, which did something, and the
/// version it prepares, if any, is out.
fn is_over(mission: &LaunchRecord) -> bool {
    let version = mission.version.as_ref();
    let released = version.is_none_or(|version| version.tagged_at.is_some());
    let did = mission.actions.iter().any(|a| a.state == Step::Done);
    did && released && undone(&mission.actions, released).is_empty()
}

/// Whether an agent of `mission` has a branch that was merged, as the forge says
/// of a squash, and none has work that is not.
fn was_merged(here: &Here<'_>, mission: &LaunchRecord) -> bool {
    let agents = here.snapshot.agents.iter();
    let its = agents.filter(|agent| agent.mission == mission.mission);
    let changes: Vec<_> = its.filter_map(|agent| agent.changes).collect();
    changes.iter().any(|c| c.merged)
        && changes
            .iter()
            .all(|c| !c.dirty && (c.merged || c.ahead == 0))
}

/// The command that adds the task of a launch to `mission`.
fn ask_line(mission: &str, task: &str) -> String {
    let task = task.trim();
    let words = if one_line(task) == task {
        quote(task)
    } else {
        // Whoever reads this has the whole of it.
        "\"<the same task>\"".to_owned()
    };
    format!("{} mission ask {mission} {words}", command_name())
}

/// What would be found of a launch called `name` that asks `task`, for who types it.
pub(super) fn judge(
    here: &Here<'_>,
    ground: &Ground,
    name: &str,
    task: &str,
) -> Result<Judged, String> {
    let court = Court::new(here, ground, "")?;
    let found = court.judge(name, &one_line(task));
    // A name in use here is refused as one.
    let unsure = if court.is_called(name) {
        Vec::new()
    } else {
        found.unsure
    };
    Ok(Judged {
        same: found.same.map(|(m, one)| court.candidate(m, &one)),
        unsure: unsure
            .iter()
            .map(|(m, one)| court.candidate(m, one))
            .collect(),
    })
}

/// Judges `record`, a launch that would open a mission of its own.
pub(super) fn gate(
    here: &Here<'_>,
    ground: &Ground,
    record: &LaunchRecord,
    ask: Option<&Ask>,
) -> Result<Gate, String> {
    let task = record.task.as_deref().unwrap_or_default();
    let court = Court::new(here, ground, &super::opened_by(&record.id))?;
    let mut memory = kept(here.store, here.now)?;
    let words = one_line(task);
    let mut found = court.judge(&record.name, &words);
    if let Some(id) = ask.and_then(|ask| ask.yes) {
        return said_yes(here, &court, &memory, record, &found, id);
    }
    if let Some((ask, said)) = ask.and_then(|ask| Some((ask, ask.subject.as_ref()?))) {
        return as_said(here, &court, record, &found, &ask.more, said);
    }
    let again = if found.same.is_none() && found.unsure.is_empty() {
        let asked = (record.name.as_str(), words.as_str());
        reworded(here, ground, asked, &court, &memory, &mut found)
    } else {
        None
    };
    let because = ask.and_then(|ask| ask.because.as_deref());
    let because = because.map(str::trim).filter(|why| !why.is_empty());
    if found.same.is_none() && found.unsure.is_empty() {
        return Ok(Gate::Opens(opens(here, &court, record, &found)));
    }
    if let Caller::Unknown(doubt) = here.caller {
        let all = found.same.iter().chain(&found.unsure);
        let all: Vec<String> = all.map(|(m, one)| told(&court.candidate(m, one))).collect();
        return Err(format!(
            "refused: this has, or may have, the subject of an open mission, and volee cannot tell \
             who asks: {doubt}. It adds nothing to an open mission.\n{}",
            all.join("\n")
        ));
    }
    if because.is_none()
        && let Some((mission, one)) = &found.same
    {
        let Some(ask) = ask else {
            let name = court.called(mission);
            let there = if record.kind == Place::Worker {
                format!("launch it with --mission {name} to work there")
            } else {
                format!("ask it there: {}", ask_line(&name, task))
            };
            return Err(format!(
                "not launched: {name}, an open mission, has the same subject ({}): {there}",
                one.decides.fact
            ));
        };
        let named = (ask.more.model.clone(), ask.more.effort.clone());
        let fact = one.decides.fact.to_string();
        let did = join(
            here,
            mission,
            &court.called(mission),
            task,
            named,
            &record.id,
            &fact,
        )?;
        return Ok(stopped(Opened::Joined(Box::new(did.answer)), did.noted));
    }
    // A name in use here is refused as one, by what gives the names.
    if court.is_called(&record.name) {
        return Ok(Gate::Opens(Opens::default()));
    }
    let all = found.same.iter().chain(&found.unsure);
    let candidates: Vec<Candidate> = all.map(|(m, one)| court.candidate(m, one)).collect();
    if let (Some(why), Some(ask)) = (because, ask) {
        let why = acts::words(why, &here.by, "the reason")?;
        acts::words(task, &here.by, "the task")?;
        return waits(here, &mut memory, record, &ask.more, why, candidates);
    }
    if let Caller::Agent(by) = here.caller {
        memory.refused.retain(|refused| {
            refused.by != *by || refused.words != words || refused.name != record.name
        });
        memory.refused.push(Refused {
            by: by.clone(),
            roots: ground.projects.iter().map(|p| p.root.clone()).collect(),
            areas: areas_of(ground),
            name: record.name.clone(),
            words,
            beside: candidates.iter().map(|one| one.launch.clone()).collect(),
            at: here.now,
        });
        memory.write(here.store)?;
    }
    let message = refusal(&candidates, task, again.as_deref(), here.by.is_person());
    Ok(stopped(
        Opened::Unsure {
            message,
            candidates,
        },
        None,
    ))
}

/// Looks whether the launch is other words for what its caller was refused a moment
/// ago, and returns those: it is judged on them too. One that shares nothing with
/// them is another launch, and is judged on its own words only.
fn reworded<'a>(
    here: &Here<'_>,
    ground: &Ground,
    (name, words): (&str, &str),
    court: &Court<'a>,
    memory: &Kept,
    found: &mut Found<'a>,
) -> Option<String> {
    let Caller::Agent(by) = here.caller else {
        return None;
    };
    let here_too = |refused: &&Refused| {
        let mut projects = ground.projects.iter();
        let before = (refused.name.as_str(), refused.words.as_str());
        refused.by == *by
            && projects.any(|p| {
                refused.roots.contains(&p.root) && share(&p.root, &p.areas, (name, words), before)
            })
    };
    memory.refused.iter().filter(here_too).find_map(|refused| {
        let before = court.judge(&refused.name, &refused.words);
        if before.same.is_none() && before.unsure.is_empty() {
            return None;
        }
        found.unsure.extend(before.same);
        found.unsure.extend(before.unsure);
        Some(refused.words.clone())
    })
}

/// Whether two launches, each its name and its short line, have at least one
/// subject word, area, path or number in common. The rule says it, asked for one
/// word in common: each word of a side is a text of its own there, so that what
/// else the line says sets nothing apart.
fn share(root: &Path, areas: &[String], one: (&str, &str), other: (&str, &str)) -> bool {
    let values = Values {
        words_in_common: 1,
        words_with_name: 1,
        ..values()
    };
    let text = |(name, words): (&str, &str)| format!("{name} {words}");
    let side = |objective: String| Side {
        repository: root.display().to_string(),
        objective,
        ..Side::default()
    };
    let has = |whole: String, parts: &str| {
        let words = parts.split_whitespace().map(|word| rule::Action {
            number: 0,
            goal: word.to_owned(),
        });
        let parts = rule::Mission {
            side: Side {
                actions: words.collect(),
                // Whole too: `issue 12` is a number in two words.
                ..side(parts.to_owned())
            },
            finished: false,
        };
        let judged = rule::judge(&side(whole), &[parts], areas, &values);
        !matches!(judged.answer, Judgement::Other(_))
    };
    let (one, other) = (text(one), text(other));
    has(one.clone(), &other) || has(other, &one)
}

/// The folders that name an area in the repositories of a launch.
fn areas_of(ground: &Ground) -> Vec<String> {
    let all = ground.projects.iter().flat_map(|p| &p.areas);
    all.cloned().collect::<BTreeSet<_>>().into_iter().collect()
}

/// Whether what its caller asks in a mission, `words`, is the launch it was refused.
fn is_that(refused: &Refused, words: &str) -> bool {
    let words = one_line(words);
    let root = refused
        .roots
        .first()
        .map_or(Path::new(""), PathBuf::as_path);
    let before = (refused.name.as_str(), refused.words.as_str());
    words == refused.words || share(root, &refused.areas, ("", &words), before)
}

fn stopped(opened: Opened, noted: Option<String>) -> Gate {
    let noted = noted.and_then(|noted| {
        let (mission, rest) = noted.split_once(": ")?;
        Some((mission.to_owned(), rest.to_owned()))
    });
    Gate::Stops(Box::new(Stopped { opened, noted }))
}

/// A candidate, on a line.
fn told(one: &Candidate) -> String {
    format!("  {}: {} ({})", one.name, one.objective, one.fact)
}

fn refusal(candidates: &[Candidate], task: &str, again: Option<&str>, person: bool) -> String {
    let program = command_name();
    let mut lines = vec![match again {
        Some(before) => format!(
            "not launched: a moment ago you asked for \"{before}\", and volee is not sure that it \
             is another subject than"
        ),
        None => "not launched: volee is not sure that this is another subject than".to_owned(),
    }];
    lines.extend(candidates.iter().map(told));
    lines.push("The same subject: ask it there.".to_owned());
    let asks = candidates.iter().map(|one| ask_line(&one.name, task));
    lines.extend(asks.map(|line| format!("  {line}")));
    let then = if person {
        format!("It is kept, and `{program} mission beside` opens it.")
    } else {
        "The person is asked, and nothing starts before they answer.".to_owned()
    };
    lines.push(format!(
        "Another subject: launch it again with --because \"<why it is another one>\". {then}"
    ));
    lines.join("\n")
}

/// What is said of a mission that opens. Only an agent is told of the others: the
/// person sees them.
fn opens(here: &Here<'_>, court: &Court<'_>, record: &LaunchRecord, found: &Found<'_>) -> Opens {
    if !matches!(here.caller, Caller::Agent(_)) {
        return Opens::default();
    }
    let task = record.task.as_deref().unwrap_or_default();
    let program = command_name();
    let mut said: Vec<String> = found
        .finished
        .iter()
        .map(|mission| {
            let name = court.called(mission);
            format!(
                "finished   {name} had this subject: once the person agrees, `{program} mission \
                 close {name}`"
            )
        })
        .collect();
    let open = court.open();
    if open.is_empty() {
        return Opens {
            said,
            ..Opens::default()
        };
    }
    said.push(
        "beside     these missions are open here. If one covers this, ask it there instead, and end \
         what you just launched"
            .to_owned(),
    );
    for mission in &open {
        let name = court.called(mission);
        let line = format!("  {name}: {}", objective_of(mission));
        let seen = led(mission, here.snapshot);
        let may = may_lead(here.snapshot, here.caller, &seen, false, "asks there").is_ok();
        said.push(if may {
            format!("{line}\n    {}", ask_line(&name, task))
        } else {
            format!("{line} (only who leads it asks there)")
        });
    }
    let names: Vec<String> = open.iter().map(|mission| court.called(mission)).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    Opens {
        said,
        noted: Some(beside(record, &names, "")),
        yes: None,
    }
}

/// The line of the Journal for `record`, which opens beside `others`, and how to join
/// one of them after all.
fn beside(record: &LaunchRecord, others: &[&str], more: &str) -> String {
    let way = split::into_one(record, others);
    let way = way.map_or_else(String::new, |way| format!(". {way}"));
    format!("opened beside {}{more}{way}", others.join(", "))
}

/// Puts the task of a launch in `mission`, as an action: asked there when the
/// caller may, else proposed to who leads it.
fn join(
    here: &Here<'_>,
    mission: &LaunchRecord,
    called: &str,
    task: &str,
    named: (Option<String>, Option<String>),
    key: &str,
    fact: &str,
) -> Result<Did, String> {
    let may = may_lead(
        here.snapshot,
        here.caller,
        &led(mission, here.snapshot),
        false,
        "asks for something there",
    )
    .is_ok();
    let mut did = if may {
        acts::ask(here, mission, task, named, false, key, false)?
    } else {
        propose(here, mission, task, named, key, false)?
    };
    let id = did.answer.action.as_ref().map_or(0, |action| action.id);
    let above = led(mission, here.snapshot);
    let undo = if may_lead(here.snapshot, here.caller, &above, true, "splits it off").is_ok() {
        let way = split::out_of(called, id);
        if here.by.is_person() {
            way
        } else {
            format!("{way}, once the person agrees")
        }
    } else if may {
        format!(
            "Not the same subject? While it is not started: `{} mission drop {called} {id}`, then \
             launch it again with --because \"<why>\"",
            command_name()
        )
    } else {
        "Not the same subject? Launch it again with --because \"<why>\"".to_owned()
    };
    let message = format!("joined {called} as action {id}: {fact}");
    did.answer.message = format!("{message}\n{}\n{undo}", did.answer.message);
    let (name, goal) = (name_of(mission), one_line(task));
    let way = split::out_of(called, id);
    did.noted = did
        .noted
        .map(|_| format!("{name}: {message}. {goal}. {way}"));
    Ok(did)
}

/// Adds the task to `mission` as an idea: who leads it starts it.
pub(super) fn propose(
    here: &Here<'_>,
    mission: &LaunchRecord,
    task: &str,
    named: (Option<String>, Option<String>),
    key: &str,
    unsure: bool,
) -> Result<Did, String> {
    let name = name_of(mission).to_owned();
    let id = if let Some(id) = acts::asked_with(mission, key, &here.by) {
        id
    } else {
        if let Some(why) = closed_list(mission) {
            return Err(why.to_owned());
        }
        let text = acts::words(task, &here.by, "what you ask")?;
        let mut id = 0;
        acts::rewritten(here, mission, |record| {
            id = add(record, &text, Origin::Proposed, here.by.clone(), here.now);
            acts::name(record, id, named);
            acts::keyed(record, id, key);
            acts::marked(record, id, unsure);
        })?;
        id
    };
    let message = format!(
        "action {id} is proposed there: the person, or who leads that mission, starts it. {}",
        acts::SEEN
    );
    Ok(Did::done(&name, Some(id), message))
}

/// Whether `words`, which the caller asks in `mission`, are a launch it was refused a
/// moment ago because of that mission. One that shares nothing with it is another
/// thing, as for a launch ([`reworded`]).
pub(super) fn was_unsure(
    here: &Here<'_>,
    mission: &LaunchRecord,
    words: &str,
) -> Result<bool, String> {
    let Caller::Agent(by) = here.caller else {
        return Ok(false);
    };
    let memory = kept(here.store, here.now)?;
    let its = |refused: &Refused| {
        refused.by == *by && refused.beside.contains(&mission.id) && is_that(refused, words)
    };
    Ok(memory.refused.iter().any(its))
}

/// Forgets what the caller was refused because of `mission` and asked there since,
/// in `words`.
pub(super) fn settled(here: &Here<'_>, mission: &LaunchRecord, words: &str) -> Result<(), String> {
    let Caller::Agent(by) = here.caller else {
        return Ok(());
    };
    let mut memory = kept(here.store, here.now)?;
    memory.refused.retain(|refused| {
        refused.by != *by || !refused.beside.contains(&mission.id) || !is_that(refused, words)
    });
    memory.write(here.store)
}

/// Keeps the launch for the person, once.
fn waits(
    here: &Here<'_>,
    memory: &mut Kept,
    record: &LaunchRecord,
    more: &More,
    because: String,
    beside: Vec<Candidate>,
) -> Result<Gate, String> {
    let same = |known: &&Waiting| {
        known.by.session == here.by.session
            && known.record.name == record.name
            && known.record.task == record.task
    };
    let known = memory.waiting.iter().find(same).map(|known| known.id);
    let names: Vec<&str> = beside.iter().map(|one| one.name.as_str()).collect();
    let names = names.join(", ");
    let noted = known.is_none().then(|| {
        format!(
            "{}: waits for the person: another subject than {names}? \"{because}\"",
            record.name
        )
    });
    let id = match known {
        Some(id) => id,
        None => memory.wait(Waiting {
            id: 0,
            record: record.clone(),
            more: more.clone(),
            because,
            beside,
            by: here.by.clone(),
            at: here.now,
        }),
    };
    if let Caller::Agent(by) = here.caller {
        let asked =
            |refused: &Refused| beside_of(memory, id).any(|one| refused.beside.contains(one));
        let left: Vec<Refused> = (memory.refused.iter())
            .filter(|refused| refused.by != *by || !asked(refused))
            .cloned()
            .collect();
        memory.refused = left;
    }
    memory.write(here.store)?;
    let program = command_name();
    let message = if here.by.is_person() {
        format!(
            "not launched yet: volee keeps it as {id}. Is it another subject than {names}? Answer \
             here: `{program} mission beside {id} open`, `join` or `drop`"
        )
    } else {
        format!(
            "not launched yet: the person is asked whether it is another subject than {names} \
             (request {id}). Nothing starts before they answer, and volee tells you what they say: \
             do not launch it again, and do not wait for it"
        )
    };
    Ok(stopped(Opened::Waits { id, message }, noted))
}

/// The missions the request `id` would be opened beside, by the id of their launch.
fn beside_of(memory: &Kept, id: u32) -> impl Iterator<Item = &String> {
    let waiting = memory
        .waiting
        .iter()
        .filter(move |waiting| waiting.id == id);
    waiting.flat_map(|waiting| waiting.beside.iter().map(|one| &one.launch))
}

/// The first mission of that subject that the person did not read of.
fn unread(court: &Court<'_>, found: &Found<'_>, read: &[&str]) -> Option<Candidate> {
    let mut all = found.same.iter().chain(&found.unsure);
    let new = all.find(|(mission, _)| !read.contains(&mission.id.as_str()));
    new.map(|(mission, one)| court.candidate(mission, one))
}

/// The person read the missions that may have the subject of `record`, and says what
/// it is. That word is for those missions, and nothing else.
fn as_said(
    here: &Here<'_>,
    court: &Court<'_>,
    record: &LaunchRecord,
    found: &Found<'_>,
    more: &More,
    said: &Said,
) -> Result<Gate, String> {
    person_only(here.caller, "says what the subject of a launch is")?;
    match said {
        Said::Same(id) => {
            let mut all = found.same.iter().chain(&found.unsure);
            let Some((mission, _)) = all.find(|(mission, _)| mission.id == *id) else {
                return Err(
                    "nothing was launched: the mission it was to join is closed since".to_owned(),
                );
            };
            let did = join(
                here,
                mission,
                &court.called(mission),
                record.task.as_deref().unwrap_or_default(),
                (more.model.clone(), more.effort.clone()),
                &record.id,
                "the person said that it is the same subject",
            )?;
            Ok(stopped(Opened::Joined(Box::new(did.answer)), did.noted))
        }
        Said::Other(read) => {
            let read: Vec<&str> = read.iter().map(String::as_str).collect();
            if let Some(new) = unread(court, found, &read) {
                return Err(format!(
                    "nothing was launched: {} was opened since, and may have this subject too \
                     ({}). Launch it again",
                    new.name, new.fact
                ));
            }
            let all = found.same.iter().chain(&found.unsure);
            let names: Vec<String> = all.map(|(mission, _)| court.called(mission)).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            Ok(Gate::Opens(Opens {
                noted: (!names.is_empty()).then(|| beside(record, &names, ", as the person said")),
                ..Opens::default()
            }))
        }
    }
}

/// The person opens the request `id` with `record`. The yes is for those words
/// beside those missions, and nothing else.
fn said_yes(
    here: &Here<'_>,
    court: &Court<'_>,
    memory: &Kept,
    record: &LaunchRecord,
    found: &Found<'_>,
    id: u32,
) -> Result<Gate, String> {
    person_only(
        here.caller,
        "opens a mission beside one that may have its subject",
    )?;
    let waiting = memory.waiting.iter().find(|waiting| waiting.id == id);
    let waiting = waiting.ok_or_else(|| gone(id))?;
    let what = |l: &LaunchRecord| (l.kind, l.name.clone(), l.task.clone(), l.cwd.clone());
    if what(record) != what(&waiting.record) {
        return Err(format!(
            "refused: this is not the launch that waits as {id}"
        ));
    }
    if let Some(closed) = answers::closed_one(here.store, here.launches, waiting) {
        return Err(format!(
            "the mission {closed} is closed since: nothing was launched. Whoever asked is told to \
             launch it again"
        ));
    }
    let read: Vec<&str> = waiting.beside.iter().map(|b| b.launch.as_str()).collect();
    if let Some(new) = unread(court, found, &read) {
        return Err(format!(
            "nothing was launched: {} was opened since, and may have this subject too ({}). Drop \
             the request, and launch it again",
            new.name, new.fact
        ));
    }
    let names: Vec<&str> = waiting.beside.iter().map(|one| one.name.as_str()).collect();
    Ok(Gate::Opens(Opens {
        said: Vec::new(),
        noted: Some(beside(record, &names, ", as the person said")),
        yes: Some(Box::new(waiting.clone())),
    }))
}

fn gone(id: u32) -> String {
    format!(
        "no launch waits as {id}: it was answered, or its mission was closed. See `{} mission \
         beside`",
        command_name()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_launches_share_a_word_an_area_a_path_or_a_number() {
        let areas = ["crates", "crates/shop-daemon", "crates/shop-cli"].map(str::to_owned);
        let shop = Path::new("/shop");
        let alike = |one: &str, other: &str| {
            let (there, back) = (("one", one), ("two", other));
            let said = share(shop, &areas, there, back);
            assert_eq!(said, share(shop, &areas, back, there), "{one} / {other}");
            said
        };
        for (one, other) in [
            (
                "Translate the landing page into Spanish",
                "Shorten the texts of the landing",
            ),
            // Other areas, and a word in common all the same.
            (
                "Sort the invoices of the daemon",
                "Print the invoices of the cli",
            ),
            // One area, in other words.
            (
                "Shorten the start of the readme",
                "Draw a colour for the logo",
            ),
            (
                "Make the daemon start quicker",
                "Split crates/shop-daemon/src/cart.rs",
            ),
            ("Round up in src/cart.rs", "Split src/cart.rs"),
            ("Cart loses its items, issue 12", "Totals are wrong (#12)"),
        ] {
            assert!(alike(one, other), "{one} / {other}");
        }
        for (one, other) in [
            (
                "Translate the landing page into Spanish",
                "Repair the menu of the phone",
            ),
            // Words that say nothing of the subject, and the name of the repository.
            ("Fix the cart of the shop", "Fix the menu of the shop"),
            ("Cart loses its items, #12", "Totals are wrong, #13"),
            ("Fix src/cart.rs", "Fix src/menu.rs"),
        ] {
            assert!(!alike(one, other), "{one} / {other}");
        }
        // The name is read as well.
        assert!(share(
            shop,
            &areas,
            ("landing-words", "Do it"),
            ("x", "Translate the landing page")
        ));
    }
}
